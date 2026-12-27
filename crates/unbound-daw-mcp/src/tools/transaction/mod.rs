mod midi;
mod patch;

use std::collections::BTreeMap;

use serde::Deserialize;
use serde_json::{Value, json};
use unbound_daw_core::bus::Command;
use unbound_daw_core::id::{ProjectRevision, TrackId};
use unbound_daw_core::model::{BusTarget, GainDb, Pan};
use unbound_daw_core::patch::{NodeKindId, NonEmptyString, PatchGraph, PatchNode};
use unbound_daw_core::timebase::TickDuration;
use unbound_daw_dsp::NODE_KIND_OUTPUT;

use crate::error::McpError;
use crate::service::McpSessionHost;
use crate::tools::{ExecutionMode, parse_args};

pub use midi::{edit_midi_notes, remove_midi_clip, upsert_midi_clip};
pub use patch::{replace_track_patch, set_patch_bypass, set_patch_param};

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

pub(super) fn non_empty_label(
    label: Option<String>,
    fallback: &str,
) -> Result<NonEmptyString, McpError> {
    let raw = label.unwrap_or_else(|| fallback.to_string());
    NonEmptyString::new(raw).map_err(|err| McpError::invalid_field("label", err.to_string()))
}

fn parse_gain(value: f64) -> Result<GainDb, McpError> {
    GainDb::new(value).map_err(|err| McpError::invalid_field("gain_db", err.to_string()))
}

fn parse_pan(value: f64) -> Result<Pan, McpError> {
    Pan::new(value).map_err(|err| McpError::invalid_field("pan", err.to_string()))
}

pub(super) fn parse_duration(field: &str, ticks: u64) -> Result<TickDuration, McpError> {
    TickDuration::new(ticks).map_err(|err| McpError::invalid_field(field, err.to_string()))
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
