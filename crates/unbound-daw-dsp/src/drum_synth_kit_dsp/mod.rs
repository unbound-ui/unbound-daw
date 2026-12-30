mod engine;
mod filters;
mod voice;

#[cfg(test)]
mod tests;

use serde::{Deserialize, Serialize};

pub use engine::DrumSynthKitEngine;
pub use filters::{PadTransientShaper, ZeroClickChokeGate};

pub const MAX_POLYPHONY: usize = 32;
pub const PAD_COUNT: usize = 64;
pub const MAX_QUEUED_EVENTS: usize = 256;
pub const DEFAULT_CHOKE_FADE_MS: f32 = 3.0;
pub const MIN_CHOKE_FADE_MS: f32 = 2.0;
pub const MAX_CHOKE_FADE_MS: f32 = 5.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum DrumVoiceModel {
    Kick808,
    Kick909,
    SnareDualMode,
    ClosedHatFm,
    OpenHatFm,
    CrashCymbalFm,
    TomAnalog,
    HandClapAnalog,
    Cowbell808,
}

impl DrumVoiceModel {
    pub const ALL: [Self; 9] = [
        Self::Kick808,
        Self::Kick909,
        Self::SnareDualMode,
        Self::ClosedHatFm,
        Self::OpenHatFm,
        Self::CrashCymbalFm,
        Self::TomAnalog,
        Self::HandClapAnalog,
        Self::Cowbell808,
    ];
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct DrumVoiceParams {
    pub model: DrumVoiceModel,
    pub tune_semitones: f32,
    pub decay_ms: f32,
    pub tone_hz: f32,
    pub snappy_or_fm_amt: f32,
    pub drive: f32,
    pub pitch_env_semitones: f32,
    pub pitch_env_decay_ms: f32,
    pub transient_attack: f32,
    pub transient_sustain: f32,
    pub pan: f32,
    pub gain_linear: f32,
    pub choke_group: u8,
}

impl DrumVoiceParams {
    pub const fn default_for_model(model: DrumVoiceModel) -> Self {
        match model {
            DrumVoiceModel::Kick808 => Self {
                model,
                tune_semitones: 0.0,
                decay_ms: 420.0,
                tone_hz: 900.0,
                snappy_or_fm_amt: 0.15,
                drive: 0.25,
                pitch_env_semitones: 18.0,
                pitch_env_decay_ms: 35.0,
                transient_attack: 0.0,
                transient_sustain: 0.0,
                pan: 0.0,
                gain_linear: 0.9,
                choke_group: 0,
            },
            DrumVoiceModel::Kick909 => Self {
                model,
                tune_semitones: 0.0,
                decay_ms: 260.0,
                tone_hz: 3200.0,
                snappy_or_fm_amt: 0.65,
                drive: 0.45,
                pitch_env_semitones: 26.0,
                pitch_env_decay_ms: 22.0,
                transient_attack: 0.1,
                transient_sustain: 0.0,
                pan: 0.0,
                gain_linear: 0.9,
                choke_group: 0,
            },
            DrumVoiceModel::SnareDualMode => Self {
                model,
                tune_semitones: 0.0,
                decay_ms: 190.0,
                tone_hz: 2400.0,
                snappy_or_fm_amt: 0.72,
                drive: 0.2,
                pitch_env_semitones: 5.0,
                pitch_env_decay_ms: 16.0,
                transient_attack: 0.0,
                transient_sustain: 0.0,
                pan: 0.0,
                gain_linear: 0.85,
                choke_group: 0,
            },
            DrumVoiceModel::ClosedHatFm => Self {
                model,
                tune_semitones: 0.0,
                decay_ms: 48.0,
                tone_hz: 7000.0,
                snappy_or_fm_amt: 0.6,
                drive: 0.1,
                pitch_env_semitones: 0.0,
                pitch_env_decay_ms: 10.0,
                transient_attack: 0.0,
                transient_sustain: 0.0,
                pan: 0.0,
                gain_linear: 0.75,
                choke_group: 1,
            },
            DrumVoiceModel::OpenHatFm => Self {
                model,
                tune_semitones: 0.0,
                decay_ms: 420.0,
                tone_hz: 6200.0,
                snappy_or_fm_amt: 0.65,
                drive: 0.1,
                pitch_env_semitones: 0.0,
                pitch_env_decay_ms: 10.0,
                transient_attack: 0.0,
                transient_sustain: 0.0,
                pan: 0.0,
                gain_linear: 0.75,
                choke_group: 1,
            },
            DrumVoiceModel::CrashCymbalFm => Self {
                model,
                tune_semitones: 0.0,
                decay_ms: 1100.0,
                tone_hz: 4800.0,
                snappy_or_fm_amt: 0.75,
                drive: 0.12,
                pitch_env_semitones: 0.0,
                pitch_env_decay_ms: 10.0,
                transient_attack: 0.0,
                transient_sustain: 0.0,
                pan: 0.0,
                gain_linear: 0.72,
                choke_group: 0,
            },
            DrumVoiceModel::TomAnalog => Self {
                model,
                tune_semitones: 0.0,
                decay_ms: 280.0,
                tone_hz: 1800.0,
                snappy_or_fm_amt: 0.25,
                drive: 0.2,
                pitch_env_semitones: 11.0,
                pitch_env_decay_ms: 45.0,
                transient_attack: 0.0,
                transient_sustain: 0.0,
                pan: 0.0,
                gain_linear: 0.85,
                choke_group: 0,
            },
            DrumVoiceModel::HandClapAnalog => Self {
                model,
                tune_semitones: 0.0,
                decay_ms: 180.0,
                tone_hz: 1250.0,
                snappy_or_fm_amt: 0.7,
                drive: 0.15,
                pitch_env_semitones: 0.0,
                pitch_env_decay_ms: 10.0,
                transient_attack: 0.0,
                transient_sustain: 0.0,
                pan: 0.0,
                gain_linear: 0.85,
                choke_group: 0,
            },
            DrumVoiceModel::Cowbell808 => Self {
                model,
                tune_semitones: 0.0,
                decay_ms: 240.0,
                tone_hz: 587.0,
                snappy_or_fm_amt: 0.5,
                drive: 0.18,
                pitch_env_semitones: 0.0,
                pitch_env_decay_ms: 10.0,
                transient_attack: 0.0,
                transient_sustain: 0.0,
                pan: 0.0,
                gain_linear: 0.8,
                choke_group: 0,
            },
        }
    }

    pub fn sanitized(self) -> Self {
        Self {
            model: self.model,
            tune_semitones: sanitize_range(self.tune_semitones, -24.0, 24.0, 0.0),
            decay_ms: sanitize_range(self.decay_ms, 8.0, 4000.0, 200.0),
            tone_hz: sanitize_range(self.tone_hz, 80.0, 18000.0, 1500.0),
            snappy_or_fm_amt: sanitize_range(self.snappy_or_fm_amt, 0.0, 1.0, 0.5),
            drive: sanitize_range(self.drive, 0.0, 1.0, 0.0),
            pitch_env_semitones: sanitize_range(self.pitch_env_semitones, -48.0, 48.0, 0.0),
            pitch_env_decay_ms: sanitize_range(self.pitch_env_decay_ms, 2.0, 500.0, 25.0),
            transient_attack: sanitize_range(self.transient_attack, -1.0, 1.0, 0.0),
            transient_sustain: sanitize_range(self.transient_sustain, -1.0, 1.0, 0.0),
            pan: sanitize_range(self.pan, -1.0, 1.0, 0.0),
            gain_linear: sanitize_range(self.gain_linear, 0.0, 2.0, 0.85),
            choke_group: self.choke_group.min(16),
        }
    }
}

impl Default for DrumVoiceParams {
    fn default() -> Self {
        Self::default_for_model(DrumVoiceModel::Kick808)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DrumSynthEventKind {
    TriggerPad { pad_index: u8, velocity: f32 },
    ChokeGroup { group_id: u8 },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DrumSynthTriggerEvent {
    pub sample_frame: usize,
    pub kind: DrumSynthEventKind,
}

impl DrumSynthTriggerEvent {
    pub const fn trigger(sample_frame: usize, pad_index: u8, velocity: f32) -> Self {
        Self {
            sample_frame,
            kind: DrumSynthEventKind::TriggerPad {
                pad_index,
                velocity,
            },
        }
    }

    pub const fn choke(sample_frame: usize, group_id: u8) -> Self {
        Self {
            sample_frame,
            kind: DrumSynthEventKind::ChokeGroup { group_id },
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DrumVoiceMeterSnapshot {
    pub pad_peaks: [f32; PAD_COUNT],
    pub pad_active: [bool; PAD_COUNT],
    pub active_voice_count: u8,
    pub master_peak_left: f32,
    pub master_peak_right: f32,
}

impl Default for DrumVoiceMeterSnapshot {
    fn default() -> Self {
        Self {
            pad_peaks: [0.0; PAD_COUNT],
            pad_active: [false; PAD_COUNT],
            active_voice_count: 0,
            master_peak_left: 0.0,
            master_peak_right: 0.0,
        }
    }
}

#[inline]
pub(crate) fn sanitize_range(value: f32, min: f32, max: f32, fallback: f32) -> f32 {
    if value.is_finite() {
        value.clamp(min, max)
    } else {
        fallback
    }
}
