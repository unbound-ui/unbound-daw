use super::*;

fn base_request(target: TargetBitDepth) -> StemBounceDitherRequest {
    StemBounceDitherRequest {
        stem_id: "stem_lead_vocal".to_string(),
        source_bit_depth: TargetBitDepth::Float32,
        target_bit_depth: target,
        sample_rate_hz: 48_000,
        channels: 2,
        requested_algorithm: None,
        requested_shaping: None,
        allow_override_double_dither: false,
        plugin_chain: Vec::new(),
        auto_black: None,
        seed: 0x1234_5678_9abc_def0,
    }
}

#[test]
fn float_export_auto_disables_and_forbids_manual_dither() {
    let req32 = base_request(TargetBitDepth::Float32);
    let decision = decide_stem_dither(&req32).ok().into_iter().next();
    assert!(decision.is_some());
    if let Some(d) = decision {
        assert!(!d.should_dither);
        assert_eq!(d.algorithm, DitherAlgorithm::Disabled);
        assert_eq!(d.shaping_curve, PsychoacousticCurve::Flat);
        assert_eq!(d.source, DitherDecisionSource::AutoDisabledFloatingPoint);
        assert!(!d.auto_black.enabled);
    }

    let mut manual_alg = base_request(TargetBitDepth::Float32);
    manual_alg.requested_algorithm = Some(DitherAlgorithm::Tpdf);
    let err = decide_stem_dither(&manual_alg).err();
    assert_eq!(
        err,
        Some(DitherSpecError::FloatExportDitherForbidden {
            target: TargetBitDepth::Float32
        })
    );

    let mut manual_shape = base_request(TargetBitDepth::Float64);
    manual_shape.requested_shaping = Some(PsychoacousticCurve::ThirdOrderMastering);
    let err2 = decide_stem_dither(&manual_shape).err();
    assert_eq!(
        err2,
        Some(DitherSpecError::FloatExportShapingForbidden {
            target: TargetBitDepth::Float64
        })
    );
}

#[test]
fn fixed_point_16_and_24_auto_enable_dither_and_shaping() {
    let req16 = base_request(TargetBitDepth::Int16);
    if let Ok(d) = decide_stem_dither(&req16) {
        assert!(d.should_dither);
        assert_eq!(d.algorithm, DitherAlgorithm::HighPassTpdf);
        assert_eq!(d.shaping_curve, PsychoacousticCurve::ThirdOrderMastering);
        assert_eq!(d.source, DitherDecisionSource::AutoEnabledFixedPoint);
        assert!(d.auto_black.enabled);
    } else {
        assert!(false);
    }

    let req24 = base_request(TargetBitDepth::Int24);
    if let Ok(d) = decide_stem_dither(&req24) {
        assert!(d.should_dither);
        assert_eq!(d.algorithm, DitherAlgorithm::Tpdf);
        assert_eq!(d.shaping_curve, PsychoacousticCurve::FirstOrderSlope);
        assert_eq!(d.source, DitherDecisionSource::AutoEnabledFixedPoint);
    } else {
        assert!(false);
    }

    let mut same_depth = base_request(TargetBitDepth::Int16);
    same_depth.source_bit_depth = TargetBitDepth::Int16;
    if let Ok(d) = decide_stem_dither(&same_depth) {
        assert!(!d.should_dither);
        assert_eq!(d.source, DitherDecisionSource::AutoDisabledNoDowncast);
    } else {
        assert!(false);
    }
}

#[test]
fn rpdf_tpdf_and_hp_tpdf_processor_statistics_and_float_passthrough() {
    let mut req = base_request(TargetBitDepth::Int16);
    req.requested_algorithm = Some(DitherAlgorithm::Tpdf);
    req.requested_shaping = Some(PsychoacousticCurve::Flat);
    req.auto_black = Some(AutoBlackConfig {
        enabled: false,
        threshold_dbfs: -120.0,
        hold_frames: 0,
        release_ramp_frames: 0,
    });

    if let Ok(decision) = decide_stem_dither(&req)
        && let Ok(mut proc_tpdf) = StemDitherProcessor::new(decision, 2, 42)
    {
        let input = [0.000_01_f64, -0.000_01_f64];
        let mut out = [0_i32; 2];
        let mut nonzero = 0_usize;
        for _ in 0..256 {
            let res = proc_tpdf.process_frame_fixed(&input, &mut out);
            assert!(res.is_ok());
            if out[0] != 0 || out[1] != 0 {
                nonzero += 1;
            }
            assert!(out[0] >= -2 && out[0] <= 2);
        }
        assert!(nonzero > 0);
        assert_eq!(proc_tpdf.stats().total_frames, 256);
        assert_eq!(proc_tpdf.stats().dithered_frames, 256);
        assert_eq!(proc_tpdf.stats().clipped_samples, 0);
    } else {
        assert!(false);
    }

    let req32 = base_request(TargetBitDepth::Float32);
    if let Ok(decision) = decide_stem_dither(&req32)
        && let Ok(mut proc_f32) = StemDitherProcessor::new(decision, 2, 7)
    {
        let input = [0.123_456_789_f64, -0.987_654_321_f64];
        let mut out = [0.0_f64; 2];
        assert!(proc_f32.process_frame_float(&input, &mut out).is_ok());
        assert_eq!(out[0], (input[0] as f32) as f64);
        assert_eq!(out[1], (input[1] as f32) as f64);
        assert_eq!(proc_f32.stats().dithered_frames, 0);
    } else {
        assert!(false);
    }
}

#[test]
fn noise_shaping_orders_and_high_sample_rate_warning() {
    assert_eq!(NoiseShapingOrder::from_u8(0), Ok(NoiseShapingOrder::None));
    assert_eq!(
        NoiseShapingOrder::from_u8(1),
        Ok(NoiseShapingOrder::FirstOrder)
    );
    assert_eq!(
        NoiseShapingOrder::from_u8(2),
        Ok(NoiseShapingOrder::SecondOrder)
    );
    assert_eq!(
        NoiseShapingOrder::from_u8(3),
        Ok(NoiseShapingOrder::ThirdOrder)
    );
    assert!(NoiseShapingOrder::from_u8(4).is_err());

    let mut req = base_request(TargetBitDepth::Int16);
    req.sample_rate_hz = 96_000;
    req.requested_shaping = Some(PsychoacousticCurve::ThirdOrderEWeighted);
    if let Ok(d) = decide_stem_dither(&req) {
        assert_eq!(d.shaping_curve.order(), NoiseShapingOrder::ThirdOrder);
        assert!(!d.warnings_zh.is_empty());
    } else {
        assert!(false);
    }
}

#[test]
fn double_dithering_detection_at_tail_mid_chain_and_bypassed() {
    let mut req = base_request(TargetBitDepth::Int16);
    req.plugin_chain = vec![
        PluginChainNode {
            slot_index: 1,
            plugin_id: "eq.pro".to_string(),
            display_name: "母带均衡".to_string(),
            bypassed: false,
            applies_dither: false,
            applies_noise_shaping: false,
            output_bit_depth: None,
        },
        PluginChainNode {
            slot_index: 2,
            plugin_id: "limiter.tail".to_string(),
            display_name: "尾端限制器".to_string(),
            bypassed: false,
            applies_dither: true,
            applies_noise_shaping: true,
            output_bit_depth: Some(TargetBitDepth::Int16),
        },
    ];

    if let Ok(d) = decide_stem_dither(&req) {
        assert!(d.double_dither_report.detected);
        assert_eq!(
            d.double_dither_report.max_severity,
            DoubleDitherSeverity::Critical
        );
        assert!(!d.should_dither);
        assert_eq!(d.source, DitherDecisionSource::SuppressedByDoubleDither);
    } else {
        assert!(false);
    }

    req.plugin_chain[1].bypassed = true;
    if let Ok(d) = decide_stem_dither(&req) {
        assert!(!d.double_dither_report.detected);
        assert_eq!(
            d.double_dither_report.max_severity,
            DoubleDitherSeverity::None
        );
        assert!(d.should_dither);
    } else {
        assert!(false);
    }

    let float_req = StemBounceDitherRequest {
        target_bit_depth: TargetBitDepth::Float32,
        plugin_chain: vec![PluginChainNode {
            slot_index: 1,
            plugin_id: "dither.fx".to_string(),
            display_name: "抖动插件".to_string(),
            bypassed: false,
            applies_dither: true,
            applies_noise_shaping: false,
            output_bit_depth: None,
        }],
        ..base_request(TargetBitDepth::Float32)
    };
    if let Ok(d) = decide_stem_dither(&float_req) {
        assert!(d.double_dither_report.detected);
        assert_eq!(
            d.double_dither_report.max_severity,
            DoubleDitherSeverity::Warning
        );
        assert!(!d.should_dither);
    } else {
        assert!(false);
    }
}

#[test]
fn auto_black_gates_silence_and_recovers_with_ramp() {
    let mut req = base_request(TargetBitDepth::Int16);
    req.requested_algorithm = Some(DitherAlgorithm::Tpdf);
    req.requested_shaping = Some(PsychoacousticCurve::SecondOrderGentle);
    req.auto_black = Some(AutoBlackConfig {
        enabled: true,
        threshold_dbfs: -96.0,
        hold_frames: 4,
        release_ramp_frames: 4,
    });

    if let Ok(decision) = decide_stem_dither(&req)
        && let Ok(mut processor) = StemDitherProcessor::new(decision, 2, 99)
    {
        let silent = [0.0_f64, 0.0_f64];
        let mut out = [0_i32; 2];
        for _ in 0..3 {
            assert!(processor.process_frame_fixed(&silent, &mut out).is_ok());
            assert!(!processor.is_auto_black_muted());
        }
        assert!(processor.process_frame_fixed(&silent, &mut out).is_ok());
        assert!(processor.is_auto_black_muted());
        assert_eq!(out, [0, 0]);
        assert_eq!(processor.stats().auto_black_muted_frames, 1);

        let loud = [0.25_f64, -0.25_f64];
        assert!(processor.process_frame_fixed(&loud, &mut out).is_ok());
        assert!(!processor.is_auto_black_muted());
        assert!(out[0] > 0 && out[1] < 0);
    } else {
        assert!(false);
    }
}

#[test]
fn batch_stem_bounce_plan_is_deterministic_and_fingerprinted() {
    let req_a = base_request(TargetBitDepth::Int16);
    let mut req_b = base_request(TargetBitDepth::Float32);
    req_b.stem_id = "stem_drum_bus".to_string();

    let plan1 = plan_batch_stem_bounce(&[req_a.clone(), req_b.clone()]);
    let plan2 = plan_batch_stem_bounce(&[req_b, req_a]);
    assert!(plan1.is_ok() && plan2.is_ok());
    if let (Ok(p1), Ok(p2)) = (plan1, plan2) {
        assert_eq!(p1.fingerprint_hex, p2.fingerprint_hex);
        assert!(p1.fingerprint_hex.starts_with("dither-tpdf-v1:"));
        assert_eq!(p1.decisions.len(), 2);
    }
}

#[test]
fn validation_errors_use_simplified_chinese_messages() {
    let mut bad = base_request(TargetBitDepth::Int16);
    bad.stem_id = "   ".to_string();
    if let Err(err) = validate_stem_request(&bad) {
        let msg = err.to_string();
        assert!(msg.contains("分轨标识"));
    } else {
        assert!(false);
    }

    bad.stem_id = "ok".to_string();
    bad.sample_rate_hz = 1_000;
    if let Err(err) = validate_stem_request(&bad) {
        assert!(err.to_string().contains("采样率无效"));
    } else {
        assert!(false);
    }

    let mut bad_ab = base_request(TargetBitDepth::Int24);
    bad_ab.auto_black = Some(AutoBlackConfig {
        enabled: true,
        threshold_dbfs: f64::NAN,
        hold_frames: 10,
        release_ramp_frames: 10,
    });
    if let Err(err) = validate_stem_request(&bad_ab) {
        assert!(err.to_string().contains("自动静音门控阈值无效"));
    } else {
        assert!(false);
    }

    assert!(plan_batch_stem_bounce(&[]).is_err());
}
