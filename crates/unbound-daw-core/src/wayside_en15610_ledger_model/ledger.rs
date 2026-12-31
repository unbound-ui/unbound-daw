use crate::wayside_en15610_ledger_model::types::{
    MaintenanceAction, WAYSIDE_EN15610_LEDGER_EXTRA_KEY, WaysideEn15610Ledger, WaysideLedgerError,
    WaysidePassbyRecord, fnv1a_64_ledger,
};
use std::collections::BTreeMap;

pub fn derive_maintenance_action(
    peak_wheel_flat_db: f64,
    en15610_exceed_bands: u16,
) -> MaintenanceAction {
    if peak_wheel_flat_db >= 112.0 || en15610_exceed_bands >= 6 {
        MaintenanceAction::ImmediateSpeedRestriction
    } else if peak_wheel_flat_db >= 104.0 {
        MaintenanceAction::ScheduleReprofiling
    } else if en15610_exceed_bands >= 2 {
        MaintenanceAction::ScheduleRailGrinding
    } else {
        MaintenanceAction::RoutineMonitor
    }
}

pub fn compute_ledger_checksum(ledger: &WaysideEn15610Ledger) -> u64 {
    let digest_input = format!(
        "{}|{}|{}|{}",
        ledger.schema_version,
        ledger.site_id,
        ledger.records.len(),
        ledger.action_counts.len()
    );
    fnv1a_64_ledger(digest_input.as_bytes())
}

pub fn verify_ledger_checksum(ledger: &WaysideEn15610Ledger) -> Result<(), WaysideLedgerError> {
    let expected = compute_ledger_checksum(ledger);
    if ledger.checksum_fnv1a64 == expected {
        Ok(())
    } else {
        Err(WaysideLedgerError::ChecksumMismatch)
    }
}

pub fn new_ledger(site_id: impl Into<String>) -> WaysideEn15610Ledger {
    let mut ledger = WaysideEn15610Ledger {
        schema_version: 1,
        site_id: site_id.into(),
        records: Vec::new(),
        action_counts: BTreeMap::new(),
        checksum_fnv1a64: 0,
    };
    ledger.checksum_fnv1a64 = compute_ledger_checksum(&ledger);
    ledger
}

pub fn append_passby_record(
    ledger: &mut WaysideEn15610Ledger,
    record: WaysidePassbyRecord,
) -> Result<(), WaysideLedgerError> {
    if record.passby_id.trim().is_empty() {
        return Err(WaysideLedgerError::EmptyPassbyId);
    }
    if record.axle_count == 0 {
        return Err(WaysideLedgerError::InvalidAxleCount);
    }
    if ledger
        .records
        .iter()
        .any(|r| r.passby_id == record.passby_id)
    {
        return Err(WaysideLedgerError::DuplicatePassbyId);
    }
    let count = ledger
        .action_counts
        .entry(record.recommended_action)
        .or_insert(0);
    *count = count.saturating_add(1);
    ledger.records.push(record);
    ledger.checksum_fnv1a64 = compute_ledger_checksum(ledger);
    Ok(())
}

pub fn serialize_ledger_to_extra_field(
    extra_fields: &mut BTreeMap<String, String>,
    ledger: &WaysideEn15610Ledger,
) -> Result<u64, serde_json::Error> {
    let json = serde_json::to_string(ledger)?;
    let checksum = fnv1a_64_ledger(json.as_bytes());
    extra_fields.insert(WAYSIDE_EN15610_LEDGER_EXTRA_KEY.to_string(), json);
    Ok(checksum)
}

pub fn deserialize_ledger_from_extra_field(
    extra_fields: &BTreeMap<String, String>,
) -> Result<Option<WaysideEn15610Ledger>, String> {
    let Some(raw) = extra_fields.get(WAYSIDE_EN15610_LEDGER_EXTRA_KEY) else {
        return Ok(None);
    };
    let ledger: WaysideEn15610Ledger =
        serde_json::from_str(raw).map_err(|err| format!("台账反序列化失败：{}", err))?;
    verify_ledger_checksum(&ledger).map_err(|err| err.to_string())?;
    Ok(Some(ledger))
}
