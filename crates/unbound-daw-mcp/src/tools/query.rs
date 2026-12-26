use serde::Deserialize;
use serde_json::{Value, json};
use unbound_daw_core::id::TrackId;

use crate::error::McpError;
use crate::resources::{
    build_dsp_registry_value, build_history_value, build_project_snapshot_value, build_tracks_value,
};
use crate::service::McpSessionHost;
use crate::tools::{EmptyArgs, parse_args};

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct GetTrackDetailArgs {
    track_id: TrackId,
}

pub fn get_project_snapshot(host: &McpSessionHost, arguments: Value) -> Result<Value, McpError> {
    let _: EmptyArgs = parse_args(arguments)?;
    let snapshot = host.bus().snapshot();
    build_project_snapshot_value(&snapshot)
}

pub fn list_tracks(host: &McpSessionHost, arguments: Value) -> Result<Value, McpError> {
    let _: EmptyArgs = parse_args(arguments)?;
    let snapshot = host.bus().snapshot();
    build_tracks_value(&snapshot)
}

pub fn get_track_detail(host: &McpSessionHost, arguments: Value) -> Result<Value, McpError> {
    let args: GetTrackDetailArgs = parse_args(arguments)?;
    let snapshot = host.bus().snapshot();
    let track = snapshot.tracks.get(&args.track_id).ok_or_else(|| {
        McpError::EntityNotFound(format!("track {} not found", args.track_id.get()))
    })?;
    Ok(json!({
        "revision": snapshot.revision,
        "track": track,
    }))
}

pub fn list_dsp_nodes(host: &McpSessionHost, arguments: Value) -> Result<Value, McpError> {
    let _: EmptyArgs = parse_args(arguments)?;
    build_dsp_registry_value(host.registry())
}

pub fn get_history(host: &McpSessionHost, arguments: Value) -> Result<Value, McpError> {
    let _: EmptyArgs = parse_args(arguments)?;
    build_history_value(host)
}
