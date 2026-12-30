use std::collections::BTreeMap;

use super::codec::{
    decode_room_profile_json, encode_room_profile_json, read_room_profile_extra,
    write_room_profile_extra,
};
use super::curve::{
    apply_octave_smoothing, build_default_target_curve, compute_clamped_correction_curve,
    compute_response_deviation_stats, compute_weighted_average_response,
};
use super::model::{
    FrequencyBin, MAX_CORRECTION_BOOST_DB, MAX_CORRECTION_CUT_DB, MAX_MEASUREMENT_POINTS,
    MAX_RESPONSE_BINS, MAX_TARGET_CURVE_POINTS, MeasurementPoint, ROOM_IR_CALIBRATION_EXTRA_KEY,
    RoomIrCalibrationError, RoomIrCalibrationProfile, RoomTargetProfile, SUPPORTED_SCHEMA_VERSION,
    SmoothingOctave, TargetCurvePoint, validate_room_profile,
};

fn sample_bins() -> Vec<FrequencyBin> {
    vec![
        FrequencyBin {
            freq_hz: 60.0,
            magnitude_db: 6.0,
            phase_rad: 0.2,
        },
        FrequencyBin {
            freq_hz: 250.0,
            magnitude_db: -4.0,
            phase_rad: -0.1,
        },
        FrequencyBin {
            freq_hz: 1_000.0,
            magnitude_db: 0.0,
            phase_rad: 0.0,
        },
        FrequencyBin {
            freq_hz: 4_000.0,
            magnitude_db: -2.0,
            phase_rad: 0.3,
        },
        FrequencyBin {
            freq_hz: 12_000.0,
            magnitude_db: 3.0,
            phase_rad: -0.4,
        },
    ]
}

fn sample_profile() -> RoomIrCalibrationProfile {
    RoomIrCalibrationProfile {
        schema_version: SUPPORTED_SCHEMA_VERSION,
        profile_id: "studio-a-main".to_string(),
        display_name: "主控室监听校准".to_string(),
        sample_rate_hz: 48_000,
        smoothing: SmoothingOctave::OneSixth,
        target_profile: RoomTargetProfile::FlatReference,
        max_boost_db: 6.0,
        max_cut_db: -12.0,
        target_points: build_default_target_curve(RoomTargetProfile::FlatReference),
        measurements: vec![MeasurementPoint {
            id: "pt-center".to_string(),
            label: "皇帝位中心".to_string(),
            position_m: [0.0, 1.2, 1.5],
            weight: 1.0,
            impulse_delay_ms: 4.2,
            bins: sample_bins(),
        }],
        enabled: true,
    }
}

#[test]
fn valid_profile_passes_validation() {
    let profile = sample_profile();
    assert_eq!(validate_room_profile(&profile), Ok(()));
}

#[test]
fn rejects_unsupported_schema_version() {
    let mut profile = sample_profile();
    profile.schema_version = 99;
    assert_eq!(
        validate_room_profile(&profile),
        Err(RoomIrCalibrationError::UnsupportedSchemaVersion(99))
    );
}

#[test]
fn rejects_empty_profile_id() {
    let mut profile = sample_profile();
    profile.profile_id = "   ".to_string();
    assert_eq!(
        validate_room_profile(&profile),
        Err(RoomIrCalibrationError::EmptyProfileId)
    );
}

#[test]
fn rejects_invalid_sample_rate() {
    let mut profile = sample_profile();
    profile.sample_rate_hz = 1_000;
    assert_eq!(
        validate_room_profile(&profile),
        Err(RoomIrCalibrationError::InvalidSampleRate(1_000))
    );
}

#[test]
fn rejects_too_many_measurements() {
    let mut profile = sample_profile();
    profile.measurements = (0..=MAX_MEASUREMENT_POINTS)
        .map(|i| MeasurementPoint {
            id: format!("pt-{i}"),
            label: format!("测点 {i}"),
            position_m: [0.0, 0.0, 0.0],
            weight: 1.0,
            impulse_delay_ms: 0.0,
            bins: sample_bins(),
        })
        .collect();
    assert_eq!(
        validate_room_profile(&profile),
        Err(RoomIrCalibrationError::TooManyMeasurements {
            actual: MAX_MEASUREMENT_POINTS + 1,
            max: MAX_MEASUREMENT_POINTS,
        })
    );
}

#[test]
fn rejects_too_many_bins() {
    let mut profile = sample_profile();
    profile.measurements[0].bins = (0..=MAX_RESPONSE_BINS)
        .map(|i| FrequencyBin {
            freq_hz: 20.0 + i as f64 * 100.0,
            magnitude_db: 0.0,
            phase_rad: 0.0,
        })
        .collect();
    assert_eq!(
        validate_room_profile(&profile),
        Err(RoomIrCalibrationError::TooManyBins {
            actual: MAX_RESPONSE_BINS + 1,
            max: MAX_RESPONSE_BINS,
        })
    );
}

#[test]
fn rejects_too_many_target_points() {
    let mut profile = sample_profile();
    profile.target_points = (0..=MAX_TARGET_CURVE_POINTS)
        .map(|i| TargetCurvePoint {
            freq_hz: 20.0 + i as f64 * 100.0,
            target_db: 0.0,
        })
        .collect();
    assert_eq!(
        validate_room_profile(&profile),
        Err(RoomIrCalibrationError::TooManyTargetPoints {
            actual: MAX_TARGET_CURVE_POINTS + 1,
            max: MAX_TARGET_CURVE_POINTS,
        })
    );
}

#[test]
fn rejects_non_monotonic_frequency_bins() {
    let mut profile = sample_profile();
    profile.measurements[0].bins[2].freq_hz = 250.0;
    assert_eq!(
        validate_room_profile(&profile),
        Err(RoomIrCalibrationError::NonMonotonicFrequency(250.0))
    );
}

#[test]
fn rejects_out_of_range_frequency() {
    let mut profile = sample_profile();
    profile.measurements[0].bins[0].freq_hz = 10.0;
    assert_eq!(
        validate_room_profile(&profile),
        Err(RoomIrCalibrationError::FrequencyOutOfRange(10.0))
    );
}

#[test]
fn rejects_non_finite_values() {
    let mut profile = sample_profile();
    profile.measurements[0].bins[0].magnitude_db = f64::NAN;
    assert_eq!(
        validate_room_profile(&profile),
        Err(RoomIrCalibrationError::NonFiniteValue)
    );
    profile.measurements[0].bins[0].magnitude_db = 0.0;
    profile.measurements[0].impulse_delay_ms = f64::INFINITY;
    assert_eq!(
        validate_room_profile(&profile),
        Err(RoomIrCalibrationError::NonFiniteValue)
    );
}

#[test]
fn rejects_invalid_gain_limits() {
    let mut profile = sample_profile();
    profile.max_boost_db = MAX_CORRECTION_BOOST_DB + 0.5;
    assert_eq!(
        validate_room_profile(&profile),
        Err(RoomIrCalibrationError::GainLimitOutOfRange)
    );
    profile.max_boost_db = 6.0;
    profile.max_cut_db = MAX_CORRECTION_CUT_DB - 0.5;
    assert_eq!(
        validate_room_profile(&profile),
        Err(RoomIrCalibrationError::GainLimitOutOfRange)
    );
}

#[test]
fn weighted_average_response_matches_expected_precision() {
    let m1 = MeasurementPoint {
        id: "m1".to_string(),
        label: "左测点".to_string(),
        position_m: [-0.5, 1.0, 1.5],
        weight: 3.0,
        impulse_delay_ms: 4.0,
        bins: vec![
            FrequencyBin {
                freq_hz: 100.0,
                magnitude_db: 4.0,
                phase_rad: 0.0,
            },
            FrequencyBin {
                freq_hz: 1_000.0,
                magnitude_db: -2.0,
                phase_rad: 0.0,
            },
        ],
    };
    let m2 = MeasurementPoint {
        id: "m2".to_string(),
        label: "右测点".to_string(),
        position_m: [0.5, 1.0, 1.5],
        weight: 1.0,
        impulse_delay_ms: 4.0,
        bins: vec![
            FrequencyBin {
                freq_hz: 100.0,
                magnitude_db: 0.0,
                phase_rad: 0.0,
            },
            FrequencyBin {
                freq_hz: 1_000.0,
                magnitude_db: 6.0,
                phase_rad: 0.0,
            },
        ],
    };
    let avg = match compute_weighted_average_response(&[m1, m2]) {
        Ok(val) => val,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    assert_eq!(avg.len(), 2);
    assert!((avg[0].magnitude_db - 3.0).abs() < 1.0e-6);
    assert!((avg[1].magnitude_db - 0.0).abs() < 1.0e-6);
}

#[test]
fn octave_smoothing_reduces_adjacent_ripple_monotonically() {
    let bins: Vec<FrequencyBin> = (0..16)
        .map(|i| {
            let freq_hz = 200.0 * 2.0_f64.powf(i as f64 / 12.0);
            let mag = if i % 2 == 0 { 6.0 } else { -6.0 };
            FrequencyBin {
                freq_hz,
                magnitude_db: mag,
                phase_rad: 0.0,
            }
        })
        .collect();

    let ripple = |series: &[FrequencyBin]| -> f64 {
        series
            .windows(2)
            .map(|w| (w[1].magnitude_db - w[0].magnitude_db).abs())
            .sum::<f64>()
    };

    let s_none = apply_octave_smoothing(&bins, SmoothingOctave::None).unwrap_or_default();
    let s_24 = apply_octave_smoothing(&bins, SmoothingOctave::OneTwentyFourth).unwrap_or_default();
    let s_12 = apply_octave_smoothing(&bins, SmoothingOctave::OneTwelfth).unwrap_or_default();
    let s_6 = apply_octave_smoothing(&bins, SmoothingOctave::OneSixth).unwrap_or_default();
    let s_3 = apply_octave_smoothing(&bins, SmoothingOctave::OneThird).unwrap_or_default();

    assert!(ripple(&s_none) >= ripple(&s_24));
    assert!(ripple(&s_24) >= ripple(&s_12));
    assert!(ripple(&s_12) >= ripple(&s_6));
    assert!(ripple(&s_6) >= ripple(&s_3));
}

#[test]
fn correction_curve_is_strictly_clamped() {
    let mut profile = sample_profile();
    profile.smoothing = SmoothingOctave::None;
    profile.max_boost_db = 9.0;
    profile.max_cut_db = -18.0;
    profile.measurements[0].bins = vec![
        FrequencyBin {
            freq_hz: 50.0,
            magnitude_db: 30.0,
            phase_rad: 0.0,
        },
        FrequencyBin {
            freq_hz: 200.0,
            magnitude_db: -25.0,
            phase_rad: 0.0,
        },
        FrequencyBin {
            freq_hz: 1_000.0,
            magnitude_db: 2.0,
            phase_rad: 0.0,
        },
    ];
    let correction = match compute_clamped_correction_curve(&profile) {
        Ok(val) => val,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    assert!((correction[0].magnitude_db - MAX_CORRECTION_CUT_DB).abs() < 1.0e-6);
    assert!((correction[1].magnitude_db - MAX_CORRECTION_BOOST_DB).abs() < 1.0e-6);
    assert!((correction[2].magnitude_db + 2.0).abs() < 1.0e-6);
}

#[test]
fn default_target_curves_cover_all_variants() {
    let variants = [
        RoomTargetProfile::FlatReference,
        RoomTargetProfile::XCurve,
        RoomTargetProfile::WarmTilt,
        RoomTargetProfile::NearfieldStudio,
        RoomTargetProfile::Custom,
    ];
    for variant in variants {
        let curve = build_default_target_curve(variant);
        assert!(curve.len() >= 3);
        assert!(!variant.display_label().is_empty());
    }
}

#[test]
fn deviation_stats_report_zero_for_flat_match() {
    let mut profile = sample_profile();
    profile.smoothing = SmoothingOctave::None;
    profile.measurements[0].bins = vec![
        FrequencyBin {
            freq_hz: 50.0,
            magnitude_db: 0.0,
            phase_rad: 0.0,
        },
        FrequencyBin {
            freq_hz: 1_000.0,
            magnitude_db: 0.0,
            phase_rad: 0.0,
        },
    ];
    let stats = match compute_response_deviation_stats(&profile) {
        Ok(val) => val,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    assert!(stats.mean_abs_error_db.abs() < 1.0e-9);
    assert!(stats.rms_error_db.abs() < 1.0e-9);
}

#[test]
fn json_roundtrip_is_lossless_and_deterministic() {
    let profile = sample_profile();
    let encoded_a = match encode_room_profile_json(&profile) {
        Ok(val) => val,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    let encoded_b = match encode_room_profile_json(&profile) {
        Ok(val) => val,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    assert_eq!(encoded_a, encoded_b);
    let decoded = match decode_room_profile_json(&encoded_a) {
        Ok(val) => val,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    assert_eq!(decoded, profile);
}

#[test]
fn btreemap_extra_fields_roundtrip_and_absent_key() {
    let mut extra = BTreeMap::new();
    let empty_read = match read_room_profile_extra(&extra) {
        Ok(val) => val,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    assert_eq!(empty_read, None);

    let profile = sample_profile();
    assert_eq!(write_room_profile_extra(&mut extra, &profile), Ok(()));
    assert!(extra.contains_key(ROOM_IR_CALIBRATION_EXTRA_KEY));

    let restored = match read_room_profile_extra(&extra) {
        Ok(val) => val,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    assert_eq!(restored, Some(profile));
}

#[test]
fn codec_rejects_malformed_json_and_trailing_garbage() {
    let invalid_inputs = ["{", "{\"schema_version\":1} extra", "[]"];
    for raw in invalid_inputs {
        assert!(matches!(
            decode_room_profile_json(raw),
            Err(RoomIrCalibrationError::CodecError(_))
        ));
    }
}

#[test]
fn chinese_labels_and_errors_contain_cjk() {
    let has_cjk = |text: &str| text.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c));
    assert!(has_cjk(SmoothingOctave::OneThird.display_label()));
    assert!(has_cjk(RoomTargetProfile::XCurve.display_label()));
    assert!(has_cjk(&RoomIrCalibrationError::EmptyProfileId.to_string()));
    assert!(has_cjk(&RoomIrCalibrationError::NonFiniteValue.to_string()));
    assert!(has_cjk(
        &RoomIrCalibrationError::GainLimitOutOfRange.to_string()
    ));
}
