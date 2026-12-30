#[path = "../src/binaural_hrtf_planner/mod.rs"]
mod binaural_hrtf_planner;

use std::collections::BTreeMap;

use binaural_hrtf_planner::{
    AnthropometricProfile, BINAURAL_HRTF_PLANNER_KEY, BINAURAL_HRTF_SCHEMA_VERSION,
    BinauralCueSummary, BinauralDistanceMode, BinauralHrtfPlan, BinauralPlannerError,
    ListenerHeadPose, MAX_CROSSFEED_TRIM_DB, MAX_EAR_TILT_DEG, MAX_HEAD_RADIUS_CM,
    MAX_SAMPLE_RATE_HZ, MAX_SPEAKER_DELAY_MS, MAX_SPEAKER_TRIM_GAIN_DB, MIN_CROSSFEED_TRIM_DB,
    MIN_EAR_TILT_DEG, MIN_HEAD_RADIUS_CM, MIN_SAMPLE_RATE_HZ, MIN_SPEAKER_DELAY_MS,
    MIN_SPEAKER_TRIM_GAIN_DB, SPEED_OF_SOUND_M_PER_S, SpeakerCalibrationEntry,
    compute_binaural_cue_summary, compute_speaker_alignment_delays_ms, decode_binaural_plan_json,
    encode_binaural_plan_json, normalize_azimuth_deg, plan_speaker_array_calibration,
    validate_binaural_plan,
};

fn build_surround_plan(reverse_insert: bool) -> BinauralHrtfPlan {
    let mut object_distance_modes = BTreeMap::new();
    let mut speaker_calibrations = BTreeMap::new();

    if reverse_insert {
        object_distance_modes.insert("vocals".to_string(), BinauralDistanceMode::Near);
        object_distance_modes.insert("pad_rear".to_string(), BinauralDistanceMode::Far);
        object_distance_modes.insert("drums".to_string(), BinauralDistanceMode::Mid);
        object_distance_modes.insert("bass".to_string(), BinauralDistanceMode::Off);

        speaker_calibrations.insert(
            "RS".to_string(),
            SpeakerCalibrationEntry {
                channel_id: "RS".to_string(),
                trim_gain_db: 1.5,
                delay_ms: 4.2,
                invert_polarity: true,
                muted: false,
            },
        );
        speaker_calibrations.insert(
            "L".to_string(),
            SpeakerCalibrationEntry {
                channel_id: "L".to_string(),
                trim_gain_db: -2.0,
                delay_ms: 1.25,
                invert_polarity: false,
                muted: false,
            },
        );
        speaker_calibrations.insert(
            "C".to_string(),
            SpeakerCalibrationEntry {
                channel_id: "C".to_string(),
                trim_gain_db: 0.0,
                delay_ms: 0.0,
                invert_polarity: false,
                muted: true,
            },
        );
    } else {
        object_distance_modes.insert("bass".to_string(), BinauralDistanceMode::Off);
        object_distance_modes.insert("drums".to_string(), BinauralDistanceMode::Mid);
        object_distance_modes.insert("pad_rear".to_string(), BinauralDistanceMode::Far);
        object_distance_modes.insert("vocals".to_string(), BinauralDistanceMode::Near);

        speaker_calibrations.insert(
            "C".to_string(),
            SpeakerCalibrationEntry {
                channel_id: "C".to_string(),
                trim_gain_db: -0.0,
                delay_ms: -0.0,
                invert_polarity: false,
                muted: true,
            },
        );
        speaker_calibrations.insert(
            "L".to_string(),
            SpeakerCalibrationEntry {
                channel_id: "L".to_string(),
                trim_gain_db: -2.0,
                delay_ms: 1.25,
                invert_polarity: false,
                muted: false,
            },
        );
        speaker_calibrations.insert(
            "RS".to_string(),
            SpeakerCalibrationEntry {
                channel_id: "RS".to_string(),
                trim_gain_db: 1.5,
                delay_ms: 4.2,
                invert_polarity: true,
                muted: false,
            },
        );
    }

    BinauralHrtfPlan {
        schema_version: BINAURAL_HRTF_SCHEMA_VERSION,
        sample_rate_hz: 96_000,
        head_tracking_enabled: true,
        profile: AnthropometricProfile {
            head_radius_cm: 9.0,
            ear_tilt_deg: -3.5,
            crossfeed_trim_db: 2.5,
        },
        object_distance_modes,
        speaker_calibrations,
        target_loudness_lkfs: -16.0,
        true_peak_ceiling_dbtp: -1.5,
    }
}

fn contains_cjk(text: &str) -> bool {
    text.chars()
        .any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch))
}

#[test]
fn exported_constants_match_contract() {
    assert_eq!(BINAURAL_HRTF_PLANNER_KEY, "binaural_hrtf_planner_v1");
    assert_eq!(BINAURAL_HRTF_SCHEMA_VERSION, 1);
    assert_eq!(MIN_HEAD_RADIUS_CM, 6.5);
    assert_eq!(MAX_HEAD_RADIUS_CM, 11.5);
    assert_eq!(MIN_EAR_TILT_DEG, -45.0);
    assert_eq!(MAX_EAR_TILT_DEG, 45.0);
    assert_eq!(MIN_CROSSFEED_TRIM_DB, -18.0);
    assert_eq!(MAX_CROSSFEED_TRIM_DB, 18.0);
    assert_eq!(MIN_SPEAKER_DELAY_MS, 0.0);
    assert_eq!(MAX_SPEAKER_DELAY_MS, 50.0);
    assert_eq!(MIN_SPEAKER_TRIM_GAIN_DB, -24.0);
    assert_eq!(MAX_SPEAKER_TRIM_GAIN_DB, 12.0);
    assert_eq!(MIN_SAMPLE_RATE_HZ, 8_000);
    assert_eq!(MAX_SAMPLE_RATE_HZ, 384_000);
    assert_eq!(SPEED_OF_SOUND_M_PER_S, 343.0);
}

#[test]
fn normalize_azimuth_handles_wraparound_and_signed_zero() {
    let cases = [
        (0.0_f32, 0.0_f32),
        (-0.0_f32, 0.0_f32),
        (180.0_f32, 180.0_f32),
        (-180.0_f32, -180.0_f32),
        (360.0_f32, 0.0_f32),
        (-360.0_f32, 0.0_f32),
        (270.0_f32, -90.0_f32),
        (-270.0_f32, 90.0_f32),
        (540.0_f32, 180.0_f32),
        (-540.0_f32, -180.0_f32),
        (725.0_f32, 5.0_f32),
        (-725.0_f32, -5.0_f32),
    ];

    for (input, expected) in cases {
        let actual = normalize_azimuth_deg(input);
        assert!((actual - expected).abs() <= 1e-5);
        assert!((-180.0..=180.0).contains(&actual));
        if expected == 0.0 {
            assert!(actual.is_sign_positive());
        }
    }
}

#[test]
fn woodworth_itd_matches_analytical_sphere_model() {
    let profile = AnthropometricProfile {
        head_radius_cm: 8.75,
        ear_tilt_deg: 0.0,
        crossfeed_trim_db: 0.0,
    };
    let pose = ListenerHeadPose::default();
    let sample_rate_hz = 48_000_u32;

    let front: Result<BinauralCueSummary, BinauralPlannerError> = compute_binaural_cue_summary(
        0.0,
        0.0,
        BinauralDistanceMode::Off,
        pose,
        profile,
        sample_rate_hz,
    );
    assert!(front.is_ok());
    if let Ok(cue) = front {
        assert_eq!(cue.relative_azimuth_deg, 0.0);
        assert_eq!(cue.relative_elevation_deg, 0.0);
        assert_eq!(cue.itd_samples, 0.0);
        assert_eq!(cue.ild_db, 0.0);
        assert_eq!(cue.distance_attenuation_db, 0.0);
        assert!(cue.itd_samples.is_sign_positive());
        assert!(cue.ild_db.is_sign_positive());
    }

    let right_90 = compute_binaural_cue_summary(
        90.0,
        0.0,
        BinauralDistanceMode::Off,
        pose,
        profile,
        sample_rate_hz,
    );
    let expected_itd_90 = (0.0875_f32 / SPEED_OF_SOUND_M_PER_S)
        * (std::f32::consts::FRAC_PI_2 + 1.0)
        * sample_rate_hz as f32;
    assert!(right_90.is_ok());
    if let Ok(cue) = right_90 {
        assert!((cue.itd_samples - expected_itd_90).abs() <= 1e-3);
        assert!((cue.ild_db - 12.0).abs() <= 1e-3);
    }

    let right_96k =
        compute_binaural_cue_summary(90.0, 0.0, BinauralDistanceMode::Off, pose, profile, 96_000);
    assert!(right_96k.is_ok());
    if let (Ok(cue_48k), Ok(cue_96k)) = (right_90, right_96k) {
        assert!((cue_96k.itd_samples - 2.0 * cue_48k.itd_samples).abs() <= 1e-3);
        assert!((cue_96k.ild_db - cue_48k.ild_db).abs() <= 1e-5);
    }
}

#[test]
fn woodworth_itd_ild_head_radius_elevation_and_crossfeed_effects() {
    let pose = ListenerHeadPose::default();
    let small_head = AnthropometricProfile {
        head_radius_cm: MIN_HEAD_RADIUS_CM,
        ear_tilt_deg: 0.0,
        crossfeed_trim_db: 0.0,
    };
    let large_head = AnthropometricProfile {
        head_radius_cm: MAX_HEAD_RADIUS_CM,
        ear_tilt_deg: 0.0,
        crossfeed_trim_db: 0.0,
    };

    let small_cue = compute_binaural_cue_summary(
        60.0,
        0.0,
        BinauralDistanceMode::Near,
        pose,
        small_head,
        48_000,
    );
    let large_cue = compute_binaural_cue_summary(
        60.0,
        0.0,
        BinauralDistanceMode::Far,
        pose,
        large_head,
        48_000,
    );
    assert!(small_cue.is_ok());
    assert!(large_cue.is_ok());
    if let (Ok(s), Ok(l)) = (small_cue, large_cue) {
        assert!(l.itd_samples > s.itd_samples);
        assert!(l.ild_db > s.ild_db);
        assert_eq!(s.distance_attenuation_db, -1.5);
        assert_eq!(l.distance_attenuation_db, -9.0);
    }

    let elevated = compute_binaural_cue_summary(
        90.0,
        90.0,
        BinauralDistanceMode::Mid,
        pose,
        AnthropometricProfile::default(),
        48_000,
    );
    assert!(elevated.is_ok());
    if let Ok(cue) = elevated {
        assert!(cue.itd_samples.abs() <= 1e-4);
        assert!(cue.ild_db.abs() <= 1e-4);
        assert_eq!(cue.distance_attenuation_db, -4.5);
    }

    let high_crossfeed = AnthropometricProfile {
        head_radius_cm: 8.75,
        ear_tilt_deg: 0.0,
        crossfeed_trim_db: 6.0,
    };
    let neutral = compute_binaural_cue_summary(
        45.0,
        0.0,
        BinauralDistanceMode::Off,
        pose,
        AnthropometricProfile::default(),
        48_000,
    );
    let damped = compute_binaural_cue_summary(
        45.0,
        0.0,
        BinauralDistanceMode::Off,
        pose,
        high_crossfeed,
        48_000,
    );
    assert!(neutral.is_ok());
    assert!(damped.is_ok());
    if let (Ok(n), Ok(d)) = (neutral, damped) {
        assert!((n.itd_samples - d.itd_samples).abs() <= 1e-5);
        assert!(d.ild_db < n.ild_db);
    }
}

#[test]
fn head_pose_yaw_and_pitch_tracking_symmetry() {
    let profile = AnthropometricProfile {
        head_radius_cm: 8.75,
        ear_tilt_deg: 5.0,
        crossfeed_trim_db: 0.0,
    };
    let pose = ListenerHeadPose {
        yaw_deg: 150.0,
        pitch_deg: 15.0,
        roll_deg: -10.0,
    };
    let cue = compute_binaural_cue_summary(
        -170.0,
        85.0,
        BinauralDistanceMode::Near,
        pose,
        profile,
        48_000,
    );
    assert!(cue.is_ok());
    if let Ok(summary) = cue {
        assert!((summary.relative_azimuth_deg - 40.0).abs() <= 1e-4);
        assert!((summary.relative_elevation_deg - 75.0).abs() <= 1e-4);
        assert!(summary.itd_samples > 0.0);
        assert!(summary.ild_db > 0.0);
    }

    let clamped = compute_binaural_cue_summary(
        0.0,
        90.0,
        BinauralDistanceMode::Off,
        ListenerHeadPose {
            yaw_deg: 0.0,
            pitch_deg: -30.0,
            roll_deg: 0.0,
        },
        profile,
        48_000,
    );
    assert!(clamped.is_ok());
    if let Ok(summary) = clamped {
        assert_eq!(summary.relative_elevation_deg, 90.0);
    }
}

#[test]
fn cue_summary_rejects_non_finite_and_invalid_inputs() {
    let profile = AnthropometricProfile::default();
    let pose = ListenerHeadPose::default();

    let nan_az = compute_binaural_cue_summary(
        f32::NAN,
        0.0,
        BinauralDistanceMode::Off,
        pose,
        profile,
        48_000,
    );
    assert!(matches!(
        nan_az,
        Err(BinauralPlannerError::NonFiniteParameter(ref name)) if name == "source_azimuth_deg"
    ));

    let inf_yaw = compute_binaural_cue_summary(
        0.0,
        0.0,
        BinauralDistanceMode::Off,
        ListenerHeadPose {
            yaw_deg: f32::INFINITY,
            pitch_deg: 0.0,
            roll_deg: 0.0,
        },
        profile,
        48_000,
    );
    assert!(matches!(
        inf_yaw,
        Err(BinauralPlannerError::NonFiniteParameter(ref name)) if name == "head_pose.yaw_deg"
    ));

    let low_sr =
        compute_binaural_cue_summary(0.0, 0.0, BinauralDistanceMode::Off, pose, profile, 7_999);
    assert!(matches!(
        low_sr,
        Err(BinauralPlannerError::InvalidSampleRate(7_999))
    ));
}

#[test]
fn speaker_alignment_delays_handles_empty_single_and_surround_arrays() {
    let empty_result = compute_speaker_alignment_delays_ms(&BTreeMap::new());
    assert!(matches!(empty_result, Ok(ref map) if map.is_empty()));

    let mut single = BTreeMap::new();
    single.insert("M".to_string(), 2.5_f32);
    let single_result = compute_speaker_alignment_delays_ms(&single);
    assert!(single_result.is_ok());
    if let Ok(delays) = single_result {
        assert_eq!(delays.get("M"), Some(&0.0));
    }

    let mut distances = BTreeMap::new();
    distances.insert("L".to_string(), 3.43_f32);
    distances.insert("R".to_string(), 3.43_f32);
    distances.insert("C".to_string(), 2.43_f32);
    distances.insert("LS".to_string(), 1.715_f32);
    let result = compute_speaker_alignment_delays_ms(&distances);
    assert!(result.is_ok());
    if let Ok(delays) = result {
        assert_eq!(delays.get("L"), Some(&0.0));
        assert_eq!(delays.get("R"), Some(&0.0));
        if let Some(&c_delay) = delays.get("C") {
            let expected = (1.0_f32 / SPEED_OF_SOUND_M_PER_S) * 1000.0;
            assert!((c_delay - expected).abs() <= 1e-3);
        } else {
            assert!(delays.contains_key("C"));
        }
        if let Some(&ls_delay) = delays.get("LS") {
            assert!((ls_delay - 5.0).abs() <= 1e-3);
        } else {
            assert!(delays.contains_key("LS"));
        }
    }
}

#[test]
fn plan_speaker_array_calibration_applies_defaults_and_flags() {
    let mut distances = BTreeMap::new();
    distances.insert("L".to_string(), 4.0_f32);
    distances.insert("C".to_string(), 3.0_f32);
    distances.insert("R".to_string(), 4.0_f32);

    let mut trim_gains = BTreeMap::new();
    trim_gains.insert("C".to_string(), -0.0_f32);
    trim_gains.insert("R".to_string(), -1.5_f32);

    let mut polarity = BTreeMap::new();
    polarity.insert("R".to_string(), true);

    let mut muted = BTreeMap::new();
    muted.insert("C".to_string(), true);

    let result = plan_speaker_array_calibration(&distances, &trim_gains, &polarity, &muted);
    assert!(result.is_ok());
    if let Ok(entries) = result {
        assert_eq!(entries.len(), 3);
        if let Some(left) = entries.get("L") {
            assert_eq!(left.channel_id, "L");
            assert_eq!(left.trim_gain_db, 0.0);
            assert_eq!(left.delay_ms, 0.0);
            assert!(!left.invert_polarity);
            assert!(!left.muted);
        } else {
            assert!(entries.contains_key("L"));
        }
        if let Some(center) = entries.get("C") {
            assert!(center.trim_gain_db.is_sign_positive());
            assert!(center.delay_ms > 0.0);
            assert!(!center.invert_polarity);
            assert!(center.muted);
        } else {
            assert!(entries.contains_key("C"));
        }
        if let Some(right) = entries.get("R") {
            assert_eq!(right.trim_gain_db, -1.5);
            assert_eq!(right.delay_ms, 0.0);
            assert!(right.invert_polarity);
            assert!(!right.muted);
        } else {
            assert!(entries.contains_key("R"));
        }
    }
}

#[test]
fn speaker_calibration_rejects_out_of_range_and_invalid_entries() {
    let mut negative_dist = BTreeMap::new();
    negative_dist.insert("L".to_string(), -0.1_f32);
    assert!(matches!(
        compute_speaker_alignment_delays_ms(&negative_dist),
        Err(BinauralPlannerError::CalibrationOutOfRange(_))
    ));

    let mut excessive_span = BTreeMap::new();
    excessive_span.insert("Near".to_string(), 0.0_f32);
    excessive_span.insert("Far".to_string(), 20.0_f32);
    assert!(matches!(
        compute_speaker_alignment_delays_ms(&excessive_span),
        Err(BinauralPlannerError::CalibrationOutOfRange(_))
    ));

    let mut empty_id = BTreeMap::new();
    empty_id.insert(String::new(), 1.0_f32);
    assert!(matches!(
        compute_speaker_alignment_delays_ms(&empty_id),
        Err(BinauralPlannerError::CalibrationOutOfRange(_))
    ));

    let mut distances = BTreeMap::new();
    distances.insert("L".to_string(), 2.0_f32);
    let mut bad_trim = BTreeMap::new();
    bad_trim.insert("L".to_string(), MAX_SPEAKER_TRIM_GAIN_DB + 0.5);
    assert!(matches!(
        plan_speaker_array_calibration(&distances, &bad_trim, &BTreeMap::new(), &BTreeMap::new()),
        Err(BinauralPlannerError::CalibrationOutOfRange(_))
    ));

    let mut plan = BinauralHrtfPlan::default();
    plan.speaker_calibrations.insert(
        "L".to_string(),
        SpeakerCalibrationEntry {
            channel_id: "R".to_string(),
            trim_gain_db: 0.0,
            delay_ms: 0.0,
            invert_polarity: false,
            muted: false,
        },
    );
    assert!(matches!(
        validate_binaural_plan(&plan),
        Err(BinauralPlannerError::CalibrationOutOfRange(_))
    ));
}

#[test]
fn deterministic_json_encoding_and_round_trip() {
    let plan_a = build_surround_plan(false);
    let plan_b = build_surround_plan(true);

    let json_a = encode_binaural_plan_json(&plan_a);
    let json_b = encode_binaural_plan_json(&plan_b);
    assert!(json_a.is_ok());
    assert!(json_b.is_ok());

    if let (Ok(encoded_a), Ok(encoded_b)) = (json_a, json_b) {
        assert_eq!(encoded_a, encoded_b);
        assert!(!encoded_a.contains("-0"));
        assert!(encoded_a.contains(
            "\"bass\":\"off\",\"drums\":\"mid\",\"pad_rear\":\"far\",\"vocals\":\"near\""
        ));

        let decoded = decode_binaural_plan_json(&encoded_a);
        assert!(decoded.is_ok());
        if let Ok(parsed) = decoded {
            assert_eq!(parsed, plan_b);
            let reencoded = encode_binaural_plan_json(&parsed);
            assert_eq!(reencoded, Ok(encoded_a));
        }
    }
}

#[test]
fn json_round_trip_preserves_unicode_and_escaped_identifiers() {
    let mut plan = BinauralHrtfPlan::default();
    plan.object_distance_modes
        .insert("人声\"主唱\"\\1".to_string(), BinauralDistanceMode::Near);
    plan.speaker_calibrations.insert(
        "左前\tL".to_string(),
        SpeakerCalibrationEntry {
            channel_id: "左前\tL".to_string(),
            trim_gain_db: -3.25,
            delay_ms: 1.5,
            invert_polarity: true,
            muted: false,
        },
    );

    let encoded = encode_binaural_plan_json(&plan);
    assert!(encoded.is_ok());
    if let Ok(json) = encoded {
        let pretty = format!("  \n\t {json} \r\n ");
        let decoded = decode_binaural_plan_json(&pretty);
        assert!(decoded.is_ok());
        if let Ok(parsed) = decoded {
            assert_eq!(parsed, plan);
        }
    }
}

#[test]
fn json_decoder_rejects_malformed_and_invalid_payloads() {
    let baseline = encode_binaural_plan_json(&BinauralHrtfPlan::default());
    assert!(baseline.is_ok());

    if let Ok(valid_json) = baseline {
        let trailing = format!("{valid_json} extra");
        assert!(matches!(
            decode_binaural_plan_json(&trailing),
            Err(BinauralPlannerError::CodecError(_))
        ));

        let bad_mode = valid_json.replace(
            "\"object_distance_modes\":{}",
            "\"object_distance_modes\":{\"obj\":\"ultra\"}",
        );
        assert!(matches!(
            decode_binaural_plan_json(&bad_mode),
            Err(BinauralPlannerError::CodecError(_))
        ));

        let bad_version = valid_json.replace("\"schema_version\":1", "\"schema_version\":2");
        assert!(matches!(
            decode_binaural_plan_json(&bad_version),
            Err(BinauralPlannerError::UnsupportedSchemaVersion(2))
        ));

        let bad_type = valid_json.replace(
            "\"head_tracking_enabled\":false",
            "\"head_tracking_enabled\":\"no\"",
        );
        assert!(matches!(
            decode_binaural_plan_json(&bad_type),
            Err(BinauralPlannerError::CodecError(_))
        ));
    }

    assert!(matches!(
        decode_binaural_plan_json("{}"),
        Err(BinauralPlannerError::CodecError(_))
    ));
    assert!(matches!(
        decode_binaural_plan_json("{\"a\":\"\\u12\"}"),
        Err(BinauralPlannerError::CodecError(_))
    ));
}

#[test]
fn all_error_variants_display_simplified_chinese_messages() {
    let errors = [
        (
            BinauralPlannerError::UnsupportedSchemaVersion(9),
            "不支持的双耳规划器数据结构版本",
        ),
        (BinauralPlannerError::InvalidSampleRate(123), "无效的采样率"),
        (
            BinauralPlannerError::InvalidHeadRadius("3.0 cm".to_string()),
            "头径参数超出合法范围",
        ),
        (
            BinauralPlannerError::NonFiniteParameter("head_radius_cm".to_string()),
            "参数包含非有限数值",
        ),
        (
            BinauralPlannerError::CalibrationOutOfRange("延时超限".to_string()),
            "扬声器校准参数超出合法范围",
        ),
        (
            BinauralPlannerError::CodecError("字段缺失".to_string()),
            "双耳规划 JSON 编解码失败",
        ),
    ];

    for (err, expected_prefix) in errors {
        let message = err.to_string();
        assert!(contains_cjk(&message));
        assert!(message.contains(expected_prefix));
    }
}

#[test]
fn plan_validation_checks_loudness_ceiling_and_empty_object_keys() {
    let mut plan = BinauralHrtfPlan::default();
    plan.target_loudness_lkfs = -70.5;
    assert!(matches!(
        validate_binaural_plan(&plan),
        Err(BinauralPlannerError::CalibrationOutOfRange(_))
    ));

    let mut plan = BinauralHrtfPlan::default();
    plan.true_peak_ceiling_dbtp = 0.5;
    assert!(matches!(
        validate_binaural_plan(&plan),
        Err(BinauralPlannerError::CalibrationOutOfRange(_))
    ));

    let mut plan = BinauralHrtfPlan::default();
    plan.object_distance_modes
        .insert(String::new(), BinauralDistanceMode::Off);
    assert!(matches!(
        validate_binaural_plan(&plan),
        Err(BinauralPlannerError::CalibrationOutOfRange(_))
    ));

    let mut plan = BinauralHrtfPlan::default();
    plan.profile.ear_tilt_deg = MAX_EAR_TILT_DEG + 1.0;
    assert!(matches!(
        validate_binaural_plan(&plan),
        Err(BinauralPlannerError::CalibrationOutOfRange(_))
    ));

    let mut plan = BinauralHrtfPlan::default();
    plan.profile.crossfeed_trim_db = MIN_CROSSFEED_TRIM_DB - 1.0;
    assert!(matches!(
        validate_binaural_plan(&plan),
        Err(BinauralPlannerError::CalibrationOutOfRange(_))
    ));
}
