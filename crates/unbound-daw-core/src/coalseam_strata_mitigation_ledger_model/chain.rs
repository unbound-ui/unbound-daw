use std::collections::{BTreeMap, BTreeSet};

use super::model::{
    COALSEAM_LEDGER_EXTRA_KEY, COALSEAM_LEDGER_SCHEMA_VERSION, CoalseamLedgerError,
    CoalseamStrataMitigationLedgerModel, FNV1A_64_OFFSET_BASIS, FNV1A_64_PRIME,
    MAX_MITIGATION_LEDGER_ENTRIES, MitigationDispatchStatus, MitigationLedgerEntry,
    MitigationMeasureKind,
};

pub fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash = FNV1A_64_OFFSET_BASIS;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(FNV1A_64_PRIME);
    }
    hash
}

fn fnv1a_64_update(mut hash: u64, bytes: &[u8]) -> u64 {
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(FNV1A_64_PRIME);
    }
    hash
}

fn canonical_f64_bytes(value: f64) -> [u8; 8] {
    if value == 0.0 {
        0.0_f64.to_le_bytes()
    } else {
        value.to_le_bytes()
    }
}

fn update_len_prefixed_str(hash: u64, text: &str) -> u64 {
    let len_bytes = (text.len() as u64).to_le_bytes();
    let hash = fnv1a_64_update(hash, &len_bytes);
    fnv1a_64_update(hash, text.as_bytes())
}

fn validate_positive_finite(value: f64) -> Result<(), CoalseamLedgerError> {
    if value.is_finite() && value > 0.0 {
        Ok(())
    } else {
        Err(CoalseamLedgerError::InvalidMetricValue)
    }
}

fn validate_entry_metrics(entry: &MitigationLedgerEntry) -> Result<(), CoalseamLedgerError> {
    validate_positive_finite(entry.trigger_energy_joules)?;
    validate_positive_finite(entry.pre_measure_b_value)?;
    validate_positive_finite(entry.post_measure_b_value)?;
    Ok(())
}

pub(crate) fn compute_entry_hash(entry: &MitigationLedgerEntry) -> u64 {
    let mut hash = FNV1A_64_OFFSET_BASIS;
    hash = fnv1a_64_update(hash, &entry.entry_id.to_le_bytes());
    hash = fnv1a_64_update(hash, &entry.timestamp_ms.to_le_bytes());
    hash = update_len_prefixed_str(hash, &entry.sector_label_zh);
    hash = fnv1a_64_update(hash, &canonical_f64_bytes(entry.trigger_energy_joules));
    hash = fnv1a_64_update(hash, &canonical_f64_bytes(entry.pre_measure_b_value));
    hash = fnv1a_64_update(hash, &canonical_f64_bytes(entry.post_measure_b_value));
    hash = fnv1a_64_update(hash, &[entry.measure_kind.code_u8()]);
    hash = fnv1a_64_update(hash, &[entry.status.code_u8()]);
    hash = update_len_prefixed_str(hash, &entry.note_zh);
    hash = fnv1a_64_update(hash, &entry.prev_chain_hash.to_le_bytes());
    hash
}

pub(crate) fn compute_model_checksum(model: &CoalseamStrataMitigationLedgerModel) -> u64 {
    let mut hash = FNV1A_64_OFFSET_BASIS;
    hash = fnv1a_64_update(hash, &model.schema_version.to_le_bytes());
    hash = update_len_prefixed_str(hash, &model.workface_code);
    hash = fnv1a_64_update(hash, &(model.entries.len() as u64).to_le_bytes());
    for entry in &model.entries {
        hash = fnv1a_64_update(hash, &entry.entry_hash.to_le_bytes());
    }
    hash = fnv1a_64_update(hash, &(model.status_counts.len() as u64).to_le_bytes());
    for (status, count) in &model.status_counts {
        hash = fnv1a_64_update(hash, &[status.code_u8()]);
        hash = fnv1a_64_update(hash, &count.to_le_bytes());
    }
    hash
}

pub fn recommend_mitigation_measure(
    energy_joules: f64,
    b_value: f64,
) -> Result<MitigationMeasureKind, CoalseamLedgerError> {
    validate_positive_finite(energy_joules)?;
    validate_positive_finite(b_value)?;

    if energy_joules >= 1.0e7 || (energy_joules >= 1.0e6 && b_value <= 0.65) {
        Ok(MitigationMeasureKind::TemporaryEvacuation)
    } else if energy_joules >= 5.0e5 || (energy_joules >= 1.0e5 && b_value <= 0.85) {
        Ok(MitigationMeasureKind::DeepHoleRoofBlasting)
    } else if energy_joules >= 1.0e5 || (energy_joules >= 1.0e4 && b_value <= 1.05) {
        Ok(MitigationMeasureKind::LargeDiameterBoreholeRelief)
    } else if energy_joules >= 1.0e3 || b_value <= 1.25 {
        Ok(MitigationMeasureKind::HighPressureWaterInfusion)
    } else {
        Ok(MitigationMeasureKind::AdvanceSpeedReduction)
    }
}

pub fn append_mitigation_entry(
    model: &mut CoalseamStrataMitigationLedgerModel,
    mut entry: MitigationLedgerEntry,
) -> Result<u64, CoalseamLedgerError> {
    if model.schema_version != COALSEAM_LEDGER_SCHEMA_VERSION {
        return Err(CoalseamLedgerError::ChainChecksumMismatch);
    }
    if model.entries.len() >= MAX_MITIGATION_LEDGER_ENTRIES {
        return Err(CoalseamLedgerError::LedgerCapacityExceeded);
    }
    validate_entry_metrics(&entry)?;

    if !model.entries.is_empty() {
        verify_mitigation_chain(model)?;
    }

    if model
        .entries
        .iter()
        .any(|existing| existing.entry_id == entry.entry_id)
    {
        return Err(CoalseamLedgerError::DuplicateEntryId);
    }

    let prev_hash = model
        .entries
        .last()
        .map_or(FNV1A_64_OFFSET_BASIS, |last| last.entry_hash);
    entry.prev_chain_hash = prev_hash;
    entry.entry_hash = compute_entry_hash(&entry);

    let status = entry.status;
    model.entries.push(entry);

    let counter = model.status_counts.entry(status).or_insert(0);
    *counter = counter.saturating_add(1);

    let checksum = compute_model_checksum(model);
    model.checksum_fnv1a64 = checksum;
    Ok(checksum)
}

pub fn verify_mitigation_chain(
    model: &CoalseamStrataMitigationLedgerModel,
) -> Result<(), CoalseamLedgerError> {
    if model.entries.is_empty() {
        return Err(CoalseamLedgerError::EmptyLedger);
    }
    if model.schema_version != COALSEAM_LEDGER_SCHEMA_VERSION {
        return Err(CoalseamLedgerError::ChainChecksumMismatch);
    }
    if model.entries.len() > MAX_MITIGATION_LEDGER_ENTRIES {
        return Err(CoalseamLedgerError::LedgerCapacityExceeded);
    }

    let mut seen_ids = BTreeSet::new();
    let mut expected_counts: BTreeMap<MitigationDispatchStatus, u32> = BTreeMap::new();
    let mut expected_prev_hash = FNV1A_64_OFFSET_BASIS;

    for entry in &model.entries {
        validate_entry_metrics(entry)?;
        if !seen_ids.insert(entry.entry_id) {
            return Err(CoalseamLedgerError::DuplicateEntryId);
        }
        if entry.prev_chain_hash != expected_prev_hash {
            return Err(CoalseamLedgerError::ChainChecksumMismatch);
        }
        let recomputed_hash = compute_entry_hash(entry);
        if entry.entry_hash != recomputed_hash {
            return Err(CoalseamLedgerError::ChainChecksumMismatch);
        }
        expected_prev_hash = entry.entry_hash;
        let counter = expected_counts.entry(entry.status).or_insert(0);
        *counter = counter.saturating_add(1);
    }

    if model.status_counts != expected_counts {
        return Err(CoalseamLedgerError::ChainChecksumMismatch);
    }

    let recomputed_checksum = compute_model_checksum(model);
    if model.checksum_fnv1a64 != recomputed_checksum {
        return Err(CoalseamLedgerError::ChainChecksumMismatch);
    }

    Ok(())
}

pub fn save_to_extra_fields(
    extra_fields: &mut BTreeMap<String, String>,
    model: &CoalseamStrataMitigationLedgerModel,
) -> Result<u64, CoalseamLedgerError> {
    verify_mitigation_chain(model)?;
    let serialized =
        serde_json::to_string(model).map_err(|_| CoalseamLedgerError::ChainChecksumMismatch)?;
    extra_fields.insert(COALSEAM_LEDGER_EXTRA_KEY.to_owned(), serialized);
    Ok(model.checksum_fnv1a64)
}

pub fn load_from_extra_fields(
    extra_fields: &BTreeMap<String, String>,
) -> Result<Option<CoalseamStrataMitigationLedgerModel>, CoalseamLedgerError> {
    let Some(raw_json) = extra_fields.get(COALSEAM_LEDGER_EXTRA_KEY) else {
        return Ok(None);
    };
    let model: CoalseamStrataMitigationLedgerModel =
        serde_json::from_str(raw_json).map_err(|_| CoalseamLedgerError::ChainChecksumMismatch)?;
    verify_mitigation_chain(&model)?;
    Ok(Some(model))
}
