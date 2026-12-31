use std::fs;
use std::path::Path;

use super::{
    BubbleFluxRecord, CalvingAlertLevel, EXTRA_FIELD_KEY, IceShelfLedgerEntry,
    IceShelfMeltFluxLedger, LedgerModelError, MAX_MELT_LEDGER_ENTRIES, MeltFluxAuditCategory,
    acknowledge_entry, append_bubble_record, append_entry, evaluate_calving_alert_level, fnv1a_64,
    invert_melt_flux_kg_m2_s, minnaert_radius_m, summarize_ledger, validate_and_seal_ledger,
    verify_ledger_checksum,
};

fn sample_entry(
    entry_id: u64,
    alert_level: CalvingAlertLevel,
    melt_flux_kg_m2_s: f64,
    acknowledged: bool,
) -> IceShelfLedgerEntry {
    IceShelfLedgerEntry {
        entry_id,
        timestamp_s: 1_700_000_000.0 + (entry_id as f64) * 60.0,
        category: MeltFluxAuditCategory::BasalBubbleMeltFlux,
        alert_level,
        linked_event_id: Some(entry_id * 10),
        summary_zh: String::from("基底融冰气泡通量观测记录"),
        melt_flux_kg_m2_s,
        acknowledged,
    }
}

fn sample_bubble_record(record_id: u64, flux: f64, runoff_m3_hr: f64) -> BubbleFluxRecord {
    BubbleFluxRecord {
        record_id,
        timestamp_s: 1_700_000_000.0 + (record_id as f64) * 3600.0,
        peak_minnaert_freq_hz: 1_000.0,
        mean_bubble_radius_mm: 3.24,
        acoustic_power_db_re_1upa2: 92.5,
        melt_flux_kg_m2_s: flux,
        freshwater_runoff_m3_hr: runoff_m3_hr,
    }
}

fn sample_ledger() -> IceShelfMeltFluxLedger {
    IceShelfMeltFluxLedger {
        schema_version: 1,
        shelf_name_zh: String::from("南极拉斯曼冰架前缘"),
        entries: vec![
            sample_entry(1, CalvingAlertLevel::NormalObservation, 0.002, true),
            sample_entry(2, CalvingAlertLevel::RiftAcceleration, 0.005, false),
            sample_entry(3, CalvingAlertLevel::PreCalvingAdvisory, 0.011, false),
        ],
        bubble_records: vec![
            sample_bubble_record(1, 0.003, 120.5),
            sample_bubble_record(2, 0.007, 240.25),
        ],
        checksum_fnv1a64: 0,
    }
}

#[test]
fn minnaert_radius_matches_physics() {
    let radius = minnaert_radius_m(1_000.0, 1.4, 101_325.0, 1_025.0);
    let expected = 0.003_242_957_f64;
    let rel_err = (radius - expected).abs() / expected;
    assert!(rel_err < 0.05);
    assert!(radius > 0.0);
    assert_eq!(minnaert_radius_m(0.0, 1.4, 101_325.0, 1_025.0), 0.0);
    assert_eq!(minnaert_radius_m(-100.0, 1.4, 101_325.0, 1_025.0), 0.0);
    assert_eq!(minnaert_radius_m(f64::NAN, 1.4, 101_325.0, 1_025.0), 0.0);
}

#[test]
fn melt_flux_inversion_non_negative() {
    let low = invert_melt_flux_kg_m2_s(1.2, 101_325.0);
    let high = invert_melt_flux_kg_m2_s(4.8, 101_325.0);
    assert!(low > 0.0 && low.is_finite());
    assert!(high > low);
    assert_eq!(invert_melt_flux_kg_m2_s(0.0, 101_325.0), 0.0);
    assert_eq!(invert_melt_flux_kg_m2_s(-2.0, 101_325.0), 0.0);
    assert_eq!(invert_melt_flux_kg_m2_s(f64::NAN, 101_325.0), 0.0);
    assert_eq!(invert_melt_flux_kg_m2_s(1.0, 0.0), 0.0);
    assert_eq!(invert_melt_flux_kg_m2_s(f64::INFINITY, 101_325.0), 0.0);
}

#[test]
fn calving_alert_level_escalation() {
    assert_eq!(
        evaluate_calving_alert_level(1.0, -1.5, 0.001),
        CalvingAlertLevel::NormalObservation
    );
    assert_eq!(
        evaluate_calving_alert_level(6.0, -1.0, 0.002),
        CalvingAlertLevel::RiftAcceleration
    );
    assert_eq!(
        evaluate_calving_alert_level(16.0, 0.0, 0.005),
        CalvingAlertLevel::PreCalvingAdvisory
    );
    assert_eq!(
        evaluate_calving_alert_level(32.0, 0.2, 0.005),
        CalvingAlertLevel::ImminentCalvingWarning
    );
    assert_eq!(
        evaluate_calving_alert_level(0.0, 1.8, 0.0),
        CalvingAlertLevel::ImminentCalvingWarning
    );
    assert_eq!(
        evaluate_calving_alert_level(0.0, -2.0, 0.025),
        CalvingAlertLevel::ImminentCalvingWarning
    );
}

#[test]
fn ledger_summary_aggregation() {
    let ledger = sample_ledger();
    let summary = summarize_ledger(&ledger);
    assert_eq!(summary.total_entries, 3);
    assert_eq!(summary.unacknowledged_warnings, 1);
    assert_eq!(
        summary.peak_alert_level,
        CalvingAlertLevel::PreCalvingAdvisory
    );
    assert!((summary.cumulative_freshwater_m3 - 360.75).abs() < 1e-9);
    let expected_mean = (0.002 + 0.005 + 0.011) / 3.0;
    assert!((summary.mean_melt_flux_kg_m2_s - expected_mean).abs() < 1e-9);

    let empty = IceShelfMeltFluxLedger {
        schema_version: 1,
        shelf_name_zh: String::from("空冰架"),
        entries: Vec::new(),
        bubble_records: Vec::new(),
        checksum_fnv1a64: 0,
    };
    let empty_summary = summarize_ledger(&empty);
    assert_eq!(empty_summary.total_entries, 0);
    assert_eq!(empty_summary.unacknowledged_warnings, 0);
    assert_eq!(
        empty_summary.peak_alert_level,
        CalvingAlertLevel::NormalObservation
    );
    assert!((empty_summary.cumulative_freshwater_m3 - 0.0).abs() < 1e-9);
    assert!((empty_summary.mean_melt_flux_kg_m2_s - 0.0).abs() < 1e-9);
}

#[test]
fn checksum_detects_tamper() {
    let mut ledger = sample_ledger();
    assert_eq!(validate_and_seal_ledger(&mut ledger), Ok(()));
    assert_ne!(ledger.checksum_fnv1a64, 0);
    assert_eq!(verify_ledger_checksum(&ledger), Ok(()));

    let mut tampered_summary = ledger.clone();
    tampered_summary.entries[0].summary_zh.push('改');
    assert_eq!(
        validate_and_seal_ledger(&mut tampered_summary),
        Err(LedgerModelError::ChecksumMismatch)
    );

    let mut tampered_ack = ledger.clone();
    tampered_ack.entries[1].acknowledged = true;
    assert_eq!(
        verify_ledger_checksum(&tampered_ack),
        Err(LedgerModelError::ChecksumMismatch)
    );

    let mut tampered_flux = ledger.clone();
    tampered_flux.bubble_records[0].melt_flux_kg_m2_s += 0.001;
    assert_eq!(
        validate_and_seal_ledger(&mut tampered_flux),
        Err(LedgerModelError::ChecksumMismatch)
    );
}

#[test]
fn fnv1a_64_matches_standard_vectors() {
    assert_eq!(fnv1a_64(b""), 0xcbf2_9ce4_8422_2325);
    assert_eq!(fnv1a_64(b"a"), 0xaf63_dc4c_8601_ec8c);
    assert_eq!(fnv1a_64(b"foobar"), 0x8594_4171_f739_67e8);
}

#[test]
fn capacity_duplicate_and_acknowledge_guards() {
    let mut ledger = IceShelfMeltFluxLedger {
        schema_version: 1,
        shelf_name_zh: String::from("埃默里冰架"),
        entries: Vec::new(),
        bubble_records: Vec::new(),
        checksum_fnv1a64: 0,
    };

    for idx in 0..MAX_MELT_LEDGER_ENTRIES {
        let entry = sample_entry(
            idx as u64,
            CalvingAlertLevel::NormalObservation,
            0.001,
            false,
        );
        assert_eq!(append_entry(&mut ledger, entry), Ok(()));
    }

    let overflow = sample_entry(999, CalvingAlertLevel::NormalObservation, 0.001, false);
    assert_eq!(
        append_entry(&mut ledger, overflow),
        Err(LedgerModelError::CapacityExceeded)
    );

    let mut small = sample_ledger();
    let dup = sample_entry(1, CalvingAlertLevel::NormalObservation, 0.001, false);
    assert_eq!(
        append_entry(&mut small, dup),
        Err(LedgerModelError::DuplicateEntryId)
    );

    let bad_flux = sample_entry(99, CalvingAlertLevel::NormalObservation, -0.01, false);
    assert_eq!(
        append_entry(&mut small, bad_flux),
        Err(LedgerModelError::InvalidFluxValue)
    );

    let bad_record = sample_bubble_record(99, 0.01, f64::NAN);
    assert_eq!(
        append_bubble_record(&mut small, bad_record),
        Err(LedgerModelError::InvalidFluxValue)
    );

    assert_eq!(
        acknowledge_entry(&mut small, 404),
        Err(LedgerModelError::EntryNotFound)
    );
    assert_eq!(acknowledge_entry(&mut small, 3), Ok(()));
    assert_eq!(verify_ledger_checksum(&small), Ok(()));
    assert_eq!(summarize_ledger(&small).unacknowledged_warnings, 0);
}

#[test]
fn error_messages_and_labels_zh_non_empty() {
    let errors = [
        LedgerModelError::CapacityExceeded,
        LedgerModelError::DuplicateEntryId,
        LedgerModelError::InvalidFluxValue,
        LedgerModelError::ChecksumMismatch,
        LedgerModelError::EntryNotFound,
    ];
    for err in &errors {
        assert!(!err.message_zh().is_empty());
    }
    let levels = [
        CalvingAlertLevel::NormalObservation,
        CalvingAlertLevel::RiftAcceleration,
        CalvingAlertLevel::PreCalvingAdvisory,
        CalvingAlertLevel::ImminentCalvingWarning,
    ];
    for level in levels {
        assert!(!level.label_zh().is_empty());
    }
    assert_eq!(EXTRA_FIELD_KEY, "ice_shelf_melt_flux_ledger_model_v1");
}

#[test]
fn serde_roundtrip_preserves_checksum() {
    let mut ledger = sample_ledger();
    assert_eq!(validate_and_seal_ledger(&mut ledger), Ok(()));
    let serialized = serde_json::to_string(&ledger);
    assert!(serialized.is_ok());
    if let Ok(json_text) = serialized {
        let parsed: Result<IceShelfMeltFluxLedger, _> = serde_json::from_str(&json_text);
        assert!(parsed.is_ok());
        if let Ok(restored) = parsed {
            assert_eq!(restored, ledger);
            assert_eq!(verify_ledger_checksum(&restored), Ok(()));
        }
    }
}

#[test]
fn source_hygiene_guard() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("ice_shelf_melt_flux_ledger_model");
    let raw_forbidden_substrings = [
        ["/", "/"].concat(),
        ["/", "*"].concat(),
        ["*", "/"].concat(),
        ["un", "wrap"].concat(),
        ["pan", "ic!"].concat(),
        ["to", "do!"].concat(),
        ["unimple", "mented!"].concat(),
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
                            "文件 {:?} 命中禁用词 {}",
                            path.file_name(),
                            forbidden
                        );
                    }
                }
                checked_files += 1;
            }
        }
    }
    assert!(checked_files >= 5);
}
