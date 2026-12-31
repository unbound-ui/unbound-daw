use std::collections::{BTreeMap, BTreeSet};

use super::types::{
    FNV1A_64_OFFSET_BASIS, FNV1A_64_PRIME, MAGQUENCH_LEDGER_EXTRA_KEY, MAX_DISPOSITION_ENTRIES,
    MagquenchDispositionLedger, MagquenchLedgerEntry, MagquenchLedgerError,
    QuenchDispositionAction,
};

pub fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash = FNV1A_64_OFFSET_BASIS;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(FNV1A_64_PRIME);
    }
    hash
}

fn canonical_f64_bits(value: f64) -> u64 {
    if value == 0.0 {
        0.0_f64.to_bits()
    } else {
        value.to_bits()
    }
}

fn push_len_prefixed_str(buf: &mut Vec<u8>, text: &str) {
    let len = text.len() as u64;
    buf.extend_from_slice(&len.to_le_bytes());
    buf.extend_from_slice(text.as_bytes());
}

fn validate_action_metrics(
    felicity_ratio: f64,
    peak_ae_db: f64,
) -> Result<(), MagquenchLedgerError> {
    if !felicity_ratio.is_finite() || !peak_ae_db.is_finite() || felicity_ratio < 0.0 {
        return Err(MagquenchLedgerError::InvalidMetricValue);
    }
    Ok(())
}

fn validate_entry_metrics(
    current_a: f64,
    felicity_ratio: f64,
    peak_ae_db: f64,
) -> Result<(), MagquenchLedgerError> {
    if !current_a.is_finite() || current_a < 0.0 {
        return Err(MagquenchLedgerError::InvalidMetricValue);
    }
    validate_action_metrics(felicity_ratio, peak_ae_db)
}

pub(crate) fn compute_entry_hash(entry: &MagquenchLedgerEntry) -> u64 {
    let mut buf = Vec::with_capacity(128);
    buf.extend_from_slice(&entry.entry_id.to_le_bytes());
    buf.extend_from_slice(&entry.timestamp_epoch_ms.to_le_bytes());
    push_len_prefixed_str(&mut buf, &entry.sector_label_zh);
    buf.extend_from_slice(&canonical_f64_bits(entry.current_a).to_le_bytes());
    buf.extend_from_slice(&canonical_f64_bits(entry.felicity_ratio).to_le_bytes());
    buf.extend_from_slice(&canonical_f64_bits(entry.peak_ae_db).to_le_bytes());
    buf.push(entry.action.tag());
    buf.push(entry.signoff_state.tag());
    push_len_prefixed_str(&mut buf, &entry.note_zh);
    buf.extend_from_slice(&entry.prev_chain_hash.to_le_bytes());
    fnv1a_64(&buf)
}

pub(crate) fn compute_ledger_checksum(ledger: &MagquenchDispositionLedger) -> u64 {
    let mut buf = Vec::with_capacity(64 + ledger.entries.len() * 16);
    buf.extend_from_slice(&ledger.schema_version.to_le_bytes());
    push_len_prefixed_str(&mut buf, &ledger.facility_code);
    buf.extend_from_slice(&(ledger.entries.len() as u64).to_le_bytes());
    for item in &ledger.entries {
        buf.extend_from_slice(&item.entry_id.to_le_bytes());
        buf.extend_from_slice(&item.entry_hash.to_le_bytes());
    }
    buf.extend_from_slice(&(ledger.action_counts.len() as u64).to_le_bytes());
    for (action, count) in &ledger.action_counts {
        buf.push(action.tag());
        buf.extend_from_slice(&count.to_le_bytes());
    }
    fnv1a_64(&buf)
}

impl MagquenchDispositionLedger {
    pub fn new(facility_code: impl Into<String>) -> Result<Self, MagquenchLedgerError> {
        let code = facility_code.into();
        if code.trim().is_empty() {
            return Err(MagquenchLedgerError::EmptyFacilityCode);
        }
        let mut ledger = Self {
            schema_version: 1,
            facility_code: code,
            entries: Vec::new(),
            action_counts: BTreeMap::new(),
            checksum_fnv1a64: 0,
        };
        ledger.checksum_fnv1a64 = compute_ledger_checksum(&ledger);
        Ok(ledger)
    }
}

pub fn derive_quench_action(
    felicity_ratio: f64,
    peak_ae_db: f64,
    boiling_active: bool,
) -> Result<QuenchDispositionAction, MagquenchLedgerError> {
    validate_action_metrics(felicity_ratio, peak_ae_db)?;

    let action = if felicity_ratio < 0.70
        || peak_ae_db >= 90.0
        || (boiling_active && (felicity_ratio < 0.85 || peak_ae_db >= 75.0))
    {
        QuenchDispositionAction::FastEnergyDump
    } else if boiling_active || felicity_ratio < 0.85 || peak_ae_db >= 75.0 {
        QuenchDispositionAction::ControlledRampDown
    } else if felicity_ratio < 0.95 || peak_ae_db >= 60.0 {
        QuenchDispositionAction::HoldCurrentAndLog
    } else {
        QuenchDispositionAction::ContinueTrainingRamp
    };

    Ok(action)
}

pub fn append_ledger_entry(
    ledger: &mut MagquenchDispositionLedger,
    mut entry: MagquenchLedgerEntry,
) -> Result<u64, MagquenchLedgerError> {
    if ledger.facility_code.trim().is_empty() {
        return Err(MagquenchLedgerError::EmptyFacilityCode);
    }
    if ledger.entries.len() >= MAX_DISPOSITION_ENTRIES {
        return Err(MagquenchLedgerError::CapacityExceeded);
    }
    validate_entry_metrics(entry.current_a, entry.felicity_ratio, entry.peak_ae_db)?;
    if ledger
        .entries
        .iter()
        .any(|existing| existing.entry_id == entry.entry_id)
    {
        return Err(MagquenchLedgerError::DuplicateEntryId);
    }

    let prev_hash = ledger
        .entries
        .last()
        .map_or(FNV1A_64_OFFSET_BASIS, |last| last.entry_hash);
    entry.prev_chain_hash = prev_hash;
    let entry_hash = compute_entry_hash(&entry);
    entry.entry_hash = entry_hash;

    *ledger.action_counts.entry(entry.action).or_insert(0) += 1;
    ledger.entries.push(entry);
    ledger.checksum_fnv1a64 = compute_ledger_checksum(ledger);
    Ok(entry_hash)
}

pub fn verify_ledger_chain(
    ledger: &MagquenchDispositionLedger,
) -> Result<(), MagquenchLedgerError> {
    if ledger.facility_code.trim().is_empty() {
        return Err(MagquenchLedgerError::EmptyFacilityCode);
    }
    if ledger.entries.len() > MAX_DISPOSITION_ENTRIES {
        return Err(MagquenchLedgerError::CapacityExceeded);
    }

    let mut seen_ids = BTreeSet::new();
    let mut counted_actions = BTreeMap::new();
    let mut prev_hash = FNV1A_64_OFFSET_BASIS;

    for item in &ledger.entries {
        validate_entry_metrics(item.current_a, item.felicity_ratio, item.peak_ae_db)?;
        if !seen_ids.insert(item.entry_id) {
            return Err(MagquenchLedgerError::DuplicateEntryId);
        }
        if item.prev_chain_hash != prev_hash {
            return Err(MagquenchLedgerError::ChecksumMismatch);
        }
        let recomputed_entry = compute_entry_hash(item);
        if item.entry_hash != recomputed_entry {
            return Err(MagquenchLedgerError::ChecksumMismatch);
        }
        prev_hash = item.entry_hash;
        *counted_actions.entry(item.action).or_insert(0_u32) += 1;
    }

    if ledger.action_counts != counted_actions {
        return Err(MagquenchLedgerError::ChecksumMismatch);
    }
    let recomputed_checksum = compute_ledger_checksum(ledger);
    if ledger.checksum_fnv1a64 != recomputed_checksum {
        return Err(MagquenchLedgerError::ChecksumMismatch);
    }
    Ok(())
}

pub fn save_ledger_to_extra_fields(
    extra_fields: &mut BTreeMap<String, serde_json::Value>,
    ledger: &MagquenchDispositionLedger,
) -> Result<(), MagquenchLedgerError> {
    verify_ledger_chain(ledger)?;
    let encoded = serde_json::to_value(ledger)
        .map_err(|err| MagquenchLedgerError::CodecFailed(err.to_string()))?;
    extra_fields.insert(MAGQUENCH_LEDGER_EXTRA_KEY.to_string(), encoded);
    Ok(())
}

pub fn load_ledger_from_extra_fields(
    extra_fields: &BTreeMap<String, serde_json::Value>,
) -> Result<MagquenchDispositionLedger, MagquenchLedgerError> {
    let Some(raw) = extra_fields.get(MAGQUENCH_LEDGER_EXTRA_KEY) else {
        return Err(MagquenchLedgerError::CodecFailed(
            "缺少超导磁体失超处置台账扩展字段".to_string(),
        ));
    };
    let ledger: MagquenchDispositionLedger = serde_json::from_value(raw.clone())
        .map_err(|err| MagquenchLedgerError::CodecFailed(err.to_string()))?;
    verify_ledger_chain(&ledger)?;
    Ok(ledger)
}
