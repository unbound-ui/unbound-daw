use super::{
    CurveBreakpoint, DensityTier, DetentConfig, DetentTracker, DetentTransition, FaderGeometry,
    FaderLevel, FaderSpecError, FaderStepPolicy, FaderTaperProfile, StepModifier, TickCandidate,
    TickPriority, apply_unity_detent, default_iec_tick_candidates, drag_delta_y_to_detent,
    layout_fader_ticks, nudge_fader_db, snap_db_to_step_grid,
};

fn assert_approx(actual: f64, expected: f64, tol: f64) {
    let diff = (actual - expected).abs();
    assert!(
        diff <= tol,
        "断言失败：actual={actual}, expected={expected}, diff={diff}, tol={tol}"
    );
}

#[test]
fn iec60268_18_plus10_anchor_points_and_round_trip() -> Result<(), FaderSpecError> {
    let profile = FaderTaperProfile::iec60268_18_plus10();

    assert_eq!(profile.norm_to_level(0.0)?, FaderLevel::NegInfinity);
    assert_eq!(profile.level_to_norm(FaderLevel::NegInfinity)?, 0.0);

    let anchors = [
        (0.0625, -60.0),
        (0.25, -30.0),
        (0.5, -10.0),
        (0.75, 0.0),
        (1.0, 10.0),
    ];
    for (norm, db) in anchors {
        let level = profile.norm_to_level(norm)?;
        let actual_db = match level {
            FaderLevel::Decibels(v) => v,
            FaderLevel::NegInfinity => return Err(FaderSpecError::EmptyTickCandidates),
        };
        assert_approx(actual_db, db, 1.0e-9);
        let back_norm = profile.level_to_norm(level)?;
        assert_approx(back_norm, norm, 1.0e-9);
    }

    let max_err = profile.round_trip_max_error_db(201)?;
    assert!(max_err < 1.0e-9);
    Ok(())
}

#[test]
fn iec60268_18_plus12_and_console_power_and_linear_round_trip() -> Result<(), FaderSpecError> {
    let plus12 = FaderTaperProfile::iec60268_18_plus12();
    assert_approx(plus12.unity_norm(), 0.72, 1.0e-9);
    assert_approx(
        plus12.norm_to_level(1.0)?.as_db_option().unwrap_or(-999.0),
        12.0,
        1.0e-9,
    );
    assert!(plus12.round_trip_max_error_db(121)? < 1.0e-9);

    let power = FaderTaperProfile::console_power(-72.0, 12.0, 0.75)?;
    assert_approx(
        power.norm_to_level(0.75)?.as_db_option().unwrap_or(-999.0),
        0.0,
        1.0e-9,
    );
    assert!(power.round_trip_max_error_db(151)? < 1.0e-7);

    let linear = FaderTaperProfile::linear_db(-60.0, 12.0)?;
    assert_approx(
        linear.level_to_norm(FaderLevel::Decibels(0.0))?,
        60.0 / 72.0,
        1.0e-9,
    );
    assert!(linear.round_trip_max_error_db(101)? < 1.0e-9);

    let unity_gain = plus12.norm_to_linear_gain(plus12.unity_norm())?;
    assert_approx(unity_gain, 1.0, 1.0e-9);
    assert_approx(
        plus12.linear_gain_to_norm(unity_gain)?,
        plus12.unity_norm(),
        1.0e-9,
    );
    assert_eq!(plus12.norm_to_linear_gain(0.0)?, 0.0);
    assert_eq!(plus12.linear_gain_to_norm(0.0)?, 0.0);
    Ok(())
}

#[test]
fn custom_piecewise_validation_rejects_bad_curves() {
    let too_short = FaderTaperProfile::custom_piecewise(
        vec![CurveBreakpoint {
            norm: 0.0,
            db: -60.0,
        }],
        true,
    );
    assert!(too_short.is_err());

    let bad_bounds = FaderTaperProfile::custom_piecewise(
        vec![
            CurveBreakpoint {
                norm: 0.1,
                db: -60.0,
            },
            CurveBreakpoint { norm: 1.0, db: 6.0 },
        ],
        true,
    );
    assert!(bad_bounds.is_err());

    let non_monotonic_db = FaderTaperProfile::custom_piecewise(
        vec![
            CurveBreakpoint {
                norm: 0.0,
                db: -60.0,
            },
            CurveBreakpoint {
                norm: 0.5,
                db: -10.0,
            },
            CurveBreakpoint {
                norm: 1.0,
                db: -12.0,
            },
        ],
        true,
    );
    assert!(non_monotonic_db.is_err());

    if let Err(err) = non_monotonic_db {
        assert!(err.message_zh().contains("严格递增"));
    }
}

#[test]
fn unity_detent_capture_hysteresis_and_release() -> Result<(), FaderSpecError> {
    let profile = FaderTaperProfile::iec60268_18_plus10();
    let cfg = DetentConfig {
        enabled: true,
        target_db: 0.0,
        capture_half_width_norm: 0.015,
        release_half_width_norm: 0.030,
        visual_notch_px: 3.0,
    };

    let mut tracker = DetentTracker::new(cfg, &profile)?;
    assert!(!tracker.is_snapped());

    let inside = tracker.update(0.76, &profile)?;
    assert!(inside.snapped);
    assert_eq!(inside.transition, DetentTransition::Captured);
    assert_approx(inside.effective_norm, 0.75, 1.0e-9);
    assert_eq!(inside.effective_level, FaderLevel::Decibels(0.0));
    assert_eq!(tracker.capture_count(), 1);

    let hysteresis = tracker.update(0.775, &profile)?;
    assert!(hysteresis.snapped);
    assert_eq!(hysteresis.transition, DetentTransition::None);
    assert_approx(hysteresis.effective_norm, 0.75, 1.0e-9);

    let outside = tracker.update(0.79, &profile)?;
    assert!(!outside.snapped);
    assert_eq!(outside.transition, DetentTransition::Released);
    assert_approx(outside.effective_norm, 0.79, 1.0e-9);
    assert_eq!(tracker.release_count(), 1);

    let disabled_cfg = DetentConfig {
        enabled: false,
        ..cfg
    };
    let disabled = apply_unity_detent(0.755, false, &profile, &disabled_cfg)?;
    assert!(!disabled.snapped);
    assert_approx(disabled.effective_norm, 0.755, 1.0e-9);
    Ok(())
}

#[test]
fn tick_layout_avoids_overlap_across_channel_heights() -> Result<(), FaderSpecError> {
    let profile = FaderTaperProfile::iec60268_18_plus10();
    let candidates = default_iec_tick_candidates(&profile);

    let compact_geom = FaderGeometry::standard(130.0)?;
    let compact_plan = layout_fader_ticks(&profile, &compact_geom, &candidates)?;
    assert_eq!(compact_plan.density_tier, DensityTier::Compact);
    assert!(compact_plan.visible_labels.iter().any(|l| l == "0"));
    assert!(compact_plan.visible_labels.iter().any(|l| l == "-∞"));
    assert!(compact_plan.visible_labels.iter().any(|l| l == "+10"));
    assert!(!compact_plan.suppressed_labels.is_empty());

    let tall_geom = FaderGeometry::standard(500.0)?;
    let tall_plan = layout_fader_ticks(&profile, &tall_geom, &candidates)?;
    assert_eq!(tall_plan.density_tier, DensityTier::Broadcast);
    assert!(tall_plan.visible_labels.len() > compact_plan.visible_labels.len());

    let mut visible_ys: Vec<f64> = tall_plan
        .placed_ticks
        .iter()
        .filter(|t| t.show_label)
        .map(|t| t.y_px)
        .collect();
    visible_ys.sort_by(|a, b| a.total_cmp(b));
    let min_allowed = tall_geom.label_font_height_px + tall_geom.min_label_gap_px;
    for pair in visible_ys.windows(2) {
        assert!(pair[1] - pair[0] + 1.0e-6 >= min_allowed);
    }

    let repeat_plan = layout_fader_ticks(&profile, &tall_geom, &candidates)?;
    assert_eq!(tall_plan.fingerprint_hex, repeat_plan.fingerprint_hex);
    assert_ne!(compact_plan.fingerprint_hex, tall_plan.fingerprint_hex);
    Ok(())
}

#[test]
fn tick_layout_error_paths_use_chinese_messages() -> Result<(), FaderSpecError> {
    let profile = FaderTaperProfile::iec60268_18_plus10();
    let geom = FaderGeometry::standard(240.0)?;

    let empty_err = layout_fader_ticks(&profile, &geom, &[]);
    assert!(empty_err.is_err());
    if let Err(err) = empty_err {
        assert_eq!(err.code(), "FADER_EMPTY_TICK_CANDIDATES");
        assert!(err.message_zh().contains("不能为空"));
    }

    let dup_candidates = vec![
        TickCandidate::new("0", FaderLevel::Decibels(0.0), TickPriority::Critical, true),
        TickCandidate::new("0", FaderLevel::Decibels(0.0), TickPriority::Major, true),
    ];
    let dup_err = layout_fader_ticks(&profile, &geom, &dup_candidates);
    assert!(dup_err.is_err());
    if let Err(err) = dup_err {
        assert_eq!(err.code(), "FADER_DUPLICATE_TICK_LABEL");
        assert!(err.message_zh().contains("重复"));
    }

    let nan_err = profile.norm_to_level(f64::NAN);
    assert!(nan_err.is_err());
    if let Err(err) = nan_err {
        assert_eq!(err.code(), "FADER_NON_FINITE_VALUE");
        assert!(err.message_zh().contains("有限实数"));
    }
    Ok(())
}

#[test]
fn fine_nudge_and_drag_delta_and_grid_snap() -> Result<(), FaderSpecError> {
    let profile = FaderTaperProfile::iec60268_18_plus10();
    let policy = FaderStepPolicy::default();
    let geom = FaderGeometry::standard(250.0)?;
    let detent = DetentConfig::default();

    let (lvl_up, _, snapped_up) = nudge_fader_db(
        FaderLevel::Decibels(-0.15),
        1,
        StepModifier::Fine,
        &profile,
        &policy,
        Some(&detent),
    )?;
    assert!(snapped_up);
    assert_eq!(lvl_up, FaderLevel::Decibels(0.0));

    let (lvl_floor, norm_floor, _) = nudge_fader_db(
        FaderLevel::Decibels(-89.5),
        -1,
        StepModifier::Normal,
        &profile,
        &policy,
        None,
    )?;
    assert_eq!(lvl_floor, FaderLevel::NegInfinity);
    assert_eq!(norm_floor, 0.0);

    let (lvl_from_floor, _, _) = nudge_fader_db(
        FaderLevel::NegInfinity,
        1,
        StepModifier::Normal,
        &profile,
        &policy,
        None,
    )?;
    assert_eq!(lvl_from_floor, FaderLevel::Decibels(-89.0));

    let mut tracker = DetentTracker::new(detent, &profile)?;
    let normal_drag = drag_delta_y_to_detent(
        0.5,
        -20.0,
        StepModifier::Normal,
        &geom,
        &profile,
        &policy,
        &mut tracker,
    )?;
    let mut tracker_fine = DetentTracker::new(detent, &profile)?;
    let fine_drag = drag_delta_y_to_detent(
        0.5,
        -20.0,
        StepModifier::Fine,
        &geom,
        &profile,
        &policy,
        &mut tracker_fine,
    )?;
    assert!(normal_drag.effective_norm > fine_drag.effective_norm);

    assert_approx(
        snap_db_to_step_grid(-1.24, StepModifier::Fine, &policy)?,
        -1.2,
        1.0e-9,
    );
    assert_approx(
        snap_db_to_step_grid(-1.26, StepModifier::Normal, &policy)?,
        -1.0,
        1.0e-9,
    );
    assert_approx(
        snap_db_to_step_grid(-4.4, StepModifier::Coarse, &policy)?,
        -3.0,
        1.0e-9,
    );
    Ok(())
}

#[test]
fn geometry_y_norm_inverse_and_invalid_step_policy() -> Result<(), FaderSpecError> {
    let geom = FaderGeometry::standard(300.0)?;
    for sample in [0.0, 0.125, 0.5, 0.75, 1.0] {
        let y = geom.norm_to_y_px(sample)?;
        let back = geom.y_px_to_norm(y)?;
        assert_approx(back, sample, 1.0e-9);
    }

    let bad_policy = FaderStepPolicy {
        fine_db_step: 2.0,
        normal_db_step: 1.0,
        ..FaderStepPolicy::default()
    };
    let err = bad_policy.validate();
    assert!(err.is_err());
    if let Err(e) = err {
        assert_eq!(e.code(), "FADER_INVALID_STEP_POLICY");
        assert!(e.message_zh().contains("超微调"));
    }

    let tiny_geom = FaderGeometry::standard(20.0);
    assert!(tiny_geom.is_err());
    Ok(())
}
