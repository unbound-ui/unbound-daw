use super::config::{CRYO_DENORMAL_FLOOR, CRYO_SPECTRUM_BINS, CryoRtDspConfig};

#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct BiquadCoeffs {
    pub b0: f32,
    pub b1: f32,
    pub b2: f32,
    pub a1: f32,
    pub a2: f32,
}

impl BiquadCoeffs {
    pub(crate) fn bandpass_range(sample_rate_hz: f32, low_hz: f32, high_hz: f32) -> Self {
        let low = (low_hz as f64).max(0.25);
        let high = (high_hz as f64).max(low + 0.5);
        let center = (low * high).sqrt();
        let bw = (high - low).max(0.25);
        let q = (center / bw).clamp(0.35, 16.0);
        Self::bandpass_center_q(sample_rate_hz, center as f32, q as f32)
    }

    pub(crate) fn bandpass_center_q(sample_rate_hz: f32, center_hz: f32, q: f32) -> Self {
        let fs = sample_rate_hz as f64;
        let nyquist = fs * 0.5;
        let fc = (center_hz as f64).clamp(0.25, nyquist * 0.96);
        let q_clamped = (q as f64).clamp(0.35, 24.0);
        let omega = core::f64::consts::TAU * fc / fs;
        let sin_w = omega.sin();
        let cos_w = omega.cos();
        let alpha = sin_w / (2.0 * q_clamped);
        let a0 = 1.0 + alpha;
        let inv_a0 = 1.0 / a0;
        Self {
            b0: (alpha * inv_a0) as f32,
            b1: 0.0,
            b2: (-alpha * inv_a0) as f32,
            a1: (-2.0 * cos_w * inv_a0) as f32,
            a2: ((1.0 - alpha) * inv_a0) as f32,
        }
    }

    pub(crate) fn process_sample(&self, state: &mut [f32; 4], x: f32) -> f32 {
        let y = self.b0 * x + self.b1 * state[0] + self.b2 * state[1]
            - self.a1 * state[2]
            - self.a2 * state[3];
        let y_clean = flush_denormal(y);
        state[1] = state[0];
        state[0] = flush_denormal(x);
        state[3] = state[2];
        state[2] = y_clean;
        y_clean
    }
}

pub(crate) fn sanitize_sample(sample: f32) -> (f32, bool) {
    if !sample.is_finite() {
        return (0.0, true);
    }
    if sample != 0.0 && sample.abs() < CRYO_DENORMAL_FLOOR {
        return (0.0, true);
    }
    (sample, false)
}

pub(crate) fn flush_denormal(value: f32) -> f32 {
    if !value.is_finite() || value.abs() < CRYO_DENORMAL_FLOOR {
        0.0
    } else {
        value
    }
}

pub(crate) struct CryoFilterbankCoeffs {
    pub calving: BiquadCoeffs,
    pub tremor: BiquadCoeffs,
    pub icequake: BiquadCoeffs,
    pub permafrost: BiquadCoeffs,
    pub spectrum: [BiquadCoeffs; CRYO_SPECTRUM_BINS],
    pub spectrum_centers_hz: [f32; CRYO_SPECTRUM_BINS],
}

impl CryoFilterbankCoeffs {
    pub(crate) fn from_config(config: &CryoRtDspConfig) -> Self {
        let calving = BiquadCoeffs::bandpass_range(
            config.sample_rate_hz,
            config.calving_band_low_hz,
            config.calving_band_high_hz,
        );
        let tremor_low = (config.calving_band_low_hz * 1.5).min(config.calving_band_high_hz * 0.9);
        let tremor_high =
            (config.calving_band_high_hz * 1.2).min(config.icequake_band_high_hz * 0.95);
        let tremor = BiquadCoeffs::bandpass_range(config.sample_rate_hz, tremor_low, tremor_high);
        let icequake = BiquadCoeffs::bandpass_range(
            config.sample_rate_hz,
            config.calving_band_high_hz,
            config.icequake_band_high_hz,
        );
        let permafrost = BiquadCoeffs::bandpass_range(
            config.sample_rate_hz,
            config.icequake_band_high_hz,
            config.permafrost_ae_high_hz,
        );

        let f_min = config.calving_band_low_hz as f64;
        let f_max = config.permafrost_ae_high_hz as f64;
        let denom = (CRYO_SPECTRUM_BINS - 1) as f64;
        let ratio = (f_max / f_min).powf(1.0 / denom);

        let mut spectrum = [BiquadCoeffs::default(); CRYO_SPECTRUM_BINS];
        let mut spectrum_centers_hz = [0.0_f32; CRYO_SPECTRUM_BINS];
        for k in 0..CRYO_SPECTRUM_BINS {
            let fc = (f_min * ratio.powi(k as i32)) as f32;
            spectrum_centers_hz[k] = fc;
            spectrum[k] = BiquadCoeffs::bandpass_center_q(config.sample_rate_hz, fc, 4.0);
        }

        Self {
            calving,
            tremor,
            icequake,
            permafrost,
            spectrum,
            spectrum_centers_hz,
        }
    }
}
