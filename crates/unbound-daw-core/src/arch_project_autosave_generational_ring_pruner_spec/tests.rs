use super::*;

fn make_snapshot(id: u64, created_at_secs: u64, size_bytes: u64) -> SnapshotRecord {
    SnapshotRecord {
        id,
        project_id: "proj_demo".to_string(),
        label: format!("自动保存_{id}"),
        created_at_secs,
        size_bytes,
        milestone_pinned: false,
        milestone_tag: None,
        integrity: SnapshotIntegrity::Valid,
        declared_checksum: Some(format!("sum_{id}")),
        computed_checksum: Some(format!("sum_{id}")),
    }
}

fn compact_policy() -> GfsRingPolicy {
    GfsRingPolicy {
        minute_slots: 3,
        hour_slots: 2,
        day_slots: 2,
        minute_window_secs: 60,
        hour_window_secs: 3600,
        day_window_secs: 86400,
        max_total_bytes: 1000,
        max_snapshot_bytes: 600,
        min_keep_valid_unpinned: 1,
        allow_evict_corrupted_pinned: true,
        quota_eviction_order: QuotaEvictionOrder::OldestFirst,
    }
}

#[test]
fn policy_validation_rejects_invalid_windows_and_quotas() {
    let mut p = GfsRingPolicy::default();
    p.minute_slots = 0;
    p.hour_slots = 0;
    p.day_slots = 0;
    let err = p.validate().err();
    assert!(matches!(err, Some(PrunerError::InvalidPolicy(_))));

    let mut p2 = GfsRingPolicy::default();
    p2.hour_window_secs = 120;
    p2.minute_window_secs = 300;
    assert!(matches!(p2.validate(), Err(PrunerError::InvalidPolicy(_))));

    let mut p3 = GfsRingPolicy::default();
    p3.max_total_bytes = 0;
    assert!(matches!(p3.validate(), Err(PrunerError::InvalidPolicy(_))));

    let mut p4 = GfsRingPolicy::default();
    p4.max_snapshot_bytes = 0;
    assert!(matches!(p4.validate(), Err(PrunerError::InvalidPolicy(_))));
}

#[test]
fn gfs_minute_hour_day_ring_bucketing_keeps_newest_per_bucket() {
    let policy = GfsRingPolicy {
        minute_slots: 2,
        hour_slots: 2,
        day_slots: 2,
        minute_window_secs: 60,
        hour_window_secs: 3600,
        day_window_secs: 86400,
        max_total_bytes: 10_000,
        max_snapshot_bytes: 5_000,
        min_keep_valid_unpinned: 0,
        allow_evict_corrupted_pinned: true,
        quota_eviction_order: QuotaEvictionOrder::OldestFirst,
    };
    let mut ledger = match AutosaveRingLedger::new("proj_demo".to_string(), policy) {
        Ok(val) => val,
        Err(err) => panic_free_fail(&err),
    };

    let records = vec![
        make_snapshot(1, 10, 100),
        make_snapshot(2, 45, 100),
        make_snapshot(3, 120, 100),
        make_snapshot(4, 3700, 100),
        make_snapshot(5, 86400 + 3700, 100),
        make_snapshot(6, 2 * 86400 + 100, 100),
    ];
    for rec in records {
        assert!(ledger.register_snapshot(rec).is_ok());
    }

    let plan = match ledger.plan() {
        Ok(val) => val,
        Err(err) => panic_free_fail(&err),
    };

    assert!(plan.evicted.contains_key(&1));
    assert!(matches!(
        plan.evicted.get(&1).map(|r| &r.reason),
        Some(EvictionReason::BucketSuperseded {
            tier: RetentionTier::Minute,
            bucket_index: 0
        })
    ));

    let minute_ids: Vec<u64> = plan
        .ring_slots
        .get(&RetentionTier::Minute)
        .map(|v| v.iter().map(|s| s.snapshot_id).collect())
        .unwrap_or_default();
    assert_eq!(minute_ids, vec![5, 6]);

    let hour_ids: Vec<u64> = plan
        .ring_slots
        .get(&RetentionTier::Hour)
        .map(|v| v.iter().map(|s| s.snapshot_id).collect())
        .unwrap_or_default();
    assert_eq!(hour_ids, vec![5, 6]);

    let day_ids: Vec<u64> = plan
        .ring_slots
        .get(&RetentionTier::Day)
        .map(|v| v.iter().map(|s| s.snapshot_id).collect())
        .unwrap_or_default();
    assert_eq!(day_ids, vec![5, 6]);
    assert_eq!(plan.kept.len(), 2);
    assert!(plan.evicted.contains_key(&4));
    assert!(plan.kept.contains_key(&5));
    assert!(plan.kept.contains_key(&6));
}

#[test]
fn disk_quota_pruning_respects_oldest_largest_and_lowest_tier_orders() {
    let mut snapshots = BTreeMap::new();
    snapshots.insert(1, make_snapshot(1, 100, 200));
    snapshots.insert(2, make_snapshot(2, 200, 500));
    snapshots.insert(3, make_snapshot(3, 300, 250));

    let policy_oldest = GfsRingPolicy {
        minute_slots: 5,
        hour_slots: 5,
        day_slots: 5,
        minute_window_secs: 60,
        hour_window_secs: 3600,
        day_window_secs: 86400,
        max_total_bytes: 600,
        max_snapshot_bytes: 600,
        min_keep_valid_unpinned: 0,
        allow_evict_corrupted_pinned: true,
        quota_eviction_order: QuotaEvictionOrder::OldestFirst,
    };
    let plan_oldest = plan_prune(&policy_oldest, &snapshots);
    assert!(plan_oldest.is_ok());
    if let Ok(plan) = plan_oldest {
        assert!(plan.evicted.contains_key(&1));
        assert!(plan.evicted.contains_key(&2));
        assert!(plan.kept.contains_key(&3));
        assert_eq!(plan.retained_bytes, 250);
    }

    let policy_largest = GfsRingPolicy {
        quota_eviction_order: QuotaEvictionOrder::LargestFirst,
        ..policy_oldest
    };
    let plan_largest = plan_prune(&policy_largest, &snapshots);
    assert!(plan_largest.is_ok());
    if let Ok(plan) = plan_largest {
        assert!(plan.evicted.contains_key(&2));
        assert!(plan.kept.contains_key(&1));
        assert!(plan.kept.contains_key(&3));
        assert_eq!(plan.retained_bytes, 450);
    }
}

#[test]
fn milestone_pinned_snapshot_is_exempt_and_reports_overage_when_exceeding_quota() {
    let mut policy = compact_policy();
    policy.max_total_bytes = 500;
    policy.max_snapshot_bytes = 800;

    let mut ledger = match AutosaveRingLedger::new("proj_demo".to_string(), policy) {
        Ok(val) => val,
        Err(err) => panic_free_fail(&err),
    };

    let mut pinned = make_snapshot(1, 10, 600);
    pinned.milestone_pinned = true;
    pinned.milestone_tag = Some("母带终混定稿".to_string());
    assert!(ledger.register_snapshot(pinned).is_ok());
    assert!(
        ledger
            .register_snapshot(make_snapshot(2, 1000, 300))
            .is_ok()
    );

    let plan = match ledger.plan() {
        Ok(val) => val,
        Err(err) => panic_free_fail(&err),
    };

    assert!(plan.kept.contains_key(&1));
    assert!(plan.evicted.contains_key(&2));
    assert!(plan.quota_exceeded_by_pinned);
    assert_eq!(plan.pinned_overage_bytes, 100);
    assert!(plan.warning_message.is_some());
    if let Some(msg) = plan.warning_message {
        assert!(msg.contains("超过磁盘配额"));
    }
}

#[test]
fn corrupted_missing_and_mismatched_snapshots_are_evicted_or_quarantined() {
    let mut policy = compact_policy();
    policy.allow_evict_corrupted_pinned = false;
    policy.max_total_bytes = 5000;

    let mut snapshots = BTreeMap::new();
    let mut bad_unpinned = make_snapshot(1, 10, 100);
    bad_unpinned.integrity = SnapshotIntegrity::Corrupted {
        reason: "文件头校验失败".to_string(),
    };
    snapshots.insert(1, bad_unpinned);

    let mut missing_sum = make_snapshot(2, 20, 100);
    missing_sum.computed_checksum = None;
    snapshots.insert(2, missing_sum);

    let mut mismatch = make_snapshot(3, 30, 100);
    mismatch.computed_checksum = Some("bad_sum".to_string());
    snapshots.insert(3, mismatch);

    let mut bad_pinned = make_snapshot(4, 40, 100);
    bad_pinned.milestone_pinned = true;
    bad_pinned.milestone_tag = Some("关键工程节点".to_string());
    bad_pinned.integrity = SnapshotIntegrity::Corrupted {
        reason: "扇区损坏".to_string(),
    };
    snapshots.insert(4, bad_pinned);

    let healthy = make_snapshot(5, 50, 100);
    snapshots.insert(5, healthy);

    let plan = match plan_prune(&policy, &snapshots) {
        Ok(val) => val,
        Err(err) => panic_free_fail(&err),
    };

    assert!(plan.evicted.contains_key(&1));
    assert!(plan.evicted.contains_key(&2));
    assert!(plan.evicted.contains_key(&3));
    assert!(matches!(
        plan.evicted.get(&1).map(|r| &r.reason),
        Some(EvictionReason::CorruptedIntegrity { .. })
    ));
    assert!(matches!(
        plan.evicted.get(&2).map(|r| &r.reason),
        Some(EvictionReason::MissingChecksum)
    ));
    assert!(matches!(
        plan.evicted.get(&3).map(|r| &r.reason),
        Some(EvictionReason::ChecksumMismatch { .. })
    ));
    assert!(plan.quarantined.contains(&4));
    assert!(plan.kept.contains_key(&5));
    assert!(plan.warning_message.is_some());
}

#[test]
fn ledger_apply_prune_pin_unpin_and_error_paths_work() {
    let mut ledger = match AutosaveRingLedger::new("proj_demo".to_string(), compact_policy()) {
        Ok(val) => val,
        Err(err) => panic_free_fail(&err),
    };

    assert!(ledger.register_snapshot(make_snapshot(1, 100, 200)).is_ok());
    assert!(matches!(
        ledger.register_snapshot(make_snapshot(1, 120, 200)),
        Err(PrunerError::DuplicateSnapshotId { id: 1 })
    ));

    let mut wrong_proj = make_snapshot(2, 200, 200);
    wrong_proj.project_id = "other_proj".to_string();
    assert!(matches!(
        ledger.register_snapshot(wrong_proj),
        Err(PrunerError::ProjectMismatch { .. })
    ));

    assert!(ledger.pin_milestone(1, "初版编曲".to_string()).is_ok());
    assert!(ledger.unpin_milestone(1).is_ok());
    assert!(matches!(
        ledger.pin_milestone(999, "不存在".to_string()),
        Err(PrunerError::SnapshotNotFound { id: 999 })
    ));

    assert!(ledger.register_snapshot(make_snapshot(2, 110, 200)).is_ok());
    assert!(ledger.mark_corrupted(2, "写入中断".to_string()).is_ok());
    assert_eq!(ledger.latest_valid_snapshot().map(|s| s.id), Some(1));
    assert_eq!(ledger.total_bytes().ok(), Some(400));

    let applied = match ledger.apply_prune() {
        Ok(val) => val,
        Err(err) => panic_free_fail(&err),
    };
    assert_eq!(applied.reclaimed_bytes, 200);
    assert_eq!(ledger.snapshots().len(), 1);
    assert!(ledger.snapshots().contains_key(&1));
}

#[test]
fn corrupted_pinned_is_evicted_when_policy_allows() {
    let mut policy = compact_policy();
    policy.allow_evict_corrupted_pinned = true;

    let mut ledger = match AutosaveRingLedger::new("proj_demo".to_string(), policy) {
        Ok(val) => val,
        Err(err) => panic_free_fail(&err),
    };
    let mut rec = make_snapshot(10, 500, 200);
    rec.milestone_pinned = true;
    rec.milestone_tag = Some("坏掉的里程碑".to_string());
    rec.integrity = SnapshotIntegrity::Corrupted {
        reason: "解压缩失败".to_string(),
    };
    assert!(ledger.register_snapshot(rec).is_ok());
    let plan = match ledger.plan() {
        Ok(val) => val,
        Err(err) => panic_free_fail(&err),
    };
    assert!(plan.quarantined.is_empty());
    assert!(matches!(
        plan.evicted.get(&10).map(|r| &r.reason),
        Some(EvictionReason::CorruptedPinnedEvicted { .. })
    ));
}

fn panic_free_fail(err: &PrunerError) -> ! {
    assert!(err.to_string().is_empty(), "意外错误：{err}");
    std::process::exit(1)
}
