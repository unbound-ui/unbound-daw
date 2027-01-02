use super::{
    DopplerConfig, DopplerFormulaMode, DopplerMotionState, DopplerSmoother, DopplerSourceRegistry,
    DopplerSpecError, SmoothingCurve, Vec3, VelocityInput, compute_instant_doppler,
    derive_velocity_mps, dt_from_block_frames,
};

fn approx_eq(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol
}

#[test]
fn approaching_and_receding_classical_doppler() {
    let cfg = DopplerConfig::default();

    let approaching = VelocityInput {
        source_position_m: Vec3::new(-10.0, 0.0, 0.0),
        listener_position_m: Vec3::zero(),
        source_velocity_mps: Vec3::new(34.3, 0.0, 0.0),
        listener_velocity_mps: Vec3::zero(),
    };
    let res_up = compute_instant_doppler(&approaching, &cfg, DopplerFormulaMode::ClassicalExact);
    let Ok(up) = res_up else {
        assert!(false, "预期接近声源计算成功");
        return;
    };
    assert_eq!(up.motion_state, DopplerMotionState::Approaching);
    assert!(approx_eq(up.raw_pitch_ratio, 343.0 / (343.0 - 34.3), 1e-9));
    assert!(up.semitone_shift > 0.0);
    assert!(up.cents_shift > 0.0);
    assert!(up.delay_rate_samples_per_sample < 0.0);

    let receding = VelocityInput {
        source_position_m: Vec3::new(-10.0, 0.0, 0.0),
        listener_position_m: Vec3::zero(),
        source_velocity_mps: Vec3::new(-34.3, 0.0, 0.0),
        listener_velocity_mps: Vec3::zero(),
    };
    let res_down = compute_instant_doppler(&receding, &cfg, DopplerFormulaMode::ClassicalExact);
    let Ok(down) = res_down else {
        assert!(false, "预期远离声源计算成功");
        return;
    };
    assert_eq!(down.motion_state, DopplerMotionState::Receding);
    assert!(approx_eq(
        down.raw_pitch_ratio,
        343.0 / (343.0 + 34.3),
        1e-9
    ));
    assert!(down.semitone_shift < 0.0);
    assert!(down.delay_rate_samples_per_sample > 0.0);
}

#[test]
fn perpendicular_motion_and_near_origin_are_stationary() {
    let cfg = DopplerConfig::default();

    let perp = VelocityInput {
        source_position_m: Vec3::new(0.0, 20.0, 0.0),
        listener_position_m: Vec3::zero(),
        source_velocity_mps: Vec3::new(50.0, 0.0, 0.0),
        listener_velocity_mps: Vec3::zero(),
    };
    let Ok(res_perp) = compute_instant_doppler(&perp, &cfg, DopplerFormulaMode::ClassicalExact)
    else {
        assert!(false, "预期正交运动计算成功");
        return;
    };
    assert_eq!(res_perp.motion_state, DopplerMotionState::Stationary);
    assert!(approx_eq(res_perp.clamped_pitch_ratio, 1.0, 1e-12));

    let near = VelocityInput {
        source_position_m: Vec3::new(0.01, 0.0, 0.0),
        listener_position_m: Vec3::zero(),
        source_velocity_mps: Vec3::new(100.0, 0.0, 0.0),
        listener_velocity_mps: Vec3::zero(),
    };
    let Ok(res_near) = compute_instant_doppler(&near, &cfg, DopplerFormulaMode::ClassicalExact)
    else {
        assert!(false, "预期近距保护计算成功");
        return;
    };
    assert_eq!(res_near.motion_state, DopplerMotionState::Stationary);
    assert!(approx_eq(res_near.clamped_pitch_ratio, 1.0, 1e-12));
}

#[test]
fn supersonic_mach_guard_and_pitch_ratio_clamping() {
    let cfg = DopplerConfig::default();
    let supersonic = VelocityInput {
        source_position_m: Vec3::new(-50.0, 0.0, 0.0),
        listener_position_m: Vec3::zero(),
        source_velocity_mps: Vec3::new(500.0, 0.0, 0.0),
        listener_velocity_mps: Vec3::zero(),
    };
    let Ok(res) = compute_instant_doppler(&supersonic, &cfg, DopplerFormulaMode::ClassicalExact)
    else {
        assert!(false, "预期超音速钳位保护成功");
        return;
    };
    assert!(res.clamped_by_mach_guard);
    assert!(res.clamped_by_ratio_bounds);
    assert!(approx_eq(
        res.clamped_pitch_ratio,
        cfg.max_pitch_ratio,
        1e-12
    ));
}

#[test]
fn linearized_mode_matches_relative_formula() {
    let cfg = DopplerConfig::default();
    let input = VelocityInput {
        source_position_m: Vec3::new(10.0, 0.0, 0.0),
        listener_position_m: Vec3::zero(),
        source_velocity_mps: Vec3::new(-17.15, 0.0, 0.0),
        listener_velocity_mps: Vec3::new(17.15, 0.0, 0.0),
    };
    let Ok(res) = compute_instant_doppler(&input, &cfg, DopplerFormulaMode::RelativeLinearized)
    else {
        assert!(false, "预期线性化公式计算成功");
        return;
    };
    assert!(approx_eq(res.raw_pitch_ratio, 1.1, 1e-9));
}

#[test]
fn smoother_curves_converge_and_respect_slew_limit() {
    let cfg = DopplerConfig {
        attack_smooth_ms: 10.0,
        release_smooth_ms: 40.0,
        max_ratio_slew_per_sec: 4.0,
        ..DopplerConfig::default()
    };

    let mut exp_s = DopplerSmoother::new(1.0);
    let mut crit_s = DopplerSmoother::new(1.0);
    let mut lin_s = DopplerSmoother::new(1.0);

    let dt = 0.005;
    for _ in 0..80 {
        let Ok(v_exp) = exp_s.step(1.5, dt, &cfg, SmoothingCurve::FirstOrderExp) else {
            assert!(false, "指数平滑步进失败");
            return;
        };
        let Ok(v_crit) = crit_s.step(1.5, dt, &cfg, SmoothingCurve::CriticallyDamped) else {
            assert!(false, "临界阻尼平滑步进失败");
            return;
        };
        let Ok(v_lin) = lin_s.step(1.5, dt, &cfg, SmoothingCurve::LinearSlewLimited) else {
            assert!(false, "线性斜率平滑步进失败");
            return;
        };
        assert!(v_exp >= cfg.min_pitch_ratio && v_exp <= cfg.max_pitch_ratio);
        assert!(v_crit >= cfg.min_pitch_ratio && v_crit <= cfg.max_pitch_ratio);
        assert!(v_lin >= cfg.min_pitch_ratio && v_lin <= cfg.max_pitch_ratio);
    }

    assert!(approx_eq(exp_s.current_ratio(), 1.5, 1e-3));
    assert!(approx_eq(crit_s.current_ratio(), 1.5, 1e-3));
    assert!(approx_eq(lin_s.current_ratio(), 1.5, 1e-3));

    let mut slew_s = DopplerSmoother::new(1.0);
    let Ok(first) = slew_s.step(2.0, 0.01, &cfg, SmoothingCurve::LinearSlewLimited) else {
        assert!(false, "斜率限制首步失败");
        return;
    };
    assert!(approx_eq(first, 1.04, 1e-9));
}

#[test]
fn derive_velocity_and_block_dt_helpers() {
    let Ok(vel) = derive_velocity_mps(Vec3::new(1.0, 2.0, 3.0), Vec3::new(6.0, 2.0, -2.0), 0.5)
    else {
        assert!(false, "速度推导失败");
        return;
    };
    assert!(approx_eq(vel.x, 10.0, 1e-9));
    assert!(approx_eq(vel.y, 0.0, 1e-9));
    assert!(approx_eq(vel.z, -10.0, 1e-9));

    let Ok(dt) = dt_from_block_frames(128, 48_000.0) else {
        assert!(false, "块时长换算失败");
        return;
    };
    assert!(approx_eq(dt, 128.0 / 48_000.0, 1e-12));
}

#[test]
fn registry_tracks_sources_audit_and_deterministic_fingerprint() {
    let cfg = DopplerConfig::default();
    let Ok(mut reg_a) = DopplerSourceRegistry::new(
        cfg,
        DopplerFormulaMode::ClassicalExact,
        SmoothingCurve::FirstOrderExp,
    ) else {
        assert!(false, "注册表 A 创建失败");
        return;
    };
    let Ok(mut reg_b) = DopplerSourceRegistry::new(
        cfg,
        DopplerFormulaMode::ClassicalExact,
        SmoothingCurve::FirstOrderExp,
    ) else {
        assert!(false, "注册表 B 创建失败");
        return;
    };

    let s1 = VelocityInput {
        source_position_m: Vec3::new(-20.0, 0.0, 0.0),
        listener_position_m: Vec3::zero(),
        source_velocity_mps: Vec3::new(40.0, 0.0, 0.0),
        listener_velocity_mps: Vec3::zero(),
    };
    let s2 = VelocityInput {
        source_position_m: Vec3::new(20.0, 0.0, 0.0),
        listener_position_m: Vec3::zero(),
        source_velocity_mps: Vec3::new(350.0, 0.0, 0.0),
        listener_velocity_mps: Vec3::zero(),
    };

    assert!(reg_a.register_source("src_b", s2).is_ok());
    assert!(reg_a.register_source("src_a", s1).is_ok());
    assert!(reg_b.register_source("src_a", s1).is_ok());
    assert!(reg_b.register_source("src_b", s2).is_ok());

    assert!(reg_a.step_all(0.01).is_ok());
    assert!(reg_b.step_all(0.01).is_ok());

    assert_eq!(
        reg_a.compute_state_fingerprint(),
        reg_b.compute_state_fingerprint()
    );
    assert_eq!(reg_a.source_count(), 2);
    assert!(reg_a.clamped_source_ids().contains("src_b"));

    let summary = reg_a.audit_summary();
    assert_eq!(summary.approaching_count, 1);
    assert_eq!(summary.receding_count, 1);
    assert_eq!(summary.mach_guarded_count, 1);
    assert!(summary.summary_zh().contains("声源总数：2"));

    assert!(reg_a.remove_source("src_b").is_ok());
    assert!(!reg_a.clamped_source_ids().contains("src_b"));
}

#[test]
fn validation_errors_return_simplified_chinese_messages() {
    let bad_cfg = DopplerConfig {
        speed_of_sound_mps: 0.0,
        ..DopplerConfig::default()
    };
    let err = bad_cfg.validate().err();
    assert!(matches!(
        err,
        Some(DopplerSpecError::InvalidSpeedOfSound { .. })
    ));
    if let Some(e) = err {
        assert!(e.to_string().contains("声速"));
    }

    let nan_input = VelocityInput {
        source_position_m: Vec3::new(f64::NAN, 0.0, 0.0),
        listener_position_m: Vec3::zero(),
        source_velocity_mps: Vec3::zero(),
        listener_velocity_mps: Vec3::zero(),
    };
    let err_nan = compute_instant_doppler(
        &nan_input,
        &DopplerConfig::default(),
        DopplerFormulaMode::ClassicalExact,
    )
    .err();
    assert!(matches!(
        err_nan,
        Some(DopplerSpecError::NonFiniteValue { .. })
    ));
    if let Some(e) = err_nan {
        assert!(e.to_string().contains("NaN"));
    }

    let err_bounds = DopplerConfig {
        min_pitch_ratio: 2.0,
        max_pitch_ratio: 1.0,
        ..DopplerConfig::default()
    }
    .validate()
    .err();
    assert!(matches!(
        err_bounds,
        Some(DopplerSpecError::InvalidPitchRatioBounds { .. })
    ));
}
