use super::types::{
    AdrDspError, PreRollGateState, Q15_ONE, flush_denormal_f32, validate_sample_rate,
};

pub struct PreRollMuteEnvelope {
    gain: f32,
    target_gain: f32,
    step_per_sample: f32,
    muted: bool,
}

impl PreRollMuteEnvelope {
    pub fn new(sample_rate_hz: f32, ramp_ms: f32) -> Result<Self, AdrDspError> {
        let valid_sr = validate_sample_rate(sample_rate_hz)?;
        if !ramp_ms.is_finite() || ramp_ms < 0.0 {
            return Err(AdrDspError::InvalidDuration);
        }
        let ramp_samples = (f64::from(ramp_ms) * 0.001 * f64::from(valid_sr))
            .round()
            .max(1.0);
        let step_per_sample = (1.0 / ramp_samples) as f32;

        Ok(Self {
            gain: 1.0,
            target_gain: 1.0,
            step_per_sample,
            muted: false,
        })
    }

    pub fn set_muted(&mut self, muted: bool) {
        self.muted = muted;
        self.target_gain = if muted { 0.0 } else { 1.0 };
    }

    pub fn state(&self) -> PreRollGateState {
        let clamped = self.gain.clamp(0.0, 1.0);
        let q15 = (clamped * f32::from(Q15_ONE))
            .round()
            .clamp(0.0, f32::from(Q15_ONE)) as u16;
        PreRollGateState {
            active: self.muted || clamped < 1.0,
            duck_gain_q15: q15,
        }
    }

    pub fn reset(&mut self) {
        self.gain = 1.0;
        self.target_gain = 1.0;
        self.muted = false;
    }

    pub fn process_in_place(&mut self, buffer: &mut [f32]) {
        let step = self.step_per_sample;
        let target = self.target_gain;
        let mut gain = self.gain;

        for sample in buffer.iter_mut() {
            let delta = target - gain;
            if delta.abs() <= step {
                gain = target;
            } else if delta > 0.0 {
                gain += step;
            } else {
                gain -= step;
            }
            *sample = flush_denormal_f32(*sample * gain);
        }

        self.gain = gain.clamp(0.0, 1.0);
    }
}
