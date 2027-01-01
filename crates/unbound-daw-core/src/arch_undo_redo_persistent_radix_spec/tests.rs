use super::{
    CoalescePolicy, CommitMetadata, DiffChangeKind, EditOp, EntityDomain, ErrorCategory,
    MemoryBudgetConfig, PersistentRadixUndoEngine, RadixUndoConfig, RadixUndoError, RedoStrategy,
    SnapshotKey, SnapshotValue, VersionId, WatermarkLevel,
};

fn make_key(domain: EntityDomain, path: &str) -> SnapshotKey {
    match SnapshotKey::new(domain, path) {
        Ok(key) => key,
        Err(err) => {
            assert!(false, "构造测试键失败：{}", err);
            SnapshotKey {
                domain,
                path: String::from("fallback"),
            }
        }
    }
}

fn make_meta(label: &str, domain: EntityDomain, group: Option<&str>, ts: u64) -> CommitMetadata {
    CommitMetadata {
        label: String::from(label),
        domain,
        coalesce_group: group.map(String::from),
        timestamp_ms: ts,
    }
}

fn new_default_engine() -> PersistentRadixUndoEngine {
    match PersistentRadixUndoEngine::new(RadixUndoConfig::default_config(), 1_000) {
        Ok(engine) => engine,
        Err(err) => {
            assert!(false, "初始化引擎失败：{}", err);
            loop {}
        }
    }
}

#[test]
fn radix_tree_crud_prefix_split_collapse_and_order_independent_hash() {
    let mut engine_a = new_default_engine();
    let mut engine_b = new_default_engine();

    assert_eq!(EntityDomain::Track.label_zh(), "轨道");
    assert_eq!(EntityDomain::Clip.label_zh(), "片段");
    assert_eq!(EntityDomain::Automation.label_zh(), "自动化");
    assert_eq!(EntityDomain::Mixer.label_zh(), "混音器");
    assert_eq!(EntityDomain::Plugin.label_zh(), "插件");
    assert_eq!(EntityDomain::Transport.label_zh(), "走带");
    assert_eq!(EntityDomain::Marker.label_zh(), "标记");
    assert_eq!(EntityDomain::ProjectMeta.label_zh(), "工程元信息");
    assert!(engine_a.config().enforce_monotonic_timestamps);

    let k1 = make_key(EntityDomain::Track, "track/01/volume");
    let k2 = make_key(EntityDomain::Track, "track/01/pan");
    let k3 = make_key(EntityDomain::Track, "track/01");
    let k4 = make_key(EntityDomain::Clip, "clip/100/gain");

    let ops_a = vec![
        EditOp::Put {
            key: k1.clone(),
            value: SnapshotValue::ScalarI64(-600),
        },
        EditOp::Put {
            key: k2.clone(),
            value: SnapshotValue::ScalarI64(25),
        },
        EditOp::Put {
            key: k3.clone(),
            value: SnapshotValue::Text(String::from("主唱轨")),
        },
        EditOp::Put {
            key: k4.clone(),
            value: SnapshotValue::Bool(true),
        },
    ];
    let ops_b = vec![
        EditOp::Put {
            key: k4.clone(),
            value: SnapshotValue::Bool(true),
        },
        EditOp::Put {
            key: k3.clone(),
            value: SnapshotValue::Text(String::from("主唱轨")),
        },
        EditOp::Put {
            key: k2.clone(),
            value: SnapshotValue::ScalarI64(25),
        },
        EditOp::Put {
            key: k1.clone(),
            value: SnapshotValue::ScalarI64(-600),
        },
    ];

    let out_a = engine_a.commit_ops(
        &ops_a,
        make_meta("写入序列A", EntityDomain::Track, None, 1_100),
    );
    let out_b = engine_b.commit_ops(
        &ops_b,
        make_meta("写入序列B", EntityDomain::Track, None, 1_100),
    );
    assert!(out_a.is_ok());
    assert!(out_b.is_ok());
    if let (Ok(ra), Ok(rb)) = (out_a, out_b) {
        assert_eq!(ra.root_hash, rb.root_hash);
    }

    assert_eq!(
        engine_a.get_active(&k1),
        Ok(Some(SnapshotValue::ScalarI64(-600)))
    );
    assert_eq!(
        engine_a.get_active(&k3),
        Ok(Some(SnapshotValue::Text(String::from("主唱轨"))))
    );

    let rm_res = engine_a.commit_ops(
        &[
            EditOp::Remove { key: k2.clone() },
            EditOp::Remove { key: k3.clone() },
        ],
        make_meta("删除并触发路径压缩", EntityDomain::Track, None, 1_200),
    );
    assert!(rm_res.is_ok());
    assert_eq!(engine_a.get_active(&k2), Ok(None));
    assert_eq!(engine_a.get_active(&k3), Ok(None));
    assert_eq!(
        engine_a.get_active(&k1),
        Ok(Some(SnapshotValue::ScalarI64(-600)))
    );
    assert!(engine_a.audit_integrity().is_ok());
}

#[test]
fn structural_sharing_ref_counting_and_deduplication_stats() {
    let mut engine = new_default_engine();
    let mut initial_ops = Vec::new();
    for idx in 0..24u32 {
        let key = make_key(
            EntityDomain::Automation,
            &format!("auto/track01/point/{:03}", idx),
        );
        initial_ops.push(EditOp::Put {
            key,
            value: SnapshotValue::Bytes(vec![idx as u8; 64]),
        });
    }
    let first = engine.commit_ops(
        &initial_ops,
        make_meta("批量初始化自动化点", EntityDomain::Automation, None, 1_100),
    );
    assert!(first.is_ok());

    for step in 1..=6u32 {
        let key = make_key(EntityDomain::Automation, "auto/track01/point/000");
        let res = engine.commit_ops(
            &[EditOp::Put {
                key,
                value: SnapshotValue::Bytes(vec![step as u8; 64]),
            }],
            make_meta(
                "单点微调",
                EntityDomain::Automation,
                None,
                2_000 + u64::from(step) * 1_000,
            ),
        );
        assert!(res.is_ok());
    }

    let stats = engine.sharing_stats();
    assert!(stats.is_ok());
    if let Ok(s) = stats {
        assert!(s.shared_nodes > 0);
        assert!(s.max_ref_count >= 2);
        assert!(s.total_physical_bytes < s.total_logical_bytes);
        assert!(s.deduplication_ratio_bps > 0);
        assert_eq!(s.oldest_node_timestamp_ms, Some(1_100));
    }
    assert!(engine.audit_integrity().is_ok());
}

#[test]
fn undo_redo_branching_dag_and_redo_strategies() {
    let mut config = RadixUndoConfig::default_config();
    config.coalesce_policy = CoalescePolicy::Never;
    config.redo_strategy = RedoStrategy::StrictSingleChild;

    let mut engine = match PersistentRadixUndoEngine::new(config, 1_000) {
        Ok(e) => e,
        Err(err) => {
            assert!(false, "初始化失败：{}", err);
            return;
        }
    };

    let root_undo = engine.undo();
    assert!(matches!(
        root_undo,
        Err(RadixUndoError::CannotUndoAtRoot { .. })
    ));
    if let Err(err) = root_undo {
        assert_eq!(err.category(), ErrorCategory::HistoryNavigation);
        assert!(err.is_recoverable());
        assert!(err.to_string().contains("初始根版本"));
    }

    let k = make_key(EntityDomain::Mixer, "bus/master/fader");
    let v2 = engine.commit_ops(
        &[EditOp::Put {
            key: k.clone(),
            value: SnapshotValue::ScalarI64(10),
        }],
        make_meta("推子设为10", EntityDomain::Mixer, None, 1_100),
    );
    assert!(v2.is_ok());
    let v2_id = match v2 {
        Ok(out) => out.version_id,
        Err(_) => VersionId(0),
    };

    let v3 = engine.commit_ops(
        &[EditOp::Put {
            key: k.clone(),
            value: SnapshotValue::ScalarI64(20),
        }],
        make_meta("推子设为20", EntityDomain::Mixer, None, 1_200),
    );
    assert!(v3.is_ok());
    let v3_id = match v3 {
        Ok(out) => out.version_id,
        Err(_) => VersionId(0),
    };

    assert_eq!(engine.undo(), Ok(v2_id));
    assert_eq!(engine.active_version_id(), v2_id);
    assert_eq!(
        engine.get_active(&k),
        Ok(Some(SnapshotValue::ScalarI64(10)))
    );

    let v4 = engine.commit_ops(
        &[EditOp::Put {
            key: k.clone(),
            value: SnapshotValue::ScalarI64(30),
        }],
        make_meta("分叉设为30", EntityDomain::Mixer, None, 1_300),
    );
    assert!(v4.is_ok());
    if let Ok(ref out) = v4 {
        assert!(out.branched_from_history);
    }
    let v4_id = match v4 {
        Ok(out) => out.version_id,
        Err(_) => VersionId(0),
    };

    assert!(engine.undo().is_ok());
    let ambiguous = engine.redo();
    assert!(matches!(
        ambiguous,
        Err(RadixUndoError::AmbiguousRedoBranch { child_count: 2, .. })
    ));

    assert_eq!(engine.redo_branch(v3_id), Ok(v3_id));
    assert_eq!(
        engine.get_active(&k),
        Ok(Some(SnapshotValue::ScalarI64(20)))
    );
    assert_eq!(engine.undo_steps(2), Ok(VersionId(1)));

    let lca = engine.lowest_common_ancestor(v3_id, v4_id);
    assert_eq!(lca, Ok(Some(v2_id)));
    assert!(engine.audit_integrity().is_ok());
}

#[test]
fn transaction_coalescing_window_pin_protection_and_explicit_tx() {
    let mut engine = new_default_engine();
    let k = make_key(EntityDomain::Mixer, "track/01/fader");

    let first = engine.commit_ops(
        &[EditOp::Put {
            key: k.clone(),
            value: SnapshotValue::ScalarI64(100),
        }],
        make_meta("拖动推子1", EntityDomain::Mixer, Some("fader-drag"), 2_000),
    );
    assert!(first.is_ok());
    let first_id = match first {
        Ok(out) => {
            assert!(!out.coalesced);
            out.version_id
        }
        Err(_) => VersionId(0),
    };

    let second = engine.commit_ops(
        &[EditOp::Put {
            key: k.clone(),
            value: SnapshotValue::ScalarI64(110),
        }],
        make_meta("拖动推子2", EntityDomain::Mixer, Some("fader-drag"), 2_200),
    );
    assert!(second.is_ok());
    if let Ok(out) = second {
        assert!(out.coalesced);
        assert_eq!(out.version_id, first_id);
    }

    if let Ok(node) = engine.version_node(first_id) {
        assert_eq!(node.coalesced_count, 1);
    }

    let outside_window = engine.commit_ops(
        &[EditOp::Put {
            key: k.clone(),
            value: SnapshotValue::ScalarI64(120),
        }],
        make_meta("超时后拖动", EntityDomain::Mixer, Some("fader-drag"), 3_500),
    );
    assert!(outside_window.is_ok());
    let third_id = match outside_window {
        Ok(out) => {
            assert!(!out.coalesced);
            assert_ne!(out.version_id, first_id);
            out.version_id
        }
        Err(_) => VersionId(0),
    };

    assert!(engine.set_version_pinned(third_id, true).is_ok());
    let after_pin = engine.commit_ops(
        &[EditOp::Put {
            key: k.clone(),
            value: SnapshotValue::ScalarI64(125),
        }],
        make_meta(
            "钉选后禁止合并",
            EntityDomain::Mixer,
            Some("fader-drag"),
            3_600,
        ),
    );
    assert!(after_pin.is_ok());
    if let Ok(out) = after_pin {
        assert!(!out.coalesced);
    }

    let tx_id =
        engine.begin_transaction(make_meta("事务回滚测试", EntityDomain::Plugin, None, 4_000));
    assert!(tx_id.is_ok());
    assert!(
        engine
            .stage_op(EditOp::Put {
                key: k.clone(),
                value: SnapshotValue::ScalarI64(999),
            })
            .is_ok()
    );
    assert_eq!(engine.rollback_transaction(), Ok(1));
    assert_eq!(
        engine.get_active(&k),
        Ok(Some(SnapshotValue::ScalarI64(125)))
    );

    assert!(
        engine
            .begin_transaction(make_meta("事务正式提交", EntityDomain::Plugin, None, 4_100))
            .is_ok()
    );
    assert_eq!(
        engine.stage_op(EditOp::Put {
            key: k.clone(),
            value: SnapshotValue::ScalarI64(130),
        }),
        Ok(1)
    );
    assert!(engine.commit_transaction().is_ok());
    assert_eq!(
        engine.get_active(&k),
        Ok(Some(SnapshotValue::ScalarI64(130)))
    );
    assert!(engine.audit_integrity().is_ok());
}

#[test]
fn time_travel_checkout_named_branches_and_diff_pruning() {
    let mut engine = new_default_engine();
    let k_shared_a = make_key(EntityDomain::Track, "track/a/name");
    let k_shared_b = make_key(EntityDomain::Track, "track/b/name");
    let k_shared_clip = make_key(EntityDomain::Clip, "clip/01/name");
    let k_tempo = make_key(EntityDomain::Transport, "transport/bpm");

    let v2 = engine.commit_ops(
        &[
            EditOp::Put {
                key: k_shared_a.clone(),
                value: SnapshotValue::Text(String::from("鼓组")),
            },
            EditOp::Put {
                key: k_shared_b.clone(),
                value: SnapshotValue::Text(String::from("贝斯")),
            },
            EditOp::Put {
                key: k_shared_clip.clone(),
                value: SnapshotValue::Text(String::from("主旋律片段")),
            },
            EditOp::Put {
                key: k_tempo.clone(),
                value: SnapshotValue::ScalarI64(120),
            },
        ],
        make_meta("基础编曲", EntityDomain::Track, None, 1_100),
    );
    let v2_id = match v2 {
        Ok(o) => o.version_id,
        Err(_) => VersionId(0),
    };

    assert!(engine.create_branch("mix-alt", v2_id, 1_150).is_ok());
    assert_eq!(engine.list_branches().len(), 2);
    assert_eq!(engine.switch_branch("mix-alt"), Ok(v2_id));
    assert_eq!(engine.active_branch_name(), "mix-alt");

    let k_marker = make_key(EntityDomain::Marker, "marker/chorus");
    let v3 = engine.commit_ops(
        &[
            EditOp::Put {
                key: k_tempo.clone(),
                value: SnapshotValue::ScalarI64(128),
            },
            EditOp::Put {
                key: k_marker.clone(),
                value: SnapshotValue::ScalarI64(48_000),
            },
            EditOp::Remove {
                key: k_shared_b.clone(),
            },
        ],
        make_meta("副歌加速与标记", EntityDomain::Transport, None, 1_200),
    );
    let v3_id = match v3 {
        Ok(o) => o.version_id,
        Err(_) => VersionId(0),
    };

    let diff = engine.diff_versions(v2_id, v3_id);
    assert!(diff.is_ok());
    if let Ok(summary) = diff {
        assert_eq!(summary.added_count, 1);
        assert_eq!(summary.modified_count, 1);
        assert_eq!(summary.removed_count, 1);
        assert!(summary.unchanged_shared_nodes >= 1);
        assert_eq!(
            summary.domain_breakdown.get(&EntityDomain::Transport),
            Some(&1)
        );
        assert_eq!(
            summary.domain_breakdown.get(&EntityDomain::Marker),
            Some(&1)
        );
        assert_eq!(summary.domain_breakdown.get(&EntityDomain::Track), Some(&1));
        assert!(
            summary
                .entries
                .iter()
                .any(|e| e.key == k_marker && e.kind == DiffChangeKind::Added)
        );
    }

    assert_eq!(engine.checkout_version(v2_id), Ok(v2_id));
    let snapshot_v3 = engine.inspect_version(v3_id);
    assert!(snapshot_v3.is_ok());
    if let Ok(map) = snapshot_v3 {
        assert_eq!(map.get(&k_tempo), Some(&SnapshotValue::ScalarI64(128)));
        assert_eq!(map.get(&k_shared_b), None);
    }

    assert!(matches!(
        engine.delete_branch("mix-alt"),
        Err(RadixUndoError::CannotDeleteActiveBranch { .. })
    ));
    assert_eq!(engine.switch_branch("main"), Ok(v2_id));
    assert!(engine.delete_branch("mix-alt").is_ok());
    assert!(engine.audit_integrity().is_ok());
}

#[test]
fn memory_budget_gc_watermarks_and_hard_limit_enforcement() {
    let config = RadixUndoConfig {
        budget: MemoryBudgetConfig {
            high_watermark_bytes: 1_500,
            low_watermark_bytes: 900,
            hard_limit_bytes: 4_096,
            min_retained_ancestors: 1,
            auto_gc_on_commit: true,
        },
        coalesce_policy: CoalescePolicy::Never,
        redo_strategy: RedoStrategy::PreferredChild,
        enforce_monotonic_timestamps: true,
    };
    let mut engine = match PersistentRadixUndoEngine::new(config, 1_000) {
        Ok(e) => e,
        Err(err) => {
            assert!(false, "初始化预算引擎失败：{}", err);
            return;
        }
    };

    let mut gc_triggered_count = 0usize;
    let mut pinned_id = VersionId(1);
    for idx in 1..=8u64 {
        let key = make_key(EntityDomain::Plugin, &format!("plugin/slot/{:02}", idx));
        let res = engine.commit_ops(
            &[EditOp::Put {
                key,
                value: SnapshotValue::Bytes(vec![idx as u8; 256]),
            }],
            make_meta("写入插件块", EntityDomain::Plugin, None, 1_000 + idx * 100),
        );
        assert!(res.is_ok());
        if let Ok(out) = res {
            if idx == 2 {
                pinned_id = out.version_id;
                assert!(engine.set_version_pinned(pinned_id, true).is_ok());
            }
            if let Some(report) = out.gc_report {
                if report.triggered && !report.pruned_versions.is_empty() {
                    gc_triggered_count += 1;
                }
            }
        }
    }

    assert!(gc_triggered_count >= 1);
    assert!(engine.version_node(pinned_id).is_ok());
    assert!(engine.audit_integrity().is_ok());

    let giant_key = make_key(EntityDomain::Plugin, "plugin/oversize");
    let over_hard = engine.commit_ops(
        &[EditOp::Put {
            key: giant_key,
            value: SnapshotValue::Bytes(vec![7u8; 5_000]),
        }],
        make_meta("触发硬上限", EntityDomain::Plugin, None, 5_000),
    );
    assert!(matches!(
        over_hard,
        Err(RadixUndoError::MemoryBudgetExceeded { .. })
    ));
    assert_eq!(engine.watermark_level(), WatermarkLevel::AtHardLimit);
}

#[test]
fn validation_errors_and_deterministic_replay_fingerprint() {
    assert!(matches!(
        SnapshotKey::new(EntityDomain::Track, ""),
        Err(RadixUndoError::EmptyKey)
    ));
    assert!(matches!(
        SnapshotValue::from_f64(f64::NAN),
        Err(RadixUndoError::InvalidConfig { .. })
    ));

    let mut e1 = new_default_engine();
    let mut e2 = new_default_engine();

    let bad_ts = e1.commit_ops(&[], make_meta("回退时间", EntityDomain::Track, None, 500));
    assert!(matches!(
        bad_ts,
        Err(RadixUndoError::TimestampRegression { .. })
    ));

    let key = make_key(EntityDomain::Clip, "clip/42/offset");
    let v_val = match SnapshotValue::from_f64(-0.0) {
        Ok(v) => v,
        Err(_) => SnapshotValue::ScalarI64(0),
    };
    let ops = vec![EditOp::Put {
        key: key.clone(),
        value: v_val,
    }];
    assert!(
        e1.commit_ops(
            &ops,
            make_meta("零值规范化", EntityDomain::Clip, None, 1_500)
        )
        .is_ok()
    );
    assert!(
        e2.commit_ops(
            &ops,
            make_meta("零值规范化", EntityDomain::Clip, None, 1_500)
        )
        .is_ok()
    );

    let r1 = e1.snapshot_report();
    let r2 = e2.snapshot_report();
    assert!(r1.is_ok());
    assert!(r2.is_ok());
    if let (Ok(s1), Ok(s2)) = (r1, r2) {
        assert_eq!(s1.state_fingerprint, s2.state_fingerprint);
        assert_eq!(s1.active_root_hash, s2.active_root_hash);
        assert!(s1.diagnostic_summary.contains("当前分支"));
    }
}
