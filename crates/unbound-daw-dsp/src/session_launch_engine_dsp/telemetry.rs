use serde::{Deserialize, Serialize};

use super::config::{DEFAULT_BPM_MILLI, SESSION_MAX_TRACKS, SessionQuantizeGrid};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum RtSlotPlayState {
    #[default]
    Stopped,
    QueuedLaunch,
    Playing,
    Crossfading,
    QueuedStop,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct RtSessionSlotTelemetry {
    pub track_slot: u8,
    pub state: RtSlotPlayState,
    pub active_clip_id: u64,
    pub queued_clip_id: u64,
    pub play_progress: f32,
    pub countdown_samples: u64,
    pub countdown_beats: f32,
    pub peak_left: f32,
    pub peak_right: f32,
    pub is_crossfading: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RtSessionEngineTelemetry {
    pub abs_sample: u64,
    pub current_tick: u64,
    pub current_bpm_milli: u32,
    pub target_bpm_milli: u32,
    pub phase_error_beats: f32,
    pub tap_confidence: f32,
    pub phase_locked: bool,
    pub active_slot_count: u8,
    pub queued_slot_count: u8,
    pub global_quantize: SessionQuantizeGrid,
    pub sanitized_anomaly_count: u64,
    pub slots: [RtSessionSlotTelemetry; SESSION_MAX_TRACKS],
}

impl Default for RtSessionEngineTelemetry {
    fn default() -> Self {
        let mut slots = [RtSessionSlotTelemetry::default(); SESSION_MAX_TRACKS];
        let mut i = 0;
        while i < SESSION_MAX_TRACKS {
            slots[i].track_slot = i as u8;
            i += 1;
        }
        Self {
            abs_sample: 0,
            current_tick: 0,
            current_bpm_milli: DEFAULT_BPM_MILLI,
            target_bpm_milli: DEFAULT_BPM_MILLI,
            phase_error_beats: 0.0,
            tap_confidence: 0.0,
            phase_locked: true,
            active_slot_count: 0,
            queued_slot_count: 0,
            global_quantize: SessionQuantizeGrid::Bar1,
            sanitized_anomaly_count: 0,
            slots,
        }
    }
}
