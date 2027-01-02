use super::{
    AxisId, AxisSpringConfig, DeadzoneShape, DualAxisController, DualAxisDeadzoneConfig,
    DualAxisError, DualParamMapSpec, MappingCurve, ParamMappingTarget, RawTouchPoint,
    SpringDampingRegime, SpringReturnMode, TouchSurfaceKind, analyze_spring_damping,
    apply_dual_axis_deadzone, classify_damping_regime, default_ribbon_spec, default_xy_pad_spec,
    evaluate_curve, evaluate_dual_param_map, step_spring_axis, validate_dual_axis_spec,
    validate_dual_param_map,
};
use std::collections::BTreeMap;

fn sample_filter_map() -> DualParamMapSpec {
    let mut bindings = BTreeMap::new();
    bindings.insert(
        String::from("cutoff_hz"),
        ParamMappingTarget {
            param_id: String::from("cutoff_hz"),
            min_value: 20.0,
            max_value: 20000.0,
            invert: false,
            curve: MappingCurve::Exponential { exponent: 2.0 },
            bipolar: false,
            source_weight_x: 1.0,
            source_weight_y: 0.0,
        },
    );
    bindings.insert(
        String::from("resonance"),
        ParamMappingTarget {
            param_id: String::from("resonance"),
            min_value: 0.0,
            max_value: 1.0,
            invert: false,
            curve: MappingCurve::Linear,
            bipolar: false,
            source_weight_x: 0.0,
            source_weight_y: 1.0,
        },
    );
    DualParamMapSpec {
        bindings,
        clamp_output: true,
    }
}

#[test]
fn default_specs_are_valid() {
    assert!(validate_dual_axis_spec(&default_xy_pad_spec()).is_ok());
    assert!(validate_dual_axis_spec(&default_ribbon_spec(true)).is_ok());
    assert!(validate_dual_axis_spec(&default_ribbon_spec(false)).is_ok());
    assert!(validate_dual_param_map(&sample_filter_map()).is_ok());
}

#[test]
fn radial_deadzone_zeros_inside_and_scales_outside() {
    let cfg = DualAxisDeadzoneConfig {
        shape: DeadzoneShape::Radial,
        inner_x: 0.05,
        outer_x: 0.95,
        inner_y: 0.05,
        outer_y: 0.95,
        radial_inner: 0.1,
        radial_outer: 0.9,
    };
    let inside =
        apply_dual_axis_deadzone(0.05, 0.05, TouchSurfaceKind::XyPad, &cfg, false, false, 0.0);
    assert!(matches!(inside, Ok((x, y, true, true)) if x == 0.0 && y == 0.0));

    let mid = apply_dual_axis_deadzone(0.5, 0.0, TouchSurfaceKind::XyPad, &cfg, false, false, 0.0);
    if let Ok((x, y, in_x, in_y)) = mid {
        assert!(!in_x && !in_y);
        assert!((x - 0.5).abs() < 1e-9);
        assert!(y.abs() < 1e-9);
    } else {
        assert!(false);
    }
}

#[test]
fn ribbon_mode_suppresses_orthogonal_axis() {
    let spec = default_ribbon_spec(true);
    let res = apply_dual_axis_deadzone(0.5, 0.9, spec.surface, &spec.deadzone, false, false, 0.0);
    if let Ok((x, y, _in_x, in_y)) = res {
        assert!(x > 0.4);
        assert_eq!(y, 0.0);
        assert!(in_y);
    } else {
        assert!(false);
    }
}

#[test]
fn damping_regime_classification_and_analysis() {
    assert_eq!(
        classify_damping_regime(0.5),
        SpringDampingRegime::Underdamped
    );
    assert_eq!(
        classify_damping_regime(1.0),
        SpringDampingRegime::CriticallyDamped
    );
    assert_eq!(
        classify_damping_regime(1.5),
        SpringDampingRegime::Overdamped
    );

    let cfg = AxisSpringConfig {
        mode: SpringReturnMode::ReturnToCenter,
        rest_normalized: 0.0,
        stiffness_omega: 20.0,
        damping_ratio: 0.5,
        settle_pos_eps: 0.001,
        settle_vel_eps: 0.002,
    };
    if let Ok(report) = analyze_spring_damping(AxisId::X, &cfg) {
        assert_eq!(report.regime, SpringDampingRegime::Underdamped);
        assert!(report.estimated_overshoot_pct > 10.0);
        assert!(report.estimated_settle_ms > 0.0);
    } else {
        assert!(false);
    }
}

#[test]
fn spring_return_to_center_settles_smoothly() {
    let spec = default_xy_pad_spec();
    let map = sample_filter_map();
    let ctrl_res = DualAxisController::new(spec, map);
    let mut ctrl = match ctrl_res {
        Ok(c) => c,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let touch = RawTouchPoint {
        x: 0.9,
        y: -0.8,
        pressure: 0.7,
        touching: true,
    };
    assert!(ctrl.update(touch, 0.01).is_ok());
    assert!(ctrl.state().x.position > 0.7);

    let release = RawTouchPoint {
        x: 0.0,
        y: 0.0,
        pressure: 0.0,
        touching: false,
    };
    for _ in 0..80 {
        assert!(ctrl.update(release, 0.016).is_ok());
    }
    assert!(ctrl.state().x.settled);
    assert!(ctrl.state().y.settled);
    assert_eq!(ctrl.state().x.position, 0.0);
    assert_eq!(ctrl.state().y.position, 0.0);
}

#[test]
fn spring_invalid_timestep_returns_chinese_error() {
    let cfg = default_xy_pad_spec().spring_x;
    let state = super::ProcessedAxisState {
        position: 0.5,
        velocity: 0.0,
        in_deadzone: false,
        settled: false,
    };
    let err = step_spring_axis(&state, &cfg, -0.01);
    assert!(matches!(err, Err(DualAxisError::InvalidTimeStep { .. })));
    if let Err(e) = err {
        assert!(e.to_string().contains("时间步长"));
    }
}

#[test]
fn curve_evaluation_preserves_endpoints() {
    let curves = [
        MappingCurve::Linear,
        MappingCurve::Exponential { exponent: 2.5 },
        MappingCurve::Logarithmic { base: 10.0 },
        MappingCurve::SCurve { steepness: 8.0 },
    ];
    for curve in curves {
        if let Ok(v0) = evaluate_curve(0.0, curve) {
            assert!(v0.abs() < 1e-9);
        } else {
            assert!(false);
        }
        if let Ok(v1) = evaluate_curve(1.0, curve) {
            assert!((v1 - 1.0).abs() < 1e-9);
        } else {
            assert!(false);
        }
    }
}

#[test]
fn dual_param_map_cross_weighting_and_rejection() {
    let mut map = sample_filter_map();
    let evaluated = evaluate_dual_param_map(0.0, 0.0, &map);
    if let Ok(values) = evaluated {
        if let Some(res) = values.get("resonance") {
            assert!((*res - 0.5).abs() < 1e-9);
        } else {
            assert!(false);
        }
        if let Some(cutoff) = values.get("cutoff_hz") {
            assert!((*cutoff - 5015.0).abs() < 1e-6);
        } else {
            assert!(false);
        }
    } else {
        assert!(false);
    }

    map.bindings.insert(
        String::from("bad_key"),
        ParamMappingTarget {
            param_id: String::from("other_id"),
            min_value: 0.0,
            max_value: 1.0,
            invert: false,
            curve: MappingCurve::Linear,
            bipolar: false,
            source_weight_x: 1.0,
            source_weight_y: 0.0,
        },
    );
    let err = validate_dual_param_map(&map);
    assert!(matches!(
        err,
        Err(DualAxisError::MismatchedBindingKey { .. })
    ));
}
