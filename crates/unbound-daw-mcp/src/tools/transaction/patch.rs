use serde::Deserialize;
use serde_json::Value;
use unbound_daw_core::bus::Command;
use unbound_daw_core::id::{PatchNodeId, ProjectRevision, TrackId};
use unbound_daw_core::patch::{ParamKey, ParamValue, PatchGraph};

use crate::error::McpError;
use crate::service::McpSessionHost;
use crate::tools::transaction::non_empty_label;
use crate::tools::{ExecutionMode, parse_args};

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
