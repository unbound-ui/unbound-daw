use std::f64::consts::PI;

use super::types::RiaaCurveConstants;

impl RiaaCurveConstants {
    pub const STANDARD: Self = Self {
        tau1_us: 3180.0,
        tau2_us: 318.0,
        tau3_us: 75.0,
        ref_freq_hz: 1000.0,
    };

    fn de_emphasis_mag(&self, freq_hz: f64) -> Option<f64> {
        if !freq_hz.is_finite()
            || freq_hz <= 0.0
            || !self.tau1_us.is_finite()
            || !self.tau2_us.is_finite()
            || !self.tau3_us.is_finite()
            || self.tau1_us <= 0.0
            || self.tau2_us <= 0.0
            || self.tau3_us <= 0.0
        {
            return None;
        }
        let w = 2.0 * PI * freq_hz * 1.0e-6;
        let num = (1.0 + (w * self.tau2_us).powi(2)).sqrt();
        let den = (1.0 + (w * self.tau1_us).powi(2)).sqrt()
            * (1.0 + (w * self.tau3_us).powi(2)).sqrt();
        if den <= 0.0 || !num.is_finite() || !den.is_finite() {
            return None;
        }
        let mag = num / den;
        if mag > 0.0 && mag.is_finite() {
            Some(mag)
        } else {
            None
        }
    }

    pub fn de_emphasis_gain_db(&self, freq_hz: f64) -> f64 {
        let Some(mag) = self.de_emphasis_mag(freq_hz) else {
            return 0.0;
        };
        let Some(ref_mag) = self.de_emphasis_mag(self.ref_freq_hz) else {
            return 0.0;
        };
        20.0 * (mag / ref_mag).log10()
    }

    pub fn pre_emphasis_gain_db(&self, freq_hz: f64) -> f64 {
        let Some(mag) = self.de_emphasis_mag(freq_hz) else {
            return 0.0;
        };
        let Some(ref_mag) = self.de_emphasis_mag(self.ref_freq_hz) else {
            return 0.0;
        };
        20.0 * (ref_mag / mag).log10()
    }
}
