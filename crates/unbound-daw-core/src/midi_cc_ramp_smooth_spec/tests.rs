use super::{
    CcControlPoint, CcRampCurveKind, CcRampSmoothError, CcResampleConfig, CcResolution,
    CcSmoothingConfig, CcStreamHeader, CcThinningConfig, canonical_ppq, compile_fixed_cc_lut,
    evaluate_curve_segment, max_value_for_resolution, normalize_legacy_cc_tick, resample_cc_curve,
    sample_cc_value_at_tick, sample_fixed_cc_lut, smooth_cc_curve_one_pole, thin_cc_curve,
    validate_control_points, validate_stream_header,
};

#[test]
fn canonical_ppq_and_resolution_bounds() {
    assert_eq!(canonical_ppq(), 960);
    assert_eq!(max_value_for_resolution(CcResolution::SevenBit), 127);
    assert_eq!(max_value_for_resolution(CcResolution::FourteenBit), 16_383);
}

#[test]
fn normalize_legacy_480_to_960_exact() {
    assert_eq!(normalize_legacy_cc_tick(0, 480), Ok(0));
    assert_eq!(normalize_legacy_cc_tick(240, 480), Ok(480));
    assert_eq!(normalize_legacy_cc_tick(-120, 480), Ok(-240));
    assert_eq!(normalize_legacy_cc_tick(100, 300), Ok(320));
    assert_eq!(
        normalize_legacy_cc_tick(10, 0),
        Err(CcRampSmoothError::InvalidPpq { actual: 0 })
    );
    assert_eq!(
        normalize_legacy_cc_tick(i64::MAX, 480),
        Err(CcRampSmoothError::LegacyTickOverflow {
            raw_tick: i64::MAX,
            source_ppq: 480
        })
    );
}

#[test]
fn stream_header_validation_chinese_messages() {
    let valid = CcStreamHeader {
        channel: 0,
        controller: 74,
        resolution: CcResolution::SevenBit,
        ppq: 960,
    };
    assert!(validate_stream_header(&valid).is_ok());

    let bad_ch = CcStreamHeader {
        channel: 16,
        ..valid
    };
    let err_ch = validate_stream_header(&bad_ch).err();
    assert_eq!(
        err_ch,
        Some(CcRampSmoothError::InvalidChannel { channel: 16 })
    );
    assert!(
        err_ch
            .map(|e| e.to_string().contains("通道"))
            .unwrap_or(false)
    );

    let bad_cc = CcStreamHeader {
        controller: 128,
        ..valid
    };
    let err_cc = validate_stream_header(&bad_cc).err();
    assert_eq!(
        err_cc,
        Some(CcRampSmoothError::InvalidControllerNumber { controller: 128 })
    );
    assert!(
        err_cc
            .map(|e| e.to_string().contains("控制器"))
            .unwrap_or(false)
    );
}

#[test]
fn control_point_validation_and_duplicate_merge() {
    let pts = vec![
        CcControlPoint {
            tick: 0,
            value: 10,
            curve: CcRampCurveKind::Linear,
        },
        CcControlPoint {
            tick: 0,
            value: 64,
            curve: CcRampCurveKind::Linear,
        },
        CcControlPoint {
            tick: 480,
            value: 127,
            curve: CcRampCurveKind::SCurve,
        },
    ];
    let strict_err = validate_control_points(&pts, CcResolution::SevenBit, false).err();
    assert_eq!(
        strict_err,
        Some(CcRampSmoothError::NonMonotonicTick {
            index: 1,
            previous_tick: 0,
            current_tick: 0
        })
    );
    let merged = validate_control_points(&pts, CcResolution::SevenBit, true);
    assert!(merged.is_ok());
    let merged_vec = merged.unwrap_or_default();
    assert_eq!(merged_vec.len(), 2);
    assert_eq!(merged_vec[0].value, 64);

    let oob = vec![CcControlPoint {
        tick: 0,
        value: 200,
        curve: CcRampCurveKind::Linear,
    }];
    assert_eq!(
        validate_control_points(&oob, CcResolution::SevenBit, true),
        Err(CcRampSmoothError::ValueOutOfRange {
            index: 0,
            value: 200,
            max_value: 127
        })
    );
}

#[test]
fn curve_evaluation_modes() {
    let lin = evaluate_curve_segment(0.5, 0.0, 1.0, CcRampCurveKind::Linear).unwrap_or(-1.0);
    assert!((lin - 0.5).abs() < 1e-9);

    let hold_mid =
        evaluate_curve_segment(0.99, 0.2, 0.8, CcRampCurveKind::StepHold).unwrap_or(-1.0);
    let hold_end = evaluate_curve_segment(1.0, 0.2, 0.8, CcRampCurveKind::StepHold).unwrap_or(-1.0);
    assert!((hold_mid - 0.2).abs() < 1e-9);
    assert!((hold_end - 0.8).abs() < 1e-9);

    let scurve_q = evaluate_curve_segment(0.25, 0.0, 1.0, CcRampCurveKind::SCurve).unwrap_or(-1.0);
    assert!((scurve_q - 0.15625).abs() < 1e-9);

    let exp_val = evaluate_curve_segment(
        0.5,
        0.0,
        1.0,
        CcRampCurveKind::Exponential { curvature: 3.0 },
    )
    .unwrap_or(-1.0);
    assert!(exp_val < 0.5 && exp_val > 0.0);

    let bad_exp = evaluate_curve_segment(
        0.5,
        0.0,
        1.0,
        CcRampCurveKind::Exponential { curvature: 9.0 },
    );
    assert_eq!(
        bad_exp,
        Err(CcRampSmoothError::InvalidCurveCurvature { curvature: 9.0 })
    );
}

#[test]
fn resample_linear_and_tail_endpoint() {
    let pts = vec![
        CcControlPoint {
            tick: 0,
            value: 0,
            curve: CcRampCurveKind::Linear,
        },
        CcControlPoint {
            tick: 1000,
            value: 100,
            curve: CcRampCurveKind::Linear,
        },
    ];
    let cfg = CcResampleConfig {
        ppq: 960,
        resolution: CcResolution::SevenBit,
        step_ticks: 300,
        max_points: 16,
        merge_duplicates: true,
    };
    let curve = resample_cc_curve(&pts, &cfg);
    assert!(curve.is_ok());
    let c = curve.unwrap_or_else(|_| empty_curve_fallback());
    assert_eq!(c.points.len(), 5);
    assert_eq!(c.points[0].tick, 0);
    assert_eq!(c.points[1].tick, 300);
    assert_eq!(c.points[2].tick, 600);
    assert_eq!(c.points[3].tick, 900);
    assert_eq!(c.points[4].tick, 1000);
    assert_eq!(c.points[4].value_quantized, 100);
    assert_eq!(c.stats.monotonic_segments, 1);

    let tight_cfg = CcResampleConfig {
        max_points: 3,
        ..cfg
    };
    assert_eq!(
        resample_cc_curve(&pts, &tight_cfg),
        Err(CcRampSmoothError::OutputLimitExceeded {
            required: 5,
            max_points: 3
        })
    );
}

#[test]
fn smooth_one_pole_reduces_step_jump_and_respects_slew() {
    let pts = vec![
        CcControlPoint {
            tick: 0,
            value: 0,
            curve: CcRampCurveKind::StepHold,
        },
        CcControlPoint {
            tick: 96,
            value: 127,
            curve: CcRampCurveKind::StepHold,
        },
        CcControlPoint {
            tick: 480,
            value: 127,
            curve: CcRampCurveKind::Linear,
        },
    ];
    let raw = resample_cc_curve(
        &pts,
        &CcResampleConfig {
            ppq: 960,
            resolution: CcResolution::SevenBit,
            step_ticks: 96,
            max_points: 32,
            merge_duplicates: true,
        },
    )
    .unwrap_or_else(|_| empty_curve_fallback());
    let smoothed = smooth_cc_curve_one_pole(
        &raw,
        96,
        120_000,
        960,
        &CcSmoothingConfig {
            sample_rate_hz: 48_000,
            attack_ms: 80.0,
            release_ms: 120.0,
            max_slew_per_step: Some(0.25),
        },
        CcResolution::SevenBit,
    )
    .unwrap_or_else(|_| empty_curve_fallback());

    assert_eq!(smoothed.points.len(), raw.points.len());
    assert!(smoothed.stats.max_delta_norm <= 0.2500001);
    assert!(smoothed.points[1].value_norm < raw.points[1].value_norm);
    assert!(smoothed.points[5].value_norm > smoothed.points[1].value_norm);
}

#[test]
fn thin_cc_curve_removes_collinear_points() {
    let pts = vec![
        CcControlPoint {
            tick: 0,
            value: 0,
            curve: CcRampCurveKind::Linear,
        },
        CcControlPoint {
            tick: 960,
            value: 127,
            curve: CcRampCurveKind::Linear,
        },
    ];
    let raw = resample_cc_curve(
        &pts,
        &CcResampleConfig {
            ppq: 960,
            resolution: CcResolution::SevenBit,
            step_ticks: 60,
            max_points: 64,
            merge_duplicates: true,
        },
    )
    .unwrap_or_else(|_| empty_curve_fallback());
    let thinned = thin_cc_curve(
        &raw.points,
        &CcThinningConfig {
            epsilon: 0.001,
            keep_endpoints: true,
            max_output_points: Some(4),
        },
    )
    .unwrap_or_default();
    assert_eq!(thinned.len(), 2);
    assert_eq!(thinned[0].tick, 0);
    assert_eq!(thinned[1].tick, 960);
}

#[test]
fn random_access_and_fixed_lut_consistency() {
    let pts = vec![
        CcControlPoint {
            tick: 0,
            value: 0,
            curve: CcRampCurveKind::Linear,
        },
        CcControlPoint {
            tick: 960,
            value: 16_383,
            curve: CcRampCurveKind::Linear,
        },
    ];
    assert_eq!(
        sample_cc_value_at_tick(&pts, 480, CcResolution::FourteenBit),
        Ok(8192)
    );
    assert_eq!(
        sample_cc_value_at_tick(&pts, 2000, CcResolution::FourteenBit),
        Ok(16_383)
    );

    let lut = compile_fixed_cc_lut(&pts, CcResolution::FourteenBit).unwrap_or([0.0; 64]);
    let mid = sample_fixed_cc_lut(&lut, 0.5);
    assert!((mid - 0.5).abs() < 0.01);
    assert!((sample_fixed_cc_lut(&lut, -1.0) - 0.0).abs() < 1e-6);
    assert!((sample_fixed_cc_lut(&lut, 2.0) - 1.0).abs() < 1e-6);
    assert!((sample_fixed_cc_lut(&lut, f32::NAN) - 0.0).abs() < 1e-6);
}

fn empty_curve_fallback() -> super::CcResampledCurve {
    super::CcResampledCurve {
        points: Vec::new(),
        stats: super::CcResampledStats {
            source_count: 0,
            output_count: 0,
            min_norm: 0.0,
            max_norm: 0.0,
            max_delta_norm: 0.0,
            monotonic_segments: 0,
        },
    }
}
