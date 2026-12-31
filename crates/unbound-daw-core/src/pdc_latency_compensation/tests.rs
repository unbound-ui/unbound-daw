use super::{
    PdcConfig, PdcEdge, PdcEdgeKind, PdcError, PdcGraph, PdcNode, PdcNodeKind, compute_pdc_plan,
    samples_to_ms, verify_plan_digest,
};

fn build_diamond_graph() -> Result<PdcGraph, PdcError> {
    let mut graph = PdcGraph::new();
    graph.add_node(PdcNode::new(1, "主唱源", PdcNodeKind::Source, 0))?;
    graph.add_node(PdcNode::new(2, "快路径均衡器", PdcNodeKind::Plugin, 64))?;
    graph.add_node(PdcNode::new(
        3,
        "慢路径母带限幅器",
        PdcNodeKind::Plugin,
        512,
    ))?;
    graph.add_node(PdcNode::new(4, "混音母线", PdcNodeKind::Bus, 32))?;
    graph.add_node(PdcNode::new(5, "主输出", PdcNodeKind::Output, 0))?;

    graph.add_edge(PdcEdge::new(10, 1, 2, PdcEdgeKind::MainAudio, 0))?;
    graph.add_edge(PdcEdge::new(11, 1, 3, PdcEdgeKind::Send, 16))?;
    graph.add_edge(PdcEdge::new(12, 2, 4, PdcEdgeKind::MainAudio, 0))?;
    graph.add_edge(PdcEdge::new(13, 3, 4, PdcEdgeKind::MainAudio, 0))?;
    graph.add_edge(PdcEdge::new(14, 4, 5, PdcEdgeKind::MainAudio, 0))?;
    Ok(graph)
}

#[test]
fn linear_chain_longest_latency_and_path() -> Result<(), PdcError> {
    let mut graph = PdcGraph::new();
    graph.add_node(PdcNode::new(1, "轨道", PdcNodeKind::Track, 10))?;
    graph.add_node(PdcNode::new(2, "压缩器", PdcNodeKind::Plugin, 128))?;
    graph.add_node(PdcNode::new(3, "主母线", PdcNodeKind::Master, 22))?;
    graph.add_edge(PdcEdge::new(1, 1, 2, PdcEdgeKind::MainAudio, 4))?;
    graph.add_edge(PdcEdge::new(2, 2, 3, PdcEdgeKind::MainAudio, 6))?;

    let plan = compute_pdc_plan(&graph, &PdcConfig::default())?;
    assert_eq!(plan.topological_order, vec![1, 2, 3]);
    assert_eq!(plan.global_max_latency_samples, 170);
    assert_eq!(plan.critical_path, vec![1, 2, 3]);
    assert!(verify_plan_digest(&plan));
    assert!(plan.format_summary_zh().contains("全链路最大延迟：170"));
    Ok(())
}

#[test]
fn diamond_parallel_compensation_alignment() -> Result<(), PdcError> {
    let graph = build_diamond_graph()?;
    let plan = compute_pdc_plan(&graph, &PdcConfig::default())?;

    assert_eq!(plan.global_max_latency_samples, 560);
    assert_eq!(plan.critical_path, vec![1, 3, 4, 5]);

    let fast_edge = plan.edge_compensations.get(&12);
    let slow_edge = plan.edge_compensations.get(&13);
    assert_eq!(fast_edge.map(|e| e.compensation_delay_samples), Some(464));
    assert_eq!(slow_edge.map(|e| e.compensation_delay_samples), Some(0));

    let bus_alloc = plan.node_allocations.get(&4);
    assert_eq!(bus_alloc.map(|n| n.arrival_latency_samples), Some(528));
    assert_eq!(bus_alloc.map(|n| n.exit_latency_samples), Some(560));
    assert_eq!(
        bus_alloc.map(|n| n.input_compensation_max_samples),
        Some(464)
    );
    assert!(verify_plan_digest(&plan));
    Ok(())
}

#[test]
fn sidechain_toggle_changes_compensation() -> Result<(), PdcError> {
    let mut graph = PdcGraph::new();
    graph.add_node(PdcNode::new(1, "人声", PdcNodeKind::Track, 40))?;
    graph.add_node(PdcNode::new(2, "底鼓侧链", PdcNodeKind::Sidechain, 300))?;
    graph.add_node(PdcNode::new(3, "压限器", PdcNodeKind::Plugin, 20))?;
    graph.add_edge(PdcEdge::new(1, 1, 3, PdcEdgeKind::MainAudio, 0))?;
    graph.add_edge(PdcEdge::new(2, 2, 3, PdcEdgeKind::Sidechain, 0))?;

    let with_sc = PdcConfig {
        compensate_sidechain: true,
        ..PdcConfig::default()
    };
    let plan_with = compute_pdc_plan(&graph, &with_sc)?;
    assert_eq!(plan_with.global_max_latency_samples, 320);
    assert_eq!(
        plan_with
            .edge_compensations
            .get(&1)
            .map(|e| e.compensation_delay_samples),
        Some(260)
    );

    let without_sc = PdcConfig {
        compensate_sidechain: false,
        ..PdcConfig::default()
    };
    let plan_without = compute_pdc_plan(&graph, &without_sc)?;
    assert_eq!(plan_without.global_max_latency_samples, 300);
    assert_eq!(
        plan_without
            .node_allocations
            .get(&3)
            .map(|n| n.exit_latency_samples),
        Some(60)
    );
    assert!(!plan_without.edge_compensations.contains_key(&2));
    assert_eq!(
        plan_without
            .edge_compensations
            .get(&1)
            .map(|e| e.compensation_delay_samples),
        Some(0)
    );
    assert_ne!(plan_with.digest_fnv1a64, plan_without.digest_fnv1a64);
    Ok(())
}

#[test]
fn bypassed_node_latency_policy() -> Result<(), PdcError> {
    let mut graph = PdcGraph::new();
    graph.add_node(PdcNode::new(1, "音源", PdcNodeKind::Source, 10))?;
    graph.add_node(PdcNode::new(2, "卷积混响", PdcNodeKind::Plugin, 1024).with_bypassed(true))?;
    graph.add_node(PdcNode::new(3, "输出", PdcNodeKind::Output, 0))?;
    graph.add_edge(PdcEdge::new(1, 1, 2, PdcEdgeKind::MainAudio, 0))?;
    graph.add_edge(PdcEdge::new(2, 2, 3, PdcEdgeKind::MainAudio, 0))?;

    let skip_bypass = PdcConfig {
        compensate_bypassed: false,
        ..PdcConfig::default()
    };
    let plan_skip = compute_pdc_plan(&graph, &skip_bypass)?;
    assert_eq!(plan_skip.global_max_latency_samples, 10);

    let keep_bypass = PdcConfig {
        compensate_bypassed: true,
        ..PdcConfig::default()
    };
    let plan_keep = compute_pdc_plan(&graph, &keep_bypass)?;
    assert_eq!(plan_keep.global_max_latency_samples, 1034);
    Ok(())
}

#[test]
fn multiple_sinks_pad_and_deterministic_digest() -> Result<(), PdcError> {
    let mut graph_a = PdcGraph::new();
    graph_a.add_node(PdcNode::new(10, "干声输出", PdcNodeKind::Output, 100))?;
    graph_a.add_node(PdcNode::new(20, "湿声输出", PdcNodeKind::Output, 250))?;
    graph_a.add_node(PdcNode::new(30, "监听输出", PdcNodeKind::Output, 250))?;

    let mut graph_b = PdcGraph::new();
    graph_b.add_node(PdcNode::new(30, "监听输出", PdcNodeKind::Output, 250))?;
    graph_b.add_node(PdcNode::new(10, "干声输出", PdcNodeKind::Output, 100))?;
    graph_b.add_node(PdcNode::new(20, "湿声输出", PdcNodeKind::Output, 250))?;

    let plan_a = compute_pdc_plan(&graph_a, &PdcConfig::default())?;
    let plan_b = compute_pdc_plan(&graph_b, &PdcConfig::default())?;

    assert_eq!(plan_a.digest_fnv1a64, plan_b.digest_fnv1a64);
    assert_eq!(plan_a.digest_hex, plan_b.digest_hex);
    assert_eq!(plan_a.critical_path, vec![20]);
    assert_eq!(
        plan_a
            .node_allocations
            .get(&10)
            .map(|n| n.output_alignment_pad_samples),
        Some(150)
    );
    assert_eq!(
        plan_a
            .node_allocations
            .get(&20)
            .map(|n| n.output_alignment_pad_samples),
        Some(0)
    );

    let mut tampered = plan_a.clone();
    tampered.global_max_latency_samples += 1;
    assert!(!verify_plan_digest(&tampered));
    Ok(())
}

#[test]
fn cycle_and_validation_errors_are_chinese() {
    let mut cycle_graph = PdcGraph::new();
    let _ = cycle_graph.add_node(PdcNode::new(1, "甲", PdcNodeKind::Bus, 16));
    let _ = cycle_graph.add_node(PdcNode::new(2, "乙", PdcNodeKind::Bus, 16));
    let _ = cycle_graph.add_edge(PdcEdge::new(1, 1, 2, PdcEdgeKind::Send, 0));
    let _ = cycle_graph.add_edge(PdcEdge::new(2, 2, 1, PdcEdgeKind::Send, 0));

    let err = compute_pdc_plan(&cycle_graph, &PdcConfig::default());
    assert_eq!(
        err,
        Err(PdcError::CycleDetected {
            involved_nodes: vec![1, 2],
        })
    );
    if let Err(error) = err {
        assert!(error.to_string().contains("环路"));
    }

    let empty_err = compute_pdc_plan(&PdcGraph::new(), &PdcConfig::default());
    assert_eq!(empty_err, Err(PdcError::EmptyGraph));
    if let Err(error) = empty_err {
        assert!(error.to_string().contains("为空"));
    }

    let bad_sr = PdcConfig {
        sample_rate_hz: 0,
        ..PdcConfig::default()
    };
    let sr_err = compute_pdc_plan(&cycle_graph, &bad_sr);
    assert_eq!(
        sr_err,
        Err(PdcError::InvalidSampleRate { sample_rate_hz: 0 })
    );
    if let Err(error) = sr_err {
        assert!(error.to_string().contains("采样率"));
    }

    let mut g = PdcGraph::new();
    assert_eq!(
        g.add_node(PdcNode::new(1, "   ", PdcNodeKind::Track, 0)),
        Err(PdcError::EmptyNodeName { node_id: 1 })
    );
    assert_eq!(
        g.add_node(PdcNode::new(1, "音轨甲", PdcNodeKind::Track, 0)),
        Ok(())
    );
    assert_eq!(
        g.add_node(PdcNode::new(1, "重复音轨", PdcNodeKind::Track, 0)),
        Err(PdcError::DuplicateNodeId { node_id: 1 })
    );
    assert_eq!(
        g.add_edge(PdcEdge::new(9, 1, 1, PdcEdgeKind::MainAudio, 0)),
        Err(PdcError::SelfLoop {
            edge_id: 9,
            node_id: 1,
        })
    );
    assert_eq!(
        g.add_edge(PdcEdge::new(9, 1, 99, PdcEdgeKind::MainAudio, 0)),
        Err(PdcError::MissingEndpoint {
            edge_id: 9,
            endpoint_id: 99,
            role: "目标",
        })
    );
}

#[test]
fn overflow_limit_and_inactive_edge() -> Result<(), PdcError> {
    let mut overflow_graph = PdcGraph::new();
    overflow_graph.add_node(PdcNode::new(1, "源", PdcNodeKind::Source, u64::MAX))?;
    overflow_graph.add_node(PdcNode::new(2, "宿", PdcNodeKind::Output, 1))?;
    overflow_graph.add_edge(PdcEdge::new(1, 1, 2, PdcEdgeKind::MainAudio, 0))?;
    let overflow_cfg = PdcConfig {
        max_latency_samples: u64::MAX,
        ..PdcConfig::default()
    };
    let overflow_err = compute_pdc_plan(&overflow_graph, &overflow_cfg);
    assert_eq!(
        overflow_err,
        Err(PdcError::LatencyOverflow {
            context: "节点输出延迟",
            node_id: 2,
        })
    );

    let mut limit_graph = PdcGraph::new();
    limit_graph.add_node(PdcNode::new(1, "超限插件", PdcNodeKind::Plugin, 200))?;
    let tight_cfg = PdcConfig {
        max_latency_samples: 100,
        ..PdcConfig::default()
    };
    let limit_err = compute_pdc_plan(&limit_graph, &tight_cfg);
    assert_eq!(
        limit_err,
        Err(PdcError::MaxLatencyExceeded {
            node_id: 1,
            latency_samples: 200,
            max_latency_samples: 100,
        })
    );

    let mut inactive_graph = PdcGraph::new();
    inactive_graph.add_node(PdcNode::new(1, "甲", PdcNodeKind::Track, 10))?;
    inactive_graph.add_node(PdcNode::new(2, "乙", PdcNodeKind::Track, 20))?;
    inactive_graph.add_edge(PdcEdge::new(1, 1, 2, PdcEdgeKind::Send, 0).with_active(true))?;
    inactive_graph.add_edge(PdcEdge::new(2, 2, 1, PdcEdgeKind::Send, 0).with_active(false))?;
    let plan = compute_pdc_plan(&inactive_graph, &PdcConfig::default())?;
    assert_eq!(plan.global_max_latency_samples, 30);
    assert_eq!(plan.edge_compensations.len(), 1);
    assert!((samples_to_ms(480, 48_000) - 10.0).abs() < 1e-9);
    assert_eq!(samples_to_ms(480, 0), 0.0);
    Ok(())
}
