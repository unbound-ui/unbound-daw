use super::{
    AssetDiagnosticSnapshot, Iso20816ThresholdBand, Iso20816Zone, MAX_TELEMETRY_RECORDS,
    PDM_POLICY_EXTRA_KEY, PDM_POLICY_SCHEMA_VERSION, PdmPolicyError,
    PredictiveMaintenancePolicyModel, SupportMountingKind, WorkOrderPriority,
    classify_iso20816_zone, default_iso20816_thresholds, evaluate_fleet_maintenance,
    export_maintenance_csv,
};
use std::collections::BTreeMap;
use std::path::Path;

fn sample_snapshot(
    asset_id: &str,
    asset_name: &str,
    velocity_rms_mm_s: f64,
    crest_factor: f64,
    spectral_kurtosis: f64,
    trend_slope_mm_s_per_day: f64,
    matched_fault_count: u32,
) -> AssetDiagnosticSnapshot {
    AssetDiagnosticSnapshot {
        asset_id: asset_id.to_string(),
        asset_name: asset_name.to_string(),
        velocity_rms_mm_s,
        acoustic_rms_dbfs: -24.5,
        crest_factor,
        spectral_kurtosis,
        trend_slope_mm_s_per_day,
        matched_fault_count,
    }
}

#[test]
fn iso20816_four_zone_boundaries() -> Result<(), PdmPolicyError> {
    let band = default_iso20816_thresholds(SupportMountingKind::RigidFoundation);
    assert_eq!(classify_iso20816_zone(0.0, &band)?, Iso20816Zone::ZoneAGood);
    assert_eq!(classify_iso20816_zone(2.3, &band)?, Iso20816Zone::ZoneAGood);
    assert_eq!(
        classify_iso20816_zone(2.3001, &band)?,
        Iso20816Zone::ZoneBAcceptable
    );
    assert_eq!(
        classify_iso20816_zone(4.5, &band)?,
        Iso20816Zone::ZoneBAcceptable
    );
    assert_eq!(
        classify_iso20816_zone(4.5001, &band)?,
        Iso20816Zone::ZoneCAlert
    );
    assert_eq!(
        classify_iso20816_zone(7.1, &band)?,
        Iso20816Zone::ZoneCAlert
    );
    assert_eq!(
        classify_iso20816_zone(7.1001, &band)?,
        Iso20816Zone::ZoneDDanger
    );

    let invalid_bands = [
        Iso20816ThresholdBand {
            zone_a_max_mm_s: 0.0,
            zone_b_max_mm_s: 4.5,
            zone_c_max_mm_s: 7.1,
        },
        Iso20816ThresholdBand {
            zone_a_max_mm_s: 4.5,
            zone_b_max_mm_s: 4.5,
            zone_c_max_mm_s: 7.1,
        },
        Iso20816ThresholdBand {
            zone_a_max_mm_s: 2.3,
            zone_b_max_mm_s: 7.1,
            zone_c_max_mm_s: 4.5,
        },
        Iso20816ThresholdBand {
            zone_a_max_mm_s: f64::NAN,
            zone_b_max_mm_s: 4.5,
            zone_c_max_mm_s: 7.1,
        },
    ];
    for bad in invalid_bands {
        assert_eq!(
            classify_iso20816_zone(1.0, &bad),
            Err(PdmPolicyError::InvalidThresholdBand)
        );
    }

    assert!(matches!(
        classify_iso20816_zone(-0.1, &band),
        Err(PdmPolicyError::NonFiniteMetric { .. })
    ));
    assert!(matches!(
        classify_iso20816_zone(f64::INFINITY, &band),
        Err(PdmPolicyError::NonFiniteMetric { .. })
    ));
    Ok(())
}

#[test]
fn kurtosis_crest_escalation() -> Result<(), PdmPolicyError> {
    let mut model =
        PredictiveMaintenancePolicyModel::default_policy(SupportMountingKind::RigidFoundation);
    model.snapshots.insert(
        "A01".to_string(),
        sample_snapshot("A01", "一号主泵", 1.8, 6.0, 7.5, 0.0, 1),
    );
    model.snapshots.insert(
        "A02".to_string(),
        sample_snapshot("A02", "二号主泵", 3.2, 2.5, 3.0, 0.0, 0),
    );
    model.snapshots.insert(
        "A03".to_string(),
        sample_snapshot("A03", "三号主泵", 3.2, 4.0, 3.0, 0.0, 1),
    );
    model.snapshots.insert(
        "A04".to_string(),
        sample_snapshot("A04", "四号主泵", 3.2, 2.5, 5.0, 0.0, 2),
    );
    model.snapshots.insert(
        "A05".to_string(),
        sample_snapshot("A05", "五号主泵", 5.5, 2.0, 2.5, 0.0, 3),
    );
    model.snapshots.insert(
        "A06".to_string(),
        sample_snapshot("A06", "六号主泵", 8.2, 2.0, 2.5, 0.0, 4),
    );

    let results = evaluate_fleet_maintenance(&model)?;
    assert_eq!(results.len(), 6);
    assert_eq!(results[0].priority, WorkOrderPriority::RoutineObservation);
    assert_eq!(results[1].priority, WorkOrderPriority::RoutineObservation);
    assert_eq!(results[2].priority, WorkOrderPriority::ScheduledInspection);
    assert_eq!(results[3].priority, WorkOrderPriority::ScheduledInspection);
    assert_eq!(results[4].priority, WorkOrderPriority::UrgentMaintenance);
    assert_eq!(results[5].priority, WorkOrderPriority::ImmediateShutdown);
    Ok(())
}

#[test]
fn linear_trend_days_to_limit() -> Result<(), PdmPolicyError> {
    let mut model =
        PredictiveMaintenancePolicyModel::default_policy(SupportMountingKind::RigidFoundation);
    model.snapshots.insert(
        "P01".to_string(),
        sample_snapshot("P01", "汽轮机前轴承", 3.1, 2.2, 2.8, 0.2, 0),
    );
    model.snapshots.insert(
        "P02".to_string(),
        sample_snapshot("P02", "汽轮机后轴承", 3.1, 2.2, 2.8, 0.0, 0),
    );
    model.snapshots.insert(
        "P03".to_string(),
        sample_snapshot("P03", "给水泵", 7.1, 2.2, 2.8, 0.5, 1),
    );
    model.snapshots.insert(
        "P04".to_string(),
        sample_snapshot("P04", "冷凝泵", 3.1, 2.2, 2.8, -0.1, 0),
    );

    let results = evaluate_fleet_maintenance(&model)?;
    let days = match results[0].estimated_days_to_limit {
        Some(value) => value,
        None => return Err(PdmPolicyError::CodecFailed("缺少剩余天数估算".to_string())),
    };
    assert!((days - 20.0).abs() <= 1e-4);
    assert_eq!(results[1].estimated_days_to_limit, None);
    assert_eq!(results[2].estimated_days_to_limit, None);
    assert_eq!(results[3].estimated_days_to_limit, None);
    Ok(())
}

#[test]
fn csv_export_utf8_headers() -> Result<(), PdmPolicyError> {
    let mut model =
        PredictiveMaintenancePolicyModel::default_policy(SupportMountingKind::FlexibleFoundation);
    model.snapshots.insert(
        "M02".to_string(),
        sample_snapshot("M02", "风机齿轮箱", 4.1234, 3.456, 4.789, 0.12345, 2),
    );
    model.snapshots.insert(
        "M01".to_string(),
        sample_snapshot("M01", "干式真空泵", 1.5, 2.1, 2.9, 0.01, 0),
    );

    let csv = export_maintenance_csv(&model)?;
    let lines: Vec<&str> = csv.lines().collect();
    assert_eq!(lines.len(), 3);
    assert_eq!(
        lines[0],
        "资产编号,资产名称,速度有效值_mm_s,声学有效值_dBFS,波峰因数,谱峭度,日退化斜率,命中故障数"
    );
    assert_eq!(lines[1], "M01,干式真空泵,1.500,-24.50,2.10,2.90,0.0100,0");
    assert_eq!(lines[2], "M02,风机齿轮箱,4.123,-24.50,3.46,4.79,0.1235,2");
    Ok(())
}

#[test]
fn checksum_roundtrip() -> Result<(), PdmPolicyError> {
    assert_eq!(
        PDM_POLICY_EXTRA_KEY,
        "predictive_maintenance_policy_model_v1"
    );
    assert_eq!(PDM_POLICY_SCHEMA_VERSION, 1);

    let mut model =
        PredictiveMaintenancePolicyModel::default_policy(SupportMountingKind::RigidFoundation);
    model.snapshots.insert(
        "NP-01".to_string(),
        sample_snapshot("NP-01", "核电主泵一号", 2.0, 2.8, 3.2, 0.05, 1),
    );
    let digest = model.recompute_checksum()?;
    assert_ne!(digest, 0);
    model.verify_checksum()?;

    let json = model.to_extra_field_json()?;
    let decoded = PredictiveMaintenancePolicyModel::from_extra_field_json(&json)?;
    assert_eq!(decoded, model);

    let tampered = json.replacen("核电主泵一号", "核电主泵二号", 1);
    assert!(matches!(
        PredictiveMaintenancePolicyModel::from_extra_field_json(&tampered),
        Err(PdmPolicyError::ChecksumMismatch { .. })
    ));

    let mut oversized = BTreeMap::new();
    for idx in 0..=MAX_TELEMETRY_RECORDS {
        let id = format!("OVER-{idx:03}");
        oversized.insert(
            id.clone(),
            sample_snapshot(&id, "超限测试", 1.0, 1.0, 1.0, 0.0, 0),
        );
    }
    model.snapshots = oversized;
    assert_eq!(
        model.validate(),
        Err(PdmPolicyError::TelemetryCapacityExceeded)
    );
    Ok(())
}

fn has_gen_identifier(content: &str) -> bool {
    let reserved = format!("{}{}", "ge", 'n');
    let mut token = String::new();
    for ch in content.chars() {
        if ch.is_ascii_alphanumeric() || ch == '_' {
            token.push(ch);
        } else {
            if token == reserved {
                return true;
            }
            token.clear();
        }
    }
    token == reserved
}

#[test]
fn source_hygiene_guard() -> Result<(), Box<dyn std::error::Error>> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("predictive_maintenance_policy_model");
    let slash_slash = format!("{}{}", '/', '/');
    let block_open = format!("{}{}", '/', '*');
    let block_close = format!("{}{}", '*', '/');
    let forbidden_tokens = [
        concat!("un", "safe"),
        concat!("ex", "tern"),
        concat!("Hash", "Map"),
        concat!("Hash", "Set"),
        concat!("un", "wrap("),
        concat!("ex", "pect("),
        concat!("pan", "ic!("),
        concat!("to", "do!("),
        concat!("unimple", "mented!("),
    ];

    let mut checked_files = 0usize;
    for entry in std::fs::read_dir(&dir)? {
        let entry = entry?;
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) != Some("rs") {
            continue;
        }
        let file_name = path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or_default();
        let content = std::fs::read_to_string(&path)?;
        checked_files += 1;

        assert!(
            !content.contains(&slash_slash),
            "发现单行注释于 {file_name}"
        );
        assert!(
            !content.contains(&block_open),
            "发现块注释开头于 {file_name}"
        );
        assert!(
            !content.contains(&block_close),
            "发现块注释结尾于 {file_name}"
        );
        assert!(
            !has_gen_identifier(&content),
            "发现保留字标识于 {file_name}"
        );

        for token in forbidden_tokens {
            assert!(
                !content.contains(token),
                "发现违禁词 {token} 于 {file_name}"
            );
        }
    }

    assert_eq!(checked_files, 6);
    Ok(())
}
