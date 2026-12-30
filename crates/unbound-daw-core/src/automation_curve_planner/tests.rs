use super::{
    AutomationCurveError, AutomationCurvePlan, DuplicatePolicy, InterpolationMode, Keyframe,
    PlannerConfig,
};

fn approx_eq(a: f64, b: f64, eps: f64) -> bool {
    (a - b).abs() <= eps
}

#[test]
fn sort_and_deduplicate_keep_last() -> Result<(), AutomationCurveError> {
    let config = PlannerConfig::new(0.0, 1.0, 10.0, 1e-6, 128, DuplicatePolicy::KeepLast);
    let input = [
        Keyframe::new(2.0, 0.9, 0.0, InterpolationMode::Linear),
        Keyframe::new(0.0, 0.1, 0.0, InterpolationMode::Linear),
        Keyframe::new(1.0, 0.3, 0.0, InterpolationMode::Linear),
        Keyframe::new(1.0 + 5e-7, 0.7, 0.0, InterpolationMode::Step),
    ];

    let plan = AutomationCurvePlan::build(&input, config)?;
    assert_eq!(plan.keyframes().len(), 3);
    assert_eq!(plan.digest().deduplicated_count, 1);
    assert!(approx_eq(plan.keyframes()[1].value, 0.7, 1e-12));
    assert_eq!(plan.keyframes()[1].mode, InterpolationMode::Step);
    Ok(())
}

#[test]
fn sort_and_deduplicate_keep_first_and_average() -> Result<(), AutomationCurveError> {
    let input = [
        Keyframe::new(0.5, 0.2, 1.0, InterpolationMode::Linear),
        Keyframe::new(0.5, 0.8, 3.0, InterpolationMode::SCurve),
    ];

    let keep_first_cfg = PlannerConfig::new(0.0, 1.0, 10.0, 1e-9, 16, DuplicatePolicy::KeepFirst);
    let first_plan = AutomationCurvePlan::build(&input, keep_first_cfg)?;
    assert!(approx_eq(first_plan.keyframes()[0].value, 0.2, 1e-12));
    assert_eq!(first_plan.keyframes()[0].mode, InterpolationMode::Linear);

    let avg_cfg = PlannerConfig::new(0.0, 1.0, 10.0, 1e-9, 16, DuplicatePolicy::Average);
    let avg_plan = AutomationCurvePlan::build(&input, avg_cfg)?;
    assert!(approx_eq(avg_plan.keyframes()[0].value, 0.5, 1e-12));
    assert!(approx_eq(avg_plan.keyframes()[0].curve_tension, 2.0, 1e-12));
    assert_eq!(avg_plan.keyframes()[0].mode, InterpolationMode::SCurve);
    Ok(())
}

#[test]
fn linear_step_exponential_and_scurve_interpolation() -> Result<(), AutomationCurveError> {
    let config = PlannerConfig::normalized_default();
    let input = [
        Keyframe::new(0.0, 0.0, 0.0, InterpolationMode::Linear),
        Keyframe::new(1.0, 1.0, 4.0, InterpolationMode::Exponential),
        Keyframe::new(2.0, 0.0, 0.0, InterpolationMode::Step),
        Keyframe::new(3.0, 1.0, 0.0, InterpolationMode::SCurve),
        Keyframe::new(4.0, 0.0, 0.0, InterpolationMode::Linear),
    ];

    let plan = AutomationCurvePlan::build(&input, config)?;
    assert!(approx_eq(plan.evaluate(0.25)?, 0.25, 1e-12));
    assert!(approx_eq(plan.evaluate(0.5)?, 0.5, 1e-12));

    let exp_mid = plan.evaluate(1.5)?;
    assert!(exp_mid > 0.5 && exp_mid < 1.0);

    assert!(approx_eq(plan.evaluate(2.0)?, 0.0, 1e-12));
    assert!(approx_eq(plan.evaluate(2.999)?, 0.0, 1e-12));
    assert!(approx_eq(plan.evaluate(3.0)?, 1.0, 1e-12));

    assert!(approx_eq(plan.evaluate(3.5)?, 0.5, 1e-12));
    assert!(plan.evaluate(3.25)? > 0.75);
    assert!(plan.evaluate(3.75)? < 0.25);

    assert!(approx_eq(plan.evaluate(0.0)?, 0.0, 1e-12));
    assert!(approx_eq(plan.evaluate(4.0)?, 0.0, 1e-12));
    assert!(approx_eq(plan.evaluate(9.0)?, 0.0, 1e-12));
    Ok(())
}

#[test]
fn exponential_extreme_curvature_stays_finite_and_monotone() -> Result<(), AutomationCurveError> {
    let config = PlannerConfig::new(0.0, 1.0, 500.0, 1e-9, 16, DuplicatePolicy::KeepLast);
    let input = [
        Keyframe::new(0.0, 0.0, 500.0, InterpolationMode::Exponential),
        Keyframe::new(1.0, 1.0, -500.0, InterpolationMode::Exponential),
        Keyframe::new(2.0, 0.0, 0.0, InterpolationMode::Linear),
    ];

    let plan = AutomationCurvePlan::build(&input, config)?;
    let samples = plan.sample_uniform(101)?;
    for s in &samples {
        assert!(s.value.is_finite());
        assert!(s.value >= 0.0 && s.value <= 1.0);
    }
    assert!(approx_eq(samples[0].value, 0.0, 1e-12));
    assert!(approx_eq(samples[50].value, 1.0, 1e-12));
    assert!(approx_eq(samples[100].value, 0.0, 1e-12));
    Ok(())
}

#[test]
fn curvature_and_value_clamping_are_recorded() -> Result<(), AutomationCurveError> {
    let config = PlannerConfig::new(0.0, 1.0, 6.0, 1e-9, 16, DuplicatePolicy::KeepLast);
    let input = [
        Keyframe::new(0.0, -0.5, 25.0, InterpolationMode::Exponential),
        Keyframe::new(1.0, 1.8, -19.0, InterpolationMode::SCurve),
    ];

    let plan = AutomationCurvePlan::build(&input, config)?;
    assert_eq!(plan.digest().clamped_count, 4);
    assert!(approx_eq(plan.keyframes()[0].value, 0.0, 1e-12));
    assert!(approx_eq(plan.keyframes()[1].value, 1.0, 1e-12));
    assert!(approx_eq(plan.segments()[0].clamped_tension, 6.0, 1e-12));
    assert!(plan.segments()[0].tension_was_clamped);
    Ok(())
}

#[test]
fn guards_reject_nan_inf_and_invalid_inputs() {
    let config = PlannerConfig::normalized_default();

    let empty = AutomationCurvePlan::build(&[], config);
    assert_eq!(empty, Err(AutomationCurveError::EmptyKeyframes));

    let nan_time = [Keyframe::new(f64::NAN, 0.5, 0.0, InterpolationMode::Linear)];
    assert!(AutomationCurvePlan::build(&nan_time, config).is_err());

    let inf_value = [Keyframe::new(
        0.0,
        f64::INFINITY,
        0.0,
        InterpolationMode::Linear,
    )];
    assert!(AutomationCurvePlan::build(&inf_value, config).is_err());

    let nan_tension = [Keyframe::new(0.0, 0.5, f64::NAN, InterpolationMode::Linear)];
    assert!(AutomationCurvePlan::build(&nan_tension, config).is_err());

    let neg_time = [Keyframe::new(-0.1, 0.5, 0.0, InterpolationMode::Linear)];
    assert_eq!(
        AutomationCurvePlan::build(&neg_time, config),
        Err(AutomationCurveError::NegativeKeyframeTime { index: 0 })
    );

    let bad_cfg = PlannerConfig::new(2.0, 1.0, 5.0, 1e-9, 16, DuplicatePolicy::KeepLast);
    let ok_kf = [Keyframe::new(0.0, 1.5, 0.0, InterpolationMode::Linear)];
    assert_eq!(
        AutomationCurvePlan::build(&ok_kf, bad_cfg),
        Err(AutomationCurveError::InvalidValueRange)
    );

    let bad_curv = PlannerConfig::new(0.0, 1.0, -1.0, 1e-9, 16, DuplicatePolicy::KeepLast);
    assert_eq!(
        AutomationCurvePlan::build(&ok_kf, bad_curv),
        Err(AutomationCurveError::InvalidCurvatureLimit)
    );
}

#[test]
fn error_messages_are_simplified_chinese() {
    let msg = AutomationCurveError::EmptyKeyframes.to_string();
    assert!(msg.contains("关键帧"));
    let q_msg = AutomationCurveError::InvalidQueryTime.to_string();
    assert!(q_msg.contains("查询时间"));
}

#[test]
fn deterministic_digest_independent_of_input_order_and_negative_zero()
-> Result<(), AutomationCurveError> {
    let config = PlannerConfig::normalized_default();
    let a = [
        Keyframe::new(0.0, 0.0, 0.0, InterpolationMode::Linear),
        Keyframe::new(2.0, 1.0, 3.0, InterpolationMode::Exponential),
        Keyframe::new(4.0, 0.2, -1.5, InterpolationMode::SCurve),
    ];
    let b = [
        Keyframe::new(4.0, 0.2, -1.5, InterpolationMode::SCurve),
        Keyframe::new(-0.0, -0.0, -0.0, InterpolationMode::Linear),
        Keyframe::new(2.0, 1.0, 3.0, InterpolationMode::Exponential),
    ];

    let plan_a = AutomationCurvePlan::build(&a, config)?;
    let plan_b = AutomationCurvePlan::build(&b, config)?;
    assert_eq!(plan_a.digest().checksum, plan_b.digest().checksum);
    assert_eq!(
        plan_a.digest().hex_checksum(),
        plan_b.digest().hex_checksum()
    );
    assert_eq!(plan_a.digest().hex_checksum().len(), 16);
    Ok(())
}

#[test]
fn batch_and_query_guards() -> Result<(), AutomationCurveError> {
    let config = PlannerConfig::normalized_default();
    let input = [
        Keyframe::new(0.0, 0.0, 0.0, InterpolationMode::Linear),
        Keyframe::new(2.0, 1.0, 0.0, InterpolationMode::Linear),
    ];
    let plan = AutomationCurvePlan::build(&input, config)?;

    assert_eq!(
        plan.evaluate(f64::NAN),
        Err(AutomationCurveError::InvalidQueryTime)
    );
    assert_eq!(
        plan.evaluate(-1.0),
        Err(AutomationCurveError::InvalidQueryTime)
    );
    assert_eq!(
        plan.sample_uniform(1),
        Err(AutomationCurveError::InvalidSampleCount)
    );

    let batch = plan.evaluate_batch(&[0.0, 0.5, 1.0, 1.5, 2.0])?;
    assert_eq!(batch.len(), 5);
    assert!(approx_eq(batch[2], 0.5, 1e-12));
    Ok(())
}
