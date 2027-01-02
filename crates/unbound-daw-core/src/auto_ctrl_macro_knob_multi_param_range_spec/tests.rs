use super::{
    CurveSensitivityClass, MacroBankRegistry, MacroKnobSpec, MacroSpecError, MacroTargetBinding,
    MappingPolarity, PowerCurveSpec, TargetParameterRange,
};

fn build_range(
    min_value: f64,
    max_value: f64,
    polarity: MappingPolarity,
    exponent: f64,
) -> Result<TargetParameterRange, MacroSpecError> {
    let curve = PowerCurveSpec::new(exponent)?;
    TargetParameterRange::new(min_value, max_value, polarity, curve)
}

#[test]
fn power_curve_shape_inverse_and_derivative_validation() -> Result<(), MacroSpecError> {
    let exp_curve = PowerCurveSpec::new(2.0)?;
    assert_eq!(
        exp_curve.sensitivity_class(),
        CurveSensitivityClass::ExponentialFine
    );
    let shaped = exp_curve.shape(0.5)?;
    assert!((shaped - 0.25).abs() < 1e-12);
    let recovered = exp_curve.inverse_shape(shaped)?;
    assert!((recovered - 0.5).abs() < 1e-12);
    let slope = exp_curve.derivative_at(0.5)?;
    assert!((slope - 1.0).abs() < 1e-12);

    let log_curve = PowerCurveSpec::new(0.5)?;
    assert_eq!(
        log_curve.sensitivity_class(),
        CurveSensitivityClass::LogarithmicFast
    );
    assert!(log_curve.derivative_at(0.0)?.is_infinite());

    let linear = PowerCurveSpec::linear();
    assert_eq!(linear.sensitivity_class(), CurveSensitivityClass::Linear);
    assert!((linear.derivative_at(0.0)? - 1.0).abs() < 1e-12);

    assert!(PowerCurveSpec::new(0.05).is_err());
    assert!(PowerCurveSpec::new(12.0).is_err());
    assert!(PowerCurveSpec::new(f64::NAN).is_err());
    Ok(())
}

#[test]
fn target_range_polarity_inversion_and_reverse_mapping() -> Result<(), MacroSpecError> {
    let mut range = build_range(200.0, 4200.0, MappingPolarity::Normal, 2.0)?;
    assert!((range.evaluate(0.0)? - 200.0).abs() < 1e-9);
    assert!((range.evaluate(0.5)? - 1200.0).abs() < 1e-9);
    assert!((range.evaluate(1.0)? - 4200.0).abs() < 1e-9);
    assert!((range.reverse_macro_for_target(1200.0)? - 0.5).abs() < 1e-9);

    range.flip_polarity();
    assert_eq!(range.polarity(), MappingPolarity::Inverted);
    assert!((range.evaluate(0.0)? - 4200.0).abs() < 1e-9);
    assert!((range.evaluate(0.5)? - 3200.0).abs() < 1e-9);
    assert!((range.evaluate(1.0)? - 200.0).abs() < 1e-9);
    assert!((range.reverse_macro_for_target(3200.0)? - 0.5).abs() < 1e-9);

    assert!(
        TargetParameterRange::new(
            10.0,
            10.0,
            MappingPolarity::Normal,
            PowerCurveSpec::linear()
        )
        .is_err()
    );
    assert!(range.reverse_macro_for_target(5000.0).is_err());
    Ok(())
}

#[test]
fn macro_knob_multi_target_evaluation_and_toggle() -> Result<(), MacroSpecError> {
    let mut macro_knob = MacroKnobSpec::new(1, "音色明亮".to_string(), 4)?;
    let cutoff = MacroTargetBinding::new(
        10,
        "synth.filter.cutoff_hz".to_string(),
        build_range(120.0, 8120.0, MappingPolarity::Normal, 1.0)?,
        true,
        Some(4120.0),
    )?;
    let resonance = MacroTargetBinding::new(
        20,
        "synth.filter.resonance".to_string(),
        build_range(0.1, 0.9, MappingPolarity::Inverted, 1.0)?,
        true,
        None,
    )?;
    let drive = MacroTargetBinding::new(
        30,
        "synth.drive.amount".to_string(),
        build_range(0.0, 12.0, MappingPolarity::Normal, 2.0)?,
        false,
        None,
    )?;

    macro_knob.add_binding(cutoff)?;
    macro_knob.add_binding(resonance)?;
    macro_knob.add_binding(drive)?;

    let frame = macro_knob.set_macro_value(0.5)?;
    assert_eq!(frame.outputs.len(), 2);
    assert_eq!(frame.disabled_count, 1);
    assert_eq!(frame.inverted_count, 1);
    assert!((frame.outputs[0].mapped_value - 4120.0).abs() < 1e-9);
    assert!((frame.outputs[1].mapped_value - 0.5).abs() < 1e-9);

    macro_knob.set_binding_enabled(30, true)?;
    let frame2 = macro_knob.evaluate_at(0.5)?;
    assert_eq!(frame2.outputs.len(), 3);
    assert!((frame2.outputs[2].mapped_value - 3.0).abs() < 1e-9);

    let flipped = macro_knob.flip_binding_polarity(10)?;
    assert_eq!(flipped, MappingPolarity::Inverted);
    let removed = macro_knob.remove_binding(20)?;
    assert_eq!(removed.param_key, "synth.filter.resonance");
    assert_eq!(macro_knob.binding_count(), 2);
    Ok(())
}

#[test]
fn macro_knob_rejects_duplicate_and_over_limit_bindings() -> Result<(), MacroSpecError> {
    let mut macro_knob = MacroKnobSpec::new(2, "混响空间".to_string(), 2)?;
    let b1 = MacroTargetBinding::new(
        1,
        "fx.reverb.mix".to_string(),
        build_range(0.0, 1.0, MappingPolarity::Normal, 1.0)?,
        true,
        None,
    )?;
    let dup_id = MacroTargetBinding::new(
        1,
        "fx.reverb.decay".to_string(),
        build_range(0.2, 6.0, MappingPolarity::Normal, 1.0)?,
        true,
        None,
    )?;
    let dup_param = MacroTargetBinding::new(
        2,
        "fx.reverb.mix".to_string(),
        build_range(0.0, 1.0, MappingPolarity::Inverted, 1.0)?,
        true,
        None,
    )?;
    let b2 = MacroTargetBinding::new(
        2,
        "fx.reverb.decay".to_string(),
        build_range(0.2, 6.0, MappingPolarity::Normal, 1.0)?,
        true,
        None,
    )?;
    let b3 = MacroTargetBinding::new(
        3,
        "fx.reverb.predelay_ms".to_string(),
        build_range(0.0, 100.0, MappingPolarity::Normal, 1.0)?,
        true,
        None,
    )?;

    macro_knob.add_binding(b1)?;
    assert!(matches!(
        macro_knob.add_binding(dup_id),
        Err(MacroSpecError::DuplicateBindingId { binding_id: 1 })
    ));
    assert!(matches!(
        macro_knob.add_binding(dup_param),
        Err(MacroSpecError::DuplicateParamKey { .. })
    ));
    macro_knob.add_binding(b2)?;
    assert!(matches!(
        macro_knob.add_binding(b3),
        Err(MacroSpecError::TargetLimitExceeded {
            macro_id: 2,
            limit: 2
        })
    ));
    Ok(())
}

#[test]
fn sensitivity_audit_flags_steep_curve_and_verifies_monotonicity() -> Result<(), MacroSpecError> {
    let mut macro_knob = MacroKnobSpec::new(3, "动态曲线".to_string(), 4)?;
    let steep = MacroTargetBinding::new(
        1,
        "fx.eq.high_gain_db".to_string(),
        build_range(-12.0, 12.0, MappingPolarity::Normal, 0.25)?,
        true,
        Some(0.0),
    )?;
    let smooth = MacroTargetBinding::new(
        2,
        "fx.eq.low_cut_hz".to_string(),
        build_range(20.0, 400.0, MappingPolarity::Inverted, 1.0)?,
        true,
        None,
    )?;
    macro_knob.add_binding(steep)?;
    macro_knob.add_binding(smooth)?;

    let report = macro_knob.audit_sensitivity(3.0, 64)?;
    assert!(report.all_monotonic);
    assert_eq!(report.flagged_count, 1);
    assert!(report.findings[0].exceeded_limit);
    assert!(!report.findings[1].exceeded_limit);

    macro_knob.update_binding_curve(1, PowerCurveSpec::new(1.5)?)?;
    let report_after = macro_knob.audit_sensitivity(3.0, 64)?;
    assert!(report_after.all_monotonic);
    assert_eq!(report_after.flagged_count, 0);
    Ok(())
}

#[test]
fn bank_registry_enforces_shared_target_policy_and_summary() -> Result<(), MacroSpecError> {
    let mut strict_bank = MacroBankRegistry::new(false);
    let m1 = MacroKnobSpec::new(1, "宏一".to_string(), 4)?;
    let m2 = MacroKnobSpec::new(2, "宏二".to_string(), 4)?;
    strict_bank.register_macro(m1)?;
    strict_bank.register_macro(m2)?;

    strict_bank.assign_binding(
        1,
        MacroTargetBinding::new(
            1,
            "mixer.ch1.pan".to_string(),
            build_range(-1.0, 1.0, MappingPolarity::Normal, 1.0)?,
            true,
            Some(0.0),
        )?,
    )?;
    let conflict = strict_bank.assign_binding(
        2,
        MacroTargetBinding::new(
            2,
            "mixer.ch1.pan".to_string(),
            build_range(-1.0, 1.0, MappingPolarity::Inverted, 1.0)?,
            true,
            Some(0.0),
        )?,
    );
    assert!(matches!(
        conflict,
        Err(MacroSpecError::SharedTargetConflict {
            existing_macro_id: 1,
            new_macro_id: 2,
            ..
        })
    ));

    let mut shared_bank = MacroBankRegistry::new(true);
    shared_bank.register_macro(MacroKnobSpec::new(1, "宏一".to_string(), 4)?)?;
    shared_bank.register_macro(MacroKnobSpec::new(2, "宏二".to_string(), 4)?)?;
    shared_bank.assign_binding(
        1,
        MacroTargetBinding::new(
            1,
            "mixer.ch1.pan".to_string(),
            build_range(-1.0, 1.0, MappingPolarity::Normal, 1.0)?,
            true,
            Some(0.0),
        )?,
    )?;
    shared_bank.assign_binding(
        2,
        MacroTargetBinding::new(
            2,
            "mixer.ch1.pan".to_string(),
            build_range(-1.0, 1.0, MappingPolarity::Inverted, 1.0)?,
            false,
            Some(0.0),
        )?,
    )?;
    let summary = shared_bank.bank_summary();
    assert_eq!(summary.total_macros, 2);
    assert_eq!(summary.total_bindings, 2);
    assert_eq!(summary.enabled_bindings, 1);
    assert_eq!(summary.inverted_bindings, 1);
    assert_eq!(summary.shared_param_count, 1);
    Ok(())
}

#[test]
fn error_messages_and_boundary_guards_are_simplified_chinese() {
    let err = MacroSpecError::InvalidExponent { exponent: 15.0 };
    assert!(err.to_string().contains("幂曲线指数"));
    assert!(err.to_string().contains("合法区间"));

    let center_err = MacroTargetBinding::new(
        9,
        "synth.env.decay".to_string(),
        TargetParameterRange::new(0.0, 1.0, MappingPolarity::Normal, PowerCurveSpec::linear())
            .err()
            .map_or_else(
                || {
                    TargetParameterRange::new(
                        0.0,
                        1.0,
                        MappingPolarity::Normal,
                        PowerCurveSpec::linear(),
                    )
                },
                Err,
            )
            .ok()
            .unwrap_or(
                match TargetParameterRange::new(
                    0.0,
                    1.0,
                    MappingPolarity::Normal,
                    PowerCurveSpec::linear(),
                ) {
                    Ok(r) => r,
                    Err(_) => return,
                },
            ),
        true,
        Some(1.5),
    );
    assert!(center_err.is_err());
    if let Err(e) = center_err {
        assert!(e.to_string().contains("双极性中心点"));
    }

    let empty_err = MacroKnobSpec::new(1, "   ".to_string(), 4);
    assert!(matches!(
        empty_err,
        Err(MacroSpecError::EmptyName {
            field: "display_name"
        })
    ));
}
