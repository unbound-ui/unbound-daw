use std::collections::{BTreeMap, BTreeSet};

use super::types::{
    DispositionActionLevel, FNV1A_64_OFFSET_BASIS, FNV1A_64_PRIME,
    KILN_DISPOSITION_LEDGER_EXTRA_KEY, KilnAnomalyCategory, KilnCombustionDispositionLedger,
    KilnDispositionRecord, KilnLedgerError, MAX_DISPOSITION_RECORDS,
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

fn validate_metrics(
    spall_impact_rate: f64,
    combustion_rms_db: f64,
    shell_peak_temp_c: f64,
) -> Result<(), KilnLedgerError> {
    if !spall_impact_rate.is_finite()
        || !combustion_rms_db.is_finite()
        || !shell_peak_temp_c.is_finite()
        || spall_impact_rate < 0.0
    {
        return Err(KilnLedgerError::InvalidMetricValue);
    }
    Ok(())
}

pub(crate) fn compute_record_hash(record: &KilnDispositionRecord) -> u64 {
    let mut buf = Vec::with_capacity(128);
    buf.extend_from_slice(&record.record_id.to_le_bytes());
    buf.extend_from_slice(&record.timestamp_epoch_ms.to_le_bytes());
    push_len_prefixed_str(&mut buf, &record.zone_label_zh);
    buf.push(record.anomaly_category.tag());
    buf.push(record.action_level.tag());
    buf.push(record.signoff_status.tag());
    buf.extend_from_slice(&canonical_f64_bits(record.spall_impact_rate).to_le_bytes());
    buf.extend_from_slice(&canonical_f64_bits(record.combustion_rms_db).to_le_bytes());
    buf.extend_from_slice(&canonical_f64_bits(record.shell_peak_temp_c).to_le_bytes());
    push_len_prefixed_str(&mut buf, &record.note_zh);
    buf.extend_from_slice(&record.prev_chain_hash.to_le_bytes());
    fnv1a_64(&buf)
}

pub(crate) fn compute_ledger_checksum(ledger: &KilnCombustionDispositionLedger) -> u64 {
    let mut buf = Vec::with_capacity(64 + ledger.records.len() * 16);
    buf.extend_from_slice(&ledger.schema_version.to_le_bytes());
    push_len_prefixed_str(&mut buf, &ledger.plant_unit_code);
    buf.extend_from_slice(&(ledger.records.len() as u64).to_le_bytes());
    for rec in &ledger.records {
        buf.extend_from_slice(&rec.record_id.to_le_bytes());
        buf.extend_from_slice(&rec.entry_hash.to_le_bytes());
    }
    buf.extend_from_slice(&(ledger.action_counts.len() as u64).to_le_bytes());
    for (level, count) in &ledger.action_counts {
        buf.push(level.tag());
        buf.extend_from_slice(&count.to_le_bytes());
    }
    fnv1a_64(&buf)
}

impl KilnCombustionDispositionLedger {
    pub fn new(plant_unit_code: impl Into<String>) -> Result<Self, KilnLedgerError> {
        let code = plant_unit_code.into();
        if code.trim().is_empty() {
            return Err(KilnLedgerError::EmptyPlantUnitCode);
        }
        let mut ledger = Self {
            schema_version: 1,
            plant_unit_code: code,
            records: Vec::new(),
            action_counts: BTreeMap::new(),
            checksum_fnv1a64: 0,
        };
        ledger.checksum_fnv1a64 = compute_ledger_checksum(&ledger);
        Ok(ledger)
    }
}

pub fn derive_disposition_action(
    category: KilnAnomalyCategory,
    spall_impact_rate: f64,
    combustion_rms_db: f64,
    shell_peak_temp_c: f64,
) -> Result<DispositionActionLevel, KilnLedgerError> {
    validate_metrics(spall_impact_rate, combustion_rms_db, shell_peak_temp_c)?;

    let level = if shell_peak_temp_c >= 420.0
        || spall_impact_rate >= 12.0
        || (matches!(
            category,
            KilnAnomalyCategory::FlashbackRisk | KilnAnomalyCategory::FlameoutInstability
        ) && (combustion_rms_db >= -6.0 || shell_peak_temp_c >= 380.0))
    {
        DispositionActionLevel::EmergencyKilnCooldown
    } else if shell_peak_temp_c >= 350.0
        || spall_impact_rate >= 5.0
        || (category == KilnAnomalyCategory::BrickSpallImpact && spall_impact_rate >= 2.5)
        || (category == KilnAnomalyCategory::RingBuildUpChoke
            && (shell_peak_temp_c >= 320.0 || combustion_rms_db >= -10.0))
        || matches!(
            category,
            KilnAnomalyCategory::FlashbackRisk | KilnAnomalyCategory::FlameoutInstability
        )
    {
        DispositionActionLevel::ScheduleRefractoryPatch
    } else if matches!(
        category,
        KilnAnomalyCategory::BurnerFlameSurge | KilnAnomalyCategory::RingBuildUpChoke
    ) || combustion_rms_db >= -14.0
        || spall_impact_rate >= 1.5
        || shell_peak_temp_c >= 300.0
    {
        DispositionActionLevel::FuelAirTrim
    } else {
        DispositionActionLevel::RoutinePatrol
    };

    Ok(level)
}

pub fn append_disposition_record(
    ledger: &mut KilnCombustionDispositionLedger,
    mut record: KilnDispositionRecord,
) -> Result<u64, KilnLedgerError> {
    if ledger.plant_unit_code.trim().is_empty() {
        return Err(KilnLedgerError::EmptyPlantUnitCode);
    }
    if ledger.records.len() >= MAX_DISPOSITION_RECORDS {
        return Err(KilnLedgerError::RecordCapacityExceeded);
    }
    validate_metrics(
        record.spall_impact_rate,
        record.combustion_rms_db,
        record.shell_peak_temp_c,
    )?;
    if ledger
        .records
        .iter()
        .any(|existing| existing.record_id == record.record_id)
    {
        return Err(KilnLedgerError::DuplicateRecordId);
    }

    let prev_hash = ledger
        .records
        .last()
        .map_or(FNV1A_64_OFFSET_BASIS, |last| last.entry_hash);
    record.prev_chain_hash = prev_hash;
    let entry_hash = compute_record_hash(&record);
    record.entry_hash = entry_hash;

    *ledger.action_counts.entry(record.action_level).or_insert(0) += 1;
    ledger.records.push(record);
    ledger.checksum_fnv1a64 = compute_ledger_checksum(ledger);
    Ok(entry_hash)
}

pub fn verify_disposition_chain(
    ledger: &KilnCombustionDispositionLedger,
) -> Result<(), KilnLedgerError> {
    if ledger.plant_unit_code.trim().is_empty() {
        return Err(KilnLedgerError::EmptyPlantUnitCode);
    }
    if ledger.records.len() > MAX_DISPOSITION_RECORDS {
        return Err(KilnLedgerError::RecordCapacityExceeded);
    }

    let mut seen_ids = BTreeSet::new();
    let mut counted_actions = BTreeMap::new();
    let mut prev_hash = FNV1A_64_OFFSET_BASIS;

    for rec in &ledger.records {
        validate_metrics(
            rec.spall_impact_rate,
            rec.combustion_rms_db,
            rec.shell_peak_temp_c,
        )?;
        if !seen_ids.insert(rec.record_id) {
            return Err(KilnLedgerError::DuplicateRecordId);
        }
        if rec.prev_chain_hash != prev_hash {
            return Err(KilnLedgerError::ChecksumMismatch);
        }
        let recomputed_entry = compute_record_hash(rec);
        if rec.entry_hash != recomputed_entry {
            return Err(KilnLedgerError::ChecksumMismatch);
        }
        prev_hash = rec.entry_hash;
        *counted_actions.entry(rec.action_level).or_insert(0_u32) += 1;
    }

    if ledger.action_counts != counted_actions {
        return Err(KilnLedgerError::ChecksumMismatch);
    }
    let recomputed_checksum = compute_ledger_checksum(ledger);
    if ledger.checksum_fnv1a64 != recomputed_checksum {
        return Err(KilnLedgerError::ChecksumMismatch);
    }
    Ok(())
}

pub fn save_ledger_to_extra_fields(
    extra_fields: &mut BTreeMap<String, serde_json::Value>,
    ledger: &KilnCombustionDispositionLedger,
) -> Result<(), KilnLedgerError> {
    verify_disposition_chain(ledger)?;
    let encoded = serde_json::to_value(ledger)
        .map_err(|err| KilnLedgerError::CodecFailed(err.to_string()))?;
    extra_fields.insert(KILN_DISPOSITION_LEDGER_EXTRA_KEY.to_string(), encoded);
    Ok(())
}

pub fn load_ledger_from_extra_fields(
    extra_fields: &BTreeMap<String, serde_json::Value>,
) -> Result<KilnCombustionDispositionLedger, KilnLedgerError> {
    let Some(raw) = extra_fields.get(KILN_DISPOSITION_LEDGER_EXTRA_KEY) else {
        return Err(KilnLedgerError::CodecFailed(
            "缺少回转窑处置台账扩展字段".to_string(),
        ));
    };
    let ledger: KilnCombustionDispositionLedger = serde_json::from_value(raw.clone())
        .map_err(|err| KilnLedgerError::CodecFailed(err.to_string()))?;
    verify_disposition_chain(&ledger)?;
    Ok(ledger)
}
