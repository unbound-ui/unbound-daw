use std::collections::BTreeMap;

#[path = "../src/room_impulse_calibration/mod.rs"]
mod room_impulse_calibration;

use room_impulse_calibration::{
    DeviationStats, FrequencyBin, MAX_CALIBRATION_HZ, MAX_CORRECTION_BOOST_DB,
    MAX_CORRECTION_CUT_DB, MAX_MEASUREMENT_POINTS, MAX_RESPONSE_BINS, MAX_TARGET_CURVE_POINTS,
    MIN_CALIBRATION_HZ, MeasurementPoint, ROOM_IR_CALIBRATION_EXTRA_KEY, RoomIrCalibrationError,
    RoomIrCalibrationProfile, RoomTargetProfile, SUPPORTED_SCHEMA_VERSION, SmoothingOctave,
    TargetCurvePoint, apply_octave_smoothing, build_default_target_curve,
    compute_clamped_correction_curve, compute_response_deviation_stats,
    compute_weighted_average_response, decode_room_profile_json, encode_room_profile_json,
    read_room_profile_extra, validate_room_profile, write_room_profile_extra,
};

fn build_profile(
    profile_id: &str,
    display_name: &str,
    target_profile: RoomTargetProfile,
    smoothing: SmoothingOctave,
    target_points: Vec<TargetCurvePoint>,
    measurements: Vec<MeasurementPoint>,
) -> RoomIrCalibrationProfile {
    RoomIrCalibrationProfile {
        schema_version: SUPPORTED_SCHEMA_VERSION,
        profile_id: profile_id.to_string(),
        display_name: display_name.to_string(),
        sample_rate_hz: 48_000,
        smoothing,
        target_profile,
        max_boost_db: MAX_CORRECTION_BOOST_DB,
        max_cut_db: MAX_CORRECTION_CUT_DB,
        target_points,
        measurements,
        enabled: true,
    }
}

fn build_measurement(
    id: &str,
    label: &str,
    position_m: [f64; 3],
    weight: f64,
    impulse_delay_ms: f64,
    bins: Vec<FrequencyBin>,
) -> MeasurementPoint {
    MeasurementPoint {
        id: id.to_string(),
        label: label.to_string(),
        position_m,
        weight,
        impulse_delay_ms,
        bins,
    }
}

fn bin(freq_hz: f64, magnitude_db: f64, phase_rad: f64) -> FrequencyBin {
    FrequencyBin {
        freq_hz,
        magnitude_db,
        phase_rad,
    }
}

fn assert_approx(actual: f64, expected: f64, tol: f64) {
    let diff = (actual - expected).abs();
    assert!(
        diff <= tol,
        "expected {expected}, got {actual}, diff {diff} > tol {tol}"
    );
}

#[test]
fn profile_enum_roundtrip_and_unknown_ids() {
    let smoothings = [
        SmoothingOctave::None,
        SmoothingOctave::OneTwentyFourth,
        SmoothingOctave::OneTwelfth,
        SmoothingOctave::OneSixth,
        SmoothingOctave::OneThird,
    ];
    for smoothing in smoothings {
        assert_eq!(SmoothingOctave::from_id(smoothing.as_id()), Some(smoothing));
        assert!(!smoothing.display_label().is_empty());
        assert!(smoothing.octave_fraction() >= 0.0);
    }
    assert_eq!(SmoothingOctave::from_id("one_half"), None);
    assert_eq!(SmoothingOctave::from_id(""), None);

    let targets = [
        RoomTargetProfile::FlatReference,
        RoomTargetProfile::XCurve,
        RoomTargetProfile::WarmTilt,
        RoomTargetProfile::NearfieldStudio,
        RoomTargetProfile::Custom,
    ];
    for target in targets {
        assert_eq!(RoomTargetProfile::from_id(target.as_id()), Some(target));
        assert!(!target.display_label().is_empty());
        let curve = build_default_target_curve(target);
        assert!(curve.len() >= 3);
        assert_approx(curve[0].freq_hz, MIN_CALIBRATION_HZ, 1.0e-9);
        if let Some(last) = curve.last() {
            assert_approx(last.freq_hz, MAX_CALIBRATION_HZ, 1.0e-9);
        }
    }
    assert_eq!(RoomTargetProfile::from_id("harman_unknown"), None);
}

#[test]
fn room_and_headphone_profiles_validate_at_boundary_rates() {
    let room_bins = vec![
        bin(MIN_CALIBRATION_HZ, -1.5, 0.1),
        bin(120.0, 2.5, -0.2),
        bin(1_000.0, 0.0, 0.0),
        bin(MAX_CALIBRATION_HZ, -2.0, 0.3),
    ];
    let mut room = build_profile(
        "room-control-a",
        "控制室 A 房间校准",
        RoomTargetProfile::NearfieldStudio,
        SmoothingOctave::OneTwelfth,
        build_default_target_curve(RoomTargetProfile::NearfieldStudio),
        vec![
            build_measurement(
                "m-left",
                "左耳位",
                [-0.25, 0.0, 0.0],
                1.0,
                1.2,
                room_bins.clone(),
            ),
            build_measurement("m-right", "右耳位", [0.25, 0.0, 0.0], 1.0, 1.3, room_bins),
        ],
    );
    room.sample_rate_hz = 8_000;
    assert_eq!(validate_room_profile(&room), Ok(()));

    let hp_bins = vec![
        bin(20.0, 2.0, 0.0),
        bin(200.0, 0.5, 0.0),
        bin(3_000.0, 4.0, 0.0),
        bin(10_000.0, -3.0, 0.0),
        bin(20_000.0, -1.5, 0.0),
    ];
    let mut headphone = build_profile(
        "hp-open-back-01",
        "开放式参考耳机补偿",
        RoomTargetProfile::Custom,
        SmoothingOctave::OneTwentyFourth,
        vec![
            TargetCurvePoint {
                freq_hz: 20.0,
                target_db: 2.5,
            },
            TargetCurvePoint {
                freq_hz: 1_000.0,
                target_db: 0.0,
            },
            TargetCurvePoint {
                freq_hz: 3_000.0,
                target_db: 3.5,
            },
            TargetCurvePoint {
                freq_hz: 20_000.0,
                target_db: -2.0,
            },
        ],
        vec![build_measurement(
            "hp-l",
            "左单元",
            [0.0, 0.0, 0.0],
            1.0,
            0.0,
            hp_bins,
        )],
    );
    headphone.sample_rate_hz = 384_000;
    assert_eq!(validate_room_profile(&headphone), Ok(()));
}

#[test]
fn validation_rejects_boundary_and_integrity_violations() {
    let base_bins = vec![bin(100.0, 0.0, 0.0), bin(1_000.0, 1.0, 0.0)];
    let base = build_profile(
        "valid-id",
        "基准档案",
        RoomTargetProfile::FlatReference,
        SmoothingOctave::None,
        Vec::new(),
        vec![build_measurement(
            "m0",
            "中位",
            [0.0, 0.0, 0.0],
            1.0,
            0.0,
            base_bins.clone(),
        )],
    );

    let mut bad_version = base.clone();
    bad_version.schema_version = 0;
    assert_eq!(
        validate_room_profile(&bad_version),
        Err(RoomIrCalibrationError::UnsupportedSchemaVersion(0))
    );

    let mut whitespace_id = base.clone();
    whitespace_id.profile_id = "   \t\n ".to_string();
    assert_eq!(
        validate_room_profile(&whitespace_id),
        Err(RoomIrCalibrationError::EmptyProfileId)
    );

    let mut low_rate = base.clone();
    low_rate.sample_rate_hz = 7_999;
    assert_eq!(
        validate_room_profile(&low_rate),
        Err(RoomIrCalibrationError::InvalidSampleRate(7_999))
    );

    let mut high_rate = base.clone();
    high_rate.sample_rate_hz = 384_001;
    assert_eq!(
        validate_room_profile(&high_rate),
        Err(RoomIrCalibrationError::InvalidSampleRate(384_001))
    );

    let mut bad_boost = base.clone();
    bad_boost.max_boost_db = MAX_CORRECTION_BOOST_DB + 0.01;
    assert_eq!(
        validate_room_profile(&bad_boost),
        Err(RoomIrCalibrationError::GainLimitOutOfRange)
    );

    let mut bad_cut = base.clone();
    bad_cut.max_cut_db = MAX_CORRECTION_CUT_DB - 0.01;
    assert_eq!(
        validate_room_profile(&bad_cut),
        Err(RoomIrCalibrationError::GainLimitOutOfRange)
    );

    let mut positive_cut = base.clone();
    positive_cut.max_cut_db = 0.5;
    assert_eq!(
        validate_room_profile(&positive_cut),
        Err(RoomIrCalibrationError::GainLimitOutOfRange)
    );

    let mut dup_freq = base.clone();
    dup_freq.measurements[0].bins = vec![bin(500.0, 0.0, 0.0), bin(500.0, 1.0, 0.0)];
    assert_eq!(
        validate_room_profile(&dup_freq),
        Err(RoomIrCalibrationError::NonMonotonicFrequency(500.0))
    );

    let mut out_of_range = base.clone();
    out_of_range.measurements[0].bins = vec![bin(19.99, 0.0, 0.0)];
    assert_eq!(
        validate_room_profile(&out_of_range),
        Err(RoomIrCalibrationError::FrequencyOutOfRange(19.99))
    );

    let mut non_finite_pos = base.clone();
    non_finite_pos.measurements[0].position_m[1] = f64::NAN;
    assert_eq!(
        validate_room_profile(&non_finite_pos),
        Err(RoomIrCalibrationError::NonFiniteValue)
    );

    let mut non_finite_delay = base.clone();
    non_finite_delay.measurements[0].impulse_delay_ms = f64::INFINITY;
    assert_eq!(
        validate_room_profile(&non_finite_delay),
        Err(RoomIrCalibrationError::NonFiniteValue)
    );

    let mut negative_weight = base.clone();
    negative_weight.measurements[0].weight = -0.1;
    assert_eq!(
        validate_room_profile(&negative_weight),
        Err(RoomIrCalibrationError::InvalidWeight(-0.1))
    );

    let mut too_many_measurements = base.clone();
    too_many_measurements.measurements = (0..=MAX_MEASUREMENT_POINTS)
        .map(|i| {
            build_measurement(
                &format!("m{i}"),
                "测点",
                [0.0, 0.0, 0.0],
                1.0,
                0.0,
                base_bins.clone(),
            )
        })
        .collect();
    assert_eq!(
        validate_room_profile(&too_many_measurements),
        Err(RoomIrCalibrationError::TooManyMeasurements {
            actual: MAX_MEASUREMENT_POINTS + 1,
            max: MAX_MEASUREMENT_POINTS,
        })
    );

    let mut too_many_bins = base.clone();
    too_many_bins.measurements[0].bins = (0..=MAX_RESPONSE_BINS)
        .map(|i| bin(20.0 + i as f64 * 10.0, 0.0, 0.0))
        .collect();
    assert_eq!(
        validate_room_profile(&too_many_bins),
        Err(RoomIrCalibrationError::TooManyBins {
            actual: MAX_RESPONSE_BINS + 1,
            max: MAX_RESPONSE_BINS,
        })
    );

    let mut too_many_targets = base;
    too_many_targets.target_points = (0..=MAX_TARGET_CURVE_POINTS)
        .map(|i| TargetCurvePoint {
            freq_hz: 20.0 + i as f64 * 100.0,
            target_db: 0.0,
        })
        .collect();
    assert_eq!(
        validate_room_profile(&too_many_targets),
        Err(RoomIrCalibrationError::TooManyTargetPoints {
            actual: MAX_TARGET_CURVE_POINTS + 1,
            max: MAX_TARGET_CURVE_POINTS,
        })
    );
}

#[test]
fn codec_rejects_malformed_and_contract_violating_json() {
    let valid_profile = build_profile(
        "codec-check",
        "编解码校验",
        RoomTargetProfile::FlatReference,
        SmoothingOctave::OneSixth,
        Vec::new(),
        vec![build_measurement(
            "m0",
            "主位",
            [0.0, 0.0, 0.0],
            1.0,
            0.0,
            vec![bin(100.0, 0.0, 0.0)],
        )],
    );
    let encoded = match encode_room_profile_json(&valid_profile) {
        Ok(value) => value,
        Err(err) => {
            assert!(err.to_string().is_empty(), "unexpected encode error: {err}");
            return;
        }
    };

    let bad_inputs = [
        "[]".to_string(),
        "{".to_string(),
        format!("{encoded} trailing"),
        encoded.replace("\"one_sixth\"", "\"unknown_octave\""),
        encoded.replace("\"flat_reference\"", "\"unknown_target\""),
        encoded.replace("\"position_m\":[0.0,0.0,0.0]", "\"position_m\":[0.0,0.0]"),
        encoded.replace(
            "\"position_m\":[0.0,0.0,0.0]",
            "\"position_m\":[0.0,0.0,0.0,0.0]",
        ),
        encoded.replace("\"sample_rate_hz\":48000", "\"sample_rate_hz\":48000.5"),
        encoded.replace("\"schema_version\":1", "\"schema_version\":-1"),
        encoded.replace("\"profile_id\":\"codec-check\",", ""),
        encoded.replace("\"enabled\":true", "\"enabled\":\"true\""),
        encoded.replace("\"codec-check\"", "\"bad\\xescape\""),
    ];

    for bad in bad_inputs {
        assert!(
            decode_room_profile_json(&bad).is_err(),
            "expected decode failure for input: {bad}"
        );
    }
}

#[test]
fn codec_preserves_unicode_and_escaped_characters() {
    let profile = build_profile(
        "id-\"quoted\"\\slash",
        "声学实验室\n制表\t\"主参考\"\\\u{001f}",
        RoomTargetProfile::WarmTilt,
        SmoothingOctave::OneThird,
        build_default_target_curve(RoomTargetProfile::WarmTilt),
        vec![build_measurement(
            "pt-1",
            "听音位 \"A\"",
            [0.125, -0.5, 1.2],
            2.5,
            3.75,
            vec![bin(63.0, 1.25, -0.5), bin(1_000.0, -0.75, 0.25)],
        )],
    );

    let encoded = match encode_room_profile_json(&profile) {
        Ok(value) => value,
        Err(err) => {
            assert!(err.to_string().is_empty(), "unexpected encode error: {err}");
            return;
        }
    };
    assert!(encoded.contains("\\u001f"));
    let decoded = match decode_room_profile_json(&encoded) {
        Ok(value) => value,
        Err(err) => {
            assert!(err.to_string().is_empty(), "unexpected decode error: {err}");
            return;
        }
    };
    assert_eq!(decoded, profile);
}

#[test]
fn interpolation_boundaries_and_log2_midpoint_are_exact() {
    let target_points = vec![
        TargetCurvePoint {
            freq_hz: 100.0,
            target_db: 4.0,
        },
        TargetCurvePoint {
            freq_hz: 400.0,
            target_db: -2.0,
        },
    ];
    let bins = vec![
        bin(20.0, 0.0, 0.0),
        bin(100.0, 0.0, 0.0),
        bin(200.0, 0.0, 0.0),
        bin(400.0, 0.0, 0.0),
        bin(10_000.0, 0.0, 0.0),
    ];
    let profile = build_profile(
        "interp-bounds",
        "插值边界验证",
        RoomTargetProfile::Custom,
        SmoothingOctave::None,
        target_points,
        vec![build_measurement(
            "m0",
            "中位",
            [0.0, 0.0, 0.0],
            1.0,
            0.0,
            bins,
        )],
    );

    let correction = match compute_clamped_correction_curve(&profile) {
        Ok(value) => value,
        Err(err) => {
            assert!(err.to_string().is_empty(), "unexpected curve error: {err}");
            return;
        }
    };
    assert_eq!(correction.len(), 5);
    assert_approx(correction[0].magnitude_db, 4.0, 1.0e-9);
    assert_approx(correction[1].magnitude_db, 4.0, 1.0e-9);
    assert_approx(correction[2].magnitude_db, 1.0, 1.0e-9);
    assert_approx(correction[3].magnitude_db, -2.0, 1.0e-9);
    assert_approx(correction[4].magnitude_db, -2.0, 1.0e-9);
}

#[test]
fn empty_target_falls_back_to_default_and_single_point_is_constant() {
    let bins = vec![
        bin(50.0, 0.0, 0.0),
        bin(1_000.0, 0.0, 0.0),
        bin(12_000.0, 0.0, 0.0),
    ];

    for target in [
        RoomTargetProfile::FlatReference,
        RoomTargetProfile::XCurve,
        RoomTargetProfile::WarmTilt,
        RoomTargetProfile::NearfieldStudio,
        RoomTargetProfile::Custom,
    ] {
        let with_empty = build_profile(
            "fallback",
            "回退测试",
            target,
            SmoothingOctave::None,
            Vec::new(),
            vec![build_measurement(
                "m0",
                "中位",
                [0.0, 0.0, 0.0],
                1.0,
                0.0,
                bins.clone(),
            )],
        );
        let with_explicit = build_profile(
            "explicit",
            "显式测试",
            target,
            SmoothingOctave::None,
            build_default_target_curve(target),
            vec![build_measurement(
                "m0",
                "中位",
                [0.0, 0.0, 0.0],
                1.0,
                0.0,
                bins.clone(),
            )],
        );
        assert_eq!(
            compute_clamped_correction_curve(&with_empty),
            compute_clamped_correction_curve(&with_explicit)
        );
    }

    let single_target = build_profile(
        "single-target",
        "单点目标",
        RoomTargetProfile::Custom,
        SmoothingOctave::None,
        vec![TargetCurvePoint {
            freq_hz: 1_000.0,
            target_db: -3.5,
        }],
        vec![build_measurement(
            "m0",
            "中位",
            [0.0, 0.0, 0.0],
            1.0,
            0.0,
            bins,
        )],
    );
    let curve = match compute_clamped_correction_curve(&single_target) {
        Ok(value) => value,
        Err(err) => {
            assert!(err.to_string().is_empty(), "unexpected curve error: {err}");
            return;
        }
    };
    for item in curve {
        assert_approx(item.magnitude_db, -3.5, 1.0e-9);
    }
}

#[test]
fn correction_curve_enforces_clamping_and_inverts_phase() {
    let mut profile = build_profile(
        "clamp-phase",
        "钳位与反相",
        RoomTargetProfile::FlatReference,
        SmoothingOctave::None,
        build_default_target_curve(RoomTargetProfile::FlatReference),
        vec![build_measurement(
            "m0",
            "中位",
            [0.0, 0.0, 0.0],
            1.0,
            0.0,
            vec![
                bin(80.0, 25.0, 0.75),
                bin(500.0, -20.0, -1.1),
                bin(4_000.0, 2.5, 0.3),
            ],
        )],
    );
    profile.max_boost_db = 4.0;
    profile.max_cut_db = -10.0;

    let correction = match compute_clamped_correction_curve(&profile) {
        Ok(value) => value,
        Err(err) => {
            assert!(err.to_string().is_empty(), "unexpected curve error: {err}");
            return;
        }
    };
    assert_approx(correction[0].magnitude_db, -10.0, 1.0e-9);
    assert_approx(correction[0].phase_rad, -0.75, 1.0e-9);
    assert_approx(correction[1].magnitude_db, 4.0, 1.0e-9);
    assert_approx(correction[1].phase_rad, 1.1, 1.0e-9);
    assert_approx(correction[2].magnitude_db, -2.5, 1.0e-9);
    assert_approx(correction[2].phase_rad, -0.3, 1.0e-9);
}

#[test]
fn smoothing_boundaries_and_circular_phase_averaging() {
    assert_eq!(
        apply_octave_smoothing(&[], SmoothingOctave::OneThird),
        Ok(Vec::new())
    );

    let single = vec![bin(1_000.0, 3.0, 0.4)];
    assert_eq!(
        apply_octave_smoothing(&single, SmoothingOctave::OneThird),
        Ok(single)
    );

    let ripple = vec![
        bin(500.0, 0.0, 3.1),
        bin(520.0, 10.0, -3.1),
        bin(540.0, 0.0, 3.1),
    ];
    assert_eq!(
        apply_octave_smoothing(&ripple, SmoothingOctave::None),
        Ok(ripple.clone())
    );

    let smoothed = match apply_octave_smoothing(&ripple, SmoothingOctave::OneSixth) {
        Ok(value) => value,
        Err(err) => {
            assert!(
                err.to_string().is_empty(),
                "unexpected smoothing error: {err}"
            );
            return;
        }
    };
    assert!(smoothed[1].magnitude_db < 10.0);
    assert!(smoothed[1].magnitude_db > 0.0);
    assert!(
        smoothed[1].phase_rad.abs() > 2.9,
        "expected wrapped phase near +/-pi, got {}",
        smoothed[1].phase_rad
    );
}

#[test]
fn weighted_average_errors_and_zero_weight_outlier_exclusion() {
    assert_eq!(
        compute_weighted_average_response(&[]),
        Err(RoomIrCalibrationError::EmptyMeasurements)
    );

    let m_a = build_measurement(
        "a",
        "A",
        [0.0, 0.0, 0.0],
        1.0,
        0.0,
        vec![bin(100.0, 2.0, 0.5), bin(1_000.0, -1.0, -0.2)],
    );
    let m_zero = build_measurement(
        "zero",
        "Z",
        [0.0, 0.0, 0.0],
        0.0,
        0.0,
        vec![bin(100.0, 99.0, 3.0), bin(1_000.0, -99.0, 3.0)],
    );
    let m_bad_len = build_measurement(
        "len",
        "L",
        [0.0, 0.0, 0.0],
        1.0,
        0.0,
        vec![bin(100.0, 0.0, 0.0)],
    );
    let m_bad_grid = build_measurement(
        "grid",
        "G",
        [0.0, 0.0, 0.0],
        1.0,
        0.0,
        vec![bin(100.0, 0.0, 0.0), bin(1_001.0, 0.0, 0.0)],
    );

    assert_eq!(
        compute_weighted_average_response(&[m_a.clone(), m_bad_len]),
        Err(RoomIrCalibrationError::MismatchedFrequencyGrid)
    );
    assert_eq!(
        compute_weighted_average_response(&[m_a.clone(), m_bad_grid]),
        Err(RoomIrCalibrationError::MismatchedFrequencyGrid)
    );
    assert_eq!(
        compute_weighted_average_response(&[m_zero.clone()]),
        Err(RoomIrCalibrationError::InvalidWeight(0.0))
    );

    let averaged = match compute_weighted_average_response(&[m_a.clone(), m_zero]) {
        Ok(value) => value,
        Err(err) => {
            assert!(
                err.to_string().is_empty(),
                "unexpected average error: {err}"
            );
            return;
        }
    };
    assert_approx(averaged[0].magnitude_db, m_a.bins[0].magnitude_db, 1.0e-9);
    assert_approx(averaged[1].magnitude_db, m_a.bins[1].magnitude_db, 1.0e-9);
}

#[test]
fn persistence_roundtrip_btreemap_and_negative_zero_normalization() {
    let mut extras = BTreeMap::new();
    extras.insert("unrelated_key".to_string(), "keep-me".to_string());
    assert_eq!(read_room_profile_extra(&extras), Ok(None));

    let profile = build_profile(
        "persist-01",
        "持久化测试档案",
        RoomTargetProfile::XCurve,
        SmoothingOctave::OneTwelfth,
        build_default_target_curve(RoomTargetProfile::XCurve),
        vec![build_measurement(
            "m0",
            "中心位",
            [-0.0, 0.0, -0.0],
            1.0,
            -0.0,
            vec![bin(100.0, -0.0, -0.0), bin(2_000.0, 1.5, 0.25)],
        )],
    );

    assert_eq!(write_room_profile_extra(&mut extras, &profile), Ok(()));
    assert_eq!(
        extras.get("unrelated_key").map(String::as_str),
        Some("keep-me")
    );
    let stored = match extras.get(ROOM_IR_CALIBRATION_EXTRA_KEY) {
        Some(value) => value,
        None => {
            assert!(extras.contains_key(ROOM_IR_CALIBRATION_EXTRA_KEY));
            return;
        }
    };
    assert!(!stored.contains("-0.0"));

    let restored = match read_room_profile_extra(&extras) {
        Ok(Some(value)) => value,
        Ok(None) => {
            assert!(extras.contains_key(ROOM_IR_CALIBRATION_EXTRA_KEY));
            return;
        }
        Err(err) => {
            assert!(err.to_string().is_empty(), "unexpected read error: {err}");
            return;
        }
    };
    assert_eq!(restored, profile);
}

#[test]
fn deterministic_encoding_permutation_invariance_and_stats_invariants() {
    let m1 = build_measurement(
        "m1",
        "左",
        [-0.5, 0.0, 0.0],
        1.5,
        1.0,
        vec![
            bin(60.0, 4.0, 0.2),
            bin(250.0, -2.0, -0.3),
            bin(1_000.0, 1.0, 0.1),
            bin(8_000.0, -5.0, 0.4),
        ],
    );
    let m2 = build_measurement(
        "m2",
        "右",
        [0.5, 0.0, 0.0],
        2.5,
        1.2,
        vec![
            bin(60.0, 2.0, -0.1),
            bin(250.0, 3.0, 0.2),
            bin(1_000.0, -1.0, 0.0),
            bin(8_000.0, 1.0, -0.2),
        ],
    );
    let m3 = build_measurement(
        "m3",
        "中",
        [0.0, 0.0, 0.0],
        1.0,
        0.9,
        vec![
            bin(60.0, 0.0, 0.0),
            bin(250.0, -1.0, 0.1),
            bin(1_000.0, 0.5, -0.1),
            bin(8_000.0, -2.0, 0.0),
        ],
    );

    let avg_a = match compute_weighted_average_response(&[m1.clone(), m2.clone(), m3.clone()]) {
        Ok(value) => value,
        Err(err) => {
            assert!(err.to_string().is_empty(), "unexpected avg error: {err}");
            return;
        }
    };
    let avg_b = match compute_weighted_average_response(&[m3.clone(), m1.clone(), m2.clone()]) {
        Ok(value) => value,
        Err(err) => {
            assert!(err.to_string().is_empty(), "unexpected avg error: {err}");
            return;
        }
    };
    assert_eq!(avg_a.len(), avg_b.len());
    for (left, right) in avg_a.iter().zip(avg_b.iter()) {
        assert_approx(left.freq_hz, right.freq_hz, 1.0e-12);
        assert_approx(left.magnitude_db, right.magnitude_db, 1.0e-12);
        assert_approx(left.phase_rad, right.phase_rad, 1.0e-12);
    }

    let profile = build_profile(
        "det-01",
        "确定性校验档案",
        RoomTargetProfile::WarmTilt,
        SmoothingOctave::OneSixth,
        build_default_target_curve(RoomTargetProfile::WarmTilt),
        vec![m1, m2, m3],
    );
    let encoded_1 = match encode_room_profile_json(&profile) {
        Ok(value) => value,
        Err(err) => {
            assert!(err.to_string().is_empty(), "unexpected encode error: {err}");
            return;
        }
    };
    let encoded_2 = match encode_room_profile_json(&profile) {
        Ok(value) => value,
        Err(err) => {
            assert!(err.to_string().is_empty(), "unexpected encode error: {err}");
            return;
        }
    };
    assert_eq!(encoded_1, encoded_2);

    let decoded = match decode_room_profile_json(&encoded_1) {
        Ok(value) => value,
        Err(err) => {
            assert!(err.to_string().is_empty(), "unexpected decode error: {err}");
            return;
        }
    };
    let encoded_3 = match encode_room_profile_json(&decoded) {
        Ok(value) => value,
        Err(err) => {
            assert!(err.to_string().is_empty(), "unexpected encode error: {err}");
            return;
        }
    };
    assert_eq!(encoded_1, encoded_3);

    let stats: DeviationStats = match compute_response_deviation_stats(&profile) {
        Ok(value) => value,
        Err(err) => {
            assert!(err.to_string().is_empty(), "unexpected stats error: {err}");
            return;
        }
    };
    assert!(stats.mean_abs_error_db >= 0.0);
    assert!(stats.rms_error_db + 1.0e-12 >= stats.mean_abs_error_db);
    assert!(stats.max_dip_db <= stats.max_peak_db);
    let max_abs = stats.max_peak_db.abs().max(stats.max_dip_db.abs());
    assert!(stats.rms_error_db <= max_abs + 1.0e-12);
}
