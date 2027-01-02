use super::{
    AudioEdge, AudioNode, AudioRoutingGraph, EdgeId, FeedbackPolicy, GraphConfig, GraphError,
    NodeId, NodeKind, TieBreakStrategy,
};

fn node(id: u64, kind: NodeKind, priority: u32, latency: u64) -> AudioNode {
    AudioNode {
        id: NodeId(id),
        name: format!("node-{id}"),
        kind,
        priority,
        processing_latency_samples: latency,
        bypassed: false,
    }
}

fn edge(id: u64, from: u64, to: u64, weight: u32, breakable: bool) -> AudioEdge {
    AudioEdge {
        id: EdgeId(id),
        from: NodeId(from),
        to: NodeId(to),
        gain_millidb: 0,
        weight,
        allow_feedback_break: breakable,
        explicit_feedback: false,
        extra_delay_samples: 0,
    }
}

#[test]
fn empty_graph_compiles_cleanly() {
    let graph = AudioRoutingGraph::new(GraphConfig::default()).ok();
    assert!(graph.is_some());
    if let Some(g) = graph {
        assert!(g.is_dag());
        let sched = g.compile_schedule();
        assert!(sched.is_ok());
        if let Ok(s) = sched {
            assert!(s.execution_order.is_empty());
            assert!(s.stages.is_empty());
            assert_eq!(s.total_path_latency_samples, 0);
            assert!(!s.has_cycles_broken);
            assert!(g.verify_schedule(&s).is_ok());
        }
    }
}

#[test]
fn invalid_config_reports_chinese_error() {
    let cfg = GraphConfig {
        sample_rate_hz: 0,
        ..GraphConfig::default()
    };
    let err = AudioRoutingGraph::new(cfg).err();
    assert!(err.is_some());
    if let Some(e) = err {
        let msg = e.to_string();
        assert!(msg.contains("采样率"));
    }

    let cfg2 = GraphConfig {
        block_size_samples: 0,
        ..GraphConfig::default()
    };
    let err2 = AudioRoutingGraph::new(cfg2).err();
    assert!(err2.is_some());
    if let Some(e) = err2 {
        assert!(e.to_string().contains("块大小"));
    }
}

#[test]
fn duplicate_and_missing_validation() {
    let Ok(mut g) = AudioRoutingGraph::new(GraphConfig::default()) else {
        return assert!(false);
    };
    assert!(g.add_node(node(1, NodeKind::Input, 10, 0)).is_ok());
    assert_eq!(
        g.add_node(node(1, NodeKind::Input, 10, 0)),
        Err(GraphError::DuplicateNode(NodeId(1)))
    );
    assert_eq!(
        g.add_edge(edge(10, 1, 2, 1, true)),
        Err(GraphError::MissingNode {
            edge_id: EdgeId(10),
            node_id: NodeId(2),
        })
    );
    assert!(g.add_node(node(2, NodeKind::Output, 10, 0)).is_ok());
    assert!(g.add_edge(edge(10, 1, 2, 1, true)).is_ok());
    assert_eq!(
        g.add_edge(edge(10, 1, 2, 1, true)),
        Err(GraphError::DuplicateEdge(EdgeId(10)))
    );
}

#[test]
fn diamond_dag_computes_parallel_stages_and_pdc() {
    let Ok(mut g) = AudioRoutingGraph::new(GraphConfig::default()) else {
        return assert!(false);
    };
    assert!(g.add_node(node(1, NodeKind::Input, 10, 32)).is_ok());
    assert!(g.add_node(node(2, NodeKind::Effect, 10, 128)).is_ok());
    assert!(g.add_node(node(3, NodeKind::Effect, 10, 20)).is_ok());
    assert!(g.add_node(node(4, NodeKind::Master, 10, 16)).is_ok());

    assert!(g.add_edge(edge(1, 1, 2, 1, true)).is_ok());
    assert!(g.add_edge(edge(2, 1, 3, 1, true)).is_ok());
    assert!(g.add_edge(edge(3, 2, 4, 1, true)).is_ok());
    assert!(g.add_edge(edge(4, 3, 4, 1, true)).is_ok());

    let Ok(s) = g.compile_schedule() else {
        return assert!(false);
    };
    assert!(g.verify_schedule(&s).is_ok());
    assert_eq!(s.stages.len(), 3);
    assert_eq!(s.stages[0].nodes, vec![NodeId(1)]);
    assert_eq!(s.stages[1].nodes, vec![NodeId(2), NodeId(3)]);
    assert_eq!(s.stages[2].nodes, vec![NodeId(4)]);
    assert_eq!(s.branch_pdc_samples.get(&EdgeId(3)).copied(), Some(0));
    assert_eq!(s.branch_pdc_samples.get(&EdgeId(4)).copied(), Some(108));
    assert_eq!(s.total_path_latency_samples, 176);
}

#[test]
fn bypassed_node_zeroes_intrinsic_latency() {
    let Ok(mut g) = AudioRoutingGraph::new(GraphConfig::default()) else {
        return assert!(false);
    };
    let mut fx = node(2, NodeKind::Effect, 5, 512);
    fx.bypassed = true;
    assert!(g.add_node(node(1, NodeKind::Input, 10, 10)).is_ok());
    assert!(g.add_node(fx).is_ok());
    assert!(g.add_node(node(3, NodeKind::Output, 10, 5)).is_ok());
    assert!(g.add_edge(edge(1, 1, 2, 1, true)).is_ok());
    assert!(g.add_edge(edge(2, 2, 3, 1, true)).is_ok());

    let Ok(s) = g.compile_schedule() else {
        return assert!(false);
    };
    assert_eq!(s.total_path_latency_samples, 15);
    assert_eq!(
        s.compensation
            .get(&NodeId(2))
            .map(|c| c.intrinsic_latency_samples),
        Some(0)
    );
}

#[test]
fn tie_break_strategy_respects_priority_or_id() {
    let cfg_prio = GraphConfig {
        tie_break: TieBreakStrategy::ByPriorityDescThenNodeId,
        ..GraphConfig::default()
    };
    let Ok(mut g1) = AudioRoutingGraph::new(cfg_prio) else {
        return assert!(false);
    };
    assert!(g1.add_node(node(1, NodeKind::Track, 10, 0)).is_ok());
    assert!(g1.add_node(node(2, NodeKind::Track, 99, 0)).is_ok());
    assert!(g1.add_node(node(3, NodeKind::Track, 50, 0)).is_ok());
    let Ok(s1) = g1.compile_schedule() else {
        return assert!(false);
    };
    assert_eq!(s1.execution_order, vec![NodeId(2), NodeId(3), NodeId(1)]);

    let cfg_id = GraphConfig {
        tie_break: TieBreakStrategy::ByNodeId,
        ..GraphConfig::default()
    };
    let Ok(mut g2) = AudioRoutingGraph::new(cfg_id) else {
        return assert!(false);
    };
    assert!(g2.add_node(node(3, NodeKind::Track, 50, 0)).is_ok());
    assert!(g2.add_node(node(1, NodeKind::Track, 10, 0)).is_ok());
    assert!(g2.add_node(node(2, NodeKind::Track, 99, 0)).is_ok());
    let Ok(s2) = g2.compile_schedule() else {
        return assert!(false);
    };
    assert_eq!(s2.execution_order, vec![NodeId(1), NodeId(2), NodeId(3)]);
}

#[test]
fn reject_cycle_policy_errors() {
    let cfg = GraphConfig {
        feedback_policy: FeedbackPolicy::RejectCycle,
        ..GraphConfig::default()
    };
    let Ok(mut g) = AudioRoutingGraph::new(cfg) else {
        return assert!(false);
    };
    assert!(g.add_node(node(1, NodeKind::Bus, 1, 0)).is_ok());
    assert!(g.add_node(node(2, NodeKind::Send, 1, 0)).is_ok());
    assert!(g.add_edge(edge(1, 1, 2, 10, true)).is_ok());
    assert!(g.add_edge(edge(2, 2, 1, 5, true)).is_ok());
    assert!(!g.is_dag());
    let err = g.compile_schedule();
    assert!(matches!(err, Err(GraphError::CycleDetected(_))));
    if let Err(e) = err {
        assert!(e.to_string().contains("反馈环路"));
    }
}

#[test]
fn breaks_cycle_on_lowest_weight_edge_with_block_delay() {
    let cfg = GraphConfig {
        block_size_samples: 128,
        feedback_policy: FeedbackPolicy::BreakWithBlockDelay,
        ..GraphConfig::default()
    };
    let Ok(mut g) = AudioRoutingGraph::new(cfg) else {
        return assert!(false);
    };
    assert!(g.add_node(node(1, NodeKind::Bus, 10, 16)).is_ok());
    assert!(g.add_node(node(2, NodeKind::Effect, 10, 16)).is_ok());
    assert!(g.add_node(node(3, NodeKind::Send, 10, 16)).is_ok());
    assert!(g.add_edge(edge(1, 1, 2, 100, true)).is_ok());
    assert!(g.add_edge(edge(2, 2, 3, 50, true)).is_ok());
    assert!(g.add_edge(edge(3, 3, 1, 5, true)).is_ok());

    let Ok(s) = g.compile_schedule() else {
        return assert!(false);
    };
    assert!(s.has_cycles_broken);
    assert_eq!(s.broken_edges.len(), 1);
    assert_eq!(s.broken_edges[0].edge_id, EdgeId(3));
    assert_eq!(s.broken_edges[0].inserted_delay_samples, 128);
    assert_eq!(s.max_feedback_delay_samples, 128);
    assert!(g.verify_schedule(&s).is_ok());
}

#[test]
fn self_loop_policy_and_min_delay_break() {
    let cfg_reject = GraphConfig {
        feedback_policy: FeedbackPolicy::RejectCycle,
        ..GraphConfig::default()
    };
    let Ok(mut g_reject) = AudioRoutingGraph::new(cfg_reject) else {
        return assert!(false);
    };
    assert!(g_reject.add_node(node(1, NodeKind::Effect, 1, 0)).is_ok());
    assert!(g_reject.add_edge(edge(7, 1, 1, 1, true)).is_ok());
    assert_eq!(
        g_reject.compile_schedule(),
        Err(GraphError::SelfLoopNotAllowed(EdgeId(7)))
    );

    let cfg_min = GraphConfig {
        feedback_policy: FeedbackPolicy::BreakWithMinDelay,
        ..GraphConfig::default()
    };
    let Ok(mut g_min) = AudioRoutingGraph::new(cfg_min) else {
        return assert!(false);
    };
    assert!(g_min.add_node(node(1, NodeKind::Effect, 1, 0)).is_ok());
    assert!(g_min.add_edge(edge(7, 1, 1, 1, true)).is_ok());
    let Ok(s) = g_min.compile_schedule() else {
        return assert!(false);
    };
    assert_eq!(s.broken_edges.len(), 1);
    assert_eq!(s.broken_edges[0].inserted_delay_samples, 1);
    assert!(g_min.verify_schedule(&s).is_ok());
}

#[test]
fn non_breakable_cycle_and_explicit_feedback_edge() {
    let Ok(mut g_nb) = AudioRoutingGraph::new(GraphConfig::default()) else {
        return assert!(false);
    };
    assert!(g_nb.add_node(node(1, NodeKind::Bus, 1, 0)).is_ok());
    assert!(g_nb.add_node(node(2, NodeKind::Bus, 1, 0)).is_ok());
    assert!(g_nb.add_edge(edge(1, 1, 2, 1, false)).is_ok());
    assert!(g_nb.add_edge(edge(2, 2, 1, 1, false)).is_ok());
    assert!(matches!(
        g_nb.compile_schedule(),
        Err(GraphError::NoBreakableEdge(_))
    ));

    let Ok(mut g_exp) = AudioRoutingGraph::new(GraphConfig::default()) else {
        return assert!(false);
    };
    assert!(g_exp.add_node(node(1, NodeKind::Bus, 1, 0)).is_ok());
    assert!(g_exp.add_node(node(2, NodeKind::Send, 1, 0)).is_ok());
    assert!(g_exp.add_edge(edge(1, 1, 2, 1, true)).is_ok());
    let mut fb = edge(2, 2, 1, 999, true);
    fb.explicit_feedback = true;
    assert!(g_exp.add_edge(fb).is_ok());
    let Ok(s) = g_exp.compile_schedule() else {
        return assert!(false);
    };
    assert_eq!(s.broken_edges.len(), 1);
    assert_eq!(s.broken_edges[0].edge_id, EdgeId(2));
}

#[test]
fn break_and_latency_limits_enforced() {
    let cfg_brk = GraphConfig {
        max_feedback_breaks: 0,
        ..GraphConfig::default()
    };
    let Ok(mut g1) = AudioRoutingGraph::new(cfg_brk) else {
        return assert!(false);
    };
    assert!(g1.add_node(node(1, NodeKind::Bus, 1, 0)).is_ok());
    assert!(g1.add_node(node(2, NodeKind::Bus, 1, 0)).is_ok());
    assert!(g1.add_edge(edge(1, 1, 2, 1, true)).is_ok());
    assert!(g1.add_edge(edge(2, 2, 1, 1, true)).is_ok());
    assert_eq!(
        g1.compile_schedule(),
        Err(GraphError::FeedbackBreakLimitExceeded { actual: 1, max: 0 })
    );

    let cfg_lat = GraphConfig {
        max_total_latency_samples: 100,
        ..GraphConfig::default()
    };
    let Ok(mut g2) = AudioRoutingGraph::new(cfg_lat) else {
        return assert!(false);
    };
    assert!(g2.add_node(node(1, NodeKind::Input, 1, 60)).is_ok());
    assert!(g2.add_node(node(2, NodeKind::Output, 1, 60)).is_ok());
    assert!(g2.add_edge(edge(1, 1, 2, 1, true)).is_ok());
    assert_eq!(
        g2.compile_schedule(),
        Err(GraphError::LatencyLimitExceeded {
            actual: 120,
            max: 100,
        })
    );
}

#[test]
fn fingerprint_deterministic_and_verify_catches_tampering() {
    let Ok(mut ga) = AudioRoutingGraph::new(GraphConfig::default()) else {
        return assert!(false);
    };
    let Ok(mut gb) = AudioRoutingGraph::new(GraphConfig::default()) else {
        return assert!(false);
    };

    assert!(ga.add_node(node(1, NodeKind::Input, 5, 10)).is_ok());
    assert!(ga.add_node(node(2, NodeKind::Effect, 5, 20)).is_ok());
    assert!(ga.add_node(node(3, NodeKind::Output, 5, 10)).is_ok());
    assert!(ga.add_edge(edge(1, 1, 2, 1, true)).is_ok());
    assert!(ga.add_edge(edge(2, 2, 3, 1, true)).is_ok());

    assert!(gb.add_node(node(3, NodeKind::Output, 5, 10)).is_ok());
    assert!(gb.add_node(node(1, NodeKind::Input, 5, 10)).is_ok());
    assert!(gb.add_node(node(2, NodeKind::Effect, 5, 20)).is_ok());
    assert!(gb.add_edge(edge(2, 2, 3, 1, true)).is_ok());
    assert!(gb.add_edge(edge(1, 1, 2, 1, true)).is_ok());

    let (Ok(sa), Ok(sb)) = (ga.compile_schedule(), gb.compile_schedule()) else {
        return assert!(false);
    };
    assert_eq!(sa.fingerprint, sb.fingerprint);
    assert_eq!(sa.execution_order, sb.execution_order);

    let mut tampered = sa;
    tampered.execution_order.swap(0, 2);
    assert!(matches!(
        ga.verify_schedule(&tampered),
        Err(GraphError::InvalidSchedule(_))
    ));
}

#[test]
fn remove_node_cascades_edges_and_restores_dag() {
    let Ok(mut g) = AudioRoutingGraph::new(GraphConfig::default()) else {
        return assert!(false);
    };
    assert!(g.add_node(node(1, NodeKind::Bus, 1, 0)).is_ok());
    assert!(g.add_node(node(2, NodeKind::Bus, 1, 0)).is_ok());
    assert!(g.add_edge(edge(1, 1, 2, 1, true)).is_ok());
    assert!(g.add_edge(edge(2, 2, 1, 1, true)).is_ok());
    assert!(!g.is_dag());
    assert!(g.remove_node(NodeId(2)));
    assert!(!g.remove_node(NodeId(2)));
    assert_eq!(g.node_count(), 1);
    assert_eq!(g.edge_count(), 0);
    assert!(g.is_dag());
}
