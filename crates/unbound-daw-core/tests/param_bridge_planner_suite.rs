#[path = "../src/param_bridge_planner/mod.rs"]
mod param_bridge_planner;

use param_bridge_planner::{
    BridgeConflictKind, BridgeSourceKind, BridgeTargetRef, MAX_BRIDGE_BINDINGS, MappingCurveKind,
    PARAM_BRIDGE_EXTRA_KEY, PARAM_BRIDGE_SCHEMA_VERSION, ParamBridgeBinding, ParamBridgeError,
    ParamBridgePlan, decode_bridge_plan_json, detect_bridge_conflicts, encode_bridge_plan_json,
    eval_forward_mapping, eval_inverse_mapping, validate_bridge_plan,
};
use std::collections::BTreeMap;

fn make_binding(binding_id: u32, curve: MappingCurveKind) -> ParamBridgeBinding {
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

fn make_plan(bindings: Vec<ParamBridgeBinding>) -> ParamBridgePlan {
    let mut map = BTreeMap::new();
    for binding in bindings {
        map.insert(binding.binding_id, binding);
    }
    ParamBridgePlan {
        schema_version: PARAM_BRIDGE_SCHEMA_VERSION,
        bindings: map,
    }
}

fn assert_ok<T>(result: Result<T, ParamBridgeError>) -> Option<T> {
    match result {
        Ok(value) => Some(value),
        Err(err) => {
            assert!(err.to_string().is_empty(), "意外错误: {err}");
            None
        }
    }
}

#[test]
fn contract_constants_match_spec() {
    assert_eq!(PARAM_BRIDGE_SCHEMA_VERSION, 1);
    assert_eq!(PARAM_BRIDGE_EXTRA_KEY, "param_bridge_planner_v1");
    assert_eq!(MAX_BRIDGE_BINDINGS, 512);
}

#[test]
fn linear_curve_forward_inverse_and_endpoints() {
    let mut binding = make_binding(1, MappingCurveKind::Linear);
    binding.output_min_physical = -24.0;
    binding.output_max_physical = 12.0;

    let start = eval_forward_mapping(&binding, 0.0);
    let end = eval_forward_mapping(&binding, 1.0);
    assert!(!start.clamped);
    assert!(!end.clamped);
    assert!((start.physical_value + 24.0).abs() < 1e-5);
    assert!((end.physical_value - 12.0).abs() < 1e-5);

    let mut prev = -1.0_f32;
    for i in 0..=40 {
        let x = i as f32 / 40.0;
        let fwd = eval_forward_mapping(&binding, x);
        assert!(!fwd.clamped);
        assert!(fwd.mapped_norm >= prev);
        prev = fwd.mapped_norm;
        let inv = eval_inverse_mapping(&binding, fwd.physical_value);
        assert!(!inv.clamped);
        assert!((inv.input_norm - x).abs() < 1e-4);
    }
}

#[test]
fn logarithmic_curve_monotonic_shape_and_roundtrip() {
    let high_skew = make_binding(2, MappingCurveKind::Logarithmic { skew: 2.5 });
    let low_skew = make_binding(3, MappingCurveKind::Logarithmic { skew: 0.5 });

    let high_mid = eval_forward_mapping(&high_skew, 0.5);
    let low_mid = eval_forward_mapping(&low_skew, 0.5);
    assert!(high_mid.mapped_norm > 0.5);
    assert!(low_mid.mapped_norm < 0.5);

    for binding in [&high_skew, &low_skew] {
        let mut prev = -1.0_f32;
        for i in 0..=25 {
            let x = i as f32 / 25.0;
            let fwd = eval_forward_mapping(binding, x);
            assert!(!fwd.clamped);
            assert!(fwd.mapped_norm >= prev);
            prev = fwd.mapped_norm;
            let inv = eval_inverse_mapping(binding, fwd.physical_value);
            assert!(!inv.clamped);
            assert!((inv.input_norm - x).abs() < 1e-4);
        }
    }
}

#[test]
fn exponential_curve_monotonic_shape_and_roundtrip() {
    let steep = make_binding(4, MappingCurveKind::Exponential { exponent: 3.0 });
    let gentle = make_binding(5, MappingCurveKind::Exponential { exponent: 0.4 });

    let steep_mid = eval_forward_mapping(&steep, 0.5);
    let gentle_mid = eval_forward_mapping(&gentle, 0.5);
    assert!(steep_mid.mapped_norm < 0.5);
    assert!(gentle_mid.mapped_norm > 0.5);

    for binding in [&steep, &gentle] {
        let mut prev = -1.0_f32;
        for i in 0..=25 {
            let x = i as f32 / 25.0;
            let fwd = eval_forward_mapping(binding, x);
            assert!(!fwd.clamped);
            assert!(fwd.mapped_norm >= prev);
            prev = fwd.mapped_norm;
            let inv = eval_inverse_mapping(binding, fwd.physical_value);
            assert!(!inv.clamped);
            assert!((inv.input_norm - x).abs() < 1e-4);
        }
    }
}

#[test]
fn stepped_curve_quantization_and_step_roundtrip() {
    for levels in [2_u16, 5_u16] {
        let binding = make_binding(6, MappingCurveKind::Stepped { levels });
        let max_step = f32::from(levels - 1);
        let mut prev = -1.0_f32;

        for i in 0..=40 {
            let x = i as f32 / 40.0;
            let fwd = eval_forward_mapping(&binding, x);
            assert!(!fwd.clamped);
            assert!(fwd.mapped_norm >= prev);
            prev = fwd.mapped_norm;
            let scaled = fwd.mapped_norm * max_step;
            assert!((scaled - scaled.round()).abs() < 1e-5);
        }

        for step in 0..levels {
            let x = f32::from(step) / max_step;
            let fwd = eval_forward_mapping(&binding, x);
            let inv = eval_inverse_mapping(&binding, fwd.physical_value);
            assert!(!inv.clamped);
            assert!((inv.input_norm - x).abs() < 1e-4);
        }
    }
}

#[test]
fn inverted_symmetry_across_all_curves() {
    let curves = [
        MappingCurveKind::Linear,
        MappingCurveKind::Logarithmic { skew: 2.0 },
        MappingCurveKind::Exponential { exponent: 2.5 },
        MappingCurveKind::Stepped { levels: 5 },
    ];

    for (idx, curve) in curves.into_iter().enumerate() {
        let mut normal = make_binding(10 + idx as u32, curve);
        normal.input_min_norm = 0.2;
        normal.input_max_norm = 0.8;
        normal.output_min_physical = -10.0;
        normal.output_max_physical = 30.0;

        let mut inverted = normal.clone();
        inverted.inverted = true;

        for i in 0..=8 {
            let u = i as f32 / 8.0;
            let x = 0.2 + u * 0.6;
            let x_mirror = 0.2 + (1.0 - u) * 0.6;
            let a = eval_forward_mapping(&normal, x);
            let b = eval_forward_mapping(&inverted, x_mirror);
            assert!((a.mapped_norm - b.mapped_norm).abs() < 1e-5);
            assert!((a.physical_value - b.physical_value).abs() < 1e-4);

            let inv = eval_inverse_mapping(&inverted, b.physical_value);
            assert!(!inv.clamped);
            assert!((inv.input_norm - x_mirror).abs() < 1e-4);
        }
    }
}

#[test]
fn clamping_handles_out_of_bounds_and_non_finite_values() {
    let mut binding = make_binding(20, MappingCurveKind::Linear);
    binding.input_min_norm = 0.25;
    binding.input_max_norm = 0.75;
    binding.output_min_physical = -12.0;
    binding.output_max_physical = 12.0;

    for raw in [-1.0_f32, 0.1, f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        let sample = eval_forward_mapping(&binding, raw);
        assert!(sample.clamped);
        assert!((sample.input_norm - 0.25).abs() < 1e-6);
        assert!((sample.physical_value + 12.0).abs() < 1e-5);
    }

    let high_in = eval_forward_mapping(&binding, 0.9);
    assert!(high_in.clamped);
    assert!((high_in.input_norm - 0.75).abs() < 1e-6);
    assert!((high_in.physical_value - 12.0).abs() < 1e-5);

    for phys in [-20.0_f32, f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        let sample = eval_inverse_mapping(&binding, phys);
        assert!(sample.clamped);
        assert!((sample.physical_value + 12.0).abs() < 1e-5);
        assert!((sample.input_norm - 0.25).abs() < 1e-6);
    }

    let high_out = eval_inverse_mapping(&binding, 50.0);
    assert!(high_out.clamped);
    assert!((high_out.physical_value - 12.0).abs() < 1e-5);
    assert!((high_out.input_norm - 0.75).abs() < 1e-6);
}

#[test]
fn degenerate_spans_and_invalid_curves_fallback_safely() {
    let mut flat_in = make_binding(30, MappingCurveKind::Linear);
    flat_in.input_min_norm = 0.5;
    flat_in.input_max_norm = 0.5;
    let fwd_flat = eval_forward_mapping(&flat_in, 0.5);
    assert!(fwd_flat.clamped);
    assert!(fwd_flat.physical_value.is_finite());

    let mut flat_out = make_binding(31, MappingCurveKind::Linear);
    flat_out.output_min_physical = 440.0;
    flat_out.output_max_physical = 440.0;
    let inv_flat = eval_inverse_mapping(&flat_out, 440.0);
    assert!(inv_flat.clamped);
    assert!(inv_flat.input_norm.is_finite());

    let invalid_curves = [
        MappingCurveKind::Logarithmic { skew: 0.0 },
        MappingCurveKind::Exponential { exponent: -1.0 },
        MappingCurveKind::Stepped { levels: 1 },
    ];
    for curve in invalid_curves {
        let binding = make_binding(32, curve);
        let fwd = eval_forward_mapping(&binding, 0.4);
        let inv = eval_inverse_mapping(&binding, fwd.physical_value);
        assert!((fwd.mapped_norm - 0.4).abs() < 1e-5);
        assert!((inv.input_norm - 0.4).abs() < 1e-4);
    }
}

#[test]
fn conflict_detection_covers_clean_source_target_and_order() {
    let b1 = make_binding(1, MappingCurveKind::Linear);
    let mut b2 = make_binding(2, MappingCurveKind::Linear);
    b2.source = BridgeSourceKind::MidiCc {
        channel: 0,
        controller: 7,
    };
    let mut b3 = make_binding(3, MappingCurveKind::Linear);
    b3.source = BridgeSourceKind::MidiCc {
        channel: 1,
        controller: 7,
    };
    let clean_plan = make_plan(vec![b1.clone(), b2.clone(), b3]);
    assert!(detect_bridge_conflicts(&clean_plan).is_empty());

    let mut dup_source = make_binding(4, MappingCurveKind::Linear);
    dup_source.source = b1.source;
    let mut dup_source_third = make_binding(5, MappingCurveKind::Linear);
    dup_source_third.source = b1.source;
    let mut dup_target = make_binding(6, MappingCurveKind::Linear);
    dup_target.source = BridgeSourceKind::HostModBus { bus_index: 3 };
    dup_target.target = b2.target.clone();

    let conflict_plan = make_plan(vec![dup_target, dup_source_third, b2, dup_source, b1]);
    let conflicts = detect_bridge_conflicts(&conflict_plan);
    assert_eq!(
        conflicts,
        vec![
            BridgeConflictKind::DuplicateSourceBinding {
                binding_a: 1,
                binding_b: 4,
            },
            BridgeConflictKind::DuplicateSourceBinding {
                binding_a: 1,
                binding_b: 5,
            },
            BridgeConflictKind::DuplicateTargetBinding {
                binding_a: 2,
                binding_b: 6,
            },
        ]
    );
}

#[test]
fn validate_midi_channel_and_controller_boundaries() {
    let valid_cases = [
        BridgeSourceKind::MidiCc {
            channel: 0,
            controller: 0,
        },
        BridgeSourceKind::MidiCc {
            channel: 15,
            controller: 127,
        },
        BridgeSourceKind::AutomationLane { lane_id: 99 },
        BridgeSourceKind::MacroKnob { macro_index: 255 },
        BridgeSourceKind::HostModBus { bus_index: 255 },
    ];
    for (idx, source) in valid_cases.into_iter().enumerate() {
        let mut binding = make_binding(40 + idx as u32, MappingCurveKind::Linear);
        binding.source = source;
        assert_eq!(validate_bridge_plan(&make_plan(vec![binding])), Ok(()));
    }

    for (id, channel, controller) in [(50, 16, 0), (51, 255, 64), (52, 0, 128), (53, 15, 255)] {
        let mut binding = make_binding(id, MappingCurveKind::Linear);
        binding.source = BridgeSourceKind::MidiCc {
            channel,
            controller,
        };
        assert_eq!(
            validate_bridge_plan(&make_plan(vec![binding])),
            Err(ParamBridgeError::InvalidMidiAddress { binding_id: id })
        );
    }
}

#[test]
fn validate_schema_and_binding_capacity_boundaries() {
    let empty_plan = ParamBridgePlan {
        schema_version: PARAM_BRIDGE_SCHEMA_VERSION,
        bindings: BTreeMap::new(),
    };
    assert_eq!(validate_bridge_plan(&empty_plan), Ok(()));

    for bad_version in [0_u32, 2_u32, u32::MAX] {
        let plan = ParamBridgePlan {
            schema_version: bad_version,
            bindings: BTreeMap::new(),
        };
        assert_eq!(
            validate_bridge_plan(&plan),
            Err(ParamBridgeError::UnsupportedSchema { found: bad_version })
        );
    }

    let mut exact = BTreeMap::new();
    for id in 0..MAX_BRIDGE_BINDINGS {
        let mut binding = make_binding(id as u32, MappingCurveKind::Linear);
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
    let mut extra = make_binding(extra_id, MappingCurveKind::Linear);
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

#[test]
fn validate_input_output_and_curve_parameters() {
    let bad_inputs = [
        (-0.01_f32, 0.5_f32),
        (0.5, 1.01),
        (0.5, 0.5),
        (0.8, 0.2),
        (f32::NAN, 1.0),
        (0.0, f32::INFINITY),
        (f32::NEG_INFINITY, 1.0),
    ];
    for (idx, (min_v, max_v)) in bad_inputs.into_iter().enumerate() {
        let id = 60 + idx as u32;
        let mut binding = make_binding(id, MappingCurveKind::Linear);
        binding.input_min_norm = min_v;
        binding.input_max_norm = max_v;
        assert_eq!(
            validate_bridge_plan(&make_plan(vec![binding])),
            Err(ParamBridgeError::InvalidInputRange { binding_id: id })
        );
    }

    let bad_outputs = [
        (5.0_f32, 5.0_f32),
        (10.0, -10.0),
        (f32::NAN, 10.0),
        (0.0, f32::INFINITY),
        (f32::NEG_INFINITY, 0.0),
    ];
    for (idx, (min_v, max_v)) in bad_outputs.into_iter().enumerate() {
        let id = 70 + idx as u32;
        let mut binding = make_binding(id, MappingCurveKind::Linear);
        binding.output_min_physical = min_v;
        binding.output_max_physical = max_v;
        assert_eq!(
            validate_bridge_plan(&make_plan(vec![binding])),
            Err(ParamBridgeError::InvalidOutputRange { binding_id: id })
        );
    }

    let bad_curves = [
        MappingCurveKind::Logarithmic { skew: 0.0 },
        MappingCurveKind::Logarithmic { skew: -0.5 },
        MappingCurveKind::Logarithmic { skew: f32::NAN },
        MappingCurveKind::Logarithmic {
            skew: f32::INFINITY,
        },
        MappingCurveKind::Exponential { exponent: 0.0 },
        MappingCurveKind::Exponential { exponent: -2.0 },
        MappingCurveKind::Exponential { exponent: f32::NAN },
        MappingCurveKind::Exponential {
            exponent: f32::INFINITY,
        },
        MappingCurveKind::Stepped { levels: 0 },
        MappingCurveKind::Stepped { levels: 1 },
    ];
    for (idx, curve) in bad_curves.into_iter().enumerate() {
        let id = 80 + idx as u32;
        let binding = make_binding(id, curve);
        assert_eq!(
            validate_bridge_plan(&make_plan(vec![binding])),
            Err(ParamBridgeError::InvalidCurveParam { binding_id: id })
        );
    }
}

#[test]
fn json_roundtrip_covers_all_variants_and_validates_both_directions() {
    let mut b1 = make_binding(1, MappingCurveKind::Linear);
    b1.source = BridgeSourceKind::AutomationLane { lane_id: 7 };

    let mut b2 = make_binding(2, MappingCurveKind::Logarithmic { skew: 1.75 });
    b2.source = BridgeSourceKind::MidiCc {
        channel: 15,
        controller: 127,
    };
    b2.inverted = true;

    let mut b3 = make_binding(3, MappingCurveKind::Exponential { exponent: 2.25 });
    b3.source = BridgeSourceKind::MacroKnob { macro_index: 3 };
    b3.locked = true;

    let mut b4 = make_binding(4, MappingCurveKind::Stepped { levels: 6 });
    b4.source = BridgeSourceKind::HostModBus { bus_index: 1 };
    b4.bypassed = true;

    let plan = make_plan(vec![b1, b2, b3, b4]);
    let encoded = match assert_ok(encode_bridge_plan_json(&plan)) {
        Some(text) => text,
        None => return,
    };
    let decoded = match assert_ok(decode_bridge_plan_json(&encoded)) {
        Some(value) => value,
        None => return,
    };
    assert_eq!(decoded, plan);

    let invalid_plan = ParamBridgePlan {
        schema_version: 42,
        bindings: BTreeMap::new(),
    };
    assert_eq!(
        encode_bridge_plan_json(&invalid_plan),
        Err(ParamBridgeError::UnsupportedSchema { found: 42 })
    );

    let malformed = decode_bridge_plan_json("{broken");
    assert!(matches!(malformed, Err(ParamBridgeError::CodecError { .. })));

    let invalid_schema_json = r#"{"schema_version":7,"bindings":{}}"#;
    assert_eq!(
        decode_bridge_plan_json(invalid_schema_json),
        Err(ParamBridgeError::UnsupportedSchema { found: 7 })
    );

    let invalid_midi_json = r#"{
        "schema_version": 1,
        "bindings": {
            "99": {
                "binding_id": 99,
                "source": { "MidiCc": { "channel": 16, "controller": 10 } },
                "target": { "slot_index": 0, "plugin_id": "unbound.eq", "param_id": 1 },
                "curve": "Linear",
                "input_min_norm": 0.0,
                "input_max_norm": 1.0,
                "output_min_physical": 0.0,
                "output_max_physical": 1.0,
                "inverted": false,
                "locked": false,
                "bypassed": false
            }
        }
    }"#;
    assert_eq!(
        decode_bridge_plan_json(invalid_midi_json),
        Err(ParamBridgeError::InvalidMidiAddress { binding_id: 99 })
    );
}

#[test]
fn error_display_messages_use_simplified_chinese() {
    let cases = [
        (
            ParamBridgeError::UnsupportedSchema { found: 99 },
            "schema 版本不兼容: 99",
        ),
        (
            ParamBridgeError::TooManyBindings {
                count: 513,
                limit: 512,
            },
            "绑定数量超限: 513 > 512",
        ),
        (
            ParamBridgeError::InvalidInputRange { binding_id: 7 },
            "输入范围非法: 7",
        ),
        (
            ParamBridgeError::InvalidOutputRange { binding_id: 8 },
            "输出物理范围非法: 8",
        ),
        (
            ParamBridgeError::InvalidCurveParam { binding_id: 9 },
            "曲线参数非法: 9",
        ),
        (
            ParamBridgeError::InvalidMidiAddress { binding_id: 10 },
            "MIDI 通道或控制器编号越界: 10",
        ),
        (
            ParamBridgeError::CodecError {
                message: String::from("语法错误"),
            },
            "JSON 编解码失败: 语法错误",
        ),
    ];

    for (err, want) in cases {
        assert_eq!(err.to_string(), want);
    }
}
