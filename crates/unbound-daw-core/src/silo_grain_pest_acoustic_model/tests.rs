use super::{
    DominantPestSpecies, GrainBulkPhysicalState, InfestationDensityGrade, MAX_SILO_PEST_PROBES,
    SILO_PEST_MODEL_EXTRA_KEY, SiloGrainPestAcousticModel, SiloPestAcousticProbe,
    SiloPestModelError, StoredGrainKind, assess_pest_density, decode_extra_field,
    encode_extra_field, estimate_grain_attenuation, fnv1a_64, grade_label_zh, grain_kind_label_zh,
    species_label_zh,
};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

fn sample_bulk(grain_kind: StoredGrainKind, moisture_pct: f64) -> GrainBulkPhysicalState {
    GrainBulkPhysicalState {
        grain_kind,
        moisture_pct,
        bulk_temp_c: 20.0,
        porosity_fraction: 0.40,
        silo_diameter_m: 16.0,
        grain_depth_m: 24.0,
    }
}

fn sample_probe(probe_id: u16, enabled: bool) -> SiloPestAcousticProbe {
    SiloPestAcousticProbe {
        probe_id,
        zone_label_zh: format!("仓内第{}测点", probe_id),
        depth_m: 6.0,
        radius_m: 3.5,
        sample_rate_hz: 32_000,
        sensitivity_mv_per_pa: 18.5,
        enabled,
    }
}

#[test]
fn grain_attenuation_moisture_and_freq_monotonicity() -> Result<(), SiloPestModelError> {
    let dry_wheat = sample_bulk(StoredGrainKind::Wheat, 11.5);
    let wet_paddy = sample_bulk(StoredGrainKind::PaddyRice, 18.5);
    let dry_2k = estimate_grain_attenuation(&dry_wheat, 2_000.0, 48.0)?;
    let dry_6k = estimate_grain_attenuation(&dry_wheat, 6_000.0, 48.0)?;
    let wet_6k = estimate_grain_attenuation(&wet_paddy, 6_000.0, 48.0)?;

    assert!(dry_6k.attenuation_db_per_m > dry_2k.attenuation_db_per_m);
    assert!(dry_6k.effective_listen_radius_m < dry_2k.effective_listen_radius_m);
    assert!(wet_6k.attenuation_db_per_m > dry_6k.attenuation_db_per_m);
    assert!(wet_6k.effective_listen_radius_m < dry_6k.effective_listen_radius_m);

    let expected_wet_6k =
        1.18 * (1.0 + 0.035 * (18.5 - 12.0)) * (18.0 + 6.5 * 6.0) * (1.0 - 0.55 * 0.40);
    assert!((wet_6k.attenuation_db_per_m - expected_wet_6k).abs() <= 1e-9);
    assert_eq!(grain_kind_label_zh(StoredGrainKind::Wheat), "小麦");
    assert_eq!(grain_kind_label_zh(StoredGrainKind::PaddyRice), "稻谷");
    Ok(())
}

#[test]
fn weevil_and_borer_species_classification() -> Result<(), SiloPestModelError> {
    let none = assess_pest_density(1, 0.5, 3_200.0, 4.0, StoredGrainKind::Wheat)?;
    assert_eq!(none.species_hint, DominantPestSpecies::NoneDetected);
    assert_eq!(species_label_zh(none.species_hint), "未检出明显害虫");

    let weevil = assess_pest_density(2, 12.0, 3_600.0, 3.5, StoredGrainKind::Wheat)?;
    assert_eq!(weevil.species_hint, DominantPestSpecies::RiceWeevil);
    assert_eq!(species_label_zh(weevil.species_hint), "米象");

    let borer = assess_pest_density(3, 15.0, 5_600.0, 4.5, StoredGrainKind::PaddyRice)?;
    assert_eq!(borer.species_hint, DominantPestSpecies::LesserGrainBorer);
    assert_eq!(species_label_zh(borer.species_hint), "谷蠹");

    let beetle = assess_pest_density(4, 18.0, 1_800.0, 12.0, StoredGrainKind::CornMaize)?;
    assert_eq!(beetle.species_hint, DominantPestSpecies::RustRedFlourBeetle);
    assert_eq!(species_label_zh(beetle.species_hint), "赤拟谷盗");

    let mixed = assess_pest_density(5, 20.0, 3_200.0, 15.0, StoredGrainKind::Soybean)?;
    assert_eq!(mixed.species_hint, DominantPestSpecies::MixedInfestation);
    assert_eq!(species_label_zh(mixed.species_hint), "混合虫害");
    Ok(())
}

#[test]
fn four_infestation_density_grades() -> Result<(), SiloPestModelError> {
    let free = assess_pest_density(1, 4.0, 3_500.0, 4.0, StoredGrainKind::Wheat)?;
    assert_eq!(free.grade, InfestationDensityGrade::VirtuallyPestFree);
    assert_eq!(grade_label_zh(free.grade), "基本无虫");

    let light = assess_pest_density(2, 10.0, 3_500.0, 4.0, StoredGrainKind::Wheat)?;
    assert_eq!(light.grade, InfestationDensityGrade::LightInfestation);
    assert_eq!(grade_label_zh(light.grade), "轻度害虫");

    let moderate = assess_pest_density(3, 50.0, 3_500.0, 4.0, StoredGrainKind::Wheat)?;
    assert_eq!(moderate.grade, InfestationDensityGrade::ModerateInfestation);
    assert_eq!(grade_label_zh(moderate.grade), "中度害虫");

    let severe = assess_pest_density(4, 90.0, 3_500.0, 4.0, StoredGrainKind::Wheat)?;
    assert_eq!(severe.grade, InfestationDensityGrade::SevereInfestation);
    assert_eq!(grade_label_zh(severe.grade), "重度害虫");
    Ok(())
}

#[test]
fn invalid_bulk_and_probe_rejection() -> Result<(), SiloPestModelError> {
    let bad_moisture = sample_bulk(StoredGrainKind::Wheat, 35.0);
    assert_eq!(
        estimate_grain_attenuation(&bad_moisture, 3_000.0, 40.0),
        Err(SiloPestModelError::InvalidGrainBulkState)
    );
    let nan_freq = sample_bulk(StoredGrainKind::CornMaize, 13.0);
    assert_eq!(
        estimate_grain_attenuation(&nan_freq, f64::NAN, 40.0),
        Err(SiloPestModelError::InvalidGrainBulkState)
    );
    assert_eq!(
        assess_pest_density(1, -1.0, 3_000.0, 4.0, StoredGrainKind::Wheat),
        Err(SiloPestModelError::InvalidAcousticObservation)
    );
    assert_eq!(
        SiloGrainPestAcousticModel::new("   ".to_string(), "一号仓".to_string(), nan_freq),
        Err(SiloPestModelError::EmptySiloCode)
    );

    let mut model =
        SiloGrainPestAcousticModel::new("S-01".to_string(), "一号立筒仓".to_string(), nan_freq)?;
    let mut bad_probe = sample_probe(1, true);
    bad_probe.radius_m = 20.0;
    assert_eq!(
        model.upsert_probe(bad_probe),
        Err(SiloPestModelError::InvalidProbeSpec)
    );

    for idx in 1..=(MAX_SILO_PEST_PROBES as u16) {
        model.upsert_probe(sample_probe(idx, idx % 2 == 1))?;
    }
    assert_eq!(
        model.upsert_probe(sample_probe((MAX_SILO_PEST_PROBES as u16) + 1, true)),
        Err(SiloPestModelError::ProbeCapacityExceeded)
    );
    Ok(())
}

#[test]
fn fnv1a_64_extra_fields_roundtrip_and_tamper() -> Result<(), SiloPestModelError> {
    assert_eq!(fnv1a_64(b""), 0xcbf2_9ce4_8422_2325);
    assert_eq!(fnv1a_64(b"a"), 0xaf63_dc4c_8601_ec8c);
    assert_eq!(fnv1a_64(b"foobar"), 0x8594_4171_f739_67e8);
    let bulk = sample_bulk(StoredGrainKind::Wheat, 12.8);
    let mut model = SiloGrainPestAcousticModel::new(
        "SILO-A07".to_string(),
        "东区七号小麦仓".to_string(),
        bulk,
    )?;
    model.upsert_probe(sample_probe(1, true))?;
    model.upsert_probe(sample_probe(2, false))?;

    let (key, payload) = encode_extra_field(&model)?;
    assert_eq!(key, SILO_PEST_MODEL_EXTRA_KEY);

    let mut extra_fields = BTreeMap::new();
    extra_fields.insert(key.to_string(), payload.clone());

    let decoded = decode_extra_field(&extra_fields)?;
    assert_eq!(decoded, Some(model.clone()));

    let tampered_payload = payload.replacen("东区七号小麦仓", "东区八号小麦仓", 1);
    assert_ne!(tampered_payload, payload);
    extra_fields.insert(key.to_string(), tampered_payload);

    let tamper_res = decode_extra_field(&extra_fields);
    assert!(matches!(
        tamper_res,
        Err(SiloPestModelError::ChecksumMismatch { .. })
    ));

    let empty_fields = BTreeMap::new();
    assert_eq!(decode_extra_field(&empty_fields)?, None);
    Ok(())
}

#[test]
fn source_hygiene_guard() -> Result<(), String> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("silo_grain_pest_acoustic_model");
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
    assert_eq!(checked, 6);
    Ok(())
}
