use super::types::{
    DEFAULT_BPM, LaunchQuantizeMode, MAX_BPM, MIN_BPM, sanitize_f32, sanitize_sample_rate,
};

const BOUNDARY_EPSILON_BEATS: f64 = 1e-9;

pub fn compute_countdown_frames(
    mode: LaunchQuantizeMode,
    transport_beat_pos: f64,
    beats_per_bar: f64,
    project_bpm: f32,
    sample_rate_hz: f32,
) -> usize {
    if matches!(mode, LaunchQuantizeMode::Immediate) {
        return 0;
    }
    let bpm = f64::from(sanitize_f32(project_bpm, DEFAULT_BPM).clamp(MIN_BPM, MAX_BPM));
    let sr = f64::from(sanitize_sample_rate(sample_rate_hz));
    let bpb = if beats_per_bar.is_finite() && beats_per_bar > 0.0 {
        beats_per_bar.clamp(1.0, 32.0)
    } else {
        4.0
    };
    let pos = if transport_beat_pos.is_finite() {
        transport_beat_pos
    } else {
        0.0
    };
    let beats_remaining = match mode {
        LaunchQuantizeMode::Immediate => 0.0,
        LaunchQuantizeMode::NextBeat => {
            let frac = pos.rem_euclid(1.0);
            if frac <= BOUNDARY_EPSILON_BEATS || (1.0 - frac) <= BOUNDARY_EPSILON_BEATS {
                0.0
            } else {
                1.0 - frac
            }
        }
        LaunchQuantizeMode::NextBar => {
            let pos_in_bar = pos.rem_euclid(bpb);
            if pos_in_bar <= BOUNDARY_EPSILON_BEATS || (bpb - pos_in_bar) <= BOUNDARY_EPSILON_BEATS
            {
                0.0
            } else {
                bpb - pos_in_bar
            }
        }
    };
    let samples_per_beat = (60.0 / bpm) * sr;
    (beats_remaining * samples_per_beat).round().max(0.0) as usize
}

#[derive(Debug, Clone, Copy, Default)]
pub struct BarQuantizer {
    armed: bool,
    countdown_frames: usize,
}

impl BarQuantizer {
    pub const fn new() -> Self {
        Self {
            armed: false,
            countdown_frames: 0,
        }
    }

    pub fn arm(&mut self, countdown_frames: usize) {
        if countdown_frames == 0 {
            self.armed = false;
            self.countdown_frames = 0;
        } else {
            self.armed = true;
            self.countdown_frames = countdown_frames;
        }
    }

    pub fn cancel(&mut self) {
        self.armed = false;
        self.countdown_frames = 0;
    }

    #[inline]
    pub const fn is_waiting(&self) -> bool {
        self.armed
    }

    #[inline]
    pub const fn remaining_frames(&self) -> usize {
        self.countdown_frames
    }

    #[inline]
    pub fn consume_if_ready(&mut self) -> bool {
        if !self.armed {
            return false;
        }
        if self.countdown_frames == 0 {
            self.armed = false;
            true
        } else {
            self.countdown_frames -= 1;
            false
        }
    }
}
