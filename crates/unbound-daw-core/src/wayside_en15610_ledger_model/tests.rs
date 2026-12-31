use super::{
    FNV1A_64_OFFSET_BASIS, MaintenanceAction, WAYSIDE_EN15610_LEDGER_EXTRA_KEY,
    WaysideEn15610Ledger, WaysideLedgerError, WaysidePassbyRecord, append_passby_record,
    compute_ledger_checksum, derive_maintenance_action, deserialize_ledger_from_extra_field,
    fnv1a_64_ledger, new_ledger, serialize_ledger_to_extra_field, verify_ledger_checksum,
};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

fn make_record(
    passby_id: &str,
    axle_count: u16,
    peak_wheel_flat_db: f64,
    en15610_exceed_bands: u16,
    axles: &[u16],
) -> WaysidePassbyRecord {
    let mut flagged_axles = BTreeSet::new();
    for axle in axles {
        flagged_axles.insert(*axle);
    }
    WaysidePassbyRecord {
        passby_id: String::from(passby_id),
        station_code: String::from("STA-01"),
        timestamp_epoch_ms: 1_767_168_000_000,
        axle_count,
        speed_kmh: 160.0,
        tel_laeq_db: 82.4,
        peak_wheel_flat_db,
        en15610_exceed_bands,
        flagged_axles,
        recommended_action: derive_maintenance_action(peak_wheel_flat_db, en15610_exceed_bands),
    }
}

#[test]
fn derive_maintenance_action_thresholds() {
    assert_eq!(
        derive_maintenance_action(95.0, 0),
        MaintenanceAction::RoutineMonitor
    );
    assert_eq!(
        derive_maintenance_action(103.9, 1),
        MaintenanceAction::RoutineMonitor
    );
    assert_eq!(
        derive_maintenance_action(100.0, 2),
        MaintenanceAction::ScheduleRailGrinding
    );
    assert_eq!(
        derive_maintenance_action(103.9, 5),
        MaintenanceAction::ScheduleRailGrinding
    );
    assert_eq!(
        derive_maintenance_action(104.0, 0),
        MaintenanceAction::ScheduleReprofiling
    );
    assert_eq!(
        derive_maintenance_action(111.9, 5),
        MaintenanceAction::ScheduleReprofiling
    );
    assert_eq!(
        derive_maintenance_action(112.0, 0),
        MaintenanceAction::ImmediateSpeedRestriction
    );
    assert_eq!(
        derive_maintenance_action(98.0, 6),
        MaintenanceAction::ImmediateSpeedRestriction
    );
    assert_eq!(
        derive_maintenance_action(115.0, 8),
        MaintenanceAction::ImmediateSpeedRestriction
    );
}

#[test]
fn append_passby_record_updates_counts_and_deduplicates_axles() -> Result<(), WaysideLedgerError> {
    let mut ledger = new_ledger("SITE-NORTH-01");
    assert_eq!(ledger.schema_version, 1);
    assert!(verify_ledger_checksum(&ledger).is_ok());

    let r1 = make_record("PB-001", 32, 99.0, 0, &[3, 3, 1, 5]);
    assert_eq!(r1.flagged_axles.len(), 3);
    assert_eq!(
        r1.flagged_axles.iter().copied().collect::<Vec<u16>>(),
        vec![1, 3, 5]
    );
    append_passby_record(&mut ledger, r1)?;

    let r2 = make_record("PB-002", 32, 108.5, 1, &[2, 4, 2]);
    append_passby_record(&mut ledger, r2)?;

    let r3 = make_record("PB-003", 16, 112.0, 3, &[8]);
    append_passby_record(&mut ledger, r3)?;

    let r4 = make_record("PB-004", 16, 100.0, 3, &[7]);
    append_passby_record(&mut ledger, r4)?;

    let r5 = make_record("PB-005", 16, 105.0, 0, &[6]);
    append_passby_record(&mut ledger, r5)?;

    assert_eq!(ledger.records.len(), 5);
    assert_eq!(
        ledger.action_counts.get(&MaintenanceAction::RoutineMonitor),
        Some(&1)
    );
    assert_eq!(
        ledger
            .action_counts
            .get(&MaintenanceAction::ScheduleReprofiling),
        Some(&2)
    );
    assert_eq!(
        ledger
            .action_counts
            .get(&MaintenanceAction::ScheduleRailGrinding),
        Some(&1)
    );
    assert_eq!(
        ledger
            .action_counts
            .get(&MaintenanceAction::ImmediateSpeedRestriction),
        Some(&1)
    );
    assert_eq!(ledger.checksum_fnv1a64, compute_ledger_checksum(&ledger));
    assert_eq!(verify_ledger_checksum(&ledger), Ok(()));
    Ok(())
}

#[test]
fn append_passby_record_rejects_invalid_and_duplicate_entries() -> Result<(), WaysideLedgerError> {
    let mut ledger = new_ledger("SITE-SOUTH-02");

    let empty_id = make_record("   ", 16, 98.0, 0, &[]);
    assert_eq!(
        append_passby_record(&mut ledger, empty_id),
        Err(WaysideLedgerError::EmptyPassbyId)
    );

    let zero_axles = make_record("PB-ZERO", 0, 98.0, 0, &[]);
    assert_eq!(
        append_passby_record(&mut ledger, zero_axles),
        Err(WaysideLedgerError::InvalidAxleCount)
    );

    let valid = make_record("PB-DUP", 24, 106.0, 1, &[2]);
    append_passby_record(&mut ledger, valid.clone())?;
    assert_eq!(
        append_passby_record(&mut ledger, valid),
        Err(WaysideLedgerError::DuplicatePassbyId)
    );

    assert_eq!(ledger.records.len(), 1);
    Ok(())
}

#[test]
fn extra_field_roundtrip_and_fnv1a64_stability() -> Result<(), Box<dyn std::error::Error>> {
    assert_eq!(
        WAYSIDE_EN15610_LEDGER_EXTRA_KEY,
        "wayside_en15610_ledger_model_v1"
    );
    assert_eq!(fnv1a_64_ledger(b""), FNV1A_64_OFFSET_BASIS);
    let digest_a = fnv1a_64_ledger(b"1|SITE-A|2|2");
    let digest_b = fnv1a_64_ledger(b"1|SITE-A|2|2");
    assert_eq!(digest_a, digest_b);

    let mut ledger = new_ledger("SITE-A");
    append_passby_record(&mut ledger, make_record("PB-101", 32, 100.0, 2, &[1, 9]))?;
    append_passby_record(&mut ledger, make_record("PB-102", 32, 113.2, 6, &[4, 12]))?;
    assert_eq!(ledger.checksum_fnv1a64, digest_a);

    let mut extra_fields = BTreeMap::new();
    let payload_checksum = serialize_ledger_to_extra_field(&mut extra_fields, &ledger)?;
    let stored = extra_fields
        .get(WAYSIDE_EN15610_LEDGER_EXTRA_KEY)
        .ok_or("缺少台账持久化载荷键")?;
    assert_eq!(fnv1a_64_ledger(stored.as_bytes()), payload_checksum);

    let decoded =
        deserialize_ledger_from_extra_field(&extra_fields)?.ok_or("反序列化台账结果为空")?;
    assert_eq!(decoded, ledger);

    let mut tampered = ledger.clone();
    tampered.checksum_fnv1a64 ^= 0x00ff;
    assert_eq!(
        verify_ledger_checksum(&tampered),
        Err(WaysideLedgerError::ChecksumMismatch)
    );
    let mut tampered_fields = BTreeMap::new();
    let _ = serialize_ledger_to_extra_field(&mut tampered_fields, &tampered)?;
    assert_eq!(
        deserialize_ledger_from_extra_field(&tampered_fields),
        Err(WaysideLedgerError::ChecksumMismatch.to_string())
    );

    let empty_fields: BTreeMap<String, String> = BTreeMap::new();
    assert_eq!(deserialize_ledger_from_extra_field(&empty_fields)?, None);

    let decoded_direct: WaysideEn15610Ledger = serde_json::from_str(stored)?;
    assert_eq!(decoded_direct.records.len(), 2);
    Ok(())
}

#[test]
fn error_messages_are_simplified_chinese() {
    let errors = [
        WaysideLedgerError::EmptyPassbyId,
        WaysideLedgerError::InvalidAxleCount,
        WaysideLedgerError::ChecksumMismatch,
        WaysideLedgerError::DuplicatePassbyId,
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
        .join("wayside_en15610_ledger_model");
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
    assert_eq!(checked, 4);
    Ok(())
}
