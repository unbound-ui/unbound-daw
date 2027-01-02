use std::collections::{BTreeMap, BTreeSet};

use super::*;

fn make_engine(capacity_bytes: u64) -> Result<CasGcPolicyEngine, CasGcError> {
    let quota = DiskQuotaPolicy {
        total_capacity_bytes: capacity_bytes,
        advisory_pct: 70,
        high_pct: 80,
        critical_pct: 90,
        emergency_pct: 95,
        per_kind_soft_limits: BTreeMap::from([
            (AssetKind::WaveformCache, capacity_bytes / 4),
            (AssetKind::ProjectSnapshot, capacity_bytes / 2),
            (AssetKind::AudioSample, capacity_bytes),
        ]),
    };
    let budget = GcThrottleBudget {
        max_assets_per_tick: 4,
        max_bytes_reclaim_per_tick: 2000,
        max_io_budget_us: 10_000,
        estimated_us_per_quarantine: 100,
        estimated_us_per_unlink: 400,
        estimated_us_per_mib_reclaim: 50,
        playing_throttle_pct: 50,
        high_pressure_grace_scale_pct: 50,
        emergency_grace_scale_pct: 10,
        critical_undo_max_depth: 3,
        emergency_undo_max_depth: 1,
        grace_period_overrides: BTreeMap::new(),
        tombstone_retention_secs: 1000,
        max_audit_entries: 8,
    };
    CasGcPolicyEngine::new(quota, budget)
}

fn reg_asset(
    engine: &mut CasGcPolicyEngine,
    digest: ContentDigest,
    kind: AssetKind,
    size_bytes: u64,
    owner: &str,
    derived_from: Option<ContentDigest>,
    deps: &[ContentDigest],
    now_secs: u64,
) -> Result<bool, CasGcError> {
    engine.register_asset(AssetRegistrationInput {
        digest,
        kind,
        size_bytes,
        owner_project: owner.to_string(),
        derived_from,
        dependencies: deps.iter().copied().collect(),
        now_secs,
    })
}

fn reg_simple(
    engine: &mut CasGcPolicyEngine,
    digest: ContentDigest,
    kind: AssetKind,
    size_bytes: u64,
    owner: &str,
    now_secs: u64,
) -> Result<bool, CasGcError> {
    reg_asset(engine, digest, kind, size_bytes, owner, None, &[], now_secs)
}

fn make_root(
    root_id: &str,
    project_id: &str,
    kind: RootKind,
    target_digest: ContentDigest,
    registered_at_secs: u64,
    undo_depth: Option<u32>,
    expires_at_secs: Option<u64>,
) -> GcRoot {
    GcRoot {
        root_id: root_id.to_string(),
        project_id: project_id.to_string(),
        kind,
        target_digest,
        registered_at_secs,
        undo_depth,
        expires_at_secs,
    }
}

fn make_pin(
    pin_id: &str,
    digest: ContentDigest,
    scope: PinScope,
    projects: &[&str],
    created_at_secs: u64,
    expires_at_secs: Option<u64>,
) -> AssetPin {
    let project_ids: BTreeSet<String> = projects.iter().map(|p| (*p).to_string()).collect();
    AssetPin {
        pin_id: pin_id.to_string(),
        digest,
        scope,
        project_ids,
        created_at_secs,
        expires_at_secs,
    }
}

#[test]
fn digest_hex_roundtrip_and_validation() -> Result<(), CasGcError> {
    let d1 = ContentDigest::compute_deterministic(AssetKind::AudioSample, b"kick-48k-24bit");
    let d2 = ContentDigest::compute_deterministic(AssetKind::WaveformCache, b"kick-48k-24bit");
    assert_ne!(d1, d2);
    let hex = d1.to_hex();
    assert_eq!(hex.len(), 64);
    assert_eq!(d1.short_hex().len(), 12);
    let parsed = ContentDigest::from_hex(&hex)?;
    assert_eq!(parsed, d1);
    assert_eq!(parsed.to_string(), hex);

    let bad_len = ContentDigest::from_hex("abcd");
    assert!(matches!(bad_len, Err(CasGcError::InvalidDigestFormat(4))));
    let mut bad_char_hex = "0".repeat(64);
    bad_char_hex.replace_range(10..11, "g");
    assert!(matches!(
        ContentDigest::from_hex(&bad_char_hex),
        Err(CasGcError::InvalidDigestHexChar(10))
    ));
    if let Err(err) = bad_len {
        assert!(err.to_string().contains("十六进制"));
    }
    Ok(())
}

#[test]
fn policy_config_validation_rejects_invalid_thresholds() {
    let mut bad_quota = DiskQuotaPolicy::default();
    bad_quota.advisory_pct = 85;
    bad_quota.high_pct = 80;
    let res = CasGcPolicyEngine::new(bad_quota, GcThrottleBudget::default());
    assert!(matches!(res, Err(CasGcError::InvalidPolicyConfig(_))));
    if let Err(err) = res {
        assert!(err.to_string().contains("水位阈值"));
    }

    let mut bad_budget = GcThrottleBudget::default();
    bad_budget.emergency_undo_max_depth = 20;
    bad_budget.critical_undo_max_depth = 10;
    assert!(matches!(
        CasGcPolicyEngine::new(DiskQuotaPolicy::default(), bad_budget),
        Err(CasGcError::InvalidPolicyConfig(_))
    ));
}

#[test]
fn dedup_ingestion_and_payload_integrity_verification() -> Result<(), CasGcError> {
    let mut engine = make_engine(100_000)?;
    let payload = b"stereo-vocal-take-01-raw-pcm";
    let (digest, inserted_first) = engine.ingest_payload(
        AssetKind::AudioSample,
        payload,
        String::from("proj-alpha"),
        None,
        BTreeSet::new(),
        100,
    )?;
    assert!(inserted_first);

    let (digest_again, inserted_second) = engine.ingest_payload(
        AssetKind::AudioSample,
        payload,
        String::from("proj-beta"),
        None,
        BTreeSet::new(),
        120,
    )?;
    assert_eq!(digest, digest_again);
    assert!(!inserted_second);

    engine.verify_asset_payload(&digest, payload, 130)?;
    assert!(
        engine
            .asset_record(&digest)
            .is_some_and(|r| r.integrity_checks_passed == 1)
    );
    assert!(matches!(
        engine.verify_asset_payload(&digest, b"corrupted-pcm", 140),
        Err(CasGcError::IntegrityMismatch { .. })
    ));
    assert!(matches!(
        reg_simple(
            &mut engine,
            digest,
            AssetKind::WaveformCache,
            payload.len() as u64,
            "proj-alpha",
            150,
        ),
        Err(CasGcError::AssetMetadataConflict { .. })
    ));
    Ok(())
}

#[test]
fn three_stage_mark_quarantine_grace_sweep_lifecycle() -> Result<(), CasGcError> {
    let mut engine = make_engine(100_000)?;
    let d_cache = ContentDigest::compute_deterministic(AssetKind::WaveformCache, b"peaks-a");
    let d_sample = ContentDigest::compute_deterministic(AssetKind::AudioSample, b"sample-a");

    reg_simple(
        &mut engine,
        d_sample,
        AssetKind::AudioSample,
        1000,
        "proj-1",
        10,
    )?;
    reg_asset(
        &mut engine,
        d_cache,
        AssetKind::WaveformCache,
        500,
        "proj-1",
        Some(d_sample),
        &[],
        10,
    )?;

    let tick1 = engine.execute_gc_tick(100, AudioTransportState::Stopped, false)?;
    assert_eq!(tick1.mark.newly_marked_orphans.len(), 2);
    assert_eq!(tick1.quarantine.newly_quarantined.len(), 2);
    assert_eq!(tick1.sweep.reclaimed_digests.len(), 0);
    assert_eq!(
        tick1
            .sweep
            .deferred_counts
            .get(&SweepDeferralReason::GracePeriodPending),
        Some(&2)
    );

    let tick2 = engine.execute_gc_tick(700, AudioTransportState::Stopped, false)?;
    assert_eq!(tick2.sweep.reclaimed_digests, vec![d_cache]);
    assert_eq!(tick2.sweep.reclaimed_bytes, 500);
    assert!(
        engine
            .asset_record(&d_cache)
            .is_some_and(|r| r.lifecycle.is_reclaimed())
    );
    assert!(
        engine
            .asset_record(&d_sample)
            .is_some_and(|r| r.lifecycle.is_quarantined())
    );

    let tick3 = engine.execute_gc_tick(90_000, AudioTransportState::Stopped, false)?;
    assert_eq!(tick3.sweep.reclaimed_digests, vec![d_sample]);
    assert_eq!(tick3.sweep.tombstones_compacted, 1);
    assert!(engine.asset_record(&d_cache).is_none());
    assert!(engine.verify_store_invariants(90_000).is_clean());
    Ok(())
}

#[test]
fn resurrection_prevents_reclaim_when_root_returns() -> Result<(), CasGcError> {
    let mut engine = make_engine(100_000)?;
    let d_snap = ContentDigest::compute_deterministic(AssetKind::ProjectSnapshot, b"snap-v1");
    reg_simple(
        &mut engine,
        d_snap,
        AssetKind::ProjectSnapshot,
        1200,
        "proj-r",
        10,
    )?;

    engine.execute_gc_tick(50, AudioTransportState::Stopped, false)?;
    assert!(
        engine
            .asset_record(&d_snap)
            .is_some_and(|r| r.lifecycle.is_quarantined())
    );

    engine.register_root(make_root(
        "root-undo-0",
        "proj-r",
        RootKind::UndoStack,
        d_snap,
        60,
        Some(0),
        None,
    ))?;
    assert!(
        engine
            .asset_record(&d_snap)
            .is_some_and(|r| r.lifecycle.is_active() && r.resurrection_count == 1)
    );

    let tick_after = engine.execute_gc_tick(10_000, AudioTransportState::Stopped, false)?;
    assert!(tick_after.sweep.reclaimed_digests.is_empty());
    assert!(
        engine
            .asset_record(&d_snap)
            .is_some_and(|r| r.lifecycle.is_active())
    );
    Ok(())
}

#[test]
fn cross_project_shared_asset_pin_protection_and_detach_guard() -> Result<(), CasGcError> {
    let mut engine = make_engine(100_000)?;
    let d_shared = ContentDigest::compute_deterministic(AssetKind::AudioSample, b"shared-drum-kit");
    reg_simple(
        &mut engine,
        d_shared,
        AssetKind::AudioSample,
        2048,
        "proj-a",
        10,
    )?;

    engine.pin_asset(make_pin(
        "pin-shared-drums",
        d_shared,
        PinScope::ProjectShared,
        &["proj-a", "proj-b"],
        20,
        None,
    ))?;
    assert_eq!(engine.list_cross_project_shared_assets(20), vec![d_shared]);
    assert!(matches!(
        engine.unpin_asset("pin-shared-drums", false),
        Err(CasGcError::CrossProjectPinDetachBlocked {
            remaining_projects: 2,
            ..
        })
    ));

    assert!(!engine.detach_project_from_pin("pin-shared-drums", "proj-a")?);
    let tick = engine.execute_gc_tick(100_000, AudioTransportState::Stopped, false)?;
    assert!(tick.sweep.reclaimed_digests.is_empty());
    assert!(
        engine
            .asset_record(&d_shared)
            .is_some_and(|r| r.lifecycle.is_active())
    );

    assert!(engine.detach_project_from_pin("pin-shared-drums", "proj-b")?);
    let tick_mark = engine.execute_gc_tick(100_100, AudioTransportState::Stopped, false)?;
    assert_eq!(tick_mark.mark.newly_marked_orphans, vec![d_shared]);
    assert_eq!(tick_mark.quarantine.newly_quarantined, vec![d_shared]);
    Ok(())
}

#[test]
fn quota_pressure_ignores_weak_roots_and_truncates_deep_undo_stack() -> Result<(), CasGcError> {
    let mut engine = make_engine(10_000)?;
    let d_strong = ContentDigest::compute_deterministic(AssetKind::AudioSample, b"strong-stem");
    let d_weak = ContentDigest::compute_deterministic(AssetKind::WaveformCache, b"weak-preview");
    let d_undo_shallow =
        ContentDigest::compute_deterministic(AssetKind::ProjectSnapshot, b"undo-shallow");
    let d_undo_deep =
        ContentDigest::compute_deterministic(AssetKind::ProjectSnapshot, b"undo-deep");

    for (d, kind, sz) in [
        (d_strong, AssetKind::AudioSample, 6000u64),
        (d_weak, AssetKind::WaveformCache, 1200u64),
        (d_undo_shallow, AssetKind::ProjectSnapshot, 1200u64),
        (d_undo_deep, AssetKind::ProjectSnapshot, 1200u64),
    ] {
        reg_simple(&mut engine, d, kind, sz, "proj-hot", 10)?;
    }

    engine.register_root(make_root(
        "r-strong",
        "proj-hot",
        RootKind::Strong,
        d_strong,
        15,
        None,
        None,
    ))?;
    engine.register_root(make_root(
        "r-weak",
        "proj-hot",
        RootKind::Weak,
        d_weak,
        15,
        None,
        None,
    ))?;
    engine.register_root(make_root(
        "r-undo-1",
        "proj-hot",
        RootKind::UndoStack,
        d_undo_shallow,
        15,
        Some(1),
        None,
    ))?;
    engine.register_root(make_root(
        "r-undo-5",
        "proj-hot",
        RootKind::UndoStack,
        d_undo_deep,
        15,
        Some(5),
        None,
    ))?;

    assert_eq!(
        engine.evaluate_quota(20).pressure,
        QuotaPressureLevel::Emergency
    );
    let tick = engine.execute_gc_tick(20, AudioTransportState::Stopped, false)?;
    assert_eq!(tick.mark.ignored_weak_roots, 1);
    assert_eq!(tick.mark.truncated_undo_roots, 1);
    assert!(tick.mark.newly_marked_orphans.contains(&d_weak));
    assert!(tick.mark.newly_marked_orphans.contains(&d_undo_deep));
    assert!(!tick.mark.newly_marked_orphans.contains(&d_strong));
    assert!(!tick.mark.newly_marked_orphans.contains(&d_undo_shallow));

    let manifest = engine.list_quarantined_manifest(20);
    assert_eq!(manifest.len(), 2);
    assert_eq!(manifest[0].digest, d_weak);
    assert_eq!(manifest[0].remaining_grace_secs, 60);
    assert_eq!(manifest[1].digest, d_undo_deep);
    assert_eq!(manifest[1].remaining_grace_secs, 360);
    Ok(())
}

#[test]
fn transport_state_blocks_reclaim_during_recording_and_throttles_when_playing()
-> Result<(), CasGcError> {
    let mut engine = make_engine(100_000)?;
    for idx in 0u8..4 {
        let d = ContentDigest::compute_deterministic(AssetKind::WaveformCache, &[idx; 16]);
        reg_simple(&mut engine, d, AssetKind::WaveformCache, 900, "proj-t", 10)?;
    }

    engine.execute_gc_tick(20, AudioTransportState::Stopped, false)?;
    let rec_tick = engine.execute_gc_tick(2000, AudioTransportState::Recording, false)?;
    assert!(rec_tick.sweep.reclaimed_digests.is_empty());
    assert_eq!(
        rec_tick
            .sweep
            .deferred_counts
            .get(&SweepDeferralReason::TransportRecording),
        Some(&4)
    );

    let play_tick = engine.execute_gc_tick(2100, AudioTransportState::Playing, false)?;
    assert_eq!(play_tick.sweep.reclaimed_digests.len(), 1);
    assert_eq!(play_tick.sweep.reclaimed_bytes, 900);
    assert_eq!(
        play_tick
            .sweep
            .deferred_counts
            .get(&SweepDeferralReason::ByteBudgetExhausted),
        Some(&3)
    );

    let stop_tick = engine.execute_gc_tick(2200, AudioTransportState::Stopped, false)?;
    assert_eq!(stop_tick.sweep.reclaimed_digests.len(), 2);
    assert_eq!(stop_tick.sweep.reclaimed_bytes, 1800);
    assert_eq!(engine.audit_log().len(), 4);
    Ok(())
}

#[test]
fn dry_run_preserves_state_and_transitive_dependencies_stay_protected() -> Result<(), CasGcError> {
    let mut engine = make_engine(100_000)?;
    let d_sample = ContentDigest::compute_deterministic(AssetKind::AudioSample, b"bass-line");
    let d_snap = ContentDigest::compute_deterministic(AssetKind::ProjectSnapshot, b"mix-v2");
    let d_orphan = ContentDigest::compute_deterministic(AssetKind::MidiSequenceBlob, b"old-midi");

    reg_simple(
        &mut engine,
        d_sample,
        AssetKind::AudioSample,
        4000,
        "proj-dag",
        10,
    )?;
    reg_asset(
        &mut engine,
        d_snap,
        AssetKind::ProjectSnapshot,
        800,
        "proj-dag",
        None,
        &[d_sample],
        10,
    )?;
    reg_simple(
        &mut engine,
        d_orphan,
        AssetKind::MidiSequenceBlob,
        600,
        "proj-dag",
        10,
    )?;
    engine.register_root(make_root(
        "r-snap",
        "proj-dag",
        RootKind::Strong,
        d_snap,
        15,
        None,
        None,
    ))?;

    let dry = engine.execute_gc_tick(100, AudioTransportState::Stopped, true)?;
    assert!(dry.dry_run);
    assert_eq!(dry.mark.newly_marked_orphans, vec![d_orphan]);
    assert_eq!(dry.quarantine.newly_quarantined, vec![d_orphan]);
    assert_eq!(engine.current_epoch(), 0);
    assert!(
        engine
            .asset_record(&d_orphan)
            .is_some_and(|r| r.lifecycle.is_active())
    );
    assert!(engine.audit_log().is_empty());
    assert!(engine.verify_store_invariants(100).is_clean());
    Ok(())
}

#[test]
fn pin_expiration_clock_regression_and_undo_error_guards() -> Result<(), CasGcError> {
    let mut engine = make_engine(50_000)?;
    let d_sample = ContentDigest::compute_deterministic(AssetKind::AudioSample, b"guitar-raw");
    let d_cache = ContentDigest::compute_deterministic(AssetKind::WaveformCache, b"peaks-old");

    reg_simple(
        &mut engine,
        d_sample,
        AssetKind::AudioSample,
        3000,
        "proj-g",
        10,
    )?;
    reg_asset(
        &mut engine,
        d_cache,
        AssetKind::WaveformCache,
        800,
        "proj-g",
        Some(d_sample),
        &[],
        20,
    )?;
    engine.pin_asset(make_pin(
        "pin-temp",
        d_cache,
        PinScope::RenderFreezeLock,
        &["proj-g"],
        25,
        Some(100),
    ))?;

    let stale = engine.expire_stale_pins(120)?;
    assert_eq!(stale, vec![String::from("pin-temp")]);
    assert!(matches!(
        engine.resurrect_asset(&d_sample, 90),
        Err(CasGcError::TimestampRegression {
            previous_secs: 120,
            provided_secs: 90
        })
    ));
    assert!(matches!(
        engine.register_root(make_root(
            "r-bad-undo",
            "proj-g",
            RootKind::UndoStack,
            d_sample,
            140,
            None,
            None
        )),
        Err(CasGcError::UndoRootMissingDepth(_))
    ));

    engine.execute_gc_tick(150, AudioTransportState::Stopped, false)?;
    engine.execute_gc_tick(800, AudioTransportState::Stopped, false)?;
    assert!(matches!(
        engine.resurrect_asset(&d_cache, 810),
        Err(CasGcError::AssetAlreadyReclaimed(_))
    ));
    Ok(())
}
