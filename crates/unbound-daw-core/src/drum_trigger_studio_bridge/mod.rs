use std::collections::BTreeMap;

use thiserror::Error;

use crate::drum_groove_extractor::{
    DrumGrooveGrid, DrumPieceKind as ExtractorDrumPieceKind, ExtractedDrumGrooveTemplate,
    ExtractedDrumMidiTrack,
};
use crate::drum_trigger_model::{
    DrumPieceKind as ModelDrumPieceKind, DrumTriggerCommand, DrumTriggerError,
    DrumTriggerStudioState, DrumTriggerUndoPatch, EXTRA_FIELD_KEY, SCHEMA_VERSION,
    apply_drum_trigger_command, compute_state_fingerprint_fnv1a64, load_drum_trigger_state,
    save_drum_trigger_state, validate_state,
};
use crate::groove_pool::{
    GrooveGrid, GrooveId, GroovePoint, GroovePoolCommand, GroovePoolError, GrooveSourceKind,
    GrooveTemplate, MAX_DURATION_SCALE, MAX_GROOVE_ID_LEN, MAX_GROOVE_NAME_LEN,
    MAX_TIMING_OFFSET_TICKS, MAX_VELOCITY_SCALE, MIN_DURATION_SCALE, MIN_VELOCITY_SCALE,
    apply_groove_pool_command,
};
use crate::id::{ClipId, TrackId};
use crate::model::{
    BusTarget, GainDb, MidiClip, MidiNote, MidiPitch, MidiVelocity, Pan, Project, Track,
};
use crate::patch::{NodeKindId, NonEmptyString, PatchGraph, PatchNode};
use crate::timebase::{Tick, TickDuration};
use crate::{TrackFreezeState, TrackRecordArm};

pub const DEFAULT_DRUM_TRIGGER_SAMPLE_RATE_HZ: u32 = 48_000;
pub const DEFAULT_DRUM_TRIGGER_BPM: f64 = 120.0;

#[derive(Debug, Error, Clone, PartialEq)]
pub enum DrumTriggerBridgeError {
    #[error("drum trigger model error: {0}")]
    Model(#[from] DrumTriggerError),
    #[error("groove pool error: {0}")]
    GroovePool(#[from] GroovePoolError),
    #[error("drum trigger persistence tamper detected: expected {expected:#x}, found {found:#x}")]
    FingerprintMismatch { expected: u64, found: u64 },
    #[error("invalid exported midi track: {0}")]
    InvalidMidiExport(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DrumTriggerProjectHealthReport {
    pub extension_key: &'static str,
    pub schema_version: u32,
    pub channel_count: usize,
    pub fingerprint_fnv1a64: u64,
    pub valid: bool,
}

#[must_use]
pub const fn map_model_piece_to_extractor(piece: ModelDrumPieceKind) -> ExtractorDrumPieceKind {
    match piece {
        ModelDrumPieceKind::Kick => ExtractorDrumPieceKind::Kick,
        ModelDrumPieceKind::SnareTop | ModelDrumPieceKind::SnareBottom => {
            ExtractorDrumPieceKind::Snare
        }
        ModelDrumPieceKind::RackTom => ExtractorDrumPieceKind::RackTom,
        ModelDrumPieceKind::FloorTom => ExtractorDrumPieceKind::FloorTom,
        ModelDrumPieceKind::HiHat => ExtractorDrumPieceKind::HiHatClosed,
        ModelDrumPieceKind::Crash => ExtractorDrumPieceKind::Crash,
        ModelDrumPieceKind::Ride => ExtractorDrumPieceKind::Ride,
        ModelDrumPieceKind::OverheadLeft
        | ModelDrumPieceKind::OverheadRight
        | ModelDrumPieceKind::Room
        | ModelDrumPieceKind::Percussion => ExtractorDrumPieceKind::Rim,
    }
}

pub fn load_or_default_drum_trigger_project(
    project: &Project,
) -> Result<DrumTriggerStudioState, DrumTriggerError> {
    if project.extra_fields.contains_key(EXTRA_FIELD_KEY) {
        load_drum_trigger_state(project)
    } else {
        Ok(DrumTriggerStudioState::with_standard_kit_preset())
    }
}

pub fn save_and_verify_drum_trigger_project(
    project: &mut Project,
    state: &DrumTriggerStudioState,
) -> Result<u64, DrumTriggerBridgeError> {
    validate_state(state)?;
    let expected = compute_state_fingerprint_fnv1a64(state);
    save_drum_trigger_state(project, state)?;
    if !project.extra_fields.contains_key(EXTRA_FIELD_KEY) {
        return Err(DrumTriggerBridgeError::Model(
            DrumTriggerError::SerializationFailed {
                reason: String::from("missing persisted drum_trigger_studio_v1"),
            },
        ));
    }
    let reloaded = load_drum_trigger_state(project)?;
    let found = compute_state_fingerprint_fnv1a64(&reloaded);
    if found != expected {
        return Err(DrumTriggerBridgeError::FingerprintMismatch { expected, found });
    }
    Ok(found)
}

pub fn apply_drum_trigger_command_to_project(
    project: &mut Project,
    cmd: &DrumTriggerCommand,
) -> Result<DrumTriggerUndoPatch, DrumTriggerBridgeError> {
    let mut state = load_or_default_drum_trigger_project(project)?;
    let patch = apply_drum_trigger_command(&mut state, cmd.clone())?;
    let _ = save_and_verify_drum_trigger_project(project, &state)?;
    Ok(patch)
}

#[must_use]
pub fn project_has_drum_trigger_extension(project: &Project) -> bool {
    project.extra_fields.contains_key(EXTRA_FIELD_KEY)
}

#[must_use]
pub fn drum_trigger_project_health_check(project: &Project) -> DrumTriggerProjectHealthReport {
    if !project.extra_fields.contains_key(EXTRA_FIELD_KEY) {
        return DrumTriggerProjectHealthReport {
            extension_key: EXTRA_FIELD_KEY,
            schema_version: SCHEMA_VERSION,
            channel_count: 0,
            fingerprint_fnv1a64: 0,
            valid: true,
        };
    }
    match load_drum_trigger_state(project) {
        Ok(state) => DrumTriggerProjectHealthReport {
            extension_key: EXTRA_FIELD_KEY,
            schema_version: state.schema_version,
            channel_count: state.channels.len(),
            fingerprint_fnv1a64: compute_state_fingerprint_fnv1a64(&state),
            valid: validate_state(&state).is_ok(),
        },
        Err(_) => DrumTriggerProjectHealthReport {
            extension_key: EXTRA_FIELD_KEY,
            schema_version: 0,
            channel_count: 0,
            fingerprint_fnv1a64: 0,
            valid: false,
        },
    }
}

pub fn build_midi_clip_from_extracted_drum_track(
    project: &mut Project,
    track_name: &str,
    extracted: &ExtractedDrumMidiTrack,
) -> Result<(TrackId, ClipId), DrumTriggerBridgeError> {
    let trimmed_track = track_name.trim();
    let track_non_empty = NonEmptyString::new(if trimmed_track.is_empty() {
        "鼓组触发导出 MIDI"
    } else {
        trimmed_track
    })
    .map_err(|err| DrumTriggerBridgeError::InvalidMidiExport(err.to_string()))?;

    let clip_name_raw = if extracted.name.trim().is_empty() {
        "鼓组触发片段"
    } else {
        extracted.name.trim()
    };
    let clip_non_empty = NonEmptyString::new(clip_name_raw)
        .map_err(|err| DrumTriggerBridgeError::InvalidMidiExport(err.to_string()))?;

    let track_id = project
        .id_allocator
        .allocate_track()
        .map_err(|err| DrumTriggerBridgeError::InvalidMidiExport(err.to_string()))?;
    let clip_id = project
        .id_allocator
        .allocate_clip()
        .map_err(|err| DrumTriggerBridgeError::InvalidMidiExport(err.to_string()))?;
    let output_node_id = project
        .id_allocator
        .allocate_patch_node()
        .map_err(|err| DrumTriggerBridgeError::InvalidMidiExport(err.to_string()))?;

    let mut notes = BTreeMap::new();
    let mut max_end_tick: u64 = extracted.total_duration_ticks.max(1);
    for note in &extracted.notes {
        let note_id = project
            .id_allocator
            .allocate_note()
            .map_err(|err| DrumTriggerBridgeError::InvalidMidiExport(err.to_string()))?;
        let pitch = MidiPitch::new(note.pitch.min(127))
            .map_err(|err| DrumTriggerBridgeError::InvalidMidiExport(err.to_string()))?;
        let velocity = MidiVelocity::new(note.velocity.clamp(1, 127))
            .map_err(|err| DrumTriggerBridgeError::InvalidMidiExport(err.to_string()))?;
        let duration_ticks = note.duration_ticks.max(1);
        let duration = TickDuration::new(duration_ticks)
            .map_err(|err| DrumTriggerBridgeError::InvalidMidiExport(err.to_string()))?;
        let end_tick = note.start_tick.saturating_add(duration_ticks);
        if end_tick > max_end_tick {
            max_end_tick = end_tick;
        }
        notes.insert(
            note_id,
            MidiNote {
                id: note_id,
                start_offset: Tick::new(note.start_tick),
                duration,
                pitch,
                velocity,
                extra_fields: BTreeMap::new(),
            },
        );
    }

    let clip_duration = TickDuration::new(max_end_tick.max(1))
        .map_err(|err| DrumTriggerBridgeError::InvalidMidiExport(err.to_string()))?;
    let clip = MidiClip {
        id: clip_id,
        name: clip_non_empty,
        start: Tick::new(0),
        duration: clip_duration,
        notes,
        extra_fields: BTreeMap::new(),
    };

    let mut clips = BTreeMap::new();
    clips.insert(clip_id, clip);

    let gain_db = GainDb::new(0.0)
        .map_err(|err| DrumTriggerBridgeError::InvalidMidiExport(err.to_string()))?;
    let pan =
        Pan::new(0.0).map_err(|err| DrumTriggerBridgeError::InvalidMidiExport(err.to_string()))?;

    let output_kind = NodeKindId::new("builtin.output")
        .map_err(|err| DrumTriggerBridgeError::InvalidMidiExport(err.to_string()))?;
    let patch = PatchGraph::new(PatchNode {
        id: output_node_id,
        kind: output_kind,
        bypass: false,
        params: BTreeMap::new(),
        extra_fields: BTreeMap::new(),
    });

    let track = Track {
        id: track_id,
        name: track_non_empty,
        mute: false,
        solo: false,
        gain_db,
        pan,
        color_index: 3,
        output_target: BusTarget::Master,
        sends: BTreeMap::new(),
        record_arm: TrackRecordArm::default(),
        patch,
        clips,
        audio_clips: BTreeMap::new(),
        freeze_state: TrackFreezeState::Unfrozen,
        extra_fields: BTreeMap::new(),
    };

    project.tracks.insert(track_id, track);
    Ok((track_id, clip_id))
}

const fn map_drum_grid_to_pool_grid(grid: DrumGrooveGrid) -> GrooveGrid {
    match grid {
        DrumGrooveGrid::Eighth => GrooveGrid::Eighth,
        DrumGrooveGrid::Sixteenth => GrooveGrid::Sixteenth,
        DrumGrooveGrid::SixteenthTriplet => GrooveGrid::SixteenthTriplet,
        DrumGrooveGrid::ThirtySecond => GrooveGrid::ThirtySecond,
    }
}

fn sanitize_groove_id_str(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len().min(MAX_GROOVE_ID_LEN));
    for ch in raw.chars() {
        if out.len() >= MAX_GROOVE_ID_LEN {
            break;
        }
        if ch.is_ascii_alphanumeric() || matches!(ch, '_' | '-' | '.') {
            out.push(ch);
        } else if ch.is_whitespace() {
            out.push('_');
        }
    }
    if out.is_empty() {
        String::from("drum_trigger_groove_v1")
    } else {
        out
    }
}

pub fn convert_extracted_drum_groove_to_pool_template(
    extracted: &ExtractedDrumGrooveTemplate,
) -> Result<GrooveTemplate, GroovePoolError> {
    let groove_id = GrooveId::new(sanitize_groove_id_str(&extracted.id))?;
    let trimmed_name = extracted.name.trim();
    let truncated_name: String = if trimmed_name.is_empty() {
        String::from("鼓组提取律动模板")
    } else {
        trimmed_name.chars().take(MAX_GROOVE_NAME_LEN).collect()
    };
    let name = NonEmptyString::new(truncated_name.clone()).map_err(|_| {
        GroovePoolError::InvalidGrooveName {
            name: truncated_name,
        }
    })?;

    let mut points = Vec::with_capacity(extracted.steps.len());
    for step in &extracted.steps {
        let timing = step
            .timing_offset_ticks
            .clamp(-MAX_TIMING_OFFSET_TICKS, MAX_TIMING_OFFSET_TICKS);
        let vel_scale = if step.velocity_scale.is_finite() {
            step.velocity_scale
                .clamp(MIN_VELOCITY_SCALE, MAX_VELOCITY_SCALE)
        } else {
            1.0
        };
        let dur_scale = if step.duration_scale.is_finite() {
            step.duration_scale
                .clamp(MIN_DURATION_SCALE, MAX_DURATION_SCALE)
        } else {
            1.0
        };
        points.push(GroovePoint::new(timing, vel_scale, dur_scale));
    }

    Ok(GrooveTemplate {
        id: groove_id,
        name,
        grid: map_drum_grid_to_pool_grid(extracted.grid),
        source: GrooveSourceKind::ExtractedAudio,
        points,
    })
}

pub fn register_extracted_drum_groove_in_project(
    project: &mut Project,
    extracted: &ExtractedDrumGrooveTemplate,
) -> Result<GrooveId, GroovePoolError> {
    let template = convert_extracted_drum_groove_to_pool_template(extracted)?;
    let id = template.id.clone();
    let _ = apply_groove_pool_command(project, &GroovePoolCommand::UpsertTemplate { template })?;
    Ok(id)
}
