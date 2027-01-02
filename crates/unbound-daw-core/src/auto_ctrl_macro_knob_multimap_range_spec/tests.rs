use std::collections::{BTreeMap, BTreeSet};

use super::{
    ArbitrationPolicy, BindingId, ConflictSeverity, CurvePolarityOrder, InputWindow,
    MacroBindingSpec, MacroKnobId, MacroKnobState, MacroRackSpec, MacroSpecError, MacroVariation,
    MappingPolarity, RangeClampMode, ResponseCurve, StepQuantizeMode, TargetParameterId,
    TargetParameterSpec, VariationBank, VariationId,
};

fn assert_close(actual: f64, target: f64, tol: f64) {
    assert!(
        (actual - target).abs() <= tol,
        "浮点断言失败：实际值 {actual}，目标值 {target}，容差 {tol}"
    );
}

fn build_demo_rack() -> MacroRackSpec {
    let mut rack = MacroRackSpec::new();
    let Ok(m1) = MacroKnobState::new(MacroKnobId(1), "主滤波器宏", 0.5) else {
        return rack;
    };
    let Ok(m2) = MacroKnobState::new(MacroKnobId(2), "混响空间宏", 0.25) else {
        return rack;
    };
    let Ok(t1) = TargetParameterSpec::new(
        TargetParameterId(10),
        "低通截止频率",
        "Hz",
        20.0,
        20000.0,
        0.5,
        ArbitrationPolicy::LastTouchedWins,
    ) else {
        return rack;
    };
    let Ok(t2) = TargetParameterSpec::new(
        TargetParameterId(20),
        "湿声混响比",
        "%",
        0.0,
        100.0,
        0.2,
        ArbitrationPolicy::WeightedAverage,
    ) else {
        return rack;
    };

    assert!(rack.add_macro(m1).is_ok());
    assert!(rack.add_macro(m2).is_ok());
    assert!(rack.add_target(t1).is_ok());
    assert!(rack.add_target(t2).is_ok());
    rack
}

#[test]
fn test_response_curves_forward_and_inverse() {
    let curves = [
        ResponseCurve::Linear,
        ResponseCurve::Logarithmic { curvature: 9.0 },
        ResponseCurve::Exponential { exponent: 2.5 },
        ResponseCurve::SCurve {
            steepness: 8.0,
            midpoint: 0.45,
        },
    ];

    for curve in curves {
        assert!(!curve.label_zh().is_empty());
        assert_close(curve.evaluate(0.0).map_or(-1.0, |v| v), 0.0, 1e-9);
        assert_close(curve.evaluate(1.0).map_or(-1.0, |v| v), 1.0, 1e-9);
        for x in [0.15, 0.35, 0.5, 0.72, 0.9] {
            let Ok(y) = curve.evaluate(x) else {
                assert!(false, "曲线前向求值失败");
                continue;
            };
            assert_close(curve.inverse(y).map_or(-1.0, |v| v), x, 1e-6);
        }
    }

    let log_mid = (ResponseCurve::Logarithmic { curvature: 9.0 })
        .evaluate(0.5)
        .map_or(0.0, |v| v);
    let exp_mid = (ResponseCurve::Exponential { exponent: 2.5 })
        .evaluate(0.5)
        .map_or(1.0, |v| v);
    assert!(log_mid > 0.5);
    assert!(exp_mid < 0.5);
}

#[test]
fn test_stepped_curve_quantization_modes() {
    let floor_c = ResponseCurve::Stepped {
        steps: 5,
        mode: StepQuantizeMode::Floor,
    };
    let round_c = ResponseCurve::Stepped {
        steps: 5,
        mode: StepQuantizeMode::Round,
    };
    let ceil_c = ResponseCurve::Stepped {
        steps: 5,
        mode: StepQuantizeMode::Ceil,
    };
    let sym_c = ResponseCurve::Stepped {
        steps: 5,
        mode: StepQuantizeMode::SymmetricLevels,
    };

    assert_eq!(floor_c.label_zh(), "阶梯");
    assert_close(floor_c.evaluate(0.49).map_or(-1.0, |v| v), 0.25, 1e-9);
    assert_close(round_c.evaluate(0.49).map_or(-1.0, |v| v), 0.50, 1e-9);
    assert_close(ceil_c.evaluate(0.26).map_or(-1.0, |v| v), 0.50, 1e-9);
    assert_close(sym_c.evaluate(0.39).map_or(-1.0, |v| v), 0.25, 1e-9);
    assert_close(round_c.inverse(0.61).map_or(-1.0, |v| v), 0.50, 1e-9);
}

#[test]
fn test_subrange_clamping_input_window_and_inverted_polarity() {
    let Ok(mut binding) = MacroBindingSpec::new(
        BindingId(100),
        MacroKnobId(1),
        TargetParameterId(10),
        0.85,
        0.25,
        ResponseCurve::Exponential { exponent: 2.0 },
    ) else {
        return;
    };
    assert!(binding.is_inverted());
    assert_eq!(binding.polarity(), MappingPolarity::Inverted);
    assert_eq!(binding.ordered_sub_range(), (0.25, 0.85));

    let Ok(win) = InputWindow::new(0.2, 0.8) else {
        return;
    };
    binding.input_window = win;

    let Ok(low_eval) = binding.evaluate_binding(0.05) else {
        return;
    };
    assert!(low_eval.input_clamped);
    assert_close(low_eval.output_norm, 0.85, 1e-9);

    let Ok(high_eval) = binding.evaluate_binding(0.95) else {
        return;
    };
    assert!(high_eval.input_clamped);
    assert_close(high_eval.output_norm, 0.25, 1e-9);

    assert_close(
        binding
            .evaluate_binding(0.5)
            .map_or(-1.0, |v| v.output_norm),
        0.70,
        1e-9,
    );
    assert_close(
        binding.inverse_macro_position(0.70).map_or(-1.0, |v| v),
        0.5,
        1e-6,
    );

    binding.polarity_order = CurvePolarityOrder::PolarityBeforeCurve;
    assert_close(
        binding
            .evaluate_binding(0.5)
            .map_or(-1.0, |v| v.output_norm),
        0.40,
        1e-9,
    );
    assert_close(
        binding.inverse_macro_position(0.40).map_or(-1.0, |v| v),
        0.5,
        1e-6,
    );

    binding.clamp_mode = RangeClampMode::ClampToParameterBounds;
    assert_close(
        binding
            .evaluate_binding(0.5)
            .map_or(-1.0, |v| v.output_norm),
        0.40,
        1e-9,
    );
}

#[test]
fn test_multi_macro_arbitration_policies() {
    let mut rack = build_demo_rack();
    let Ok(mut b1) = MacroBindingSpec::new(
        BindingId(1),
        MacroKnobId(1),
        TargetParameterId(10),
        0.0,
        1.0,
        ResponseCurve::Linear,
    ) else {
        return;
    };
    b1.priority = 10;
    b1.weight = 3.0;

    let Ok(mut b2) = MacroBindingSpec::new(
        BindingId(2),
        MacroKnobId(2),
        TargetParameterId(10),
        0.0,
        1.0,
        ResponseCurve::Linear,
    ) else {
        return;
    };
    b2.priority = 20;
    b2.weight = 1.0;

    assert!(rack.add_binding(b1).is_ok());
    assert!(rack.add_binding(b2).is_ok());
    assert!(rack.set_macro_value(MacroKnobId(1), 0.8).is_ok());
    assert!(rack.set_macro_value(MacroKnobId(2), 0.2).is_ok());

    let Ok(res_last) = rack.evaluate_target(TargetParameterId(10)) else {
        return;
    };
    assert_eq!(res_last.winning_binding_id, Some(BindingId(2)));
    assert_close(res_last.final_norm, 0.2, 1e-9);
    assert_eq!(res_last.suppressed_binding_ids, vec![BindingId(1)]);

    assert!(rack.set_macro_value(MacroKnobId(1), 0.8).is_ok());
    assert_eq!(
        rack.evaluate_target(TargetParameterId(10))
            .ok()
            .and_then(|v| v.winning_binding_id),
        Some(BindingId(1))
    );

    let policies = [
        (ArbitrationPolicy::HighestPriorityWins, 0.2),
        (ArbitrationPolicy::WeightedAverage, 0.65),
        (ArbitrationPolicy::ArithmeticAverage, 0.5),
        (ArbitrationPolicy::AdditiveSum { base_value: 0.3 }, 1.0),
        (
            ArbitrationPolicy::ExclusiveLock {
                owner_macro_id: MacroKnobId(1),
            },
            0.8,
        ),
    ];
    for (policy, target_norm) in policies {
        assert!(
            rack.set_target_policy(TargetParameterId(10), policy)
                .is_ok()
        );
        assert_close(
            rack.evaluate_target(TargetParameterId(10))
                .map_or(-1.0, |v| v.final_norm),
            target_norm,
            1e-9,
        );
    }

    let audit = rack.audit_conflicts();
    assert!(audit.multi_bound_targets.contains(&TargetParameterId(10)));
    assert_eq!(audit.exclusive_lock_conflicts, 1);
    assert!(
        audit
            .diagnostics
            .iter()
            .any(|d| d.severity == ConflictSeverity::Warning)
    );
}

#[test]
fn test_priority_tie_bipolar_additive_and_constant_audit() {
    let mut rack = build_demo_rack();
    let Ok(mut b1) = MacroBindingSpec::new(
        BindingId(31),
        MacroKnobId(1),
        TargetParameterId(10),
        0.2,
        0.8,
        ResponseCurve::Linear,
    ) else {
        return;
    };
    b1.priority = 5;
    b1.additive_bipolar = true;

    let Ok(mut b2) = MacroBindingSpec::new(
        BindingId(32),
        MacroKnobId(2),
        TargetParameterId(10),
        0.5,
        0.5,
        ResponseCurve::Linear,
    ) else {
        return;
    };
    b2.priority = 5;

    assert!(rack.add_binding(b1).is_ok());
    assert!(rack.add_binding(b2).is_ok());
    assert!(
        rack.set_target_policy(
            TargetParameterId(10),
            ArbitrationPolicy::HighestPriorityWins
        )
        .is_ok()
    );

    let audit = rack.audit_conflicts();
    assert_eq!(audit.priority_ties, 1);
    assert!(
        audit
            .diagnostics
            .iter()
            .any(|d| d.severity == ConflictSeverity::Error)
    );

    assert!(rack.set_macro_value(MacroKnobId(1), 0.0).is_ok());
    assert!(
        rack.set_target_policy(
            TargetParameterId(10),
            ArbitrationPolicy::AdditiveSum { base_value: 0.5 }
        )
        .is_ok()
    );
    let Ok(res) = rack.evaluate_target(TargetParameterId(10)) else {
        return;
    };
    assert_close(res.final_norm, 0.2, 1e-9);
    assert!(!res.saturated);
}

#[test]
fn test_macro_variations_recall_morph_and_timeline() {
    let mut rack = build_demo_rack();
    let Ok(b1) = MacroBindingSpec::new(
        BindingId(11),
        MacroKnobId(1),
        TargetParameterId(10),
        0.1,
        0.9,
        ResponseCurve::Linear,
    ) else {
        return;
    };
    let Ok(b2) = MacroBindingSpec::new(
        BindingId(12),
        MacroKnobId(2),
        TargetParameterId(20),
        0.0,
        1.0,
        ResponseCurve::Linear,
    ) else {
        return;
    };
    assert!(rack.add_binding(b1).is_ok());
    assert!(rack.add_binding(b2).is_ok());

    assert!(rack.set_macro_value(MacroKnobId(1), 0.1).is_ok());
    assert!(rack.set_macro_value(MacroKnobId(2), 0.2).is_ok());
    assert!(
        rack.capture_variation(
            VariationId(1),
            "干声起始",
            BTreeSet::new(),
            ResponseCurve::Linear
        )
        .is_ok()
    );

    assert!(rack.set_macro_value(MacroKnobId(1), 0.9).is_ok());
    assert!(rack.set_macro_value(MacroKnobId(2), 0.8).is_ok());
    let mut locked = BTreeSet::new();
    locked.insert(MacroKnobId(2));
    assert!(
        rack.capture_variation(VariationId(2), "高潮氛围", locked, ResponseCurve::Linear)
            .is_ok()
    );

    assert!(rack.set_macro_value(MacroKnobId(2), 0.42).is_ok());
    let Ok(morph_res) = rack.apply_variation_morph(VariationId(1), VariationId(2), 0.5, None)
    else {
        return;
    };
    assert_close(rack.macros[&MacroKnobId(1)].value, 0.5, 1e-9);
    assert_close(rack.macros[&MacroKnobId(2)].value, 0.42, 1e-9);
    assert_close(
        morph_res.targets[&TargetParameterId(10)].final_norm,
        0.5,
        1e-9,
    );

    let Ok(recall_diff) = rack.recall_variation(VariationId(1)) else {
        return;
    };
    assert_eq!(recall_diff.changed_macro_count, 2);
    assert_close(rack.macros[&MacroKnobId(1)].value, 0.1, 1e-9);

    let keyframes = [(0.0, VariationId(1)), (1.0, VariationId(2))];
    let current = rack.current_macro_map();
    let Ok(blended) = rack
        .variations
        .morph_timeline(&keyframes, 0.5, None, &current)
    else {
        return;
    };
    let Ok(timeline_res) = rack.apply_macro_map(&blended) else {
        return;
    };
    assert_eq!(timeline_res.active_binding_count, 2);
}

#[test]
fn test_bypass_physical_conversion_and_chinese_errors() {
    let mut rack = build_demo_rack();
    let Ok(b) = MacroBindingSpec::new(
        BindingId(50),
        MacroKnobId(1),
        TargetParameterId(10),
        0.2,
        0.8,
        ResponseCurve::Linear,
    ) else {
        return;
    };
    assert!(rack.add_binding(b).is_ok());
    assert!(rack.set_macro_bypassed(MacroKnobId(1), true).is_ok());

    let Ok(bypassed_res) = rack.evaluate_target(TargetParameterId(10)) else {
        return;
    };
    assert_close(bypassed_res.final_norm, 0.5, 1e-9);
    assert!(bypassed_res.active_bindings.is_empty());

    assert!(rack.set_macro_bypassed(MacroKnobId(1), false).is_ok());
    assert_close(
        rack.targets[&TargetParameterId(10)].physical_to_norm(10010.0),
        0.5,
        1e-6,
    );

    let err_cases: Vec<MacroSpecError> = vec![
        MacroKnobState::new(MacroKnobId(9), "   ", 0.5)
            .err()
            .map_or(MacroSpecError::EmptyTimeline, |e| e),
        InputWindow::new(0.8, 0.2)
            .err()
            .map_or(MacroSpecError::EmptyTimeline, |e| e),
        (ResponseCurve::Stepped {
            steps: 1,
            mode: StepQuantizeMode::Floor,
        })
        .validate()
        .err()
        .map_or(MacroSpecError::EmptyTimeline, |e| e),
        rack.remove_binding(BindingId(999))
            .err()
            .map_or(MacroSpecError::EmptyTimeline, |e| e),
    ];
    for err in err_cases {
        let msg = err.to_string();
        assert!(msg.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)));
    }

    let mut bank = VariationBank::default();
    let Ok(v) = MacroVariation::new(VariationId(9), "临时快照", BTreeMap::new()) else {
        return;
    };
    assert!(bank.insert(v.clone()).is_ok());
    assert!(bank.insert(v).is_err());
    assert!(rack.remove_binding(BindingId(50)).is_ok());
}
