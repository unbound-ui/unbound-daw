use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use unbound_daw_core::bus::BusError;
use unbound_daw_core::sandbox::SandboxError;
use unbound_daw_dsp::DspError;

use crate::error::McpError;
use crate::transport_hardening::TransportHardeningError;

use super::repair_catalog::lookup_repair_template;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StructuredErrorHint {
    pub machine_code: &'static str,
    pub rpc_code: i64,
    pub retryable: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub suggested_tool: Option<&'static str>,
    pub remediation_zh: String,
    #[serde(default)]
    pub context_fields: BTreeMap<String, Value>,
}

pub struct StructuredErrorAdvisor;

impl StructuredErrorAdvisor {
    pub fn advise_mcp(err: &McpError) -> StructuredErrorHint {
        let code = err.machine_code();
        let template = lookup_repair_template(code);
        let mut context_fields = BTreeMap::new();

        match err {
            McpError::InvalidParams {
                field: Some(field), ..
            } => {
                context_fields.insert("field".to_string(), json!(field));
            }
            McpError::BaseRevisionConflict { expected, actual }
            | McpError::Bus(BusError::BaseRevisionConflict { expected, actual }) => {
                context_fields.insert("expected_revision".to_string(), json!(expected.get()));
                context_fields.insert("actual_revision".to_string(), json!(actual.get()));
            }
            McpError::Bus(BusError::RevisionConflict(conflict)) => {
                context_fields.insert(
                    "expected_revision".to_string(),
                    json!(conflict.expected_revision.get()),
                );
                context_fields.insert(
                    "actual_revision".to_string(),
                    json!(conflict.actual_revision.get()),
                );
            }
            McpError::Bus(BusError::TrackFrozenWriteProtected { track_id })
            | McpError::Bus(BusError::TrackAlreadyFrozen(track_id))
            | McpError::Bus(BusError::TrackNotFrozen(track_id))
            | McpError::Bus(BusError::TrackNotFound(track_id))
            | McpError::Bus(BusError::DuplicateTrackId(track_id)) => {
                context_fields.insert("track_id".to_string(), json!(track_id.get()));
            }
            McpError::Bus(BusError::BusNotFound(bus_id))
            | McpError::Bus(BusError::BusInUse(bus_id)) => {
                context_fields.insert("bus_id".to_string(), json!(bus_id.get()));
            }
            McpError::Bus(BusError::RevisionNotFound(rev)) => {
                context_fields.insert("target_revision".to_string(), json!(rev.get()));
            }
            _ => {}
        }

        StructuredErrorHint {
            machine_code: template.machine_code,
            rpc_code: err.rpc_code(),
            retryable: template.retryable,
            suggested_tool: template.suggested_tool,
            remediation_zh: template.remediation_zh.to_string(),
            context_fields,
        }
    }

    pub fn advise_bus(err: &BusError) -> StructuredErrorHint {
        let mut context_fields = BTreeMap::new();
        let code = match err {
            BusError::BaseRevisionConflict { expected, actual } => {
                context_fields.insert("expected_revision".to_string(), json!(expected.get()));
                context_fields.insert("actual_revision".to_string(), json!(actual.get()));
                "base_revision_conflict"
            }
            BusError::RevisionConflict(conflict) => {
                context_fields.insert(
                    "expected_revision".to_string(),
                    json!(conflict.expected_revision.get()),
                );
                context_fields.insert(
                    "actual_revision".to_string(),
                    json!(conflict.actual_revision.get()),
                );
                "base_revision_conflict"
            }
            BusError::TrackFrozenWriteProtected { track_id } => {
                context_fields.insert("track_id".to_string(), json!(track_id.get()));
                "track_frozen_write_protected"
            }
            BusError::TrackAlreadyFrozen(track_id) => {
                context_fields.insert("track_id".to_string(), json!(track_id.get()));
                "track_already_frozen"
            }
            BusError::TrackNotFrozen(track_id) => {
                context_fields.insert("track_id".to_string(), json!(track_id.get()));
                "track_not_frozen"
            }
            BusError::TrackNotFound(track_id) => {
                context_fields.insert("track_id".to_string(), json!(track_id.get()));
                "track_not_found"
            }
            BusError::DuplicateTrackId(track_id) => {
                context_fields.insert("track_id".to_string(), json!(track_id.get()));
                "duplicate_track_id"
            }
            BusError::ClipNotFound { .. } => "clip_not_found",
            BusError::DuplicateClipId { .. } => "duplicate_clip_id",
            BusError::NoteNotFound { .. } => "note_not_found",
            BusError::BusNotFound(bus_id) => {
                context_fields.insert("bus_id".to_string(), json!(bus_id.get()));
                "bus_not_found"
            }
            BusError::BusInUse(bus_id) => {
                context_fields.insert("bus_id".to_string(), json!(bus_id.get()));
                "bus_in_use"
            }
            BusError::PatchNodeNotFound { .. } => "patch_node_not_found",
            BusError::AutomationLaneNotFound(_) => "automation_lane_not_found",
            BusError::AudioAssetNotFound(_) => "audio_asset_not_found",
            BusError::AudioClipNotFound { .. } => "audio_clip_not_found",
            BusError::RevisionNotFound(rev) => {
                context_fields.insert("target_revision".to_string(), json!(rev.get()));
                "revision_not_found"
            }
            BusError::EmptyTransaction => "empty_transaction",
            BusError::NothingToUndo => "nothing_to_undo",
            BusError::NothingToRedo => "nothing_to_redo",
            _ => "model_invariant_violation",
        };
        let template = lookup_repair_template(code);
        StructuredErrorHint {
            machine_code: template.machine_code,
            rpc_code: template.rpc_code,
            retryable: template.retryable,
            suggested_tool: template.suggested_tool,
            remediation_zh: template.remediation_zh.to_string(),
            context_fields,
        }
    }

    pub fn advise_sandbox(err: &SandboxError) -> StructuredErrorHint {
        let mut context_fields = BTreeMap::new();
        let code = match err {
            SandboxError::SlotAlreadyOpen(slot) => {
                context_fields.insert("slot".to_string(), json!(format!("{slot:?}")));
                "sandbox_slot_already_open"
            }
            SandboxError::SlotNotOpen(slot) => {
                context_fields.insert("slot".to_string(), json!(format!("{slot:?}")));
                "sandbox_slot_not_open"
            }
            SandboxError::MissingDependencies(deps) => {
                context_fields.insert("missing_count".to_string(), json!(deps.len()));
                "sandbox_missing_dependencies"
            }
            SandboxError::RebaseConflict(report) => {
                context_fields.insert(
                    "current_revision".to_string(),
                    json!(report.current_revision.get()),
                );
                "sandbox_rebase_conflict"
            }
            SandboxError::HardGateBlocked { .. }
            | SandboxError::GateWarningRequiresConfirmation { .. } => "acoustic_gate_failed",
            SandboxError::Bus(bus_err) => return Self::advise_bus(bus_err),
            _ => "invalid_params",
        };
        let template = lookup_repair_template(code);
        StructuredErrorHint {
            machine_code: template.machine_code,
            rpc_code: template.rpc_code,
            retryable: template.retryable,
            suggested_tool: template.suggested_tool,
            remediation_zh: template.remediation_zh.to_string(),
            context_fields,
        }
    }

    pub fn advise_dsp(err: &DspError) -> StructuredErrorHint {
        let code = match err {
            DspError::UnsupportedNodeKind(_) => "unsupported_node_kind",
            DspError::InvalidParamValue { .. } => "invalid_param_value",
            DspError::InvalidRenderRange { .. } | DspError::InvalidLoopRange { .. } => {
                "invalid_render_range"
            }
            DspError::Timebase(_) | DspError::TempoMap(_) => "timebase_error",
            DspError::Patch(_) => "patch_invariant_violation",
            DspError::Value(_) => "invalid_value",
            DspError::Model(_) => "model_invariant_violation",
            DspError::Io(_) | DspError::Wav(_) => "persistence_error",
        };
        let template = lookup_repair_template(code);
        StructuredErrorHint {
            machine_code: template.machine_code,
            rpc_code: template.rpc_code,
            retryable: template.retryable,
            suggested_tool: template.suggested_tool,
            remediation_zh: template.remediation_zh.to_string(),
            context_fields: BTreeMap::new(),
        }
    }

    pub fn advise_transport(err: &TransportHardeningError) -> StructuredErrorHint {
        let mut context_fields = BTreeMap::new();
        let code = match err {
            TransportHardeningError::FrameTooLarge { limit_bytes } => {
                context_fields.insert("limit_bytes".to_string(), json!(limit_bytes));
                "frame_too_large"
            }
            TransportHardeningError::MaxDepthExceeded { max_depth } => {
                context_fields.insert("max_depth".to_string(), json!(max_depth));
                "json_max_depth_exceeded"
            }
            TransportHardeningError::StringTooLong { max_string_bytes } => {
                context_fields.insert("max_string_bytes".to_string(), json!(max_string_bytes));
                "json_string_too_long"
            }
            TransportHardeningError::CollectionTooLarge {
                max_collection_items,
            } => {
                context_fields.insert(
                    "max_collection_items".to_string(),
                    json!(max_collection_items),
                );
                "json_collection_too_large"
            }
            TransportHardeningError::RequestTimeout { timeout_ms } => {
                context_fields.insert("timeout_ms".to_string(), json!(timeout_ms));
                "request_timeout"
            }
            TransportHardeningError::RequestCancelled => "request_cancelled",
            TransportHardeningError::InvalidFrameLimit { .. } => "invalid_params",
            TransportHardeningError::InvalidUtf8(_)
            | TransportHardeningError::MalformedJson { .. } => "parse_error",
            TransportHardeningError::Io(_) => "internal_error",
        };
        let template = lookup_repair_template(code);
        StructuredErrorHint {
            machine_code: template.machine_code,
            rpc_code: template.rpc_code,
            retryable: template.retryable,
            suggested_tool: template.suggested_tool,
            remediation_zh: template.remediation_zh.to_string(),
            context_fields,
        }
    }
}
