pub mod automix;
pub mod capability;
pub mod error;
pub mod midi_expr;
pub mod music_theory;
pub mod optimizer;
pub mod patch_synth_v2;
pub mod perf_export;
pub mod protocol;
pub mod ref_master_mix;
pub mod resources;
pub mod sampler_mastering;
pub mod semantic_timbre;
pub mod service;
pub mod telemetry_gate;
pub mod tools;
pub mod transport;

pub const MCP_PROTOCOL_VERSION: &str = "2025-03-26";
pub const SERVER_NAME: &str = "unbound-daw-mcp";
pub const SERVER_VERSION: &str = env!("CARGO_PKG_VERSION");

pub use automix::{
    AutoMixSession, AutoMixSessionConfig, AutoMixStopReason, DEFAULT_AUTOMIX_MAX_ITERATIONS,
    DEFAULT_AUTOMIX_MAX_TOTAL_RENDER_SECS, DEFAULT_AUTOMIX_PATIENCE,
    DEFAULT_AUTOMIX_STEP_BATCH_SIZE, DEFAULT_AUTOMIX_TARGET_LOSS_THRESHOLD,
    HARD_AUTOMIX_MAX_ITERATIONS, HARD_AUTOMIX_MAX_TOTAL_RENDER_SECS, MAX_AUTOMIX_CANDIDATES,
    MAX_AUTOMIX_STEP_BATCH_SIZE, compute_automix_confidence, compute_automix_loss,
    compute_spectral_masking,
};
pub use capability::{
    DawMcpCapabilityProvider, DawMcpToolProvider, build_daw_mcp_capability_registry,
    build_daw_mcp_dispatcher, build_default_daw_mcp_dispatcher, canonical_capability_name,
    capability_execution_mode_for, capability_risk_for, capability_spec_to_mcp_tool,
    command_risk_to_mcp_tier,
};
pub use error::{
    ERR_BASE_REVISION_CONFLICT, ERR_ENTITY_OR_ID, ERR_MODEL_OR_PATCH_INVARIANT,
    ERR_PREVIEW_SESSION_CONFLICT, ERR_TELEMETRY_RENDER_INVALID, ERR_TRACK_FROZEN_WRITE_PROTECTED,
    JSONRPC_INTERNAL_ERROR, JSONRPC_INVALID_PARAMS, JSONRPC_INVALID_REQUEST,
    JSONRPC_METHOD_NOT_FOUND, JSONRPC_PARSE_ERROR, McpError, RpcError,
};
pub use optimizer::features::{FeatureWeights, TargetAcousticFeatures, compute_feature_distance};
pub use optimizer::search::extract_param_space;
pub use optimizer::{
    DEFAULT_MAX_ITERATIONS, DEFAULT_MAX_TOTAL_RENDER_SECS, DEFAULT_PATIENCE,
    DEFAULT_TARGET_DISTANCE_THRESHOLD, HARD_MAX_ITERATIONS, OptimizationApplyMode,
    OptimizationConfig, OptimizationOutcome, OptimizationStatus, OptimizationStopReason,
    OptimizationTraceEntry, OptimizedParamChange, run_audio_to_patch_optimization,
};
pub use protocol::schema::{
    RESOURCE_AUDIO_TO_PATCH_SESSION, RESOURCE_AUTOMIX_SESSION, RESOURCE_DSP_REGISTRY,
    RESOURCE_PREVIEW_DIFF_OVERLAY, RESOURCE_PREVIEW_STATUS, RESOURCE_PROJECT_HISTORY,
    RESOURCE_PROJECT_SNAPSHOT, RESOURCE_PROJECT_TRACKS, RESOURCE_TELEMETRY_LAST_REPORT,
    all_resource_descriptors, all_tool_descriptors,
};
pub use protocol::{
    ClientInfo, InitializeParams, InitializeResult, JSONRPC_VERSION, JsonRpcId, JsonRpcRequest,
    JsonRpcResponse, ResourceContent, ResourceDescriptor, ResourceReadParams, ResourceReadResult,
    ResourceSubscribeParams, ServerCapabilities, ServerInfo, ToolCallParams, ToolCallResult,
    ToolContent, ToolDescriptor, decode_request_line, encode_response_line,
};
pub use resources::{
    AudioClipStretchSummary, HistorySnapshotView, PreviewStatusSummary, TrackSummary,
};
pub use service::{DEFAULT_MAX_REVISION_SNAPSHOTS, McpSessionHost};
pub use telemetry_gate::{
    AcousticDelta, AcousticGatePolicy, AcousticGateProfile, AcousticGateVerdict,
    AcousticPolicyError, AcousticReport, BandAssertion, BandAssertions, BandEnergies,
    BandEnergyDeltas, DEFAULT_MAX_RENDER_DURATION_SECS, DetailedAcousticReport, EnvelopeProfile,
    ExportAcousticSummary, ExtendedAcousticFeatures, GateFinding, GateFindingSeverity,
    GateVerdictStatus, PitchEstimate, PreviewAcousticComparison, SpectralBandProfile,
    TelemetryRenderOutcome, analyze_stereo_detailed_report, build_export_acoustic_summary,
    compute_acoustic_delta, evaluate_acoustic_gate, extract_extended_acoustic_features,
};
pub use tools::ExecutionMode;
pub use tools::telemetry::{DEFAULT_SAMPLE_RATE_HZ, RenderTarget};
pub use transport::{run_stdio_dispatcher, run_stdio_loop, run_stdio_loop_with_config};

pub mod batch_plan_preview;
pub mod schema_diagnostics;
pub mod tiered_query;
pub mod transport_hardening;
