use std::collections::BTreeMap;

use super::{
    MediaAsset, MediaDisposition, MediaKind, MediaReference, QuarantineActionKind,
    QuarantineEngine, QuarantineError, QuarantinePolicy, QuarantineSkipReason, ReferenceSourceKind,
};

fn hash_for(seed: char) -> String {
    std::iter::repeat_n(seed, 64).collect()
}

fn make_asset(id: &str, path: &str, size_bytes: u64, seed: char) -> MediaAsset {
    MediaAsset {
        id: id.to_owned(),
        rel_path: path.to_owned(),
        size_bytes,
        sha256_hex: hash_for(seed),
        kind: MediaKind::Audio,
        pinned: false,
        external_link: false,
        sample_rate_hz: Some(48_000),
        duration_ms: Some(12_500),
    }
}

fn make_ref(media_id: &str, kind: ReferenceSourceKind, owner_id: &str) -> MediaReference {
    MediaReference {
        media_id: media_id.to_owned(),
        source_kind: kind,
        owner_id: owner_id.to_owned(),
        owner_label: owner_id.to_owned(),
    }
}

fn build_fixture() -> Result<QuarantineEngine, QuarantineError> {
    let mut engine = QuarantineEngine::new(QuarantinePolicy {
        grace_period_ms: 1_000,
        max_quarantine_bytes: 5_000,
        protect_undo_snapshots: true,
        protect_backup_revisions: true,
        require_sha256_match_on_restore: true,
        allow_external_unlink: false,
    })?;

    engine.register_asset(make_asset("m-active", "audio/vocal.wav", 1_200, 'a'))?;
    engine.register_asset(make_asset("m-snap", "audio/take2.wav", 900, 'b'))?;
    engine.register_asset(make_asset("m-orphan-1", "audio/unused1.wav", 1_500, 'c'))?;
    engine.register_asset(make_asset("m-orphan-2", "audio/unused2.wav", 2_000, 'd'))?;
    engine.register_asset(make_asset("m-big", "audio/huge.wav", 4_500, 'e'))?;

    let mut pinned = make_asset("m-pinned", "ir/hall.wav", 700, 'f');
    pinned.pinned = true;
    pinned.kind = MediaKind::ImpulseResponse;
    engine.register_asset(pinned)?;

    let mut external = make_asset("m-ext", "links/ext.wav", 800, '0');
    external.external_link = true;
    engine.register_asset(external)?;

    engine.add_reference(make_ref(
        "m-active",
        ReferenceSourceKind::TimelineClip,
        "clip-1",
    ))?;
    engine.add_reference(make_ref(
        "m-snap",
        ReferenceSourceKind::UndoSnapshot,
        "undo-7",
    ))?;
    engine.add_reference(make_ref(
        "m-ghost",
        ReferenceSourceKind::SamplerSlot,
        "pad-3",
    ))?;

    Ok(engine)
}

#[test]
fn rejects_invalid_policy_and_asset_inputs() -> Result<(), QuarantineError> {
    let bad_policy = QuarantinePolicy {
        max_quarantine_bytes: 0,
        ..QuarantinePolicy::default()
    };
    assert!(matches!(
        QuarantineEngine::new(bad_policy),
        Err(QuarantineError::InvalidPolicy { .. })
    ));

    let mut engine = QuarantineEngine::new(QuarantinePolicy::default())?;
    assert!(matches!(
        engine.register_asset(make_asset("", "audio/a.wav", 100, 'a')),
        Err(QuarantineError::InvalidMediaId)
    ));
    assert!(matches!(
        engine.register_asset(make_asset("m1", "../escape.wav", 100, 'a')),
        Err(QuarantineError::InvalidRelativePath { .. })
    ));
    assert!(matches!(
        engine.register_asset(make_asset("m1", "/abs/path.wav", 100, 'a')),
        Err(QuarantineError::InvalidRelativePath { .. })
    ));
    let mut bad_hash = make_asset("m1", "audio/a.wav", 100, 'a');
    bad_hash.sha256_hex = String::from("XYZ");
    assert!(matches!(
        engine.register_asset(bad_hash),
        Err(QuarantineError::InvalidSha256 { .. })
    ));
    Ok(())
}

#[test]
fn audit_classifies_references_and_orphans_accurately() -> Result<(), QuarantineError> {
    let engine = build_fixture()?;
    let report = engine.audit(10_000);

    assert_eq!(report.dangling_references.len(), 1);
    assert!(report.dangling_references.contains("m-ghost"));
    assert_eq!(report.orphan_ids.len(), 3);
    assert!(report.orphan_ids.contains("m-orphan-1"));
    assert!(report.orphan_ids.contains("m-orphan-2"));
    assert!(report.orphan_ids.contains("m-big"));
    assert_eq!(report.total_reclaimable_bytes, 8_000);

    assert_eq!(
        report.entries.get("m-active").map(|e| e.disposition),
        Some(MediaDisposition::Active)
    );
    assert_eq!(
        report.entries.get("m-snap").map(|e| e.disposition),
        Some(MediaDisposition::ProtectedBySnapshot)
    );
    assert_eq!(
        report.entries.get("m-pinned").map(|e| e.disposition),
        Some(MediaDisposition::Pinned)
    );
    assert_eq!(
        report.entries.get("m-ext").map(|e| e.disposition),
        Some(MediaDisposition::ExternalLink)
    );
    assert_eq!(engine.verify_invariants(), Ok(()));
    Ok(())
}

#[test]
fn plan_and_execute_quarantine_respect_budget_and_protection() -> Result<(), QuarantineError> {
    let mut engine = build_fixture()?;
    let candidates = vec![
        String::from("m-active"),
        String::from("m-snap"),
        String::from("m-pinned"),
        String::from("m-ext"),
        String::from("m-orphan-1"),
        String::from("m-orphan-2"),
        String::from("m-big"),
        String::from("m-missing"),
    ];

    let plan = engine.plan_quarantine(&candidates, 1_000);
    assert_eq!(
        plan.planned_ids,
        vec![String::from("m-orphan-1"), String::from("m-orphan-2")]
    );
    assert_eq!(plan.estimated_bytes, 3_500);
    assert_eq!(plan.projected_quarantine_bytes, 3_500);
    assert_eq!(
        plan.skipped_reasons.get("m-active"),
        Some(&QuarantineSkipReason::ActiveReference)
    );
    assert_eq!(
        plan.skipped_reasons.get("m-snap"),
        Some(&QuarantineSkipReason::ProtectedBySnapshot)
    );
    assert_eq!(
        plan.skipped_reasons.get("m-pinned"),
        Some(&QuarantineSkipReason::Pinned)
    );
    assert_eq!(
        plan.skipped_reasons.get("m-ext"),
        Some(&QuarantineSkipReason::ExternalLink)
    );
    assert_eq!(
        plan.skipped_reasons.get("m-big"),
        Some(&QuarantineSkipReason::ExceedsQuarantineBudget)
    );
    assert_eq!(
        plan.skipped_reasons.get("m-missing"),
        Some(&QuarantineSkipReason::MissingAsset)
    );

    let batch = engine.execute_quarantine(&candidates, 1_000, "工程整理")?;
    assert_eq!(batch.quarantined_ids.len(), 2);
    assert_eq!(batch.total_bytes, 3_500);
    assert_eq!(engine.current_quarantine_bytes(), 3_500);
    assert!(engine.can_undo());
    assert!(!engine.can_redo());
    assert_eq!(engine.verify_invariants(), Ok(()));

    let ref_err = engine.add_reference(make_ref(
        "m-orphan-1",
        ReferenceSourceKind::TimelineClip,
        "clip-new",
    ));
    assert!(matches!(
        ref_err,
        Err(QuarantineError::AssetQuarantined { .. })
    ));
    Ok(())
}

#[test]
fn restore_requires_matching_sha256_and_is_atomic() -> Result<(), QuarantineError> {
    let mut engine = build_fixture()?;
    let targets = vec![String::from("m-orphan-1"), String::from("m-orphan-2")];
    engine.execute_quarantine(&targets, 1_000, "批量隔离")?;

    let mut bad_hashes = BTreeMap::new();
    bad_hashes.insert(String::from("m-orphan-1"), hash_for('c'));
    bad_hashes.insert(String::from("m-orphan-2"), hash_for('9'));

    let err = engine.restore_from_quarantine(&targets, 1_100, &bad_hashes);
    assert!(matches!(
        err,
        Err(QuarantineError::RestoreHashMismatch { .. })
    ));
    assert_eq!(engine.current_quarantine_bytes(), 3_500);

    let mut good_hashes = BTreeMap::new();
    good_hashes.insert(String::from("m-orphan-1"), hash_for('c'));
    good_hashes.insert(String::from("m-orphan-2"), hash_for('d'));
    engine.restore_from_quarantine(&targets, 1_200, &good_hashes)?;
    assert_eq!(engine.current_quarantine_bytes(), 0);
    assert_eq!(engine.verify_invariants(), Ok(()));
    Ok(())
}

#[test]
fn undo_redo_roundtrip_and_irreversible_purge_guard() -> Result<(), QuarantineError> {
    let mut engine = build_fixture()?;
    let targets = vec![String::from("m-orphan-1")];
    engine.execute_quarantine(&targets, 2_000, "测试撤销")?;
    assert_eq!(engine.current_quarantine_bytes(), 1_500);

    let mut hashes = BTreeMap::new();
    hashes.insert(String::from("m-orphan-1"), hash_for('c'));

    let undone = engine.undo_last_action(2_100, &hashes)?;
    assert_eq!(undone.action.kind, QuarantineActionKind::Quarantine);
    assert_eq!(undone.affected_ids, targets);
    assert_eq!(engine.current_quarantine_bytes(), 0);
    assert!(engine.can_redo());

    engine.redo_last_action(2_200)?;
    assert_eq!(engine.current_quarantine_bytes(), 1_500);

    let early = engine.purge_expired(2_999, false)?;
    assert!(early.purged_ids.is_empty());

    let purged = engine.purge_expired(3_200, false)?;
    assert_eq!(purged.purged_ids, targets);
    assert_eq!(purged.reclaimed_bytes, 1_500);
    assert_eq!(engine.current_quarantine_bytes(), 0);
    assert_eq!(engine.total_reclaimed_bytes(), 1_500);
    assert!(!engine.can_undo());

    let undo_purge = engine.undo_last_action(3_300, &hashes);
    assert!(matches!(
        undo_purge,
        Err(QuarantineError::IrreversiblePurge { .. })
    ));
    assert!(engine.tombstone("m-orphan-1").is_some());
    assert_eq!(engine.verify_invariants(), Ok(()));
    Ok(())
}

#[test]
fn owner_removal_and_pin_toggle_update_disposition() -> Result<(), QuarantineError> {
    let mut engine = build_fixture()?;
    let removed = engine.remove_references_by_owner("clip-1");
    assert_eq!(removed, 1);

    let report_after_remove = engine.audit(5_000);
    assert_eq!(
        report_after_remove
            .entries
            .get("m-active")
            .map(|e| e.disposition),
        Some(MediaDisposition::OrphanCandidate)
    );

    engine.set_asset_pinned("m-active", true)?;
    let report_pinned = engine.audit(5_100);
    assert_eq!(
        report_pinned.entries.get("m-active").map(|e| e.disposition),
        Some(MediaDisposition::Pinned)
    );

    let err_msg = QuarantineError::AssetQuarantined {
        media_id: String::from("m-1"),
    }
    .to_string();
    assert!(err_msg.contains("隔离区"));
    Ok(())
}
