use super::{
    EdgeKind, NodeKind, PdcConfig, PdcEdge, PdcError, PdcGraph, PdcNode, PdcWarningCode, solve_pdc,
};

fn build_diamond_graph() -> PdcGraph {
    let mut graph = PdcGraph::new("主混音菱形拓扑");
    graph.add_node(PdcNode::new(1, "干声源", NodeKind::Source, 16));
    graph.add_node(PdcNode::new(2, "线性相位均衡", NodeKind::InsertChain, 128));
    graph.add_node(PdcNode::new(3, "轻量压缩", NodeKind::InsertChain, 32));
    graph.add_node(PdcNode::new(4, "母带总线", NodeKind::MasterBus, 64));
    graph.add_edge(PdcEdge::new(1, 2, EdgeKind::Audio, 0));
    graph.add_edge(PdcEdge::new(1, 3, EdgeKind::Audio, 0));
    graph.add_edge(PdcEdge::new(2, 4, EdgeKind::Audio, 0));
    graph.add_edge(PdcEdge::new(3, 4, EdgeKind::Audio, 0));
    graph
}

#[test]
fn diamond_convergence_aligns_to_max_latency() -> Result<(), String> {
    let graph = build_diamond_graph();
    let config = PdcConfig::default();
    let report = solve_pdc(&graph, &config).map_err(|err| format!("求解失败：{err}"))?;

    assert_eq!(report.topo_order, vec![1, 2, 3, 4]);
    assert_eq!(report.summary.critical_path_latency_samples, 208);
    assert_eq!(report.summary.total_compensation_samples, 96);
    assert_eq!(report.summary.max_edge_compensation_samples, 96);
    assert!(report.summary.sidechain_balanced);
    assert!(report.summary.bus_balanced);
    assert!(report.is_clean());

    let short_branch = report
        .edge_alignments
        .iter()
        .find(|edge| edge.from == 3 && edge.to == 4)
        .ok_or_else(|| "缺少短支路连线记录".to_string())?;
    assert_eq!(short_branch.arrival_latency_samples, 48);
    assert_eq!(short_branch.compensation_delay_samples, 96);
    assert_eq!(short_branch.aligned_latency_samples, 144);
    assert!(short_branch.balanced);

    let long_branch = report
        .edge_alignments
        .iter()
        .find(|edge| edge.from == 2 && edge.to == 4)
        .ok_or_else(|| "缺少长支路连线记录".to_string())?;
    assert_eq!(long_branch.arrival_latency_samples, 144);
    assert_eq!(long_branch.compensation_delay_samples, 0);
    assert_eq!(long_branch.aligned_latency_samples, 144);
    Ok(())
}

#[test]
fn bypassed_node_contributes_zero_intrinsic_latency() -> Result<(), String> {
    let mut graph = PdcGraph::new("旁通节点拓扑");
    graph.add_node(PdcNode::new(1, "音轨", NodeKind::Source, 10));
    let mut plugin = PdcNode::new(2, "高延迟母带限幅", NodeKind::InsertChain, 512);
    plugin.bypassed = true;
    graph.add_node(plugin);
    graph.add_edge(PdcEdge::new(1, 2, EdgeKind::Audio, 0));

    let report =
        solve_pdc(&graph, &PdcConfig::default()).map_err(|err| format!("求解失败：{err}"))?;
    assert_eq!(report.summary.critical_path_latency_samples, 10);
    let node = report
        .nodes
        .iter()
        .find(|item| item.id == 2)
        .ok_or_else(|| "缺少节点 2 记录".to_string())?;
    assert_eq!(node.intrinsic_latency_samples, 512);
    assert_eq!(node.effective_intrinsic_samples, 0);
    Ok(())
}

#[test]
fn sidechain_and_bus_balance_toggle_reports_imbalance() -> Result<(), String> {
    let mut graph = PdcGraph::new("旁链与总线平衡测试");
    graph.add_node(PdcNode::new(1, "底鼓源", NodeKind::Source, 10));
    graph.add_node(PdcNode::new(2, "主音频链", NodeKind::InsertChain, 120));
    graph.add_node(PdcNode::new(3, "旁链检测", NodeKind::SidechainTap, 20));
    graph.add_node(PdcNode::new(4, "混响发送", NodeKind::SendBus, 40));
    graph.add_node(PdcNode::new(5, "压缩总线", NodeKind::GroupBus, 16));
    graph.add_edge(PdcEdge::new(1, 2, EdgeKind::Audio, 0));
    graph.add_edge(PdcEdge::new(1, 3, EdgeKind::Sidechain, 0));
    graph.add_edge(PdcEdge::new(1, 4, EdgeKind::BusSend, 0));
    graph.add_edge(PdcEdge::new(2, 5, EdgeKind::Audio, 0));
    graph.add_edge(PdcEdge::new(3, 5, EdgeKind::Sidechain, 0));
    graph.add_edge(PdcEdge::new(4, 5, EdgeKind::BusSend, 0));

    let balanced_report =
        solve_pdc(&graph, &PdcConfig::default()).map_err(|err| format!("求解失败：{err}"))?;
    assert!(balanced_report.summary.sidechain_balanced);
    assert!(balanced_report.summary.bus_balanced);
    assert_eq!(balanced_report.summary.total_compensation_samples, 180);

    let unbalanced_config = PdcConfig {
        balance_sidechains: false,
        balance_buses: false,
        ..PdcConfig::default()
    };
    let unbalanced_report =
        solve_pdc(&graph, &unbalanced_config).map_err(|err| format!("求解失败：{err}"))?;
    assert!(!unbalanced_report.summary.sidechain_balanced);
    assert!(!unbalanced_report.summary.bus_balanced);
    assert!(
        unbalanced_report
            .warnings
            .iter()
            .any(|warning| warning.code == PdcWarningCode::SidechainImbalance)
    );
    assert!(
        unbalanced_report
            .warnings
            .iter()
            .any(|warning| warning.code == PdcWarningCode::BusImbalance)
    );
    Ok(())
}

#[test]
fn cycle_detection_returns_chinese_error() {
    let mut graph = PdcGraph::new("环路测试图");
    graph.add_node(PdcNode::new(1, "编组A", NodeKind::GroupBus, 16));
    graph.add_node(PdcNode::new(2, "编组B", NodeKind::GroupBus, 32));
    graph.add_edge(PdcEdge::new(1, 2, EdgeKind::BusSend, 0));
    graph.add_edge(PdcEdge::new(2, 1, EdgeKind::BusSend, 0));

    let result = solve_pdc(&graph, &PdcConfig::default());
    assert_eq!(result, Err(PdcError::CycleDetected { nodes: vec![1, 2] }));
    if let Err(err) = result {
        assert!(err.to_string().contains("环路"));
    }
}

#[test]
fn budget_and_live_safe_warnings_are_deterministic() -> Result<(), String> {
    let mut graph = PdcGraph::new("超预算测试图");
    graph.add_node(PdcNode::new(1, "母带链", NodeKind::MasterBus, 1_200));
    let config = PdcConfig {
        sample_rate_hz: 48_000,
        max_latency_budget_samples: 1_000,
        warn_budget_ratio_permille: 800,
        balance_sidechains: true,
        balance_buses: true,
    };

    let report_a = solve_pdc(&graph, &config).map_err(|err| format!("求解失败：{err}"))?;
    let report_b = solve_pdc(&graph, &config).map_err(|err| format!("求解失败：{err}"))?;
    assert_eq!(report_a, report_b);
    assert_eq!(report_a.format_text_report(), report_b.format_text_report());
    assert!(report_a.summary.over_budget);
    assert!(
        report_a
            .warnings
            .iter()
            .any(|warning| warning.code == PdcWarningCode::OverBudget)
    );
    assert!(
        report_a
            .warnings
            .iter()
            .any(|warning| warning.code == PdcWarningCode::LiveSafeExceeded)
    );
    Ok(())
}

#[test]
fn invalid_config_and_graph_errors_use_chinese() {
    let graph = build_diamond_graph();
    let bad_sr = PdcConfig {
        sample_rate_hz: 0,
        ..PdcConfig::default()
    };
    assert_eq!(
        solve_pdc(&graph, &bad_sr),
        Err(PdcError::InvalidSampleRate(0))
    );

    let mut self_loop = PdcGraph::new("自环测试");
    self_loop.add_node(PdcNode::new(7, "反馈节点", NodeKind::SendBus, 8));
    self_loop.add_edge(PdcEdge::new(7, 7, EdgeKind::BusSend, 0));
    let err = solve_pdc(&self_loop, &PdcConfig::default());
    assert_eq!(err, Err(PdcError::SelfLoop(7)));
    if let Err(detail) = err {
        assert!(detail.to_string().contains("自环"));
    }

    let mut dup_node = PdcGraph::new("重复节点测试");
    dup_node.add_node(PdcNode::new(3, "甲", NodeKind::Source, 0));
    dup_node.add_node(PdcNode::new(3, "乙", NodeKind::Source, 0));
    assert_eq!(
        solve_pdc(&dup_node, &PdcConfig::default()),
        Err(PdcError::DuplicateNodeId(3))
    );
}
