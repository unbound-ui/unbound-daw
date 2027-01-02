use std::collections::BTreeMap;

use super::{
    AudioPoolGcLedger, GcAuditAction, GcError, GcPolicy, MediaLifecycleState, MediaReference,
    PoolMediaEntry, ReferenceSourceKind,
};

fn digest_of(ch: char) -> String {
    std::iter::repeat_n(ch, 64).collect()
}

fn sample_asset(id: &str, path: &str, ch: char, size: u64, created_at_ms: u64) -> PoolMediaEntry {
    PoolMediaEntry::new(
        id,
        path,
        digest_of(ch),
        size,
        48_000,
        48_000,
        2,
        created_at_ms,
    )
}

#[test]
fn registers_validates_and_rejects_invalid_assets() {
    let mut ledger = AudioPoolGcLedger::with_default_policy();
    let ok_asset = sample_asset("m-001", "pool/drums/kick.wav", 'a', 4096, 1_000);
    assert!(ledger.register_asset(ok_asset.clone()).is_ok());
    assert_eq!(
        ledger.register_asset(ok_asset),
        Err(GcError::DuplicateMediaId {
            media_id: String::from("m-001")
        })
    );

    let bad_path = sample_asset("m-002", "../escape/kick.wav", 'b', 1024, 1_000);
    assert_eq!(
        ledger.register_asset(bad_path),
        Err(GcError::InvalidRelativePath {
            path: String::from("../escape/kick.wav")
        })
    );

    let bad_digest = PoolMediaEntry::new(
        "m-003",
        "pool/bass.wav",
        "NOT_HEX",
        1024,
        100,
        48_000,
        2,
        1_000,
    );
    assert_eq!(
        ledger.register_asset(bad_digest),
        Err(GcError::InvalidDigest {
            media_id: String::from("m-003"),
            digest: String::from("NOT_HEX")
        })
    );
}

#[test]
fn validates_policy_updates() {
    let mut bad = GcPolicy::default();
    bad.max_quarantine_batch_size = 0;
    assert!(AudioPoolGcLedger::new(bad).is_err());

    let mut ledger = AudioPoolGcLedger::with_default_policy();
    let mut next_policy = GcPolicy::default();
    next_policy.grace_period_ms = 5_000;
    next_policy.quarantine_retention_ms = 10_000;
    assert!(ledger.update_policy(next_policy.clone()).is_ok());
    assert_eq!(ledger.policy(), &next_policy);
}

#[test]
fn scan_respects_grace_period_pin_and_reference_policies() {
    let mut policy = GcPolicy::default();
    policy.grace_period_ms = 10_000;
    policy.quarantine_retention_ms = 20_000;
    let mut ledger = match AudioPoolGcLedger::new(policy) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "初始化失败：{err}");
            return;
        }
    };

    assert!(
        ledger
            .register_asset(sample_asset("active-clip", "pool/clip.wav", '1', 1000, 0))
            .is_ok()
    );
    assert!(
        ledger
            .register_asset(sample_asset("undo-only", "pool/undo.wav", '2', 2000, 0))
            .is_ok()
    );
    assert!(
        ledger
            .register_asset(sample_asset("pinned-item", "pool/pin.wav", '3', 3000, 0))
            .is_ok()
    );
    assert!(
        ledger
            .register_asset(sample_asset("unused-old", "pool/old.wav", '4', 4000, 0))
            .is_ok()
    );
    assert!(
        ledger
            .register_asset(sample_asset(
                "fresh-item",
                "pool/fresh.wav",
                '5',
                5000,
                5_000
            ))
            .is_ok()
    );

    assert!(
        ledger
            .add_reference(MediaReference {
                media_id: String::from("active-clip"),
                source_kind: ReferenceSourceKind::TimelineClip,
                owner_id: String::from("clip-1"),
                created_at_ms: 100,
            })
            .is_ok()
    );
    assert!(
        ledger
            .add_reference(MediaReference {
                media_id: String::from("undo-only"),
                source_kind: ReferenceSourceKind::UndoRedoHistory,
                owner_id: String::from("cmd-9"),
                created_at_ms: 100,
            })
            .is_ok()
    );
    assert!(ledger.set_pinned("pinned-item", true, 200).is_ok());
    assert!(ledger.touch_asset("fresh-item", 8_000).is_ok());

    let report = ledger.scan_pool(12_000);
    assert_eq!(report.total_assets, 5);
    assert_eq!(report.candidate_assets, 1);
    assert!(report.candidate_ids.contains("unused-old"));
    assert_eq!(report.reclaimable_bytes, 4_000);
    assert!(report.protected_reasons.contains_key("active-clip"));
    assert!(report.protected_reasons.contains_key("undo-only"));
    assert!(report.protected_reasons.contains_key("pinned-item"));
    assert!(report.protected_reasons.contains_key("fresh-item"));

    let mut relaxed = ledger.policy().clone();
    relaxed.protect_undo_history = false;
    assert!(ledger.update_policy(relaxed).is_ok());

    let report_after = ledger.scan_pool(12_000);
    assert_eq!(report_after.candidate_assets, 2);
    assert!(report_after.candidate_ids.contains("undo-only"));
    assert!(report_after.candidate_ids.contains("unused-old"));
    assert_eq!(report_after.reclaimable_bytes, 6_000);
}

#[test]
fn quarantine_restore_integrity_and_path_conflict() {
    let mut policy = GcPolicy::default();
    policy.grace_period_ms = 1_000;
    policy.quarantine_retention_ms = 5_000;
    let mut ledger = match AudioPoolGcLedger::new(policy) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "初始化失败：{err}");
            return;
        }
    };

    let expected_digest = digest_of('a');
    assert!(
        ledger
            .register_asset(sample_asset("m-restore", "pool/vocal.wav", 'a', 8192, 0))
            .is_ok()
    );

    let q_report = ledger.quarantine_unused(2_000);
    assert_eq!(q_report.quarantined_ids, vec![String::from("m-restore")]);
    assert_eq!(q_report.quarantined_bytes, 8192);
    assert_eq!(
        ledger.asset("m-restore").map(|a| a.lifecycle),
        Some(MediaLifecycleState::Quarantined)
    );

    let mut observed = BTreeMap::new();
    observed.insert(String::from("m-restore"), digest_of('f'));
    let bad_integrity = ledger.verify_quarantine_integrity(&observed);
    assert!(matches!(
        bad_integrity.get("m-restore"),
        Some(Err(GcError::ChecksumMismatch { .. }))
    ));

    observed.insert(String::from("m-restore"), expected_digest.clone());
    let good_integrity = ledger.verify_quarantine_integrity(&observed);
    assert_eq!(good_integrity.get("m-restore"), Some(&Ok(())));

    let wrong_restore = ledger.restore_from_quarantine("m-restore", &digest_of('f'), 3_000);
    assert!(matches!(
        wrong_restore,
        Err(GcError::ChecksumMismatch { .. })
    ));

    assert!(
        ledger
            .register_asset(sample_asset(
                "m-conflict",
                "pool/vocal.wav",
                'b',
                512,
                2_500
            ))
            .is_ok()
    );
    let conflict_restore = ledger.restore_from_quarantine("m-restore", &expected_digest, 3_000);
    assert!(matches!(
        conflict_restore,
        Err(GcError::RestorePathConflict { .. })
    ));

    let _ = ledger.quarantine_unused(4_000);
    let restored_path = ledger.restore_from_quarantine("m-restore", &expected_digest, 4_500);
    assert_eq!(restored_path, Ok(String::from("pool/vocal.wav")));
    assert_eq!(
        ledger.asset("m-restore").map(|a| a.lifecycle),
        Some(MediaLifecycleState::Active)
    );
}

#[test]
fn purge_enforces_retention_and_records_reclaimed_bytes() {
    let mut policy = GcPolicy::default();
    policy.grace_period_ms = 1_000;
    policy.quarantine_retention_ms = 10_000;
    policy.max_quarantine_batch_size = 2;
    policy.max_purge_batch_size = 1;
    let mut ledger = match AudioPoolGcLedger::new(policy) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "初始化失败：{err}");
            return;
        }
    };

    assert!(
        ledger
            .register_asset(sample_asset("p-1", "pool/one.wav", 'c', 3000, 0))
            .is_ok()
    );
    assert!(
        ledger
            .register_asset(sample_asset("p-2", "pool/two.wav", 'd', 7000, 0))
            .is_ok()
    );

    let q_report = ledger.quarantine_unused(2_000);
    assert_eq!(q_report.quarantined_ids.len(), 2);

    let early = ledger.purge_single_expired("p-1", 5_000);
    assert!(matches!(
        early,
        Err(GcError::QuarantineRetentionActive {
            remaining_ms: 7_000,
            ..
        })
    ));

    let purge_first = ledger.purge_expired_quarantine(12_000);
    assert_eq!(purge_first.purged_ids, vec![String::from("p-1")]);
    assert_eq!(purge_first.purged_bytes, 3000);
    assert!(purge_first.skipped_ids.contains_key("p-2"));

    let purge_second = ledger.purge_expired_quarantine(12_500);
    assert_eq!(purge_second.purged_ids, vec![String::from("p-2")]);
    assert_eq!(purge_second.purged_bytes, 7000);

    assert_eq!(
        ledger.restore_from_quarantine("p-1", &digest_of('c'), 13_000),
        Err(GcError::AlreadyPurged {
            media_id: String::from("p-1")
        })
    );

    let summary = ledger.summary();
    assert_eq!(summary.purged_count, 2);
    assert_eq!(summary.total_reclaimed_bytes, 10_000);
    assert!(
        ledger
            .audit_log()
            .iter()
            .any(|item| item.action == GcAuditAction::Purged)
    );
}

#[test]
fn dry_run_and_reference_removal_work_as_expected() {
    let mut policy = GcPolicy::default();
    policy.grace_period_ms = 500;
    policy.quarantine_retention_ms = 1_000;
    policy.dry_run = true;
    let mut ledger = match AudioPoolGcLedger::new(policy) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "初始化失败：{err}");
            return;
        }
    };

    assert!(
        ledger
            .register_asset(sample_asset("d-1", "pool/dry.wav", 'e', 2048, 0))
            .is_ok()
    );
    assert!(
        ledger
            .add_reference(MediaReference {
                media_id: String::from("d-1"),
                source_kind: ReferenceSourceKind::FrozenTrackCache,
                owner_id: String::from("track-7"),
                created_at_ms: 100,
            })
            .is_ok()
    );
    assert_eq!(
        ledger.remove_references_by_owner(ReferenceSourceKind::FrozenTrackCache, "track-7"),
        1
    );
    assert!(!ledger.remove_reference("d-1", ReferenceSourceKind::FrozenTrackCache, "track-7"));

    let dry_q = ledger.quarantine_unused(1_000);
    assert!(dry_q.dry_run);
    assert!(dry_q.quarantined_ids.is_empty());
    assert!(dry_q.skipped_ids.contains_key("d-1"));
    assert_eq!(
        ledger.asset("d-1").map(|a| a.lifecycle),
        Some(MediaLifecycleState::UnreferencedCandidate)
    );

    assert!(
        ledger
            .add_reference(MediaReference {
                media_id: String::from("d-1"),
                source_kind: ReferenceSourceKind::SamplerInstrument,
                owner_id: String::from("sampler-1"),
                created_at_ms: 1_100,
            })
            .is_ok()
    );
    assert_eq!(
        ledger.asset("d-1").map(|a| a.lifecycle),
        Some(MediaLifecycleState::Active)
    );

    let err_text = GcError::MediaNotFound {
        media_id: String::from("x"),
    }
    .to_string();
    assert!(err_text.contains("素材池中未找到素材"));
}
