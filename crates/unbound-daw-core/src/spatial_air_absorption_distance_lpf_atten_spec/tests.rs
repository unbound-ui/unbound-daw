use std::collections::BTreeSet;

use super::{
    AirAttenError, AtmosphereParams, AtmospherePreset, DistanceAttenConfig, DistanceLaw,
    compute_distance_gain, evaluate_spatial_attenuation, solve_lpf_cutoff_for_target_atten,
    standard_octave_bands_hz,
};

#[test]
fn iso9613_standard_studio_absorption_increases_with_frequency() {
    let atm = AtmosphereParams::from_preset(AtmospherePreset::StandardStudio);
    let a_500 = atm.absorption_coeff_db_per_m(500.0);
    let a_1k = atm.absorption_coeff_db_per_m(1000.0);
    let a_4k = atm.absorption_coeff_db_per_m(4000.0);
    let a_8k = atm.absorption_coeff_db_per_m(8000.0);
    assert!(a_500.is_ok() && a_1k.is_ok() && a_4k.is_ok() && a_8k.is_ok());
    if let (Ok(v500), Ok(v1k), Ok(v4k), Ok(v8k)) = (a_500, a_1k, a_4k, a_8k) {
        assert!(v500 < v1k);
        assert!(v1k < v4k);
        assert!(v4k < v8k);
        assert!((v1k - 0.00466).abs() < 0.001);
        assert!((v4k - 0.0295).abs() < 0.005);
        assert!((v8k - 0.1045).abs() < 0.015);
    }
}

#[test]
fn dry_air_absorbs_more_high_frequency_than_humid_air() {
    let dry = AtmosphereParams {
        temperature_c: 25.0,
        relative_humidity_pct: 15.0,
        pressure_kpa: 101.325,
    };
    let humid = AtmosphereParams {
        temperature_c: 25.0,
        relative_humidity_pct: 80.0,
        pressure_kpa: 101.325,
    };
    let a_dry = dry.absorption_coeff_db_per_m(8000.0);
    let a_humid = humid.absorption_coeff_db_per_m(8000.0);
    assert!(a_dry.is_ok() && a_humid.is_ok());
    if let (Ok(d), Ok(h)) = (a_dry, a_humid) {
        assert!(d > h);
    }
}

#[test]
fn validation_rejects_out_of_range_parameters_with_chinese_errors() {
    let bad_temp = AtmosphereParams {
        temperature_c: -50.0,
        relative_humidity_pct: 50.0,
        pressure_kpa: 101.325,
    };
    assert_eq!(
        bad_temp.validate(),
        Err(AirAttenError::InvalidTemperatureCelsius)
    );
    assert!(
        bad_temp
            .validate()
            .err()
            .is_some_and(|e| e.to_string().contains("温度"))
    );

    let bad_rh = AtmosphereParams {
        temperature_c: 20.0,
        relative_humidity_pct: 0.0,
        pressure_kpa: 101.325,
    };
    assert_eq!(
        bad_rh.validate(),
        Err(AirAttenError::InvalidRelativeHumidity)
    );

    let bad_pressure = AtmosphereParams {
        temperature_c: 20.0,
        relative_humidity_pct: 50.0,
        pressure_kpa: 150.0,
    };
    assert_eq!(
        bad_pressure.validate(),
        Err(AirAttenError::InvalidStaticPressureKpa)
    );

    let ok_atm = AtmosphereParams::from_preset(AtmospherePreset::StandardStudio);
    assert_eq!(
        ok_atm.absorption_coeff_db_per_m(0.0),
        Err(AirAttenError::InvalidFrequencyHz)
    );
    let empty_bands = BTreeSet::new();
    assert_eq!(
        ok_atm.band_absorption_table(&empty_bands),
        Err(AirAttenError::InvalidBandSet)
    );
}

#[test]
fn inverse_distance_laws_behave_accurately() {
    let mut cfg = DistanceAttenConfig::standard();
    let near = compute_distance_gain(0.5, &cfg);
    let double = compute_distance_gain(2.0, &cfg);
    let far = compute_distance_gain(500.0, &cfg);
    assert!(near.is_ok() && double.is_ok() && far.is_ok());
    if let (Ok((eff_n, g_n, db_n)), Ok((eff_d, g_d, db_d)), Ok((eff_f, g_f, _))) =
        (near, double, far)
    {
        assert!((eff_n - 1.0).abs() < 1e-9);
        assert!((g_n - 1.0).abs() < 1e-9);
        assert!(db_n.abs() < 1e-9);
        assert!((eff_d - 2.0).abs() < 1e-9);
        assert!((g_d - 0.5).abs() < 1e-9);
        assert!((db_d - 6.0206).abs() < 0.01);
        assert!((eff_f - 200.0).abs() < 1e-9);
        assert!(g_f < g_d);
    }

    cfg.law = DistanceLaw::ExponentialRolloff;
    cfg.rolloff_factor = 2.0;
    let exp_res = compute_distance_gain(4.0, &cfg);
    assert!(exp_res.is_ok());
    if let Ok((_, g, db)) = exp_res {
        assert!((g - 0.0625).abs() < 1e-9);
        assert!((db - 24.0824).abs() < 0.01);
    }
}

#[test]
fn lpf_cutoff_decreases_monotonically_with_distance() {
    let atm = AtmosphereParams::from_preset(AtmospherePreset::StandardStudio);
    let c_1 = solve_lpf_cutoff_for_target_atten(&atm, 1.0, 3.0, 400.0, 20_000.0);
    let c_30 = solve_lpf_cutoff_for_target_atten(&atm, 30.0, 3.0, 400.0, 20_000.0);
    let c_120 = solve_lpf_cutoff_for_target_atten(&atm, 120.0, 3.0, 400.0, 20_000.0);
    assert!(c_1.is_ok() && c_30.is_ok() && c_120.is_ok());
    if let (Ok(f1), Ok(f30), Ok(f120)) = (c_1, c_30, c_120) {
        assert!(f1 >= f30);
        assert!(f30 > f120);
        assert!(f120 >= 400.0);
        if let Ok(alpha) = atm.absorption_coeff_db_per_m(f30) {
            assert!(((alpha * 30.0) - 3.0).abs() < 0.05);
        }
    }
}

#[test]
fn evaluate_spatial_attenuation_produces_complete_consistent_result() {
    let atm = AtmosphereParams::from_preset(AtmospherePreset::StandardStudio);
    let cfg = DistanceAttenConfig::standard();
    let bands = standard_octave_bands_hz();
    let res = evaluate_spatial_attenuation(&atm, 50.0, &cfg, &bands);
    assert!(res.is_ok());
    if let Ok(out) = res {
        assert_eq!(out.band_air_atten_db.len(), 8);
        assert!((out.distance_gain_linear - 0.02).abs() < 1e-9);
        assert!(out.propagation_delay_ms > 140.0 && out.propagation_delay_ms < 150.0);
        assert!(out.air_atten_ref_db > 0.0);
        assert!(out.combined_gain_at_ref_linear < out.distance_gain_linear);
        assert!(out.lpf_cutoff_hz > cfg.lpf_min_hz && out.lpf_cutoff_hz < cfg.lpf_max_hz);
    }
}

#[test]
fn speed_of_sound_increases_with_temperature() {
    let cold = AtmosphereParams::from_preset(AtmospherePreset::ColdWinter);
    let hot = AtmosphereParams::from_preset(AtmospherePreset::DryDesert);
    let c_cold = cold.speed_of_sound_mps();
    let c_hot = hot.speed_of_sound_mps();
    assert!(c_cold.is_ok() && c_hot.is_ok());
    if let (Ok(vc), Ok(vh)) = (c_cold, c_hot) {
        assert!(vc < 335.0);
        assert!(vh > 350.0);
        assert!(vh > vc);
    }
}
