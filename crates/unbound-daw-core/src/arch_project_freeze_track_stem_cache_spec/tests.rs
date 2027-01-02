use super::*;

fn sample_payload() -> &'static [u8] {
    b"unbound-daw-freeze-stem-pcm-fixture-48khz-stereo"
}

fn sample_entry(payload: &[u8]) -> StemCacheEntry {
    StemCacheEntry {
        track_id: "track-vocal-lead".to_owned(),
        cache_key: "stem-v1-vocal-lead".to_owned(),
        relative_path: "cache/stems/vocal_lead.stem".to_owned(),
        digest: StemCacheDigest {
            content_hash_fnv64: compute_fnv1a_64(payload),
            byte_length: payload.len() as u64,
            sample_rate_hz: 48_000,
            channel_count: 2,
            frame_count: 48_000,
        },
        revision: 3,
    }
}

fn sample_snapshot(track_id: &str) -> TrackFreezeSnapshot {
    let mut automation_lanes = BTreeMap::new();
    automation_lanes.insert(
        "gain".to_owned(),
        vec![
            TrackAutomationPoint {
                tick: 0,
                value_permille: 0,
            },
            TrackAutomationPoint {
                tick: 960,
                value_permille: -300,
            },
        ],
    );
    let mut sends_mdbfs = BTreeMap::new();
    sends_mdbfs.insert("bus-reverb".to_owned(), -12_000);

    let mut snapshot = TrackFreezeSnapshot {
        track_id: track_id.to_owned(),
        revision: 3,
        sample_rate_hz: 48_000,
        channel_count: 2,
        fader_gain_mdbfs: -2_500,
        pan_permille: 150,
        muted: false,
        soloed: true,
        plugin_slots: vec![
            TrackPluginSlot {
                slot_index: 2,
                plugin_id: "fx.reverb.plate".to_owned(),
                bypassed: false,
                preset_hash: 0x2222,
                state_blob_hash: 0xaaaa,
            },
            TrackPluginSlot {
                slot_index: 0,
                plugin_id: "fx.eq.parametric".to_owned(),
                bypassed: true,
                preset_hash: 0x1111,
                state_blob_hash: 0xbbbb,
            },
        ],
        automation_lanes,
        sends_mdbfs,
        snapshot_fingerprint: 0,
    };
    snapshot.snapshot_fingerprint = compute_snapshot_fingerprint(&snapshot);
    snapshot
}

fn sample_policy() -> TailProtectionPolicy {
    TailProtectionPolicy {
        sample_rate_hz: 48_000,
        silence_threshold_cdbfs: -6_000,
        min_tail_hold_frames: 1_024,
        max_tail_extension_frames: 4_096,
        fade_out_guard_frames: 512,
    }
}

#[test]
fn cache_payload_verification_passes_for_matching_bytes() {
    let payload = sample_payload();
    let entry = sample_entry(payload);
    let report = verify_cache_payload_bytes(&entry, payload, 48_000, 2, 48_000);
    assert_eq!(
        report,
        Ok(CacheIntegrityReport {
            verified_hash_fnv64: compute_fnv1a_64(payload),
            verified_byte_length: payload.len() as u64,
            verified_frame_count: 48_000,
        })
    );
}

#[test]
fn cache_payload_verification_rejects_tampered_bytes() {
    let payload = sample_payload();
    let entry = sample_entry(payload);
    let mut tampered = payload.to_vec();
    tampered[0] ^= 0xff;
    let err = verify_cache_payload_bytes(&entry, &tampered, 48_000, 2, 48_000);
    assert!(matches!(
        err,
        Err(FreezeSpecError::DigestHashMismatch { .. })
    ));
}

#[test]
fn cache_path_validation_blocks_traversal_and_absolute_paths() {
    assert!(validate_relative_cache_path("../escape.stem").is_err());
    assert!(validate_relative_cache_path("/abs/path.stem").is_err());
    assert!(validate_relative_cache_path("C:\\windows\\a.stem").is_err());
    assert!(validate_relative_cache_path("cache/stems/ok.stem").is_ok());
}

#[test]
fn state_transition_rules_enforce_lifecycle() {
    assert!(
        validate_state_transition(FreezeLifecycleState::Active, FreezeLifecycleState::Freezing)
            .is_ok()
    );
    assert!(
        validate_state_transition(
            FreezeLifecycleState::Frozen,
            FreezeLifecycleState::Unfreezing
        )
        .is_ok()
    );
    assert!(
        validate_state_transition(FreezeLifecycleState::Active, FreezeLifecycleState::Frozen)
            .is_err()
    );
}

#[test]
fn unfreeze_restore_plan_orders_plugins_and_verifies_fingerprint() {
    let snapshot = sample_snapshot("track-vocal-lead");
    let plan = build_unfreeze_restore_plan(&snapshot, FreezeLifecycleState::Frozen, false);
    assert!(plan.is_ok());
    if let Ok(resolved) = plan {
        assert_eq!(resolved.ordered_plugins[0].slot_index, 0);
        assert_eq!(resolved.ordered_plugins[1].slot_index, 2);
        assert!(resolved.ordered_plugins[0].bypassed);
        assert!(!resolved.used_invalidated_fallback);
        assert_eq!(resolved.verified_fingerprint, snapshot.snapshot_fingerprint);
    }
}

#[test]
fn unfreeze_restore_plan_rejects_invalidated_without_fallback() {
    let snapshot = sample_snapshot("track-vocal-lead");
    let err = build_unfreeze_restore_plan(&snapshot, FreezeLifecycleState::Invalidated, false);
    assert!(matches!(
        err,
        Err(FreezeSpecError::UnfreezeStateNotAllowed { .. })
    ));

    let allowed = build_unfreeze_restore_plan(&snapshot, FreezeLifecycleState::Invalidated, true);
    assert!(matches!(
        allowed,
        Ok(UnfreezeRestorePlan {
            used_invalidated_fallback: true,
            ..
        })
    ));
}

#[test]
fn unfreeze_rejects_unsorted_automation_and_tampered_fingerprint() {
    let mut snapshot = sample_snapshot("track-vocal-lead");
    if let Some(lane) = snapshot.automation_lanes.get_mut("gain") {
        lane.reverse();
    }
    snapshot.snapshot_fingerprint = compute_snapshot_fingerprint(&snapshot);
    let err = build_unfreeze_restore_plan(&snapshot, FreezeLifecycleState::Frozen, false);
    assert!(matches!(
        err,
        Err(FreezeSpecError::UnsortedAutomationLane { .. })
    ));

    let mut tampered = sample_snapshot("track-vocal-lead");
    tampered.fader_gain_mdbfs = 0;
    let fp_err = build_unfreeze_restore_plan(&tampered, FreezeLifecycleState::Frozen, false);
    assert!(matches!(
        fp_err,
        Err(FreezeSpecError::SnapshotFingerprintMismatch { .. })
    ));
}

#[test]
fn tail_protection_handles_natural_decay_clamp_and_abrupt_truncation() {
    let policy = sample_policy();
    let natural = evaluate_tail_protection(&policy, 10_000, 512, &[-2_400, -4_800, -6_200, -7_000]);
    assert_eq!(
        natural,
        Ok(TailProtectionDecision {
            mode: TailProtectionMode::NaturalDecayComplete,
            recommended_end_frame: 12_048,
            extension_frames: 2_048,
            fade_out_frames: 0,
            truncated_warning: false,
        })
    );

    let clamped = evaluate_tail_protection(
        &policy,
        10_000,
        1_024,
        &[-1_000, -1_200, -1_500, -1_800, -2_000],
    );
    assert_eq!(
        clamped,
        Ok(TailProtectionDecision {
            mode: TailProtectionMode::ClampedWithFadeOut,
            recommended_end_frame: 14_096,
            extension_frames: 4_096,
            fade_out_frames: 512,
            truncated_warning: true,
        })
    );

    let abrupt = evaluate_tail_protection(&policy, 10_000, 512, &[-1_500, -2_200]);
    assert!(matches!(
        abrupt,
        Err(FreezeSpecError::TailTruncatedAbruptly { .. })
    ));
}

#[test]
fn registry_detects_key_collisions_and_orphaned_cache_keys() {
    let mut registry = FreezeCacheRegistry::new();
    let payload = sample_payload();
    let entry_a = sample_entry(payload);
    let snapshot_a = sample_snapshot("track-vocal-lead");
    assert!(registry.register_frozen_track(entry_a, snapshot_a).is_ok());

    let mut entry_b = sample_entry(payload);
    entry_b.track_id = "track-vocal-double".to_owned();
    let snapshot_b = sample_snapshot("track-vocal-double");
    let collision = registry.register_frozen_track(entry_b, snapshot_b);
    assert!(matches!(
        collision,
        Err(FreezeSpecError::CacheKeyCollision { .. })
    ));

    let mut disk_keys = BTreeSet::new();
    disk_keys.insert("stem-v1-vocal-lead".to_owned());
    disk_keys.insert("stem-v0-stale-orphan".to_owned());
    assert_eq!(
        registry.collect_orphaned_cache_keys(&disk_keys),
        vec!["stem-v0-stale-orphan".to_owned()]
    );

    assert!(registry.mark_invalidated("track-vocal-lead").is_ok());
    let plan = registry.unregister_and_plan_unfreeze("track-vocal-lead", true);
    assert!(plan.is_ok());
    assert_eq!(
        registry.collect_orphaned_cache_keys(&disk_keys),
        vec![
            "stem-v0-stale-orphan".to_owned(),
            "stem-v1-vocal-lead".to_owned()
        ]
    );
}
