use super::{
    CompanderMode, CompanderStageSpec, CurvePresetKind, GammaStageSpec, RangeClampSpec,
    VelocityAnchorPoint, VelocityCurveError, VelocityCurveSpec, VelocityNoteEvent,
    VelocityRoundingMode, ZeroVelocityPolicy, build_default_preset_library, build_velocity_lut,
    compare_velocity_curves, evaluate_compander_normalized, evaluate_gamma_normalized,
    evaluate_piecewise_anchors, lookup_preset, map_note_events, map_velocity, map_velocity_batch,
    map_velocity_detailed, preset_curve_spec, quantize_normalized_to_u8, sample_curve_table,
    summarize_velocity_curve, validate_velocity_curve_spec,
};

fn base_linear_spec() -> VelocityCurveSpec {
    preset_curve_spec(CurvePresetKind::Linear)
}

#[test]
fn linear_curve_is_identity_for_all_velocities() {
    let spec = base_linear_spec();
    let lut = build_velocity_lut(&spec);
    assert!(lut.is_ok());
    if let Ok(table) = lut {
        for vel in 0_u8..=127_u8 {
            assert_eq!(table.lookup(vel), Ok(vel));
        }
    }
}

#[test]
fn soft_and_hard_gamma_move_midpoint_in_target_directions() {
    let soft = preset_curve_spec(CurvePresetKind::SoftTouch);
    let hard = preset_curve_spec(CurvePresetKind::HardAccent);
    let mid_soft = map_velocity(64, &soft);
    let mid_hard = map_velocity(64, &hard);
    assert!(mid_soft.is_ok());
    assert!(mid_hard.is_ok());
    if let (Ok(s), Ok(h)) = (mid_soft, mid_hard) {
        assert!(s > 64);
        assert!(h < 64);
    }
}

#[test]
fn gamma_invert_mirrors_response() {
    let normal = GammaStageSpec {
        gamma: 2.0,
        invert: false,
    };
    let inverted = GammaStageSpec {
        gamma: 2.0,
        invert: true,
    };
    let a = evaluate_gamma_normalized(0.5, &normal);
    let b = evaluate_gamma_normalized(0.5, &inverted);
    assert_eq!(a, Ok(0.25));
    assert_eq!(b, Ok(0.75));
}

#[test]
fn compander_compress_and_expand_behave_accurately() {
    let comp = CompanderStageSpec {
        mode: CompanderMode::Compress,
        threshold: 0.4,
        ratio: 4.0,
        knee_width: 0.0,
        makeup_gain: 1.0,
    };
    let out_comp = evaluate_compander_normalized(0.8, &comp);
    assert!(out_comp.is_ok());
    if let Ok(v) = out_comp {
        assert!((v - 0.5).abs() < 1e-9);
    }

    let exp = CompanderStageSpec {
        mode: CompanderMode::Expand,
        threshold: 0.6,
        ratio: 2.0,
        knee_width: 0.0,
        makeup_gain: 1.0,
    };
    let out_exp = evaluate_compander_normalized(0.2, &exp);
    assert!(out_exp.is_ok());
    if let Ok(v) = out_exp {
        assert!((v - 0.0).abs() < 1e-9);
    }

    let scurve = CompanderStageSpec {
        mode: CompanderMode::SymmetricalSCurve,
        threshold: 0.5,
        ratio: 2.0,
        knee_width: 0.1,
        makeup_gain: 1.0,
    };
    let out_mid = evaluate_compander_normalized(0.5, &scurve);
    assert!(out_mid.is_ok());
    if let Ok(v) = out_mid {
        assert!((v - 0.5).abs() < 1e-9);
    }
}

#[test]
fn range_clamp_and_zero_velocity_policies_work() {
    let mut spec = base_linear_spec();
    spec.range_stage = RangeClampSpec {
        input_low_gate: 10,
        input_high_gate: 110,
        output_low: 30,
        output_high: 100,
        zero_policy: ZeroVelocityPolicy::PreserveNoteOff,
    };
    assert_eq!(map_velocity(0, &spec), Ok(0));
    assert_eq!(map_velocity(5, &spec), Ok(30));
    assert_eq!(map_velocity(120, &spec), Ok(100));

    spec.range_stage.zero_policy = ZeroVelocityPolicy::ClampToOutputLow;
    assert_eq!(map_velocity(0, &spec), Ok(30));

    spec.range_stage.zero_policy = ZeroVelocityPolicy::DropToZero;
    spec.bias_offset = -127;
    assert_eq!(map_velocity(20, &spec), Ok(0));
}

#[test]
fn validation_rejects_invalid_parameters_with_chinese_errors() {
    let mut bad = base_linear_spec();
    bad.gamma_stage.gamma = 0.0;
    let err = validate_velocity_curve_spec(&bad);
    assert!(matches!(err, Err(VelocityCurveError::InvalidGamma { .. })));
    if let Err(e) = err {
        assert!(e.to_string().contains("Gamma"));
    }

    bad = base_linear_spec();
    bad.range_stage.output_low = 100;
    bad.range_stage.output_high = 50;
    let err = validate_velocity_curve_spec(&bad);
    assert!(matches!(
        err,
        Err(VelocityCurveError::InvalidRangeOrder { .. })
    ));

    bad = base_linear_spec();
    bad.bias_offset = 200;
    assert!(matches!(
        validate_velocity_curve_spec(&bad),
        Err(VelocityCurveError::InvalidBiasOffset { .. })
    ));

    assert!(matches!(
        map_velocity(128, &base_linear_spec()),
        Err(VelocityCurveError::InvalidInputVelocity { actual: 128 })
    ));
}

#[test]
fn batch_mapping_and_note_events_track_suppression() {
    let mut spec = base_linear_spec();
    spec.bias_offset = -50;
    spec.range_stage.zero_policy = ZeroVelocityPolicy::DropToZero;

    let batch = map_velocity_batch(&[0, 30, 80, 127], &spec);
    assert_eq!(batch, Ok(vec![0, 0, 30, 77]));
    assert_eq!(
        map_velocity_batch(&[], &spec),
        Err(VelocityCurveError::EmptyBatchInput)
    );

    let events = vec![
        VelocityNoteEvent {
            note_id: 1,
            velocity: 0,
            channel: 0,
        },
        VelocityNoteEvent {
            note_id: 2,
            velocity: 30,
            channel: 1,
        },
        VelocityNoteEvent {
            note_id: 3,
            velocity: 90,
            channel: 2,
        },
    ];
    let mapped = map_note_events(&events, &spec);
    assert!(mapped.is_ok());
    if let Ok(items) = mapped {
        assert!(!items[0].suppressed_to_zero);
        assert!(items[1].suppressed_to_zero);
        assert_eq!(items[2].mapped_velocity, 40);
        assert!(!items[2].suppressed_to_zero);
    }
}

#[test]
fn rounding_modes_and_detailed_delta_are_consistent() {
    assert_eq!(
        quantize_normalized_to_u8(0.5, VelocityRoundingMode::Floor),
        Ok(63)
    );
    assert_eq!(
        quantize_normalized_to_u8(0.5, VelocityRoundingMode::Ceil),
        Ok(64)
    );
    assert_eq!(
        quantize_normalized_to_u8(0.5, VelocityRoundingMode::Nearest),
        Ok(64)
    );

    let soft = preset_curve_spec(CurvePresetKind::SoftTouch);
    let detail = map_velocity_detailed(64, &soft);
    assert!(detail.is_ok());
    if let Ok(point) = detail {
        assert_eq!(point.input, 64);
        assert_eq!(point.delta, i16::from(point.output) - 64);
    }
}

#[test]
fn summary_and_curve_comparison_report_metrics() {
    let linear = base_linear_spec();
    let summary = summarize_velocity_curve(&linear);
    assert!(summary.is_ok());
    if let Ok(s) = summary {
        assert!(s.monotonic_non_decreasing);
        assert!(s.note_off_preserved);
        assert_eq!(s.min_mapped, 1);
        assert_eq!(s.max_mapped, 127);
        assert_eq!(s.active_count, 127);
        assert_eq!(s.histogram.len(), 128);
    }

    let fixed = preset_curve_spec(CurvePresetKind::FixedFull);
    let report = compare_velocity_curves(&linear, &fixed);
    assert!(report.is_ok());
    if let Ok(r) = report {
        assert_eq!(r.max_abs_diff, 126);
        assert!(r.mean_abs_diff > 0.0);
        assert!(!r.differing_velocities.is_empty());
    }
}

#[test]
fn preset_library_lookup_and_validation() {
    let lib = build_default_preset_library();
    assert_eq!(lib.presets.len(), 8);
    for spec in lib.presets.values() {
        assert_eq!(validate_velocity_curve_spec(spec), Ok(()));
    }
    assert!(lookup_preset(&lib, "鼓组冲击").is_ok());
    assert!(matches!(
        lookup_preset(&lib, "  "),
        Err(VelocityCurveError::InvalidPresetName { .. })
    ));
    assert!(matches!(
        lookup_preset(&lib, "不存在的预设"),
        Err(VelocityCurveError::PresetNotFound { .. })
    ));
}

#[test]
fn piecewise_anchors_and_sample_curve_table() {
    let anchors = vec![
        VelocityAnchorPoint {
            input_norm: 0.0,
            output_norm: 0.1,
        },
        VelocityAnchorPoint {
            input_norm: 0.5,
            output_norm: 0.8,
        },
        VelocityAnchorPoint {
            input_norm: 1.0,
            output_norm: 1.0,
        },
    ];
    let mid = evaluate_piecewise_anchors(0.25, &anchors);
    assert!(mid.is_ok());
    if let Ok(v) = mid {
        assert!((v - 0.45).abs() < 1e-9);
    }
    assert_eq!(
        evaluate_piecewise_anchors(0.5, &anchors[..1]),
        Err(VelocityCurveError::InvalidAnchorPoints)
    );

    let spec = preset_curve_spec(CurvePresetKind::DynamicExpander);
    let samples = sample_curve_table(&spec, 9);
    assert!(samples.is_ok());
    if let Ok(vals) = samples {
        assert_eq!(vals.len(), 9);
        assert!(vals[0] >= 0.0 && vals[8] <= 1.0);
    }
    assert_eq!(
        sample_curve_table(&spec, 1),
        Err(VelocityCurveError::InvalidSampleCount { actual: 1 })
    );
}
