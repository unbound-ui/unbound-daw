use std::f64::consts::FRAC_PI_2;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PunchCrossfadeConfig {
    pub punch_in_frame: usize,
    pub punch_out_frame: usize,
    pub fade_in_frames: usize,
    pub fade_out_frames: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PunchCrossfadeProcessor {
    config: PunchCrossfadeConfig,
}

impl PunchCrossfadeProcessor {
    #[must_use]
    pub const fn new(config: PunchCrossfadeConfig) -> Self {
        Self { config }
    }

    #[must_use]
    pub const fn config(&self) -> PunchCrossfadeConfig {
        self.config
    }

    #[allow(clippy::too_many_arguments)]
    pub fn process_block(
        &self,
        start_frame: usize,
        existing_l: &[f32],
        existing_r: &[f32],
        punch_l: &[f32],
        punch_r: &[f32],
        out_l: &mut [f32],
        out_r: &mut [f32],
    ) {
        let len = out_l.len().min(out_r.len());
        let fade_in_start = self
            .config
            .punch_in_frame
            .saturating_sub(self.config.fade_in_frames);
        let fade_in_end = self.config.punch_in_frame;
        let fade_out_start = self.config.punch_out_frame;
        let fade_out_end = self
            .config
            .punch_out_frame
            .saturating_add(self.config.fade_out_frames);

        for i in 0..len {
            let frame = start_frame.saturating_add(i);
            let ex_l = existing_l.get(frame).copied().unwrap_or(0.0);
            let ex_r = existing_r.get(frame).copied().unwrap_or(0.0);
            let pu_l = punch_l.get(frame).copied().unwrap_or(0.0);
            let pu_r = punch_r.get(frame).copied().unwrap_or(0.0);

            let (g_ex, g_pu) = if frame < fade_in_start || frame >= fade_out_end {
                (1.0_f32, 0.0_f32)
            } else if frame < fade_in_end && self.config.fade_in_frames > 0 {
                let t = ((frame - fade_in_start) as f64) / (self.config.fade_in_frames as f64);
                let angle = t.clamp(0.0, 1.0) * FRAC_PI_2;
                (angle.cos() as f32, angle.sin() as f32)
            } else if frame >= fade_out_start && self.config.fade_out_frames > 0 {
                let t = ((frame - fade_out_start) as f64) / (self.config.fade_out_frames as f64);
                let angle = t.clamp(0.0, 1.0) * FRAC_PI_2;
                (angle.sin() as f32, angle.cos() as f32)
            } else {
                (0.0_f32, 1.0_f32)
            };

            let l = ex_l * g_ex + pu_l * g_pu;
            let r = ex_r * g_ex + pu_r * g_pu;
            out_l[i] = if l.is_finite() { l } else { 0.0 };
            out_r[i] = if r.is_finite() { r } else { 0.0 };
        }
    }
}
