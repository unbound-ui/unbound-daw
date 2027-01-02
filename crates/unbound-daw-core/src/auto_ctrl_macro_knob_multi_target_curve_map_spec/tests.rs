use super::{
    BlendMode, MacroBank, MacroBinding, MacroCurve, MacroKnob, MacroMapError, PhysicalDomain,
    RangeDirection, TargetRange, apply_deadzone,
};

fn approx_eq(a: f64, b: f64, eps: f64) -> bool {
    (a - b).abs() <= eps
}

#[test]
fn target_range_forward_and_reverse_roundtrip() -> Result<(), MacroMapError> {
    let fwd = TargetRange::new(0.2, 0.8, RangeDirection::Forward)?;
    assert!(!fwd.is_inverted());
    assert!(approx_eq(fwd.map_unit(0.0)?, 0.2, 1e-12));
    assert!(approx_eq(fwd.map_unit(0.5)?, 0.5, 1e-12));
    assert!(approx_eq(fwd.map_unit(1.0)?, 0.8, 1e-12));
    assert!(approx_eq(fwd.unmap_to_unit(0.35)?, 0.25, 1e-12));

    let rev = TargetRange::from_endpoints(0.9, 0.1)?;
    assert!(rev.is_inverted());
    assert!(approx_eq(rev.map_unit(0.0)?, 0.9, 1e-12));
    assert!(approx_eq(rev.map_unit(0.25)?, 0.7, 1e-12));
    assert!(approx_eq(rev.map_unit(1.0)?, 0.1, 1e-12));
    assert!(approx_eq(rev.unmap_to_unit(0.7)?, 0.25, 1e-12));
    assert_eq!(rev.reversed().direction(), RangeDirection::Forward);
    Ok(())
}

#[test]
fn constant_range_rejects_inverse() -> Result<(), MacroMapError> {
    let constant = TargetRange::new(0.5, 0.5, RangeDirection::Forward)?;
    assert!(constant.is_constant());
    let err = constant.unmap_to_unit(0.5);
    assert!(matches!(err, Err(MacroMapError::NonInvertibleCurve { .. })));
    Ok(())
}

#[test]
fn s_curve_symmetry_monotonicity_and_inverse() -> Result<(), MacroMapError> {
    let curve = MacroCurve::SCurve { tension: 0.7 };
    assert!(approx_eq(curve.apply(0.0)?, 0.0, 1e-12));
    assert!(approx_eq(curve.apply(0.5)?, 0.5, 1e-12));
    assert!(approx_eq(curve.apply(1.0)?, 1.0, 1e-12));

    let mut prev = -1.0;
    for step in 0..=20 {
        let x = step as f64 / 20.0;
        let y = curve.apply(x)?;
        let mirror = curve.apply(1.0 - x)?;
        assert!(approx_eq(y + mirror, 1.0, 1e-12));
        assert!(y >= prev);
        let back = curve.apply_inverse(y)?;
        assert!(approx_eq(back, x, 1e-9));
        prev = y;
    }

    let edge_slope = curve.derivative_estimate(0.05)?;
    let mid_slope = curve.derivative_estimate(0.5)?;
    assert!(mid_slope > edge_slope);

    let inv_s = MacroCurve::SCurve { tension: -0.6 };
    assert!(inv_s.derivative_estimate(0.05)? > inv_s.derivative_estimate(0.5)?);
    Ok(())
}

#[test]
fn power_log_sigmoid_and_quantized_curves() -> Result<(), MacroMapError> {
    let power = MacroCurve::Power { exponent: 2.0 };
    assert!(approx_eq(power.apply(0.5)?, 0.25, 1e-12));
    assert!(approx_eq(power.apply_inverse(0.25)?, 0.5, 1e-12));

    let log_curve = MacroCurve::Logarithmic { base: 10.0 };
    let y_log = log_curve.apply(0.35)?;
    assert!(approx_eq(log_curve.apply_inverse(y_log)?, 0.35, 1e-10));

    let sigmoid = MacroCurve::Sigmoid {
        steepness: 8.0,
        midpoint: 0.4,
    };
    assert!(approx_eq(sigmoid.apply(0.0)?, 0.0, 1e-12));
    assert!(approx_eq(sigmoid.apply(1.0)?, 1.0, 1e-12));
    let y_sig = sigmoid.apply(0.6)?;
    assert!(approx_eq(sigmoid.apply_inverse(y_sig)?, 0.6, 1e-9));

    let stepped = MacroCurve::QuantizedStepped { steps: 5 };
    assert!(!stepped.is_invertible());
    assert!(approx_eq(stepped.apply(0.12)?, 0.0, 1e-12));
    assert!(approx_eq(stepped.apply(0.51)?, 0.5, 1e-12));
    assert!(approx_eq(stepped.apply(1.0)?, 1.0, 1e-12));
    assert!(matches!(
        stepped.apply_inverse(0.5),
        Err(MacroMapError::NonInvertibleCurve { .. })
    ));
    Ok(())
}

#[test]
fn physical_domain_conversions() -> Result<(), MacroMapError> {
    let freq = PhysicalDomain::Exponential {
        min: 20.0,
        max: 20_000.0,
    };
    let mid_hz = freq.norm_to_physical(0.5)?;
    assert!(approx_eq(mid_hz, (20.0_f64 * 20_000.0_f64).sqrt(), 1e-6));
    assert!(approx_eq(freq.physical_to_norm(mid_hz)?, 0.5, 1e-9));

    let gain = PhysicalDomain::Decibel {
        min_db: -60.0,
        max_db: 6.0,
        curve_db_power: 0.5,
    };
    let db = gain.norm_to_physical(0.25)?;
    assert!(approx_eq(db, -27.0, 1e-9));
    assert!(approx_eq(gain.physical_to_norm(db)?, 0.25, 1e-9));
    Ok(())
}

#[test]
fn deadzone_and_binding_roundtrip_and_sampling() -> Result<(), MacroMapError> {
    assert!(approx_eq(apply_deadzone(0.05, 0.1)?, 0.0, 1e-12));
    assert!(approx_eq(apply_deadzone(0.95, 0.1)?, 1.0, 1e-12));
    assert!(approx_eq(apply_deadzone(0.5, 0.1)?, 0.5, 1e-12));

    let binding = MacroBinding::new(
        "filter.cutoff",
        TargetRange::from_endpoints(0.85, 0.15)?,
        MacroCurve::SCurve { tension: 0.5 },
        PhysicalDomain::Exponential {
            min: 40.0,
            max: 16_000.0,
        },
    )?
    .with_deadzone(0.05)?;

    let out = binding.evaluate(0.32)?;
    assert!(out.inverted);
    let recovered = binding.solve_macro_for_target_norm(out.normalized)?;
    assert!(approx_eq(recovered, 0.32, 1e-9));

    let samples = binding.sample_curve(11)?;
    assert_eq!(samples.len(), 11);
    assert!(approx_eq(samples[0].mapped_norm, 0.85, 1e-12));
    assert!(approx_eq(samples[10].mapped_norm, 0.15, 1e-12));
    Ok(())
}

#[test]
fn macro_bank_multi_target_conflicts_and_blend_modes() -> Result<(), MacroMapError> {
    let mut bank = MacroBank::default();
    let mut macro_a = MacroKnob::new("macro.1", "音色亮度", 0.5)?;
    macro_a.set_pickup_tolerance(0.05)?;
    assert!(!macro_a.try_pickup_value(0.8)?);
    assert!(macro_a.try_pickup_value(0.53)?);
    assert!(approx_eq(macro_a.value_norm(), 0.53, 1e-12));
    bank.register_macro(macro_a)?;
    bank.register_macro(MacroKnob::new("macro.2", "空间湿声", 0.8)?)?;

    bank.bind_target(
        "macro.1",
        MacroBinding::new(
            "filter.cutoff",
            TargetRange::full_forward(),
            MacroCurve::Linear,
            PhysicalDomain::unit(),
        )?
        .with_priority(10),
    )?;
    bank.bind_target(
        "macro.1",
        MacroBinding::new(
            "reverb.mix",
            TargetRange::full_forward(),
            MacroCurve::Linear,
            PhysicalDomain::unit(),
        )?
        .with_priority(10),
    )?;
    bank.bind_target(
        "macro.2",
        MacroBinding::new(
            "reverb.mix",
            TargetRange::full_reverse(),
            MacroCurve::Linear,
            PhysicalDomain::unit(),
        )?
        .with_priority(50),
    )?;
    bank.bind_target(
        "macro.2",
        MacroBinding::new(
            "delay.bypass",
            TargetRange::full_forward(),
            MacroCurve::Linear,
            PhysicalDomain::unit(),
        )?
        .with_enabled(false),
    )?;

    let eval_a = bank.set_macro_value("macro.1", 0.6)?;
    assert_eq!(eval_a.outputs.len(), 2);

    let conflicts = bank.detect_conflicts();
    assert!(conflicts.has_conflicts());
    assert_eq!(conflicts.conflict_count(), 1);
    assert!(conflicts.overlapping_targets.contains_key("reverb.mix"));

    let avg = bank.evaluate_blended(BlendMode::Average)?;
    assert!(approx_eq(avg["reverb.mix"], 0.4, 1e-12));
    let sum = bank.evaluate_blended(BlendMode::SumClamped)?;
    assert!(approx_eq(sum["reverb.mix"], 0.8, 1e-12));
    let prio = bank.evaluate_blended(BlendMode::HighestPriority)?;
    assert!(approx_eq(prio["reverb.mix"], 0.2, 1e-12));
    assert!(!prio.contains_key("delay.bypass"));

    assert!(bank.summary_zh().contains("跨旋钮冲突目标数：1"));
    Ok(())
}

#[test]
fn validation_errors_are_simplified_chinese() {
    let err_unit = MacroKnob::new("m1", "测试", 1.5);
    assert!(matches!(
        err_unit,
        Err(MacroMapError::OutOfUnitRange { .. })
    ));
    if let Err(err) = err_unit {
        assert!(err.to_string().contains("超出归一化区间"));
    }

    let err_step = (MacroCurve::QuantizedStepped { steps: 1 }).validate();
    assert!(matches!(
        err_step,
        Err(MacroMapError::InvalidStepCount { .. })
    ));
    if let Err(err) = err_step {
        assert!(err.to_string().contains("量化阶梯数"));
    }

    let err_nan = (MacroCurve::SCurve { tension: f64::NAN }).validate();
    assert!(matches!(err_nan, Err(MacroMapError::NonFiniteValue { .. })));
    if let Err(err) = err_nan {
        assert!(err.to_string().contains("非有限数值"));
    }

    let locked_check = (|| -> Result<(), MacroMapError> {
        let mut knob = MacroKnob::new("m2", "锁定旋钮", 0.3)?;
        knob.set_locked(true);
        knob.set_value_norm(0.7)
    })();
    assert!(matches!(
        locked_check,
        Err(MacroMapError::MacroLocked { .. })
    ));
    if let Err(err) = locked_check {
        assert!(err.to_string().contains("已锁定"));
    }
}
