use core::f32::consts::PI;

use super::config::{CardiopulmDspConfig, flush_state};

const BUTTERWORTH_Q: f32 = core::f32::consts::FRAC_1_SQRT_2;

#[derive(Debug, Clone, Copy)]
struct BiquadCoeffs {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
}

impl BiquadCoeffs {
    fn lowpass(sample_rate_hz: f32, cutoff_hz: f32, q: f32) -> Self {
        let omega = 2.0 * PI * (cutoff_hz / sample_rate_hz).clamp(1.0e-5, 0.49);
        let sin_w = omega.sin();
        let cos_w = omega.cos();
        let alpha = sin_w / (2.0 * q);
        let a0 = 1.0 + alpha;
        let inv_a0 = 1.0 / a0;
        let b1_raw = 1.0 - cos_w;
        Self {
            b0: (b1_raw * 0.5) * inv_a0,
            b1: b1_raw * inv_a0,
            b2: (b1_raw * 0.5) * inv_a0,
            a1: (-2.0 * cos_w) * inv_a0,
            a2: (1.0 - alpha) * inv_a0,
        }
    }

    fn highpass(sample_rate_hz: f32, cutoff_hz: f32, q: f32) -> Self {
        let omega = 2.0 * PI * (cutoff_hz / sample_rate_hz).clamp(1.0e-5, 0.49);
        let sin_w = omega.sin();
        let cos_w = omega.cos();
        let alpha = sin_w / (2.0 * q);
        let a0 = 1.0 + alpha;
        let inv_a0 = 1.0 / a0;
        let sum = 1.0 + cos_w;
        Self {
            b0: (sum * 0.5) * inv_a0,
            b1: (-sum) * inv_a0,
            b2: (sum * 0.5) * inv_a0,
            a1: (-2.0 * cos_w) * inv_a0,
            a2: (1.0 - alpha) * inv_a0,
        }
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct BiquadState {
    s0: f32,
    s1: f32,
}

impl BiquadState {
    #[inline]
    fn process(&mut self, coeffs: BiquadCoeffs, input: f32) -> f32 {
        let output = flush_state(coeffs.b0 * input + self.s0);
        self.s0 = flush_state(coeffs.b1 * input - coeffs.a1 * output + self.s1);
        self.s1 = flush_state(coeffs.b2 * input - coeffs.a2 * output);
        output
    }

    #[inline]
    fn reset(&mut self) {
        self.s0 = 0.0;
        self.s1 = 0.0;
    }

    #[inline]
    fn as_pair(self) -> [f32; 2] {
        [self.s0, self.s1]
    }
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct BandOutputs {
    pub(crate) cardiac: f32,
    pub(crate) murmur: f32,
    pub(crate) lung: f32,
}

pub(crate) struct AuscultationFilterbank {
    cardiac_hp_coeffs: BiquadCoeffs,
    cardiac_lp_coeffs: BiquadCoeffs,
    murmur_hp_coeffs: BiquadCoeffs,
    murmur_lp_coeffs: BiquadCoeffs,
    lung_hp_coeffs: BiquadCoeffs,
    lung_lp_coeffs: BiquadCoeffs,
    cardiac_hp_state: BiquadState,
    cardiac_lp_state: BiquadState,
    murmur_hp_state: BiquadState,
    murmur_lp_state: BiquadState,
    lung_hp_state: BiquadState,
    lung_lp_state: BiquadState,
}

impl AuscultationFilterbank {
    pub(crate) fn new(config: CardiopulmDspConfig) -> Self {
        let fs = config.sample_rate_hz;
        Self {
            cardiac_hp_coeffs: BiquadCoeffs::highpass(
                fs,
                config.cardiac_band_low_hz,
                BUTTERWORTH_Q,
            ),
            cardiac_lp_coeffs: BiquadCoeffs::lowpass(
                fs,
                config.cardiac_band_high_hz,
                BUTTERWORTH_Q,
            ),
            murmur_hp_coeffs: BiquadCoeffs::highpass(
                fs,
                config.cardiac_band_high_hz,
                BUTTERWORTH_Q,
            ),
            murmur_lp_coeffs: BiquadCoeffs::lowpass(fs, config.murmur_band_high_hz, BUTTERWORTH_Q),
            lung_hp_coeffs: BiquadCoeffs::highpass(fs, config.lung_band_low_hz, BUTTERWORTH_Q),
            lung_lp_coeffs: BiquadCoeffs::lowpass(fs, config.lung_band_high_hz, BUTTERWORTH_Q),
            cardiac_hp_state: BiquadState::default(),
            cardiac_lp_state: BiquadState::default(),
            murmur_hp_state: BiquadState::default(),
            murmur_lp_state: BiquadState::default(),
            lung_hp_state: BiquadState::default(),
            lung_lp_state: BiquadState::default(),
        }
    }

    pub(crate) fn reset(&mut self) {
        self.cardiac_hp_state.reset();
        self.cardiac_lp_state.reset();
        self.murmur_hp_state.reset();
        self.murmur_lp_state.reset();
        self.lung_hp_state.reset();
        self.lung_lp_state.reset();
    }

    #[inline]
    pub(crate) fn process_sample(&mut self, input: f32) -> BandOutputs {
        let cardiac_hp = self.cardiac_hp_state.process(self.cardiac_hp_coeffs, input);
        let cardiac = self
            .cardiac_lp_state
            .process(self.cardiac_lp_coeffs, cardiac_hp);

        let murmur_hp = self.murmur_hp_state.process(self.murmur_hp_coeffs, input);
        let murmur = self
            .murmur_lp_state
            .process(self.murmur_lp_coeffs, murmur_hp);

        let lung_hp = self.lung_hp_state.process(self.lung_hp_coeffs, input);
        let lung = self.lung_lp_state.process(self.lung_lp_coeffs, lung_hp);

        BandOutputs {
            cardiac,
            murmur,
            lung,
        }
    }

    #[inline]
    pub(crate) fn cardiac_hp_pair(&self) -> [f32; 2] {
        self.cardiac_hp_state.as_pair()
    }

    #[inline]
    pub(crate) fn cardiac_lp_pair(&self) -> [f32; 2] {
        self.cardiac_lp_state.as_pair()
    }

    #[inline]
    pub(crate) fn murmur_pair(&self) -> [f32; 2] {
        self.murmur_lp_state.as_pair()
    }

    #[inline]
    pub(crate) fn lung_pair(&self) -> [f32; 2] {
        self.lung_lp_state.as_pair()
    }
}
