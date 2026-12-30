use super::{db_to_linear, flush_denormal_f32, sanitize_sample_rate};

const SMOOTH_TIME_SEC: f32 = 0.002;

#[derive(Debug, Clone)]
pub struct DemoGuardInjector {
    phase: f32,
    phase_inc: f32,
    beep_gain: f32,
    current_mask_gain: f32,
    current_beep_env: f32,
    smooth_coeff: f32,
}

impl DemoGuardInjector {
    pub fn new(sample_rate_hz: f32, beep_freq_hz: f32, level_dbfs: f32) -> Self {
        let sr = sanitize_sample_rate(sample_rate_hz);
        let freq = if beep_freq_hz.is_finite() {
            beep_freq_hz.clamp(20.0, sr * 0.45)
        } else {
            1_000.0
        };
        let level = if level_dbfs.is_finite() {
            level_dbfs.clamp(-96.0, 0.0)
        } else {
            -18.0
        };
        let smooth_coeff = 1.0 - (-1.0 / (SMOOTH_TIME_SEC * sr)).exp();

        Self {
            phase: 0.0,
            phase_inc: freq / sr,
            beep_gain: db_to_linear(level),
            current_mask_gain: 1.0,
            current_beep_env: 0.0,
            smooth_coeff: smooth_coeff.clamp(1.0e-5, 1.0),
        }
    }

    pub fn apply_guard_block(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
        gain_mask: f32,
        beep_active: bool,
    ) {
        let frames = left.len().min(right.len());
        if frames == 0 {
            return;
        }

        let target_mask = if gain_mask.is_finite() {
            gain_mask.clamp(0.0, 1.0)
        } else {
            1.0
        };
        let target_beep = if beep_active { 1.0_f32 } else { 0.0_f32 };

        for i in 0..frames {
            self.current_mask_gain += (target_mask - self.current_mask_gain) * self.smooth_coeff;
            self.current_beep_env += (target_beep - self.current_beep_env) * self.smooth_coeff;

            let beep_sample = (self.phase * core::f32::consts::TAU).sin()
                * self.beep_gain
                * self.current_beep_env;
            self.phase += self.phase_inc;
            if self.phase >= 1.0 {
                self.phase -= 1.0;
            }

            let in_l = flush_denormal_f32(left[i]);
            let in_r = flush_denormal_f32(right[i]);
            left[i] = flush_denormal_f32(in_l * self.current_mask_gain + beep_sample);
            right[i] = flush_denormal_f32(in_r * self.current_mask_gain + beep_sample);
        }
    }
}
