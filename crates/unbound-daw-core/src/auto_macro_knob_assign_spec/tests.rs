use super::{
    ConflictResolution, MacroAssignError, MacroAssignment, MacroBankSpec, MacroKnobSlot,
    MacroNormRange, MacroPolarity, MacroResponseCurve, MacroSlotId, ParamArbitrationInput,
    ParamTargetId, PhysicalScale, PhysicalValueRange, default_exponential_tension,
    evaluate_arbitrated, evaluate_assignment, invert_assignment_norm, max_assignments_per_slot,
    max_macro_slots,
};

fn build_assignment(
    node: &str,
    key: &str,
    start_norm: f64,
    end_norm: f64,
    curve: MacroResponseCurve,
    priority: u16,
    label: &str,
) -> Result<MacroAssignment, MacroAssignError> {
    Ok(MacroAssignment {
        target: ParamTargetId::new(node, key)?,
        range: MacroNormRange::new(start_norm, end_norm)?,
        curve,
        physical_range: None,
        enabled: true,
        priority,
        label: label.to_string(),
    })
}

#[test]
fn normal_and_inverted_polarity_mapping() -> Result<(), MacroAssignError> {
    let slot = MacroSlotId::new(0)?;
    let normal = build_assignment(
        "fx_1",
        "cutoff",
        0.2,
        0.8,
        MacroResponseCurve::Linear,
        10,
        "滤波截止",
    )?;
    let inverted = build_assignment(
        "fx_1",
        "resonance",
        0.9,
        0.1,
        MacroResponseCurve::Linear,
        10,
        "滤波共鸣",
    )?;

    let eval_normal = evaluate_assignment(slot, &normal, 0.5)?;
    assert_eq!(eval_normal.polarity, MacroPolarity::Normal);
    assert!((eval_normal.norm_value - 0.5).abs() < 1e-9);

    let eval_inv_start = evaluate_assignment(slot, &inverted, 0.0)?;
    let eval_inv_mid = evaluate_assignment(slot, &inverted, 0.5)?;
    let eval_inv_end = evaluate_assignment(slot, &inverted, 1.0)?;
    assert_eq!(eval_inv_start.polarity, MacroPolarity::Inverted);
    assert!((eval_inv_start.norm_value - 0.9).abs() < 1e-9);
    assert!((eval_inv_mid.norm_value - 0.5).abs() < 1e-9);
    assert!((eval_inv_end.norm_value - 0.1).abs() < 1e-9);

    let restored = invert_assignment_norm(&inverted, 0.3)?;
    let forward = evaluate_assignment(slot, &inverted, restored)?;
    assert!((forward.norm_value - 0.3).abs() < 1e-9);
    Ok(())
}

#[test]
fn static_polarity_and_flip() -> Result<(), MacroAssignError> {
    let mut assignment = build_assignment(
        "fx_2",
        "mix",
        0.4,
        0.4,
        MacroResponseCurve::Linear,
        1,
        "干湿比",
    )?;
    assert_eq!(assignment.range.polarity(), MacroPolarity::Static);
    assert!(!assignment.range.is_inverted());

    assignment.range = MacroNormRange::new(0.1, 0.9)?;
    assert_eq!(assignment.range.polarity(), MacroPolarity::Normal);
    assignment.invert_polarity();
    assert_eq!(assignment.range.polarity(), MacroPolarity::Inverted);
    assert!((assignment.range.start_norm - 0.9).abs() < 1e-9);
    assert!((assignment.range.end_norm - 0.1).abs() < 1e-9);
    Ok(())
}

#[test]
fn response_curves_forward_and_inverse() -> Result<(), MacroAssignError> {
    let curves = [
        MacroResponseCurve::Linear,
        MacroResponseCurve::Logarithmic,
        MacroResponseCurve::Exponential {
            tension: default_exponential_tension(),
        },
        MacroResponseCurve::SCurve,
        MacroResponseCurve::Bipolar,
    ];
    for curve in curves {
        for sample in [0.0, 0.25, 0.5, 0.75, 1.0] {
            let shaped = curve.shape(sample)?;
            assert!((0.0..=1.0).contains(&shaped));
            let back = curve.invert_shape(shaped)?;
            assert!((back - sample).abs() < 1e-6);
        }
    }

    let stepped = MacroResponseCurve::Stepped { levels: 5 };
    assert!((stepped.shape(0.12)? - 0.0).abs() < 1e-9);
    assert!((stepped.shape(0.24)? - 0.25).abs() < 1e-9);
    assert!((stepped.shape(0.99)? - 1.0).abs() < 1e-9);
    Ok(())
}

#[test]
fn physical_value_range_logarithmic_and_linear() -> Result<(), MacroAssignError> {
    let freq = PhysicalValueRange::new(20.0, 20_000.0, PhysicalScale::Logarithmic)?;
    let mid_hz = freq.norm_to_physical(0.5)?;
    let expected = (20.0_f64 * 20_000.0_f64).sqrt();
    assert!((mid_hz - expected).abs() < 1e-6);
    assert!((freq.physical_to_norm(mid_hz)? - 0.5).abs() < 1e-9);

    let gain = PhysicalValueRange::new(-24.0, 12.0, PhysicalScale::Decibel)?;
    assert!((gain.norm_to_physical(0.5)? - (-6.0)).abs() < 1e-9);
    assert!((gain.physical_to_norm(-6.0)? - 0.5).abs() < 1e-9);

    let bad = PhysicalValueRange::new(0.0, 1000.0, PhysicalScale::Logarithmic);
    assert!(matches!(
        bad,
        Err(MacroAssignError::LogarithmicRangeRequiresPositive { .. })
    ));
    Ok(())
}

#[test]
fn bank_conflict_detection_and_resolution() -> Result<(), MacroAssignError> {
    let mut bank = MacroBankSpec::new();
    let mut slot0 = MacroKnobSlot::new(MacroSlotId::new(0)?, "主宏观")?;
    slot0.set_value_norm(0.25)?;
    slot0.add_assignment(build_assignment(
        "synth_1",
        "filter_cutoff",
        0.0,
        1.0,
        MacroResponseCurve::Linear,
        5,
        "截止低优先",
    )?)?;
    slot0.add_assignment(build_assignment(
        "synth_1",
        "drive",
        0.1,
        0.9,
        MacroResponseCurve::Linear,
        5,
        "过载",
    )?)?;

    let mut slot1 = MacroKnobSlot::new(MacroSlotId::new(1)?, "副宏观")?;
    slot1.set_value_norm(0.75)?;
    slot1.add_assignment(build_assignment(
        "synth_1",
        "filter_cutoff",
        0.0,
        1.0,
        MacroResponseCurve::Linear,
        20,
        "截止高优先",
    )?)?;

    bank.insert_slot(slot0)?;
    bank.insert_slot(slot1)?;

    let snapshot = bank.evaluate()?;
    assert_eq!(snapshot.conflicts.len(), 1);
    assert_eq!(snapshot.conflicts[0].target_key, "synth_1:filter_cutoff");
    assert_eq!(
        snapshot.values.get("synth_1:filter_cutoff").map(|v| v.slot),
        Some(MacroSlotId(1))
    );

    bank.resolve_conflicts(ConflictResolution::KeepHighestPriority);
    assert!(bank.detect_conflicts().is_empty());
    let after = bank.evaluate()?;
    assert_eq!(
        after.values.get("synth_1:filter_cutoff").map(|v| v.slot),
        Some(MacroSlotId(1))
    );
    Ok(())
}

#[test]
fn cascade_cycle_and_depth_validation() -> Result<(), MacroAssignError> {
    let mut bank = MacroBankSpec::new();
    for idx in 0..6u8 {
        bank.insert_slot(MacroKnobSlot::new(
            MacroSlotId::new(idx)?,
            format!("槽位{idx}"),
        )?)?;
    }

    assert!(matches!(
        bank.add_cascade(MacroSlotId(0), MacroSlotId(0)),
        Err(MacroAssignError::CascadeCycleDetected { .. })
    ));

    bank.add_cascade(MacroSlotId(0), MacroSlotId(1))?;
    bank.add_cascade(MacroSlotId(1), MacroSlotId(2))?;
    assert!(matches!(
        bank.add_cascade(MacroSlotId(2), MacroSlotId(0)),
        Err(MacroAssignError::CascadeCycleDetected { .. })
    ));

    bank.add_cascade(MacroSlotId(2), MacroSlotId(3))?;
    bank.add_cascade(MacroSlotId(3), MacroSlotId(4))?;
    assert!(matches!(
        bank.add_cascade(MacroSlotId(4), MacroSlotId(5)),
        Err(MacroAssignError::CascadeDepthExceeded { .. })
    ));
    Ok(())
}

#[test]
fn arbitration_priority_and_non_finite_guard() -> Result<(), MacroAssignError> {
    let touch = evaluate_arbitrated(&ParamArbitrationInput {
        hardware_touch_override: Some(0.8),
        automation_lane_value: Some(0.4),
        macro_value: Some(0.2),
        static_base: 0.1,
        modulation_offset: 0.05,
        min_val: 0.0,
        max_val: 1.0,
    })?;
    assert!((touch - 0.85).abs() < 1e-9);

    let lane = evaluate_arbitrated(&ParamArbitrationInput {
        hardware_touch_override: None,
        automation_lane_value: Some(0.4),
        macro_value: Some(0.2),
        static_base: 0.1,
        modulation_offset: 0.0,
        min_val: 0.0,
        max_val: 1.0,
    })?;
    assert!((lane - 0.4).abs() < 1e-9);

    let macro_only = evaluate_arbitrated(&ParamArbitrationInput {
        hardware_touch_override: Some(f64::NAN),
        automation_lane_value: Some(f64::INFINITY),
        macro_value: Some(0.3),
        static_base: 0.1,
        modulation_offset: 1e-40,
        min_val: 0.0,
        max_val: 1.0,
    })?;
    assert!((macro_only - 0.3).abs() < 1e-9);

    let clamped = evaluate_arbitrated(&ParamArbitrationInput {
        hardware_touch_override: None,
        automation_lane_value: None,
        macro_value: None,
        static_base: 0.9,
        modulation_offset: 0.5,
        min_val: 0.0,
        max_val: 1.0,
    })?;
    assert!((clamped - 1.0).abs() < 1e-9);
    Ok(())
}

#[test]
fn slot_and_assignment_limits_and_chinese_errors() -> Result<(), MacroAssignError> {
    assert_eq!(max_macro_slots(), 8);
    assert_eq!(max_assignments_per_slot(), 16);

    let err_slot = MacroSlotId::new(8);
    assert!(matches!(
        err_slot,
        Err(MacroAssignError::InvalidSlotIndex { .. })
    ));
    if let Err(err) = err_slot {
        assert!(err.to_string().contains("越界"));
    }

    let mut slot = MacroKnobSlot::new(MacroSlotId::new(0)?, "限制测试")?;
    for idx in 0..max_assignments_per_slot() {
        slot.add_assignment(build_assignment(
            "rack",
            &format!("param_{idx}"),
            0.0,
            1.0,
            MacroResponseCurve::Linear,
            1,
            &format!("参数{idx}"),
        )?)?;
    }
    let overflow = slot.add_assignment(build_assignment(
        "rack",
        "param_overflow",
        0.0,
        1.0,
        MacroResponseCurve::Linear,
        1,
        "超限",
    )?);
    assert!(matches!(
        overflow,
        Err(MacroAssignError::TooManyAssignments { .. })
    ));
    if let Err(err) = overflow {
        assert!(err.to_string().contains("上限"));
    }
    Ok(())
}
