use super::{
    CurveMode, DeadzoneSpec, MacroKnobError, MacroKnobRegistry, MacroKnobSpec, TargetBinding,
};

fn approx_eq(actual: f64, expected: f64, tol: f64) -> bool {
    (actual - expected).abs() <= tol
}

#[test]
fn edge_deadzone_normalizes_and_validates() {
    let dz = DeadzoneSpec::Edge {
        low: 0.1,
        high: 0.1,
    };
    assert_eq!(dz.validate(), Ok(()));
    assert_eq!(dz.apply(0.0), Ok(0.0));
    assert_eq!(dz.apply(0.1), Ok(0.0));
    assert_eq!(dz.apply(0.9), Ok(1.0));
    assert_eq!(dz.apply(1.0), Ok(1.0));
    let mid = match dz.apply(0.5) {
        Ok(v) => v,
        Err(err) => {
            assert_eq!(err, MacroKnobError::InputOutOfRange { value: -1.0 });
            return;
        }
    };
    assert!(approx_eq(mid, 0.5, 1e-9));

    let bad_sum = DeadzoneSpec::Edge {
        low: 0.6,
        high: 0.4,
    };
    assert!(matches!(
        bad_sum.validate(),
        Err(MacroKnobError::InvalidDeadzone { .. })
    ));

    let bad_neg = DeadzoneSpec::Edge {
        low: -0.05,
        high: 0.1,
    };
    assert!(matches!(
        bad_neg.validate(),
        Err(MacroKnobError::InvalidDeadzone { .. })
    ));
}

#[test]
fn center_deadzone_flattens_and_rescales_outer_segments() {
    let dz = DeadzoneSpec::Center {
        center: 0.5,
        half_width: 0.1,
    };
    assert_eq!(dz.validate(), Ok(()));
    assert_eq!(dz.apply(0.4), Ok(0.5));
    assert_eq!(dz.apply(0.5), Ok(0.5));
    assert_eq!(dz.apply(0.6), Ok(0.5));

    let low_mid = match dz.apply(0.2) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert!(approx_eq(low_mid, 0.25, 1e-9));

    let high_mid = match dz.apply(0.8) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert!(approx_eq(high_mid, 0.75, 1e-9));

    let invalid = DeadzoneSpec::Center {
        center: 0.2,
        half_width: 0.2,
    };
    assert!(matches!(
        invalid.validate(),
        Err(MacroKnobError::InvalidDeadzone { .. })
    ));
}

#[test]
fn curve_modes_and_exponent_bounds() {
    let power = CurveMode::Power { exponent: 2.0 };
    let val = match power.apply("cutoff", 0.5) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert!(approx_eq(val, 0.25, 1e-9));

    let inv = CurveMode::InversePower { exponent: 2.0 };
    let inv_val = match inv.apply("res", 0.5) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert!(approx_eq(inv_val, 0.75, 1e-9));

    let s_curve = CurveMode::SymmetricS { exponent: 3.0 };
    let s_low = match s_curve.apply("drive", 0.25) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let s_mid = match s_curve.apply("drive", 0.5) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let s_high = match s_curve.apply("drive", 0.75) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert!(approx_eq(s_low, 0.0625, 1e-9));
    assert!(approx_eq(s_mid, 0.5, 1e-9));
    assert!(approx_eq(s_high, 0.9375, 1e-9));

    assert!(matches!(
        CurveMode::Power { exponent: 0.0 }.validate("bad"),
        Err(MacroKnobError::InvalidCurveExponent { .. })
    ));
    assert!(matches!(
        CurveMode::Power { exponent: 25.0 }.validate("bad"),
        Err(MacroKnobError::InvalidCurveExponent { .. })
    ));
    assert!(matches!(
        CurveMode::Power { exponent: f64::NAN }.validate("bad"),
        Err(MacroKnobError::NonFiniteValue { .. })
    ));
}

#[test]
fn target_binding_supports_range_inversion_and_rejects_equal_bounds() {
    let inverted = match TargetBinding::new(
        "filter.cutoff",
        20_000.0,
        200.0,
        CurveMode::Linear,
        1.0,
        false,
    ) {
        Ok(b) => b,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert!(inverted.is_inverted());
    let mid = match inverted.map_shaped(0.5) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert!(approx_eq(mid, 10_100.0, 1e-6));

    let equal = TargetBinding::new("gain", 0.5, 0.5, CurveMode::Linear, 1.0, false);
    assert!(matches!(
        equal,
        Err(MacroKnobError::EqualRangeBounds { .. })
    ));

    let bad_weight = TargetBinding::new("gain", 0.0, 1.0, CurveMode::Linear, 0.0, false);
    assert!(matches!(
        bad_weight,
        Err(MacroKnobError::InvalidWeight { .. })
    ));
}

#[test]
fn macro_fan_out_evaluation_and_bypass_filtering() {
    let mut spec = match MacroKnobSpec::new("macro_1", "主音色宏", 0.5) {
        Ok(s) => s,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    spec = match spec.with_deadzone(DeadzoneSpec::Edge {
        low: 0.1,
        high: 0.1,
    }) {
        Ok(s) => s,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let b1 = match TargetBinding::new(
        "osc.detune",
        0.0,
        1.0,
        CurveMode::Power { exponent: 2.0 },
        1.0,
        false,
    ) {
        Ok(b) => b,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let b2 = match TargetBinding::new("filter.cutoff", 1.0, 0.2, CurveMode::Linear, 0.5, false) {
        Ok(b) => b,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let b3 = match TargetBinding::new("fx.mix", 0.0, 1.0, CurveMode::Linear, 1.0, true) {
        Ok(b) => b,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    assert_eq!(spec.add_binding(b1), Ok(()));
    assert_eq!(spec.add_binding(b2), Ok(()));
    assert_eq!(spec.add_binding(b3), Ok(()));

    let dup = match TargetBinding::new("fx.mix", 0.1, 0.9, CurveMode::Linear, 1.0, false) {
        Ok(b) => b,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert!(matches!(
        spec.add_binding(dup),
        Err(MacroKnobError::DuplicateTargetBinding { .. })
    ));

    let active = match spec.evaluate_active_map(0.5) {
        Ok(m) => m,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(active.len(), 2);
    assert!(approx_eq(active["osc.detune"], 0.25, 1e-9));
    assert!(approx_eq(active["filter.cutoff"], 0.8, 1e-9));
    assert!(!active.contains_key("fx.mix"));

    let inverted = spec.inverted_target_ids();
    assert_eq!(inverted.len(), 1);
    assert!(inverted.contains("filter.cutoff"));
}

#[test]
fn registry_conflict_detection_and_audit_digest() {
    let mut m1 = match MacroKnobSpec::new("macro_a", "宏 A", 0.0) {
        Ok(s) => s,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let t1 = match TargetBinding::new("synth.level", 0.0, 1.0, CurveMode::Linear, 1.0, false) {
        Ok(b) => b,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(m1.add_binding(t1), Ok(()));

    let mut m2 = match MacroKnobSpec::new("macro_b", "宏 B", 0.0) {
        Ok(s) => s,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let t2 = match TargetBinding::new("synth.level", 1.0, 0.0, CurveMode::Linear, 1.0, true) {
        Ok(b) => b,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(m2.add_binding(t2), Ok(()));

    let mut strict_reg = MacroKnobRegistry::new(true);
    assert_eq!(strict_reg.register(m1.clone()), Ok(()));
    assert!(matches!(
        strict_reg.register(m2.clone()),
        Err(MacroKnobError::SharedTargetConflict { .. })
    ));

    let mut shared_reg = MacroKnobRegistry::new(false);
    assert_eq!(shared_reg.register(m1), Ok(()));
    assert_eq!(shared_reg.register(m2), Ok(()));

    let audit = shared_reg.audit();
    assert_eq!(audit.macro_count, 2);
    assert_eq!(audit.total_bindings, 2);
    assert_eq!(audit.active_bindings, 1);
    assert_eq!(audit.bypassed_bindings, 1);
    assert_eq!(audit.inverted_bindings, 1);
    assert_eq!(audit.shared_targets.len(), 1);
    assert_eq!(audit.shared_targets[0].target_id, "synth.level");
    assert_eq!(audit.digest_hex.len(), 16);

    let err_msg = match strict_reg.evaluate_macro("missing", 0.5) {
        Ok(_) => String::new(),
        Err(err) => err.to_string(),
    };
    assert!(err_msg.contains("未找到宏旋钮"));
}

#[test]
fn max_targets_and_empty_validation() {
    let spec = match MacroKnobSpec::new("macro_empty", "空宏", 0.0) {
        Ok(s) => s,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert!(matches!(
        spec.validate(),
        Err(MacroKnobError::EmptyTargets { .. })
    ));

    let mut limited = match spec.with_allow_empty(true).with_max_targets(1) {
        Ok(s) => s,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let b1 = match TargetBinding::new("t1", 0.0, 1.0, CurveMode::Linear, 1.0, false) {
        Ok(b) => b,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let b2 = match TargetBinding::new("t2", 0.0, 1.0, CurveMode::Linear, 1.0, false) {
        Ok(b) => b,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(limited.add_binding(b1), Ok(()));
    assert!(matches!(
        limited.add_binding(b2),
        Err(MacroKnobError::TooManyTargets { .. })
    ));
}
