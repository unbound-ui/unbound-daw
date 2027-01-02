use super::{
    BranchRetentionPolicy, CoalesceScopeKey, MemoryEvictionPolicy, PushOutcome, UndoHistoryError,
    UndoHistoryPolicy, UndoHistoryTree, UndoMutationInput, UndoOperationKind,
};

#[test]
fn coalesce_continuous_drag_within_window() {
    let tree = UndoHistoryTree::new(UndoHistoryPolicy::default(), "工程初始状态", 0, 100);
    assert!(tree.is_ok());
    let Ok(mut tree) = tree else {
        return;
    };
    let Ok(scope) = CoalesceScopeKey::new("t1", "eq1", "gain", UndoOperationKind::ParameterDrag)
    else {
        return;
    };

    let Ok((out1, _)) = tree.push(UndoMutationInput::drag("增益拖动", scope.clone(), 100, 200))
    else {
        return;
    };
    let PushOutcome::Created { node_id, branched } = out1 else {
        assert_eq!(1, 0);
        return;
    };
    assert!(!branched);

    let Ok((out2, _)) = tree.push(UndoMutationInput::drag("增益拖动", scope.clone(), 220, 220))
    else {
        return;
    };
    assert_eq!(
        out2,
        PushOutcome::Coalesced {
            node_id,
            coalesced_count: 2,
            elapsed_ms: 120,
        }
    );
    assert_eq!(tree.node_count(), 2);
    assert_eq!(tree.total_memory_bytes(), 320);

    let Ok((out3, _)) = tree.push(UndoMutationInput::drag("增益拖动", scope.clone(), 600, 240))
    else {
        return;
    };
    assert!(matches!(
        out3,
        PushOutcome::Created {
            branched: false,
            ..
        }
    ));
    assert_eq!(tree.node_count(), 3);
    assert!(tree.verify_integrity().is_ok());
}

#[test]
fn coalesce_breaks_on_barrier_scope_or_max_span() {
    let policy = UndoHistoryPolicy {
        coalesce_window_ms: 300,
        max_coalesce_span_ms: 400,
        ..UndoHistoryPolicy::default()
    };
    let Ok(mut tree) = UndoHistoryTree::new(policy, "初始", 0, 64) else {
        return;
    };
    let Ok(scope_a) = CoalesceScopeKey::new("t1", "fader", "vol", UndoOperationKind::FaderMove)
    else {
        return;
    };
    let Ok(scope_b) = CoalesceScopeKey::new("t1", "fader", "pan", UndoOperationKind::PanMove)
    else {
        return;
    };

    assert!(
        tree.push(UndoMutationInput::drag("推子", scope_a.clone(), 100, 100))
            .is_ok()
    );
    let Ok((o2, _)) = tree.push(UndoMutationInput::drag("推子", scope_a.clone(), 350, 100))
    else {
        return;
    };
    assert!(matches!(
        o2,
        PushOutcome::Coalesced {
            coalesced_count: 2,
            ..
        }
    ));

    let Ok((o3, _)) = tree.push(UndoMutationInput::drag("推子", scope_a.clone(), 550, 100))
    else {
        return;
    };
    assert!(matches!(o3, PushOutcome::Created { .. }));

    let Ok((o4, _)) = tree.push(UndoMutationInput::drag("声像", scope_b, 600, 100)) else {
        return;
    };
    assert!(matches!(o4, PushOutcome::Created { .. }));

    tree.close_coalesce_barrier();
    let Ok((o5, _)) = tree.push(UndoMutationInput::drag("推子", scope_a, 620, 100)) else {
        return;
    };
    assert!(matches!(o5, PushOutcome::Created { .. }));
    assert!(tree.verify_integrity().is_ok());
}

#[test]
fn undo_redo_and_branch_switching() {
    let Ok(mut tree) = UndoHistoryTree::new(UndoHistoryPolicy::default(), "初始", 0, 10) else {
        return;
    };
    let root = tree.root_id();
    let Ok((PushOutcome::Created { node_id: n1, .. }, _)) =
        tree.push(UndoMutationInput::discrete("步骤一", 10, 20))
    else {
        return;
    };
    let Ok((PushOutcome::Created { node_id: n2, .. }, _)) =
        tree.push(UndoMutationInput::discrete("分支甲", 20, 30))
    else {
        return;
    };

    assert_eq!(tree.undo(), Ok(n1));
    let Ok((
        PushOutcome::Created {
            node_id: n3,
            branched,
        },
        _,
    )) = tree.push(UndoMutationInput::discrete("分支乙", 30, 40))
    else {
        return;
    };
    assert!(branched);
    assert_eq!(tree.current_id(), n3);

    assert_eq!(tree.undo(), Ok(n1));
    assert_eq!(tree.redo(), Ok(n3));
    assert_eq!(tree.undo(), Ok(n1));
    assert_eq!(tree.redo_branch(n2), Ok(n2));
    assert_eq!(tree.summary().redo_branch_count, 0);

    assert_eq!(tree.jump_to(root), Ok(root));
    assert_eq!(tree.undo(), Err(UndoHistoryError::NoUndoTarget));
    assert!(tree.verify_integrity().is_ok());
}

#[test]
fn inactive_branch_retention_preserves_pinned_and_saved() {
    let policy = UndoHistoryPolicy {
        branch_retention: BranchRetentionPolicy::KeepPinnedAndRecent {
            max_inactive_branches: 1,
        },
        preserve_pinned_nodes: true,
        preserve_saved_baseline: true,
        ..UndoHistoryPolicy::default()
    };
    let Ok(mut tree) = UndoHistoryTree::new(policy, "初始", 0, 10) else {
        return;
    };
    let root = tree.root_id();

    let Ok((PushOutcome::Created { node_id: b_pin, .. }, _)) =
        tree.push(UndoMutationInput::discrete("固定分支", 10, 50))
    else {
        return;
    };
    assert!(tree.set_pinned(b_pin, true).is_ok());

    assert_eq!(tree.jump_to(root), Ok(root));
    let Ok((PushOutcome::Created { node_id: b_old, .. }, _)) =
        tree.push(UndoMutationInput::discrete("旧分支", 20, 50))
    else {
        return;
    };

    assert_eq!(tree.jump_to(root), Ok(root));
    let Ok((PushOutcome::Created { node_id: b_new, .. }, _)) =
        tree.push(UndoMutationInput::discrete("新分支", 30, 50))
    else {
        return;
    };

    assert_eq!(tree.jump_to(root), Ok(root));
    let Ok((_, report)) = tree.push(UndoMutationInput::discrete("主分支", 40, 50)) else {
        return;
    };

    assert!(tree.node(b_pin).is_some());
    assert!(tree.node(b_old).is_none());
    assert!(tree.node(b_new).is_some());
    assert!(report.removed_branches >= 1);
    assert!(tree.verify_integrity().is_ok());
}

#[test]
fn memory_eviction_largest_branch_and_fail_on_budget() {
    let policy = UndoHistoryPolicy {
        max_memory_bytes: 200,
        branch_retention: BranchRetentionPolicy::KeepAll,
        eviction_policy: MemoryEvictionPolicy::LargestInactiveBranchFirst,
        preserve_saved_baseline: false,
        ..UndoHistoryPolicy::default()
    };
    let Ok(mut tree) = UndoHistoryTree::new(policy, "初始", 0, 20) else {
        return;
    };
    let root = tree.root_id();
    let Ok((PushOutcome::Created { node_id: small, .. }, _)) =
        tree.push(UndoMutationInput::discrete("小分支", 10, 30))
    else {
        return;
    };
    assert_eq!(tree.jump_to(root), Ok(root));
    let Ok((PushOutcome::Created { node_id: big, .. }, _)) =
        tree.push(UndoMutationInput::discrete("大分支", 20, 100))
    else {
        return;
    };
    assert_eq!(tree.jump_to(root), Ok(root));
    let Ok((_, report)) = tree.push(UndoMutationInput::discrete("主线", 30, 80)) else {
        return;
    };
    assert!(report.within_budget);
    assert!(tree.node(big).is_none());
    assert!(tree.node(small).is_some());
    assert!(tree.verify_integrity().is_ok());

    let strict_policy = UndoHistoryPolicy {
        max_memory_bytes: 100,
        eviction_policy: MemoryEvictionPolicy::FailOnOverBudget,
        ..UndoHistoryPolicy::default()
    };
    let Ok(mut strict_tree) = UndoHistoryTree::new(strict_policy, "初始", 0, 60) else {
        return;
    };
    let err = strict_tree.push(UndoMutationInput::discrete("超限", 10, 60));
    assert!(matches!(
        err,
        Err(UndoHistoryError::MemoryLimitExceeded { .. })
    ));
}

#[test]
fn root_prefix_compression_keeps_active_path_and_updates_root() {
    let policy = UndoHistoryPolicy {
        max_total_nodes: 3,
        max_memory_bytes: 1024,
        branch_retention: BranchRetentionPolicy::KeepAll,
        eviction_policy: MemoryEvictionPolicy::OldestRootPrefixCompress,
        preserve_saved_baseline: false,
        ..UndoHistoryPolicy::default()
    };
    let Ok(mut tree) = UndoHistoryTree::new(policy, "初始", 0, 10) else {
        return;
    };
    let old_root = tree.root_id();
    assert!(tree.push(UndoMutationInput::discrete("一", 10, 10)).is_ok());
    assert!(tree.push(UndoMutationInput::discrete("二", 20, 10)).is_ok());
    let Ok((_, report)) = tree.push(UndoMutationInput::discrete("三", 30, 10)) else {
        return;
    };
    assert_eq!(tree.node_count(), 3);
    assert_eq!(report.compressed_root_nodes, 1);
    assert_ne!(tree.root_id(), old_root);
    assert!(tree.verify_integrity().is_ok());
}

#[test]
fn rejects_invalid_inputs_with_chinese_errors() {
    let bad_policy = UndoHistoryPolicy {
        coalesce_window_ms: 500,
        max_coalesce_span_ms: 100,
        ..UndoHistoryPolicy::default()
    };
    let err = UndoHistoryTree::new(bad_policy, "初始", 0, 10);
    assert!(err.is_err());
    if let Err(e) = err {
        assert!(e.to_string().contains("最大合并跨度"));
    }

    let Ok(mut tree) = UndoHistoryTree::new(UndoHistoryPolicy::default(), "初始", 100, 10) else {
        return;
    };
    let ts_err = tree.push(UndoMutationInput::discrete("倒退", 50, 10));
    assert!(matches!(
        ts_err,
        Err(UndoHistoryError::InvalidTimestamp { .. })
    ));
    if let Err(e) = ts_err {
        assert!(e.to_string().contains("回退"));
    }
}

#[test]
fn mark_saved_and_summary_metrics() {
    let Ok(mut tree) = UndoHistoryTree::new(UndoHistoryPolicy::default(), "初始", 0, 100) else {
        return;
    };
    let Ok((PushOutcome::Created { node_id: n1, .. }, _)) =
        tree.push(UndoMutationInput::discrete("导出前", 10, 400))
    else {
        return;
    };
    assert!(tree.mark_saved(n1).is_ok());
    let summary = tree.summary();
    assert_eq!(summary.saved_node, Some(n1));
    assert_eq!(summary.total_nodes, 2);
    assert_eq!(summary.active_depth, 1);
    assert_eq!(summary.total_memory_bytes, 500);
    assert!(summary.can_undo);
    assert!(!summary.can_redo);
    assert!(tree.verify_integrity().is_ok());
}
