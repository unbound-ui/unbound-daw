use super::*;

fn sample_config() -> UndoTreeConfig {
    UndoTreeConfig {
        max_memory_bytes: 10_000,
        max_nodes: 32,
        keyframe_interval: 4,
        max_delta_chain_len: 6,
        min_keep_depth_from_head: 1,
        preserve_saved_nodes: true,
        preserve_named_branches: true,
        compression_ratio_permille: 400,
        prune_policy: PrunePolicy::OldestUnpinnedLeafFirst,
    }
}

#[test]
fn config_validation_returns_chinese_errors() {
    let mut cfg = sample_config();
    cfg.max_memory_bytes = 0;
    let err = cfg
        .validate()
        .err()
        .map(|e| e.to_string())
        .unwrap_or_default();
    assert!(err.contains("最大内存预算"));

    let mut cfg2 = sample_config();
    cfg2.max_delta_chain_len = 2;
    let err2 = cfg2
        .validate()
        .err()
        .map(|e| e.to_string())
        .unwrap_or_default();
    assert!(err2.contains("最大增量链长度"));

    let mut cfg3 = sample_config();
    cfg3.compression_ratio_permille = 1500;
    let err3 = cfg3
        .validate()
        .err()
        .map(|e| e.to_string())
        .unwrap_or_default();
    assert!(err3.contains("压缩比千分值"));
}

#[test]
fn undo_redo_branching_and_lca_diff_work() {
    let mut tree = UndoHistoryTree::new(sample_config(), "初始工程", 100, 1000, 42)
        .ok()
        .unwrap_or_else(|| UndoHistoryTree {
            config: sample_config(),
            root_id: 0,
            current_head_id: 0,
            next_node_id: 1,
            nodes: BTreeMap::new(),
            branches: BTreeMap::new(),
            active_branch: String::new(),
            total_stored_bytes: 0,
            total_raw_bytes: 0,
        });
    assert_eq!(tree.root_id, 1);

    let n2 = tree
        .commit_edit(EditDomain::Arrangement, "添加音频轨", 200, 400, 2, 101, 10)
        .ok()
        .unwrap_or(0);
    let n3 = tree
        .commit_edit(EditDomain::Mixer, "调整总线推子", 300, 300, 1, 102, 20)
        .ok()
        .unwrap_or(0);
    assert_eq!(n2, 2);
    assert_eq!(n3, 3);

    assert_eq!(tree.undo().ok(), Some(n2));
    assert!(tree.create_branch("alt-mix", 350, false).is_ok());
    let n4 = tree
        .commit_edit(EditDomain::PluginParam, "挂载压缩器", 400, 500, 3, 103, 30)
        .ok()
        .unwrap_or(0);
    assert_eq!(n4, 4);

    assert!(tree.switch_branch("main", 420).is_ok());
    assert_eq!(tree.redo(Some(n3)).ok(), Some(n3));

    let diff = tree.branch_diff_nodes("main", "alt-mix").ok();
    assert_eq!(diff, Some((n2, vec![n3], vec![n4])));

    assert_eq!(tree.current_head_id, n3);
    assert!(tree.delete_branch("alt-mix").is_ok());
    assert!(tree.verify_node_checksum(n3, 102).is_ok());
    let bad_checksum = tree.verify_node_checksum(n3, 999).err();
    assert!(matches!(
        bad_checksum,
        Some(UndoTreeError::ChecksumMismatch { .. })
    ));
}

#[test]
fn keyframe_promotion_and_checkpoint_compression_reduce_memory() {
    let mut cfg = sample_config();
    cfg.keyframe_interval = 3;
    cfg.max_delta_chain_len = 5;
    cfg.compression_ratio_permille = 500;
    let mut tree = UndoHistoryTree::new(cfg, "根快照", 0, 2000, 7)
        .ok()
        .unwrap_or_else(|| UndoHistoryTree {
            config: sample_config(),
            root_id: 0,
            current_head_id: 0,
            next_node_id: 1,
            nodes: BTreeMap::new(),
            branches: BTreeMap::new(),
            active_branch: String::new(),
            total_stored_bytes: 0,
            total_raw_bytes: 0,
        });

    let mut ts = 100;
    for idx in 0..8u64 {
        ts += 50;
        let res = tree.commit_edit(
            EditDomain::Automation,
            "自动化点调整",
            ts,
            500,
            2,
            200 + idx,
            5,
        );
        assert!(res.is_ok());
    }

    let report = tree.compact_checkpoints().ok();
    assert!(report.is_some());
    if let Some(rep) = report {
        assert!(rep.saved_bytes > 0);
        assert!(!rep.compressed_keyframes.is_empty());
        assert_eq!(rep.resulting_total_bytes, tree.total_stored_bytes);
    }

    let path = tree.resolve_replay_path(tree.current_head_id).ok();
    assert!(path.is_some());
    if let Some(p) = path {
        assert!(p.replay_delta_ids.len() < 3);
    }
}

#[test]
fn prune_to_budget_respects_protected_nodes_and_reclaims_leaves() {
    let mut cfg = sample_config();
    cfg.max_memory_bytes = 2500;
    cfg.max_nodes = 4;
    cfg.preserve_named_branches = false;
    cfg.preserve_saved_nodes = true;
    cfg.prune_policy = PrunePolicy::LowestImportanceFirst;

    let mut tree = UndoHistoryTree::new(cfg, "工程根", 10, 800, 1)
        .ok()
        .unwrap_or_else(|| UndoHistoryTree {
            config: sample_config(),
            root_id: 0,
            current_head_id: 0,
            next_node_id: 1,
            nodes: BTreeMap::new(),
            branches: BTreeMap::new(),
            active_branch: String::new(),
            total_stored_bytes: 0,
            total_raw_bytes: 0,
        });

    let n2 = tree
        .commit_edit(EditDomain::MidiNote, "低优先级草稿", 20, 700, 1, 2, 1)
        .ok()
        .unwrap_or(0);
    assert_eq!(tree.undo().ok(), Some(1));
    let n3 = tree
        .commit_edit(EditDomain::MidiNote, "重要保存点", 30, 700, 1, 3, 50)
        .ok()
        .unwrap_or(0);
    assert!(tree.mark_saved_checkpoint(n3).is_ok());
    assert_eq!(tree.undo().ok(), Some(1));
    let n4 = tree
        .commit_edit(EditDomain::Mixer, "主混音修订", 40, 700, 1, 4, 80)
        .ok()
        .unwrap_or(0);
    let _ = tree.pin_node(n4, true);

    let report = tree.prune_to_budget().ok();
    assert!(report.is_some());
    if let Some(rep) = report {
        assert!(rep.pruned_node_ids.contains(&n2));
        assert!(!tree.nodes.contains_key(&n2));
        assert!(tree.nodes.contains_key(&n3));
        assert!(tree.nodes.contains_key(&n4));
        assert!(rep.within_budget);
    }

    let audit = tree.audit_health().ok();
    assert!(audit.is_some());
    if let Some(a) = audit {
        assert_eq!(a.orphan_count, 0);
        assert_eq!(a.active_head_id, n4);
        assert_ne!(a.state_fingerprint_fnv1a64, 0);
    }
}

#[test]
fn invalid_operations_and_ordering_are_rejected() {
    let mut tree = UndoHistoryTree::new(sample_config(), "根", 500, 500, 11)
        .ok()
        .unwrap_or_else(|| UndoHistoryTree {
            config: sample_config(),
            root_id: 0,
            current_head_id: 0,
            next_node_id: 1,
            nodes: BTreeMap::new(),
            branches: BTreeMap::new(),
            active_branch: String::new(),
            total_stored_bytes: 0,
            total_raw_bytes: 0,
        });

    let ts_err = tree.commit_edit(EditDomain::Mixer, "倒退时间戳", 100, 200, 1, 2, 1);
    assert!(matches!(
        ts_err,
        Err(UndoTreeError::InvalidTimestampOrder { .. })
    ));

    let zero_delta = tree.commit_edit(EditDomain::Mixer, "空操作", 600, 200, 0, 2, 1);
    assert!(matches!(zero_delta, Err(UndoTreeError::EmptyDeltaSequence)));

    let del_active = tree.delete_branch("main");
    assert!(matches!(
        del_active,
        Err(UndoTreeError::CannotDeleteActiveBranch(_))
    ));

    let unpin_root = tree.pin_node(1, false);
    assert!(matches!(unpin_root, Err(UndoTreeError::CannotPruneRoot)));
}
