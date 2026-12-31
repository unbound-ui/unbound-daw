use std::collections::BTreeMap;

use super::*;

fn base_spec(curve: VelocityCurveKind) -> VelocityCurveSpec {
    let mut spec = VelocityCurveSpec::default_linear();
    spec.curve = curve;
    spec
}

#[test]
fn linear_curve_preserves_endpoints_and_note_off() {
    let spec = VelocityCurveSpec::default_linear();
    let r0 = spec.remap_velocity(0, None);
    assert!(matches!(
        r0,
        Ok(VelocityRemapResult {
            output_velocity: 0,
            ..
        })
    ));
    let r64 = spec.remap_velocity(64, None);
    assert!(matches!(
        r64,
        Ok(VelocityRemapResult {
            output_velocity: 64,
            ..
        })
    ));
    let r127 = spec.remap_velocity(127, None);
    assert!(matches!(
        r127,
        Ok(VelocityRemapResult {
            output_velocity: 127,
            ..
        })
    ));
}

#[test]
fn logarithmic_boosts_and_exponential_softens_mid_velocity() {
    let log_spec = base_spec(VelocityCurveKind::Logarithmic { exponent: 2.0 });
    let exp_spec = base_spec(VelocityCurveKind::Exponential { exponent: 2.0 });
    let log_mid = log_spec.remap_velocity(64, None);
    let exp_mid = exp_spec.remap_velocity(64, None);
    let Ok(log_res) = log_mid else {
        assert!(false);
        return;
    };
    let Ok(exp_res) = exp_mid else {
        assert!(false);
        return;
    };
    assert!(log_res.output_velocity > 64);
    assert!(exp_res.output_velocity < 64);
}

#[test]
fn scurve_is_symmetric_and_monotonic() {
    let spec = base_spec(VelocityCurveKind::SCurve { steepness: 4.0 });
    let lut = spec.build_lookup_table(None);
    let Ok(table) = lut else {
        assert!(false);
        return;
    };
    assert_eq!(table[0], 0);
    assert_eq!(table[127], 127);
    assert!(table[32] < 32);
    assert!(table[95] > 95);
    for pair in table.windows(2) {
        assert!(pair[0] <= pair[1]);
    }
}

#[test]
fn fixed_curve_keeps_note_off_zero() {
    let spec = base_spec(VelocityCurveKind::Fixed { velocity: 100 });
    let r0 = spec.remap_velocity(0, None);
    let r1 = spec.remap_velocity(1, None);
    let r127 = spec.remap_velocity(127, None);
    assert!(matches!(
        r0,
        Ok(VelocityRemapResult {
            output_velocity: 0,
            ..
        })
    ));
    assert!(matches!(
        r1,
        Ok(VelocityRemapResult {
            output_velocity: 100,
            ..
        })
    ));
    assert!(matches!(
        r127,
        Ok(VelocityRemapResult {
            output_velocity: 100,
            ..
        })
    ));
}

#[test]
fn compress_curve_reduces_peaks_above_threshold() {
    let spec = base_spec(VelocityCurveKind::Compress {
        threshold: 0.5,
        ratio: 4.0,
        makeup_offset: 0.0,
    });
    let low = spec.remap_velocity(40, None);
    let high = spec.remap_velocity(127, None);
    let Ok(low_res) = low else {
        assert!(false);
        return;
    };
    let Ok(high_res) = high else {
        assert!(false);
        return;
    };
    assert_eq!(low_res.output_velocity, 40);
    assert!(high_res.output_velocity < 90);
}

#[test]
fn ghost_note_clamp_modes_work_as_specified() {
    let mut floor_spec = VelocityCurveSpec::default_linear();
    floor_spec.ghost_clamp = GhostNoteClamp {
        threshold: 30,
        mode: GhostNoteMode::Floor { min_velocity: 36 },
    };
    let floor_res = floor_spec.remap_velocity(20, None);
    assert!(matches!(
        floor_res,
        Ok(VelocityRemapResult {
            output_velocity: 36,
            ghost_clamped: true,
            ..
        })
    ));

    let mut mute_spec = VelocityCurveSpec::default_linear();
    mute_spec.ghost_clamp = GhostNoteClamp {
        threshold: 25,
        mode: GhostNoteMode::Mute,
    };
    let mute_res = mute_spec.remap_velocity(18, None);
    assert!(matches!(
        mute_res,
        Ok(VelocityRemapResult {
            output_velocity: 0,
            ghost_clamped: true,
            ..
        })
    ));

    let mut cap_spec = VelocityCurveSpec::default_linear();
    cap_spec.global_offset = 40;
    cap_spec.ghost_clamp = GhostNoteClamp {
        threshold: 30,
        mode: GhostNoteMode::Cap { max_velocity: 28 },
    };
    let cap_res = cap_spec.remap_velocity(20, None);
    assert!(matches!(
        cap_res,
        Ok(VelocityRemapResult {
            output_velocity: 28,
            ghost_clamped: true,
            ..
        })
    ));
}

#[test]
fn per_note_scaling_and_batch_remap() {
    let mut note_scales = BTreeMap::new();
    note_scales.insert("snare".to_owned(), 1.5);
    note_scales.insert("hat".to_owned(), 0.5);
    let mut spec = VelocityCurveSpec::default_linear();
    spec.note_scales = note_scales;

    let batch = [
        VelocityRemapInput {
            note_id: "snare".to_owned(),
            velocity: 60,
        },
        VelocityRemapInput {
            note_id: "hat".to_owned(),
            velocity: 80,
        },
        VelocityRemapInput {
            note_id: "kick".to_owned(),
            velocity: 100,
        },
    ];
    let results = spec.remap_batch(&batch);
    let Ok(items) = results else {
        assert!(false);
        return;
    };
    assert_eq!(items.len(), 3);
    assert_eq!(items[0].output_velocity, 90);
    assert_eq!(items[1].output_velocity, 40);
    assert_eq!(items[2].output_velocity, 100);
}

#[test]
fn deterministic_json_round_trip_for_all_variants() {
    let mut scales = BTreeMap::new();
    scales.insert("z_note".to_owned(), 1.25);
    scales.insert("a_note".to_owned(), 0.75);

    let variants = [
        (VelocityCurveKind::Linear, GhostNoteMode::PassThrough),
        (
            VelocityCurveKind::Logarithmic { exponent: 2.5 },
            GhostNoteMode::Floor { min_velocity: 24 },
        ),
        (
            VelocityCurveKind::Exponential { exponent: 1.8 },
            GhostNoteMode::Mute,
        ),
        (
            VelocityCurveKind::SCurve { steepness: 3.0 },
            GhostNoteMode::Cap { max_velocity: 32 },
        ),
        (
            VelocityCurveKind::Fixed { velocity: 96 },
            GhostNoteMode::PassThrough,
        ),
        (
            VelocityCurveKind::Compress {
                threshold: 0.6,
                ratio: 3.5,
                makeup_offset: 0.1,
            },
            GhostNoteMode::Floor { min_velocity: 16 },
        ),
    ];

    for (idx, (curve, mode)) in variants.into_iter().enumerate() {
        let spec = VelocityCurveSpec {
            schema_version: MIDI_VELOCITY_CURVE_SCHEMA_VERSION_V1,
            name: format!("预设曲线 \"{idx}\""),
            curve,
            input_min: 5,
            input_max: 125,
            output_min: 10,
            output_max: 122,
            ghost_clamp: GhostNoteClamp {
                threshold: 28,
                mode,
            },
            global_scale: 1.05,
            global_offset: -2,
            note_scales: scales.clone(),
        };
        let encoded_a = spec.to_json_canonical();
        let Ok(json_a) = encoded_a else {
            assert!(false);
            return;
        };
        let pos_a = json_a.find("a_note");
        let pos_z = json_a.find("z_note");
        assert!(pos_a < pos_z);
        let decoded = VelocityCurveSpec::from_json(&json_a);
        let Ok(parsed) = decoded else {
            assert!(false);
            return;
        };
        assert_eq!(parsed, spec);
        let encoded_b = parsed.to_json_canonical();
        assert_eq!(encoded_b, Ok(json_a));
    }
}

#[test]
fn validation_and_json_errors_use_simplified_chinese() {
    let mut bad_version = VelocityCurveSpec::default_linear();
    bad_version.schema_version = 99;
    let err = bad_version.validate();
    assert!(matches!(
        err,
        Err(VelocityCurveError::UnsupportedSchemaVersion { version: 99 })
    ));
    if let Err(e) = err {
        assert!(e.to_string().contains("不支持的力度曲线规范版本"));
    }

    let mut bad_nan = VelocityCurveSpec::default_linear();
    bad_nan.global_scale = f64::NAN;
    let err_nan = bad_nan.validate();
    assert!(matches!(
        err_nan,
        Err(VelocityCurveError::NonFiniteParameter {
            field: "global_scale"
        })
    ));
    if let Err(e) = err_nan {
        assert!(e.to_string().contains("必须为有限数值"));
    }

    let mut bad_range = VelocityCurveSpec::default_linear();
    bad_range.input_min = 100;
    bad_range.input_max = 50;
    let err_range = bad_range.validate();
    assert!(matches!(
        err_range,
        Err(VelocityCurveError::InvalidClampRange { .. })
    ));

    let err_json = VelocityCurveSpec::from_json("{\"schema_version\":1,\"unknown\":2}");
    assert!(matches!(
        err_json,
        Err(VelocityCurveError::UnknownField { .. })
    ));
    if let Err(e) = err_json {
        assert!(e.to_string().contains("未知字段"));
    }

    let err_dup = VelocityCurveSpec::from_json("{\"schema_version\":1,\"schema_version\":1}");
    assert!(matches!(
        err_dup,
        Err(VelocityCurveError::DuplicateField { .. })
    ));
    if let Err(e) = err_dup {
        assert!(e.to_string().contains("重复字段"));
    }
}
