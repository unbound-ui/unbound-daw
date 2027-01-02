use super::*;

fn make_default_grid(length: u64) -> Result<ElasticWarpGridSpec, ElasticWarpError> {
    let policy = ElasticStretchPolicy::default_for_length(length);
    ElasticWarpGridSpec::new_with_boundary_markers(
        ClipId(100),
        policy,
        StretchMarkerId(1),
        StretchMarkerId(2),
    )
}

#[test]
fn test_policy_defaults_and_validation() -> Result<(), ElasticWarpError> {
    let mut policy = ElasticStretchPolicy::default_for_length(48_000);
    policy.validate()?;
    assert!((policy.ratio_bounds.min_ratio - 0.25).abs() < 1e-12);
    assert!((policy.ratio_bounds.max_ratio - 4.0).abs() < 1e-12);

    policy.sample_rate_hz = 0;
    assert!(policy.validate().is_err());

    let mut bad_len = ElasticStretchPolicy::default_for_length(0);
    assert!(bad_len.validate().is_err());
    bad_len.source_length_samples = 32;
    assert!(bad_len.validate().is_err());

    let mut bad_ratio = ElasticStretchPolicy::default_for_length(48_000);
    bad_ratio.ratio_bounds.min_ratio = 1.5;
    assert!(bad_ratio.validate().is_err());

    let mut bad_ratio_floor = ElasticStretchPolicy::default_for_length(48_000);
    bad_ratio_floor.ratio_bounds.min_ratio = 0.01;
    assert!(bad_ratio_floor.validate().is_err());

    let mut bad_slope = ElasticStretchPolicy::default_for_length(48_000);
    bad_slope.ratio_bounds.max_slope_magnitude = 1.0;
    assert!(bad_slope.validate().is_err());

    let mut bad_tension = ElasticStretchPolicy::default_for_length(48_000);
    bad_tension.ratio_bounds.max_smooth_tension = 0.99;
    assert!(bad_tension.validate().is_err());

    let mut bad_gap = ElasticStretchPolicy::default_for_length(48_000);
    bad_gap.min_source_gap_samples = 0;
    assert!(bad_gap.validate().is_err());

    let mut bad_tol = ElasticStretchPolicy::default_for_length(48_000);
    bad_tol.transient_unity_tolerance = 0.2;
    assert!(bad_tol.validate().is_err());

    let mut bad_eps = ElasticStretchPolicy::default_for_length(48_000);
    bad_eps.numeric_epsilon = 0.0;
    assert!(bad_eps.validate().is_err());
    Ok(())
}

#[test]
fn test_dual_monotonic_constant_mapping_and_roundtrip() -> Result<(), ElasticWarpError> {
    let mut grid = make_default_grid(48_000)?;
    assert_eq!(grid.clip_id(), ClipId(100));
    assert_eq!(grid.ordered_markers().len(), 2);

    grid.insert_marker(StretchMarker::new(StretchMarkerId(3), 24_000, 12_000))?;
    assert_eq!(grid.ordered_markers().len(), 3);

    let segs = grid.build_segments()?;
    assert_eq!(segs.len(), 2);
    assert!((segs[0].average_ratio - 2.0).abs() < 1e-9);
    assert!((segs[1].average_ratio - (24_000.0 / 36_000.0)).abs() < 1e-9);

    for step in 0..=48 {
        let tl = (step as f64) * 1_000.0;
        let fwd = grid.map_timeline_to_source(tl)?;
        let rev = grid.map_source_to_timeline(fwd.source_pos)?;
        assert!((rev.timeline_pos - tl).abs() < 1e-6);
    }

    assert!(grid.map_timeline_to_source(-10.0).is_err());
    assert!(grid.map_timeline_to_source(f64::NAN).is_err());
    assert!(grid.map_source_to_timeline(60_000.0).is_err());
    assert!(grid.map_source_to_timeline(f64::INFINITY).is_err());
    Ok(())
}

#[test]
fn test_linear_slope_and_smooth_scurve_inverse_precision() -> Result<(), ElasticWarpError> {
    let mut grid = make_default_grid(96_000)?;
    grid.insert_marker(StretchMarker::new(StretchMarkerId(3), 48_000, 48_000))?;

    grid.set_marker_curve(
        StretchMarkerId(1),
        StretchSlopeCurve::LinearSlope { slope: 0.45 },
    )?;
    grid.set_marker_curve(
        StretchMarkerId(3),
        StretchSlopeCurve::SmoothSCurve { tension: -0.5 },
    )?;

    let segs = grid.build_segments()?;
    assert!((segs[0].min_instant_ratio - 0.55).abs() < 1e-9);
    assert!((segs[0].max_instant_ratio - 1.45).abs() < 1e-9);
    assert!((segs[1].min_instant_ratio - 0.5).abs() < 1e-9);
    assert!((segs[1].max_instant_ratio - 1.25).abs() < 1e-9);

    let mut prev_source = -1.0_f64;
    for i in 0..=96 {
        let tl = (i as f64) * 1_000.0;
        let q_fwd = grid.map_timeline_to_source(tl)?;
        assert!(q_fwd.source_pos > prev_source);
        prev_source = q_fwd.source_pos;
        let q_inv = grid.map_source_to_timeline(q_fwd.source_pos)?;
        assert!((q_inv.timeline_pos - tl).abs() < 1e-6);
    }

    let neg_slope_curve = StretchSlopeCurve::LinearSlope { slope: -0.35 };
    for k in 0..=20 {
        let u = (k as f64) / 20.0;
        let v = neg_slope_curve.eval_normalized_position(u);
        let u_back = neg_slope_curve.invert_normalized_position(v);
        assert!((u_back - u).abs() < 1e-9);
    }

    let pos_scurve = StretchSlopeCurve::SmoothSCurve { tension: 0.6 };
    for k in 0..=20 {
        let u = (k as f64) / 20.0;
        let v = pos_scurve.eval_normalized_position(u);
        let u_back = pos_scurve.invert_normalized_position(v);
        assert!((u_back - u).abs() < 1e-9);
    }

    assert!(
        grid.set_marker_curve(
            StretchMarkerId(1),
            StretchSlopeCurve::LinearSlope { slope: 0.95 },
        )
        .is_err()
    );
    assert!(
        grid.set_marker_curve(
            StretchMarkerId(3),
            StretchSlopeCurve::SmoothSCurve { tension: 0.9 },
        )
        .is_err()
    );
    Ok(())
}

#[test]
fn test_negative_folding_and_minimum_spacing_guards() -> Result<(), ElasticWarpError> {
    let mut grid = make_default_grid(48_000)?;
    grid.insert_marker(StretchMarker::new(StretchMarkerId(3), 16_000, 16_000))?;
    grid.insert_marker(StretchMarker::new(StretchMarkerId(4), 32_000, 32_000))?;

    let fold_tl_equal = grid.move_marker_timeline(StretchMarkerId(4), 16_000);
    assert!(matches!(
        fold_tl_equal,
        Err(ElasticWarpError::NegativeFoldDetected("时间轴", _, _))
    ));

    let fold_tl_less = grid.move_marker_timeline(StretchMarkerId(4), 12_000);
    assert!(matches!(
        fold_tl_less,
        Err(ElasticWarpError::NegativeFoldDetected("时间轴", _, _))
    ));

    let fold_src_equal = grid.insert_marker(StretchMarker::new(StretchMarkerId(5), 16_000, 20_000));
    assert!(matches!(
        fold_src_equal,
        Err(ElasticWarpError::NegativeFoldDetected("源采样", _, _))
    ));

    let small_src_gap = grid.insert_marker(StretchMarker::new(StretchMarkerId(6), 16_032, 16_100));
    assert!(matches!(
        small_src_gap,
        Err(ElasticWarpError::MinimumSpacingViolated("源采样", 32, 64))
    ));

    let small_tl_gap = grid.insert_marker(StretchMarker::new(StretchMarkerId(7), 16_100, 16_032));
    assert!(matches!(
        small_tl_gap,
        Err(ElasticWarpError::MinimumSpacingViolated("时间轴", 32, 64))
    ));

    let dup_id = grid.insert_marker(StretchMarker::new(StretchMarkerId(3), 20_000, 20_000));
    assert!(matches!(
        dup_id,
        Err(ElasticWarpError::DuplicateMarkerId(3))
    ));

    let out_of_len = grid.insert_marker(StretchMarker::new(StretchMarkerId(8), 50_000, 50_000));
    assert!(matches!(
        out_of_len,
        Err(ElasticWarpError::PositionOutOfRange("源采样", _, _, _))
    ));
    Ok(())
}

#[test]
fn test_ratio_bounds_strict_reject_and_clamp_mode() -> Result<(), ElasticWarpError> {
    let mut grid = make_default_grid(48_000)?;
    grid.insert_marker(StretchMarker::new(StretchMarkerId(3), 24_000, 24_000))?;

    let too_fast = grid.move_marker_timeline(StretchMarkerId(3), 4_000);
    assert!(matches!(
        too_fast,
        Err(ElasticWarpError::LocalRatioOutOfBounds(_, _, _, _, _))
    ));

    let too_slow = grid.move_marker_timeline(StretchMarkerId(3), 44_000);
    assert!(matches!(
        too_slow,
        Err(ElasticWarpError::LocalRatioOutOfBounds(_, _, _, _, _))
    ));

    let mut clamp_policy = grid.policy();
    clamp_policy.ratio_bounds.clamp_mode = RatioClampMode::ClampToBounds;
    grid.set_policy(clamp_policy)?;

    let safe_range = grid.compute_safe_timeline_drag_range(StretchMarkerId(3))?;
    assert_eq!(safe_range.min_timeline_sample, 6_000);
    assert_eq!(safe_range.max_timeline_sample, 42_000);
    assert!(safe_range.contains(24_000));
    assert!(!safe_range.constrained_by_transient);

    let clamped_low = grid.move_marker_timeline(StretchMarkerId(3), 1_000)?;
    assert_eq!(clamped_low, 6_000);
    let clamped_high = grid.move_marker_timeline(StretchMarkerId(3), 47_000)?;
    assert_eq!(clamped_high, 42_000);

    let valid_report = grid.validate_grid();
    assert!(valid_report.is_valid);
    assert!(valid_report.global_min_ratio >= 0.25 - 1e-9);
    assert!(valid_report.global_max_ratio <= 4.0 + 1e-9);
    Ok(())
}

#[test]
fn test_slope_amplified_ratio_violation_rejected() -> Result<(), ElasticWarpError> {
    let mut grid = make_default_grid(48_000)?;
    grid.insert_marker(StretchMarker::new(StretchMarkerId(3), 24_000, 8_000))?;
    let segs = grid.build_segments()?;
    assert!((segs[0].average_ratio - 3.0).abs() < 1e-9);

    let err = grid.set_marker_curve(
        StretchMarkerId(1),
        StretchSlopeCurve::LinearSlope { slope: 0.5 },
    );
    assert!(matches!(
        err,
        Err(ElasticWarpError::LocalRatioOutOfBounds(0, _, _, _, _))
    ));

    grid.set_marker_curve(
        StretchMarkerId(1),
        StretchSlopeCurve::LinearSlope { slope: 0.3 },
    )?;
    let report = grid.validate_grid();
    assert!(report.is_valid);
    assert!((report.global_max_ratio - 3.9).abs() < 1e-9);
    Ok(())
}

#[test]
fn test_transient_guard_protection_and_boundary_lock() -> Result<(), ElasticWarpError> {
    let mut grid = make_default_grid(48_000)?;
    let guard = TransientGuardWindow::new(TransientGuardId(10), 12_000, 14_000, 12_400, -1.5);
    grid.add_transient_guard(guard)?;

    let inside_err = grid.insert_marker(StretchMarker::new(StretchMarkerId(5), 13_000, 13_000));
    assert!(matches!(
        inside_err,
        Err(ElasticWarpError::TransientProtectionViolated(10, _))
    ));

    let overlap_err = grid.add_transient_guard(TransientGuardWindow::new(
        TransientGuardId(11),
        13_500,
        15_000,
        14_000,
        -2.0,
    ));
    assert!(matches!(
        overlap_err,
        Err(ElasticWarpError::OverlappingTransientWindow(11, 10))
    ));

    let bad_window = grid.add_transient_guard(TransientGuardWindow::new(
        TransientGuardId(12),
        20_000,
        19_000,
        19_500,
        -1.0,
    ));
    assert!(matches!(
        bad_window,
        Err(ElasticWarpError::InvalidTransientWindow(12, _, _, _))
    ));

    let (m_start, m_end) = grid.protect_transient_with_boundary_markers(
        TransientGuardId(10),
        StretchMarkerId(20),
        StretchMarkerId(21),
    )?;
    assert_eq!(m_start, StretchMarkerId(20));
    assert_eq!(m_end, StretchMarkerId(21));

    let locked_move = grid.move_marker_timeline(StretchMarkerId(20), 11_000);
    assert!(matches!(
        locked_move,
        Err(ElasticWarpError::LockedMarkerImmutable(20))
    ));

    let locked_remove = grid.remove_marker(StretchMarkerId(20));
    assert!(matches!(
        locked_remove,
        Err(ElasticWarpError::LockedMarkerImmutable(20))
    ));

    grid.insert_marker(StretchMarker::new(StretchMarkerId(30), 30_000, 26_000))?;
    let q_tr = grid.map_source_to_timeline(12_500.0)?;
    assert_eq!(q_tr.inside_transient_guard, Some(TransientGuardId(10)));
    assert!((q_tr.instant_ratio - 1.0).abs() < 1e-9);

    let removed = grid.remove_marker(StretchMarkerId(30))?;
    assert_eq!(removed.id, StretchMarkerId(30));
    Ok(())
}

#[test]
fn test_transient_stretch_rejection_when_unisolated() -> Result<(), ElasticWarpError> {
    let mut grid = make_default_grid(48_000)?;
    grid.add_transient_guard(TransientGuardWindow::new(
        TransientGuardId(7),
        10_000,
        12_000,
        10_500,
        -3.0,
    ))?;

    let stretch_err = grid.insert_marker(StretchMarker::new(StretchMarkerId(3), 24_000, 18_000));
    assert!(matches!(
        stretch_err,
        Err(ElasticWarpError::TransientProtectionViolated(7, _))
    ));

    let curve_err = grid.set_marker_curve(
        StretchMarkerId(1),
        StretchSlopeCurve::LinearSlope { slope: 0.2 },
    );
    assert!(matches!(
        curve_err,
        Err(ElasticWarpError::TransientProtectionViolated(7, _))
    ));

    let mut margin_policy = grid.policy();
    margin_policy.transient_boundary_margin_samples = 128;
    grid.set_policy(margin_policy)?;
    let near_err = grid.insert_marker(StretchMarker::new(StretchMarkerId(4), 9_950, 9_950));
    assert!(matches!(
        near_err,
        Err(ElasticWarpError::TransientProtectionViolated(7, _))
    ));
    Ok(())
}

#[test]
fn test_warp_table_strict_monotonicity_and_bounds() -> Result<(), ElasticWarpError> {
    let mut grid = make_default_grid(48_000)?;
    grid.add_transient_guard(TransientGuardWindow::new(
        TransientGuardId(1),
        4_000,
        6_000,
        4_500,
        -0.5,
    ))?;
    grid.protect_transient_with_boundary_markers(
        TransientGuardId(1),
        StretchMarkerId(10),
        StretchMarkerId(11),
    )?;
    grid.insert_marker(
        StretchMarker::new(StretchMarkerId(12), 24_000, 20_000)
            .with_curve(StretchSlopeCurve::LinearSlope { slope: 0.25 }),
    )?;

    let table = grid.build_warp_table(500)?;
    assert!(table.len() > 80);
    for idx in 1..table.len() {
        assert!(table[idx].timeline_sample > table[idx - 1].timeline_sample);
        assert!(table[idx].source_pos > table[idx - 1].source_pos);
        assert!(table[idx].instant_ratio >= 0.25 - 1e-9);
        assert!(table[idx].instant_ratio <= 4.0 + 1e-9);
    }

    assert!(matches!(
        grid.build_warp_table(0),
        Err(ElasticWarpError::InvalidSamplingStep(0))
    ));

    let empty = ElasticWarpGridSpec::new(
        ClipId(200),
        ElasticStretchPolicy::default_for_length(48_000),
    )?;
    assert!(matches!(
        empty.build_segments(),
        Err(ElasticWarpError::InsufficientMarkers(0))
    ));
    Ok(())
}

#[test]
fn test_chinese_error_messages_and_error_trait() {
    let samples = [
        ElasticWarpError::InvalidPolicy("测试策略".to_string()),
        ElasticWarpError::DuplicateMarkerId(1),
        ElasticWarpError::MarkerNotFound(2),
        ElasticWarpError::DuplicateTransientGuardId(3),
        ElasticWarpError::TransientGuardNotFound(4),
        ElasticWarpError::InvalidTransientWindow(5, 100, 50, 75),
        ElasticWarpError::OverlappingTransientWindow(6, 7),
        ElasticWarpError::NegativeFoldDetected("时间轴", 200, 100),
        ElasticWarpError::MinimumSpacingViolated("源采样", 10, 64),
        ElasticWarpError::LocalRatioOutOfBounds(0, 0.1, 0.1, 0.25, 4.0),
        ElasticWarpError::TransientProtectionViolated(8, "越界".to_string()),
        ElasticWarpError::SlopeCurveInvalid("斜坡超界".to_string()),
        ElasticWarpError::LockedMarkerImmutable(9),
        ElasticWarpError::InsufficientMarkers(1),
        ElasticWarpError::PositionOutOfRange("源采样", -1.0, 0.0, 100.0),
        ElasticWarpError::InvalidSamplingStep(0),
        ElasticWarpError::WarpTableTooLarge(2_000_000, 1_048_576),
    ];

    for err in &samples {
        let text = format!("{}", err);
        assert!(!text.is_empty());
        assert!(text.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)));
        let as_dyn: &dyn std::error::Error = err;
        assert!(as_dyn.source().is_none());
    }
}
