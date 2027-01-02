use super::*;

fn desc(id: u64, name: &str, size: u64) -> MediaAssetDescriptor {
    MediaAssetDescriptor {
        asset_id: MediaAssetId(id),
        logical_name: String::from(name),
        kind: MediaAssetKind::AudioWave,
        storage_tier: AssetStorageTier::ProjectPool,
        byte_size: size,
        content_checksum: compute_fnv1a_64(name.as_bytes()),
        created_at_ms: 100,
        is_out_of_pool_link: false,
        is_pinned: false,
    }
}

fn desc_full(
    id: u64,
    name: &str,
    kind: MediaAssetKind,
    tier: AssetStorageTier,
    size: u64,
    out_of_pool: bool,
    pinned: bool,
) -> MediaAssetDescriptor {
    MediaAssetDescriptor {
        kind,
        storage_tier: tier,
        is_out_of_pool_link: out_of_pool,
        is_pinned: pinned,
        ..desc(id, name, size)
    }
}

fn root(id: u64, kind: RootKind, label: &str, depth: Option<u32>, assets: &[u64]) -> RootEntry {
    RootEntry {
        root_id: RootOwnerId(id),
        kind,
        label: String::from(label),
        created_at_ms: 1_000,
        undo_depth: depth,
        snapshot_slot: None,
        is_retained: true,
        referenced_assets: assets.iter().map(|&a| MediaAssetId(a)).collect(),
    }
}

fn ok_or_fail<T, E>(res: Result<T, E>) -> Option<T> {
    assert!(res.is_ok());
    res.ok()
}

fn short_policy(max_bytes: u64, pressure: bool) -> QuarantinePolicy {
    QuarantinePolicy {
        default_grace_period_ms: 1_000,
        scratch_cache_grace_period_ms: 500,
        max_quarantine_bytes: max_bytes,
        max_quarantine_entries: 64,
        allow_pressure_early_eviction: pressure,
    }
}

#[test]
fn ref_graph_tracks_direct_refs_rejects_cycles_and_reconciles_drift() {
    let mut g = MediaRefGraph::new();
    assert!(g.register_asset(desc(1, "vocal_01.wav", 10_000)).is_ok());
    assert!(
        g.register_asset(desc_full(
            2,
            "vocal_01.peak",
            MediaAssetKind::PeakCache,
            AssetStorageTier::ScratchCache,
            512,
            false,
            false,
        ))
        .is_ok()
    );
    assert!(
        g.register_asset(desc(3, "vocal_stretch.wav", 12_000))
            .is_ok()
    );

    let dup = g.register_asset(desc(1, "dup.wav", 100));
    assert!(matches!(
        dup,
        Err(MediaPoolGcError::DuplicateAssetId(MediaAssetId(1)))
    ));

    assert!(
        g.register_root(root(
            10,
            RootKind::ActiveArrangementClip,
            "主唱轨道",
            None,
            &[1]
        ))
        .is_ok()
    );
    assert!(
        g.add_dependency_edge(
            MediaAssetId(1),
            MediaAssetId(2),
            ReferenceEdgeKind::PeakCacheSidecar
        )
        .is_ok()
    );
    assert!(
        g.add_dependency_edge(
            MediaAssetId(2),
            MediaAssetId(3),
            ReferenceEdgeKind::TimeStretchDerived
        )
        .is_ok()
    );

    assert!(matches!(
        g.add_dependency_edge(
            MediaAssetId(1),
            MediaAssetId(1),
            ReferenceEdgeKind::AutoSaveCopy
        ),
        Err(MediaPoolGcError::SelfDependencyForbidden(MediaAssetId(1)))
    ));
    assert!(matches!(
        g.add_dependency_edge(
            MediaAssetId(3),
            MediaAssetId(1),
            ReferenceEdgeKind::CompLaneParent
        ),
        Err(MediaPoolGcError::DependencyCycleDetected(
            MediaAssetId(3),
            MediaAssetId(1)
        ))
    ));

    if let Some(a1) = g.asset(MediaAssetId(1)) {
        assert_eq!(
            (
                a1.direct_ref_count,
                a1.derived_ref_count,
                a1.total_ref_count()
            ),
            (1, 0, 1)
        );
    } else {
        assert!(false);
    }
    if let Some(a2) = g.asset(MediaAssetId(2)) {
        assert_eq!(a2.derived_ref_count, 1);
    } else {
        assert!(false);
    }

    assert!(
        g.inject_refcount_drift_for_audit(MediaAssetId(1), 9, 4)
            .is_ok()
    );
    let drifts = g.reconcile_refcounts();
    assert_eq!(drifts.len(), 1);
    assert_eq!(
        (
            drifts[0].stored_direct,
            drifts[0].actual_direct,
            drifts[0].actual_derived
        ),
        (9, 1, 0)
    );
    assert!(g.reconcile_refcounts().is_empty());
}

#[test]
fn root_reachability_protects_undo_snapshot_sidecar_and_out_of_pool_links() {
    let mut g = MediaRefGraph::new();
    assert!(g.register_asset(desc(1, "active_drum.wav", 8_000)).is_ok());
    assert!(
        g.register_asset(desc_full(
            2,
            "active_drum.peak",
            MediaAssetKind::PeakCache,
            AssetStorageTier::ScratchCache,
            400,
            false,
            false,
        ))
        .is_ok()
    );
    assert!(
        g.register_asset(desc(3, "snapshot_guitar.wav", 6_000))
            .is_ok()
    );
    assert!(
        g.register_asset(desc(4, "undo_in_window.wav", 5_000))
            .is_ok()
    );
    assert!(g.register_asset(desc(5, "undo_expired.wav", 4_000)).is_ok());
    assert!(
        g.register_asset(desc_full(
            6,
            "shared_pack.wav",
            MediaAssetKind::SamplerInstrument,
            AssetStorageTier::SharedLibraryLink,
            20_000,
            true,
            false,
        ))
        .is_ok()
    );
    assert!(
        g.register_asset(desc_full(
            7,
            "pinned_ref.wav",
            MediaAssetKind::AudioWave,
            AssetStorageTier::ProjectPool,
            3_000,
            false,
            true,
        ))
        .is_ok()
    );
    assert!(g.register_asset(desc(8, "true_orphan.wav", 7_500)).is_ok());

    assert!(
        g.add_dependency_edge(
            MediaAssetId(1),
            MediaAssetId(2),
            ReferenceEdgeKind::PeakCacheSidecar
        )
        .is_ok()
    );
    assert!(
        g.register_root(root(
            101,
            RootKind::ActiveArrangementClip,
            "鼓组轨道",
            None,
            &[1]
        ))
        .is_ok()
    );
    assert!(
        g.register_root(root(102, RootKind::SnapshotArchive, "混音快照", None, &[3]))
            .is_ok()
    );
    assert!(
        g.register_root(root(
            103,
            RootKind::UndoStackFrame,
            "近端撤销帧",
            Some(12),
            &[4]
        ))
        .is_ok()
    );
    assert!(
        g.register_root(root(
            104,
            RootKind::UndoStackFrame,
            "超深撤销帧",
            Some(99),
            &[5]
        ))
        .is_ok()
    );

    let cfg = RootReachabilityConfig {
        max_protected_undo_depth: 32,
        ..RootReachabilityConfig::default()
    };
    let audit = run_root_reachability_audit(&g, &cfg, 2_000);
    for id in [1, 2, 3, 4, 6, 7] {
        assert!(audit.reachable_assets.contains(&MediaAssetId(id)));
    }
    assert_eq!(audit.orphan_candidates.len(), 2);
    assert!(audit.orphan_candidates.contains(&MediaAssetId(5)));
    assert!(audit.orphan_candidates.contains(&MediaAssetId(8)));
    assert_eq!(audit.total_orphan_bytes, 11_500);
    assert!(audit.ignored_root_ids.contains(&RootOwnerId(104)));
    assert!(
        audit
            .out_of_pool_protected_assets
            .contains(&MediaAssetId(6))
    );
}

#[test]
fn quarantine_grace_period_pressure_eviction_and_resurrection_flow() {
    let policy = QuarantinePolicy {
        default_grace_period_ms: 10_000,
        scratch_cache_grace_period_ms: 2_000,
        max_quarantine_bytes: 12_000,
        max_quarantine_entries: 10,
        allow_pressure_early_eviction: true,
    };
    let Some(mut coord) = ok_or_fail(MediaPoolGcCoordinator::new(
        RootReachabilityConfig::default(),
        policy,
        PurgeSafetyConfig::default(),
    )) else {
        return;
    };

    assert!(
        coord
            .register_asset(desc_full(
                1,
                "scratch_a.peak",
                MediaAssetKind::PeakCache,
                AssetStorageTier::ScratchCache,
                5_000,
                false,
                false,
            ))
            .is_ok()
    );
    assert!(coord.register_asset(desc(2, "pool_old.wav", 8_000)).is_ok());
    assert!(coord.register_asset(desc(3, "pool_new.wav", 7_000)).is_ok());

    let Some((_audit, admission)) = ok_or_fail(coord.audit_and_quarantine_orphans(1_000)) else {
        return;
    };
    assert_eq!(admission.admitted_assets.len(), 3);
    assert_eq!(admission.total_quarantine_bytes, 20_000);

    let eval_early = coord.quarantine().evaluate_mature_candidates(1_500);
    assert!(eval_early.grace_expired_assets.is_empty());
    assert!(
        eval_early
            .pressure_evicted_assets
            .contains(&MediaAssetId(1))
    );
    assert!(
        eval_early
            .pressure_evicted_assets
            .contains(&MediaAssetId(2))
    );
    assert!(eval_early.still_in_grace_assets.contains(&MediaAssetId(3)));

    assert!(
        coord
            .register_root(root(
                200,
                RootKind::ActiveArrangementClip,
                "重新拖回工程",
                None,
                &[2]
            ))
            .is_ok()
    );
    assert!(coord.quarantine().entry(MediaAssetId(2)).is_none());
    if let Some(a2) = coord.graph().asset(MediaAssetId(2)) {
        assert_eq!(a2.lifecycle, AssetLifecycleState::Active);
    } else {
        assert!(false);
    }

    let eval_later = coord.quarantine().evaluate_mature_candidates(3_500);
    assert_eq!(eval_later.grace_expired_assets, vec![MediaAssetId(1)]);
    assert!(eval_later.pressure_evicted_assets.is_empty());
}

#[test]
fn safe_purge_plan_blocks_during_recording_export_and_detects_toctou() {
    let Some(mut coord) = ok_or_fail(MediaPoolGcCoordinator::new(
        RootReachabilityConfig::default(),
        short_policy(1_000_000, false),
        PurgeSafetyConfig::default(),
    )) else {
        return;
    };
    assert!(
        coord
            .register_asset(desc(10, "orphan_take.wav", 4_096))
            .is_ok()
    );
    assert!(coord.audit_and_quarantine_orphans(1_000).is_ok());

    coord.set_session_flags(true, false, false);
    assert!(matches!(
        coord.build_safe_purge_plan(3_000),
        Err(MediaPoolGcError::PurgeBlockedByActiveSession(_))
    ));
    coord.set_session_flags(false, true, false);
    assert!(matches!(
        coord.build_safe_purge_plan(3_000),
        Err(MediaPoolGcError::PurgeBlockedByActiveSession(_))
    ));
    coord.set_session_flags(false, false, false);

    let Some(plan) = ok_or_fail(coord.build_safe_purge_plan(3_000)) else {
        return;
    };
    assert_eq!(plan.items.len(), 1);
    assert_eq!(plan.status, PurgePlanStatus::Planned);

    assert!(
        coord
            .register_root(root(
                501,
                RootKind::ActiveArrangementClip,
                "并发引用",
                None,
                &[10]
            ))
            .is_ok()
    );
    let exec_err = coord.execute_safe_purge_plan(plan.plan_id, 3_200, &BTreeMap::new());
    assert!(matches!(
        exec_err,
        Err(MediaPoolGcError::ToctouRevisionMismatch(_, _, _))
    ));
    if let Some(stored) = coord.plan(plan.plan_id) {
        assert_eq!(stored.status, PurgePlanStatus::Aborted);
    } else {
        assert!(false);
    }
}

#[test]
fn purge_execution_checksum_io_failure_and_explicit_rollback() {
    let Some(mut coord) = ok_or_fail(MediaPoolGcCoordinator::new(
        RootReachabilityConfig::default(),
        short_policy(1_000_000, false),
        PurgeSafetyConfig::default(),
    )) else {
        return;
    };
    assert!(
        coord
            .register_asset(desc(21, "orphan_a.wav", 5_000))
            .is_ok()
    );
    assert!(
        coord
            .register_asset(desc(22, "orphan_b.wav", 6_000))
            .is_ok()
    );
    assert!(coord.audit_and_quarantine_orphans(1_000).is_ok());

    let Some(plan1) = ok_or_fail(coord.build_safe_purge_plan(2_500)) else {
        return;
    };
    let mut fail_io = BTreeMap::new();
    fail_io.insert(
        MediaAssetId(22),
        StorageDeleteDirective::SimulateIoFailure {
            detail: String::from("目标磁盘只读拒绝删除"),
        },
    );
    let io_err = coord.execute_safe_purge_plan(plan1.plan_id, 2_600, &fail_io);
    assert!(matches!(
        io_err,
        Err(MediaPoolGcError::StorageDeletionFailed(MediaAssetId(22), _))
    ));
    if let Some(a21) = coord.graph().asset(MediaAssetId(21)) {
        assert_eq!(a21.lifecycle, AssetLifecycleState::Quarantined);
    } else {
        assert!(false);
    }

    let Some(plan2) = ok_or_fail(coord.build_safe_purge_plan(3_000)) else {
        return;
    };
    let mut bad_chk = BTreeMap::new();
    bad_chk.insert(
        MediaAssetId(21),
        StorageDeleteDirective::ConfirmDeleted {
            actual_checksum: 0xdead_beef,
        },
    );
    assert!(matches!(
        coord.execute_safe_purge_plan(plan2.plan_id, 3_100, &bad_chk),
        Err(MediaPoolGcError::ChecksumVerificationFailed(
            MediaAssetId(21),
            _,
            _
        ))
    ));

    let Some(plan3) = ok_or_fail(coord.build_safe_purge_plan(3_500)) else {
        return;
    };
    let Some(outcome) =
        ok_or_fail(coord.execute_safe_purge_plan(plan3.plan_id, 3_600, &BTreeMap::new()))
    else {
        return;
    };
    assert_eq!(
        (outcome.purged_assets.len(), outcome.reclaimed_bytes),
        (2, 11_000)
    );
    let Some(token) = outcome.rollback_token else {
        assert!(false);
        return;
    };
    assert_eq!(coord.health_summary().purged_assets, 2);

    let Some(restored) = ok_or_fail(coord.rollback_purge(token)) else {
        return;
    };
    assert_eq!(restored.len(), 2);
    assert!(matches!(
        coord.rollback_purge(token),
        Err(MediaPoolGcError::RollbackAlreadyApplied(_))
    ));
    let summary = coord.health_summary();
    assert_eq!(
        (
            summary.purged_assets,
            summary.quarantined_assets,
            summary.total_reclaimed_bytes
        ),
        (0, 2, 0)
    );
}

#[test]
fn dry_run_mode_clock_guard_corrupted_snapshot_and_chinese_errors() {
    let safety = PurgeSafetyConfig {
        dry_run_only: true,
        ..PurgeSafetyConfig::default()
    };
    let Some(mut coord) = ok_or_fail(MediaPoolGcCoordinator::new(
        RootReachabilityConfig::default(),
        short_policy(1_000_000, false),
        safety,
    )) else {
        return;
    };
    assert!(
        coord
            .register_asset(desc(31, "dry_run_asset.wav", 9_000))
            .is_ok()
    );
    assert!(coord.audit_and_quarantine_orphans(1_000).is_ok());

    let reg_err = coord.audit_and_quarantine_orphans(500);
    assert!(matches!(
        reg_err,
        Err(MediaPoolGcError::ClockRegressionDetected(1_000, 500))
    ));
    if let Err(err) = reg_err {
        assert!(format!("{}", err).contains("单调时钟回拨"));
    }

    let Some(dry_plan) = ok_or_fail(coord.build_safe_purge_plan(3_000)) else {
        return;
    };
    let Some(dry_out) =
        ok_or_fail(coord.execute_safe_purge_plan(dry_plan.plan_id, 3_100, &BTreeMap::new()))
    else {
        return;
    };
    assert!(
        dry_out.dry_run && dry_out.purged_assets.is_empty() && dry_out.rollback_token.is_none()
    );

    coord.set_session_flags(false, false, false);
    let Some(real_plan) = ok_or_fail(coord.build_safe_purge_plan(3_200)) else {
        return;
    };
    let Some(real_out) =
        ok_or_fail(coord.execute_safe_purge_plan(real_plan.plan_id, 3_300, &BTreeMap::new()))
    else {
        return;
    };
    let Some(token) = real_out.rollback_token else {
        assert!(false);
        return;
    };
    if let Some(snap) = coord.rollback_snapshot_mut(token) {
        snap.integrity_checksum ^= 0x1;
    }
    let corrupt_err = coord.rollback_purge(token);
    assert!(matches!(
        corrupt_err,
        Err(MediaPoolGcError::RollbackSnapshotCorrupted(_, _, _))
    ));
    if let Err(err) = corrupt_err {
        assert!(format!("{}", err).contains("完整性校验失败"));
    }
}
