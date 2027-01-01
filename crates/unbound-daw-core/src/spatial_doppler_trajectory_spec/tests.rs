use super::*;

fn check_close(actual: f64, target: f64, tol: f64) -> Result<(), String> {
    if (actual - target).abs() <= tol {
        Ok(())
    } else {
        Err(format!(
            "数值超出容差：实际={actual:.6}，预期={target:.6}，容差={tol:.6}"
        ))
    }
}

#[test]
fn approaching_and_receding_doppler_shift() -> Result<(), String> {
    let cfg = DopplerConfig::default_studio();
    let listener = AcousticState {
        position: Vec3::zero(),
        velocity: Vec3::zero(),
    };
    let approaching = AcousticState {
        position: Vec3::new(10.0, 0.0, 0.0).map_err(|e| e.to_string())?,
        velocity: Vec3::new(-34.3, 0.0, 0.0).map_err(|e| e.to_string())?,
    };
    let receding = AcousticState {
        position: Vec3::new(10.0, 0.0, 0.0).map_err(|e| e.to_string())?,
        velocity: Vec3::new(34.3, 0.0, 0.0).map_err(|e| e.to_string())?,
    };

    let m_app =
        evaluate_doppler_frame(approaching, listener, 1000.0, &cfg).map_err(|e| e.to_string())?;
    let m_rec =
        evaluate_doppler_frame(receding, listener, 1000.0, &cfg).map_err(|e| e.to_string())?;

    check_close(m_app.doppler_ratio, 1.0 / 0.9, 1e-6)?;
    check_close(m_app.shifted_frequency_hz, 1000.0 / 0.9, 1e-3)?;
    check_close(m_rec.doppler_ratio, 1.0 / 1.1, 1e-6)?;
    check_close(m_rec.shifted_frequency_hz, 1000.0 / 1.1, 1e-3)?;
    Ok(())
}

#[test]
fn mach_clamping_prevents_singularity() -> Result<(), String> {
    let cfg = DopplerConfig::default_studio();
    let listener = AcousticState {
        position: Vec3::zero(),
        velocity: Vec3::zero(),
    };
    let supersonic = AcousticState {
        position: Vec3::new(20.0, 0.0, 0.0).map_err(|e| e.to_string())?,
        velocity: Vec3::new(-500.0, 0.0, 0.0).map_err(|e| e.to_string())?,
    };

    let metrics =
        evaluate_doppler_frame(supersonic, listener, 440.0, &cfg).map_err(|e| e.to_string())?;
    if !metrics.mach_clamped {
        return Err("超音速场景必须触发马赫数夹取".to_string());
    }
    check_close(metrics.source_mach_clamped, -cfg.max_mach, 1e-9)?;
    check_close(metrics.doppler_ratio, 1.0 / (1.0 - cfg.max_mach), 1e-6)?;
    Ok(())
}

#[test]
fn coincident_source_and_listener_returns_unit_ratio() -> Result<(), String> {
    let cfg = DopplerConfig::default_studio();
    let state = AcousticState {
        position: Vec3::new(3.0, 4.0, 5.0).map_err(|e| e.to_string())?,
        velocity: Vec3::new(10.0, -5.0, 2.0).map_err(|e| e.to_string())?,
    };
    let metrics = evaluate_doppler_frame(state, state, 500.0, &cfg).map_err(|e| e.to_string())?;
    check_close(metrics.distance_m, 0.0, 1e-9)?;
    check_close(metrics.doppler_ratio, 1.0, 1e-9)?;
    check_close(metrics.inverse_square_gain, 1.0, 1e-9)?;
    Ok(())
}

#[test]
fn inverse_square_attenuation_and_bounds() -> Result<(), String> {
    let (g_ref, db_ref) =
        compute_inverse_square_attenuation(0.5, 1.0, 100.0, 1.0).map_err(|e| e.to_string())?;
    check_close(g_ref, 1.0, 1e-9)?;
    check_close(db_ref, 0.0, 1e-9)?;

    let (g_double, db_double) =
        compute_inverse_square_attenuation(2.0, 1.0, 100.0, 1.0).map_err(|e| e.to_string())?;
    check_close(g_double, 0.25, 1e-9)?;
    check_close(db_double, 20.0 * 0.25_f64.log10(), 1e-6)?;

    let (g_far, _) =
        compute_inverse_square_attenuation(200.0, 1.0, 100.0, 1.0).map_err(|e| e.to_string())?;
    let (g_max, _) =
        compute_inverse_square_attenuation(100.0, 1.0, 100.0, 1.0).map_err(|e| e.to_string())?;
    check_close(g_far, g_max, 1e-12)?;
    Ok(())
}

#[test]
fn air_absorption_increases_with_frequency_and_dryness() -> Result<(), String> {
    let low_freq =
        compute_air_absorption_db_per_m(1000.0, 20.0, 50.0).map_err(|e| e.to_string())?;
    let high_freq =
        compute_air_absorption_db_per_m(8000.0, 20.0, 50.0).map_err(|e| e.to_string())?;
    let dry_air = compute_air_absorption_db_per_m(8000.0, 20.0, 10.0).map_err(|e| e.to_string())?;

    if !(high_freq > low_freq && dry_air > high_freq) {
        return Err("空气高频吸收系数未满足频率与干燥度单调性".to_string());
    }
    Ok(())
}

#[test]
fn trajectory_continuity_valid_and_digest_deterministic() -> Result<(), String> {
    let constraints = TrajectoryConstraints {
        max_speed_mps: 50.0,
        max_acceleration_mps2: 40.0,
        min_dt_sec: 0.01,
    };
    let frames = [
        TrajectoryKeyframe {
            timestamp_sec: 0.0,
            position: Vec3::new(0.0, 0.0, 0.0).map_err(|e| e.to_string())?,
            velocity: Vec3::new(10.0, 0.0, 0.0).map_err(|e| e.to_string())?,
        },
        TrajectoryKeyframe {
            timestamp_sec: 0.5,
            position: Vec3::new(5.0, 0.0, 0.0).map_err(|e| e.to_string())?,
            velocity: Vec3::new(10.0, 0.0, 0.0).map_err(|e| e.to_string())?,
        },
        TrajectoryKeyframe {
            timestamp_sec: 1.0,
            position: Vec3::new(10.0, 0.0, 0.0).map_err(|e| e.to_string())?,
            velocity: Vec3::new(12.0, 0.0, 0.0).map_err(|e| e.to_string())?,
        },
    ];

    let r1 = validate_trajectory_continuity(&frames, &constraints).map_err(|e| e.to_string())?;
    let r2 = validate_trajectory_continuity(&frames, &constraints).map_err(|e| e.to_string())?;
    if r1.digest_fnv1a64 != r2.digest_fnv1a64 {
        return Err("轨迹摘要不具备确定性".to_string());
    }
    check_close(r1.duration_sec, 1.0, 1e-9)?;
    check_close(r1.total_path_length_m, 10.0, 1e-9)?;
    check_close(r1.max_acceleration_mps2, 4.0, 1e-9)?;
    Ok(())
}

#[test]
fn trajectory_rejects_non_monotonic_and_limits() -> Result<(), String> {
    let constraints = TrajectoryConstraints {
        max_speed_mps: 20.0,
        max_acceleration_mps2: 15.0,
        min_dt_sec: 0.01,
    };
    let bad_ts = [
        TrajectoryKeyframe {
            timestamp_sec: 1.0,
            position: Vec3::zero(),
            velocity: Vec3::zero(),
        },
        TrajectoryKeyframe {
            timestamp_sec: 1.0,
            position: Vec3::zero(),
            velocity: Vec3::zero(),
        },
    ];
    match validate_trajectory_continuity(&bad_ts, &constraints) {
        Err(DopplerTrajectoryError::NonMonotonicTimestamp { index: 1 }) => {}
        other => return Err(format!("预期时间戳非递增错误，实际={other:?}")),
    }

    let bad_speed = [
        TrajectoryKeyframe {
            timestamp_sec: 0.0,
            position: Vec3::zero(),
            velocity: Vec3::zero(),
        },
        TrajectoryKeyframe {
            timestamp_sec: 0.1,
            position: Vec3::new(10.0, 0.0, 0.0).map_err(|e| e.to_string())?,
            velocity: Vec3::zero(),
        },
    ];
    match validate_trajectory_continuity(&bad_speed, &constraints) {
        Err(DopplerTrajectoryError::VelocityLimitExceeded { index: 1, .. }) => {}
        other => return Err(format!("预期速度超限错误，实际={other:?}")),
    }

    let bad_accel = [
        TrajectoryKeyframe {
            timestamp_sec: 0.0,
            position: Vec3::zero(),
            velocity: Vec3::zero(),
        },
        TrajectoryKeyframe {
            timestamp_sec: 0.5,
            position: Vec3::new(1.0, 0.0, 0.0).map_err(|e| e.to_string())?,
            velocity: Vec3::new(12.0, 0.0, 0.0).map_err(|e| e.to_string())?,
        },
    ];
    match validate_trajectory_continuity(&bad_accel, &constraints) {
        Err(DopplerTrajectoryError::AccelerationLimitExceeded { index: 1, .. }) => {}
        other => return Err(format!("预期加速度超限错误，实际={other:?}")),
    }
    Ok(())
}

#[test]
fn temperature_sound_speed_and_error_text_in_chinese() -> Result<(), String> {
    let speed = DopplerConfig::sound_speed_from_temperature_c(20.0).map_err(|e| e.to_string())?;
    check_close(speed, 343.42, 1e-6)?;

    let err = DopplerTrajectoryError::InvalidSoundSpeed;
    let msg = err.to_string();
    if !msg.contains("声速") {
        return Err("错误信息未使用简体中文".to_string());
    }
    Ok(())
}
