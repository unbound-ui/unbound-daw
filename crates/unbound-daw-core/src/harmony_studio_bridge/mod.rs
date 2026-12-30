use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::NonEmptyString;
use crate::harmony_assistant::{
    CHORD_PAD_COUNT, ChordQuality, HARMONY_ASSISTANT_EXTENSION_KEY, HarmonyAssistantState,
    HarmonyChord, HarmonyError, HarmonyEventId, HarmonyTimelineEvent, KeyMode, KeySignature,
    VoiceLeadingConfig, VoiceLeadingResult, default_pad_bank_for_key, load_harmony_assistant_state,
    render_pad_to_midi_notes, solve_voice_leading, validate_harmony_state,
};
use crate::id::{ClipId, NoteId};
use crate::midi_fx::PitchClass;
use crate::model::{MidiClip, MidiNote, MidiVelocity, Project};
use crate::timebase::{PPQ, Tick, TickDuration};

pub const HARMONY_STUDIO_EXTENSION_KEY: &str = HARMONY_ASSISTANT_EXTENSION_KEY;
pub const HARMONY_STUDIO_SCHEMA_VERSION: u32 = 1;
pub const CHORD_TRACK_V1_EXTENSION_KEY: &str = "chord_track_v1";

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum HarmonyStudioBridgeError {
    #[error("harmony assistant validation failed: {0}")]
    Validation(String),
    #[error("harmony extension serialization failed: {0}")]
    Serialization(String),
    #[error(
        "harmony extension checksum mismatch: expected {expected:#018x}, actual {actual:#018x}"
    )]
    ChecksumMismatch { expected: u64, actual: u64 },
    #[error("invalid pad index {0}")]
    InvalidPadIndex(u8),
    #[error("chord track v1 adapter error: {0}")]
    ChordTrackAdapter(String),
}

impl From<HarmonyError> for HarmonyStudioBridgeError {
    fn from(value: HarmonyError) -> Self {
        Self::Validation(value.to_string())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct HarmonyExtensionEnvelope {
    schema_version: u32,
    checksum_fnv1a64: u64,
    payload: HarmonyAssistantState,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HarmonyExtensionHealth {
    pub present: bool,
    pub schema_version: Option<u32>,
    pub checksum_valid: bool,
    pub timeline_event_count: usize,
    pub pad_count: usize,
    pub error_detail: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChordTrackV1Event {
    pub start_tick: u64,
    pub duration_ticks: u64,
    pub root_pc: u8,
    pub bass_pc: Option<u8>,
    pub quality: String,
    pub confidence: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChordTrackV1Snapshot {
    pub schema_version: u32,
    pub key_tonic_pc: u8,
    pub key_is_minor: bool,
    pub events: Vec<ChordTrackV1Event>,
}

pub fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    hash
}

fn compute_state_checksum(state: &HarmonyAssistantState) -> Result<u64, HarmonyStudioBridgeError> {
    let bytes = serde_json::to_vec(state)
        .map_err(|err| HarmonyStudioBridgeError::Serialization(err.to_string()))?;
    Ok(fnv1a_64(&bytes))
}

pub fn validate_harmony_assistant_state(
    state: &HarmonyAssistantState,
) -> Result<(), HarmonyStudioBridgeError> {
    validate_harmony_state(state).map_err(HarmonyStudioBridgeError::from)
}

pub fn store_project_harmony_assistant(
    project: &mut Project,
    state: &HarmonyAssistantState,
) -> Result<(), HarmonyStudioBridgeError> {
    validate_harmony_assistant_state(state)?;
    let checksum = compute_state_checksum(state)?;
    let envelope = HarmonyExtensionEnvelope {
        schema_version: HARMONY_STUDIO_SCHEMA_VERSION,
        checksum_fnv1a64: checksum,
        payload: state.clone(),
    };
    let val = serde_json::to_value(&envelope)
        .map_err(|err| HarmonyStudioBridgeError::Serialization(err.to_string()))?;
    project
        .extra_fields
        .insert(HARMONY_STUDIO_EXTENSION_KEY.to_string(), val);
    Ok(())
}

pub fn store_project_harmony_assistant_optional(
    project: &mut Project,
    state: Option<&HarmonyAssistantState>,
) -> Result<(), HarmonyStudioBridgeError> {
    match state {
        Some(st) => store_project_harmony_assistant(project, st),
        None => {
            project.extra_fields.remove(HARMONY_STUDIO_EXTENSION_KEY);
            Ok(())
        }
    }
}

pub fn load_project_harmony_assistant(
    project: &Project,
) -> Result<Option<HarmonyAssistantState>, HarmonyStudioBridgeError> {
    let Some(raw) = project.extra_fields.get(HARMONY_STUDIO_EXTENSION_KEY) else {
        return Ok(None);
    };
    if let Ok(env) = serde_json::from_value::<HarmonyExtensionEnvelope>(raw.clone()) {
        let actual = compute_state_checksum(&env.payload)?;
        if actual != env.checksum_fnv1a64 {
            return Err(HarmonyStudioBridgeError::ChecksumMismatch {
                expected: env.checksum_fnv1a64,
                actual,
            });
        }
        validate_harmony_assistant_state(&env.payload)?;
        return Ok(Some(env.payload));
    }
    let legacy = load_harmony_assistant_state(project).map_err(HarmonyStudioBridgeError::from)?;
    validate_harmony_assistant_state(&legacy)?;
    Ok(Some(legacy))
}

pub fn harmony_assistant_health_check(project: &Project) -> HarmonyExtensionHealth {
    let Some(raw) = project.extra_fields.get(HARMONY_STUDIO_EXTENSION_KEY) else {
        return HarmonyExtensionHealth {
            present: false,
            schema_version: None,
            checksum_valid: true,
            timeline_event_count: 0,
            pad_count: 0,
            error_detail: None,
        };
    };
    if let Ok(env) = serde_json::from_value::<HarmonyExtensionEnvelope>(raw.clone()) {
        let actual = match compute_state_checksum(&env.payload) {
            Ok(c) => c,
            Err(err) => {
                return HarmonyExtensionHealth {
                    present: true,
                    schema_version: Some(env.schema_version),
                    checksum_valid: false,
                    timeline_event_count: 0,
                    pad_count: 0,
                    error_detail: Some(err.to_string()),
                };
            }
        };
        if actual != env.checksum_fnv1a64 {
            return HarmonyExtensionHealth {
                present: true,
                schema_version: Some(env.schema_version),
                checksum_valid: false,
                timeline_event_count: env.payload.timeline_chords.len(),
                pad_count: CHORD_PAD_COUNT,
                error_detail: Some(
                    HarmonyStudioBridgeError::ChecksumMismatch {
                        expected: env.checksum_fnv1a64,
                        actual,
                    }
                    .to_string(),
                ),
            };
        }
        if let Err(err) = validate_harmony_assistant_state(&env.payload) {
            return HarmonyExtensionHealth {
                present: true,
                schema_version: Some(env.schema_version),
                checksum_valid: true,
                timeline_event_count: env.payload.timeline_chords.len(),
                pad_count: CHORD_PAD_COUNT,
                error_detail: Some(err.to_string()),
            };
        }
        return HarmonyExtensionHealth {
            present: true,
            schema_version: Some(env.schema_version),
            checksum_valid: true,
            timeline_event_count: env.payload.timeline_chords.len(),
            pad_count: CHORD_PAD_COUNT,
            error_detail: None,
        };
    }
    match load_harmony_assistant_state(project) {
        Ok(legacy) => HarmonyExtensionHealth {
            present: true,
            schema_version: Some(0),
            checksum_valid: true,
            timeline_event_count: legacy.timeline_chords.len(),
            pad_count: CHORD_PAD_COUNT,
            error_detail: None,
        },
        Err(err) => HarmonyExtensionHealth {
            present: true,
            schema_version: None,
            checksum_valid: false,
            timeline_event_count: 0,
            pad_count: 0,
            error_detail: Some(err.to_string()),
        },
    }
}

pub fn showcase_harmony_assistant_state() -> HarmonyAssistantState {
    let key = KeySignature::new(PitchClass::C, KeyMode::Major);
    let voice_leading = VoiceLeadingConfig::default();
    let pad_bank = default_pad_bank_for_key(key);

    let bar = PPQ * 4;
    let specs: [(u64, PitchClass, ChordQuality); 4] = [
        (0, PitchClass::C, ChordQuality::Major7),
        (bar, PitchClass::A, ChordQuality::Minor7),
        (bar * 2, PitchClass::D, ChordQuality::Minor7),
        (bar * 3, PitchClass::G, ChordQuality::Dominant7),
    ];

    let mut timeline_chords = Vec::with_capacity(specs.len());
    let mut prev_voicing: Vec<u8> = Vec::new();
    for (idx, (start, root, quality)) in specs.into_iter().enumerate() {
        let chord = HarmonyChord::new(root, quality);
        let solved = solve_voice_leading(&prev_voicing, &chord, &voice_leading);
        let voicing = solved.voicing.clone();
        prev_voicing = solved.voicing;
        if let Ok(duration) = TickDuration::new(bar) {
            timeline_chords.push(HarmonyTimelineEvent {
                id: HarmonyEventId::new((idx + 1) as u64),
                start_tick: Tick::new(start),
                duration,
                chord,
                voicing_override: Some(voicing),
            });
        }
    }

    HarmonyAssistantState {
        key,
        timeline_chords,
        pad_bank,
        voice_leading,
        last_voicing: prev_voicing,
    }
}

fn quality_to_chord_track_str(quality: ChordQuality) -> &'static str {
    match quality {
        ChordQuality::Major => "major",
        ChordQuality::Minor => "minor",
        ChordQuality::Diminished => "diminished",
        ChordQuality::Augmented => "augmented",
        ChordQuality::Sus2 => "sus2",
        ChordQuality::Sus4 => "sus4",
        ChordQuality::Major7 => "major7",
        ChordQuality::Minor7 => "minor7",
        ChordQuality::Dominant7 => "dominant7",
        ChordQuality::HalfDiminished7 => "half_diminished7",
        ChordQuality::Ninth => "ninth",
    }
}

fn quality_from_chord_track_str(s: &str) -> ChordQuality {
    match s {
        "minor" | "m" | "min" => ChordQuality::Minor,
        "diminished" | "dim" | "diminished7" | "dim7" => ChordQuality::Diminished,
        "augmented" | "aug" => ChordQuality::Augmented,
        "sus2" => ChordQuality::Sus2,
        "sus4" => ChordQuality::Sus4,
        "major7" | "maj7" => ChordQuality::Major7,
        "minor7" | "m7" => ChordQuality::Minor7,
        "dominant7" | "7" => ChordQuality::Dominant7,
        "half_diminished7" | "m7b5" => ChordQuality::HalfDiminished7,
        "ninth" | "9" | "add9" => ChordQuality::Ninth,
        _ => ChordQuality::Major,
    }
}

pub fn export_harmony_to_chord_track_v1(
    project: &mut Project,
    state: &HarmonyAssistantState,
) -> Result<usize, HarmonyStudioBridgeError> {
    validate_harmony_assistant_state(state)?;
    let events: Vec<ChordTrackV1Event> = state
        .timeline_chords
        .iter()
        .map(|ev| ChordTrackV1Event {
            start_tick: ev.start_tick.get(),
            duration_ticks: ev.duration.get(),
            root_pc: ev.chord.root.semitone(),
            bass_pc: ev.chord.slash_bass.map(PitchClass::semitone),
            quality: quality_to_chord_track_str(ev.chord.quality).to_string(),
            confidence: 1.0,
        })
        .collect();
    let count = events.len();
    let snapshot = ChordTrackV1Snapshot {
        schema_version: 1,
        key_tonic_pc: state.key.tonic.semitone(),
        key_is_minor: matches!(
            state.key.mode,
            KeyMode::NaturalMinor | KeyMode::HarmonicMinor
        ),
        events,
    };
    let val = serde_json::to_value(&snapshot)
        .map_err(|err| HarmonyStudioBridgeError::ChordTrackAdapter(err.to_string()))?;
    project
        .extra_fields
        .insert(CHORD_TRACK_V1_EXTENSION_KEY.to_string(), val);
    Ok(count)
}

pub fn import_chord_track_v1_into_harmony(
    project: &Project,
) -> Result<Option<Vec<HarmonyTimelineEvent>>, HarmonyStudioBridgeError> {
    let Some(raw) = project.extra_fields.get(CHORD_TRACK_V1_EXTENSION_KEY) else {
        return Ok(None);
    };
    let snap: ChordTrackV1Snapshot = serde_json::from_value(raw.clone())
        .map_err(|err| HarmonyStudioBridgeError::ChordTrackAdapter(err.to_string()))?;
    let mut events = Vec::with_capacity(snap.events.len());
    let vl_cfg = VoiceLeadingConfig::default();
    let mut prev: Vec<u8> = Vec::new();
    for (idx, item) in snap.events.iter().enumerate() {
        let root = PitchClass::from_semitone(item.root_pc);
        let quality = quality_from_chord_track_str(&item.quality);
        let mut chord = HarmonyChord::new(root, quality);
        if let Some(b) = item.bass_pc {
            chord.slash_bass = Some(PitchClass::from_semitone(b));
        }
        let solved = solve_voice_leading(&prev, &chord, &vl_cfg);
        let voicing = solved.voicing.clone();
        prev = solved.voicing;
        let duration = TickDuration::new(item.duration_ticks.max(1))
            .map_err(|err| HarmonyStudioBridgeError::ChordTrackAdapter(err.to_string()))?;
        events.push(HarmonyTimelineEvent {
            id: HarmonyEventId::new((idx + 1) as u64),
            start_tick: Tick::new(item.start_tick),
            duration,
            chord,
            voicing_override: Some(voicing),
        });
    }
    Ok(Some(events))
}

pub fn render_pad_audition_notes(
    state: &HarmonyAssistantState,
    pad_index: u8,
    start: Tick,
    duration: TickDuration,
    velocity: MidiVelocity,
    previous_voicing: Option<&[u8]>,
) -> Result<(Vec<MidiNote>, VoiceLeadingResult), HarmonyStudioBridgeError> {
    let idx = usize::from(pad_index);
    let slot = state
        .pad_bank
        .slots
        .get(idx)
        .ok_or(HarmonyStudioBridgeError::InvalidPadIndex(pad_index))?;
    let prev_slice = previous_voicing.unwrap_or(&[]);
    let solved = solve_voice_leading(prev_slice, &slot.chord, &state.voice_leading);
    let (notes, _resolved) = render_pad_to_midi_notes(
        slot,
        previous_voicing,
        &state.voice_leading,
        start,
        duration,
        velocity,
    );
    Ok((notes, solved))
}

pub fn build_midi_clip_from_harmony_pad(
    state: &HarmonyAssistantState,
    clip_id: ClipId,
    pad_index: u8,
    start: Tick,
    duration: TickDuration,
    velocity: MidiVelocity,
) -> Result<MidiClip, HarmonyStudioBridgeError> {
    let (notes, _solved) =
        render_pad_audition_notes(state, pad_index, Tick::new(0), duration, velocity, None)?;
    let name = NonEmptyString::new(format!("和弦垫 {}", pad_index + 1))
        .map_err(|err| HarmonyStudioBridgeError::Validation(err.to_string()))?;
    let mut note_map: BTreeMap<NoteId, MidiNote> = BTreeMap::new();
    for note in notes {
        note_map.insert(note.id, note);
    }
    Ok(MidiClip {
        id: clip_id,
        name,
        start,
        duration,
        notes: note_map,
        extra_fields: BTreeMap::new(),
    })
}
