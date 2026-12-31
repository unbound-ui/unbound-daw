use std::fs;
use std::path::Path;

use super::codec::fnv1a_64;
use super::modal_solver::{compute_hot_gas_sound_speed, solve_combustor_eigenmode};
use super::rayleigh::evaluate_rayleigh_stability;
use super::types::{
    COMBUSTOR_MODEL_EXTRA_KEY, CombustorModelError, CombustorSensorChannel,
    CombustorThermoacousticModel, MAX_COMBUSTOR_MODES, MAX_COMBUSTOR_SENSORS, StabilityRegimeKind,
    ThermoacousticBandKind,
};

fn build_sample_mode(
    id: u16,
    axial: u8,
    azimuthal: u8,
    warn: f64,
    trip: f64,
    damping: f64,
) -> super::types::TrackedCombustorModeSpec {
    super::types::TrackedCombustorModeSpec {
        mode_id: id,
        label_zh: String::from("测试模态"),
        family: super::types::AcousticModeFamily::LongitudinalAxial,
        band: ThermoacousticBandKind::MidFreqHumming,
        axial_order: axial,
        azimuthal_order: azimuthal,
        pressure_warn_kpa_rms: warn,
        pressure_trip_kpa_rms: trip,
        damping_ratio: damping,
    }
}

fn is_ident_char(ch: char) -> bool {
    ch.is_ascii_alphanumeric() || ch == '_'
}

fn has_standalone_token(source: &str, token: &str) -> bool {
    let mut start = 0;
    while let Some(pos) = source[start..].find(token) {
        let abs_pos = start + pos;
        let before_ok = abs_pos == 0
            || !source[..abs_pos]
                .chars()
                .next_back()
                .is_some_and(is_ident_char);
        let after_pos = abs_pos + token.len();
        let after_ok = after_pos >= source.len()
            || !source[after_pos..]
                .chars()
                .next()
                .is_some_and(is_ident_char);
        if before_ok && after_ok {
            return true;
        }
        start = after_pos;
    }
    false
}

#[test]
fn hot_gas_sound_speed_and_eigenmode_accuracy() -> Result<(), CombustorModelError> {
    let model = CombustorThermoacousticModel::default_heavy_duty_annular();
    let expected_speed = (1.31_f64 * 287.0_f64 * 1_650.0_f64).sqrt();
    let actual_speed = compute_hot_gas_sound_speed(&model.geometry)?;
    assert!((actual_speed - expected_speed).abs() <= 1.0e-9);

    let mode1 = model
        .modes
        .get(&1)
        .ok_or(CombustorModelError::InvalidModeSpecification)?;
    let sol1 = solve_combustor_eigenmode(&model.geometry, mode1)?;
    let expected_f1 = 0.5 * expected_speed / 1.45;
    assert!((sol1.eigenfrequency_hz - expected_f1).abs() <= 1.0e-9);
    assert_eq!(sol1.band, ThermoacousticBandKind::MidFreqHumming);

    let mode2 = model
        .modes
        .get(&2)
        .ok_or(CombustorModelError::InvalidModeSpecification)?;
    let sol2 = solve_combustor_eigenmode(&model.geometry, mode2)?;
    let expected_f2 = 0.5 * expected_speed / (std::f64::consts::PI * 0.82);
    assert!((sol2.eigenfrequency_hz - expected_f2).abs() <= 1.0e-9);
    assert_eq!(sol2.band, ThermoacousticBandKind::MidFreqHumming);

    let mut long_geom = model.geometry;
    long_geom.axial_length_m = 6.0;
    let rumble_sol = solve_combustor_eigenmode(&long_geom, mode1)?;
    assert_eq!(rumble_sol.band, ThermoacousticBandKind::LowFreqRumble);

    let high_mode = build_sample_mode(9, 4, 2, 2.0, 5.0, 0.05);
    let screech_sol = solve_combustor_eigenmode(&model.geometry, &high_mode)?;
    assert_eq!(screech_sol.band, ThermoacousticBandKind::HighFreqScreech);
    Ok(())
}

#[test]
fn rayleigh_phase_quadrant_boundaries() -> Result<(), CombustorModelError> {
    let mode = build_sample_mode(1, 1, 0, 4.5, 10.0, 0.08);
    let in_phase = evaluate_rayleigh_stability(&mode, 2.0, 0.5, 0.0, 0.9)?;
    assert!(in_phase.normalized_rayleigh_index > 0.0);
    assert!(in_phase.rayleigh_driving_active);

    let acute = evaluate_rayleigh_stability(&mode, 2.0, 0.5, 89.0, 0.9)?;
    assert!(acute.normalized_rayleigh_index > 0.0);
    assert!(acute.rayleigh_driving_active);

    let obtuse = evaluate_rayleigh_stability(&mode, 2.0, 0.5, 91.0, 0.9)?;
    assert!(obtuse.normalized_rayleigh_index < 0.0);
    assert!(!obtuse.rayleigh_driving_active);
    assert_eq!(obtuse.regime, StabilityRegimeKind::DampedStable);

    let neg_acute = evaluate_rayleigh_stability(&mode, 2.0, 0.5, -89.0, 0.9)?;
    assert!(neg_acute.normalized_rayleigh_index > 0.0);

    let neg_obtuse = evaluate_rayleigh_stability(&mode, 2.0, 0.5, -91.0, 0.9)?;
    assert!(neg_obtuse.normalized_rayleigh_index < 0.0);
    assert!(!neg_obtuse.rayleigh_driving_active);

    let anti_phase = evaluate_rayleigh_stability(&mode, 12.0, 0.8, 180.0, 1.0)?;
    assert!(anti_phase.normalized_rayleigh_index < 0.0);
    assert!(!anti_phase.rayleigh_driving_active);
    assert_ne!(anti_phase.regime, StabilityRegimeKind::LimitCycleLocked);
    Ok(())
}

#[test]
fn lco_regime_escalation_and_damping_margin() -> Result<(), CombustorModelError> {
    let mode = build_sample_mode(1, 1, 0, 4.5, 10.0, 0.2);

    let damped = evaluate_rayleigh_stability(&mode, 1.0, 0.05, 80.0, 0.5)?;
    assert!(damped.net_growth_margin <= 0.0);
    assert_eq!(damped.regime, StabilityRegimeKind::DampedStable);

    let drift = evaluate_rayleigh_stability(&mode, 2.0, 0.05, 60.0, 0.6)?;
    assert!(drift.net_growth_margin > 0.0);
    assert_eq!(drift.regime, StabilityRegimeKind::MarginalRayleighDrift);

    let precursor = evaluate_rayleigh_stability(&mode, 2.0, 0.3, 30.0, 0.9)?;
    assert!(precursor.net_growth_margin > 0.25);
    assert_eq!(precursor.regime, StabilityRegimeKind::PrecursorGrowth);

    let lco = evaluate_rayleigh_stability(&mode, 10.5, 0.6, 15.0, 0.95)?;
    assert_eq!(lco.regime, StabilityRegimeKind::LimitCycleLocked);

    let err_phase = evaluate_rayleigh_stability(&mode, 1.0, 0.5, 185.0, 0.5);
    assert_eq!(
        err_phase,
        Err(CombustorModelError::InvalidRayleighObservation)
    );
    let err_coh = evaluate_rayleigh_stability(&mode, 1.0, 0.5, 0.0, 1.2);
    assert_eq!(
        err_coh,
        Err(CombustorModelError::InvalidRayleighObservation)
    );
    Ok(())
}

#[test]
fn invalid_geometry_and_sensor_rejection() {
    let mut bad_geom = CombustorThermoacousticModel::default_heavy_duty_annular();
    bad_geom.geometry.gas_temp_kelvin = 3_000.0;
    assert_eq!(
        bad_geom.validate(),
        Err(CombustorModelError::InvalidGeometryOrGasState)
    );

    let mut bad_code = CombustorThermoacousticModel::default_heavy_duty_annular();
    bad_code.turbine_unit_code = String::from("   ");
    assert_eq!(
        bad_code.validate(),
        Err(CombustorModelError::EmptyTurbineUnitCode)
    );

    let mut bad_mode = CombustorThermoacousticModel::default_heavy_duty_annular();
    bad_mode
        .modes
        .insert(99, build_sample_mode(99, 0, 0, 2.0, 5.0, 0.05));
    assert_eq!(
        bad_mode.validate(),
        Err(CombustorModelError::InvalidModeSpecification)
    );

    let mut bad_sensor = CombustorThermoacousticModel::default_heavy_duty_annular();
    bad_sensor.sensors.insert(
        99,
        CombustorSensorChannel {
            sensor_id: 99,
            location_label_zh: String::from("越界测点"),
            azimuth_deg: 400.0,
            sample_rate_hz: 16_000,
            is_optical_heat_release: false,
            sensitivity_kpa_per_v: 10.0,
            enabled: true,
        },
    );
    assert_eq!(
        bad_sensor.validate(),
        Err(CombustorModelError::InvalidSensorChannel)
    );

    let mut too_many_modes = CombustorThermoacousticModel::default_heavy_duty_annular();
    too_many_modes.modes.clear();
    for idx in 0..=MAX_COMBUSTOR_MODES {
        let id = idx as u16;
        too_many_modes
            .modes
            .insert(id, build_sample_mode(id, 1, 0, 2.0, 5.0, 0.05));
    }
    assert_eq!(
        too_many_modes.validate(),
        Err(CombustorModelError::ModeCapacityExceeded)
    );

    let mut too_many_sensors = CombustorThermoacousticModel::default_heavy_duty_annular();
    too_many_sensors.sensors.clear();
    for idx in 0..=MAX_COMBUSTOR_SENSORS {
        let id = idx as u16;
        too_many_sensors.sensors.insert(
            id,
            CombustorSensorChannel {
                sensor_id: id,
                location_label_zh: String::from("测点"),
                azimuth_deg: 10.0,
                sample_rate_hz: 16_000,
                is_optical_heat_release: false,
                sensitivity_kpa_per_v: 10.0,
                enabled: true,
            },
        );
    }
    assert_eq!(
        too_many_sensors.validate(),
        Err(CombustorModelError::SensorCapacityExceeded)
    );
}

#[test]
fn fnv1a_64_extra_fields_roundtrip_and_tamper() -> Result<(), CombustorModelError> {
    assert_eq!(
        COMBUSTOR_MODEL_EXTRA_KEY,
        "combustor_thermoacoustic_model_v1"
    );
    assert_eq!(fnv1a_64(b"hello"), 0xa430_d846_80aa_bd0b);

    let mut model = CombustorThermoacousticModel::default_heavy_duty_annular();
    let digest = model.recompute_checksum()?;
    assert_ne!(digest, 0);
    let json = model.to_extra_field_json()?;
    let restored = CombustorThermoacousticModel::from_extra_field_json(&json)?;
    assert_eq!(restored, model);

    let tampered = json.replace("一号联合循环重型燃机燃烧室", "二号联合循环重型燃机燃烧室");
    assert_ne!(tampered, json);
    let err = CombustorThermoacousticModel::from_extra_field_json(&tampered);
    assert!(matches!(
        err,
        Err(CombustorModelError::ChecksumMismatch { .. })
    ));
    Ok(())
}

#[test]
fn source_hygiene_guard() -> Result<(), std::io::Error> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("combustor_thermoacoustic_model");
    let slash_slash = concat!("/", "/");
    let slash_star = concat!("/", "*");
    let banned_substrings = [
        slash_slash,
        slash_star,
        concat!("un", "wrap("),
        concat!("ex", "pect("),
        concat!("pa", "nic!("),
        concat!("to", "do!("),
        concat!("unimple", "mented!("),
        concat!("Hash", "Map"),
        concat!("Hash", "Set"),
        concat!("Draw2dColor::", "Rgba"),
        concat!("trans", "mute"),
    ];
    let banned_tokens = [
        concat!("un", "safe"),
        concat!("ex", "tern"),
        concat!("g", "en"),
    ];
    let mut file_count = 0usize;
    for entry in fs::read_dir(&dir)? {
        let entry = entry?;
        let path = entry.path();
        if path.extension().and_then(|ext| ext.to_str()) != Some("rs") {
            continue;
        }
        file_count += 1;
        let content = fs::read_to_string(&path)?;
        for pattern in banned_substrings {
            assert!(
                !content.contains(pattern),
                "发现违规片段 {} 于 {}",
                pattern,
                path.display()
            );
        }
        for token in banned_tokens {
            assert!(
                !has_standalone_token(&content, token),
                "发现违规保留字或关键字 {} 于 {}",
                token,
                path.display()
            );
        }
    }
    assert_eq!(file_count, 6);
    Ok(())
}
