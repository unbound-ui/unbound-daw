use std::collections::BTreeMap;

use super::{
    BilinearPadSpec, BindingTarget, CurvePoint, DeadzoneConfig, KnobSmootherState,
    MacroBankCapacity, MacroBankError, MacroBinding, MacroCurveMorphBank, MacroSnapshot,
    MappingCurve, MappingPolarity, ModulationCombineMode, MorphKeyframe, MorphPad2DSpec,
    MorphPathSpec, MorphPoint2D, ParamTargetId, QuantizeConfig, QuantizeMode, SmoothingConfig,
    SmoothingMode, TargetRangeSpec,
};

fn assert_approx(actual: f64, want: f64, tol: f64) {
    assert!(
        (actual - want).abs() <= tol,
        "实际值 {} 与目标值 {} 偏差超过容差 {}",
        actual,
        want,
        tol
    );
}

#[test]
fn bank_capacity_8_and_16_bounds_and_defaults() {
    let mut bank8 = MacroCurveMorphBank::new(MacroBankCapacity::Bank8);
    assert_eq!(bank8.capacity(), MacroBankCapacity::Bank8);
    assert_eq!(bank8.capacity().count(), 8);
    assert_eq!(bank8.capacity().as_usize(), 8);
    assert!(bank8.knob(7).is_ok());
    assert!(matches!(
        bank8.knob(8),
        Err(MacroBankError::KnobIndexOutOfRange {
            index: 8,
            capacity: 8
        })
    ));

    assert!(bank8.set_knob_label(0, "滤波器截止").is_ok());
    if let Ok(knob0) = bank8.knob(0) {
        assert_eq!(knob0.label, "滤波器截止");
    }
    assert!(matches!(
        bank8.set_knob_label(0, "   "),
        Err(MacroBankError::EmptyIdentifier { field: "label" })
    ));

    assert!(bank8.set_knob_default(0, 0.35).is_ok());
    assert!(bank8.set_knob_target(0, 0.9).is_ok());
    assert!(bank8.reset_knob_to_default(0).is_ok());
    if let Ok(knob0) = bank8.knob(0) {
        assert_approx(knob0.target_value, 0.35, 1e-9);
    }

    assert!(bank8.set_knob_locked(0, true).is_ok());
    assert!(bank8.set_knob_target(0, 0.8).is_ok());
    if let Ok(knob0) = bank8.knob(0) {
        assert_approx(knob0.target_value, 0.35, 1e-9);
    }

    let bank16 = MacroCurveMorphBank::new(MacroBankCapacity::Bank16);
    assert_eq!(bank16.capacity().count(), 16);
    assert!(bank16.knob(15).is_ok());
    assert!(matches!(
        bank16.knob(16),
        Err(MacroBankError::KnobIndexOutOfRange {
            index: 16,
            capacity: 16
        })
    ));
}

#[test]
fn range_polarity_inversion_and_bipolar_scaling() {
    let range_res = TargetRangeSpec::new(20.0, 20000.0, MappingPolarity::UnipolarForward);
    assert!(range_res.is_ok());
    if let Ok(range) = range_res {
        assert!(!range.is_inverted_bounds());
        assert_approx(range.scale_normalized(0.0), 20.0, 1e-9);
        assert_approx(range.scale_normalized(1.0), 20000.0, 1e-9);

        let inv = range.inverted();
        assert!(inv.is_inverted_bounds());
        assert_approx(inv.scale_normalized(0.0), 20000.0, 1e-9);
        assert_approx(inv.scale_normalized(1.0), 20.0, 1e-9);
    }

    let pol_inv = TargetRangeSpec::new(0.0, 100.0, MappingPolarity::UnipolarInverted);
    assert!(pol_inv.is_ok());
    if let Ok(r) = pol_inv {
        assert_approx(r.scale_normalized(0.0), 100.0, 1e-9);
        assert_approx(r.scale_normalized(0.25), 75.0, 1e-9);
        assert_approx(r.scale_normalized(1.0), 0.0, 1e-9);
    }

    let bipolar = TargetRangeSpec::new(-24.0, 24.0, MappingPolarity::BipolarCentered);
    assert!(bipolar.is_ok());
    if let Ok(r) = bipolar {
        assert_approx(r.scale_normalized(0.0), -24.0, 1e-9);
        assert_approx(r.scale_normalized(0.5), 0.0, 1e-9);
        assert_approx(r.scale_normalized(1.0), 24.0, 1e-9);
        assert_approx(r.bipolar_offset(0.75), 12.0, 1e-9);
    }

    assert!(matches!(
        TargetRangeSpec::new(f64::NAN, 1.0, MappingPolarity::UnipolarForward),
        Err(MacroBankError::InvalidRangeBounds { .. })
    ));
}

#[test]
fn mapping_curves_exponential_scurve_and_piecewise_linear() {
    let linear = MappingCurve::Linear;
    assert!(linear.validate().is_ok());
    assert_approx(linear.evaluate(0.37), 0.37, 1e-9);

    let exp_pos = MappingCurve::Exponential { tension: 4.0 };
    assert!(exp_pos.validate().is_ok());
    assert_approx(exp_pos.evaluate(0.0), 0.0, 1e-9);
    assert_approx(exp_pos.evaluate(1.0), 1.0, 1e-9);
    assert!(exp_pos.evaluate(0.5) < 0.5);

    let exp_neg = MappingCurve::Exponential { tension: -4.0 };
    assert!(exp_neg.validate().is_ok());
    assert!(exp_neg.evaluate(0.5) > 0.5);

    let exp_zero = MappingCurve::Exponential { tension: 0.0 };
    assert!(exp_zero.validate().is_ok());
    assert_approx(exp_zero.evaluate(0.42), 0.42, 1e-9);

    let scurve = MappingCurve::SCurve {
        steepness: 8.0,
        inflection: 0.5,
    };
    assert!(scurve.validate().is_ok());
    assert_approx(scurve.evaluate(0.0), 0.0, 1e-9);
    assert_approx(scurve.evaluate(0.5), 0.5, 1e-6);
    assert_approx(scurve.evaluate(1.0), 1.0, 1e-9);
    assert!(scurve.evaluate(0.25) < 0.25);
    assert!(scurve.evaluate(0.75) > 0.75);

    let pwl = MappingCurve::PiecewiseLinear {
        points: vec![
            CurvePoint { x: 0.0, y: 0.0 },
            CurvePoint { x: 0.25, y: 0.75 },
            CurvePoint { x: 0.75, y: 0.75 },
            CurvePoint { x: 1.0, y: 1.0 },
        ],
    };
    assert!(pwl.validate().is_ok());
    assert_approx(pwl.evaluate(0.125), 0.375, 1e-9);
    assert_approx(pwl.evaluate(0.5), 0.75, 1e-9);
    assert_approx(pwl.evaluate(0.875), 0.875, 1e-9);

    let bad_pwl = MappingCurve::PiecewiseLinear {
        points: vec![
            CurvePoint { x: 0.0, y: 0.0 },
            CurvePoint { x: 0.5, y: 0.5 },
            CurvePoint { x: 0.4, y: 1.0 },
        ],
    };
    assert!(matches!(
        bad_pwl.validate(),
        Err(MacroBankError::InvalidCurveParameter { .. })
    ));

    let bad_scurve = MappingCurve::SCurve {
        steepness: 0.0,
        inflection: 0.5,
    };
    assert!(matches!(
        bad_scurve.validate(),
        Err(MacroBankError::InvalidCurveParameter { .. })
    ));
}

#[test]
fn deadzone_and_quantize_stepping_behavior() {
    let dz = DeadzoneConfig {
        lower: 0.1,
        upper: 0.1,
        center: 0.5,
        center_width: 0.2,
    };
    assert!(dz.validate().is_ok());
    assert_approx(dz.apply(0.05), 0.0, 1e-9);
    assert_approx(dz.apply(0.1), 0.0, 1e-9);
    assert_approx(dz.apply(0.95), 1.0, 1e-9);
    assert_approx(dz.apply(0.5), 0.5, 1e-9);
    assert_approx(dz.apply(0.45), 0.5, 1e-9);
    assert_approx(dz.apply(0.55), 0.5, 1e-9);
    assert!(dz.apply(0.25) > 0.0 && dz.apply(0.25) < 0.5);
    assert!(dz.apply(0.75) > 0.5 && dz.apply(0.75) < 1.0);

    let bad_dz = DeadzoneConfig {
        lower: 0.6,
        upper: 0.5,
        center: 0.5,
        center_width: 0.0,
    };
    assert!(matches!(
        bad_dz.validate(),
        Err(MacroBankError::InvalidDeadzoneConfig { .. })
    ));

    let q_near = QuantizeConfig {
        steps: 5,
        mode: QuantizeMode::Nearest,
    };
    assert!(q_near.validate().is_ok());
    assert_approx(q_near.apply(0.13), 0.25, 1e-9);
    assert_approx(q_near.apply(0.62), 0.5, 1e-9);

    let q_floor = QuantizeConfig {
        steps: 5,
        mode: QuantizeMode::Floor,
    };
    assert_approx(q_floor.apply(0.49), 0.25, 1e-9);

    let q_ceil = QuantizeConfig {
        steps: 5,
        mode: QuantizeMode::Ceil,
    };
    assert_approx(q_ceil.apply(0.01), 0.25, 1e-9);

    let q_disabled = QuantizeConfig::disabled();
    assert!(q_disabled.validate().is_ok());
    assert_approx(q_disabled.apply(0.333), 0.333, 1e-9);

    let q_invalid = QuantizeConfig {
        steps: 1,
        mode: QuantizeMode::Nearest,
    };
    assert!(matches!(
        q_invalid.validate(),
        Err(MacroBankError::InvalidQuantizeSteps { steps: 1 })
    ));
}

#[test]
fn single_macro_multi_target_and_combine_modes() {
    let mut bank = MacroCurveMorphBank::new(MacroBankCapacity::Bank8);
    let p_cutoff = ParamTargetId::new(1, 0, 10);
    let p_reso = ParamTargetId::new(1, 0, 11);
    let p_mix = ParamTargetId::new(1, 1, 2);

    let b1 = MacroBinding {
        binding_id: String::from("b_cutoff"),
        macro_index: 0,
        target: BindingTarget::Parameter(p_cutoff),
        range: TargetRangeSpec {
            min_value: 200.0,
            max_value: 1200.0,
            polarity: MappingPolarity::UnipolarForward,
        },
        curve: MappingCurve::Linear,
        deadzone: DeadzoneConfig::none(),
        quantize: QuantizeConfig::disabled(),
        enabled: true,
        priority: 1,
    };
    let b2 = MacroBinding {
        binding_id: String::from("b_reso_inv"),
        macro_index: 0,
        target: BindingTarget::Parameter(p_reso),
        range: TargetRangeSpec {
            min_value: 0.8,
            max_value: 0.2,
            polarity: MappingPolarity::UnipolarForward,
        },
        curve: MappingCurve::Linear,
        deadzone: DeadzoneConfig::none(),
        quantize: QuantizeConfig::disabled(),
        enabled: true,
        priority: 2,
    };
    let b3 = MacroBinding {
        binding_id: String::from("b_mix_m0"),
        macro_index: 0,
        target: BindingTarget::Parameter(p_mix),
        range: TargetRangeSpec {
            min_value: 0.0,
            max_value: 0.6,
            polarity: MappingPolarity::UnipolarForward,
        },
        curve: MappingCurve::Linear,
        deadzone: DeadzoneConfig::none(),
        quantize: QuantizeConfig::disabled(),
        enabled: true,
        priority: 1,
    };
    let b4 = MacroBinding {
        binding_id: String::from("b_mix_m1"),
        macro_index: 1,
        target: BindingTarget::Parameter(p_mix),
        range: TargetRangeSpec {
            min_value: 0.0,
            max_value: 0.4,
            polarity: MappingPolarity::UnipolarForward,
        },
        curve: MappingCurve::Linear,
        deadzone: DeadzoneConfig::none(),
        quantize: QuantizeConfig::disabled(),
        enabled: true,
        priority: 2,
    };

    assert!(bank.add_binding(b1).is_ok());
    assert!(bank.add_binding(b2).is_ok());
    assert!(bank.add_binding(b3).is_ok());
    assert!(bank.add_binding(b4).is_ok());
    assert_eq!(bank.binding_count(), 4);

    assert!(bank.set_knob_target(0, 0.5).is_ok());
    assert!(bank.set_knob_target(1, 0.5).is_ok());

    bank.set_default_combine_mode(ModulationCombineMode::Additive);
    if let Ok(frame) = bank.evaluate_frame() {
        assert_approx(frame.parameter_outputs[&p_cutoff], 700.0, 1e-9);
        assert_approx(frame.parameter_outputs[&p_reso], 0.5, 1e-9);
        assert_approx(frame.parameter_outputs[&p_mix], 0.5, 1e-9);
        assert_approx(frame.per_binding_outputs["b_cutoff"], 700.0, 1e-9);
    }

    bank.set_target_combine_mode(p_mix, ModulationCombineMode::Average);
    if let Ok(frame) = bank.evaluate_frame() {
        assert_approx(frame.parameter_outputs[&p_mix], 0.25, 1e-9);
    }
    bank.set_target_combine_mode(p_mix, ModulationCombineMode::Multiply);
    if let Ok(frame) = bank.evaluate_frame() {
        assert_approx(frame.parameter_outputs[&p_mix], 0.06, 1e-9);
    }
    bank.set_target_combine_mode(p_mix, ModulationCombineMode::Max);
    if let Ok(frame) = bank.evaluate_frame() {
        assert_approx(frame.parameter_outputs[&p_mix], 0.3, 1e-9);
    }
    bank.set_target_combine_mode(p_mix, ModulationCombineMode::Min);
    if let Ok(frame) = bank.evaluate_frame() {
        assert_approx(frame.parameter_outputs[&p_mix], 0.2, 1e-9);
    }
    bank.set_target_combine_mode(p_mix, ModulationCombineMode::LastWins);
    if let Ok(frame) = bank.evaluate_frame() {
        assert_approx(frame.parameter_outputs[&p_mix], 0.2, 1e-9);
    }

    assert!(bank.set_binding_enabled("b_mix_m1", false).is_ok());
    if let Ok(report) = bank.analyze_conflicts() {
        assert!(report.multi_source_targets.is_empty());
    }
    assert!(bank.set_binding_enabled("b_mix_m1", true).is_ok());
    if let Ok(report) = bank.analyze_conflicts() {
        assert_eq!(report.multi_source_targets.len(), 1);
        assert_eq!(
            report.multi_source_targets[0].target,
            BindingTarget::Parameter(p_mix)
        );
        assert_eq!(report.multi_source_targets[0].macro_indices, vec![0, 1]);
    }
    assert!(bank.remove_binding("b_mix_m1").is_ok());
    assert!(matches!(
        bank.remove_binding("b_mix_m1"),
        Err(MacroBankError::BindingNotFound { .. })
    ));
}

#[test]
fn cycle_detection_and_chained_macro_evaluation() {
    let mut bank = MacroCurveMorphBank::new(MacroBankCapacity::Bank8);
    let make_chain = |id: &str, src: u8, dst: u8, gain: f64| MacroBinding {
        binding_id: String::from(id),
        macro_index: src,
        target: BindingTarget::MacroKnob(dst),
        range: TargetRangeSpec {
            min_value: 0.0,
            max_value: gain,
            polarity: MappingPolarity::UnipolarForward,
        },
        curve: MappingCurve::Linear,
        deadzone: DeadzoneConfig::none(),
        quantize: QuantizeConfig::disabled(),
        enabled: true,
        priority: 1,
    };

    assert!(matches!(
        bank.add_binding(make_chain("self_loop", 0, 0, 0.5)),
        Err(MacroBankError::CyclicBinding { cycle }) if cycle == vec![0, 0]
    ));

    assert!(bank.add_binding(make_chain("m0_m1", 0, 1, 0.5)).is_ok());
    assert!(bank.add_binding(make_chain("m1_m2", 1, 2, 0.5)).is_ok());
    assert!(matches!(
        bank.add_binding(make_chain("m2_m0_cycle", 2, 0, 0.5)),
        Err(MacroBankError::CyclicBinding { cycle }) if cycle == vec![0, 1, 2, 0]
    ));
    assert_eq!(bank.binding_count(), 2);

    assert!(matches!(
        bank.add_binding(make_chain("dup_target", 0, 1, 0.2)),
        Err(MacroBankError::DuplicateMacroTargetBinding { macro_index: 0, .. })
    ));
    assert!(matches!(
        bank.add_binding(make_chain("m0_m1", 2, 3, 0.2)),
        Err(MacroBankError::DuplicateBindingId { .. })
    ));

    assert!(bank.set_knob_target(0, 0.8).is_ok());
    assert!(bank.set_knob_target(1, 0.1).is_ok());
    assert!(bank.set_knob_target(2, 0.0).is_ok());
    if let Ok(frame) = bank.evaluate_frame() {
        assert_approx(frame.effective_macros[&0], 0.8, 1e-9);
        assert_approx(frame.effective_macros[&1], 0.5, 1e-9);
        assert_approx(frame.effective_macros[&2], 0.25, 1e-9);
    }
}

#[test]
fn snapshot_ab_morph_path_and_2d_pads() {
    let mut bank = MacroCurveMorphBank::new(MacroBankCapacity::Bank8);
    assert!(bank.set_knob_target(0, 0.0).is_ok());
    assert!(bank.set_knob_target(1, 1.0).is_ok());
    assert!(bank.capture_snapshot("snap_a", "冷色调").is_ok());

    assert!(bank.set_knob_target(0, 1.0).is_ok());
    assert!(bank.set_knob_target(1, 0.0).is_ok());
    assert!(bank.capture_snapshot("snap_b", "暖色调").is_ok());

    let mut snap_c_vals = BTreeMap::new();
    snap_c_vals.insert(0, 0.5);
    snap_c_vals.insert(1, 0.5);
    assert!(
        bank.register_snapshot(MacroSnapshot {
            snapshot_id: String::from("snap_c"),
            name: String::from("中点"),
            knob_values: snap_c_vals,
        })
        .is_ok()
    );

    let mut snap_d_vals = BTreeMap::new();
    snap_d_vals.insert(0, 1.0);
    snap_d_vals.insert(1, 1.0);
    assert!(
        bank.register_snapshot(MacroSnapshot {
            snapshot_id: String::from("snap_d"),
            name: String::from("全开"),
            knob_values: snap_d_vals,
        })
        .is_ok()
    );

    let mut per_knob = BTreeMap::new();
    per_knob.insert(1, MappingCurve::Exponential { tension: 4.0 });
    let ab = bank.morph_ab("snap_a", "snap_b", 0.5, &MappingCurve::Linear, &per_knob);
    assert!(ab.is_ok());
    if let Ok(vals) = ab {
        assert_approx(vals[&0], 0.5, 1e-9);
        assert!(vals[&1] > 0.5);
    }

    let path = MorphPathSpec {
        keyframes: vec![
            MorphKeyframe {
                position: 0.0,
                snapshot_id: String::from("snap_a"),
                curve_to_next: MappingCurve::Linear,
            },
            MorphKeyframe {
                position: 0.5,
                snapshot_id: String::from("snap_c"),
                curve_to_next: MappingCurve::SCurve {
                    steepness: 6.0,
                    inflection: 0.5,
                },
            },
            MorphKeyframe {
                position: 1.0,
                snapshot_id: String::from("snap_b"),
                curve_to_next: MappingCurve::Linear,
            },
        ],
    };
    if let Ok(vals) = bank.morph_path(&path, 0.5) {
        assert_approx(vals[&0], 0.5, 1e-9);
        assert_approx(vals[&1], 0.5, 1e-9);
    }
    if let Ok(vals) = bank.morph_path(&path, 0.75) {
        assert_approx(vals[&0], 0.75, 1e-6);
        assert_approx(vals[&1], 0.25, 1e-6);
    }

    let bilinear = BilinearPadSpec {
        top_left: String::from("snap_a"),
        top_right: String::from("snap_b"),
        bottom_left: String::from("snap_c"),
        bottom_right: String::from("snap_d"),
        x_curve: MappingCurve::Linear,
        y_curve: MappingCurve::Linear,
    };
    if let Ok(vals) = bank.morph_bilinear_pad(&bilinear, 0.5, 0.5) {
        assert_approx(vals[&0], 0.625, 1e-9);
        assert_approx(vals[&1], 0.625, 1e-9);
    }

    let multi_pad = MorphPad2DSpec {
        points: vec![
            MorphPoint2D {
                x: 0.0,
                y: 0.0,
                snapshot_id: String::from("snap_a"),
            },
            MorphPoint2D {
                x: 1.0,
                y: 0.0,
                snapshot_id: String::from("snap_b"),
            },
            MorphPoint2D {
                x: 0.5,
                y: 1.0,
                snapshot_id: String::from("snap_d"),
            },
        ],
        distance_power: 2.0,
        radial_curve: MappingCurve::Linear,
    };
    if let Ok(exact_vals) = bank.morph_multipoint_pad(&multi_pad, 0.5, 1.0) {
        assert_approx(exact_vals[&0], 1.0, 1e-9);
        assert_approx(exact_vals[&1], 1.0, 1e-9);
    }
    if let Ok(mid_vals) = bank.morph_multipoint_pad(&multi_pad, 0.5, 0.25) {
        assert!(mid_vals[&0] > 0.4 && mid_vals[&0] < 0.8);
        assert!(mid_vals[&1] > 0.4 && mid_vals[&1] < 0.8);
    }

    assert!(bank.recall_snapshot("snap_a", true).is_ok());
    if let Ok(knob0) = bank.knob(0) {
        assert_approx(knob0.smoother.current, 0.0, 1e-9);
    }
    assert!(matches!(
        bank.recall_snapshot("missing_snap", false),
        Err(MacroBankError::SnapshotNotFound { .. })
    ));
}

#[test]
fn smoothing_damping_modes_and_convergence() {
    let mut bank = MacroCurveMorphBank::new(MacroBankCapacity::Bank8);
    assert!(
        bank.set_knob_smoothing(
            0,
            SmoothingConfig {
                time_ms: 20.0,
                sample_rate_hz: 48_000.0,
                mode: SmoothingMode::OnePoleExponential,
            },
        )
        .is_ok()
    );
    assert!(
        bank.set_knob_smoothing(
            1,
            SmoothingConfig {
                time_ms: 20.0,
                sample_rate_hz: 48_000.0,
                mode: SmoothingMode::LinearSlewRate,
            },
        )
        .is_ok()
    );
    assert!(
        bank.set_knob_smoothing(
            2,
            SmoothingConfig {
                time_ms: 20.0,
                sample_rate_hz: 48_000.0,
                mode: SmoothingMode::CriticallyDampedSpring,
            },
        )
        .is_ok()
    );

    assert!(bank.set_knob_target(0, 1.0).is_ok());
    assert!(bank.set_knob_target(1, 1.0).is_ok());
    assert!(bank.set_knob_target(2, 1.0).is_ok());
    assert!(!bank.all_knobs_settled(1e-3));

    assert!(bank.advance_smoothing_ms(10.0).is_ok());
    if let (Ok(k0), Ok(k1), Ok(k2)) = (bank.knob(0), bank.knob(1), bank.knob(2)) {
        assert!(k0.smoother.current > 0.35 && k0.smoother.current < 0.45);
        assert_approx(k1.smoother.current, 0.5, 1e-9);
        assert!(k2.smoother.current > 0.5 && k2.smoother.current < 0.7);
    }

    for _ in 0..40 {
        assert!(bank.advance_smoothing_samples(480).is_ok());
    }
    assert!(bank.all_knobs_settled(1e-3));

    assert!(bank.set_knob_target(0, 0.2).is_ok());
    bank.snap_all_to_target();
    assert!(bank.all_knobs_settled(1e-9));

    let mut direct_smoother = KnobSmootherState::new(0.0);
    let instant_cfg = SmoothingConfig::instant();
    assert_approx(direct_smoother.advance(0.75, 0.0, &instant_cfg), 0.75, 1e-9);

    assert!(matches!(
        bank.advance_smoothing_ms(-1.0),
        Err(MacroBankError::InvalidDeltaTime { .. })
    ));
}

#[test]
fn error_display_messages_are_simplified_chinese() {
    let errors = vec![
        MacroBankError::KnobIndexOutOfRange {
            index: 9,
            capacity: 8,
        },
        MacroBankError::InvalidNormalizedValue {
            field: "morph_t",
            value: 1.5,
        },
        MacroBankError::InvalidRangeBounds {
            min_value: f64::INFINITY,
            max_value: 1.0,
        },
        MacroBankError::InvalidCurveParameter {
            detail: String::from("测试错误"),
        },
        MacroBankError::InvalidDeadzoneConfig {
            detail: String::from("测试死区"),
        },
        MacroBankError::InvalidQuantizeSteps { steps: 1 },
        MacroBankError::InvalidSmoothingConfig {
            detail: String::from("测试平滑"),
        },
        MacroBankError::DuplicateBindingId {
            binding_id: String::from("b1"),
        },
        MacroBankError::BindingNotFound {
            binding_id: String::from("b2"),
        },
        MacroBankError::DuplicateMacroTargetBinding {
            macro_index: 0,
            target_desc: String::from("目标"),
        },
        MacroBankError::CyclicBinding {
            cycle: vec![0, 1, 0],
        },
        MacroBankError::EmptyIdentifier { field: "label" },
        MacroBankError::SnapshotNotFound {
            snapshot_id: String::from("s1"),
        },
        MacroBankError::InvalidMorphPath {
            detail: String::from("路径错误"),
        },
        MacroBankError::InvalidMorphPad {
            detail: String::from("面板错误"),
        },
        MacroBankError::InvalidDeltaTime { dt_ms: -2.0 },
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
