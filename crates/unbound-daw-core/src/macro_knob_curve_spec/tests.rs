use super::{
    ArbitrationInput, ArbitrationSourceKind, ConflictResolution, MAX_MACRO_SLOTS_PER_TRACK,
    MAX_STEPPED_LEVELS, MAX_TARGETS_PER_MACRO, MIN_STEPPED_LEVELS, MacroCascadeEdge,
    MacroCurveShape, MacroCurveSpecError, MacroKnobSpec, MacroTargetBinding, PhysicalRange,
    PhysicalScaleKind, apply_conflict_resolution, apply_curve_shape, clamp_norm,
    detect_macro_cascade_cycle, detect_target_binding_conflicts, evaluate_binding_inverse_norm,
    map_range_clamped, resolve_parameter_arbitration, sanitize_finite, validate_curve_shape,
    validate_track_macro_bank,
};

fn assert_close(actual: f64, target: f64, eps: f64) {
    assert!(
        (actual - target).abs() <= eps,
        "actual={actual} target={target} eps={eps}"
    );
}

#[test]
fn curve_shapes_endpoints_and_monotonicity() -> Result<(), MacroCurveSpecError> {
    let curves = [
        MacroCurveShape::Linear,
        MacroCurveShape::Logarithmic,
        MacroCurveShape::Exponential { tension: -0.75 },
        MacroCurveShape::Exponential { tension: 0.0 },
        MacroCurveShape::Exponential { tension: 0.75 },
        MacroCurveShape::SCurve,
        MacroCurveShape::Bipolar,
        MacroCurveShape::Stepped { levels: 5 },
    ];
    for curve in curves {
        assert_close(apply_curve_shape(0.0, curve)?, 0.0, 1e-12);
        assert_close(apply_curve_shape(1.0, curve)?, 1.0, 1e-12);
        let mut prev = 0.0;
        for step in 0..=20 {
            let u = f64::from(step) / 20.0;
            let y = apply_curve_shape(u, curve)?;
            assert!(y >= prev - 1e-12);
            assert!((0.0..=1.0).contains(&y));
            prev = y;
        }
    }
    Ok(())
}

#[test]
fn bipolar_and_scurve_midpoint_exact() -> Result<(), MacroCurveSpecError> {
    assert_close(
        apply_curve_shape(0.5, MacroCurveShape::Bipolar)?,
        0.5,
        1e-12,
    );
    assert_close(apply_curve_shape(0.5, MacroCurveShape::SCurve)?, 0.5, 1e-12);
    assert_close(
        apply_curve_shape(0.5, MacroCurveShape::Exponential { tension: 0.0 })?,
        0.5,
        1e-12,
    );
    Ok(())
}

#[test]
fn stepped_curve_quantizes_levels() -> Result<(), MacroCurveSpecError> {
    let curve = MacroCurveShape::Stepped { levels: 5 };
    assert_close(apply_curve_shape(0.11, curve)?, 0.0, 1e-12);
    assert_close(apply_curve_shape(0.13, curve)?, 0.25, 1e-12);
    assert_close(apply_curve_shape(0.49, curve)?, 0.5, 1e-12);
    assert_close(apply_curve_shape(0.88, curve)?, 1.0, 1e-12);
    Ok(())
}

#[test]
fn inverted_range_mapping_and_clamping() -> Result<(), MacroCurveSpecError> {
    let forward = map_range_clamped(0.25, 0.2, 0.8)?;
    assert_close(forward, 0.35, 1e-12);

    let inverted = map_range_clamped(0.25, 0.9, 0.1)?;
    assert_close(inverted, 0.7, 1e-12);

    let binding = MacroTargetBinding {
        binding_id: "b-inv".to_string(),
        target_param_key: "filter.cutoff".to_string(),
        curve: MacroCurveShape::Linear,
        range_start_norm: 0.85,
        range_end_norm: 0.15,
        physical_range: None,
        enabled: true,
    };
    assert!(binding.is_inverted());
    assert_close(binding.evaluate_norm(0.0)?, 0.85, 1e-12);
    assert_close(binding.evaluate_norm(1.0)?, 0.15, 1e-12);
    assert_close(binding.evaluate_norm(0.5)?, 0.5, 1e-12);
    Ok(())
}

#[test]
fn physical_range_linear_and_logarithmic_roundtrip() -> Result<(), MacroCurveSpecError> {
    let lin = PhysicalRange {
        min: -24.0,
        max: 12.0,
        scale: PhysicalScaleKind::Linear,
    };
    for idx in 0..=10 {
        let t = f64::from(idx) / 10.0;
        let phys = lin.from_norm(t)?;
        let back = lin.to_norm(phys)?;
        assert_close(back, t, 1e-12);
    }

    let log_freq = PhysicalRange {
        min: 20.0,
        max: 20000.0,
        scale: PhysicalScaleKind::Logarithmic,
    };
    for idx in 0..=10 {
        let t = f64::from(idx) / 10.0;
        let phys = log_freq.from_norm(t)?;
        assert!((20.0..=20000.0).contains(&phys));
        let back = log_freq.to_norm(phys)?;
        assert_close(back, t, 1e-11);
    }
    assert_close(
        log_freq.from_norm(0.5)?,
        (20.0_f64 * 20000.0_f64).sqrt(),
        1e-9,
    );
    Ok(())
}

#[test]
fn physical_range_rejects_invalid_log_bounds() {
    let bad = PhysicalRange {
        min: 0.0,
        max: 1000.0,
        scale: PhysicalScaleKind::Logarithmic,
    };
    assert!(matches!(
        bad.validate(),
        Err(MacroCurveSpecError::InvalidLogPhysicalRange { .. })
    ));

    let reversed = PhysicalRange {
        min: 10.0,
        max: 5.0,
        scale: PhysicalScaleKind::Linear,
    };
    assert!(matches!(
        reversed.validate(),
        Err(MacroCurveSpecError::InvalidPhysicalRange { .. })
    ));
}

#[test]
fn inverse_binding_roundtrip_for_continuous_curves() -> Result<(), MacroCurveSpecError> {
    let curves = [
        MacroCurveShape::Linear,
        MacroCurveShape::Logarithmic,
        MacroCurveShape::Exponential { tension: -0.5 },
        MacroCurveShape::Exponential { tension: 0.5 },
        MacroCurveShape::SCurve,
        MacroCurveShape::Bipolar,
    ];
    for curve in curves {
        let binding = MacroTargetBinding {
            binding_id: "b-rt".to_string(),
            target_param_key: "eq.gain".to_string(),
            curve,
            range_start_norm: 0.1,
            range_end_norm: 0.9,
            physical_range: None,
            enabled: true,
        };
        for step in 0..=10 {
            let u = f64::from(step) / 10.0;
            let y = binding.evaluate_norm(u)?;
            let inv = evaluate_binding_inverse_norm(y, &binding)?;
            let recovered = match inv {
                Some(v) => v,
                None => return Err(MacroCurveSpecError::EmptyIdentifier { field: "inverse" }),
            };
            assert_close(recovered, u, 1e-6);
        }
    }

    let stepped = MacroTargetBinding {
        binding_id: "b-step".to_string(),
        target_param_key: "synth.mode".to_string(),
        curve: MacroCurveShape::Stepped { levels: 4 },
        range_start_norm: 0.0,
        range_end_norm: 1.0,
        physical_range: None,
        enabled: true,
    };
    assert_eq!(evaluate_binding_inverse_norm(0.5, &stepped)?, None);
    Ok(())
}

#[test]
fn cascade_cycle_detection_accepts_dag_and_rejects_cycles() -> Result<(), MacroCurveSpecError> {
    let dag = [
        MacroCascadeEdge {
            source_macro_key: "track1.m1".to_string(),
            target_macro_key: "track2.m1".to_string(),
        },
        MacroCascadeEdge {
            source_macro_key: "track2.m1".to_string(),
            target_macro_key: "bus.master.m1".to_string(),
        },
    ];
    detect_macro_cascade_cycle(&dag)?;

    let self_loop = [MacroCascadeEdge {
        source_macro_key: "track1.m1".to_string(),
        target_macro_key: "track1.m1".to_string(),
    }];
    assert!(matches!(
        detect_macro_cascade_cycle(&self_loop),
        Err(MacroCurveSpecError::CycleDetected { .. })
    ));

    let cycle = [
        MacroCascadeEdge {
            source_macro_key: "m.a".to_string(),
            target_macro_key: "m.b".to_string(),
        },
        MacroCascadeEdge {
            source_macro_key: "m.b".to_string(),
            target_macro_key: "m.c".to_string(),
        },
        MacroCascadeEdge {
            source_macro_key: "m.c".to_string(),
            target_macro_key: "m.a".to_string(),
        },
    ];
    assert!(matches!(
        detect_macro_cascade_cycle(&cycle),
        Err(MacroCurveSpecError::CycleDetected { .. })
    ));
    Ok(())
}

#[test]
fn parameter_arbitration_priority_and_clamping() -> Result<(), MacroCurveSpecError> {
    let r_static = resolve_parameter_arbitration(&ArbitrationInput {
        static_base: 0.3,
        macro_value: None,
        automation_value: None,
        manual_override: None,
        mod_offset_sum: 0.0,
        min_val: 0.0,
        max_val: 1.0,
    })?;
    assert_eq!(r_static.winning_source, ArbitrationSourceKind::StaticBase);
    assert_close(r_static.final_value, 0.3, 1e-12);

    let r_macro = resolve_parameter_arbitration(&ArbitrationInput {
        static_base: 0.3,
        macro_value: Some(0.5),
        automation_value: None,
        manual_override: None,
        mod_offset_sum: 0.2,
        min_val: 0.0,
        max_val: 1.0,
    })?;
    assert_eq!(r_macro.winning_source, ArbitrationSourceKind::MacroKnob);
    assert_close(r_macro.final_value, 0.7, 1e-12);
    assert!(!r_macro.was_clamped);

    let r_auto = resolve_parameter_arbitration(&ArbitrationInput {
        static_base: 0.3,
        macro_value: Some(0.5),
        automation_value: Some(0.8),
        manual_override: None,
        mod_offset_sum: 0.5,
        min_val: 0.0,
        max_val: 1.0,
    })?;
    assert_eq!(r_auto.winning_source, ArbitrationSourceKind::AutomationLane);
    assert_close(r_auto.final_value, 1.0, 1e-12);
    assert!(r_auto.was_clamped);

    let r_manual = resolve_parameter_arbitration(&ArbitrationInput {
        static_base: 0.3,
        macro_value: Some(0.5),
        automation_value: Some(0.8),
        manual_override: Some(0.25),
        mod_offset_sum: -0.5,
        min_val: 0.0,
        max_val: 1.0,
    })?;
    assert_eq!(
        r_manual.winning_source,
        ArbitrationSourceKind::ManualOverride
    );
    assert_close(r_manual.final_value, 0.0, 1e-12);
    assert!(r_manual.was_clamped);
    Ok(())
}

#[test]
fn non_finite_and_subnormal_sanitization() {
    assert_close(sanitize_finite(f64::NAN, 0.4), 0.4, 1e-12);
    assert_close(sanitize_finite(f64::INFINITY, 0.2), 0.2, 1e-12);
    assert_close(sanitize_finite(f64::NEG_INFINITY, 0.2), 0.2, 1e-12);
    assert_close(sanitize_finite(1e-30, 0.5), 0.0, 1e-12);
    assert_close(clamp_norm(1.7), 1.0, 1e-12);
    assert_close(clamp_norm(-0.3), 0.0, 1e-12);
    assert_close(clamp_norm(f64::NAN), 0.0, 1e-12);
}

#[test]
fn bank_validation_limits_and_conflict_detection() -> Result<(), MacroCurveSpecError> {
    let mut bindings = Vec::new();
    for idx in 0..=MAX_TARGETS_PER_MACRO {
        bindings.push(MacroTargetBinding {
            binding_id: format!("b-{idx}"),
            target_param_key: format!("p.{idx}"),
            curve: MacroCurveShape::Linear,
            range_start_norm: 0.0,
            range_end_norm: 1.0,
            physical_range: None,
            enabled: true,
        });
    }
    let overflow_slot = MacroKnobSpec {
        slot_index: 0,
        label: "宏一".to_string(),
        value_norm: 0.5,
        bindings,
    };
    assert!(matches!(
        overflow_slot.validate(),
        Err(MacroCurveSpecError::TooManyTargets { .. })
    ));

    let bad_slot = MacroKnobSpec {
        slot_index: u8::try_from(MAX_MACRO_SLOTS_PER_TRACK)
            .map_err(|_| MacroCurveSpecError::InvalidSlotIndex { index: u8::MAX })?,
        label: "越界".to_string(),
        value_norm: 0.5,
        bindings: Vec::new(),
    };
    assert!(matches!(
        bad_slot.validate(),
        Err(MacroCurveSpecError::InvalidSlotIndex { .. })
    ));

    let slot_a = MacroKnobSpec {
        slot_index: 0,
        label: "亮度".to_string(),
        value_norm: 0.5,
        bindings: vec![MacroTargetBinding {
            binding_id: "b-a".to_string(),
            target_param_key: "filter.cutoff".to_string(),
            curve: MacroCurveShape::Linear,
            range_start_norm: 0.0,
            range_end_norm: 1.0,
            physical_range: None,
            enabled: true,
        }],
    };
    let slot_b = MacroKnobSpec {
        slot_index: 1,
        label: "音色".to_string(),
        value_norm: 0.75,
        bindings: vec![MacroTargetBinding {
            binding_id: "b-b".to_string(),
            target_param_key: "filter.cutoff".to_string(),
            curve: MacroCurveShape::Logarithmic,
            range_start_norm: 0.2,
            range_end_norm: 0.9,
            physical_range: None,
            enabled: true,
        }],
    };
    validate_track_macro_bank(&[slot_a.clone(), slot_b.clone()])?;
    let conflicts = detect_target_binding_conflicts(&[slot_a, slot_b]);
    assert_eq!(conflicts.len(), 1);
    assert_eq!(conflicts[0].target_param_key, "filter.cutoff");
    assert_eq!(
        conflicts[0].binding_ids,
        vec!["b-a".to_string(), "b-b".to_string()]
    );
    let decisions = apply_conflict_resolution(&conflicts, ConflictResolution::RemoveOld);
    assert_eq!(
        decisions.get("filter.cutoff").copied(),
        Some(ConflictResolution::RemoveOld)
    );
    Ok(())
}

#[test]
fn curve_validation_rejects_out_of_bounds_params() {
    assert!(matches!(
        validate_curve_shape(MacroCurveShape::Exponential { tension: 1.5 }),
        Err(MacroCurveSpecError::InvalidTension { .. })
    ));
    assert!(matches!(
        validate_curve_shape(MacroCurveShape::Stepped {
            levels: MIN_STEPPED_LEVELS - 1
        }),
        Err(MacroCurveSpecError::InvalidSteppedLevels { .. })
    ));
    assert!(matches!(
        validate_curve_shape(MacroCurveShape::Stepped {
            levels: MAX_STEPPED_LEVELS + 1
        }),
        Err(MacroCurveSpecError::InvalidSteppedLevels { .. })
    ));
    assert!(matches!(
        validate_curve_shape(MacroCurveShape::Exponential { tension: f64::NAN }),
        Err(MacroCurveSpecError::NonFiniteValue { .. })
    ));
}
