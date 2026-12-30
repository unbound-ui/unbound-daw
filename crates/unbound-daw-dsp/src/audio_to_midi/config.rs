use serde::{Deserialize, Serialize};
use thiserror::Error;
use unbound_daw_core::model::{MidiClip, ModelError};
use unbound_daw_core::patch::ValueError;
use unbound_daw_core::timebase::{MAX_BPM_MILLI, MIN_BPM_MILLI, PPQ, TimebaseError};

pub const DEFAULT_SENSITIVITY: f64 = 0.55;
pub const DEFAULT_QUANTIZE_STRENGTH: f64 = 0.80;
pub const DEFAULT_MIN_NOTE_DURATION_TICKS: u64 = 60;
pub const DEFAULT_MAX_POLYPHONY: u8 = 4;
pub const DEFAULT_TARGET_BPM_MILLI: u32 = 120_000;
pub const MIN_MAX_POLYPHONY: u8 = 1;
pub const MAX_MAX_POLYPHONY: u8 = 6;
pub const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
pub const MAX_SAMPLE_RATE_HZ: u32 = 192_000;

pub const GM_DRUM_KICK: u8 = 36;
pub const GM_DRUM_SNARE: u8 = 38;
pub const GM_DRUM_CLOSED_HIHAT: u8 = 42;
pub const GM_DRUM_OPEN_HIHAT: u8 = 46;
pub const GM_DRUM_MID_TOM: u8 = 47;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AudioToMidiMode {
    Drums,
    Melody,
    Harmony,
}

impl AudioToMidiMode {
    pub const fn default_clip_name(self) -> &'static str {
        match self {
            Self::Drums => "Audio to MIDI (Drums)",
            Self::Melody => "Audio to MIDI (Melody)",
            Self::Harmony => "Audio to MIDI (Harmony)",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum QuantizeGrid {
    Off,
    Quarter,
    Eighth,
    Sixteenth,
    EighthTriplet,
    SixteenthTriplet,
}

impl QuantizeGrid {
    pub const fn grid_ticks(self) -> Option<u64> {
        match self {
            Self::Off => None,
            Self::Quarter => Some(PPQ),
            Self::Eighth => Some(PPQ / 2),
            Self::Sixteenth => Some(PPQ / 4),
            Self::EighthTriplet => Some(PPQ / 3),
            Self::SixteenthTriplet => Some(PPQ / 6),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DrumHitKind {
    Kick,
    Snare,
    ClosedHiHat,
    OpenHiHat,
    MidTom,
}

impl DrumHitKind {
    pub const fn gm_midi_pitch(self) -> u8 {
        match self {
            Self::Kick => GM_DRUM_KICK,
            Self::Snare => GM_DRUM_SNARE,
            Self::ClosedHiHat => GM_DRUM_CLOSED_HIHAT,
            Self::OpenHiHat => GM_DRUM_OPEN_HIHAT,
            Self::MidTom => GM_DRUM_MID_TOM,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AudioToMidiConfig {
    pub mode: AudioToMidiMode,
    pub sensitivity: f64,
    pub quantize_grid: QuantizeGrid,
    pub quantize_strength: f64,
    pub min_note_duration_ticks: u64,
    pub max_polyphony: u8,
    pub target_bpm_milli: u32,
}

impl Default for AudioToMidiConfig {
    fn default() -> Self {
        Self {
            mode: AudioToMidiMode::Melody,
            sensitivity: DEFAULT_SENSITIVITY,
            quantize_grid: QuantizeGrid::Sixteenth,
            quantize_strength: DEFAULT_QUANTIZE_STRENGTH,
            min_note_duration_ticks: DEFAULT_MIN_NOTE_DURATION_TICKS,
            max_polyphony: DEFAULT_MAX_POLYPHONY,
            target_bpm_milli: DEFAULT_TARGET_BPM_MILLI,
        }
    }
}

impl AudioToMidiConfig {
    pub fn validate(&self) -> Result<(), AudioToMidiError> {
        if !self.sensitivity.is_finite() || !(0.0..=1.0).contains(&self.sensitivity) {
            return Err(AudioToMidiError::InvalidSensitivity(self.sensitivity));
        }
        if !self.quantize_strength.is_finite() || !(0.0..=1.0).contains(&self.quantize_strength) {
            return Err(AudioToMidiError::InvalidQuantizeStrength(
                self.quantize_strength,
            ));
        }
        if self.min_note_duration_ticks == 0 {
            return Err(AudioToMidiError::InvalidMinNoteDurationTicks(
                self.min_note_duration_ticks,
            ));
        }
        if !(MIN_MAX_POLYPHONY..=MAX_MAX_POLYPHONY).contains(&self.max_polyphony) {
            return Err(AudioToMidiError::InvalidMaxPolyphony(self.max_polyphony));
        }
        if !(MIN_BPM_MILLI..=MAX_BPM_MILLI).contains(&self.target_bpm_milli) {
            return Err(AudioToMidiError::InvalidBpmMilli(self.target_bpm_milli));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DetectedTransient {
    pub frame_index: usize,
    pub time_seconds: f64,
    pub tick: u64,
    pub strength: f64,
    pub drum_kind: Option<DrumHitKind>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PreviewNoteSummary {
    pub start_tick: u64,
    pub duration_ticks: u64,
    pub pitch: u8,
    pub velocity: u8,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AudioToMidiPreview {
    pub mode: AudioToMidiMode,
    pub duration_seconds: f64,
    pub total_ticks: u64,
    pub note_count: usize,
    pub transient_count: usize,
    pub min_pitch: Option<u8>,
    pub max_pitch: Option<u8>,
    pub notes: Vec<PreviewNoteSummary>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AudioToMidiResult {
    pub clip: MidiClip,
    pub transients: Vec<DetectedTransient>,
    pub preview: AudioToMidiPreview,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct RawNoteEvent {
    pub start_tick: u64,
    pub duration_ticks: u64,
    pub pitch: u8,
    pub velocity: u8,
}

#[derive(Debug, Clone, PartialEq, Error)]
pub enum AudioToMidiError {
    #[error("audio input buffer is empty")]
    EmptyAudio,
    #[error(
        "sample rate {0} Hz is outside supported range {MIN_SAMPLE_RATE_HZ}..={MAX_SAMPLE_RATE_HZ}"
    )]
    InvalidSampleRate(u32),
    #[error("sensitivity {0} must be finite and within 0.0..=1.0")]
    InvalidSensitivity(f64),
    #[error("quantize_strength {0} must be finite and within 0.0..=1.0")]
    InvalidQuantizeStrength(f64),
    #[error("min_note_duration_ticks must be greater than zero, got {0}")]
    InvalidMinNoteDurationTicks(u64),
    #[error("max_polyphony {0} must be within {MIN_MAX_POLYPHONY}..={MAX_MAX_POLYPHONY}")]
    InvalidMaxPolyphony(u8),
    #[error("target_bpm_milli {0} must be within {MIN_BPM_MILLI}..={MAX_BPM_MILLI}")]
    InvalidBpmMilli(u32),
    #[error("stereo channel length mismatch: left={left}, right={right}")]
    StereoLengthMismatch { left: usize, right: usize },
    #[error(transparent)]
    Model(#[from] ModelError),
    #[error(transparent)]
    Timebase(#[from] TimebaseError),
    #[error(transparent)]
    Value(#[from] ValueError),
}

pub fn validate_sample_rate(sample_rate_hz: u32) -> Result<(), AudioToMidiError> {
    if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz) {
        return Err(AudioToMidiError::InvalidSampleRate(sample_rate_hz));
    }
    Ok(())
}

pub fn seconds_to_ticks(seconds: f64, bpm_milli: u32) -> u64 {
    if !seconds.is_finite() || seconds <= 0.0 {
        return 0;
    }
    let ticks_per_second = (f64::from(bpm_milli) / 60_000.0) * (PPQ as f64);
    let raw = (seconds * ticks_per_second).round();
    if !raw.is_finite() || raw <= 0.0 {
        0
    } else if raw >= (u64::MAX as f64) {
        u64::MAX
    } else {
        raw as u64
    }
}

pub fn ticks_to_seconds(ticks: u64, bpm_milli: u32) -> f64 {
    let ticks_per_second = (f64::from(bpm_milli) / 60_000.0) * (PPQ as f64);
    if ticks_per_second <= 0.0 {
        return 0.0;
    }
    (ticks as f64) / ticks_per_second
}

pub fn frames_to_ticks(frame_index: usize, sample_rate_hz: u32, bpm_milli: u32) -> u64 {
    let seconds = (frame_index as f64) / f64::from(sample_rate_hz);
    seconds_to_ticks(seconds, bpm_milli)
}

pub(crate) fn amplitude_to_velocity(amplitude: f64) -> u8 {
    let safe_amp = if amplitude.is_finite() {
        amplitude.abs().max(1e-6)
    } else {
        1e-6
    };
    let db = 20.0 * safe_amp.log10();
    let normalized = ((db + 48.0) / 48.0).clamp(0.0, 1.0);
    let vel = (1.0 + normalized * 126.0).round().clamp(1.0, 127.0);
    vel as u8
}

pub(crate) fn sanitize_mono(samples: &[f32]) -> Vec<f64> {
    samples
        .iter()
        .map(|&s| {
            let v = f64::from(s);
            if v.is_finite() { v } else { 0.0 }
        })
        .collect()
}
