use super::*;
use std::collections::BTreeMap;

fn base_state() -> BTreeMap<String, ParamValue> {
    BTreeMap::from([
        ("track1.gain_db".to_string(), ParamValue::FloatMilli(0)),
        ("track1.pan".to_string(), ParamValue::Integer(0)),
        ("track1.mute".to_string(), ParamValue::Bool(false)),
        (
            "project.name".to_string(),
            ParamValue::Text("默认工程".to_string()),
        ),
        ("plugin.blob".to_string(), ParamValue::BytesLen(64)),
    ])
}

fn gain_cmd(label: &str, ts: u64, before: i64, after: i64, gesture: Option<u64>) -> CommandSpec {
    let delta = StateDeltaEntry::new(
        "track1.gain_db",
        Some(ParamValue::FloatMilli(before)),
        Some(ParamValue::FloatMilli(after)),
    );
    let cmd = CommandSpec::new(label, CommandKind::ParameterDrag, ts, vec![delta]);
    match gesture {
        Some(g) => cmd.with_coalesce_key(CoalesceKey::new("track", "track1", "gain_db", g)),
        None => cmd,
    }
}

fn must_ok<T, E: fmt::Display>(res: Result<T, E>, ctx: &str) -> T {
    match res {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{}: {}", ctx, e);
            loop {}
        }
    }
}

fn must_err<T, E>(res: Result<T, E>, ctx: &str) -> E {
    match res {
        Ok(_) => {
            assert!(false, "{}", ctx);
            loop {}
        }
        Err(e) => e,
    }
}

fn assert_cfg_err(mutator: fn(&mut UndoTreeConfig), needle: &str) {
    let mut cfg = UndoTreeConfig::default();
    mutator(&mut cfg);
    let err = must_err(cfg.validate(), needle).to_string();
    assert!(err.contains(needle), "实际错误: {}", err);
}

#[test]
fn test_config_validation_all_chinese_errors() {
    assert!(UndoTreeConfig::default().validate().is_ok());
    assert_cfg_err(|c| c.coalesce.window_ms = 0, "时间窗口毫秒数");
    assert_cfg_err(|c| c.coalesce.max_merged_updates = 0, "最大合并次数");
    assert_cfg_err(
        |c| c.coalesce.max_numeric_span_milli = 0,
        "最大数值跨度阈值",
    );
    assert_cfg_err(
        |c| c.snapshot.checkpoint_interval_steps = 0,
        "检查点步数间隔",
    );
    assert_cfg_err(
        |c| c.snapshot.checkpoint_interval_bytes = 0,
        "检查点字节间隔",
    );
    assert_cfg_err(|c| c.snapshot.max_replay_cost_steps = 0, "最大回放步数上限");
    assert_cfg_err(|c| c.snapshot.compression_ratio_percent = 5, "快照压缩比例");
    assert_cfg_err(|c| c.memory_budget.max_total_bytes = 256, "内存总配额");
    assert_cfg_err(
        |c| c.memory_budget.target_bytes_after_prune = c.memory_budget.max_total_bytes + 1,
        "目标字节水位",
    );
    assert_cfg_err(|c| c.memory_budget.max_total_nodes = 1, "节点总量上限");
    assert_cfg_err(|c| c.memory_budget.max_tree_depth = 0, "最大深度");
    assert_cfg_err(|c| c.memory_budget.max_branches = 0, "最大分支数");
    assert_cfg_err(|c| c.transaction.max_nesting_depth = 0, "最大嵌套深度");
    assert_cfg_err(
        |c| c.transaction.max_sub_commands_per_tx = 0,
        "最大子命令数",
    );
    assert_cfg_err(|c| c.node_base_overhead_bytes = 0, "基础内存开销");
}

#[test]
fn test_undo_tree_branching_lca_jump_and_bookmarks() {
    let mut tree = must_ok(
        UndoRedoCommandCoalesceTree::new(UndoTreeConfig::default(), base_state(), 1000),
        "初始化",
    );
    assert_eq!(tree.root_id(), NodeId(0));
    let out_a = must_ok(
        tree.execute_command(gain_cmd("增益A", 1100, 0, -3000, None)),
        "A",
    );
    let out_b = must_ok(
        tree.execute_command(gain_cmd("增益B", 1200, -3000, -6000, None)),
        "B",
    );
    assert_eq!(must_ok(tree.undo(), "撤销B"), out_a.node_id);

    let out_c = must_ok(
        tree.execute_command(CommandSpec::new(
            "静音C",
            CommandKind::TrackRouting,
            1300,
            vec![StateDeltaEntry::new(
                "track1.mute",
                Some(ParamValue::Bool(false)),
                Some(ParamValue::Bool(true)),
            )],
        )),
        "分支C",
    );
    assert!(out_c.created_new_branch);
    assert_eq!(
        tree.active_lineage(),
        vec![NodeId(0), out_a.node_id, out_c.node_id]
    );

    must_ok(tree.set_bookmark(out_b.node_id, "方案B"), "书签B");
    must_ok(tree.set_bookmark(out_c.node_id, "方案C"), "书签C");
    let plan = must_ok(tree.plan_navigation(out_b.node_id), "规划跳转");
    assert_eq!(plan.lca_node, out_a.node_id);
    assert_eq!(plan.total_steps, 2);

    let jumped = must_ok(tree.jump_to_bookmark("方案B"), "跳书签B");
    assert_eq!(jumped.to_node, out_b.node_id);
    assert_eq!(
        tree.current_state().get("track1.gain_db"),
        Some(&ParamValue::FloatMilli(-6000))
    );
    assert_eq!(
        tree.current_state().get("track1.mute"),
        Some(&ParamValue::Bool(false))
    );

    assert_eq!(
        must_ok(tree.remove_bookmark("方案C"), "删书签C"),
        out_c.node_id
    );
    assert!(
        must_err(tree.jump_to_bookmark("方案C"), "已删书签")
            .to_string()
            .contains("未找到历史书签")
    );
    assert_eq!(tree.list_branches().len(), 2);
    assert!(tree.verify_integrity().is_valid);
}

#[test]
fn test_coalesce_window_gesture_span_and_seal() {
    let mut cfg = UndoTreeConfig::default();
    cfg.coalesce.window_ms = 200;
    cfg.coalesce.max_merged_updates = 3;
    cfg.coalesce.max_numeric_span_milli = 10_000;
    cfg.coalesce.require_same_gesture = true;

    let mut tree = must_ok(
        UndoRedoCommandCoalesceTree::new(cfg, base_state(), 1000),
        "初始化",
    );
    let o1 = must_ok(
        tree.execute_command(gain_cmd("拖拽", 1100, 0, -1000, Some(7))),
        "1",
    );
    let o2 = must_ok(
        tree.execute_command(gain_cmd("拖拽", 1200, -1000, -2500, Some(7))),
        "2",
    );
    let o3 = must_ok(
        tree.execute_command(gain_cmd("拖拽", 1350, -2500, -4000, Some(7))),
        "3",
    );
    assert!(!o1.coalesced && o2.coalesced && o3.coalesced);
    assert_eq!(o2.node_id, o1.node_id);
    assert_eq!(o3.coalesced_count, 3);

    let o4 = must_ok(
        tree.execute_command(gain_cmd("拖拽", 1400, -4000, -5000, Some(7))),
        "超次",
    );
    let o5 = must_ok(
        tree.execute_command(gain_cmd("拖拽", 1450, -5000, -18000, Some(7))),
        "超跨度",
    );
    let o6 = must_ok(
        tree.execute_command(gain_cmd("拖拽", 1500, -18000, -19000, Some(8))),
        "新手势",
    );
    tree.seal_coalesce_window();
    let o7 = must_ok(
        tree.execute_command(gain_cmd("拖拽", 1550, -19000, -19500, Some(8))),
        "封口",
    );
    let o8 = must_ok(
        tree.execute_command(gain_cmd("拖拽", 1900, -19500, -20000, Some(8))),
        "超时",
    );
    assert!(!o4.coalesced && !o5.coalesced && !o6.coalesced && !o7.coalesced && !o8.coalesced);

    assert_eq!(must_ok(tree.undo_steps(6), "撤销6步").len(), 6);
    assert_eq!(tree.current_node_id(), NodeId(0));
    assert_eq!(
        tree.current_state().get("track1.gain_db"),
        Some(&ParamValue::FloatMilli(0))
    );
    assert_eq!(tree.telemetry().total_coalesced_merges, 2);
    assert!(tree.verify_integrity().is_valid);
}

#[test]
fn test_composite_transactions_nested_commit_and_rollback() {
    let mut cfg = UndoTreeConfig::default();
    cfg.transaction.max_nesting_depth = 2;
    cfg.transaction.max_sub_commands_per_tx = 5;
    cfg.transaction.commit_empty_as_noop = false;

    let mut tree = must_ok(
        UndoRedoCommandCoalesceTree::new(cfg, base_state(), 2000),
        "初始化",
    );
    let empty_tx = must_ok(tree.begin_transaction("空事务", 2050, None), "空事务");
    assert!(
        must_err(tree.commit_transaction(empty_tx, 2060), "空事务")
            .to_string()
            .contains("空复合事务")
    );

    let outer = must_ok(tree.begin_transaction("外层事务", 2100, None), "外层");
    assert_eq!(tree.active_transaction_depth(), 1);
    assert_eq!(
        tree.dirty_state().reason,
        DirtyReason::UncommittedTransactionOpen
    );
    assert!(
        must_err(tree.undo(), "事务禁撤销")
            .to_string()
            .contains("未提交复合事务")
    );

    must_ok(
        tree.execute_command(CommandSpec::new(
            "声像",
            CommandKind::AutomationPoint,
            2120,
            vec![StateDeltaEntry::new(
                "track1.pan",
                Some(ParamValue::Integer(0)),
                Some(ParamValue::Integer(-50)),
            )],
        )),
        "外层子命令",
    );

    let inner = must_ok(tree.begin_transaction("内层回滚", 2140, None), "内层");
    assert!(
        must_err(tree.begin_transaction("超深", 2150, None), "超深")
            .to_string()
            .contains("嵌套层级超过上限")
    );
    assert!(
        must_err(tree.rollback_transaction(outer), "错ID")
            .to_string()
            .contains("复合事务标识不匹配")
    );

    must_ok(
        tree.execute_command(CommandSpec::new(
            "改名",
            CommandKind::ClipArrange,
            2160,
            vec![StateDeltaEntry::new(
                "project.name",
                Some(ParamValue::Text("默认工程".to_string())),
                Some(ParamValue::Text("临时名".to_string())),
            )],
        )),
        "内层改名",
    );
    assert_eq!(must_ok(tree.rollback_transaction(inner), "回滚内层"), 1);
    assert_eq!(
        tree.current_state().get("project.name"),
        Some(&ParamValue::Text("默认工程".to_string()))
    );

    let inner2 = must_ok(tree.begin_transaction("内层提交", 2180, None), "内层2");
    must_ok(
        tree.execute_command(CommandSpec::new(
            "插件",
            CommandKind::PluginState,
            2190,
            vec![StateDeltaEntry::new(
                "plugin.blob",
                Some(ParamValue::BytesLen(64)),
                Some(ParamValue::BytesLen(256)),
            )],
        )),
        "内层2命令",
    );
    assert!(must_ok(tree.commit_transaction(inner2, 2200), "提交内层2").is_none());

    let Some(outcome) = must_ok(tree.commit_transaction(outer, 2220), "提交外层") else {
        assert!(false, "应生成复合节点");
        return;
    };
    let Some(tx_node) = tree.node(outcome.node_id) else {
        assert!(false, "节点应存在");
        return;
    };
    assert_eq!(tx_node.kind, CommandKind::CompositeTransaction);
    assert_eq!(tx_node.transaction_sub_count, 2);

    must_ok(tree.undo(), "一步撤销复合事务");
    assert_eq!(
        tree.current_state().get("track1.pan"),
        Some(&ParamValue::Integer(0))
    );
    assert_eq!(
        tree.current_state().get("plugin.blob"),
        Some(&ParamValue::BytesLen(64))
    );

    let _ = must_ok(tree.begin_transaction("待中止", 2300, None), "待中止");
    must_ok(
        tree.execute_command(gain_cmd("暂存", 2310, 0, 1200, None)),
        "暂存",
    );
    assert_eq!(tree.abort_all_transactions(), 1);
    assert_eq!(
        tree.current_state().get("track1.gain_db"),
        Some(&ParamValue::FloatMilli(0))
    );
    assert!(tree.verify_integrity().is_valid);
}

#[test]
fn test_periodic_checkpoints_reconstruction_and_compression() {
    let mut cfg = UndoTreeConfig::default();
    cfg.snapshot.checkpoint_interval_steps = 3;
    cfg.snapshot.checkpoint_interval_bytes = 100_000;
    cfg.snapshot.max_replay_cost_steps = 2;
    cfg.snapshot.compress_after_age_steps = 3;
    cfg.snapshot.compression_ratio_percent = 40;

    let mut tree = must_ok(
        UndoRedoCommandCoalesceTree::new(cfg, base_state(), 3000),
        "初始化",
    );
    let (mut last_id, mut prev) = (NodeId(0), 0i64);
    for step in 1..=7i64 {
        let next = step * 100;
        let out = must_ok(
            tree.execute_command(CommandSpec::new(
                format!("步骤{}", step),
                CommandKind::NoteEdit,
                3000 + (step as u64) * 100,
                vec![StateDeltaEntry::new(
                    "track1.gain_db",
                    Some(ParamValue::FloatMilli(prev)),
                    Some(ParamValue::FloatMilli(next)),
                )],
            )),
            "步骤",
        );
        assert_eq!(out.checkpoint_created, step == 3 || step == 6);
        prev = next;
        last_id = out.node_id;
    }

    let plan = must_ok(tree.plan_reconstruction(last_id), "重建计划");
    assert_eq!(plan.base_snapshot_node, NodeId(6));
    assert_eq!(plan.replay_step_count, 1);
    assert!(!plan.exceeds_replay_budget);
    assert_eq!(
        must_ok(tree.reconstruct_state_at(last_id), "重建状态"),
        *tree.current_state()
    );

    let pin_id = must_ok(tree.pin_checkpoint(NodeId(4), 4000), "固定检查点");
    assert!(pin_id.0 > 0);
    assert!(tree.snapshot_for_node(NodeId(4)).is_some_and(|s| s.pinned));

    let (compressed, saved) = tree.compress_eligible_snapshots();
    assert!(compressed >= 1 && saved > 0);
    must_ok(tree.unpin_checkpoint(NodeId(4)), "取消固定");
    assert!(
        must_err(tree.unpin_checkpoint(NodeId(2)), "无快照")
            .to_string()
            .contains("不存在全量检查点快照")
    );
    assert!(tree.verify_integrity().is_valid);
}

#[test]
fn test_memory_budget_pruning_strategies_and_protection() {
    let mut cfg = UndoTreeConfig::default();
    cfg.memory_budget.max_total_bytes = 5000;
    cfg.memory_budget.target_bytes_after_prune = 3200;
    cfg.memory_budget.max_total_nodes = 16;
    cfg.memory_budget.max_branches = 3;
    cfg.memory_budget.strategy = PruneStrategy::LruInactiveBranchFirst;
    cfg.snapshot.enabled = false;

    let mut tree = must_ok(
        UndoRedoCommandCoalesceTree::new(cfg, base_state(), 5000),
        "初始化",
    );
    let b1 = must_ok(
        tree.execute_command(gain_cmd("旧分支1", 5100, 0, 100, None).with_extra_payload_bytes(700)),
        "b1",
    );
    must_ok(tree.set_bookmark(b1.node_id, "待淘汰书签"), "书签");
    must_ok(tree.undo(), "回根");

    let b2 = must_ok(
        tree.execute_command(
            gain_cmd("保存分支2", 5200, 0, 200, None).with_extra_payload_bytes(700),
        ),
        "b2",
    );
    let _ = tree.mark_saved(5250);
    must_ok(tree.undo(), "回根");

    let b3 = must_ok(
        tree.execute_command(
            gain_cmd("固定分支3", 5300, 0, 300, None).with_extra_payload_bytes(700),
        ),
        "b3",
    );
    must_ok(tree.pin_checkpoint(b3.node_id, 5350), "固定b3");
    must_ok(tree.undo(), "回根");

    let b4 = must_ok(
        tree.execute_command(
            gain_cmd("当前分支4", 5400, 0, 400, None).with_extra_payload_bytes(900),
        ),
        "b4",
    );
    assert!(b4.pruned_nodes >= 1);
    assert!(tree.node(b1.node_id).is_none());
    assert!(
        tree.node(b2.node_id).is_some()
            && tree.node(b3.node_id).is_some()
            && tree.node(b4.node_id).is_some()
    );
    assert!(tree.jump_to_bookmark("待淘汰书签").is_err());
    assert!(tree.verify_integrity().is_valid);

    for strat in [
        PruneStrategy::DeepestInactiveLeafFirst,
        PruneStrategy::OldestTimestampFirst,
        PruneStrategy::LargestPayloadFirst,
    ] {
        let mut scfg = UndoTreeConfig::default();
        scfg.snapshot.enabled = false;
        scfg.memory_budget.max_total_nodes = 4;
        scfg.memory_budget.strategy = strat;
        let mut st = must_ok(
            UndoRedoCommandCoalesceTree::new(scfg, base_state(), 6000),
            "策略树",
        );
        must_ok(
            st.execute_command(gain_cmd("子1", 6100, 0, 10, None).with_extra_payload_bytes(500)),
            "子1",
        );
        must_ok(
            st.execute_command(gain_cmd("子1深", 6200, 10, 20, None)),
            "子1深",
        );
        must_ok(st.undo_steps(2), "回根");
        must_ok(
            st.execute_command(gain_cmd("子2", 6300, 0, 30, None).with_extra_payload_bytes(50)),
            "子2",
        );
        must_ok(
            st.execute_command(gain_cmd("子2续", 6400, 30, 40, None)),
            "子2续",
        );
        assert!(st.prune_to_budget().remaining_nodes <= 4);
        assert!(st.verify_integrity().is_valid);
    }
}

#[test]
fn test_dirty_state_tracking_hash_equivalence_and_errors() {
    let mut cfg = UndoTreeConfig::default();
    cfg.snapshot.enabled = false;
    cfg.dirty_tracking.hash_equivalence_clean = true;
    cfg.dirty_tracking.track_autosave_separately = true;
    cfg.memory_budget.preserve_save_point = false;
    cfg.memory_budget.max_total_nodes = 3;

    let mut tree = must_ok(
        UndoRedoCommandCoalesceTree::new(cfg, base_state(), 7000),
        "初始化",
    );
    assert_eq!(tree.dirty_state().reason, DirtyReason::CleanAtSavePoint);

    let n1 = must_ok(
        tree.execute_command(gain_cmd("编辑1", 7100, 0, -2000, None)),
        "编辑1",
    );
    let d1 = tree.dirty_state();
    assert!(
        d1.is_dirty && d1.is_autosave_dirty && d1.reason == DirtyReason::UnsavedEditsOnSavedBranch
    );
    assert_eq!(d1.steps_from_save_point, Some(1));

    let d_auto = tree.mark_autosaved(7150);
    assert!(d_auto.is_dirty && !d_auto.is_autosave_dirty);
    let d_saved = tree.mark_saved(7200);
    assert!(!d_saved.is_dirty && d_saved.save_revision == 1);

    must_ok(tree.undo(), "回根");
    must_ok(
        tree.execute_command(gain_cmd("同值分支", 7300, 0, -2000, None)),
        "同值分支",
    );
    assert_eq!(
        tree.dirty_state().reason,
        DirtyReason::CleanByStateHashMatch
    );

    must_ok(
        tree.execute_command(gain_cmd("新值淘汰保存点", 7400, -2000, -5000, None)),
        "新值",
    );
    let d_pruned = tree.dirty_state();
    assert!(
        d_pruned.is_dirty
            && !d_pruned.saved_node_exists
            && d_pruned.reason == DirtyReason::SavePointPruned
    );
    assert!(tree.node(n1.node_id).is_none());

    assert!(
        must_err(
            tree.execute_command(gain_cmd("倒退", 7000, -5000, -6000, None)),
            "倒退"
        )
        .to_string()
        .contains("时间戳倒退")
    );
    assert!(
        must_err(
            tree.execute_command(gain_cmd("  ", 7500, -5000, -6000, None)),
            "空标签"
        )
        .to_string()
        .contains("不能为空")
    );
    assert!(
        must_err(
            tree.execute_command(CommandSpec::new(
                "空变更",
                CommandKind::NoteEdit,
                7500,
                Vec::new()
            )),
            "空变更"
        )
        .to_string()
        .contains("变更列表不能为空")
    );
    assert!(
        must_err(tree.redo(), "叶重做")
            .to_string()
            .contains("可重做的子分支")
    );
    assert!(
        must_err(tree.redo_branch(NodeId(999)), "非法子")
            .to_string()
            .contains("不是父节点")
    );
    assert!(
        must_err(tree.jump_to(NodeId(999)), "缺节点")
            .to_string()
            .contains("未找到历史树节点")
    );
    assert!(
        must_err(tree.rollback_transaction(TransactionId(1)), "无事务")
            .to_string()
            .contains("不存在活跃的复合事务")
    );

    let tel = tree.telemetry();
    assert!(tel.total_nodes >= 2 && tel.total_commands_executed >= 3 && tel.is_dirty);
    assert_eq!(tree.config().memory_budget.max_total_nodes, 3);
    assert!(tree.current_state_hash() != 0);
    assert!(tree.verify_integrity().is_valid);
}
