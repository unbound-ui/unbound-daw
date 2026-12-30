use core::f64::consts::PI;

use crate::multisample_voice_dsp::params::{SvfFilterMode, sanitize_f64};

#[derive(Debug, Clone, Copy, Default)]
pub struct SvfFilterCore {
    ic1eq: f64,
    ic2eq: f64,
}

impl SvfFilterCore {
    pub const fn new() -> Self {
        Self {
            ic1eq: 0.0,
            ic2eq: 0.0,
        }
    }

    pub fn reset(&mut self) {
        self.ic1eq = 0.0;
        self.ic2eq = 0.0;
    }

    #[inline]
    pub fn process(
        &mut self,
        input: f64,
        cutoff_hz: f64,
        resonance_q: f64,
        mode: SvfFilterMode,
        sample_rate_hz: f64,
    ) -> f64 {
        let x = sanitize_f64(input);
        if matches!(mode, SvfFilterMode::Bypass) {
            return x;
        }
        let sr = sample_rate_hz.max(1.0);
        let max_cutoff = (0.45 * sr).max(20.0);
        let fc = if cutoff_hz.is_finite() {
            cutoff_hz.clamp(20.0, max_cutoff)
        } else {
            max_cutoff
        };
        let q = if resonance_q.is_finite() {
            resonance_q.clamp(0.5, 18.0)
        } else {
            core::f64::consts::FRAC_1_SQRT_2
        };

        let g = (PI * fc / sr).tan();
        let k = 1.0 / q;
        let a1 = 1.0 / (1.0 + g * (g + k));
        let a2 = g * a1;
        let a3 = g * a2;

        let v3 = x - self.ic2eq;
        let v1 = a1 * self.ic1eq + a2 * v3;
        let v2 = self.ic2eq + a2 * self.ic1eq + a3 * v3;
        self.ic1eq = sanitize_f64(2.0 * v1 - self.ic1eq);
        self.ic2eq = sanitize_f64(2.0 * v2 - self.ic2eq);

        let out = match mode {
            SvfFilterMode::LowPass => v2,
            SvfFilterMode::BandPass => k * v1,
            SvfFilterMode::HighPass => x - k * v1 - v2,
            SvfFilterMode::Notch => x - k * v1,
            SvfFilterMode::Bypass => x,
        };
        sanitize_f64(out)
    }
}
