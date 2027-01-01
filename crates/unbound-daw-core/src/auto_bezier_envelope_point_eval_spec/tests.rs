use super::{
    AutomationEnvelope, EnvelopeCurveKind, EnvelopeMergeMode, EnvelopePoint, EnvelopeSpecError,
    ValueBounds,
};

fn assert_close(actual: f64, target: f64, tol: f64) {
    assert!(
        (actual - target).abs() <= tol,
        "数值偏差超限: actual={actual}, target={target}, tol={tol}"
    );
}

#[test]
fn five_curves_endpoints_and_midpoints() -> Result<(), EnvelopeSpecError> {
    let curves = [
        EnvelopeCurveKind::StepHold,
        EnvelopeCurveKind::Linear,
        EnvelopeCurveKind::Exponential,
        EnvelopeCurveKind::SCurve,
        EnvelopeCurveKind::QuadraticBezier,
    ];

    for curve in curves {
        let p0 = EnvelopePoint::new(0.0, 0.2, curve);
        let p1 = EnvelopePoint::new(4.0, 0.8, EnvelopeCurveKind::Linear);
        let env = AutomationEnvelope::new(vec![p0, p1])?;

        assert_close(env.evaluate_at(0.0)?, 0.2, 1e-12);
        assert_close(env.evaluate_at(4.0)?, 0.8, 1e-12);

        let mid = env.evaluate_at(2.0)?;
        match curve {
            EnvelopeCurveKind::StepHold => assert_close(mid, 0.2, 1e-12),
            EnvelopeCurveKind::Linear => assert_close(mid, 0.5, 1e-12),
            EnvelopeCurveKind::Exponential => {
                let want_weight = (1.0_f64.exp() - 1.0) / (2.0_f64.exp() - 1.0);
                assert_close(mid, 0.2 + 0.6 * want_weight, 1e-12);
                assert!(mid < 0.5);
            }
            EnvelopeCurveKind::SCurve => {
                assert_close(mid, 0.5, 1e-12);
                let q1 = env.evaluate_at(1.0)?;
                let q3 = env.evaluate_at(3.0)?;
                assert_close(q1, 0.2 + 0.6 * 0.125, 1e-12);
                assert_close(q3, 0.2 + 0.6 * 0.875, 1e-12);
            }
            EnvelopeCurveKind::QuadraticBezier => {
                assert_close(mid, 0.5, 1e-12);
            }
        }
    }

    let bezier_pt = EnvelopePoint::new(0.0, 0.0, EnvelopeCurveKind::QuadraticBezier)
        .with_bezier_control(0.25, 0.9);
    let end_pt = EnvelopePoint::new(10.0, 1.0, EnvelopeCurveKind::Linear);
    let bezier_env = AutomationEnvelope::new(vec![bezier_pt, end_pt])?;
    assert_close(bezier_env.evaluate_at(0.0)?, 0.0, 1e-12);
    assert_close(bezier_env.evaluate_at(10.0)?, 1.0, 1e-12);
    let at_mid = bezier_env.evaluate_at(5.0)?;
    assert!(at_mid > 0.7 && at_mid < 1.0);

    let bezier_sym = EnvelopePoint::new(0.0, 0.0, EnvelopeCurveKind::QuadraticBezier)
        .with_bezier_control(0.5, 1.0);
    let sym_env = AutomationEnvelope::new(vec![bezier_sym, end_pt])?;
    assert_close(sym_env.evaluate_at(5.0)?, 0.75, 1e-12);

    let exp_neg = EnvelopePoint::new(0.0, 0.0, EnvelopeCurveKind::Exponential).with_tension(-1.0);
    let exp_env = AutomationEnvelope::new(vec![exp_neg, end_pt])?;
    let exp_mid = exp_env.evaluate_at(5.0)?;
    assert!(exp_mid > 0.7 && exp_mid < 0.75);

    Ok(())
}

#[test]
fn validation_and_chinese_error_messages() {
    let empty_err = AutomationEnvelope::new(Vec::new());
    assert_eq!(empty_err, Err(EnvelopeSpecError::EmptyEnvelope));
    if let Err(err) = empty_err {
        assert!(err.to_string().contains("不能为空"));
    }

    let nan_time = AutomationEnvelope::new(vec![EnvelopePoint::new(
        f64::NAN,
        0.5,
        EnvelopeCurveKind::Linear,
    )]);
    assert_eq!(nan_time, Err(EnvelopeSpecError::NonFiniteTime { index: 0 }));
    if let Err(err) = nan_time {
        assert!(err.to_string().contains("时间坐标不是有限数值"));
    }

    let inf_val = AutomationEnvelope::new(vec![EnvelopePoint::new(
        0.0,
        f64::INFINITY,
        EnvelopeCurveKind::Linear,
    )]);
    assert_eq!(inf_val, Err(EnvelopeSpecError::NonFiniteValue { index: 0 }));
    if let Err(err) = inf_val {
        assert!(err.to_string().contains("参数值不是有限数值"));
    }

    let out_of_range = AutomationEnvelope::new(vec![EnvelopePoint::new(
        0.0,
        1.5,
        EnvelopeCurveKind::Linear,
    )]);
    assert_eq!(
        out_of_range,
        Err(EnvelopeSpecError::ValueOutOfNormalizedRange { index: 0 })
    );
    if let Err(err) = out_of_range {
        assert!(err.to_string().contains("超出归一化范围"));
    }

    let non_monotonic = AutomationEnvelope::new(vec![
        EnvelopePoint::new(2.0, 0.3, EnvelopeCurveKind::Linear),
        EnvelopePoint::new(1.0, 0.7, EnvelopeCurveKind::Linear),
    ]);
    assert_eq!(
        non_monotonic,
        Err(EnvelopeSpecError::NonMonotonicTime { index: 1 })
    );
    if let Err(err) = non_monotonic {
        assert!(err.to_string().contains("违反非递减约束"));
    }

    let bad_tension = AutomationEnvelope::new(vec![
        EnvelopePoint::new(0.0, 0.5, EnvelopeCurveKind::SCurve).with_tension(1.5),
    ]);
    assert_eq!(
        bad_tension,
        Err(EnvelopeSpecError::TensionOutOfRange { index: 0 })
    );

    let bad_bezier = AutomationEnvelope::new(vec![
        EnvelopePoint::new(0.0, 0.5, EnvelopeCurveKind::QuadraticBezier)
            .with_bezier_control(1.2, 0.5),
    ]);
    assert_eq!(
        bad_bezier,
        Err(EnvelopeSpecError::InvalidBezierControl { index: 0 })
    );

    let bad_bounds = ValueBounds::new(10.0, 5.0);
    assert_eq!(bad_bounds, Err(EnvelopeSpecError::InvalidValueBounds));
    if let Err(err) = bad_bounds {
        assert!(err.to_string().contains("值域上下界无效"));
    }
}

#[test]
fn clamping_bounds_and_out_of_domain_evaluation() -> Result<(), EnvelopeSpecError> {
    let raw_points = vec![
        EnvelopePoint::new(1.0, -0.4, EnvelopeCurveKind::Linear),
        EnvelopePoint::new(5.0, 1.8, EnvelopeCurveKind::Linear),
    ];
    let bounds = ValueBounds::new(-60.0, 12.0)?;
    let env = AutomationEnvelope::new_clamped(raw_points)?.with_bounds(bounds);

    assert_close(env.evaluate_at(0.0)?, 0.0, 1e-12);
    assert_close(env.evaluate_at(1.0)?, 0.0, 1e-12);
    assert_close(env.evaluate_at(3.0)?, 0.5, 1e-12);
    assert_close(env.evaluate_at(5.0)?, 1.0, 1e-12);
    assert_close(env.evaluate_at(9.0)?, 1.0, 1e-12);

    assert_close(env.evaluate_at_denormalized(1.0)?, -60.0, 1e-12);
    assert_close(env.evaluate_at_denormalized(3.0)?, -24.0, 1e-12);
    assert_close(env.evaluate_at_denormalized(5.0)?, 12.0, 1e-12);
    assert_close(bounds.clamp(f64::NAN), -60.0, 1e-12);
    assert_close(bounds.normalize(-24.0)?, 0.5, 1e-12);

    assert_eq!(
        env.evaluate_at(f64::NAN),
        Err(EnvelopeSpecError::NonFiniteQueryTime)
    );
    Ok(())
}

#[test]
fn range_evaluation_and_breakpoint_sampling() -> Result<(), EnvelopeSpecError> {
    let env = AutomationEnvelope::new(vec![
        EnvelopePoint::new(0.0, 0.2, EnvelopeCurveKind::StepHold),
        EnvelopePoint::new(2.0, 0.9, EnvelopeCurveKind::Linear),
        EnvelopePoint::new(4.0, 0.1, EnvelopeCurveKind::Linear),
    ])?;

    let uniform = env.evaluate_range(0.0, 4.0, 5)?;
    assert_eq!(uniform.len(), 5);
    assert_close(uniform[0].value, 0.2, 1e-12);
    assert_close(uniform[1].value, 0.2, 1e-12);
    assert_close(uniform[2].value, 0.9, 1e-12);
    assert_close(uniform[3].value, 0.5, 1e-12);
    assert_close(uniform[4].value, 0.1, 1e-12);

    let with_bp = env.sample_with_breakpoints(0.0, 4.0, 3)?;
    assert!(with_bp.len() >= 4);
    assert_close(with_bp[0].time, 0.0, 1e-12);
    if let Some(last) = with_bp.last() {
        assert_close(last.time, 4.0, 1e-12);
        assert_close(last.value, 0.1, 1e-12);
    }
    let at_two: Vec<f64> = with_bp
        .iter()
        .filter(|s| (s.time - 2.0).abs() <= 1e-12)
        .map(|s| s.value)
        .collect();
    assert_eq!(at_two.len(), 2);
    assert_close(at_two[0], 0.2, 1e-12);
    assert_close(at_two[1], 0.9, 1e-12);

    assert_eq!(
        env.evaluate_range(3.0, 1.0, 4),
        Err(EnvelopeSpecError::InvalidSampleInterval)
    );
    assert_eq!(
        env.evaluate_range(0.0, 4.0, 1),
        Err(EnvelopeSpecError::InvalidSampleCount)
    );
    Ok(())
}

#[test]
fn merge_two_envelopes_all_modes() -> Result<(), EnvelopeSpecError> {
    let env_a = AutomationEnvelope::new(vec![
        EnvelopePoint::new(0.0, 0.2, EnvelopeCurveKind::Linear),
        EnvelopePoint::new(4.0, 0.8, EnvelopeCurveKind::Linear),
    ])?;
    let env_b = AutomationEnvelope::new(vec![
        EnvelopePoint::new(0.0, 0.6, EnvelopeCurveKind::Linear),
        EnvelopePoint::new(2.0, 0.4, EnvelopeCurveKind::Linear),
        EnvelopePoint::new(4.0, 0.2, EnvelopeCurveKind::Linear),
    ])?;

    let avg = env_a.merge_with(&env_b, EnvelopeMergeMode::Average)?;
    assert_close(avg.evaluate_at(0.0)?, 0.4, 1e-12);
    assert_close(avg.evaluate_at(2.0)?, 0.45, 1e-12);
    assert_close(avg.evaluate_at(4.0)?, 0.5, 1e-12);

    let max_env = env_a.merge_with(&env_b, EnvelopeMergeMode::Max)?;
    assert_close(max_env.evaluate_at(0.0)?, 0.6, 1e-12);
    assert_close(max_env.evaluate_at(2.0)?, 0.5, 1e-12);
    assert_close(max_env.evaluate_at(4.0)?, 0.8, 1e-12);

    let min_env = env_a.merge_with(&env_b, EnvelopeMergeMode::Min)?;
    assert_close(min_env.evaluate_at(0.0)?, 0.2, 1e-12);
    assert_close(min_env.evaluate_at(2.0)?, 0.4, 1e-12);
    assert_close(min_env.evaluate_at(4.0)?, 0.2, 1e-12);

    let mul_env = env_a.merge_with(&env_b, EnvelopeMergeMode::Multiply)?;
    assert_close(mul_env.evaluate_at(0.0)?, 0.12, 1e-12);
    assert_close(mul_env.evaluate_at(2.0)?, 0.2, 1e-12);
    assert_close(mul_env.evaluate_at(4.0)?, 0.16, 1e-12);

    let ovr_env = env_a.merge_with(&env_b, EnvelopeMergeMode::Override)?;
    assert_close(ovr_env.evaluate_at(0.0)?, 0.6, 1e-12);
    assert_close(ovr_env.evaluate_at(2.0)?, 0.4, 1e-12);
    assert_close(ovr_env.evaluate_at(4.0)?, 0.2, 1e-12);

    Ok(())
}

#[test]
fn rdp_thinning_error_bound_step_preservation_and_determinism() -> Result<(), EnvelopeSpecError> {
    let mut points = Vec::new();
    for idx in 0..=40 {
        let t = idx as f64 * 0.25;
        let ramp = (t / 10.0).clamp(0.0, 1.0);
        let ripple = 0.015 * (t * 2.3).sin();
        let val = (ramp + ripple).clamp(0.0, 1.0);
        points.push(EnvelopePoint::new(t, val, EnvelopeCurveKind::Linear));
    }
    points.push(EnvelopePoint::new(10.5, 0.9, EnvelopeCurveKind::StepHold));
    points.push(EnvelopePoint::new(12.0, 0.1, EnvelopeCurveKind::Linear));
    points.push(EnvelopePoint::new(14.0, 0.1, EnvelopeCurveKind::Linear));
    points.push(EnvelopePoint::new(14.0, 0.75, EnvelopeCurveKind::Linear));
    points.push(EnvelopePoint::new(16.0, 0.75, EnvelopeCurveKind::Linear));

    let env = AutomationEnvelope::new(points)?;
    let tolerance = 0.02;

    let report_a = env.thin_rdp(tolerance)?;
    let report_b = env.thin_rdp(tolerance)?;

    assert_eq!(report_a.checksum_fnv1a64, report_b.checksum_fnv1a64);
    assert_eq!(report_a.envelope, report_b.envelope);
    assert_eq!(report_a.original_count, env.len());
    assert!(report_a.retained_count < report_a.original_count);
    assert_eq!(
        report_a.retained_count + report_a.removed_count,
        report_a.original_count
    );
    assert!(report_a.compression_ratio > 0.0 && report_a.compression_ratio < 1.0);
    assert!(report_a.reduction_ratio() > 0.0);
    assert!(report_a.max_observed_vertical_error <= tolerance + 1e-12);

    let thinned_pts = report_a.envelope.points();
    assert_close(thinned_pts[0].time, 0.0, 1e-12);
    if let Some(last) = thinned_pts.last() {
        assert_close(last.time, 16.0, 1e-12);
    }

    assert!(
        thinned_pts
            .iter()
            .any(|p| { (p.time - 10.5).abs() <= 1e-12 && p.curve == EnvelopeCurveKind::StepHold })
    );
    assert!(thinned_pts.iter().any(|p| (p.time - 12.0).abs() <= 1e-12));
    let vertical_jump_count = thinned_pts
        .iter()
        .filter(|p| (p.time - 14.0).abs() <= 1e-12)
        .count();
    assert_eq!(vertical_jump_count, 2);

    assert_eq!(
        env.thin_rdp(-0.01),
        Err(EnvelopeSpecError::InvalidTolerance)
    );
    assert_eq!(
        env.thin_rdp(f64::NAN),
        Err(EnvelopeSpecError::InvalidTolerance)
    );

    let neg_zero = AutomationEnvelope::new(vec![
        EnvelopePoint::new(-0.0, -0.0, EnvelopeCurveKind::Linear),
        EnvelopePoint::new(1.0, 1.0, EnvelopeCurveKind::Linear),
    ])?;
    let pos_zero = AutomationEnvelope::new(vec![
        EnvelopePoint::new(0.0, 0.0, EnvelopeCurveKind::Linear),
        EnvelopePoint::new(1.0, 1.0, EnvelopeCurveKind::Linear),
    ])?;
    assert_eq!(neg_zero.fnv1a64_checksum(), pos_zero.fnv1a64_checksum());

    Ok(())
}
