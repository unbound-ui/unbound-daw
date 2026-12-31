use super::{
    AutoCurveError, AutomationPoint, CurveSegmentMode, TensionBezierPolicy, ThinningPolicy,
    build_cubic_bezier_segment, build_spline_track, evaluate_segment_at_time,
    evaluate_segment_at_u, evaluate_segment_derivative_u, evaluate_track_at_time,
    perpendicular_distance, ramer_douglas_peucker, sample_track, validate_points,
    vertical_deviation,
};

#[test]
fn validate_points_rejects_invalid_sequences() {
    assert_eq!(validate_points(&[]), Err(AutoCurveError::EmptyInput));

    let non_finite = [
        AutomationPoint::new(0.0, 0.0),
        AutomationPoint::new(1.0, f64::NAN),
    ];
    assert_eq!(
        validate_points(&non_finite),
        Err(AutoCurveError::NonFinitePoint { index: 1 })
    );

    let non_mono = [
        AutomationPoint::new(0.0, 0.1),
        AutomationPoint::new(1.0, 0.2),
        AutomationPoint::new(1.0, 0.3),
    ];
    assert_eq!(
        validate_points(&non_mono),
        Err(AutoCurveError::NonMonotonicTime {
            index: 2,
            prev: 1.0,
            curr: 1.0,
        })
    );
}

#[test]
fn distance_metrics_match_analytical_values() {
    let start = AutomationPoint::new(0.0, 0.0);
    let end = AutomationPoint::new(4.0, 4.0);
    let point = AutomationPoint::new(2.0, 4.0);

    let vert = vertical_deviation(point, start, end);
    let perp = perpendicular_distance(point, start, end);

    assert!((vert - 2.0).abs() < 1e-9);
    assert!((perp - 2.0_f64.sqrt()).abs() < 1e-9);
}

#[test]
fn rdp_removes_collinear_points_and_keeps_endpoints() -> Result<(), AutoCurveError> {
    let mut points = Vec::new();
    for i in 0..=10 {
        let t = i as f64 * 0.5;
        points.push(AutomationPoint::new(t, t * 0.2 + 0.1));
    }

    let policy = ThinningPolicy {
        epsilon: 1e-6,
        use_vertical_deviation: true,
        preserve_extrema: true,
        min_time_interval: 0.0,
    };
    let result = ramer_douglas_peucker(&points, &policy)?;

    assert_eq!(result.points.len(), 2);
    assert_eq!(result.points[0], points[0]);
    assert_eq!(result.points[1], points[10]);
    assert_eq!(result.stats.original_count, 11);
    assert_eq!(result.stats.retained_count, 2);
    assert_eq!(result.stats.removed_count, 9);
    assert!(result.stats.reduction_ratio > 0.8);
    assert!(result.stats.max_deviation < 1e-9);
    Ok(())
}

#[test]
fn rdp_preserves_local_extrema_and_respects_min_interval() -> Result<(), AutoCurveError> {
    let points = [
        AutomationPoint::new(0.0, 0.0),
        AutomationPoint::new(1.0, 0.05),
        AutomationPoint::new(2.0, 0.8),
        AutomationPoint::new(3.0, 0.2),
        AutomationPoint::new(4.0, 0.9),
        AutomationPoint::new(5.0, 0.0),
    ];

    let keep_extrema = ThinningPolicy {
        epsilon: 0.9,
        use_vertical_deviation: true,
        preserve_extrema: true,
        min_time_interval: 0.0,
    };
    let res_ext = ramer_douglas_peucker(&points, &keep_extrema)?;
    assert_eq!(
        res_ext.points,
        vec![points[0], points[2], points[3], points[4], points[5]]
    );

    let enforce_interval = ThinningPolicy {
        epsilon: 0.0,
        use_vertical_deviation: true,
        preserve_extrema: false,
        min_time_interval: 1.5,
    };
    let res_int = ramer_douglas_peucker(&points, &enforce_interval)?;
    for pair in res_int.points.windows(2) {
        assert!(pair[1].time - pair[0].time >= 1.5 || res_int.points.len() == 2);
    }
    Ok(())
}

#[test]
fn cubic_bezier_modes_and_derivatives_behave_correctly() -> Result<(), AutoCurveError> {
    let p0 = AutomationPoint::new(0.0, 0.0);
    let p3 = AutomationPoint::new(2.0, 1.0);

    let hold = build_cubic_bezier_segment(
        p0,
        p3,
        None,
        None,
        &TensionBezierPolicy {
            mode: CurveSegmentMode::Hold,
            ..TensionBezierPolicy::default()
        },
    )?;
    assert!((evaluate_segment_at_time(&hold, 0.5)? - 0.0).abs() < 1e-9);
    assert!((evaluate_segment_at_time(&hold, 2.0)? - 1.0).abs() < 1e-9);

    let linear = build_cubic_bezier_segment(
        p0,
        p3,
        None,
        None,
        &TensionBezierPolicy {
            mode: CurveSegmentMode::Linear,
            ..TensionBezierPolicy::default()
        },
    )?;
    assert!((evaluate_segment_at_time(&linear, 1.0)? - 0.5).abs() < 1e-9);

    let bezier = build_cubic_bezier_segment(
        p0,
        p3,
        Some(AutomationPoint::new(-2.0, 0.0)),
        Some(AutomationPoint::new(4.0, 1.0)),
        &TensionBezierPolicy::default(),
    )?;
    let mid = evaluate_segment_at_u(&bezier, 0.5)?;
    let deriv = evaluate_segment_derivative_u(&bezier, 0.5)?;
    assert!(mid.time > 0.0 && mid.time < 2.0);
    assert!(deriv.time > 0.0);
    assert!((evaluate_segment_at_time(&bezier, 0.0)? - 0.0).abs() < 1e-9);
    assert!((evaluate_segment_at_time(&bezier, 2.0)? - 1.0).abs() < 1e-9);
    Ok(())
}

#[test]
fn spline_track_clamps_and_samples_uniformly() -> Result<(), AutoCurveError> {
    let points = [
        AutomationPoint::new(0.0, 0.0),
        AutomationPoint::new(1.0, 1.0),
        AutomationPoint::new(2.0, 1.0),
        AutomationPoint::new(3.0, 0.0),
    ];
    let policy = TensionBezierPolicy {
        tension: 0.0,
        handle_weight: 0.4,
        mode: CurveSegmentMode::CubicBezier,
        clamp_min: Some(0.0),
        clamp_max: Some(1.0),
    };
    let track = build_spline_track(&points, &policy)?;
    let samples = sample_track(&track, 0.0, 3.0, 31)?;
    assert_eq!(samples.len(), 31);
    for pt in &samples {
        assert!(pt.value >= 0.0 && pt.value <= 1.0);
    }
    let out_of_range = evaluate_track_at_time(&track, 3.5);
    assert_eq!(
        out_of_range,
        Err(AutoCurveError::QueryTimeOutOfRange {
            time: 3.5,
            start: 0.0,
            end: 3.0,
        })
    );
    Ok(())
}

#[test]
fn error_messages_are_chinese_and_non_empty() {
    let errors = [
        AutoCurveError::EmptyInput,
        AutoCurveError::TooManyPoints { count: 2, max: 1 },
        AutoCurveError::NonFinitePoint { index: 0 },
        AutoCurveError::NonMonotonicTime {
            index: 1,
            prev: 1.0,
            curr: 0.5,
        },
        AutoCurveError::InvalidTolerance { value: -1.0 },
        AutoCurveError::InvalidMinTimeInterval { value: -0.1 },
        AutoCurveError::InvalidTension { value: 2.0 },
        AutoCurveError::InvalidHandleWeight { value: 1.5 },
        AutoCurveError::InvalidValueRange { min: 1.0, max: 0.0 },
        AutoCurveError::InvalidSampleCount { count: 1, max: 10 },
        AutoCurveError::InvalidSampleRange {
            start: 2.0,
            end: 1.0,
        },
        AutoCurveError::InvalidSegmentEndpoints { t0: 2.0, t1: 1.0 },
        AutoCurveError::InvalidCurveParameter { u: 1.5 },
        AutoCurveError::QueryTimeOutOfRange {
            time: 5.0,
            start: 0.0,
            end: 3.0,
        },
    ];
    for err in errors {
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
    }
}
