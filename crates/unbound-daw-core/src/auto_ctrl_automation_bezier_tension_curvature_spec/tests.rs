use super::{
    AutomationCurveSpec, BezierCurvatureError, BezierKeyframe, CurveFamily, MonotonicityMode,
    TangentHandle, TensionParams, audit_segment_monotonicity, build_segment,
    clamp_bezier_time_controls, enforce_value_monotonicity, estimate_segment_arc_length,
    eval_exponential_unit, eval_logarithmic_unit, eval_scurve_unit, evaluate_segment,
    solve_bezier_u_for_time,
};

fn make_kf(
    id: u64,
    time: f64,
    value: f64,
    family: CurveFamily,
    tension: TensionParams,
    monotonicity: MonotonicityMode,
) -> BezierKeyframe {
    BezierKeyframe {
        id,
        time,
        value,
        family,
        tension,
        monotonicity,
        out_handle: None,
        in_handle: None,
    }
}

#[test]
fn test_tension_params_validation() {
    assert!(TensionParams::new(0.0, 1.0, 0.0, 0.0).is_ok());
    assert_eq!(
        TensionParams::new(1.5, 1.0, 0.0, 0.0),
        Err(BezierCurvatureError::TensionOutOfRange)
    );
    assert_eq!(
        TensionParams::new(0.0, 0.01, 0.0, 0.0),
        Err(BezierCurvatureError::CurvatureOutOfRange)
    );
    assert_eq!(
        TensionParams::new(f64::NAN, 1.0, 0.0, 0.0),
        Err(BezierCurvatureError::NonFiniteParameter)
    );
}

#[test]
fn test_error_messages_are_simplified_chinese() {
    let errors = [
        BezierCurvatureError::InvalidDomain,
        BezierCurvatureError::NonFiniteParameter,
        BezierCurvatureError::TensionOutOfRange,
        BezierCurvatureError::CurvatureOutOfRange,
        BezierCurvatureError::ProgressOutOfRange,
        BezierCurvatureError::NonMonotonicSegment,
        BezierCurvatureError::UnsortedKeyframes,
        BezierCurvatureError::EmptyKeyframes,
        BezierCurvatureError::DuplicateKeyframeId,
        BezierCurvatureError::InvalidSampleCount,
        BezierCurvatureError::ToleranceOutOfRange,
        BezierCurvatureError::SolverDidNotConverge,
    ];
    for err in errors {
        let text = err.to_string();
        assert!(text.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
        assert!(text.contains('：'));
    }
}

#[test]
fn test_scurve_endpoints_and_monotonicity() -> Result<(), BezierCurvatureError> {
    let params = TensionParams::new(0.8, 3.0, 0.0, 0.0)?;
    assert!((eval_scurve_unit(0.0, params)? - 0.0).abs() < 1e-12);
    assert!((eval_scurve_unit(1.0, params)? - 1.0).abs() < 1e-12);
    assert!((eval_scurve_unit(0.5, params)? - 0.5).abs() < 1e-9);
    let mut prev = 0.0;
    for i in 1..=64 {
        let t = (i as f64) / 64.0;
        let v = eval_scurve_unit(t, params)?;
        assert!(v >= prev - 1e-12);
        prev = v;
    }
    Ok(())
}

#[test]
fn test_logarithmic_and_exponential_concavity() -> Result<(), BezierCurvatureError> {
    let log_mid = eval_logarithmic_unit(0.5, 2.5)?;
    let exp_mid = eval_exponential_unit(0.5, 2.5)?;
    assert!(log_mid > 0.5);
    assert!(exp_mid < 0.5);
    assert!((eval_logarithmic_unit(0.0, 2.5)? - 0.0).abs() < 1e-12);
    assert!((eval_logarithmic_unit(1.0, 2.5)? - 1.0).abs() < 1e-12);
    assert!((eval_exponential_unit(0.0, 2.5)? - 0.0).abs() < 1e-12);
    assert!((eval_exponential_unit(1.0, 2.5)? - 1.0).abs() < 1e-12);
    Ok(())
}

#[test]
fn test_bezier_time_clamping_and_inversion() -> Result<(), BezierCurvatureError> {
    let (c1, c2, clamped) = clamp_bezier_time_controls(1.0, 5.0, 0.2, 6.5)?;
    assert!(clamped);
    assert!((c1 - 1.0).abs() < 1e-12);
    assert!((c2 - 5.0).abs() < 1e-12);

    let u = solve_bezier_u_for_time(0.0, 0.3, 0.7, 1.0, 0.5, 1e-10)?;
    assert!((u - 0.5).abs() < 1e-6);
    Ok(())
}

#[test]
fn test_fritsch_carlson_overshoot_clamping() -> Result<(), BezierCurvatureError> {
    let (c1_v, c2_v, clamped) =
        enforce_value_monotonicity(0.0, 1.0, 2.5, -1.2, MonotonicityMode::NonDecreasing)?;
    assert!(clamped);
    assert!(c1_v >= 0.0 && c1_v <= 1.0);
    assert!(c2_v >= 0.0 && c2_v <= 1.0);

    let err = enforce_value_monotonicity(1.0, 0.0, 0.5, 0.5, MonotonicityMode::NonDecreasing);
    assert_eq!(err, Err(BezierCurvatureError::NonMonotonicSegment));
    Ok(())
}

#[test]
fn test_cubic_bezier_segment_with_handles_audit() -> Result<(), BezierCurvatureError> {
    let mut start = make_kf(
        1,
        0.0,
        0.0,
        CurveFamily::CubicBezier,
        TensionParams::new(0.4, 2.0, 0.0, 0.0)?,
        MonotonicityMode::StrictAuto,
    );
    start.out_handle = Some(TangentHandle::new(0.4, 1.8)?);
    let mut end = make_kf(
        2,
        4.0,
        10.0,
        CurveFamily::Linear,
        TensionParams::neutral(),
        MonotonicityMode::StrictAuto,
    );
    end.in_handle = Some(TangentHandle::new(0.4, 1.6)?);

    let (segment, clamped) = build_segment(&start, &end)?;
    assert!(clamped);
    let report = audit_segment_monotonicity(&segment, 128, 1e-7)?;
    assert!(report.is_monotonic);
    assert_eq!(report.expected_mode, MonotonicityMode::NonDecreasing);
    let mid = evaluate_segment(&segment, 2.0)?;
    assert!(mid.value >= 0.0 && mid.value <= 10.0);
    let arc = estimate_segment_arc_length(&segment, 64)?;
    assert!(arc >= (4.0_f64 * 4.0 + 10.0 * 10.0).sqrt() - 1e-6);
    Ok(())
}

#[test]
fn test_automation_curve_spec_multi_segment() -> Result<(), BezierCurvatureError> {
    let keyframes = vec![
        make_kf(
            10,
            0.0,
            0.0,
            CurveFamily::SCurve,
            TensionParams::new(0.5, 2.0, 0.0, 0.0)?,
            MonotonicityMode::NonDecreasing,
        ),
        make_kf(
            20,
            2.0,
            5.0,
            CurveFamily::Logarithmic,
            TensionParams::new(0.0, 3.0, 0.0, 0.0)?,
            MonotonicityMode::NonDecreasing,
        ),
        make_kf(
            30,
            5.0,
            10.0,
            CurveFamily::Exponential,
            TensionParams::new(0.0, 2.5, 0.0, 0.0)?,
            MonotonicityMode::NonIncreasing,
        ),
        make_kf(
            40,
            8.0,
            2.0,
            CurveFamily::Hold,
            TensionParams::neutral(),
            MonotonicityMode::Unconstrained,
        ),
    ];

    let spec = AutomationCurveSpec::from_keyframes(keyframes)?;
    assert_eq!(spec.segments().len(), 3);
    assert!(spec.segment_by_start_id(10).is_some());
    assert!(spec.segment_by_start_id(99).is_none());

    let before = spec.evaluate_at(-1.0)?;
    assert!((before.value - 0.0).abs() < 1e-12);
    let after = spec.evaluate_at(10.0)?;
    assert!((after.value - 2.0).abs() < 1e-12);

    let audit = spec.audit_curvature(64, 1e-6)?;
    assert!(audit.all_monotonic);
    assert_eq!(audit.segment_count, 3);
    assert!((audit.total_duration - 8.0).abs() < 1e-12);
    assert_eq!(audit.family_counts.get(&CurveFamily::SCurve), Some(&1));
    assert_eq!(audit.family_counts.get(&CurveFamily::Logarithmic), Some(&1));
    assert_eq!(audit.family_counts.get(&CurveFamily::Exponential), Some(&1));
    Ok(())
}

#[test]
fn test_rejects_duplicate_and_unsorted_keyframes() {
    let dup = vec![
        make_kf(
            1,
            0.0,
            0.0,
            CurveFamily::Linear,
            TensionParams::neutral(),
            MonotonicityMode::Unconstrained,
        ),
        make_kf(
            1,
            1.0,
            1.0,
            CurveFamily::Linear,
            TensionParams::neutral(),
            MonotonicityMode::Unconstrained,
        ),
    ];
    assert_eq!(
        AutomationCurveSpec::from_keyframes(dup),
        Err(BezierCurvatureError::DuplicateKeyframeId)
    );

    let unsorted = vec![
        make_kf(
            1,
            2.0,
            0.0,
            CurveFamily::Linear,
            TensionParams::neutral(),
            MonotonicityMode::Unconstrained,
        ),
        make_kf(
            2,
            1.0,
            1.0,
            CurveFamily::Linear,
            TensionParams::neutral(),
            MonotonicityMode::Unconstrained,
        ),
    ];
    assert_eq!(
        AutomationCurveSpec::from_keyframes(unsorted),
        Err(BezierCurvatureError::UnsortedKeyframes)
    );
}
