use super::{
    AtmosphereCondition, DistanceAttenuationConfig, DistanceModel, DopplerConfig,
    PropagationProfile, PropagationRegistry, SpatialPropagationError, Vec3, gain_to_db,
};

fn assert_approx(actual: f64, expected: f64, tol: f64) {
    assert!(
        (actual - expected).abs() <= tol,
        "数值偏差过大：actual={actual}, expected={expected}, tol={tol}"
    );
}

#[test]
fn atmosphere_speed_of_sound_matches_room_reference() {
    let room = AtmosphereCondition::standard_room();
    let speed = match room.speed_of_sound_mps() {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "标准室温声速计算不应失败：{err}");
            return;
        }
    };
    assert_approx(speed, 343.2, 0.25);

    let cold = match AtmosphereCondition::new(0.0, 50.0, 101.325) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "冰点大气条件不应失败：{err}");
            return;
        }
    };
    let cold_speed = match cold.speed_of_sound_mps() {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "冰点声速计算不应失败：{err}");
            return;
        }
    };
    assert_approx(cold_speed, 331.3, 0.1);
}

#[test]
fn iso9613_air_absorption_increases_with_frequency_and_distance() {
    let room = AtmosphereCondition::standard_room();
    let a_1k = match room.attenuation_db_per_m(1000.0) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "1kHz 吸收系数计算不应失败：{err}");
            return;
        }
    };
    let a_10k = match room.attenuation_db_per_m(10000.0) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "10kHz 吸收系数计算不应失败：{err}");
            return;
        }
    };
    assert!(a_1k > 0.0);
    assert!(a_10k > a_1k * 10.0);

    let cut_near = match room.lowpass_cutoff_hz(5.0, 3.0, 120.0, 20000.0) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "近距截止频率计算不应失败：{err}");
            return;
        }
    };
    let cut_far = match room.lowpass_cutoff_hz(120.0, 3.0, 120.0, 20000.0) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "远距截止频率计算不应失败：{err}");
            return;
        }
    };
    assert!(cut_near >= cut_far);
    assert!(cut_far < 10000.0);
}

#[test]
fn iso9613_dry_air_absorbs_more_high_freq_than_humid_air() {
    let dry = match AtmosphereCondition::new(20.0, 15.0, 101.325) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "干燥空气创建失败：{err}");
            return;
        }
    };
    let humid = match AtmosphereCondition::new(20.0, 80.0, 101.325) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "潮湿空气创建失败：{err}");
            return;
        }
    };
    let dry_8k = match dry.attenuation_db_per_m(8000.0) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "干燥 8kHz 计算失败：{err}");
            return;
        }
    };
    let humid_8k = match humid.attenuation_db_per_m(8000.0) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "潮湿 8kHz 计算失败：{err}");
            return;
        }
    };
    assert!(dry_8k > humid_8k);
}

#[test]
fn doppler_approaching_receding_and_stationary() {
    let cfg = DopplerConfig::default_config();
    let listener_pos = Vec3 {
        x: 0.0,
        y: 0.0,
        z: 0.0,
    };
    let source_pos = Vec3 {
        x: 100.0,
        y: 0.0,
        z: 0.0,
    };
    let zero_vel = Vec3 {
        x: 0.0,
        y: 0.0,
        z: 0.0,
    };
    let c = 343.0;

    let stationary = match cfg.compute(c, listener_pos, zero_vel, source_pos, zero_vel) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "静止多普勒计算失败：{err}");
            return;
        }
    };
    assert_approx(stationary.clamped_pitch_ratio, 1.0, 1e-12);
    assert!(!stationary.was_supersonic_clamped);

    let approach_vel = Vec3 {
        x: -34.3,
        y: 0.0,
        z: 0.0,
    };
    let approaching = match cfg.compute(c, listener_pos, zero_vel, source_pos, approach_vel) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "靠近多普勒计算失败：{err}");
            return;
        }
    };
    assert!(approaching.clamped_pitch_ratio > 1.0);
    assert_approx(approaching.raw_pitch_ratio, c / (c - 34.3), 1e-9);

    let recede_vel = Vec3 {
        x: 34.3,
        y: 0.0,
        z: 0.0,
    };
    let receding = match cfg.compute(c, listener_pos, zero_vel, source_pos, recede_vel) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "远离多普勒计算失败：{err}");
            return;
        }
    };
    assert!(receding.clamped_pitch_ratio < 1.0);
    assert_approx(receding.raw_pitch_ratio, c / (c + 34.3), 1e-9);
}

#[test]
fn doppler_clamps_supersonic_singularity_and_coincident_positions() {
    let cfg = DopplerConfig::default_config();
    let listener_pos = Vec3 {
        x: 0.0,
        y: 0.0,
        z: 0.0,
    };
    let source_pos = Vec3 {
        x: 50.0,
        y: 0.0,
        z: 0.0,
    };
    let zero_vel = Vec3 {
        x: 0.0,
        y: 0.0,
        z: 0.0,
    };
    let supersonic = Vec3 {
        x: -500.0,
        y: 0.0,
        z: 0.0,
    };

    let result = match cfg.compute(343.0, listener_pos, zero_vel, source_pos, supersonic) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "超音速钳位计算失败：{err}");
            return;
        }
    };
    assert!(result.was_supersonic_clamped);
    assert!(result.was_ratio_clamped);
    assert_approx(result.clamped_pitch_ratio, cfg.max_pitch_ratio, 1e-12);
    assert!(result.clamped_pitch_ratio.is_finite());

    let coincident = match cfg.compute(343.0, listener_pos, zero_vel, listener_pos, supersonic) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "重合坐标多普勒计算失败：{err}");
            return;
        }
    };
    assert_approx(coincident.distance_m, 0.0, 1e-12);
    assert_approx(coincident.clamped_pitch_ratio, 1.0, 1e-12);
}

#[test]
fn distance_models_honor_ref_distance_and_max_clamp() {
    let linear = match DistanceAttenuationConfig::new(DistanceModel::Linear, 2.0, 10.0, 1.0, true) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "线性模型创建失败：{err}");
            return;
        }
    };
    let near = match linear.evaluate(1.0) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "线性近场计算失败：{err}");
            return;
        }
    };
    assert!(near.is_near_field);
    assert_approx(near.gain_linear, 1.0, 1e-12);
    assert_approx(near.gain_db, 0.0, 1e-12);

    let mid = match linear.evaluate(6.0) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "线性中场计算失败：{err}");
            return;
        }
    };
    assert_approx(mid.gain_linear, 0.5, 1e-12);

    let far = match linear.evaluate(25.0) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "线性远场钳位计算失败：{err}");
            return;
        }
    };
    assert!(far.is_beyond_max);
    assert_approx(far.effective_distance_m, 10.0, 1e-12);
    assert_approx(far.gain_linear, 0.0, 1e-12);
    assert_approx(far.gain_db, -96.0, 1e-12);

    let inverse =
        match DistanceAttenuationConfig::new(DistanceModel::Inverse, 1.0, 100.0, 1.0, true) {
            Ok(v) => v,
            Err(err) => {
                assert!(false, "反比模型创建失败：{err}");
                return;
            }
        };
    let inv_2m = match inverse.evaluate(2.0) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "反比 2m 计算失败：{err}");
            return;
        }
    };
    assert_approx(inv_2m.gain_linear, 0.5, 1e-12);
    assert_approx(inv_2m.intensity_ratio, 0.25, 1e-12);
    assert_approx(inv_2m.gain_db, gain_to_db(0.5, -96.0), 1e-9);

    let exp =
        match DistanceAttenuationConfig::new(DistanceModel::Exponential, 1.0, 100.0, 2.0, true) {
            Ok(v) => v,
            Err(err) => {
                assert!(false, "指数模型创建失败：{err}");
                return;
            }
        };
    let exp_4m = match exp.evaluate(4.0) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "指数 4m 计算失败：{err}");
            return;
        }
    };
    assert_approx(exp_4m.gain_linear, 1.0 / 16.0, 1e-12);
}

#[test]
fn registry_defaults_and_chinese_validation_errors() {
    let registry = match PropagationRegistry::with_defaults() {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "默认注册表构建失败：{err}");
            return;
        }
    };
    assert_eq!(registry.len(), 4);
    assert!(!registry.is_empty());
    let ids = registry.profile_ids();
    assert!(ids.contains("concert_hall"));
    assert!(ids.contains("studio_nearfield"));

    let profile = match registry.get("concert_hall") {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "读取 concert_hall 预设失败：{err}");
            return;
        }
    };
    let snapshot = match profile.evaluate_snapshot(
        Vec3 {
            x: 0.0,
            y: 0.0,
            z: 0.0,
        },
        Vec3 {
            x: 0.0,
            y: 0.0,
            z: 0.0,
        },
        Vec3 {
            x: 12.0,
            y: 0.0,
            z: 0.0,
        },
        Vec3 {
            x: -5.0,
            y: 0.0,
            z: 0.0,
        },
    ) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "评估快照失败：{err}");
            return;
        }
    };
    assert_approx(snapshot.distance_m, 12.0, 1e-12);
    assert!(snapshot.doppler.clamped_pitch_ratio > 1.0);
    assert!(snapshot.absorption_at_10khz_db > snapshot.absorption_at_1khz_db);

    let missing_err = registry.get("unknown_preset");
    assert!(matches!(
        missing_err,
        Err(SpatialPropagationError::ProfileNotFound { .. })
    ));
    if let Err(err) = missing_err {
        assert!(err.to_string().contains("未找到"));
    }

    let bad_empty = PropagationProfile::new(
        "   ",
        AtmosphereCondition::standard_room(),
        DopplerConfig::default_config(),
        DistanceAttenuationConfig::inverse_default(),
    );
    assert_eq!(bad_empty, Err(SpatialPropagationError::EmptyProfileId));

    let bad_order = DistanceAttenuationConfig::new(DistanceModel::Linear, 5.0, 2.0, 1.0, true);
    assert!(matches!(
        bad_order,
        Err(SpatialPropagationError::InvalidOrder { .. })
    ));

    let bad_nan = Vec3::new(f64::NAN, 0.0, 0.0);
    assert!(matches!(
        bad_nan,
        Err(SpatialPropagationError::NonFiniteInput { .. })
    ));
}
