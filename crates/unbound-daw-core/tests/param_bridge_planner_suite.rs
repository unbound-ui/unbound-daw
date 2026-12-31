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

fn approx_eq(a: f32, b: f32, eps: f32) -> bool {
    (a - b).abs() <= eps
}

#[test]
fn suite_linear_forward_inverse_and_subunit_range() {
    let mut binding = make_binding(1, MappingCurveKind::Linear);
    binding.input_min_norm = 0.25;
    binding.input_max_norm = 0.75;
    binding.output_min_physical = -24.0;
    binding.output_max_physical = 12.0;

    let mut prev_norm = -1.0_f32;
    let mut prev_phys = f32::NEG_INFINITY;
    for i in 0..=20 {
        let t = i as f32 / 20.0;
        let x = 0.25 + t * 0.5;
        let fwd = eval_forward_mapping(&binding, x);
        assert!(!fwd.clamped);
        assert!(fwd.mapped_norm >= prev_norm);
        assert!(fwd.physical_value >= prev_phys);
        assert!(approx_eq(fwd.mapped_norm, t, 1e-5));
        prev_norm = fwd.mapped_norm;
        prev_phys = fwd.physical_value;

        let inv = eval_inverse_mapping(&binding, fwd.physical_value);
        assert!(!inv.clamped);
        assert!(approx_eq(inv.input_norm, x, 1e-4));
        assert!(approx_eq(inv.mapped_norm, fwd.mapped_norm, 1e-4));
    }
}

#[test]
fn suite_logarithmic_forward_inverse_multiple_skews() {
    for (idx, skew) in [0.5_f32, 1.0, 2.5, 4.0].into_iter().enumerate() {
        let binding = make_binding(10 + idx as u32, MappingCurveKind::Logarithmic { skew });
        let mut prev = -1.0_f32;
        for i in 0..=20 {
            let x = i as f32 / 20.0;
            let fwd = eval_forward_mapping(&binding, x);
            assert!(!fwd.clamped);
            assert!(fwd.mapped_norm >= prev);
            prev = fwd.mapped_norm;
            let inv = eval_inverse_mapping(&binding, fwd.physical_value);
            assert!(!inv.clamped);
            assert!(approx_eq(inv.input_norm, x, 1e-3));
        }
        assert!(approx_eq(eval_forward_mapping(&binding, 0.0).mapped_norm, 0.0, 1e-6));
        assert!(approx_eq(eval_forward_mapping(&binding, 1.0).mapped_norm, 1.0, 1e-6));
    }
}

#[test]
fn suite_exponential_forward_inverse_multiple_exponents() {
    for (idx, exponent) in [0.5_f32, 1.0, 2.0, 3.5].into_iter().enumerate() {
        let binding = make_binding(20 + idx as u32, MappingCurveKind::Exponential { exponent });
        let mut prev = -1.0_f32;
        for i in 0..=20 {
            let x = i as f32 / 20.0;
            let fwd = eval_forward_mapping(&binding, x);
            assert!(!fwd.clamped);
            assert!(fwd.mapped_norm >= prev);
            prev = fwd.mapped_norm;
            let inv = eval_inverse_mapping(&binding, fwd.physical_value);
            assert!(!inv.clamped);
            assert!(approx_eq(inv.input_norm, x, 1e-3));
        }
        assert!(approx_eq(eval_forward_mapping(&binding, 0.0).mapped_norm, 0.0, 1e-6));
        assert!(approx_eq(eval_forward_mapping(&binding, 1.0).mapped_norm, 1.0, 1e-6));
    }
}

#[test]
fn suite_stepped_forward_inverse_quantization_and_levels() {
    for levels in [2_u16, 4, 5, 9] {
        let binding = make_binding(30 + u32::from(levels), MappingCurveKind::Stepped { levels });
        let mut prev = -1.0_f32;
        for i in 0..=40 {
            let x = i as f32 / 40.0;
            let fwd = eval_forward_mapping(&binding, x);
            assert!(!fwd.clamped);
            assert!(fwd.mapped_norm >= prev);
            prev = fwd.mapped_norm;
        }
        let denom = f32::from(levels - 1);
        for step in 0..levels {
            let x = f32::from(step) / denom;
            let fwd = eval_forward_mapping(&binding, x);
            assert!(approx_eq(fwd.mapped_norm, x, 1e-5));
            let inv = eval_inverse_mapping(&binding, fwd.physical_value);
            assert!(!inv.clamped);
            assert!(approx_eq(inv.input_norm, x, 1e-4));
        }
    }
}

#[test]
fn suite_inverted_symmetry_across_all_curves() {
    let curves = [
        MappingCurveKind::Linear,
        MappingCurveKind::Logarithmic { skew: 2.0 },
        MappingCurveKind::Exponential { exponent: 2.5 },
        MappingCurveKind::Stepped { levels: 5 },
    ];
    for (idx, curve) in curves.into_iter().enumerate() {
        let mut normal = make_binding(50 + idx as u32, curve);
        normal.output_min_physical = -10.0;
        normal.output_max_physical = 90.0;
        let mut inverted = normal.clone();
        inverted.inverted = true;

        for i in 0..=10 {
            let x = i as f32 / 10.0;
            let a = eval_forward_mapping(&normal, x);
            let b = eval_forward_mapping(&inverted, 1.0 - x);
            assert!(approx_eq(a.mapped_norm, b.mapped_norm, 1e-5));
            assert!(approx_eq(a.physical_value, b.physical_value, 1e-4));

            if !matches!(curve, MappingCurveKind::Stepped { .. }) || i % 2 == 0 {
                let inv = eval_inverse_mapping(&inverted, b.physical_value);
                assert!(approx_eq(inv.input_norm, 1.0 - x, 1e-3));
            }
        }
    }
}

#[test]
fn suite_clamping_and_non_finite_and_zero_span() {
    let mut binding = make_binding(60, MappingCurveKind::Linear);
    binding.input_min_norm = 0.2;
    binding.input_max_norm = 0.8;
    binding.output_min_physical = -12.0;
    binding.output_max_physical = 12.0;

    for raw in [-0.5_f32, 0.19, f32::NAN, f32::NEG_INFINITY, f32::INFINITY] {
        let sample = eval_forward_mapping(&binding, raw);
        assert!(sample.clamped);
        assert!(approx_eq(sample.input_norm, 0.2, 1e-6));
        assert!(approx_eq(sample.physical_value, -12.0, 1e-5));
    }

    let high = eval_forward_mapping(&binding, 0.81);
    assert!(high.clamped);
    assert!(approx_eq(high.input_norm, 0.8, 1e-6));
    assert!(approx_eq(high.physical_value, 12.0, 1e-5));

    for phys in [-50.0_f32, f32::NAN, f32::NEG_INFINITY, f32::INFINITY] {
        let sample = eval_inverse_mapping(&binding, phys);
        assert!(sample.clamped);
        assert!(approx_eq(sample.physical_value, -12.0, 1e-5));
    }

    let high_inv = eval_inverse_mapping(&binding, 50.0);
    assert!(high_inv.clamped);
    assert!(approx_eq(high_inv.physical_value, 12.0, 1e-5));

    let mut zero_in = make_binding(61, MappingCurveKind::Linear);
    zero_in.input_min_norm = 0.5;
    zero_in.input_max_norm = 0.5;
    let zero_in_fwd = eval_forward_mapping(&zero_in, 0.5);
    assert!(zero_in_fwd.clamped);
    assert!(approx_eq(zero_in_fwd.mapped_norm, 0.0, 1e-6));

    let mut zero_out = make_binding(62, MappingCurveKind::Linear);
    zero_out.output_min_physical = 440.0;
    zero_out.output_max_physical = 440.0;
    let zero_out_inv = eval_inverse_mapping(&zero_out, 440.0);
    assert!(zero_out_inv.clamped);
    assert!(approx_eq(zero_out_inv.mapped_norm, 0.0, 1e-6));
}

#[test]
fn suite_conflict_detection_clean_duplicate_and_triple() {
    let mut b1 = make_binding(1, MappingCurveKind::Linear);
    b1.source = BridgeSourceKind::AutomationLane { lane_id: 1 };
    let mut b2 = make_binding(2, MappingCurveKind::Linear);
    b2.source = BridgeSourceKind::MidiCc {
        channel: 0,
        controller: 10,
    };
    let mut b3 = make_binding(3, MappingCurveKind::Linear);
    b3.source = BridgeSourceKind::MacroKnob { macro_index: 3 };
    let mut b4 = make_binding(4, MappingCurveKind::Linear);
    b4.source = BridgeSourceKind::HostModBus { bus_index: 7 };

    assert!(detect_bridge_conflicts(&make_plan(vec![b1.clone(), b2.clone(), b3, b4])).is_empty());

    let mut dup_src = make_binding(5, MappingCurveKind::Linear);
    dup_src.source = b1.source;
    dup_src.locked = true;
    dup_src.bypassed = true;
    let src_conflicts = detect_bridge_conflicts(&make_plan(vec![b1.clone(), dup_src]));
    assert_eq!(
        src_conflicts,
        vec![BridgeConflictKind::DuplicateSourceBinding {
            binding_a: 1,
            binding_b: 5,
        }]
    );

    let mut dup_tgt = make_binding(6, MappingCurveKind::Linear);
    dup_tgt.source = BridgeSourceKind::HostModBus { bus_index: 9 };
    dup_tgt.target = b2.target.clone();
    let tgt_conflicts = detect_bridge_conflicts(&make_plan(vec![b2.clone(), dup_tgt]));
    assert_eq!(
        tgt_conflicts,
        vec![BridgeConflictKind::DuplicateTargetBinding {
            binding_a: 2,
            binding_b: 6,
        }]
    );

    let mut triple_a = make_binding(7, MappingCurveKind::Linear);
    triple_a.source = b1.source;
    triple_a.target = b1.target.clone();
    let mut triple_b = make_binding(8, MappingCurveKind::Linear);
    triple_b.source = b1.source;
    triple_b.target = b1.target.clone();
    let both_conflicts = detect_bridge_conflicts(&make_plan(vec![b1, triple_a, triple_b]));
    assert_eq!(both_conflicts.len(), 4);
    assert!(
        both_conflicts.contains(&BridgeConflictKind::DuplicateSourceBinding {
            binding_a: 1,
            binding_b: 7,
        })
    );
    assert!(
        both_conflicts.contains(&BridgeConflictKind::DuplicateTargetBinding {
            binding_a: 1,
            binding_b: 8,
        })
    );
}

#[test]
fn suite_validation_midi_ranges_curves_schema_and_limit() {
    for bad_schema in [0_u32, 2, 99, u32::MAX] {
        let plan = ParamBridgePlan {
            schema_version: bad_schema,
            bindings: BTreeMap::new(),
        };
        assert_eq!(
            validate_bridge_plan(&plan),
            Err(ParamBridgeError::UnsupportedSchema { found: bad_schema })
        );
    }

    for (id, channel, controller) in [(10, 16_u8, 0_u8), (11, 255, 7), (12, 0, 128), (13, 15, 255)]
    {
        let mut b = make_binding(id, MappingCurveKind::Linear);
        b.source = BridgeSourceKind::MidiCc {
            channel,
            controller,
        };
        assert_eq!(
            validate_bridge_plan(&make_plan(vec![b])),
            Err(ParamBridgeError::InvalidMidiAddress { binding_id: id })
        );
    }

    for (id, channel, controller) in [(14, 0_u8, 0_u8), (15, 15, 127)] {
        let mut b = make_binding(id, MappingCurveKind::Linear);
        b.source = BridgeSourceKind::MidiCc {
            channel,
            controller,
        };
        assert_eq!(validate_bridge_plan(&make_plan(vec![b])), Ok(()));
    }

    let bad_inputs = [
        (20, -0.01_f32, 1.0_f32),
        (21, 0.0, 1.01),
        (22, 0.5, 0.5),
        (23, 0.8, 0.2),
        (24, f32::NAN, 1.0),
        (25, 0.0, f32::INFINITY),
    ];
    for (id, min_v, max_v) in bad_inputs {
        let mut b = make_binding(id, MappingCurveKind::Linear);
        b.input_min_norm = min_v;
        b.input_max_norm = max_v;
        assert_eq!(
            validate_bridge_plan(&make_plan(vec![b])),
            Err(ParamBridgeError::InvalidInputRange { binding_id: id })
        );
    }

    let bad_outputs = [
        (30, 5.0_f32, 5.0_f32),
        (31, 10.0, -10.0),
        (32, f32::NAN, 10.0),
        (33, 0.0, f32::INFINITY),
        (34, f32::NEG_INFINITY, 0.0),
    ];
    for (id, min_v, max_v) in bad_outputs {
        let mut b = make_binding(id, MappingCurveKind::Linear);
        b.output_min_physical = min_v;
        b.output_max_physical = max_v;
        assert_eq!(
            validate_bridge_plan(&make_plan(vec![b])),
            Err(ParamBridgeError::InvalidOutputRange { binding_id: id })
        );
    }

    let bad_curves = [
        (40, MappingCurveKind::Logarithmic { skew: 0.0 }),
        (41, MappingCurveKind::Logarithmic { skew: -2.0 }),
        (42, MappingCurveKind::Logarithmic { skew: f32::NAN }),
        (43, MappingCurveKind::Logarithmic { skew: f32::INFINITY }),
        (44, MappingCurveKind::Exponential { exponent: 0.0 }),
        (45, MappingCurveKind::Exponential { exponent: -0.5 }),
        (46, MappingCurveKind::Exponential { exponent: f32::NAN }),
        (47, MappingCurveKind::Exponential { exponent: f32::INFINITY }),
        (48, MappingCurveKind::Stepped { levels: 0 }),
        (49, MappingCurveKind::Stepped { levels: 1 }),
    ];
    for (id, curve) in bad_curves {
        let b = make_binding(id, curve);
        assert_eq!(
            validate_bridge_plan(&make_plan(vec![b])),
            Err(ParamBridgeError::InvalidCurveParam { binding_id: id })
        );
    }

    let mut exact = BTreeMap::new();
    for id in 0..MAX_BRIDGE_BINDINGS {
        let mut b = make_binding(id as u32, MappingCurveKind::Linear);
        b.source = BridgeSourceKind::AutomationLane { lane_id: id as u32 };
        exact.insert(id as u32, b);
    }
    let ok_plan = ParamBridgePlan {
        schema_version: PARAM_BRIDGE_SCHEMA_VERSION,
        bindings: exact.clone(),
    };
    assert_eq!(validate_bridge_plan(&ok_plan), Ok(()));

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
fn suite_json_roundtrip_all_variants_and_rejection() -> Result<(), String> {
    assert_eq!(PARAM_BRIDGE_SCHEMA_VERSION, 1);
    assert_eq!(PARAM_BRIDGE_EXTRA_KEY, "param_bridge_planner_v1");

    let mut b1 = make_binding(1, MappingCurveKind::Linear);
    b1.source = BridgeSourceKind::AutomationLane { lane_id: 12 };

    let mut b2 = make_binding(2, MappingCurveKind::Logarithmic { skew: 1.75 });
    b2.source = BridgeSourceKind::MidiCc {
        channel: 3,
        controller: 74,
    };
    b2.inverted = true;

    let mut b3 = make_binding(3, MappingCurveKind::Exponential { exponent: 2.25 });
    b3.source = BridgeSourceKind::MacroKnob { macro_index: 5 };
    b3.locked = true;

    let mut b4 = make_binding(4, MappingCurveKind::Stepped { levels: 6 });
    b4.source = BridgeSourceKind::HostModBus { bus_index: 2 };
    b4.bypassed = true;

    let plan = make_plan(vec![b1, b2, b3, b4]);
    let encoded = encode_bridge_plan_json(&plan).map_err(|err| err.to_string())?;
    let decoded = decode_bridge_plan_json(&encoded).map_err(|err| err.to_string())?;
    assert_eq!(decoded, plan);

    let mut invalid_plan = plan;
    invalid_plan.schema_version = 7;
    assert_eq!(
        encode_bridge_plan_json(&invalid_plan),
        Err(ParamBridgeError::UnsupportedSchema { found: 7 })
    );

    let bad_schema_json = encoded.replace("\"schema_version\": 1", "\"schema_version\": 9");
    assert_eq!(
        decode_bridge_plan_json(&bad_schema_json),
        Err(ParamBridgeError::UnsupportedSchema { found: 9 })
    );

    let bad_syntax = decode_bridge_plan_json("{broken");
    assert!(matches!(bad_syntax, Err(ParamBridgeError::CodecError { .. })));

    Ok(())
}

#[test]
fn suite_simplified_chinese_error_messages() {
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
            ParamBridgeError::InvalidInputRange { binding_id: 20 },
            "输入范围非法: 20",
        ),
        (
            ParamBridgeError::InvalidOutputRange { binding_id: 30 },
            "输出物理范围非法: 30",
        ),
        (
            ParamBridgeError::InvalidCurveParam { binding_id: 40 },
            "曲线参数非法: 40",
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
    for (err, want_text) in cases {
        assert_eq!(err.to_string(), want_text);
    }
}
