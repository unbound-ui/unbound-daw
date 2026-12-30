use crate::audio_restoration_dsp::config::{
    DENOISE_BINS, DENOISE_FFT_SIZE, DENOISE_HOP_SIZE, NoiseFingerprint, RestorationDspError,
    SpectralDeNoiseConfig, flush_denormal_f64, validate_sample_rate,
};
use std::f64::consts::PI;

const HALF_FFT: usize = DENOISE_FFT_SIZE / 2;
const LOG2_FFT: usize = 10;
const OLA_NORM: f64 = 0.5;
const MIN_NOISE_PSD: f64 = 1.0e-12;
const MIN_XI: f64 = 1.0e-3;
const MAX_SNR: f64 = 1.0e6;

#[inline]
pub fn bessel_i0e(x: f64) -> f64 {
    let ax = x.abs();
    if ax < 3.75 {
        let t = (ax / 3.75) * (ax / 3.75);
        let i0 = 1.0
            + t * (3.515_622_9
                + t * (3.089_942_4
                    + t * (1.206_749_2 + t * (0.265_973_2 + t * (0.036_076_8 + t * 0.004_581_3)))));
        i0 * (-ax).exp()
    } else {
        let t = 3.75 / ax;
        let poly = 0.398_942_28
            + t * (0.013_285_92
                + t * (0.002_253_19
                    + t * (-0.001_575_65
                        + t * (0.009_162_81
                            + t * (-0.020_577_06
                                + t * (0.026_355_37 + t * (-0.016_476_33 + t * 0.003_923_77)))))));
        poly / ax.sqrt()
    }
}

#[inline]
pub fn bessel_i1e(x: f64) -> f64 {
    let ax = x.abs();
    let mag = if ax < 3.75 {
        let t = (ax / 3.75) * (ax / 3.75);
        let i1 = ax
            * (0.5
                + t * (0.878_905_94
                    + t * (0.514_988_69
                        + t * (0.150_849_34
                            + t * (0.026_587_33 + t * (0.003_015_32 + t * 0.000_324_11))))));
        i1 * (-ax).exp()
    } else {
        let t = 3.75 / ax;
        let poly = 0.398_942_28
            + t * (-0.039_880_24
                + t * (-0.003_620_18
                    + t * (0.001_638_01
                        + t * (-0.010_315_55
                            + t * (0.022_829_67
                                + t * (-0.028_953_12 + t * (0.017_876_54 - t * 0.004_200_59)))))));
        poly / ax.sqrt()
    };
    if x < 0.0 { -mag } else { mag }
}

#[inline]
fn ephraim_malah_gain(gamma: f64, xi: f64, floor_gain: f64) -> f64 {
    let g_safe = gamma.clamp(1.0e-6, MAX_SNR);
    let x_safe = xi.clamp(MIN_XI, MAX_SNR);
    let v = (x_safe / (1.0 + x_safe)) * g_safe;
    let sqrt_pi_half = 0.5 * PI.sqrt();
    let term = (1.0 + v) * bessel_i0e(0.5 * v) + v * bessel_i1e(0.5 * v);
    let gain = sqrt_pi_half * (v.sqrt() / g_safe) * term;
    if gain.is_finite() {
        gain.clamp(floor_gain, 1.0)
    } else {
        floor_gain
    }
}

#[derive(Debug, Clone)]
pub struct SpectralDeNoiseProcessor {
    sample_rate_hz: f64,
    config: SpectralDeNoiseConfig,
    window: Vec<f64>,
    bit_rev: Vec<usize>,
    twiddle_cos: Vec<f64>,
    twiddle_sin: Vec<f64>,
    in_ring: Vec<f64>,
    ola_ring: Vec<f64>,
    fft_re: Vec<f64>,
    fft_im: Vec<f64>,
    noise_psd: [f64; DENOISE_BINS],
    prev_gain: [f64; DENOISE_BINS],
    prev_gamma: [f64; DENOISE_BINS],
    noise_frames: u64,
    write_pos: usize,
    read_pos: usize,
    hop_counter: usize,
    last_avg_gain: f64,
}

impl SpectralDeNoiseProcessor {
    pub fn new(
        sample_rate_hz: f64,
        config: SpectralDeNoiseConfig,
    ) -> Result<Self, RestorationDspError> {
        validate_sample_rate(sample_rate_hz)?;
        config.validate()?;

        let mut window = vec![0.0; DENOISE_FFT_SIZE];
        for (n, slot) in window.iter_mut().enumerate() {
            let hann = 0.5 * (1.0 - (2.0 * PI * n as f64 / DENOISE_FFT_SIZE as f64).cos());
            *slot = hann.max(0.0).sqrt();
        }

        let mut bit_rev = vec![0usize; DENOISE_FFT_SIZE];
        for (i, slot) in bit_rev.iter_mut().enumerate() {
            let mut x = i;
            let mut r = 0usize;
            for _ in 0..LOG2_FFT {
                r = (r << 1) | (x & 1);
                x >>= 1;
            }
            *slot = r;
        }

        let mut twiddle_cos = vec![0.0; HALF_FFT];
        let mut twiddle_sin = vec![0.0; HALF_FFT];
        for k in 0..HALF_FFT {
            let angle = -2.0 * PI * k as f64 / DENOISE_FFT_SIZE as f64;
            twiddle_cos[k] = angle.cos();
            twiddle_sin[k] = angle.sin();
        }

        Ok(Self {
            sample_rate_hz,
            config,
            window,
            bit_rev,
            twiddle_cos,
            twiddle_sin,
            in_ring: vec![0.0; DENOISE_FFT_SIZE],
            ola_ring: vec![0.0; DENOISE_FFT_SIZE],
            fft_re: vec![0.0; DENOISE_FFT_SIZE],
            fft_im: vec![0.0; DENOISE_FFT_SIZE],
            noise_psd: [MIN_NOISE_PSD; DENOISE_BINS],
            prev_gain: [1.0; DENOISE_BINS],
            prev_gamma: [1.0; DENOISE_BINS],
            noise_frames: 0,
            write_pos: 0,
            read_pos: 0,
            hop_counter: 0,
            last_avg_gain: 1.0,
        })
    }

    pub fn set_config(&mut self, config: SpectralDeNoiseConfig) -> Result<(), RestorationDspError> {
        config.validate()?;
        self.config = config;
        Ok(())
    }

    pub fn config(&self) -> &SpectralDeNoiseConfig {
        &self.config
    }

    pub fn latency_frames(&self) -> usize {
        DENOISE_FFT_SIZE
    }

    pub fn noise_frames(&self) -> u64 {
        self.noise_frames
    }

    pub fn last_avg_gain(&self) -> f64 {
        self.last_avg_gain
    }

    pub fn reset(&mut self) {
        self.in_ring.fill(0.0);
        self.ola_ring.fill(0.0);
        self.fft_re.fill(0.0);
        self.fft_im.fill(0.0);
        self.prev_gain.fill(1.0);
        self.prev_gamma.fill(1.0);
        self.write_pos = 0;
        self.read_pos = 0;
        self.hop_counter = 0;
        self.last_avg_gain = 1.0;
    }

    pub fn clear_noise_fingerprint(&mut self) {
        self.noise_psd.fill(MIN_NOISE_PSD);
        self.noise_frames = 0;
    }

    pub fn load_fingerprint(
        &mut self,
        fingerprint: &NoiseFingerprint,
    ) -> Result<(), RestorationDspError> {
        fingerprint.validate()?;
        self.noise_psd = fingerprint.power_spectrum;
        for bin in &mut self.noise_psd {
            if *bin < MIN_NOISE_PSD {
                *bin = MIN_NOISE_PSD;
            }
        }
        self.noise_frames = fingerprint.frame_count;
        Ok(())
    }

    pub fn export_fingerprint(&self) -> NoiseFingerprint {
        NoiseFingerprint {
            sample_rate_hz: self.sample_rate_hz,
            frame_count: self.noise_frames,
            power_spectrum: self.noise_psd,
        }
    }

    fn fft_in_place(&mut self, inverse: bool) {
        for i in 0..DENOISE_FFT_SIZE {
            let j = self.bit_rev[i];
            if i < j {
                self.fft_re.swap(i, j);
                self.fft_im.swap(i, j);
            }
        }

        let mut size = 2usize;
        while size <= DENOISE_FFT_SIZE {
            let half = size / 2;
            let stride = DENOISE_FFT_SIZE / size;
            let mut start = 0usize;
            while start < DENOISE_FFT_SIZE {
                for k in 0..half {
                    let tw_idx = k * stride;
                    let wr = self.twiddle_cos[tw_idx];
                    let wi = if inverse {
                        -self.twiddle_sin[tw_idx]
                    } else {
                        self.twiddle_sin[tw_idx]
                    };
                    let idx_even = start + k;
                    let idx_odd = idx_even + half;
                    let xr = self.fft_re[idx_odd];
                    let xi = self.fft_im[idx_odd];
                    let tr = wr * xr - wi * xi;
                    let ti = wr * xi + wi * xr;
                    let er = self.fft_re[idx_even];
                    let ei = self.fft_im[idx_even];
                    self.fft_re[idx_even] = er + tr;
                    self.fft_im[idx_even] = ei + ti;
                    self.fft_re[idx_odd] = er - tr;
                    self.fft_im[idx_odd] = ei - ti;
                }
                start += size;
            }
            size <<= 1;
        }

        if inverse {
            let scale = 1.0 / DENOISE_FFT_SIZE as f64;
            for i in 0..DENOISE_FFT_SIZE {
                self.fft_re[i] *= scale;
                self.fft_im[i] *= scale;
            }
        }
    }

    fn process_stft_frame(&mut self) {
        let start = self.write_pos;
        for n in 0..DENOISE_FFT_SIZE {
            let ring_idx = (start + n) & (DENOISE_FFT_SIZE - 1);
            self.fft_re[n] = self.in_ring[ring_idx] * self.window[n];
            self.fft_im[n] = 0.0;
        }

        self.fft_in_place(false);

        if self.config.learn_mode {
            let count = self.noise_frames as f64;
            let next_count = count + 1.0;
            for k in 0..DENOISE_BINS {
                let re = self.fft_re[k];
                let im = self.fft_im[k];
                let power = (re * re + im * im).max(MIN_NOISE_PSD);
                self.noise_psd[k] = (self.noise_psd[k] * count + power) / next_count;
            }
            self.noise_frames = self.noise_frames.saturating_add(1);
            self.last_avg_gain = 1.0;
        } else if self.config.enabled && self.noise_frames > 0 {
            let reduction_floor = 10.0_f64.powf(-self.config.reduction_db / 20.0);
            let floor_gain = self
                .config
                .floor_gain
                .max(reduction_floor)
                .clamp(1.0e-4, 1.0);
            let alpha_dd = self.config.smoothing_alpha;
            let over_sub = self.config.over_subtraction;
            let mut gain_sum = 0.0;

            for k in 0..DENOISE_BINS {
                let re = self.fft_re[k];
                let im = self.fft_im[k];
                let power = re * re + im * im;
                let noise_floor = (over_sub * self.noise_psd[k]).max(MIN_NOISE_PSD);
                let gamma = (power / noise_floor).clamp(1.0e-6, MAX_SNR);
                let xi_prev = self.prev_gain[k] * self.prev_gain[k] * self.prev_gamma[k];
                let xi_inst = (gamma - 1.0).max(0.0);
                let xi = (alpha_dd * xi_prev + (1.0 - alpha_dd) * xi_inst).clamp(MIN_XI, MAX_SNR);
                let gain = ephraim_malah_gain(gamma, xi, floor_gain);

                self.prev_gain[k] = gain;
                self.prev_gamma[k] = gamma;
                gain_sum += gain;

                self.fft_re[k] *= gain;
                self.fft_im[k] *= gain;
                if k > 0 && k < HALF_FFT {
                    let mirror = DENOISE_FFT_SIZE - k;
                    self.fft_re[mirror] *= gain;
                    self.fft_im[mirror] *= gain;
                }
            }
            self.last_avg_gain = gain_sum / DENOISE_BINS as f64;
        } else {
            self.last_avg_gain = 1.0;
        }

        self.fft_in_place(true);

        let out_start = self.read_pos;
        for n in 0..DENOISE_FFT_SIZE {
            let ring_idx = (out_start + n) & (DENOISE_FFT_SIZE - 1);
            let syn = self.fft_re[n] * self.window[n] * OLA_NORM;
            let acc = self.ola_ring[ring_idx] + syn;
            let (clean, _) = flush_denormal_f64(if acc.is_finite() { acc } else { 0.0 });
            self.ola_ring[ring_idx] = clean;
        }
    }

    #[inline]
    pub fn process_sample(&mut self, input: f64) -> f64 {
        let (clean_in, _) = flush_denormal_f64(if input.is_finite() { input } else { 0.0 });
        if !self.config.enabled && !self.config.learn_mode {
            return clean_in;
        }

        let mask = DENOISE_FFT_SIZE - 1;
        self.in_ring[self.write_pos] = clean_in;
        self.write_pos = (self.write_pos + 1) & mask;

        let out_sample = self.ola_ring[self.read_pos];
        self.ola_ring[self.read_pos] = 0.0;
        self.read_pos = (self.read_pos + 1) & mask;

        self.hop_counter += 1;
        if self.hop_counter >= DENOISE_HOP_SIZE {
            self.hop_counter = 0;
            self.process_stft_frame();
        }

        let (clean_out, _) = flush_denormal_f64(if out_sample.is_finite() {
            out_sample
        } else {
            0.0
        });
        clean_out
    }

    pub fn process_slice(&mut self, samples: &mut [f64]) {
        for sample in samples.iter_mut() {
            *sample = self.process_sample(*sample);
        }
    }
}
