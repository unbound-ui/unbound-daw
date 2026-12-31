use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use super::{
    CorrugationClass, FNV1A_64_OFFSET_BASIS, MAX_CORRUGATION_BANDS,
    RAIL_WHEEL_FLAT_MODEL_EXTRA_KEY, RailCorrugationBand, RailWheelFlatCorrugationSnapshot,
    RailWheelModelError, WheelFlatImpactSample, WheelFlatSeverity, build_snapshot_with_checksum,
    classify_flat_severity, compute_wheel_rotation_interval_ms, fnv1a_64, verify_snapshot_checksum,
};

fn make_impact(
    axle_index: u16,
    side_left: bool,
    peak_impact_db_re_20upa: f64,
    estimated_flat_length_mm: f64,
    crest_factor: f64,
) -> Result<WheelFlatImpactSample, RailWheelModelError> {
    let severity = classify_flat_severity(estimated_flat_length_mm, crest_factor)?;
    let repetition_interval_ms = compute_wheel_rotation_interval_ms(860.0, 120.0)?;
    Ok(WheelFlatImpactSample {
        axle_index,
        side_left,
        wheel_diameter_mm: 860.0,
        peak_impact_db_re_20upa,
        repetition_interval_ms,
        estimated_flat_length_mm,
        crest_factor,
        severity,
    })
}

fn make_band(wavelength_mm: f64, classification: CorrugationClass) -> RailCorrugationBand {
    RailCorrugationBand {
        wavelength_mm,
        spatial_freq_cycles_per_m: 1000.0 / wavelength_mm,
        roughness_level_db_re_1um: 4.5,
        en15610_limit_db_re_1um: 3.0,
        classification,
    }
}

#[test]
fn extra_field_key_matches_rfc_contract() {
    assert_eq!(
        RAIL_WHEEL_FLAT_MODEL_EXTRA_KEY,
        "rail_wheel_flat_corrugation_model_v1"
    );
}

#[test]
fn wheel_rotation_interval_calculation_and_bounds() -> Result<(), RailWheelModelError> {
    let interval_ms = compute_wheel_rotation_interval_ms(860.0, 120.0)?;
    let expected_ms = (std::f64::consts::PI * 0.86 / (120.0 / 3.6)) * 1000.0;
    assert!((interval_ms - expected_ms).abs() < 1.0e-9);

    assert_eq!(
        compute_wheel_rotation_interval_ms(0.0, 100.0),
        Err(RailWheelModelError::InvalidWheelDiameter)
    );
    assert_eq!(
        compute_wheel_rotation_interval_ms(-840.0, 100.0),
        Err(RailWheelModelError::InvalidWheelDiameter)
    );
    assert_eq!(
        compute_wheel_rotation_interval_ms(f64::NAN, 100.0),
        Err(RailWheelModelError::InvalidWheelDiameter)
    );
    assert_eq!(
        compute_wheel_rotation_interval_ms(860.0, 0.5),
        Err(RailWheelModelError::InvalidTrainSpeed)
    );
    assert_eq!(
        compute_wheel_rotation_interval_ms(860.0, 450.1),
        Err(RailWheelModelError::InvalidTrainSpeed)
    );
    assert_eq!(
        compute_wheel_rotation_interval_ms(860.0, f64::INFINITY),
        Err(RailWheelModelError::InvalidTrainSpeed)
    );
    Ok(())
}

#[test]
fn flat_severity_classification_thresholds() -> Result<(), RailWheelModelError> {
    assert_eq!(
        classify_flat_severity(10.0, 4.0)?,
        WheelFlatSeverity::Normal
    );
    assert_eq!(classify_flat_severity(15.0, 3.5)?, WheelFlatSeverity::Watch);
    assert_eq!(classify_flat_severity(12.0, 6.0)?, WheelFlatSeverity::Watch);
    assert_eq!(
        classify_flat_severity(30.0, 4.0)?,
        WheelFlatSeverity::Warning
    );
    assert_eq!(
        classify_flat_severity(10.0, 8.5)?,
        WheelFlatSeverity::Warning
    );
    assert_eq!(
        classify_flat_severity(50.0, 5.0)?,
        WheelFlatSeverity::Critical
    );
    assert_eq!(
        classify_flat_severity(10.0, 12.0)?,
        WheelFlatSeverity::Critical
    );
    assert_eq!(
        classify_flat_severity(f64::NAN, 5.0),
        Err(RailWheelModelError::NonFiniteValue)
    );
    assert_eq!(
        classify_flat_severity(10.0, f64::NEG_INFINITY),
        Err(RailWheelModelError::NonFiniteValue)
    );
    Ok(())
}

#[test]
fn corrugation_band_limit_is_enforced() {
    let too_many_bands: Vec<RailCorrugationBand> = (0..=MAX_CORRUGATION_BANDS)
        .map(|idx| make_band(20.0 + idx as f64, CorrugationClass::ShortPitch))
        .collect();
    assert_eq!(
        build_snapshot_with_checksum(120.0, 860.0, Vec::new(), too_many_bands),
        Err(RailWheelModelError::TooManyCorrugationBands)
    );
}

#[test]
fn fnv1a_64_is_deterministic() {
    assert_eq!(fnv1a_64(b""), FNV1A_64_OFFSET_BASIS);
    let sample = b"1|120.000|860.000|3|2";
    let first = fnv1a_64(sample);
    let second = fnv1a_64(sample);
    assert_eq!(first, second);
    assert_ne!(first, FNV1A_64_OFFSET_BASIS);
}

#[test]
fn snapshot_checksum_aggregation_and_json_roundtrip() -> Result<(), String> {
    let impacts = vec![
        make_impact(1, true, 98.5, 12.0, 5.0).map_err(|err| err.to_string())?,
        make_impact(1, false, 106.2, 32.0, 7.2).map_err(|err| err.to_string())?,
        make_impact(2, true, 114.8, 54.0, 12.4).map_err(|err| err.to_string())?,
    ];
    let bands = vec![
        make_band(35.0, CorrugationClass::ShortPitch),
        make_band(120.0, CorrugationClass::LongPitch),
        make_band(250.0, CorrugationClass::RuttingWave),
    ];

    let snapshot = build_snapshot_with_checksum(120.0, 860.0, impacts, bands)
        .map_err(|err| err.to_string())?;
    verify_snapshot_checksum(&snapshot).map_err(|err| err.to_string())?;

    assert_eq!(snapshot.per_axle_max_db.get(&1).copied(), Some(106.2));
    assert_eq!(snapshot.per_axle_max_db.get(&2).copied(), Some(114.8));

    let repeated = build_snapshot_with_checksum(
        120.0,
        860.0,
        snapshot.impacts.clone(),
        snapshot.corrugation_bands.clone(),
    )
    .map_err(|err| err.to_string())?;
    assert_eq!(snapshot.checksum_fnv1a64, repeated.checksum_fnv1a64);

    let json = serde_json::to_string(&snapshot).map_err(|err| err.to_string())?;
    let mut extra_fields: BTreeMap<String, String> = BTreeMap::new();
    extra_fields.insert(RAIL_WHEEL_FLAT_MODEL_EXTRA_KEY.to_string(), json);

    let raw = extra_fields
        .get(RAIL_WHEEL_FLAT_MODEL_EXTRA_KEY)
        .ok_or_else(|| "缺少持久化键".to_string())?;
    let restored: RailWheelFlatCorrugationSnapshot =
        serde_json::from_str(raw).map_err(|err| err.to_string())?;
    assert_eq!(restored, snapshot);
    verify_snapshot_checksum(&restored).map_err(|err| err.to_string())?;

    let mut tampered = restored;
    tampered.checksum_fnv1a64 ^= 1;
    assert_eq!(
        verify_snapshot_checksum(&tampered),
        Err(RailWheelModelError::ChecksumMismatch)
    );
    Ok(())
}

#[test]
fn error_messages_are_simplified_chinese() {
    let errors = [
        RailWheelModelError::InvalidWheelDiameter,
        RailWheelModelError::InvalidTrainSpeed,
        RailWheelModelError::TooManyCorrugationBands,
        RailWheelModelError::ChecksumMismatch,
        RailWheelModelError::NonFiniteValue,
    ];
    for err in errors {
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(msg.chars().all(|ch| !ch.is_ascii_alphabetic()));
    }
}

#[test]
fn source_hygiene_guard() -> Result<(), String> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("rail_wheel_flat_corrugation_model");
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
    assert_eq!(checked, 3);
    Ok(())
}
