use super::*;

#[test]
fn deterministic_seed_reproduces_identical_plan_and_digest() {
    let config = CloudPlannerConfig {
        seed: 42,
        density_hz: 24.0,
        grain_duration_ms: 120.0,
        position_norm: 0.45,
        position_spray: 0.25,
        pitch_jitter_semitones: 5.0,
        pan_spray: 0.8,
        window_shape: GrainWindowShape::Tukey,
        frozen: false,
    };
    let plan_a = GranularCloudPlan::plan_window(48_000, 48_000, config);
    let plan_b = GranularCloudPlan::plan_window(48_000, 48_000, config);
    assert!(plan_a.is_ok());
    assert!(plan_b.is_ok());
    let (Ok(a), Ok(b)) = (plan_a, plan_b) else {
        return;
    };
    assert_eq!(a, b);
    assert_eq!(a.deterministic_digest_hex(), b.deterministic_digest_hex());
    assert_eq!(a.events.len(), 24);
    assert!(!a.truncated_by_limit);

    let mut other_config = config;
    other_config.seed = 43;
    let plan_c = GranularCloudPlan::plan_window(48_000, 48_000, other_config);
    assert!(plan_c.is_ok());
    let Ok(c) = plan_c else {
        return;
    };
    assert_ne!(a.deterministic_digest_hex(), c.deterministic_digest_hex());
}

#[test]
fn zero_seed_and_frozen_mode_are_deterministic() {
    let config = CloudPlannerConfig {
        seed: 0,
        density_hz: 10.0,
        grain_duration_ms: 50.0,
        position_norm: 0.72,
        position_spray: 0.4,
        pitch_jitter_semitones: 0.0,
        pan_spray: 0.5,
        window_shape: GrainWindowShape::Hann,
        frozen: true,
    };
    let result = GranularCloudPlan::plan_window(48_000, 48_000, config);
    assert!(result.is_ok());
    let Ok(plan) = result else {
        return;
    };
    assert_eq!(plan.events.len(), 10);
    for (idx, event) in plan.events.iter().enumerate() {
        assert_eq!(event.index as usize, idx);
        assert!((event.read_position_norm - 0.72).abs() <= 1.0e-6);
        assert!((event.playback_rate - 1.0).abs() <= 1.0e-6);
    }
}

#[test]
fn window_shapes_parse_label_and_evaluate_within_unit_interval() {
    for shape in GrainWindowShape::all() {
        assert_eq!(GrainWindowShape::parse_key(shape.as_str()), Ok(shape));
        assert!(!shape.label_zh().is_empty());
        assert!(shape.label_zh().chars().any(|c| !c.is_ascii()));
        for step in 0..=10 {
            let phase = step as f32 / 10.0;
            let amp = shape.evaluate(phase);
            assert!(amp.is_finite());
            assert!((0.0..=1.0).contains(&amp));
        }
        let mid = shape.evaluate(0.5);
        assert!(mid > 0.99);
    }
    assert_eq!(GrainWindowShape::Hann.evaluate(0.0), 0.0);
    assert_eq!(GrainWindowShape::Hann.evaluate(1.0), 0.0);
    assert_eq!(GrainWindowShape::Triangle.evaluate(0.0), 0.0);
    assert_eq!(GrainWindowShape::Triangle.evaluate(1.0), 0.0);
    assert!(GrainWindowShape::parse_key("unknown_win").is_err());
}

#[test]
fn max_planned_grains_limit_truncates_safely() {
    let config = CloudPlannerConfig {
        seed: 7,
        density_hz: 200.0,
        grain_duration_ms: 20.0,
        position_norm: 0.5,
        position_spray: 0.1,
        pitch_jitter_semitones: 2.0,
        pan_spray: 0.5,
        window_shape: GrainWindowShape::Gaussian,
        frozen: false,
    };
    let result = GranularCloudPlan::plan_window(48_000, 48_000 * 10, config);
    assert!(result.is_ok());
    let Ok(plan) = result else {
        return;
    };
    assert_eq!(plan.events.len(), MAX_PLANNED_GRAINS);
    assert!(plan.truncated_by_limit);
    assert!(plan.validate().is_ok());
}

#[test]
fn zero_density_produces_empty_valid_plan() {
    let config = CloudPlannerConfig {
        density_hz: 0.0,
        ..CloudPlannerConfig::default()
    };
    let result = GranularCloudPlan::plan_window(44_100, 44_100, config);
    assert!(result.is_ok());
    let Ok(plan) = result else {
        return;
    };
    assert!(plan.events.is_empty());
    assert!(!plan.truncated_by_limit);
    assert!(plan.validate().is_ok());
}

#[test]
fn nan_inf_and_out_of_range_values_are_rejected_or_sanitized() {
    let bad = CloudPlannerConfig {
        seed: 99,
        density_hz: f32::NAN,
        grain_duration_ms: 9999.0,
        position_norm: f32::INFINITY,
        position_spray: -2.0,
        pitch_jitter_semitones: 100.0,
        pan_spray: f32::NEG_INFINITY,
        window_shape: GrainWindowShape::Hamming,
        frozen: false,
    };
    assert!(bad.validate().is_err());
    assert!(GranularCloudPlan::plan_window(48_000, 48_000, bad).is_err());

    let sanitized_plan = GranularCloudPlan::plan_window_sanitized(48_000, 48_000, bad);
    assert!(sanitized_plan.is_ok());
    let Ok(plan) = sanitized_plan else {
        return;
    };
    assert!(plan.validate().is_ok());
    assert_eq!(plan.config.grain_duration_ms, MAX_GRAIN_DURATION_MS);
    assert_eq!(plan.config.position_spray, 0.0);
    assert_eq!(
        plan.config.pitch_jitter_semitones,
        MAX_PITCH_JITTER_SEMITONES
    );
    assert_eq!(canonical_f32(-0.0), 0.0);
    assert_eq!(canonical_f32(1.0e-25), 0.0);
    assert_eq!(canonical_f32(f32::NAN), 0.0);
    assert_eq!(canonical_f32(f32::INFINITY), 0.0);
    assert!(GranularCloudPlan::plan_window(100, 48_000, CloudPlannerConfig::default()).is_err());
    assert!(GranularCloudPlan::plan_window(48_000, 0, CloudPlannerConfig::default()).is_err());
}

#[test]
fn canonical_json_roundtrip_and_extra_fields_storage() {
    let config = CloudPlannerConfig {
        seed: 123_456_789,
        density_hz: 12.5,
        grain_duration_ms: 150.0,
        position_norm: 0.3,
        position_spray: 0.2,
        pitch_jitter_semitones: 7.0,
        pan_spray: 0.9,
        window_shape: GrainWindowShape::Triangle,
        frozen: false,
    };
    let result = GranularCloudPlan::plan_window(48_000, 96_000, config);
    assert!(result.is_ok());
    let Ok(plan) = result else {
        return;
    };
    let json_a = plan.to_json();
    assert!(json_a.is_ok());
    let Ok(raw_a) = json_a else {
        return;
    };
    let decoded_res = GranularCloudPlan::from_json(&raw_a);
    assert!(decoded_res.is_ok());
    let Ok(decoded) = decoded_res else {
        return;
    };
    assert_eq!(decoded, plan);
    assert_eq!(
        decoded.deterministic_digest_hex(),
        plan.deterministic_digest_hex()
    );
    let json_b = decoded.to_json();
    assert_eq!(json_b, Ok(raw_a));

    let mut extra = BTreeMap::new();
    extra.insert("unrelated_key".to_owned(), "keep".to_owned());
    assert!(plan.store_into_extra_fields(&mut extra).is_ok());
    assert_eq!(extra.get("unrelated_key"), Some(&"keep".to_owned()));
    assert!(extra.contains_key(GRANULAR_CLOUD_PLANNER_STORAGE_KEY));
    let loaded = GranularCloudPlan::load_from_extra_fields(&extra);
    assert_eq!(loaded, Ok(Some(plan)));
}

#[test]
fn json_decoder_rejects_malformed_or_invalid_payloads() {
    assert!(GranularCloudPlan::from_json("[]").is_err());
    assert!(GranularCloudPlan::from_json("{}").is_err());
    assert!(GranularCloudPlan::from_json("{\"schema_version\":2}").is_err());
    let valid_plan = GranularCloudPlan::plan_window(48_000, 48_000, CloudPlannerConfig::default());
    assert!(valid_plan.is_ok());
    let Ok(plan) = valid_plan else {
        return;
    };
    let Ok(raw) = plan.to_json() else {
        return;
    };
    let trailing = format!("{raw} trailing");
    assert!(GranularCloudPlan::from_json(&trailing).is_err());
    let wrong_version = raw.replace("\"schema_version\":1", "\"schema_version\":99");
    assert!(matches!(
        GranularCloudPlan::from_json(&wrong_version),
        Err(GranularCloudPlannerError::UnsupportedSchemaVersion {
            found: 99,
            expected: 1
        })
    ));
}

#[test]
fn error_messages_are_simplified_chinese_and_implement_std_error() {
    let errors = [
        GranularCloudPlannerError::UnsupportedSchemaVersion {
            found: 2,
            expected: 1,
        },
        GranularCloudPlannerError::InvalidSampleRate {
            sample_rate_hz: 1000,
        },
        GranularCloudPlannerError::InvalidWindowFrames { window_frames: 0 },
        GranularCloudPlannerError::NonFiniteValue {
            field: "density_hz".to_owned(),
        },
        GranularCloudPlannerError::OutOfRange {
            field: "pan_spray".to_owned(),
            value: 2.0,
            min: 0.0,
            max: 1.0,
        },
        GranularCloudPlannerError::TooManyGrains {
            count: 2048,
            max: MAX_PLANNED_GRAINS,
        },
        GranularCloudPlannerError::InvalidGrainEvent {
            index: 0,
            reason: "测试原因".to_owned(),
        },
        GranularCloudPlannerError::UnknownWindowShape {
            value: "bad".to_owned(),
        },
        GranularCloudPlannerError::InvalidJson {
            reason: "格式错误".to_owned(),
        },
        GranularCloudPlannerError::InvalidProjectField {
            key: "bad_key".to_owned(),
        },
    ];
    for err in &errors {
        let message = err.to_string();
        assert!(!message.is_empty());
        assert!(message.chars().any(|c| !c.is_ascii()));
        let as_std: &dyn Error = err;
        assert!(!as_std.to_string().is_empty());
    }
}
