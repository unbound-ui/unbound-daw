use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use super::{
    CmpDispositionEntry, CmpLedgerError, CmpYieldLedger, EXTRA_FIELDS_KEY, SemiE10State,
    WaferDisposition, compute_entry_hash, decode_extra_fields, encode_extra_fields, fnv1a_64,
    load_ledger_from_extra_fields, save_ledger_to_extra_fields,
};

fn build_sample_entries_64() -> Vec<CmpDispositionEntry> {
    let mut list = Vec::with_capacity(64);
    for idx in 0_u64..64_u64 {
        let disposition = if idx < 48 {
            WaferDisposition::Pass
        } else if idx < 56 {
            WaferDisposition::ReworkPolish
        } else if idx < 60 {
            WaferDisposition::OpticalInspectHold
        } else {
            WaferDisposition::Scrap
        };
        let semi_state = SemiE10State::ALL[(idx as usize) % SemiE10State::ALL.len()];
        let scratch_events = (idx % 5) as u16;
        let endpoint_delta_ms = ((idx as i32) - 32) * 15;
        let lot_index = (idx / 16) as u32 + 1;
        list.push(CmpDispositionEntry::new(
            10_000 + idx,
            lot_index,
            scratch_events,
            endpoint_delta_ms,
            semi_state,
            disposition,
        ));
    }
    list
}

#[test]
fn fnv1a_64_matches_standard_vectors() {
    assert_eq!(fnv1a_64(b""), 0xcbf2_9ce4_8422_2325_u64);
    assert_eq!(fnv1a_64(b"a"), 0xaf63_dc4c_8601_ec8c_u64);
    assert_eq!(fnv1a_64(b"foobar"), 0x8594_4171_f739_67e8_u64);
}

#[test]
fn batch_64_wafers_summary_and_yield_exact() {
    let mut ledger = CmpYieldLedger::new();
    let entries = build_sample_entries_64();
    let expected_scratches: u64 = entries.iter().map(|e| u64::from(e.scratch_events)).sum();

    for entry in entries {
        assert!(ledger.record_entry(entry).is_ok());
    }

    let summary = ledger.summary();
    assert_eq!(summary.total_wafers, 64);
    assert_eq!(summary.pass_count, 48);
    assert_eq!(summary.rework_count, 8);
    assert_eq!(summary.hold_count, 4);
    assert_eq!(summary.scrap_count, 4);
    assert!((summary.yield_pct - 75.0_f32).abs() < 1e-4_f32);
    assert_eq!(summary.total_scratch_events, expected_scratches);
    assert_eq!(
        summary.semi_state_counts.get(&SemiE10State::Productive),
        Some(&11)
    );
    assert_eq!(
        summary.semi_state_counts.get(&SemiE10State::Standby),
        Some(&11)
    );
    assert_eq!(
        summary.semi_state_counts.get(&SemiE10State::Engineering),
        Some(&11)
    );
    assert_eq!(
        summary.semi_state_counts.get(&SemiE10State::ScheduledDown),
        Some(&11)
    );
    assert_eq!(
        summary
            .semi_state_counts
            .get(&SemiE10State::UnscheduledDown),
        Some(&10)
    );
    assert_eq!(
        summary.semi_state_counts.get(&SemiE10State::NonScheduled),
        Some(&10)
    );
    assert!(ledger.verify_integrity().is_ok());
}

#[test]
fn duplicate_wafer_id_rejected() {
    let mut ledger = CmpYieldLedger::new();
    let first = CmpDispositionEntry::new(
        20_001,
        1,
        0,
        10,
        SemiE10State::Productive,
        WaferDisposition::Pass,
    );
    let duplicate = CmpDispositionEntry::new(
        20_001,
        2,
        3,
        -20,
        SemiE10State::UnscheduledDown,
        WaferDisposition::Scrap,
    );

    assert!(ledger.record_entry(first).is_ok());
    assert_eq!(
        ledger.record_entry(duplicate),
        Err(CmpLedgerError::DuplicateWaferId(20_001))
    );
    assert_eq!(ledger.entries.len(), 1);
}

#[test]
fn insertion_order_independent_recompute_hash() {
    let entries = build_sample_entries_64();

    let mut forward = CmpYieldLedger::new();
    for entry in &entries {
        assert!(forward.record_entry(entry.clone()).is_ok());
    }

    let mut reverse = CmpYieldLedger::new();
    for entry in entries.iter().rev() {
        assert!(reverse.record_entry(entry.clone()).is_ok());
    }

    let mut interleaved = CmpYieldLedger::new();
    for entry in entries.iter().step_by(2) {
        assert!(interleaved.record_entry(entry.clone()).is_ok());
    }
    for entry in entries.iter().skip(1).step_by(2) {
        assert!(interleaved.record_entry(entry.clone()).is_ok());
    }

    assert_eq!(forward.recompute_hash(), reverse.recompute_hash());
    assert_eq!(forward.recompute_hash(), interleaved.recompute_hash());
    assert_eq!(forward.ledger_hash_fnv1a64, reverse.ledger_hash_fnv1a64);
    assert_eq!(forward.ledger_hash_fnv1a64, interleaved.ledger_hash_fnv1a64);
    assert_eq!(forward, reverse);
    assert_eq!(forward, interleaved);
}

#[test]
fn extra_fields_roundtrip_and_tamper_detection() {
    let mut ledger = CmpYieldLedger::new();
    for entry in build_sample_entries_64() {
        assert!(ledger.record_entry(entry).is_ok());
    }

    let encoded = encode_extra_fields(&ledger);
    assert!(encoded.is_ok());
    if let Ok(bytes) = encoded {
        let decoded = decode_extra_fields(&bytes);
        assert_eq!(decoded, Ok(ledger.clone()));
    }

    let mut extra = BTreeMap::new();
    assert_eq!(
        load_ledger_from_extra_fields(&extra),
        Err(CmpLedgerError::MissingExtraField)
    );
    assert!(save_ledger_to_extra_fields(&mut extra, &ledger).is_ok());
    assert!(extra.contains_key(EXTRA_FIELDS_KEY));
    assert_eq!(load_ledger_from_extra_fields(&extra), Ok(ledger.clone()));

    let mut bad_entry = CmpDispositionEntry::new(
        99_999,
        1,
        1,
        0,
        SemiE10State::Productive,
        WaferDisposition::Pass,
    );
    bad_entry.record_hash_fnv1a64 ^= 1;
    assert_eq!(
        ledger.record_entry(bad_entry),
        Err(CmpLedgerError::TamperedRecordHash(99_999))
    );

    let mut tampered_entry_ledger = ledger.clone();
    if let Some(target) = tampered_entry_ledger.entries.get_mut(&10_000) {
        target.scratch_events = target.scratch_events.saturating_add(7);
    }
    assert_eq!(
        tampered_entry_ledger.verify_integrity(),
        Err(CmpLedgerError::TamperedRecordHash(10_000))
    );

    let mut tampered_root = ledger;
    tampered_root.ledger_hash_fnv1a64 ^= 0xff;
    assert_eq!(
        tampered_root.verify_integrity(),
        Err(CmpLedgerError::TamperedLedgerHash)
    );

    let invalid_bytes = b"{broken";
    assert!(matches!(
        decode_extra_fields(invalid_bytes),
        Err(CmpLedgerError::CodecFailed(_))
    ));
}

#[test]
fn enum_coverage_and_zh_labels_valid() {
    let mut semi_tags = BTreeSet::new();
    for state in SemiE10State::ALL {
        assert!(semi_tags.insert(state.tag()));
        let label = state.label_zh();
        assert!(!label.is_empty());
        assert!(!label.chars().any(|ch| ch.is_ascii_alphabetic()));
    }
    assert_eq!(semi_tags.len(), 6);

    let mut disp_tags = BTreeSet::new();
    for disp in WaferDisposition::ALL {
        assert!(disp_tags.insert(disp.tag()));
        let label = disp.label_zh();
        assert!(!label.is_empty());
        assert!(!label.chars().any(|ch| ch.is_ascii_alphabetic()));
    }
    assert_eq!(disp_tags.len(), 4);

    let zero_hash_entry = CmpDispositionEntry {
        wafer_id_code: 30_001,
        lot_index: 3,
        scratch_events: 2,
        endpoint_delta_ms: -5,
        semi_state: SemiE10State::Engineering,
        disposition: WaferDisposition::OpticalInspectHold,
        record_hash_fnv1a64: 0,
    };
    let expected = compute_entry_hash(&zero_hash_entry);
    let mut ledger = CmpYieldLedger::new();
    assert!(ledger.record_entry(zero_hash_entry).is_ok());
    assert_eq!(
        ledger.entries.get(&30_001).map(|e| e.record_hash_fnv1a64),
        Some(expected)
    );

    let errors = [
        CmpLedgerError::DuplicateWaferId(1),
        CmpLedgerError::TamperedRecordHash(2),
        CmpLedgerError::TamperedLedgerHash,
        CmpLedgerError::MissingExtraField,
        CmpLedgerError::CodecFailed("数据损坏".to_string()),
    ];
    for err in &errors {
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(!msg.chars().any(|ch| ch.is_ascii_alphabetic()));
    }

    let empty = CmpYieldLedger::new();
    let empty_summary = empty.summary();
    assert_eq!(empty_summary.total_wafers, 0);
    assert_eq!(empty_summary.yield_pct, 0.0_f32);
    assert_eq!(empty_summary.total_scratch_events, 0);
    assert_eq!(CmpYieldLedger::default(), empty);
}

#[test]
fn source_hygiene_guard() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("cmp_yield_disposition_ledger");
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
