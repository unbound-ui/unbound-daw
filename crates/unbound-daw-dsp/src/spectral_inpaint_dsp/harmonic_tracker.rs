use std::f64::consts::PI;

pub const MAX_HARMONIC_PARTIALS: usize = 16;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HarmonicFilterMode {
    All,
    OddOnly,
    EvenOnly,
}

#[derive(Debug, Clone)]
pub struct HarmonicCombTracker {
    sample_rate_hz: f64,
    fft_size: usize,
    f0_hz: f64,
    cent_tolerance: f64,
    smoothing: f64,
    filter_mode: HarmonicFilterMode,
    max_partials: usize,
    feather_bins: f64,
}

impl HarmonicCombTracker {
    pub fn new(sample_rate_hz: f64, fft_size: usize, initial_f0_hz: f64) -> Self {
        let sr = sample_rate_hz.max(1000.0);
        let size = fft_size.max(64);
        let nyquist = 0.5 * sr;
        let f0 = initial_f0_hz.clamp(20.0, nyquist * 0.5);
        Self {
            sample_rate_hz: sr,
            fft_size: size,
            f0_hz: f0,
            cent_tolerance: 250.0,
            smoothing: 0.0,
            filter_mode: HarmonicFilterMode::All,
            max_partials: MAX_HARMONIC_PARTIALS,
            feather_bins: 2.0,
        }
    }

    pub fn with_cent_tolerance(mut self, cents: f64) -> Self {
        self.cent_tolerance = cents.clamp(1.0, 1200.0);
        self
    }

    pub fn with_smoothing(mut self, smoothing: f64) -> Self {
        self.smoothing = smoothing.clamp(0.0, 0.99);
        self
    }

    pub fn with_filter_mode(mut self, mode: HarmonicFilterMode) -> Self {
        self.filter_mode = mode;
        self
    }

    pub fn with_max_partials(mut self, max_partials: usize) -> Self {
        self.max_partials = max_partials.clamp(1, MAX_HARMONIC_PARTIALS);
        self
    }

    pub fn with_feather_bins(mut self, feather_bins: f64) -> Self {
        self.feather_bins = feather_bins.clamp(0.5, 16.0);
        self
    }

    pub fn configure(&mut self, sample_rate_hz: f64, fft_size: usize) {
        self.sample_rate_hz = sample_rate_hz.max(1000.0);
        self.fft_size = fft_size.max(64);
    }

    pub fn set_f0_hz(&mut self, f0_hz: f64) {
        let nyquist = 0.5 * self.sample_rate_hz;
        self.f0_hz = f0_hz.clamp(20.0, nyquist * 0.5);
    }

    pub fn current_f0_hz(&self) -> f64 {
        self.f0_hz
    }

    pub fn track_frame(&mut self, mag_spectrum: &[f64]) -> f64 {
        let bins = (self.fft_size / 2 + 1).min(mag_spectrum.len());
        if bins < 3 {
            return self.f0_hz;
        }

        let bin_hz = self.sample_rate_hz / (self.fft_size as f64);
        let ratio = 2.0_f64.powf(self.cent_tolerance / 1200.0);
        let f_min = (self.f0_hz / ratio).max(bin_hz);
        let f_max = (self.f0_hz * ratio).min(0.5 * self.sample_rate_hz - bin_hz);

        let min_bin = (f_min / bin_hz).floor().max(1.0) as usize;
        let max_bin = (f_max / bin_hz).ceil().min((bins - 2) as f64) as usize;
        if min_bin > max_bin {
            return self.f0_hz;
        }

        let mut peak_bin = min_bin;
        let mut peak_mag = mag_spectrum[min_bin];
        let mut k = min_bin + 1;
        while k <= max_bin {
            if mag_spectrum[k] > peak_mag {
                peak_mag = mag_spectrum[k];
                peak_bin = k;
            }
            k += 1;
        }

        if peak_mag <= 1e-12 {
            return self.f0_hz;
        }

        let alpha = mag_spectrum[peak_bin - 1];
        let beta = mag_spectrum[peak_bin];
        let gamma = mag_spectrum[peak_bin + 1];
        let denom = alpha - 2.0 * beta + gamma;
        let delta = if denom.abs() > 1e-15 {
            (0.5 * (alpha - gamma) / denom).clamp(-0.5, 0.5)
        } else {
            0.0
        };

        let est_f0 = (peak_bin as f64 + delta) * bin_hz;
        if est_f0.is_finite() && est_f0 >= 20.0 {
            self.f0_hz = self.f0_hz * self.smoothing + est_f0 * (1.0 - self.smoothing);
        }
        self.f0_hz
    }

    pub fn generate_comb_mask(&self, out_mask: &mut [f32]) {
        out_mask.fill(0.0);
        if out_mask.is_empty() || self.f0_hz <= 0.0 {
            return;
        }

        let bin_hz = self.sample_rate_hz / (self.fft_size as f64);
        let nyquist = 0.5 * self.sample_rate_hz;
        let half_width = self.feather_bins.max(0.5);
        let last_bin = out_mask.len() - 1;
        let partial_limit = self.max_partials.min(MAX_HARMONIC_PARTIALS);

        let mut partial = 1_usize;
        while partial <= partial_limit {
            let include = match self.filter_mode {
                HarmonicFilterMode::All => true,
                HarmonicFilterMode::OddOnly => partial % 2 == 1,
                HarmonicFilterMode::EvenOnly => partial.is_multiple_of(2),
            };
            if include {
                let center_freq = self.f0_hz * (partial as f64);
                if center_freq >= nyquist {
                    break;
                }
                let center_bin = center_freq / bin_hz;
                let lo = (center_bin - half_width).floor().max(0.0) as usize;
                let hi = (center_bin + half_width).ceil().min(last_bin as f64) as usize;
                let mut k = lo;
                while k <= hi {
                    let dist = (k as f64 - center_bin).abs();
                    if dist <= half_width {
                        let w = 0.5 * (1.0 + (PI * dist / half_width).cos());
                        let wf = w as f32;
                        if wf > out_mask[k] {
                            out_mask[k] = wf;
                        }
                    }
                    k += 1;
                }
            }
            partial += 1;
        }
    }
}
