use super::{
    AutosaveConfig, AutosaveDecision, AutosaveError, AutosaveRing, AutosaveSkipReason,
    AutosaveTrigger, ProjectDirtyState, SnapshotIntegrity, fnv1a64, format_slot_filename,
};
use std::collections::BTreeMap;

fn test_config() -> AutosaveConfig {
    AutosaveConfig {
        ring_capacity: 3,
        interval_ms: 10_000,
        min_free_bytes: 1_024,
        max_snapshot_bytes: 4_096,
        skip_when_clean: true,
        verify_after_write: true,
        allow_pinned_slots: true,
    }
}

#[test]
fn config_validation_rejects_invalid_bounds() {
    let mut cfg = AutosaveConfig::default();
    assert!(cfg.validate().is_ok());

    cfg.ring_capacity = 0;
    assert!(matches!(
        cfg.validate(),
        Err(AutosaveError::InvalidConfig(_))
    ));

    cfg.ring_capacity = 65;
    assert!(matches!(
        cfg.validate(),
        Err(AutosaveError::InvalidConfig(_))
    ));

    cfg.ring_capacity = 4;
    cfg.interval_ms = 500;
    assert!(matches!(
        cfg.validate(),
        Err(AutosaveError::InvalidConfig(_))
    ));

    cfg.interval_ms = 5_000;
    cfg.min_free_bytes = 0;
    assert!(matches!(
        cfg.validate(),
        Err(AutosaveError::InvalidConfig(_))
    ));

    cfg.min_free_bytes = 1_024;
    cfg.max_snapshot_bytes = 0;
    assert!(matches!(
        cfg.validate(),
        Err(AutosaveError::InvalidConfig(_))
    ));
}

#[test]
fn timer_skips_when_clean_or_interval_not_elapsed_or_same_revision() {
    let mut ring = match AutosaveRing::new(test_config()) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    let mut state = match ProjectDirtyState::new("demo-song", 1, 1_000) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };

    let d1 = ring.commit_save(&mut state, AutosaveTrigger::Timer, 1_000, b"abc", 10_000);
    assert_eq!(d1, Ok(AutosaveDecision::Skip(AutosaveSkipReason::NotDirty)));

    assert!(state.mark_dirty(2_000).is_ok());
    let d2 = ring.commit_save(
        &mut state,
        AutosaveTrigger::Timer,
        2_000,
        b"payload-1",
        10_000,
    );
    assert_eq!(
        d2,
        Ok(AutosaveDecision::Write {
            slot: 0,
            replaces_revision: None,
            estimated_disk_bytes: 9,
        })
    );
    assert!(state.dirty);

    let d3 = ring.commit_save(
        &mut state,
        AutosaveTrigger::Timer,
        5_000,
        b"payload-1",
        10_000,
    );
    assert_eq!(
        d3,
        Ok(AutosaveDecision::Skip(
            AutosaveSkipReason::AlreadySavedRevision { revision: 2 }
        ))
    );

    assert!(state.mark_dirty(6_000).is_ok());
    let d4 = ring.commit_save(
        &mut state,
        AutosaveTrigger::Timer,
        8_000,
        b"payload-2",
        10_000,
    );
    assert_eq!(
        d4,
        Ok(AutosaveDecision::Skip(
            AutosaveSkipReason::IntervalNotElapsed {
                remaining_ms: 4_000
            }
        ))
    );

    let d5 = ring.commit_save(
        &mut state,
        AutosaveTrigger::Timer,
        12_000,
        b"payload-2",
        10_000,
    );
    assert_eq!(
        d5,
        Ok(AutosaveDecision::Write {
            slot: 1,
            replaces_revision: None,
            estimated_disk_bytes: 9,
        })
    );
    assert_eq!(ring.total_writes(), 2);
    assert_eq!(ring.total_skips(), 3);
}

#[test]
fn ring_rotation_overwrites_oldest_and_respects_pinned_slot() {
    let mut ring = match AutosaveRing::new(test_config()) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    let mut state = match ProjectDirtyState::new("album", 0, 0) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };

    for i in 0..3u64 {
        let ts = (i + 1) * 20_000;
        assert!(state.mark_dirty(ts).is_ok());
        let data = format!("snap-{i}");
        let res = ring.commit_save(
            &mut state,
            AutosaveTrigger::Timer,
            ts,
            data.as_bytes(),
            20_000,
        );
        assert!(matches!(res, Ok(AutosaveDecision::Write { slot, .. }) if slot == i as usize));
    }

    assert!(ring.set_pinned(0, true).is_ok());
    assert!(state.mark_dirty(80_000).is_ok());
    let res = ring.commit_save(
        &mut state,
        AutosaveTrigger::Timer,
        80_000,
        b"snap-3",
        20_000,
    );
    assert_eq!(
        res,
        Ok(AutosaveDecision::Write {
            slot: 1,
            replaces_revision: Some(2),
            estimated_disk_bytes: 6,
        })
    );

    assert!(ring.set_pinned(1, true).is_ok());
    assert!(ring.set_pinned(2, true).is_ok());
    assert!(state.mark_dirty(100_000).is_ok());
    let blocked = ring.commit_save(
        &mut state,
        AutosaveTrigger::ManualCheckpoint,
        100_000,
        b"snap-4",
        20_000,
    );
    assert_eq!(
        blocked,
        Ok(AutosaveDecision::Skip(AutosaveSkipReason::NoWritableSlot))
    );
}

#[test]
fn corruption_audit_selects_latest_valid_recovery_and_purges() {
    let mut ring = match AutosaveRing::new(test_config()) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    let mut state = match ProjectDirtyState::new("mix", 0, 0) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };

    let mut payloads: BTreeMap<usize, Vec<u8>> = BTreeMap::new();
    for i in 0..3u64 {
        let ts = (i + 1) * 20_000;
        assert!(state.mark_dirty(ts).is_ok());
        let data = format!("snapshot-body-{i}").into_bytes();
        assert!(
            ring.commit_save(&mut state, AutosaveTrigger::Timer, ts, &data, 20_000)
                .is_ok()
        );
        payloads.insert(i as usize, data);
    }

    payloads.insert(2, b"snapshot-body-X".to_vec());
    payloads.remove(&1);

    let report = ring.audit_all(&payloads);
    assert_eq!(report.occupied_slots, 3);
    assert_eq!(report.valid_slots, 1);
    assert_eq!(report.corrupted_slots, 2);
    assert_eq!(report.healthy_ratio_permille, 333);
    assert_eq!(report.latest_valid_slot, Some(0));
    assert_eq!(report.latest_valid_revision, Some(1));
    assert!(report.corrupted_slot_indices.contains(&1));
    assert!(report.corrupted_slot_indices.contains(&2));
    assert_eq!(ring.total_corruptions(), 2);

    let candidate = ring.select_recovery_candidate();
    assert!(matches!(candidate, Ok(c) if c.slot == 0 && c.revision == 1));

    let integrity = ring.verify_slot(2, Some(b"short"));
    assert!(matches!(
        integrity,
        Ok(SnapshotIntegrity::SizeMismatch { .. })
    ));
    assert_eq!(ring.total_corruptions(), 2);

    let purged = ring.purge_corrupted();
    assert_eq!(purged.len(), 2);
    assert!(purged.contains(&1));
    assert!(purged.contains(&2));
    assert_eq!(ring.slots().len(), 1);
}

#[test]
fn disk_space_clock_regression_and_filename_sanitization() {
    let mut ring = match AutosaveRing::new(test_config()) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    let mut state = match ProjectDirtyState::new("Song / Master #1", 1, 10_000) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };

    assert!(state.mark_dirty(20_000).is_ok());
    let low_disk = ring.commit_save(&mut state, AutosaveTrigger::Timer, 20_000, b"1234", 1_027);
    assert!(matches!(
        low_disk,
        Err(AutosaveError::InsufficientDiskSpace { .. })
    ));

    let ok_save = ring.commit_save(&mut state, AutosaveTrigger::Timer, 20_000, b"1234", 2_000);
    assert!(matches!(ok_save, Ok(AutosaveDecision::Write { .. })));

    let regression = ring.plan_save(&state, AutosaveTrigger::ManualCheckpoint, 15_000, 4, 2_000);
    assert!(matches!(
        regression,
        Err(AutosaveError::ClockRegression { .. })
    ));

    let fname = format_slot_filename(&state.project_id, 2, 7);
    assert_eq!(
        fname,
        Ok("Song___Master__1.autosave.slot02.rev7.ubdaw".to_owned())
    );

    assert_ne!(fnv1a64(b"alpha"), fnv1a64(b"beta"));
    let err_text = AutosaveError::NoValidSnapshot.to_string();
    assert!(err_text.contains("有效快照"));
}

#[test]
fn manual_save_clears_dirty_and_skips_risky_action_when_clean() {
    let mut ring = match AutosaveRing::new(test_config()) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    let mut state = match ProjectDirtyState::new("session", 1, 1_000) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };

    assert!(state.mark_dirty(5_000).is_ok());
    assert!(state.is_effectively_dirty());
    assert!(state.mark_manual_saved(6_000).is_ok());
    assert!(!state.is_effectively_dirty());

    let skip = ring.commit_save(
        &mut state,
        AutosaveTrigger::BeforeRiskyAction,
        7_000,
        b"data",
        10_000,
    );
    assert_eq!(
        skip,
        Ok(AutosaveDecision::Skip(AutosaveSkipReason::NotDirty))
    );

    let manual = ring.commit_save(
        &mut state,
        AutosaveTrigger::ManualCheckpoint,
        8_000,
        b"checkpoint",
        10_000,
    );
    assert!(matches!(
        manual,
        Ok(AutosaveDecision::Write { slot: 0, .. })
    ));
}
