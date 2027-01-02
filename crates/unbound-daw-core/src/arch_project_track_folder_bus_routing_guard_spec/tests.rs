use super::{
    ChannelLayout, FolderBusRoutingGuard, NodeId, RouteKind, RoutingGuardError, RoutingGuardPolicy,
    RoutingMutationOp, TrackNode, TrackNodeKind, UnregisterFolderMode,
};

fn build_standard_studio_guard() -> FolderBusRoutingGuard {
    let mut guard = match FolderBusRoutingGuard::new(RoutingGuardPolicy::strict_studio()) {
        Ok(g) => g,
        Err(_) => std::process::abort(),
    };
    let nodes = [
        TrackNode::new(NodeId(1), "主输出", TrackNodeKind::MasterBus).with_latency_samples(64),
        TrackNode::new(NodeId(2), "控制室监听", TrackNodeKind::MonitorControlBus),
        TrackNode::new(NodeId(10), "鼓组文件夹总线", TrackNodeKind::FolderBusTrack)
            .with_latency_samples(128),
        TrackNode::new(NodeId(11), "底鼓", TrackNodeKind::AudioTrack)
            .with_parent(NodeId(10))
            .with_latency_samples(32),
        TrackNode::new(NodeId(12), "军鼓", TrackNodeKind::AudioTrack)
            .with_parent(NodeId(10))
            .with_latency_samples(48),
        TrackNode::new(NodeId(20), "贝斯轨", TrackNodeKind::InstrumentTrack)
            .with_latency_samples(96),
        TrackNode::new(NodeId(30), "板式混响", TrackNodeKind::AuxFxBus).with_latency_samples(256),
        TrackNode::new(NodeId(40), "乐器编组", TrackNodeKind::GroupBus).with_latency_samples(64),
    ];
    for node in nodes {
        assert!(guard.register_node(node).is_ok());
    }
    assert!(
        guard
            .add_route(NodeId(10), NodeId(1), RouteKind::MainOutput, 0.0, true)
            .is_ok()
    );
    assert!(
        guard
            .add_route(NodeId(20), NodeId(40), RouteKind::MainOutput, 0.0, true)
            .is_ok()
    );
    assert!(
        guard
            .add_route(NodeId(40), NodeId(1), RouteKind::MainOutput, 0.0, true)
            .is_ok()
    );
    assert!(
        guard
            .add_route(NodeId(30), NodeId(1), RouteKind::MainOutput, -6.0, true)
            .is_ok()
    );
    assert!(
        guard
            .add_route(NodeId(1), NodeId(2), RouteKind::MainOutput, 0.0, true)
            .is_ok()
    );
    guard
}

#[test]
fn test_implicit_folder_bus_summing_and_topological_schedule() {
    let guard = build_standard_studio_guard();
    let schedule = match guard.topological_process_order() {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };

    let pos = |id: NodeId| -> usize {
        match schedule.ordered_nodes.iter().position(|n| *n == id) {
            Some(idx) => idx,
            None => usize::MAX,
        }
    };

    assert!(pos(NodeId(11)) < pos(NodeId(10)));
    assert!(pos(NodeId(12)) < pos(NodeId(10)));
    assert!(pos(NodeId(10)) < pos(NodeId(1)));
    assert!(pos(NodeId(20)) < pos(NodeId(40)));
    assert!(pos(NodeId(40)) < pos(NodeId(1)));
    assert!(pos(NodeId(1)) < pos(NodeId(2)));

    assert_eq!(schedule.node_pdc_totals.get(&NodeId(10)), Some(&176));
    assert_eq!(schedule.node_pdc_totals.get(&NodeId(30)), Some(&256));
    assert_eq!(schedule.node_pdc_totals.get(&NodeId(1)), Some(&320));
    assert_eq!(schedule.max_pdc_samples, 320);

    let report = guard.validate_full_graph();
    assert!(report.valid);
    assert_eq!(report.implicit_folder_sum_count, 2);
    assert!(report.orphaned_audio_sources.is_empty());
    assert_ne!(report.checksum_fnv1a64, 0);
}

#[test]
fn test_reject_folder_bus_feedback_to_descendant_via_sidechain_and_send() {
    let mut guard = build_standard_studio_guard();

    let err_sc = guard.add_route(NodeId(10), NodeId(11), RouteKind::SidechainKey, 0.0, true);
    match err_sc {
        Err(RoutingGuardError::RoutingCycleDetected {
            involves_implicit_folder_sum,
            cycle_path,
            ..
        }) => {
            assert!(involves_implicit_folder_sum);
            assert!(cycle_path.contains(&NodeId(10)));
            assert!(cycle_path.contains(&NodeId(11)));
        }
        other => assert!(false, "意外结果：{:?}", other),
    }

    assert!(
        guard
            .add_route(NodeId(10), NodeId(20), RouteKind::SidechainKey, 0.0, true)
            .is_ok()
    );

    let verdict =
        guard.dry_run_add_route(NodeId(40), NodeId(11), RouteKind::SidechainKey, 0.0, true);
    assert!(!verdict.allowed);
    assert!(verdict.involves_implicit_folder_sum);
    assert!(verdict.message_zh.contains("反馈环路"));
    assert!(verdict.cycle_path.len() >= 5);
}

#[test]
fn test_reparent_into_folder_bus_blocks_implicit_cycle_and_folder_cycle() {
    let mut guard = build_standard_studio_guard();

    assert!(
        guard
            .add_route(NodeId(10), NodeId(30), RouteKind::PostFaderSend, -4.0, true)
            .is_ok()
    );
    assert!(guard.remove_route(super::RouteId(4)).is_ok());

    let reparent_err = guard.reparent_node(NodeId(30), Some(NodeId(10)));
    match reparent_err {
        Err(RoutingGuardError::ReparentCreatesRoutingCycle {
            node,
            new_parent,
            cycle_path,
        }) => {
            assert_eq!(node, NodeId(30));
            assert_eq!(new_parent, NodeId(10));
            assert!(cycle_path.contains(&NodeId(10)));
            assert!(cycle_path.contains(&NodeId(30)));
        }
        other => assert!(false, "意外结果：{:?}", other),
    }

    let sub_folder =
        TrackNode::new(NodeId(15), "子文件夹", TrackNodeKind::FolderTrack).with_parent(NodeId(10));
    assert!(guard.register_node(sub_folder).is_ok());

    let folder_cycle = guard.reparent_node(NodeId(10), Some(NodeId(15)));
    assert!(matches!(
        folder_cycle,
        Err(RoutingGuardError::FolderHierarchyCycle { .. })
    ));

    let master_nest = guard.reparent_node(NodeId(1), Some(NodeId(10)));
    assert!(matches!(
        master_nest,
        Err(RoutingGuardError::MasterOrMonitorCannotBeNested { .. })
    ));
}

#[test]
fn test_role_validation_disabled_cycle_guard_and_gain_bounds() {
    let mut guard = build_standard_studio_guard();

    assert!(
        guard
            .register_node(TrackNode::new(
                NodeId(50),
                "总控 VCA",
                TrackNodeKind::VcaControlTrack,
            ))
            .is_ok()
    );
    assert!(
        guard
            .register_node(TrackNode::new(
                NodeId(51),
                "纯折叠文件夹",
                TrackNodeKind::FolderTrack,
            ))
            .is_ok()
    );

    let vca_err = guard.add_route(NodeId(50), NodeId(1), RouteKind::MainOutput, 0.0, true);
    assert!(matches!(
        vca_err,
        Err(RoutingGuardError::InvalidSourceRole { .. })
    ));

    let folder_target_err =
        guard.add_route(NodeId(20), NodeId(51), RouteKind::PostFaderSend, 0.0, true);
    assert!(matches!(
        folder_target_err,
        Err(RoutingGuardError::InvalidTargetRole { .. })
    ));

    let gain_err = guard.add_route(NodeId(12), NodeId(30), RouteKind::PostFaderSend, 48.0, true);
    assert!(matches!(
        gain_err,
        Err(RoutingGuardError::InvalidGainDb { .. })
    ));

    let disabled_cycle =
        guard.add_route(NodeId(10), NodeId(12), RouteKind::SidechainKey, 0.0, false);
    assert!(matches!(
        disabled_cycle,
        Err(RoutingGuardError::RoutingCycleDetected { .. })
    ));
}

#[test]
fn test_strict_live_policy_cross_folder_channel_layout_and_pdc_budget() {
    let mut guard = match FolderBusRoutingGuard::new(RoutingGuardPolicy::live_low_latency()) {
        Ok(g) => g,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };

    assert!(
        guard
            .register_node(
                TrackNode::new(NodeId(1), "主母线", TrackNodeKind::MasterBus)
                    .with_layout(ChannelLayout::Stereo)
            )
            .is_ok()
    );
    assert!(
        guard
            .register_node(
                TrackNode::new(NodeId(2), "文件夹 A", TrackNodeKind::FolderBusTrack)
                    .with_layout(ChannelLayout::Stereo)
                    .with_latency_samples(2_048)
            )
            .is_ok()
    );
    assert!(
        guard
            .register_node(
                TrackNode::new(NodeId(3), "环绕声轨道", TrackNodeKind::AudioTrack)
                    .with_layout(ChannelLayout::Surround51)
                    .with_parent(NodeId(2))
            )
            .is_ok()
    );
    assert!(
        guard
            .register_node(
                TrackNode::new(NodeId(4), "文件夹 B", TrackNodeKind::FolderBusTrack)
                    .with_layout(ChannelLayout::Stereo)
            )
            .is_ok()
    );
    assert!(
        guard
            .register_node(
                TrackNode::new(NodeId(5), "高延迟子轨", TrackNodeKind::AudioTrack)
                    .with_layout(ChannelLayout::Stereo)
                    .with_parent(NodeId(4))
                    .with_latency_samples(3_000)
            )
            .is_ok()
    );

    let layout_err = guard.add_route(NodeId(3), NodeId(1), RouteKind::MainOutput, 0.0, true);
    assert!(matches!(
        layout_err,
        Err(RoutingGuardError::ChannelLayoutMismatch { .. })
    ));

    let cross_folder_err =
        guard.add_route(NodeId(5), NodeId(2), RouteKind::PostFaderSend, -6.0, true);
    assert!(matches!(
        cross_folder_err,
        Err(RoutingGuardError::CrossFolderSendForbidden { .. })
    ));

    let pdc_err = guard.add_route(NodeId(4), NodeId(2), RouteKind::MainOutput, 0.0, true);
    assert!(matches!(
        pdc_err,
        Err(RoutingGuardError::PdcLatencyBudgetExceeded { .. })
    ));
}

#[test]
fn test_atomic_batch_rollback_and_dry_run_plan() {
    let mut guard = build_standard_studio_guard();
    let rev_before = guard.revision();
    let routes_before = guard.routes().len();

    let bad_plan = vec![
        RoutingMutationOp::AddRoute {
            source: NodeId(10),
            target: NodeId(30),
            kind: RouteKind::PostFaderSend,
            gain_db: -6.0,
            enabled: true,
        },
        RoutingMutationOp::AddRoute {
            source: NodeId(30),
            target: NodeId(12),
            kind: RouteKind::SidechainKey,
            gain_db: 0.0,
            enabled: true,
        },
    ];

    let dry = guard.dry_run_batch_plan(&bad_plan);
    assert!(!dry.all_valid);
    assert_eq!(dry.outcomes.len(), 2);
    assert!(dry.outcomes[0].succeeded);
    assert!(!dry.outcomes[1].succeeded);

    let batch_err = guard.apply_batch_atomic(&bad_plan);
    assert!(matches!(
        batch_err,
        Err(RoutingGuardError::BatchOperationFailed { op_index: 1, .. })
    ));
    assert_eq!(guard.revision(), rev_before);
    assert_eq!(guard.routes().len(), routes_before);

    let good_plan = vec![
        RoutingMutationOp::AddRoute {
            source: NodeId(11),
            target: NodeId(30),
            kind: RouteKind::PostFaderSend,
            gain_db: -9.0,
            enabled: true,
        },
        RoutingMutationOp::AddRoute {
            source: NodeId(12),
            target: NodeId(30),
            kind: RouteKind::PreFaderSend,
            gain_db: -3.0,
            enabled: true,
        },
    ];
    let applied = match guard.apply_batch_atomic(&good_plan) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    assert_eq!(applied.applied_count, 2);
    assert_eq!(applied.created_routes.len(), 2);
    assert_eq!(guard.routes().len(), routes_before + 2);
}

#[test]
fn test_unregister_folder_modes_reachability_and_safe_targets() {
    let mut guard = build_standard_studio_guard();

    let reach = match guard.diagnose_node_reachability(NodeId(11), NodeId(2)) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    assert!(reach.reachable);
    assert!(reach.uses_implicit_folder_sum);
    assert_eq!(
        reach.shortest_path,
        vec![NodeId(11), NodeId(10), NodeId(1), NodeId(2)]
    );

    let safe_targets = match guard.suggest_safe_targets(NodeId(10), RouteKind::SidechainKey) {
        Ok(list) => list,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    assert!(!safe_targets.contains(&NodeId(11)));
    assert!(!safe_targets.contains(&NodeId(12)));
    assert!(safe_targets.contains(&NodeId(20)));
    assert!(safe_targets.contains(&NodeId(30)));

    let reject_err = guard.unregister_node(NodeId(10), UnregisterFolderMode::RejectIfHasChildren);
    assert!(matches!(
        reject_err,
        Err(RoutingGuardError::FolderHasChildren { child_count: 2, .. })
    ));

    let promote_report = match guard.unregister_node(
        NodeId(10),
        UnregisterFolderMode::PromoteChildrenToGrandparent,
    ) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    assert_eq!(promote_report.removed_nodes, vec![NodeId(10)]);
    assert_eq!(
        promote_report.promoted_children,
        vec![NodeId(11), NodeId(12)]
    );
    assert!(
        guard
            .get_node(NodeId(11))
            .is_some_and(|n| n.parent_folder.is_none())
    );

    let summary = guard.export_topology_summary();
    assert_eq!(summary.folder_bus_count, 0);
    assert_eq!(summary.total_nodes, 7);
}

#[test]
fn test_sidechain_hop_limit_and_invalid_policy_chinese_messages() {
    let mut policy = RoutingGuardPolicy::strict_studio();
    policy.max_folder_depth = 0;
    let policy_err = FolderBusRoutingGuard::new(policy);
    match policy_err {
        Err(err) => assert!(err.message_zh().contains("最大文件夹嵌套深度")),
        Ok(_) => assert!(false, "应拒绝非法策略"),
    }

    let mut hop_policy = RoutingGuardPolicy::strict_studio();
    hop_policy.max_sidechain_hops = 2;
    let mut guard = match FolderBusRoutingGuard::new(hop_policy) {
        Ok(g) => g,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    for idx in 1..=4 {
        assert!(
            guard
                .register_node(TrackNode::new(
                    NodeId(idx),
                    format!("轨道 {}", idx),
                    TrackNodeKind::AudioTrack,
                ))
                .is_ok()
        );
    }
    assert!(
        guard
            .add_route(NodeId(1), NodeId(2), RouteKind::SidechainKey, 0.0, true)
            .is_ok()
    );
    assert!(
        guard
            .add_route(NodeId(2), NodeId(3), RouteKind::SidechainKey, 0.0, true)
            .is_ok()
    );
    let hop_err = guard.add_route(NodeId(3), NodeId(4), RouteKind::SidechainKey, 0.0, true);
    assert!(matches!(
        hop_err,
        Err(RoutingGuardError::SidechainHopsExceeded { hops: 3, limit: 2 })
    ));
}
