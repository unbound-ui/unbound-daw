use super::*;

fn make_marker(
    id: &str,
    source_sample: u64,
    target_tick: u64,
    strength: u16,
    origin: MarkerOrigin,
    lock_state: MarkerLockState,
) -> WarpMarker {
    WarpMarker {
        marker_id: id.to_string(),
        source_sample,
        target_tick,
        transient_strength_per_mille: strength,
        origin,
        lock_state,
    }
}

#[test]
fn grid_division_ticks_exact() {
    assert_eq!(GridDivision::Whole.ticks_per_division(960), Ok(3_840));
    assert_eq!(GridDivision::Quarter.ticks_per_division(960), Ok(960));
    assert_eq!(GridDivision::Sixteenth.ticks_per_division(960), Ok(240));
    assert_eq!(GridDivision::EighthTriplet.ticks_per_division(960), Ok(640));
    assert_eq!(
        GridDivision::SixteenthTriplet.ticks_per_division(960),
        Ok(320)
    );
    assert!(GridDivision::Sixteenth.ticks_per_division(2).is_err());
    assert!(GridDivision::Quarter.ticks_per_division(0).is_err());
}

#[test]
fn timing_conversion_roundtrip() {
    let ctx = WarpTimingContext {
        sample_rate_hz: 48_000,
        tempo_bpm_milli: 120_000,
        ppq: 960,
        clip_start_tick: 0,
        clip_duration_samples: 192_000,
    };
    let ticks = samples_to_ticks(&ctx, 24_000);
    assert_eq!(ticks, Ok(960));
    let samples = ticks_to_samples(&ctx, 960);
    assert_eq!(samples, Ok(24_000));
}

#[test]
fn validation_rejects_bad_context_and_config() {
    let bad_ctx = WarpTimingContext {
        sample_rate_hz: 1_000,
        ..WarpTimingContext::default()
    };
    assert!(matches!(
        validate_timing_context(&bad_ctx),
        Err(ElasticValidationError::InvalidSampleRate { .. })
    ));

    let bad_strength = ElasticQuantizeConfig {
        strength_percent: 120,
        ..ElasticQuantizeConfig::default()
    };
    assert!(matches!(
        validate_quantize_config(&bad_strength),
        Err(ElasticValidationError::InvalidStrengthPercent { .. })
    ));

    let bad_swing = ElasticQuantizeConfig {
        swing_percent: 40,
        ..ElasticQuantizeConfig::default()
    };
    assert!(matches!(
        validate_quantize_config(&bad_swing),
        Err(ElasticValidationError::InvalidSwingPercent { .. })
    ));

    let inverted = ElasticQuantizeConfig {
        min_stretch_ratio_milli: 900,
        max_stretch_ratio_milli: 1_000,
        ..ElasticQuantizeConfig::default()
    };
    assert!(validate_quantize_config(&inverted).is_ok());

    let bad_max = ElasticQuantizeConfig {
        min_stretch_ratio_milli: 500,
        max_stretch_ratio_milli: 900,
        ..ElasticQuantizeConfig::default()
    };
    assert!(matches!(
        validate_quantize_config(&bad_max),
        Err(ElasticValidationError::InvalidMaxStretchRatio { .. })
    ));
}

#[test]
fn swing_grid_snapping_modes() {
    let ctx = WarpTimingContext::default();
    let cfg = ElasticQuantizeConfig {
        division: GridDivision::Sixteenth,
        swing_percent: 60,
        mode: QuantizeMode::Nearest,
        ..ElasticQuantizeConfig::default()
    };
    assert_eq!(compute_swing_grid_tick(&ctx, &cfg, 260), Ok(288));
    assert_eq!(compute_swing_grid_tick(&ctx, &cfg, 100), Ok(0));

    let ceil_cfg = ElasticQuantizeConfig {
        mode: QuantizeMode::Ceil,
        ..cfg.clone()
    };
    assert_eq!(compute_swing_grid_tick(&ctx, &ceil_cfg, 100), Ok(288));

    let floor_cfg = ElasticQuantizeConfig {
        mode: QuantizeMode::Floor,
        ..cfg
    };
    assert_eq!(compute_swing_grid_tick(&ctx, &floor_cfg, 260), Ok(0));
}

#[test]
fn quantize_plan_moves_and_respects_guards() {
    let ctx = WarpTimingContext::default();
    let cfg = ElasticQuantizeConfig {
        strength_percent: 100,
        transient_threshold_per_mille: 300,
        preserve_boundary_anchors: true,
        respect_locked_markers: true,
        ..ElasticQuantizeConfig::default()
    };
    let markers = vec![
        make_marker(
            "start",
            0,
            0,
            1_000,
            MarkerOrigin::AnchoredBoundary,
            MarkerLockState::ProtectedAnchor,
        ),
        make_marker(
            "t1",
            6_000,
            265,
            800,
            MarkerOrigin::TransientDetected,
            MarkerLockState::Unlocked,
        ),
        make_marker(
            "pinned",
            12_000,
            505,
            900,
            MarkerOrigin::UserManual,
            MarkerLockState::Pinned,
        ),
        make_marker(
            "weak",
            18_000,
            745,
            150,
            MarkerOrigin::TransientDetected,
            MarkerLockState::Unlocked,
        ),
        make_marker(
            "end",
            48_000,
            1_920,
            1_000,
            MarkerOrigin::AnchoredBoundary,
            MarkerLockState::ProtectedAnchor,
        ),
    ];

    let plan = match plan_elastic_warp_quantize("clip-01", &ctx, &cfg, &markers) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };

    assert_eq!(plan.moved_count, 1);
    assert_eq!(plan.skipped_count, 4);
    assert_eq!(plan.markers[1].target_tick, 240);
    assert_eq!(plan.markers[2].target_tick, 505);
    assert_eq!(plan.markers[3].target_tick, 745);
    assert!(plan.skipped_marker_ids.contains("pinned"));
    assert!(plan.skipped_marker_ids.contains("weak"));
    assert_eq!(plan.blocking_count, 0);
    let summary = summarize_plan_zh(&plan);
    assert!(summary.contains("clip-01"));
    assert!(summary.contains("节奏"));
}

#[test]
fn displacement_clamp_and_partial_strength() {
    let ctx = WarpTimingContext::default();
    let cfg = ElasticQuantizeConfig {
        strength_percent: 50,
        max_displacement_ticks: 10,
        ..ElasticQuantizeConfig::default()
    };
    let markers = vec![
        make_marker(
            "m0",
            0,
            0,
            1_000,
            MarkerOrigin::AnchoredBoundary,
            MarkerLockState::ProtectedAnchor,
        ),
        make_marker(
            "m1",
            6_000,
            300,
            900,
            MarkerOrigin::TransientDetected,
            MarkerLockState::Unlocked,
        ),
        make_marker(
            "m2",
            24_000,
            960,
            1_000,
            MarkerOrigin::AnchoredBoundary,
            MarkerLockState::ProtectedAnchor,
        ),
    ];

    let plan = match plan_elastic_warp_quantize("clip-clamp", &ctx, &cfg, &markers) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert_eq!(plan.clamped_count, 1);
    assert_eq!(plan.markers[1].target_tick, 290);
    assert_eq!(plan.warning_count, 1);
}

#[test]
fn monotonic_guard_prevents_inversion() {
    let ctx = WarpTimingContext::default();
    let cfg = ElasticQuantizeConfig::default();
    let markers = vec![
        make_marker(
            "m0",
            0,
            0,
            1_000,
            MarkerOrigin::AnchoredBoundary,
            MarkerLockState::ProtectedAnchor,
        ),
        make_marker(
            "m1",
            5_500,
            220,
            900,
            MarkerOrigin::TransientDetected,
            MarkerLockState::Unlocked,
        ),
        make_marker(
            "m2",
            6_000,
            235,
            900,
            MarkerOrigin::UserManual,
            MarkerLockState::Pinned,
        ),
        make_marker(
            "m3",
            24_000,
            960,
            1_000,
            MarkerOrigin::AnchoredBoundary,
            MarkerLockState::ProtectedAnchor,
        ),
    ];

    let plan = match plan_elastic_warp_quantize("clip-mono", &ctx, &cfg, &markers) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert_eq!(plan.blocking_count, 1);
    assert_eq!(plan.markers[1].target_tick, 220);
    assert!(verify_monotonic_targets(&plan.markers).is_ok());
}

#[test]
fn segment_stretch_ratio_detection_and_marker_ops() {
    let ctx = WarpTimingContext::default();
    let cfg = ElasticQuantizeConfig {
        min_stretch_ratio_milli: 500,
        max_stretch_ratio_milli: 2_000,
        ..ElasticQuantizeConfig::default()
    };
    let markers = vec![
        make_marker(
            "a",
            0,
            0,
            1_000,
            MarkerOrigin::AnchoredBoundary,
            MarkerLockState::ProtectedAnchor,
        ),
        make_marker(
            "b",
            6_000,
            960,
            900,
            MarkerOrigin::UserManual,
            MarkerLockState::Unlocked,
        ),
    ];
    let segments = match compute_segment_metrics(&ctx, &cfg, &markers) {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    let bad = detect_overstretched_segments(&segments);
    assert_eq!(bad.len(), 1);
    assert_eq!(bad[0].stretch_ratio_milli, 4_000);

    let rolled = match rollback_marker_to_source_tick(&ctx, &markers[1]) {
        Ok(m) => m,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert_eq!(rolled.target_tick, 240);

    let inserted = insert_warp_marker(
        &ctx,
        &markers,
        make_marker(
            "mid",
            3_000,
            120,
            700,
            MarkerOrigin::TransientDetected,
            MarkerLockState::Unlocked,
        ),
    );
    assert!(inserted.is_ok());
    assert!(matches!(
        remove_warp_marker(&markers, "a", true),
        Err(ElasticValidationError::AnchoredMarkerCannotRemove { .. })
    ));
    assert_eq!(
        remove_warp_marker(&markers, "b", true).map(|v| v.len()),
        Ok(1)
    );
}
