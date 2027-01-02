use super::*;
use std::collections::BTreeSet;

fn make_asset(
    id: u64,
    kind: AssetKind,
    tier: AssetStorageTier,
    size_bytes: u64,
    created_at_secs: u64,
) -> AssetRecord {
    AssetRecord {
        id: AssetId(id),
        kind,
        tier,
        lifecycle: AssetLifecycleState::Active,
        size_bytes,
        sample_rate_hz: 48_000,
        channel_count: 2,
        created_at_secs,
        last_accessed_at_secs: created_at_secs,
        quarantined_at_secs: None,
        content_hash: format!("sha256_{id:08x}"),
        relative_path: format!("audio/asset_{id}.wav"),
        derived_dependencies: BTreeSet::new(),
    }
}

fn make_root(id: u64, kind: GcRootKind, assets: &[u64], active: bool) -> GcRoot {
    let mut set = BTreeSet::new();
    for &a in assets {
        set.insert(AssetId(a));
    }
    GcRoot {
        id: RootId(id),
        kind,
        label: format!("根引用_{id}"),
        referenced_assets: set,
        active,
    }
}

#[test]
fn test_validation_and_chinese_errors() -> Result<(), String> {
    let mut bad_policy = GcPolicy::default();
    bad_policy.max_sweep_bytes_per_pass = Some(0);
    let err = match OrphanAssetGcEngine::new(bad_policy) {
        Ok(_) => return Err(String::from("零字节上限应被拒绝")),
        Err(e) => e,
    };
    assert_eq!(err, GcError::InvalidPolicyLimit);
    assert!(err.to_string().contains("不能为零"));

    let mut bad_items_policy = GcPolicy::default();
    bad_items_policy.max_sweep_items_per_pass = Some(0);
    assert_eq!(
        OrphanAssetGcEngine::new(bad_items_policy).err(),
        Some(GcError::InvalidPolicyLimit)
    );

    let mut engine = OrphanAssetGcEngine::new(GcPolicy::default()).map_err(|e| e.to_string())?;
    assert_eq!(engine.policy().min_grace_period_secs, 300);

    let zero_asset = make_asset(
        0,
        AssetKind::AudioRecording,
        AssetStorageTier::ProjectLocal,
        100,
        10,
    );
    let e1 = engine.register_asset(zero_asset).err();
    assert_eq!(e1, Some(GcError::InvalidAssetId));
    if let Some(err_val) = e1 {
        assert!(err_val.to_string().contains("素材编号无效"));
    }

    let mut empty_path = make_asset(
        1,
        AssetKind::ImportedAudio,
        AssetStorageTier::ProjectLocal,
        100,
        10,
    );
    empty_path.relative_path = String::from("   ");
    let e2 = engine.register_asset(empty_path).err();
    assert_eq!(e2, Some(GcError::EmptyRelativePath(AssetId(1))));
    if let Some(err_val) = e2 {
        assert!(err_val.to_string().contains("相对路径"));
    }

    let mut empty_hash = make_asset(
        2,
        AssetKind::RenderedBounce,
        AssetStorageTier::ProjectLocal,
        100,
        10,
    );
    empty_hash.content_hash = String::new();
    let e3 = engine.register_asset(empty_hash).err();
    assert_eq!(e3, Some(GcError::EmptyContentHash(AssetId(2))));
    if let Some(err_val) = e3 {
        assert!(err_val.to_string().contains("内容摘要"));
    }

    let mut bad_fmt = make_asset(
        3,
        AssetKind::FreezeAudio,
        AssetStorageTier::ProjectLocal,
        100,
        10,
    );
    bad_fmt.sample_rate_hz = 0;
    let e4 = engine.register_asset(bad_fmt).err();
    assert_eq!(
        e4,
        Some(GcError::InvalidAudioFormat {
            asset_id: AssetId(3),
            sample_rate_hz: 0,
            channel_count: 2,
        })
    );
    if let Some(err_val) = e4 {
        assert!(err_val.to_string().contains("音频格式无效"));
    }

    let mut self_dep = make_asset(
        4,
        AssetKind::SamplerLayer,
        AssetStorageTier::ProjectLocal,
        100,
        10,
    );
    self_dep.derived_dependencies.insert(AssetId(4));
    let e5 = engine.register_asset(self_dep).err();
    assert_eq!(e5, Some(GcError::SelfDependencyNotAllowed(AssetId(4))));
    if let Some(err_val) = e5 {
        assert!(err_val.to_string().contains("指向自身"));
    }

    let valid = make_asset(
        10,
        AssetKind::ImpulseResponse,
        AssetStorageTier::ProjectLocal,
        512,
        10,
    );
    engine
        .register_asset(valid.clone())
        .map_err(|e| e.to_string())?;
    let dup = engine.register_asset(valid).err();
    assert_eq!(dup, Some(GcError::DuplicateAssetId(AssetId(10))));
    if let Some(err_val) = dup {
        assert!(err_val.to_string().contains("无法重复注册"));
    }

    let zero_root = make_root(0, GcRootKind::TimelineClip, &[10], true);
    let r_err = engine.register_root(zero_root).err();
    assert_eq!(r_err, Some(GcError::InvalidRootId));
    if let Some(err_val) = r_err {
        assert!(err_val.to_string().contains("根引用编号无效"));
    }

    let root1 = make_root(1, GcRootKind::TimelineClip, &[10], true);
    engine
        .register_root(root1.clone())
        .map_err(|e| e.to_string())?;
    let r_dup = engine.register_root(root1).err();
    assert_eq!(r_dup, Some(GcError::DuplicateRootId(RootId(1))));
    if let Some(err_val) = r_dup {
        assert!(err_val.to_string().contains("根引用编号"));
    }

    let missing_root = engine.remove_root(RootId(99)).err();
    assert_eq!(missing_root, Some(GcError::RootNotFound(RootId(99))));
    if let Some(err_val) = missing_root {
        assert!(err_val.to_string().contains("未找到"));
    }

    let missing_asset = engine.touch_asset(AssetId(99), 20).err();
    assert_eq!(missing_asset, Some(GcError::AssetNotFound(AssetId(99))));
    if let Some(err_val) = missing_asset {
        assert!(err_val.to_string().contains("未找到"));
    }

    Ok(())
}

#[test]
fn test_mark_transitive_dependencies_and_cycle_handling() -> Result<(), String> {
    let mut engine = OrphanAssetGcEngine::new(GcPolicy::default()).map_err(|e| e.to_string())?;
    engine
        .register_asset(make_asset(
            1,
            AssetKind::AudioRecording,
            AssetStorageTier::ProjectLocal,
            1000,
            0,
        ))
        .map_err(|e| e.to_string())?;
    engine
        .register_asset(make_asset(
            2,
            AssetKind::FreezeAudio,
            AssetStorageTier::ProjectLocal,
            2000,
            0,
        ))
        .map_err(|e| e.to_string())?;
    engine
        .register_asset(make_asset(
            3,
            AssetKind::PeakCache,
            AssetStorageTier::ProjectLocal,
            300,
            0,
        ))
        .map_err(|e| e.to_string())?;
    engine
        .register_asset(make_asset(
            4,
            AssetKind::AudioRecording,
            AssetStorageTier::ProjectLocal,
            4000,
            0,
        ))
        .map_err(|e| e.to_string())?;

    engine
        .add_dependency(AssetId(1), AssetId(2))
        .map_err(|e| e.to_string())?;
    engine
        .add_dependency(AssetId(2), AssetId(3))
        .map_err(|e| e.to_string())?;
    engine
        .add_dependency(AssetId(3), AssetId(1))
        .map_err(|e| e.to_string())?;

    engine
        .register_root(make_root(1, GcRootKind::TimelineClip, &[1, 999], true))
        .map_err(|e| e.to_string())?;

    let report = engine.mark(1000);
    assert!(report.live_assets.contains(&AssetId(1)));
    assert!(report.live_assets.contains(&AssetId(2)));
    assert!(report.live_assets.contains(&AssetId(3)));
    assert!(!report.live_assets.contains(&AssetId(4)));
    assert_eq!(report.root_reach_counts.get(&AssetId(1)), Some(&1));
    assert!(report.reachable_via_dependency.contains(&AssetId(2)));
    assert!(report.reachable_via_dependency.contains(&AssetId(3)));
    assert!(!report.reachable_via_dependency.contains(&AssetId(1)));
    assert_eq!(report.cycle_edges_detected, 1);
    assert_eq!(report.total_live_bytes, 3300);
    assert_eq!(report.total_orphan_bytes, 4000);
    assert_eq!(
        report.orphan_dispositions.get(&AssetId(4)),
        Some(&OrphanDisposition::EligibleForQuarantine)
    );
    let dangling = match report.dangling_references.get(&RootId(1)) {
        Some(set) => set,
        None => return Err(String::from("应检测到悬空引用")),
    };
    assert!(dangling.contains(&AssetId(999)));

    let removed_dep = engine
        .remove_dependency(AssetId(3), AssetId(1))
        .map_err(|e| e.to_string())?;
    assert!(removed_dep);
    let removed_again = engine
        .remove_dependency(AssetId(3), AssetId(1))
        .map_err(|e| e.to_string())?;
    assert!(!removed_again);

    Ok(())
}

#[test]
fn test_grace_period_quarantine_retention_and_purge_lifecycle() -> Result<(), String> {
    let policy = GcPolicy {
        min_grace_period_secs: 600,
        quarantine_retention_secs: 3600,
        ..GcPolicy::default()
    };
    let mut engine = OrphanAssetGcEngine::new(policy).map_err(|e| e.to_string())?;
    engine
        .register_asset(make_asset(
            10,
            AssetKind::AudioRecording,
            AssetStorageTier::ProjectLocal,
            8192,
            1000,
        ))
        .map_err(|e| e.to_string())?;

    let m1 = engine.mark(1200);
    assert_eq!(
        m1.orphan_dispositions.get(&AssetId(10)),
        Some(&OrphanDisposition::InGracePeriod {
            remaining_secs: 400
        })
    );
    let p1 = engine.build_sweep_plan(&m1).map_err(|e| e.to_string())?;
    assert!(p1.actions.is_empty());

    engine
        .touch_asset(AssetId(10), 1500)
        .map_err(|e| e.to_string())?;
    let m2 = engine.mark(1800);
    assert_eq!(
        m2.orphan_dispositions.get(&AssetId(10)),
        Some(&OrphanDisposition::InGracePeriod {
            remaining_secs: 300
        })
    );

    let m3 = engine.mark(2100);
    assert_eq!(
        m3.orphan_dispositions.get(&AssetId(10)),
        Some(&OrphanDisposition::EligibleForQuarantine)
    );
    let p3 = engine.build_sweep_plan(&m3).map_err(|e| e.to_string())?;
    assert_eq!(p3.planned_quarantine_bytes, 8192);
    let s3 = engine.execute_sweep(&p3, 2100).map_err(|e| e.to_string())?;
    assert!(s3.quarantined_assets.contains(&AssetId(10)));
    assert_eq!(s3.quarantined_bytes, 8192);
    assert_eq!(s3.reclaimed_bytes, 0);
    assert_eq!(
        engine.asset(AssetId(10)).map(|a| a.lifecycle),
        Some(AssetLifecycleState::Quarantined)
    );

    let m4 = engine.mark(4000);
    assert_eq!(
        m4.orphan_dispositions.get(&AssetId(10)),
        Some(&OrphanDisposition::AlreadyQuarantinedWaiting {
            remaining_secs: 1700
        })
    );

    let m5 = engine.mark(5700);
    assert_eq!(
        m5.orphan_dispositions.get(&AssetId(10)),
        Some(&OrphanDisposition::EligibleForPurge)
    );
    let p5 = engine.build_sweep_plan(&m5).map_err(|e| e.to_string())?;
    assert_eq!(p5.planned_purge_bytes, 8192);
    let s5 = engine.execute_sweep(&p5, 5700).map_err(|e| e.to_string())?;
    assert!(s5.purged_assets.contains(&AssetId(10)));
    assert_eq!(s5.reclaimed_bytes, 8192);
    assert_eq!(
        engine.asset(AssetId(10)).map(|a| a.lifecycle),
        Some(AssetLifecycleState::Purged)
    );

    let m6 = engine.mark(6000);
    assert_eq!(
        m6.orphan_dispositions.get(&AssetId(10)),
        Some(&OrphanDisposition::AlreadyPurged)
    );

    let unreg = engine
        .unregister_asset(AssetId(10))
        .map_err(|e| e.to_string())?;
    assert_eq!(unreg.id, AssetId(10));
    assert!(engine.asset(AssetId(10)).is_none());

    Ok(())
}

#[test]
fn test_restore_from_quarantine_and_guards() -> Result<(), String> {
    let policy = GcPolicy {
        min_grace_period_secs: 0,
        quarantine_retention_secs: 100,
        ..GcPolicy::default()
    };
    let mut engine = OrphanAssetGcEngine::new(policy).map_err(|e| e.to_string())?;
    engine
        .register_asset(make_asset(
            20,
            AssetKind::AudioRecording,
            AssetStorageTier::ProjectLocal,
            4096,
            0,
        ))
        .map_err(|e| e.to_string())?;

    let not_q = engine.restore_from_quarantine(AssetId(20), 50).err();
    assert_eq!(not_q, Some(GcError::AssetNotQuarantined(AssetId(20))));
    if let Some(err_val) = not_q {
        assert!(err_val.to_string().contains("未处于隔离状态"));
    }

    let unreg_live = engine.unregister_asset(AssetId(20)).err();
    assert_eq!(
        unreg_live,
        Some(GcError::CannotUnregisterLiveAsset(AssetId(20)))
    );
    if let Some(err_val) = unreg_live {
        assert!(err_val.to_string().contains("禁止从池中注销"));
    }

    let m1 = engine.mark(10);
    let p1 = engine.build_sweep_plan(&m1).map_err(|e| e.to_string())?;
    engine.execute_sweep(&p1, 10).map_err(|e| e.to_string())?;
    assert_eq!(
        engine.asset(AssetId(20)).map(|a| a.lifecycle),
        Some(AssetLifecycleState::Quarantined)
    );

    engine
        .restore_from_quarantine(AssetId(20), 50)
        .map_err(|e| e.to_string())?;
    let restored = match engine.asset(AssetId(20)) {
        Some(a) => a,
        None => return Err(String::from("素材应存在")),
    };
    assert_eq!(restored.lifecycle, AssetLifecycleState::Active);
    assert_eq!(restored.quarantined_at_secs, None);
    assert_eq!(restored.last_accessed_at_secs, 50);

    let m2 = engine.mark(60);
    let p2 = engine.build_sweep_plan(&m2).map_err(|e| e.to_string())?;
    engine.execute_sweep(&p2, 60).map_err(|e| e.to_string())?;

    let m3 = engine.mark(200);
    let p3 = engine.build_sweep_plan(&m3).map_err(|e| e.to_string())?;
    engine.execute_sweep(&p3, 200).map_err(|e| e.to_string())?;

    let purged_err = engine.restore_from_quarantine(AssetId(20), 210).err();
    assert_eq!(purged_err, Some(GcError::AssetAlreadyPurged(AssetId(20))));
    if let Some(err_val) = purged_err {
        assert!(err_val.to_string().contains("已永久清除"));
    }

    Ok(())
}

#[test]
fn test_stale_epoch_guard_prevents_toctou_data_loss() -> Result<(), String> {
    let policy = GcPolicy {
        min_grace_period_secs: 0,
        ..GcPolicy::default()
    };
    let mut engine = OrphanAssetGcEngine::new(policy).map_err(|e| e.to_string())?;
    engine
        .register_asset(make_asset(
            30,
            AssetKind::AudioRecording,
            AssetStorageTier::ProjectLocal,
            1024,
            0,
        ))
        .map_err(|e| e.to_string())?;

    let m1 = engine.mark(100);
    let p1 = engine.build_sweep_plan(&m1).map_err(|e| e.to_string())?;

    engine
        .register_root(make_root(1, GcRootKind::ActiveRecordingHandle, &[30], true))
        .map_err(|e| e.to_string())?;

    let stale = engine.execute_sweep(&p1, 101).err();
    assert_eq!(
        stale,
        Some(GcError::StaleSweepPlan {
            plan_epoch: p1.plan_epoch,
            current_epoch: engine.current_epoch(),
        })
    );
    if let Some(err_val) = stale {
        assert!(err_val.to_string().contains("清除计划已过期"));
    }

    let stale_plan = engine.build_sweep_plan(&m1).err();
    assert_eq!(
        stale_plan,
        Some(GcError::StaleSweepPlan {
            plan_epoch: m1.epoch,
            current_epoch: engine.current_epoch(),
        })
    );

    assert_eq!(
        engine.asset(AssetId(30)).map(|a| a.lifecycle),
        Some(AssetLifecycleState::Active)
    );

    Ok(())
}

#[test]
fn test_storage_tiers_peak_cache_and_root_policies() -> Result<(), String> {
    let mut policy = GcPolicy {
        protect_undo_history: false,
        protect_project_snapshots: false,
        protect_take_lanes: false,
        allow_external_unlink: true,
        allow_immediate_peak_cache_purge: true,
        min_grace_period_secs: 0,
        quarantine_retention_secs: 100,
        max_sweep_bytes_per_pass: None,
        max_sweep_items_per_pass: None,
        dry_run: false,
    };
    let mut engine = OrphanAssetGcEngine::new(policy.clone()).map_err(|e| e.to_string())?;

    engine
        .register_asset(make_asset(
            1,
            AssetKind::ImportedAudio,
            AssetStorageTier::ExternalLinked,
            500,
            0,
        ))
        .map_err(|e| e.to_string())?;
    engine
        .register_asset(make_asset(
            2,
            AssetKind::SamplerLayer,
            AssetStorageTier::SharedLibrary,
            600,
            0,
        ))
        .map_err(|e| e.to_string())?;
    engine
        .register_asset(make_asset(
            3,
            AssetKind::RenderedBounce,
            AssetStorageTier::ReadOnlyArchive,
            700,
            0,
        ))
        .map_err(|e| e.to_string())?;
    engine
        .register_asset(make_asset(
            4,
            AssetKind::PeakCache,
            AssetStorageTier::ProjectLocal,
            800,
            0,
        ))
        .map_err(|e| e.to_string())?;
    engine
        .register_asset(make_asset(
            5,
            AssetKind::AudioRecording,
            AssetStorageTier::ProjectLocal,
            900,
            0,
        ))
        .map_err(|e| e.to_string())?;
    engine
        .register_asset(make_asset(
            6,
            AssetKind::AudioRecording,
            AssetStorageTier::ProjectLocal,
            1000,
            0,
        ))
        .map_err(|e| e.to_string())?;
    engine
        .register_asset(make_asset(
            7,
            AssetKind::AudioRecording,
            AssetStorageTier::ProjectLocal,
            1100,
            0,
        ))
        .map_err(|e| e.to_string())?;
    engine
        .register_asset(make_asset(
            8,
            AssetKind::ImpulseResponse,
            AssetStorageTier::ProjectLocal,
            1200,
            0,
        ))
        .map_err(|e| e.to_string())?;

    engine
        .register_root(make_root(1, GcRootKind::UndoRedoHistory, &[5], true))
        .map_err(|e| e.to_string())?;
    engine
        .register_root(make_root(2, GcRootKind::ProjectSnapshot, &[6], true))
        .map_err(|e| e.to_string())?;
    engine
        .register_root(make_root(3, GcRootKind::TakeLane, &[7], true))
        .map_err(|e| e.to_string())?;
    engine
        .register_root(make_root(4, GcRootKind::PinnedByUser, &[8], true))
        .map_err(|e| e.to_string())?;
    engine
        .register_root(make_root(5, GcRootKind::SamplerInstrument, &[8], true))
        .map_err(|e| e.to_string())?;
    engine
        .register_root(make_root(6, GcRootKind::TrackFreezeBackup, &[8], true))
        .map_err(|e| e.to_string())?;
    engine
        .register_root(make_root(7, GcRootKind::PluginSidechainAsset, &[8], false))
        .map_err(|e| e.to_string())?;

    let m1 = engine.mark(100);
    assert!(m1.live_assets.contains(&AssetId(8)));
    assert_eq!(m1.root_reach_counts.get(&AssetId(8)), Some(&3));
    assert_eq!(
        m1.orphan_dispositions.get(&AssetId(1)),
        Some(&OrphanDisposition::EligibleForExternalUnlink)
    );
    assert_eq!(
        m1.orphan_dispositions.get(&AssetId(2)),
        Some(&OrphanDisposition::ProtectedByTier(
            AssetStorageTier::SharedLibrary
        ))
    );
    assert_eq!(
        m1.orphan_dispositions.get(&AssetId(3)),
        Some(&OrphanDisposition::ProtectedByTier(
            AssetStorageTier::ReadOnlyArchive
        ))
    );
    assert_eq!(
        m1.orphan_dispositions.get(&AssetId(4)),
        Some(&OrphanDisposition::EligibleForPurge)
    );
    assert_eq!(
        m1.orphan_dispositions.get(&AssetId(5)),
        Some(&OrphanDisposition::EligibleForQuarantine)
    );
    assert_eq!(
        m1.orphan_dispositions.get(&AssetId(6)),
        Some(&OrphanDisposition::EligibleForQuarantine)
    );
    assert_eq!(
        m1.orphan_dispositions.get(&AssetId(7)),
        Some(&OrphanDisposition::EligibleForQuarantine)
    );

    let p1 = engine.build_sweep_plan(&m1).map_err(|e| e.to_string())?;
    assert_eq!(p1.planned_unlink_count, 1);
    assert_eq!(p1.planned_purge_bytes, 800);
    let s1 = engine.execute_sweep(&p1, 100).map_err(|e| e.to_string())?;
    assert!(s1.unlinked_assets.contains(&AssetId(1)));
    assert!(s1.purged_assets.contains(&AssetId(4)));
    assert_eq!(s1.reclaimed_bytes, 800);

    let m2 = engine.mark(105);
    assert_eq!(
        m2.orphan_dispositions.get(&AssetId(1)),
        Some(&OrphanDisposition::AlreadyUnlinked)
    );

    policy.allow_external_unlink = false;
    policy.protect_undo_history = true;
    engine.set_policy(policy).map_err(|e| e.to_string())?;
    engine
        .register_asset(make_asset(
            9,
            AssetKind::ImportedAudio,
            AssetStorageTier::ExternalLinked,
            500,
            0,
        ))
        .map_err(|e| e.to_string())?;
    engine
        .set_root_active(RootId(7), true)
        .map_err(|e| e.to_string())?;
    let mut updated_set = BTreeSet::new();
    updated_set.insert(AssetId(8));
    engine
        .update_root_assets(RootId(7), updated_set)
        .map_err(|e| e.to_string())?;
    assert!(engine.root(RootId(7)).map(|r| r.active) == Some(true));

    let m3 = engine.mark(110);
    assert_eq!(
        m3.orphan_dispositions.get(&AssetId(9)),
        Some(&OrphanDisposition::ProtectedByTier(
            AssetStorageTier::ExternalLinked
        ))
    );
    assert_eq!(m3.root_reach_counts.get(&AssetId(8)), Some(&4));

    Ok(())
}

#[test]
fn test_budget_caps_dry_run_and_pool_summary() -> Result<(), String> {
    let policy = GcPolicy {
        min_grace_period_secs: 0,
        max_sweep_bytes_per_pass: Some(2500),
        max_sweep_items_per_pass: Some(2),
        dry_run: true,
        ..GcPolicy::default()
    };
    let mut engine = OrphanAssetGcEngine::new(policy).map_err(|e| e.to_string())?;

    engine
        .register_asset(make_asset(
            1,
            AssetKind::AudioRecording,
            AssetStorageTier::ProjectLocal,
            1000,
            0,
        ))
        .map_err(|e| e.to_string())?;
    engine
        .register_asset(make_asset(
            2,
            AssetKind::AudioRecording,
            AssetStorageTier::ProjectLocal,
            1200,
            0,
        ))
        .map_err(|e| e.to_string())?;
    engine
        .register_asset(make_asset(
            3,
            AssetKind::AudioRecording,
            AssetStorageTier::ProjectLocal,
            1500,
            0,
        ))
        .map_err(|e| e.to_string())?;

    let m1 = engine.mark(100);
    let p1 = engine.build_sweep_plan(&m1).map_err(|e| e.to_string())?;
    assert_eq!(p1.actions.len(), 2);
    assert!(p1.deferred_by_budget.contains(&AssetId(3)));
    assert_eq!(p1.created_at_secs, 100);

    let s1 = engine.execute_sweep(&p1, 100).map_err(|e| e.to_string())?;
    assert!(s1.dry_run);
    assert_eq!(s1.epoch_before, s1.epoch_after);
    assert_eq!(s1.transaction_id, TransactionId(1));
    assert_eq!(s1.executed_at_secs, 100);
    assert_eq!(s1.quarantined_assets.len(), 2);
    assert_eq!(
        engine.asset(AssetId(1)).map(|a| a.lifecycle),
        Some(AssetLifecycleState::Active)
    );
    assert_eq!(engine.audit_log().len(), 1);
    assert!(engine.audit_log()[0].dry_run);
    assert_eq!(engine.audit_log()[0].quarantined_count, 2);
    assert_eq!(engine.audit_log()[0].purged_count, 0);
    assert_eq!(engine.audit_log()[0].unlinked_count, 0);

    let summary = engine.summarize_pool();
    assert_eq!(summary.total_assets, 3);
    assert_eq!(summary.active_roots, 0);
    assert_eq!(summary.total_bytes, 3700);
    assert_eq!(summary.audit_entries, 1);
    assert_eq!(
        summary.bytes_by_lifecycle.get(&AssetLifecycleState::Active),
        Some(&3700)
    );
    assert_eq!(
        summary.bytes_by_kind.get(&AssetKind::AudioRecording),
        Some(&3700)
    );
    assert_eq!(
        summary.bytes_by_tier.get(&AssetStorageTier::ProjectLocal),
        Some(&3700)
    );

    Ok(())
}
