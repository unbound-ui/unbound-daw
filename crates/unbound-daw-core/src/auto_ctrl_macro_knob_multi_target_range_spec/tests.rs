use super::{
    ConflictResolutionPolicy, CurveInvertMode, MacroCurveShape, MacroMappingError,
    MacroMappingPlan, MacroTargetBinding, MacroTargetKey,
};

fn make_key(track: &str, device: &str, param: &str) -> Result<MacroTargetKey, MacroMappingError> {
    MacroTargetKey::new(track, device, param)
}

fn assert_close(actual: f64, expected: f64, epsilon: f64) -> bool {
    (actual - expected).abs() <= epsilon
}

#[test]
fn target_key_rejects_empty_fields() -> Result<(), MacroMappingError> {
    assert!(matches!(
        MacroTargetKey::new("   ", "synth", "cutoff"),
        Err(MacroMappingError::EmptyIdentifier {
            field: "轨道标识"
        })
    ));
    assert!(matches!(
        MacroTargetKey::new("track-1", "", "cutoff"),
        Err(MacroMappingError::EmptyIdentifier {
            field: "设备标识"
        })
    ));
    assert!(matches!(
        MacroTargetKey::new("track-1", "synth", "\t\n"),
        Err(MacroMappingError::EmptyIdentifier {
            field: "参数标识"
        })
    ));
    let key = make_key(" track-1 ", " synth-a ", " cutoff ")?;
    assert_eq!(key.canonical_id(), "track-1::synth-a::cutoff");
    Ok(())
}

#[test]
fn linear_and_curved_shapes_evaluate_accurately() -> Result<(), MacroMappingError> {
    let linear = MacroCurveShape::Linear.evaluate(0.25)?;
    assert!(assert_close(linear, 0.25, 1e-9));

    let expo = MacroCurveShape::Exponential { tension: 2.0 }.evaluate(0.5)?;
    assert!(assert_close(expo, 0.25, 1e-9));

    let log_val = MacroCurveShape::Logarithmic { steepness: 9.0 }.evaluate(0.5)?;
    let expected_log = (5.5_f64).ln() / (10.0_f64).ln();
    assert!(assert_close(log_val, expected_log, 1e-9));

    let s_mid = MacroCurveShape::SCurve.evaluate(0.5)?;
    assert!(assert_close(s_mid, 0.5, 1e-9));
    let s_quarter = MacroCurveShape::SCurve.evaluate(0.25)?;
    assert!(assert_close(s_quarter, 0.15625, 1e-9));

    let stepped_low = MacroCurveShape::Stepped { steps: 5 }.evaluate(0.1)?;
    let stepped_mid = MacroCurveShape::Stepped { steps: 5 }.evaluate(0.5)?;
    let stepped_high = MacroCurveShape::Stepped { steps: 5 }.evaluate(0.95)?;
    assert!(assert_close(stepped_low, 0.0, 1e-9));
    assert!(assert_close(stepped_mid, 0.5, 1e-9));
    assert!(assert_close(stepped_high, 1.0, 1e-9));
    Ok(())
}

#[test]
fn curve_validation_rejects_bad_parameters() {
    assert!(matches!(
        MacroCurveShape::Exponential { tension: 0.0 }.validate(),
        Err(MacroMappingError::InvalidCurveParameter {
            curve: "指数曲线",
            ..
        })
    ));
    assert!(matches!(
        MacroCurveShape::Logarithmic {
            steepness: f64::NAN
        }
        .validate(),
        Err(MacroMappingError::InvalidCurveParameter {
            curve: "对数曲线",
            ..
        })
    ));
    assert!(matches!(
        MacroCurveShape::Stepped { steps: 1 }.validate(),
        Err(MacroMappingError::InvalidStepCount { steps: 1 })
    ));
}

#[test]
fn reverse_modes_differ_for_asymmetric_curve() -> Result<(), MacroMappingError> {
    let key = make_key("t1", "filter", "cutoff")?;
    let base = MacroTargetBinding {
        target: key.clone(),
        min_value: 200.0,
        max_value: 2200.0,
        curve: MacroCurveShape::Exponential { tension: 2.0 },
        invert_mode: CurveInvertMode::Normal,
        priority: 1,
        enabled: true,
    };
    let input_rev = MacroTargetBinding {
        target: key.clone(),
        invert_mode: CurveInvertMode::InputReverse,
        ..base.clone()
    };
    let output_rev = MacroTargetBinding {
        target: key,
        invert_mode: CurveInvertMode::OutputReverse,
        ..base.clone()
    };

    let n = base.map_normalized(0.25)?;
    let i = input_rev.map_normalized(0.25)?;
    let o = output_rev.map_normalized(0.25)?;

    assert!(assert_close(n, 200.0 + 0.0625 * 2000.0, 1e-6));
    assert!(assert_close(i, 200.0 + 0.5625 * 2000.0, 1e-6));
    assert!(assert_close(o, 200.0 + 0.9375 * 2000.0, 1e-6));
    assert!(i < o);
    Ok(())
}

#[test]
fn invalid_range_and_position_are_rejected() -> Result<(), MacroMappingError> {
    let key = make_key("t1", "amp", "gain")?;
    let bad_range = MacroTargetBinding {
        target: key.clone(),
        min_value: 1.0,
        max_value: 0.2,
        curve: MacroCurveShape::Linear,
        invert_mode: CurveInvertMode::Normal,
        priority: 0,
        enabled: true,
    };
    assert!(matches!(
        bad_range.validate(),
        Err(MacroMappingError::InvalidRange { .. })
    ));

    let valid = MacroTargetBinding {
        target: key,
        min_value: 0.0,
        max_value: 1.0,
        curve: MacroCurveShape::Linear,
        invert_mode: CurveInvertMode::Normal,
        priority: 0,
        enabled: true,
    };
    assert!(matches!(
        valid.map_normalized(1.2),
        Err(MacroMappingError::InvalidMacroPosition { .. })
    ));
    assert!(matches!(
        valid.map_normalized(f64::INFINITY),
        Err(MacroMappingError::NonFiniteValue { .. })
    ));
    Ok(())
}

#[test]
fn conflict_policy_reject_returns_duplicate_error() -> Result<(), MacroMappingError> {
    let key = make_key("t1", "eq", "freq")?;
    let b1 = MacroTargetBinding {
        target: key.clone(),
        min_value: 100.0,
        max_value: 1000.0,
        curve: MacroCurveShape::Linear,
        invert_mode: CurveInvertMode::Normal,
        priority: 1,
        enabled: true,
    };
    let b2 = MacroTargetBinding {
        target: key,
        min_value: 200.0,
        max_value: 2000.0,
        priority: 2,
        ..b1.clone()
    };
    let res = MacroMappingPlan::build("macro-1", vec![b1, b2], ConflictResolutionPolicy::Reject);
    assert!(matches!(
        res,
        Err(MacroMappingError::DuplicateTarget { ref target }) if target == "t1::eq::freq"
    ));
    Ok(())
}

#[test]
fn conflict_policies_deduplicate_deterministically() -> Result<(), MacroMappingError> {
    let key = make_key("t1", "delay", "mix")?;
    let low = MacroTargetBinding {
        target: key.clone(),
        min_value: 0.0,
        max_value: 0.4,
        curve: MacroCurveShape::Linear,
        invert_mode: CurveInvertMode::Normal,
        priority: 10,
        enabled: true,
    };
    let high = MacroTargetBinding {
        target: key.clone(),
        min_value: 0.0,
        max_value: 0.8,
        priority: 20,
        ..low.clone()
    };
    let lower_last = MacroTargetBinding {
        target: key.clone(),
        min_value: 0.0,
        max_value: 0.2,
        priority: 5,
        ..low.clone()
    };

    let first_plan = MacroMappingPlan::build(
        "macro-mix",
        vec![low.clone(), high.clone()],
        ConflictResolutionPolicy::KeepFirst,
    )?;
    assert_eq!(first_plan.target_count(), 1);
    assert_eq!(first_plan.deduplicated_records.len(), 1);
    let first_val = first_plan.resolve_all(1.0)?;
    assert!(assert_close(
        first_val.get(&key).copied().unwrap_or(-1.0),
        0.4,
        1e-9
    ));

    let last_plan = MacroMappingPlan::build(
        "macro-mix",
        vec![low.clone(), high.clone()],
        ConflictResolutionPolicy::KeepLast,
    )?;
    assert_eq!(last_plan.deduplicated_records.len(), 1);
    let last_val = last_plan.resolve_all(1.0)?;
    assert!(assert_close(
        last_val.get(&key).copied().unwrap_or(-1.0),
        0.8,
        1e-9
    ));

    let prio_plan = MacroMappingPlan::build(
        "macro-mix",
        vec![low, high, lower_last],
        ConflictResolutionPolicy::KeepHighestPriority,
    )?;
    assert_eq!(prio_plan.deduplicated_records.len(), 2);
    let prio_val = prio_plan.resolve_all(1.0)?;
    assert!(assert_close(
        prio_val.get(&key).copied().unwrap_or(-1.0),
        0.8,
        1e-9
    ));
    Ok(())
}

#[test]
fn multi_target_plan_resolves_only_enabled_targets() -> Result<(), MacroMappingError> {
    let k1 = make_key("t1", "synth", "cutoff")?;
    let k2 = make_key("t1", "synth", "resonance")?;
    let k3 = make_key("t2", "reverb", "decay")?;

    let plan = MacroMappingPlan::build(
        "macro-main",
        vec![
            MacroTargetBinding {
                target: k1.clone(),
                min_value: 100.0,
                max_value: 500.0,
                curve: MacroCurveShape::Linear,
                invert_mode: CurveInvertMode::Normal,
                priority: 1,
                enabled: true,
            },
            MacroTargetBinding {
                target: k2.clone(),
                min_value: 0.0,
                max_value: 1.0,
                curve: MacroCurveShape::Linear,
                invert_mode: CurveInvertMode::OutputReverse,
                priority: 1,
                enabled: false,
            },
            MacroTargetBinding {
                target: k3.clone(),
                min_value: 1.0,
                max_value: 5.0,
                curve: MacroCurveShape::Linear,
                invert_mode: CurveInvertMode::Normal,
                priority: 2,
                enabled: true,
            },
        ],
        ConflictResolutionPolicy::Reject,
    )?;

    assert_eq!(plan.target_count(), 3);
    let active = plan.active_target_keys();
    assert!(active.contains(&k1));
    assert!(!active.contains(&k2));
    assert!(active.contains(&k3));

    let all_vals = plan.resolve_all(0.5)?;
    assert_eq!(all_vals.len(), 3);
    assert!(assert_close(
        all_vals.get(&k2).copied().unwrap_or(-1.0),
        0.5,
        1e-9
    ));

    let enabled_vals = plan.resolve_enabled(0.5)?;
    assert_eq!(enabled_vals.len(), 2);
    assert!(assert_close(
        enabled_vals.get(&k1).copied().unwrap_or(-1.0),
        300.0,
        1e-9
    ));
    assert!(assert_close(
        enabled_vals.get(&k3).copied().unwrap_or(-1.0),
        3.0,
        1e-9
    ));
    Ok(())
}

#[test]
fn error_messages_are_simplified_chinese() {
    let err = MacroMappingError::DuplicateTarget {
        target: String::from("t1::eq::gain"),
    };
    let text = err.to_string();
    assert!(text.contains("冲突"));
    assert!(text.contains("t1::eq::gain"));
}
