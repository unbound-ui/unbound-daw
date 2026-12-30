use super::{
    BridgeConflictKind, BridgeSourceKind, BridgeTargetRef, MAX_BRIDGE_BINDINGS, MappingCurveKind,
    PARAM_BRIDGE_EXTRA_KEY, PARAM_BRIDGE_SCHEMA_VERSION, ParamBridgeBinding, ParamBridgeError,
    ParamBridgePlan, decode_bridge_plan_json, detect_bridge_conflicts, encode_bridge_plan_json,
    eval_forward_mapping, eval_inverse_mapping, validate_bridge_plan,
};
use std::collections::BTreeMap;

fn sample_binding(binding_id: u32, curve: MappingCurveKind) -> ParamBridgeBinding {
    ParamBridgeBinding {
        binding_id,
        source: BridgeSourceKind::MacroKnob { macro_index: 0 },
        target: BridgeTargetRef {
            slot_index: 0,
            plugin_id: String::from("unbound.eq"),
            param_id: binding_id,
        },
        curve,
        input_min_norm: 0.0,
        input_max_norm: 1.0,
        output_min_physical: 20.0,
        output_max_physical: 20_000.0,
        inverted: false,
        locked: false,
        bypassed: false,
    }
}

fn plan_with(bindings: Vec<ParamBridgeBinding>) -> ParamBridgePlan {
    let mut map = BTreeMap::new();
    for binding in bindings {
        map.insert(binding.binding_id, binding);
    }
    ParamBridgePlan {
        schema_version: PARAM_BRIDGE_SCHEMA_VERSION,
        bindings: map,
    }
}

#[test]
fn linear_curve_monotonic_and_roundtrip() {
    let binding = sample_binding(1, MappingCurveKind::Linear);
    let mut prev = -1.0_f32;
    for i in 0..=20 {
        let x = i as f32 / 20.0;
        let fwd = eval_forward_mapping(&binding, x);
        assert!(!fwd.clamped);
        assert!(fwd.mapped_norm >= prev);
        prev = fwd.mapped_norm;
        let inv = eval_inverse_mapping(&binding, fwd.physical_value);
        assert!((inv.input_norm - x).abs() < 1e-4);
    }
}

#[test]
fn logarithmic_curve_monotonic_and_roundtrip() {
    let binding = sample_binding(2, MappingCurveKind::Logarithmic { skew: 2.5 });
    let mut prev = -1.0_f32;
    for i in 0..=20 {
        let x = i as f32 / 20.0;
        let fwd = eval_forward_mapping(&binding, x);
        assert!(!fwd.clamped);
        assert!(fwd.mapped_norm >= prev);
        prev = fwd.mapped_norm;
        let inv = eval_inverse_mapping(&binding, fwd.physical_value);
        assert!((inv.input_norm - x).abs() < 1e-4);
    }
}

#[test]
fn exponential_curve_monotonic_and_roundtrip() {
    let binding = sample_binding(3, MappingCurveKind::Exponential { exponent: 3.0 });
    let mut prev = -1.0_f32;
    for i in 0..=20 {
        let x = i as f32 / 20.0;
        let fwd = eval_forward_mapping(&binding, x);
        assert!(!fwd.clamped);
        assert!(fwd.mapped_norm >= prev);
        prev = fwd.mapped_norm;
        let inv = eval_inverse_mapping(&binding, fwd.physical_value);
        assert!((inv.input_norm - x).abs() < 1e-4);
    }
}

#[test]
fn stepped_curve_monotonic_and_step_roundtrip() {
    let binding = sample_binding(4, MappingCurveKind::Stepped { levels: 5 });
    let mut prev = -1.0_f32;
    for i in 0..=20 {
        let x = i as f32 / 20.0;
        let fwd = eval_forward_mapping(&binding, x);
        assert!(!fwd.clamped);
        assert!(fwd.mapped_norm >= prev);
        prev = fwd.mapped_norm;
    }
    for step in 0..5 {
        let x = step as f32 / 4.0;
        let fwd = eval_forward_mapping(&binding, x);
        let inv = eval_inverse_mapping(&binding, fwd.physical_value);
        assert!((inv.input_norm - x).abs() < 1e-4);
    }
}

#[test]
fn inverted_symmetry_forward_and_inverse() {
    let mut normal = sample_binding(5, MappingCurveKind::Exponential { exponent: 2.0 });
    normal.output_min_physical = 0.0;
    normal.output_max_physical = 100.0;
    let mut inverted = normal.clone();
    inverted.inverted = true;

    for i in 0..=10 {
        let x = i as f32 / 10.0;
        let a = eval_forward_mapping(&normal, x);
        let b = eval_forward_mapping(&inverted, 1.0 - x);
        assert!((a.mapped_norm - b.mapped_norm).abs() < 1e-5);
        assert!((a.physical_value - b.physical_value).abs() < 1e-4);

        let inv = eval_inverse_mapping(&inverted, b.physical_value);
        assert!((inv.input_norm - (1.0 - x)).abs() < 1e-4);
    }
}

#[test]
fn out_of_bounds_and_non_finite_trigger_clamped() {
    let mut binding = sample_binding(6, MappingCurveKind::Linear);
    binding.input_min_norm = 0.2;
    binding.input_max_norm = 0.8;
    binding.output_min_physical = -12.0;
    binding.output_max_physical = 12.0;

    let low = eval_forward_mapping(&binding, 0.05);
    assert!(low.clamped);
    assert!((low.input_norm - 0.2).abs() < 1e-6);
    assert!((low.physical_value + 12.0).abs() < 1e-5);

    let high = eval_forward_mapping(&binding, 1.5);
    assert!(high.clamped);
    assert!((high.input_norm - 0.8).abs() < 1e-6);
    assert!((high.physical_value - 12.0).abs() < 1e-5);

    let nan_in = eval_forward_mapping(&binding, f32::NAN);
    assert!(nan_in.clamped);
    assert!((nan_in.input_norm - 0.2).abs() < 1e-6);

    let inf_out = eval_inverse_mapping(&binding, f32::INFINITY);
    assert!(inf_out.clamped);
    assert!((inf_out.physical_value + 12.0).abs() < 1e-5);

    let high_out = eval_inverse_mapping(&binding, 99.0);
    assert!(high_out.clamped);
    assert!((high_out.physical_value - 12.0).abs() < 1e-5);
}

#[test]
fn detect_duplicate_source_and_target_conflicts() {
    let b1 = sample_binding(1, MappingCurveKind::Linear);
    let mut b2 = sample_binding(2, MappingCurveKind::Linear);
    b2.source = b1.source;
    b2.target = b1.target.clone();

    let plan = plan_with(vec![b1, b2]);
    let conflicts = detect_bridge_conflicts(&plan);
    assert_eq!(conflicts.len(), 2);
    assert!(
        conflicts.contains(&BridgeConflictKind::DuplicateSourceBinding {
            binding_a: 1,
            binding_b: 2,
        })
    );
    assert!(
        conflicts.contains(&BridgeConflictKind::DuplicateTargetBinding {
            binding_a: 1,
            binding_b: 2,
        })
    );
}

#[test]
fn reject_invalid_midi_channel_and_controller() {
    let mut bad_ch = sample_binding(10, MappingCurveKind::Linear);
    bad_ch.source = BridgeSourceKind::MidiCc {
        channel: 16,
        controller: 7,
    };
    assert_eq!(
        validate_bridge_plan(&plan_with(vec![bad_ch])),
        Err(ParamBridgeError::InvalidMidiAddress { binding_id: 10 })
    );

    let mut bad_cc = sample_binding(11, MappingCurveKind::Linear);
    bad_cc.source = BridgeSourceKind::MidiCc {
        channel: 15,
        controller: 128,
    };
    assert_eq!(
        validate_bridge_plan(&plan_with(vec![bad_cc])),
        Err(ParamBridgeError::InvalidMidiAddress { binding_id: 11 })
    );

    let mut valid_midi = sample_binding(12, MappingCurveKind::Linear);
    valid_midi.source = BridgeSourceKind::MidiCc {
        channel: 15,
        controller: 127,
    };
    assert_eq!(validate_bridge_plan(&plan_with(vec![valid_midi])), Ok(()));
}

#[test]
fn reject_unsupported_schema_version() {
    let plan = ParamBridgePlan {
        schema_version: 99,
        bindings: BTreeMap::new(),
    };
    assert_eq!(
        validate_bridge_plan(&plan),
        Err(ParamBridgeError::UnsupportedSchema { found: 99 })
    );
}

#[test]
fn reject_invalid_input_range() {
    let mut inverted_in = sample_binding(20, MappingCurveKind::Linear);
    inverted_in.input_min_norm = 0.7;
    inverted_in.input_max_norm = 0.3;
    assert_eq!(
        validate_bridge_plan(&plan_with(vec![inverted_in])),
        Err(ParamBridgeError::InvalidInputRange { binding_id: 20 })
    );

    let mut above_one = sample_binding(21, MappingCurveKind::Linear);
    above_one.input_max_norm = 1.1;
    assert_eq!(
        validate_bridge_plan(&plan_with(vec![above_one])),
        Err(ParamBridgeError::InvalidInputRange { binding_id: 21 })
    );
}

#[test]
fn reject_invalid_output_range() {
    let mut equal_out = sample_binding(30, MappingCurveKind::Linear);
    equal_out.output_min_physical = 10.0;
    equal_out.output_max_physical = 10.0;
    assert_eq!(
        validate_bridge_plan(&plan_with(vec![equal_out])),
        Err(ParamBridgeError::InvalidOutputRange { binding_id: 30 })
    );

    let mut nan_out = sample_binding(31, MappingCurveKind::Linear);
    nan_out.output_max_physical = f32::NAN;
    assert_eq!(
        validate_bridge_plan(&plan_with(vec![nan_out])),
        Err(ParamBridgeError::InvalidOutputRange { binding_id: 31 })
    );
}

#[test]
fn reject_invalid_curve_params() {
    let bad_log = sample_binding(40, MappingCurveKind::Logarithmic { skew: 0.0 });
    assert_eq!(
        validate_bridge_plan(&plan_with(vec![bad_log])),
        Err(ParamBridgeError::InvalidCurveParam { binding_id: 40 })
    );

    let bad_exp = sample_binding(41, MappingCurveKind::Exponential { exponent: -1.0 });
    assert_eq!(
        validate_bridge_plan(&plan_with(vec![bad_exp])),
        Err(ParamBridgeError::InvalidCurveParam { binding_id: 41 })
    );

    let bad_step = sample_binding(42, MappingCurveKind::Stepped { levels: 1 });
    assert_eq!(
        validate_bridge_plan(&plan_with(vec![bad_step])),
        Err(ParamBridgeError::InvalidCurveParam { binding_id: 42 })
    );
}

#[test]
fn json_roundtrip_and_invalid_json_error() {
    let mut b1 = sample_binding(1, MappingCurveKind::Logarithmic { skew: 1.8 });
    b1.source = BridgeSourceKind::AutomationLane { lane_id: 4 };
    let mut b2 = sample_binding(2, MappingCurveKind::Stepped { levels: 8 });
    b2.source = BridgeSourceKind::HostModBus { bus_index: 2 };
    b2.locked = true;
    b2.bypassed = true;
    let plan = plan_with(vec![b1, b2]);

    let encoded = match encode_bridge_plan_json(&plan) {
        Ok(text) => text,
        Err(err) => {
            assert!(err.to_string().is_empty(), "编码失败: {err}");
            return;
        }
    };
    let decoded = match decode_bridge_plan_json(&encoded) {
        Ok(value) => value,
        Err(err) => {
            assert!(err.to_string().is_empty(), "解码失败: {err}");
            return;
        }
    };
    assert_eq!(decoded, plan);
    assert_eq!(PARAM_BRIDGE_EXTRA_KEY, "param_bridge_planner_v1");

    let bad = decode_bridge_plan_json("{invalid");
    assert!(matches!(bad, Err(ParamBridgeError::CodecError { .. })));
}

#[test]
fn max_bridge_bindings_boundary() {
    let mut exact = BTreeMap::new();
    for id in 0..MAX_BRIDGE_BINDINGS {
        let mut binding = sample_binding(id as u32, MappingCurveKind::Linear);
        binding.source = BridgeSourceKind::AutomationLane { lane_id: id as u32 };
        exact.insert(id as u32, binding);
    }
    let ok_plan = ParamBridgePlan {
        schema_version: PARAM_BRIDGE_SCHEMA_VERSION,
        bindings: exact.clone(),
    };
    assert_eq!(validate_bridge_plan(&ok_plan), Ok(()));
    assert!(detect_bridge_conflicts(&ok_plan).is_empty());

    let extra_id = MAX_BRIDGE_BINDINGS as u32;
    let mut extra = sample_binding(extra_id, MappingCurveKind::Linear);
    extra.source = BridgeSourceKind::AutomationLane { lane_id: extra_id };
    exact.insert(extra_id, extra);
    let over_plan = ParamBridgePlan {
        schema_version: PARAM_BRIDGE_SCHEMA_VERSION,
        bindings: exact,
    };
    assert_eq!(
        validate_bridge_plan(&over_plan),
        Err(ParamBridgeError::TooManyBindings {
            count: MAX_BRIDGE_BINDINGS + 1,
            limit: MAX_BRIDGE_BINDINGS,
        })
    );
}
