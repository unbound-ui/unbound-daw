use super::*;

#[test]
fn test_default_policy_and_labels_zh() {
    let policy = ElasticStretchPolicy::default_for_algorithm(
        StretchAlgorithm::Polyphonic,
        48_000,
        96_000,
        120_000,
    );
    assert!(policy.is_ok());
    if let Ok(p) = policy {
        assert_eq!(p.pitch_mode, PitchPreserveMode::PreservePitch);
        assert_eq!(p.algorithm.label_zh(), "复音平滑");
        assert_eq!(p.pitch_mode.label_zh(), "保持音高");
        assert_eq!(p.transient_mode.label_zh(), "瞬态硬锁定");
        assert_eq!(AnchorOrigin::UserPinned.label_zh(), "手动固定");
    }
}

#[test]
fn test_varispeed_rejects_preserve_pitch() {
    let policy = ElasticStretchPolicy {
        algorithm: StretchAlgorithm::Varispeed,
        pitch_mode: PitchPreserveMode::PreservePitch,
        transient_mode: TransientProtectMode::Bypass,
        sample_rate_hz: 48_000,
        source_total_frames: 48_000,
        target_total_frames: 96_000,
        ratio_bounds: StretchRatioBounds::standard(),
        pitch_shift_semitones: 0.0,
        formant_shift_semitones: 0.0,
    };
    let err = validate_policy(&policy).err();
    assert_eq!(
        err,
        Some(ElasticStretchError::IncompatibleVarispeedPitchMode)
    );
    if let Some(e) = err {
        assert_eq!(e.to_string(), "变速模式仅支持随拉伸变速变调");
    }
}

#[test]
fn test_hard_lock_transient_anchor_plan_and_mapping() {
    let policy = ElasticStretchPolicy::default_for_algorithm(
        StretchAlgorithm::Rhythmic,
        48_000,
        100_000,
        120_000,
    );
    assert!(policy.is_ok());
    let Ok(policy) = policy else { return };
    let anchors = [
        TransientAnchor {
            anchor_id: 1,
            source_frame: 20_000,
            target_frame: 24_000,
            strength: 1.0,
            protect_window_frames: 2_000,
            origin: AnchorOrigin::AutoDetected,
        },
        TransientAnchor {
            anchor_id: 2,
            source_frame: 60_000,
            target_frame: 72_000,
            strength: 0.9,
            protect_window_frames: 3_000,
            origin: AnchorOrigin::UserPinned,
        },
    ];
    let plan_result = build_elastic_stretch_plan(&policy, &anchors);
    assert!(plan_result.is_ok());
    let Ok(plan) = plan_result else { return };

    assert_eq!(plan.protected_anchor_count, 2);
    assert_eq!(plan.total_source_frames, 100_000);
    assert_eq!(plan.total_target_frames, 120_000);
    assert_eq!(estimate_max_transient_drift_frames(&plan, &anchors), 0);

    let protected_segs: Vec<&ElasticSegmentPlan> = plan
        .segments
        .iter()
        .filter(|s| s.is_transient_protected)
        .collect();
    assert_eq!(protected_segs.len(), 2);
    for seg in protected_segs {
        assert!((seg.stretch_ratio - 1.0).abs() < 1e-6);
    }

    assert_eq!(map_source_frame_to_target(&plan, 20_000), Ok(24_000));
    assert_eq!(map_source_frame_to_target(&plan, 21_000), Ok(25_000));
    assert_eq!(map_source_frame_to_target(&plan, 60_000), Ok(72_000));
    assert_eq!(map_source_frame_to_target(&plan, 100_000), Ok(120_000));
    assert_eq!(map_target_frame_to_source(&plan, 24_000), Ok(20_000));
    assert_eq!(map_target_frame_to_source(&plan, 72_000), Ok(60_000));
    assert_eq!(map_target_frame_to_source(&plan, 120_000), Ok(100_000));
}

#[test]
fn test_soft_window_and_bypass_modes() {
    let base = ElasticStretchPolicy::default_for_algorithm(
        StretchAlgorithm::Polyphonic,
        48_000,
        100_000,
        150_000,
    );
    assert!(base.is_ok());
    let Ok(mut soft_policy) = base else { return };
    soft_policy.transient_mode = TransientProtectMode::SoftWindow;

    let anchors = [TransientAnchor {
        anchor_id: 10,
        source_frame: 20_000,
        target_frame: 30_000,
        strength: 0.5,
        protect_window_frames: 4_000,
        origin: AnchorOrigin::DownbeatLocked,
    }];
    let soft_plan = build_elastic_stretch_plan(&soft_policy, &anchors);
    assert!(soft_plan.is_ok());
    if let Ok(plan) = soft_plan {
        assert_eq!(plan.protected_anchor_count, 1);
        let seg = plan.segments.iter().find(|s| s.is_transient_protected);
        assert!(seg.is_some());
        if let Some(s) = seg {
            assert!(s.stretch_ratio > 1.0 && s.stretch_ratio < 1.5);
        }
    }

    soft_policy.transient_mode = TransientProtectMode::Bypass;
    let bypass_plan = build_elastic_stretch_plan(&soft_policy, &anchors);
    assert!(bypass_plan.is_ok());
    if let Ok(plan) = bypass_plan {
        assert_eq!(plan.protected_anchor_count, 0);
        assert!(plan.segments.iter().all(|s| !s.is_transient_protected));
    }
}

#[test]
fn test_pitch_preservation_and_bpm_ratio() {
    let ratio = compute_ratio_from_bpm(120.0, 96.0);
    assert!(ratio.is_ok());
    if let Ok(r) = ratio {
        assert!((r - 1.25).abs() < 1e-6);
    }

    let preserved = compute_effective_pitch_semitones(
        StretchAlgorithm::Polyphonic,
        PitchPreserveMode::PreservePitch,
        2.0,
        3.0,
    );
    assert!((preserved - 3.0).abs() < 1e-6);

    let shifted = compute_effective_pitch_semitones(
        StretchAlgorithm::Varispeed,
        PitchPreserveMode::FollowStretchRatio,
        2.0,
        0.0,
    );
    assert!((shifted - (-12.0)).abs() < 1e-6);

    let octave_up = pitch_ratio_from_semitones(12.0);
    assert!(octave_up.is_ok());
    if let Ok(r) = octave_up {
        assert!((r - 2.0).abs() < 1e-6);
    }
}

#[test]
fn test_anchor_validation_errors_zh() {
    let policy = ElasticStretchPolicy::default_for_algorithm(
        StretchAlgorithm::Polyphonic,
        48_000,
        100_000,
        100_000,
    );
    assert!(policy.is_ok());
    let Ok(policy) = policy else { return };

    let dup = [
        TransientAnchor {
            anchor_id: 7,
            source_frame: 10_000,
            target_frame: 10_000,
            strength: 0.8,
            protect_window_frames: 500,
            origin: AnchorOrigin::AutoDetected,
        },
        TransientAnchor {
            anchor_id: 7,
            source_frame: 30_000,
            target_frame: 30_000,
            strength: 0.8,
            protect_window_frames: 500,
            origin: AnchorOrigin::AutoDetected,
        },
    ];
    let dup_err = build_elastic_stretch_plan(&policy, &dup).err();
    assert_eq!(
        dup_err,
        Some(ElasticStretchError::DuplicateAnchorId { anchor_id: 7 })
    );

    let overlap = [
        TransientAnchor {
            anchor_id: 1,
            source_frame: 10_000,
            target_frame: 10_000,
            strength: 1.0,
            protect_window_frames: 6_000,
            origin: AnchorOrigin::AutoDetected,
        },
        TransientAnchor {
            anchor_id: 2,
            source_frame: 15_000,
            target_frame: 15_000,
            strength: 1.0,
            protect_window_frames: 1_000,
            origin: AnchorOrigin::AutoDetected,
        },
    ];
    let overlap_err = build_elastic_stretch_plan(&policy, &overlap).err();
    assert_eq!(
        overlap_err,
        Some(ElasticStretchError::OverlappingProtectWindow {
            previous_id: 1,
            current_id: 2,
        })
    );

    let out_of_range = ElasticStretchPolicy {
        target_total_frames: 500_000,
        ..policy.clone()
    };
    let ratio_err = build_elastic_stretch_plan(&out_of_range, &[]).err();
    assert!(matches!(
        ratio_err,
        Some(ElasticStretchError::StretchRatioOutOfRange { .. })
    ));

    let bad_strength = [TransientAnchor {
        anchor_id: 3,
        source_frame: 10_000,
        target_frame: 10_000,
        strength: 1.5,
        protect_window_frames: 100,
        origin: AnchorOrigin::UserPinned,
    }];
    let strength_err = build_elastic_stretch_plan(&policy, &bad_strength).err();
    assert!(matches!(
        strength_err,
        Some(ElasticStretchError::InvalidAnchorStrength { .. })
    ));
}
