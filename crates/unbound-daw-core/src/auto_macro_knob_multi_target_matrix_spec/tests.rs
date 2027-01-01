use super::{
    MacroId, MacroKnobMatrixSpec, MacroKnobSpec, MacroMatrixError, MacroPolarity, MappingCurve,
    MappingSlotId, MappingSlotSpec, ParameterTargetId, ParameterTargetSpec, TargetBlendPolicy,
    TargetEndpoint,
};

fn approx_eq(a: f64, b: f64, eps: f64) -> bool {
    (a - b).abs() <= eps
}

fn make_slot(
    id: u32,
    source_macro: u32,
    target: TargetEndpoint,
    min_value: f64,
    max_value: f64,
) -> MappingSlotSpec {
    MappingSlotSpec {
        id: MappingSlotId::new(id),
        source_macro: MacroId::new(source_macro),
        target,
        min_value,
        max_value,
        invert: false,
        curve: MappingCurve::Linear,
        deadzone: 0.0,
        quantize_steps: None,
        weight: 1.0,
        priority: 0,
        enabled: true,
        last_touched_seq: 0,
    }
}

#[test]
fn macro_polarity_and_validation() -> Result<(), MacroMatrixError> {
    assert_eq!(MacroId::new(7).get(), 7);
    assert_eq!(MappingSlotId::new(9).get(), 9);
    assert_eq!(MacroPolarity::Unipolar.bounds(), (0.0, 1.0));
    assert_eq!(MacroPolarity::Bipolar.bounds(), (-1.0, 1.0));
    assert!(approx_eq(
        MacroPolarity::Unipolar.to_unit_normalized(0.25),
        0.25,
        1e-9
    ));
    assert!(approx_eq(
        MacroPolarity::Unipolar.from_unit_normalized(0.75),
        0.75,
        1e-9
    ));
    assert!(approx_eq(
        MacroPolarity::Bipolar.to_unit_normalized(0.0),
        0.5,
        1e-9
    ));
    assert!(approx_eq(
        MacroPolarity::Bipolar.from_unit_normalized(0.0),
        -1.0,
        1e-9
    ));
    assert!(approx_eq(
        MacroPolarity::Bipolar.from_unit_normalized(1.0),
        1.0,
        1e-9
    ));

    let empty_err = MacroKnobSpec::new(MacroId::new(1), "   ", MacroPolarity::Unipolar, 0.0);
    assert!(matches!(
        empty_err,
        Err(MacroMatrixError::EmptyMacroName { .. })
    ));

    let range_err = MacroKnobSpec::new(MacroId::new(2), "滤波宏", MacroPolarity::Unipolar, -0.2);
    assert!(matches!(
        range_err,
        Err(MacroMatrixError::ValueOutOfPolarityRange { .. })
    ));

    let nan_err = MacroKnobSpec::new(MacroId::new(3), "声像宏", MacroPolarity::Bipolar, f64::NAN);
    assert!(matches!(
        nan_err,
        Err(MacroMatrixError::NonFiniteValue { .. })
    ));

    let mut matrix = MacroKnobMatrixSpec::new();
    let knob = MacroKnobSpec::new(MacroId::new(1), "主滤波器", MacroPolarity::Bipolar, 0.0)?;
    matrix.register_macro(knob)?;
    matrix.set_macro_value(MacroId::new(1), -0.5)?;
    assert_eq!(
        matrix.macro_spec(MacroId::new(1)).map(|m| m.value),
        Some(-0.5)
    );
    matrix.reset_macro_to_default(MacroId::new(1))?;
    assert_eq!(
        matrix.macro_spec(MacroId::new(1)).map(|m| m.value),
        Some(0.0)
    );
    Ok(())
}

#[test]
fn curves_invert_deadzone_and_quantization() -> Result<(), MacroMatrixError> {
    let target = ParameterTargetId::new(1, 0, 10);

    let mut power_slot = make_slot(1, 1, TargetEndpoint::Parameter(target), 0.0, 100.0);
    power_slot.curve = MappingCurve::Power { exponent: 2.0 };
    power_slot.validate()?;
    assert!(approx_eq(
        power_slot.evaluate_value(MacroPolarity::Unipolar, 0.5),
        25.0,
        1e-9
    ));

    let mut log_slot = make_slot(2, 1, TargetEndpoint::Parameter(target), 0.0, 100.0);
    log_slot.curve = MappingCurve::Logarithmic { steepness: 9.0 };
    log_slot.validate()?;
    let log_mid = log_slot.evaluate_value(MacroPolarity::Unipolar, 0.5);
    assert!(log_mid > 70.0 && log_mid < 80.0);

    let mut stepped_slot = make_slot(3, 1, TargetEndpoint::Parameter(target), 0.0, 100.0);
    stepped_slot.curve = MappingCurve::Stepped { steps: 5 };
    stepped_slot.validate()?;
    assert!(approx_eq(
        stepped_slot.evaluate_value(MacroPolarity::Unipolar, 0.49),
        25.0,
        1e-9
    ));
    assert!(approx_eq(
        stepped_slot.evaluate_value(MacroPolarity::Unipolar, 0.50),
        50.0,
        1e-9
    ));

    let mut inverted_slot = make_slot(4, 1, TargetEndpoint::Parameter(target), 20.0, 220.0);
    inverted_slot.invert = true;
    inverted_slot.validate()?;
    assert!(approx_eq(
        inverted_slot.evaluate_value(MacroPolarity::Unipolar, 0.25),
        170.0,
        1e-9
    ));

    let mut dz_uni = make_slot(5, 1, TargetEndpoint::Parameter(target), 0.0, 1.0);
    dz_uni.deadzone = 0.2;
    dz_uni.validate()?;
    assert!(approx_eq(
        dz_uni.evaluate_value(MacroPolarity::Unipolar, 0.15),
        0.0,
        1e-9
    ));
    assert!(approx_eq(
        dz_uni.evaluate_value(MacroPolarity::Unipolar, 0.6),
        0.5,
        1e-9
    ));

    let mut dz_bi = make_slot(6, 1, TargetEndpoint::Parameter(target), -10.0, 10.0);
    dz_bi.deadzone = 0.2;
    dz_bi.validate()?;
    assert!(approx_eq(
        dz_bi.evaluate_value(MacroPolarity::Bipolar, 0.15),
        0.0,
        1e-9
    ));
    assert!(approx_eq(
        dz_bi.evaluate_value(MacroPolarity::Bipolar, -0.6),
        -5.0,
        1e-9
    ));

    let mut quant_slot = make_slot(7, 1, TargetEndpoint::Parameter(target), 0.0, 100.0);
    quant_slot.quantize_steps = Some(5);
    quant_slot.validate()?;
    assert!(approx_eq(
        quant_slot.evaluate_value(MacroPolarity::Unipolar, 0.62),
        50.0,
        1e-9
    ));
    assert!(approx_eq(
        quant_slot.evaluate_value(MacroPolarity::Unipolar, 0.63),
        75.0,
        1e-9
    ));

    Ok(())
}

#[test]
fn one_to_many_fanout_and_blend_policies() -> Result<(), MacroMatrixError> {
    let mut matrix = MacroKnobMatrixSpec::new();
    matrix.register_macro(MacroKnobSpec::new(
        MacroId::new(1),
        "能量宏",
        MacroPolarity::Unipolar,
        0.5,
    )?)?;
    matrix.register_macro(MacroKnobSpec::new(
        MacroId::new(2),
        "色彩宏",
        MacroPolarity::Unipolar,
        0.8,
    )?)?;

    let t_add = ParameterTargetId::new(1, 0, 1);
    let t_avg = ParameterTargetId::new(1, 0, 2);
    let t_pri = ParameterTargetId::new(1, 0, 3);
    let t_lww = ParameterTargetId::new(1, 0, 4);

    matrix.register_target(ParameterTargetSpec::new(
        t_add,
        0.2,
        0.0,
        1.0,
        TargetBlendPolicy::AdditiveClamp,
    )?)?;
    matrix.register_target(ParameterTargetSpec::new(
        t_avg,
        0.0,
        0.0,
        100.0,
        TargetBlendPolicy::Average,
    )?)?;
    matrix.register_target(ParameterTargetSpec::new(
        t_pri,
        0.0,
        0.0,
        100.0,
        TargetBlendPolicy::MaxPriority,
    )?)?;
    matrix.register_target(ParameterTargetSpec::new(
        t_lww,
        0.0,
        0.0,
        100.0,
        TargetBlendPolicy::LastWriteWins,
    )?)?;

    matrix.add_mapping_slot(make_slot(1, 1, TargetEndpoint::Parameter(t_add), 0.0, 1.0))?;
    matrix.add_mapping_slot(make_slot(2, 2, TargetEndpoint::Parameter(t_add), 0.0, 1.0))?;

    let mut avg_s1 = make_slot(3, 1, TargetEndpoint::Parameter(t_avg), 0.0, 100.0);
    avg_s1.weight = 1.0;
    let mut avg_s2 = make_slot(4, 2, TargetEndpoint::Parameter(t_avg), 0.0, 100.0);
    avg_s2.weight = 3.0;
    matrix.add_mapping_slot(avg_s1)?;
    matrix.add_mapping_slot(avg_s2)?;

    let mut pri_low = make_slot(5, 1, TargetEndpoint::Parameter(t_pri), 0.0, 100.0);
    pri_low.priority = 10;
    let mut pri_high = make_slot(6, 2, TargetEndpoint::Parameter(t_pri), 0.0, 100.0);
    pri_high.priority = 20;
    matrix.add_mapping_slot(pri_low)?;
    matrix.add_mapping_slot(pri_high)?;

    matrix.add_mapping_slot(make_slot(
        7,
        1,
        TargetEndpoint::Parameter(t_lww),
        0.0,
        100.0,
    ))?;
    matrix.add_mapping_slot(make_slot(
        8,
        2,
        TargetEndpoint::Parameter(t_lww),
        0.0,
        100.0,
    ))?;
    matrix.set_macro_value(MacroId::new(1), 0.6)?;

    let snap = matrix.evaluate_snapshot()?;

    let add_res = snap
        .target_values
        .get(&t_add)
        .ok_or(MacroMatrixError::ParameterTargetNotFound { target: t_add })?;
    assert!(approx_eq(add_res.value, 1.0, 1e-9));
    assert!(add_res.clamped);
    assert_eq!(add_res.active_contributors, 2);

    let avg_res = snap
        .target_values
        .get(&t_avg)
        .ok_or(MacroMatrixError::ParameterTargetNotFound { target: t_avg })?;
    assert!(approx_eq(avg_res.value, 75.0, 1e-9));

    let pri_res = snap
        .target_values
        .get(&t_pri)
        .ok_or(MacroMatrixError::ParameterTargetNotFound { target: t_pri })?;
    assert!(approx_eq(pri_res.value, 80.0, 1e-9));
    assert_eq!(pri_res.winning_slot, Some(MappingSlotId::new(6)));

    let lww_res = snap
        .target_values
        .get(&t_lww)
        .ok_or(MacroMatrixError::ParameterTargetNotFound { target: t_lww })?;
    assert!(approx_eq(lww_res.value, 60.0, 1e-9));
    assert_eq!(lww_res.winning_slot, Some(MappingSlotId::new(7)));

    matrix.set_target_blend_policy(t_lww, TargetBlendPolicy::Average)?;
    assert_eq!(
        matrix.target_spec(t_lww).map(|t| t.blend_policy),
        Some(TargetBlendPolicy::Average)
    );
    Ok(())
}

#[test]
fn macro_chaining_and_cycle_detection() -> Result<(), MacroMatrixError> {
    let mut matrix = MacroKnobMatrixSpec::new();
    matrix.register_macro(MacroKnobSpec::new(
        MacroId::new(1),
        "上游宏",
        MacroPolarity::Unipolar,
        0.5,
    )?)?;
    matrix.register_macro(MacroKnobSpec::new(
        MacroId::new(2),
        "中游宏",
        MacroPolarity::Unipolar,
        0.1,
    )?)?;
    matrix.register_macro(MacroKnobSpec::new(
        MacroId::new(3),
        "下游宏",
        MacroPolarity::Unipolar,
        0.0,
    )?)?;

    let target = ParameterTargetId::new(2, 1, 7);
    matrix.register_target(ParameterTargetSpec::new(
        target,
        0.0,
        0.0,
        100.0,
        TargetBlendPolicy::LastWriteWins,
    )?)?;

    matrix.add_mapping_slot(make_slot(
        1,
        1,
        TargetEndpoint::Macro(MacroId::new(2)),
        0.0,
        0.8,
    ))?;
    matrix.add_mapping_slot(make_slot(
        2,
        2,
        TargetEndpoint::Macro(MacroId::new(3)),
        0.0,
        1.0,
    ))?;
    matrix.add_mapping_slot(make_slot(
        3,
        3,
        TargetEndpoint::Parameter(target),
        0.0,
        100.0,
    ))?;

    let self_loop = matrix.add_mapping_slot(make_slot(
        10,
        1,
        TargetEndpoint::Macro(MacroId::new(1)),
        0.0,
        1.0,
    ));
    assert!(matches!(
        self_loop,
        Err(MacroMatrixError::MacroCycleDetected { .. })
    ));

    let three_cycle = matrix.add_mapping_slot(make_slot(
        11,
        3,
        TargetEndpoint::Macro(MacroId::new(1)),
        0.0,
        1.0,
    ));
    match three_cycle {
        Err(MacroMatrixError::MacroCycleDetected { cycle }) => {
            assert_eq!(
                cycle,
                vec![
                    MacroId::new(1),
                    MacroId::new(2),
                    MacroId::new(3),
                    MacroId::new(1),
                ]
            );
        }
        other => {
            assert!(
                matches!(other, Err(MacroMatrixError::MacroCycleDetected { .. })),
                "应检测到三节点宏循环依赖"
            );
        }
    }

    let mut disabled_cycle_slot =
        make_slot(12, 3, TargetEndpoint::Macro(MacroId::new(1)), 0.0, 1.0);
    disabled_cycle_slot.enabled = false;
    matrix.add_mapping_slot(disabled_cycle_slot)?;
    assert_eq!(matrix.detect_macro_cycle(), None);

    let reenable_err = matrix.set_slot_enabled(MappingSlotId::new(12), true);
    assert!(matches!(
        reenable_err,
        Err(MacroMatrixError::MacroCycleDetected { .. })
    ));

    let order = matrix.topological_macro_order()?;
    assert_eq!(
        order,
        vec![MacroId::new(1), MacroId::new(2), MacroId::new(3)]
    );

    let snap = matrix.evaluate_snapshot()?;
    let m2_val = snap
        .macro_effective_values
        .get(&MacroId::new(2))
        .copied()
        .ok_or(MacroMatrixError::MacroNotFound {
            macro_id: MacroId::new(2),
        })?;
    let m3_val = snap
        .macro_effective_values
        .get(&MacroId::new(3))
        .copied()
        .ok_or(MacroMatrixError::MacroNotFound {
            macro_id: MacroId::new(3),
        })?;
    assert!(approx_eq(m2_val, 0.5, 1e-9));
    assert!(approx_eq(m3_val, 0.5, 1e-9));

    let t_res = snap
        .target_values
        .get(&target)
        .ok_or(MacroMatrixError::ParameterTargetNotFound { target })?;
    assert!(approx_eq(t_res.value, 50.0, 1e-9));

    matrix.set_macro_enabled(MacroId::new(1), false)?;
    let snap_disabled = matrix.evaluate_snapshot()?;
    let t_res_disabled = snap_disabled
        .target_values
        .get(&target)
        .ok_or(MacroMatrixError::ParameterTargetNotFound { target })?;
    assert!(approx_eq(t_res_disabled.value, 10.0, 1e-9));
    Ok(())
}

#[test]
fn snapshot_diff_export_and_removals() -> Result<(), MacroMatrixError> {
    let mut matrix = MacroKnobMatrixSpec::new();
    matrix.register_macro(MacroKnobSpec::new(
        MacroId::new(1),
        "混响宏",
        MacroPolarity::Unipolar,
        0.2,
    )?)?;
    let t1 = ParameterTargetId::new(3, 0, 1);
    let t2 = ParameterTargetId::new(3, 0, 2);
    let t3 = ParameterTargetId::new(3, 0, 3);
    matrix.register_target(ParameterTargetSpec::new(
        t1,
        0.0,
        0.0,
        10.0,
        TargetBlendPolicy::LastWriteWins,
    )?)?;
    matrix.register_target(ParameterTargetSpec::new(
        t2,
        1.0,
        0.0,
        10.0,
        TargetBlendPolicy::LastWriteWins,
    )?)?;
    matrix.add_mapping_slot(make_slot(1, 1, TargetEndpoint::Parameter(t1), 0.0, 10.0))?;
    assert!(matrix.slot_spec(MappingSlotId::new(1)).is_some());

    let before = matrix.evaluate_snapshot()?;
    let same_diff = MacroKnobMatrixSpec::diff_snapshots(&before, &before, 1e-6)?;
    assert!(same_diff.is_empty());
    assert_eq!(same_diff.changed_count(), 0);

    matrix.set_macro_value(MacroId::new(1), 0.7)?;
    matrix.remove_target(t2)?;
    matrix.register_target(ParameterTargetSpec::new(
        t3,
        5.0,
        0.0,
        10.0,
        TargetBlendPolicy::AdditiveClamp,
    )?)?;
    let after = matrix.evaluate_snapshot()?;
    assert!(matrix.revision() > before.revision);

    let diff = MacroKnobMatrixSpec::diff_snapshots(&before, &after, 1e-6)?;
    assert!(!diff.is_empty());
    assert_eq!(diff.macro_deltas.len(), 1);
    assert_eq!(diff.target_deltas.len(), 1);
    assert!(diff.added_targets.contains(&t3));
    assert!(diff.removed_targets.contains(&t2));
    assert_eq!(diff.changed_count(), 4);

    let summary = diff.export_summary_zh();
    assert!(summary.contains("快照差异"));
    assert!(summary.contains("宏变更"));
    assert!(summary.contains("目标变更"));
    assert!(summary.contains("新增目标"));
    assert!(summary.contains("移除目标"));

    matrix.remove_mapping_slot(MappingSlotId::new(1))?;
    matrix.remove_macro(MacroId::new(1))?;
    assert!(matrix.macro_spec(MacroId::new(1)).is_none());

    let bad_tol = MacroKnobMatrixSpec::diff_snapshots(&before, &after, -0.1);
    assert!(matches!(
        bad_tol,
        Err(MacroMatrixError::InvalidTolerance { .. })
    ));
    Ok(())
}

#[test]
fn error_messages_are_simplified_chinese() {
    let errors = [
        MacroMatrixError::EmptyMacroName {
            macro_id: MacroId::new(1),
        },
        MacroMatrixError::NonFiniteValue { field: "当前值" },
        MacroMatrixError::ValueOutOfPolarityRange {
            macro_id: MacroId::new(1),
            value: 2.0,
            min: 0.0,
            max: 1.0,
        },
        MacroMatrixError::InvalidRange { min: 5.0, max: 1.0 },
        MacroMatrixError::InvalidCurveParameter {
            detail: "幂曲线指数必须为大于零的有限实数",
        },
        MacroMatrixError::InvalidDeadzone { deadzone: 0.8 },
        MacroMatrixError::InvalidQuantizeSteps { steps: 1 },
        MacroMatrixError::InvalidWeight { weight: -1.0 },
        MacroMatrixError::DuplicateMacro {
            macro_id: MacroId::new(1),
        },
        MacroMatrixError::MacroNotFound {
            macro_id: MacroId::new(9),
        },
        MacroMatrixError::DuplicateSlot {
            slot_id: MappingSlotId::new(1),
        },
        MacroMatrixError::SlotNotFound {
            slot_id: MappingSlotId::new(9),
        },
        MacroMatrixError::ParameterTargetNotFound {
            target: ParameterTargetId::new(1, 0, 1),
        },
        MacroMatrixError::DuplicateParameterTarget {
            target: ParameterTargetId::new(1, 0, 1),
        },
        MacroMatrixError::MacroCycleDetected {
            cycle: vec![MacroId::new(1), MacroId::new(2), MacroId::new(1)],
        },
        MacroMatrixError::InvalidTolerance { tolerance: -1.0 },
    ];
    for err in errors {
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(
            msg.chars()
                .any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch))
        );
    }
}
