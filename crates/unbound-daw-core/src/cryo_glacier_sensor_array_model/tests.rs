use super::{
    CRYO_ARRAY_EXTRA_KEY, CryoArrayModelError, CryoGlacierSensorArrayModel, CryoMediumZone,
    CryoSensorModality, CryoStationNode, CryoStratumSpec, MAX_CRYO_STATIONS, MAX_ICE_STRATA,
    compute_stratum_wave_velocity, fnv1a_64, solve_ps_hypocentral_distance,
};
use std::fs;
use std::path::Path;

fn sample_stratum(
    stratum_id: u16,
    medium: CryoMediumZone,
    temperature_c: f64,
    firn_porosity_fraction: f64,
    liquid_water_fraction: f64,
) -> CryoStratumSpec {
    CryoStratumSpec {
        stratum_id,
        label_zh: String::from("测试冰冻圈地层"),
        medium,
        thickness_m: 100.0,
        temperature_c,
        firn_porosity_fraction,
        liquid_water_fraction,
        quality_factor_q: 120.0,
    }
}

fn sample_station(station_id: u16) -> CryoStationNode {
    CryoStationNode {
        station_id,
        station_name_zh: String::from("测试地震监测站"),
        modality: CryoSensorModality::IceSurfaceSeismometer,
        east_m: 10.0,
        north_m: 20.0,
        elevation_m: 100.0,
        sample_rate_hz: 1_000,
        borehole_depth_m: 0.0,
        enabled: true,
    }
}

#[test]
fn ice_temp_and_firn_porosity_velocity_monotonicity() -> Result<(), CryoArrayModelError> {
    let cold = sample_stratum(1, CryoMediumZone::ColdPolycrystallineIce, -20.0, 0.0, 0.0);
    let warm = sample_stratum(2, CryoMediumZone::ColdPolycrystallineIce, -5.0, 0.0, 0.0);
    let cold_prof = compute_stratum_wave_velocity(&cold)?;
    let warm_prof = compute_stratum_wave_velocity(&warm)?;
    assert!(cold_prof.p_wave_speed_m_s > warm_prof.p_wave_speed_m_s);
    assert!((cold_prof.p_wave_speed_m_s - (3870.0 - 2.3 * (-10.0))).abs() <= 1e-9);
    assert!((warm_prof.p_wave_speed_m_s - (3870.0 - 2.3 * 5.0)).abs() <= 1e-9);

    let dense_firn = sample_stratum(3, CryoMediumZone::CompactedFirnLayer, -10.0, 0.15, 0.0);
    let porous_firn = sample_stratum(4, CryoMediumZone::CompactedFirnLayer, -10.0, 0.55, 0.0);
    let dense_prof = compute_stratum_wave_velocity(&dense_firn)?;
    let porous_prof = compute_stratum_wave_velocity(&porous_firn)?;
    assert!(dense_prof.p_wave_speed_m_s > porous_prof.p_wave_speed_m_s);
    assert!(dense_prof.s_wave_speed_m_s > porous_prof.s_wave_speed_m_s);
    Ok(())
}

#[test]
fn permafrost_thaw_velocity_drop() -> Result<(), CryoArrayModelError> {
    let frozen = sample_stratum(1, CryoMediumZone::FrozenPermafrostActiveLayer, -4.0, 0.0, 0.1);
    let thawing = sample_stratum(2, CryoMediumZone::ThawingPermafrostSlumpZone, 1.5, 0.0, 0.6);
    let frozen_prof = compute_stratum_wave_velocity(&frozen)?;
    let thawing_prof = compute_stratum_wave_velocity(&thawing)?;
    assert!(thawing_prof.p_wave_speed_m_s < frozen_prof.p_wave_speed_m_s);
    assert!(thawing_prof.s_wave_speed_m_s < frozen_prof.s_wave_speed_m_s);
    assert!(thawing_prof.vertical_p_travel_time_s > frozen_prof.vertical_p_travel_time_s);
    Ok(())
}

#[test]
fn ps_hypocentral_distance_accuracy() -> Result<(), CryoArrayModelError> {
    let station = sample_station(1);
    let ice = sample_stratum(1, CryoMediumZone::ColdPolycrystallineIce, -10.0, 0.0, 0.0);
    let ice_prof = compute_stratum_wave_velocity(&ice)?;
    let dt = 0.85;
    let jitter = 0.005;
    let estimate = solve_ps_hypocentral_distance(&station, &ice_prof, dt, jitter)?;
    let expected_slowness_diff =
        (1.0 / ice_prof.s_wave_speed_m_s) - (1.0 / ice_prof.p_wave_speed_m_s);
    let expected_dist = dt / expected_slowness_diff;
    let expected_unc = jitter / expected_slowness_diff;
    assert!((estimate.hypocentral_distance_m - expected_dist).abs() <= 1e-6);
    assert!((estimate.distance_uncertainty_m - expected_unc).abs() <= 1e-6);

    let conduit = sample_stratum(2, CryoMediumZone::SubglacialMeltwaterConduit, -0.5, 0.0, 1.0);
    let conduit_prof = compute_stratum_wave_velocity(&conduit)?;
    let err = solve_ps_hypocentral_distance(&station, &conduit_prof, dt, jitter);
    assert_eq!(err, Err(CryoArrayModelError::InvalidArrivalObservation));
    Ok(())
}

#[test]
fn invalid_stratum_and_station_errors() {
    let bad_temp = sample_stratum(1, CryoMediumZone::ColdPolycrystallineIce, -95.0, 0.0, 0.0);
    assert_eq!(
        compute_stratum_wave_velocity(&bad_temp),
        Err(CryoArrayModelError::InvalidStratumParameter)
    );
    let bad_porosity = sample_stratum(1, CryoMediumZone::CompactedFirnLayer, -10.0, 0.9, 0.0);
    assert_eq!(
        compute_stratum_wave_velocity(&bad_porosity),
        Err(CryoArrayModelError::InvalidStratumParameter)
    );

    let mut model = CryoGlacierSensorArrayModel::default_polar_outlet_glacier();
    model.glacier_sector_code = String::from("   ");
    assert_eq!(model.validate(), Err(CryoArrayModelError::EmptySectorCode));

    let mut too_many_strata = CryoGlacierSensorArrayModel::default_polar_outlet_glacier();
    for idx in 1..=(MAX_ICE_STRATA as u16 + 1) {
        too_many_strata.strata.insert(
            idx,
            sample_stratum(idx, CryoMediumZone::ColdPolycrystallineIce, -10.0, 0.0, 0.0),
        );
    }
    assert_eq!(
        too_many_strata.validate(),
        Err(CryoArrayModelError::StratumCapacityExceeded)
    );

    let mut too_many_stations = CryoGlacierSensorArrayModel::default_polar_outlet_glacier();
    for idx in 1..=(MAX_CRYO_STATIONS as u16 + 1) {
        too_many_stations.stations.insert(idx, sample_station(idx));
    }
    assert_eq!(
        too_many_stations.validate(),
        Err(CryoArrayModelError::StationCapacityExceeded)
    );

    let mut bad_station = CryoGlacierSensorArrayModel::default_polar_outlet_glacier();
    if let Some(node) = bad_station.stations.get_mut(&1) {
        node.sample_rate_hz = 50;
    }
    assert_eq!(
        bad_station.validate(),
        Err(CryoArrayModelError::InvalidStationNode)
    );
}

#[test]
fn fnv1a_64_extra_fields_roundtrip_and_tamper() -> Result<(), CryoArrayModelError> {
    assert_eq!(CRYO_ARRAY_EXTRA_KEY, "cryo_glacier_sensor_array_model_v1");
    assert_eq!(fnv1a_64(b""), 0xcbf2_9ce4_8422_2325);

    let mut model = CryoGlacierSensorArrayModel::default_polar_outlet_glacier();
    let digest = model.recompute_checksum()?;
    assert_ne!(digest, 0);
    model.verify_checksum()?;

    let json = model.to_extra_field_json()?;
    let decoded = CryoGlacierSensorArrayModel::from_extra_field_json(&json)?;
    assert_eq!(decoded, model);

    let tampered = json.replacen("极地末端崩解", "极地异常篡改", 1);
    assert_ne!(tampered, json);
    let err = CryoGlacierSensorArrayModel::from_extra_field_json(&tampered);
    assert!(matches!(
        err,
        Err(CryoArrayModelError::ChecksumMismatch { .. })
    ));
    Ok(())
}

fn contains_ident(source: &str, ident: &str) -> bool {
    let bytes = source.as_bytes();
    let target = ident.as_bytes();
    let mut i = 0usize;
    while i + target.len() <= bytes.len() {
        if &bytes[i..i + target.len()] == target {
            let before_ok = i == 0 || !is_ident_char(bytes[i - 1]);
            let after_ok =
                i + target.len() == bytes.len() || !is_ident_char(bytes[i + target.len()]);
            if before_ok && after_ok {
                return true;
            }
        }
        i += 1;
    }
    false
}

fn is_ident_char(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

#[test]
fn source_hygiene_guard() -> Result<(), String> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("cryo_glacier_sensor_array_model");
    let entries = fs::read_dir(&dir).map_err(|err| err.to_string())?;
    let forbidden_substrings = [
        concat!("/", "/"),
        concat!("/", "*"),
        concat!("*", "/"),
        concat!("Hash", "Map"),
        concat!("Hash", "Set"),
        concat!("trans", "mute"),
        concat!("pan", "ic!"),
        concat!("to", "do!"),
        concat!("unimple", "mented!"),
    ];
    let forbidden_idents = [
        concat!("un", "safe"),
        concat!("ex", "tern"),
        concat!("un", "wrap"),
        concat!("ex", "pect"),
        concat!("g", "en"),
    ];
    let mut file_count = 0usize;
    for entry in entries {
        let entry = entry.map_err(|err| err.to_string())?;
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) != Some("rs") {
            continue;
        }
        file_count += 1;
        let content = fs::read_to_string(&path).map_err(|err| err.to_string())?;
        for token in forbidden_substrings {
            if content.contains(token) {
                return Err(format!("文件 {:?} 命中禁用片段: {}", path.file_name(), token));
            }
        }
        for ident in forbidden_idents {
            if contains_ident(&content, ident) {
                return Err(format!("文件 {:?} 命中禁用标识符: {}", path.file_name(), ident));
            }
        }
    }
    assert!(file_count >= 6);
    Ok(())
}
