use super::*;
use std::collections::BTreeMap;

fn approx_eq(a: f64, b: f64, eps: f64) -> bool {
    (a - b).abs() <= eps
}

fn make_bipolar_binding(
    target_id: &str,
    range: BipolarRange,
    direction: SlopeDirection,
    clamp: ClampBounds,
) -> MacroTargetBinding {
    MacroTargetBinding {
        target_id: target_id.to_string(),
        polarity: PolarityMode::Bipolar,
        direction,
        range,
        curve: CurveShape::Linear,
        deadzone_half_width: 0.0,
        clamp,
        combine_mode: CombineMode::Additive,
        weight: 1.0,
        enabled: true,
    }
}

#[test]
fn symmetric_bipolar_range_interpolates_correctly() {
    let range = match BipolarRange::symmetric(0.0, 12.0) {
        Ok(r) => r,
        Err(e) => return assert!(false, "{e}"),
    };
    assert!(!range.is_inverted());
    assert_eq!(range.slope_direction(), SlopeDirection::Normal);
    assert!(approx_eq(range.slope_left(), 12.0, 1e-9));
    assert!(approx_eq(range.slope_right(), 12.0, 1e-9));
    assert!(matches!(range.interpolate(-1.0), Ok(v) if approx_eq(v, -12.0, 1e-9)));
    assert!(matches!(range.interpolate(0.0), Ok(v) if approx_eq(v, 0.0, 1e-9)));
    assert!(matches!(range.interpolate(0.5), Ok(v) if approx_eq(v, 6.0, 1e-9)));
    assert!(matches!(range.interpolate(1.0), Ok(v) if approx_eq(v, 12.0, 1e-9)));
}

#[test]
fn asymmetric_bipolar_and_inverted_slopes() {
    let range = match BipolarRange::asymmetric(200.0, 1000.0, 10000.0) {
        Ok(r) => r,
        Err(e) => return assert!(false, "{e}"),
    };
    assert!(approx_eq(range.slope_left(), 800.0, 1e-9));
    assert!(approx_eq(range.slope_right(), 9000.0, 1e-9));
    assert!(matches!(range.interpolate(-0.5), Ok(v) if approx_eq(v, 600.0, 1e-9)));
    assert!(matches!(range.interpolate(0.5), Ok(v) if approx_eq(v, 5500.0, 1e-9)));

    let inv = range.invert();
    assert!(inv.is_inverted());
    assert_eq!(inv.slope_direction(), SlopeDirection::Inverted);
    assert!(matches!(inv.interpolate(-1.0), Ok(v) if approx_eq(v, 10000.0, 1e-9)));
    assert!(matches!(inv.interpolate(1.0), Ok(v) if approx_eq(v, 200.0, 1e-9)));
}

#[test]
fn effective_inversion_xor_rule() {
    let normal_range = match BipolarRange::from_endpoints(0.0, 100.0) {
        Ok(r) => r,
        Err(e) => return assert!(false, "{e}"),
    };
    let inv_range = normal_range.invert();
    let bounds = match ClampBounds::hard(0.0, 100.0) {
        Ok(b) => b,
        Err(e) => return assert!(false, "{e}"),
    };

    let b1 = make_bipolar_binding("t1", normal_range, SlopeDirection::Inverted, bounds);
    assert!(b1.effective_inverted());
    let b2 = make_bipolar_binding("t2", inv_range, SlopeDirection::Inverted, bounds);
    assert!(!b2.effective_inverted());
    let b3 = make_bipolar_binding("t3", inv_range, SlopeDirection::Normal, bounds);
    assert!(b3.effective_inverted());

    let e1 = match b1.evaluate_macro(1.0) {
        Ok(e) => e,
        Err(err) => return assert!(false, "{err}"),
    };
    assert!(approx_eq(e1.output_value, 0.0, 1e-9));
    assert!(e1.inverted_effective);

    let e2 = match b2.evaluate_macro(1.0) {
        Ok(e) => e,
        Err(err) => return assert!(false, "{err}"),
    };
    assert!(approx_eq(e2.output_value, 100.0, 1e-9));
    assert!(!e2.inverted_effective);
}

#[test]
fn deadzone_suppresses_center_jitter_and_rescales_outer() {
    let range = match BipolarRange::symmetric(0.0, 10.0) {
        Ok(r) => r,
        Err(e) => return assert!(false, "{e}"),
    };
    let bounds = match ClampBounds::hard(-10.0, 10.0) {
        Ok(b) => b,
        Err(e) => return assert!(false, "{e}"),
    };
    let mut binding = make_bipolar_binding("pan", range, SlopeDirection::Normal, bounds);
    binding.deadzone_half_width = 0.2;

    let inside = match binding.evaluate_bipolar(0.15) {
        Ok(e) => e,
        Err(err) => return assert!(false, "{err}"),
    };
    assert!(inside.in_deadzone);
    assert!(approx_eq(inside.output_value, 0.0, 1e-9));

    let outside = match binding.evaluate_bipolar(0.6) {
        Ok(e) => e,
        Err(err) => return assert!(false, "{err}"),
    };
    assert!(!outside.in_deadzone);
    assert!(approx_eq(outside.output_value, 5.0, 1e-9));

    let neg_edge = match binding.evaluate_bipolar(-1.0) {
        Ok(e) => e,
        Err(err) => return assert!(false, "{err}"),
    };
    assert!(approx_eq(neg_edge.output_value, -10.0, 1e-9));
}

#[test]
fn curve_shapes_and_inverse_round_trip() {
    let exp = CurveShape::Exponential { exponent: 2.0 };
    let y = match exp.shape_bipolar(0.5) {
        Ok(v) => v,
        Err(e) => return assert!(false, "{e}"),
    };
    assert!(approx_eq(y, 0.25, 1e-9));
    let x = match exp.inverse_bipolar(y) {
        Ok(v) => v,
        Err(e) => return assert!(false, "{e}"),
    };
    assert!(approx_eq(x, 0.5, 1e-9));

    let s = CurveShape::SCurve { tension: 1.0 };
    assert!(matches!(s.shape_bipolar(0.5), Ok(v) if approx_eq(v, 0.5, 1e-9)));
    assert!(matches!(s.shape_bipolar(0.25), Ok(v) if v < 0.25));
    assert!(matches!(
        s.inverse_bipolar(0.5),
        Err(MacroBipolarError::NonInvertibleCurve)
    ));

    let stepped = CurveShape::Stepped { steps: 5 };
    assert!(matches!(stepped.shape_bipolar(0.62), Ok(v) if approx_eq(v, 0.5, 1e-9)));
    assert!(matches!(stepped.shape_bipolar(-0.88), Ok(v) if approx_eq(v, -1.0, 1e-9)));
}

#[test]
fn clamp_policies_hard_soft_fold_wrap() {
    let hard = match ClampBounds::hard(-1.0, 1.0) {
        Ok(b) => b,
        Err(e) => return assert!(false, "{e}"),
    };
    assert!(matches!(hard.apply(2.5), Ok((v, true)) if approx_eq(v, 1.0, 1e-9)));
    assert!(matches!(hard.apply(-3.0), Ok((v, true)) if approx_eq(v, -1.0, 1e-9)));
    assert!(matches!(hard.apply(0.4), Ok((v, false)) if approx_eq(v, 0.4, 1e-9)));

    let soft = match ClampBounds::new(0.0, 10.0, ClampPolicy::SoftKnee { knee: 2.0 }) {
        Ok(b) => b,
        Err(e) => return assert!(false, "{e}"),
    };
    let (mid, mid_clamped) = match soft.apply(5.0) {
        Ok(pair) => pair,
        Err(e) => return assert!(false, "{e}"),
    };
    assert!(!mid_clamped);
    assert!(approx_eq(mid, 5.0, 1e-9));
    let (hi, hi_clamped) = match soft.apply(12.0) {
        Ok(pair) => pair,
        Err(e) => return assert!(false, "{e}"),
    };
    assert!(hi_clamped);
    assert!(hi > 8.0 && hi <= 10.0);

    let fold = match ClampBounds::new(0.0, 10.0, ClampPolicy::Fold) {
        Ok(b) => b,
        Err(e) => return assert!(false, "{e}"),
    };
    assert!(matches!(fold.apply(12.0), Ok((v, true)) if approx_eq(v, 8.0, 1e-9)));
    assert!(matches!(fold.apply(-3.0), Ok((v, true)) if approx_eq(v, 3.0, 1e-9)));

    let wrap = match ClampBounds::new(0.0, 10.0, ClampPolicy::Wrap) {
        Ok(b) => b,
        Err(e) => return assert!(false, "{e}"),
    };
    assert!(matches!(wrap.apply(13.0), Ok((v, true)) if approx_eq(v, 3.0, 1e-9)));
    assert!(matches!(wrap.apply(-2.0), Ok((v, true)) if approx_eq(v, 8.0, 1e-9)));
}

#[test]
fn macro_definition_and_bank_combination_with_global_clamp() {
    let mut m1 = match MacroDefinition::new("macro_tone", "音色宏", 0.5) {
        Ok(m) => m,
        Err(e) => return assert!(false, "{e}"),
    };
    let mut m2 = match MacroDefinition::new("macro_air", "空气感宏", 0.5) {
        Ok(m) => m,
        Err(e) => return assert!(false, "{e}"),
    };
    let cutoff_range = match BipolarRange::symmetric(0.0, 2000.0) {
        Ok(r) => r,
        Err(e) => return assert!(false, "{e}"),
    };
    let wide_bounds = match ClampBounds::hard(-2000.0, 2000.0) {
        Ok(b) => b,
        Err(e) => return assert!(false, "{e}"),
    };
    let disabled_binding = MacroTargetBinding {
        enabled: false,
        ..make_bipolar_binding("res", cutoff_range, SlopeDirection::Normal, wide_bounds)
    };
    assert!(
        m1.add_binding(make_bipolar_binding(
            "cutoff",
            cutoff_range,
            SlopeDirection::Normal,
            wide_bounds
        ))
        .is_ok()
    );
    assert!(m1.add_binding(disabled_binding).is_ok());
    assert!(
        m2.add_binding(make_bipolar_binding(
            "cutoff",
            cutoff_range,
            SlopeDirection::Normal,
            wide_bounds
        ))
        .is_ok()
    );

    let mut bank = MacroBankSpec::new();
    assert!(bank.add_macro(m1).is_ok());
    assert!(bank.add_macro(m2).is_ok());
    let global_cutoff = match ClampBounds::hard(100.0, 3500.0) {
        Ok(b) => b,
        Err(e) => return assert!(false, "{e}"),
    };
    assert!(
        bank.set_global_target_clamp("cutoff", global_cutoff)
            .is_ok()
    );

    let mut inputs = BTreeMap::new();
    inputs.insert("macro_tone".to_string(), 1.0);
    inputs.insert("macro_air".to_string(), 1.0);
    let mut base = BTreeMap::new();
    base.insert("cutoff".to_string(), 500.0);

    let report = match bank.evaluate_bank(&inputs) {
        Ok(r) => r,
        Err(e) => return assert!(false, "{e}"),
    };
    assert_eq!(report.total_evaluated_bindings, 2);
    assert_eq!(report.macro_reports["macro_tone"].skipped_disabled.len(), 1);

    let combined = match bank.resolve_combined_targets(&inputs, &base) {
        Ok(c) => c,
        Err(e) => return assert!(false, "{e}"),
    };
    let cutoff = &combined["cutoff"];
    assert!(approx_eq(cutoff.unclamped_combined, 4500.0, 1e-9));
    assert!(approx_eq(cutoff.final_value, 3500.0, 1e-9));
    assert!(cutoff.clamped);
    assert_eq!(cutoff.contributor_count, 2);
}

#[test]
fn validation_rejects_invalid_inputs_in_chinese() {
    let err_empty = MacroDefinition::new("   ", "空标识", 0.5);
    assert!(matches!(err_empty, Err(MacroBipolarError::EmptyId { .. })));
    if let Err(e) = err_empty {
        assert!(e.to_string().contains("不能为空"));
    }

    let err_bounds = ClampBounds::hard(5.0, 1.0);
    assert!(matches!(
        err_bounds,
        Err(MacroBipolarError::InvalidClampBounds { .. })
    ));
    if let Err(e) = err_bounds {
        assert!(e.to_string().contains("钳制边界无效"));
    }

    let err_exp = (CurveShape::Exponential { exponent: 0.0 }).validate();
    assert!(matches!(
        err_exp,
        Err(MacroBipolarError::InvalidCurveExponent { .. })
    ));

    let err_dz = MacroTargetBinding {
        deadzone_half_width: 0.5,
        ..make_bipolar_binding(
            "mix",
            match BipolarRange::symmetric(0.0, 1.0) {
                Ok(r) => r,
                Err(e) => return assert!(false, "{e}"),
            },
            SlopeDirection::Normal,
            match ClampBounds::hard(-1.0, 1.0) {
                Ok(b) => b,
                Err(e) => return assert!(false, "{e}"),
            },
        )
    }
    .validate();
    assert!(matches!(
        err_dz,
        Err(MacroBipolarError::InvalidDeadzone { .. })
    ));
}

#[test]
fn inverse_bipolar_recovers_input_with_inverted_direction() {
    let range = match BipolarRange::symmetric(10.0, 20.0) {
        Ok(r) => r,
        Err(e) => return assert!(false, "{e}"),
    };
    let bounds = match ClampBounds::hard(-10.0, 30.0) {
        Ok(b) => b,
        Err(e) => return assert!(false, "{e}"),
    };
    let mut binding = make_bipolar_binding("freq", range, SlopeDirection::Inverted, bounds);
    binding.curve = CurveShape::Exponential { exponent: 2.0 };
    let eval = match binding.evaluate_bipolar(0.5) {
        Ok(e) => e,
        Err(err) => return assert!(false, "{err}"),
    };
    let recovered = match binding.inverse_bipolar(eval.output_value) {
        Ok(v) => v,
        Err(err) => return assert!(false, "{err}"),
    };
    assert!(approx_eq(recovered, 0.5, 1e-6));
}

#[test]
fn weighted_average_and_unipolar_inversion() {
    let range = match BipolarRange::from_endpoints(0.0, 100.0) {
        Ok(r) => r,
        Err(e) => return assert!(false, "{e}"),
    };
    let bounds = match ClampBounds::hard(0.0, 100.0) {
        Ok(b) => b,
        Err(e) => return assert!(false, "{e}"),
    };
    let b = MacroTargetBinding {
        target_id: "wet".to_string(),
        polarity: PolarityMode::Unipolar,
        direction: SlopeDirection::Inverted,
        range,
        curve: CurveShape::Linear,
        deadzone_half_width: 0.0,
        clamp: bounds,
        combine_mode: CombineMode::WeightedAverage,
        weight: 2.0,
        enabled: true,
    };
    let ev0 = match b.evaluate_macro(0.0) {
        Ok(e) => e,
        Err(err) => return assert!(false, "{err}"),
    };
    let ev1 = match b.evaluate_macro(1.0) {
        Ok(e) => e,
        Err(err) => return assert!(false, "{err}"),
    };
    assert!(approx_eq(ev0.output_value, 100.0, 1e-9));
    assert!(approx_eq(ev1.output_value, 0.0, 1e-9));
}
