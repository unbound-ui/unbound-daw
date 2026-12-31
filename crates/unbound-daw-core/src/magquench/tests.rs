use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::PathBuf;

use super::{
    CryoAeSensorNode, FNV1A_64_OFFSET_BASIS, FNV1A_64_PRIME, MAGQUENCH_EXTRA_KEY, MAX_AE_SENSORS,
    MagnetCoilSpec, MagquenchAeModel, MagquenchModelError, QuenchRiskLevel, QuenchSectorAssessment,
    QuenchSourceKind, classify_quench_risk, compute_felicity_ratio, fnv1a_64,
    load_magquench_model_from_extra_fields, save_magquench_model_to_extra_fields,
    seal_magquench_model, verify_magquench_model,
};

fn sample_coil_spec() -> MagnetCoilSpec {
    MagnetCoilSpec {
        coil_diameter_m: 1.85,
        nominal_current_a: 18_500.0,
        helium_temp_k: 4.2,
        acoustic_velocity_m_s: 4_850.0,
        felicity_warn_ratio: 0.85,
        boiling_floor_alarm_db: -24.0,
    }
}

fn sample_model() -> Result<MagquenchAeModel, String> {
    let spec = sample_coil_spec();
    let ratio = compute_felicity_ratio(16_650.0, 18_000.0).map_err(|err| err.to_string())?;
    let risk = classify_quench_risk(ratio, -42.0, QuenchSourceKind::ConductorStickSlip, &spec)
        .map_err(|err| err.to_string())?;

    let mut sensors = BTreeMap::new();
    sensors.insert(
        1,
        CryoAeSensorNode {
            sensor_id: 1,
            sector_label_zh: "上饼线圈一区".to_string(),
            azimuth_deg: 45.0,
            sample_rate_hz: 192_000,
            enabled: true,
        },
    );
    sensors.insert(
        2,
        CryoAeSensorNode {
            sensor_id: 2,
            sector_label_zh: "下饼线圈二区".to_string(),
            azimuth_deg: 180.0,
            sample_rate_hz: 192_000,
            enabled: true,
        },
    );

    let mut active_sensor_ids = BTreeSet::new();
    active_sensor_ids.insert(1);
    active_sensor_ids.insert(2);

    let mut model = MagquenchAeModel {
        schema_version: 1,
        magnet_tag: "TF-COIL-01".to_string(),
        coil_spec: spec,
        sensors,
        active_sensor_ids,
        assessments: vec![QuenchSectorAssessment {
            sector_id: 1,
            source_kind: QuenchSourceKind::ConductorStickSlip,
            ramp_current_a: 16_650.0,
            prev_max_current_a: 18_000.0,
            felicity_ratio: ratio,
            boiling_floor_db: -42.0,
            risk_level: risk,
        }],
        checksum_fnv1a64: 0,
    };

    let _ = seal_magquench_model(&mut model).map_err(|err| err.to_string())?;
    Ok(model)
}

#[test]
fn felicity_ratio_bounds() -> Result<(), String> {
    let exact = compute_felicity_ratio(9_000.0, 10_000.0).map_err(|err| err.to_string())?;
    assert!((exact - 0.9).abs() < 1.0e-12);

    let zero_onset = compute_felicity_ratio(0.0, 10_000.0).map_err(|err| err.to_string())?;
    assert!((zero_onset - 0.0).abs() < 1.0e-12);

    let upper_edge = compute_felicity_ratio(20_000.0, 10_000.0).map_err(|err| err.to_string())?;
    assert!((upper_edge - 2.0).abs() < 1.0e-12);

    assert_eq!(
        compute_felicity_ratio(5_000.0, 0.0),
        Err(MagquenchModelError::InvalidObservation)
    );
    assert_eq!(
        compute_felicity_ratio(5_000.0, -100.0),
        Err(MagquenchModelError::InvalidObservation)
    );
    assert_eq!(
        compute_felicity_ratio(-1.0, 10_000.0),
        Err(MagquenchModelError::InvalidObservation)
    );
    assert_eq!(
        compute_felicity_ratio(f64::NAN, 10_000.0),
        Err(MagquenchModelError::InvalidObservation)
    );
    assert_eq!(
        compute_felicity_ratio(10_000.0, f64::INFINITY),
        Err(MagquenchModelError::InvalidObservation)
    );
    assert_eq!(
        compute_felicity_ratio(25_000.0, 10_000.0),
        Err(MagquenchModelError::InvalidObservation)
    );

    Ok(())
}

#[test]
fn four_tier_quench_risk_escalation() -> Result<(), String> {
    let spec = sample_coil_spec();

    let tier1 = classify_quench_risk(0.98, -50.0, QuenchSourceKind::MechanicalPreloadRelax, &spec)
        .map_err(|err| err.to_string())?;
    let tier2 = classify_quench_risk(0.90, -45.0, QuenchSourceKind::ConductorStickSlip, &spec)
        .map_err(|err| err.to_string())?;
    let tier3 = classify_quench_risk(0.80, -34.0, QuenchSourceKind::EpoxyMicroCrack, &spec)
        .map_err(|err| err.to_string())?;
    let tier4 = classify_quench_risk(0.78, -22.0, QuenchSourceKind::HeliumFilmBoiling, &spec)
        .map_err(|err| err.to_string())?;

    assert_eq!(tier1, QuenchRiskLevel::NominalCold);
    assert_eq!(tier2, QuenchRiskLevel::TrainingWatch);
    assert_eq!(tier3, QuenchRiskLevel::PrecursorWarning);
    assert_eq!(tier4, QuenchRiskLevel::ImmediateDumpAlarm);
    assert!(tier1 < tier2 && tier2 < tier3 && tier3 < tier4);

    let boiling_precursor =
        classify_quench_risk(0.97, -48.0, QuenchSourceKind::HeliumFilmBoiling, &spec)
            .map_err(|err| err.to_string())?;
    assert_eq!(boiling_precursor, QuenchRiskLevel::PrecursorWarning);

    let boiling_dump =
        classify_quench_risk(0.84, -40.0, QuenchSourceKind::HeliumFilmBoiling, &spec)
            .map_err(|err| err.to_string())?;
    assert_eq!(boiling_dump, QuenchRiskLevel::ImmediateDumpAlarm);

    assert_eq!(
        classify_quench_risk(f64::NAN, -40.0, QuenchSourceKind::ConductorStickSlip, &spec),
        Err(MagquenchModelError::InvalidObservation)
    );
    assert_eq!(
        classify_quench_risk(
            0.90,
            f64::INFINITY,
            QuenchSourceKind::ConductorStickSlip,
            &spec
        ),
        Err(MagquenchModelError::InvalidObservation)
    );

    Ok(())
}

#[test]
fn invalid_coil_spec_rejected() -> Result<(), String> {
    let base = sample_coil_spec();

    let mut zero_diameter = base.clone();
    zero_diameter.coil_diameter_m = 0.0;
    assert_eq!(
        classify_quench_risk(
            0.95,
            -45.0,
            QuenchSourceKind::ConductorStickSlip,
            &zero_diameter
        ),
        Err(MagquenchModelError::InvalidCoilSpec)
    );

    let mut neg_current = base.clone();
    neg_current.nominal_current_a = -500.0;
    assert_eq!(
        classify_quench_risk(
            0.95,
            -45.0,
            QuenchSourceKind::ConductorStickSlip,
            &neg_current
        ),
        Err(MagquenchModelError::InvalidCoilSpec)
    );

    let mut bad_temp = base.clone();
    bad_temp.helium_temp_k = 30.0;
    assert_eq!(
        classify_quench_risk(0.95, -45.0, QuenchSourceKind::ConductorStickSlip, &bad_temp),
        Err(MagquenchModelError::InvalidCoilSpec)
    );

    let mut bad_velocity = base.clone();
    bad_velocity.acoustic_velocity_m_s = f64::NAN;
    assert_eq!(
        classify_quench_risk(
            0.95,
            -45.0,
            QuenchSourceKind::ConductorStickSlip,
            &bad_velocity
        ),
        Err(MagquenchModelError::InvalidCoilSpec)
    );

    let mut bad_warn_ratio = base.clone();
    bad_warn_ratio.felicity_warn_ratio = 1.2;
    assert_eq!(
        classify_quench_risk(
            0.95,
            -45.0,
            QuenchSourceKind::ConductorStickSlip,
            &bad_warn_ratio
        ),
        Err(MagquenchModelError::InvalidCoilSpec)
    );

    let mut empty_tag_model = sample_model()?;
    empty_tag_model.magnet_tag = "   ".to_string();
    assert_eq!(
        seal_magquench_model(&mut empty_tag_model),
        Err(MagquenchModelError::EmptyMagnetTag)
    );

    let mut overflow_model = sample_model()?;
    overflow_model.sensors.clear();
    overflow_model.active_sensor_ids.clear();
    for idx in 0..=(MAX_AE_SENSORS as u16) {
        overflow_model.sensors.insert(
            idx,
            CryoAeSensorNode {
                sensor_id: idx,
                sector_label_zh: "低温测点".to_string(),
                azimuth_deg: 10.0,
                sample_rate_hz: 96_000,
                enabled: true,
            },
        );
    }
    assert_eq!(
        seal_magquench_model(&mut overflow_model),
        Err(MagquenchModelError::SensorCapacityExceeded)
    );

    Ok(())
}

#[test]
fn fnv1a64_extra_fields_roundtrip_and_tamper() -> Result<(), String> {
    assert_eq!(FNV1A_64_OFFSET_BASIS, 0xcbf2_9ce4_8422_2325);
    assert_eq!(FNV1A_64_PRIME, 0x0100_0000_01b3);
    assert_eq!(fnv1a_64(b""), FNV1A_64_OFFSET_BASIS);
    assert_eq!(fnv1a_64(b"foobar"), 0x8594_4171_f739_67e8);

    let model = sample_model()?;
    verify_magquench_model(&model).map_err(|err| err.to_string())?;

    let mut extra_fields: BTreeMap<String, serde_json::Value> = BTreeMap::new();
    save_magquench_model_to_extra_fields(&mut extra_fields, &model)
        .map_err(|err| err.to_string())?;
    assert!(extra_fields.contains_key(MAGQUENCH_EXTRA_KEY));

    let loaded =
        load_magquench_model_from_extra_fields(&extra_fields).map_err(|err| err.to_string())?;
    assert_eq!(loaded, model);

    let mut tampered_model = loaded.clone();
    tampered_model.magnet_tag = "TF-COIL-02".to_string();
    let verify_err = verify_magquench_model(&tampered_model);
    assert!(matches!(
        verify_err,
        Err(MagquenchModelError::ChecksumMismatch { .. })
    ));

    let mut tampered_extra = extra_fields.clone();
    if let Some(entry) = tampered_extra.get_mut(MAGQUENCH_EXTRA_KEY)
        && let Some(obj) = entry.as_object_mut()
    {
        obj.insert(
            "magnet_tag".to_string(),
            serde_json::Value::String("TF-COIL-99".to_string()),
        );
    }
    let load_err = load_magquench_model_from_extra_fields(&tampered_extra);
    assert!(matches!(
        load_err,
        Err(MagquenchModelError::ChecksumMismatch { .. })
    ));

    let payload_bytes = b"magquench_ae_model_v1_payload";
    let base_hash = fnv1a_64(payload_bytes);
    for idx in 0..payload_bytes.len() {
        let mut mutated = payload_bytes.to_vec();
        mutated[idx] ^= 0x01;
        assert_ne!(fnv1a_64(&mutated), base_hash);
    }

    Ok(())
}

#[test]
fn source_hygiene_guard() -> Result<(), String> {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("magquench");
    let entries = fs::read_dir(&dir).map_err(|err| err.to_string())?;

    let forbidden_tokens = [
        ["/", "/"].concat(),
        ["/", "*"].concat(),
        ["*", "/"].concat(),
        ["un", "safe"].concat(),
        ["ex", "tern"].concat(),
        ["trans", "mute"].concat(),
        ["Hash", "Map"].concat(),
        ["Hash", "Set"].concat(),
        ["un", "wrap("].concat(),
        ["ex", "pect("].concat(),
        ["pa", "nic!"].concat(),
        ["to", "do!"].concat(),
        ["unimple", "mented!"].concat(),
        ["unreach", "able!"].concat(),
    ];

    let mut checked = 0usize;
    for entry_res in entries {
        let entry = entry_res.map_err(|err| err.to_string())?;
        let path = entry.path();
        if path.extension().and_then(|ext| ext.to_str()) != Some("rs") {
            continue;
        }
        checked += 1;
        let source = fs::read_to_string(&path).map_err(|err| err.to_string())?;
        for token in &forbidden_tokens {
            assert!(
                !source.contains(token),
                "文件 {:?} 包含禁用词条 {}",
                path,
                token
            );
        }
        let has_gen_ident = source
            .split(|ch: char| !(ch.is_ascii_alphanumeric() || ch == '_'))
            .any(|ident| ident == ["g", "en"].concat());
        assert!(!has_gen_ident, "文件 {:?} 包含保留标识符", path);
    }

    assert_eq!(checked, 5);
    Ok(())
}
