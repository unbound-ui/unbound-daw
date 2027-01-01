use super::*;

#[test]
fn approaching_and_receding_doppler_shift() -> Result<(), DopplerShiftDelayError> {
    let config = DopplerShiftDelayConfig::default();
    let approaching = TrajectoryKeyframe {
        time_s: 0.0,
        source_pos: Vec3 {
            x: -10.0,
            y: 0.0,
            z: 0.0,
        },
        source_vel: Vec3 {
            x: 34.3,
            y: 0.0,
            z: 0.0,
        },
        listener_pos: Vec3::zero(),
        listener_vel: Vec3::zero(),
    };
    let proj_app = project_relative_radial_velocity(&approaching, &config)?;
    assert_eq!(proj_app.regime, MotionRegime::Approaching);
    assert!((proj_app.closing_speed_mps - 34.3).abs() < 1.0e-6);
    assert!((proj_app.raw_mach - 0.1).abs() < 1.0e-6);
    let ratio_app = compute_doppler_pitch_ratio(
        proj_app.source_radial_mps,
        proj_app.listener_radial_mps,
        &config,
    )?;
    assert!(ratio_app > 1.10);

    let receding = TrajectoryKeyframe {
        time_s: 1.0,
        source_pos: Vec3 {
            x: 10.0,
            y: 0.0,
            z: 0.0,
        },
        source_vel: Vec3 {
            x: 34.3,
            y: 0.0,
            z: 0.0,
        },
        listener_pos: Vec3::zero(),
        listener_vel: Vec3::zero(),
    };
    let proj_rec = project_relative_radial_velocity(&receding, &config)?;
    assert_eq!(proj_rec.regime, MotionRegime::Receding);
    assert!(proj_rec.closing_speed_mps < 0.0);
    let ratio_rec = compute_doppler_pitch_ratio(
        proj_rec.source_radial_mps,
        proj_rec.listener_radial_mps,
        &config,
    )?;
    assert!(ratio_rec < 0.92);
    Ok(())
}

#[test]
fn subsonic_clamp_and_strict_rejection() -> Result<(), DopplerShiftDelayError> {
    let mut config = DopplerShiftDelayConfig::default();
    config.max_mach = 0.6;
    config.clamp_policy = MachClampPolicy::ClampSubsonic;

    let fast = TrajectoryKeyframe {
        time_s: 0.0,
        source_pos: Vec3 {
            x: -50.0,
            y: 0.0,
            z: 0.0,
        },
        source_vel: Vec3 {
            x: 320.0,
            y: 0.0,
            z: 0.0,
        },
        listener_pos: Vec3::zero(),
        listener_vel: Vec3::zero(),
    };

    let clamped = project_relative_radial_velocity(&fast, &config)?;
    assert!(clamped.was_clamped);
    assert_eq!(clamped.regime, MotionRegime::ClampedSubsonic);
    assert!((clamped.clamped_mach - 0.6).abs() < 1.0e-9);

    config.clamp_policy = MachClampPolicy::RejectSupersonic;
    let rejected = project_relative_radial_velocity(&fast, &config);
    assert!(matches!(
        rejected,
        Err(DopplerShiftDelayError::SupersonicVelocityRejected { .. })
    ));
    Ok(())
}

#[test]
fn distance_attenuation_and_air_absorption() -> Result<(), DopplerShiftDelayError> {
    let models = [
        AttenuationModel::InverseSquare,
        AttenuationModel::Linear,
        AttenuationModel::Logarithmic,
        AttenuationModel::Exponential,
    ];
    for model in models {
        let spec = DistanceAttenuationSpec {
            model,
            ref_distance_m: 1.0,
            max_distance_m: 50.0,
            rolloff_factor: 1.0,
            min_gain_linear: 0.0,
        };
        let g_near = spec.evaluate_gain(1.0)?;
        let g_mid = spec.evaluate_gain(10.0)?;
        let g_far = spec.evaluate_gain(50.0)?;
        assert!((g_near - 1.0).abs() < 1.0e-9);
        assert!(g_mid < g_near);
        assert!(g_far <= g_mid);
    }

    let medium = AirMediumSpec::from_environment(22.0, 45.0)?;
    let loss_near = evaluate_air_absorption_db(&medium, 2.0, 8000.0)?;
    let loss_far = evaluate_air_absorption_db(&medium, 25.0, 8000.0)?;
    assert!(loss_far > loss_near);

    let fc_near = suggest_air_lowpass_cutoff_hz(&medium, 1.0, 48_000.0)?;
    let fc_far = suggest_air_lowpass_cutoff_hz(&medium, 60.0, 48_000.0)?;
    assert!(fc_far < fc_near);
    Ok(())
}

#[test]
fn trajectory_smoothing_rate_limiter_and_determinism() -> Result<(), DopplerShiftDelayError> {
    let mut config = DopplerShiftDelayConfig::default();
    config.smoothing.smoothing_time_ms = 5.0;
    config.smoothing.max_delay_rate_ms_per_sec = 50.0;
    config.smoothing.max_pitch_ratio_step_per_sec = 2.0;

    let frames = vec![
        TrajectoryKeyframe {
            time_s: 0.0,
            source_pos: Vec3 {
                x: 2.0,
                y: 0.0,
                z: 0.0,
            },
            source_vel: Vec3::zero(),
            listener_pos: Vec3::zero(),
            listener_vel: Vec3::zero(),
        },
        TrajectoryKeyframe {
            time_s: 0.1,
            source_pos: Vec3 {
                x: 80.0,
                y: 0.0,
                z: 0.0,
            },
            source_vel: Vec3 {
                x: 20.0,
                y: 0.0,
                z: 0.0,
            },
            listener_pos: Vec3::zero(),
            listener_vel: Vec3::zero(),
        },
        TrajectoryKeyframe {
            time_s: 0.2,
            source_pos: Vec3 {
                x: 82.0,
                y: 0.0,
                z: 0.0,
            },
            source_vel: Vec3 {
                x: 20.0,
                y: 0.0,
                z: 0.0,
            },
            listener_pos: Vec3::zero(),
            listener_vel: Vec3::zero(),
        },
    ];

    let report_a = evaluate_doppler_delay_trajectory(&frames, &config)?;
    let report_b = evaluate_doppler_delay_trajectory(&frames, &config)?;
    assert_eq!(report_a.fingerprint_fnv1a64, report_b.fingerprint_fnv1a64);
    assert!(report_a.rate_limited_count >= 1);
    assert!(report_a.points[1].delay_rate_ms_per_sec.abs() <= 50.0001);
    assert!(report_a.points[1].smoothed_delay_ms < report_a.points[1].raw_delay_ms);
    assert!(report_a.points[1].delay_frac_samples >= 0.0);
    assert!(report_a.points[1].delay_frac_samples < 1.0);
    Ok(())
}

#[test]
fn coincident_source_and_fractional_interpolation() -> Result<(), DopplerShiftDelayError> {
    let config = DopplerShiftDelayConfig::default();
    let coincident = TrajectoryKeyframe {
        time_s: 0.0,
        source_pos: Vec3 {
            x: 1.0,
            y: 2.0,
            z: 3.0,
        },
        source_vel: Vec3 {
            x: 10.0,
            y: 0.0,
            z: 0.0,
        },
        listener_pos: Vec3 {
            x: 1.0,
            y: 2.0,
            z: 3.0,
        },
        listener_vel: Vec3::zero(),
    };
    let proj = project_relative_radial_velocity(&coincident, &config)?;
    assert_eq!(proj.regime, MotionRegime::CoincidentFallback);
    assert_eq!(proj.distance_m, 0.0);
    assert_eq!(proj.closing_speed_mps, 0.0);

    let ring = [10.0, 20.0, 30.0, 40.0];
    let exact = interpolate_fractional_delay_sample(&ring, 2, 0.0);
    let mid = interpolate_fractional_delay_sample(&ring, 2, 0.5);
    assert!((exact - 30.0).abs() < 1.0e-9);
    assert!((mid - 25.0).abs() < 1.0e-9);
    Ok(())
}

#[test]
fn validation_and_chinese_error_messages() {
    let config = DopplerShiftDelayConfig::default();
    let empty_err = evaluate_doppler_delay_trajectory(&[], &config);
    assert!(matches!(
        empty_err,
        Err(DopplerShiftDelayError::EmptyTrajectory)
    ));

    let frames = [
        TrajectoryKeyframe {
            time_s: 0.5,
            source_pos: Vec3::zero(),
            source_vel: Vec3::zero(),
            listener_pos: Vec3::zero(),
            listener_vel: Vec3::zero(),
        },
        TrajectoryKeyframe {
            time_s: 0.4,
            source_pos: Vec3::zero(),
            source_vel: Vec3::zero(),
            listener_pos: Vec3::zero(),
            listener_vel: Vec3::zero(),
        },
    ];
    let non_mono = evaluate_doppler_delay_trajectory(&frames, &config);
    assert!(matches!(
        non_mono,
        Err(DopplerShiftDelayError::NonMonotonicTimestamp { .. })
    ));

    if let Err(err) = non_mono {
        let msg = err.to_string();
        assert!(msg.contains("时间戳"));
    }

    let nan_err = Vec3::new(f64::NAN, 0.0, 0.0);
    assert!(matches!(
        nan_err,
        Err(DopplerShiftDelayError::NonFiniteInput { .. })
    ));

    assert_eq!(MachClampPolicy::ClampSubsonic.label_zh(), "亚音速钳位");
    assert_eq!(AttenuationModel::InverseSquare.label_zh(), "平方反比衰减");
    assert_eq!(MotionRegime::Approaching.label_zh(), "正在接近");
}
