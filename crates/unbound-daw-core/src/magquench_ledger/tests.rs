use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use super::{
    CSV_HEADER_ZH, FNV1A_64_OFFSET_BASIS, LedgerSignoffState, MAGQUENCH_LEDGER_EXTRA_KEY,
    MAX_DISPOSITION_ENTRIES, MagquenchDispositionLedger, MagquenchLedgerEntry,
    MagquenchLedgerError, QuenchDispositionAction, append_ledger_entry, derive_quench_action,
    export_magquench_csv, fnv1a_64, load_ledger_from_extra_fields, save_ledger_to_extra_fields,
    verify_ledger_chain,
};

fn build_entry(
    entry_id: u64,
    timestamp_epoch_ms: u64,
    sector_label_zh: &str,
    current_a: f64,
    felicity_ratio: f64,
    peak_ae_db: f64,
    action: QuenchDispositionAction,
    signoff_state: LedgerSignoffState,
    note_zh: &str,
) -> MagquenchLedgerEntry {
    MagquenchLedgerEntry {
        entry_id,
        timestamp_epoch_ms,
        sector_label_zh: sector_label_zh.to_string(),
        current_a,
        felicity_ratio,
        peak_ae_db,
        action,
        signoff_state,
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
fn quench_action_escalation_matrix() {
    assert_eq!(
        derive_quench_action(0.98, 48.0, false),
        Ok(QuenchDispositionAction::ContinueTrainingRamp)
    );
    assert_eq!(
        derive_quench_action(0.95, 59.9, false),
        Ok(QuenchDispositionAction::ContinueTrainingRamp)
    );
    assert_eq!(
        derive_quench_action(0.92, 52.0, false),
        Ok(QuenchDispositionAction::HoldCurrentAndLog)
    );
    assert_eq!(
        derive_quench_action(0.97, 64.5, false),
        Ok(QuenchDispositionAction::HoldCurrentAndLog)
    );
    assert_eq!(
        derive_quench_action(0.80, 55.0, false),
        Ok(QuenchDispositionAction::ControlledRampDown)
    );
    assert_eq!(
        derive_quench_action(0.96, 78.0, false),
        Ok(QuenchDispositionAction::ControlledRampDown)
    );
    assert_eq!(
        derive_quench_action(0.96, 58.0, true),
        Ok(QuenchDispositionAction::ControlledRampDown)
    );
    assert_eq!(
        derive_quench_action(0.68, 55.0, false),
        Ok(QuenchDispositionAction::FastEnergyDump)
    );
    assert_eq!(
        derive_quench_action(0.97, 91.5, false),
        Ok(QuenchDispositionAction::FastEnergyDump)
    );
    assert_eq!(
        derive_quench_action(0.82, 62.0, true),
        Ok(QuenchDispositionAction::FastEnergyDump)
    );
    assert_eq!(
        derive_quench_action(0.96, 76.0, true),
        Ok(QuenchDispositionAction::FastEnergyDump)
    );

    assert_eq!(
        derive_quench_action(-0.05, 50.0, false),
        Err(MagquenchLedgerError::InvalidMetricValue)
    );
    assert_eq!(
        derive_quench_action(f64::NAN, 50.0, false),
        Err(MagquenchLedgerError::InvalidMetricValue)
    );
    assert_eq!(
        derive_quench_action(0.95, f64::INFINITY, false),
        Err(MagquenchLedgerError::InvalidMetricValue)
    );
    assert_eq!(
        derive_quench_action(0.95, f64::NEG_INFINITY, true),
        Err(MagquenchLedgerError::InvalidMetricValue)
    );
}

#[test]
fn duplicate_entry_id_rejected() {
    let created = MagquenchDispositionLedger::new("高场一号超导螺线管装置");
    assert!(created.is_ok());
    if let Ok(mut ledger) = created {
        let first = build_entry(
            1001,
            1_735_689_600_000,
            "饼式线圈三号扇区",
            12_450.0,
            0.89,
            66.2,
            QuenchDispositionAction::HoldCurrentAndLog,
            LedgerSignoffState::PendingReview,
            "检测到导体粘滑脉冲",
        );
        let first_res = append_ledger_entry(&mut ledger, first);
        assert!(first_res.is_ok());

        let duplicate = build_entry(
            1001,
            1_735_689_660_000,
            "饼式线圈四号扇区",
            12_500.0,
            0.81,
            77.4,
            QuenchDispositionAction::ControlledRampDown,
            LedgerSignoffState::ConfirmedByOperator,
            "重复编号记录测试",
        );
        assert_eq!(
            append_ledger_entry(&mut ledger, duplicate),
            Err(MagquenchLedgerError::DuplicateEntryId)
        );
        assert_eq!(ledger.entries.len(), 1);
        assert_eq!(verify_ledger_chain(&ledger), Ok(()));
    }
}

#[test]
fn chain_hash_tamper_detected() {
    let created = MagquenchDispositionLedger::new("二号聚变环向场测试台");
    assert!(created.is_ok());
    if let Ok(mut ledger) = created {
        let e1 = build_entry(
            1,
            1_735_700_001_000,
            "北侧一号扇区",
            10_200.0,
            0.97,
            51.0,
            QuenchDispositionAction::ContinueTrainingRamp,
            LedgerSignoffState::ClosedVerified,
            "低温励磁平稳",
        );
        let e2 = build_entry(
            2,
            1_735_700_002_000,
            "东侧二号扇区",
            14_800.0,
            0.82,
            76.5,
            QuenchDispositionAction::ControlledRampDown,
            LedgerSignoffState::ExecutedInProgress,
            "环氧微裂纹声发射上升",
        );
        let e3 = build_entry(
            3,
            1_735_700_003_000,
            "南侧三号扇区",
            16_100.0,
            0.66,
            92.3,
            QuenchDispositionAction::FastEnergyDump,
            LedgerSignoffState::ConfirmedByOperator,
            "检出膜态沸腾触发快泄能",
        );
        let h1 = append_ledger_entry(&mut ledger, e1);
        let h2 = append_ledger_entry(&mut ledger, e2);
        let h3 = append_ledger_entry(&mut ledger, e3);
        assert!(h1.is_ok());
        assert!(h2.is_ok());
        assert!(h3.is_ok());

        if let (Ok(hash1), Ok(hash2)) = (h1, h2) {
            assert_eq!(ledger.entries[0].prev_chain_hash, FNV1A_64_OFFSET_BASIS);
            assert_eq!(ledger.entries[1].prev_chain_hash, hash1);
            assert_eq!(ledger.entries[2].prev_chain_hash, hash2);
        }
        assert_eq!(verify_ledger_chain(&ledger), Ok(()));

        let mut extra_fields = BTreeMap::new();
        assert_eq!(
            save_ledger_to_extra_fields(&mut extra_fields, &ledger),
            Ok(())
        );
        assert!(extra_fields.contains_key(MAGQUENCH_LEDGER_EXTRA_KEY));
        let loaded = load_ledger_from_extra_fields(&extra_fields);
        assert_eq!(loaded, Ok(ledger.clone()));

        let mut tampered_note = ledger.clone();
        tampered_note.entries[0].note_zh = "历史备注已被篡改".to_string();
        assert_eq!(
            verify_ledger_chain(&tampered_note),
            Err(MagquenchLedgerError::ChecksumMismatch)
        );

        let mut tampered_prev = ledger.clone();
        tampered_prev.entries[1].prev_chain_hash ^= 0x01;
        assert_eq!(
            verify_ledger_chain(&tampered_prev),
            Err(MagquenchLedgerError::ChecksumMismatch)
        );

        let mut tampered_counts = ledger.clone();
        tampered_counts
            .action_counts
            .insert(QuenchDispositionAction::FastEnergyDump, 9);
        assert_eq!(
            verify_ledger_chain(&tampered_counts),
            Err(MagquenchLedgerError::ChecksumMismatch)
        );

        let mut tampered_checksum = ledger.clone();
        tampered_checksum.checksum_fnv1a64 ^= 0xff;
        assert_eq!(
            verify_ledger_chain(&tampered_checksum),
            Err(MagquenchLedgerError::ChecksumMismatch)
        );

        let mut tampered_extra = extra_fields.clone();
        if let Some(value) = tampered_extra.get_mut(MAGQUENCH_LEDGER_EXTRA_KEY)
            && let Some(obj) = value.as_object_mut()
        {
            obj.insert(
                "checksum_fnv1a64".to_string(),
                serde_json::Value::from(ledger.checksum_fnv1a64 ^ 1),
            );
        }
        assert_eq!(
            load_ledger_from_extra_fields(&tampered_extra),
            Err(MagquenchLedgerError::ChecksumMismatch)
        );
    }
}

#[test]
fn csv_export_utf8_headers_alignment() {
    assert!(!CSV_HEADER_ZH.chars().any(|ch| ch.is_ascii_alphabetic()));
    let created = MagquenchDispositionLedger::new("三号强磁场试验台");
    assert!(created.is_ok());
    if let Ok(mut ledger) = created {
        let e1 = build_entry(
            201,
            1_735_750_000_000,
            "内层饼式线圈,北侧",
            15_320.5,
            0.7950,
            81.25,
            QuenchDispositionAction::ControlledRampDown,
            LedgerSignoffState::ConfirmedByOperator,
            "发现环氧微裂纹信号，建议\"受控缓降\"",
        );
        let e2 = build_entry(
            202,
            1_735_750_060_000,
            "外层螺线管南侧",
            9_800.0,
            0.9850,
            49.50,
            QuenchDispositionAction::ContinueTrainingRamp,
            LedgerSignoffState::ClosedVerified,
            "励磁背景稳定",
        );
        assert!(append_ledger_entry(&mut ledger, e1).is_ok());
        assert!(append_ledger_entry(&mut ledger, e2).is_ok());

        let csv_a = export_magquench_csv(&ledger);
        let csv_b = export_magquench_csv(&ledger);
        assert_eq!(fnv1a_64(csv_a.as_bytes()), fnv1a_64(csv_b.as_bytes()));

        let lines: Vec<&str> = csv_a.lines().collect();
        assert_eq!(lines.len(), 3);
        let header_cols = parse_csv_row(lines[0]);
        assert_eq!(header_cols.len(), 11);
        for col in &header_cols {
            assert!(!col.is_empty());
            assert!(!col.chars().any(|ch| ch.is_ascii_alphabetic()));
        }
        let row1_cols = parse_csv_row(lines[1]);
        let row2_cols = parse_csv_row(lines[2]);
        assert_eq!(row1_cols.len(), header_cols.len());
        assert_eq!(row2_cols.len(), header_cols.len());
        assert_eq!(row1_cols[2], "内层饼式线圈,北侧");
        assert_eq!(row1_cols[6], "受控缓降电流");
        assert_eq!(row1_cols[7], "操作员已确认");
        assert_eq!(row1_cols[8], "发现环氧微裂纹信号，建议\"受控缓降\"");
        assert_eq!(row2_cols[6], "继续锻炼励磁");
        assert_eq!(row2_cols[7], "已核验闭环");
    }
}

#[test]
fn capacity_and_chinese_errors_verified() {
    assert_eq!(
        MagquenchDispositionLedger::new("   "),
        Err(MagquenchLedgerError::EmptyFacilityCode)
    );
    let created = MagquenchDispositionLedger::new("四号超导磁体试验台");
    assert!(created.is_ok());
    if let Ok(mut ledger) = created {
        for idx in 0..MAX_DISPOSITION_ENTRIES {
            let entry = build_entry(
                (idx + 1) as u64,
                1_735_800_000_000 + idx as u64,
                "主线圈扇区",
                8_500.0,
                0.98,
                46.0,
                QuenchDispositionAction::ContinueTrainingRamp,
                LedgerSignoffState::ClosedVerified,
                "正常",
            );
            assert!(append_ledger_entry(&mut ledger, entry).is_ok());
        }
        let overflow = build_entry(
            9999,
            1_735_800_999_000,
            "主线圈扇区",
            8_500.0,
            0.98,
            46.0,
            QuenchDispositionAction::ContinueTrainingRamp,
            LedgerSignoffState::PendingReview,
            "超限测试",
        );
        assert_eq!(
            append_ledger_entry(&mut ledger, overflow),
            Err(MagquenchLedgerError::CapacityExceeded)
        );
    }

    let errors = [
        MagquenchLedgerError::EmptyFacilityCode,
        MagquenchLedgerError::CapacityExceeded,
        MagquenchLedgerError::DuplicateEntryId,
        MagquenchLedgerError::InvalidMetricValue,
        MagquenchLedgerError::ChecksumMismatch,
        MagquenchLedgerError::CodecFailed("数据损坏".to_string()),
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
        .join("magquench_ledger");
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
