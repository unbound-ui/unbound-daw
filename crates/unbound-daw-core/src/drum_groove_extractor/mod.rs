pub mod groove_extractor;
pub mod midi_builder;
pub mod retrigger_guard;
pub mod velocity_mapper;

#[cfg(test)]
mod tests;

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::tempo_map::{TempoMap, TempoMapError};
use crate::timebase::PPQ;

pub use groove_extractor::{
    DrumGrooveGrid, ExtractedDrumGrooveTemplate, ExtractedGrooveStep, GrooveExtractorConfig,
    extract_drum_groove,
};
pub use midi_builder::{
    DrumMidiKeyMap, ExtractedDrumMidiNote, ExtractedDrumMidiTrack, GM_CRASH_PITCH,
    GM_FLOOR_TOM_PITCH, GM_HIHAT_CLOSED_PITCH, GM_HIHAT_OPEN_PITCH, GM_KICK_PITCH,
    GM_RACK_TOM_PITCH, GM_RIDE_PITCH, GM_RIM_PITCH, GM_SNARE_PITCH, MidiBuilderConfig,
    build_drum_midi_track,
};
pub use retrigger_guard::{
    RetriggerFilterReport, RetriggerGuard, RetriggerGuardConfig, SuppressedHitRecord,
    SuppressionReason,
};
pub use velocity_mapper::{VelocityCurveKind, VelocityMapper, VelocityMapperConfig};

pub const SCHEMA_VERSION: u32 = 1;
pub const DEFAULT_PPQ: u64 = PPQ;
pub const DEFAULT_SAMPLE_RATE_HZ: u32 = 48_000;
pub const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
pub const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
pub const MIN_MIDI_VELOCITY: u8 = 1;
pub const MAX_MIDI_VELOCITY: u8 = 127;
pub const MIN_SWING_RATIO: f64 = 0.50;
pub const MAX_SWING_RATIO: f64 = 0.75;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DrumPieceKind {
    Kick,
    Snare,
    Rim,
    HiHatClosed,
    HiHatOpen,
    RackTom,
    FloorTom,
    Crash,
    Ride,
    Custom(u8),
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct TransientHitEvent {
    pub sample_frame: u64,
    pub peak_db: f64,
    pub piece: DrumPieceKind,
    pub channel_id: u32,
    pub confidence: f64,
    pub duration_ms: f64,
}

impl TransientHitEvent {
    pub fn new(sample_frame: u64, peak_db: f64, piece: DrumPieceKind, channel_id: u32) -> Self {
        Self {
            sample_frame,
            peak_db: sanitize_f64(peak_db, -120.0),
            piece,
            channel_id,
            confidence: 1.0,
            duration_ms: 0.0,
        }
    }

    pub fn sanitized(self) -> Self {
        Self {
            sample_frame: self.sample_frame,
            peak_db: sanitize_clamped_f64(self.peak_db, -144.0, 24.0, -144.0),
            piece: self.piece,
            channel_id: self.channel_id,
            confidence: sanitize_clamped_f64(self.confidence, 0.0, 1.0, 0.0),
            duration_ms: sanitize_clamped_f64(self.duration_ms, 0.0, 60_000.0, 0.0),
        }
    }
}

#[derive(Debug, Error, Clone, PartialEq)]
pub enum DrumGrooveExtractorError {
    #[error("invalid sample rate: {0} Hz")]
    InvalidSampleRate(u32),
    #[error("invalid configuration: {0}")]
    InvalidConfig(String),
    #[error("tempo map error: {0}")]
    TempoMapFailure(#[from] TempoMapError),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DrumGroovePipelineConfig {
    pub sample_rate_hz: u32,
    pub seed: u64,
    pub retrigger: RetriggerGuardConfig,
    pub velocity: VelocityMapperConfig,
    pub midi: MidiBuilderConfig,
    pub groove: GrooveExtractorConfig,
}

impl Default for DrumGroovePipelineConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: DEFAULT_SAMPLE_RATE_HZ,
            seed: 0x5EED_D200_0000_0713,
            retrigger: RetriggerGuardConfig::default(),
            velocity: VelocityMapperConfig::default(),
            midi: MidiBuilderConfig::default(),
            groove: GrooveExtractorConfig::default(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DrumGrooveExtractionOutput {
    pub schema_version: u32,
    pub accepted_hits: Vec<TransientHitEvent>,
    pub suppressed_hits: Vec<SuppressedHitRecord>,
    pub midi_track: ExtractedDrumMidiTrack,
    pub groove_template: ExtractedDrumGrooveTemplate,
    pub fingerprint_fnv1a64: u64,
}

pub fn sanitize_f64(value: f64, fallback: f64) -> f64 {
    if value.is_finite() { value } else { fallback }
}

pub fn sanitize_clamped_f64(value: f64, min: f64, max: f64, fallback: f64) -> f64 {
    let clean = sanitize_f64(value, fallback);
    if min <= max {
        clean.clamp(min, max)
    } else {
        fallback.clamp(max, min)
    }
}

pub fn validate_sample_rate(sample_rate_hz: u32) -> Result<u32, DrumGrooveExtractorError> {
    if (MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz) {
        Ok(sample_rate_hz)
    } else {
        Err(DrumGrooveExtractorError::InvalidSampleRate(sample_rate_hz))
    }
}

pub fn splitmix64_next(state: &mut u64) -> u64 {
    *state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

pub fn fnv1a_64_bytes(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for &byte in bytes {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

fn compute_output_fingerprint(
    midi_track: &ExtractedDrumMidiTrack,
    groove_template: &ExtractedDrumGrooveTemplate,
) -> u64 {
    let mut payload = Vec::new();
    if let Ok(midi_bytes) = serde_json::to_vec(midi_track) {
        payload.extend_from_slice(&midi_bytes);
    }
    payload.push(0x1F);
    if let Ok(groove_bytes) = serde_json::to_vec(groove_template) {
        payload.extend_from_slice(&groove_bytes);
    }
    fnv1a_64_bytes(&payload)
}

pub fn extract_drum_midi_and_groove(
    events: &[TransientHitEvent],
    tempo_map: &TempoMap,
    config: &DrumGroovePipelineConfig,
) -> Result<DrumGrooveExtractionOutput, DrumGrooveExtractorError> {
    let sample_rate_hz = validate_sample_rate(config.sample_rate_hz)?;
    tempo_map.validate()?;

    let guard = RetriggerGuard::new(config.retrigger.clone())?;
    let filter_report = guard.filter_events(events, sample_rate_hz)?;

    let mapper = VelocityMapper::new(config.velocity.clone())?;
    let mapped_hits = mapper.map_stream(&filter_report.accepted, config.seed)?;

    let midi_track = build_drum_midi_track(&mapped_hits, sample_rate_hz, tempo_map, &config.midi)?;
    let groove_template = extract_drum_groove(&midi_track, tempo_map, &config.groove)?;
    let fingerprint_fnv1a64 = compute_output_fingerprint(&midi_track, &groove_template);

    Ok(DrumGrooveExtractionOutput {
        schema_version: SCHEMA_VERSION,
        accepted_hits: filter_report.accepted,
        suppressed_hits: filter_report.suppressed,
        midi_track,
        groove_template,
        fingerprint_fnv1a64,
    })
}
