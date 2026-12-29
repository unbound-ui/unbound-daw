use std::f64::consts::PI;

use unbound_daw_dsp::{SILENCE_DBFS, linear_to_dbfs};

use crate::telemetry_fft::snapshot::MAX_FFT_BINS;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FftSize {
    Fft1024,
    Fft2048,
}

impl FftSize {
    pub const fn len(self) -> usize {
        match self {
            Self::Fft1024 => 1024,
            Self::Fft2048 => 2048,
        }
    }

    pub const fn is_empty(self) -> bool {
        false
    }

    pub const fn bin_count(self) -> usize {
        self.len() / 2 + 1
    }
}

pub(crate) struct FftSpectrumAnalyzer {
    fft_size: usize,
    bin_count: usize,
    bit_rev: Vec<usize>,
    twiddle_re: Vec<f64>,
    twiddle_im: Vec<f64>,
    hann_window: Vec<f64>,
    window_coherent_gain: f64,
    ring: Vec<f64>,
    write_pos: usize,
    work_re: Vec<f64>,
    work_im: Vec<f64>,
    smoothing_alpha: f32,
    peak_hold_decay_db_per_publish: f32,
    has_spectrum: bool,
    smoothed_dbfs: [f32; MAX_FFT_BINS],
    peak_hold_dbfs: [f32; MAX_FFT_BINS],
}

impl FftSpectrumAnalyzer {
    pub(crate) fn new(
        fft_size: FftSize,
        smoothing_alpha: f32,
        peak_hold_decay_db_per_sec: f32,
        publish_interval_sec: f32,
    ) -> Self {
        let n = fft_size.len();
        let bin_count = fft_size.bin_count();
        let log_n = n.trailing_zeros();

        let mut bit_rev = vec![0_usize; n];
        for (i, slot) in bit_rev.iter_mut().enumerate() {
            let mut x = i;
            let mut rev = 0_usize;
            for _ in 0..log_n {
                rev = (rev << 1) | (x & 1);
                x >>= 1;
            }
            *slot = rev;
        }

        let half_n = n / 2;
        let mut twiddle_re = vec![0.0_f64; half_n];
        let mut twiddle_im = vec![0.0_f64; half_n];
        for (k, (re, im)) in twiddle_re.iter_mut().zip(twiddle_im.iter_mut()).enumerate() {
            let angle = -2.0 * PI * (k as f64) / (n as f64);
            *re = angle.cos();
            *im = angle.sin();
        }

        let mut hann_window = vec![0.0_f64; n];
        let mut window_coherent_gain = 0.0_f64;
        for (i, slot) in hann_window.iter_mut().enumerate() {
            let w = 0.5 * (1.0 - (2.0 * PI * (i as f64) / (n as f64)).cos());
            *slot = w;
            window_coherent_gain += w;
        }

        let floor = SILENCE_DBFS as f32;
        Self {
            fft_size: n,
            bin_count,
            bit_rev,
            twiddle_re,
            twiddle_im,
            hann_window,
            window_coherent_gain: window_coherent_gain.max(1.0),
            ring: vec![0.0_f64; n],
            write_pos: 0,
            work_re: vec![0.0_f64; n],
            work_im: vec![0.0_f64; n],
            smoothing_alpha: smoothing_alpha.clamp(0.0, 0.9999),
            peak_hold_decay_db_per_publish: (peak_hold_decay_db_per_sec * publish_interval_sec)
                .max(0.0),
            has_spectrum: false,
            smoothed_dbfs: [floor; MAX_FFT_BINS],
            peak_hold_dbfs: [floor; MAX_FFT_BINS],
        }
    }

    #[inline]
    pub(crate) fn push_mono(&mut self, sample: f64) {
        self.ring[self.write_pos] = sample;
        self.write_pos += 1;
        if self.write_pos >= self.fft_size {
            self.write_pos = 0;
        }
    }

    pub(crate) fn compute_and_update(&mut self) {
        let n = self.fft_size;
        let first_len = n - self.write_pos;
        for i in 0..first_len {
            self.work_re[i] = self.ring[self.write_pos + i] * self.hann_window[i];
            self.work_im[i] = 0.0;
        }
        for i in 0..self.write_pos {
            let dst = first_len + i;
            self.work_re[dst] = self.ring[i] * self.hann_window[dst];
            self.work_im[dst] = 0.0;
        }

        for (i, &j) in self.bit_rev.iter().enumerate() {
            if i < j {
                self.work_re.swap(i, j);
                self.work_im.swap(i, j);
            }
        }

        let mut size = 2_usize;
        while size <= n {
            let half = size / 2;
            let step = n / size;
            let mut start = 0_usize;
            while start < n {
                for k in 0..half {
                    let tw = k * step;
                    let wr = self.twiddle_re[tw];
                    let wi = self.twiddle_im[tw];
                    let i0 = start + k;
                    let i1 = i0 + half;
                    let tr = wr * self.work_re[i1] - wi * self.work_im[i1];
                    let ti = wr * self.work_im[i1] + wi * self.work_re[i1];
                    let ur = self.work_re[i0];
                    let ui = self.work_im[i0];
                    self.work_re[i0] = ur + tr;
                    self.work_im[i0] = ui + ti;
                    self.work_re[i1] = ur - tr;
                    self.work_im[i1] = ui - ti;
                }
                start += size;
            }
            size *= 2;
        }

        let inv_gain = 1.0 / self.window_coherent_gain;
        let floor = SILENCE_DBFS as f32;
        let alpha = self.smoothing_alpha;
        let one_minus_alpha = 1.0 - alpha;
        let decay = self.peak_hold_decay_db_per_publish;
        let last_bin = self.bin_count - 1;

        for k in 0..self.bin_count {
            let re = self.work_re[k];
            let im = self.work_im[k];
            let mag = (re * re + im * im).sqrt();
            let scale = if k == 0 || k == last_bin {
                inv_gain
            } else {
                2.0 * inv_gain
            };
            let db = (linear_to_dbfs(mag * scale) as f32).max(floor);
            let smoothed = if self.has_spectrum && alpha > 0.0 {
                (alpha * self.smoothed_dbfs[k] + one_minus_alpha * db).max(floor)
            } else {
                db
            };
            self.smoothed_dbfs[k] = smoothed;

            let decayed_peak = if decay > 0.0 {
                (self.peak_hold_dbfs[k] - decay).max(floor)
            } else {
                self.peak_hold_dbfs[k]
            };
            self.peak_hold_dbfs[k] = decayed_peak.max(smoothed);
        }

        self.has_spectrum = true;
    }

    pub(crate) fn write_into_snapshot(
        &self,
        spectrum_out: &mut [f32; MAX_FFT_BINS],
        peak_hold_out: &mut [f32; MAX_FFT_BINS],
    ) {
        let count = self.bin_count.min(MAX_FFT_BINS);
        spectrum_out[..count].copy_from_slice(&self.smoothed_dbfs[..count]);
        peak_hold_out[..count].copy_from_slice(&self.peak_hold_dbfs[..count]);
    }

    pub(crate) fn reset_peak_hold(&mut self) {
        self.peak_hold_dbfs.fill(SILENCE_DBFS as f32);
    }

    pub(crate) fn reset_all(&mut self) {
        let floor = SILENCE_DBFS as f32;
        self.ring.fill(0.0);
        self.write_pos = 0;
        self.has_spectrum = false;
        self.smoothed_dbfs.fill(floor);
        self.peak_hold_dbfs.fill(floor);
    }
}
