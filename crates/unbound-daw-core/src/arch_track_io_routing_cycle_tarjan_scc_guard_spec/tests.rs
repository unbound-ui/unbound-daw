use super::*;

fn make_node(raw: u64, name: &str, kind: TrackNodeKind) -> TrackNode {
    match TrackNode::new(TrackNodeId::new(raw), name, kind) {
        Ok(node) => node,
        Err(err) => {
            assert!(false, "创建测试轨道失败：{}", err);
            TrackNode {
                id: TrackNodeId::new(raw),
                name: name.to_string(),
                kind,
                bypassed: false,
                muted: false,
                latency_samples: 0,
                priority: 100,
            }
        }
    }
}

fn edge(raw: u64, from: u64, to: u64, kind: RouteKind) -> RouteEdge {
    RouteEdge::new(
        RouteEdgeId::new(raw),
        TrackNodeId::new(from),
        TrackNodeId::new(to),
        kind,
    )
}

#[test]
fn test_config_and_input_validation_zh() {
    let mut bad = TarjanGuardConfig::default();
    bad.max_nodes = 0;
    let err = match TrackRoutingGuard::new(bad) {
        Ok(_) => return assert!(false, "零节点上限应当返回错误"),
        Err(e) => e,
    };
    assert!(err.to_string().contains("节点容量上限"));

    let mut bad_fb = TarjanGuardConfig::default();
    bad_fb.feedback_policy = FeedbackPolicy::AllowExplicitDelayedFeedback;
    bad_fb.min_feedback_delay_samples = 0;
    let err_fb = match bad_fb.validate() {
        Ok(()) => return assert!(false, "零延迟反馈配置应当被拒绝"),
        Err(e) => e,
    };
    assert!(err_fb.to_string().contains("最低延迟采样数"));

    let err_name = match TrackNode::new(TrackNodeId::new(1), "   ", TrackNodeKind::Audio) {
        Ok(_) => return assert!(false, "空白轨道名应当被拒绝"),
        Err(e) => e,
    };
    assert!(err_name.to_string().contains("不能为空"));

    let err_gain = match edge(1, 1, 2, RouteKind::MainOutput).with_gain_db(f64::NAN) {
        Ok(_) => return assert!(false, "NaN 增益应当被拒绝"),
        Err(e) => e,
    };
    assert!(err_gain.to_string().contains("无效"));
}

#[test]
fn test_acyclic_diamond_dag_and_topological_order() {
    let mut guard = match TrackRoutingGuard::new(TarjanGuardConfig::default()) {
        Ok(g) => g,
        Err(err) => return assert!(false, "初始化失败：{}", err),
    };
    for (id, name, kind) in [
        (1, "人声", TrackNodeKind::Audio),
        (2, "混响总线", TrackNodeKind::AuxBus),
        (3, "延迟总线", TrackNodeKind::AuxBus),
        (4, "主输出", TrackNodeKind::Master),
    ] {
        assert!(guard.add_node(make_node(id, name, kind)).is_ok());
    }
    assert!(
        guard
            .try_add_edge(edge(10, 1, 2, RouteKind::SendPostFader))
            .is_ok()
    );
    assert!(
        guard
            .try_add_edge(edge(11, 1, 3, RouteKind::SendPreFader))
            .is_ok()
    );
    assert!(
        guard
            .try_add_edge(edge(12, 2, 4, RouteKind::MainOutput))
            .is_ok()
    );
    assert!(
        guard
            .try_add_edge(edge(13, 3, 4, RouteKind::MainOutput))
            .is_ok()
    );

    let scc = guard.analyze_scc(false);
    assert!(!scc.has_cycles);
    assert_eq!(scc.components.len(), 4);
    assert_eq!(scc.max_topological_depth, 2);

    let order = match guard.topological_process_order() {
        Ok(o) => o,
        Err(err) => return assert!(false, "无环图应生成拓扑序：{}", err),
    };
    assert_eq!(order.len(), 4);
    assert_eq!(order.first().copied(), Some(TrackNodeId::new(1)));
    assert_eq!(order.last().copied(), Some(TrackNodeId::new(4)));

    let audit = guard.audit_invariants();
    assert!(audit.is_clean_dag);
    assert_eq!(audit.cyclic_scc_count, 0);
    assert_eq!(audit.self_loop_count, 0);
    assert!(audit.render_summary_zh().contains("健康（无环有向图）"));
}

#[test]
fn test_self_loop_and_feedback_policies() {
    let mut strict = match TrackRoutingGuard::new(TarjanGuardConfig::default()) {
        Ok(g) => g,
        Err(err) => return assert!(false, "初始化失败：{}", err),
    };
    assert!(
        strict
            .add_node(make_node(1, "吉他", TrackNodeKind::Audio))
            .is_ok()
    );
    let res = strict.try_add_edge(edge(1, 1, 1, RouteKind::SendPostFader));
    assert!(matches!(res, Err(RoutingGuardError::SelfLoopForbidden(_))));
    assert_eq!(strict.edge_count(), 0);

    let mut delayed_cfg = TarjanGuardConfig::default();
    delayed_cfg.feedback_policy = FeedbackPolicy::AllowExplicitDelayedFeedback;
    delayed_cfg.min_feedback_delay_samples = 128;
    let mut delayed = match TrackRoutingGuard::new(delayed_cfg) {
        Ok(g) => g,
        Err(err) => return assert!(false, "初始化失败：{}", err),
    };
    assert!(
        delayed
            .add_node(make_node(1, "磁带延迟", TrackNodeKind::AuxBus))
            .is_ok()
    );
    let short_fb = edge(1, 1, 1, RouteKind::SendPostFader)
        .with_explicit_feedback(true)
        .with_delay_samples(32);
    assert!(matches!(
        delayed.try_add_edge(short_fb),
        Err(RoutingGuardError::InvalidFeedbackDelay { .. })
    ));

    let ok_fb = edge(2, 1, 1, RouteKind::SendPostFader)
        .with_explicit_feedback(true)
        .with_delay_samples(256);
    assert_eq!(
        delayed.try_add_edge(ok_fb),
        Ok(GuardDecision::AllowedWithFeedbackWarning)
    );
    let scc = delayed.analyze_scc(false);
    assert!(scc.has_cycles);
    assert_eq!(
        scc.cyclic_components[0].classification,
        CycleClassification::FeedbackBridge
    );
}

#[test]
fn test_transactional_cycle_rejection_leaves_graph_clean() {
    let mut guard = match TrackRoutingGuard::new(TarjanGuardConfig::default()) {
        Ok(g) => g,
        Err(err) => return assert!(false, "初始化失败：{}", err),
    };
    for id in 1..=3 {
        assert!(
            guard
                .add_node(make_node(id, "总线", TrackNodeKind::AuxBus))
                .is_ok()
        );
    }
    assert!(
        guard
            .try_add_edge(edge(1, 1, 2, RouteKind::MainOutput))
            .is_ok()
    );
    assert!(
        guard
            .try_add_edge(edge(2, 2, 3, RouteKind::MainOutput))
            .is_ok()
    );
    let fp_before = guard.compute_topology_fingerprint();

    let err = match guard.try_add_edge(edge(3, 3, 1, RouteKind::SendPostFader)) {
        Ok(_) => return assert!(false, "闭合三元环应当被拒绝"),
        Err(e) => e,
    };
    assert!(matches!(
        err,
        RoutingGuardError::CycleDetected {
            component_size: 3,
            ..
        }
    ));
    assert!(err.to_string().contains("强连通环路"));
    assert_eq!(guard.edge_count(), 2);
    assert_eq!(guard.compute_topology_fingerprint(), fp_before);
}

#[test]
fn test_figure_eight_scc_and_auto_break_recovery() {
    let mut cfg = TarjanGuardConfig::default();
    cfg.break_strategy = BreakEdgeStrategy::SidechainBeforeAudio;
    let mut guard = match TrackRoutingGuard::new(cfg) {
        Ok(g) => g,
        Err(err) => return assert!(false, "初始化失败：{}", err),
    };
    for id in 1..=3 {
        assert!(
            guard
                .add_node(make_node(id, "轨", TrackNodeKind::AuxBus))
                .is_ok()
        );
    }
    assert!(
        guard
            .force_add_edge_for_audit(edge(1, 1, 2, RouteKind::MainOutput))
            .is_ok()
    );
    assert!(
        guard
            .force_add_edge_for_audit(edge(2, 2, 1, RouteKind::SidechainKey))
            .is_ok()
    );
    assert!(
        guard
            .force_add_edge_for_audit(edge(3, 2, 3, RouteKind::MainOutput))
            .is_ok()
    );
    assert!(
        guard
            .force_add_edge_for_audit(edge(4, 3, 2, RouteKind::MonitorCue))
            .is_ok()
    );

    let scc = guard.analyze_scc(false);
    assert!(scc.has_cycles);
    assert_eq!(scc.cyclic_components.len(), 1);
    assert_eq!(scc.cyclic_components[0].nodes.len(), 3);
    assert_eq!(
        scc.cyclic_components[0].classification,
        CycleClassification::MultiNodeStronglyConnectedCluster
    );

    let plans = guard.plan_cycle_breaks();
    assert_eq!(plans.len(), 1);
    assert!(plans[0].edges_to_disable.contains(&RouteEdgeId::new(2)));
    assert!(plans[0].edges_to_disable.contains(&RouteEdgeId::new(4)));

    let report = guard.apply_auto_break_cycles();
    assert_eq!(report.remaining_cycle_count, 0);
    assert_eq!(report.disabled_edge_ids.len(), 2);
    assert!(report.summary_zh.contains("恢复无环状态"));
    assert!(guard.audit_invariants().is_clean_dag);
}

#[test]
fn test_batch_preflight_does_not_mutate_live_graph() {
    let mut guard = match TrackRoutingGuard::new(TarjanGuardConfig::default()) {
        Ok(g) => g,
        Err(err) => return assert!(false, "初始化失败：{}", err),
    };
    for id in 1..=3 {
        assert!(
            guard
                .add_node(make_node(id, "音轨", TrackNodeKind::Audio))
                .is_ok()
        );
    }
    assert!(
        guard
            .try_add_edge(edge(1, 1, 2, RouteKind::MainOutput))
            .is_ok()
    );
    let fp_before = guard.compute_topology_fingerprint();

    let candidates = vec![
        edge(2, 2, 3, RouteKind::MainOutput),
        edge(3, 3, 1, RouteKind::SendPreFader),
        edge(4, 2, 2, RouteKind::SidechainKey),
    ];
    let report = guard.preflight_batch(&candidates);
    assert_eq!(report.allowed_count, 1);
    assert_eq!(report.rejected_count, 2);
    assert_eq!(report.outcomes[0].decision, GuardDecision::Allowed);
    assert_eq!(
        report.outcomes[1].decision,
        GuardDecision::RejectedCycleDetected
    );
    assert_eq!(report.outcomes[2].decision, GuardDecision::RejectedSelfLoop);
    assert_eq!(guard.edge_count(), 1);
    assert_eq!(guard.compute_topology_fingerprint(), fp_before);
}

#[test]
fn test_remove_node_cascades_and_disabled_edge_toggle() {
    let mut guard = match TrackRoutingGuard::new(TarjanGuardConfig::default()) {
        Ok(g) => g,
        Err(err) => return assert!(false, "初始化失败：{}", err),
    };
    for id in 1..=3 {
        assert!(
            guard
                .add_node(make_node(id, "轨道", TrackNodeKind::Audio))
                .is_ok()
        );
    }
    assert!(
        guard
            .try_add_edge(edge(10, 1, 2, RouteKind::MainOutput))
            .is_ok()
    );
    assert!(
        guard
            .try_add_edge(edge(11, 2, 3, RouteKind::MainOutput))
            .is_ok()
    );
    assert!(guard.set_edge_enabled(RouteEdgeId::new(11), false).is_ok());
    assert_eq!(guard.audit_invariants().enabled_edge_count, 1);

    let removed = match guard.remove_node(TrackNodeId::new(2)) {
        Ok(r) => r,
        Err(err) => return assert!(false, "删除节点失败：{}", err),
    };
    assert_eq!(removed.len(), 2);
    assert_eq!(guard.node_count(), 2);
    assert_eq!(guard.edge_count(), 0);
    assert_eq!(guard.audit_invariants().orphan_node_ids.len(), 2);
}

#[test]
fn test_deep_chain_iterative_tarjan_no_stack_overflow() {
    let mut guard = match TrackRoutingGuard::new(TarjanGuardConfig::default()) {
        Ok(g) => g,
        Err(err) => return assert!(false, "初始化失败：{}", err),
    };
    let n = 1500u64;
    for id in 1..=n {
        assert!(
            guard
                .add_node(make_node(id, "链节点", TrackNodeKind::Audio))
                .is_ok()
        );
    }
    for id in 1..n {
        assert!(
            guard
                .try_add_edge(edge(id, id, id + 1, RouteKind::MainOutput))
                .is_ok()
        );
    }
    let scc = guard.analyze_scc(false);
    assert!(!scc.has_cycles);
    assert_eq!(scc.components.len(), n as usize);
    assert_eq!(scc.max_topological_depth, (n - 1) as usize);
}
