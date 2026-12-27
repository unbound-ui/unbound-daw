use std::collections::BTreeMap;

use serde::Deserialize;
use serde_json::{Value, json};
use unbound_daw_core::bus::Command;
use unbound_daw_core::id::{ClipId, NoteId, ProjectRevision, TrackId};
use unbound_daw_core::model::{MidiNote, MidiPitch, MidiVelocity};
use unbound_daw_core::patch::NonEmptyString;
use unbound_daw_core::timebase::Tick;

use crate::error::McpError;
use crate::service::McpSessionHost;
use crate::tools::transaction::{non_empty_label, parse_duration};
use crate::tools::{ExecutionMode, parse_args};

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
