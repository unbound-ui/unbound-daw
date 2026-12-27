use serde::Deserialize;
use serde_json::{Value, json};
use unbound_daw_core::bus::Command;
use unbound_daw_core::id::ProjectRevision;
use unbound_daw_core::patch::NonEmptyString;
use unbound_daw_core::preview::PreviewSlot;

use crate::error::McpError;
use crate::service::McpSessionHost;
use crate::tools::{EmptyArgs, parse_args};

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct PreviewBeginArgs {
    label: String,
    commands: Vec<Command>,
    #[serde(default)]
    expected_revision: Option<ProjectRevision>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct PreviewApplyArgs {
    label: String,
    commands: Vec<Command>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct PreviewSwitchSlotArgs {
    slot: PreviewSlot,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct RollbackToRevisionArgs {
    target_revision: ProjectRevision,
    #[serde(default)]
    label: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "source", rename_all = "snake_case", deny_unknown_fields)]
enum ExportDiffOverlayArgs {
    Preview {},
    Revisions {
        from_revision: ProjectRevision,
        to_revision: ProjectRevision,
    },
}

pub fn preview_begin(host: &mut McpSessionHost, arguments: Value) -> Result<Value, McpError> {
    let args: PreviewBeginArgs = parse_args(arguments)?;
    let label = NonEmptyString::new(args.label)
        .map_err(|err| McpError::invalid_field("label", err.to_string()))?;
    host.preview_begin(label, args.commands, args.expected_revision)
}

pub fn preview_apply(host: &mut McpSessionHost, arguments: Value) -> Result<Value, McpError> {
    let args: PreviewApplyArgs = parse_args(arguments)?;
    let label = NonEmptyString::new(args.label)
        .map_err(|err| McpError::invalid_field("label", err.to_string()))?;
    host.preview_apply(label, args.commands)
}

pub fn preview_switch_slot(host: &mut McpSessionHost, arguments: Value) -> Result<Value, McpError> {
    let args: PreviewSwitchSlotArgs = parse_args(arguments)?;
    host.preview_switch_slot(args.slot)
}

pub fn preview_diff(host: &McpSessionHost, arguments: Value) -> Result<Value, McpError> {
    let _: EmptyArgs = parse_args(arguments)?;
    host.preview_diff()
}

pub fn export_diff_overlay(host: &McpSessionHost, arguments: Value) -> Result<Value, McpError> {
    let args: ExportDiffOverlayArgs = parse_args(arguments)?;
    let overlay = match args {
        ExportDiffOverlayArgs::Preview {} => host
            .preview_diff_overlay()
            .ok_or(McpError::PreviewSessionMissing)?,
        ExportDiffOverlayArgs::Revisions {
            from_revision,
            to_revision,
        } => host.export_diff_overlay_revisions(from_revision, to_revision)?,
    };
    serde_json::to_value(overlay).map_err(McpError::Serde)
}

pub fn preview_commit(host: &mut McpSessionHost, arguments: Value) -> Result<Value, McpError> {
    let _: EmptyArgs = parse_args(arguments)?;
    host.preview_commit()
}

pub fn preview_discard(host: &mut McpSessionHost, arguments: Value) -> Result<Value, McpError> {
    let _: EmptyArgs = parse_args(arguments)?;
    host.preview_discard()
}

pub fn history_undo(host: &mut McpSessionHost, arguments: Value) -> Result<Value, McpError> {
    let _: EmptyArgs = parse_args(arguments)?;
    let outcome = host.history_undo()?;
    Ok(json!({
        "action": "undo",
        "outcome": outcome,
    }))
}

pub fn history_redo(host: &mut McpSessionHost, arguments: Value) -> Result<Value, McpError> {
    let _: EmptyArgs = parse_args(arguments)?;
    let outcome = host.history_redo()?;
    Ok(json!({
        "action": "redo",
        "outcome": outcome,
    }))
}

pub fn history_rollback_to_revision(
    host: &mut McpSessionHost,
    arguments: Value,
) -> Result<Value, McpError> {
    let args: RollbackToRevisionArgs = parse_args(arguments)?;
    let raw_label = args
        .label
        .unwrap_or_else(|| format!("Rollback to revision {}", args.target_revision.get()));
    let label = NonEmptyString::new(raw_label)
        .map_err(|err| McpError::invalid_field("label", err.to_string()))?;
    let outcome = host.history_rollback_to_revision(args.target_revision, label)?;
    Ok(json!({
        "action": "rollback",
        "target_revision": args.target_revision,
        "outcome": outcome,
    }))
}
