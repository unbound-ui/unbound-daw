use std::path::PathBuf;

use serde::Deserialize;
use serde_json::{Value, json};
use unbound_app::CapabilityError;
use unbound_daw_core::id::TrackId;

use crate::error::McpError;
use crate::perf_export::batch_export::{
    OfflineMixdownOptions, StemExportMode, StemExportOptions, default_max_true_peak_dbtp,
    default_target_lufs, execute_batch_stem_export_with_progress,
    execute_offline_mixdown_with_progress, validate_offline_mixdown_options,
    validate_stem_export_options,
};
use crate::perf_export::profiler::{
    DEFAULT_BUFFER_FRAMES, DEFAULT_PROFILE_DURATION_SECS, DEFAULT_STRESS_MULTIPLIER,
    PerfProfileOptions, PerfStressGateOptions, profile_project, run_stress_gate,
};
use crate::perf_export::recovery_diag::audit_recovery;
use crate::perf_export::schema::{
    TOOL_EXPORT_MIXDOWN, TOOL_EXPORT_STEMS_DELIVERY, TOOL_PERF_PROFILE_PROJECT,
    TOOL_PERF_STRESS_GATE, TOOL_RECOVERY_AUDIT,
};
use crate::service::McpSessionHost;
use crate::tools::telemetry::DEFAULT_SAMPLE_RATE_HZ;
use crate::tools::{ExecutionMode, parse_args};

fn default_sample_rate() -> u32 {
    DEFAULT_SAMPLE_RATE_HZ
}

fn default_buffer_frames() -> u32 {
    DEFAULT_BUFFER_FRAMES
}

fn default_duration_secs() -> f64 {
    DEFAULT_PROFILE_DURATION_SECS
}

fn default_stress_multiplier() -> u32 {
    DEFAULT_STRESS_MULTIPLIER
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct PerfProfileArgs {
    #[serde(default = "default_sample_rate")]
    sample_rate_hz: u32,
    #[serde(default = "default_buffer_frames")]
    buffer_frames: u32,
    #[serde(default = "default_duration_secs")]
    duration_secs: f64,
    #[serde(default)]
    seed: u64,
    #[serde(default)]
    mode: ExecutionMode,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct PerfStressGateArgs {
    #[serde(default = "default_sample_rate")]
    sample_rate_hz: u32,
    #[serde(default = "default_buffer_frames")]
    buffer_frames: u32,
    #[serde(default = "default_duration_secs")]
    duration_secs: f64,
    #[serde(default = "default_stress_multiplier")]
    track_multiplier: u32,
    #[serde(default)]
    seed: u64,
    #[serde(default)]
    mode: ExecutionMode,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct ExportStemsDeliveryArgs {
    output_dir: String,
    #[serde(default)]
    export_mode: StemExportMode,
    #[serde(default)]
    track_ids: Vec<TrackId>,
    #[serde(default)]
    include_master: bool,
    #[serde(default = "default_sample_rate")]
    sample_rate_hz: u32,
    #[serde(default = "default_duration_secs")]
    duration_secs: f64,
    #[serde(default = "default_target_lufs")]
    target_lufs: f64,
    #[serde(default = "default_max_true_peak_dbtp")]
    max_true_peak_dbtp: f64,
    #[serde(default)]
    seed: u64,
    #[serde(default)]
    mode: ExecutionMode,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct ExportMixdownArgs {
    output_path: String,
    #[serde(default = "default_sample_rate")]
    sample_rate_hz: u32,
    #[serde(default = "default_duration_secs")]
    duration_secs: f64,
    #[serde(default = "default_target_lufs")]
    target_lufs: f64,
    #[serde(default = "default_max_true_peak_dbtp")]
    max_true_peak_dbtp: f64,
    #[serde(default)]
    seed: u64,
    #[serde(default)]
    mode: ExecutionMode,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct RecoveryAuditArgs {
    #[serde(default)]
    project_path: Option<String>,
    #[serde(default)]
    autosave_dir: Option<String>,
}

pub fn perf_profile_project(
    host: &mut McpSessionHost,
    arguments: Value,
) -> Result<Value, McpError> {
    let args: PerfProfileArgs = parse_args(arguments)?;
    let project = host.working_snapshot(args.mode);
    let report = profile_project(
        &project,
        host.registry(),
        PerfProfileOptions {
            sample_rate_hz: args.sample_rate_hz,
            buffer_frames: args.buffer_frames,
            duration_secs: args.duration_secs,
            seed: args.seed,
        },
    )?;
    Ok(json!(report))
}

pub fn perf_stress_gate(host: &mut McpSessionHost, arguments: Value) -> Result<Value, McpError> {
    let args: PerfStressGateArgs = parse_args(arguments)?;
    let project = host.working_snapshot(args.mode);
    let report = run_stress_gate(
        &project,
        host.registry(),
        PerfStressGateOptions {
            sample_rate_hz: args.sample_rate_hz,
            buffer_frames: args.buffer_frames,
            duration_secs: args.duration_secs,
            track_multiplier: args.track_multiplier,
            seed: args.seed,
        },
    )?;
    Ok(json!(report))
}

pub fn export_stems_delivery(
    host: &mut McpSessionHost,
    arguments: Value,
) -> Result<Value, McpError> {
    let args: ExportStemsDeliveryArgs = parse_args(arguments)?;
    let project = host.working_snapshot(args.mode);
    let options = StemExportOptions {
        output_dir: PathBuf::from(args.output_dir),
        export_mode: args.export_mode,
        track_ids: args.track_ids,
        include_master: args.include_master,
        sample_rate_hz: args.sample_rate_hz,
        duration_secs: args.duration_secs,
        target_lufs: args.target_lufs,
        max_true_peak_dbtp: args.max_true_peak_dbtp,
        seed: args.seed,
    };
    let _ = validate_stem_export_options(&project, &options)?;
    let registry = host.registry().clone();
    let handle = host
        .job_manager()
        .submit("daw.export_stems_delivery", move |cancel, progress| {
            let report = execute_batch_stem_export_with_progress(
                &project,
                &registry,
                options,
                Some(&cancel),
                Some(&progress),
            )
            .map_err(|err| CapabilityError::internal(err.to_string()))?;
            serde_json::to_value(report).map_err(|err| CapabilityError::internal(err.to_string()))
        })
        .map_err(|err| McpError::Internal(err.to_string()))?;
    serde_json::to_value(handle).map_err(McpError::Serde)
}

pub fn export_mixdown(host: &mut McpSessionHost, arguments: Value) -> Result<Value, McpError> {
    let args: ExportMixdownArgs = parse_args(arguments)?;
    let project = host.working_snapshot(args.mode);
    let options = OfflineMixdownOptions {
        output_path: PathBuf::from(args.output_path),
        sample_rate_hz: args.sample_rate_hz,
        duration_secs: args.duration_secs,
        target_lufs: args.target_lufs,
        max_true_peak_dbtp: args.max_true_peak_dbtp,
        seed: args.seed,
    };
    let _ = validate_offline_mixdown_options(&options)?;
    let registry = host.registry().clone();
    let handle = host
        .job_manager()
        .submit("daw.export_mixdown", move |cancel, progress| {
            let report = execute_offline_mixdown_with_progress(
                &project,
                &registry,
                options,
                Some(&cancel),
                Some(&progress),
            )
            .map_err(|err| CapabilityError::internal(err.to_string()))?;
            serde_json::to_value(report).map_err(|err| CapabilityError::internal(err.to_string()))
        })
        .map_err(|err| McpError::Internal(err.to_string()))?;
    serde_json::to_value(handle).map_err(McpError::Serde)
}

pub fn recovery_audit(host: &mut McpSessionHost, arguments: Value) -> Result<Value, McpError> {
    let args: RecoveryAuditArgs = parse_args(arguments)?;
    let project_path = args.project_path.as_deref().map(PathBuf::from);
    let autosave_dir = args.autosave_dir.as_deref().map(PathBuf::from);
    let report = audit_recovery(
        project_path.as_deref(),
        autosave_dir.as_deref(),
        host.registry(),
    )?;
    Ok(json!(report))
}

pub fn register_tools() -> &'static [&'static str] {
    &[
        TOOL_PERF_PROFILE_PROJECT,
        TOOL_PERF_STRESS_GATE,
        TOOL_EXPORT_STEMS_DELIVERY,
        TOOL_EXPORT_MIXDOWN,
        TOOL_RECOVERY_AUDIT,
    ]
}

pub fn dispatch_perf_export_tool(
    host: &mut McpSessionHost,
    name: &str,
    arguments: Value,
) -> Option<Result<Value, McpError>> {
    match name {
        TOOL_PERF_PROFILE_PROJECT => Some(perf_profile_project(host, arguments)),
        TOOL_PERF_STRESS_GATE => Some(perf_stress_gate(host, arguments)),
        TOOL_EXPORT_STEMS_DELIVERY => Some(export_stems_delivery(host, arguments)),
        TOOL_EXPORT_MIXDOWN => Some(export_mixdown(host, arguments)),
        TOOL_RECOVERY_AUDIT => Some(recovery_audit(host, arguments)),
        _ => None,
    }
}
