use super::{
    AtmosphereCondition, DistanceAttenuationConfig, DistanceRolloffModel, NearFieldProtectionMode,
    SpatialDistanceSceneSpec, SpatialDistanceSpecError, compute_iso9613_attenuation_db_per_meter,
    compute_iso9613_relaxation_state, evaluate_air_absorption_filter,
    evaluate_distance_attenuation,
};

#[test]
fn test_inverse_square_six_db_per_doubling() -> Result<(), String> {
    let mut cfg = DistanceAttenuationConfig::studio_default();
    cfg.near_field_mode = NearFieldProtectionMode::HardClamp;
    cfg.model = DistanceRolloffModel::InverseSquare;
    cfg.ref_distance_m = 1.0;

    let d1 = evaluate_distance_attenuation(1, 1.0, &cfg).map_err(|e| e.message_zh())?;
    let d2 = evaluate_distance_attenuation(1, 2.0, &cfg).map_err(|e| e.message_zh())?;
    let d4 = evaluate_distance_attenuation(1, 4.0, &cfg).map_err(|e| e.message_zh())?;
    let d8 = evaluate_distance_attenuation(1, 8.0, &cfg).map_err(|e| e.message_zh())?;

    assert!((d1.distance_gain_db - 0.0).abs() < 1e-9);
    assert!((d2.distance_gain_db - (-6.020599913279624)).abs() < 1e-6);
    assert!((d4.distance_gain_db - (-12.041199826559248)).abs() < 1e-6);
    assert!((d8.distance_gain_db - (-18.06179973983887)).abs() < 1e-6);
    assert!((d2.distance_gain_linear - 0.5).abs() < 1e-6);
    assert!((d4.distance_gain_linear - 0.25).abs() < 1e-6);
    Ok(())
}

#[test]
fn test_iso9613_standard_atmosphere_monotonic_frequency() -> Result<(), String> {
    let atm = AtmosphereCondition::standard_studio();
    let a1k = compute_iso9613_attenuation_db_per_meter(1000.0, &atm).map_err(|e| e.message_zh())?;
    let a4k = compute_iso9613_attenuation_db_per_meter(4000.0, &atm).map_err(|e| e.message_zh())?;
    let a8k = compute_iso9613_attenuation_db_per_meter(8000.0, &atm).map_err(|e| e.message_zh())?;
    let a16k =
        compute_iso9613_attenuation_db_per_meter(16000.0, &atm).map_err(|e| e.message_zh())?;

    assert!(a1k > 0.002 && a1k < 0.010);
    assert!(a4k > 0.020 && a4k < 0.050);
    assert!(a8k > 0.080 && a8k < 0.160);
    assert!(a16k > 0.250 && a16k < 0.550);
    assert!(a1k < a4k && a4k < a8k && a8k < a16k);
    Ok(())
}

#[test]
fn test_iso9613_humidity_and_temperature_sensitivity() -> Result<(), String> {
    let dry = AtmosphereCondition::dry_concert_hall();
    let humid = AtmosphereCondition::humid_outdoor();

    let state_dry = compute_iso9613_relaxation_state(&dry).map_err(|e| e.message_zh())?;
    let state_humid = compute_iso9613_relaxation_state(&humid).map_err(|e| e.message_zh())?;

    assert!(state_dry.oxygen_relaxation_hz > 0.0);
    assert!(state_dry.nitrogen_relaxation_hz > 0.0);
    assert!(state_humid.water_vapor_molar_percent > state_dry.water_vapor_molar_percent);

    let alpha_dry_8k =
        compute_iso9613_attenuation_db_per_meter(8000.0, &dry).map_err(|e| e.message_zh())?;
    let alpha_humid_8k =
        compute_iso9613_attenuation_db_per_meter(8000.0, &humid).map_err(|e| e.message_zh())?;
    assert!((alpha_dry_8k - alpha_humid_8k).abs() > 1e-3);
    assert!(alpha_dry_8k > alpha_humid_8k);
    Ok(())
}

#[test]
fn test_air_absorption_one_pole_filter_stability_and_cutoff() -> Result<(), String> {
    let cfg = DistanceAttenuationConfig::studio_default();
    let near = evaluate_air_absorption_filter(2.0, &cfg).map_err(|e| e.message_zh())?;
    let mid = evaluate_air_absorption_filter(20.0, &cfg).map_err(|e| e.message_zh())?;
    let far = evaluate_air_absorption_filter(80.0, &cfg).map_err(|e| e.message_zh())?;

    assert!(near.equivalent_lpf_cutoff_hz > mid.equivalent_lpf_cutoff_hz);
    assert!(mid.equivalent_lpf_cutoff_hz > far.equivalent_lpf_cutoff_hz);

    for spec in [&near, &mid, &far] {
        assert!((spec.one_pole_b0 + spec.one_pole_a1 - 1.0).abs() < 1e-12);
        assert!(spec.one_pole_a1 >= 0.0 && spec.one_pole_a1 < 1.0);
        assert!(spec.one_pole_b0 > 0.0 && spec.one_pole_b0 <= 1.0);
        assert_eq!(spec.total_loss_db_by_band_hz.len(), 9);
    }
    Ok(())
}

#[test]
fn test_near_field_hard_clamp_prevents_singularity() -> Result<(), String> {
    let mut cfg = DistanceAttenuationConfig::studio_default();
    cfg.near_field_mode = NearFieldProtectionMode::HardClamp;
    cfg.ref_distance_m = 1.2;

    let zero_eval = evaluate_distance_attenuation(7, 0.0, &cfg).map_err(|e| e.message_zh())?;
    let tiny_eval = evaluate_distance_attenuation(7, 0.02, &cfg).map_err(|e| e.message_zh())?;

    assert!(zero_eval.near_field.triggered);
    assert!(tiny_eval.near_field.triggered);
    assert!((zero_eval.effective_distance_m - 1.2).abs() < 1e-9);
    assert!(zero_eval.distance_gain_db.is_finite());
    assert!(zero_eval.distance_gain_db <= cfg.max_gain_db);
    assert!(
        zero_eval
            .near_field
            .diagnostic_zh
            .contains("近场硬钳位保护")
    );
    Ok(())
}

#[test]
fn test_near_field_soft_knee_monotonic_and_smooth() -> Result<(), String> {
    let mut cfg = DistanceAttenuationConfig::studio_default();
    cfg.near_field_mode = NearFieldProtectionMode::SoftKnee;
    cfg.ref_distance_m = 1.0;
    cfg.near_field_knee_m = 0.4;

    let distances = [0.0, 0.1, 0.3, 0.6, 1.0, 1.4, 2.0, 4.0];
    let mut prev_eff = 0.0;
    for (idx, dist) in distances.iter().enumerate() {
        let eval = evaluate_distance_attenuation(2, *dist, &cfg).map_err(|e| e.message_zh())?;
        assert!(eval.effective_distance_m >= cfg.min_safe_distance_m);
        if idx > 0 {
            assert!(eval.effective_distance_m > prev_eff);
        }
        prev_eff = eval.effective_distance_m;
    }
    Ok(())
}

#[test]
fn test_near_field_shelf_compensation_bounds() -> Result<(), String> {
    let mut cfg = DistanceAttenuationConfig::studio_default();
    cfg.near_field_mode = NearFieldProtectionMode::NearFieldShelf;
    cfg.ref_distance_m = 1.0;

    let close = evaluate_distance_attenuation(3, 0.2, &cfg).map_err(|e| e.message_zh())?;
    let far = evaluate_distance_attenuation(3, 5.0, &cfg).map_err(|e| e.message_zh())?;

    assert!(close.near_field.triggered);
    assert!(close.near_field.proximity_low_shelf_db > 0.0);
    assert!(close.near_field.proximity_low_shelf_db <= 6.0);
    assert!(close.near_field.diagnostic_zh.contains("近场架式补偿保护"));

    assert!(!far.near_field.triggered);
    assert!((far.near_field.proximity_low_shelf_db - 0.0).abs() < 1e-12);
    assert!(far.near_field.diagnostic_zh.contains("未触发近场滚降保护"));
    Ok(())
}

#[test]
fn test_linear_and_clamped_rolloff_models() -> Result<(), String> {
    let mut cfg_clamped = DistanceAttenuationConfig::studio_default();
    cfg_clamped.model = DistanceRolloffModel::InverseClamped;
    cfg_clamped.near_field_mode = NearFieldProtectionMode::HardClamp;
    cfg_clamped.ref_distance_m = 1.0;
    cfg_clamped.max_distance_m = 10.0;

    let at_max =
        evaluate_distance_attenuation(4, 10.0, &cfg_clamped).map_err(|e| e.message_zh())?;
    let beyond =
        evaluate_distance_attenuation(4, 50.0, &cfg_clamped).map_err(|e| e.message_zh())?;
    assert!((at_max.distance_gain_db - beyond.distance_gain_db).abs() < 1e-9);

    let mut cfg_linear = DistanceAttenuationConfig::studio_default();
    cfg_linear.model = DistanceRolloffModel::LinearRolloff;
    cfg_linear.near_field_mode = NearFieldProtectionMode::HardClamp;
    cfg_linear.ref_distance_m = 1.0;
    cfg_linear.max_distance_m = 11.0;

    let linear_mid =
        evaluate_distance_attenuation(5, 6.0, &cfg_linear).map_err(|e| e.message_zh())?;
    let linear_end =
        evaluate_distance_attenuation(5, 11.0, &cfg_linear).map_err(|e| e.message_zh())?;
    assert!((linear_mid.distance_gain_linear - 0.5).abs() < 1e-6);
    assert!((linear_end.distance_gain_db - cfg_linear.min_gain_floor_db).abs() < 1e-9);
    Ok(())
}

#[test]
fn test_air_absorption_disabled_bypass() -> Result<(), String> {
    let mut cfg = DistanceAttenuationConfig::studio_default();
    cfg.air_absorption_enabled = false;

    let eval = evaluate_distance_attenuation(6, 40.0, &cfg).map_err(|e| e.message_zh())?;
    assert!((eval.air_absorption.one_pole_b0 - 1.0).abs() < 1e-12);
    assert!((eval.air_absorption.one_pole_a1 - 0.0).abs() < 1e-12);
    assert!((eval.combined_1khz_gain_db - eval.distance_gain_db).abs() < 1e-12);
    assert!((eval.combined_8khz_gain_db - eval.distance_gain_db).abs() < 1e-12);
    Ok(())
}

#[test]
fn test_multi_source_scene_deterministic_order_and_fingerprint() -> Result<(), String> {
    let cfg = DistanceAttenuationConfig::studio_default();
    let mut scene_a = SpatialDistanceSceneSpec::new(cfg, [0.0, 0.0, 0.0]);
    scene_a.insert_source(30, [0.0, 12.0, 0.0]);
    scene_a.insert_source(10, [3.0, 4.0, 0.0]);
    scene_a.insert_source(20, [0.0, 0.25, 0.0]);

    let mut scene_b = SpatialDistanceSceneSpec::new(cfg, [0.0, 0.0, 0.0]);
    scene_b.insert_source(10, [3.0, 4.0, 0.0]);
    scene_b.insert_source(20, [0.0, 0.25, 0.0]);
    scene_b.insert_source(30, [0.0, 12.0, 0.0]);

    let eval_a = scene_a.evaluate_all().map_err(|e| e.message_zh())?;
    let keys: Vec<u32> = eval_a.keys().copied().collect();
    assert_eq!(keys, vec![10, 20, 30]);

    let fp_a = scene_a.scene_fingerprint().map_err(|e| e.message_zh())?;
    let fp_b = scene_b.scene_fingerprint().map_err(|e| e.message_zh())?;
    assert_eq!(fp_a, fp_b);
    Ok(())
}

#[test]
fn test_validation_errors_are_simplified_chinese() {
    let mut bad_range = DistanceAttenuationConfig::studio_default();
    bad_range.ref_distance_m = 10.0;
    bad_range.max_distance_m = 5.0;
    match evaluate_distance_attenuation(1, 2.0, &bad_range) {
        Err(err) => assert!(err.message_zh().contains("距离范围非法")),
        Ok(_) => assert!(false, "应当返回距离范围非法错误"),
    }

    let mut bad_atm = DistanceAttenuationConfig::studio_default();
    bad_atm.atmosphere.relative_humidity_percent = 120.0;
    match evaluate_distance_attenuation(1, 2.0, &bad_atm) {
        Err(err) => assert!(err.message_zh().contains("大气环境参数")),
        Ok(_) => assert!(false, "应当返回大气环境参数错误"),
    }

    let cfg = DistanceAttenuationConfig::studio_default();
    match evaluate_distance_attenuation(1, f64::NAN, &cfg) {
        Err(err) => assert!(err.message_zh().contains("非法非有限数值")),
        Ok(_) => assert!(false, "应当返回非有限数值错误"),
    }

    match evaluate_distance_attenuation(1, -1.5, &cfg) {
        Err(err) => assert!(err.message_zh().contains("不可为负数")),
        Ok(_) => assert!(false, "应当返回负数距离错误"),
    }

    let empty_scene = SpatialDistanceSceneSpec::new(cfg, [0.0, 0.0, 0.0]);
    match empty_scene.evaluate_all() {
        Err(SpatialDistanceSpecError::EmptyScene) => {}
        _ => assert!(false, "应当返回空场景错误"),
    }
}

#[test]
fn test_zero_distance_and_negative_zero_canonicalization() -> Result<(), String> {
    let cfg = DistanceAttenuationConfig::studio_default();
    let pos_zero = evaluate_distance_attenuation(9, 0.0, &cfg).map_err(|e| e.message_zh())?;
    let neg_zero = evaluate_distance_attenuation(9, -0.0, &cfg).map_err(|e| e.message_zh())?;
    assert_eq!(
        pos_zero.deterministic_fingerprint,
        neg_zero.deterministic_fingerprint
    );
    assert_eq!(pos_zero.raw_distance_m.to_bits(), 0.0_f64.to_bits());
    assert_eq!(neg_zero.raw_distance_m.to_bits(), 0.0_f64.to_bits());
    Ok(())
}
