use std::fs;
use std::path::Path;

use super::{
    BOREHOLE_LWD_EXTRA_KEY, BoreholeLwdError, BoreholeLwdSonicModel, BoreholeToolGeometry,
    FormationLithologyKind, MAX_DEPTH_STATIONS, SonicDepthStation, SonicExcitationMode,
    WellboreFluidKind, compute_mud_sound_speed_m_s, derive_petrophysics,
    lithology_matrix_slowness_us_m,
};

fn sample_geometry() -> BoreholeToolGeometry {
    BoreholeToolGeometry {
        borehole_diameter_mm: 215.9,
        collar_outer_diameter_mm: 171.4,
        tx_to_first_rx_m: 2.74,
        rx_spacing_m: 0.1524,
        receiver_count: 8,
        mud_fluid: WellboreFluidKind::WaterBasedMud,
        mud_density_g_cm3: 1.25,
        bottomhole_temp_c: 80.0,
        hydrostatic_pressure_mpa: 30.0,
    }
}

fn sample_station(station_id: u64, dt_p: f64, dt_s: f64) -> SonicDepthStation {
    SonicDepthStation {
        station_id,
        measured_depth_m: 3250.0,
        true_vertical_depth_m: 2980.0,
        caliper_mm: 221.5,
        excitation_mode: SonicExcitationMode::MonopoleCompressional,
        lithology: FormationLithologyKind::Sandstone,
        dt_compressional_us_m: dt_p,
        dt_shear_us_m: dt_s,
        stc_coherence: 0.91,
        mud_pulse_snr_db: 18.5,
    }
}

#[test]
fn mud_sound_speed_temp_pressure_response() -> Result<(), String> {
    let base = sample_geometry();
    let base_speed = compute_mud_sound_speed_m_s(&base).map_err(|err| err.to_string())?;

    let mut hotter = base;
    hotter.bottomhole_temp_c += 50.0;
    let hotter_speed = compute_mud_sound_speed_m_s(&hotter).map_err(|err| err.to_string())?;
    assert!(hotter_speed < base_speed);

    let mut higher_pressure = base;
    higher_pressure.hydrostatic_pressure_mpa += 40.0;
    let pressure_speed =
        compute_mud_sound_speed_m_s(&higher_pressure).map_err(|err| err.to_string())?;
    assert!(pressure_speed > base_speed);

    let mut brine = base;
    brine.mud_fluid = WellboreFluidKind::SyntheticBrine;
    let brine_speed = compute_mud_sound_speed_m_s(&brine).map_err(|err| err.to_string())?;
    assert!(brine_speed > base_speed);

    let mut oil = base;
    oil.mud_fluid = WellboreFluidKind::OilBasedMud;
    let oil_speed = compute_mud_sound_speed_m_s(&oil).map_err(|err| err.to_string())?;
    assert!(oil_speed < base_speed);

    let mut geothermal = base;
    geothermal.mud_fluid = WellboreFluidKind::GeothermalWater;
    let geothermal_speed =
        compute_mud_sound_speed_m_s(&geothermal).map_err(|err| err.to_string())?;
    assert!(geothermal_speed > base_speed);
    Ok(())
}

#[test]
fn petrophysics_vp_vs_poisson_and_wyllie() -> Result<(), String> {
    let geometry = sample_geometry();
    let station = sample_station(1, 250.0, 433.012_701_892_219_3);
    let derived = derive_petrophysics(&station, &geometry).map_err(|err| err.to_string())?;

    assert!((derived.vp_m_s - 4000.0).abs() <= 1.0e-6);
    assert!((derived.vp_vs_ratio - 3.0_f64.sqrt()).abs() <= 1.0e-6);
    assert!((derived.dynamic_poisson_ratio - 0.25).abs() <= 1.0e-6);

    let dt_ma = lithology_matrix_slowness_us_m(FormationLithologyKind::Sandstone);
    let dt_fluid = 1.0e6 / derived.mud_sound_speed_m_s;
    let expected_porosity = ((250.0 - dt_ma) / (dt_fluid - dt_ma)).clamp(0.0, 0.65);
    assert!((derived.wyllie_porosity_frac - expected_porosity).abs() <= 1.0e-9);
    assert!((derived.borehole_washout_ratio - (221.5 / 215.9)).abs() <= 1.0e-9);

    assert_eq!(
        lithology_matrix_slowness_us_m(FormationLithologyKind::Limestone),
        156.0
    );
    assert_eq!(
        lithology_matrix_slowness_us_m(FormationLithologyKind::Dolomite),
        143.0
    );
    assert_eq!(
        lithology_matrix_slowness_us_m(FormationLithologyKind::Shale),
        220.0
    );
    assert_eq!(
        lithology_matrix_slowness_us_m(FormationLithologyKind::GraniteGeothermal),
        165.0
    );
    Ok(())
}

#[test]
fn invalid_geometry_and_slowness_rejection() {
    let mut bad_geo = sample_geometry();
    bad_geo.borehole_diameter_mm = bad_geo.collar_outer_diameter_mm;
    assert_eq!(
        compute_mud_sound_speed_m_s(&bad_geo),
        Err(BoreholeLwdError::InvalidGeometryOrMudParam)
    );

    let mut bad_density = sample_geometry();
    bad_density.mud_density_g_cm3 = 3.2;
    assert_eq!(
        compute_mud_sound_speed_m_s(&bad_density),
        Err(BoreholeLwdError::InvalidGeometryOrMudParam)
    );

    let geo = sample_geometry();
    let equal_slowness = sample_station(2, 250.0, 250.0);
    assert_eq!(
        derive_petrophysics(&equal_slowness, &geo),
        Err(BoreholeLwdError::InvalidSlownessReading)
    );

    let inverted_slowness = sample_station(3, 300.0, 240.0);
    assert_eq!(
        derive_petrophysics(&inverted_slowness, &geo),
        Err(BoreholeLwdError::InvalidSlownessReading)
    );

    let nan_coherence = SonicDepthStation {
        stc_coherence: f64::NAN,
        ..sample_station(4, 250.0, 420.0)
    };
    assert_eq!(
        derive_petrophysics(&nan_coherence, &geo),
        Err(BoreholeLwdError::InvalidSlownessReading)
    );

    let mut empty_code = BoreholeLwdSonicModel::default_exploration_well();
    empty_code.well_code = String::from("   ");
    assert_eq!(empty_code.validate(), Err(BoreholeLwdError::EmptyWellCode));

    let mut bad_rx = BoreholeLwdSonicModel::default_exploration_well();
    bad_rx.geometry.receiver_count = 1;
    assert_eq!(
        bad_rx.validate(),
        Err(BoreholeLwdError::InvalidReceiverCount)
    );

    let mut overflow = BoreholeLwdSonicModel::default_exploration_well();
    for idx in 0..=MAX_DEPTH_STATIONS {
        overflow
            .stations
            .insert(idx as u64, sample_station(idx as u64, 250.0, 430.0));
    }
    assert_eq!(
        overflow.validate(),
        Err(BoreholeLwdError::StationCapacityExceeded)
    );
}

#[test]
fn fnv1a_64_extra_fields_roundtrip_and_tamper() -> Result<(), String> {
    assert_eq!(BOREHOLE_LWD_EXTRA_KEY, "borehole_lwd_sonic_model_v1");

    let mut model = BoreholeLwdSonicModel::default_exploration_well();
    model
        .stations
        .insert(10, sample_station(10, 250.0, 433.0127));
    model.stations.insert(20, sample_station(20, 265.0, 460.0));
    let digest = model.recompute_checksum().map_err(|err| err.to_string())?;
    assert_ne!(digest, 0);

    let json = model.to_extra_field_json().map_err(|err| err.to_string())?;
    let restored =
        BoreholeLwdSonicModel::from_extra_field_json(&json).map_err(|err| err.to_string())?;
    assert_eq!(restored, model);

    let tampered = json.replacen("探井一号", "探井二号", 1);
    assert_ne!(tampered, json);
    let err = match BoreholeLwdSonicModel::from_extra_field_json(&tampered) {
        Ok(_) => return Err(String::from("篡改后的模型未被拒绝")),
        Err(err) => err,
    };
    assert!(matches!(err, BoreholeLwdError::ChecksumMismatch { .. }));
    Ok(())
}

#[test]
fn source_hygiene_guard() -> Result<(), String> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("borehole_lwd_sonic_model");
    let entries = fs::read_dir(&dir).map_err(|err| err.to_string())?;

    let forbidden_tokens = [
        concat!("/", "/"),
        concat!("/", "*"),
        concat!("*", "/"),
        concat!("un", "safe"),
        concat!("ex", "tern"),
        concat!("Hash", "Map"),
        concat!("Hash", "Set"),
        concat!("un", "wrap("),
        concat!("ex", "pect("),
        concat!("pan", "ic!("),
        concat!("to", "do!("),
        concat!("unimple", "mented!("),
        concat!("Draw2dColor::", "Rgba"),
    ];
    let reserved_word = concat!("g", "en");

    let mut checked_files = 0usize;
    for entry_res in entries {
        let entry = entry_res.map_err(|err| err.to_string())?;
        let path = entry.path();
        if path.extension().and_then(|ext| ext.to_str()) != Some("rs") {
            continue;
        }
        checked_files += 1;
        let text = fs::read_to_string(&path).map_err(|err| err.to_string())?;
        for token in forbidden_tokens {
            if text.contains(token) {
                return Err(format!("源文件 {} 命中禁用标记 {}", path.display(), token));
            }
        }
        for word in text.split(|ch: char| !ch.is_ascii_alphanumeric() && ch != '_') {
            if word == reserved_word {
                return Err(format!("源文件 {} 使用了禁用保留字", path.display()));
            }
        }
    }
    assert!(checked_files >= 5);
    Ok(())
}
