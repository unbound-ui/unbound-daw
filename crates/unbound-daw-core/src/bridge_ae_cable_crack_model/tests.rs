use super::{
    AeHitRecord, BRIDGE_AE_CABLE_CRACK_MODEL_EXTRA_KEY, BridgeAeCableCrackReport,
    BridgeAeModelError, CableDamageClass, CrackFailureMode, FNV1A_64_OFFSET_BASIS,
    RaAfBoundaryConfig, compute_ra_af, evaluate_cable_crack_report, export_crack_report_csv,
    fnv1a_64, serialize_to_extra_field,
};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

fn make_hit(
    event_id: u64,
    member_id: &str,
    peak_amplitude_db: f64,
    rise_time_us: f64,
    duration_us: f64,
    ring_counts: u32,
    abs_energy_aj: f64,
) -> AeHitRecord {
    AeHitRecord {
        event_id,
        timestamp_ms: event_id as f64 * 10.0,
        member_id: String::from(member_id),
        peak_amplitude_db,
        rise_time_us,
        duration_us,
        ring_counts,
        abs_energy_aj,
        localized_pos_m: 12.5,
        tdoa_residual_ms: 0.02,
    }
}

#[test]
fn b_value_mle_and_lsq_monotonicity() -> Result<(), BridgeAeModelError> {
    let config = RaAfBoundaryConfig::default();

    let low_risk_hits = vec![
        make_hit(1, "C-01", 40.0, 20.0, 200.0, 25, 2.0e3),
        make_hit(2, "C-01", 41.0, 20.0, 200.0, 25, 2.2e3),
        make_hit(3, "C-01", 42.0, 20.0, 200.0, 25, 2.5e3),
        make_hit(4, "C-01", 45.0, 20.0, 200.0, 25, 3.0e3),
    ];
    let medium_risk_hits = vec![
        make_hit(1, "C-01", 40.0, 20.0, 200.0, 25, 2.0e3),
        make_hit(2, "C-01", 43.0, 20.0, 200.0, 25, 4.0e3),
        make_hit(3, "C-01", 47.0, 20.0, 200.0, 25, 8.0e3),
        make_hit(4, "C-01", 52.0, 20.0, 200.0, 25, 1.5e4),
    ];
    let high_risk_hits = vec![
        make_hit(1, "C-01", 40.0, 20.0, 200.0, 25, 2.0e3),
        make_hit(2, "C-01", 55.0, 20.0, 200.0, 25, 1.2e5),
        make_hit(3, "C-01", 74.0, 15.0, 180.0, 25, 1.8e5),
        make_hit(4, "C-01", 80.0, 10.0, 150.0, 25, 2.5e5),
    ];

    let r_low = evaluate_cable_crack_report("C-01", &low_risk_hits, &config)?;
    let r_mid = evaluate_cable_crack_report("C-01", &medium_risk_hits, &config)?;
    let r_high = evaluate_cable_crack_report("C-01", &high_risk_hits, &config)?;

    assert!(r_low.b_value.b_value_mle > r_mid.b_value.b_value_mle);
    assert!(r_mid.b_value.b_value_mle > r_high.b_value.b_value_mle);

    let expected_low_mle = 20.0 * std::f64::consts::LOG10_E / 2.0;
    assert!((r_low.b_value.b_value_mle - expected_low_mle).abs() <= 1.0e-4);
    assert!((r_low.b_value.b_value_lsq - r_low.b_value.b_value_mle * 0.98).abs() <= 1.0e-4);
    assert_eq!(r_low.b_value.risk_level_label, "稳定");
    assert_eq!(r_mid.b_value.risk_level_label, "关注");
    assert_eq!(r_high.b_value.risk_level_label, "高风险");
    assert_eq!(r_high.wire_break_count, 2);
    Ok(())
}

#[test]
fn ra_af_tensile_vs_shear_classification() -> Result<(), BridgeAeModelError> {
    let config = RaAfBoundaryConfig::default();

    let tensile_hit = make_hit(1, "B-01", 40.0, 50.0, 100.0, 10, 5.0e3);
    let mixed_hit = make_hit(2, "B-01", 40.0, 500.0, 1000.0, 100, 8.0e3);
    let shear_hit = make_hit(3, "B-01", 40.0, 1000.0, 1000.0, 20, 1.0e4);
    let wire_break_hit = make_hit(4, "B-01", 75.0, 20.0, 200.0, 40, 2.0e5);

    let (ra_t, af_t) = compute_ra_af(&tensile_hit)?;
    assert!((ra_t - 0.05).abs() <= 1.0e-6);
    assert!((af_t - 100.0).abs() <= 1.0e-6);

    let hits = [tensile_hit, mixed_hit, shear_hit, wire_break_hit];
    let report = evaluate_cable_crack_report("B-01", &hits, &config)?;

    assert_eq!(report.classifications.len(), 4);
    assert_eq!(
        report.classifications[0].crack_mode,
        CrackFailureMode::Tensile
    );
    assert_eq!(
        report.classifications[0].damage_class,
        CableDamageClass::ConcreteMicroCrack
    );
    assert_eq!(
        report.classifications[1].crack_mode,
        CrackFailureMode::Mixed
    );
    assert_eq!(
        report.classifications[1].damage_class,
        CableDamageClass::ConcreteMicroCrack
    );
    assert_eq!(
        report.classifications[2].crack_mode,
        CrackFailureMode::Shear
    );
    assert_eq!(
        report.classifications[2].damage_class,
        CableDamageClass::ConcreteMacroCrack
    );
    assert_eq!(
        report.classifications[3].crack_mode,
        CrackFailureMode::Tensile
    );
    assert_eq!(
        report.classifications[3].damage_class,
        CableDamageClass::CableWireBreak
    );
    assert!((report.tensile_ratio - 0.5).abs() <= 1.0e-9);
    assert!((report.shear_ratio - 0.25).abs() <= 1.0e-9);
    assert_eq!(report.mode_counts.get(&CrackFailureMode::Tensile), Some(&2));
    assert_eq!(report.mode_counts.get(&CrackFailureMode::Mixed), Some(&1));
    assert_eq!(report.mode_counts.get(&CrackFailureMode::Shear), Some(&1));
    Ok(())
}

#[test]
fn extra_field_roundtrip_fnv1a64() -> Result<(), Box<dyn std::error::Error>> {
    assert_eq!(
        BRIDGE_AE_CABLE_CRACK_MODEL_EXTRA_KEY,
        "bridge_ae_cable_crack_model_v1"
    );
    assert_eq!(fnv1a_64(b""), FNV1A_64_OFFSET_BASIS);

    let hits = vec![
        make_hit(10, "C-08", 48.0, 40.0, 200.0, 30, 5.0e3),
        make_hit(11, "C-08", 76.0, 120.0, 500.0, 45, 1.5e5),
    ];
    let report = evaluate_cable_crack_report("C-08", &hits, &RaAfBoundaryConfig::default())?;

    let mut extra_fields = BTreeMap::new();
    let checksum = serialize_to_extra_field(&mut extra_fields, &report)?;
    let stored = extra_fields
        .get(BRIDGE_AE_CABLE_CRACK_MODEL_EXTRA_KEY)
        .ok_or("缺少持久化载荷键")?;
    assert_eq!(fnv1a_64(stored.as_bytes()), checksum);

    let decoded: BridgeAeCableCrackReport = serde_json::from_str(stored)?;
    assert_eq!(decoded, report);
    let re_encoded = serde_json::to_string(&decoded)?;
    assert_eq!(re_encoded, *stored);
    assert_eq!(fnv1a_64(re_encoded.as_bytes()), checksum);
    Ok(())
}

#[test]
fn csv_export_deterministic() -> Result<(), BridgeAeModelError> {
    let hits = vec![
        make_hit(1, "C-03", 45.0, 30.0, 150.0, 25, 3.0e3),
        make_hit(2, "C-03", 74.0, 800.0, 1000.0, 15, 2.0e5),
    ];
    let report = evaluate_cable_crack_report("C-03", &hits, &RaAfBoundaryConfig::default())?;

    let csv_a = export_crack_report_csv(&report);
    let csv_b = export_crack_report_csv(&report);
    assert_eq!(csv_a, csv_b);
    assert_eq!(fnv1a_64(csv_a.as_bytes()), fnv1a_64(csv_b.as_bytes()));
    assert!(csv_a.starts_with("event_id,ra_ms_per_v,af_khz,crack_mode,damage_class\n"));
    assert_eq!(csv_a.lines().count(), 3);
    Ok(())
}

#[test]
fn error_paths_are_rejected() {
    let config = RaAfBoundaryConfig::default();
    assert_eq!(
        evaluate_cable_crack_report("C-01", &[], &config),
        Err(BridgeAeModelError::EmptyEvents)
    );

    let zero_amp = make_hit(1, "C-01", 0.0, 10.0, 100.0, 10, 100.0);
    assert_eq!(
        compute_ra_af(&zero_amp),
        Err(BridgeAeModelError::InvalidAmplitudeThreshold)
    );

    let nan_amp = make_hit(2, "C-01", f64::NAN, 10.0, 100.0, 10, 100.0);
    assert_eq!(
        compute_ra_af(&nan_amp),
        Err(BridgeAeModelError::InvalidAmplitudeThreshold)
    );

    let zero_dur = make_hit(3, "C-01", 50.0, 10.0, 0.0, 10, 100.0);
    assert_eq!(
        compute_ra_af(&zero_dur),
        Err(BridgeAeModelError::InvalidBoundaryConfig)
    );

    let bad_cfg = RaAfBoundaryConfig {
        mixed_band_khz: -1.0,
        ..RaAfBoundaryConfig::default()
    };
    let valid_hit = make_hit(4, "C-01", 50.0, 10.0, 100.0, 10, 100.0);
    assert_eq!(
        evaluate_cable_crack_report("C-01", &[valid_hit], &bad_cfg),
        Err(BridgeAeModelError::InvalidBoundaryConfig)
    );
}

#[test]
fn source_hygiene_guard() -> Result<(), String> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("bridge_ae_cable_crack_model");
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
