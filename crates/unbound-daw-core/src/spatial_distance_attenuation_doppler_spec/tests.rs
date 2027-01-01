use super::*;
use std::collections::BTreeSet;

fn assert_approx(actual: f64, expected: f64, eps: f64) -> Result<(), String> {
    if (actual - expected).abs() <= eps {
        Ok(())
    } else {
        Err(format!(
            "数值偏差超出允许误差：实际值 {actual}，期望值 {expected}，容差 {eps}"
        ))
    }
}

#[test]
fn inverse_distance_unclamped_vs_clamped_behavior() -> Result<(), String> {
    let unclamped_cfg = DistanceAttenuationConfig {
        model: DistanceAttenuationModel::InverseDistance,
        ref_distance_meters: 2.0,
        max_distance_meters: 10.0,
        rolloff_factor: 1.0,
        min_gain: 0.0,
        max_gain: 1.0,
    };
    let clamped_cfg = DistanceAttenuationConfig {
        model: DistanceAttenuationModel::InverseDistanceClamped,
        ..unclamped_cfg
    };

    let at_ref = evaluate_distance_attenuation(&unclamped_cfg, 2.0).map_err(|e| e.to_string())?;
    assert_approx(at_ref.linear_gain, 1.0, 1e-12)?;
    assert_approx(at_ref.gain_db, 0.0, 1e-9)?;

    let far_unclamped =
        evaluate_distance_attenuation(&unclamped_cfg, 20.0).map_err(|e| e.to_string())?;
    let far_clamped =
        evaluate_distance_attenuation(&clamped_cfg, 20.0).map_err(|e| e.to_string())?;

    assert_approx(far_unclamped.linear_gain, 0.1, 1e-12)?;
    assert_approx(far_clamped.linear_gain, 0.2, 1e-12)?;
    assert!(far_unclamped.linear_gain < far_clamped.linear_gain);
    Ok(())
}

#[test]
fn linear_and_exponential_clamped_curves() -> Result<(), String> {
    let linear_cfg = DistanceAttenuationConfig {
        model: DistanceAttenuationModel::LinearDistanceClamped,
        ref_distance_meters: 1.0,
        max_distance_meters: 11.0,
        rolloff_factor: 1.0,
        min_gain: 0.0,
        max_gain: 1.0,
    };
    let mid_linear = evaluate_distance_attenuation(&linear_cfg, 6.0).map_err(|e| e.to_string())?;
    assert_approx(mid_linear.linear_gain, 0.5, 1e-12)?;

    let max_linear = evaluate_distance_attenuation(&linear_cfg, 25.0).map_err(|e| e.to_string())?;
    assert_approx(max_linear.linear_gain, 0.0, 1e-12)?;
    assert_approx(max_linear.gain_db, -120.0, 1e-9)?;

    let exp_cfg = DistanceAttenuationConfig {
        model: DistanceAttenuationModel::ExponentialDistanceClamped,
        ref_distance_meters: 2.0,
        max_distance_meters: 16.0,
        rolloff_factor: 2.0,
        min_gain: 0.0,
        max_gain: 1.0,
    };
    let exp_mid = evaluate_distance_attenuation(&exp_cfg, 4.0).map_err(|e| e.to_string())?;
    assert_approx(exp_mid.linear_gain, 0.25, 1e-12)?;

    let exp_far = evaluate_distance_attenuation(&exp_cfg, 50.0).map_err(|e| e.to_string())?;
    assert_approx(exp_far.linear_gain, 1.0 / 64.0, 1e-12)?;
    Ok(())
}

#[test]
fn distance_attenuation_gain_bounds_and_validation_errors() -> Result<(), String> {
    let bounded_cfg = DistanceAttenuationConfig {
        model: DistanceAttenuationModel::LinearDistanceClamped,
        ref_distance_meters: 1.0,
        max_distance_meters: 10.0,
        rolloff_factor: 1.0,
        min_gain: 0.15,
        max_gain: 0.85,
    };
    let near = evaluate_distance_attenuation(&bounded_cfg, 0.5).map_err(|e| e.to_string())?;
    assert_approx(near.linear_gain, 0.85, 1e-12)?;
    assert!(near.clamped_by_gain_bounds);

    let far = evaluate_distance_attenuation(&bounded_cfg, 12.0).map_err(|e| e.to_string())?;
    assert_approx(far.linear_gain, 0.15, 1e-12)?;
    assert!(far.clamped_by_gain_bounds);

    let bad_range = DistanceAttenuationConfig {
        ref_distance_meters: 10.0,
        max_distance_meters: 5.0,
        ..DistanceAttenuationConfig::default()
    };
    let err = match evaluate_distance_attenuation(&bad_range, 5.0) {
        Err(e) => e,
        Ok(_) => return Err("预期应返回距离范围错误".to_string()),
    };
    assert!(err.to_string().contains("距离范围无效"));

    let neg_rolloff = DistanceAttenuationConfig {
        rolloff_factor: -0.5,
        ..DistanceAttenuationConfig::default()
    };
    let err = match evaluate_distance_attenuation(&neg_rolloff, 5.0) {
        Err(e) => e,
        Ok(_) => return Err("预期应返回滚降系数错误".to_string()),
    };
    assert!(err.to_string().contains("滚降系数不能为负数"));

    let neg_dist = evaluate_distance_attenuation(&DistanceAttenuationConfig::default(), -1.0);
    assert!(matches!(
        neg_dist,
        Err(SpatialAttenuationError::NegativeDistance { .. })
    ));
    Ok(())
}

#[test]
fn iso9613_air_absorption_frequency_distance_and_humidity_monotonicity() -> Result<(), String> {
    let cfg = AirAbsorptionConfig::default();
    let alpha_1k = iso9613_attenuation_db_per_meter(&cfg, 1_000.0).map_err(|e| e.to_string())?;
    let alpha_8k = iso9613_attenuation_db_per_meter(&cfg, 8_000.0).map_err(|e| e.to_string())?;
    let alpha_16k = iso9613_attenuation_db_per_meter(&cfg, 16_000.0).map_err(|e| e.to_string())?;
    assert!(alpha_1k > 0.0);
    assert!(alpha_8k > alpha_1k);
    assert!(alpha_16k > alpha_8k);

    let bands = default_diagnostic_bands_hz();
    let near = estimate_air_absorption(&cfg, 10.0, &bands).map_err(|e| e.to_string())?;
    let far = estimate_air_absorption(&cfg, 120.0, &bands).map_err(|e| e.to_string())?;
    assert!(far.cutoff_3db_hz < near.cutoff_3db_hz);
    assert!(far.high_shelf_slope_db_per_octave > 0.0);
    assert_eq!(far.band_attenuation_db.len(), bands.len());

    let dry_cfg = AirAbsorptionConfig {
        relative_humidity_percent: 15.0,
        ..cfg
    };
    let humid_cfg = AirAbsorptionConfig {
        relative_humidity_percent: 80.0,
        ..cfg
    };
    let dry_8k = iso9613_attenuation_db_per_meter(&dry_cfg, 8_000.0).map_err(|e| e.to_string())?;
    let humid_8k =
        iso9613_attenuation_db_per_meter(&humid_cfg, 8_000.0).map_err(|e| e.to_string())?;
    assert!(dry_8k > humid_8k);

    let c20 = speed_of_sound_from_temperature(20.0).map_err(|e| e.to_string())?;
    assert_approx(c20, 343.2, 0.2)?;
    Ok(())
}

#[test]
fn air_absorption_validation_guards() -> Result<(), String> {
    let bad_temp = AirAbsorptionConfig {
        temperature_celsius: 85.0,
        ..AirAbsorptionConfig::default()
    };
    assert!(matches!(
        iso9613_attenuation_db_per_meter(&bad_temp, 4_000.0),
        Err(SpatialAttenuationError::TemperatureOutOfRange { .. })
    ));

    let bad_rh = AirAbsorptionConfig {
        relative_humidity_percent: 120.0,
        ..AirAbsorptionConfig::default()
    };
    assert!(matches!(
        iso9613_attenuation_db_per_meter(&bad_rh, 4_000.0),
        Err(SpatialAttenuationError::HumidityOutOfRange { .. })
    ));

    let empty_bands = BTreeSet::new();
    assert!(matches!(
        estimate_air_absorption(&AirAbsorptionConfig::default(), 10.0, &empty_bands),
        Err(SpatialAttenuationError::EmptyDiagnosticBands)
    ));
    Ok(())
}

#[test]
fn doppler_approaching_receding_transverse_and_mach_singularity_guard() -> Result<(), String> {
    let cfg = DopplerConfig::default();

    let approaching = SpatialKinematics {
        source_position: Vec3::new(10.0, 0.0, 0.0).map_err(|e| e.to_string())?,
        source_velocity: Vec3::new(-34.32, 0.0, 0.0).map_err(|e| e.to_string())?,
        listener_position: Vec3::zero(),
        listener_velocity: Vec3::zero(),
    };
    let res_in = evaluate_doppler(&approaching, &cfg).map_err(|e| e.to_string())?;
    assert_approx(res_in.pitch_ratio, 1.0 / 0.9, 1e-9)?;
    assert!(res_in.semitone_shift > 0.0);
    assert!(!res_in.mach_singularity_clamped);
    assert!(!res_in.pitch_ratio_clamped);

    let receding = SpatialKinematics {
        source_position: Vec3::new(10.0, 0.0, 0.0).map_err(|e| e.to_string())?,
        source_velocity: Vec3::new(34.32, 0.0, 0.0).map_err(|e| e.to_string())?,
        listener_position: Vec3::zero(),
        listener_velocity: Vec3::zero(),
    };
    let res_out = evaluate_doppler(&receding, &cfg).map_err(|e| e.to_string())?;
    assert_approx(res_out.pitch_ratio, 1.0 / 1.1, 1e-9)?;
    assert!(res_out.semitone_shift < 0.0);

    let transverse = SpatialKinematics {
        source_position: Vec3::new(10.0, 0.0, 0.0).map_err(|e| e.to_string())?,
        source_velocity: Vec3::new(0.0, 100.0, 0.0).map_err(|e| e.to_string())?,
        listener_position: Vec3::zero(),
        listener_velocity: Vec3::zero(),
    };
    let res_ortho = evaluate_doppler(&transverse, &cfg).map_err(|e| e.to_string())?;
    assert_approx(res_ortho.pitch_ratio, 1.0, 1e-12)?;
    assert_approx(res_ortho.semitone_shift, 0.0, 1e-12)?;

    let supersonic = SpatialKinematics {
        source_position: Vec3::new(50.0, 0.0, 0.0).map_err(|e| e.to_string())?,
        source_velocity: Vec3::new(-500.0, 0.0, 0.0).map_err(|e| e.to_string())?,
        listener_position: Vec3::zero(),
        listener_velocity: Vec3::new(200.0, 0.0, 0.0).map_err(|e| e.to_string())?,
    };
    let res_sup = evaluate_doppler(&supersonic, &cfg).map_err(|e| e.to_string())?;
    assert!(res_sup.mach_singularity_clamped);
    assert!(res_sup.pitch_ratio_clamped);
    assert_approx(res_sup.pitch_ratio, cfg.max_pitch_ratio, 1e-12)?;
    assert!(res_sup.pitch_ratio.is_finite());

    let colocated = SpatialKinematics {
        source_position: Vec3::zero(),
        source_velocity: Vec3::new(-50.0, 0.0, 0.0).map_err(|e| e.to_string())?,
        listener_position: Vec3::zero(),
        listener_velocity: Vec3::zero(),
    };
    let res_zero = evaluate_doppler(&colocated, &cfg).map_err(|e| e.to_string())?;
    assert_approx(res_zero.pitch_ratio, 1.0, 1e-12)?;
    Ok(())
}

#[test]
fn delay_slew_limiter_prevents_discontinuity_and_converges() -> Result<(), String> {
    let cfg = PropagationDelayConfig {
        sample_rate_hz: 48_000.0,
        speed_of_sound_mps: 343.2,
        max_delay_seconds: 1.0,
        max_slew_samples_per_sample: 0.05,
    };
    let mut limiter = DelaySlewLimiter::new(cfg, 10.0).map_err(|e| e.to_string())?;
    let initial = limiter.current_delay_samples();
    assert_approx(initial, (10.0 / 343.2) * 48_000.0, 1e-6)?;

    let step1 = limiter
        .step_distance(60.0, 256)
        .map_err(|e| e.to_string())?;
    assert!(step1.slew_limited);
    assert_approx(step1.applied_delta_samples, 0.05 * 256.0, 1e-9)?;
    assert_approx(step1.effective_slew_per_sample, 0.05, 1e-12)?;
    assert_approx(step1.implied_pitch_ratio, 0.95, 1e-12)?;

    let mut converged = false;
    for _ in 0..800 {
        let report = limiter
            .step_distance(60.0, 256)
            .map_err(|e| e.to_string())?;
        if !report.slew_limited {
            converged = true;
            assert_approx(
                report.applied_delay_samples,
                report.target_delay_samples,
                1e-6,
            )?;
            break;
        }
    }
    assert!(converged);

    let clamped_far = limiter
        .step_distance(1_000.0, 256)
        .map_err(|e| e.to_string())?;
    assert!(clamped_far.target_clamped_to_max);
    assert_approx(clamped_far.target_delay_samples, 48_000.0, 1e-9)?;

    assert!(matches!(
        limiter.step_distance(10.0, 0),
        Err(SpatialAttenuationError::ZeroBlockFrames)
    ));
    Ok(())
}

#[test]
fn unified_spatial_frame_evaluation_produces_consistent_snapshot() -> Result<(), String> {
    let spec = SpatialDistanceDopplerSpec::default();
    let kinematics = SpatialKinematics {
        source_position: Vec3::new(0.0, 30.0, 40.0).map_err(|e| e.to_string())?,
        source_velocity: Vec3::new(0.0, -6.0, -8.0).map_err(|e| e.to_string())?,
        listener_position: Vec3::zero(),
        listener_velocity: Vec3::zero(),
    };

    let snapshot = evaluate_spatial_frame(&spec, &kinematics).map_err(|e| e.to_string())?;
    assert_approx(snapshot.doppler.distance_meters, 50.0, 1e-9)?;
    assert_approx(snapshot.doppler.source_radial_velocity_mps, -10.0, 1e-9)?;
    assert!(snapshot.doppler.pitch_ratio > 1.0);
    assert!(snapshot.attenuation.linear_gain > 0.0 && snapshot.attenuation.linear_gain < 1.0);
    assert!(snapshot.air_absorption.cutoff_3db_hz < spec.air_absorption.max_cutoff_hz);
    assert!(!snapshot.delay_clamped_to_max);
    assert_approx(
        snapshot.target_delay_samples,
        (50.0 / spec.delay.speed_of_sound_mps) * spec.delay.sample_rate_hz,
        1e-6,
    )?;
    Ok(())
}
