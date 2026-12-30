use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use thiserror::Error;
use unbound_daw_core::acoustic::{AcousticGateVerdict, AcousticPolicyError, ExportAcousticSummary};
use unbound_daw_core::ai_session_journal::JournalError;
use unbound_daw_core::automix::AutoMixConfigError;
use unbound_daw_core::bus::BusError;
use unbound_daw_core::id::ProjectRevision;
use unbound_daw_core::model::ModelError;
use unbound_daw_core::patch::{PatchError, ValueError};
use unbound_daw_core::persistence::PersistError;
use unbound_daw_core::sampler_mastering::SamplerMasteringError;
use unbound_daw_core::sandbox::SandboxError;
use unbound_daw_core::timebase::TimebaseError;
use unbound_daw_dsp::DspError;

use crate::batch_plan_preview::BatchPlanError;
use crate::tiered_query::TieredQueryError;
use crate::transport_hardening::{
    ERR_REQUEST_CANCELLED, ERR_REQUEST_TIMEOUT, TransportHardeningError,
};

pub const JSONRPC_PARSE_ERROR: i64 = -32700;
pub const JSONRPC_INVALID_REQUEST: i64 = -32600;
pub const JSONRPC_METHOD_NOT_FOUND: i64 = -32601;
pub const JSONRPC_INVALID_PARAMS: i64 = -32602;
pub const JSONRPC_INTERNAL_ERROR: i64 = -32603;

pub const ERR_BASE_REVISION_CONFLICT: i64 = -32001;
pub const ERR_ENTITY_OR_ID: i64 = -32002;
pub const ERR_MODEL_OR_PATCH_INVARIANT: i64 = -32003;
pub const ERR_PREVIEW_SESSION_CONFLICT: i64 = -32004;
pub const ERR_TELEMETRY_RENDER_INVALID: i64 = -32005;
pub const ERR_TRACK_FROZEN_WRITE_PROTECTED: i64 = -32006;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RpcError {
    pub code: i64,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data: Option<Value>,
}

impl RpcError {
    pub fn new(code: i64, message: impl Into<String>, data: Option<Value>) -> Self {
        Self {
            code,
            message: message.into(),
            data,
        }
    }
}

#[derive(Debug, Error)]
pub enum McpError {
    #[error("json parse error: {0}")]
    ParseError(String),
    #[error("invalid json-rpc request: {0}")]
    InvalidRequest(String),
    #[error("method not found: {0}")]
    MethodNotFound(String),
    #[error("unauthorized capability tier: {0}")]
    UnauthorizedTier(String),
    #[error("invalid request parameters: {message}")]
    InvalidParams {
        message: String,
        field: Option<String>,
    },
    #[error("resource not found: {0}")]
    ResourceNotFound(String),
    #[error("entity not found: {0}")]
    EntityNotFound(String),
    #[error("base revision conflict: expected {}, actual {}", expected.get(), actual.get())]
    BaseRevisionConflict {
        expected: ProjectRevision,
        actual: ProjectRevision,
    },
    #[error("preview session conflict: {0}")]
    PreviewSessionConflict(String),
    #[error("no active preview session")]
    PreviewSessionMissing,
    #[error("invalid telemetry render parameters: {0}")]
    TelemetryInvalid(String),
    #[error("acoustic gate failed: {summary}")]
    AcousticGateFailed {
        summary: String,
        verdict: Box<AcousticGateVerdict>,
        export_summary: Box<ExportAcousticSummary>,
    },
    #[error("acoustic policy error: {0}")]
    AcousticPolicy(#[from] AcousticPolicyError),
    #[error("automix config error: {0}")]
    AutoMixConfig(#[from] AutoMixConfigError),
    #[error("bus error: {0}")]
    Bus(#[from] BusError),
    #[error("dsp error: {0}")]
    Dsp(#[from] DspError),
    #[error("model error: {0}")]
    Model(#[from] ModelError),
    #[error("patch error: {0}")]
    Patch(#[from] PatchError),
    #[error("value error: {0}")]
    Value(#[from] ValueError),
    #[error("timebase error: {0}")]
    Timebase(#[from] TimebaseError),
    #[error("persistence error: {0}")]
    Persist(#[from] PersistError),
    #[error("sampler mastering error: {0}")]
    SamplerMastering(#[from] SamplerMasteringError),
    #[error("tiered query error: {0}")]
    TieredQuery(#[from] TieredQueryError),
    #[error("batch plan error: {0}")]
    BatchPlan(#[from] BatchPlanError),
    #[error("session journal error: {0}")]
    Journal(#[from] JournalError),
    #[error("transport hardening error: {0}")]
    Transport(#[from] TransportHardeningError),
    #[error("serialization error: {0}")]
    Serde(#[from] serde_json::Error),
    #[error("job cancelled: {0}")]
    Cancelled(String),
    #[error("internal error: {0}")]
    Internal(String),
}

impl McpError {
    pub fn invalid_params(message: impl Into<String>) -> Self {
        Self::InvalidParams {
            message: message.into(),
            field: None,
        }
    }

    pub fn invalid_field(field: impl Into<String>, message: impl Into<String>) -> Self {
        Self::InvalidParams {
            message: message.into(),
            field: Some(field.into()),
        }
    }

    pub fn rpc_code(&self) -> i64 {
        match self {
            Self::ParseError(_) => JSONRPC_PARSE_ERROR,
            Self::InvalidRequest(_) => JSONRPC_INVALID_REQUEST,
            Self::MethodNotFound(_) => JSONRPC_METHOD_NOT_FOUND,
            Self::UnauthorizedTier(_) => i64::from(unbound_mcp::ERR_UNAUTHORIZED_TIER),
            Self::InvalidParams { .. }
            | Self::AcousticPolicy(_)
            | Self::AutoMixConfig(_)
            | Self::Serde(_) => JSONRPC_INVALID_PARAMS,
            Self::BaseRevisionConflict { .. } => ERR_BASE_REVISION_CONFLICT,
            Self::ResourceNotFound(_) | Self::EntityNotFound(_) => ERR_ENTITY_OR_ID,
            Self::PreviewSessionConflict(_) | Self::PreviewSessionMissing => {
                ERR_PREVIEW_SESSION_CONFLICT
            }
            Self::TelemetryInvalid(_) | Self::AcousticGateFailed { .. } | Self::Timebase(_) => {
                ERR_TELEMETRY_RENDER_INVALID
            }
            Self::Model(_) | Self::Patch(_) | Self::Value(_) => ERR_MODEL_OR_PATCH_INVARIANT,
            Self::SamplerMastering(err) => sampler_mastering_error_rpc_code(err),
            Self::TieredQuery(err) => tiered_query_error_rpc_code(err),
            Self::BatchPlan(err) => batch_plan_error_rpc_code(err),
            Self::Journal(err) => journal_error_rpc_code(err),
            Self::Transport(err) => transport_error_rpc_code(err),
            Self::Bus(bus_err) => bus_error_rpc_code(bus_err),
            Self::Dsp(dsp_err) => dsp_error_rpc_code(dsp_err),
            Self::Persist(_) | Self::Cancelled(_) | Self::Internal(_) => JSONRPC_INTERNAL_ERROR,
        }
    }

    pub fn machine_code(&self) -> &'static str {
        match self {
            Self::ParseError(_) => "parse_error",
            Self::InvalidRequest(_) => "invalid_request",
            Self::MethodNotFound(_) => "method_not_found",
            Self::UnauthorizedTier(_) => "unauthorized_tier",
            Self::InvalidParams { .. }
            | Self::AcousticPolicy(_)
            | Self::AutoMixConfig(_)
            | Self::Serde(_) => "invalid_params",
            Self::ResourceNotFound(_) => "resource_not_found",
            Self::EntityNotFound(_) => "entity_not_found",
            Self::BaseRevisionConflict { .. } => "base_revision_conflict",
            Self::PreviewSessionConflict(_) => "preview_session_conflict",
            Self::PreviewSessionMissing => "preview_session_missing",
            Self::TelemetryInvalid(_) => "telemetry_invalid",
            Self::AcousticGateFailed { .. } => "acoustic_gate_failed",
            Self::Model(_) => "model_invariant_violation",
            Self::Patch(_) => "patch_invariant_violation",
            Self::Value(_) => "invalid_value",
            Self::Timebase(_) => "timebase_error",
            Self::SamplerMastering(err) => sampler_mastering_error_machine_code(err),
            Self::TieredQuery(err) => tiered_query_error_machine_code(err),
            Self::BatchPlan(err) => batch_plan_error_machine_code(err),
            Self::Journal(err) => journal_error_machine_code(err),
            Self::Transport(err) => transport_error_machine_code(err),
            Self::Bus(bus_err) => bus_error_machine_code(bus_err),
            Self::Dsp(dsp_err) => dsp_error_machine_code(dsp_err),
            Self::Persist(_) => "persistence_error",
            Self::Cancelled(_) => "job_cancelled",
            Self::Internal(_) => "internal_error",
        }
    }

    pub fn to_rpc_error(&self) -> RpcError {
        let mut data = serde_json::Map::new();
        data.insert("code".to_string(), json!(self.machine_code()));
        match self {
            Self::InvalidParams {
                field: Some(field), ..
            } => {
                data.insert("field".to_string(), json!(field));
            }
            Self::AcousticPolicy(AcousticPolicyError::InvalidField { field, .. }) => {
                data.insert("field".to_string(), json!(field));
            }
            Self::BaseRevisionConflict { expected, actual } => {
                data.insert("expected_revision".to_string(), json!(expected.get()));
                data.insert("actual_revision".to_string(), json!(actual.get()));
            }
            Self::Bus(BusError::BaseRevisionConflict { expected, actual }) => {
                data.insert("expected_revision".to_string(), json!(expected.get()));
                data.insert("actual_revision".to_string(), json!(actual.get()));
            }
            Self::Bus(BusError::RevisionConflict(conflict)) => {
                data.insert(
                    "expected_revision".to_string(),
                    json!(conflict.expected_revision.get()),
                );
                data.insert(
                    "actual_revision".to_string(),
                    json!(conflict.actual_revision.get()),
                );
                if let Ok(conflict_value) = serde_json::to_value(conflict) {
                    data.insert("conflict".to_string(), conflict_value);
                }
            }
            Self::Bus(BusError::RevisionNotFound(rev)) => {
                data.insert("target_revision".to_string(), json!(rev.get()));
            }
            Self::AcousticGateFailed {
                verdict,
                export_summary,
                ..
            } => {
                if let Ok(verdict_value) = serde_json::to_value(verdict) {
                    data.insert("verdict".to_string(), verdict_value);
                }
                if let Ok(summary_value) = serde_json::to_value(export_summary) {
                    data.insert("export_summary".to_string(), summary_value);
                }
            }
            Self::Bus(BusError::TrackFrozenWriteProtected { track_id }) => {
                data.insert("track_id".to_string(), json!(track_id.get()));
                data.insert(
                    "remediation".to_string(),
                    json!("call daw_unfreeze_track before mutating track content"),
                );
            }
            Self::Bus(BusError::TrackAlreadyFrozen(track_id))
            | Self::Bus(BusError::TrackNotFrozen(track_id)) => {
                data.insert("track_id".to_string(), json!(track_id.get()));
            }
            Self::BatchPlan(BatchPlanError::RevisionConflict { expected, actual }) => {
                data.insert("expected_revision".to_string(), json!(expected.get()));
                data.insert("actual_revision".to_string(), json!(actual.get()));
            }
            Self::BatchPlan(BatchPlanError::PlanNotFound { plan_id })
            | Self::BatchPlan(BatchPlanError::GateBlocked { plan_id }) => {
                data.insert("plan_id".to_string(), json!(plan_id));
            }
            _ => {}
        }
        let hint = match self {
            Self::Transport(err) => {
                crate::schema_diagnostics::StructuredErrorAdvisor::advise_transport(err)
            }
            Self::BatchPlan(BatchPlanError::Sandbox(err))
            | Self::BatchPlan(BatchPlanError::StepStagingRolledBack { source: err, .. }) => {
                crate::schema_diagnostics::StructuredErrorAdvisor::advise_sandbox(err)
            }
            Self::Dsp(err) => crate::schema_diagnostics::StructuredErrorAdvisor::advise_dsp(err),
            _ => crate::schema_diagnostics::StructuredErrorAdvisor::advise_mcp(self),
        };
        data.insert("retryable".to_string(), json!(hint.retryable));
        data.insert("remediation_zh".to_string(), json!(hint.remediation_zh));
        if let Some(suggested_tool) = hint.suggested_tool {
            data.insert("suggested_tool".to_string(), json!(suggested_tool));
        }
        for (key, value) in hint.context_fields {
            data.entry(key).or_insert(value);
        }
        RpcError::new(self.rpc_code(), self.to_string(), Some(Value::Object(data)))
    }
}

fn bus_error_rpc_code(err: &BusError) -> i64 {
    match err {
        BusError::BaseRevisionConflict { .. } | BusError::RevisionConflict(_) => {
            ERR_BASE_REVISION_CONFLICT
        }
        BusError::TrackFrozenWriteProtected { .. } => ERR_TRACK_FROZEN_WRITE_PROTECTED,
        BusError::TrackNotFound(_)
        | BusError::DuplicateTrackId(_)
        | BusError::ClipNotFound { .. }
        | BusError::DuplicateClipId { .. }
        | BusError::NoteNotFound { .. }
        | BusError::DuplicateNoteId { .. }
        | BusError::PatchNodeNotFound { .. }
        | BusError::BusNotFound(_)
        | BusError::DuplicateBusId(_)
        | BusError::BusInUse(_)
        | BusError::SendNotFound { .. }
        | BusError::BusPatchNodeNotFound { .. }
        | BusError::MasterFxNotSet
        | BusError::MasterFxNodeNotFound(_)
        | BusError::NothingToUndo
        | BusError::NothingToRedo
        | BusError::AutomationLaneNotFound(_)
        | BusError::AutomationPointNotFound { .. }
        | BusError::ModulatorNotFound(_)
        | BusError::ModulatorInUse(_)
        | BusError::ModulationRouteNotFound(_)
        | BusError::AudioAssetNotFound(_)
        | BusError::DuplicateAudioAssetId(_)
        | BusError::AudioAssetInUse(_)
        | BusError::AudioClipNotFound { .. }
        | BusError::DuplicateAudioClipId { .. }
        | BusError::RevisionNotFound(_)
        | BusError::Id(_) => ERR_ENTITY_OR_ID,
        BusError::EmptyTransaction
        | BusError::ZeroHistoryCapacity
        | BusError::InvalidClipSplitPoint { .. }
        | BusError::MissingSplitNoteId { .. }
        | BusError::MissingDuplicateNoteId { .. }
        | BusError::InsufficientAllocatedNoteIds { .. }
        | BusError::TrackAlreadyFrozen(_)
        | BusError::TrackNotFrozen(_)
        | BusError::InvalidProjectArchiveMetadata(_)
        | BusError::Model(_)
        | BusError::TempoWrite(_)
        | BusError::SessionLauncher(_)
        | BusError::ArrangerTrack(_)
        | BusError::FolderVca(_)
        | BusError::Comping(_)
        | BusError::StepSequencer(_)
        | BusError::MidiFx(_)
        | BusError::GroovePool(_)
        | BusError::AudioSlicing(_)
        | BusError::InvalidModularPatch(_)
        | BusError::InvalidSpatialReverbState(_)
        | BusError::ModFxStudio(_)
        | BusError::InvalidFmAdditiveState(_) => ERR_MODEL_OR_PATCH_INVARIANT,
        BusError::DrumTriggerStudio(_) => ERR_MODEL_OR_PATCH_INVARIANT,
        BusError::InvalidDjStemState(_) => ERR_MODEL_OR_PATCH_INVARIANT,
        BusError::InvalidMultibandSaturatorState(_) => ERR_MODEL_OR_PATCH_INVARIANT,
        BusError::InvalidElectricPianoState(_) => ERR_MODEL_OR_PATCH_INVARIANT,
        BusError::InvalidTonewheelOrganState(_) => ERR_MODEL_OR_PATCH_INVARIANT,
        BusError::InvalidAnalogFilterbankState(_) => ERR_MODEL_OR_PATCH_INVARIANT,
        BusError::InvalidAcousticDrumStudioState(_) => ERR_MODEL_OR_PATCH_INVARIANT,
        BusError::InvalidControlSurfaceState(_) => ERR_MODEL_OR_PATCH_INVARIANT,
        BusError::InvalidBroadcastLoudnessConfig(_) => ERR_MODEL_OR_PATCH_INVARIANT,
        BusError::InvalidLiveSessionState(_) => ERR_MODEL_OR_PATCH_INVARIANT,
        BusError::InvalidGuitarTabStudioState(_) => ERR_MODEL_OR_PATCH_INVARIANT,
        BusError::InvalidControlRoomState(_) => ERR_MODEL_OR_PATCH_INVARIANT,
        BusError::InvalidSoundLibraryState(_) => ERR_MODEL_OR_PATCH_INVARIANT,
        BusError::InvalidExpressionMapStudioState(_) => ERR_MODEL_OR_PATCH_INVARIANT,
        BusError::InvalidFilmScoringStudioState(_) => ERR_MODEL_OR_PATCH_INVARIANT,
        BusError::InvalidTuningSystemState(_) => ERR_MODEL_OR_PATCH_INVARIANT,
        BusError::InvalidSpatialStudioState(_) => ERR_MODEL_OR_PATCH_INVARIANT,
        BusError::InvalidInstrumentBuilderDocument(_) => ERR_MODEL_OR_PATCH_INVARIANT,
        BusError::InvalidAdaptiveMusicStudioState(_) => ERR_MODEL_OR_PATCH_INVARIANT,
    }
}

fn bus_error_machine_code(err: &BusError) -> &'static str {
    match err {
        BusError::BaseRevisionConflict { .. } | BusError::RevisionConflict(_) => {
            "base_revision_conflict"
        }
        BusError::TrackNotFound(_) => "track_not_found",
        BusError::DuplicateTrackId(_) => "duplicate_track_id",
        BusError::TrackFrozenWriteProtected { .. } => "track_frozen_write_protected",
        BusError::TrackAlreadyFrozen(_) => "track_already_frozen",
        BusError::TrackNotFrozen(_) => "track_not_frozen",
        BusError::ClipNotFound { .. } => "clip_not_found",
        BusError::DuplicateClipId { .. } => "duplicate_clip_id",
        BusError::NoteNotFound { .. } => "note_not_found",
        BusError::DuplicateNoteId { .. } => "duplicate_note_id",
        BusError::PatchNodeNotFound { .. } => "patch_node_not_found",
        BusError::BusNotFound(_) => "bus_not_found",
        BusError::DuplicateBusId(_) => "duplicate_bus_id",
        BusError::BusInUse(_) => "bus_in_use",
        BusError::SendNotFound { .. } => "send_not_found",
        BusError::BusPatchNodeNotFound { .. } => "bus_patch_node_not_found",
        BusError::MasterFxNotSet => "master_fx_not_set",
        BusError::MasterFxNodeNotFound(_) => "master_fx_node_not_found",
        BusError::NothingToUndo => "nothing_to_undo",
        BusError::NothingToRedo => "nothing_to_redo",
        BusError::AutomationLaneNotFound(_) => "automation_lane_not_found",
        BusError::AutomationPointNotFound { .. } => "automation_point_not_found",
        BusError::ModulatorNotFound(_) => "modulator_not_found",
        BusError::ModulatorInUse(_) => "modulator_in_use",
        BusError::ModulationRouteNotFound(_) => "modulation_route_not_found",
        BusError::AudioAssetNotFound(_) => "audio_asset_not_found",
        BusError::DuplicateAudioAssetId(_) => "duplicate_audio_asset_id",
        BusError::AudioAssetInUse(_) => "audio_asset_in_use",
        BusError::AudioClipNotFound { .. } => "audio_clip_not_found",
        BusError::DuplicateAudioClipId { .. } => "duplicate_audio_clip_id",
        BusError::RevisionNotFound(_) => "revision_not_found",
        BusError::Id(_) => "id_allocator_error",
        BusError::EmptyTransaction => "empty_transaction",
        BusError::ZeroHistoryCapacity => "zero_history_capacity",
        BusError::InvalidClipSplitPoint { .. } => "invalid_clip_split_point",
        BusError::MissingSplitNoteId { .. } => "missing_split_note_id",
        BusError::MissingDuplicateNoteId { .. } => "missing_duplicate_note_id",
        BusError::InsufficientAllocatedNoteIds { .. } => "insufficient_allocated_note_ids",
        BusError::InvalidProjectArchiveMetadata(_) => "invalid_project_archive_metadata",
        BusError::Model(_) => "model_invariant_violation",
        BusError::TempoWrite(_) => "tempo_write_violation",
        BusError::SessionLauncher(_) => "session_launcher_violation",
        BusError::ArrangerTrack(_) => "arranger_track_violation",
        BusError::FolderVca(_) => "folder_vca_violation",
        BusError::Comping(_) => "comping_violation",
        BusError::StepSequencer(_) => "step_sequencer_violation",
        BusError::MidiFx(_) => "midi_fx_violation",
        BusError::GroovePool(_) => "groove_pool_violation",
        BusError::AudioSlicing(_) => "audio_slicing_violation",
        BusError::InvalidModularPatch(_) => "invalid_modular_patch",
        BusError::InvalidSpatialReverbState(_) => "invalid_spatial_reverb_state",
        BusError::ModFxStudio(_) => "mod_fx_studio_error",
        BusError::InvalidFmAdditiveState(_) => "invalid_fm_additive_state",
        BusError::DrumTriggerStudio(_) => "drum_trigger_studio_error",
        BusError::InvalidDjStemState(_) => "invalid_dj_stem_state",
        BusError::InvalidMultibandSaturatorState(_) => "invalid_multiband_saturator_state",
        BusError::InvalidElectricPianoState(_) => "invalid_electric_piano_state",
        BusError::InvalidTonewheelOrganState(_) => "invalid_tonewheel_organ_state",
        BusError::InvalidAnalogFilterbankState(_) => "invalid_analog_filterbank_state",
        BusError::InvalidAcousticDrumStudioState(_) => "invalid_acoustic_drum_studio_state",
        BusError::InvalidControlSurfaceState(_) => "invalid_control_surface_state",
        BusError::InvalidBroadcastLoudnessConfig(_) => "invalid_broadcast_loudness_config",
        BusError::InvalidLiveSessionState(_) => "invalid_live_session_state",
        BusError::InvalidGuitarTabStudioState(_) => "invalid_guitar_tab_studio_state",
        BusError::InvalidControlRoomState(_) => "invalid_control_room_state",
        BusError::InvalidSoundLibraryState(_) => "invalid_sound_library_state",
        BusError::InvalidExpressionMapStudioState(_) => "invalid_expression_map_studio_state",
        BusError::InvalidFilmScoringStudioState(_) => "invalid_film_scoring_studio_state",
        BusError::InvalidTuningSystemState(_) => "invalid_tuning_system_state",
        BusError::InvalidSpatialStudioState(_) => "invalid_spatial_studio_state",
        BusError::InvalidInstrumentBuilderDocument(_) => "invalid_instrument_builder_document",
        BusError::InvalidAdaptiveMusicStudioState(_) => "invalid_adaptive_music_studio_state",
    }
}

fn dsp_error_rpc_code(err: &DspError) -> i64 {
    match err {
        DspError::Model(_)
        | DspError::Patch(_)
        | DspError::UnsupportedNodeKind(_)
        | DspError::InvalidParamValue { .. } => ERR_MODEL_OR_PATCH_INVARIANT,
        DspError::InvalidLoopRange { .. }
        | DspError::InvalidRenderRange { .. }
        | DspError::Timebase(_)
        | DspError::TempoMap(_)
        | DspError::Value(_) => ERR_TELEMETRY_RENDER_INVALID,
        DspError::Io(_) | DspError::Wav(_) => JSONRPC_INTERNAL_ERROR,
    }
}

fn dsp_error_machine_code(err: &DspError) -> &'static str {
    match err {
        DspError::Model(_) => "dsp_model_error",
        DspError::Patch(_) => "dsp_patch_error",
        DspError::UnsupportedNodeKind(_) => "unsupported_node_kind",
        DspError::InvalidParamValue { .. } => "invalid_param_value",
        DspError::InvalidLoopRange { .. } => "invalid_loop_range",
        DspError::InvalidRenderRange { .. } => "invalid_render_range",
        DspError::Timebase(_) => "dsp_timebase_error",
        DspError::TempoMap(_) => "dsp_tempo_map_error",
        DspError::Value(_) => "dsp_value_error",
        DspError::Io(_) => "dsp_io_error",
        DspError::Wav(_) => "dsp_wav_error",
    }
}

fn sampler_mastering_error_rpc_code(err: &SamplerMasteringError) -> i64 {
    match err {
        SamplerMasteringError::TrackNotFound(_)
        | SamplerMasteringError::BusNotFound(_)
        | SamplerMasteringError::AudioAssetNotFound(_)
        | SamplerMasteringError::SamplerMatrixNotFound(_)
        | SamplerMasteringError::SamplerZoneNotFound { .. } => ERR_ENTITY_OR_ID,
        _ => ERR_MODEL_OR_PATCH_INVARIANT,
    }
}

fn sampler_mastering_error_machine_code(err: &SamplerMasteringError) -> &'static str {
    match err {
        SamplerMasteringError::TrackNotFound(_)
        | SamplerMasteringError::BusNotFound(_)
        | SamplerMasteringError::AudioAssetNotFound(_)
        | SamplerMasteringError::SamplerMatrixNotFound(_)
        | SamplerMasteringError::SamplerZoneNotFound { .. } => "sampler_mastering_entity_not_found",
        _ => "sampler_mastering_invariant_violation",
    }
}

fn tiered_query_error_rpc_code(err: &TieredQueryError) -> i64 {
    match err {
        TieredQueryError::Serialization(_) => JSONRPC_INTERNAL_ERROR,
        _ => JSONRPC_INVALID_PARAMS,
    }
}

fn tiered_query_error_machine_code(err: &TieredQueryError) -> &'static str {
    match err {
        TieredQueryError::Serialization(_) => "internal_error",
        _ => "invalid_params",
    }
}

fn sandbox_error_rpc_code(err: &SandboxError) -> i64 {
    match err {
        SandboxError::SlotAlreadyOpen(_) | SandboxError::SlotNotOpen(_) => {
            ERR_PREVIEW_SESSION_CONFLICT
        }
        SandboxError::RebaseConflict(_) => ERR_BASE_REVISION_CONFLICT,
        SandboxError::HardGateBlocked { .. }
        | SandboxError::GateWarningRequiresConfirmation { .. } => ERR_TELEMETRY_RENDER_INVALID,
        SandboxError::Bus(bus_err) => bus_error_rpc_code(bus_err),
        _ => ERR_MODEL_OR_PATCH_INVARIANT,
    }
}

fn sandbox_error_machine_code(err: &SandboxError) -> &'static str {
    match err {
        SandboxError::SlotAlreadyOpen(_) => "sandbox_slot_already_open",
        SandboxError::SlotNotOpen(_) => "sandbox_slot_not_open",
        SandboxError::MissingDependencies(_) => "sandbox_missing_dependencies",
        SandboxError::RebaseConflict(_) => "sandbox_rebase_conflict",
        SandboxError::HardGateBlocked { .. }
        | SandboxError::GateWarningRequiresConfirmation { .. } => "acoustic_gate_failed",
        SandboxError::Bus(bus_err) => bus_error_machine_code(bus_err),
        _ => "invalid_params",
    }
}

fn batch_plan_error_rpc_code(err: &BatchPlanError) -> i64 {
    match err {
        BatchPlanError::RevisionConflict { .. } => ERR_BASE_REVISION_CONFLICT,
        BatchPlanError::PlanNotFound { .. } => ERR_PREVIEW_SESSION_CONFLICT,
        BatchPlanError::GateBlocked { .. }
        | BatchPlanError::Timebase(_)
        | BatchPlanError::OfflineRender(_) => ERR_TELEMETRY_RENDER_INVALID,
        BatchPlanError::StepStagingRolledBack { source, .. } | BatchPlanError::Sandbox(source) => {
            sandbox_error_rpc_code(source)
        }
        _ => JSONRPC_INVALID_PARAMS,
    }
}

fn batch_plan_error_machine_code(err: &BatchPlanError) -> &'static str {
    match err {
        BatchPlanError::RevisionConflict { .. } => "base_revision_conflict",
        BatchPlanError::PlanNotFound { .. } => "preview_session_missing",
        BatchPlanError::GateBlocked { .. } => "acoustic_gate_failed",
        BatchPlanError::Timebase(_) => "timebase_error",
        BatchPlanError::OfflineRender(_) => "telemetry_invalid",
        BatchPlanError::StepStagingRolledBack { source, .. } | BatchPlanError::Sandbox(source) => {
            sandbox_error_machine_code(source)
        }
        _ => "invalid_params",
    }
}

fn journal_error_rpc_code(err: &JournalError) -> i64 {
    match err {
        JournalError::CheckpointNotFound(_) | JournalError::SequenceNotFound(_) => ERR_ENTITY_OR_ID,
        JournalError::Bus(bus_err) => bus_error_rpc_code(bus_err),
        JournalError::EmptySessionId
        | JournalError::EmptyToolName
        | JournalError::DuplicateCheckpointId(_)
        | JournalError::LineTooLong { .. }
        | JournalError::TooManyEntries { .. }
        | JournalError::MalformedNdjsonLine { .. } => JSONRPC_INVALID_PARAMS,
        _ => ERR_MODEL_OR_PATCH_INVARIANT,
    }
}

fn journal_error_machine_code(err: &JournalError) -> &'static str {
    match err {
        JournalError::CheckpointNotFound(_) | JournalError::SequenceNotFound(_) => {
            "entity_not_found"
        }
        JournalError::Bus(bus_err) => bus_error_machine_code(bus_err),
        JournalError::EmptySessionId
        | JournalError::EmptyToolName
        | JournalError::DuplicateCheckpointId(_)
        | JournalError::LineTooLong { .. }
        | JournalError::TooManyEntries { .. }
        | JournalError::MalformedNdjsonLine { .. } => "invalid_params",
        _ => "model_invariant_violation",
    }
}

fn transport_error_rpc_code(err: &TransportHardeningError) -> i64 {
    match err {
        TransportHardeningError::FrameTooLarge { .. } => JSONRPC_INVALID_REQUEST,
        TransportHardeningError::MaxDepthExceeded { .. }
        | TransportHardeningError::StringTooLong { .. }
        | TransportHardeningError::CollectionTooLarge { .. }
        | TransportHardeningError::InvalidUtf8(_)
        | TransportHardeningError::MalformedJson { .. } => JSONRPC_PARSE_ERROR,
        TransportHardeningError::RequestTimeout { .. } => ERR_REQUEST_TIMEOUT,
        TransportHardeningError::RequestCancelled => ERR_REQUEST_CANCELLED,
        TransportHardeningError::InvalidFrameLimit { .. } => JSONRPC_INVALID_PARAMS,
        TransportHardeningError::Io(_) => JSONRPC_INTERNAL_ERROR,
    }
}

fn transport_error_machine_code(err: &TransportHardeningError) -> &'static str {
    match err {
        TransportHardeningError::FrameTooLarge { .. } => "frame_too_large",
        TransportHardeningError::MaxDepthExceeded { .. } => "json_max_depth_exceeded",
        TransportHardeningError::StringTooLong { .. } => "json_string_too_long",
        TransportHardeningError::CollectionTooLarge { .. } => "json_collection_too_large",
        TransportHardeningError::RequestTimeout { .. } => "request_timeout",
        TransportHardeningError::RequestCancelled => "request_cancelled",
        TransportHardeningError::InvalidFrameLimit { .. } => "invalid_params",
        TransportHardeningError::InvalidUtf8(_) | TransportHardeningError::MalformedJson { .. } => {
            "parse_error"
        }
        TransportHardeningError::Io(_) => "internal_error",
    }
}
