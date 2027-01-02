use std::collections::BTreeSet;

use super::{
    AudioPoolGcController, AudioPoolGcError, ContentHash, GcSweepMode, MediaAssetDescriptor,
    MediaAssetId, MediaAssetState, MediaFormatKind, MediaOriginKind, PurgeBlocker,
    QuarantinePolicy, QuarantineReason, ReferenceHolderId, ReferenceKey, ReferenceKind,
    TimestampMs, UndoTransactionId,
};

fn sample_descriptor(
    id: u64,
    path: &str,
    byte_size: u64,
    origin: MediaOriginKind,
) -> MediaAssetDescriptor {
    MediaAssetDescriptor {
        id: MediaAssetId(id),
        relative_path: String::from(path),
        content_hash: ContentHash(id.saturating_mul(0x9E37_79B9_7F4A_7C15)),
        byte_size,
        sample_rate_hz: 48_000,
        channels: 2,
        format: MediaFormatKind::WavPcm,
        origin,
    }
}

fn fast_policy() -> QuarantinePolicy {
    QuarantinePolicy {
        unreferenced_grace_ms: 1_000,
        quarantine_retention_ms: 5_000,
        max_quarantine_bytes: 10_000,
        max_purge_bytes_per_sweep: 8_000,
        max_purge_files_per_sweep: 2,
        allow_purge_while_dirty_project: false,
        require_checksum_verification: true,
        max_undo_depth: 3,
        quarantine_dir_prefix: String::from(".quarantine"),
    }
}

#[test]
fn policy_validation_rejects_invalid_limits_with_chinese_errors() {
    let mut bad_files = fast_policy();
    bad_files.max_purge_files_per_sweep = 0;
    let err = AudioPoolGcController::new(bad_files);
    assert!(matches!(err, Err(AudioPoolGcError::InvalidPolicy(_))));
    if let Err(e) = err {
        assert!(e.to_string().contains("单次清理最大文件数"));
    }

    let mut bad_prefix = fast_policy();
    bad_prefix.quarantine_dir_prefix = String::from("../escape");
    let err2 = AudioPoolGcController::new(bad_prefix);
    assert!(matches!(err2, Err(AudioPoolGcError::InvalidPolicy(_))));
    if let Err(e) = err2 {
        assert!(e.to_string().contains("隔离区目录前缀"));
    }
}

#[test]
fn registration_validates_paths_metadata_and_duplicates() {
    let Ok(mut ctrl) = AudioPoolGcController::new(fast_policy()) else {
        assert!(false);
        return;
    };

    let empty = sample_descriptor(1, "   ", 1024, MediaOriginKind::ProjectInternal);
    assert_eq!(
        ctrl.register_asset(empty, TimestampMs(10)),
        Err(AudioPoolGcError::EmptyRelativePath)
    );

    let escape = sample_descriptor(2, "../secret.wav", 1024, MediaOriginKind::ProjectInternal);
    assert!(matches!(
        ctrl.register_asset(escape, TimestampMs(10)),
        Err(AudioPoolGcError::UnsafeRelativePath(_))
    ));

    let mut zero_sr = sample_descriptor(3, "audio/a.wav", 1024, MediaOriginKind::ProjectInternal);
    zero_sr.sample_rate_hz = 0;
    assert!(matches!(
        ctrl.register_asset(zero_sr, TimestampMs(10)),
        Err(AudioPoolGcError::InvalidAudioMetadata(_))
    ));

    let ok = sample_descriptor(
        10,
        "audio/vocal.wav",
        4096,
        MediaOriginKind::ProjectInternal,
    );
    assert_eq!(ctrl.register_asset(ok.clone(), TimestampMs(10)), Ok(()));
    assert_eq!(
        ctrl.register_asset(ok, TimestampMs(11)),
        Err(AudioPoolGcError::DuplicateAssetId(MediaAssetId(10)))
    );
    assert_eq!(ctrl.verify_invariants(), Ok(()));
}

#[test]
fn reference_counting_grace_quarantine_and_purge_lifecycle() {
    let Ok(mut ctrl) = AudioPoolGcController::new(fast_policy()) else {
        assert!(false);
        return;
    };
    let id = MediaAssetId(100);
    let desc = sample_descriptor(
        100,
        "audio/kick.wav",
        2048,
        MediaOriginKind::ProjectInternal,
    );
    assert_eq!(ctrl.register_asset(desc, TimestampMs(100)), Ok(()));

    let clip_key = ReferenceKey::new(ReferenceKind::ArrangementClip, ReferenceHolderId(1));
    assert_eq!(
        ctrl.acquire_reference(id, clip_key, TimestampMs(110)),
        Ok(true)
    );
    assert_eq!(
        ctrl.acquire_reference(id, clip_key, TimestampMs(115)),
        Ok(false)
    );

    assert_eq!(
        ctrl.release_reference(id, clip_key, TimestampMs(200)),
        Ok(())
    );
    let rec = ctrl.asset(id);
    assert_eq!(
        rec.map(|r| r.state),
        Some(MediaAssetState::UnreferencedGrace)
    );
    assert_eq!(
        rec.and_then(|r| r.zero_ref_since_ms),
        Some(TimestampMs(200))
    );

    let Ok(early_report) = ctrl.run_gc_sweep(GcSweepMode::QuarantineAndPurge, TimestampMs(1_100))
    else {
        assert!(false);
        return;
    };
    assert!(early_report.moved_to_quarantine.is_empty());
    assert_eq!(
        early_report.skipped_with_blockers.get(&id),
        Some(&vec![PurgeBlocker::GracePeriodNotElapsed])
    );

    let Ok(q_report) = ctrl.run_gc_sweep(GcSweepMode::QuarantineAndPurge, TimestampMs(1_200))
    else {
        assert!(false);
        return;
    };
    assert_eq!(q_report.moved_to_quarantine, vec![id]);
    assert_eq!(q_report.issued_tickets.len(), 1);
    assert!(q_report.purged_assets.is_empty());
    assert_eq!(
        ctrl.asset(id).map(|r| r.state),
        Some(MediaAssetState::Quarantined)
    );
    assert_eq!(
        q_report.skipped_with_blockers.get(&id),
        Some(&vec![PurgeBlocker::RetentionNotElapsed])
    );

    let Ok(p_report) = ctrl.run_gc_sweep(GcSweepMode::QuarantineAndPurge, TimestampMs(6_200))
    else {
        assert!(false);
        return;
    };
    assert_eq!(p_report.purged_assets, vec![id]);
    assert_eq!(p_report.reclaimed_bytes, 2048);
    assert_eq!(
        ctrl.asset(id).map(|r| r.state),
        Some(MediaAssetState::Purged)
    );
    assert_eq!(ctrl.verify_invariants(), Ok(()));
}

#[test]
fn undo_and_redo_stack_protect_unreferenced_assets_until_cleared_or_evicted() {
    let Ok(mut ctrl) = AudioPoolGcController::new(fast_policy()) else {
        assert!(false);
        return;
    };
    let id = MediaAssetId(200);
    assert_eq!(
        ctrl.register_asset(
            sample_descriptor(
                200,
                "audio/take1.wav",
                3000,
                MediaOriginKind::ProjectInternal
            ),
            TimestampMs(0)
        ),
        Ok(())
    );
    let clip = ReferenceKey::new(ReferenceKind::TakeLaneComp, ReferenceHolderId(7));
    assert_eq!(ctrl.acquire_reference(id, clip, TimestampMs(10)), Ok(true));

    let mut tx_assets = BTreeSet::new();
    tx_assets.insert(id);
    assert_eq!(
        ctrl.push_undo_transaction(
            UndoTransactionId(1),
            String::from("删除人声分轨片段"),
            tx_assets,
            false,
            TimestampMs(20)
        ),
        Ok(Vec::new())
    );
    assert_eq!(ctrl.release_reference(id, clip, TimestampMs(25)), Ok(()));
    assert_eq!(
        ctrl.asset(id).map(|r| r.state),
        Some(MediaAssetState::UndoProtected)
    );

    let Ok(sweep1) = ctrl.run_gc_sweep(GcSweepMode::QuarantineAndPurge, TimestampMs(50_000)) else {
        assert!(false);
        return;
    };
    assert!(sweep1.moved_to_quarantine.is_empty());
    assert!(sweep1.purged_assets.is_empty());

    assert_eq!(
        ctrl.step_undo(TimestampMs(50_100)),
        Ok(UndoTransactionId(1))
    );
    assert_eq!(
        ctrl.asset(id).map(|r| r.state),
        Some(MediaAssetState::UndoProtected)
    );
    let Ok(breakdown) = ctrl.ref_count_breakdown(id) else {
        assert!(false);
        return;
    };
    assert_eq!(breakdown.undo_refs, 0);
    assert_eq!(breakdown.redo_refs, 1);

    assert_eq!(
        ctrl.step_redo(TimestampMs(50_200)),
        Ok(UndoTransactionId(1))
    );
    let Ok(breakdown2) = ctrl.ref_count_breakdown(id) else {
        assert!(false);
        return;
    };
    assert_eq!(breakdown2.undo_refs, 1);
    assert_eq!(breakdown2.redo_refs, 0);

    assert_eq!(ctrl.clear_undo_history(false, TimestampMs(50_300)), Ok(1));
    assert_eq!(
        ctrl.asset(id).map(|r| r.state),
        Some(MediaAssetState::UnreferencedGrace)
    );
    assert_eq!(ctrl.verify_invariants(), Ok(()));
}

#[test]
fn undo_depth_eviction_preserves_checkpoints_and_releases_old_entries() {
    let Ok(mut ctrl) = AudioPoolGcController::new(fast_policy()) else {
        assert!(false);
        return;
    };
    for raw in 1..=4 {
        assert_eq!(
            ctrl.register_asset(
                sample_descriptor(
                    raw,
                    &format!("audio/u{raw}.wav"),
                    500,
                    MediaOriginKind::ProjectInternal
                ),
                TimestampMs(0)
            ),
            Ok(())
        );
    }

    let mut s1 = BTreeSet::new();
    s1.insert(MediaAssetId(1));
    assert_eq!(
        ctrl.push_undo_transaction(
            UndoTransactionId(1),
            String::from("保存点基线"),
            s1,
            true,
            TimestampMs(10)
        ),
        Ok(Vec::new())
    );

    let mut s2 = BTreeSet::new();
    s2.insert(MediaAssetId(2));
    assert_eq!(
        ctrl.push_undo_transaction(
            UndoTransactionId(2),
            String::from("普通剪辑一"),
            s2,
            false,
            TimestampMs(20)
        ),
        Ok(Vec::new())
    );

    let mut s3 = BTreeSet::new();
    s3.insert(MediaAssetId(3));
    assert_eq!(
        ctrl.push_undo_transaction(
            UndoTransactionId(3),
            String::from("普通剪辑二"),
            s3,
            false,
            TimestampMs(30)
        ),
        Ok(Vec::new())
    );

    let mut s4 = BTreeSet::new();
    s4.insert(MediaAssetId(4));
    assert_eq!(
        ctrl.push_undo_transaction(
            UndoTransactionId(4),
            String::from("普通剪辑三"),
            s4,
            false,
            TimestampMs(40)
        ),
        Ok(vec![UndoTransactionId(2)])
    );

    assert_eq!(
        ctrl.asset(MediaAssetId(1)).map(|r| r.state),
        Some(MediaAssetState::UndoProtected)
    );
    assert_eq!(
        ctrl.asset(MediaAssetId(2)).map(|r| r.state),
        Some(MediaAssetState::UnreferencedGrace)
    );
    assert_eq!(ctrl.verify_invariants(), Ok(()));
}

#[test]
fn acquiring_reference_auto_restores_quarantined_asset() {
    let Ok(mut ctrl) = AudioPoolGcController::new(fast_policy()) else {
        assert!(false);
        return;
    };
    let id = MediaAssetId(300);
    assert_eq!(
        ctrl.register_asset(
            sample_descriptor(300, "audio/pad.wav", 1500, MediaOriginKind::ProjectInternal),
            TimestampMs(0)
        ),
        Ok(())
    );
    let Ok(ticket_id) =
        ctrl.quarantine_asset(id, QuarantineReason::ManualUserCleanup, TimestampMs(100))
    else {
        assert!(false);
        return;
    };
    assert!(ctrl.quarantine_ticket(ticket_id).is_some());
    assert_eq!(
        ctrl.asset(id).map(|r| r.state),
        Some(MediaAssetState::Quarantined)
    );

    let sampler = ReferenceKey::new(ReferenceKind::SamplerZone, ReferenceHolderId(9));
    assert_eq!(
        ctrl.acquire_reference(id, sampler, TimestampMs(200)),
        Ok(true)
    );
    assert_eq!(
        ctrl.asset(id).map(|r| r.state),
        Some(MediaAssetState::Active)
    );
    assert!(ctrl.quarantine_ticket(ticket_id).is_none());
    assert_eq!(ctrl.verify_invariants(), Ok(()));
}

#[test]
fn runtime_locks_dirty_project_pin_and_checksum_block_purge() {
    let Ok(mut ctrl) = AudioPoolGcController::new(fast_policy()) else {
        assert!(false);
        return;
    };
    let id = MediaAssetId(400);
    assert_eq!(
        ctrl.register_asset(
            sample_descriptor(
                400,
                "audio/bass.wav",
                2000,
                MediaOriginKind::ProjectInternal
            ),
            TimestampMs(0)
        ),
        Ok(())
    );
    assert_eq!(ctrl.set_user_pin(id, true, TimestampMs(10)), Ok(()));
    assert!(matches!(
        ctrl.quarantine_asset(id, QuarantineReason::ManualUserCleanup, TimestampMs(20)),
        Err(AudioPoolGcError::PurgeBlocked(_, _))
    ));
    assert_eq!(ctrl.set_user_pin(id, false, TimestampMs(30)), Ok(()));

    assert!(
        ctrl.quarantine_asset(id, QuarantineReason::ManualUserCleanup, TimestampMs(100))
            .is_ok()
    );

    ctrl.set_project_dirty(true);
    assert_eq!(ctrl.acquire_playback_lock(id, TimestampMs(110)), Ok(1));
    assert_eq!(ctrl.acquire_render_lock(id, TimestampMs(120)), Ok(1));
    assert_eq!(
        ctrl.set_simulated_disk_checksum(id, ContentHash(999_999)),
        Ok(())
    );

    let Ok(report) = ctrl.run_gc_sweep(GcSweepMode::QuarantineAndPurge, TimestampMs(10_000)) else {
        assert!(false);
        return;
    };
    assert!(report.purged_assets.is_empty());
    let Some(blockers) = report.skipped_with_blockers.get(&id) else {
        assert!(false);
        return;
    };
    assert!(blockers.contains(&PurgeBlocker::ActivePlaybackLock));
    assert!(blockers.contains(&PurgeBlocker::ActiveRenderLock));
    assert!(blockers.contains(&PurgeBlocker::ProjectHasUnsavedChanges));
    assert!(blockers.contains(&PurgeBlocker::ChecksumMismatch));

    assert_eq!(ctrl.release_playback_lock(id, TimestampMs(10_100)), Ok(0));
    assert_eq!(ctrl.release_render_lock(id, TimestampMs(10_200)), Ok(0));
    assert_eq!(
        ctrl.release_playback_lock(id, TimestampMs(10_300)),
        Err(AudioPoolGcError::LockUnderflow(id))
    );
    assert_eq!(ctrl.verify_invariants(), Ok(()));
}

#[test]
fn external_and_library_assets_are_never_quarantined_or_purged() {
    let Ok(mut ctrl) = AudioPoolGcController::new(fast_policy()) else {
        assert!(false);
        return;
    };
    let ext = MediaAssetId(500);
    let lib = MediaAssetId(501);
    assert_eq!(
        ctrl.register_asset(
            sample_descriptor(500, "ext/loop.wav", 4096, MediaOriginKind::ExternalLinked),
            TimestampMs(0)
        ),
        Ok(())
    );
    assert_eq!(
        ctrl.register_asset(
            sample_descriptor(501, "lib/snare.wav", 4096, MediaOriginKind::ReadOnlyLibrary),
            TimestampMs(0)
        ),
        Ok(())
    );

    assert_eq!(
        ctrl.quarantine_asset(ext, QuarantineReason::ManualUserCleanup, TimestampMs(10)),
        Err(AudioPoolGcError::ExternalAssetCannotBePurged(ext))
    );

    let Ok(report) = ctrl.run_gc_sweep(GcSweepMode::QuarantineAndPurge, TimestampMs(5_000)) else {
        assert!(false);
        return;
    };
    assert!(report.purged_assets.is_empty());
    assert!(report.moved_to_quarantine.is_empty());
    assert_eq!(report.unlinked_external_assets, vec![ext, lib]);
    assert_eq!(
        ctrl.asset(ext).map(|r| r.state),
        Some(MediaAssetState::UnlinkedExternal)
    );
    assert_eq!(
        ctrl.asset(lib).map(|r| r.state),
        Some(MediaAssetState::UnlinkedExternal)
    );
    assert_eq!(ctrl.verify_invariants(), Ok(()));
}

#[test]
fn dry_run_does_not_mutate_and_sweep_budget_throttles_purge() {
    let Ok(mut ctrl) = AudioPoolGcController::new(fast_policy()) else {
        assert!(false);
        return;
    };
    for raw in 1..=3 {
        let id = MediaAssetId(600 + raw);
        assert_eq!(
            ctrl.register_asset(
                sample_descriptor(
                    600 + raw,
                    &format!("audio/chunk_{raw}.wav"),
                    3_500,
                    MediaOriginKind::ProjectInternal
                ),
                TimestampMs(0)
            ),
            Ok(())
        );
        assert!(
            ctrl.quarantine_asset(
                id,
                QuarantineReason::ManualUserCleanup,
                TimestampMs(100 + raw * 10)
            )
            .is_ok()
        );
    }

    let Ok(dry) = ctrl.run_gc_sweep(GcSweepMode::DryRun, TimestampMs(10_000)) else {
        assert!(false);
        return;
    };
    assert_eq!(dry.purged_assets.len(), 2);
    assert_eq!(
        dry.skipped_with_blockers.get(&MediaAssetId(603)),
        Some(&vec![PurgeBlocker::SweepFileBudgetExceeded])
    );
    assert_eq!(
        ctrl.asset(MediaAssetId(601)).map(|r| r.state),
        Some(MediaAssetState::Quarantined)
    );

    let Ok(real) = ctrl.run_gc_sweep(GcSweepMode::QuarantineAndPurge, TimestampMs(10_000)) else {
        assert!(false);
        return;
    };
    assert_eq!(
        real.purged_assets,
        vec![MediaAssetId(601), MediaAssetId(602)]
    );
    assert_eq!(real.reclaimed_bytes, 7_000);
    assert_eq!(
        ctrl.asset(MediaAssetId(603)).map(|r| r.state),
        Some(MediaAssetState::Quarantined)
    );
    assert_eq!(ctrl.health_summary().purged_count, 2);
    assert_eq!(ctrl.health_summary().quarantined_count, 1);
    assert_eq!(ctrl.verify_invariants(), Ok(()));
}
