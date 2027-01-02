use super::*;

fn approx_eq(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol
}

#[test]
fn inverse_distance_respects_min_ref_clamp() -> Result<(), DistanceAirAbsorbError> {
    let cfg = DistanceAttenuationConfig {
        model: AttenuationCurveModel::InverseDistance,
        clamp_mode: DistanceClampMode::ClampBoth,
        min_reference_m: 2.0,
        max_distance_m: 50.0,
        rolloff_factor: 1.0,
        min_gain_linear: 0.0,
    };
    let g_near = cfg.evaluate_gain_linear(0.5)?;
    let g_ref = cfg.evaluate_gain_linear(2.0)?;
    let g_double = cfg.evaluate_gain_linear(4.0)?;
    let g_far = cfg.evaluate_gain_linear(200.0)?;
    let g_max = cfg.evaluate_gain_linear(50.0)?;
    assert!(approx_eq(g_near, 1.0, 1.0e-12));
    assert!(approx_eq(g_ref, 1.0, 1.0e-12));
    assert!(approx_eq(g_double, 0.5, 1.0e-12));
    assert!(approx_eq(g_far, g_max, 1.0e-12));
    Ok(())
}

#[test]
fn inverse_square_power_curve_is_monotonic() -> Result<(), DistanceAirAbsorbError> {
    let cfg = DistanceAttenuationConfig {
        model: AttenuationCurveModel::InverseSquarePower,
        clamp_mode: DistanceClampMode::ClampMinOnly,
        min_reference_m: 1.0,
        max_distance_m: 100.0,
        rolloff_factor: 2.0,
        min_gain_linear: 0.0,
    };
    let g1 = cfg.evaluate_gain_linear(1.0)?;
    let g2 = cfg.evaluate_gain_linear(2.0)?;
    let g4 = cfg.evaluate_gain_linear(4.0)?;
    assert!(approx_eq(g1, 1.0, 1.0e-12));
    assert!(approx_eq(g2, 0.25, 1.0e-12));
    assert!(approx_eq(g4, 0.0625, 1.0e-12));
    assert!(g1 > g2 && g2 > g4);
    Ok(())
}

#[test]
fn logarithmic_and_linear_endpoints() -> Result<(), DistanceAirAbsorbError> {
    let log_cfg = DistanceAttenuationConfig {
        model: AttenuationCurveModel::Logarithmic,
        clamp_mode: DistanceClampMode::ClampBoth,
        min_reference_m: 1.0,
        max_distance_m: 100.0,
        rolloff_factor: 1.0,
        min_gain_linear: 0.05,
    };
    assert!(approx_eq(log_cfg.evaluate_gain_linear(1.0)?, 1.0, 1.0e-12));
    assert!(approx_eq(log_cfg.evaluate_gain_linear(10.0)?, 0.5, 1.0e-12));
    assert!(approx_eq(
        log_cfg.evaluate_gain_linear(100.0)?,
        0.05,
        1.0e-12
    ));

    let lin_cfg = DistanceAttenuationConfig {
        model: AttenuationCurveModel::LinearClamped,
        clamp_mode: DistanceClampMode::ClampBoth,
        min_reference_m: 1.0,
        max_distance_m: 21.0,
        rolloff_factor: 1.0,
        min_gain_linear: 0.0,
    };
    assert!(approx_eq(lin_cfg.evaluate_gain_linear(1.0)?, 1.0, 1.0e-12));
    assert!(approx_eq(lin_cfg.evaluate_gain_linear(11.0)?, 0.5, 1.0e-12));
    assert!(approx_eq(lin_cfg.evaluate_gain_linear(21.0)?, 0.0, 1.0e-12));
    Ok(())
}

#[test]
fn air_absorption_increases_with_frequency_and_distance() -> Result<(), DistanceAirAbsorbError> {
    let atm = AirAtmosphereConfig::default();
    let a_1k = atm.absorption_coeff_db_per_m(1_000.0)?;
    let a_4k = atm.absorption_coeff_db_per_m(4_000.0)?;
    let a_8k = atm.absorption_coeff_db_per_m(8_000.0)?;
    assert!(a_1k >= 0.0 && a_4k > a_1k && a_8k > a_4k);

    let f_near = OnePoleAirFilterSpec::from_distance_and_atmosphere(1.0, 1.0, 48_000.0, atm)?;
    let f_far = OnePoleAirFilterSpec::from_distance_and_atmosphere(80.0, 1.0, 48_000.0, atm)?;
    assert!(f_near.cutoff_hz > f_far.cutoff_hz);
    assert!(f_far.attenuation_db_at_8khz > f_near.attenuation_db_at_8khz);
    let m_low = f_far.magnitude_response_at(200.0)?;
    let m_high = f_far.magnitude_response_at(12_000.0)?;
    assert!(m_low > m_high);
    Ok(())
}

#[test]
fn one_pole_filter_flushes_denormals() -> Result<(), DistanceAirAbsorbError> {
    let atm = AirAtmosphereConfig::default();
    let spec = OnePoleAirFilterSpec::from_distance_and_atmosphere(20.0, 1.0, 48_000.0, atm)?;
    assert_eq!(spec.process_sample(1.0e-30, 1.0e-30), 0.0);
    assert_eq!(spec.process_sample(f64::NAN, 1.0e-30), 0.0);
    Ok(())
}

#[test]
fn full_evaluation_and_catalog_fingerprint_are_deterministic() -> Result<(), DistanceAirAbsorbError>
{
    let atm = AirAtmosphereConfig::default();
    let mut cat_a = SpatialDistanceProfileCatalog::new();
    let mut cat_b = SpatialDistanceProfileCatalog::new();
    let near_cfg = DistanceAttenuationConfig::default();
    let hall_cfg = DistanceAttenuationConfig {
        model: AttenuationCurveModel::InverseSquarePower,
        clamp_mode: DistanceClampMode::ClampBoth,
        min_reference_m: 1.5,
        max_distance_m: 80.0,
        rolloff_factor: 1.2,
        min_gain_linear: 0.01,
    };
    cat_a.register("hall-main", hall_cfg)?;
    cat_a.register("near-field", near_cfg)?;
    cat_b.register("near-field", near_cfg)?;
    cat_b.register("hall-main", hall_cfg)?;
    assert_eq!(cat_a.fingerprint_fnv1a64(), cat_b.fingerprint_fnv1a64());

    let eval = cat_a.evaluate_profile("hall-main", 15.0, atm, 48_000.0)?;
    assert!(eval.propagation_delay_ms > 0.0);
    assert!(eval.gain_db < 0.0);
    assert!(eval.air_absorption_8khz_db > eval.air_absorption_4khz_db);
    assert_eq!(cat_a.ids().len(), 2);
    Ok(())
}

#[test]
fn rejects_invalid_inputs_with_zh_messages() {
    let bad_cfg = DistanceAttenuationConfig {
        min_reference_m: 10.0,
        max_distance_m: 5.0,
        ..DistanceAttenuationConfig::default()
    };
    let err = bad_cfg.validate();
    assert_eq!(err, Err(DistanceAirAbsorbError::InvalidReferenceRange));
    if let Err(e) = err {
        assert!(e.message_zh().contains("最小参考距离"));
    }

    let nan_res = evaluate_spatial_distance(
        f64::NAN,
        &DistanceAttenuationConfig::default(),
        AirAtmosphereConfig::default(),
        48_000.0,
    );
    assert!(matches!(
        nan_res,
        Err(DistanceAirAbsorbError::NonFiniteInput { .. })
    ));

    let bad_atm = AirAtmosphereConfig {
        relative_humidity_pct: 120.0,
        ..AirAtmosphereConfig::default()
    };
    assert_eq!(
        bad_atm.validate(),
        Err(DistanceAirAbsorbError::InvalidHumidity)
    );
}
