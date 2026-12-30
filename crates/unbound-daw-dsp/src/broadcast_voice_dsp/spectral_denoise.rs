use std::f64::consts::PI;

use crate::smoother::flush_denormal;

pub const SPECTRAL_FFT_SIZE: usize = 512;
pub const SPECTRAL_HOP_SIZE: usize = 128;
pub const SPECTRAL_BINS: usize = SPECTRAL_FFT_SIZE / 2 + 1;
const MIN_HISTORY_LEN: usize = 8;
const FRAMES_PER_SUBWINDOW: usize = 80;

#[derive(Debug, Clone)]
pub struct SpectralNoiseReducer {
    strength: f64,
    floor_beta: f64,
    in_ring: [f64; SPECTRAL_FFT_SIZE],
    out_ring: [f64; SPECTRAL_FFT_SIZE],
    in_pos: usize,
    out_pos: usize,
    hop_count: usize,
    analysis_window: [f64; SPECTRAL_FFT_SIZE],
    synth_window: [f64; SPECTRAL_FFT_SIZE],
    bit_rev: [usize; SPECTRAL_FFT_SIZE],
    twiddle_cos: [f64; SPECTRAL_FFT_SIZE / 2],
    twiddle_sin: [f64; SPECTRAL_FFT_SIZE / 2],
    fft_re: [f64; SPECTRAL_FFT_SIZE],
    fft_im: [f64; SPECTRAL_FFT_SIZE],
    smooth_psd: [f64; SPECTRAL_BINS],
    noise_psd: [f64; SPECTRAL_BINS],
    min_sub: [f64; SPECTRAL_BINS],
    min_hist: [[f64; MIN_HISTORY_LEN]; SPECTRAL_BINS],
    min_hist_pos: usize,
    sub_frame_count: usize,
    frames_processed: u64,
    prev_gain: [f64; SPECTRAL_BINS],
    temp_gain: [f64; SPECTRAL_BINS],
    noise_floor_dbfs: f64,
    window_power_sum: f64,
}

impl SpectralNoiseReducer {
    pub fn new(strength: f64, floor_beta: f64) -> Self {
        let mut analysis_window = [0.0; SPECTRAL_FFT_SIZE];
        let mut synth_window = [0.0; SPECTRAL_FFT_SIZE];
        let mut window_power_sum = 0.0;
        for (i, w) in analysis_window.iter_mut().enumerate() {
            let val = 0.5 * (1.0 - (2.0 * PI * i as f64 / SPECTRAL_FFT_SIZE as f64).cos());
            *w = val;
            synth_window[i] = val / 1.5;
            window_power_sum += val * val;
        }

        let mut bit_rev = [0usize; SPECTRAL_FFT_SIZE];
        let log_n = SPECTRAL_FFT_SIZE.trailing_zeros();
        for (i, slot) in bit_rev.iter_mut().enumerate() {
            *slot = i.reverse_bits() >> (usize::BITS - log_n);
        }

        let mut twiddle_cos = [0.0; SPECTRAL_FFT_SIZE / 2];
        let mut twiddle_sin = [0.0; SPECTRAL_FFT_SIZE / 2];
        for i in 0..(SPECTRAL_FFT_SIZE / 2) {
            let angle = -2.0 * PI * i as f64 / SPECTRAL_FFT_SIZE as f64;
            twiddle_cos[i] = angle.cos();
            twiddle_sin[i] = angle.sin();
        }

        Self {
            strength: strength.clamp(0.0, 1.0),
            floor_beta: floor_beta.clamp(0.02, 0.25),
            in_ring: [0.0; SPECTRAL_FFT_SIZE],
            out_ring: [0.0; SPECTRAL_FFT_SIZE],
            in_pos: 0,
            out_pos: 0,
            hop_count: 0,
            analysis_window,
            synth_window,
            bit_rev,
            twiddle_cos,
            twiddle_sin,
            fft_re: [0.0; SPECTRAL_FFT_SIZE],
            fft_im: [0.0; SPECTRAL_FFT_SIZE],
            smooth_psd: [0.0; SPECTRAL_BINS],
            noise_psd: [0.0; SPECTRAL_BINS],
            min_sub: [f64::MAX; SPECTRAL_BINS],
            min_hist: [[f64::MAX; MIN_HISTORY_LEN]; SPECTRAL_BINS],
            min_hist_pos: 0,
            sub_frame_count: 0,
            frames_processed: 0,
            prev_gain: [1.0; SPECTRAL_BINS],
            temp_gain: [1.0; SPECTRAL_BINS],
            noise_floor_dbfs: -120.0,
            window_power_sum,
        }
    }

    pub const fn latency_samples(&self) -> usize {
        SPECTRAL_FFT_SIZE
    }

    pub fn set_params(&mut self, strength: f64, floor_beta: f64) {
        self.strength = strength.clamp(0.0, 1.0);
        self.floor_beta = floor_beta.clamp(0.02, 0.25);
    }

    pub fn noise_floor_dbfs(&self) -> f64 {
        self.noise_floor_dbfs
    }

    #[inline]
    pub fn process_sample(&mut self, input: f64) -> f64 {
        let out = self.out_ring[self.out_pos];
        self.out_ring[self.out_pos] = 0.0;
        self.out_pos = (self.out_pos + 1) & (SPECTRAL_FFT_SIZE - 1);

        self.in_ring[self.in_pos] = input;
        self.in_pos = (self.in_pos + 1) & (SPECTRAL_FFT_SIZE - 1);
        self.hop_count += 1;

        if self.hop_count == SPECTRAL_HOP_SIZE {
            self.hop_count = 0;
            self.process_frame();
        }

        flush_denormal(out)
    }

    fn process_frame(&mut self) {
        let mask = SPECTRAL_FFT_SIZE - 1;
        for i in 0..SPECTRAL_FFT_SIZE {
            let sample = self.in_ring[(self.in_pos + i) & mask];
            self.fft_re[i] = sample * self.analysis_window[i];
            self.fft_im[i] = 0.0;
        }

        self.fft_in_place(false);
        self.update_noise_and_apply_gain();
        self.fft_in_place(true);

        for i in 0..SPECTRAL_FFT_SIZE {
            let idx = (self.out_pos + i) & mask;
            self.out_ring[idx] =
                flush_denormal(self.out_ring[idx] + self.fft_re[i] * self.synth_window[i]);
        }
    }

    fn update_noise_and_apply_gain(&mut self) {
        let alpha = 1.0 + 2.0 * self.strength;
        let beta = self.floor_beta;
        let eps = 1e-18;
        let init_phase = self.frames_processed < 6;

        let mut total_noise_power = 0.0;
        for k in 0..SPECTRAL_BINS {
            let re = self.fft_re[k];
            let im = self.fft_im[k];
            let power = flush_denormal(re * re + im * im);

            if self.frames_processed == 0 {
                self.smooth_psd[k] = power;
                self.noise_psd[k] = power;
                self.min_sub[k] = power;
                self.min_hist[k].fill(power);
            } else {
                self.smooth_psd[k] = flush_denormal(0.65 * self.smooth_psd[k] + 0.35 * power);
                if self.smooth_psd[k] < self.min_sub[k] {
                    self.min_sub[k] = self.smooth_psd[k];
                }

                let mut tracked_min = self.min_sub[k];
                for &hist_val in &self.min_hist[k] {
                    if hist_val < tracked_min {
                        tracked_min = hist_val;
                    }
                }

                if init_phase {
                    self.noise_psd[k] =
                        flush_denormal(0.60 * self.noise_psd[k] + 0.40 * self.smooth_psd[k]);
                } else if self.smooth_psd[k] <= self.noise_psd[k] * 2.5 {
                    self.noise_psd[k] =
                        flush_denormal(0.90 * self.noise_psd[k] + 0.10 * self.smooth_psd[k]);
                } else {
                    let bias_adjusted_min = tracked_min * 1.25;
                    self.noise_psd[k] =
                        flush_denormal(0.998 * self.noise_psd[k] + 0.002 * bias_adjusted_min);
                }
            }

            let bin_weight = if k == 0 || k == SPECTRAL_BINS - 1 {
                1.0
            } else {
                2.0
            };
            total_noise_power += self.noise_psd[k] * bin_weight;

            if self.strength <= 1e-6 {
                self.temp_gain[k] = 1.0;
            } else {
                let raw_gain =
                    (1.0 - alpha * self.noise_psd[k] / (self.smooth_psd[k] + eps)).clamp(beta, 1.0);
                let blended = if self.strength < 0.15 {
                    let t = self.strength / 0.15;
                    1.0 - t * (1.0 - raw_gain)
                } else {
                    raw_gain
                };
                self.temp_gain[k] = blended;
            }
        }

        self.sub_frame_count += 1;
        if self.sub_frame_count >= FRAMES_PER_SUBWINDOW {
            self.sub_frame_count = 0;
            let pos = self.min_hist_pos;
            for k in 0..SPECTRAL_BINS {
                self.min_hist[k][pos] = self.min_sub[k];
                self.min_sub[k] = self.smooth_psd[k];
            }
            self.min_hist_pos = (self.min_hist_pos + 1) % MIN_HISTORY_LEN;
        }
        self.frames_processed = self.frames_processed.saturating_add(1);

        let mean_sq = total_noise_power / (SPECTRAL_FFT_SIZE as f64 * self.window_power_sum);
        self.noise_floor_dbfs = if mean_sq > 1e-12 {
            (10.0 * mean_sq.log10()).clamp(-120.0, 0.0)
        } else {
            -120.0
        };

        for k in 0..SPECTRAL_BINS {
            let freq_smoothed = if k > 0 && k + 1 < SPECTRAL_BINS && self.temp_gain[k] < 0.6 {
                0.15 * self.temp_gain[k - 1]
                    + 0.70 * self.temp_gain[k]
                    + 0.15 * self.temp_gain[k + 1]
            } else {
                self.temp_gain[k]
            };
            let g = flush_denormal(0.50 * self.prev_gain[k] + 0.50 * freq_smoothed);
            self.prev_gain[k] = g;
            self.fft_re[k] *= g;
            self.fft_im[k] *= g;
            if k > 0 && k < SPECTRAL_BINS - 1 {
                let mirror = SPECTRAL_FFT_SIZE - k;
                self.fft_re[mirror] *= g;
                self.fft_im[mirror] *= g;
            }
        }
    }

    fn fft_in_place(&mut self, inverse: bool) {
        if inverse {
            for val in &mut self.fft_im {
                *val = -*val;
            }
        }

        for i in 0..SPECTRAL_FFT_SIZE {
            let j = self.bit_rev[i];
            if i < j {
                self.fft_re.swap(i, j);
                self.fft_im.swap(i, j);
            }
        }

        let mut size = 2usize;
        while size <= SPECTRAL_FFT_SIZE {
            let half = size / 2;
            let step = SPECTRAL_FFT_SIZE / size;
            let mut start = 0usize;
            while start < SPECTRAL_FFT_SIZE {
                for j in 0..half {
                    let tw_idx = j * step;
                    let wr = self.twiddle_cos[tw_idx];
                    let wi = self.twiddle_sin[tw_idx];
                    let even = start + j;
                    let odd = even + half;
                    let tr = wr * self.fft_re[odd] - wi * self.fft_im[odd];
                    let ti = wr * self.fft_im[odd] + wi * self.fft_re[odd];
                    let ur = self.fft_re[even];
                    let ui = self.fft_im[even];
                    self.fft_re[even] = ur + tr;
                    self.fft_im[even] = ui + ti;
                    self.fft_re[odd] = ur - tr;
                    self.fft_im[odd] = ui - ti;
                }
                start += size;
            }
            size <<= 1;
        }

        if inverse {
            let inv_n = 1.0 / SPECTRAL_FFT_SIZE as f64;
            for i in 0..SPECTRAL_FFT_SIZE {
                self.fft_re[i] *= inv_n;
                self.fft_im[i] = -self.fft_im[i] * inv_n;
            }
        }
    }
}
