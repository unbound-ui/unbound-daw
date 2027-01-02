use super::*;
use std::collections::BTreeMap;

fn make_initial_state() -> BTreeMap<String, Vec<u8>> {
    let mut state = BTreeMap::new();
    state.insert(String::from("master.gain_db"), b"0.0".to_vec());
    state.insert(String::from("track.1.name"), b"LeadSynth".to_vec());
    state.insert(String::from("tempo.bpm"), b"120.0".to_vec());
    state
}

fn commit_single_set(
    tree: &mut UndoHistoryTree,
    label: &str,
    domain: EditDomain,
    group: Option<&str>,
    key: &str,
    val: Vec<u8>,
    ts: u64,
) -> CommitOutcome {
    assert!(
        tree.begin_transaction(label, domain, group.map(String::from), ts)
            .is_ok()
    );
    assert!(tree.stage_set(key, val).is_ok());
    match tree.commit_transaction(ts) {
        Ok(outcome) => outcome,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            unreachable!()
        }
    }
}

#[test]
fn config_validation_rejects_invalid_bounds_in_chinese() {
    let mut cfg = HistoryBudgetConfig::standard_desktop();
    cfg.memory_cap_bytes = 100;
    let err = match cfg.validate() {
        Err(e) => e,
        Ok(()) => {
            assert!(false);
            return;
        }
    };
    assert!(err.to_string().contains("memory_cap_bytes"));
    assert!(err.to_string().contains("内存上限"));

    let mut cfg2 = HistoryBudgetConfig::standard_desktop();
    cfg2.soft_watermark_bps = 500;
    let err2 = match cfg2.validate() {
        Err(e) => e,
        Ok(()) => {
            assert!(false);
            return;
        }
    };
    assert!(err2.to_string().contains("软水位阈值"));

    let mut cfg3 = HistoryBudgetConfig::standard_desktop();
    cfg3.max_nodes = 1;
    assert!(cfg3.validate().is_err());

    let mut cfg4 = HistoryBudgetConfig::standard_desktop();
    cfg4.max_branches = 0;
    assert!(cfg4.validate().is_err());

    let mut cfg5 = HistoryBudgetConfig::standard_desktop();
    cfg5.max_delta_chain_depth = 0;
    assert!(cfg5.validate().is_err());
}

#[test]
fn compression_codecs_roundtrip_and_selection() {
    let repeated = vec![0x42u8; 512];
    let rle_encoded = compress_bytes(CompressionCodec::Rle, &repeated);
    assert!(rle_encoded.len() < repeated.len() / 10);
    let rle_decoded = match decompress_bytes(CompressionCodec::Rle, &rle_encoded, repeated.len()) {
        Ok(v) => v,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    assert_eq!(rle_decoded, repeated);

    let mut pattern = Vec::new();
    for _ in 0..32 {
        pattern.extend_from_slice(b"TRACK_AUTOMATION_POINT_VALUE_12345;");
    }
    let lz_encoded = compress_bytes(CompressionCodec::Lz77Window, &pattern);
    assert!(lz_encoded.len() < pattern.len() / 4);
    let lz_decoded =
        match decompress_bytes(CompressionCodec::Lz77Window, &lz_encoded, pattern.len()) {
            Ok(v) => v,
            Err(err) => {
                assert_eq!(err.to_string(), "");
                return;
            }
        };
    assert_eq!(lz_decoded, pattern);

    let (best_codec, best_buf) = select_best_codec(&pattern, 16);
    assert_eq!(best_codec, CompressionCodec::Lz77Window);
    assert!(best_buf.len() < pattern.len());

    let escape_heavy = vec![0xffu8, 0x01, 0xff, 0xff, 0xff, 0xff, 0x02];
    let enc_esc = compress_bytes(CompressionCodec::Rle, &escape_heavy);
    let dec_esc = match decompress_bytes(CompressionCodec::Rle, &enc_esc, escape_heavy.len()) {
        Ok(v) => v,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    assert_eq!(dec_esc, escape_heavy);

    let corrupt_rle = decompress_bytes(CompressionCodec::Rle, &[0xff, 0x03], 3);
    assert!(corrupt_rle.is_err());
    if let Err(err) = corrupt_rle {
        assert!(err.to_string().contains("游程"));
    }

    let corrupt_lz = decompress_bytes(CompressionCodec::Lz77Window, &[0x01, 0x05, 0x04], 4);
    assert!(corrupt_lz.is_err());
    if let Err(err) = corrupt_lz {
        assert!(err.to_string().contains("回溯"));
    }
}

#[test]
fn linear_undo_redo_and_transaction_rollback() {
    let cfg = HistoryBudgetConfig::standard_desktop();
    let mut tree = match UndoHistoryTree::new(cfg, make_initial_state(), 1000) {
        Ok(t) => t,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };

    assert!(tree.undo(1).is_err());
    assert!(tree.redo(1).is_err());

    let o1 = commit_single_set(
        &mut tree,
        "调整主轨增益",
        EditDomain::Mixer,
        None,
        "master.gain_db",
        b"-3.0".to_vec(),
        1100,
    );
    assert_eq!(o1.node_id, NodeId(1));
    assert!(!o1.created_new_branch);

    assert!(
        tree.begin_transaction("待回滚操作", EditDomain::Midi, None, 1150)
            .is_ok()
    );
    assert!(tree.stage_set("midi.note.1", b"C4".to_vec()).is_ok());
    assert!(tree.rollback_transaction().is_ok());
    assert!(!tree.live_state().contains_key("midi.note.1"));

    let o2 = commit_single_set(
        &mut tree,
        "修改工程速度",
        EditDomain::TempoMarker,
        None,
        "tempo.bpm",
        b"128.0".to_vec(),
        1200,
    );
    assert_eq!(o2.node_id, NodeId(2));
    assert_eq!(
        tree.live_state().get("tempo.bpm").map(Vec::as_slice),
        Some(b"128.0".as_slice())
    );

    let nav_u1 = match tree.undo(1) {
        Ok(n) => n,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    assert_eq!(nav_u1.to_node, NodeId(1));
    assert_eq!(
        tree.live_state().get("tempo.bpm").map(Vec::as_slice),
        Some(b"120.0".as_slice())
    );

    let nav_u2 = match tree.undo(1) {
        Ok(n) => n,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    assert_eq!(nav_u2.to_node, NodeId(0));
    assert_eq!(
        tree.live_state().get("master.gain_db").map(Vec::as_slice),
        Some(b"0.0".as_slice())
    );

    let nav_r = match tree.redo(2) {
        Ok(n) => n,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    assert_eq!(nav_r.to_node, NodeId(2));
    assert_eq!(
        tree.live_state().get("tempo.bpm").map(Vec::as_slice),
        Some(b"128.0".as_slice())
    );
    assert!(tree.verify_tree_integrity().is_ok());
}

#[test]
fn transaction_coalescing_within_window_and_cancel_noop() {
    let mut cfg = HistoryBudgetConfig::standard_desktop();
    cfg.coalesce_window_ms = 500;
    cfg.max_coalesce_ops = 3;
    let mut tree = match UndoHistoryTree::new(cfg, make_initial_state(), 1000) {
        Ok(t) => t,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };

    let c1 = commit_single_set(
        &mut tree,
        "推子微调1",
        EditDomain::Mixer,
        Some("fader.master"),
        "master.gain_db",
        b"-1.0".to_vec(),
        1100,
    );
    assert!(!c1.coalesced);

    let c2 = commit_single_set(
        &mut tree,
        "推子微调2",
        EditDomain::Mixer,
        Some("fader.master"),
        "master.gain_db",
        b"-2.5".to_vec(),
        1300,
    );
    assert!(c2.coalesced);
    assert_eq!(c2.node_id, c1.node_id);

    let c3 = commit_single_set(
        &mut tree,
        "推子微调3",
        EditDomain::Mixer,
        Some("fader.master"),
        "master.gain_db",
        b"-4.0".to_vec(),
        1500,
    );
    assert!(c3.coalesced);
    assert_eq!(c3.node_id, c1.node_id);

    let c4 = commit_single_set(
        &mut tree,
        "推子微调超次",
        EditDomain::Mixer,
        Some("fader.master"),
        "master.gain_db",
        b"-5.0".to_vec(),
        1600,
    );
    assert!(!c4.coalesced);
    assert_ne!(c4.node_id, c1.node_id);

    let c5 = commit_single_set(
        &mut tree,
        "推子微调超时",
        EditDomain::Mixer,
        Some("fader.master"),
        "master.gain_db",
        b"-6.0".to_vec(),
        2500,
    );
    assert!(!c5.coalesced);

    assert!(tree.undo(3).is_ok());
    assert_eq!(
        tree.live_state().get("master.gain_db").map(Vec::as_slice),
        Some(b"0.0".as_slice())
    );
    assert!(tree.verify_tree_integrity().is_ok());
}

#[test]
fn dag_branching_lca_checkout_and_branch_switching() {
    let cfg = HistoryBudgetConfig::standard_desktop();
    let mut tree = match UndoHistoryTree::new(cfg, make_initial_state(), 1000) {
        Ok(t) => t,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };

    let n1 = commit_single_set(
        &mut tree,
        "主分支步1",
        EditDomain::Timeline,
        None,
        "clip.1",
        b"verse_a".to_vec(),
        1100,
    );
    let n2 = commit_single_set(
        &mut tree,
        "主分支步2",
        EditDomain::Timeline,
        None,
        "clip.2",
        b"chorus_a".to_vec(),
        1200,
    );

    assert!(tree.undo(1).is_ok());
    assert_eq!(tree.current_node_id(), n1.node_id);

    let b1_n3 = commit_single_set(
        &mut tree,
        "备选编排步1",
        EditDomain::Timeline,
        None,
        "clip.2",
        b"chorus_b".to_vec(),
        1300,
    );
    assert!(b1_n3.created_new_branch);
    assert_eq!(b1_n3.branch_id, BranchId(1));

    let b1_n4 = commit_single_set(
        &mut tree,
        "备选编排步2",
        EditDomain::Automation,
        None,
        "auto.filter",
        b"open".to_vec(),
        1400,
    );
    assert!(!b1_n4.created_new_branch);
    assert_eq!(b1_n4.branch_id, BranchId(1));

    let lca = match tree.find_lca(n2.node_id, b1_n4.node_id) {
        Ok(id) => id,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    assert_eq!(lca, n1.node_id);

    let sw = match tree.switch_branch(BranchId(0)) {
        Ok(r) => r,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    assert_eq!(sw.to_node, n2.node_id);
    assert_eq!(
        tree.live_state().get("clip.2").map(Vec::as_slice),
        Some(b"chorus_a".as_slice())
    );
    assert!(!tree.live_state().contains_key("auto.filter"));

    assert!(tree.undo(1).is_ok());
    let redo_alt = match tree.redo_via_child(b1_n3.node_id) {
        Ok(r) => r,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    assert_eq!(redo_alt.to_node, b1_n3.node_id);
    assert_eq!(
        tree.live_state().get("clip.2").map(Vec::as_slice),
        Some(b"chorus_b".as_slice())
    );
    assert!(tree.verify_tree_integrity().is_ok());
}

#[test]
fn keyframe_promotion_bounds_delta_chain_depth() {
    let mut cfg = HistoryBudgetConfig::standard_desktop();
    cfg.max_delta_chain_depth = 3;
    let mut tree = match UndoHistoryTree::new(cfg, make_initial_state(), 1000) {
        Ok(t) => t,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };

    let o1 = commit_single_set(
        &mut tree,
        "步1",
        EditDomain::Midi,
        None,
        "k1",
        b"v1".to_vec(),
        1010,
    );
    assert!(!o1.promoted_to_keyframe);
    let o2 = commit_single_set(
        &mut tree,
        "步2",
        EditDomain::Midi,
        None,
        "k2",
        b"v2".to_vec(),
        1020,
    );
    assert!(!o2.promoted_to_keyframe);
    let o3 = commit_single_set(
        &mut tree,
        "步3触发关键帧",
        EditDomain::Midi,
        None,
        "k3",
        b"v3".to_vec(),
        1030,
    );
    assert!(o3.promoted_to_keyframe);

    let node3 = match tree.node(o3.node_id) {
        Some(n) => n,
        None => {
            assert!(false);
            return;
        }
    };
    assert!(node3.payload.is_keyframe());
    assert_eq!(node3.delta_depth_from_keyframe, 0);

    assert!(tree.promote_node_to_keyframe(o2.node_id).is_ok());
    let stats = tree.memory_stats();
    assert!(stats.keyframe_count >= 3);
    assert!(tree.verify_tree_integrity().is_ok());
}

#[test]
fn soft_watermark_triggers_compression_before_eviction() {
    let mut cfg = HistoryBudgetConfig::standard_desktop();
    cfg.memory_cap_bytes = 2400;
    cfg.soft_watermark_bps = 5000;
    cfg.min_compression_gain_bytes = 16;
    let mut tree = match UndoHistoryTree::new(cfg, make_initial_state(), 1000) {
        Ok(t) => t,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };

    let compressible_blob = vec![0x7au8; 1024];
    let outcome = commit_single_set(
        &mut tree,
        "写入插件状态块",
        EditDomain::PluginState,
        None,
        "plugin.reverb.preset",
        compressible_blob.clone(),
        1100,
    );
    assert!(outcome.prune_report.compressed_nodes >= 1);
    assert!(outcome.prune_report.bytes_saved_by_compression > 500);
    assert_eq!(outcome.prune_report.evicted_nodes, 0);
    assert!(outcome.prune_report.budget_satisfied);

    let restored = match tree.materialize_state(outcome.node_id) {
        Ok(s) => s,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    assert_eq!(
        restored.get("plugin.reverb.preset"),
        Some(&compressible_blob)
    );
    assert!(tree.verify_tree_integrity().is_ok());
}

#[test]
fn lru_memory_cap_evicts_non_active_branch_and_protects_checkpoints() {
    let mut cfg = HistoryBudgetConfig::standard_desktop();
    cfg.memory_cap_bytes = 2000;
    cfg.soft_watermark_bps = 9000;
    cfg.min_compression_gain_bytes = 64;
    cfg.eviction_policy = EvictionPolicy::LruNonActiveBranchFirst;

    let mut tree = match UndoHistoryTree::new(cfg, make_initial_state(), 1000) {
        Ok(t) => t,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };

    let base = commit_single_set(
        &mut tree,
        "基础编排",
        EditDomain::Timeline,
        None,
        "base.key",
        b"base_val".to_vec(),
        1100,
    );

    let mut pseudo_random_a = Vec::with_capacity(420);
    let mut seed_a = 0x1234_5678_9abc_def0u64;
    for _ in 0..420 {
        seed_a = seed_a
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        pseudo_random_a.push((seed_a >> 33) as u8);
    }
    let old_branch_leaf = commit_single_set(
        &mut tree,
        "主分支旧末端",
        EditDomain::PluginState,
        None,
        "blob.a",
        pseudo_random_a,
        1200,
    );
    assert!(tree.set_branch_protected(BranchId(0), false).is_ok());

    assert!(tree.undo(1).is_ok());
    let pinned_leaf = commit_single_set(
        &mut tree,
        "固定检查点分支",
        EditDomain::PluginState,
        None,
        "blob.pinned",
        b"pinned_state_data".to_vec(),
        1300,
    );
    let cp_id = match tree.pin_checkpoint(pinned_leaf.node_id, "母带前定稿", 1310) {
        Ok(id) => id,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };

    assert!(tree.checkout_node(base.node_id).is_ok());
    let mut pseudo_random_b = Vec::with_capacity(1100);
    let mut seed_b = 0xfedc_ba98_7654_3210u64;
    for _ in 0..1100 {
        seed_b = seed_b
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        pseudo_random_b.push((seed_b >> 33) as u8);
    }
    let active_leaf = commit_single_set(
        &mut tree,
        "当前活跃大负载分支",
        EditDomain::PluginState,
        None,
        "blob.active",
        pseudo_random_b,
        1400,
    );

    assert!(tree.node(active_leaf.node_id).is_some());
    assert!(tree.node(pinned_leaf.node_id).is_some());
    assert!(tree.node(old_branch_leaf.node_id).is_none());
    assert!(active_leaf.prune_report.evicted_nodes >= 1);

    let unpin_report = match tree.unpin_checkpoint(cp_id) {
        Ok(r) => r,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    assert!(unpin_report.budget_satisfied);
    assert!(tree.verify_tree_integrity().is_ok());
}

#[test]
fn eviction_policies_largest_payload_and_oldest_leaf() {
    let mut cfg = HistoryBudgetConfig::standard_desktop();
    cfg.max_nodes = 4;
    cfg.memory_cap_bytes = 64 * 1024;
    cfg.eviction_policy = EvictionPolicy::LargestPayloadFirst;

    let mut tree = match UndoHistoryTree::new(cfg, make_initial_state(), 1000) {
        Ok(t) => t,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    assert!(tree.set_branch_protected(BranchId(0), false).is_ok());

    let small_leaf = commit_single_set(
        &mut tree,
        "小节点",
        EditDomain::Mixer,
        None,
        "k.small",
        b"1".to_vec(),
        1100,
    );
    assert!(tree.undo(1).is_ok());

    let mut big_bytes = Vec::with_capacity(600);
    for i in 0u16..600 {
        big_bytes.push(((i.wrapping_mul(37) + 11) & 0xff) as u8);
    }
    let big_leaf = commit_single_set(
        &mut tree,
        "大节点",
        EditDomain::PluginState,
        None,
        "k.big",
        big_bytes,
        1200,
    );
    assert!(tree.undo(1).is_ok());

    let _n3 = commit_single_set(
        &mut tree,
        "分支3",
        EditDomain::Mixer,
        None,
        "k.3",
        b"3".to_vec(),
        1300,
    );
    assert!(tree.undo(1).is_ok());

    let n4 = commit_single_set(
        &mut tree,
        "分支4触发节点上限",
        EditDomain::Mixer,
        None,
        "k.4",
        b"4".to_vec(),
        1400,
    );
    assert!(n4.prune_report.evicted_node_ids.contains(&big_leaf.node_id));
    assert!(tree.node(small_leaf.node_id).is_some());
    assert!(tree.verify_tree_integrity().is_ok());
}

#[test]
fn remove_key_and_canonical_report_and_error_guards() {
    let cfg = HistoryBudgetConfig::standard_desktop();
    let mut tree = match UndoHistoryTree::new(cfg, make_initial_state(), 1000) {
        Ok(t) => t,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };

    assert!(
        tree.begin_transaction("删除旧轨道名", EditDomain::ProjectMeta, None, 1100)
            .is_ok()
    );
    assert!(tree.stage_remove("track.1.name").is_ok());
    let del_outcome = match tree.commit_transaction(1100) {
        Ok(o) => o,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    assert!(!tree.live_state().contains_key("track.1.name"));

    assert!(tree.undo(1).is_ok());
    assert_eq!(
        tree.live_state().get("track.1.name").map(Vec::as_slice),
        Some(b"LeadSynth".as_slice())
    );
    assert!(tree.redo(1).is_ok());
    assert!(!tree.live_state().contains_key("track.1.name"));

    assert!(
        tree.pin_checkpoint(del_outcome.node_id, "清理轨道后", 1200)
            .is_ok()
    );

    let ts_err = tree.begin_transaction("倒退时间", EditDomain::Mixer, None, 900);
    assert!(ts_err.is_err());
    if let Err(e) = ts_err {
        assert!(e.to_string().contains("时间戳必须单调非递减"));
    }

    assert!(
        tree.begin_transaction("空事务", EditDomain::Mixer, None, 1250)
            .is_ok()
    );
    let empty_err = tree.commit_transaction(1250);
    assert!(empty_err.is_err());
    if let Err(e) = empty_err {
        assert!(e.to_string().contains("拒绝写入空历史节点"));
    }

    let report = tree.to_canonical_report();
    assert!(report.contains("撤销重做历史分支树与内存配额报告"));
    assert!(report.contains("清理轨道后"));

    let integrity = match tree.verify_tree_integrity() {
        Ok(r) => r,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    assert_eq!(integrity.verified_nodes, 2);
    assert_eq!(integrity.verified_checkpoints, 1);
    assert!(integrity.budget_satisfied);
}

#[test]
fn oldest_leaf_and_strict_depth_eviction_policies() {
    let mut cfg = HistoryBudgetConfig::standard_desktop();
    cfg.max_nodes = 4;
    cfg.memory_cap_bytes = 64 * 1024;
    cfg.eviction_policy = EvictionPolicy::OldestLeafFirst;

    let mut tree = match UndoHistoryTree::new(cfg, make_initial_state(), 1000) {
        Ok(t) => t,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    assert!(tree.set_branch_protected(BranchId(0), false).is_ok());

    let oldest = commit_single_set(
        &mut tree,
        "最早分支",
        EditDomain::Mixer,
        None,
        "k.old",
        b"old".to_vec(),
        1050,
    );
    assert!(tree.undo(1).is_ok());

    let mid = commit_single_set(
        &mut tree,
        "较新分支",
        EditDomain::Mixer,
        None,
        "k.mid",
        b"mid".to_vec(),
        1150,
    );
    assert!(tree.undo(1).is_ok());

    let _third = commit_single_set(
        &mut tree,
        "第三分支",
        EditDomain::Mixer,
        None,
        "k.third",
        b"third".to_vec(),
        1250,
    );
    assert!(tree.undo(1).is_ok());

    let fourth = commit_single_set(
        &mut tree,
        "第四分支触发淘汰",
        EditDomain::Mixer,
        None,
        "k.fourth",
        b"fourth".to_vec(),
        1350,
    );
    assert!(
        fourth
            .prune_report
            .evicted_node_ids
            .contains(&oldest.node_id)
    );
    assert!(tree.node(mid.node_id).is_some());
    assert!(tree.verify_tree_integrity().is_ok());

    let mut cfg_depth = HistoryBudgetConfig::standard_desktop();
    cfg_depth.max_nodes = 5;
    cfg_depth.memory_cap_bytes = 64 * 1024;
    cfg_depth.eviction_policy = EvictionPolicy::StrictDepthBeforeBranch;

    let mut dtree = match UndoHistoryTree::new(cfg_depth, make_initial_state(), 2000) {
        Ok(t) => t,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    assert!(dtree.set_branch_protected(BranchId(0), false).is_ok());

    let _d1 = commit_single_set(
        &mut dtree,
        "深1",
        EditDomain::Midi,
        None,
        "d1",
        b"1".to_vec(),
        2100,
    );
    let _d2 = commit_single_set(
        &mut dtree,
        "深2",
        EditDomain::Midi,
        None,
        "d2",
        b"2".to_vec(),
        2200,
    );
    let deep_leaf = commit_single_set(
        &mut dtree,
        "深3",
        EditDomain::Midi,
        None,
        "d3",
        b"3".to_vec(),
        2300,
    );

    assert!(dtree.checkout_node(NodeId(0)).is_ok());
    let shallow = commit_single_set(
        &mut dtree,
        "浅1",
        EditDomain::Midi,
        None,
        "s1",
        b"s".to_vec(),
        2400,
    );
    assert!(dtree.checkout_node(NodeId(0)).is_ok());
    let trigger = commit_single_set(
        &mut dtree,
        "浅2",
        EditDomain::Midi,
        None,
        "s2",
        b"t".to_vec(),
        2500,
    );
    assert!(
        trigger
            .prune_report
            .evicted_node_ids
            .contains(&deep_leaf.node_id)
    );
    assert!(dtree.node(shallow.node_id).is_some());
    assert!(dtree.verify_tree_integrity().is_ok());
}

#[test]
fn serialization_corruption_and_delta_precondition_checks() {
    let bad_snap = decode_state_snapshot(b"BAD!");
    assert!(bad_snap.is_err());
    if let Err(err) = bad_snap {
        assert!(err.to_string().contains("快照头部魔数无效"));
    }

    let bad_delta = decode_state_delta(b"BAD!");
    assert!(bad_delta.is_err());
    if let Err(err) = bad_delta {
        assert!(err.to_string().contains("差分载荷头部魔数无效"));
    }

    let delta = StateDelta::new(vec![StateOp::Set {
        key: String::from("tempo.bpm"),
        before: Some(b"999.0".to_vec()),
        after: b"140.0".to_vec(),
    }]);
    let mut st = make_initial_state();
    let fwd_err = delta.apply_forward(&mut st);
    assert!(fwd_err.is_err());
    if let Err(err) = fwd_err {
        assert!(err.to_string().contains("前置期望值不一致"));
    }
    assert_eq!(
        st.get("tempo.bpm").map(Vec::as_slice),
        Some(b"120.0".as_slice())
    );
}
