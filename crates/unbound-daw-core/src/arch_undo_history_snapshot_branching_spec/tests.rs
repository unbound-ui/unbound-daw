use super::*;

fn act(
    label: &str,
    domain: OperationDomain,
    target_id: u64,
    before_digest: u64,
    after_digest: u64,
    delta_bytes: u64,
) -> ActionPayload {
    ActionPayload {
        label: label.to_string(),
        domain,
        target_id,
        parameter_id: 1,
        before_digest,
        after_digest,
        delta_bytes,
        coalesce_key: None,
        barrier: true,
    }
}

fn drag_act(
    label: &str,
    domain: OperationDomain,
    target_id: u64,
    before_digest: u64,
    after_digest: u64,
    delta_bytes: u64,
    origin: &str,
) -> ActionPayload {
    ActionPayload {
        label: label.to_string(),
        domain,
        target_id,
        parameter_id: 1,
        before_digest,
        after_digest,
        delta_bytes,
        coalesce_key: Some(CoalesceKey::new(domain, target_id, 1, origin)),
        barrier: false,
    }
}

fn make_tree(config: UndoHistorySpecConfig, root_bytes: u64) -> UndoHistoryTree {
    match UndoHistoryTree::new(config, 0x1000, root_bytes, 1_000) {
        Ok(tree) => tree,
        Err(err) => {
            assert!(false, "初始化测试历史树失败：{}", err);
            loop {}
        }
    }
}

fn append_id(res: Result<CommitOutcome, UndoSpecError>) -> (u64, bool, bool) {
    match res {
        Ok(CommitOutcome::AppendedNode {
            node_id,
            forked_branch,
            checkpoint_created,
        }) => (node_id, forked_branch, checkpoint_created),
        other => {
            assert!(false, "预期追加新节点，实际得到：{:?}", other);
            (0, false, false)
        }
    }
}

#[test]
fn test_presets_and_config_validation_rules() {
    let std_cfg = UndoHistorySpecConfig::standard_studio_preset();
    assert!(std_cfg.validate().is_ok());
    assert!(
        UndoHistorySpecConfig::low_memory_mobile_preset()
            .validate()
            .is_ok()
    );
    assert!(
        UndoHistorySpecConfig::heavy_automation_preset()
            .validate()
            .is_ok()
    );
    assert_eq!(std_cfg.budget.high_water_bytes(), 57_042_534);
    assert_eq!(std_cfg.budget.low_water_bytes(), 43_620_761);

    let mut bad_coalesce = std_cfg.clone();
    bad_coalesce.coalesce.window_ms = 0;
    if let Err(err) = bad_coalesce.validate() {
        assert!(err.to_string().contains("单次间隔上限"));
    } else {
        assert!(false, "零窗口应返回校验错误");
    }

    let mut bad_span = std_cfg.clone();
    bad_span.coalesce.max_span_ms = 100;
    bad_span.coalesce.window_ms = 350;
    assert!(bad_span.validate().is_err());

    let mut bad_water = std_cfg.clone();
    bad_water.budget.low_water_ratio_bps = 9_000;
    bad_water.budget.high_water_ratio_bps = 8_500;
    assert!(bad_water.validate().is_err());

    let mut bad_stride = std_cfg.clone();
    bad_stride.checkpoint.stride_nodes = 0;
    assert!(bad_stride.validate().is_err());

    let mut bad_depth = std_cfg;
    bad_depth.max_transaction_depth = 0;
    assert!(bad_depth.validate().is_err());
}

#[test]
fn test_nonlinear_branching_lca_navigation_and_preferred_child() {
    let mut tree = make_tree(UndoHistorySpecConfig::standard_studio_preset(), 4_096);
    assert!(!tree.is_dirty());
    assert!(!tree.can_undo());
    assert!(!tree.can_redo());

    let (n1, forked1, _) = append_id(tree.record_action(
        act("插入鼓轨片段", OperationDomain::TimelineClip, 1, 1, 2, 512),
        1_100,
    ));
    assert!(!forked1);
    let (n2, forked2, _) = append_id(tree.record_action(
        act("调节混音推子", OperationDomain::MixerFader, 1, 2, 3, 512),
        1_200,
    ));
    assert!(!forked2);
    assert!(tree.is_dirty());
    assert!(tree.can_undo());
    assert_eq!(tree.undo(), Ok(n1));
    assert!(tree.can_redo());

    let (n3, forked3, _) = append_id(tree.record_action(
        act(
            "另起分支挂载压缩器",
            OperationDomain::PluginParameter,
            2,
            2,
            9,
            512,
        ),
        1_300,
    ));
    assert!(forked3);
    assert_eq!(tree.find_lca(n2, n3), Ok(n1));
    assert_eq!(tree.create_branch_label("混音方案A", n2), Ok(()));
    assert_eq!(tree.create_branch_label("混音方案B", n3), Ok(()));
    assert!(tree.create_branch_label("混音方案A", n3).is_err());

    let plan = match tree.switch_branch("混音方案A") {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "切换分支失败：{}", err);
            loop {}
        }
    };
    assert_eq!(plan.from_node, n3);
    assert_eq!(plan.to_node, n2);
    assert_eq!(plan.lca_node, n1);
    assert_eq!(plan.undo_steps, vec![n3]);
    assert_eq!(plan.redo_steps, vec![n2]);
    assert_eq!(plan.total_hops, 2);
    assert_eq!(tree.head_id(), n2);

    assert_eq!(tree.undo(), Ok(n1));
    assert_eq!(tree.redo(None), Ok(n2));
    assert_eq!(tree.undo(), Ok(n1));
    assert_eq!(tree.redo(Some(n3)), Ok(n3));
    assert_eq!(tree.undo(), Ok(n1));
    assert_eq!(tree.redo(None), Ok(n3));
    assert_eq!(tree.delete_branch_label("混音方案B"), Ok(n3));
    assert!(tree.switch_branch("混音方案B").is_err());

    let audit = tree.audit_invariants();
    assert!(audit.valid);
    assert_eq!(audit.branch_point_count, 1);
    assert_eq!(audit.leaf_count, 2);
}

#[test]
fn test_coalesce_window_drag_folding_and_boundary_breaks() {
    let mut cfg = UndoHistorySpecConfig::standard_studio_preset();
    cfg.coalesce.window_ms = 300;
    cfg.coalesce.max_span_ms = 800;
    cfg.coalesce.max_merged_events = 3;
    let mut tree = make_tree(cfg, 4_096);

    let (head_id, _, _) = append_id(tree.record_action(
        drag_act(
            "拖拽推子 0dB->-2dB",
            OperationDomain::MixerFader,
            10,
            100,
            101,
            256,
            "fader",
        ),
        2_000,
    ));
    let second = tree.record_action(
        drag_act(
            "拖拽推子 0dB->-4dB",
            OperationDomain::MixerFader,
            10,
            101,
            102,
            300,
            "fader",
        ),
        2_200,
    );
    assert_eq!(
        second,
        Ok(CommitOutcome::CoalescedIntoHead {
            node_id: head_id,
            merged_count: 2,
            span_ms: 200,
        })
    );
    let third = tree.record_action(
        drag_act(
            "拖拽推子 0dB->-6dB",
            OperationDomain::MixerFader,
            10,
            102,
            103,
            280,
            "fader",
        ),
        2_450,
    );
    assert_eq!(
        third,
        Ok(CommitOutcome::CoalescedIntoHead {
            node_id: head_id,
            merged_count: 3,
            span_ms: 450,
        })
    );

    if let Some(node) = tree.node(head_id) {
        assert_eq!(node.kind, NodeKind::CoalescedAction);
        assert_eq!(node.actions[0].before_digest, 100);
        assert_eq!(node.actions[0].after_digest, 103);
        assert_eq!(node.delta_bytes, 300);
    } else {
        assert!(false, "合并后的头节点应当存在");
    }

    let (next_id, _, _) = append_id(tree.record_action(
        drag_act(
            "超过最大合并次数",
            OperationDomain::MixerFader,
            10,
            103,
            104,
            256,
            "fader",
        ),
        2_550,
    ));
    assert_ne!(next_id, head_id);

    let (after_gap, _, _) = append_id(tree.record_action(
        drag_act(
            "超过时间间隔窗口",
            OperationDomain::MixerFader,
            10,
            104,
            105,
            256,
            "fader",
        ),
        3_100,
    ));
    assert_ne!(after_gap, next_id);

    tree.seal_coalesce_window();
    let (after_seal, _, _) = append_id(tree.record_action(
        drag_act(
            "显式封窗后拖拽",
            OperationDomain::MixerFader,
            10,
            105,
            106,
            256,
            "fader",
        ),
        3_150,
    ));
    assert_ne!(after_seal, after_gap);
}

#[test]
fn test_nested_compound_transactions_commit_abort_and_blocking() {
    let mut cfg = UndoHistorySpecConfig::standard_studio_preset();
    cfg.max_transaction_depth = 2;
    let mut tree = make_tree(cfg, 4_096);

    assert!(tree.abort_transaction().is_err());
    assert!(tree.commit_transaction(1_100).is_err());

    assert!(tree.begin_transaction("批量量化并对齐音符", 1_200).is_ok());
    assert_eq!(tree.open_transaction_depth(), 1);
    assert!(tree.undo().is_err());
    assert!(tree.mark_saved_point(1_250).is_err());

    assert!(
        tree.push_transaction_action(
            act("移动音符1", OperationDomain::MidiNote, 1, 10, 11, 128),
            1_260
        )
        .is_ok()
    );
    assert!(tree.begin_transaction("嵌套子事务", 1_270).is_ok());
    assert_eq!(tree.open_transaction_depth(), 2);
    assert!(tree.begin_transaction("超深事务", 1_275).is_err());

    assert!(
        tree.record_action(
            act("移动音符2", OperationDomain::MidiNote, 2, 20, 21, 192),
            1_280
        )
        .is_ok()
    );
    assert!(tree.commit_transaction(1_290).is_ok());
    assert_eq!(tree.open_transaction_depth(), 1);

    let (compound_id, _, _) = append_id(tree.commit_transaction(1_300));
    assert_eq!(tree.open_transaction_depth(), 0);
    if let Some(node) = tree.node(compound_id) {
        assert_eq!(node.kind, NodeKind::CompoundAction);
        assert_eq!(node.actions.len(), 2);
        assert_eq!(node.delta_bytes, 320);
    } else {
        assert!(false, "复合节点应当存在");
    }

    assert!(tree.begin_transaction("空事务", 1_400).is_ok());
    assert_eq!(
        tree.commit_transaction(1_410),
        Ok(CommitOutcome::EmptyTransactionSkipped)
    );

    assert!(tree.begin_transaction("回滚事务", 1_500).is_ok());
    assert!(
        tree.push_transaction_action(
            act("临时变更", OperationDomain::TrackRouting, 3, 1, 2, 64),
            1_510
        )
        .is_ok()
    );
    assert_eq!(tree.abort_transaction(), Ok(1));
    assert_eq!(tree.head_id(), compound_id);
}

#[test]
fn test_checkpoint_policy_and_reconstruction_planning() {
    let mut cfg = UndoHistorySpecConfig::standard_studio_preset();
    cfg.checkpoint.stride_nodes = 4;
    cfg.checkpoint.max_cumulative_delta_bytes = 2_000;
    cfg.checkpoint.estimated_snapshot_overhead_bytes = 1_024;
    let mut tree = make_tree(cfg, 2_048);

    let mut checkpoints_seen = 0u32;
    let mut last_id = 0u64;
    for i in 1..=6u64 {
        let (nid, _, created) = append_id(tree.record_action(
            act(
                "编辑包络点",
                OperationDomain::AutomationPoint,
                i,
                i,
                i + 1,
                400,
            ),
            2_000 + i * 1_000,
        ));
        last_id = nid;
        if created {
            checkpoints_seen += 1;
        }
    }
    assert!(checkpoints_seen >= 1);

    let plan = match tree.plan_reconstruction(last_id) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "重建规划失败：{}", err);
            loop {}
        }
    };
    assert!(plan.base_snapshot_node > 0);
    assert!(plan.replay_nodes.len() < 4);

    assert_eq!(tree.mark_saved_point(10_000), Ok(last_id));
    assert!(!tree.is_dirty());
    if let Some(node) = tree.node(last_id) {
        assert!(node.saved_clean_point);
        assert!(node.snapshot.is_some());
    }
}

#[test]
fn test_high_water_lru_eviction_preserves_protected_invariants() {
    let mut cfg = UndoHistorySpecConfig::standard_studio_preset();
    cfg.budget.hard_limit_bytes = 12_000;
    cfg.budget.high_water_ratio_bps = 8_000;
    cfg.budget.low_water_ratio_bps = 5_500;
    cfg.checkpoint.stride_nodes = 100;
    cfg.checkpoint.max_cumulative_delta_bytes = 100_000;
    cfg.checkpoint.max_replay_cost_score = 1_000;
    let mut tree = make_tree(cfg, 2_000);

    let (cold_a, _, _) = append_id(tree.record_action(
        act("冷分支A-1", OperationDomain::TimelineClip, 1, 1, 2, 1_500),
        2_000,
    ));
    let (cold_a2, _, _) = append_id(tree.record_action(
        act("冷分支A-2", OperationDomain::TimelineClip, 2, 2, 3, 1_500),
        2_100,
    ));
    assert!(
        tree.force_checkpoint(cold_a2, SnapshotKind::PeriodicFull, 1_200, 2_200)
            .is_ok()
    );
    assert_eq!(tree.checkout_node(0).map(|p| p.to_node), Ok(0));

    let (pinned_node, _, _) = append_id(tree.record_action(
        act(
            "固定里程碑分支",
            OperationDomain::MarkerRegion,
            9,
            1,
            9,
            1_500,
        ),
        2_300,
    ));
    assert!(tree.pin_node(pinned_node, true).is_ok());
    assert_eq!(tree.checkout_node(0).map(|p| p.to_node), Ok(0));

    let (active_1, _, _) = append_id(tree.record_action(
        act("活跃分支-1", OperationDomain::MixerFader, 3, 1, 5, 1_800),
        2_400,
    ));
    let (active_2, _, _) = append_id(tree.record_action(
        act("活跃分支-2", OperationDomain::MixerFader, 4, 5, 6, 1_800),
        2_500,
    ));

    assert!(tree.node(0).is_some());
    assert!(tree.node(pinned_node).is_some());
    assert!(tree.node(active_1).is_some());
    assert!(tree.node(active_2).is_some());
    assert!(tree.node(cold_a2).is_none() || tree.node(cold_a).is_none());

    let report = match tree.last_eviction_report() {
        Some(r) => r.clone(),
        None => {
            assert!(false, "达到高水位后应触发自动裁剪报告");
            loop {}
        }
    };
    assert!(report.triggered);
    assert!(report.final_bytes <= report.high_water_bytes);
    assert!(!report.remaining_over_budget);
    assert!(tree.audit_invariants().valid);
}

#[test]
fn test_node_cap_eviction_and_root_unpin_protection() {
    let mut cfg = UndoHistorySpecConfig::standard_studio_preset();
    cfg.budget.max_total_nodes = 4;
    let mut tree = make_tree(cfg, 2_048);
    assert!(tree.pin_node(0, false).is_err());

    let (c1, _, _) = append_id(tree.record_action(
        act("分支1", OperationDomain::ProjectSetting, 1, 1, 2, 128),
        1_100,
    ));
    assert_eq!(tree.undo(), Ok(0));
    let (c2, _, _) = append_id(tree.record_action(
        act("分支2", OperationDomain::ProjectSetting, 2, 1, 3, 128),
        1_200,
    ));
    assert_eq!(tree.undo(), Ok(0));
    let (c3, _, _) = append_id(tree.record_action(
        act("分支3", OperationDomain::ProjectSetting, 3, 1, 4, 128),
        1_300,
    ));
    assert_eq!(tree.undo(), Ok(0));
    let (c4, _, _) = append_id(tree.record_action(
        act("分支4", OperationDomain::ProjectSetting, 4, 1, 5, 128),
        1_400,
    ));

    assert!(tree.node_count() <= 4);
    assert!(tree.node(c1).is_none());
    assert!(tree.node(c4).is_some());
    assert!(tree.node(c2).is_some() || tree.node(c3).is_some());
    assert!(tree.audit_invariants().valid);
}

#[test]
fn test_invalid_payloads_redo_errors_and_zh_diagnostics() {
    let mut tree = make_tree(UndoHistorySpecConfig::standard_studio_preset(), 4_096);
    if let Err(e) = tree.undo() {
        assert!(e.to_string().contains("根节点"));
    } else {
        assert!(false, "根节点撤销应失败");
    }
    if let Err(e) = tree.redo(None) {
        assert!(e.to_string().contains("可重做"));
    } else {
        assert!(false, "无子节点重做应失败");
    }

    let empty_label = act("   ", OperationDomain::MidiNote, 1, 1, 2, 64);
    assert!(tree.record_action(empty_label, 1_100).is_err());

    let zero_bytes = act("零字节", OperationDomain::MidiNote, 1, 1, 2, 0);
    assert!(tree.record_action(zero_bytes, 1_100).is_err());

    let (n1, _, _) = append_id(tree.record_action(
        act("合法操作", OperationDomain::MidiNote, 1, 1, 2, 128),
        1_100,
    ));
    assert_eq!(tree.undo(), Ok(0));
    if let Err(e) = tree.redo(Some(999)) {
        assert!(e.to_string().contains("直接子节点"));
    } else {
        assert!(false, "非法重做目标应失败");
    }
    assert_eq!(tree.redo(Some(n1)), Ok(n1));
}

#[test]
fn test_clock_monotonicity_error_and_deterministic_fingerprint() {
    let mut tree_a = make_tree(UndoHistorySpecConfig::standard_studio_preset(), 4_096);
    let mut tree_b = make_tree(UndoHistorySpecConfig::standard_studio_preset(), 4_096);

    assert!(
        tree_a
            .record_action(
                act(
                    "倒退时钟测试",
                    OperationDomain::TempoSignature,
                    1,
                    1,
                    2,
                    128
                ),
                500
            )
            .is_err()
    );

    let act1 = act(
        "修改速度120->128",
        OperationDomain::TempoSignature,
        1,
        10,
        20,
        256,
    );
    let act2 = act(
        "添加轨道路由",
        OperationDomain::TrackRouting,
        2,
        20,
        30,
        512,
    );

    assert!(tree_a.record_action(act1.clone(), 1_500).is_ok());
    assert!(tree_a.record_action(act2.clone(), 1_600).is_ok());
    assert!(tree_b.record_action(act1, 1_500).is_ok());
    assert!(tree_b.record_action(act2, 1_600).is_ok());

    assert_eq!(
        tree_a.deterministic_fingerprint(),
        tree_b.deterministic_fingerprint()
    );
    let summary = tree_a.render_summary_snapshot();
    assert!(summary.contains("节点总数=3"));
    assert!(summary.contains("拓扑有效=true"));
    assert_eq!(OperationDomain::TempoSignature.label_zh(), "速度与拍号");
    assert_eq!(SnapshotKind::RootFull.label_zh(), "根全量快照");
}
