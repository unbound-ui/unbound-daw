use std::collections::BTreeMap;
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use unbound_app::control_plane::{CancellationToken, JobProgressReporter};
use unbound_daw_core::bus::Command;
use unbound_daw_core::id::{IdAllocator, PatchEdgeId, PatchNodeId, TrackId};
use unbound_daw_core::model::{
    GainDb, MAX_TRACK_GAIN_DB, MAX_TRACK_PAN, MIN_TRACK_GAIN_DB, MIN_TRACK_PAN, Pan, Project,
};
use unbound_daw_core::patch::{
    FiniteF64, NodeKindId, ParamKey, ParamValue, PatchEdge, PatchGraph, PatchNode, PortName,
    PortRef,
};
use unbound_daw_core::timebase::{SampleRate, TickRange};
use unbound_daw_dsp::audio_clip::AudioAssetStore;
use unbound_daw_dsp::{
    DspNodeRegistry, NODE_KIND_FX_COMPRESSOR, NODE_KIND_FX_PARAMETRIC_EQ,
    NODE_KIND_FX_SOFT_LIMITER, NODE_KIND_FX_STEREO_IMAGER, NODE_KIND_OUTPUT, PORT_AUDIO_IN,
    PORT_AUDIO_OUT, RenderSeed,
};

use crate::error::McpError;
use crate::ref_master_mix::profile::{
    RefAcousticProfile, extract_profile_from_pcm, render_project_pcm,
};
use crate::ref_master_mix::report::{
    AcousticWeights, RefAcousticComparisonReport, compare_profiles,
};

pub const DEFAULT_MAX_ITERATIONS: usize = 12;
pub const HARD_MAX_ITERATIONS: usize = 32;
pub const DEFAULT_MAX_EQ_BOOST_DB: f64 = 4.5;
pub const HARD_MAX_EQ_BOOST_DB: f64 = 6.0;
pub const DEFAULT_TRUE_PEAK_CEILING_DBTP: f64 = -1.0;
pub const HARD_MAX_TRACK_GAIN_DELTA_DB: f64 = 6.0;
pub const HARD_MAX_TRACK_PAN_DELTA: f64 = 0.35;

const MIN_COMP_THRESHOLD_DB: f64 = -32.0;
const MAX_COMP_THRESHOLD_DB: f64 = -6.0;
const MIN_COMP_RATIO: f64 = 1.2;
const MAX_COMP_RATIO: f64 = 6.0;
const MIN_COMP_MAKEUP_DB: f64 = -6.0;
const MAX_COMP_MAKEUP_DB: f64 = 6.0;
const MIN_IMAGER_WIDTH: f64 = 0.2;
const MAX_IMAGER_WIDTH: f64 = 1.8;
const MIN_LIMITER_DRIVE_DB: f64 = 0.0;
const MAX_LIMITER_DRIVE_DB: f64 = 12.0;
const MIN_LIMITER_OUTPUT_DB: f64 = -24.0;
const MAX_LIMITER_OUTPUT_DB: f64 = 0.0;
const CONVERGENCE_ERROR_THRESHOLD: f64 = 0.15;

#[derive(Debug, Clone)]
pub struct RefMatchOptions {
    pub tick_range: TickRange,
    pub sample_rate: SampleRate,
    pub seed: RenderSeed,
    pub max_iterations: usize,
    pub max_eq_boost_db: f64,
    pub true_peak_ceiling_dbtp: f64,
    pub max_duration_secs: f64,
    pub weights: AcousticWeights,
    pub optimize_tracks: bool,
    pub apply_mode: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct MasterChainParams {
    pub eq_low_db: f64,
    pub eq_mid_db: f64,
    pub eq_high_db: f64,
    pub comp_threshold_db: f64,
    pub comp_ratio: f64,
    pub comp_makeup_db: f64,
    pub imager_width: f64,
    pub limiter_threshold_db: f64,
    pub limiter_drive_db: f64,
    pub limiter_output_db: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct TrackMixProposal {
    pub track_id: TrackId,
    pub before_gain_db: f64,
    pub after_gain_db: f64,
    pub before_pan: f64,
    pub after_pan: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OptimizationStepTrace {
    pub iteration: usize,
    pub parameter: String,
    pub error_after: f64,
    pub integrated_lufs: f64,
    pub true_peak_dbtp: f64,
    pub accepted: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RefMatchOutcome {
    pub apply_mode: String,
    pub before_profile: RefAcousticProfile,
    pub after_profile: RefAcousticProfile,
    pub target_profile: RefAcousticProfile,
    pub before_comparison: RefAcousticComparisonReport,
    pub after_comparison: RefAcousticComparisonReport,
    pub error_before: f64,
    pub error_after: f64,
    pub improvement_ratio: f64,
    pub iterations_completed: usize,
    pub converged: bool,
    pub master_params: MasterChainParams,
    pub track_proposals: Vec<TrackMixProposal>,
    pub proposed_commands: Vec<Command>,
    pub residual_limitations: Vec<String>,
    pub trace: Vec<OptimizationStepTrace>,
}

fn check_cancelled(cancel: Option<&CancellationToken>) -> Result<(), McpError> {
    if cancel.is_some_and(CancellationToken::is_cancelled) {
        return Err(McpError::Cancelled(
            "reference match optimization cancelled".to_string(),
        ));
    }
    Ok(())
}

fn make_patch_node(
    id: PatchNodeId,
    kind: &str,
    params: BTreeMap<ParamKey, ParamValue>,
) -> Result<PatchNode, McpError> {
    Ok(PatchNode {
        id,
        kind: NodeKindId::new(kind)?,
        bypass: false,
        params,
        extra_fields: BTreeMap::new(),
    })
}

fn make_audio_edge(
    id: PatchEdgeId,
    from: PatchNodeId,
    to: PatchNodeId,
) -> Result<PatchEdge, McpError> {
    Ok(PatchEdge {
        id,
        from: PortRef {
            node_id: from,
            port: PortName::new(PORT_AUDIO_OUT)?,
        },
        to: PortRef {
            node_id: to,
            port: PortName::new(PORT_AUDIO_IN)?,
        },
        extra_fields: BTreeMap::new(),
    })
}

fn float_param(val: f64) -> Result<ParamValue, McpError> {
    Ok(ParamValue::Float(FiniteF64::new(val)?))
}

fn round_tenth(val: f64) -> f64 {
    (val * 10.0).round() / 10.0
}

fn round_hundredth(val: f64) -> f64 {
    (val * 100.0).round() / 100.0
}

fn build_master_fx_graph(
    alloc: &mut IdAllocator,
    params: MasterChainParams,
) -> Result<PatchGraph, McpError> {
    let eq_id = alloc
        .allocate_patch_node()
        .map_err(|err| McpError::Bus(err.into()))?;
    let comp_id = alloc
        .allocate_patch_node()
        .map_err(|err| McpError::Bus(err.into()))?;
    let imager_id = alloc
        .allocate_patch_node()
        .map_err(|err| McpError::Bus(err.into()))?;
    let lim_id = alloc
        .allocate_patch_node()
        .map_err(|err| McpError::Bus(err.into()))?;
    let out_id = alloc
        .allocate_patch_node()
        .map_err(|err| McpError::Bus(err.into()))?;
    let edge_eq_comp = alloc
        .allocate_patch_edge()
        .map_err(|err| McpError::Bus(err.into()))?;
    let edge_comp_imager = alloc
        .allocate_patch_edge()
        .map_err(|err| McpError::Bus(err.into()))?;
    let edge_imager_lim = alloc
        .allocate_patch_edge()
        .map_err(|err| McpError::Bus(err.into()))?;
    let edge_lim_out = alloc
        .allocate_patch_edge()
        .map_err(|err| McpError::Bus(err.into()))?;

    let mut eq_params = BTreeMap::new();
    eq_params.insert(ParamKey::new("low_freq_hz")?, float_param(100.0)?);
    eq_params.insert(
        ParamKey::new("low_gain_db")?,
        float_param(round_tenth(params.eq_low_db))?,
    );
    eq_params.insert(ParamKey::new("mid_freq_hz")?, float_param(1_000.0)?);
    eq_params.insert(
        ParamKey::new("mid_gain_db")?,
        float_param(round_tenth(params.eq_mid_db))?,
    );
    eq_params.insert(ParamKey::new("mid_q")?, float_param(1.0)?);
    eq_params.insert(ParamKey::new("high_freq_hz")?, float_param(8_000.0)?);
    eq_params.insert(
        ParamKey::new("high_gain_db")?,
        float_param(round_tenth(params.eq_high_db))?,
    );
    eq_params.insert(ParamKey::new("output_gain_db")?, float_param(0.0)?);
    eq_params.insert(ParamKey::new("mix")?, float_param(1.0)?);

    let mut comp_params = BTreeMap::new();
    comp_params.insert(
        ParamKey::new("threshold_db")?,
        float_param(round_tenth(params.comp_threshold_db))?,
    );
    comp_params.insert(
        ParamKey::new("ratio")?,
        float_param(round_tenth(params.comp_ratio))?,
    );
    comp_params.insert(ParamKey::new("knee_db")?, float_param(6.0)?);
    comp_params.insert(ParamKey::new("attack_ms")?, float_param(15.0)?);
    comp_params.insert(ParamKey::new("release_ms")?, float_param(120.0)?);
    comp_params.insert(
        ParamKey::new("makeup_gain_db")?,
        float_param(round_tenth(params.comp_makeup_db))?,
    );
    comp_params.insert(ParamKey::new("mix")?, float_param(1.0)?);

    let mut imager_params = BTreeMap::new();
    imager_params.insert(ParamKey::new("mono_bass_hz")?, float_param(120.0)?);
    imager_params.insert(
        ParamKey::new("width")?,
        float_param(round_hundredth(params.imager_width))?,
    );
    imager_params.insert(ParamKey::new("balance")?, float_param(0.0)?);
    imager_params.insert(ParamKey::new("output_gain_db")?, float_param(0.0)?);

    let mut lim_params = BTreeMap::new();
    lim_params.insert(
        ParamKey::new("threshold_db")?,
        float_param(round_tenth(params.limiter_threshold_db))?,
    );
    lim_params.insert(
        ParamKey::new("drive_db")?,
        float_param(round_tenth(params.limiter_drive_db))?,
    );
    lim_params.insert(
        ParamKey::new("output_gain_db")?,
        float_param(round_tenth(params.limiter_output_db))?,
    );

    let mut graph = PatchGraph::new(make_patch_node(out_id, NODE_KIND_OUTPUT, BTreeMap::new())?);
    graph.nodes.insert(
        eq_id,
        make_patch_node(eq_id, NODE_KIND_FX_PARAMETRIC_EQ, eq_params)?,
    );
    graph.nodes.insert(
        comp_id,
        make_patch_node(comp_id, NODE_KIND_FX_COMPRESSOR, comp_params)?,
    );
    graph.nodes.insert(
        imager_id,
        make_patch_node(imager_id, NODE_KIND_FX_STEREO_IMAGER, imager_params)?,
    );
    graph.nodes.insert(
        lim_id,
        make_patch_node(lim_id, NODE_KIND_FX_SOFT_LIMITER, lim_params)?,
    );
    graph
        .edges
        .insert(edge_eq_comp, make_audio_edge(edge_eq_comp, eq_id, comp_id)?);
    graph.edges.insert(
        edge_comp_imager,
        make_audio_edge(edge_comp_imager, comp_id, imager_id)?,
    );
    graph.edges.insert(
        edge_imager_lim,
        make_audio_edge(edge_imager_lim, imager_id, lim_id)?,
    );
    graph
        .edges
        .insert(edge_lim_out, make_audio_edge(edge_lim_out, lim_id, out_id)?);
    Ok(graph)
}

struct CandidateEval {
    params: MasterChainParams,
    profile: RefAcousticProfile,
    comparison: RefAcousticComparisonReport,
}

fn evaluate_candidate(
    base_project: &Arc<Project>,
    registry: &DspNodeRegistry,
    assets: &AudioAssetStore,
    target: &RefAcousticProfile,
    opts: &RefMatchOptions,
    mut params: MasterChainParams,
    tracks: &[TrackMixProposal],
) -> Result<CandidateEval, McpError> {
    let render_once = |p: MasterChainParams| -> Result<RefAcousticProfile, McpError> {
        let mut proj = base_project.as_ref().clone();
        for proposal in tracks {
            if let Some(track) = proj.tracks.get_mut(&proposal.track_id) {
                track.gain_db = GainDb::new(proposal.after_gain_db)?;
                track.pan = Pan::new(proposal.after_pan)?;
            }
        }
        let master_fx = build_master_fx_graph(&mut proj.id_allocator, p)?;
        proj.master_fx = Some(master_fx);
        let proj_arc = Arc::new(proj);
        let (left, right) = render_project_pcm(
            &proj_arc,
            opts.sample_rate,
            opts.seed,
            opts.tick_range,
            opts.max_duration_secs,
            registry,
            assets,
        )?;
        extract_profile_from_pcm(&left, &right, opts.sample_rate)
    };

    let mut profile = render_once(params)?;
    if profile.true_peak_dbtp > opts.true_peak_ceiling_dbtp {
        let excess = profile.true_peak_dbtp - opts.true_peak_ceiling_dbtp + 0.15;
        params.limiter_output_db =
            (params.limiter_output_db - excess).clamp(MIN_LIMITER_OUTPUT_DB, MAX_LIMITER_OUTPUT_DB);
        profile = render_once(params)?;
    }
    let comparison = compare_profiles(&profile, target, opts.true_peak_ceiling_dbtp, &opts.weights);
    Ok(CandidateEval {
        params,
        profile,
        comparison,
    })
}

fn initial_seed_params(
    before: &RefAcousticProfile,
    target: &RefAcousticProfile,
    opts: &RefMatchOptions,
) -> MasterChainParams {
    let ref_low = 0.5 * (target.spectral_bands.sub_bass_dbfs + target.spectral_bands.bass_dbfs);
    let ref_mid = 0.5 * (target.spectral_bands.low_mid_dbfs + target.spectral_bands.high_mid_dbfs);
    let ref_high =
        0.5 * (target.spectral_bands.presence_dbfs + target.spectral_bands.brilliance_dbfs);
    let cur_low = 0.5 * (before.spectral_bands.sub_bass_dbfs + before.spectral_bands.bass_dbfs);
    let cur_mid = 0.5 * (before.spectral_bands.low_mid_dbfs + before.spectral_bands.high_mid_dbfs);
    let cur_high =
        0.5 * (before.spectral_bands.presence_dbfs + before.spectral_bands.brilliance_dbfs);

    let eq_low_db = ((ref_low - cur_low) * 0.45).clamp(-opts.max_eq_boost_db, opts.max_eq_boost_db);
    let eq_mid_db = ((ref_mid - cur_mid) * 0.45).clamp(-opts.max_eq_boost_db, opts.max_eq_boost_db);
    let eq_high_db =
        ((ref_high - cur_high) * 0.45).clamp(-opts.max_eq_boost_db, opts.max_eq_boost_db);

    let lufs_delta = if before.integrated_lufs.is_finite() && target.integrated_lufs.is_finite() {
        target.integrated_lufs - before.integrated_lufs
    } else {
        0.0
    };
    let comp_threshold_db = (-16.0 - (target.lra_lu * 0.25).clamp(0.0, 6.0))
        .clamp(MIN_COMP_THRESHOLD_DB, MAX_COMP_THRESHOLD_DB);
    let comp_ratio = if target.lra_lu < before.lra_lu {
        (2.0 + (before.lra_lu - target.lra_lu) * 0.25).clamp(MIN_COMP_RATIO, MAX_COMP_RATIO)
    } else {
        1.5
    };
    let comp_makeup_db = (lufs_delta * 0.35).clamp(MIN_COMP_MAKEUP_DB, MAX_COMP_MAKEUP_DB);
    let imager_width = (1.0 + (target.stereo_width - before.stereo_width) * 2.5)
        .clamp(MIN_IMAGER_WIDTH, MAX_IMAGER_WIDTH);
    let limiter_threshold_db = (opts.true_peak_ceiling_dbtp - 0.5).clamp(-24.0, -1.5);
    let limiter_drive_db = lufs_delta.clamp(MIN_LIMITER_DRIVE_DB, MAX_LIMITER_DRIVE_DB);
    let limiter_output_db = opts
        .true_peak_ceiling_dbtp
        .clamp(MIN_LIMITER_OUTPUT_DB, MAX_LIMITER_OUTPUT_DB);

    MasterChainParams {
        eq_low_db,
        eq_mid_db,
        eq_high_db,
        comp_threshold_db,
        comp_ratio,
        comp_makeup_db,
        imager_width,
        limiter_threshold_db,
        limiter_drive_db,
        limiter_output_db,
    }
}

fn candidate_is_safe(eval: &CandidateEval, ceiling_dbtp: f64) -> bool {
    eval.profile.nan_inf_count == 0 && eval.profile.true_peak_dbtp <= ceiling_dbtp
}

fn collect_residual_limitations(
    params: MasterChainParams,
    after: &RefAcousticComparisonReport,
    opts: &RefMatchOptions,
) -> Vec<String> {
    let mut notes = Vec::new();
    let eps = 0.05;
    if params.eq_low_db.abs() >= opts.max_eq_boost_db - eps
        || params.eq_mid_db.abs() >= opts.max_eq_boost_db - eps
        || params.eq_high_db.abs() >= opts.max_eq_boost_db - eps
    {
        notes.push(format!(
            "EQ correction reached safety clamp +/-{:.1} dB",
            opts.max_eq_boost_db
        ));
    }
    if params.limiter_drive_db >= MAX_LIMITER_DRIVE_DB - eps {
        notes.push(format!(
            "limiter drive reached safety ceiling {:.1} dB",
            MAX_LIMITER_DRIVE_DB
        ));
    }
    if params.comp_makeup_db.abs() >= MAX_COMP_MAKEUP_DB - eps {
        notes.push(format!(
            "compressor makeup gain reached safety clamp +/-{:.1} dB",
            MAX_COMP_MAKEUP_DB
        ));
    }
    if params.imager_width <= MIN_IMAGER_WIDTH + 0.02
        || params.imager_width >= MAX_IMAGER_WIDTH - 0.02
    {
        notes.push(format!(
            "stereo imager width reached safety bound [{MIN_IMAGER_WIDTH:.1}, {MAX_IMAGER_WIDTH:.1}]"
        ));
    }
    if after.lufs_delta_db.abs() > 2.5 {
        notes.push(format!(
            "residual integrated LUFS gap {:+.2} LU remains under true-peak ceiling {:.2} dBTP",
            after.lufs_delta_db, opts.true_peak_ceiling_dbtp
        ));
    }
    notes
}

pub fn run_ref_master_mix_optimization(
    project: &Arc<Project>,
    registry: &DspNodeRegistry,
    assets: &AudioAssetStore,
    target: &RefAcousticProfile,
    opts: &RefMatchOptions,
    cancel: Option<&CancellationToken>,
    progress: Option<&JobProgressReporter>,
) -> Result<RefMatchOutcome, McpError> {
    check_cancelled(cancel)?;
    if let Some(reporter) = progress {
        reporter.report(
            0.05,
            Some("baseline".to_string()),
            Some("rendering baseline project acoustics".to_string()),
        );
    }

    let (base_l, base_r) = render_project_pcm(
        project,
        opts.sample_rate,
        opts.seed,
        opts.tick_range,
        opts.max_duration_secs,
        registry,
        assets,
    )?;
    let before_profile = extract_profile_from_pcm(&base_l, &base_r, opts.sample_rate)?;
    let before_comparison = compare_profiles(
        &before_profile,
        target,
        opts.true_peak_ceiling_dbtp,
        &opts.weights,
    );
    let error_before = before_comparison.composite_error;

    let mut track_proposals: Vec<TrackMixProposal> = project
        .tracks
        .values()
        .filter(|track| !track.mute)
        .take(4)
        .map(|track| TrackMixProposal {
            track_id: track.id,
            before_gain_db: track.gain_db.get(),
            after_gain_db: track.gain_db.get(),
            before_pan: track.pan.get(),
            after_pan: track.pan.get(),
        })
        .collect();

    let mut best_params = MasterChainParams {
        eq_low_db: 0.0,
        eq_mid_db: 0.0,
        eq_high_db: 0.0,
        comp_threshold_db: -18.0,
        comp_ratio: 2.0,
        comp_makeup_db: 0.0,
        imager_width: 1.0,
        limiter_threshold_db: (opts.true_peak_ceiling_dbtp - 0.5).clamp(-24.0, -1.5),
        limiter_drive_db: 0.0,
        limiter_output_db: opts
            .true_peak_ceiling_dbtp
            .clamp(MIN_LIMITER_OUTPUT_DB, MAX_LIMITER_OUTPUT_DB),
    };
    let mut best_profile = before_profile.clone();
    let mut best_comparison = before_comparison.clone();
    let mut best_error = error_before;
    let mut trace = Vec::new();

    check_cancelled(cancel)?;
    let seed_params = initial_seed_params(&before_profile, target, opts);
    let seed_eval = evaluate_candidate(
        project,
        registry,
        assets,
        target,
        opts,
        seed_params,
        &track_proposals,
    )?;
    let seed_accepted = candidate_is_safe(&seed_eval, opts.true_peak_ceiling_dbtp)
        && seed_eval.comparison.composite_error < best_error;
    trace.push(OptimizationStepTrace {
        iteration: 0,
        parameter: "analytical_seed".to_string(),
        error_after: seed_eval.comparison.composite_error,
        integrated_lufs: seed_eval.profile.integrated_lufs,
        true_peak_dbtp: seed_eval.profile.true_peak_dbtp,
        accepted: seed_accepted,
    });
    if seed_accepted {
        best_params = seed_eval.params;
        best_profile = seed_eval.profile;
        best_comparison = seed_eval.comparison;
        best_error = best_comparison.composite_error;
    }

    let mut iterations_completed = 0usize;
    let max_iter = opts.max_iterations.min(HARD_MAX_ITERATIONS);
    let master_coords: [&str; 8] = [
        "eq_low_db",
        "eq_mid_db",
        "eq_high_db",
        "limiter_drive_db",
        "comp_makeup_db",
        "imager_width",
        "comp_ratio",
        "limiter_output_db",
    ];

    for iter in 0..max_iter {
        check_cancelled(cancel)?;
        if best_error <= CONVERGENCE_ERROR_THRESHOLD {
            break;
        }
        iterations_completed = iter + 1;
        if let Some(reporter) = progress {
            let ratio = 0.15 + 0.75 * ((iter as f32) / (max_iter.max(1) as f32));
            reporter.report(
                ratio,
                Some("optimizing".to_string()),
                Some(format!(
                    "iteration {iterations_completed}/{max_iter} (error {best_error:.3})"
                )),
            );
        }

        let scale = if iter < max_iter / 2 { 1.0 } else { 0.45 };
        let coord_idx = iter % master_coords.len();
        let coord = master_coords[coord_idx];

        let mut step_accepted = false;
        for sign in [1.0_f64, -1.0_f64] {
            check_cancelled(cancel)?;
            let mut trial = best_params;
            match coord {
                "eq_low_db" => {
                    trial.eq_low_db = (trial.eq_low_db + sign * 1.2 * scale)
                        .clamp(-opts.max_eq_boost_db, opts.max_eq_boost_db);
                }
                "eq_mid_db" => {
                    trial.eq_mid_db = (trial.eq_mid_db + sign * 1.2 * scale)
                        .clamp(-opts.max_eq_boost_db, opts.max_eq_boost_db);
                }
                "eq_high_db" => {
                    trial.eq_high_db = (trial.eq_high_db + sign * 1.2 * scale)
                        .clamp(-opts.max_eq_boost_db, opts.max_eq_boost_db);
                }
                "limiter_drive_db" => {
                    trial.limiter_drive_db = (trial.limiter_drive_db + sign * 1.5 * scale)
                        .clamp(MIN_LIMITER_DRIVE_DB, MAX_LIMITER_DRIVE_DB);
                }
                "comp_makeup_db" => {
                    trial.comp_makeup_db = (trial.comp_makeup_db + sign * 1.5 * scale)
                        .clamp(MIN_COMP_MAKEUP_DB, MAX_COMP_MAKEUP_DB);
                }
                "imager_width" => {
                    trial.imager_width = (trial.imager_width + sign * 0.25 * scale)
                        .clamp(MIN_IMAGER_WIDTH, MAX_IMAGER_WIDTH);
                }
                "comp_ratio" => {
                    trial.comp_ratio = (trial.comp_ratio + sign * 0.6 * scale)
                        .clamp(MIN_COMP_RATIO, MAX_COMP_RATIO);
                }
                _ => {
                    trial.limiter_output_db = (trial.limiter_output_db + sign * 0.8 * scale)
                        .clamp(MIN_LIMITER_OUTPUT_DB, MAX_LIMITER_OUTPUT_DB);
                }
            }
            if trial == best_params {
                continue;
            }
            let eval = evaluate_candidate(
                project,
                registry,
                assets,
                target,
                opts,
                trial,
                &track_proposals,
            )?;
            if candidate_is_safe(&eval, opts.true_peak_ceiling_dbtp)
                && eval.comparison.composite_error < best_error - 1e-4
            {
                best_params = eval.params;
                best_profile = eval.profile;
                best_comparison = eval.comparison;
                best_error = best_comparison.composite_error;
                step_accepted = true;
                break;
            }
        }
        trace.push(OptimizationStepTrace {
            iteration: iterations_completed,
            parameter: coord.to_string(),
            error_after: best_error,
            integrated_lufs: best_profile.integrated_lufs,
            true_peak_dbtp: best_profile.true_peak_dbtp,
            accepted: step_accepted,
        });

        if opts.optimize_tracks && !track_proposals.is_empty() && iter < track_proposals.len() {
            let t_idx = iter % track_proposals.len();
            let before_gain = track_proposals[t_idx].before_gain_db;
            let min_g = (before_gain - HARD_MAX_TRACK_GAIN_DELTA_DB).max(MIN_TRACK_GAIN_DB);
            let max_g = (before_gain + HARD_MAX_TRACK_GAIN_DELTA_DB).min(MAX_TRACK_GAIN_DB);
            for sign in [1.0_f64, -1.0_f64] {
                check_cancelled(cancel)?;
                let mut trial_tracks = track_proposals.clone();
                let next_gain =
                    (trial_tracks[t_idx].after_gain_db + sign * 1.2).clamp(min_g, max_g);
                if (next_gain - trial_tracks[t_idx].after_gain_db).abs() < 1e-4 {
                    continue;
                }
                trial_tracks[t_idx].after_gain_db = round_tenth(next_gain);
                let eval = evaluate_candidate(
                    project,
                    registry,
                    assets,
                    target,
                    opts,
                    best_params,
                    &trial_tracks,
                )?;
                if candidate_is_safe(&eval, opts.true_peak_ceiling_dbtp)
                    && eval.comparison.composite_error < best_error - 1e-4
                {
                    track_proposals = trial_tracks;
                    best_params = eval.params;
                    best_profile = eval.profile;
                    best_comparison = eval.comparison;
                    best_error = best_comparison.composite_error;
                    break;
                }
            }
            let before_pan = track_proposals[t_idx].before_pan;
            let min_p = (before_pan - HARD_MAX_TRACK_PAN_DELTA).max(MIN_TRACK_PAN);
            let max_p = (before_pan + HARD_MAX_TRACK_PAN_DELTA).min(MAX_TRACK_PAN);
            for sign in [1.0_f64, -1.0_f64] {
                check_cancelled(cancel)?;
                let mut trial_tracks = track_proposals.clone();
                let next_pan = (trial_tracks[t_idx].after_pan + sign * 0.15).clamp(min_p, max_p);
                if (next_pan - trial_tracks[t_idx].after_pan).abs() < 1e-4 {
                    continue;
                }
                trial_tracks[t_idx].after_pan = round_hundredth(next_pan);
                let eval = evaluate_candidate(
                    project,
                    registry,
                    assets,
                    target,
                    opts,
                    best_params,
                    &trial_tracks,
                )?;
                if candidate_is_safe(&eval, opts.true_peak_ceiling_dbtp)
                    && eval.comparison.composite_error < best_error - 1e-4
                {
                    track_proposals = trial_tracks;
                    best_params = eval.params;
                    best_profile = eval.profile;
                    best_comparison = eval.comparison;
                    best_error = best_comparison.composite_error;
                    break;
                }
            }
        }
    }

    let mut proposed_commands = Vec::new();
    for proposal in &track_proposals {
        let gain_changed = (proposal.after_gain_db - proposal.before_gain_db).abs() > 1e-4;
        let pan_changed = (proposal.after_pan - proposal.before_pan).abs() > 1e-4;
        if gain_changed || pan_changed {
            proposed_commands.push(Command::SetTrackParams {
                track_id: proposal.track_id,
                name: None,
                mute: None,
                solo: None,
                gain_db: if gain_changed {
                    Some(GainDb::new(proposal.after_gain_db)?)
                } else {
                    None
                },
                pan: if pan_changed {
                    Some(Pan::new(proposal.after_pan)?)
                } else {
                    None
                },
            });
        }
    }
    let mut final_alloc = project.id_allocator.clone();
    let final_master_graph = build_master_fx_graph(&mut final_alloc, best_params)?;
    proposed_commands.push(Command::ReplaceMasterFx {
        master_fx: Some(final_master_graph),
    });

    let improvement_ratio = if error_before > 1e-9 {
        ((error_before - best_error) / error_before).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let converged = best_comparison.passed || best_error <= CONVERGENCE_ERROR_THRESHOLD;
    let residual_limitations = collect_residual_limitations(best_params, &best_comparison, opts);

    if let Some(reporter) = progress {
        reporter.report(
            1.0,
            Some("completed".to_string()),
            Some(format!(
                "error {error_before:.3} -> {best_error:.3} ({iterations_completed} iterations)"
            )),
        );
    }

    Ok(RefMatchOutcome {
        apply_mode: opts.apply_mode.clone(),
        before_profile,
        after_profile: best_profile,
        target_profile: target.clone(),
        before_comparison,
        after_comparison: best_comparison,
        error_before,
        error_after: best_error,
        improvement_ratio,
        iterations_completed,
        converged,
        master_params: best_params,
        track_proposals,
        proposed_commands,
        residual_limitations,
        trace,
    })
}
