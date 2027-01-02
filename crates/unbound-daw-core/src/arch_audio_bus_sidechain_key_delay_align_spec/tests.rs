use super::{
    AlignmentMode, AlignmentStatus, BusGraph, BusNodeId, BusNodeKind, BusNodeSpec,
    CompensationConfig, DelayUnit, ProcessorId, ProcessorLatency, SidechainAlignError,
    SidechainChannelPolicy, SidechainEdge, SidechainEdgeId, SidechainKeyAligner, TapPoint,
    verify_impulse_alignment,
};

fn node_id(s: &str) -> Result<BusNodeId, SidechainAlignError> {
    BusNodeId::new(s)
}

fn edge_id(s: &str) -> Result<SidechainEdgeId, SidechainAlignError> {
    SidechainEdgeId::new(s)
}

fn proc_id(s: &str) -> Result<ProcessorId, SidechainAlignError> {
    ProcessorId::new(s)
}

fn build_kick_bass_graph() -> Result<(BusGraph, BusNodeId, SidechainEdgeId), SidechainAlignError> {
    let mut graph = BusGraph::new();
    let kick = node_id("kick")?;
    let bass = node_id("bass")?;
    let master = node_id("master")?;
    let comp = proc_id("bass_comp")?;
    let sc_id = edge_id("sc_kick_to_bass")?;

    graph.add_node(BusNodeSpec {
        id: kick.clone(),
        label: "底鼓轨".to_string(),
        kind: BusNodeKind::AudioTrack,
        channels: 2,
        fader_latency_samples: 0,
        pan_latency_samples: 0,
        processors: vec![ProcessorLatency {
            id: proc_id("kick_eq")?,
            name: "底鼓均衡".to_string(),
            processing_latency_samples: 120,
            lookahead_samples: 0,
            bypassed: false,
            is_sidechain_detector: false,
        }],
    })?;

    graph.add_node(BusNodeSpec {
        id: bass.clone(),
        label: "贝斯总线".to_string(),
        kind: BusNodeKind::GroupBus,
        channels: 2,
        fader_latency_samples: 0,
        pan_latency_samples: 0,
        processors: vec![
            ProcessorLatency {
                id: proc_id("bass_sat")?,
                name: "贝斯饱和".to_string(),
                processing_latency_samples: 300,
                lookahead_samples: 0,
                bypassed: false,
                is_sidechain_detector: false,
            },
            ProcessorLatency {
                id: comp.clone(),
                name: "侧链压缩器".to_string(),
                processing_latency_samples: 64,
                lookahead_samples: 128,
                bypassed: false,
                is_sidechain_detector: true,
            },
        ],
    })?;

    graph.add_node(BusNodeSpec {
        id: master.clone(),
        label: "主输出总线".to_string(),
        kind: BusNodeKind::MasterBus,
        channels: 2,
        fader_latency_samples: 0,
        pan_latency_samples: 0,
        processors: Vec::new(),
    })?;

    graph.add_audio_edge(bass.clone(), master)?;
    graph.add_sidechain_edge(SidechainEdge {
        id: sc_id.clone(),
        key_source: kick,
        tap_point: TapPoint::PreFader,
        target_node: bass.clone(),
        target_processor: comp,
        extra_filter_latency_samples: 16,
        pre_delay_samples: 0,
        key_gain_db: 0.0,
        channel_policy: SidechainChannelPolicy::MonoSum,
        enabled: true,
    })?;

    Ok((graph, bass, sc_id))
}

#[test]
fn key_delayed_alignment_and_impulse_check() -> Result<(), SidechainAlignError> {
    let (graph, _bass, sc_id) = build_kick_bass_graph()?;
    let cfg = CompensationConfig::studio_default(48_000)?;
    let plan = graph.build_alignment_plan(&cfg)?;

    let edge_plan =
        plan.sidechain_plans
            .get(&sc_id)
            .ok_or_else(|| SidechainAlignError::MissingNode {
                node_id: sc_id.to_string(),
                context: "测试读取计划".to_string(),
            })?;

    assert_eq!(edge_plan.key_path_latency_samples, 136);
    assert_eq!(edge_plan.audio_arrival_latency_samples, 300);
    assert_eq!(edge_plan.detector_lookahead_samples, 128);
    assert_eq!(edge_plan.raw_delta_samples, 292);
    assert_eq!(edge_plan.key_delay_samples, 292);
    assert_eq!(edge_plan.audio_delay_samples, 0);
    assert_eq!(edge_plan.effective_residual_skew_samples, 0);
    assert_eq!(edge_plan.status, AlignmentStatus::AlignedWithKeyDelay);
    assert!(plan.is_fully_compensated());

    let impulse = verify_impulse_alignment(edge_plan, 1024, 10)?;
    assert!(impulse.is_exact_aligned);
    assert_eq!(impulse.measured_delta_samples, 0);
    assert_eq!(impulse.audio_peak_index, 438);
    assert_eq!(impulse.key_peak_index, 438);
    Ok(())
}

#[test]
fn audio_delayed_when_key_arrives_late() -> Result<(), SidechainAlignError> {
    let mut graph = BusGraph::new();
    let slow_key = node_id("slow_key")?;
    let target = node_id("target_bus")?;
    let comp = proc_id("comp")?;
    let sc_id = edge_id("sc_late")?;

    graph.add_node(BusNodeSpec {
        id: slow_key.clone(),
        label: "慢键控轨".to_string(),
        kind: BusNodeKind::AudioTrack,
        channels: 2,
        fader_latency_samples: 0,
        pan_latency_samples: 0,
        processors: vec![ProcessorLatency {
            id: proc_id("lin_phase_eq")?,
            name: "线性相位均衡".to_string(),
            processing_latency_samples: 512,
            lookahead_samples: 0,
            bypassed: false,
            is_sidechain_detector: false,
        }],
    })?;

    graph.add_node(BusNodeSpec {
        id: target.clone(),
        label: "目标总线".to_string(),
        kind: BusNodeKind::AuxBus,
        channels: 2,
        fader_latency_samples: 0,
        pan_latency_samples: 0,
        processors: vec![ProcessorLatency {
            id: comp.clone(),
            name: "门限器".to_string(),
            processing_latency_samples: 32,
            lookahead_samples: 64,
            bypassed: false,
            is_sidechain_detector: true,
        }],
    })?;

    graph.add_sidechain_edge(SidechainEdge {
        id: sc_id.clone(),
        key_source: slow_key,
        tap_point: TapPoint::PostFader,
        target_node: target,
        target_processor: comp,
        extra_filter_latency_samples: 0,
        pre_delay_samples: 0,
        key_gain_db: 0.0,
        channel_policy: SidechainChannelPolicy::StereoLinked,
        enabled: true,
    })?;

    let cfg = CompensationConfig::studio_default(48_000)?;
    let plan = graph.build_alignment_plan(&cfg)?;
    let edge_plan =
        plan.sidechain_plans
            .get(&sc_id)
            .ok_or_else(|| SidechainAlignError::MissingNode {
                node_id: sc_id.to_string(),
                context: "测试读取计划".to_string(),
            })?;

    assert_eq!(edge_plan.raw_delta_samples, -448);
    assert_eq!(edge_plan.key_delay_samples, 0);
    assert_eq!(edge_plan.audio_delay_samples, 448);
    assert_eq!(edge_plan.status, AlignmentStatus::AlignedWithAudioDelay);

    let impulse = verify_impulse_alignment(edge_plan, 1024, 16)?;
    assert!(impulse.is_exact_aligned);
    assert_eq!(impulse.audio_peak_index, 528);
    assert_eq!(impulse.key_peak_index, 528);
    Ok(())
}

#[test]
fn detects_feedback_cycle_in_sidechain_graph() -> Result<(), SidechainAlignError> {
    let mut graph = BusGraph::new();
    let a = node_id("bus_a")?;
    let b = node_id("bus_b")?;
    let comp_a = proc_id("comp_a")?;

    graph.add_node(BusNodeSpec {
        id: a.clone(),
        label: "总线甲".to_string(),
        kind: BusNodeKind::GroupBus,
        channels: 2,
        fader_latency_samples: 0,
        pan_latency_samples: 0,
        processors: vec![ProcessorLatency {
            id: comp_a.clone(),
            name: "压缩甲".to_string(),
            processing_latency_samples: 10,
            lookahead_samples: 0,
            bypassed: false,
            is_sidechain_detector: true,
        }],
    })?;

    graph.add_node(BusNodeSpec {
        id: b.clone(),
        label: "总线乙".to_string(),
        kind: BusNodeKind::GroupBus,
        channels: 2,
        fader_latency_samples: 0,
        pan_latency_samples: 0,
        processors: Vec::new(),
    })?;

    graph.add_audio_edge(a.clone(), b.clone())?;
    graph.add_sidechain_edge(SidechainEdge {
        id: edge_id("sc_cycle")?,
        key_source: b,
        tap_point: TapPoint::PreFader,
        target_node: a,
        target_processor: comp_a,
        extra_filter_latency_samples: 0,
        pre_delay_samples: 0,
        key_gain_db: 0.0,
        channel_policy: SidechainChannelPolicy::MonoSum,
        enabled: true,
    })?;

    let cfg = CompensationConfig::studio_default(48_000)?;
    let result = graph.build_alignment_plan(&cfg);
    assert!(matches!(
        result,
        Err(SidechainAlignError::CycleDetected { .. })
    ));
    Ok(())
}

#[test]
fn strict_budget_rejects_and_auto_budget_clamps() -> Result<(), SidechainAlignError> {
    let (graph, _bass, sc_id) = build_kick_bass_graph()?;

    let mut strict_cfg = CompensationConfig::studio_default(48_000)?;
    strict_cfg.alignment_mode = AlignmentMode::StrictRejectOverflow;
    strict_cfg.max_compensation_samples = 100;
    let strict_err = graph.build_alignment_plan(&strict_cfg);
    assert!(matches!(
        strict_err,
        Err(SidechainAlignError::CompensationBudgetExceeded {
            required_samples: 292,
            max_samples: 100,
            ..
        })
    ));

    let mut auto_cfg = CompensationConfig::studio_default(48_000)?;
    auto_cfg.max_compensation_samples = 100;
    let plan = graph.build_alignment_plan(&auto_cfg)?;
    let edge_plan =
        plan.sidechain_plans
            .get(&sc_id)
            .ok_or_else(|| SidechainAlignError::MissingNode {
                node_id: sc_id.to_string(),
                context: "测试截断计划".to_string(),
            })?;
    assert_eq!(edge_plan.status, AlignmentStatus::ClampedByBudget);
    assert_eq!(edge_plan.key_delay_samples, 100);
    assert_eq!(edge_plan.effective_residual_skew_samples, 192);
    assert!(!plan.is_fully_compensated());
    assert!(plan.has_warnings());
    Ok(())
}

#[test]
fn delay_unit_conversion_and_channel_policy_sanitization() -> Result<(), SidechainAlignError> {
    let samples = DelayUnit::Milliseconds(10.0).to_samples(48_000)?;
    assert_eq!(samples, 480);
    assert!(matches!(
        DelayUnit::Milliseconds(-1.0).to_samples(48_000),
        Err(SidechainAlignError::InvalidDelayMs { .. })
    ));

    let (graph, _bass, sc_id) = build_kick_bass_graph()?;
    let cfg = CompensationConfig::studio_default(48_000)?;
    let plan = graph.build_alignment_plan(&cfg)?;
    let edge_plan =
        plan.sidechain_plans
            .get(&sc_id)
            .ok_or_else(|| SidechainAlignError::MissingNode {
                node_id: sc_id.to_string(),
                context: "测试净化".to_string(),
            })?;
    let mut aligner = SidechainKeyAligner::from_plan(edge_plan)?;
    let audio_l = vec![0.0_f32, f32::NAN, 0.5];
    let audio_r = vec![0.0_f32, f32::INFINITY, -0.5];
    let key_l = vec![1.0_f32, 0.0, 0.0];
    let key_r = vec![0.0_f32, 0.0, 0.0];
    let mut out_al = vec![0.0_f32; 3];
    let mut out_ar = vec![0.0_f32; 3];
    let mut out_kl = vec![0.0_f32; 3];
    let mut out_kr = vec![0.0_f32; 3];
    aligner.process_stereo_block(
        &audio_l,
        &audio_r,
        &key_l,
        &key_r,
        &mut out_al,
        &mut out_ar,
        &mut out_kl,
        &mut out_kr,
    )?;
    assert!(aligner.sanitized_count() >= 2);
    assert!(out_al.iter().all(|v| v.is_finite()));
    assert!(out_ar.iter().all(|v| v.is_finite()));
    Ok(())
}

#[test]
fn fingerprint_is_deterministic_across_runs() -> Result<(), SidechainAlignError> {
    let (graph_a, _, _) = build_kick_bass_graph()?;
    let (graph_b, _, _) = build_kick_bass_graph()?;
    let cfg = CompensationConfig::studio_default(48_000)?;
    let plan_a = graph_a.build_alignment_plan(&cfg)?;
    let plan_b = graph_b.build_alignment_plan(&cfg)?;
    assert_eq!(plan_a.fingerprint, plan_b.fingerprint);
    assert_eq!(plan_a.summary, plan_b.summary);
    Ok(())
}
