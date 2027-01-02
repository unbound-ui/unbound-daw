use super::{
    DiskReferenceState, EffectTailHint, FreezeBounceAssetId, FreezeDiskReference,
    FreezeTailSpecError, FreezeTrackId, InsertEffectId, TailDetectionMode, TrackFreezeRequest,
    UnfreezeAction, audit_freeze_snapshot, can_delete_disk_asset, compute_freeze_tail_plan,
    default_policy_config, estimate_auto_silence_tail_frames, expected_pcm_bytes,
    frames_to_ms_floor, ms_to_frames_ceil, plan_lock_acquire, plan_unfreeze_release,
    validate_checksum_hex, validate_disk_reference, validate_relative_asset_path,
};

fn sample_request(tail_mode: TailDetectionMode) -> TrackFreezeRequest {
    TrackFreezeRequest {
        track_id: FreezeTrackId(10),
        track_name: "主唱轨".to_string(),
        is_frozen: false,
        is_locked: false,
        is_record_armed: false,
        content_start_frames: 0,
        content_end_frames: 48_000,
        sample_rate_hz: 48_000,
        channels: 2,
        bit_depth: 24,
        tail_mode,
        effects: vec![
            EffectTailHint {
                effect_id: InsertEffectId(1),
                plugin_name: "大厅混响".to_string(),
                is_bypassed: false,
                reported_tail_ms: 2_500,
                is_infinite_tail: false,
                has_sidechain_input: false,
                latency_samples: 128,
            },
            EffectTailHint {
                effect_id: InsertEffectId(2),
                plugin_name: "旁通延时".to_string(),
                is_bypassed: true,
                reported_tail_ms: 9_000,
                is_infinite_tail: true,
                has_sidechain_input: true,
                latency_samples: 512,
            },
        ],
    }
}

fn sample_asset() -> FreezeDiskReference {
    FreezeDiskReference {
        asset_id: FreezeBounceAssetId(501),
        track_id: FreezeTrackId(10),
        relative_path: "freeze/track_10_rev1.wav".to_string(),
        sample_rate_hz: 48_000,
        channels: 2,
        bit_depth: 24,
        frame_count: 168_000,
        file_size_bytes: 168_000 * 6 + 44,
        checksum_hex: "0123456789abcdef".to_string(),
        ref_count: 0,
        lock_state: DiskReferenceState::Unlocked,
        lock_holder_token: None,
        expected_tail_frames: 120_000,
        content_frames: 48_000,
    }
}

#[test]
fn frame_and_ms_conversion_roundtrip() {
    let frames = ms_to_frames_ceil(2_500, 48_000);
    assert_eq!(frames, Ok(120_000));
    let ms = frames_to_ms_floor(120_000, 48_000);
    assert_eq!(ms, Ok(2_500));
    assert_eq!(ms_to_frames_ceil(1, 44_100), Ok(45));
    assert_eq!(expected_pcm_bytes(100, 2, 24), Ok(600));
}

#[test]
fn tail_plan_ignores_bypassed_effects_and_caps_infinite() {
    let policy = default_policy_config();
    let req = sample_request(TailDetectionMode::AutoSilenceThreshold {
        threshold_dbfs: -72.0,
        hold_ms: 250,
        max_tail_ms: 10_000,
    });
    let plan = compute_freeze_tail_plan(&req, &policy);
    assert!(plan.is_ok());
    if let Ok(result) = plan {
        assert_eq!(result.effective_tail_ms, 2_500);
        assert_eq!(result.effective_tail_frames, 120_000);
        assert_eq!(result.total_bounce_frames, 168_000);
        assert_eq!(result.total_latency_samples, 128);
        assert!(!result.has_infinite_tail_effect);
        assert!(!result.has_sidechain_dependency);
        assert!(!result.capped_by_max_tail);
    }

    let mut inf_req = sample_request(TailDetectionMode::HybridMinFloor {
        floor_ms: 1_000,
        threshold_dbfs: -66.0,
        hold_ms: 200,
        max_tail_ms: 6_000,
    });
    inf_req.effects.push(EffectTailHint {
        effect_id: InsertEffectId(3),
        plugin_name: "无限反馈延时".to_string(),
        is_bypassed: false,
        reported_tail_ms: 15_000,
        is_infinite_tail: true,
        has_sidechain_input: true,
        latency_samples: 64,
    });
    let inf_plan = compute_freeze_tail_plan(&inf_req, &policy);
    assert!(inf_plan.is_ok());
    if let Ok(result) = inf_plan {
        assert_eq!(result.effective_tail_ms, 6_000);
        assert!(result.has_infinite_tail_effect);
        assert!(result.has_sidechain_dependency);
        assert!(result.capped_by_max_tail);
        assert_eq!(result.total_latency_samples, 192);
    }
}

#[test]
fn request_validation_rejects_locked_frozen_and_armed_tracks() {
    let policy = default_policy_config();

    let mut frozen = sample_request(TailDetectionMode::FixedDurationMs(500));
    frozen.is_frozen = true;
    assert_eq!(
        compute_freeze_tail_plan(&frozen, &policy),
        Err(FreezeTailSpecError::TrackAlreadyFrozen(FreezeTrackId(10)))
    );

    let mut locked = sample_request(TailDetectionMode::FixedDurationMs(500));
    locked.is_locked = true;
    assert_eq!(
        compute_freeze_tail_plan(&locked, &policy),
        Err(FreezeTailSpecError::TrackLocked(FreezeTrackId(10)))
    );

    let mut armed = sample_request(TailDetectionMode::FixedDurationMs(500));
    armed.is_record_armed = true;
    assert_eq!(
        compute_freeze_tail_plan(&armed, &policy),
        Err(FreezeTailSpecError::TrackRecordArmed(FreezeTrackId(10)))
    );
}

#[test]
fn auto_silence_envelope_detection_works_and_caps() {
    let envelope = vec![-18.0, -32.0, -55.0, -74.0, -76.0, -80.0, -90.0];
    let detected = estimate_auto_silence_tail_frames(&envelope, 4_800, 48_000, -72.0, 200, 5_000);
    assert_eq!(detected, Ok(24_000));

    let loud_envelope = vec![-12.0; 20];
    let capped = estimate_auto_silence_tail_frames(&loud_envelope, 4_800, 48_000, -72.0, 200, 500);
    assert_eq!(capped, Ok(24_000));

    let bad = estimate_auto_silence_tail_frames(&[f64::NAN], 4_800, 48_000, -72.0, 200, 5_000);
    assert_eq!(bad, Err(FreezeTailSpecError::NonFiniteEnvelopeValue));
}

#[test]
fn relative_path_and_checksum_validation() {
    assert!(validate_relative_asset_path("freeze/track_10_rev1.wav").is_ok());
    assert!(validate_relative_asset_path("../escape.wav").is_err());
    assert!(validate_relative_asset_path("/abs/path.wav").is_err());
    assert!(validate_relative_asset_path("C:/win/path.wav").is_err());
    assert!(validate_relative_asset_path("freeze\\slash.wav").is_err());

    assert!(validate_checksum_hex("0123456789abcdef").is_ok());
    assert!(validate_checksum_hex(&"a".repeat(64)).is_ok());
    assert!(validate_checksum_hex("xyz").is_err());
}

#[test]
fn disk_reference_lock_and_release_lifecycle() {
    let policy = default_policy_config();
    let asset = sample_asset();
    assert!(validate_disk_reference(&asset, &policy).is_ok());
    assert!(can_delete_disk_asset(&asset));

    let acquire = plan_lock_acquire(&asset, "session-a", &policy);
    assert!(acquire.is_ok());
    if let Ok(plan) = acquire {
        assert_eq!(plan.next_state, DiskReferenceState::ReadLocked);
        assert_eq!(plan.new_ref_count, 1);
        assert!(!plan.should_delete_disk_file);
    }

    let mut locked_asset = asset.clone();
    locked_asset.lock_state = DiskReferenceState::ReadLocked;
    locked_asset.ref_count = 1;
    locked_asset.lock_holder_token = Some("session-a".to_string());
    assert!(!can_delete_disk_asset(&locked_asset));

    assert_eq!(
        plan_lock_acquire(&locked_asset, "session-b", &policy),
        Err(FreezeTailSpecError::LockAlreadyHeld {
            asset_id: FreezeBounceAssetId(501),
            holder: "session-a".to_string(),
        })
    );

    let release_mismatch = plan_unfreeze_release(
        &locked_asset,
        "session-b",
        UnfreezeAction::ReleaseAndDeleteIfZeroRef,
    );
    assert_eq!(
        release_mismatch,
        Err(FreezeTailSpecError::LockTokenMismatch {
            asset_id: FreezeBounceAssetId(501),
        })
    );

    let release_ok = plan_unfreeze_release(
        &locked_asset,
        "session-a",
        UnfreezeAction::ReleaseAndDeleteIfZeroRef,
    );
    assert!(release_ok.is_ok());
    if let Ok(plan) = release_ok {
        assert_eq!(plan.next_state, DiskReferenceState::Orphaned);
        assert_eq!(plan.new_ref_count, 0);
        assert!(plan.should_delete_disk_file);
    }

    let archive_ok = plan_unfreeze_release(
        &locked_asset,
        "session-a",
        UnfreezeAction::ArchiveBeforeRelease,
    );
    assert!(archive_ok.is_ok());
    if let Ok(plan) = archive_ok {
        assert_eq!(plan.next_state, DiskReferenceState::PinnedArchive);
        assert!(!plan.should_delete_disk_file);
    }
}

#[test]
fn lock_requires_checksum_and_matching_frame_size() {
    let policy = default_policy_config();
    let mut no_checksum = sample_asset();
    no_checksum.checksum_hex = String::new();
    assert_eq!(
        plan_lock_acquire(&no_checksum, "tok", &policy),
        Err(FreezeTailSpecError::MissingChecksumOnLock(
            FreezeBounceAssetId(501)
        ))
    );

    let mut short_file = sample_asset();
    short_file.file_size_bytes = 100;
    assert_eq!(
        validate_disk_reference(&short_file, &policy),
        Err(FreezeTailSpecError::InsufficientFileSize {
            expected_min: 168_000 * 6,
            actual: 100,
        })
    );

    let mut bad_frames = sample_asset();
    bad_frames.frame_count = 160_000;
    assert_eq!(
        validate_disk_reference(&bad_frames, &policy),
        Err(FreezeTailSpecError::FrameCountMismatch {
            content_plus_tail: 168_000,
            actual: 160_000,
        })
    );
}

#[test]
fn audit_snapshot_aggregates_warnings_and_disk_bytes() {
    let policy = default_policy_config();
    let mut req = sample_request(TailDetectionMode::HybridMinFloor {
        floor_ms: 500,
        threshold_dbfs: -72.0,
        hold_ms: 250,
        max_tail_ms: 8_000,
    });
    req.effects.push(EffectTailHint {
        effect_id: InsertEffectId(9),
        plugin_name: "闪烁混响".to_string(),
        is_bypassed: false,
        reported_tail_ms: 12_000,
        is_infinite_tail: true,
        has_sidechain_input: true,
        latency_samples: 256,
    });

    let mut asset = sample_asset();
    asset.lock_state = DiskReferenceState::ReadLocked;
    asset.ref_count = 1;
    asset.lock_holder_token = Some("holder-1".to_string());

    let report = audit_freeze_snapshot(&[req], &[asset], &policy);
    assert!(report.is_ok());
    if let Ok(r) = report {
        assert_eq!(r.total_tracks_checked, 1);
        assert_eq!(r.total_assets_checked, 1);
        assert_eq!(r.locked_asset_count, 1);
        assert_eq!(r.orphaned_asset_count, 0);
        assert_eq!(r.total_disk_bytes, 168_000 * 6 + 44);
        assert_eq!(r.warnings_zh.len(), 2);
        assert!(r.active_lock_tokens.contains("holder-1"));
    }
}

#[test]
fn error_messages_are_simplified_chinese() {
    let err = FreezeTailSpecError::TrackLocked(FreezeTrackId(7));
    let msg = err.to_string();
    assert!(msg.contains("轨道 7"));
    assert!(msg.contains("已锁定"));
}
