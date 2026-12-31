use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use super::ledger::{
    CSV_HEADER_ZH, decode_extra_fields, encode_extra_fields, export_safety_ledger_csv,
    load_ledger_from_extra_fields, save_ledger_to_extra_fields,
};
use super::types::{
    BessLedgerError, BessSafetyAction, BessSafetyEntry, BessSafetyLedger, EXTRA_FIELDS_KEY,
    MAX_SAFETY_ENTRIES, SafetySignoffState, fnv1a_64,
};

fn build_sample_entry(
    event_id: u64,
    action: BessSafetyAction,
    signoff_state: SafetySignoffState,
    prev_chain_hash_fnv1a64: u64,
) -> BessSafetyEntry {
    BessSafetyEntry::new(
        event_id,
        1_700_000_000_000 + event_id * 1_000,
        (event_id % 32) as u16,
        (event_id % 8) as u16,
        (event_id % 5) as u16,
        420 + (event_id as i32 * 3),
        action,
        signoff_state,
        prev_chain_hash_fnv1a64,
    )
}

#[test]
fn fnv1a_64_matches_standard_vectors() {
    assert_eq!(fnv1a_64(b""), 0xcbf2_9ce4_8422_2325_u64);
    assert_eq!(fnv1a_64(b"a"), 0xaf63_dc4c_8601_ec8c_u64);
    assert_eq!(fnv1a_64(b"foobar"), 0x8594_4171_f739_67e8_u64);
}

#[test]
fn batch_64_entries_summary_matches_exact_counts() {
    let mut ledger = BessSafetyLedger::new();
    let mut prev_hash = 0_u64;
    let mut expected_cooling = 0_u32;
    let mut expected_isolate = 0_u32;
    let mut expected_suppression = 0_u32;
    let mut expected_closed = 0_u32;

    for idx in 1..=64_u64 {
        let action = match idx % 4 {
            0 => BessSafetyAction::ContinueMonitoring,
            1 => {
                expected_cooling += 1;
                BessSafetyAction::IncreaseLiquidCooling
            }
            2 => {
                expected_isolate += 1;
                BessSafetyAction::IsolateRackContactor
            }
            _ => {
                expected_suppression += 1;
                BessSafetyAction::TriggerFireSuppression
            }
        };
        let state = match idx % 4 {
            0 => {
                expected_closed += 1;
                SafetySignoffState::ClosedVerified
            }
            1 => SafetySignoffState::PendingReview,
            2 => SafetySignoffState::OperatorConfirmed,
            _ => SafetySignoffState::SuppressionActive,
        };
        let entry = build_sample_entry(idx, action, state, prev_hash);
        prev_hash = entry.record_hash_fnv1a64;
        assert_eq!(ledger.record_entry(entry), Ok(()));
    }

    let summary = ledger.summary();
    assert_eq!(summary.total_events, 64);
    assert_eq!(summary.cooling_count, expected_cooling);
    assert_eq!(summary.isolate_count, expected_isolate);
    assert_eq!(summary.suppression_count, expected_suppression);
    assert_eq!(summary.closed_count, expected_closed);
    assert_eq!(ledger.verify_integrity(), Ok(()));
}

#[test]
fn duplicate_event_id_and_capacity_limit_rejected() {
    let mut ledger = BessSafetyLedger::new();
    let first = build_sample_entry(
        7,
        BessSafetyAction::IncreaseLiquidCooling,
        SafetySignoffState::PendingReview,
        0,
    );
    assert_eq!(ledger.record_entry(first.clone()), Ok(()));
    assert_eq!(
        ledger.record_entry(first),
        Err(BessLedgerError::DuplicateEventId)
    );

    let mut full = BessSafetyLedger::new();
    for idx in 0..(MAX_SAFETY_ENTRIES as u64) {
        let entry = build_sample_entry(
            idx + 1,
            BessSafetyAction::ContinueMonitoring,
            SafetySignoffState::ClosedVerified,
            0,
        );
        assert_eq!(full.record_entry(entry), Ok(()));
    }
    let overflow = build_sample_entry(
        (MAX_SAFETY_ENTRIES as u64) + 1,
        BessSafetyAction::TriggerFireSuppression,
        SafetySignoffState::SuppressionActive,
        0,
    );
    assert_eq!(
        full.record_entry(overflow),
        Err(BessLedgerError::CapacityExceeded)
    );
}

#[test]
fn insertion_order_independent_recompute_hash() {
    let entries = [
        build_sample_entry(
            10,
            BessSafetyAction::ContinueMonitoring,
            SafetySignoffState::PendingReview,
            100,
        ),
        build_sample_entry(
            2,
            BessSafetyAction::IsolateRackContactor,
            SafetySignoffState::OperatorConfirmed,
            200,
        ),
        build_sample_entry(
            42,
            BessSafetyAction::TriggerFireSuppression,
            SafetySignoffState::SuppressionActive,
            300,
        ),
        build_sample_entry(
            15,
            BessSafetyAction::IncreaseLiquidCooling,
            SafetySignoffState::ClosedVerified,
            400,
        ),
    ];

    let mut forward = BessSafetyLedger::new();
    for item in &entries {
        assert_eq!(forward.record_entry(item.clone()), Ok(()));
    }

    let mut reverse = BessSafetyLedger::new();
    for item in entries.iter().rev() {
        assert_eq!(reverse.record_entry(item.clone()), Ok(()));
    }

    assert_eq!(forward.recompute_hash(), reverse.recompute_hash());
    assert_eq!(forward.ledger_hash_fnv1a64, reverse.ledger_hash_fnv1a64);
}

#[test]
fn extra_fields_roundtrip_and_tamper_detection() {
    let mut ledger = BessSafetyLedger::new();
    let e1 = build_sample_entry(
        1,
        BessSafetyAction::IncreaseLiquidCooling,
        SafetySignoffState::OperatorConfirmed,
        0,
    );
    let e2 = build_sample_entry(
        2,
        BessSafetyAction::TriggerFireSuppression,
        SafetySignoffState::SuppressionActive,
        e1.record_hash_fnv1a64,
    );
    assert_eq!(ledger.record_entry(e1), Ok(()));
    assert_eq!(ledger.record_entry(e2), Ok(()));

    let payload = encode_extra_fields(&ledger);
    assert!(payload.is_ok());
    if let Ok(bytes) = payload {
        let decoded = decode_extra_fields(&bytes);
        assert_eq!(decoded, Ok(ledger.clone()));
    }

    let mut extra_fields = BTreeMap::new();
    assert_eq!(
        save_ledger_to_extra_fields(&mut extra_fields, &ledger),
        Ok(())
    );
    assert!(extra_fields.contains_key(EXTRA_FIELDS_KEY));
    assert_eq!(
        load_ledger_from_extra_fields(&extra_fields),
        Ok(Some(ledger.clone()))
    );

    let mut tampered = ledger;
    if let Some(record) = tampered.entries.get_mut(&1) {
        record.peak_temp_deci_c += 1;
    }
    assert_eq!(
        tampered.verify_integrity(),
        Err(BessLedgerError::ChecksumMismatch)
    );
    assert_eq!(
        encode_extra_fields(&tampered),
        Err(BessLedgerError::ChecksumMismatch)
    );
}

#[test]
fn csv_export_has_pure_zh_header_and_aligned_columns() {
    assert!(!CSV_HEADER_ZH.chars().any(|ch| ch.is_ascii_alphabetic()));

    let mut ledger = BessSafetyLedger::new();
    let entry = build_sample_entry(
        9,
        BessSafetyAction::IsolateRackContactor,
        SafetySignoffState::ClosedVerified,
        0x1234_5678,
    );
    assert_eq!(ledger.record_entry(entry), Ok(()));

    let csv = export_safety_ledger_csv(&ledger);
    let lines: Vec<&str> = csv.lines().collect();
    assert_eq!(lines.len(), 2);
    assert_eq!(lines[0], CSV_HEADER_ZH);
    let header_cols = lines[0].split(',').count();
    let row_cols = lines[1].split(',').count();
    assert_eq!(header_cols, 10);
    assert_eq!(row_cols, header_cols);
    assert!(lines[1].contains("簇级断开隔离"));
    assert!(lines[1].contains("复核闭环"));
}

#[test]
fn error_messages_and_labels_are_pure_zh() {
    let errors = [
        BessLedgerError::CapacityExceeded,
        BessLedgerError::DuplicateEventId,
        BessLedgerError::ChecksumMismatch,
        BessLedgerError::CodecFailed,
    ];
    for err in errors {
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(!msg.chars().any(|ch| ch.is_ascii_alphabetic()));
    }
    for action in BessSafetyAction::ALL {
        assert!(!action.label_zh().chars().any(|ch| ch.is_ascii_alphabetic()));
    }
    for state in SafetySignoffState::ALL {
        assert!(!state.label_zh().chars().any(|ch| ch.is_ascii_alphabetic()));
    }
}

#[test]
fn source_hygiene_guard() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("bess_safety_disposition_ledger");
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
    let mut checked_files = 0_usize;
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
    assert_eq!(checked_files, 4);
}
