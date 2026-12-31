use super::arbitrator::{arbitrate_param, detect_binding_conflicts, resolve_conflict};
use super::curve::{
    inverse_shape_curve, map_norm_to_output, map_norm_to_physical, map_output_to_f32,
    map_physical_to_norm, shape_curve, validate_curve, validate_param_range,
};
use super::graph::{
    detect_macro_cycles, validate_macro_dependency_graph, validate_macro_slot_capacity,
};
use super::types::{
    ArbitrationInput, ConflictResolutionOption, MAX_BINDINGS_PER_MACRO, MacroDependencyEdge,
    MacroNodeId, ModulationOffset, ParamConflictKind, ParamSourceKind, ParamTargetId,
    PhysicalDomainMode, PhysicalValueRange, SourcePriority, UnifiedCurveKind, UnifiedParamBinding,
    UnifiedParamMapError, UnifiedParamRange,
};
use std::collections::BTreeMap;

fn make_binding(
    binding_id: u32,
    source: ParamSourceKind,
    target: ParamTargetId,
) -> UnifiedParamBinding {
    UnifiedParamBinding {
        binding_id,
        source,
        target,
        curve: UnifiedCurveKind::Linear,
        range: UnifiedParamRange {
            norm_start: 0.0,
            norm_end: 1.0,
            clamp_min: 0.0,
            clamp_max: 1.0,
            physical: None,
        },
        enabled: true,
        locked: false,
    }
}

#[test]
fn all_six_curves_endpoints_and_roundtrip() {
    let curves = [
        UnifiedCurveKind::Linear,
        UnifiedCurveKind::Logarithmic { skew: 9.0 },
        UnifiedCurveKind::Exponential { tension: 2.2 },
        UnifiedCurveKind::SCurve { steepness: 8.0 },
        UnifiedCurveKind::Bipolar { center: 0.35 },
    ];

    for curve in curves {
        assert_eq!(validate_curve(curve), Ok(()));
        assert!((shape_curve(0.0, curve) - 0.0).abs() < 1e-6);
        assert!((shape_curve(1.0, curve) - 1.0).abs() < 1e-6);

        let sample_u = 0.63;
        let shaped = shape_curve(sample_u, curve);
        let recovered = inverse_shape_curve(shaped, curve);
        assert!(
            (recovered - sample_u).abs() < 1e-4,
            "curve={curve:?} shaped={shaped} recovered={recovered}"
        );
    }

    let stepped = UnifiedCurveKind::Stepped { levels: 5 };
    assert_eq!(validate_curve(stepped), Ok(()));
    assert!((shape_curve(0.0, stepped) - 0.0).abs() < 1e-9);
    assert!((shape_curve(0.24, stepped) - 0.25).abs() < 1e-9);
    assert!((shape_curve(1.0, stepped) - 1.0).abs() < 1e-9);
}

#[test]
fn reverse_sweep_and_physical_frequency_roundtrip() {
    let range = UnifiedParamRange {
        norm_start: 1.0,
        norm_end: 0.0,
        clamp_min: 0.0,
        clamp_max: 1.0,
        physical: Some(PhysicalValueRange {
            min: 20.0,
            max: 20000.0,
            mode: PhysicalDomainMode::LogarithmicFrequency,
        }),
    };
    assert_eq!(validate_param_range(&range), Ok(()));

    let (out_start, _) = map_norm_to_output(0.0, UnifiedCurveKind::Linear, &range);
    let (out_end, _) = map_norm_to_output(1.0, UnifiedCurveKind::Linear, &range);
    assert!((out_start - 1.0).abs() < 1e-9);
    assert!((out_end - 0.0).abs() < 1e-9);

    let phys_mid = map_norm_to_physical(0.5, UnifiedCurveKind::Linear, &range);
    assert!(phys_mid.is_some());
    if let Some((freq, clamped)) = phys_mid {
        assert!(!clamped);
        assert!((freq - (20.0_f64 * 20000.0_f64).sqrt()).abs() < 1e-6);
        let recovered_norm = map_physical_to_norm(freq, &range);
        assert!(recovered_norm.is_some());
        if let Some(norm) = recovered_norm {
            assert!((norm - 0.5).abs() < 1e-9);
        }
    }
}

#[test]
fn non_finite_and_subnormal_values_are_sanitized() {
    let range = UnifiedParamRange {
        norm_start: 0.0,
        norm_end: 1.0,
        clamp_min: 0.0,
        clamp_max: 1.0,
        physical: None,
    };

    for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, 1e-40, -1e-40] {
        let shaped = shape_curve(bad, UnifiedCurveKind::Exponential { tension: 2.0 });
        assert!(shaped.is_finite());
        assert!((0.0..=1.0).contains(&shaped));
        let (mapped, _) = map_norm_to_output(bad, UnifiedCurveKind::Linear, &range);
        assert!(mapped.is_finite());
        assert!((0.0..=1.0).contains(&mapped));
        let out_f32 = map_output_to_f32(bad);
        assert!(out_f32.is_finite());
        assert_eq!(out_f32, 0.0_f32);
    }

    let outcome = arbitrate_param(&ArbitrationInput {
        static_value: f64::NAN,
        macro_value: Some(1e-40),
        automation_value: None,
        trim_offset: f64::INFINITY,
        override_active: false,
        manual_smoothed: f64::NEG_INFINITY,
        min_val: 0.0,
        max_val: 1.0,
        modulations: vec![ModulationOffset {
            source_id: 1,
            depth: f64::NAN,
            value: 1.0,
            span: 1.0,
        }],
    });
    assert!(outcome.final_value.is_finite());
    assert!(outcome.sanitized_non_finite);
    assert!((0.0..=1.0).contains(&outcome.final_value));
}

#[test]
fn priority_arbitration_order_and_modulation_clamp() {
    let base_mods = vec![ModulationOffset {
        source_id: 7,
        depth: 0.5,
        value: 0.4,
        span: 1.0,
    }];

    let r_static = arbitrate_param(&ArbitrationInput {
        static_value: 0.2,
        macro_value: None,
        automation_value: None,
        trim_offset: 0.0,
        override_active: false,
        manual_smoothed: 0.9,
        min_val: 0.0,
        max_val: 1.0,
        modulations: base_mods.clone(),
    });
    assert_eq!(r_static.winning_priority, SourcePriority::StaticBase);
    assert!((r_static.final_value - 0.4).abs() < 1e-9);

    let r_macro = arbitrate_param(&ArbitrationInput {
        static_value: 0.2,
        macro_value: Some(0.35),
        automation_value: None,
        trim_offset: 0.0,
        override_active: false,
        manual_smoothed: 0.9,
        min_val: 0.0,
        max_val: 1.0,
        modulations: base_mods.clone(),
    });
    assert_eq!(r_macro.winning_priority, SourcePriority::MacroMapped);
    assert!((r_macro.final_value - 0.55).abs() < 1e-9);

    let r_auto = arbitrate_param(&ArbitrationInput {
        static_value: 0.2,
        macro_value: Some(0.35),
        automation_value: Some(0.5),
        trim_offset: 0.1,
        override_active: false,
        manual_smoothed: 0.9,
        min_val: 0.0,
        max_val: 1.0,
        modulations: base_mods.clone(),
    });
    assert_eq!(r_auto.winning_priority, SourcePriority::AutomationEnvelope);
    assert!((r_auto.final_value - 0.8).abs() < 1e-9);

    let r_override = arbitrate_param(&ArbitrationInput {
        static_value: 0.2,
        macro_value: Some(0.35),
        automation_value: Some(0.5),
        trim_offset: 0.1,
        override_active: true,
        manual_smoothed: 0.9,
        min_val: 0.0,
        max_val: 1.0,
        modulations: base_mods,
    });
    assert_eq!(
        r_override.winning_priority,
        SourcePriority::RealtimeOverride
    );
    assert!((r_override.final_value - 1.0).abs() < 1e-9);
    assert!(r_override.clamped);
}

#[test]
fn conflict_detection_and_resolution_options() {
    let target = ParamTargetId {
        track_id: 1,
        slot_index: 0,
        param_id: 42,
    };
    let mut bindings = BTreeMap::new();
    bindings.insert(
        1,
        make_binding(
            1,
            ParamSourceKind::MacroKnob {
                track_id: 1,
                slot_index: 0,
            },
            target,
        ),
    );
    bindings.insert(
        2,
        make_binding(
            2,
            ParamSourceKind::MacroKnob {
                track_id: 1,
                slot_index: 1,
            },
            target,
        ),
    );

    let reports = detect_binding_conflicts(&bindings);
    assert_eq!(reports.len(), 1);
    assert_eq!(
        reports[0].kind,
        ParamConflictKind::DuplicateTarget {
            binding_a: 1,
            binding_b: 2
        }
    );

    let kept = resolve_conflict(&mut bindings, 1, 2, ConflictResolutionOption::KeepLatest);
    assert_eq!(kept, Ok(Some(2)));
    assert!(detect_binding_conflicts(&bindings).is_empty());

    let removed = resolve_conflict(&mut bindings, 1, 2, ConflictResolutionOption::RemoveOlder);
    assert_eq!(removed, Ok(Some(2)));
    assert!(!bindings.contains_key(&1));
}

#[test]
fn macro_dependency_cycle_detection_and_slot_capacity() {
    let a = MacroNodeId {
        track_id: 1,
        slot_index: 0,
    };
    let b = MacroNodeId {
        track_id: 1,
        slot_index: 1,
    };
    let c = MacroNodeId {
        track_id: 2,
        slot_index: 0,
    };

    let dag_edges = [
        MacroDependencyEdge { from: a, to: b },
        MacroDependencyEdge { from: b, to: c },
    ];
    let dag_res = validate_macro_dependency_graph(&dag_edges);
    assert_eq!(dag_res, Ok(vec![a, b, c]));

    let cycle_edges = [
        MacroDependencyEdge { from: a, to: b },
        MacroDependencyEdge { from: b, to: c },
        MacroDependencyEdge { from: c, to: a },
    ];
    let cycle_res = detect_macro_cycles(&cycle_edges);
    assert!(cycle_res.has_cycle);
    assert_eq!(cycle_res.cycle_nodes, vec![a, b, c]);

    let mut overflow_bindings = BTreeMap::new();
    let mut id = 1_u32;
    while id as usize <= MAX_BINDINGS_PER_MACRO + 1 {
        overflow_bindings.insert(
            id,
            make_binding(
                id,
                ParamSourceKind::MacroKnob {
                    track_id: 1,
                    slot_index: 0,
                },
                ParamTargetId {
                    track_id: 1,
                    slot_index: 0,
                    param_id: id,
                },
            ),
        );
        id += 1;
    }
    let cap_res = validate_macro_slot_capacity(&overflow_bindings);
    assert!(matches!(
        cap_res,
        Err(UnifiedParamMapError::TooManyMacroBindings { .. })
    ));

    let mut bad_slot = BTreeMap::new();
    bad_slot.insert(
        1,
        make_binding(
            1,
            ParamSourceKind::MacroKnob {
                track_id: 1,
                slot_index: 8,
            },
            ParamTargetId {
                track_id: 1,
                slot_index: 0,
                param_id: 1,
            },
        ),
    );
    assert!(matches!(
        validate_macro_slot_capacity(&bad_slot),
        Err(UnifiedParamMapError::MacroSlotOutOfBounds { slot_index: 8 })
    ));
}
