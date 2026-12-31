use super::{
    BrickSpallAssessment, BrickSpallSeverity, FNV1A_64_OFFSET_BASIS, KILN_BRICK_SPALL_EXTRA_KEY,
    KilnAcousticSensorNode, KilnGeometrySpec, KilnSpallModelError, KilnThermalZoneKind,
    MAX_KILN_SENSORS, RotaryKilnBrickSpallModel, classify_brick_spall_severity,
    compute_rotation_period_s, fnv1a_64, load_spall_model_from_extra_fields,
    save_spall_model_to_extra_fields, seal_spall_model, verify_spall_model,
};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

fn sample_geometry() -> KilnGeometrySpec {
    KilnGeometrySpec {
        kiln_length_m: 74.0,
        shell_diameter_m: 4.8,
        rotation_rpm: 3.0,
        nominal_brick_thickness_mm: 220.0,
        shell_warn_temp_c: 350.0,
        shell_critical_temp_c: 420.0,
    }
}

fn sample_sensor(sensor_id: u16, enabled: bool) -> KilnAcousticSensorNode {
    KilnAcousticSensorNode {
        sensor_id,
        zone_label_zh: format!("烧成带第{}号声发射测点", sensor_id),
        axial_pos_m: 12.0 + f64::from(sensor_id),
        zone_kind: KilnThermalZoneKind::BurningZone,
        sample_rate_hz: 48_000,
        enabled,
    }
}

fn sample_model() -> Result<RotaryKilnBrickSpallModel, KilnSpallModelError> {
    let geometry = sample_geometry();
    let mut sensors = BTreeMap::new();
    let mut active_sensor_ids = BTreeSet::new();
    sensors.insert(1, sample_sensor(1, true));
    sensors.insert(2, sample_sensor(2, false));
    active_sensor_ids.insert(1);

    let severity = classify_brick_spall_severity(2.4, 0.72, 310.0, &geometry)?;
    let assessments = vec![BrickSpallAssessment {
        zone_id: 1,
        circumferential_deg: 135.0,
        impact_rate_per_rev: 2.4,
        remaining_brick_ratio: 0.72,
        shell_temp_c: 310.0,
        severity,
    }];

    let mut model = RotaryKilnBrickSpallModel {
        schema_version: 1,
        kiln_tag: "KILN-01".to_string(),
        geometry,
        sensors,
        active_sensor_ids,
        assessments,
        checksum_fnv1a64: 0,
    };
    seal_spall_model(&mut model)?;
    Ok(model)
}

#[test]
fn rotation_period_bounds() -> Result<(), KilnSpallModelError> {
    let p_slow = compute_rotation_period_s(0.5)?;
    assert!((p_slow - 120.0).abs() <= 1e-9);
    let p_nom = compute_rotation_period_s(3.0)?;
    assert!((p_nom - 20.0).abs() <= 1e-9);
    let p_fast = compute_rotation_period_s(60.0)?;
    assert!((p_fast - 1.0).abs() <= 1e-9);

    assert_eq!(
        compute_rotation_period_s(0.0),
        Err(KilnSpallModelError::InvalidGeometryOrThreshold)
    );
    assert_eq!(
        compute_rotation_period_s(-2.5),
        Err(KilnSpallModelError::InvalidGeometryOrThreshold)
    );
    assert_eq!(
        compute_rotation_period_s(f64::NAN),
        Err(KilnSpallModelError::InvalidGeometryOrThreshold)
    );
    assert_eq!(
        compute_rotation_period_s(f64::INFINITY),
        Err(KilnSpallModelError::InvalidGeometryOrThreshold)
    );
    assert_eq!(
        compute_rotation_period_s(61.0),
        Err(KilnSpallModelError::InvalidGeometryOrThreshold)
    );
    Ok(())
}

#[test]
fn four_tier_spall_severity_escalation() -> Result<(), KilnSpallModelError> {
    let geom = sample_geometry();

    let intact = classify_brick_spall_severity(0.4, 0.94, 240.0, &geom)?;
    assert_eq!(intact, BrickSpallSeverity::IntactNominal);

    let watch = classify_brick_spall_severity(2.0, 0.78, 305.0, &geom)?;
    assert_eq!(watch, BrickSpallSeverity::CoatingThinningWatch);

    let warn = classify_brick_spall_severity(6.0, 0.50, 360.0, &geom)?;
    assert_eq!(warn, BrickSpallSeverity::BrickSpallWarning);

    let emergency = classify_brick_spall_severity(15.0, 0.25, 430.0, &geom)?;
    assert_eq!(emergency, BrickSpallSeverity::RedSpotEmergency);

    assert!(intact < watch);
    assert!(watch < warn);
    assert!(warn < emergency);

    assert_eq!(
        classify_brick_spall_severity(0.2, 0.95, 420.0, &geom)?,
        BrickSpallSeverity::RedSpotEmergency
    );
    assert_eq!(
        classify_brick_spall_severity(0.2, 0.28, 220.0, &geom)?,
        BrickSpallSeverity::RedSpotEmergency
    );
    assert_eq!(
        classify_brick_spall_severity(12.5, 0.95, 220.0, &geom)?,
        BrickSpallSeverity::RedSpotEmergency
    );
    Ok(())
}

#[test]
fn invalid_geometry_and_temp_order_rejected() -> Result<(), KilnSpallModelError> {
    let mut inverted_temp = sample_geometry();
    inverted_temp.shell_warn_temp_c = 420.0;
    inverted_temp.shell_critical_temp_c = 380.0;
    assert_eq!(
        classify_brick_spall_severity(1.0, 0.9, 250.0, &inverted_temp),
        Err(KilnSpallModelError::InvalidGeometryOrThreshold)
    );

    let mut equal_temp = sample_geometry();
    equal_temp.shell_warn_temp_c = 360.0;
    equal_temp.shell_critical_temp_c = 360.0;
    assert_eq!(
        classify_brick_spall_severity(1.0, 0.9, 250.0, &equal_temp),
        Err(KilnSpallModelError::InvalidGeometryOrThreshold)
    );

    let mut bad_length = sample_geometry();
    bad_length.kiln_length_m = 0.0;
    assert_eq!(
        classify_brick_spall_severity(1.0, 0.9, 250.0, &bad_length),
        Err(KilnSpallModelError::InvalidGeometryOrThreshold)
    );

    let mut bad_rpm = sample_geometry();
    bad_rpm.rotation_rpm = -1.0;
    assert_eq!(
        classify_brick_spall_severity(1.0, 0.9, 250.0, &bad_rpm),
        Err(KilnSpallModelError::InvalidGeometryOrThreshold)
    );

    let geom = sample_geometry();
    assert_eq!(
        classify_brick_spall_severity(f64::NAN, 0.9, 250.0, &geom),
        Err(KilnSpallModelError::InvalidSpallObservation)
    );
    assert_eq!(
        classify_brick_spall_severity(1.0, 1.2, 250.0, &geom),
        Err(KilnSpallModelError::InvalidSpallObservation)
    );
    assert_eq!(
        classify_brick_spall_severity(1.0, 0.9, f64::INFINITY, &geom),
        Err(KilnSpallModelError::InvalidSpallObservation)
    );

    let mut empty_tag_model = sample_model()?;
    empty_tag_model.kiln_tag = "   ".to_string();
    assert_eq!(
        seal_spall_model(&mut empty_tag_model),
        Err(KilnSpallModelError::EmptyKilnTag)
    );

    let mut overflow_model = sample_model()?;
    for idx in 1..=((MAX_KILN_SENSORS as u16) + 1) {
        overflow_model.sensors.insert(idx, sample_sensor(idx, true));
    }
    assert_eq!(
        seal_spall_model(&mut overflow_model),
        Err(KilnSpallModelError::SensorCapacityExceeded)
    );
    Ok(())
}

#[test]
fn fnv1a64_extra_fields_roundtrip_and_tamper() -> Result<(), KilnSpallModelError> {
    assert_eq!(fnv1a_64(b""), FNV1A_64_OFFSET_BASIS);
    assert_eq!(fnv1a_64(b"a"), 0xaf63_dc4c_8601_ec8c);
    assert_eq!(fnv1a_64(b"foobar"), 0x8594_4171_f739_67e8);

    let model = sample_model()?;
    verify_spall_model(&model)?;

    let mut extra_fields = BTreeMap::new();
    save_spall_model_to_extra_fields(&mut extra_fields, &model)?;
    assert!(extra_fields.contains_key(KILN_BRICK_SPALL_EXTRA_KEY));

    let loaded = load_spall_model_from_extra_fields(&extra_fields)?;
    assert_eq!(loaded, model);

    let raw_json = serde_json::to_string(&loaded)
        .map_err(|err| KilnSpallModelError::CodecFailed(err.to_string()))?;
    let tampered_json = raw_json.replacen("KILN-01", "KILN-02", 1);
    assert_ne!(tampered_json, raw_json);
    let tampered_value: serde_json::Value = serde_json::from_str(&tampered_json)
        .map_err(|err| KilnSpallModelError::CodecFailed(err.to_string()))?;
    extra_fields.insert(KILN_BRICK_SPALL_EXTRA_KEY.to_string(), tampered_value);

    let tamper_res = load_spall_model_from_extra_fields(&extra_fields);
    assert!(matches!(
        tamper_res,
        Err(KilnSpallModelError::ChecksumMismatch { .. })
    ));

    let empty_fields = BTreeMap::new();
    assert!(matches!(
        load_spall_model_from_extra_fields(&empty_fields),
        Err(KilnSpallModelError::CodecFailed(_))
    ));
    Ok(())
}

#[test]
fn source_hygiene_guard() -> Result<(), String> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("rotary_kiln_brick_spall_model");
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
    let kw_ur = ["un", "reachable!"].concat();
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
        kw_ur,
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
