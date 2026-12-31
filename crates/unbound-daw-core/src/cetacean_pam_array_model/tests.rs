use super::{
    CETACEAN_PAM_EXTRA_KEY, CETACEAN_PAM_SCHEMA_VERSION, CetaceanPamArrayModel,
    CetaceanPamModelError, CetaceanSpeciesProfile, HydrophoneNode, MAX_HYDROPHONES,
    MAX_SPECIES_PROFILES, MarineHearingGroup, MitigationZoneGeometry, VocalizationKind,
    ZoneOccupancy, classify_zone_occupancy, fnv1a_64,
};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

fn sample_geometry() -> MitigationZoneGeometry {
    MitigationZoneGeometry {
        source_x_meters: 100.0,
        source_y_meters: 200.0,
        exclusion_radius_meters: 500.0,
        monitoring_radius_meters: 1500.0,
        pre_watch_minutes: 30,
        soft_start_minutes: 20,
        silent_clear_minutes: 30,
    }
}

fn sample_hydrophone(node_id: u16) -> HydrophoneNode {
    HydrophoneNode {
        node_id,
        label_zh: format!("水听器阵元-{node_id}"),
        x_meters: f64::from(node_id) * 15.0,
        y_meters: 0.0,
        depth_meters: 25.0,
        sensitivity_db_re_1v_per_upa: -168.5,
        sample_rate_hz: 192_000,
    }
}

fn sample_species(species_id: u16) -> CetaceanSpeciesProfile {
    CetaceanSpeciesProfile {
        species_id,
        name_zh: String::from("瓶鼻海豚"),
        hearing_group: MarineHearingGroup::MidFreqCetacean,
        vocalization: VocalizationKind::OdontoceteClick,
        band_low_hz: 20_000.0,
        band_high_hz: 120_000.0,
        min_ici_ms: 15.0,
        max_ici_ms: 150.0,
    }
}

fn sample_model() -> CetaceanPamArrayModel {
    let mut hydrophones = BTreeMap::new();
    hydrophones.insert(1, sample_hydrophone(1));
    hydrophones.insert(2, sample_hydrophone(2));

    let mut species_profiles = BTreeMap::new();
    species_profiles.insert(10, sample_species(10));
    species_profiles.insert(
        11,
        CetaceanSpeciesProfile {
            species_id: 11,
            name_zh: String::from("座头鲸"),
            hearing_group: MarineHearingGroup::LowFreqCetacean,
            vocalization: VocalizationKind::MysticeteMoan,
            band_low_hz: 30.0,
            band_high_hz: 4000.0,
            min_ici_ms: 0.0,
            max_ici_ms: 0.0,
        },
    );

    let mut active_hydrophone_ids = BTreeSet::new();
    active_hydrophone_ids.insert(1);
    active_hydrophone_ids.insert(2);

    CetaceanPamArrayModel {
        schema_version: CETACEAN_PAM_SCHEMA_VERSION,
        survey_site_zh: String::from("南海风场一期打桩点"),
        water_depth_meters: 42.5,
        zone_geometry: sample_geometry(),
        hydrophones,
        species_profiles,
        active_hydrophone_ids,
        checksum_fnv1a_64: 0,
    }
}

#[test]
fn zone_occupancy_radius_boundaries() -> Result<(), CetaceanPamModelError> {
    let geo = sample_geometry();
    assert_eq!(
        classify_zone_occupancy(&geo, 100.0, 200.0)?,
        ZoneOccupancy::InsideExclusion
    );
    assert_eq!(
        classify_zone_occupancy(&geo, 600.0, 200.0)?,
        ZoneOccupancy::InsideExclusion
    );
    assert_eq!(
        classify_zone_occupancy(&geo, 600.1, 200.0)?,
        ZoneOccupancy::InsideMonitoring
    );
    assert_eq!(
        classify_zone_occupancy(&geo, 1600.0, 200.0)?,
        ZoneOccupancy::InsideMonitoring
    );
    assert_eq!(
        classify_zone_occupancy(&geo, 1600.1, 200.0)?,
        ZoneOccupancy::OutsideMonitoring
    );

    let mut invalid_geo = geo;
    invalid_geo.exclusion_radius_meters = 1600.0;
    invalid_geo.monitoring_radius_meters = 1500.0;
    assert_eq!(
        classify_zone_occupancy(&invalid_geo, 100.0, 200.0),
        Err(CetaceanPamModelError::InvalidZoneRadii)
    );

    let mut zero_geo = geo;
    zero_geo.exclusion_radius_meters = 0.0;
    assert_eq!(
        classify_zone_occupancy(&zero_geo, 100.0, 200.0),
        Err(CetaceanPamModelError::InvalidZoneRadii)
    );

    let mut nan_geo = geo;
    nan_geo.monitoring_radius_meters = f64::NAN;
    assert_eq!(
        classify_zone_occupancy(&nan_geo, 100.0, 200.0),
        Err(CetaceanPamModelError::InvalidZoneRadii)
    );
    Ok(())
}

#[test]
fn invalid_zone_and_hydrophone_errors() {
    let mut empty_site = sample_model();
    empty_site.survey_site_zh = String::from("   ");
    assert_eq!(
        empty_site.validate(),
        Err(CetaceanPamModelError::EmptySurveySite)
    );

    let mut bad_depth = sample_model();
    bad_depth.water_depth_meters = -5.0;
    assert_eq!(
        bad_depth.validate(),
        Err(CetaceanPamModelError::InvalidWaterDepth)
    );

    bad_depth.water_depth_meters = f64::INFINITY;
    assert_eq!(
        bad_depth.validate(),
        Err(CetaceanPamModelError::InvalidWaterDepth)
    );

    let mut bad_radii = sample_model();
    bad_radii.zone_geometry.exclusion_radius_meters = 2000.0;
    assert_eq!(
        bad_radii.validate(),
        Err(CetaceanPamModelError::InvalidZoneRadii)
    );

    let mut bad_hydro_rate = sample_model();
    if let Some(node) = bad_hydro_rate.hydrophones.get_mut(&1) {
        node.sample_rate_hz = 0;
    }
    assert_eq!(
        bad_hydro_rate.validate(),
        Err(CetaceanPamModelError::InvalidHydrophoneSpec)
    );

    let mut bad_hydro_depth = sample_model();
    if let Some(node) = bad_hydro_depth.hydrophones.get_mut(&1) {
        node.depth_meters = -1.0;
    }
    assert_eq!(
        bad_hydro_depth.validate(),
        Err(CetaceanPamModelError::InvalidHydrophoneSpec)
    );

    let mut bad_hydro_coord = sample_model();
    if let Some(node) = bad_hydro_coord.hydrophones.get_mut(&1) {
        node.x_meters = f64::NAN;
    }
    assert_eq!(
        bad_hydro_coord.validate(),
        Err(CetaceanPamModelError::InvalidHydrophoneSpec)
    );

    let mut overflow_hydro = sample_model();
    overflow_hydro.hydrophones.clear();
    for id in 0..=(MAX_HYDROPHONES as u16) {
        overflow_hydro.hydrophones.insert(id, sample_hydrophone(id));
    }
    assert_eq!(
        overflow_hydro.validate(),
        Err(CetaceanPamModelError::HydrophoneCapacityExceeded)
    );
}

#[test]
fn species_band_validation() {
    let mut inverted_band = sample_model();
    if let Some(species) = inverted_band.species_profiles.get_mut(&10) {
        species.band_low_hz = 50_000.0;
        species.band_high_hz = 20_000.0;
    }
    assert_eq!(
        inverted_band.validate(),
        Err(CetaceanPamModelError::InvalidSpeciesBand)
    );

    let mut equal_band = sample_model();
    if let Some(species) = equal_band.species_profiles.get_mut(&10) {
        species.band_low_hz = 20_000.0;
        species.band_high_hz = 20_000.0;
    }
    assert_eq!(
        equal_band.validate(),
        Err(CetaceanPamModelError::InvalidSpeciesBand)
    );

    let mut zero_low = sample_model();
    if let Some(species) = zero_low.species_profiles.get_mut(&10) {
        species.band_low_hz = 0.0;
    }
    assert_eq!(
        zero_low.validate(),
        Err(CetaceanPamModelError::InvalidSpeciesBand)
    );

    let mut nan_high = sample_model();
    if let Some(species) = nan_high.species_profiles.get_mut(&10) {
        species.band_high_hz = f64::NAN;
    }
    assert_eq!(
        nan_high.validate(),
        Err(CetaceanPamModelError::InvalidSpeciesBand)
    );

    let mut overflow_species = sample_model();
    overflow_species.species_profiles.clear();
    for id in 0..=(MAX_SPECIES_PROFILES as u16) {
        overflow_species
            .species_profiles
            .insert(id, sample_species(id));
    }
    assert_eq!(
        overflow_species.validate(),
        Err(CetaceanPamModelError::SpeciesCapacityExceeded)
    );
}

#[test]
fn fnv1a_64_extra_fields_roundtrip_and_tamper() -> Result<(), CetaceanPamModelError> {
    assert_eq!(CETACEAN_PAM_EXTRA_KEY, "cetacean_pam_array_model_v1");
    assert_eq!(fnv1a_64(b""), 0xcbf2_9ce4_8422_2325);
    assert_eq!(fnv1a_64(b"a"), 0xaf63_dc4c_8601_ec8c);

    let mut model = sample_model();
    let digest = model.recompute_checksum()?;
    assert_ne!(digest, 0);
    model.verify_checksum()?;

    let payload = model.to_extra_field_json()?;
    let decoded = CetaceanPamArrayModel::from_extra_field_json(&payload)?;
    assert_eq!(decoded, model);

    let tampered = payload.replace("一期", "二期");
    assert!(matches!(
        CetaceanPamArrayModel::from_extra_field_json(&tampered),
        Err(CetaceanPamModelError::ChecksumMismatch { .. })
    ));

    let bad_json = "{not-valid-json";
    assert!(matches!(
        CetaceanPamArrayModel::from_extra_field_json(bad_json),
        Err(CetaceanPamModelError::CodecFailed(_))
    ));
    Ok(())
}

#[test]
fn source_hygiene_guard() -> Result<(), String> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("cetacean_pam_array_model");
    let entries = fs::read_dir(&dir).map_err(|err| err.to_string())?;

    let double_slash = ["/", "/"].concat();
    let block_open = ["/", "*"].concat();
    let block_close = ["*", "/"].concat();
    let kw_u = ["un", "safe"].concat();
    let kw_e = ["ex", "tern"].concat();
    let kw_tm = ["trans", "mute"].concat();
    let kw_hm = ["Hash", "Map"].concat();
    let kw_hs = ["Hash", "Set"].concat();
    let kw_uw = ["un", "wrap("].concat();
    let kw_ex = ["ex", "pect("].concat();
    let kw_p = ["pa", "nic!"].concat();
    let kw_td = ["to", "do!"].concat();
    let kw_ui = ["unimple", "mented!"].concat();
    let kw_rg = ["Draw2dColor", "::Rgba"].concat();
    let kw_g = ["g", "en"].concat();

    let forbidden_substrings = [
        double_slash,
        block_open,
        block_close,
        kw_u,
        kw_e,
        kw_tm,
        kw_hm,
        kw_hs,
        kw_uw,
        kw_ex,
        kw_p,
        kw_td,
        kw_ui,
        kw_rg,
    ];

    let mut checked = 0usize;
    for entry_res in entries {
        let entry = entry_res.map_err(|err| err.to_string())?;
        let path = entry.path();
        if path.extension().and_then(|ext| ext.to_str()) != Some("rs") {
            continue;
        }
        let content = fs::read_to_string(&path).map_err(|err| err.to_string())?;
        for token in &forbidden_substrings {
            if content.contains(token.as_str()) {
                return Err(format!("文件 {} 命中禁用标记 {}", path.display(), token));
            }
        }
        for word in content.split(|ch: char| !ch.is_ascii_alphanumeric() && ch != '_') {
            if word == kw_g.as_str() {
                return Err(format!("文件 {} 使用了保留字 {}", path.display(), kw_g));
            }
        }
        checked += 1;
    }
    assert_eq!(checked, 5);
    Ok(())
}
