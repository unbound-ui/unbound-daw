use super::{
    AutosaveQuotaPolicy, AutosaveRingLedger, AutosaveSpecError, EvictionReason, RecordOutcome,
    RetentionWarning, SkipReason, SnapshotIntegrity, SnapshotKind, SnapshotRequest,
};

fn base_policy() -> AutosaveQuotaPolicy {
    AutosaveQuotaPolicy {
        project_id: "proj-alpha".to_owned(),
        max_ring_slots: 3,
        max_total_bytes: 1_000,
        min_free_disk_bytes: 200,
        min_save_interval_ms: 1_000,
        pinned_quota_limit: 2,
        max_snapshot_bytes: 600,
        min_retained_recent: 1,
        stale_ttl_ms: 0,
        high_watermark_bps: 8_000,
        low_watermark_bps: 5_000,
        allow_evict_oldest_pinned_on_emergency: false,
    }
}

fn make_req(created_at_ms: u64, size_bytes: u64, tag: &str) -> SnapshotRequest {
    SnapshotRequest {
        created_at_ms,
        size_bytes,
        kind: SnapshotKind::Periodic,
        pinned: false,
        force: false,
        revision_tag: tag.to_owned(),
        payload_checksum: created_at_ms ^ size_bytes,
    }
}

#[test]
fn policy_validation_rejects_invalid_configurations() {
    let mut bad = base_policy();
    bad.project_id = "   ".to_owned();
    assert!(matches!(
        bad.validate(),
        Err(AutosaveSpecError::InvalidPolicy(_))
    ));

    let mut bad_slots = base_policy();
    bad_slots.max_ring_slots = 0;
    assert!(matches!(
        bad_slots.validate(),
        Err(AutosaveSpecError::InvalidPolicy(_))
    ));

    let mut bad_snap = base_policy();
    bad_snap.max_snapshot_bytes = bad_snap.max_total_bytes + 1;
    assert!(matches!(
        bad_snap.validate(),
        Err(AutosaveSpecError::InvalidPolicy(_))
    ));

    let mut bad_wm = base_policy();
    bad_wm.low_watermark_bps = bad_wm.high_watermark_bps;
    assert!(matches!(
        bad_wm.validate(),
        Err(AutosaveSpecError::InvalidPolicy(_))
    ));

    let mut bad_retain = base_policy();
    bad_retain.min_retained_recent = bad_retain.max_ring_slots + 1;
    assert!(matches!(
        bad_retain.validate(),
        Err(AutosaveSpecError::InvalidPolicy(_))
    ));
}

#[test]
fn debounce_skips_too_frequent_periodic_saves_unless_forced_or_critical() {
    let Ok(mut ledger) = AutosaveRingLedger::new(base_policy(), 5_000) else {
        panic_free_fail("创建账本失败");
        return;
    };

    let first = ledger.record_snapshot(make_req(1_000, 100, "r1"));
    assert!(matches!(first, Ok(RecordOutcome::Accepted(_))));

    let skipped = ledger.record_snapshot(make_req(1_500, 100, "r2"));
    assert!(matches!(
        skipped,
        Ok(RecordOutcome::Skipped {
            reason: SkipReason::DebounceInterval,
            next_eligible_at_ms: 2_000
        })
    ));

    let mut forced = make_req(1_600, 100, "r3");
    forced.force = true;
    assert!(matches!(
        ledger.record_snapshot(forced),
        Ok(RecordOutcome::Accepted(_))
    ));

    let mut crash = make_req(1_650, 100, "r4");
    crash.kind = SnapshotKind::CrashRecovery;
    assert!(matches!(
        ledger.record_snapshot(crash),
        Ok(RecordOutcome::Accepted(_))
    ));
}

#[test]
fn non_monotonic_timestamp_and_oversized_snapshot_are_rejected() {
    let Ok(mut ledger) = AutosaveRingLedger::new(base_policy(), 5_000) else {
        panic_free_fail("创建账本失败");
        return;
    };

    assert!(matches!(
        ledger.record_snapshot(make_req(5_000, 100, "r1")),
        Ok(RecordOutcome::Accepted(_))
    ));

    let earlier = ledger.record_snapshot(make_req(4_999, 100, "r2"));
    assert!(matches!(
        earlier,
        Err(AutosaveSpecError::NonMonotonicTimestamp {
            previous_ms: 5_000,
            incoming_ms: 4_999
        })
    ));

    let huge = ledger.record_snapshot(make_req(6_000, 700, "r3"));
    assert!(matches!(
        huge,
        Err(AutosaveSpecError::SnapshotTooLarge {
            size_bytes: 700,
            max_snapshot_bytes: 600
        })
    ));
}

#[test]
fn ring_overflow_evicts_oldest_unpinned_snapshot_in_fifo_order() {
    let Ok(mut ledger) = AutosaveRingLedger::new(base_policy(), 5_000) else {
        panic_free_fail("创建账本失败");
        return;
    };

    for i in 1u64..=4 {
        let res = ledger.record_snapshot(make_req(i * 2_000, 100, &format!("r{i}")));
        match (i, res) {
            (4, Ok(RecordOutcome::Accepted(acc))) => {
                assert_eq!(acc.evicted.len(), 1);
                assert_eq!(acc.evicted[0].slot_id, 1);
                assert_eq!(acc.evicted[0].reason, EvictionReason::RingSlotOverflow);
            }
            (_, Ok(RecordOutcome::Accepted(acc))) => assert!(acc.evicted.is_empty()),
            _ => panic_free_fail("环形写入结果不符合预期"),
        }
    }

    assert_eq!(ledger.len(), 3);
    assert!(ledger.snapshot(1).is_none());
    assert!(ledger.snapshot(2).is_some());
    assert!(ledger.snapshot(4).is_some());
}

#[test]
fn quota_pressure_evicts_unpinned_and_protects_pinned_unless_emergency() {
    let mut policy = base_policy();
    policy.max_ring_slots = 10;
    let Ok(mut ledger) = AutosaveRingLedger::new(policy, 5_000) else {
        panic_free_fail("创建账本失败");
        return;
    };

    let mut pinned = make_req(1_000, 450, "pin1");
    pinned.pinned = true;
    assert!(matches!(
        ledger.record_snapshot(pinned),
        Ok(RecordOutcome::Accepted(_))
    ));

    assert!(matches!(
        ledger.record_snapshot(make_req(3_000, 300, "u1")),
        Ok(RecordOutcome::Accepted(_))
    ));

    let res = ledger.record_snapshot(make_req(5_000, 400, "u2"));
    match res {
        Ok(RecordOutcome::Accepted(acc)) => {
            assert_eq!(acc.evicted.len(), 1);
            assert_eq!(acc.evicted[0].slot_id, 2);
            assert_eq!(acc.evicted[0].reason, EvictionReason::QuotaPressure);
            assert!(
                acc.warnings
                    .iter()
                    .any(|w| matches!(w, RetentionWarning::HighWatermarkReached { .. }))
            );
        }
        _ => panic_free_fail("配额压力淘汰结果不符合预期"),
    }

    let overflow_pin = ledger.record_snapshot(make_req(7_000, 600, "too-big-with-pin"));
    assert!(matches!(
        overflow_pin,
        Err(AutosaveSpecError::QuotaExceeded { .. })
    ));
    assert!(ledger.snapshot(1).is_some());
}

#[test]
fn emergency_pinned_eviction_frees_space_when_enabled() {
    let mut policy = base_policy();
    policy.max_ring_slots = 10;
    policy.allow_evict_oldest_pinned_on_emergency = true;
    let Ok(mut ledger) = AutosaveRingLedger::new(policy, 5_000) else {
        panic_free_fail("创建账本失败");
        return;
    };

    let mut p1 = make_req(1_000, 500, "p1");
    p1.pinned = true;
    assert!(matches!(
        ledger.record_snapshot(p1),
        Ok(RecordOutcome::Accepted(_))
    ));

    let mut p2 = make_req(3_000, 600, "p2");
    p2.pinned = true;
    match ledger.record_snapshot(p2) {
        Ok(RecordOutcome::Accepted(acc)) => {
            assert_eq!(acc.evicted.len(), 1);
            assert_eq!(acc.evicted[0].slot_id, 1);
            assert_eq!(
                acc.evicted[0].reason,
                EvictionReason::EmergencyPinnedEviction
            );
            assert!(
                acc.warnings
                    .iter()
                    .any(|w| matches!(w, RetentionWarning::EmergencyPinnedEvicted { slot_id: 1 }))
            );
        }
        _ => panic_free_fail("紧急淘汰固定快照未按预期触发"),
    }
}

#[test]
fn disk_headroom_exhaustion_fails_atomically_without_mutation() {
    let mut policy = base_policy();
    policy.max_ring_slots = 5;
    policy.max_total_bytes = 2_000;
    policy.max_snapshot_bytes = 1_000;
    policy.min_free_disk_bytes = 500;
    let Ok(mut ledger) = AutosaveRingLedger::new(policy, 800) else {
        panic_free_fail("创建账本失败");
        return;
    };

    let before_digest = ledger.deterministic_digest();
    let err = ledger.record_snapshot(make_req(2_000, 400, "oom"));
    assert!(matches!(
        err,
        Err(AutosaveSpecError::DiskSpaceExhausted {
            projected_free_bytes: 400,
            min_free_disk_bytes: 500
        })
    ));
    assert_eq!(ledger.deterministic_digest(), before_digest);
    assert!(ledger.is_empty());
}

#[test]
fn integrity_verification_and_latest_recoverable_skip_corrupt_slots() {
    let Ok(mut ledger) = AutosaveRingLedger::new(base_policy(), 5_000) else {
        panic_free_fail("创建账本失败");
        return;
    };

    let req1 = make_req(1_000, 100, "r1");
    let c1 = req1.payload_checksum;
    assert!(matches!(
        ledger.record_snapshot(req1),
        Ok(RecordOutcome::Accepted(_))
    ));
    assert!(ledger.mark_verified(1, c1).is_ok());

    let req2 = make_req(3_000, 100, "r2");
    assert!(matches!(
        ledger.record_snapshot(req2),
        Ok(RecordOutcome::Accepted(_))
    ));
    assert!(matches!(
        ledger.mark_verified(2, 0xdead_beef),
        Err(AutosaveSpecError::ChecksumMismatch { slot_id: 2, .. })
    ));
    assert_eq!(
        ledger.snapshot(2).map(|s| s.integrity),
        Some(SnapshotIntegrity::Corrupt)
    );
    assert_eq!(ledger.latest_recoverable().map(|s| s.slot_id), Some(1));
    assert!(matches!(
        ledger.pin_snapshot(2),
        Err(AutosaveSpecError::SnapshotCorrupt(2))
    ));
}

#[test]
fn compaction_plan_and_apply_purges_corrupt_stale_and_high_watermark() {
    let mut policy = base_policy();
    policy.max_ring_slots = 10;
    policy.stale_ttl_ms = 5_000;
    policy.min_retained_recent = 1;
    policy.high_watermark_bps = 7_000;
    policy.low_watermark_bps = 4_000;
    let Ok(mut ledger) = AutosaveRingLedger::new(policy, 5_000) else {
        panic_free_fail("创建账本失败");
        return;
    };

    assert!(matches!(
        ledger.record_snapshot(make_req(4_500, 200, "stale1")),
        Ok(RecordOutcome::Accepted(_))
    ));
    assert!(matches!(
        ledger.record_snapshot(make_req(7_000, 300, "corrupt2")),
        Ok(RecordOutcome::Accepted(_))
    ));
    assert!(matches!(
        ledger.record_snapshot(make_req(9_000, 300, "fresh3")),
        Ok(RecordOutcome::Accepted(_))
    ));
    assert!(ledger.mark_corrupt(2).is_ok());

    let plan = ledger.plan_compaction(10_000);
    assert_eq!(plan.entries.len(), 2);
    assert_eq!(plan.entries[0].reason, EvictionReason::CorruptPurge);
    assert_eq!(plan.entries[1].reason, EvictionReason::StaleTtl);
    assert_eq!(plan.reclaim_bytes, 500);
    assert_eq!(plan.projected_used_bytes, 300);

    let evicted = ledger.apply_compaction(10_000);
    assert_eq!(evicted.len(), 2);
    assert_eq!(ledger.len(), 1);
    assert_eq!(ledger.quota_snapshot().used_bytes, 300);
}

#[test]
fn pin_unpin_remove_and_deterministic_digest_behave_consistently() {
    let Ok(mut ledger) = AutosaveRingLedger::new(base_policy(), 5_000) else {
        panic_free_fail("创建账本失败");
        return;
    };

    assert!(matches!(
        ledger.record_snapshot(make_req(1_000, 120, "r1")),
        Ok(RecordOutcome::Accepted(_))
    ));
    assert!(matches!(
        ledger.record_snapshot(make_req(3_000, 150, "r2")),
        Ok(RecordOutcome::Accepted(_))
    ));
    let digest_before = ledger.deterministic_digest();

    assert!(ledger.pin_snapshot(1).is_ok());
    assert_eq!(ledger.quota_snapshot().pinned_count, 1);
    assert_ne!(ledger.deterministic_digest(), digest_before);

    assert!(ledger.unpin_snapshot(1).is_ok());
    assert_eq!(ledger.quota_snapshot().pinned_count, 0);
    assert_eq!(ledger.deterministic_digest(), digest_before);

    assert!(ledger.remove_snapshot(2).is_ok());
    assert_eq!(ledger.quota_snapshot().used_bytes, 120);
    assert_eq!(ledger.quota_snapshot().free_disk_bytes, 4_880);
}

#[test]
fn error_display_messages_are_chinese_and_informative() {
    let err = AutosaveSpecError::QuotaExceeded {
        required_bytes: 512,
        available_bytes: 128,
    };
    let text = err.to_string();
    assert!(text.contains("自动保存磁盘配额不足"));
    assert!(text.contains("512"));
    assert!(text.contains("128"));
}

fn panic_free_fail(message: &str) {
    assert!(false, "{message}");
}
