use super::*;

fn make_node(id: u32, name: &str, kind: AudioNodeKind, latency_samples: u32) -> AudioNodeSpec {
    AudioNodeSpec {
        id: AudioNodeId(id),
        name: name.to_string(),
        kind,
        latency_samples,
        channels: 2,
        bypassed: false,
    }
}

fn make_edge(
    id: u32,
    from: u32,
    to: u32,
    kind: RoutingEdgeKind,
    gain_linear: f64,
) -> RoutingEdgeSpec {
    RoutingEdgeSpec {
        id: RoutingEdgeId(id),
        from: AudioNodeId(from),
        to: AudioNodeId(to),
        kind,
        gain_linear,
        pre_fader: false,
        enabled: true,
    }
}

#[test]
fn acyclic_graph_needs_no_taps_and_audits_pdc_compensation() -> Result<(), String> {
    let mut graph = AudioRoutingGraph::new();
    graph
        .add_node(make_node(1, "主唱轨", AudioNodeKind::Track, 64))
        .map_err(|e| e.to_string())?;
    graph
        .add_node(make_node(2, "伴奏轨", AudioNodeKind::Track, 0))
        .map_err(|e| e.to_string())?;
    graph
        .add_node(make_node(3, "线相位均衡", AudioNodeKind::EffectInsert, 128))
        .map_err(|e| e.to_string())?;
    graph
        .add_node(make_node(4, "主输出母线", AudioNodeKind::MasterBus, 32))
        .map_err(|e| e.to_string())?;

    graph
        .add_edge(make_edge(10, 1, 3, RoutingEdgeKind::MainSignal, 1.0))
        .map_err(|e| e.to_string())?;
    graph
        .add_edge(make_edge(11, 3, 4, RoutingEdgeKind::MainSignal, 1.0))
        .map_err(|e| e.to_string())?;
    graph
        .add_edge(make_edge(12, 2, 4, RoutingEdgeKind::MainSignal, 1.0))
        .map_err(|e| e.to_string())?;

    let plan = build_feedback_breaker_plan(&graph, &default_config()).map_err(|e| e.to_string())?;
    assert_eq!(plan.feedback_scc_count, 0);
    assert!(plan.selected_back_edges.is_empty());
    assert!(plan.delay_taps.is_empty());
    assert_eq!(plan.execution_order.len(), 4);
    assert_eq!(plan.latency_report.critical_path_latency_samples, 224);

    let comp_edge_12 = plan
        .latency_report
        .edge_compensations
        .iter()
        .find(|c| c.edge_id == RoutingEdgeId(12))
        .ok_or_else(|| "缺少边 12 的延迟补偿记录".to_string())?;
    assert_eq!(comp_edge_12.required_compensation_samples, 192);
    assert!(!comp_edge_12.involves_feedback_tap);
    Ok(())
}

#[test]
fn prioritizes_aux_send_and_sidechain_over_main_signal_for_back_edge_cut() -> Result<(), String> {
    let mut graph = AudioRoutingGraph::new();
    graph
        .add_node(make_node(1, "鼓组轨", AudioNodeKind::Track, 16))
        .map_err(|e| e.to_string())?;
    graph
        .add_node(make_node(2, "混响辅助母线", AudioNodeKind::AuxBus, 48))
        .map_err(|e| e.to_string())?;
    graph
        .add_node(make_node(
            3,
            "侧链压缩检测器",
            AudioNodeKind::SidechainDetector,
            8,
        ))
        .map_err(|e| e.to_string())?;
    graph
        .add_node(make_node(4, "主输出母线", AudioNodeKind::MasterBus, 0))
        .map_err(|e| e.to_string())?;

    graph
        .add_edge(make_edge(101, 1, 2, RoutingEdgeKind::MainSignal, 0.9))
        .map_err(|e| e.to_string())?;
    graph
        .add_edge(make_edge(102, 2, 3, RoutingEdgeKind::AuxSend, 0.6))
        .map_err(|e| e.to_string())?;
    graph
        .add_edge(make_edge(103, 3, 1, RoutingEdgeKind::SidechainKey, 0.5))
        .map_err(|e| e.to_string())?;
    graph
        .add_edge(make_edge(104, 2, 4, RoutingEdgeKind::MainSignal, 1.0))
        .map_err(|e| e.to_string())?;

    let mut cfg = default_config();
    cfg.block_size_samples = 128;

    let plan = build_feedback_breaker_plan(&graph, &cfg).map_err(|e| e.to_string())?;
    assert_eq!(plan.feedback_scc_count, 1);
    assert_eq!(plan.selected_back_edges, vec![RoutingEdgeId(103)]);
    assert_eq!(plan.delay_taps.len(), 1);
    let tap = &plan.delay_taps[0];
    assert_eq!(tap.replaced_edge_id, RoutingEdgeId(103));
    assert_eq!(tap.original_edge_kind, RoutingEdgeKind::SidechainKey);
    assert_eq!(tap.delay_samples, 128);
    assert!(!tap.gain_was_clamped);
    assert!(tap.dc_blocker_enabled);

    let pos_read = plan
        .execution_order
        .iter()
        .position(|id| *id == tap.read_node_id)
        .ok_or_else(|| "拓扑序列中缺少抽头读取节点".to_string())?;
    let pos_target = plan
        .execution_order
        .iter()
        .position(|id| *id == AudioNodeId(1))
        .ok_or_else(|| "拓扑序列中缺少目标节点 1".to_string())?;
    let pos_source = plan
        .execution_order
        .iter()
        .position(|id| *id == AudioNodeId(3))
        .ok_or_else(|| "拓扑序列中缺少源节点 3".to_string())?;
    let pos_write = plan
        .execution_order
        .iter()
        .position(|id| *id == tap.write_node_id)
        .ok_or_else(|| "拓扑序列中缺少抽头写入节点".to_string())?;
    assert!(pos_read < pos_target);
    assert!(pos_source < pos_write);

    let audit_node_1 = plan
        .latency_report
        .node_audits
        .get(&AudioNodeId(1))
        .ok_or_else(|| "缺少节点 1 的延迟审计".to_string())?;
    assert!(audit_node_1.receives_feedback_tap);
    assert_eq!(audit_node_1.feedback_tap_delay_samples, 128);
    Ok(())
}

#[test]
fn self_loop_is_detected_and_broken_with_single_block_tap() -> Result<(), String> {
    let mut graph = AudioRoutingGraph::new();
    graph
        .add_node(make_node(
            10,
            "磁带延迟效果器",
            AudioNodeKind::EffectInsert,
            24,
        ))
        .map_err(|e| e.to_string())?;
    graph
        .add_edge(make_edge(20, 10, 10, RoutingEdgeKind::AuxSend, 0.7))
        .map_err(|e| e.to_string())?;

    let plan = build_feedback_breaker_plan(&graph, &default_config()).map_err(|e| e.to_string())?;
    assert_eq!(plan.feedback_scc_count, 1);
    assert!(plan.sccs[0].is_self_loop);
    assert_eq!(plan.selected_back_edges, vec![RoutingEdgeId(20)]);
    assert_eq!(plan.delay_taps.len(), 1);
    assert!(
        plan.diagnostics
            .iter()
            .any(|d| d.code == DiagnosticCode::SelfLoopBroken)
    );
    Ok(())
}

#[test]
fn feedback_gain_safety_clamping_and_strict_rejection() -> Result<(), String> {
    let mut graph = AudioRoutingGraph::new();
    graph
        .add_node(make_node(1, "发送母线A", AudioNodeKind::AuxBus, 0))
        .map_err(|e| e.to_string())?;
    graph
        .add_node(make_node(2, "发送母线B", AudioNodeKind::AuxBus, 0))
        .map_err(|e| e.to_string())?;
    graph
        .add_edge(make_edge(1, 1, 2, RoutingEdgeKind::MainSignal, 1.25))
        .map_err(|e| e.to_string())?;
    graph
        .add_edge(make_edge(2, 2, 1, RoutingEdgeKind::AuxSend, 1.10))
        .map_err(|e| e.to_string())?;

    let mut clamp_cfg = default_config();
    clamp_cfg.safety_policy.max_single_edge_gain_linear = 0.90;
    clamp_cfg.safety_policy.max_loop_roundtrip_gain_linear = 0.85;
    clamp_cfg.safety_policy.auto_clamp_gain = true;

    let plan = build_feedback_breaker_plan(&graph, &clamp_cfg).map_err(|e| e.to_string())?;
    assert_eq!(plan.delay_taps.len(), 1);
    let tap = &plan.delay_taps[0];
    assert!(tap.gain_was_clamped);
    assert!(tap.effective_gain_linear <= 0.90);
    assert!(tap.effective_gain_linear * 1.25 <= 0.85 + 1.0e-6);
    assert!(
        plan.diagnostics
            .iter()
            .any(|d| d.code == DiagnosticCode::FeedbackGainClamped)
    );
    assert!(
        plan.diagnostics
            .iter()
            .any(|d| d.code == DiagnosticCode::LoopRoundtripGainClamped)
    );

    let mut strict_cfg = clamp_cfg;
    strict_cfg.safety_policy.auto_clamp_gain = false;
    let err = match build_feedback_breaker_plan(&graph, &strict_cfg) {
        Ok(_) => return Err("预期严格模式下应拒绝超限反馈增益".to_string()),
        Err(err) => err,
    };
    assert!(matches!(
        err,
        FeedbackBreakerError::FeedbackGainExceedsSafetyLimit { .. }
    ));
    assert!(err.to_string().contains("超出单边安全上限"));
    Ok(())
}

#[test]
fn overlapping_cycles_select_minimal_cut_set_and_stable_digest() -> Result<(), String> {
    let mut graph = AudioRoutingGraph::new();
    for id in 1..=4 {
        graph
            .add_node(make_node(id, "总线节点", AudioNodeKind::AuxBus, 16))
            .map_err(|e| e.to_string())?;
    }
    graph
        .add_edge(make_edge(1, 1, 2, RoutingEdgeKind::MainSignal, 0.8))
        .map_err(|e| e.to_string())?;
    graph
        .add_edge(make_edge(2, 2, 3, RoutingEdgeKind::MainSignal, 0.8))
        .map_err(|e| e.to_string())?;
    graph
        .add_edge(make_edge(3, 3, 1, RoutingEdgeKind::AuxSend, 0.6))
        .map_err(|e| e.to_string())?;
    graph
        .add_edge(make_edge(4, 2, 4, RoutingEdgeKind::MainSignal, 0.8))
        .map_err(|e| e.to_string())?;
    graph
        .add_edge(make_edge(5, 4, 3, RoutingEdgeKind::GroupBus, 0.7))
        .map_err(|e| e.to_string())?;

    let cfg = default_config();
    let plan_first = build_feedback_breaker_plan(&graph, &cfg).map_err(|e| e.to_string())?;
    let plan_second = build_feedback_breaker_plan(&graph, &cfg).map_err(|e| e.to_string())?;

    assert_eq!(plan_first.selected_back_edges, vec![RoutingEdgeId(3)]);
    assert_eq!(plan_first.delay_taps.len(), 1);
    assert_eq!(
        plan_first.deterministic_digest,
        plan_second.deterministic_digest
    );
    assert_eq!(plan_first.execution_order, plan_second.execution_order);
    Ok(())
}

#[test]
fn validates_config_and_graph_errors_in_simplified_chinese() {
    let mut cfg = default_config();
    cfg.block_size_samples = 0;
    let err = cfg.validate();
    assert!(matches!(
        err,
        Err(FeedbackBreakerError::InvalidBlockSize {
            block_size_samples: 0
        })
    ));
    if let Err(e) = err {
        assert!(e.to_string().contains("音频块大小无效"));
    }

    let mut graph = AudioRoutingGraph::new();
    let bad_node_err = graph.add_node(AudioNodeSpec {
        id: AudioNodeId(1),
        name: "零声道异常轨".to_string(),
        kind: AudioNodeKind::Track,
        latency_samples: 0,
        channels: 0,
        bypassed: false,
    });
    assert!(matches!(
        bad_node_err,
        Err(FeedbackBreakerError::InvalidChannelCount {
            node_id: AudioNodeId(1),
            channels: 0
        })
    ));

    let missing_ref_err = graph.add_edge(make_edge(9, 1, 2, RoutingEdgeKind::MainSignal, 1.0));
    assert!(matches!(
        missing_ref_err,
        Err(FeedbackBreakerError::MissingNodeReference {
            edge_id: RoutingEdgeId(9),
            node_id: AudioNodeId(1),
            is_source: true
        })
    ));
}

#[test]
fn disjoint_sccs_bypassed_latency_and_tap_limit_enforcement() -> Result<(), String> {
    let mut graph = AudioRoutingGraph::new();
    graph
        .add_node(make_node(1, "轨道一", AudioNodeKind::Track, 64))
        .map_err(|e| e.to_string())?;
    graph
        .add_node(make_node(2, "混响母线一", AudioNodeKind::AuxBus, 32))
        .map_err(|e| e.to_string())?;
    graph
        .add_node(make_node(3, "轨道二", AudioNodeKind::Track, 128))
        .map_err(|e| e.to_string())?;
    graph
        .add_node(AudioNodeSpec {
            id: AudioNodeId(4),
            name: "旁通效果器".to_string(),
            kind: AudioNodeKind::EffectInsert,
            latency_samples: 512,
            channels: 2,
            bypassed: true,
        })
        .map_err(|e| e.to_string())?;
    graph
        .add_node(make_node(5, "孤立监听轨", AudioNodeKind::Track, 0))
        .map_err(|e| e.to_string())?;

    graph
        .add_edge(make_edge(1, 1, 2, RoutingEdgeKind::MainSignal, 0.8))
        .map_err(|e| e.to_string())?;
    graph
        .add_edge(make_edge(2, 2, 1, RoutingEdgeKind::AuxSend, 0.5))
        .map_err(|e| e.to_string())?;
    graph
        .add_edge(make_edge(3, 3, 4, RoutingEdgeKind::MainSignal, 0.8))
        .map_err(|e| e.to_string())?;
    graph
        .add_edge(make_edge(4, 4, 3, RoutingEdgeKind::SidechainKey, 0.4))
        .map_err(|e| e.to_string())?;

    let mut cfg = default_config();
    cfg.latency_warning_threshold_samples = 100;

    let plan = build_feedback_breaker_plan(&graph, &cfg).map_err(|e| e.to_string())?;
    assert_eq!(plan.feedback_scc_count, 2);
    assert_eq!(
        plan.selected_back_edges,
        vec![RoutingEdgeId(2), RoutingEdgeId(4)]
    );
    assert_eq!(plan.delay_taps.len(), 2);
    assert_eq!(plan.latency_report.total_feedback_tap_delay_samples, 512);
    assert_eq!(plan.latency_report.critical_path_latency_samples, 128);
    assert!(
        plan.diagnostics
            .iter()
            .any(|d| d.code == DiagnosticCode::LatencyBudgetExceeded)
    );
    assert!(plan.diagnostics.iter().any(
        |d| d.code == DiagnosticCode::IsolatedNodeDetected && d.node_id == Some(AudioNodeId(5))
    ));

    let mut limit_cfg = cfg;
    limit_cfg.max_inserted_taps = 1;
    let err = match build_feedback_breaker_plan(&graph, &limit_cfg) {
        Ok(_) => return Err("预期应触发抽头数量上限错误".to_string()),
        Err(err) => err,
    };
    assert!(matches!(
        err,
        FeedbackBreakerError::MaxTapCountExceeded {
            required_taps: 2,
            max_allowed_taps: 1
        }
    ));
    Ok(())
}
