use super::{AirAbsorptionSpec, DistanceAttenuationSpec, RolloffModel, SpatialAttenuationRegistry};

fn approx_eq(a: f64, b: f64, eps: f64) -> bool {
    (a - b).abs() <= eps
}

#[test]
fn test_default_spec_is_valid() -> Result<(), String> {
    let spec = DistanceAttenuationSpec::default();
    spec.validate()?;
    assert_eq!(spec.model, RolloffModel::InverseDistance);
    assert_eq!(spec.model.label(), "逆距离滚降");
    assert_eq!(RolloffModel::LinearDistance.label(), "线性滚降");
    assert_eq!(RolloffModel::ExponentialDistance.label(), "指数滚降");
    Ok(())
}

#[test]
fn test_inverse_distance_rolloff() -> Result<(), String> {
    let spec = DistanceAttenuationSpec {
        model: RolloffModel::InverseDistance,
        reference_distance_m: 1.0,
        max_distance_m: 10.0,
        rolloff_factor: 1.0,
        clamp_at_ref_distance: true,
        clamp_at_max_distance: true,
        min_gain_floor: 0.0,
        air_absorption: AirAbsorptionSpec::default(),
    };
    let g_near = spec.evaluate_gain(0.5)?;
    let g_ref = spec.evaluate_gain(1.0)?;
    let g_mid = spec.evaluate_gain(3.0)?;
    let g_far = spec.evaluate_gain(50.0)?;
    let g_max = spec.evaluate_gain(10.0)?;

    assert!(approx_eq(g_near, 1.0, 1.0e-9));
    assert!(approx_eq(g_ref, 1.0, 1.0e-9));
    assert!(approx_eq(g_mid, 1.0 / 3.0, 1.0e-9));
    assert!(approx_eq(g_max, 0.1, 1.0e-9));
    assert!(approx_eq(g_far, 0.1, 1.0e-9));
    Ok(())
}

#[test]
fn test_linear_distance_rolloff_and_validation() -> Result<(), String> {
    let mut spec = DistanceAttenuationSpec {
        model: RolloffModel::LinearDistance,
        reference_distance_m: 2.0,
        max_distance_m: 12.0,
        rolloff_factor: 1.0,
        clamp_at_ref_distance: true,
        clamp_at_max_distance: true,
        min_gain_floor: 0.05,
        air_absorption: AirAbsorptionSpec::default(),
    };
    assert!(approx_eq(spec.evaluate_gain(1.0)?, 1.0, 1.0e-9));
    assert!(approx_eq(spec.evaluate_gain(7.0)?, 0.5, 1.0e-9));
    assert!(approx_eq(spec.evaluate_gain(12.0)?, 0.05, 1.0e-9));

    spec.rolloff_factor = 1.5;
    let err = spec.validate();
    assert!(err.is_err());
    if let Err(msg) = err {
        assert!(msg.contains("线性滚降"));
    }
    Ok(())
}

#[test]
fn test_exponential_distance_rolloff() -> Result<(), String> {
    let spec = DistanceAttenuationSpec {
        model: RolloffModel::ExponentialDistance,
        reference_distance_m: 1.0,
        max_distance_m: 16.0,
        rolloff_factor: 2.0,
        clamp_at_ref_distance: true,
        clamp_at_max_distance: false,
        min_gain_floor: 0.0,
        air_absorption: AirAbsorptionSpec::default(),
    };
    assert!(approx_eq(spec.evaluate_gain(1.0)?, 1.0, 1.0e-9));
    assert!(approx_eq(spec.evaluate_gain(2.0)?, 0.25, 1.0e-9));
    assert!(approx_eq(spec.evaluate_gain(4.0)?, 0.0625, 1.0e-9));
    assert!(approx_eq(spec.effective_distance(25.0)?, 25.0, 1.0e-9));
    Ok(())
}

#[test]
fn test_gain_db_floor_and_negative_distance() -> Result<(), String> {
    let spec = DistanceAttenuationSpec {
        model: RolloffModel::LinearDistance,
        reference_distance_m: 1.0,
        max_distance_m: 10.0,
        rolloff_factor: 1.0,
        clamp_at_ref_distance: true,
        clamp_at_max_distance: true,
        min_gain_floor: 0.0,
        air_absorption: AirAbsorptionSpec::default(),
    };
    assert!(approx_eq(spec.evaluate_gain_db(1.0)?, 0.0, 1.0e-9));
    assert!(approx_eq(spec.evaluate_gain_db(10.0)?, -120.0, 1.0e-9));
    assert!(spec.evaluate_gain(-0.1).is_err());
    assert!(spec.evaluate_gain(f64::NAN).is_err());
    Ok(())
}

#[test]
fn test_invalid_distance_bounds() {
    let bad_ref = DistanceAttenuationSpec {
        reference_distance_m: 0.0,
        ..DistanceAttenuationSpec::default()
    };
    assert!(bad_ref.validate().is_err());

    let bad_max = DistanceAttenuationSpec {
        reference_distance_m: 5.0,
        max_distance_m: 5.0,
        ..DistanceAttenuationSpec::default()
    };
    assert!(bad_max.validate().is_err());

    let bad_floor = DistanceAttenuationSpec {
        min_gain_floor: 1.2,
        ..DistanceAttenuationSpec::default()
    };
    assert!(bad_floor.validate().is_err());

    let bad_rolloff = DistanceAttenuationSpec {
        rolloff_factor: 10.5,
        ..DistanceAttenuationSpec::default()
    };
    assert!(bad_rolloff.validate().is_err());
}

#[test]
fn test_air_absorption_monotonic_and_band_gains() -> Result<(), String> {
    let spec = DistanceAttenuationSpec::default();
    let (low, mid, high) = spec.evaluate_band_gains(20.0)?;
    assert!(high <= mid);
    assert!(mid <= low);
    assert!(low <= 1.0 && high >= 0.0);

    let bad_mid = AirAbsorptionSpec {
        coeff_db_per_meter_low: 0.05,
        coeff_db_per_meter_mid: 0.02,
        coeff_db_per_meter_high: 0.1,
        humidity_percent: 50.0,
        temperature_celsius: 20.0,
    };
    assert!(bad_mid.validate().is_err());

    let bad_high = AirAbsorptionSpec {
        coeff_db_per_meter_low: 0.01,
        coeff_db_per_meter_mid: 0.05,
        coeff_db_per_meter_high: 0.03,
        humidity_percent: 50.0,
        temperature_celsius: 20.0,
    };
    assert!(bad_high.validate().is_err());

    let bad_humidity = AirAbsorptionSpec {
        humidity_percent: 110.0,
        ..AirAbsorptionSpec::default()
    };
    assert!(bad_humidity.validate().is_err());

    let bad_temp = AirAbsorptionSpec {
        temperature_celsius: -50.0,
        ..AirAbsorptionSpec::default()
    };
    assert!(bad_temp.validate().is_err());
    Ok(())
}

#[test]
fn test_registry_crud_and_batch_eval() -> Result<(), String> {
    let mut reg = SpatialAttenuationRegistry::new();
    assert!(reg.is_empty());

    reg.register(String::from("voice"), DistanceAttenuationSpec::default())?;
    let linear = DistanceAttenuationSpec {
        model: RolloffModel::LinearDistance,
        reference_distance_m: 1.0,
        max_distance_m: 5.0,
        ..DistanceAttenuationSpec::default()
    };
    reg.register(String::from("ambience"), linear)?;
    assert_eq!(reg.len(), 2);
    assert!(reg.ids().contains("voice"));
    assert!(reg.ids().contains("ambience"));

    assert!(
        reg.register(String::from(" "), DistanceAttenuationSpec::default())
            .is_err()
    );
    assert!(
        reg.register(String::from("voice"), DistanceAttenuationSpec::default())
            .is_err()
    );

    let batch = reg.evaluate_batch_gains("ambience", &[1.0, 3.0, 5.0])?;
    assert_eq!(batch.len(), 3);
    assert!(approx_eq(batch[0], 1.0, 1.0e-9));
    assert!(approx_eq(batch[1], 0.5, 1.0e-9));
    assert!(approx_eq(batch[2], 0.0, 1.0e-9));

    let single = reg.evaluate_source_gain("voice", 2.0)?;
    assert!(approx_eq(single, 0.5, 1.0e-9));
    assert!(reg.evaluate_source_gain("missing", 1.0).is_err());

    let summary = reg.summary_by_model();
    assert_eq!(summary.get("逆距离滚降").copied(), Some(1));
    assert_eq!(summary.get("线性滚降").copied(), Some(1));

    assert!(reg.remove("voice").is_some());
    assert_eq!(reg.len(), 1);
    assert!(reg.get("voice").is_none());
    Ok(())
}
