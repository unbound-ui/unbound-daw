use crate::polyrhythm_midi_gen_dsp::compiled_table::{
    CompiledLane, CompiledStep, MAX_LANES, MAX_STEPS,
};
use crate::polyrhythm_midi_gen_dsp::telemetry::{
    sanitize_bpm, sanitize_sample_rate, sanitize_unit_f32,
};
use crate::smoother::flush_denormal;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LaneClockState {
    pub next_step_index: u64,
    pub current_step: u8,
    pub normalized_phase: f32,
}

impl Default for LaneClockState {
    fn default() -> Self {
        Self {
            next_step_index: 0,
            current_step: 0,
            normalized_phase: 0.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StepTriggerCandidate {
    pub lane_index: u8,
    pub step_index: u64,
    pub trigger_frame: u64,
    pub step_frames: f64,
    pub step: CompiledStep,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PolyrhythmClockEngine {
    sample_rate_hz: f64,
    bpm: f64,
    anchor_frame: u64,
    anchor_beats: f64,
    current_frame: u64,
    lanes: [LaneClockState; MAX_LANES],
}

impl PolyrhythmClockEngine {
    pub fn new(sample_rate_hz: f64, bpm: f64) -> Self {
        Self {
            sample_rate_hz: sanitize_sample_rate(sample_rate_hz),
            bpm: sanitize_bpm(bpm),
            anchor_frame: 0,
            anchor_beats: 0.0,
            current_frame: 0,
            lanes: [LaneClockState::default(); MAX_LANES],
        }
    }

    pub fn reset(&mut self) {
        self.anchor_frame = 0;
        self.anchor_beats = 0.0;
        self.current_frame = 0;
        self.lanes = [LaneClockState::default(); MAX_LANES];
    }

    pub const fn sample_rate_hz(&self) -> f64 {
        self.sample_rate_hz
    }

    pub const fn bpm(&self) -> f64 {
        self.bpm
    }

    pub const fn current_frame(&self) -> u64 {
        self.current_frame
    }

    pub fn beats_per_frame(&self) -> f64 {
        flush_denormal(self.bpm / (60.0 * self.sample_rate_hz))
    }

    pub fn frames_per_beat(&self) -> f64 {
        flush_denormal((60.0 * self.sample_rate_hz) / self.bpm)
    }

    pub fn beats_at_frame(&self, frame: u64) -> f64 {
        let delta = (frame as f64) - (self.anchor_frame as f64);
        flush_denormal(self.anchor_beats + delta * self.beats_per_frame()).max(0.0)
    }

    pub fn set_bpm(&mut self, bpm: f64) {
        let safe_bpm = sanitize_bpm(bpm);
        if (safe_bpm - self.bpm).abs() <= 1e-12 {
            return;
        }
        let now_beats = self.beats_at_frame(self.current_frame);
        self.anchor_frame = self.current_frame;
        self.anchor_beats = now_beats;
        self.bpm = safe_bpm;
    }

    pub fn seek_to_frame(&mut self, target_frame: u64, lanes: &[CompiledLane; MAX_LANES]) {
        self.current_frame = target_frame;
        self.anchor_frame = target_frame;
        self.anchor_beats = flush_denormal((target_frame as f64) * self.beats_per_frame()).max(0.0);
        for (idx, lane) in lanes.iter().enumerate() {
            let step_beats = lane.ratio.step_duration_beats();
            let raw_steps = flush_denormal(self.anchor_beats / step_beats).max(0.0);
            let floor_idx = raw_steps.floor() as u64;
            let exact = ((floor_idx as f64) * step_beats - self.anchor_beats).abs() <= 1e-12;
            let next_idx = if exact { floor_idx } else { floor_idx + 1 };
            let step_count = lane.step_count.clamp(1, MAX_STEPS as u8) as u64;
            self.lanes[idx] = LaneClockState {
                next_step_index: next_idx,
                current_step: (floor_idx % step_count) as u8,
                normalized_phase: sanitize_unit_f32(raw_steps.fract() as f32),
            };
        }
    }

    pub fn peek_lane_next_trigger(
        &self,
        lane_idx: usize,
        lane: &CompiledLane,
        seg_start: u64,
        seg_end: u64,
    ) -> Option<StepTriggerCandidate> {
        if !lane.enabled || lane.muted || lane_idx >= MAX_LANES || seg_end <= seg_start {
            return None;
        }
        let step_index = self.lanes[lane_idx].next_step_index;
        let step_beats = lane.ratio.step_duration_beats();
        let step = lane.step_at(step_index);

        let swing_beats = if (step_index & 1) == 1 {
            (lane.swing as f64) * step_beats
        } else {
            0.0
        };
        let micro_beats = ((step.microtiming_ms as f64) * 0.001) * (self.bpm / 60.0);
        let nominal_beats = (step_index as f64) * step_beats;
        let trigger_beats = flush_denormal(nominal_beats + swing_beats + micro_beats).max(0.0);

        let delta_beats = trigger_beats - self.anchor_beats;
        let raw_frame = (self.anchor_frame as f64) + delta_beats * self.frames_per_beat();
        let trigger_frame = if raw_frame.is_finite() && raw_frame > 0.0 {
            raw_frame.round() as u64
        } else {
            0
        };

        if trigger_frame < seg_end {
            let clamped_frame = trigger_frame.max(seg_start);
            let step_frames = flush_denormal(step_beats * self.frames_per_beat()).max(1.0);
            Some(StepTriggerCandidate {
                lane_index: lane_idx as u8,
                step_index,
                trigger_frame: clamped_frame,
                step_frames,
                step,
            })
        } else {
            None
        }
    }

    pub fn consume_lane_step(&mut self, lane_idx: usize) {
        if lane_idx < MAX_LANES {
            self.lanes[lane_idx].next_step_index =
                self.lanes[lane_idx].next_step_index.saturating_add(1);
        }
    }

    pub fn advance_to_frame(&mut self, end_frame: u64, lanes: &[CompiledLane; MAX_LANES]) {
        self.current_frame = end_frame;
        let end_beats = self.beats_at_frame(end_frame);
        for (idx, lane) in lanes.iter().enumerate() {
            let step_beats = lane.ratio.step_duration_beats();
            let raw_steps = flush_denormal(end_beats / step_beats).max(0.0);
            let step_count = lane.step_count.clamp(1, MAX_STEPS as u8) as u64;
            let step_num = (raw_steps.floor().max(0.0) as u64) % step_count;
            let phase = sanitize_unit_f32(flush_denormal(raw_steps.fract()) as f32);
            self.lanes[idx].current_step = step_num as u8;
            self.lanes[idx].normalized_phase = phase;
            if !lane.enabled || lane.muted {
                let floor_idx = raw_steps.floor().max(0.0) as u64;
                if self.lanes[idx].next_step_index <= floor_idx {
                    self.lanes[idx].next_step_index = floor_idx.saturating_add(1);
                }
            }
        }
    }

    pub fn lane_state(&self, lane_idx: usize) -> LaneClockState {
        if lane_idx < MAX_LANES {
            self.lanes[lane_idx]
        } else {
            LaneClockState::default()
        }
    }
}
