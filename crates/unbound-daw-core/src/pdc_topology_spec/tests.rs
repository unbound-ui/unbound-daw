use super::{
    NodeId, NodeKind, PdcConfig, PdcEdge, PdcError, PdcNode, PdcTopologyGraph, PdcWarningKind,
    TapPoint,
};

fn build_parallel_send_graph() -> Result<PdcTopologyGraph, PdcError> {
    let mut graph = PdcTopologyGraph::new(PdcConfig {
        sample_rate_hz: 48_000,
        max_lookahead_buffer_samples: 4_096,
        reject_master_outgoing: true,
    })?;

    graph.add_node(PdcNode::new(
        NodeId::new(1),
        "人声主轨",
        NodeKind::Track,
        64,
    ))?;
    graph.add_node(PdcNode::new(
        NodeId::new(2),
        "混响辅助",
        NodeKind::AuxSend,
        256,
    ))?;
    graph.add_node(PdcNode::new(NodeId::new(3), "贝斯轨", NodeKind::Track, 128))?;
    graph.add_node(PdcNode::new(
        NodeId::new(4),
        "人声编组",
        NodeKind::SubBus,
        32,
    ))?;
    graph.add_node(PdcNode::new(
        NodeId::new(5),
        "母带主总线",
        NodeKind::Master,
        16,
    ))?;

    graph.add_edge(PdcEdge::new(
        NodeId::new(1),
        NodeId::new(2),
        TapPoint::PostFader,
        true,
    ))?;
    graph.add_edge(PdcEdge::new(
        NodeId::new(1),
        NodeId::new(4),
        TapPoint::PostInsert,
        false,
    ))?;
    graph.add_edge(PdcEdge::new(
        NodeId::new(2),
        NodeId::new(4),
        TapPoint::PostFader,
        false,
    ))?;
    graph.add_edge(PdcEdge::new(
        NodeId::new(4),
        NodeId::new(5),
        TapPoint::PostFader,
        false,
    ))?;
    graph.add_edge(PdcEdge::new(
        NodeId::new(3),
        NodeId::new(5),
        TapPoint::PostFader,
        false,
    ))?;

    Ok(graph)
}

#[test]
fn dag_topological_order_and_parallel_zero_alignment() -> Result<(), PdcError> {
    let graph = build_parallel_send_graph()?;
    let plan = graph.plan()?;

    assert!(plan.zero_aligned);
    assert!(!plan.has_buffer_overflow());
    assert_eq!(
        plan.topological_order,
        vec![
            NodeId::new(1),
            NodeId::new(3),
            NodeId::new(2),
            NodeId::new(4),
            NodeId::new(5),
        ]
    );

    let vocal_bus = plan.node_plans.get(&NodeId::new(4));
    assert_eq!(
        vocal_bus.map(|item| item.max_upstream_arrival_samples),
        Some(320)
    );
    assert_eq!(vocal_bus.map(|item| item.output_arrival_samples), Some(352));
    assert_eq!(
        vocal_bus.map(|item| item.max_branch_compensation_samples),
        Some(256)
    );

    let master = plan.node_plans.get(&NodeId::new(5));
    assert_eq!(
        master.map(|item| item.max_upstream_arrival_samples),
        Some(352)
    );
    assert_eq!(master.map(|item| item.output_arrival_samples), Some(368));
    assert_eq!(plan.total_graph_latency_samples, 368);
    assert_eq!(plan.max_branch_compensation_samples, 256);

    let direct_vocal_branch = plan
        .branch_alignments
        .iter()
        .find(|item| item.from == NodeId::new(1) && item.to == NodeId::new(4));
    assert_eq!(
        direct_vocal_branch.map(|item| item.delay_compensation_samples),
        Some(256)
    );

    let bass_to_master = plan
        .branch_alignments
        .iter()
        .find(|item| item.from == NodeId::new(3) && item.to == NodeId::new(5));
    assert_eq!(
        bass_to_master.map(|item| item.delay_compensation_samples),
        Some(224)
    );

    Ok(())
}

#[test]
fn rejects_multi_hop_feedback_cycle() -> Result<(), PdcError> {
    let mut graph = PdcTopologyGraph::with_default_config();
    graph.add_node(PdcNode::new(NodeId::new(1), "总线A", NodeKind::SubBus, 32))?;
    graph.add_node(PdcNode::new(NodeId::new(2), "总线B", NodeKind::SubBus, 64))?;
    graph.add_node(PdcNode::new(NodeId::new(3), "总线C", NodeKind::SubBus, 16))?;

    graph.add_edge(PdcEdge::new(
        NodeId::new(1),
        NodeId::new(2),
        TapPoint::PostFader,
        false,
    ))?;
    graph.add_edge(PdcEdge::new(
        NodeId::new(2),
        NodeId::new(3),
        TapPoint::PostFader,
        false,
    ))?;
    graph.add_edge(PdcEdge::new(
        NodeId::new(3),
        NodeId::new(1),
        TapPoint::PostFader,
        false,
    ))?;

    let result = graph.plan();
    match result {
        Err(PdcError::CycleDetected { path, summary }) => {
            assert!(path.len() >= 4);
            assert!(summary.contains("总线A"));
            assert!(summary.contains("总线B"));
            assert!(summary.contains("总线C"));
        }
        other => {
            assert!(false, "预期返回环路错误，实际结果：{other:?}");
        }
    }

    Ok(())
}

#[test]
fn disabled_cycle_edge_allows_planning() -> Result<(), PdcError> {
    let mut graph = PdcTopologyGraph::with_default_config();
    graph.add_node(PdcNode::new(NodeId::new(1), "输入轨", NodeKind::Track, 10))?;
    graph.add_node(PdcNode::new(
        NodeId::new(2),
        "反馈轨",
        NodeKind::AuxSend,
        20,
    ))?;

    graph.add_edge(PdcEdge::new(
        NodeId::new(1),
        NodeId::new(2),
        TapPoint::PostFader,
        true,
    ))?;
    graph.add_edge(PdcEdge::new(
        NodeId::new(2),
        NodeId::new(1),
        TapPoint::PreFader,
        true,
    ))?;
    assert!(graph.set_edge_enabled(
        NodeId::new(2),
        NodeId::new(1),
        TapPoint::PreFader,
        true,
        false,
    ));

    let plan = graph.plan()?;
    assert!(plan.zero_aligned);
    assert_eq!(plan.total_graph_latency_samples, 30);

    Ok(())
}

#[test]
fn warns_on_lookahead_buffer_overflow_and_high_water() -> Result<(), PdcError> {
    let mut graph = PdcTopologyGraph::new(PdcConfig {
        sample_rate_hz: 48_000,
        max_lookahead_buffer_samples: 500,
        reject_master_outgoing: true,
    })?;

    graph.add_node(PdcNode::new(NodeId::new(1), "慢轨", NodeKind::Track, 600))?;
    graph.add_node(PdcNode::new(NodeId::new(2), "快轨", NodeKind::Track, 0))?;
    graph.add_node(PdcNode::new(
        NodeId::new(3),
        "高水位轨",
        NodeKind::Track,
        180,
    ))?;
    graph.add_node(PdcNode::new(NodeId::new(4), "主总线", NodeKind::Master, 20))?;

    graph.add_edge(PdcEdge::new(
        NodeId::new(1),
        NodeId::new(4),
        TapPoint::PostFader,
        false,
    ))?;
    graph.add_edge(PdcEdge::new(
        NodeId::new(2),
        NodeId::new(4),
        TapPoint::PostFader,
        false,
    ))?;
    graph.add_edge(PdcEdge::new(
        NodeId::new(3),
        NodeId::new(4),
        TapPoint::PostFader,
        false,
    ))?;

    let plan = graph.plan()?;
    assert!(plan.has_buffer_overflow());
    assert!(
        plan.warnings
            .iter()
            .any(|item| item.kind == PdcWarningKind::BranchDelayExceedsBuffer)
    );
    assert!(
        plan.warnings
            .iter()
            .any(|item| item.kind == PdcWarningKind::TotalLatencyExceedsBuffer)
    );
    assert!(
        plan.warnings
            .iter()
            .any(|item| item.kind == PdcWarningKind::HighBufferUtilization)
    );
    assert!(plan.summary_zh().contains("已零对齐"));

    Ok(())
}

#[test]
fn deterministic_digest_independent_of_insertion_order() -> Result<(), PdcError> {
    let mut g1 = PdcTopologyGraph::with_default_config();
    g1.add_node(PdcNode::new(NodeId::new(1), "鼓组", NodeKind::Track, 48))?;
    g1.add_node(PdcNode::new(NodeId::new(2), "吉他", NodeKind::Track, 192))?;
    g1.add_node(PdcNode::new(NodeId::new(3), "总线", NodeKind::SubBus, 32))?;
    g1.add_edge(PdcEdge::new(
        NodeId::new(1),
        NodeId::new(3),
        TapPoint::PostFader,
        false,
    ))?;
    g1.add_edge(PdcEdge::new(
        NodeId::new(2),
        NodeId::new(3),
        TapPoint::PostFader,
        false,
    ))?;

    let mut g2 = PdcTopologyGraph::with_default_config();
    g2.add_node(PdcNode::new(NodeId::new(3), "总线", NodeKind::SubBus, 32))?;
    g2.add_node(PdcNode::new(NodeId::new(2), "吉他", NodeKind::Track, 192))?;
    g2.add_node(PdcNode::new(NodeId::new(1), "鼓组", NodeKind::Track, 48))?;
    g2.add_edge(PdcEdge::new(
        NodeId::new(2),
        NodeId::new(3),
        TapPoint::PostFader,
        false,
    ))?;
    g2.add_edge(PdcEdge::new(
        NodeId::new(1),
        NodeId::new(3),
        TapPoint::PostFader,
        false,
    ))?;

    let p1 = g1.plan()?;
    let p2 = g2.plan()?;
    assert_eq!(p1.digest_fnv1a64, p2.digest_fnv1a64);
    assert_eq!(p1.digest_hex, p2.digest_hex);
    assert_eq!(p1.summary_zh(), p2.summary_zh());

    Ok(())
}

#[test]
fn bypass_and_latency_update_recompute_alignment() -> Result<(), PdcError> {
    let mut graph = build_parallel_send_graph()?;
    graph.set_node_bypass(NodeId::new(2), true)?;
    let bypassed_plan = graph.plan()?;
    let direct_vocal = bypassed_plan
        .branch_alignments
        .iter()
        .find(|item| item.from == NodeId::new(1) && item.to == NodeId::new(4));
    assert_eq!(
        direct_vocal.map(|item| item.delay_compensation_samples),
        Some(0)
    );
    assert_eq!(bypassed_plan.total_graph_latency_samples, 144);

    graph.set_node_bypass(NodeId::new(2), false)?;
    graph.set_node_latency(NodeId::new(2), 128)?;
    let updated_plan = graph.plan()?;
    assert_eq!(updated_plan.total_graph_latency_samples, 240);
    assert_ne!(updated_plan.digest_fnv1a64, bypassed_plan.digest_fnv1a64);

    Ok(())
}

#[test]
fn rejects_invalid_config_and_edges() -> Result<(), PdcError> {
    assert_eq!(
        PdcTopologyGraph::new(PdcConfig {
            sample_rate_hz: 1_000,
            max_lookahead_buffer_samples: 1_024,
            reject_master_outgoing: true,
        }),
        Err(PdcError::InvalidSampleRate {
            sample_rate_hz: 1_000
        })
    );
    assert_eq!(
        PdcTopologyGraph::new(PdcConfig {
            sample_rate_hz: 48_000,
            max_lookahead_buffer_samples: 0,
            reject_master_outgoing: true,
        }),
        Err(PdcError::InvalidBufferLimit)
    );

    let mut graph = PdcTopologyGraph::with_default_config();
    assert_eq!(
        graph.add_node(PdcNode::new(NodeId::new(1), "   ", NodeKind::Track, 0)),
        Err(PdcError::EmptyNodeName {
            node: NodeId::new(1)
        })
    );
    graph.add_node(PdcNode::new(NodeId::new(1), "主总线", NodeKind::Master, 0))?;
    graph.add_node(PdcNode::new(NodeId::new(2), "音轨1", NodeKind::Track, 12))?;
    assert_eq!(
        graph.add_edge(PdcEdge::new(
            NodeId::new(1),
            NodeId::new(1),
            TapPoint::PostFader,
            false,
        )),
        Err(PdcError::SelfLoop {
            node: NodeId::new(1)
        })
    );
    assert_eq!(
        graph.add_edge(PdcEdge::new(
            NodeId::new(1),
            NodeId::new(2),
            TapPoint::PostFader,
            false,
        )),
        Err(PdcError::MasterOutgoingForbidden {
            node: NodeId::new(1)
        })
    );

    Ok(())
}
