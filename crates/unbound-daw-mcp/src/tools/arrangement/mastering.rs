use std::collections::BTreeMap;

use serde::Deserialize;
use serde_json::{Value, json};
use unbound_daw_core::arrangement::{
    MAX_MASTERING_TRUE_PEAK_CEILING_DBTP, MasteringParamChange, MasteringProposalDiff,
    MasteringStageProposal, ProposalKind, ProposalStatus, ReferenceAcousticProfile,
};
use unbound_daw_core::bus::Command;
use unbound_daw_core::id::{PatchEdgeId, PatchNodeId};
use unbound_daw_core::patch::{
    FiniteF64, NodeKindId, ParamKey, ParamValue, PatchEdge, PatchGraph, PatchNode, PortName,
    PortRef,
};
use unbound_daw_core::timebase::{SampleRate, Tick, TickRange};
use unbound_daw_dsp::{
    NODE_KIND_FX_COMPRESSOR, NODE_KIND_FX_PARAMETRIC_EQ, NODE_KIND_FX_SOFT_LIMITER,
    NODE_KIND_OUTPUT, PORT_AUDIO_IN, PORT_AUDIO_OUT, RenderSeed,
};

use crate::error::McpError;
use crate::service::{McpSessionHost, StoredProposal};
use crate::tools::arrangement::{render_project_detailed_report, resolve_reference_profile};
use crate::tools::parse_args;
use crate::tools::telemetry::DEFAULT_SAMPLE_RATE_HZ;

const DEFAULT_MAX_EQ_BOOST_DB: f64 = 3.0;
const HARD_MAX_EQ_BOOST_DB: f64 = 6.0;

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct MasteringProposeChainArgs {
    #[serde(default)]
    reference_hash: Option<String>,
    #[serde(default)]
    reference_profile: Option<ReferenceAcousticProfile>,
    start_tick: u64,
    end_tick: u64,
    #[serde(default)]
    target_lufs: Option<f64>,
    #[serde(default = "default_true_peak_ceiling")]
    true_peak_ceiling_dbtp: f64,
    #[serde(default = "default_max_eq_boost_db")]
    max_eq_boost_db: f64,
    #[serde(default = "default_sample_rate")]
    sample_rate_hz: u32,
    #[serde(default)]
    render_seed: u64,
}

fn default_true_peak_ceiling() -> f64 {
    MAX_MASTERING_TRUE_PEAK_CEILING_DBTP
}

fn default_max_eq_boost_db() -> f64 {
    DEFAULT_MAX_EQ_BOOST_DB
}

fn default_sample_rate() -> u32 {
    DEFAULT_SAMPLE_RATE_HZ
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

fn param_change(key: &str, before: f64, after: f64) -> Result<MasteringParamChange, McpError> {
    Ok(MasteringParamChange {
        param_key: key.to_string(),
        before: float_param(before)?,
        after: float_param(after)?,
    })
}

pub fn mastering_propose_chain(
    host: &mut McpSessionHost,
    arguments: Value,
) -> Result<Value, McpError> {
    let args: MasteringProposeChainArgs = parse_args(arguments)?;
    if !args.max_eq_boost_db.is_finite()
        || !(0.0..=HARD_MAX_EQ_BOOST_DB).contains(&args.max_eq_boost_db)
    {
        return Err(McpError::invalid_field(
            "max_eq_boost_db",
            format!("max_eq_boost_db must be within 0.0..={HARD_MAX_EQ_BOOST_DB}"),
        ));
    }
    if !args.true_peak_ceiling_dbtp.is_finite()
        || args.true_peak_ceiling_dbtp > MAX_MASTERING_TRUE_PEAK_CEILING_DBTP
    {
        return Err(McpError::invalid_field(
            "true_peak_ceiling_dbtp",
            format!(
                "true_peak_ceiling_dbtp {} must be finite and <= {MAX_MASTERING_TRUE_PEAK_CEILING_DBTP}",
                args.true_peak_ceiling_dbtp
            ),
        ));
    }

    let profile = resolve_reference_profile(host, args.reference_hash, args.reference_profile)?;
    let sample_rate = SampleRate::new(args.sample_rate_hz)
        .map_err(|err| McpError::TelemetryInvalid(format!("invalid sample_rate_hz: {err}")))?;
    let tick_range = TickRange::new(Tick::new(args.start_tick), Tick::new(args.end_tick))
        .map_err(|err| McpError::TelemetryInvalid(format!("invalid tick range: {err}")))?;

    let snapshot = host.bus().snapshot();
    let base_revision = snapshot.revision;
    let current_report = render_project_detailed_report(
        &snapshot,
        sample_rate,
        RenderSeed::new(args.render_seed),
        tick_range,
        host.max_render_duration_secs(),
        host.registry(),
    )?;

    let target_lufs = args
        .target_lufs
        .unwrap_or_else(|| profile.integrated_lufs.clamp(-24.0, -8.0));
    if !target_lufs.is_finite() {
        return Err(McpError::invalid_field(
            "target_lufs",
            "target_lufs must be finite",
        ));
    }

    let ref_low =
        0.5 * (profile.spectral_profile.sub_bass_dbfs + profile.spectral_profile.bass_dbfs);
    let ref_mid =
        0.5 * (profile.spectral_profile.low_mid_dbfs + profile.spectral_profile.high_mid_dbfs);
    let ref_high =
        0.5 * (profile.spectral_profile.presence_dbfs + profile.spectral_profile.brilliance_dbfs);

    let cur_bands = current_report.core.band_energies;
    let eq_low =
        ((ref_low - cur_bands.low_dbfs) * 0.25).clamp(-args.max_eq_boost_db, args.max_eq_boost_db);
    let eq_mid =
        ((ref_mid - cur_bands.mid_dbfs) * 0.25).clamp(-args.max_eq_boost_db, args.max_eq_boost_db);
    let eq_high = ((ref_high - cur_bands.high_dbfs) * 0.25)
        .clamp(-args.max_eq_boost_db, args.max_eq_boost_db);
    let eq_low = (eq_low * 10.0).round() / 10.0;
    let eq_mid = (eq_mid * 10.0).round() / 10.0;
    let eq_high = (eq_high * 10.0).round() / 10.0;

    let current_lufs = current_report.integrated_lufs;
    let lufs_delta = if current_lufs.is_finite() {
        (target_lufs - current_lufs).clamp(-6.0, 6.0)
    } else {
        0.0
    };
    let comp_threshold = (-16.0 - (profile.lra_lu * 0.2).clamp(0.0, 4.0)).clamp(-24.0, -10.0);
    let comp_ratio = if profile.lra_lu < 6.0 { 2.5 } else { 1.8 };
    let limiter_ceiling = args
        .true_peak_ceiling_dbtp
        .clamp(-12.0, MAX_MASTERING_TRUE_PEAK_CEILING_DBTP);
    let limiter_threshold = (limiter_ceiling - 0.5).clamp(-36.0, -1.5);
    let limiter_drive = lufs_delta.clamp(0.0, 4.0);
    let limiter_output = limiter_ceiling.clamp(-24.0, -1.0);

    let mut alloc = snapshot.id_allocator.clone();
    let eq_id = alloc
        .allocate_patch_node()
        .map_err(|err| McpError::Bus(err.into()))?;
    let comp_id = alloc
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
    let edge_comp_lim = alloc
        .allocate_patch_edge()
        .map_err(|err| McpError::Bus(err.into()))?;
    let edge_lim_out = alloc
        .allocate_patch_edge()
        .map_err(|err| McpError::Bus(err.into()))?;

    let mut eq_params = BTreeMap::new();
    eq_params.insert(ParamKey::new("low_freq_hz")?, float_param(100.0)?);
    eq_params.insert(ParamKey::new("low_gain_db")?, float_param(eq_low)?);
    eq_params.insert(ParamKey::new("mid_freq_hz")?, float_param(1_000.0)?);
    eq_params.insert(ParamKey::new("mid_gain_db")?, float_param(eq_mid)?);
    eq_params.insert(ParamKey::new("high_freq_hz")?, float_param(8_000.0)?);
    eq_params.insert(ParamKey::new("high_gain_db")?, float_param(eq_high)?);

    let mut comp_params = BTreeMap::new();
    comp_params.insert(ParamKey::new("threshold_db")?, float_param(comp_threshold)?);
    comp_params.insert(ParamKey::new("ratio")?, float_param(comp_ratio)?);
    comp_params.insert(ParamKey::new("attack_ms")?, float_param(15.0)?);
    comp_params.insert(ParamKey::new("release_ms")?, float_param(120.0)?);
    comp_params.insert(ParamKey::new("makeup_gain_db")?, float_param(0.0)?);

    let mut lim_params = BTreeMap::new();
    lim_params.insert(
        ParamKey::new("threshold_db")?,
        float_param(limiter_threshold)?,
    );
    lim_params.insert(ParamKey::new("drive_db")?, float_param(limiter_drive)?);
    lim_params.insert(
        ParamKey::new("output_gain_db")?,
        float_param(limiter_output)?,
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
        lim_id,
        make_patch_node(lim_id, NODE_KIND_FX_SOFT_LIMITER, lim_params)?,
    );
    graph
        .edges
        .insert(edge_eq_comp, make_audio_edge(edge_eq_comp, eq_id, comp_id)?);
    graph.edges.insert(
        edge_comp_lim,
        make_audio_edge(edge_comp_lim, comp_id, lim_id)?,
    );
    graph
        .edges
        .insert(edge_lim_out, make_audio_edge(edge_lim_out, lim_id, out_id)?);

    let stages = vec![
        MasteringStageProposal {
            stage_name: "tonal_eq".to_string(),
            node_kind: NODE_KIND_FX_PARAMETRIC_EQ.to_string(),
            changes: vec![
                param_change("low_gain_db", 0.0, eq_low)?,
                param_change("mid_gain_db", 0.0, eq_mid)?,
                param_change("high_gain_db", 0.0, eq_high)?,
            ],
            rationale: "tilt master tonal balance toward reference spectral profile".to_string(),
        },
        MasteringStageProposal {
            stage_name: "glue_compressor".to_string(),
            node_kind: NODE_KIND_FX_COMPRESSOR.to_string(),
            changes: vec![
                param_change("threshold_db", -18.0, comp_threshold)?,
                param_change("ratio", 4.0, comp_ratio)?,
            ],
            rationale: "gentle bus glue compression calibrated to reference dynamic range"
                .to_string(),
        },
        MasteringStageProposal {
            stage_name: "true_peak_limiter".to_string(),
            node_kind: NODE_KIND_FX_SOFT_LIMITER.to_string(),
            changes: vec![
                param_change("threshold_db", -1.5, limiter_threshold)?,
                param_change("drive_db", 0.0, limiter_drive)?,
                param_change("output_gain_db", 0.0, limiter_output)?,
            ],
            rationale: format!(
                "enforce hard true-peak ceiling <= {limiter_ceiling:.2} dBTP toward {target_lufs:.1} LUFS"
            ),
        },
    ];

    let commands = vec![Command::ReplaceMasterFx {
        master_fx: Some(graph),
    }];
    let proposal_id = host.allocate_proposal_id()?;
    let diff = MasteringProposalDiff {
        proposal_id,
        base_revision,
        reference_hash: profile.source_hash.clone(),
        stages,
        commands: commands.clone(),
        target_lufs,
        true_peak_ceiling_dbtp: args.true_peak_ceiling_dbtp,
        safety_findings: Vec::new(),
    };
    diff.validate()
        .map_err(|err| McpError::invalid_field("true_peak_ceiling_dbtp", err.to_string()))?;

    host.store_proposal(StoredProposal {
        id: proposal_id,
        kind: ProposalKind::Mastering,
        status: ProposalStatus::Draft,
        base_revision,
        reference_hash: profile.source_hash,
        tick_range,
        commands,
        arrangement_diff: None,
        mastering_diff: Some(diff.clone()),
        preview_metrics: None,
        spectral_similarity_before: None,
        spectral_similarity_after: None,
        committed_revision: None,
    });

    Ok(json!({
        "status": ProposalStatus::Draft,
        "kind": ProposalKind::Mastering,
        "proposal": diff,
    }))
}
