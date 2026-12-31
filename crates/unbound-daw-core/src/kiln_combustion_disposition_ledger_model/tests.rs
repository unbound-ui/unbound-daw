use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use super::{
    CSV_HEADER_ZH, DispositionActionLevel, DispositionSignoffStatus, FNV1A_64_OFFSET_BASIS,
    KILN_DISPOSITION_LEDGER_EXTRA_KEY, KilnAnomalyCategory, KilnCombustionDispositionLedger,
    KilnDispositionRecord, KilnLedgerError, MAX_DISPOSITION_RECORDS, append_disposition_record,
    derive_disposition_action, export_disposition_csv, fnv1a_64, load_ledger_from_extra_fields,
    save_ledger_to_extra_fields, verify_disposition_chain,
};

fn build_record(
    record_id: u64,
    timestamp_epoch_ms: u64,
    zone_label_zh: &str,
    anomaly_category: KilnAnomalyCategory,
    action_level: DispositionActionLevel,
    signoff_status: DispositionSignoffStatus,
    spall_impact_rate: f64,
    combustion_rms_db: f64,
    shell_peak_temp_c: f64,
    note_zh: &str,
) -> KilnDispositionRecord {
    KilnDispositionRecord {
        record_id,
        timestamp_epoch_ms,
        zone_label_zh: zone_label_zh.to_string(),
        anomaly_category,
        action_level,
        signoff_status,
        spall_impact_rate,
        combustion_rms_db,
        shell_peak_temp_c,
        note_zh: note_zh.to_string(),
        prev_chain_hash: 0,
        entry_hash: 0,
    }
}

fn parse_csv_row(line: &str) -> Vec<String> {
    let mut fields = Vec::new();
    let mut current = String::new();
    let mut chars = line.chars().peekable();
    let mut in_quotes = false;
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
            fields.push(current);
            current = String::new();
        } else {
            current.push(ch);
        }
    }
    fields.push(current);
    fields
}

#[test]
fn disposition_action_escalation_matrix() {
    assert_eq!(
        derive_disposition_action(KilnAnomalyCategory::NormalOperation, 0.2, -24.0, 240.0),
        Ok(DispositionActionLevel::RoutinePatrol)
    );
    assert_eq!(
        derive_disposition_action(KilnAnomalyCategory::BurnerFlameSurge, 0.4, -18.0, 260.0),
        Ok(DispositionActionLevel::FuelAirTrim)
    );
    assert_eq!(
        derive_disposition_action(KilnAnomalyCategory::RingBuildUpChoke, 0.8, -16.0, 290.0),
        Ok(DispositionActionLevel::FuelAirTrim)
    );
    assert_eq!(
        derive_disposition_action(KilnAnomalyCategory::NormalOperation, 1.8, -22.0, 270.0),
        Ok(DispositionActionLevel::FuelAirTrim)
    );
    assert_eq!(
        derive_disposition_action(KilnAnomalyCategory::NormalOperation, 0.5, -13.5, 270.0),
        Ok(DispositionActionLevel::FuelAirTrim)
    );
    assert_eq!(
        derive_disposition_action(KilnAnomalyCategory::NormalOperation, 0.5, -22.0, 305.0),
        Ok(DispositionActionLevel::FuelAirTrim)
    );
    assert_eq!(
        derive_disposition_action(KilnAnomalyCategory::BrickSpallImpact, 3.0, -20.0, 290.0),
        Ok(DispositionActionLevel::ScheduleRefractoryPatch)
    );
    assert_eq!(
        derive_disposition_action(KilnAnomalyCategory::RingBuildUpChoke, 1.0, -9.5, 310.0),
        Ok(DispositionActionLevel::ScheduleRefractoryPatch)
    );
    assert_eq!(
        derive_disposition_action(KilnAnomalyCategory::FlashbackRisk, 0.5, -15.0, 285.0),
        Ok(DispositionActionLevel::ScheduleRefractoryPatch)
    );
    assert_eq!(
        derive_disposition_action(KilnAnomalyCategory::NormalOperation, 5.5, -20.0, 310.0),
        Ok(DispositionActionLevel::ScheduleRefractoryPatch)
    );
    assert_eq!(
        derive_disposition_action(KilnAnomalyCategory::NormalOperation, 0.5, -20.0, 355.0),
        Ok(DispositionActionLevel::ScheduleRefractoryPatch)
    );
    assert_eq!(
        derive_disposition_action(KilnAnomalyCategory::FlameoutInstability, 0.5, -5.5, 295.0),
        Ok(DispositionActionLevel::EmergencyKilnCooldown)
    );
    assert_eq!(
        derive_disposition_action(KilnAnomalyCategory::FlashbackRisk, 0.5, -18.0, 385.0),
        Ok(DispositionActionLevel::EmergencyKilnCooldown)
    );
    assert_eq!(
        derive_disposition_action(KilnAnomalyCategory::BrickSpallImpact, 12.5, -20.0, 310.0),
        Ok(DispositionActionLevel::EmergencyKilnCooldown)
    );
    assert_eq!(
        derive_disposition_action(KilnAnomalyCategory::NormalOperation, 0.1, -24.0, 425.0),
        Ok(DispositionActionLevel::EmergencyKilnCooldown)
    );

    assert_eq!(
        derive_disposition_action(KilnAnomalyCategory::NormalOperation, -0.1, -20.0, 250.0),
        Err(KilnLedgerError::InvalidMetricValue)
    );
    assert_eq!(
        derive_disposition_action(KilnAnomalyCategory::NormalOperation, f64::NAN, -20.0, 250.0),
        Err(KilnLedgerError::InvalidMetricValue)
    );
    assert_eq!(
        derive_disposition_action(
            KilnAnomalyCategory::NormalOperation,
            1.0,
            f64::INFINITY,
            250.0
        ),
        Err(KilnLedgerError::InvalidMetricValue)
    );
    assert_eq!(
        derive_disposition_action(
            KilnAnomalyCategory::NormalOperation,
            1.0,
            -20.0,
            f64::NEG_INFINITY
        ),
        Err(KilnLedgerError::InvalidMetricValue)
    );
}

#[test]
fn duplicate_record_id_rejected() {
    let created = KilnCombustionDispositionLedger::new("一号熟料回转窑");
    assert!(created.is_ok());
    if let Ok(mut ledger) = created {
        let first = build_record(
            1001,
            1_735_689_600_000,
            "烧成带三段",
            KilnAnomalyCategory::BrickSpallImpact,
            DispositionActionLevel::ScheduleRefractoryPatch,
            DispositionSignoffStatus::PendingReview,
            3.6,
            -18.5,
            332.0,
            "监测到高频剥落脉冲",
        );
        let first_res = append_disposition_record(&mut ledger, first);
        assert!(first_res.is_ok());

        let duplicate = build_record(
            1001,
            1_735_689_660_000,
            "过渡带二段",
            KilnAnomalyCategory::BurnerFlameSurge,
            DispositionActionLevel::FuelAirTrim,
            DispositionSignoffStatus::ApprovedForExecution,
            1.2,
            -12.4,
            298.0,
            "重复编号记录",
        );
        assert_eq!(
            append_disposition_record(&mut ledger, duplicate),
            Err(KilnLedgerError::DuplicateRecordId)
        );
        assert_eq!(ledger.records.len(), 1);
        assert_eq!(verify_disposition_chain(&ledger), Ok(()));
    }
}

#[test]
fn chain_hash_tamper_detected() {
    let created = KilnCombustionDispositionLedger::new("二号熟料回转窑");
    assert!(created.is_ok());
    if let Ok(mut ledger) = created {
        let r1 = build_record(
            1,
            1_735_690_000_000,
            "预热带一段",
            KilnAnomalyCategory::NormalOperation,
            DispositionActionLevel::RoutinePatrol,
            DispositionSignoffStatus::VerifiedClosed,
            0.3,
            -25.0,
            238.0,
            "例行巡检正常",
        );
        let r2 = build_record(
            2,
            1_735_690_300_000,
            "烧成带二段",
            KilnAnomalyCategory::BurnerFlameSurge,
            DispositionActionLevel::FuelAirTrim,
            DispositionSignoffStatus::InProgress,
            1.6,
            -11.2,
            312.5,
            "已下调一次风煤配比",
        );
        let r3 = build_record(
            3,
            1_735_690_600_000,
            "烧成带三段",
            KilnAnomalyCategory::BrickSpallImpact,
            DispositionActionLevel::EmergencyKilnCooldown,
            DispositionSignoffStatus::ApprovedForExecution,
            13.4,
            -8.0,
            431.0,
            "壳体出现红窑热点立即降温",
        );

        let h1 = append_disposition_record(&mut ledger, r1);
        let h2 = append_disposition_record(&mut ledger, r2);
        let h3 = append_disposition_record(&mut ledger, r3);
        assert!(h1.is_ok());
        assert!(h2.is_ok());
        assert!(h3.is_ok());
        assert_eq!(ledger.records[0].prev_chain_hash, FNV1A_64_OFFSET_BASIS);
        assert_eq!(
            ledger.records[1].prev_chain_hash,
            ledger.records[0].entry_hash
        );
        assert_eq!(
            ledger.records[2].prev_chain_hash,
            ledger.records[1].entry_hash
        );
        assert_eq!(verify_disposition_chain(&ledger), Ok(()));

        let mut tampered_note = ledger.clone();
        tampered_note.records[0].note_zh = "篡改历史备注".to_string();
        assert_eq!(
            verify_disposition_chain(&tampered_note),
            Err(KilnLedgerError::ChecksumMismatch)
        );

        let mut tampered_temp = ledger.clone();
        tampered_temp.records[1].shell_peak_temp_c += 0.01;
        assert_eq!(
            verify_disposition_chain(&tampered_temp),
            Err(KilnLedgerError::ChecksumMismatch)
        );

        let mut tampered_link = ledger.clone();
        tampered_link.records[2].prev_chain_hash ^= 1;
        assert_eq!(
            verify_disposition_chain(&tampered_link),
            Err(KilnLedgerError::ChecksumMismatch)
        );

        let mut tampered_checksum = ledger.clone();
        tampered_checksum.checksum_fnv1a64 ^= 0x55;
        assert_eq!(
            verify_disposition_chain(&tampered_checksum),
            Err(KilnLedgerError::ChecksumMismatch)
        );

        let mut extra_fields = BTreeMap::new();
        assert_eq!(
            save_ledger_to_extra_fields(&mut extra_fields, &ledger),
            Ok(())
        );
        assert!(extra_fields.contains_key(KILN_DISPOSITION_LEDGER_EXTRA_KEY));
        let loaded = load_ledger_from_extra_fields(&extra_fields);
        assert_eq!(loaded, Ok(ledger));

        let mut bad_extra = BTreeMap::new();
        assert_eq!(
            save_ledger_to_extra_fields(&mut bad_extra, &tampered_note),
            Err(KilnLedgerError::ChecksumMismatch)
        );
    }
}

#[test]
fn csv_export_utf8_headers_alignment() {
    assert!(!CSV_HEADER_ZH.chars().any(|ch| ch.is_ascii_alphabetic()));
    let created = KilnCombustionDispositionLedger::new("三号熟料回转窑");
    assert!(created.is_ok());
    if let Ok(mut ledger) = created {
        let r1 = build_record(
            10,
            1_735_700_000_000,
            "过渡带,北侧",
            KilnAnomalyCategory::RingBuildUpChoke,
            DispositionActionLevel::ScheduleRefractoryPatch,
            DispositionSignoffStatus::PendingReview,
            4.25,
            -9.8,
            345.5,
            "发现结圈迹象，建议\"停窑清理\"",
        );
        let r2 = build_record(
            11,
            1_735_700_500_000,
            "冷却带末端",
            KilnAnomalyCategory::NormalOperation,
            DispositionActionLevel::RoutinePatrol,
            DispositionSignoffStatus::VerifiedClosed,
            0.15,
            -26.4,
            210.0,
            "参数稳定",
        );
        assert!(append_disposition_record(&mut ledger, r1).is_ok());
        assert!(append_disposition_record(&mut ledger, r2).is_ok());

        let csv_a = export_disposition_csv(&ledger);
        let csv_b = export_disposition_csv(&ledger);
        assert_eq!(fnv1a_64(csv_a.as_bytes()), fnv1a_64(csv_b.as_bytes()));

        let lines: Vec<&str> = csv_a.lines().collect();
        assert_eq!(lines.len(), 3);
        let header_cols = parse_csv_row(lines[0]);
        assert_eq!(header_cols.len(), 12);
        for col in &header_cols {
            assert!(!col.is_empty());
            assert!(!col.chars().any(|ch| ch.is_ascii_alphabetic()));
        }
        let row1_cols = parse_csv_row(lines[1]);
        let row2_cols = parse_csv_row(lines[2]);
        assert_eq!(row1_cols.len(), header_cols.len());
        assert_eq!(row2_cols.len(), header_cols.len());
        assert_eq!(row1_cols[2], "过渡带,北侧");
        assert_eq!(row1_cols[9], "发现结圈迹象，建议\"停窑清理\"");
        assert_eq!(row2_cols[3], "正常运行");
        assert_eq!(row2_cols[4], "常规巡检");
        assert_eq!(row2_cols[5], "已验收闭环");
    }
}

#[test]
fn capacity_and_chinese_errors_verified() {
    assert_eq!(
        KilnCombustionDispositionLedger::new("   "),
        Err(KilnLedgerError::EmptyPlantUnitCode)
    );
    let created = KilnCombustionDispositionLedger::new("四号回转窑");
    assert!(created.is_ok());
    if let Ok(mut ledger) = created {
        for idx in 0..MAX_DISPOSITION_RECORDS {
            let rec = build_record(
                (idx + 1) as u64,
                1_735_800_000_000 + idx as u64,
                "烧成带",
                KilnAnomalyCategory::NormalOperation,
                DispositionActionLevel::RoutinePatrol,
                DispositionSignoffStatus::VerifiedClosed,
                0.1,
                -24.0,
                230.0,
                "正常",
            );
            assert!(append_disposition_record(&mut ledger, rec).is_ok());
        }
        let overflow = build_record(
            9999,
            1_735_800_999_000,
            "烧成带",
            KilnAnomalyCategory::NormalOperation,
            DispositionActionLevel::RoutinePatrol,
            DispositionSignoffStatus::PendingReview,
            0.1,
            -24.0,
            230.0,
            "超限测试",
        );
        assert_eq!(
            append_disposition_record(&mut ledger, overflow),
            Err(KilnLedgerError::RecordCapacityExceeded)
        );
    }

    let errors = [
        KilnLedgerError::EmptyPlantUnitCode,
        KilnLedgerError::RecordCapacityExceeded,
        KilnLedgerError::DuplicateRecordId,
        KilnLedgerError::InvalidMetricValue,
        KilnLedgerError::ChecksumMismatch,
        KilnLedgerError::CodecFailed("数据损坏".to_string()),
    ];
    for err in &errors {
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(!msg.chars().any(|ch| ch.is_ascii_alphabetic()));
    }
}

#[test]
fn source_hygiene_guard() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("kiln_combustion_disposition_ledger_model");
    let raw_forbidden_substrings = [
        ["/", "/"].concat(),
        ["/", "*"].concat(),
        ["*", "/"].concat(),
        ["un", "wrap"].concat(),
        ["pan", "ic!"].concat(),
        ["to", "do!"].concat(),
        ["unimple", "mented!"].concat(),
        ["unreach", "able!"].concat(),
    ];
    let forbidden_words = [
        ["un", "safe"].concat(),
        ["ex", "tern"].concat(),
        ["trans", "mute"].concat(),
        ["Hash", "Map"].concat(),
        ["Hash", "Set"].concat(),
        ["ex", "pect"].concat(),
        ["g", "en"].concat(),
    ];

    let entries = fs::read_dir(&dir);
    assert!(entries.is_ok());
    let mut checked_files = 0usize;
    if let Ok(iter) = entries {
        for item in iter.flatten() {
            let path = item.path();
            if path.extension().and_then(|s| s.to_str()) != Some("rs") {
                continue;
            }
            let content = fs::read_to_string(&path);
            assert!(content.is_ok());
            if let Ok(text) = content {
                for token in &raw_forbidden_substrings {
                    assert!(
                        !text.contains(token.as_str()),
                        "文件 {:?} 命中禁用标记",
                        path.file_name()
                    );
                }
                for word in text.split(|ch: char| !ch.is_ascii_alphanumeric() && ch != '_') {
                    for forbidden in &forbidden_words {
                        assert_ne!(
                            word,
                            forbidden.as_str(),
                            "文件 {:?} 命中禁用标识",
                            path.file_name()
                        );
                    }
                }
                checked_files += 1;
            }
        }
    }
    assert_eq!(checked_files, 5);
}
