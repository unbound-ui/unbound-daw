use std::collections::BTreeMap;

use serde::Deserialize;
use serde_json::{Value, json};
use unbound_daw_core::bus::Command;
use unbound_daw_core::id::{ClipId, NoteId, PatchNodeId, ProjectRevision, TrackId};
use unbound_daw_core::model::{BusTarget, GainDb, MidiNote, MidiPitch, MidiVelocity, Pan};
use unbound_daw_core::patch::{
    NodeKindId, NonEmptyString, ParamKey, ParamValue, PatchGraph, PatchNode,
};
use unbound_daw_core::timebase::{Tick, TickDuration};
use unbound_daw_dsp::NODE_KIND_OUTPUT;

use crate::error::McpError;
use crate::service::McpSessionHost;
use crate::tools::{ExecutionMode, parse_args};

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct ApplyTransactionArgs {
    label: String,
    commands: Vec<Command>,
    #[serde(default)]
    expected_revision: Option<ProjectRevision>,
    #[serde(default)]
    mode: ExecutionMode,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct UpsertTrackArgs {
    #[serde(default)]
    track_id: Option<TrackId>,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    gain_db: Option<f64>,
    #[serde(default)]
    pan: Option<f64>,
    #[serde(default)]
    mute: Option<bool>,
    #[serde(default)]
    solo: Option<bool>,
    #[serde(default)]
    color_index: Option<u8>,
    #[serde(default)]
    patch: Option<PatchGraph>,
    #[serde(default)]
    label: Option<String>,
    #[serde(default)]
    expected_revision: Option<ProjectRevision>,
    #[serde(default)]
    mode: ExecutionMode,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct RemoveTrackArgs {
    track_id: TrackId,
    #[serde(default)]
    label: Option<String>,
    #[serde(default)]
    expected_revision: Option<ProjectRevision>,
    #[serde(default)]
    mode: ExecutionMode,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct SetTrackMixArgs {
    track_id: TrackId,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    mute: Option<bool>,
    #[serde(default)]
    solo: Option<bool>,
    #[serde(default)]
    gain_db: Option<f64>,
    #[serde(default)]
    pan: Option<f64>,
    #[serde(default)]
    color_index: Option<u8>,
    #[serde(default)]
    output_target: Option<BusTarget>,
    #[serde(default)]
    label: Option<String>,
    #[serde(default)]
    expected_revision: Option<ProjectRevision>,
    #[serde(default)]
    mode: ExecutionMode,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct UpsertMidiClipArgs {
    track_id: TrackId,
    #[serde(default)]
    clip_id: Option<ClipId>,
    #[serde(default)]
    name: Option<String>,
    start: u64,
    duration: u64,
    #[serde(default)]
    label: Option<String>,
    #[serde(default)]
    expected_revision: Option<ProjectRevision>,
    #[serde(default)]
    mode: ExecutionMode,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct RemoveMidiClipArgs {
    track_id: TrackId,
    clip_id: ClipId,
    #[serde(default)]
    label: Option<String>,
    #[serde(default)]
    expected_revision: Option<ProjectRevision>,
    #[serde(default)]
    mode: ExecutionMode,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct AddNoteInput {
    #[serde(default)]
    id: Option<NoteId>,
    start_offset: u64,
    duration: u64,
    pitch: u8,
    velocity: u8,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct UpdateNoteInput {
    id: NoteId,
    start_offset: u64,
    duration: u64,
    pitch: u8,
    velocity: u8,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct EditMidiNotesArgs {
    track_id: TrackId,
    clip_id: ClipId,
    #[serde(default)]
    add: Vec<AddNoteInput>,
    #[serde(default)]
    update: Vec<UpdateNoteInput>,
    #[serde(default)]
    remove: Vec<NoteId>,
    #[serde(default)]
    label: Option<String>,
    #[serde(default)]
    expected_revision: Option<ProjectRevision>,
    #[serde(default)]
    mode: ExecutionMode,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct SetPatchParamArgs {
    track_id: TrackId,
    node_id: PatchNodeId,
    key: String,
    value: ParamValue,
    #[serde(default)]
    label: Option<String>,
    #[serde(default)]
    expected_revision: Option<ProjectRevision>,
    #[serde(default)]
    mode: ExecutionMode,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct SetPatchBypassArgs {
    track_id: TrackId,
    node_id: PatchNodeId,
    bypass: bool,
    #[serde(default)]
    label: Option<String>,
    #[serde(default)]
    expected_revision: Option<ProjectRevision>,
    #[serde(default)]
    mode: ExecutionMode,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct ReplaceTrackPatchArgs {
    track_id: TrackId,
    patch: PatchGraph,
    #[serde(default)]
    label: Option<String>,
    #[serde(default)]
    expected_revision: Option<ProjectRevision>,
    #[serde(default)]
    mode: ExecutionMode,
}

fn non_empty_label(label: Option<String>, fallback: &str) -> Result<NonEmptyString, McpError> {
    let raw = label.unwrap_or_else(|| fallback.to_string());
    NonEmptyString::new(raw).map_err(|err| McpError::invalid_field("label", err.to_string()))
}

fn parse_gain(value: f64) -> Result<GainDb, McpError> {
    GainDb::new(value).map_err(|err| McpError::invalid_field("gain_db", err.to_string()))
}

fn parse_pan(value: f64) -> Result<Pan, McpError> {
    Pan::new(value).map_err(|err| McpError::invalid_field("pan", err.to_string()))
}

fn parse_duration(field: &str, ticks: u64) -> Result<TickDuration, McpError> {
    TickDuration::new(ticks).map_err(|err| McpError::invalid_field(field, err.to_string()))
}

fn build_note(
    id: NoteId,
    start_offset: u64,
    duration: u64,
    pitch: u8,
    velocity: u8,
) -> Result<MidiNote, McpError> {
    Ok(MidiNote {
        id,
        start_offset: Tick::new(start_offset),
        duration: parse_duration("duration", duration)?,
        pitch: MidiPitch::new(pitch)
            .map_err(|err| McpError::invalid_field("pitch", err.to_string()))?,
        velocity: MidiVelocity::new(velocity)
            .map_err(|err| McpError::invalid_field("velocity", err.to_string()))?,
        extra_fields: BTreeMap::new(),
    })
}

pub fn apply_transaction(host: &mut McpSessionHost, arguments: Value) -> Result<Value, McpError> {
    let args: ApplyTransactionArgs = parse_args(arguments)?;
    let label = NonEmptyString::new(args.label)
        .map_err(|err| McpError::invalid_field("label", err.to_string()))?;
    host.execute_commands(label, args.commands, args.expected_revision, args.mode)
}

pub fn upsert_track(host: &mut McpSessionHost, arguments: Value) -> Result<Value, McpError> {
    let args: UpsertTrackArgs = parse_args(arguments)?;
    let base = host.working_snapshot(args.mode);
    let mut alloc = base.id_allocator.clone();
    let existing = args
        .track_id
        .is_some_and(|tid| base.tracks.contains_key(&tid));

    let mut commands = Vec::new();
    let resolved_track_id: TrackId;

    if existing {
        let track_id = args
            .track_id
            .ok_or_else(|| McpError::invalid_field("track_id", "missing track_id"))?;
        resolved_track_id = track_id;

        let parsed_name = args
            .name
            .map(NonEmptyString::new)
            .transpose()
            .map_err(|err| McpError::invalid_field("name", err.to_string()))?;
        let parsed_gain = args.gain_db.map(parse_gain).transpose()?;
        let parsed_pan = args.pan.map(parse_pan).transpose()?;

        if parsed_name.is_some()
            || args.mute.is_some()
            || args.solo.is_some()
            || parsed_gain.is_some()
            || parsed_pan.is_some()
        {
            commands.push(Command::SetTrackParams {
                track_id,
                name: parsed_name,
                mute: args.mute,
                solo: args.solo,
                gain_db: parsed_gain,
                pan: parsed_pan,
            });
        }
        if let Some(color_index) = args.color_index {
            commands.push(Command::SetTrackColor {
                track_id,
                color_index,
            });
        }
        if let Some(patch) = args.patch {
            commands.push(Command::ReplaceTrackPatch { track_id, patch });
        }
        if commands.is_empty() {
            return Err(McpError::invalid_params(
                "updating an existing track requires at least one mutable field",
            ));
        }
    } else {
        let track_id = match args.track_id {
            Some(tid) => {
                alloc
                    .ensure_above(tid.get())
                    .map_err(|err| McpError::Bus(err.into()))?;
                tid
            }
            None => alloc
                .allocate_track()
                .map_err(|err| McpError::Bus(err.into()))?,
        };
        resolved_track_id = track_id;

        let name = match args.name {
            Some(n) => NonEmptyString::new(n)
                .map_err(|err| McpError::invalid_field("name", err.to_string()))?,
            None => {
                return Err(McpError::invalid_field(
                    "name",
                    "name is required when creating a new track",
                ));
            }
        };
        let gain_db = parse_gain(args.gain_db.unwrap_or(0.0))?;
        let pan = parse_pan(args.pan.unwrap_or(0.0))?;
        let patch = match args.patch {
            Some(patch) => patch,
            None => {
                let output_id = alloc
                    .allocate_patch_node()
                    .map_err(|err| McpError::Bus(err.into()))?;
                let output_kind = NodeKindId::new(NODE_KIND_OUTPUT)?;
                PatchGraph::new(PatchNode {
                    id: output_id,
                    kind: output_kind,
                    bypass: false,
                    params: BTreeMap::new(),
                    extra_fields: BTreeMap::new(),
                })
            }
        };

        commands.push(Command::AddTrack {
            track_id,
            name,
            gain_db,
            pan,
            patch,
        });
        if args.mute.is_some() || args.solo.is_some() {
            commands.push(Command::SetTrackParams {
                track_id,
                name: None,
                mute: args.mute,
                solo: args.solo,
                gain_db: None,
                pan: None,
            });
        }
        if let Some(color_index) = args.color_index {
            commands.push(Command::SetTrackColor {
                track_id,
                color_index,
            });
        }
    }

    let label = non_empty_label(args.label, "Upsert track")?;
    let mut outcome = host.execute_commands(label, commands, args.expected_revision, args.mode)?;
    if let Some(obj) = outcome.as_object_mut() {
        obj.insert("track_id".to_string(), json!(resolved_track_id));
        obj.insert("created".to_string(), json!(!existing));
    }
    Ok(outcome)
}

pub fn remove_track(host: &mut McpSessionHost, arguments: Value) -> Result<Value, McpError> {
    let args: RemoveTrackArgs = parse_args(arguments)?;
    let label = non_empty_label(args.label, "Remove track")?;
    host.execute_commands(
        label,
        vec![Command::RemoveTrack {
            track_id: args.track_id,
        }],
        args.expected_revision,
        args.mode,
    )
}

pub fn set_track_mix(host: &mut McpSessionHost, arguments: Value) -> Result<Value, McpError> {
    let args: SetTrackMixArgs = parse_args(arguments)?;
    let parsed_name = args
        .name
        .map(NonEmptyString::new)
        .transpose()
        .map_err(|err| McpError::invalid_field("name", err.to_string()))?;
    let parsed_gain = args.gain_db.map(parse_gain).transpose()?;
    let parsed_pan = args.pan.map(parse_pan).transpose()?;

    let mut commands = Vec::new();
    if parsed_name.is_some()
        || args.mute.is_some()
        || args.solo.is_some()
        || parsed_gain.is_some()
        || parsed_pan.is_some()
    {
        commands.push(Command::SetTrackParams {
            track_id: args.track_id,
            name: parsed_name,
            mute: args.mute,
            solo: args.solo,
            gain_db: parsed_gain,
            pan: parsed_pan,
        });
    }
    if let Some(color_index) = args.color_index {
        commands.push(Command::SetTrackColor {
            track_id: args.track_id,
            color_index,
        });
    }
    if let Some(output_target) = args.output_target {
        commands.push(Command::SetTrackOutput {
            track_id: args.track_id,
            output_target,
        });
    }
    if commands.is_empty() {
        return Err(McpError::invalid_params(
            "daw_set_track_mix requires at least one mix parameter",
        ));
    }

    let label = non_empty_label(args.label, "Update track mix")?;
    host.execute_commands(label, commands, args.expected_revision, args.mode)
}

pub fn upsert_midi_clip(host: &mut McpSessionHost, arguments: Value) -> Result<Value, McpError> {
    let args: UpsertMidiClipArgs = parse_args(arguments)?;
    let base = host.working_snapshot(args.mode);
    let mut alloc = base.id_allocator.clone();
    let duration = parse_duration("duration", args.duration)?;
    let start = Tick::new(args.start);

    let existing = args.clip_id.is_some_and(|cid| {
        base.tracks
            .get(&args.track_id)
            .is_some_and(|track| track.clips.contains_key(&cid))
    });

    let mut commands = Vec::new();
    let resolved_clip_id: ClipId;

    if existing {
        let clip_id = args
            .clip_id
            .ok_or_else(|| McpError::invalid_field("clip_id", "missing clip_id"))?;
        resolved_clip_id = clip_id;
        commands.push(Command::MoveMidiClip {
            track_id: args.track_id,
            clip_id,
            start,
            duration,
        });
        if let Some(name) = args.name {
            let parsed_name = NonEmptyString::new(name)
                .map_err(|err| McpError::invalid_field("name", err.to_string()))?;
            commands.push(Command::RenameMidiClip {
                track_id: args.track_id,
                clip_id,
                name: parsed_name,
            });
        }
    } else {
        let clip_id = match args.clip_id {
            Some(cid) => cid,
            None => alloc
                .allocate_clip()
                .map_err(|err| McpError::Bus(err.into()))?,
        };
        resolved_clip_id = clip_id;
        let name = NonEmptyString::new(args.name.unwrap_or_else(|| "MIDI Clip".to_string()))
            .map_err(|err| McpError::invalid_field("name", err.to_string()))?;
        commands.push(Command::AddMidiClip {
            track_id: args.track_id,
            clip_id,
            name,
            start,
            duration,
        });
    }

    let label = non_empty_label(args.label, "Upsert MIDI clip")?;
    let mut outcome = host.execute_commands(label, commands, args.expected_revision, args.mode)?;
    if let Some(obj) = outcome.as_object_mut() {
        obj.insert("clip_id".to_string(), json!(resolved_clip_id));
        obj.insert("created".to_string(), json!(!existing));
    }
    Ok(outcome)
}

pub fn remove_midi_clip(host: &mut McpSessionHost, arguments: Value) -> Result<Value, McpError> {
    let args: RemoveMidiClipArgs = parse_args(arguments)?;
    let label = non_empty_label(args.label, "Remove MIDI clip")?;
    host.execute_commands(
        label,
        vec![Command::RemoveMidiClip {
            track_id: args.track_id,
            clip_id: args.clip_id,
        }],
        args.expected_revision,
        args.mode,
    )
}

pub fn edit_midi_notes(host: &mut McpSessionHost, arguments: Value) -> Result<Value, McpError> {
    let args: EditMidiNotesArgs = parse_args(arguments)?;
    if args.add.is_empty() && args.update.is_empty() && args.remove.is_empty() {
        return Err(McpError::invalid_params(
            "daw_edit_midi_notes requires at least one add, update, or remove entry",
        ));
    }

    let base = host.working_snapshot(args.mode);
    let mut alloc = base.id_allocator.clone();
    let mut commands = Vec::new();
    let mut allocated_note_ids = Vec::new();

    for note_id in args.remove {
        commands.push(Command::RemoveMidiNote {
            track_id: args.track_id,
            clip_id: args.clip_id,
            note_id,
        });
    }

    for entry in args.update {
        let note = build_note(
            entry.id,
            entry.start_offset,
            entry.duration,
            entry.pitch,
            entry.velocity,
        )?;
        commands.push(Command::UpdateMidiNote {
            track_id: args.track_id,
            clip_id: args.clip_id,
            note,
        });
    }

    for entry in args.add {
        let note_id = match entry.id {
            Some(id) => {
                alloc
                    .ensure_above(id.get())
                    .map_err(|err| McpError::Bus(err.into()))?;
                id
            }
            None => alloc
                .allocate_note()
                .map_err(|err| McpError::Bus(err.into()))?,
        };
        allocated_note_ids.push(note_id);
        let note = build_note(
            note_id,
            entry.start_offset,
            entry.duration,
            entry.pitch,
            entry.velocity,
        )?;
        commands.push(Command::AddMidiNote {
            track_id: args.track_id,
            clip_id: args.clip_id,
            note,
        });
    }

    let label = non_empty_label(args.label, "Edit MIDI notes")?;
    let mut outcome = host.execute_commands(label, commands, args.expected_revision, args.mode)?;
    if let Some(obj) = outcome.as_object_mut() {
        obj.insert("allocated_note_ids".to_string(), json!(allocated_note_ids));
    }
    Ok(outcome)
}

pub fn set_patch_param(host: &mut McpSessionHost, arguments: Value) -> Result<Value, McpError> {
    let args: SetPatchParamArgs = parse_args(arguments)?;
    let key =
        ParamKey::new(args.key).map_err(|err| McpError::invalid_field("key", err.to_string()))?;
    let label = non_empty_label(args.label, "Set patch parameter")?;
    host.execute_commands(
        label,
        vec![Command::SetPatchNodeParam {
            track_id: args.track_id,
            node_id: args.node_id,
            key,
            value: args.value,
        }],
        args.expected_revision,
        args.mode,
    )
}

pub fn set_patch_bypass(host: &mut McpSessionHost, arguments: Value) -> Result<Value, McpError> {
    let args: SetPatchBypassArgs = parse_args(arguments)?;
    let label = non_empty_label(args.label, "Set patch bypass")?;
    host.execute_commands(
        label,
        vec![Command::SetPatchNodeBypass {
            track_id: args.track_id,
            node_id: args.node_id,
            bypass: args.bypass,
        }],
        args.expected_revision,
        args.mode,
    )
}

pub fn replace_track_patch(host: &mut McpSessionHost, arguments: Value) -> Result<Value, McpError> {
    let args: ReplaceTrackPatchArgs = parse_args(arguments)?;
    let label = non_empty_label(args.label, "Replace track patch")?;
    host.execute_commands(
        label,
        vec![Command::ReplaceTrackPatch {
            track_id: args.track_id,
            patch: args.patch,
        }],
        args.expected_revision,
        args.mode,
    )
}
