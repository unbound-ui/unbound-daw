use super::{
    BackupLifecycleState, BackupRecoveryIndex, BackupRetentionError, BackupRetentionPolicy,
    BackupScheduler, RetentionTier, ScheduleDecision, SnapshotHealth, SnapshotRecord,
    SnapshotTrigger, compute_fnv1a64, plan_ring_retention, verify_snapshot_integrity,
};
use std::collections::BTreeMap;

fn make_record(
    snapshot_id: u64,
    created_at_ms: u64,
    edit_revision: u64,
    byte_size: u64,
    trigger: SnapshotTrigger,
    health: SnapshotHealth,
    pinned: bool,
    payload: &[u8],
) -> SnapshotRecord {
    SnapshotRecord {
        snapshot_id,
        project_id: "daw-proj-alpha".to_string(),
        created_at_ms,
        edit_revision,
        byte_size,
        payload_checksum: compute_fnv1a64(payload),
        manifest_checksum: 0,
        trigger,
        tier: RetentionTier::Hot,
        health,
        pinned,
        clean_shutdown_after: false,
        relative_path: format!("backups/snap_{snapshot_id:04}.ubk"),
    }
    .seal()
}

#[test]
fn policy_validation_rejects_invalid_thresholds() {
    let mut policy = BackupRetentionPolicy::default();
    assert!(policy.validate().is_ok());

    policy.interval_ms = 0;
    assert!(matches!(
        policy.validate(),
        Err(BackupRetentionError::InvalidConfig(_))
    ));

    let mut bad_defer = BackupRetentionPolicy::default();
    bad_defer.debounce_window_ms = 30_000;
    bad_defer.max_debounce_defer_ms = 20_000;
    assert!(matches!(
        bad_defer.validate(),
        Err(BackupRetentionError::InvalidConfig(_))
    ));

    let mut bad_buckets = BackupRetentionPolicy::default();
    bad_buckets.warm_bucket_ms = 100_000;
    bad_buckets.cold_bucket_ms = 50_000;
    assert!(matches!(
        bad_buckets.validate(),
        Err(BackupRetentionError::InvalidConfig(_))
    ));
}

#[test]
fn scheduler_handles_debounce_periodic_max_defer_and_disk_protection() {
    let policy = BackupRetentionPolicy {
        interval_ms: 60_000,
        debounce_window_ms: 10_000,
        max_debounce_defer_ms: 40_000,
        min_free_disk_bytes: 1_000,
        safety_margin_bytes: 200,
        ..BackupRetentionPolicy::default()
    };
    let mut scheduler = BackupScheduler::new(1_000, 1);
    assert_eq!(
        scheduler.evaluate_schedule(&policy, 1_000, 100, 5_000),
        Ok(ScheduleDecision::WaitClean)
    );

    assert!(scheduler.mark_dirty(10_000, 2).is_ok());
    assert_eq!(scheduler.state, BackupLifecycleState::Debouncing);
    assert_eq!(
        scheduler.evaluate_schedule(&policy, 15_000, 100, 5_000),
        Ok(ScheduleDecision::WaitDebounce {
            remaining_ms: 5_000
        })
    );
    assert_eq!(
        scheduler.evaluate_schedule(&policy, 20_000, 100, 5_000),
        Ok(ScheduleDecision::TriggerBackup {
            trigger: SnapshotTrigger::DirtyDebounceFlush
        })
    );
    assert_eq!(
        scheduler.evaluate_schedule(&policy, 20_000, 100, 1_299),
        Ok(ScheduleDecision::BlockedLowDisk {
            available_bytes: 1_299,
            required_bytes: 1_300
        })
    );

    assert!(scheduler.mark_dirty(35_000, 3).is_ok());
    assert_eq!(
        scheduler.evaluate_schedule(&policy, 50_000, 100, 5_000),
        Ok(ScheduleDecision::TriggerBackup {
            trigger: SnapshotTrigger::MaxDeferForced
        })
    );

    assert!(scheduler.begin_write(&policy, 50_000, 100, 5_000).is_ok());
    assert_eq!(scheduler.state, BackupLifecycleState::WritingSnapshot);
    assert!(scheduler.begin_verify(50_500).is_ok());
    assert_eq!(scheduler.state, BackupLifecycleState::VerifyingManifest);
    assert!(scheduler.commit_snapshot(51_000, 3).is_ok());
    assert_eq!(scheduler.state, BackupLifecycleState::Committed);
    assert!(scheduler.finish_prune(51_500).is_ok());
    assert_eq!(scheduler.state, BackupLifecycleState::Idle);

    assert!(scheduler.mark_dirty(80_000, 4).is_ok());
    assert_eq!(
        scheduler.evaluate_schedule(&policy, 95_000, 100, 5_000),
        Ok(ScheduleDecision::WaitInterval {
            remaining_ms: 16_000
        })
    );
    assert_eq!(
        scheduler.evaluate_schedule(&policy, 111_000, 100, 5_000),
        Ok(ScheduleDecision::TriggerBackup {
            trigger: SnapshotTrigger::PeriodicTimer
        })
    );
}

#[test]
fn scheduler_rejects_clock_regression_and_invalid_transitions() {
    let policy = BackupRetentionPolicy::default();
    let mut scheduler = BackupScheduler::new(10_000, 1);
    assert!(matches!(
        scheduler.mark_dirty(9_999, 2),
        Err(BackupRetentionError::ClockRegression {
            previous_ms: 10_000,
            current_ms: 9_999
        })
    ));
    assert!(matches!(
        scheduler.transition_to(BackupLifecycleState::Committed),
        Err(BackupRetentionError::InvalidStateTransition {
            from: BackupLifecycleState::Idle,
            to: BackupLifecycleState::Committed
        })
    ));
    assert!(scheduler.mark_dirty(12_000, 2).is_ok());
    assert!(matches!(
        scheduler.begin_write(&policy, 13_000, 1024, 100),
        Err(BackupRetentionError::InsufficientDiskSpace { .. })
    ));
    assert_eq!(scheduler.state, BackupLifecycleState::DiskProtected);
}

#[test]
fn hierarchical_ring_retention_preserves_pinned_and_enforces_tier_and_size_caps() {
    let policy = BackupRetentionPolicy {
        interval_ms: 60_000,
        debounce_window_ms: 5_000,
        max_debounce_defer_ms: 30_000,
        min_free_disk_bytes: 1_000,
        safety_margin_bytes: 100,
        hot_tier_capacity: 2,
        hot_tier_window_ms: 1_000,
        warm_tier_capacity: 2,
        warm_bucket_ms: 500,
        cold_tier_capacity: 1,
        cold_bucket_ms: 1_000,
        max_total_bytes: 550,
    };

    let now_ms = 10_000;
    let payload = b"snap";
    let records = vec![
        make_record(
            1,
            9_900,
            10,
            100,
            SnapshotTrigger::PeriodicTimer,
            SnapshotHealth::Verified,
            false,
            payload,
        ),
        make_record(
            2,
            9_500,
            9,
            100,
            SnapshotTrigger::PeriodicTimer,
            SnapshotHealth::Verified,
            false,
            payload,
        ),
        make_record(
            3,
            9_100,
            8,
            100,
            SnapshotTrigger::PeriodicTimer,
            SnapshotHealth::Verified,
            false,
            payload,
        ),
        make_record(
            4,
            8_200,
            7,
            100,
            SnapshotTrigger::PeriodicTimer,
            SnapshotHealth::Verified,
            false,
            payload,
        ),
        make_record(
            5,
            7_600,
            6,
            100,
            SnapshotTrigger::ManualCheckpoint,
            SnapshotHealth::Verified,
            true,
            payload,
        ),
        make_record(
            6,
            7_200,
            5,
            100,
            SnapshotTrigger::PeriodicTimer,
            SnapshotHealth::Verified,
            false,
            payload,
        ),
        make_record(
            7,
            5_100,
            4,
            100,
            SnapshotTrigger::PeriodicTimer,
            SnapshotHealth::Verified,
            false,
            payload,
        ),
    ];

    let plan = plan_ring_retention(&records, &policy, now_ms);
    assert!(plan.is_ok());
    if let Ok(plan) = plan {
        assert!(plan.keep_ids.contains(&5));
        assert!(plan.keep_ids.contains(&1));
        assert!(plan.keep_ids.contains(&2));
        assert!(plan.retained_bytes <= policy.max_total_bytes);
        assert!(plan.evict_ids.contains(&7));
        assert_eq!(plan.reclaimed_bytes, (plan.evict_ids.len() as u64) * 100);
    }
}

#[test]
fn integrity_verification_detects_tampering_and_truncation() {
    let payload = b"unbound-daw-project-state-v1";
    let record = make_record(
        42,
        50_000,
        12,
        payload.len() as u64,
        SnapshotTrigger::CrashRecoveryAnchor,
        SnapshotHealth::Verified,
        false,
        payload,
    );
    assert!(verify_snapshot_integrity(&record, payload).is_ok());

    let truncated = &payload[..payload.len() - 3];
    assert!(matches!(
        verify_snapshot_integrity(&record, truncated),
        Err(BackupRetentionError::SizeMismatch {
            snapshot_id: 42,
            ..
        })
    ));

    let mut tampered_payload = payload.to_vec();
    tampered_payload[0] ^= 0xff;
    assert!(matches!(
        verify_snapshot_integrity(&record, &tampered_payload),
        Err(BackupRetentionError::ChecksumMismatch {
            snapshot_id: 42,
            ..
        })
    ));

    let mut tampered_record = record;
    tampered_record.edit_revision = 99;
    assert!(matches!(
        verify_snapshot_integrity(&tampered_record, payload),
        Err(BackupRetentionError::ChecksumMismatch {
            snapshot_id: 42,
            ..
        })
    ));
}

#[test]
fn recovery_index_ranks_candidates_and_roundtrips_manifest() {
    let mut index = match BackupRecoveryIndex::new("daw-proj-alpha") {
        Ok(idx) => idx,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };

    let p1 = b"p1";
    let p2 = b"p2";
    let p3 = b"p3";
    let p4 = b"p4";

    let mut r1 = make_record(
        1,
        1000,
        5,
        2,
        SnapshotTrigger::PeriodicTimer,
        SnapshotHealth::Verified,
        false,
        p1,
    );
    r1.clean_shutdown_after = true;
    r1 = r1.seal();
    let r2 = make_record(
        2,
        2000,
        8,
        2,
        SnapshotTrigger::DirtyDebounceFlush,
        SnapshotHealth::Verified,
        false,
        p2,
    );
    let r3 = make_record(
        3,
        2500,
        10,
        2,
        SnapshotTrigger::ManualCheckpoint,
        SnapshotHealth::Unverified,
        false,
        p3,
    );
    let r4 = make_record(
        4,
        3000,
        11,
        2,
        SnapshotTrigger::PeriodicTimer,
        SnapshotHealth::ChecksumInvalid,
        false,
        p4,
    );

    assert!(index.insert_verified(r1).is_ok());
    assert!(index.insert_verified(r2).is_ok());
    assert!(index.insert_verified(r3).is_ok());
    assert!(index.insert_verified(r4).is_ok());

    let ranked = index.rank_recovery_candidates(6);
    assert_eq!(ranked.len(), 3);
    assert_eq!(ranked[0].snapshot_id, 2);
    assert!(ranked[0].newer_than_clean);
    assert_eq!(ranked[1].snapshot_id, 1);
    assert!(!ranked[1].newer_than_clean);
    assert_eq!(ranked[2].snapshot_id, 3);

    let mut payloads = BTreeMap::new();
    payloads.insert(1, p1.to_vec());
    payloads.insert(2, p2.to_vec());
    let report = index.verify_all(&payloads);
    assert!(report.get(&1).is_some_and(Result::is_ok));
    assert!(report.get(&2).is_some_and(Result::is_ok));
    assert!(matches!(
        report.get(&3),
        Some(Err(BackupRetentionError::SnapshotNotFound(3)))
    ));

    let serialized = index.serialize_manifest();
    let parsed = BackupRecoveryIndex::parse_manifest(&serialized);
    assert_eq!(parsed, Ok(index));

    let corrupted = serialized.replace("snap_0002.ubk", "snap_0099.ubk");
    assert_ne!(corrupted, serialized);
    assert!(matches!(
        BackupRecoveryIndex::parse_manifest(&corrupted),
        Err(BackupRetentionError::ManifestCorrupted(_))
    ));
}
