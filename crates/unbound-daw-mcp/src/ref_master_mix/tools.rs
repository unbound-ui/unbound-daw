use std::path::PathBuf;

use serde::Deserialize;
use serde_json::{Value, json};
use unbound_app::CapabilityError;
use unbound_daw_core::arrangement::{ProposalKind, ProposalStatus};
use unbound_daw_core::bus::BusError;
use unbound_daw_core::id::ProjectRevision;
use unbound_daw_core::timebase::{SampleRate, Tick, TickRange};
use unbound_daw_dsp::RenderSeed;

use crate::error::McpError;
use crate::protocol::ToolDescriptor;
use crate::ref_master_mix::optimizer::{
    DEFAULT_MAX_EQ_BOOST_DB, DEFAULT_MAX_ITERATIONS, DEFAULT_TRUE_PEAK_CEILING_DBTP,
    HARD_MAX_EQ_BOOST_DB, HARD_MAX_ITERATIONS, RefMatchOptions, run_ref_master_mix_optimization,
};
use crate::ref_master_mix::profile::{
    RefAcousticProfile, extract_profile_from_pcm, load_stereo_wav, render_project_pcm,
};
use crate::ref_master_mix::report::{AcousticWeights, compare_profiles};
use crate::service::{McpSessionHost, StoredProposal};
use crate::tools::telemetry::DEFAULT_SAMPLE_RATE_HZ;
use crate::tools::{ExecutionMode, parse_args};

pub const TOOL_REF_EXTRACT_ACOUSTIC_PROFILE: &str = "daw_ref_extract_acoustic_profile";
pub const TOOL_REF_MATCH_MASTER_MIX: &str = "daw_ref_match_master_mix";
pub const TOOL_REF_COMPARE_ACOUSTIC_REPORT: &str = "daw_ref_compare_acoustic_report";

fn default_sample_rate() -> u32 {
    DEFAULT_SAMPLE_RATE_HZ
}

fn default_max_iterations() -> usize {
    DEFAULT_MAX_ITERATIONS
}

fn default_max_eq_boost_db() -> f64 {
    DEFAULT_MAX_EQ_BOOST_DB
}

fn default_true_peak_ceiling() -> f64 {
    DEFAULT_TRUE_PEAK_CEILING_DBTP
}

fn default_optimize_tracks() -> bool {
    true
}

fn default_apply_mode() -> String {
    "preview".to_string()
}

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
enum RefProfileSourceInput {
    WavPath {
        path: String,
    },
    InlinePcm {
        left: Vec<f32>,
        right: Vec<f32>,
        sample_rate_hz: u32,
    },
    ProjectRender {
        start_tick: u64,
        end_tick: u64,
        #[serde(default = "default_sample_rate")]
        sample_rate_hz: u32,
        #[serde(default)]
        seed: u64,
        #[serde(default)]
        mode: ExecutionMode,
    },
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct RefExtractAcousticProfileArgs {
    source: RefProfileSourceInput,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct RefMatchMasterMixArgs {
    #[serde(default)]
    target_profile: Option<RefAcousticProfile>,
    #[serde(default)]
    reference_source: Option<RefProfileSourceInput>,
    start_tick: u64,
    end_tick: u64,
    #[serde(default = "default_sample_rate")]
    sample_rate_hz: u32,
    #[serde(default)]
    seed: u64,
    #[serde(default = "default_max_iterations")]
    max_iterations: usize,
    #[serde(default = "default_max_eq_boost_db")]
    max_eq_boost_db: f64,
    #[serde(default = "default_true_peak_ceiling")]
    true_peak_ceiling_dbtp: f64,
    #[serde(default)]
    weights: AcousticWeights,
    #[serde(default = "default_optimize_tracks")]
    optimize_tracks: bool,
    #[serde(default = "default_apply_mode")]
    apply_mode: String,
    #[serde(default)]
    expected_revision: Option<ProjectRevision>,
    #[serde(default)]
    mode: ExecutionMode,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct RefCompareAcousticReportArgs {
    target_profile: RefAcousticProfile,
    #[serde(default)]
    current_profile: Option<RefAcousticProfile>,
    #[serde(default)]
    start_tick: Option<u64>,
    #[serde(default)]
    end_tick: Option<u64>,
    #[serde(default = "default_sample_rate")]
    sample_rate_hz: u32,
    #[serde(default)]
    seed: u64,
    #[serde(default = "default_true_peak_ceiling")]
    true_peak_ceiling_dbtp: f64,
    #[serde(default)]
    weights: AcousticWeights,
    #[serde(default)]
    mode: ExecutionMode,
}

fn validate_profile_values(profile: &RefAcousticProfile, field: &str) -> Result<(), McpError> {
    if profile.source_hash.trim().is_empty() {
        return Err(McpError::invalid_field(
            field,
            "source_hash must not be empty",
        ));
    }
    if profile.sample_rate_hz == 0 {
        return Err(McpError::invalid_field(
            field,
            "sample_rate_hz must be positive",
        ));
    }
    if !profile.duration_secs.is_finite() || profile.duration_secs <= 0.0 {
        return Err(McpError::invalid_field(
            field,
            "duration_secs must be finite and positive",
        ));
    }
    if !profile.integrated_lufs.is_finite()
        || !profile.true_peak_dbtp.is_finite()
        || !profile.lra_lu.is_finite()
        || !profile.crest_factor_db.is_finite()
        || !profile.spectral_tilt_db_per_oct.is_finite()
        || !profile.stereo_width.is_finite()
        || !profile.stereo_correlation.is_finite()
    {
        return Err(McpError::invalid_field(
            field,
            "profile acoustic metrics must be finite",
        ));
    }
    Ok(())
}

fn extract_from_source(
    host: &McpSessionHost,
    source: RefProfileSourceInput,
) -> Result<RefAcousticProfile, McpError> {
    match source {
        RefProfileSourceInput::WavPath { path } => {
            let (left, right, sr) = load_stereo_wav(&PathBuf::from(path))?;
            extract_profile_from_pcm(&left, &right, sr)
        }
        RefProfileSourceInput::InlinePcm {
            left,
            right,
            sample_rate_hz,
        } => {
            let sr = SampleRate::new(sample_rate_hz)
                .map_err(|err| McpError::invalid_field("source.sample_rate_hz", err.to_string()))?;
            extract_profile_from_pcm(&left, &right, sr)
        }
        RefProfileSourceInput::ProjectRender {
            start_tick,
            end_tick,
            sample_rate_hz,
            seed,
            mode,
        } => {
            let sr = SampleRate::new(sample_rate_hz)
                .map_err(|err| McpError::invalid_field("source.sample_rate_hz", err.to_string()))?;
            let tick_range = TickRange::new(Tick::new(start_tick), Tick::new(end_tick))
                .map_err(|err| McpError::invalid_field("source", err.to_string()))?;
            let project = host.working_snapshot(mode);
            let (left, right) = render_project_pcm(
                &project,
                sr,
                RenderSeed::new(seed),
                tick_range,
                host.max_render_duration_secs(),
                host.registry(),
                host.audio_assets(),
            )?;
            extract_profile_from_pcm(&left, &right, sr)
        }
    }
}

pub fn ref_extract_acoustic_profile(
    host: &mut McpSessionHost,
    arguments: Value,
) -> Result<Value, McpError> {
    let args: RefExtractAcousticProfileArgs = parse_args(arguments)?;
    let profile = extract_from_source(host, args.source)?;
    Ok(json!({ "profile": profile }))
}

pub fn ref_match_master_mix(
    host: &mut McpSessionHost,
    arguments: Value,
) -> Result<Value, McpError> {
    let args: RefMatchMasterMixArgs = parse_args(arguments)?;
    if args.max_iterations == 0 || args.max_iterations > HARD_MAX_ITERATIONS {
        return Err(McpError::invalid_field(
            "max_iterations",
            format!("max_iterations must be within 1..={HARD_MAX_ITERATIONS}"),
        ));
    }
    if !args.max_eq_boost_db.is_finite()
        || !(0.0..=HARD_MAX_EQ_BOOST_DB).contains(&args.max_eq_boost_db)
    {
        return Err(McpError::invalid_field(
            "max_eq_boost_db",
            format!("max_eq_boost_db must be within 0.0..={HARD_MAX_EQ_BOOST_DB}"),
        ));
    }
    if !args.true_peak_ceiling_dbtp.is_finite()
        || !(-24.0..=DEFAULT_TRUE_PEAK_CEILING_DBTP).contains(&args.true_peak_ceiling_dbtp)
    {
        return Err(McpError::invalid_field(
            "true_peak_ceiling_dbtp",
            format!(
                "true_peak_ceiling_dbtp must be finite and within -24.0..={DEFAULT_TRUE_PEAK_CEILING_DBTP}"
            ),
        ));
    }
    if args.apply_mode != "preview" && args.apply_mode != "commit" {
        return Err(McpError::invalid_field(
            "apply_mode",
            "apply_mode must be 'preview' or 'commit'",
        ));
    }
    args.weights.validate()?;

    let target_profile = match (args.target_profile, args.reference_source) {
        (Some(profile), None) => {
            validate_profile_values(&profile, "target_profile")?;
            profile
        }
        (None, Some(source)) => extract_from_source(host, source)?,
        (Some(_), Some(_)) => {
            return Err(McpError::invalid_params(
                "target_profile and reference_source are mutually exclusive",
            ));
        }
        (None, None) => {
            return Err(McpError::invalid_params(
                "one of target_profile or reference_source must be provided",
            ));
        }
    };

    let sample_rate = SampleRate::new(args.sample_rate_hz)
        .map_err(|err| McpError::invalid_field("sample_rate_hz", err.to_string()))?;
    let tick_range = TickRange::new(Tick::new(args.start_tick), Tick::new(args.end_tick))
        .map_err(|err| McpError::invalid_field("tick_range", err.to_string()))?;

    let base_revision = host.bus().revision();
    if let Some(expected_revision) = args.expected_revision
        && expected_revision != base_revision
    {
        return Err(McpError::BaseRevisionConflict {
            expected: expected_revision,
            actual: base_revision,
        });
    }

    let project = host.working_snapshot(args.mode);
    if args.optimize_tracks
        && let Some((&track_id, _)) = project
            .tracks
            .iter()
            .find(|(_, track)| track.freeze_state.is_frozen())
    {
        return Err(McpError::Bus(BusError::TrackFrozenWriteProtected {
            track_id,
        }));
    }

    let registry = host.registry().clone();
    let audio_assets = host.audio_assets().clone();
    let proposal_id = host.allocate_proposal_id()?;
    let pending_proposals = host.pending_async_proposals_handle();
    let apply_mode_requested = args.apply_mode.clone();
    let reference_hash = target_profile.source_hash.clone();
    let opts = RefMatchOptions {
        tick_range,
        sample_rate,
        seed: RenderSeed::new(args.seed),
        max_iterations: args.max_iterations,
        max_eq_boost_db: args.max_eq_boost_db,
        true_peak_ceiling_dbtp: args.true_peak_ceiling_dbtp,
        max_duration_secs: host.max_render_duration_secs(),
        weights: args.weights,
        optimize_tracks: args.optimize_tracks,
        apply_mode: args.apply_mode,
    };

    let handle = host
        .job_manager()
        .submit("daw.ref_match_master_mix", move |cancel, progress| {
            let outcome = run_ref_master_mix_optimization(
                &project,
                &registry,
                &audio_assets,
                &target_profile,
                &opts,
                Some(&cancel),
                Some(&progress),
            )
            .map_err(|err| CapabilityError::internal(err.to_string()))?;
            if cancel.is_cancelled() {
                return Err(CapabilityError::internal(
                    "reference match optimization cancelled",
                ));
            }
            let mut value = serde_json::to_value(&outcome)
                .map_err(|err| CapabilityError::internal(err.to_string()))?;
            if !outcome.proposed_commands.is_empty() {
                let proposal = StoredProposal {
                    id: proposal_id,
                    kind: ProposalKind::Mastering,
                    status: ProposalStatus::Draft,
                    base_revision,
                    reference_hash,
                    tick_range,
                    commands: outcome.proposed_commands,
                    arrangement_diff: None,
                    mastering_diff: None,
                    preview_metrics: None,
                    spectral_similarity_before: None,
                    spectral_similarity_after: None,
                    committed_revision: None,
                };
                pending_proposals
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .push(proposal);
                if let Some(obj) = value.as_object_mut() {
                    obj.insert("proposal_id".to_string(), json!(proposal_id.get()));
                    obj.insert("base_revision".to_string(), json!(base_revision.get()));
                    obj.insert("applied_to_bus".to_string(), json!(false));
                    obj.insert("commit_tool".to_string(), json!("daw_proposal_commit"));
                    obj.insert(
                        "commit_status".to_string(),
                        json!(if apply_mode_requested == "commit" {
                            "staged_for_proposal_commit"
                        } else {
                            "proposal_ready_for_review"
                        }),
                    );
                }
            }
            Ok(value)
        })
        .map_err(|err| McpError::Internal(err.to_string()))?;
    serde_json::to_value(handle).map_err(McpError::Serde)
}

pub fn ref_compare_acoustic_report(
    host: &mut McpSessionHost,
    arguments: Value,
) -> Result<Value, McpError> {
    let args: RefCompareAcousticReportArgs = parse_args(arguments)?;
    validate_profile_values(&args.target_profile, "target_profile")?;
    if !args.true_peak_ceiling_dbtp.is_finite()
        || !(-24.0..=DEFAULT_TRUE_PEAK_CEILING_DBTP).contains(&args.true_peak_ceiling_dbtp)
    {
        return Err(McpError::invalid_field(
            "true_peak_ceiling_dbtp",
            format!(
                "true_peak_ceiling_dbtp must be finite and within -24.0..={DEFAULT_TRUE_PEAK_CEILING_DBTP}"
            ),
        ));
    }
    args.weights.validate()?;

    let current_profile = match args.current_profile {
        Some(profile) => {
            validate_profile_values(&profile, "current_profile")?;
            profile
        }
        None => {
            let start_tick = args.start_tick.ok_or_else(|| {
                McpError::invalid_field(
                    "start_tick",
                    "start_tick is required when current_profile is omitted",
                )
            })?;
            let end_tick = args.end_tick.ok_or_else(|| {
                McpError::invalid_field(
                    "end_tick",
                    "end_tick is required when current_profile is omitted",
                )
            })?;
            let sr = SampleRate::new(args.sample_rate_hz)
                .map_err(|err| McpError::invalid_field("sample_rate_hz", err.to_string()))?;
            let tick_range = TickRange::new(Tick::new(start_tick), Tick::new(end_tick))
                .map_err(|err| McpError::invalid_field("tick_range", err.to_string()))?;
            let project = host.working_snapshot(args.mode);
            let (left, right) = render_project_pcm(
                &project,
                sr,
                RenderSeed::new(args.seed),
                tick_range,
                host.max_render_duration_secs(),
                host.registry(),
                host.audio_assets(),
            )?;
            extract_profile_from_pcm(&left, &right, sr)?
        }
    };

    let comparison = compare_profiles(
        &current_profile,
        &args.target_profile,
        args.true_peak_ceiling_dbtp,
        &args.weights,
    );
    Ok(json!({
        "current_profile": current_profile,
        "target_profile": args.target_profile,
        "comparison": comparison,
    }))
}

fn source_input_schema() -> Value {
    json!({
        "oneOf": [
            {
                "type": "object",
                "additionalProperties": false,
                "required": ["kind", "path"],
                "properties": {
                    "kind": { "const": "wav_path" },
                    "path": { "type": "string", "minLength": 1 }
                }
            },
            {
                "type": "object",
                "additionalProperties": false,
                "required": ["kind", "left", "right", "sample_rate_hz"],
                "properties": {
                    "kind": { "const": "inline_pcm" },
                    "left": { "type": "array", "items": { "type": "number" }, "minItems": 1 },
                    "right": { "type": "array", "items": { "type": "number" }, "minItems": 1 },
                    "sample_rate_hz": { "type": "integer", "minimum": 8000 }
                }
            },
            {
                "type": "object",
                "additionalProperties": false,
                "required": ["kind", "start_tick", "end_tick"],
                "properties": {
                    "kind": { "const": "project_render" },
                    "start_tick": { "type": "integer", "minimum": 0 },
                    "end_tick": { "type": "integer", "minimum": 1 },
                    "sample_rate_hz": { "type": "integer", "minimum": 8000 },
                    "seed": { "type": "integer", "minimum": 0 },
                    "mode": { "type": "string", "enum": ["commit", "preview"] }
                }
            }
        ]
    })
}

fn ref_acoustic_profile_schema() -> Value {
    json!({
        "type": "object",
        "additionalProperties": false,
        "required": [
            "source_hash",
            "sample_rate_hz",
            "duration_secs",
            "spectral_bands",
            "spectral_tilt_db_per_oct",
            "integrated_lufs",
            "lufs_gated",
            "true_peak_dbtp",
            "lra_lu",
            "crest_factor_db",
            "rms_dbfs",
            "peak_dbfs",
            "stereo_correlation",
            "mid_side_ratio_db",
            "stereo_width",
            "nan_inf_count",
            "clip_sample_count"
        ],
        "properties": {
            "source_hash": { "type": "string", "minLength": 1 },
            "sample_rate_hz": { "type": "integer", "minimum": 8000 },
            "duration_secs": { "type": "number", "exclusiveMinimum": 0.0 },
            "spectral_bands": {
                "type": "object",
                "additionalProperties": false,
                "required": [
                    "sub_bass_dbfs",
                    "bass_dbfs",
                    "low_mid_dbfs",
                    "high_mid_dbfs",
                    "presence_dbfs",
                    "brilliance_dbfs"
                ],
                "properties": {
                    "sub_bass_dbfs": { "type": "number" },
                    "bass_dbfs": { "type": "number" },
                    "low_mid_dbfs": { "type": "number" },
                    "high_mid_dbfs": { "type": "number" },
                    "presence_dbfs": { "type": "number" },
                    "brilliance_dbfs": { "type": "number" }
                }
            },
            "spectral_tilt_db_per_oct": { "type": "number" },
            "integrated_lufs": { "type": "number" },
            "lufs_gated": { "type": "boolean" },
            "true_peak_dbtp": { "type": "number" },
            "lra_lu": { "type": "number" },
            "crest_factor_db": { "type": "number" },
            "rms_dbfs": { "type": "number" },
            "peak_dbfs": { "type": "number" },
            "stereo_correlation": { "type": "number" },
            "mid_side_ratio_db": { "type": "number" },
            "stereo_width": { "type": "number" },
            "nan_inf_count": { "type": "integer", "minimum": 0 },
            "clip_sample_count": { "type": "integer", "minimum": 0 }
        }
    })
}

fn weights_schema() -> Value {
    json!({
        "type": "object",
        "additionalProperties": false,
        "properties": {
            "lufs": { "type": "number", "minimum": 0.0 },
            "spectral_bands": { "type": "number", "minimum": 0.0 },
            "spectral_tilt": { "type": "number", "minimum": 0.0 },
            "lra": { "type": "number", "minimum": 0.0 },
            "crest_factor": { "type": "number", "minimum": 0.0 },
            "stereo_width": { "type": "number", "minimum": 0.0 },
            "stereo_correlation": { "type": "number", "minimum": 0.0 }
        }
    })
}

pub fn ref_master_mix_tool_descriptors() -> Vec<ToolDescriptor> {
    vec![
        ToolDescriptor {
            name: TOOL_REF_EXTRACT_ACOUSTIC_PROFILE.to_string(),
            description: "Extract 6-band spectral, tilt, LUFS, true peak, LRA, crest factor, and stereo field profile from a WAV file, inline PCM, or offline project render.".to_string(),
            input_schema: json!({
                "type": "object",
                "additionalProperties": false,
                "required": ["source"],
                "properties": {
                    "source": source_input_schema()
                }
            }),
        },
        ToolDescriptor {
            name: TOOL_REF_MATCH_MASTER_MIX.to_string(),
            description: "Submit an asynchronous white-box reference-matched auto-mix and mastering optimization job producing atomic transaction commands under hard true-peak safety bounds.".to_string(),
            input_schema: json!({
                "type": "object",
                "additionalProperties": false,
                "required": ["start_tick", "end_tick"],
                "properties": {
                    "target_profile": ref_acoustic_profile_schema(),
                    "reference_source": source_input_schema(),
                    "start_tick": { "type": "integer", "minimum": 0 },
                    "end_tick": { "type": "integer", "minimum": 1 },
                    "sample_rate_hz": { "type": "integer", "minimum": 8000 },
                    "seed": { "type": "integer", "minimum": 0 },
                    "max_iterations": { "type": "integer", "minimum": 1, "maximum": HARD_MAX_ITERATIONS },
                    "max_eq_boost_db": { "type": "number", "minimum": 0.0, "maximum": HARD_MAX_EQ_BOOST_DB },
                    "true_peak_ceiling_dbtp": { "type": "number", "minimum": -24.0, "maximum": DEFAULT_TRUE_PEAK_CEILING_DBTP },
                    "weights": weights_schema(),
                    "optimize_tracks": { "type": "boolean" },
                    "apply_mode": { "type": "string", "enum": ["preview", "commit"] },
                    "expected_revision": { "type": "integer", "minimum": 0 },
                    "mode": { "type": "string", "enum": ["commit", "preview"] }
                }
            }),
        },
        ToolDescriptor {
            name: TOOL_REF_COMPARE_ACOUSTIC_REPORT.to_string(),
            description: "Compare the current project offline render or supplied acoustic profile against a target reference profile across loudness, spectral bands, dynamics, and stereo field.".to_string(),
            input_schema: json!({
                "type": "object",
                "additionalProperties": false,
                "required": ["target_profile"],
                "properties": {
                    "target_profile": ref_acoustic_profile_schema(),
                    "current_profile": ref_acoustic_profile_schema(),
                    "start_tick": { "type": "integer", "minimum": 0 },
                    "end_tick": { "type": "integer", "minimum": 1 },
                    "sample_rate_hz": { "type": "integer", "minimum": 8000 },
                    "seed": { "type": "integer", "minimum": 0 },
                    "true_peak_ceiling_dbtp": { "type": "number", "minimum": -24.0, "maximum": DEFAULT_TRUE_PEAK_CEILING_DBTP },
                    "weights": weights_schema(),
                    "mode": { "type": "string", "enum": ["commit", "preview"] }
                }
            }),
        },
    ]
}
