use std::collections::BTreeMap;
use std::path::PathBuf;

use serde::Deserialize;
use serde_json::{Value, json};
use unbound_app::CapabilityError;
use unbound_daw_core::arrangement::{ProposalKind, ProposalStatus};
use unbound_daw_core::bus::BusError;
use unbound_daw_core::id::{IdAllocator, ProjectRevision, TrackId};
use unbound_daw_core::patch::{ParamValue, PatchGraph};
use unbound_daw_core::timebase::{SampleRate, Tick, TickRange};

use crate::error::McpError;
use crate::patch_synth_v2::catalog::{EngineFamily, inventory_engines};
use crate::patch_synth_v2::features::load_target_audio;
use crate::patch_synth_v2::playability::verify_patch_playability;
use crate::patch_synth_v2::search::{
    DEFAULT_MAX_BUDGET_EVALS, DEFAULT_TOP_K_ENGINES, HARD_MAX_BUDGET_EVALS, HARD_TOP_K_ENGINES,
    MatchAudioOptions, build_single_instrument_patch, run_multi_engine_patch_match,
};
use crate::protocol::ToolDescriptor;
use crate::service::{McpSessionHost, StoredProposal};
use crate::tools::telemetry::DEFAULT_SAMPLE_RATE_HZ;
use crate::tools::{ExecutionMode, parse_args};

pub const TOOL_PATCH_V2_LIST_ENGINES: &str = "daw_patch_v2_list_engines";
pub const TOOL_PATCH_V2_MATCH_AUDIO: &str = "daw_patch_v2_match_audio";
pub const TOOL_PATCH_V2_VERIFY_PLAYABILITY: &str = "daw_patch_v2_verify_playability";

fn default_sample_rate() -> u32 {
    DEFAULT_SAMPLE_RATE_HZ
}

fn default_max_budget_evals() -> usize {
    DEFAULT_MAX_BUDGET_EVALS
}

fn default_top_k_engines() -> usize {
    DEFAULT_TOP_K_ENGINES
}

fn default_note_velocity() -> u8 {
    100
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct ListEnginesArgs {
    #[serde(default)]
    family: Option<EngineFamily>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct MatchAudioArgs {
    #[serde(default)]
    reference_wav_path: Option<String>,
    #[serde(default)]
    reference_samples: Option<Vec<f32>>,
    #[serde(default = "default_sample_rate")]
    sample_rate_hz: u32,
    #[serde(default)]
    seed: u64,
    #[serde(default = "default_max_budget_evals")]
    max_budget_evals: usize,
    #[serde(default = "default_top_k_engines")]
    top_k_engines: usize,
    #[serde(default)]
    allowed_families: Vec<EngineFamily>,
    #[serde(default)]
    note_pitch_override: Option<u8>,
    #[serde(default = "default_note_velocity")]
    note_velocity: u8,
    #[serde(default)]
    render_duration_secs: Option<f64>,
    #[serde(default)]
    apply_to_track_id: Option<TrackId>,
    #[serde(default)]
    expected_revision: Option<ProjectRevision>,
    #[serde(default)]
    mode: ExecutionMode,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct VerifyPlayabilityArgs {
    #[serde(default)]
    track_id: Option<TrackId>,
    #[serde(default)]
    patch: Option<PatchGraph>,
    #[serde(default)]
    engine_kind: Option<String>,
    #[serde(default)]
    params: BTreeMap<String, ParamValue>,
    #[serde(default = "default_sample_rate")]
    sample_rate_hz: u32,
    #[serde(default)]
    seed: u64,
    #[serde(default)]
    mode: ExecutionMode,
}

pub fn patch_v2_list_engines(
    host: &mut McpSessionHost,
    arguments: Value,
) -> Result<Value, McpError> {
    let args: ListEnginesArgs = parse_args(arguments)?;
    let catalog = inventory_engines(host.registry(), args.family);
    Ok(json!(catalog))
}

pub fn patch_v2_match_audio(
    host: &mut McpSessionHost,
    arguments: Value,
) -> Result<Value, McpError> {
    let args: MatchAudioArgs = parse_args(arguments)?;
    if args.max_budget_evals < 4 || args.max_budget_evals > HARD_MAX_BUDGET_EVALS {
        return Err(McpError::invalid_field(
            "max_budget_evals",
            format!("max_budget_evals must be in [4, {HARD_MAX_BUDGET_EVALS}]"),
        ));
    }
    if args.top_k_engines < 1 || args.top_k_engines > HARD_TOP_K_ENGINES {
        return Err(McpError::invalid_field(
            "top_k_engines",
            format!("top_k_engines must be in [1, {HARD_TOP_K_ENGINES}]"),
        ));
    }
    if args.note_velocity == 0 || args.note_velocity > 127 {
        return Err(McpError::invalid_field(
            "note_velocity",
            "note_velocity must be in [1, 127]",
        ));
    }
    if args
        .note_pitch_override
        .is_some_and(|pitch| !(21..=108).contains(&pitch))
    {
        return Err(McpError::invalid_field(
            "note_pitch_override",
            "note_pitch_override must be in [21, 108]",
        ));
    }
    if args
        .render_duration_secs
        .is_some_and(|dur| !dur.is_finite() || !(0.20..=2.50).contains(&dur))
    {
        return Err(McpError::invalid_field(
            "render_duration_secs",
            "render_duration_secs must be finite and in [0.20, 2.50]",
        ));
    }
    let base_revision = host.bus().revision();
    if let Some(expected_revision) = args.expected_revision
        && expected_revision != base_revision
    {
        return Err(McpError::BaseRevisionConflict {
            expected: expected_revision,
            actual: base_revision,
        });
    }
    if let Some(track_id) = args.apply_to_track_id {
        let snapshot = host.working_snapshot(args.mode);
        let track = snapshot.tracks.get(&track_id).ok_or_else(|| {
            McpError::EntityNotFound(format!("track {} not found", track_id.get()))
        })?;
        if track.freeze_state.is_frozen() {
            return Err(McpError::Bus(BusError::TrackFrozenWriteProtected {
                track_id,
            }));
        }
    }

    let wav_path = args.reference_wav_path.as_deref().map(PathBuf::from);
    let (target_mono, sample_rate) = load_target_audio(
        wav_path.as_deref(),
        args.reference_samples.as_deref(),
        args.sample_rate_hz,
    )?;

    let staged_proposal_id = if args.apply_to_track_id.is_some() {
        Some(host.allocate_proposal_id()?)
    } else {
        None
    };
    let pending_proposals = host.pending_async_proposals_handle();

    let options = MatchAudioOptions {
        sample_rate_hz: sample_rate.get(),
        seed: args.seed,
        max_budget_evals: args.max_budget_evals,
        top_k_engines: args.top_k_engines,
        allowed_families: args.allowed_families,
        note_pitch_override: args.note_pitch_override,
        note_velocity: args.note_velocity,
        render_duration_secs: args.render_duration_secs,
        apply_to_track_id: args.apply_to_track_id,
    };
    let registry = host.registry().clone();

    let handle = host
        .job_manager()
        .submit("daw.patch_v2_match_audio", move |cancel, progress| {
            let result = run_multi_engine_patch_match(
                &target_mono,
                sample_rate,
                &registry,
                &options,
                Some(&cancel),
                Some(&progress),
            )
            .map_err(|err| CapabilityError::internal(err.to_string()))?;
            if cancel.is_cancelled() {
                return Err(CapabilityError::internal(
                    "patch_v2_match_audio job cancelled",
                ));
            }
            let mut value = serde_json::to_value(&result)
                .map_err(|err| CapabilityError::internal(err.to_string()))?;
            if let (Some(proposal_id), Some(cmd)) = (staged_proposal_id, result.apply_command)
                && let Ok(tick_range) = TickRange::new(Tick::ZERO, Tick::new(1920))
            {
                let proposal = StoredProposal {
                    id: proposal_id,
                    kind: ProposalKind::Arrangement,
                    status: ProposalStatus::Draft,
                    base_revision,
                    reference_hash: format!("patch_v2_seed_{}", options.seed),
                    tick_range,
                    commands: vec![cmd],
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
                }
            }
            Ok(value)
        })
        .map_err(|err| McpError::Internal(err.to_string()))?;

    serde_json::to_value(handle).map_err(McpError::Serde)
}

pub fn patch_v2_verify_playability(
    host: &mut McpSessionHost,
    arguments: Value,
) -> Result<Value, McpError> {
    let args: VerifyPlayabilityArgs = parse_args(arguments)?;
    let sample_rate = SampleRate::new(args.sample_rate_hz)?;

    let patch = if let Some(track_id) = args.track_id {
        let snapshot = host.working_snapshot(args.mode);
        snapshot
            .tracks
            .get(&track_id)
            .ok_or_else(|| McpError::EntityNotFound(format!("track {} not found", track_id.get())))?
            .patch
            .clone()
    } else if let Some(patch) = args.patch {
        patch
    } else if let Some(engine_kind) = args.engine_kind {
        let mut alloc = IdAllocator::new();
        build_single_instrument_patch(&engine_kind, &args.params, &mut alloc)?
    } else {
        return Err(McpError::invalid_params(
            "provide one of track_id, patch, or engine_kind",
        ));
    };

    let report = verify_patch_playability(&patch, host.registry(), sample_rate, args.seed)?;
    Ok(json!(report))
}

pub fn patch_synth_v2_tool_descriptors() -> Vec<ToolDescriptor> {
    vec![
        ToolDescriptor {
            name: TOOL_PATCH_V2_LIST_ENGINES.to_string(),
            description: "List available white-box synthesizer engines grouped by family with tunable parameter domains and acoustic timbre priors.".to_string(),
            input_schema: json!({
                "type": "object",
                "additionalProperties": false,
                "properties": {
                    "family": {
                        "type": "string",
                        "enum": ["subtractive", "wavetable", "fm", "physical_modeling"]
                    }
                }
            }),
        },
        ToolDescriptor {
            name: TOOL_PATCH_V2_MATCH_AUDIO.to_string(),
            description: "Run asynchronous deterministic multi-engine white-box audio-to-patch acoustic matching with out-of-domain residual diagnostics.".to_string(),
            input_schema: json!({
                "type": "object",
                "additionalProperties": false,
                "properties": {
                    "reference_wav_path": { "type": "string", "minLength": 1 },
                    "reference_samples": {
                        "type": "array",
                        "items": { "type": "number" },
                        "minItems": 1
                    },
                    "sample_rate_hz": { "type": "integer", "minimum": 8000, "maximum": 192000 },
                    "seed": { "type": "integer", "minimum": 0 },
                    "max_budget_evals": { "type": "integer", "minimum": 4, "maximum": 256 },
                    "top_k_engines": { "type": "integer", "minimum": 1, "maximum": 8 },
                    "allowed_families": {
                        "type": "array",
                        "items": {
                            "type": "string",
                            "enum": ["subtractive", "wavetable", "fm", "physical_modeling"]
                        }
                    },
                    "note_pitch_override": { "type": "integer", "minimum": 21, "maximum": 108 },
                    "note_velocity": { "type": "integer", "minimum": 1, "maximum": 127 },
                    "render_duration_secs": { "type": "number", "minimum": 0.2, "maximum": 2.5 },
                    "apply_to_track_id": { "type": "integer", "minimum": 1 },
                    "expected_revision": { "type": "integer", "minimum": 0 },
                    "mode": { "type": "string", "enum": ["commit", "preview"] }
                }
            }),
        },
        ToolDescriptor {
            name: TOOL_PATCH_V2_VERIFY_PLAYABILITY.to_string(),
            description: "Verify offline patch playability across octaves (C2/C4/C6), velocities (40/90/127), 4-note polyphony, and release tail.".to_string(),
            input_schema: json!({
                "type": "object",
                "additionalProperties": false,
                "properties": {
                    "track_id": { "type": "integer", "minimum": 1 },
                    "patch": {
                        "type": "object",
                        "additionalProperties": false,
                        "required": ["output_node", "nodes", "edges"],
                        "properties": {
                            "output_node": { "type": "integer", "minimum": 1 },
                            "nodes": { "type": "object" },
                            "edges": { "type": "object" }
                        }
                    },
                    "engine_kind": { "type": "string", "minLength": 1 },
                    "params": { "type": "object" },
                    "sample_rate_hz": { "type": "integer", "minimum": 8000, "maximum": 192000 },
                    "seed": { "type": "integer", "minimum": 0 },
                    "mode": { "type": "string", "enum": ["commit", "preview"] }
                }
            }),
        },
    ]
}
