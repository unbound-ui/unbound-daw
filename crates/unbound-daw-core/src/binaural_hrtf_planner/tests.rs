use std::collections::BTreeMap;

use super::{
    AnthropometricProfile, BINAURAL_HRTF_PLANNER_KEY, BINAURAL_HRTF_SCHEMA_VERSION,
    BinauralDistanceMode, BinauralHrtfPlan, BinauralPlannerError, ListenerHeadPose,
    MAX_HEAD_RADIUS_CM, MAX_SPEAKER_DELAY_MS, MAX_SPEAKER_TRIM_GAIN_DB, MIN_HEAD_RADIUS_CM,
    MIN_SPEAKER_DELAY_MS, MIN_SPEAKER_TRIM_GAIN_DB, SpeakerCalibrationEntry,
    compute_binaural_cue_summary, compute_speaker_alignment_delays_ms, decode_binaural_plan_json,
    encode_binaural_plan_json, normalize_azimuth_deg, plan_speaker_array_calibration,
    validate_binaural_plan,
};

fn build_sample_plan() -> BinauralHrtfPlan {
    let mut object_distance_modes = BTreeMap::new();
    object_distance_modes.insert("obj_lead".to_string(), BinauralDistanceMode::Near);
    object_distance_modes.insert("obj_pad".to_string(), BinauralDistanceMode::Far);
    object_distance_modes.insert("obj_drum".to_string(), BinauralDistanceMode::Mid);

    let mut speaker_calibrations = BTreeMap::new();
    speaker_calibrations.insert(
        "L".to_string(),
        SpeakerCalibrationEntry {
            channel_id: "L".to_string(),
            trim_gain_db: -1.25,
            delay_ms: 2.5,
            invert_polarity: false,
            muted: false,
        },
    );
    speaker_calibrations.insert(
        "R".to_string(),
        SpeakerCalibrationEntry {
            channel_id: "R".to_string(),
            trim_gain_db: 0.5,
            delay_ms: 0.0,
            invert_polarity: true,
            muted: false,
        },
    );

    BinauralHrtfPlan {
        schema_version: BINAURAL_HRTF_SCHEMA_VERSION,
        sample_rate_hz: 48_000,
        head_tracking_enabled: true,
        profile: AnthropometricProfile {
            head_radius_cm: 8.75,
            ear_tilt_deg: 2.0,
            crossfeed_trim_db: -1.0,
        },
        object_distance_modes,
        speaker_calibrations,
        target_loudness_lkfs: -18.0,
        true_peak_ceiling_dbtp: -1.0,
    }
}

#[test]
fn constants_match_rfc_contract() {
    assert_eq!(BINAURAL_HRTF_PLANNER_KEY, "binaural_hrtf_planner_v1");
    assert_eq!(BINAURAL_HRTF_SCHEMA_VERSION, 1);
    assert_eq!(MIN_HEAD_RADIUS_CM, 6.5);
    assert_eq!(MAX_HEAD_RADIUS_CM, 11.5);
}

#[test]
fn head_radius_boundary_validation() {
    let mut plan = BinauralHrtfPlan::default();
    plan.profile.head_radius_cm = MIN_HEAD_RADIUS_CM;
    assert!(validate_binaural_plan(&plan).is_ok());

    plan.profile.head_radius_cm = MAX_HEAD_RADIUS_CM;
    assert!(validate_binaural_plan(&plan).is_ok());

    plan.profile.head_radius_cm = 6.49;
    let low_err = validate_binaural_plan(&plan);
    assert!(matches!(
        low_err,
        Err(BinauralPlannerError::InvalidHeadRadius(_))
    ));

    plan.profile.head_radius_cm = 11.51;
    let high_err = validate_binaural_plan(&plan);
    assert!(matches!(
        high_err,
        Err(BinauralPlannerError::InvalidHeadRadius(_))
    ));
}

#[test]
fn woodworth_itd_positive_negative_azimuth_symmetry() {
    let pose = ListenerHeadPose::default();
    let profile = AnthropometricProfile::default();

    let angles = [0.0_f32, 15.0, 30.0, 45.0, 60.0, 90.0, 120.0, 150.0];
    for angle in angles {
        let pos = compute_binaural_cue_summary(
            angle,
            0.0,
            BinauralDistanceMode::Off,
            pose,
            profile,
            48_000,
        );
        let neg = compute_binaural_cue_summary(
            -angle,
            0.0,
            BinauralDistanceMode::Off,
            pose,
            profile,
            48_000,
        );
        assert!(pos.is_ok());
        assert!(neg.is_ok());
        if let (Ok(p), Ok(n)) = (pos, neg) {
            assert!((p.itd_samples + n.itd_samples).abs() <= 1e-4);
            assert!((p.ild_db + n.ild_db).abs() <= 1e-4);
            if angle > 0.0 {
                assert!(p.itd_samples > 0.0);
                assert!(p.ild_db > 0.0);
            }
        }
    }
}

#[test]
fn woodworth_itd_matches_spherical_head_reference() {
    let pose = ListenerHeadPose::default();
    let profile = AnthropometricProfile {
        head_radius_cm: 8.75,
        ear_tilt_deg: 0.0,
        crossfeed_trim_db: 0.0,
    };
    let summary =
        compute_binaural_cue_summary(90.0, 0.0, BinauralDistanceMode::Off, pose, profile, 48_000);
    assert!(summary.is_ok());
    if let Ok(cue) = summary {
        let ref_sec = (0.0875_f32 / 343.0_f32) * (std::f32::consts::FRAC_PI_2 + 1.0);
        let ref_samples = ref_sec * 48_000.0;
        assert!((cue.itd_samples - ref_samples).abs() <= 1e-4);
    }
}

#[test]
fn head_tracking_yaw_wraparound_no_jump() {
    assert!((normalize_azimuth_deg(180.0) - 180.0).abs() <= 1e-5);
    assert!((normalize_azimuth_deg(-180.0) + 180.0).abs() <= 1e-5);
    assert!((normalize_azimuth_deg(181.0) + 179.0).abs() <= 1e-5);
    assert!((normalize_azimuth_deg(-181.0) - 179.0).abs() <= 1e-5);

    let profile = AnthropometricProfile::default();
    let left_edge = compute_binaural_cue_summary(
        179.5,
        0.0,
        BinauralDistanceMode::Off,
        ListenerHeadPose {
            yaw_deg: 0.0,
            pitch_deg: 0.0,
            roll_deg: 0.0,
        },
        profile,
        48_000,
    );
    let right_edge = compute_binaural_cue_summary(
        -179.5,
        0.0,
        BinauralDistanceMode::Off,
        ListenerHeadPose {
            yaw_deg: 0.0,
            pitch_deg: 0.0,
            roll_deg: 0.0,
        },
        profile,
        48_000,
    );
    assert!(left_edge.is_ok());
    assert!(right_edge.is_ok());
    if let (Ok(l), Ok(r)) = (left_edge, right_edge) {
        assert!((-180.0..=180.0).contains(&l.relative_azimuth_deg));
        assert!((-180.0..=180.0).contains(&r.relative_azimuth_deg));
        assert!((l.itd_samples + r.itd_samples).abs() <= 1e-4);
        assert!(l.itd_samples.abs() < 0.5);
        assert!(r.itd_samples.abs() < 0.5);
    }

    let tracked = compute_binaural_cue_summary(
        90.0,
        0.0,
        BinauralDistanceMode::Off,
        ListenerHeadPose {
            yaw_deg: -90.0,
            pitch_deg: 0.0,
            roll_deg: 0.0,
        },
        profile,
        48_000,
    );
    assert!(tracked.is_ok());
    if let Ok(cue) = tracked {
        assert!((-180.0..=180.0).contains(&cue.relative_azimuth_deg));
        assert!(cue.itd_samples.abs() <= 1e-4);
    }
}

#[test]
fn distance_modes_attenuate_monotonically() {
    let pose = ListenerHeadPose::default();
    let profile = AnthropometricProfile::default();

    let off =
        compute_binaural_cue_summary(30.0, 0.0, BinauralDistanceMode::Off, pose, profile, 48_000);
    let near =
        compute_binaural_cue_summary(30.0, 0.0, BinauralDistanceMode::Near, pose, profile, 48_000);
    let mid =
        compute_binaural_cue_summary(30.0, 0.0, BinauralDistanceMode::Mid, pose, profile, 48_000);
    let far =
        compute_binaural_cue_summary(30.0, 0.0, BinauralDistanceMode::Far, pose, profile, 48_000);

    assert!(off.is_ok() && near.is_ok() && mid.is_ok() && far.is_ok());
    if let (Ok(o), Ok(n), Ok(m), Ok(f)) = (off, near, mid, far) {
        assert_eq!(o.distance_attenuation_db, 0.0);
        assert!(o.distance_attenuation_db > n.distance_attenuation_db);
        assert!(n.distance_attenuation_db > m.distance_attenuation_db);
        assert!(m.distance_attenuation_db > f.distance_attenuation_db);
    }
}

#[test]
fn speaker_calibration_delay_and_gain_bounds() {
    let mut plan = BinauralHrtfPlan::default();
    plan.speaker_calibrations.insert(
        "C".to_string(),
        SpeakerCalibrationEntry {
            channel_id: "C".to_string(),
            trim_gain_db: MIN_SPEAKER_TRIM_GAIN_DB,
            delay_ms: MIN_SPEAKER_DELAY_MS,
            invert_polarity: false,
            muted: false,
        },
    );
    assert!(validate_binaural_plan(&plan).is_ok());

    plan.speaker_calibrations.insert(
        "C".to_string(),
        SpeakerCalibrationEntry {
            channel_id: "C".to_string(),
            trim_gain_db: MAX_SPEAKER_TRIM_GAIN_DB,
            delay_ms: MAX_SPEAKER_DELAY_MS,
            invert_polarity: false,
            muted: false,
        },
    );
    assert!(validate_binaural_plan(&plan).is_ok());

    plan.speaker_calibrations.insert(
        "C".to_string(),
        SpeakerCalibrationEntry {
            channel_id: "C".to_string(),
            trim_gain_db: 0.0,
            delay_ms: 50.01,
            invert_polarity: false,
            muted: false,
        },
    );
    assert!(matches!(
        validate_binaural_plan(&plan),
        Err(BinauralPlannerError::CalibrationOutOfRange(_))
    ));

    plan.speaker_calibrations.insert(
        "C".to_string(),
        SpeakerCalibrationEntry {
            channel_id: "C".to_string(),
            trim_gain_db: -24.01,
            delay_ms: 5.0,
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
fn speaker_alignment_computes_farthest_zero_delay() {
    let mut distances = BTreeMap::new();
    distances.insert("L".to_string(), 2.0);
    distances.insert("C".to_string(), 1.657);
    distances.insert("R".to_string(), 2.0);

    let delays = compute_speaker_alignment_delays_ms(&distances);
    assert!(delays.is_ok());
    if let Ok(map) = delays {
        assert_eq!(map.get("L"), Some(&0.0));
        assert_eq!(map.get("R"), Some(&0.0));
        if let Some(c_delay) = map.get("C") {
            assert!((c_delay - 1.0).abs() <= 1e-3);
        } else {
            assert!(false);
        }
    }
}

#[test]
fn plan_speaker_array_calibration_merges_flags_and_rejects_excess_delay() {
    let mut distances = BTreeMap::new();
    distances.insert("L".to_string(), 3.0);
    distances.insert("SL".to_string(), 1.285);

    let mut gains = BTreeMap::new();
    gains.insert("SL".to_string(), -2.0);

    let mut polarity = BTreeMap::new();
    polarity.insert("SL".to_string(), true);

    let mut muted = BTreeMap::new();
    muted.insert("L".to_string(), true);

    let result = plan_speaker_array_calibration(&distances, &gains, &polarity, &muted);
    assert!(result.is_ok());
    if let Ok(entries) = result {
        if let Some(l) = entries.get("L") {
            assert_eq!(l.delay_ms, 0.0);
            assert_eq!(l.trim_gain_db, 0.0);
            assert!(!l.invert_polarity);
            assert!(l.muted);
        }
        if let Some(sl) = entries.get("SL") {
            assert!((sl.delay_ms - 5.0).abs() <= 1e-3);
            assert_eq!(sl.trim_gain_db, -2.0);
            assert!(sl.invert_polarity);
            assert!(!sl.muted);
        }
    }

    distances.insert("FAR".to_string(), 20.0);
    assert!(matches!(
        plan_speaker_array_calibration(&distances, &gains, &polarity, &muted),
        Err(BinauralPlannerError::CalibrationOutOfRange(_))
    ));
}

#[test]
fn json_round_trip_is_byte_deterministic() {
    let plan = build_sample_plan();
    let encoded_a = encode_binaural_plan_json(&plan);
    assert!(encoded_a.is_ok());
    if let Ok(json_a) = encoded_a {
        let decoded = decode_binaural_plan_json(&json_a);
        assert!(decoded.is_ok());
        if let Ok(round_tripped) = decoded {
            assert_eq!(round_tripped, plan);
            let encoded_b = encode_binaural_plan_json(&round_tripped);
            assert!(encoded_b.is_ok());
            if let Ok(json_b) = encoded_b {
                assert_eq!(json_a, json_b);
            }
        }
    }
}

#[test]
fn negative_zero_normalizes_in_json_codec() {
    let mut plan = BinauralHrtfPlan::default();
    plan.profile.ear_tilt_deg = -0.0;
    plan.profile.crossfeed_trim_db = -0.0;
    plan.speaker_calibrations.insert(
        "L".to_string(),
        SpeakerCalibrationEntry {
            channel_id: "L".to_string(),
            trim_gain_db: -0.0,
            delay_ms: -0.0,
            invert_polarity: false,
            muted: false,
        },
    );

    let encoded = encode_binaural_plan_json(&plan);
    assert!(encoded.is_ok());
    if let Ok(json) = encoded {
        assert!(!json.contains("-0"));
        assert!(decode_binaural_plan_json(&json).is_ok());
    }
}

#[test]
fn rejects_non_finite_parameters() {
    let pose = ListenerHeadPose::default();
    let profile = AnthropometricProfile::default();

    assert!(matches!(
        compute_binaural_cue_summary(
            f32::NAN,
            0.0,
            BinauralDistanceMode::Off,
            pose,
            profile,
            48_000
        ),
        Err(BinauralPlannerError::NonFiniteParameter(_))
    ));
    assert!(matches!(
        compute_binaural_cue_summary(
            0.0,
            f32::INFINITY,
            BinauralDistanceMode::Off,
            pose,
            profile,
            48_000
        ),
        Err(BinauralPlannerError::NonFiniteParameter(_))
    ));

    let mut plan = BinauralHrtfPlan::default();
    plan.target_loudness_lkfs = f32::NEG_INFINITY;
    assert!(matches!(
        validate_binaural_plan(&plan),
        Err(BinauralPlannerError::NonFiniteParameter(_))
    ));
}

#[test]
fn rejects_invalid_schema_version_and_sample_rate() {
    let mut plan = BinauralHrtfPlan::default();
    plan.schema_version = 2;
    assert!(matches!(
        validate_binaural_plan(&plan),
        Err(BinauralPlannerError::UnsupportedSchemaVersion(2))
    ));

    plan.schema_version = BINAURAL_HRTF_SCHEMA_VERSION;
    plan.sample_rate_hz = 0;
    assert!(matches!(
        validate_binaural_plan(&plan),
        Err(BinauralPlannerError::InvalidSampleRate(0))
    ));

    plan.sample_rate_hz = 500_000;
    assert!(matches!(
        validate_binaural_plan(&plan),
        Err(BinauralPlannerError::InvalidSampleRate(500_000))
    ));
}

#[test]
fn error_messages_are_simplified_chinese() {
    let errors = [
        BinauralPlannerError::UnsupportedSchemaVersion(99),
        BinauralPlannerError::InvalidSampleRate(123),
        BinauralPlannerError::InvalidHeadRadius("测试".to_string()),
        BinauralPlannerError::NonFiniteParameter("head_radius_cm".to_string()),
        BinauralPlannerError::CalibrationOutOfRange("测试".to_string()),
        BinauralPlannerError::CodecError("测试".to_string()),
    ];
    for err in errors {
        let text = err.to_string();
        assert!(text.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
    }
}

#[test]
fn crossfeed_trim_reduces_ild_while_preserving_symmetry() {
    let pose = ListenerHeadPose::default();
    let neutral = AnthropometricProfile {
        head_radius_cm: 8.75,
        ear_tilt_deg: 0.0,
        crossfeed_trim_db: 0.0,
    };
    let stronger = AnthropometricProfile {
        head_radius_cm: 8.75,
        ear_tilt_deg: 0.0,
        crossfeed_trim_db: 6.0,
    };

    let c0 =
        compute_binaural_cue_summary(45.0, 0.0, BinauralDistanceMode::Off, pose, neutral, 48_000);
    let c1 =
        compute_binaural_cue_summary(45.0, 0.0, BinauralDistanceMode::Off, pose, stronger, 48_000);
    assert!(c0.is_ok() && c1.is_ok());
    if let (Ok(base), Ok(damped)) = (c0, c1) {
        assert!(damped.ild_db < base.ild_db);
        assert!(damped.ild_db > 0.0);
    }
}
