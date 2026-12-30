use core::f64::consts::FRAC_1_SQRT_2;
use core::f64::consts::PI;

pub(crate) const DENORMAL_FLOOR: f32 = 1.0e-20;
pub(crate) const MIN_DB_LINEAR: f32 = 1.0e-6;

#[inline]
pub(crate) fn sanitize_finite(value: f32, fallback: f32) -> f32 {
    if value.is_finite() { value } else { fallback }
}

#[inline]
pub(crate) fn flush_denormal(value: f32) -> f32 {
    if value.abs() < DENORMAL_FLOOR || !value.is_finite() {
        0.0
    } else {
        value
    }
}

#[inline]
pub(crate) fn linear_to_db(gain_linear: f32) -> f32 {
    let clamped = sanitize_finite(gain_linear, 1.0).max(MIN_DB_LINEAR);
    20.0 * clamped.log10()
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct BiquadCoeffs {
    pub(crate) b0: f32,
    pub(crate) b1: f32,
    pub(crate) b2: f32,
    pub(crate) a1: f32,
    pub(crate) a2: f32,
}

impl BiquadCoeffs {
    pub(crate) fn butterworth_lowpass(sample_rate_hz: f32, cutoff_hz: f32) -> Self {
        let fs = f64::from(sample_rate_hz).max(1.0);
        let fc = f64::from(cutoff_hz).clamp(10.0, fs * 0.45);
        let omega = 2.0 * PI * fc / fs;
        let sin_w = omega.sin();
        let cos_w = omega.cos();
        let alpha = sin_w / (2.0 * FRAC_1_SQRT_2);
        let a0 = 1.0 + alpha;
        let inv_a0 = 1.0 / a0;
        let b1 = (1.0 - cos_w) * inv_a0;
        let b0 = b1 * 0.5;
        let b2 = b0;
        let a1 = (-2.0 * cos_w) * inv_a0;
        let a2 = (1.0 - alpha) * inv_a0;
        Self {
            b0: b0 as f32,
            b1: b1 as f32,
            b2: b2 as f32,
            a1: a1 as f32,
            a2: a2 as f32,
        }
    }

    pub(crate) fn butterworth_highpass(sample_rate_hz: f32, cutoff_hz: f32) -> Self {
        let fs = f64::from(sample_rate_hz).max(1.0);
        let fc = f64::from(cutoff_hz).clamp(10.0, fs * 0.45);
        let omega = 2.0 * PI * fc / fs;
        let sin_w = omega.sin();
        let cos_w = omega.cos();
        let alpha = sin_w / (2.0 * FRAC_1_SQRT_2);
        let a0 = 1.0 + alpha;
        let inv_a0 = 1.0 / a0;
        let b0 = ((1.0 + cos_w) * 0.5) * inv_a0;
        let b1 = (-(1.0 + cos_w)) * inv_a0;
        let b2 = b0;
        let a1 = (-2.0 * cos_w) * inv_a0;
        let a2 = (1.0 - alpha) * inv_a0;
        Self {
            b0: b0 as f32,
            b1: b1 as f32,
            b2: b2 as f32,
            a1: a1 as f32,
            a2: a2 as f32,
        }
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct BiquadState {
    z1: f32,
    z2: f32,
}

impl BiquadState {
    #[inline]
    pub(crate) fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    #[inline]
    pub(crate) fn process(&mut self, input: f32, c: BiquadCoeffs) -> f32 {
        let x = sanitize_finite(input, 0.0);
        let out = c.b0 * x + self.z1;
        let z1 = c.b1 * x - c.a1 * out + self.z2;
        let z2 = c.b2 * x - c.a2 * out;
        self.z1 = flush_denormal(z1);
        self.z2 = flush_denormal(z2);
        flush_denormal(out)
    }
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct ThreeBandLr4Filter {
    low_lp_coeffs: BiquadCoeffs,
    low_hp_coeffs: BiquadCoeffs,
    high_lp_coeffs: BiquadCoeffs,
    high_hp_coeffs: BiquadCoeffs,
    low_lp1: BiquadState,
    low_lp2: BiquadState,
    low_hp1: BiquadState,
    low_hp2: BiquadState,
    align_lp1: BiquadState,
    align_lp2: BiquadState,
    align_hp1: BiquadState,
    align_hp2: BiquadState,
    high_lp1: BiquadState,
    high_lp2: BiquadState,
    high_hp1: BiquadState,
    high_hp2: BiquadState,
}

impl ThreeBandLr4Filter {
    pub(crate) fn new(sample_rate_hz: f32, low_split_hz: f32, high_split_hz: f32) -> Self {
        let low_hz = low_split_hz.clamp(20.0, sample_rate_hz * 0.42);
        let high_hz = high_split_hz.clamp(low_hz + 20.0, sample_rate_hz * 0.45);
        Self {
            low_lp_coeffs: BiquadCoeffs::butterworth_lowpass(sample_rate_hz, low_hz),
            low_hp_coeffs: BiquadCoeffs::butterworth_highpass(sample_rate_hz, low_hz),
            high_lp_coeffs: BiquadCoeffs::butterworth_lowpass(sample_rate_hz, high_hz),
            high_hp_coeffs: BiquadCoeffs::butterworth_highpass(sample_rate_hz, high_hz),
            low_lp1: BiquadState::default(),
            low_lp2: BiquadState::default(),
            low_hp1: BiquadState::default(),
            low_hp2: BiquadState::default(),
            align_lp1: BiquadState::default(),
            align_lp2: BiquadState::default(),
            align_hp1: BiquadState::default(),
            align_hp2: BiquadState::default(),
            high_lp1: BiquadState::default(),
            high_lp2: BiquadState::default(),
            high_hp1: BiquadState::default(),
            high_hp2: BiquadState::default(),
        }
    }

    pub(crate) fn reset(&mut self) {
        self.low_lp1.reset();
        self.low_lp2.reset();
        self.low_hp1.reset();
        self.low_hp2.reset();
        self.align_lp1.reset();
        self.align_lp2.reset();
        self.align_hp1.reset();
        self.align_hp2.reset();
        self.high_lp1.reset();
        self.high_lp2.reset();
        self.high_hp1.reset();
        self.high_hp2.reset();
    }

    #[inline]
    pub(crate) fn process(
        &mut self,
        input: f32,
        low_gain: f32,
        mid_gain: f32,
        high_gain: f32,
    ) -> f32 {
        let low_raw = self.low_lp2.process(
            self.low_lp1.process(input, self.low_lp_coeffs),
            self.low_lp_coeffs,
        );
        let mid_high = self.low_hp2.process(
            self.low_hp1.process(input, self.low_hp_coeffs),
            self.low_hp_coeffs,
        );

        let align_lp = self.align_lp2.process(
            self.align_lp1.process(low_raw, self.high_lp_coeffs),
            self.high_lp_coeffs,
        );
        let align_hp = self.align_hp2.process(
            self.align_hp1.process(low_raw, self.high_hp_coeffs),
            self.high_hp_coeffs,
        );
        let low_aligned = align_lp + align_hp;

        let mid = self.high_lp2.process(
            self.high_lp1.process(mid_high, self.high_lp_coeffs),
            self.high_lp_coeffs,
        );
        let high = self.high_hp2.process(
            self.high_hp1.process(mid_high, self.high_hp_coeffs),
            self.high_hp_coeffs,
        );

        flush_denormal(low_aligned * low_gain + mid * mid_gain + high * high_gain)
    }
}
