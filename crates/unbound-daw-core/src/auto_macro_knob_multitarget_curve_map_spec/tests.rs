use std::collections::BTreeMap;

use super::*;

fn approx_eq(a: f64, b: f64, eps: f64) -> bool {
    (a - b).abs() <= eps
}

fn build_demo_matrix() -> Result<MacroMappingMatrix, String> {
    let mut matrix = MacroMappingMatrix::new();
    matrix
        .register_macro(MacroKnobSpec {
            id: MacroKnobId(1),
            name: "音色明亮度".to_string(),
            default_value: 0.5,
        })
        .map_err(|e| e.to_string())?;
    matrix
        .register_macro(MacroKnobSpec {
            id: MacroKnobId(2),
            name: "空间混响量".to_string(),
            default_value: 0.0,
        })
        .map_err(|e| e.to_string())?;
    matrix
        .register_target(TargetParamSpec {
            id: TargetParamId(10),
            name: "低通截止频率".to_string(),
            hard_min: 20.0,
            hard_max: 20000.0,
            default_value: 1000.0,
            arbitration: ConflictArbitrationMode::HighestPriority,
            out_of_range: OutOfRangePolicy::ClampToHardBounds,
        })
        .map_err(|e| e.to_string())?;
    matrix
        .register_target(TargetParamSpec {
            id: TargetParamId(20),
            name: "滤波器共振".to_string(),
            hard_min: 0.0,
            hard_max: 1.0,
            default_value: 0.2,
            arbitration: ConflictArbitrationMode::AdditiveFromDefault,
            out_of_range: OutOfRangePolicy::ClampToHardBounds,
        })
        .map_err(|e| e.to_string())?;
    Ok(matrix)
}

#[test]
fn single_macro_multitarget_range_clamp_and_polarity() -> Result<(), String> {
    let mut matrix = build_demo_matrix()?;
    matrix
        .add_binding(MacroTargetBinding {
            mapping_id: MappingId(1),
            macro_id: MacroKnobId(1),
            target_id: TargetParamId(10),
            range_min: 200.0,
            range_max: 8200.0,
            polarity: MacroPolarity::Normal,
            curve: TransferCurve::Linear,
            weight: 1.0,
            priority: 10,
            enabled: true,
        })
        .map_err(|e| e.to_string())?;
    matrix
        .add_binding(MacroTargetBinding {
            mapping_id: MappingId(2),
            macro_id: MacroKnobId(1),
            target_id: TargetParamId(20),
            range_min: 0.1,
            range_max: 0.9,
            polarity: MacroPolarity::Inverted,
            curve: TransferCurve::Linear,
            weight: 1.0,
            priority: 10,
            enabled: true,
        })
        .map_err(|e| e.to_string())?;

    let bound_targets = matrix
        .bound_targets_for_macro(MacroKnobId(1))
        .map_err(|e| e.to_string())?;
    assert_eq!(bound_targets.len(), 2);
    assert!(bound_targets.contains(&TargetParamId(10)));
    assert!(bound_targets.contains(&TargetParamId(20)));

    let clamped_high = matrix
        .set_macro_value(MacroKnobId(1), 1.8)
        .map_err(|e| e.to_string())?;
    assert!(approx_eq(clamped_high, 1.0, 1e-9));

    let eval_cutoff = matrix
        .evaluate_target(TargetParamId(10))
        .map_err(|e| e.to_string())?;
    let eval_res = matrix
        .evaluate_target(TargetParamId(20))
        .map_err(|e| e.to_string())?;
    assert!(approx_eq(eval_cutoff.final_value, 8200.0, 1e-6));
    assert!(approx_eq(eval_res.final_value, 0.1, 1e-6));

    let clamped_low = matrix
        .set_macro_value(MacroKnobId(1), -0.5)
        .map_err(|e| e.to_string())?;
    assert!(approx_eq(clamped_low, 0.0, 1e-9));

    let eval_cutoff_low = matrix
        .evaluate_target(TargetParamId(10))
        .map_err(|e| e.to_string())?;
    let eval_res_low = matrix
        .evaluate_target(TargetParamId(20))
        .map_err(|e| e.to_string())?;
    assert!(approx_eq(eval_cutoff_low.final_value, 200.0, 1e-6));
    assert!(approx_eq(eval_res_low.final_value, 0.9, 1e-6));
    Ok(())
}

#[test]
fn nonlinear_transfer_curves_behavior_and_monotonicity() -> Result<(), String> {
    let curves = [
        TransferCurve::Linear,
        TransferCurve::Exponential { exponent: 2.5 },
        TransferCurve::Logarithmic { base: 10.0 },
        TransferCurve::SCurve { steepness: 8.0 },
        TransferCurve::Stepped { steps: 5 },
    ];

    for curve in curves {
        let y0 = curve.evaluate(0.0).map_err(|e| e.to_string())?;
        let y1 = curve.evaluate(1.0).map_err(|e| e.to_string())?;
        assert!(approx_eq(y0, 0.0, 1e-9));
        assert!(approx_eq(y1, 1.0, 1e-9));

        let mut prev = -1.0;
        for step in 0..=20 {
            let x = f64::from(step) / 20.0;
            let y = curve.evaluate(x).map_err(|e| e.to_string())?;
            assert!(y >= prev - 1e-12);
            assert!((0.0..=1.0).contains(&y));
            prev = y;
        }
    }

    let exp_mid = TransferCurve::Exponential { exponent: 2.0 }
        .evaluate(0.5)
        .map_err(|e| e.to_string())?;
    assert!(approx_eq(exp_mid, 0.25, 1e-9));

    let log_mid = TransferCurve::Logarithmic { base: 10.0 }
        .evaluate(0.5)
        .map_err(|e| e.to_string())?;
    assert!(log_mid > 0.5 && log_mid < 1.0);

    let s_mid = TransferCurve::SCurve { steepness: 10.0 }
        .evaluate(0.5)
        .map_err(|e| e.to_string())?;
    assert!(approx_eq(s_mid, 0.5, 1e-9));

    let stepped = TransferCurve::Stepped { steps: 5 };
    assert!(approx_eq(
        stepped.evaluate(0.05).map_err(|e| e.to_string())?,
        0.0,
        1e-9
    ));
    assert!(approx_eq(
        stepped.evaluate(0.25).map_err(|e| e.to_string())?,
        0.25,
        1e-9
    ));
    assert!(approx_eq(
        stepped.evaluate(0.55).map_err(|e| e.to_string())?,
        0.5,
        1e-9
    ));
    assert!(approx_eq(
        stepped.evaluate(0.99).map_err(|e| e.to_string())?,
        1.0,
        1e-9
    ));
    Ok(())
}

#[test]
fn multi_macro_arbitration_modes() -> Result<(), String> {
    let mut matrix = MacroMappingMatrix::new();
    for id in [1_u32, 2] {
        matrix
            .register_macro(MacroKnobSpec {
                id: MacroKnobId(id),
                name: format!("宏旋钮{id}"),
                default_value: 0.5,
            })
            .map_err(|e| e.to_string())?;
    }
    matrix
        .set_macro_value(MacroKnobId(1), 0.2)
        .map_err(|e| e.to_string())?;
    matrix
        .set_macro_value(MacroKnobId(2), 0.8)
        .map_err(|e| e.to_string())?;

    let modes = [
        (
            100_u32,
            ConflictArbitrationMode::HighestPriority,
            80.0,
            Some(MappingId(202)),
        ),
        (
            101_u32,
            ConflictArbitrationMode::AdditiveFromDefault,
            50.0,
            None,
        ),
        (
            102_u32,
            ConflictArbitrationMode::WeightedAverage,
            65.0,
            None,
        ),
        (
            103_u32,
            ConflictArbitrationMode::MaxValue,
            80.0,
            Some(MappingId(208)),
        ),
        (
            104_u32,
            ConflictArbitrationMode::MinValue,
            20.0,
            Some(MappingId(209)),
        ),
    ];

    let mut next_map_id = 201_u32;
    for (tid, mode, target_val, winner_id) in modes {
        matrix
            .register_target(TargetParamSpec {
                id: TargetParamId(tid),
                name: format!("目标参数{tid}"),
                hard_min: 0.0,
                hard_max: 100.0,
                default_value: 50.0,
                arbitration: mode,
                out_of_range: OutOfRangePolicy::ClampToHardBounds,
            })
            .map_err(|e| e.to_string())?;
        let m1 = MappingId(next_map_id);
        let m2 = MappingId(next_map_id + 1);
        next_map_id += 2;
        matrix
            .add_binding(MacroTargetBinding {
                mapping_id: m1,
                macro_id: MacroKnobId(1),
                target_id: TargetParamId(tid),
                range_min: 0.0,
                range_max: 100.0,
                polarity: MacroPolarity::Normal,
                curve: TransferCurve::Linear,
                weight: 1.0,
                priority: 5,
                enabled: true,
            })
            .map_err(|e| e.to_string())?;
        matrix
            .add_binding(MacroTargetBinding {
                mapping_id: m2,
                macro_id: MacroKnobId(2),
                target_id: TargetParamId(tid),
                range_min: 0.0,
                range_max: 100.0,
                polarity: MacroPolarity::Normal,
                curve: TransferCurve::Linear,
                weight: 3.0,
                priority: 10,
                enabled: true,
            })
            .map_err(|e| e.to_string())?;

        let eval = matrix
            .evaluate_target(TargetParamId(tid))
            .map_err(|e| e.to_string())?;
        assert_eq!(eval.contributors.len(), 2);
        assert_eq!(eval.winning_mapping_id, winner_id);
        if matches!(mode, ConflictArbitrationMode::AdditiveFromDefault) {
            assert!(approx_eq(eval.raw_value, 110.0, 1e-6));
            assert!(approx_eq(eval.final_value, 100.0, 1e-6));
            assert!(eval.clamped);
        } else {
            assert!(approx_eq(eval.final_value, target_val, 1e-6));
            assert!(!eval.clamped);
        }
        assert!(!eval.diagnostics.is_empty());
    }

    let active = matrix
        .active_macros_for_target(TargetParamId(100))
        .map_err(|e| e.to_string())?;
    assert_eq!(active.len(), 2);
    Ok(())
}

#[test]
fn out_of_range_protection_policies() -> Result<(), String> {
    let mut matrix = MacroMappingMatrix::new();
    matrix
        .register_macro(MacroKnobSpec {
            id: MacroKnobId(1),
            name: "驱动宏".to_string(),
            default_value: 1.0,
        })
        .map_err(|e| e.to_string())?;
    matrix
        .register_macro(MacroKnobSpec {
            id: MacroKnobId(2),
            name: "增益宏".to_string(),
            default_value: 1.0,
        })
        .map_err(|e| e.to_string())?;

    let specs = [
        (TargetParamId(1), OutOfRangePolicy::ClampToHardBounds),
        (TargetParamId(2), OutOfRangePolicy::RejectOutOfBounds),
        (TargetParamId(3), OutOfRangePolicy::FoldIntoBounds),
    ];

    let mut mid = 1_u32;
    for (tid, policy) in specs {
        matrix
            .register_target(TargetParamSpec {
                id: tid,
                name: format!("保护目标{}", tid.0),
                hard_min: 0.0,
                hard_max: 10.0,
                default_value: 5.0,
                arbitration: ConflictArbitrationMode::AdditiveFromDefault,
                out_of_range: policy,
            })
            .map_err(|e| e.to_string())?;
        for knob in [MacroKnobId(1), MacroKnobId(2)] {
            matrix
                .add_binding(MacroTargetBinding {
                    mapping_id: MappingId(mid),
                    macro_id: knob,
                    target_id: tid,
                    range_min: 5.0,
                    range_max: 8.5,
                    polarity: MacroPolarity::Normal,
                    curve: TransferCurve::Linear,
                    weight: 1.0,
                    priority: 1,
                    enabled: true,
                })
                .map_err(|e| e.to_string())?;
            mid += 1;
        }
    }

    let clamp_eval = matrix
        .evaluate_target(TargetParamId(1))
        .map_err(|e| e.to_string())?;
    assert!(approx_eq(clamp_eval.raw_value, 12.0, 1e-6));
    assert!(approx_eq(clamp_eval.final_value, 10.0, 1e-6));
    assert!(clamp_eval.clamped);

    let reject_res = matrix.evaluate_target(TargetParamId(2));
    assert!(matches!(
        reject_res,
        Err(MacroMapError::TargetOutOfBounds {
            target_id: TargetParamId(2),
            ..
        })
    ));

    let fold_eval = matrix
        .evaluate_target(TargetParamId(3))
        .map_err(|e| e.to_string())?;
    assert!(approx_eq(fold_eval.raw_value, 12.0, 1e-6));
    assert!(approx_eq(fold_eval.final_value, 8.0, 1e-6));
    assert!(fold_eval.clamped);
    Ok(())
}

#[test]
fn macro_variation_capture_recall_and_smooth_morph() -> Result<(), String> {
    let mut matrix = build_demo_matrix()?;
    matrix
        .add_binding(MacroTargetBinding {
            mapping_id: MappingId(1),
            macro_id: MacroKnobId(1),
            target_id: TargetParamId(10),
            range_min: 100.0,
            range_max: 10100.0,
            polarity: MacroPolarity::Normal,
            curve: TransferCurve::Linear,
            weight: 1.0,
            priority: 10,
            enabled: true,
        })
        .map_err(|e| e.to_string())?;
    matrix
        .add_binding(MacroTargetBinding {
            mapping_id: MappingId(2),
            macro_id: MacroKnobId(2),
            target_id: TargetParamId(20),
            range_min: 0.0,
            range_max: 1.0,
            polarity: MacroPolarity::Inverted,
            curve: TransferCurve::Linear,
            weight: 1.0,
            priority: 10,
            enabled: true,
        })
        .map_err(|e| e.to_string())?;

    matrix
        .set_macro_value(MacroKnobId(1), 0.0)
        .map_err(|e| e.to_string())?;
    matrix
        .set_macro_value(MacroKnobId(2), 0.2)
        .map_err(|e| e.to_string())?;
    let var_a = matrix
        .capture_variation(VariationId(1), "温暖前奏".to_string())
        .map_err(|e| e.to_string())?;
    assert_eq!(var_a.id, VariationId(1));

    let mut custom_vals = BTreeMap::new();
    custom_vals.insert(MacroKnobId(1), 1.0);
    custom_vals.insert(MacroKnobId(2), 0.8);
    matrix
        .register_variation(MacroVariation {
            id: VariationId(2),
            name: "明亮副歌".to_string(),
            macro_values: custom_vals,
        })
        .map_err(|e| e.to_string())?;

    assert_eq!(matrix.variation_ids().len(), 2);

    let smooth_mid = matrix
        .apply_variation_morph(
            VariationId(1),
            VariationId(2),
            0.5,
            &VariationInterpMode::SmoothStep,
        )
        .map_err(|e| e.to_string())?;
    assert!(approx_eq(
        matrix
            .macro_value(MacroKnobId(1))
            .map_err(|e| e.to_string())?,
        0.5,
        1e-9
    ));
    let Some(cutoff_mid) = smooth_mid.targets.get(&TargetParamId(10)) else {
        return Err("缺少目标参数10评估结果".to_string());
    };
    assert!(approx_eq(cutoff_mid.final_value, 5100.0, 1e-6));

    let smoother_q = matrix
        .interpolate_variations(
            VariationId(1),
            VariationId(2),
            0.25,
            &VariationInterpMode::SmootherStep,
        )
        .map_err(|e| e.to_string())?;
    let Some(&m1_q) = smoother_q.get(&MacroKnobId(1)) else {
        return Err("缺少宏旋钮1插值结果".to_string());
    };
    assert!(m1_q > 0.0 && m1_q < 0.25);

    let curve_morph = matrix
        .interpolate_variations(
            VariationId(1),
            VariationId(2),
            0.5,
            &VariationInterpMode::Curve(TransferCurve::Exponential { exponent: 2.0 }),
        )
        .map_err(|e| e.to_string())?;
    let Some(&m1_curve) = curve_morph.get(&MacroKnobId(1)) else {
        return Err("缺少宏旋钮1曲线插值结果".to_string());
    };
    assert!(approx_eq(m1_curve, 0.25, 1e-9));

    let linear_end = matrix
        .apply_variation_morph(
            VariationId(1),
            VariationId(2),
            1.0,
            &VariationInterpMode::Linear,
        )
        .map_err(|e| e.to_string())?;
    let Some(cutoff_end) = linear_end.targets.get(&TargetParamId(10)) else {
        return Err("缺少目标参数10终点评估结果".to_string());
    };
    assert!(approx_eq(cutoff_end.final_value, 10100.0, 1e-6));

    let recalled = matrix
        .recall_variation(VariationId(1))
        .map_err(|e| e.to_string())?;
    let Some(cutoff_recalled) = recalled.targets.get(&TargetParamId(10)) else {
        return Err("缺少目标参数10召回结果".to_string());
    };
    assert!(approx_eq(cutoff_recalled.final_value, 100.0, 1e-6));
    Ok(())
}

#[test]
fn binding_toggle_removal_and_error_validation() -> Result<(), String> {
    let mut matrix = build_demo_matrix()?;
    matrix
        .add_binding(MacroTargetBinding {
            mapping_id: MappingId(9),
            macro_id: MacroKnobId(1),
            target_id: TargetParamId(10),
            range_min: 500.0,
            range_max: 2500.0,
            polarity: MacroPolarity::Normal,
            curve: TransferCurve::Linear,
            weight: 1.0,
            priority: 1,
            enabled: true,
        })
        .map_err(|e| e.to_string())?;

    matrix
        .set_binding_enabled(MappingId(9), false)
        .map_err(|e| e.to_string())?;
    let disabled_eval = matrix
        .evaluate_target(TargetParamId(10))
        .map_err(|e| e.to_string())?;
    assert!(approx_eq(disabled_eval.final_value, 1000.0, 1e-6));
    assert!(disabled_eval.contributors.is_empty());

    let removed = matrix
        .remove_binding(MappingId(9))
        .map_err(|e| e.to_string())?;
    assert_eq!(removed.mapping_id, MappingId(9));

    let err_cases = [
        TransferCurve::Exponential { exponent: 0.0 }.validate(),
        TransferCurve::Logarithmic { base: 1.0 }.validate(),
        TransferCurve::SCurve { steepness: -2.0 }.validate(),
        TransferCurve::Stepped { steps: 1 }.validate(),
        TransferCurve::Linear.evaluate(f64::NAN).map(|_| ()),
        VariationInterpMode::Linear.ease(f64::INFINITY).map(|_| ()),
        matrix.register_macro(MacroKnobSpec {
            id: MacroKnobId(1),
            name: "重复宏".to_string(),
            default_value: 0.0,
        }),
        matrix.register_macro(MacroKnobSpec {
            id: MacroKnobId(99),
            name: "   ".to_string(),
            default_value: 0.0,
        }),
        matrix.register_target(TargetParamSpec {
            id: TargetParamId(99),
            name: "无效区间".to_string(),
            hard_min: 10.0,
            hard_max: 10.0,
            default_value: 10.0,
            arbitration: ConflictArbitrationMode::HighestPriority,
            out_of_range: OutOfRangePolicy::ClampToHardBounds,
        }),
        matrix.add_binding(MacroTargetBinding {
            mapping_id: MappingId(50),
            macro_id: MacroKnobId(1),
            target_id: TargetParamId(10),
            range_min: 100.0,
            range_max: 500.0,
            polarity: MacroPolarity::Normal,
            curve: TransferCurve::Linear,
            weight: -0.5,
            priority: 1,
            enabled: true,
        }),
        matrix.set_binding_enabled(MappingId(999), true),
        matrix.remove_binding(MappingId(999)).map(|_| ()),
        matrix.set_macro_value(MacroKnobId(999), 0.5).map(|_| ()),
        matrix.evaluate_target(TargetParamId(999)).map(|_| ()),
        matrix.recall_variation(VariationId(999)).map(|_| ()),
    ];

    for case in err_cases {
        let Err(err) = case else {
            return Err("错误用例应当返回错误结果".to_string());
        };
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(!msg.is_ascii());
    }

    let mut zero_weight_matrix = MacroMappingMatrix::new();
    zero_weight_matrix
        .register_macro(MacroKnobSpec {
            id: MacroKnobId(1),
            name: "零权重宏".to_string(),
            default_value: 0.5,
        })
        .map_err(|e| e.to_string())?;
    zero_weight_matrix
        .register_target(TargetParamSpec {
            id: TargetParamId(1),
            name: "加权目标".to_string(),
            hard_min: 0.0,
            hard_max: 1.0,
            default_value: 0.5,
            arbitration: ConflictArbitrationMode::WeightedAverage,
            out_of_range: OutOfRangePolicy::ClampToHardBounds,
        })
        .map_err(|e| e.to_string())?;
    zero_weight_matrix
        .add_binding(MacroTargetBinding {
            mapping_id: MappingId(1),
            macro_id: MacroKnobId(1),
            target_id: TargetParamId(1),
            range_min: 0.0,
            range_max: 1.0,
            polarity: MacroPolarity::Normal,
            curve: TransferCurve::Linear,
            weight: 0.0,
            priority: 1,
            enabled: true,
        })
        .map_err(|e| e.to_string())?;
    let zero_res = zero_weight_matrix.evaluate_target(TargetParamId(1));
    assert!(matches!(
        zero_res,
        Err(MacroMapError::ZeroTotalWeight {
            target_id: TargetParamId(1)
        })
    ));
    Ok(())
}
