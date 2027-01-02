use super::*;

fn sample_trigger(now_ms: u64, digest: &str, dirty: bool, origin: SnapshotOrigin) -> BackupTrigger {
    BackupTrigger {
        project_key: "demo_proj".to_string(),
        now_ms,
        is_dirty: dirty,
        is_transport_playing: false,
        content_digest: digest.to_string(),
        schema_version: 1,
        payload_bytes: 4_096,
        origin,
        note: "auto".to_string(),
    }
}

fn small_config() -> AutoBackupRetentionConfig {
    AutoBackupRetentionConfig {
        slot_capacity: 3,
        interval_secs: 60,
        max_pinned_slots: 2,
        max_snapshot_age_secs: 600,
        expected_schema_version: 1,
        skip_when_clean: true,
        skip_duplicate_digest: true,
        defer_during_playback: true,
    }
}

#[test]
fn config_validation_rejects_invalid_values() {
    let mut cfg = small_config();
    cfg.slot_capacity = 0;
    assert!(matches!(
        AutoBackupRingLedger::new("demo_proj", cfg),
        Err(BackupRingError::InvalidSlotCapacity { capacity: 0 })
    ));

    let mut cfg = small_config();
    cfg.interval_secs = 0;
    assert!(matches!(
        AutoBackupRingLedger::new("demo_proj", cfg),
        Err(BackupRingError::InvalidIntervalSeconds { seconds: 0 })
    ));

    let mut cfg = small_config();
    cfg.max_snapshot_age_secs = 0;
    assert!(matches!(
        AutoBackupRingLedger::new("demo_proj", cfg),
        Err(BackupRingError::InvalidRetentionWindow { max_age_secs: 0 })
    ));

    let mut cfg = small_config();
    cfg.max_pinned_slots = 4;
    assert!(matches!(
        AutoBackupRingLedger::new("demo_proj", cfg),
        Err(BackupRingError::MaxPinnedExceeded {
            max_pinned: 3,
            current: 4
        })
    ));

    assert!(matches!(
        AutoBackupRingLedger::new("   ", small_config()),
        Err(BackupRingError::EmptyProjectKey)
    ));
}

#[test]
fn ring_overwrites_oldest_slot_and_skips_pinned() {
    let mut ledger = match AutoBackupRingLedger::new("demo_proj", small_config()) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "初始化账本失败: {err}");
            return;
        }
    };

    let d1 = ledger.record_trigger(sample_trigger(
        1_000,
        "h1",
        true,
        SnapshotOrigin::PeriodicTimer,
    ));
    assert_eq!(
        d1,
        Ok(BackupDecision::Written {
            slot_index: 0,
            sequence_no: 1,
            evicted_sequence: None,
        })
    );
    assert_eq!(ledger.pin_slot(0), Ok(()));

    let d2 = ledger.record_trigger(sample_trigger(
        61_000,
        "h2",
        true,
        SnapshotOrigin::PeriodicTimer,
    ));
    assert_eq!(
        d2,
        Ok(BackupDecision::Written {
            slot_index: 1,
            sequence_no: 2,
            evicted_sequence: None,
        })
    );

    let d3 = ledger.record_trigger(sample_trigger(
        121_000,
        "h3",
        true,
        SnapshotOrigin::PeriodicTimer,
    ));
    assert_eq!(
        d3,
        Ok(BackupDecision::Written {
            slot_index: 2,
            sequence_no: 3,
            evicted_sequence: None,
        })
    );

    let d4 = ledger.record_trigger(sample_trigger(
        181_000,
        "h4",
        true,
        SnapshotOrigin::PeriodicTimer,
    ));
    assert_eq!(
        d4,
        Ok(BackupDecision::Written {
            slot_index: 1,
            sequence_no: 4,
            evicted_sequence: Some(2),
        })
    );

    assert_eq!(ledger.active_slot_count(), 3);
    assert_eq!(ledger.pinned_slot_count(), 1);
    assert_eq!(ledger.metrics().evicted_count, 1);
    assert_eq!(ledger.snapshot_by_slot(0).map(|m| m.sequence_no), Some(1));
    assert_eq!(ledger.snapshot_by_slot(1).map(|m| m.sequence_no), Some(4));
}

#[test]
fn skips_clean_duplicate_interval_and_playback() {
    let mut ledger = match AutoBackupRingLedger::new("demo_proj", small_config()) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "初始化账本失败: {err}");
            return;
        }
    };

    let clean = ledger.record_trigger(sample_trigger(
        1_000,
        "h1",
        false,
        SnapshotOrigin::PeriodicTimer,
    ));
    assert_eq!(
        clean,
        Ok(BackupDecision::Skipped {
            reason: SkipReason::ProjectClean
        })
    );

    let mut playing = sample_trigger(2_000, "h1", true, SnapshotOrigin::PeriodicTimer);
    playing.is_transport_playing = true;
    assert_eq!(
        ledger.record_trigger(playing),
        Ok(BackupDecision::Skipped {
            reason: SkipReason::SuspendedDuringPlayback
        })
    );

    assert!(matches!(
        ledger.record_trigger(sample_trigger(
            3_000,
            "h1",
            true,
            SnapshotOrigin::PeriodicTimer
        )),
        Ok(BackupDecision::Written {
            slot_index: 0,
            sequence_no: 1,
            evicted_sequence: None
        })
    ));

    assert_eq!(
        ledger.record_trigger(sample_trigger(
            33_000,
            "h2",
            true,
            SnapshotOrigin::PeriodicTimer
        )),
        Ok(BackupDecision::Skipped {
            reason: SkipReason::IntervalNotElapsed {
                remaining_ms: 30_000
            }
        })
    );

    assert_eq!(
        ledger.record_trigger(sample_trigger(
            63_000,
            "h1",
            true,
            SnapshotOrigin::PeriodicTimer
        )),
        Ok(BackupDecision::Skipped {
            reason: SkipReason::DuplicateDigest { matching_slot: 0 }
        })
    );

    assert_eq!(ledger.metrics().skipped_clean_count, 1);
    assert_eq!(ledger.metrics().skipped_playback_count, 1);
    assert_eq!(ledger.metrics().skipped_interval_count, 1);
    assert_eq!(ledger.metrics().skipped_duplicate_count, 1);
}

#[test]
fn crash_flush_bypasses_gates_and_duplicate_skip() {
    let mut ledger = match AutoBackupRingLedger::new("demo_proj", small_config()) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "初始化账本失败: {err}");
            return;
        }
    };

    assert!(matches!(
        ledger.record_trigger(sample_trigger(
            1_000,
            "same",
            true,
            SnapshotOrigin::PeriodicTimer
        )),
        Ok(BackupDecision::Written { slot_index: 0, .. })
    ));

    let mut flush = sample_trigger(1_500, "same", false, SnapshotOrigin::CrashFlush);
    flush.is_transport_playing = true;
    assert!(matches!(
        ledger.record_trigger(flush),
        Ok(BackupDecision::Written {
            slot_index: 1,
            sequence_no: 2,
            ..
        })
    ));
}

#[test]
fn pin_limit_and_all_slots_pinned_errors() {
    let mut cfg = small_config();
    cfg.slot_capacity = 2;
    cfg.max_pinned_slots = 2;
    let mut ledger = match AutoBackupRingLedger::new("demo_proj", cfg) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "初始化账本失败: {err}");
            return;
        }
    };

    assert!(
        ledger
            .record_trigger(sample_trigger(
                1_000,
                "a",
                true,
                SnapshotOrigin::ManualCheckpoint
            ))
            .is_ok()
    );
    assert!(
        ledger
            .record_trigger(sample_trigger(
                2_000,
                "b",
                true,
                SnapshotOrigin::ManualCheckpoint
            ))
            .is_ok()
    );
    assert_eq!(ledger.pin_slot(0), Ok(()));
    assert_eq!(ledger.pin_slot(1), Ok(()));
    assert_eq!(
        ledger.record_trigger(sample_trigger(
            3_000,
            "c",
            true,
            SnapshotOrigin::ManualCheckpoint
        )),
        Err(BackupRingError::AllSlotsPinned { capacity: 2 })
    );
    assert_eq!(ledger.unpin_slot(0), Ok(()));
    assert!(
        ledger
            .record_trigger(sample_trigger(
                4_000,
                "c",
                true,
                SnapshotOrigin::ManualCheckpoint
            ))
            .is_ok()
    );
}

#[test]
fn crash_recovery_selection_filters_corrupt_and_ranks_candidates() {
    let mut ledger = match AutoBackupRingLedger::new("demo_proj", small_config()) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "初始化账本失败: {err}");
            return;
        }
    };

    assert!(
        ledger
            .record_trigger(sample_trigger(
                1_000,
                "d1",
                true,
                SnapshotOrigin::PeriodicTimer
            ))
            .is_ok()
    );
    assert!(
        ledger
            .record_trigger(sample_trigger(
                61_000,
                "d2",
                true,
                SnapshotOrigin::PreRiskOperation
            ))
            .is_ok()
    );
    assert!(
        ledger
            .record_trigger(sample_trigger(
                121_000,
                "d3",
                true,
                SnapshotOrigin::CrashFlush
            ))
            .is_ok()
    );

    assert_eq!(
        ledger.mark_slot_health(2, SnapshotHealth::Corrupt, false),
        Ok(())
    );
    assert_eq!(
        ledger.verify_slot_for_restore(2),
        Err(BackupRingError::CorruptSnapshotDigest { slot_index: 2 })
    );

    let selection = match ledger.select_crash_recovery(150_000, false) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "恢复选择失败: {err}");
            return;
        }
    };

    assert_eq!(selection.chosen.slot_index, 1);
    assert_eq!(selection.fallback_chain.len(), 1);
    assert_eq!(selection.fallback_chain[0].slot_index, 0);
    assert_eq!(selection.rejected_corrupt_slots, vec![2]);
    assert!(selection.rejected_expired_slots.is_empty());
    assert!(!selection.skipped_clean_baseline);

    let hist = ledger.health_histogram();
    assert_eq!(hist.get("healthy").copied(), Some(2));
    assert_eq!(hist.get("corrupt").copied(), Some(1));
}

#[test]
fn clean_exit_baseline_is_skipped_and_prune_respects_pin() {
    let mut ledger = match AutoBackupRingLedger::new("demo_proj", small_config()) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "初始化账本失败: {err}");
            return;
        }
    };

    assert!(
        ledger
            .record_trigger(sample_trigger(
                1_000,
                "old",
                true,
                SnapshotOrigin::PeriodicTimer
            ))
            .is_ok()
    );
    assert!(
        ledger
            .record_trigger(sample_trigger(
                61_000,
                "base",
                true,
                SnapshotOrigin::ManualCheckpoint
            ))
            .is_ok()
    );
    assert_eq!(ledger.pin_slot(0), Ok(()));
    assert_eq!(ledger.mark_clean_exit("base"), Ok(()));

    let sel = match ledger.select_crash_recovery(100_000, false) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "恢复选择失败: {err}");
            return;
        }
    };
    assert!(sel.skipped_clean_baseline);
    assert_eq!(sel.chosen.slot_index, 0);

    let pruned = match ledger.prune_expired(700_000) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "过期清理失败: {err}");
            return;
        }
    };
    assert_eq!(pruned, vec![2]);
    assert_eq!(ledger.active_slot_count(), 1);
    assert_eq!(
        ledger
            .snapshot_by_slot(0)
            .map(|m| m.content_digest.as_str()),
        Some("old")
    );
}

#[test]
fn error_messages_and_clock_regression_guard() {
    let mut ledger = match AutoBackupRingLedger::new("demo_proj", small_config()) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "初始化账本失败: {err}");
            return;
        }
    };

    assert!(
        ledger
            .record_trigger(sample_trigger(
                10_000,
                "x",
                true,
                SnapshotOrigin::PeriodicTimer
            ))
            .is_ok()
    );
    let err = ledger.record_trigger(sample_trigger(
        5_000,
        "y",
        true,
        SnapshotOrigin::PeriodicTimer,
    ));
    assert_eq!(
        err,
        Err(BackupRingError::ClockRegression {
            previous_ms: 10_000,
            current_ms: 5_000
        })
    );
    let text = format!("{}", BackupRingError::UnrecoverableState);
    assert!(text.contains("不存在满足完整性与版本约束的可恢复快照"));
}
