use std::collections::BTreeMap;

use super::{
    DAM_LEDGER_CSV_HEADERS_ZH, DAM_SAFETY_LEDGER_EXTRA_KEY, DAM_SAFETY_LEDGER_SCHEMA_VERSION,
    DamAlertLevel, DamDisposalStatus, DamLedgerError, DamSafetyLedgerModel, DamSafetyLedgerRecord,
    MAX_DAM_LEDGER_RECORDS, evaluate_dam_alert_level, export_dam_ledger_csv, fnv1a_64,
    seal_dam_ledger, summarize_dam_ledger, verify_dam_ledger,
};

struct RecordMetrics {
    reservoir_level_m: f64,
    seepage_flow_l_s: f64,
    min_b_value: f64,
    shear_crack_ratio: f64,
}

fn build_record(
    record_id: u64,
    timestamp_epoch_s: u64,
    zone_label_zh: &str,
    metrics: RecordMetrics,
    disposal_status: DamDisposalStatus,
    summary_zh: &str,
) -> Result<DamSafetyLedgerRecord, DamLedgerError> {
    let alert_level = evaluate_dam_alert_level(
        metrics.seepage_flow_l_s,
        metrics.min_b_value,
        metrics.shear_crack_ratio,
    )?;
    Ok(DamSafetyLedgerRecord {
        record_id,
        timestamp_epoch_s,
        zone_label_zh: zone_label_zh.to_owned(),
        reservoir_level_m: metrics.reservoir_level_m,
        seepage_flow_l_s: metrics.seepage_flow_l_s,
        min_b_value: metrics.min_b_value,
        shear_crack_ratio: metrics.shear_crack_ratio,
        alert_level,
        disposal_status,
        summary_zh: summary_zh.to_owned(),
    })
}

fn parse_csv_row(line: &str) -> Vec<String> {
    let mut fields = Vec::new();
    let mut current = String::new();
    let mut in_quotes = false;
    let mut chars = line.chars().peekable();

    while let Some(ch) = chars.next() {
        if in_quotes {
            if ch == '"' {
                if chars.peek() == Some(&'"') {
                    let _ = chars.next();
                    current.push('"');
                } else {
                    in_quotes = false;
                }
            } else {
                current.push(ch);
            }
        } else if ch == '"' {
            in_quotes = true;
        } else if ch == ',' {
            fields.push(std::mem::take(&mut current));
        } else {
            current.push(ch);
        }
    }
    fields.push(current);
    fields
}

#[test]
fn four_alert_levels_escalation() -> Result<(), DamLedgerError> {
    let normal = evaluate_dam_alert_level(1.8, 1.55, 0.12)?;
    let watch = evaluate_dam_alert_level(8.4, 1.38, 0.18)?;
    let alert = evaluate_dam_alert_level(24.5, 1.15, 0.30)?;
    let emergency = evaluate_dam_alert_level(58.0, 0.62, 0.71)?;

    assert_eq!(normal, DamAlertLevel::NormalInspection);
    assert_eq!(watch, DamAlertLevel::SeepageWatch);
    assert_eq!(alert, DamAlertLevel::StructuralAlert);
    assert_eq!(emergency, DamAlertLevel::EmergencyFloodAction);
    assert!(normal < watch && watch < alert && alert < emergency);

    assert_eq!(
        evaluate_dam_alert_level(2.0, 1.25, 0.10)?,
        DamAlertLevel::SeepageWatch
    );
    assert_eq!(
        evaluate_dam_alert_level(2.0, 0.95, 0.10)?,
        DamAlertLevel::StructuralAlert
    );
    assert_eq!(
        evaluate_dam_alert_level(2.0, 1.45, 0.68)?,
        DamAlertLevel::EmergencyFloodAction
    );

    assert_eq!(
        evaluate_dam_alert_level(-0.1, 1.2, 0.2),
        Err(DamLedgerError::InvalidMetric)
    );
    assert_eq!(
        evaluate_dam_alert_level(f64::NAN, 1.2, 0.2),
        Err(DamLedgerError::InvalidMetric)
    );
    assert_eq!(
        evaluate_dam_alert_level(3.0, 0.0, 0.2),
        Err(DamLedgerError::InvalidMetric)
    );
    assert_eq!(
        evaluate_dam_alert_level(3.0, 1.2, 1.05),
        Err(DamLedgerError::InvalidMetric)
    );
    Ok(())
}

#[test]
fn ledger_summary_aggregation() -> Result<(), DamLedgerError> {
    let mut ledger = DamSafetyLedgerModel::new("白鹤滩右岸大坝监测站")?;
    let empty_summary = summarize_dam_ledger(&ledger);
    assert_eq!(empty_summary.total_records, 0);
    assert_eq!(empty_summary.unclosed_alerts, 0);
    assert_eq!(
        empty_summary.peak_alert_level,
        DamAlertLevel::NormalInspection
    );
    assert!((empty_summary.peak_seepage_flow_l_s - 0.0).abs() < 1e-9);
    assert!((empty_summary.min_b_value_observed - 0.0).abs() < 1e-9);

    ledger.insert_record(build_record(
        101,
        1_735_600_100,
        "左岸排水廊道",
        RecordMetrics {
            reservoir_level_m: 812.40,
            seepage_flow_l_s: 2.35,
            min_b_value: 1.52,
            shear_crack_ratio: 0.14,
        },
        DamDisposalStatus::Monitoring,
        "渗流平稳，保持常规巡测",
    )?)?;
    ledger.insert_record(build_record(
        102,
        1_735_600_200,
        "坝基防渗帷幕",
        RecordMetrics {
            reservoir_level_m: 814.10,
            seepage_flow_l_s: 12.75,
            min_b_value: 1.22,
            shear_crack_ratio: 0.28,
        },
        DamDisposalStatus::GroutingScheduled,
        "局部管涌噪声抬升，已排程补灌",
    )?)?;
    ledger.insert_record(build_record(
        103,
        1_735_600_300,
        "拱坝右肩岩体",
        RecordMetrics {
            reservoir_level_m: 815.60,
            seepage_flow_l_s: 28.90,
            min_b_value: 0.88,
            shear_crack_ratio: 0.49,
        },
        DamDisposalStatus::VerifiedClosed,
        "微震加密观测后确认趋稳闭环",
    )?)?;
    ledger.insert_record(build_record(
        104,
        1_735_600_400,
        "溢洪道消力池",
        RecordMetrics {
            reservoir_level_m: 816.85,
            seepage_flow_l_s: 61.25,
            min_b_value: 0.64,
            shear_crack_ratio: 0.72,
        },
        DamDisposalStatus::DrawdownRequested,
        "高水位渗漏突增，已提请应急降库",
    )?)?;

    let summary = summarize_dam_ledger(&ledger);
    assert_eq!(summary.total_records, 4);
    assert_eq!(summary.unclosed_alerts, 2);
    assert_eq!(
        summary.peak_alert_level,
        DamAlertLevel::EmergencyFloodAction
    );
    assert!((summary.peak_seepage_flow_l_s - 61.25).abs() < 1e-9);
    assert!((summary.min_b_value_observed - 0.64).abs() < 1e-9);

    ledger.update_disposal_status(102, DamDisposalStatus::VerifiedClosed)?;
    let updated_summary = summarize_dam_ledger(&ledger);
    assert_eq!(updated_summary.unclosed_alerts, 1);
    Ok(())
}

#[test]
fn csv_export_utf8_headers_alignment() -> Result<(), DamLedgerError> {
    let mut ledger = DamSafetyLedgerModel::new("三峡左厂房坝段监测站")?;
    ledger.insert_record(build_record(
        1,
        1_735_610_000,
        "混凝土重力坝心墙",
        RecordMetrics {
            reservoir_level_m: 174.50,
            seepage_flow_l_s: 9.40,
            min_b_value: 1.26,
            shear_crack_ratio: 0.22,
        },
        DamDisposalStatus::Monitoring,
        "坝基扬压力略升，含逗号“持续复核,重点盯防”",
    )?)?;
    ledger.insert_record(build_record(
        2,
        1_735_610_600,
        "泄洪坝段深孔",
        RecordMetrics {
            reservoir_level_m: 175.00,
            seepage_flow_l_s: 31.60,
            min_b_value: 0.91,
            shear_crack_ratio: 0.52,
        },
        DamDisposalStatus::GroutingScheduled,
        "剪切裂纹占比抬升，排程帷幕补强",
    )?)?;

    let csv_text = export_dam_ledger_csv(&ledger)?;
    let lines: Vec<&str> = csv_text.lines().collect();
    assert_eq!(lines.len(), 3);

    let header_cols = parse_csv_row(lines[0]);
    let expected_headers: Vec<String> = DAM_LEDGER_CSV_HEADERS_ZH
        .iter()
        .map(|h| (*h).to_owned())
        .collect();
    assert_eq!(header_cols, expected_headers);
    assert_eq!(header_cols.len(), 10);

    for header in &header_cols {
        assert!(!header.chars().any(|ch| ch.is_ascii_alphabetic()));
    }

    for row_line in &lines[1..] {
        let cols = parse_csv_row(row_line);
        assert_eq!(cols.len(), DAM_LEDGER_CSV_HEADERS_ZH.len());
    }

    let first_row = parse_csv_row(lines[1]);
    assert_eq!(first_row[0], "1");
    assert_eq!(first_row[2], "混凝土重力坝心墙");
    assert_eq!(first_row[7], "渗漏关注");
    assert_eq!(first_row[8], "持续监测");
    assert_eq!(first_row[9], "坝基扬压力略升，含逗号“持续复核,重点盯防”");

    let mut tampered = ledger;
    tampered.checksum_fnv1a_64 ^= 1;
    assert_eq!(
        export_dam_ledger_csv(&tampered),
        Err(DamLedgerError::ChecksumMismatch)
    );
    Ok(())
}

#[test]
fn fnv1a64_roundtrip_and_tamper() -> Result<(), DamLedgerError> {
    assert_eq!(fnv1a_64(b""), 0xcbf2_9ce4_8422_2325);
    assert_eq!(
        fnv1a_64(b"dam_safety_ledger_model_v1"),
        fnv1a_64(DAM_SAFETY_LEDGER_EXTRA_KEY.as_bytes())
    );

    let mut ledger = DamSafetyLedgerModel::new("溪洛渡拱坝安全监测中心")?;
    ledger.insert_record(build_record(
        11,
        1_735_620_000,
        "拱坝左肩基础",
        RecordMetrics {
            reservoir_level_m: 598.20,
            seepage_flow_l_s: 14.30,
            min_b_value: 1.18,
            shear_crack_ratio: 0.31,
        },
        DamDisposalStatus::GroutingScheduled,
        "渗漏流量升高，安排灌浆复检",
    )?)?;
    verify_dam_ledger(&ledger)?;

    let mut extra_fields = BTreeMap::new();
    ledger.save_to_extra_fields(&mut extra_fields)?;
    assert!(extra_fields.contains_key(DAM_SAFETY_LEDGER_EXTRA_KEY));

    let restored = DamSafetyLedgerModel::load_from_extra_fields(&extra_fields)?;
    assert_eq!(restored, Some(ledger.clone()));

    let mut tamper_station = ledger.clone();
    tamper_station.station_code_zh.push('二');
    assert_eq!(
        verify_dam_ledger(&tamper_station),
        Err(DamLedgerError::ChecksumMismatch)
    );

    let mut tamper_flow = ledger.clone();
    if let Some(rec) = tamper_flow.records.get_mut(&11) {
        rec.seepage_flow_l_s += 0.001;
    }
    assert_eq!(
        verify_dam_ledger(&tamper_flow),
        Err(DamLedgerError::ChecksumMismatch)
    );

    let mut tamper_summary = ledger.clone();
    if let Some(rec) = tamper_summary.records.get_mut(&11) {
        rec.summary_zh.push('！');
    }
    assert_eq!(
        verify_dam_ledger(&tamper_summary),
        Err(DamLedgerError::ChecksumMismatch)
    );

    let mut tamper_checksum = ledger;
    tamper_checksum.checksum_fnv1a_64 ^= 0x80;
    assert_eq!(
        verify_dam_ledger(&tamper_checksum),
        Err(DamLedgerError::ChecksumMismatch)
    );

    let resealed = seal_dam_ledger(&mut tamper_checksum)?;
    assert_eq!(tamper_checksum.checksum_fnv1a_64, resealed);
    verify_dam_ledger(&tamper_checksum)?;
    Ok(())
}

#[test]
fn capacity_duplicate_and_not_found_guards() -> Result<(), DamLedgerError> {
    let mut ledger = DamSafetyLedgerModel::new("乌东德水电站大坝监测站")?;
    assert_eq!(ledger.schema_version, DAM_SAFETY_LEDGER_SCHEMA_VERSION);

    let normal_metrics = || RecordMetrics {
        reservoir_level_m: 965.0,
        seepage_flow_l_s: 1.5,
        min_b_value: 1.50,
        shear_crack_ratio: 0.10,
    };

    for idx in 0..MAX_DAM_LEDGER_RECORDS {
        let id = u64::try_from(idx).unwrap_or(0) + 1;
        ledger.insert_record(build_record(
            id,
            1_735_630_000 + id,
            "排水廊道测点",
            normal_metrics(),
            DamDisposalStatus::Monitoring,
            "常规巡检正常",
        )?)?;
    }

    let dup_err = ledger.insert_record(build_record(
        1,
        1_735_640_000,
        "排水廊道测点",
        normal_metrics(),
        DamDisposalStatus::Monitoring,
        "重复编号测试",
    )?);
    assert_eq!(dup_err, Err(DamLedgerError::DuplicateRecordId));

    let cap_err = ledger.insert_record(build_record(
        999,
        1_735_640_001,
        "排水廊道测点",
        normal_metrics(),
        DamDisposalStatus::Monitoring,
        "超限测试",
    )?);
    assert_eq!(cap_err, Err(DamLedgerError::CapacityExceeded));

    let missing_err = ledger.update_disposal_status(999, DamDisposalStatus::VerifiedClosed);
    assert_eq!(missing_err, Err(DamLedgerError::RecordNotFound));
    Ok(())
}

#[test]
fn error_messages_pure_zh() {
    let variants = [
        DamLedgerError::CapacityExceeded,
        DamLedgerError::DuplicateRecordId,
        DamLedgerError::InvalidMetric,
        DamLedgerError::ChecksumMismatch,
        DamLedgerError::RecordNotFound,
    ];
    for err in variants {
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(!msg.chars().any(|ch| ch.is_ascii_alphabetic()));
    }
}

fn contains_gen_ident(src: &str) -> bool {
    let gen_kw = concat!("g", "en");
    src.split(|ch: char| !(ch.is_ascii_alphanumeric() || ch == '_'))
        .any(|token| token == gen_kw)
}

#[test]
fn source_hygiene_guard() {
    let sources: [(&str, &str); 5] = [
        ("mod.rs", include_str!("mod.rs")),
        ("types.rs", include_str!("types.rs")),
        ("ledger.rs", include_str!("ledger.rs")),
        ("csv_export.rs", include_str!("csv_export.rs")),
        ("tests.rs", include_str!("tests.rs")),
    ];

    let forbidden: [&str; 12] = [
        concat!("/", "/"),
        concat!("/", "*"),
        concat!("*", "/"),
        concat!("un", "safe"),
        concat!("ex", "tern"),
        concat!("trans", "mute"),
        concat!("Hash", "Map"),
        concat!("Hash", "Set"),
        concat!("un", "wrap("),
        concat!("ex", "pect("),
        concat!("pan", "ic!("),
        concat!("to", "do!("),
    ];
    let unimpl_token = concat!("unimplem", "ented!(");

    for (name, content) in sources {
        for pat in forbidden {
            assert!(
                !content.contains(pat),
                "{name} 违反源码红线：检出禁用标记 {pat}"
            );
        }
        assert!(
            !content.contains(unimpl_token),
            "{name} 违反源码红线：检出禁用标记 {unimpl_token}"
        );
        assert!(
            !contains_gen_ident(content),
            "{name} 违反源码红线：检出保留字标识符"
        );
    }
}
