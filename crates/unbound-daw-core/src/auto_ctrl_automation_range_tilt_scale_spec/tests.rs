use super::{
    AutomationRangeError, ClampStrategy, EnvelopePoint, RangeTransformSpec, ScaleMode, TickRange,
    ValueBounds, apply_range_transform, compute_monotonicity_preserved,
    compute_relative_ratio_error, validate_points, validate_spec,
};

fn approx_eq(a: f64, b: f64, eps: f64) -> bool {
    (a - b).abs() <= eps
}

fn sample_points() -> Vec<EnvelopePoint> {
    vec![
        EnvelopePoint {
            id: 1,
            tick: 0,
            value: 0.2,
        },
        EnvelopePoint {
            id: 2,
            tick: 240,
            value: 0.4,
        },
        EnvelopePoint {
            id: 3,
            tick: 480,
            value: 0.6,
        },
        EnvelopePoint {
            id: 4,
            tick: 720,
            value: 0.8,
        },
        EnvelopePoint {
            id: 5,
            tick: 960,
            value: 0.9,
        },
    ]
}

#[test]
fn compress_preserves_exact_relative_ratios() -> Result<(), AutomationRangeError> {
    let points = sample_points();
    let spec = RangeTransformSpec {
        tick_range: TickRange::new(0, 960)?,
        value_bounds: ValueBounds::new(0.0, 1.0)?,
        mode: ScaleMode::Compress,
        clamp_strategy: ClampStrategy::PreserveRelativeRatio,
        scale_factor: 0.5,
        tilt_amount: 0.0,
        pivot_normalized: 0.5,
        preserve_endpoints: false,
    };

    let result = apply_range_transform(&points, &spec)?;
    assert!(result.clamped_point_ids.is_empty());
    assert!(approx_eq(result.effective_attenuation, 1.0, 1e-12));
    assert!(result.relative_ratio_preserved);
    assert!(compute_monotonicity_preserved(
        &points,
        &result.points,
        spec.tick_range
    ));
    let err = compute_relative_ratio_error(&points, &result.points, spec.tick_range);
    assert!(err <= 1e-12);
    assert!(approx_eq(result.points[0].value, 0.35, 1e-12));
    assert!(approx_eq(result.points[2].value, 0.55, 1e-12));
    assert!(approx_eq(result.points[4].value, 0.70, 1e-12));
    Ok(())
}

#[test]
fn expand_with_preserve_ratio_attenuates_to_boundary() -> Result<(), AutomationRangeError> {
    let points = vec![
        EnvelopePoint {
            id: 10,
            tick: 0,
            value: 0.25,
        },
        EnvelopePoint {
            id: 11,
            tick: 480,
            value: 0.5,
        },
        EnvelopePoint {
            id: 12,
            tick: 960,
            value: 0.85,
        },
    ];
    let spec = RangeTransformSpec {
        tick_range: TickRange::new(0, 960)?,
        value_bounds: ValueBounds::new(0.0, 1.0)?,
        mode: ScaleMode::Expand,
        clamp_strategy: ClampStrategy::PreserveRelativeRatio,
        scale_factor: 3.0,
        tilt_amount: 0.0,
        pivot_normalized: 0.5,
        preserve_endpoints: false,
    };

    let result = apply_range_transform(&points, &spec)?;
    assert!(result.max_raw_overflow > 0.0);
    assert!(result.effective_attenuation > 0.0 && result.effective_attenuation < 1.0);
    for pt in &result.points {
        assert!(pt.value >= 0.0 && pt.value <= 1.0);
    }
    assert!(result.relative_ratio_preserved);
    assert!(compute_monotonicity_preserved(
        &points,
        &result.points,
        spec.tick_range
    ));
    let max_val = result
        .points
        .iter()
        .map(|p| p.value)
        .fold(f64::NEG_INFINITY, f64::max);
    assert!(approx_eq(max_val, 1.0, 1e-9));
    Ok(())
}

#[test]
fn hard_clamp_caps_individual_overflowing_points() -> Result<(), AutomationRangeError> {
    let points = vec![
        EnvelopePoint {
            id: 1,
            tick: 0,
            value: 0.1,
        },
        EnvelopePoint {
            id: 2,
            tick: 480,
            value: 0.5,
        },
        EnvelopePoint {
            id: 3,
            tick: 960,
            value: 0.9,
        },
    ];
    let spec = RangeTransformSpec {
        tick_range: TickRange::new(0, 960)?,
        value_bounds: ValueBounds::new(0.0, 1.0)?,
        mode: ScaleMode::Expand,
        clamp_strategy: ClampStrategy::HardClamp,
        scale_factor: 2.0,
        tilt_amount: 0.0,
        pivot_normalized: 0.5,
        preserve_endpoints: false,
    };

    let result = apply_range_transform(&points, &spec)?;
    assert!(approx_eq(result.points[0].value, 0.0, 1e-12));
    assert!(approx_eq(result.points[1].value, 0.5, 1e-12));
    assert!(approx_eq(result.points[2].value, 1.0, 1e-12));
    assert!(result.clamped_point_ids.contains(&1));
    assert!(result.clamped_point_ids.contains(&3));
    assert!(!result.clamped_point_ids.contains(&2));
    Ok(())
}

#[test]
fn tilt_moves_endpoints_symmetrically_around_pivot() -> Result<(), AutomationRangeError> {
    let points = vec![
        EnvelopePoint {
            id: 1,
            tick: 0,
            value: 0.5,
        },
        EnvelopePoint {
            id: 2,
            tick: 480,
            value: 0.5,
        },
        EnvelopePoint {
            id: 3,
            tick: 960,
            value: 0.5,
        },
    ];
    let spec = RangeTransformSpec {
        tick_range: TickRange::new(0, 960)?,
        value_bounds: ValueBounds::new(0.0, 1.0)?,
        mode: ScaleMode::Tilt,
        clamp_strategy: ClampStrategy::HardClamp,
        scale_factor: 1.0,
        tilt_amount: 0.4,
        pivot_normalized: 0.5,
        preserve_endpoints: false,
    };

    let result = apply_range_transform(&points, &spec)?;
    assert!(approx_eq(result.points[0].value, 0.3, 1e-12));
    assert!(approx_eq(result.points[1].value, 0.5, 1e-12));
    assert!(approx_eq(result.points[2].value, 0.7, 1e-12));
    assert!(result.clamped_point_ids.is_empty());
    Ok(())
}

#[test]
fn shift_then_clamp_preserves_distances_when_span_fits() -> Result<(), AutomationRangeError> {
    let points = vec![
        EnvelopePoint {
            id: 1,
            tick: 0,
            value: 0.7,
        },
        EnvelopePoint {
            id: 2,
            tick: 480,
            value: 0.85,
        },
        EnvelopePoint {
            id: 3,
            tick: 960,
            value: 0.95,
        },
    ];
    let spec = RangeTransformSpec {
        tick_range: TickRange::new(0, 960)?,
        value_bounds: ValueBounds::new(0.0, 1.0)?,
        mode: ScaleMode::Tilt,
        clamp_strategy: ClampStrategy::ShiftThenClamp,
        scale_factor: 1.0,
        tilt_amount: 0.5,
        pivot_normalized: 0.5,
        preserve_endpoints: false,
    };

    let result = apply_range_transform(&points, &spec)?;
    assert!(result.applied_shift < 0.0);
    for pt in &result.points {
        assert!(pt.value >= 0.0 && pt.value <= 1.0);
    }
    assert!(approx_eq(result.points[2].value, 1.0, 1e-12));
    Ok(())
}

#[test]
fn points_outside_tick_range_remain_untouched() -> Result<(), AutomationRangeError> {
    let points = vec![
        EnvelopePoint {
            id: 1,
            tick: 0,
            value: 0.3,
        },
        EnvelopePoint {
            id: 2,
            tick: 500,
            value: 0.4,
        },
        EnvelopePoint {
            id: 3,
            tick: 1000,
            value: 0.8,
        },
        EnvelopePoint {
            id: 4,
            tick: 1500,
            value: 0.7,
        },
    ];
    let spec = RangeTransformSpec {
        tick_range: TickRange::new(400, 1100)?,
        value_bounds: ValueBounds::new(0.0, 1.0)?,
        mode: ScaleMode::TiltAndScale,
        clamp_strategy: ClampStrategy::HardClamp,
        scale_factor: 1.5,
        tilt_amount: 0.25,
        pivot_normalized: 0.5,
        preserve_endpoints: false,
    };

    let result = apply_range_transform(&points, &spec)?;
    assert!(approx_eq(result.points[0].value, 0.3, 1e-12));
    assert!(approx_eq(result.points[3].value, 0.7, 1e-12));
    Ok(())
}

#[test]
fn preserve_endpoints_locks_boundary_ticks() -> Result<(), AutomationRangeError> {
    let points = vec![
        EnvelopePoint {
            id: 1,
            tick: 100,
            value: 0.2,
        },
        EnvelopePoint {
            id: 2,
            tick: 500,
            value: 0.3,
        },
        EnvelopePoint {
            id: 3,
            tick: 900,
            value: 0.8,
        },
    ];
    let spec = RangeTransformSpec {
        tick_range: TickRange::new(100, 900)?,
        value_bounds: ValueBounds::new(0.0, 1.0)?,
        mode: ScaleMode::Tilt,
        clamp_strategy: ClampStrategy::HardClamp,
        scale_factor: 1.0,
        tilt_amount: 0.5,
        pivot_normalized: 0.0,
        preserve_endpoints: true,
    };

    let result = apply_range_transform(&points, &spec)?;
    assert!(approx_eq(result.points[0].value, 0.2, 1e-12));
    assert!(approx_eq(result.points[2].value, 0.8, 1e-12));
    assert!((result.points[1].value - 0.3).abs() > 0.1);
    Ok(())
}

#[test]
fn validation_rejects_invalid_inputs_with_chinese_messages() {
    assert!(matches!(
        TickRange::new(500, 500),
        Err(AutomationRangeError::InvalidTickRange { .. })
    ));
    assert!(matches!(
        ValueBounds::new(1.0, 0.0),
        Err(AutomationRangeError::InvalidValueBounds { .. })
    ));
    assert!(matches!(
        validate_points(&[]),
        Err(AutomationRangeError::EmptyPoints)
    ));
    let dup = vec![
        EnvelopePoint {
            id: 7,
            tick: 0,
            value: 0.5,
        },
        EnvelopePoint {
            id: 7,
            tick: 100,
            value: 0.6,
        },
    ];
    assert!(matches!(
        validate_points(&dup),
        Err(AutomationRangeError::DuplicatePointId { point_id: 7 })
    ));
    let unsorted = vec![
        EnvelopePoint {
            id: 1,
            tick: 200,
            value: 0.5,
        },
        EnvelopePoint {
            id: 2,
            tick: 100,
            value: 0.6,
        },
    ];
    assert!(matches!(
        validate_points(&unsorted),
        Err(AutomationRangeError::UnsortedTicks { .. })
    ));
    let msg = format!("{}", AutomationRangeError::EmptyPoints);
    assert!(msg.contains("包络自动化点集合不能为空"));

    let bad_spec = RangeTransformSpec {
        tick_range: TickRange {
            start_tick: 0,
            end_tick: 100,
        },
        value_bounds: ValueBounds {
            min_value: 0.0,
            max_value: 1.0,
        },
        mode: ScaleMode::Tilt,
        clamp_strategy: ClampStrategy::HardClamp,
        scale_factor: 1.0,
        tilt_amount: 1.5,
        pivot_normalized: 0.5,
        preserve_endpoints: false,
    };
    assert!(matches!(
        validate_spec(&bad_spec),
        Err(AutomationRangeError::InvalidTiltAmount { .. })
    ));
}

#[test]
fn deterministic_digest_is_repeatable() -> Result<(), AutomationRangeError> {
    let points = sample_points();
    let spec = RangeTransformSpec {
        tick_range: TickRange::new(0, 960)?,
        value_bounds: ValueBounds::new(0.0, 1.0)?,
        mode: ScaleMode::TiltAndScale,
        clamp_strategy: ClampStrategy::PreserveRelativeRatio,
        scale_factor: 1.25,
        tilt_amount: -0.2,
        pivot_normalized: 0.4,
        preserve_endpoints: false,
    };

    let first = apply_range_transform(&points, &spec)?;
    let second = apply_range_transform(&points, &spec)?;
    assert_eq!(first.deterministic_digest, second.deterministic_digest);
    assert_eq!(first.points, second.points);
    Ok(())
}
