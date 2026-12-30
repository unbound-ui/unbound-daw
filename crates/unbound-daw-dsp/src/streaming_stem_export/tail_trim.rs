use std::f64::consts::PI;

use unbound_daw_core::timebase::SampleRate;

use super::spec::TailTrimConfig;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TailTrimDecision {
    pub nominal_frames: u64,
    pub effective_end_frame: u64,
    pub fade_start_frame: u64,
    pub fade_frames: u64,
    pub extended_frames: u64,
    pub trimmed_frames: u64,
}

#[derive(Debug, Clone)]
pub struct TailTrimScanner {
    config: TailTrimConfig,
    nominal_frames: u64,
    max_total_frames: u64,
    threshold_linear: f64,
    silence_hold_frames: u64,
    fade_out_frames: u64,
    scanned_frames: u64,
    last_active_frame: Option<u64>,
    tail_silent_run: u64,
}

impl TailTrimScanner {
    pub fn new(config: TailTrimConfig, nominal_frames: u64, sample_rate: SampleRate) -> Self {
        let max_tail_frames = config.max_tail_frames(sample_rate);
        let threshold_linear = 10.0_f64.powf(config.threshold_dbfs / 20.0);
        Self {
            config,
            nominal_frames,
            max_total_frames: nominal_frames.saturating_add(max_tail_frames),
            threshold_linear,
            silence_hold_frames: config.silence_hold_frames(sample_rate),
            fade_out_frames: config.fade_out_frames(sample_rate),
            scanned_frames: 0,
            last_active_frame: None,
            tail_silent_run: 0,
        }
    }

    pub const fn max_total_frames(&self) -> u64 {
        self.max_total_frames
    }

    pub fn observe_chunk(&mut self, left: &[f32], right: &[f32]) {
        let frames = left.len().min(right.len());
        for i in 0..frames {
            let l = if left[i].is_finite() {
                f64::from(left[i]).abs()
            } else {
                0.0
            };
            let r = if right[i].is_finite() {
                f64::from(right[i]).abs()
            } else {
                0.0
            };
            let peak = l.max(r);
            let frame_idx = self.scanned_frames;
            if peak >= self.threshold_linear {
                self.last_active_frame = Some(frame_idx);
                if frame_idx >= self.nominal_frames {
                    self.tail_silent_run = 0;
                }
            } else if frame_idx >= self.nominal_frames {
                self.tail_silent_run = self.tail_silent_run.saturating_add(1);
            }
            self.scanned_frames = self.scanned_frames.saturating_add(1);
        }
    }

    pub const fn should_stop_tail_scan(&self) -> bool {
        if !self.config.enabled {
            return self.scanned_frames >= self.nominal_frames;
        }
        if self.scanned_frames >= self.max_total_frames {
            return true;
        }
        if self.scanned_frames < self.nominal_frames {
            return false;
        }
        self.tail_silent_run >= self.silence_hold_frames
    }

    pub fn finalize(&self) -> TailTrimDecision {
        if !self.config.enabled {
            return TailTrimDecision {
                nominal_frames: self.nominal_frames,
                effective_end_frame: self.nominal_frames,
                fade_start_frame: self.nominal_frames,
                fade_frames: 0,
                extended_frames: 0,
                trimmed_frames: 0,
            };
        }

        let Some(last_active) = self.last_active_frame else {
            return TailTrimDecision {
                nominal_frames: self.nominal_frames,
                effective_end_frame: 0,
                fade_start_frame: 0,
                fade_frames: 0,
                extended_frames: 0,
                trimmed_frames: self.nominal_frames,
            };
        };

        let last_active_end = last_active.saturating_add(1);
        let desired_end = last_active_end.saturating_add(self.fade_out_frames);
        let effective_end_frame = desired_end
            .min(self.max_total_frames)
            .min(self.scanned_frames);
        let fade_frames = self.fade_out_frames.min(effective_end_frame);
        let fade_start_frame = effective_end_frame.saturating_sub(fade_frames);
        let extended_frames = effective_end_frame.saturating_sub(self.nominal_frames);
        let trimmed_frames = self.nominal_frames.saturating_sub(effective_end_frame);

        TailTrimDecision {
            nominal_frames: self.nominal_frames,
            effective_end_frame,
            fade_start_frame,
            fade_frames,
            extended_frames,
            trimmed_frames,
        }
    }
}

pub fn apply_tail_fade_in_place(
    decision: TailTrimDecision,
    chunk_start_frame: u64,
    left: &mut [f32],
    right: &mut [f32],
) {
    if decision.fade_frames == 0 {
        return;
    }
    let frames = left.len().min(right.len());
    let chunk_end_frame = chunk_start_frame.saturating_add(frames as u64);
    if chunk_end_frame <= decision.fade_start_frame {
        return;
    }
    let fade_denom = decision.fade_frames as f64;
    for i in 0..frames {
        let frame_idx = chunk_start_frame.saturating_add(i as u64);
        if frame_idx >= decision.effective_end_frame {
            left[i] = 0.0;
            right[i] = 0.0;
        } else if frame_idx >= decision.fade_start_frame {
            let pos = frame_idx
                .saturating_sub(decision.fade_start_frame)
                .saturating_add(1);
            let t = ((pos as f64) / fade_denom).clamp(0.0, 1.0);
            let gain = (0.5 * (1.0 + (PI * t).cos())) as f32;
            left[i] *= gain;
            right[i] *= gain;
        }
    }
}
