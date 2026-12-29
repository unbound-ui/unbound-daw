use std::f64::consts::{FRAC_1_SQRT_2, FRAC_PI_4};

use super::params::GranularWindowKind;
use super::source::GranularSourceBuffer;
use super::window::evaluate_window;

pub const MAX_GRAINS: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GrainCursorSnapshot {
    pub normalized_position: f32,
    pub life_progress: f32,
    pub pan: f32,
    pub reversed: bool,
}

impl GrainCursorSnapshot {
    pub const fn empty() -> Self {
        Self {
            normalized_position: 0.0,
            life_progress: 0.0,
            pan: 0.0,
            reversed: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GranularCloudSnapshot {
    pub cursors: [GrainCursorSnapshot; MAX_GRAINS],
    pub active_count: usize,
    pub playhead_position: f32,
    pub frozen: bool,
}

impl GranularCloudSnapshot {
    pub const fn empty() -> Self {
        Self {
            cursors: [GrainCursorSnapshot::empty(); MAX_GRAINS],
            active_count: 0,
            playhead_position: 0.0,
            frozen: false,
        }
    }

    pub fn active_cursors(&self) -> &[GrainCursorSnapshot] {
        &self.cursors[..self.active_count.min(MAX_GRAINS)]
    }
}

#[derive(Debug, Clone, Copy)]
pub(super) struct GrainSlot {
    pub active: bool,
    pub voice_index: usize,
    pub read_pos_frames: f64,
    pub read_step_frames: f64,
    pub age_frames: usize,
    pub duration_frames: usize,
    pub pan: f64,
    pub pan_gain_l: f64,
    pub pan_gain_r: f64,
    pub amplitude: f64,
    pub window_kind: GranularWindowKind,
    pub reversed: bool,
}

impl GrainSlot {
    pub const fn idle() -> Self {
        Self {
            active: false,
            voice_index: 0,
            read_pos_frames: 0.0,
            read_step_frames: 1.0,
            age_frames: 0,
            duration_frames: 1,
            pan: 0.0,
            pan_gain_l: FRAC_1_SQRT_2,
            pan_gain_r: FRAC_1_SQRT_2,
            amplitude: 0.0,
            window_kind: GranularWindowKind::Hann,
            reversed: false,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub(super) struct GrainSpawnSpec {
    pub voice_index: usize,
    pub start_pos_frames: f64,
    pub step_frames: f64,
    pub duration_frames: usize,
    pub pan: f64,
    pub amplitude: f64,
    pub window_kind: GranularWindowKind,
    pub reversed: bool,
}

#[derive(Debug, Clone)]
pub(super) struct GrainPool {
    slots: [GrainSlot; MAX_GRAINS],
}

impl GrainPool {
    pub const fn new() -> Self {
        Self {
            slots: [GrainSlot::idle(); MAX_GRAINS],
        }
    }

    pub fn clear(&mut self) {
        for slot in &mut self.slots {
            *slot = GrainSlot::idle();
        }
    }

    pub fn active_count(&self) -> usize {
        self.slots.iter().filter(|s| s.active).count()
    }

    pub fn spawn(&mut self, spec: GrainSpawnSpec) -> bool {
        let mut target_idx = None;
        for (idx, slot) in self.slots.iter().enumerate() {
            if !slot.active {
                target_idx = Some(idx);
                break;
            }
        }
        let Some(idx) = target_idx else {
            return false;
        };

        let clamped_pan = spec.pan.clamp(-1.0, 1.0);
        let angle = (clamped_pan + 1.0) * FRAC_PI_4;
        let duration = spec.duration_frames.max(16);
        let signed_step = if spec.reversed {
            -spec.step_frames.abs()
        } else {
            spec.step_frames.abs()
        };

        self.slots[idx] = GrainSlot {
            active: true,
            voice_index: spec.voice_index,
            read_pos_frames: spec.start_pos_frames,
            read_step_frames: signed_step,
            age_frames: 0,
            duration_frames: duration,
            pan: clamped_pan,
            pan_gain_l: angle.cos(),
            pan_gain_r: angle.sin(),
            amplitude: spec.amplitude,
            window_kind: spec.window_kind,
            reversed: spec.reversed,
        };
        true
    }

    #[inline]
    pub fn render_sample(
        &mut self,
        source: &GranularSourceBuffer,
        voice_gains: &[f64],
        stereo_width: f64,
    ) -> (f64, f64) {
        let mut sum_l = 0.0;
        let mut sum_r = 0.0;
        let src_len = source.frame_count() as f64;
        if src_len <= 0.0 {
            return (0.0, 0.0);
        }

        for slot in &mut self.slots {
            if !slot.active {
                continue;
            }
            if slot.age_frames >= slot.duration_frames {
                slot.active = false;
                continue;
            }

            let voice_gain = voice_gains.get(slot.voice_index).copied().unwrap_or(0.0);
            let denom = (slot.duration_frames.saturating_sub(1)).max(1) as f64;
            let phase = (slot.age_frames as f64) / denom;
            let win = evaluate_window(slot.window_kind, phase);

            if win > 0.0 && voice_gain > 0.0 {
                let (src_l, src_r) = source.sample_hermite_stereo(slot.read_pos_frames);
                let mid = 0.5 * (src_l + src_r);
                let side = 0.5 * (src_l - src_r) * stereo_width;
                let shaped_l = mid + side;
                let shaped_r = mid - side;
                let env_amp = win * slot.amplitude * voice_gain;
                sum_l += shaped_l * slot.pan_gain_l * env_amp;
                sum_r += shaped_r * slot.pan_gain_r * env_amp;
            }

            slot.read_pos_frames =
                (slot.read_pos_frames + slot.read_step_frames).rem_euclid(src_len);
            slot.age_frames += 1;
            if slot.age_frames >= slot.duration_frames {
                slot.active = false;
            }
        }

        (sum_l, sum_r)
    }

    pub fn fill_snapshot(
        &self,
        src_frame_count: usize,
        playhead_position: f64,
        frozen: bool,
        out: &mut GranularCloudSnapshot,
    ) {
        let inv_len = if src_frame_count > 0 {
            1.0 / (src_frame_count as f64)
        } else {
            0.0
        };
        let mut count = 0;
        for slot in &self.slots {
            if !slot.active {
                continue;
            }
            let norm_pos = (slot.read_pos_frames * inv_len).clamp(0.0, 1.0) as f32;
            let progress = ((slot.age_frames as f64) / (slot.duration_frames.max(1) as f64))
                .clamp(0.0, 1.0) as f32;
            out.cursors[count] = GrainCursorSnapshot {
                normalized_position: norm_pos,
                life_progress: progress,
                pan: slot.pan as f32,
                reversed: slot.reversed,
            };
            count += 1;
        }
        out.active_count = count;
        out.playhead_position = playhead_position.clamp(0.0, 1.0) as f32;
        out.frozen = frozen;
    }
}
