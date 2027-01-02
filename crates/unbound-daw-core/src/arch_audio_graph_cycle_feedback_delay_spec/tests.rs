use super::*;

fn build_simple_dag() -> Result<AudioRoutingGraph, GraphCycleSpecError> {
    let mut graph = AudioRoutingGraph::new();
    graph.add_node(
        AudioGraphNode::new(1, "人声轨道", AudioNodeKind::InputTrack)
            .with_latency_samples(64)
            .with_gain_linear(1.0),
    )?;
    graph.add_node(
        AudioGraphNode::new(2, "人声均衡器", AudioNodeKind::EffectInsert)
            .with_latency_samples(128)
            .with_gain_linear(1.0),
    )?;
    graph.add_node(
        AudioGraphNode::new(3, "伴奏轨道", AudioNodeKind::Instrument)
            .with_latency_samples(32)
            .with_gain_linear(1.0),
    )?;
    graph.add_node(
        AudioGraphNode::new(4, "总输出母线", AudioNodeKind::MasterOut)
            .with_latency_samples(16)
            .with_gain_linear(1.0),
    )?;
    graph.add_edge(AudioGraphEdge::new(10, 1, 2, AudioEdgeKind::MainSignal))?;
    graph.add_edge(AudioGraphEdge::new(11, 2, 4, AudioEdgeKind::MainSignal))?;
    graph.add_edge(AudioGraphEdge::new(12, 3, 4, AudioEdgeKind::MainSignal))?;
    Ok(graph)
}

fn build_feedback_bus_graph(feedback_gain: f64) -> Result<AudioRoutingGraph, GraphCycleSpecError> {
    let mut graph = AudioRoutingGraph::new();
    graph.add_node(
        AudioGraphNode::new(1, "输入轨", AudioNodeKind::InputTrack).with_latency_samples(32),
    )?;
    graph.add_node(
        AudioGraphNode::new(2, "延迟发送母线", AudioNodeKind::SendBus)
            .with_latency_samples(128)
            .with_gain_linear(0.9),
    )?;
    graph.add_node(
        AudioGraphNode::new(3, "混响返回母线", AudioNodeKind::ReturnBus)
            .with_latency_samples(256)
            .with_gain_linear(0.9),
    )?;
    graph.add_node(
        AudioGraphNode::new(4, "主母线", AudioNodeKind::MasterOut).with_latency_samples(16),
    )?;
    graph.add_edge(AudioGraphEdge::new(100, 1, 2, AudioEdgeKind::MainSignal))?;
    graph.add_edge(AudioGraphEdge::new(101, 2, 3, AudioEdgeKind::AuxSend))?;
    graph.add_edge(
        AudioGraphEdge::new(102, 3, 2, AudioEdgeKind::ExplicitFeedback)
            .with_gain_linear(feedback_gain),
    )?;
    graph.add_edge(AudioGraphEdge::new(103, 3, 4, AudioEdgeKind::MainSignal))?;
    Ok(graph)
}

#[test]
fn test_strict_dag_passes_and_computes_pdc_alignment() -> Result<(), GraphCycleSpecError> {
    let graph = build_simple_dag()?;
    let config = GraphCycleSpecConfig {
        routing_mode: FeedbackRoutingMode::StrictDag,
        ..GraphCycleSpecConfig::default()
    };
    let plan = compile_audio_graph_plan(&graph, &config)?;
    assert!(!plan.has_feedback_cycles());
    assert!(plan.broken_back_edges.is_empty());
    assert!(plan.implicit_delay_nodes.is_empty());
    assert_eq!(plan.topological_order.len(), 4);
    assert_eq!(plan.max_forward_latency_samples, 208);

    let track_a = match plan.pdc_schedules.get(&1) {
        Some(v) => v,
        None => {
            assert!(false, "缺少节点 1 的延迟补偿计划");
            return Ok(());
        }
    };
    let track_b = match plan.pdc_schedules.get(&3) {
        Some(v) => v,
        None => {
            assert!(false, "缺少节点 3 的延迟补偿计划");
            return Ok(());
        }
    };
    assert!(!track_a.pdc_exempt);
    assert!(!track_b.pdc_exempt);
    assert_eq!(track_b.total_output_latency_samples, 32);
    assert_eq!(track_b.compensation_delay_samples, 176);
    Ok(())
}

#[test]
fn test_strict_dag_rejects_feedback_cycle_with_chinese_error() -> Result<(), GraphCycleSpecError> {
    let graph = build_feedback_bus_graph(0.6)?;
    let config = GraphCycleSpecConfig {
        routing_mode: FeedbackRoutingMode::StrictDag,
        ..GraphCycleSpecConfig::default()
    };
    let result = compile_audio_graph_plan(&graph, &config);
    match result {
        Err(GraphCycleSpecError::StrictDagCycleDetected {
            scc_count,
            sample_nodes,
        }) => {
            assert_eq!(scc_count, 1);
            assert_eq!(sample_nodes, vec![2, 3]);
            let rendered = format!(
                "{}",
                GraphCycleSpecError::StrictDagCycleDetected {
                    scc_count,
                    sample_nodes,
                }
            );
            assert!(rendered.contains("严格无环图模式禁止反馈环"));
        }
        other => {
            assert!(false, "应当返回严格无环图环路错误，实际结果：{:?}", other);
        }
    }
    Ok(())
}

#[test]
fn test_allow_feedback_inserts_one_block_delay_and_pdc_exemptions()
-> Result<(), GraphCycleSpecError> {
    let graph = build_feedback_bus_graph(0.6)?;
    let config = GraphCycleSpecConfig {
        routing_mode: FeedbackRoutingMode::AllowImplicitBlockDelay,
        back_edge_policy: BackEdgeSelectionPolicy::PreferExplicitFeedbackEdges,
        block_size_samples: 128,
        sample_rate_hz: 48_000,
        ..GraphCycleSpecConfig::default()
    };
    let plan = compile_audio_graph_plan(&graph, &config)?;
    assert!(plan.has_feedback_cycles());
    assert_eq!(plan.scc_report.cyclic_component_ids.len(), 1);
    assert_eq!(plan.broken_back_edges, vec![102]);
    assert_eq!(plan.implicit_delay_nodes.len(), 1);

    let delay_node = &plan.implicit_delay_nodes[0];
    assert_eq!(delay_node.replaced_edge_id, 102);
    assert_eq!(delay_node.source_node_id, 3);
    assert_eq!(delay_node.target_node_id, 2);
    assert_eq!(delay_node.delay_samples, 128);
    assert!(delay_node.pdc_exempt);

    assert!(plan.is_node_pdc_exempt(2));
    assert!(plan.is_node_pdc_exempt(3));
    assert!(plan.is_node_pdc_exempt(delay_node.synthetic_node_id));
    assert!(!plan.is_node_pdc_exempt(1));
    assert!(!plan.is_node_pdc_exempt(4));
    assert!(plan.pdc_exemptions.len() >= 4);
    assert!(!plan.has_critical_gain_alerts());
    Ok(())
}

#[test]
fn test_require_explicit_feedback_edge_rejects_unannotated_cycle() -> Result<(), GraphCycleSpecError>
{
    let mut graph = AudioRoutingGraph::new();
    graph.add_node(AudioGraphNode::new(10, "节点甲", AudioNodeKind::GroupBus))?;
    graph.add_node(AudioGraphNode::new(11, "节点乙", AudioNodeKind::GroupBus))?;
    graph.add_edge(AudioGraphEdge::new(200, 10, 11, AudioEdgeKind::MainSignal))?;
    graph.add_edge(AudioGraphEdge::new(201, 11, 10, AudioEdgeKind::MainSignal))?;

    let config = GraphCycleSpecConfig {
        routing_mode: FeedbackRoutingMode::RequireExplicitFeedbackEdge,
        ..GraphCycleSpecConfig::default()
    };
    let result = compile_audio_graph_plan(&graph, &config);
    match result {
        Err(GraphCycleSpecError::UnannotatedFeedbackCycle { member_nodes, .. }) => {
            assert_eq!(member_nodes, vec![10, 11]);
        }
        other => {
            assert!(false, "应当拒绝未标注反馈环，实际结果：{:?}", other);
        }
    }
    Ok(())
}

#[test]
fn test_self_loop_detection_and_break() -> Result<(), GraphCycleSpecError> {
    let mut graph = AudioRoutingGraph::new();
    graph.add_node(
        AudioGraphNode::new(5, "自反馈磁带延迟", AudioNodeKind::EffectInsert).with_gain_linear(0.8),
    )?;
    graph.add_edge(
        AudioGraphEdge::new(50, 5, 5, AudioEdgeKind::ExplicitFeedback).with_gain_linear(0.75),
    )?;

    let config = GraphCycleSpecConfig::default();
    let plan = compile_audio_graph_plan(&graph, &config)?;
    assert_eq!(plan.scc_report.components.len(), 1);
    assert!(plan.scc_report.components[0].is_self_loop);
    assert!(plan.scc_report.components[0].is_cyclic);
    assert!((plan.scc_report.components[0].max_loop_gain_linear - 0.6).abs() < 1.0e-9);
    assert_eq!(plan.broken_back_edges, vec![50]);
    assert_eq!(plan.topological_order, vec![5]);
    assert!(
        plan.diagnostics
            .iter()
            .any(|d| d.code == DiagnosticCode::SelfLoopDetected)
    );
    Ok(())
}

#[test]
fn test_static_loop_gain_exceeds_threshold_emits_critical_alert() -> Result<(), GraphCycleSpecError>
{
    let graph = build_feedback_bus_graph(1.4)?;
    let config = GraphCycleSpecConfig::default();
    let plan = compile_audio_graph_plan(&graph, &config)?;
    assert!(plan.has_critical_gain_alerts());
    assert_eq!(plan.static_loop_gain_alerts.len(), 1);

    let alert = &plan.static_loop_gain_alerts[0];
    assert!(alert.exceeds_threshold);
    assert!(alert.max_loop_gain_linear > config.breaker.max_static_loop_gain_linear);
    assert!(alert.recommended_attenuation_linear < 1.0);
    assert!(alert.message.contains("超过安全上限"));
    Ok(())
}

#[test]
fn test_lowest_gain_policy_breaks_weakest_edge() -> Result<(), GraphCycleSpecError> {
    let mut graph = AudioRoutingGraph::new();
    graph.add_node(AudioGraphNode::new(1, "甲", AudioNodeKind::EffectInsert))?;
    graph.add_node(AudioGraphNode::new(2, "乙", AudioNodeKind::EffectInsert))?;
    graph.add_node(AudioGraphNode::new(3, "丙", AudioNodeKind::EffectInsert))?;
    graph.add_edge(
        AudioGraphEdge::new(10, 1, 2, AudioEdgeKind::MainSignal).with_gain_linear(0.95),
    )?;
    graph.add_edge(
        AudioGraphEdge::new(11, 2, 3, AudioEdgeKind::MainSignal).with_gain_linear(0.25),
    )?;
    graph.add_edge(
        AudioGraphEdge::new(12, 3, 1, AudioEdgeKind::MainSignal).with_gain_linear(0.85),
    )?;

    let config = GraphCycleSpecConfig {
        routing_mode: FeedbackRoutingMode::AllowImplicitBlockDelay,
        back_edge_policy: BackEdgeSelectionPolicy::LowestGainFirst,
        ..GraphCycleSpecConfig::default()
    };
    let plan = compile_audio_graph_plan(&graph, &config)?;
    assert_eq!(plan.broken_back_edges, vec![11]);
    assert_eq!(plan.topological_order, vec![3, 1, 2]);
    Ok(())
}

#[test]
fn test_runtime_one_block_delay_semantics() -> Result<(), GraphCycleSpecError> {
    let graph = build_feedback_bus_graph(0.5)?;
    let config = GraphCycleSpecConfig {
        block_size_samples: 16,
        ..GraphCycleSpecConfig::default()
    };
    let plan = compile_audio_graph_plan(&graph, &config)?;
    let delay_id = plan.implicit_delay_nodes[0].synthetic_node_id;
    let mut runtime = FeedbackLoopRuntime::from_compiled_plan(&plan, &config.breaker)?;

    let block_1 = vec![0.25; 16];
    let (out_1, metrics_1) = runtime.process_feedback_block(delay_id, &block_1)?;
    assert_eq!(out_1, vec![0.0; 16]);
    assert_eq!(metrics_1.state, LoopBreakerState::Closed);

    let block_2 = vec![0.5; 16];
    let (out_2, metrics_2) = runtime.process_feedback_block(delay_id, &block_2)?;
    assert_eq!(out_2, vec![0.25; 16]);
    assert_eq!(metrics_2.state, LoopBreakerState::Closed);

    let block_3 = vec![0.0; 16];
    let (out_3, _) = runtime.process_feedback_block(delay_id, &block_3)?;
    assert_eq!(out_3, vec![0.5; 16]);
    Ok(())
}

#[test]
fn test_runtime_nan_and_inf_immediately_trip_and_zero_buffer() -> Result<(), GraphCycleSpecError> {
    let graph = build_feedback_bus_graph(0.5)?;
    let config = GraphCycleSpecConfig {
        block_size_samples: 16,
        ..GraphCycleSpecConfig::default()
    };
    let plan = compile_audio_graph_plan(&graph, &config)?;
    let delay_id = plan.implicit_delay_nodes[0].synthetic_node_id;
    let mut runtime = FeedbackLoopRuntime::from_compiled_plan(&plan, &config.breaker)?;

    let warmup = vec![0.3; 16];
    let _ = runtime.process_feedback_block(delay_id, &warmup)?;

    let mut poisoned = vec![0.1; 16];
    poisoned[4] = f64::NAN;
    poisoned[9] = f64::INFINITY;
    let (out_tripped, metrics) = runtime.process_feedback_block(delay_id, &poisoned)?;
    assert_eq!(out_tripped, vec![0.0; 16]);
    assert_eq!(metrics.state, LoopBreakerState::Tripped);
    assert_eq!(
        metrics.trip_reason,
        Some(BreakerTripReason::NonFiniteSampleDetected)
    );
    assert_eq!(metrics.non_finite_count, 2);

    let summary = runtime.summary();
    assert_eq!(summary.tripped_nodes, 1);
    assert_eq!(summary.cumulative_non_finite_sanitized, 2);
    assert_eq!(summary.cumulative_buffer_clears, 1);
    Ok(())
}

#[test]
fn test_runtime_peak_overload_trip_hold_and_smooth_recovery() -> Result<(), GraphCycleSpecError> {
    let graph = build_feedback_bus_graph(0.5)?;
    let mut config = GraphCycleSpecConfig {
        block_size_samples: 16,
        ..GraphCycleSpecConfig::default()
    };
    config.breaker.peak_trip_threshold_linear = 2.0;
    config.breaker.soft_clip_ceiling_linear = 1.0;
    config.breaker.consecutive_overload_blocks_to_trip = 2;
    config.breaker.hold_blocks_before_recovery = 2;
    config.breaker.recovery_ramp_blocks = 2;
    config.breaker.dc_offset_trip_threshold = 5.0;

    let plan = compile_audio_graph_plan(&graph, &config)?;
    let delay_id = plan.implicit_delay_nodes[0].synthetic_node_id;
    let mut runtime = FeedbackLoopRuntime::from_compiled_plan(&plan, &config.breaker)?;

    let mut hot_block = vec![0.0; 16];
    for (idx, sample) in hot_block.iter_mut().enumerate() {
        *sample = if idx % 2 == 0 { 2.5 } else { -2.5 };
    }

    let (_, m1) = runtime.process_feedback_block(delay_id, &hot_block)?;
    assert_eq!(m1.state, LoopBreakerState::Attenuating);
    assert!(m1.output_peak_linear <= 1.0 + 1.0e-9);

    let (out2, m2) = runtime.process_feedback_block(delay_id, &hot_block)?;
    assert_eq!(m2.state, LoopBreakerState::Tripped);
    assert_eq!(m2.trip_reason, Some(BreakerTripReason::PeakLevelExceeded));
    assert_eq!(out2, vec![0.0; 16]);

    let calm_block = vec![0.2; 16];
    let (_, m3) = runtime.process_feedback_block(delay_id, &calm_block)?;
    assert_eq!(m3.state, LoopBreakerState::Tripped);
    let (_, m4) = runtime.process_feedback_block(delay_id, &calm_block)?;
    assert_eq!(m4.state, LoopBreakerState::Tripped);
    let (_, m5) = runtime.process_feedback_block(delay_id, &calm_block)?;
    assert_eq!(m5.state, LoopBreakerState::Recovering);
    assert!((m5.applied_gain_linear - 0.5).abs() < 1.0e-9);
    let (_, m6) = runtime.process_feedback_block(delay_id, &calm_block)?;
    assert_eq!(m6.state, LoopBreakerState::Closed);
    assert!((m6.applied_gain_linear - 1.0).abs() < 1.0e-9);
    Ok(())
}

#[test]
fn test_dc_offset_trips_breaker_and_manual_reset_restores() -> Result<(), GraphCycleSpecError> {
    let graph = build_feedback_bus_graph(0.5)?;
    let config = GraphCycleSpecConfig {
        block_size_samples: 16,
        ..GraphCycleSpecConfig::default()
    };
    let plan = compile_audio_graph_plan(&graph, &config)?;
    let delay_id = plan.implicit_delay_nodes[0].synthetic_node_id;
    let mut runtime = FeedbackLoopRuntime::from_compiled_plan(&plan, &config.breaker)?;

    let dc_block = vec![0.8; 16];
    let (_, metrics) = runtime.process_feedback_block(delay_id, &dc_block)?;
    assert_eq!(metrics.state, LoopBreakerState::Tripped);
    assert_eq!(
        metrics.trip_reason,
        Some(BreakerTripReason::DcOffsetExceeded)
    );

    runtime.manual_reset_node(delay_id)?;
    let quiet_block = vec![0.05; 16];
    let (_, after_reset) = runtime.process_feedback_block(delay_id, &quiet_block)?;
    assert_eq!(after_reset.state, LoopBreakerState::Closed);
    Ok(())
}

#[test]
fn test_plan_fingerprint_is_deterministic() -> Result<(), GraphCycleSpecError> {
    let graph_a = build_feedback_bus_graph(0.7)?;
    let graph_b = build_feedback_bus_graph(0.7)?;
    let config = GraphCycleSpecConfig::default();
    let plan_a = compile_audio_graph_plan(&graph_a, &config)?;
    let plan_b = compile_audio_graph_plan(&graph_b, &config)?;
    assert_eq!(plan_a.plan_fingerprint, plan_b.plan_fingerprint);
    assert_ne!(plan_a.plan_fingerprint, 0);
    Ok(())
}

#[test]
fn test_validation_guards_and_error_paths() {
    let mut bad_config = GraphCycleSpecConfig::default();
    bad_config.block_size_samples = 4;
    assert!(bad_config.validate().is_err());

    let mut graph = AudioRoutingGraph::new();
    let reserved = graph.add_node(AudioGraphNode::new(
        1_000_000,
        "非法保留号段",
        AudioNodeKind::EffectInsert,
    ));
    assert!(matches!(
        reserved,
        Err(GraphCycleSpecError::ReservedSyntheticNodeId { .. })
    ));

    let bad_gain = graph.add_node(
        AudioGraphNode::new(1, "非法增益节点", AudioNodeKind::EffectInsert)
            .with_gain_linear(f64::NAN),
    );
    assert!(matches!(
        bad_gain,
        Err(GraphCycleSpecError::InvalidGainValue { .. })
    ));

    assert!((db_to_linear(0.0) - 1.0).abs() < 1.0e-12);
    assert!((linear_to_db(1.0) - 0.0).abs() < 1.0e-12);
    assert_eq!(linear_to_db(0.0), -240.0);
}
