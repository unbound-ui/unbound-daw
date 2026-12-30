use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::tempo_map::TempoMap;
use crate::timebase::{PPQ, RoundingMode, SampleFrame, SampleRate};

use super::{
    DrumGrooveExtractorError, DrumPieceKind, MAX_MIDI_VELOCITY, MIN_MIDI_VELOCITY, SCHEMA_VERSION,
    TransientHitEvent, sanitize_clamped_f64, validate_sample_rate,
};

pub const GM_KICK_PITCH: u8 = 36;
pub const GM_RIM_PITCH: u8 = 37;
pub const GM_SNARE_PITCH: u8 = 38;
pub const GM_HIHAT_CLOSED_PITCH: u8 = 42;
pub const GM_FLOOR_TOM_PITCH: u8 = 43;
pub const GM_HIHAT_OPEN_PITCH: u8 = 46;
pub const GM_RACK_TOM_PITCH: u8 = 48;
pub const GM_CRASH_PITCH: u8 = 49;
pub const GM_RIDE_PITCH: u8 = 51;

pub const DEFAULT_DRUM_MIDI_CHANNEL: u8 = 9;
pub const DEFAULT_NOTE_DURATION_TICKS: u64 = PPQ / 8;
pub const DEFAULT_MIN_NOTE_DURATION_TICKS: u64 = 30;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DrumMidiKeyMap {
    pub entries: BTreeMap<DrumPieceKind, u8>,
}

impl Default for DrumMidiKeyMap {
    fn default() -> Self {
        Self::gm_standard()
    }
}

impl DrumMidiKeyMap {
    pub fn gm_standard() -> Self {
        let mut entries = BTreeMap::new();
        entries.insert(DrumPieceKind::Kick, GM_KICK_PITCH);
        entries.insert(DrumPieceKind::Snare, GM_SNARE_PITCH);
        entries.insert(DrumPieceKind::Rim, GM_RIM_PITCH);
        entries.insert(DrumPieceKind::HiHatClosed, GM_HIHAT_CLOSED_PITCH);
        entries.insert(DrumPieceKind::HiHatOpen, GM_HIHAT_OPEN_PITCH);
        entries.insert(DrumPieceKind::RackTom, GM_RACK_TOM_PITCH);
        entries.insert(DrumPieceKind::FloorTom, GM_FLOOR_TOM_PITCH);
        entries.insert(DrumPieceKind::Crash, GM_CRASH_PITCH);
        entries.insert(DrumPieceKind::Ride, GM_RIDE_PITCH);
        Self { entries }
    }

    pub fn with_override(mut self, piece: DrumPieceKind, pitch: u8) -> Self {
        self.entries.insert(piece, pitch.min(127));
        self
    }

    pub fn resolve_pitch(&self, piece: DrumPieceKind) -> u8 {
        if let Some(&pitch) = self.entries.get(&piece) {
            return pitch.min(127);
        }
        match piece {
            DrumPieceKind::Kick => GM_KICK_PITCH,
            DrumPieceKind::Snare => GM_SNARE_PITCH,
            DrumPieceKind::Rim => GM_RIM_PITCH,
            DrumPieceKind::HiHatClosed => GM_HIHAT_CLOSED_PITCH,
            DrumPieceKind::HiHatOpen => GM_HIHAT_OPEN_PITCH,
            DrumPieceKind::RackTom => GM_RACK_TOM_PITCH,
            DrumPieceKind::FloorTom => GM_FLOOR_TOM_PITCH,
            DrumPieceKind::Crash => GM_CRASH_PITCH,
            DrumPieceKind::Ride => GM_RIDE_PITCH,
            DrumPieceKind::Custom(pitch) => pitch.min(127),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MidiBuilderConfig {
    pub track_name: String,
    pub channel: u8,
    pub default_note_duration_ticks: u64,
    pub min_note_duration_ticks: u64,
    pub key_map: DrumMidiKeyMap,
}

impl Default for MidiBuilderConfig {
    fn default() -> Self {
        Self {
            track_name: "Extracted Drum Track".to_string(),
            channel: DEFAULT_DRUM_MIDI_CHANNEL,
            default_note_duration_ticks: DEFAULT_NOTE_DURATION_TICKS,
            min_note_duration_ticks: DEFAULT_MIN_NOTE_DURATION_TICKS,
            key_map: DrumMidiKeyMap::gm_standard(),
        }
    }
}

impl MidiBuilderConfig {
    pub fn validate(&self) -> Result<(), DrumGrooveExtractorError> {
        if self.channel > 15 {
            return Err(DrumGrooveExtractorError::InvalidConfig(
                "midi channel must be within 0..=15".to_string(),
            ));
        }
        if self.default_note_duration_ticks == 0 || self.min_note_duration_ticks == 0 {
            return Err(DrumGrooveExtractorError::InvalidConfig(
                "note duration ticks must be greater than zero".to_string(),
            ));
        }
        if self.min_note_duration_ticks > self.default_note_duration_ticks {
            return Err(DrumGrooveExtractorError::InvalidConfig(
                "min_note_duration_ticks must not exceed default_note_duration_ticks".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ExtractedDrumMidiNote {
    pub start_tick: u64,
    pub duration_ticks: u64,
    pub pitch: u8,
    pub velocity: u8,
    pub channel: u8,
    pub piece: DrumPieceKind,
    pub source_sample_frame: u64,
    pub source_peak_db: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ExtractedDrumMidiTrack {
    pub schema_version: u32,
    pub name: String,
    pub ppq: u64,
    pub sample_rate_hz: u32,
    pub notes: Vec<ExtractedDrumMidiNote>,
    pub piece_counts: BTreeMap<DrumPieceKind, u64>,
    pub total_duration_ticks: u64,
}

pub fn build_drum_midi_track(
    mapped_hits: &[(TransientHitEvent, u8)],
    sample_rate_hz: u32,
    tempo_map: &TempoMap,
    config: &MidiBuilderConfig,
) -> Result<ExtractedDrumMidiTrack, DrumGrooveExtractorError> {
    let valid_sr = validate_sample_rate(sample_rate_hz)?;
    config.validate()?;
    tempo_map.validate()?;

    let sr = SampleRate::new(valid_sr)
        .map_err(|_| DrumGrooveExtractorError::InvalidSampleRate(valid_sr))?;

    let mut notes = Vec::with_capacity(mapped_hits.len());
    let mut piece_counts: BTreeMap<DrumPieceKind, u64> = BTreeMap::new();

    for &(raw_event, raw_vel) in mapped_hits {
        let event = raw_event.sanitized();
        let start_tick_obj = tempo_map.sample_to_tick(
            SampleFrame::new(event.sample_frame),
            sr,
            RoundingMode::Nearest,
        )?;
        let start_tick = start_tick_obj.get();

        let duration_ticks = if event.duration_ms > 0.0 {
            let start_sec = (event.sample_frame as f64) / f64::from(valid_sr);
            let end_sec =
                start_sec + sanitize_clamped_f64(event.duration_ms, 0.0, 60_000.0, 0.0) / 1000.0;
            let end_tick = tempo_map
                .seconds_to_tick(end_sec, RoundingMode::Nearest)?
                .get();
            end_tick
                .saturating_sub(start_tick)
                .max(config.min_note_duration_ticks)
        } else {
            config.default_note_duration_ticks
        };

        let pitch = config.key_map.resolve_pitch(event.piece);
        let velocity = raw_vel.clamp(MIN_MIDI_VELOCITY, MAX_MIDI_VELOCITY);
        *piece_counts.entry(event.piece).or_insert(0) += 1;

        notes.push(ExtractedDrumMidiNote {
            start_tick,
            duration_ticks,
            pitch,
            velocity,
            channel: config.channel,
            piece: event.piece,
            source_sample_frame: event.sample_frame,
            source_peak_db: event.peak_db,
        });
    }

    notes.sort_by(|a, b| {
        a.start_tick
            .cmp(&b.start_tick)
            .then_with(|| a.pitch.cmp(&b.pitch))
            .then_with(|| a.source_sample_frame.cmp(&b.source_sample_frame))
            .then_with(|| a.velocity.cmp(&b.velocity))
    });

    resolve_same_pitch_overlaps(&mut notes);

    let total_duration_ticks = notes
        .iter()
        .map(|n| n.start_tick.saturating_add(n.duration_ticks))
        .max()
        .unwrap_or(0);

    Ok(ExtractedDrumMidiTrack {
        schema_version: SCHEMA_VERSION,
        name: config.track_name.clone(),
        ppq: PPQ,
        sample_rate_hz: valid_sr,
        notes,
        piece_counts,
        total_duration_ticks,
    })
}

fn resolve_same_pitch_overlaps(notes: &mut [ExtractedDrumMidiNote]) {
    let mut last_index_by_pitch: BTreeMap<u8, usize> = BTreeMap::new();
    for idx in 0..notes.len() {
        let pitch = notes[idx].pitch;
        let current_start = notes[idx].start_tick;
        if let Some(&prev_idx) = last_index_by_pitch.get(&pitch) {
            let prev_start = notes[prev_idx].start_tick;
            let prev_end = prev_start.saturating_add(notes[prev_idx].duration_ticks);
            if prev_end > current_start && current_start > prev_start {
                notes[prev_idx].duration_ticks = current_start.saturating_sub(prev_start).max(1);
            }
        }
        last_index_by_pitch.insert(pitch, idx);
    }
}
