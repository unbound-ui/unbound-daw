use std::collections::BTreeSet;

use super::types::{
    BubbleFluxRecord, CalvingAlertLevel, EXTRA_FIELD_KEY, IceShelfLedgerEntry,
    IceShelfLedgerSummary, IceShelfMeltFluxLedger, LedgerModelError, MAX_MELT_LEDGER_ENTRIES,
};

const FNV1A_64_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_64_PRIME: u64 = 0x0000_0100_0000_01b3;

pub fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash = FNV1A_64_OFFSET_BASIS;
    for &byte in bytes {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(FNV1A_64_PRIME);
    }
    hash
}

fn push_u64(buf: &mut Vec<u8>, value: u64) {
    buf.extend_from_slice(&value.to_le_bytes());
}

fn push_f64(buf: &mut Vec<u8>, value: f64) {
    let bits = if value == 0.0 {
        0.0_f64.to_bits()
    } else {
        value.to_bits()
    };
    buf.extend_from_slice(&bits.to_le_bytes());
}

fn push_str(buf: &mut Vec<u8>, text: &str) {
    push_u64(buf, text.len() as u64);
    buf.extend_from_slice(text.as_bytes());
}

pub fn compute_ledger_checksum(ledger: &IceShelfMeltFluxLedger) -> u64 {
    let mut buf = Vec::new();
    push_str(&mut buf, EXTRA_FIELD_KEY);
    buf.extend_from_slice(&ledger.schema_version.to_le_bytes());
    push_str(&mut buf, &ledger.shelf_name_zh);
    push_u64(&mut buf, ledger.entries.len() as u64);
    for entry in &ledger.entries {
        push_u64(&mut buf, entry.entry_id);
        push_f64(&mut buf, entry.timestamp_s);
        buf.push(entry.category.code());
        buf.push(entry.alert_level.code());
        match entry.linked_event_id {
            Some(event_id) => {
                buf.push(1);
                push_u64(&mut buf, event_id);
            }
            None => buf.push(0),
        }
        push_str(&mut buf, &entry.summary_zh);
        push_f64(&mut buf, entry.melt_flux_kg_m2_s);
        buf.push(u8::from(entry.acknowledged));
    }
    push_u64(&mut buf, ledger.bubble_records.len() as u64);
    for record in &ledger.bubble_records {
        push_u64(&mut buf, record.record_id);
        push_f64(&mut buf, record.timestamp_s);
        push_f64(&mut buf, record.peak_minnaert_freq_hz);
        push_f64(&mut buf, record.mean_bubble_radius_mm);
        push_f64(&mut buf, record.acoustic_power_db_re_1upa2);
        push_f64(&mut buf, record.melt_flux_kg_m2_s);
        push_f64(&mut buf, record.freshwater_runoff_m3_hr);
    }
    fnv1a_64(&buf)
}

pub fn verify_ledger_checksum(ledger: &IceShelfMeltFluxLedger) -> Result<(), LedgerModelError> {
    if ledger.checksum_fnv1a64 == compute_ledger_checksum(ledger) {
        Ok(())
    } else {
        Err(LedgerModelError::ChecksumMismatch)
    }
}

fn validate_non_negative_finite(value: f64) -> Result<(), LedgerModelError> {
    if value.is_finite() && value >= 0.0 {
        Ok(())
    } else {
        Err(LedgerModelError::InvalidFluxValue)
    }
}

fn validate_ledger_contents(ledger: &IceShelfMeltFluxLedger) -> Result<(), LedgerModelError> {
    if ledger.entries.len() > MAX_MELT_LEDGER_ENTRIES {
        return Err(LedgerModelError::CapacityExceeded);
    }
    let mut seen_ids = BTreeSet::new();
    for entry in &ledger.entries {
        if !seen_ids.insert(entry.entry_id) {
            return Err(LedgerModelError::DuplicateEntryId);
        }
        validate_non_negative_finite(entry.melt_flux_kg_m2_s)?;
    }
    for record in &ledger.bubble_records {
        validate_non_negative_finite(record.melt_flux_kg_m2_s)?;
        validate_non_negative_finite(record.freshwater_runoff_m3_hr)?;
    }
    Ok(())
}

pub fn validate_and_seal_ledger(
    ledger: &mut IceShelfMeltFluxLedger,
) -> Result<(), LedgerModelError> {
    validate_ledger_contents(ledger)?;
    let expected = compute_ledger_checksum(ledger);
    if ledger.checksum_fnv1a64 != 0 && ledger.checksum_fnv1a64 != expected {
        return Err(LedgerModelError::ChecksumMismatch);
    }
    ledger.checksum_fnv1a64 = expected;
    Ok(())
}

pub fn summarize_ledger(ledger: &IceShelfMeltFluxLedger) -> IceShelfLedgerSummary {
    let total_entries = ledger.entries.len();
    let mut unacknowledged_warnings = 0usize;
    let mut peak_alert_level = CalvingAlertLevel::NormalObservation;
    let mut entry_flux_sum = 0.0_f64;
    let mut entry_flux_count = 0usize;

    for entry in &ledger.entries {
        if entry.alert_level > peak_alert_level {
            peak_alert_level = entry.alert_level;
        }
        if !entry.acknowledged && entry.alert_level >= CalvingAlertLevel::PreCalvingAdvisory {
            unacknowledged_warnings += 1;
        }
        if entry.melt_flux_kg_m2_s.is_finite() && entry.melt_flux_kg_m2_s >= 0.0 {
            entry_flux_sum += entry.melt_flux_kg_m2_s;
            entry_flux_count += 1;
        }
    }

    let mut cumulative_freshwater_m3 = 0.0_f64;
    let mut record_flux_sum = 0.0_f64;
    let mut record_flux_count = 0usize;
    for record in &ledger.bubble_records {
        if record.freshwater_runoff_m3_hr.is_finite() && record.freshwater_runoff_m3_hr >= 0.0 {
            cumulative_freshwater_m3 += record.freshwater_runoff_m3_hr;
        }
        if record.melt_flux_kg_m2_s.is_finite() && record.melt_flux_kg_m2_s >= 0.0 {
            record_flux_sum += record.melt_flux_kg_m2_s;
            record_flux_count += 1;
        }
    }

    let mean_melt_flux_kg_m2_s = if entry_flux_count > 0 {
        entry_flux_sum / (entry_flux_count as f64)
    } else if record_flux_count > 0 {
        record_flux_sum / (record_flux_count as f64)
    } else {
        0.0
    };

    IceShelfLedgerSummary {
        total_entries,
        unacknowledged_warnings,
        peak_alert_level,
        cumulative_freshwater_m3,
        mean_melt_flux_kg_m2_s,
    }
}

pub fn append_entry(
    ledger: &mut IceShelfMeltFluxLedger,
    entry: IceShelfLedgerEntry,
) -> Result<(), LedgerModelError> {
    if ledger.entries.len() >= MAX_MELT_LEDGER_ENTRIES {
        return Err(LedgerModelError::CapacityExceeded);
    }
    if ledger
        .entries
        .iter()
        .any(|existing| existing.entry_id == entry.entry_id)
    {
        return Err(LedgerModelError::DuplicateEntryId);
    }
    validate_non_negative_finite(entry.melt_flux_kg_m2_s)?;
    ledger.entries.push(entry);
    ledger.checksum_fnv1a64 = compute_ledger_checksum(ledger);
    Ok(())
}

pub fn append_bubble_record(
    ledger: &mut IceShelfMeltFluxLedger,
    record: BubbleFluxRecord,
) -> Result<(), LedgerModelError> {
    validate_non_negative_finite(record.melt_flux_kg_m2_s)?;
    validate_non_negative_finite(record.freshwater_runoff_m3_hr)?;
    ledger.bubble_records.push(record);
    ledger.checksum_fnv1a64 = compute_ledger_checksum(ledger);
    Ok(())
}

pub fn acknowledge_entry(
    ledger: &mut IceShelfMeltFluxLedger,
    entry_id: u64,
) -> Result<(), LedgerModelError> {
    let mut found = false;
    for entry in &mut ledger.entries {
        if entry.entry_id == entry_id {
            entry.acknowledged = true;
            found = true;
            break;
        }
    }
    if !found {
        return Err(LedgerModelError::EntryNotFound);
    }
    ledger.checksum_fnv1a64 = compute_ledger_checksum(ledger);
    Ok(())
}
