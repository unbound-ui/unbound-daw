use std::collections::BTreeMap;

use super::types::{
    CmpDispositionEntry, CmpLedgerError, CmpYieldLedger, CmpYieldSummary, EXTRA_FIELDS_KEY,
    FNV1A_64_OFFSET_BASIS, FNV1A_64_PRIME, SemiE10State, WaferDisposition, compute_entry_hash,
};

fn fold_bytes(hash: &mut u64, bytes: &[u8]) {
    for byte in bytes {
        *hash ^= u64::from(*byte);
        *hash = hash.wrapping_mul(FNV1A_64_PRIME);
    }
}

impl Default for CmpYieldLedger {
    fn default() -> Self {
        Self::new()
    }
}

impl CmpYieldLedger {
    pub fn new() -> Self {
        let mut ledger = Self {
            entries: BTreeMap::new(),
            ledger_hash_fnv1a64: 0,
        };
        ledger.ledger_hash_fnv1a64 = ledger.recompute_hash();
        ledger
    }

    pub fn record_entry(&mut self, mut entry: CmpDispositionEntry) -> Result<(), CmpLedgerError> {
        if self.entries.contains_key(&entry.wafer_id_code) {
            return Err(CmpLedgerError::DuplicateWaferId(entry.wafer_id_code));
        }

        let computed = compute_entry_hash(&entry);
        if entry.record_hash_fnv1a64 == 0 {
            entry.record_hash_fnv1a64 = computed;
        } else if entry.record_hash_fnv1a64 != computed {
            return Err(CmpLedgerError::TamperedRecordHash(entry.wafer_id_code));
        }

        self.entries.insert(entry.wafer_id_code, entry);
        self.ledger_hash_fnv1a64 = self.recompute_hash();
        Ok(())
    }

    pub fn summary(&self) -> CmpYieldSummary {
        let mut pass_count = 0_usize;
        let mut rework_count = 0_usize;
        let mut hold_count = 0_usize;
        let mut scrap_count = 0_usize;
        let mut total_scratch_events = 0_u64;
        let mut semi_state_counts = BTreeMap::new();

        for state in SemiE10State::ALL {
            semi_state_counts.insert(state, 0_usize);
        }

        for entry in self.entries.values() {
            match entry.disposition {
                WaferDisposition::Pass => pass_count += 1,
                WaferDisposition::ReworkPolish => rework_count += 1,
                WaferDisposition::OpticalInspectHold => hold_count += 1,
                WaferDisposition::Scrap => scrap_count += 1,
            }
            total_scratch_events =
                total_scratch_events.saturating_add(u64::from(entry.scratch_events));
            *semi_state_counts.entry(entry.semi_state).or_insert(0) += 1;
        }

        let total_wafers = self.entries.len();
        let yield_pct = if total_wafers == 0 {
            0.0_f32
        } else {
            (pass_count as f64 * 100.0_f64 / total_wafers as f64) as f32
        };

        CmpYieldSummary {
            total_wafers,
            pass_count,
            rework_count,
            hold_count,
            scrap_count,
            yield_pct,
            total_scratch_events,
            semi_state_counts,
        }
    }

    pub fn recompute_hash(&self) -> u64 {
        let mut hash = FNV1A_64_OFFSET_BASIS;
        fold_bytes(&mut hash, &(self.entries.len() as u64).to_le_bytes());
        for (wafer_id, entry) in &self.entries {
            fold_bytes(&mut hash, &wafer_id.to_le_bytes());
            fold_bytes(&mut hash, &entry.record_hash_fnv1a64.to_le_bytes());
        }
        hash
    }

    pub fn verify_integrity(&self) -> Result<(), CmpLedgerError> {
        for (wafer_id, entry) in &self.entries {
            if *wafer_id != entry.wafer_id_code {
                return Err(CmpLedgerError::TamperedRecordHash(*wafer_id));
            }
            let expected_entry_hash = compute_entry_hash(entry);
            if entry.record_hash_fnv1a64 != expected_entry_hash {
                return Err(CmpLedgerError::TamperedRecordHash(entry.wafer_id_code));
            }
        }
        if self.ledger_hash_fnv1a64 != self.recompute_hash() {
            return Err(CmpLedgerError::TamperedLedgerHash);
        }
        Ok(())
    }
}

pub fn encode_extra_fields(ledger: &CmpYieldLedger) -> Result<Vec<u8>, CmpLedgerError> {
    ledger.verify_integrity()?;
    serde_json::to_vec(ledger).map_err(|err| CmpLedgerError::CodecFailed(err.to_string()))
}

pub fn decode_extra_fields(payload: &[u8]) -> Result<CmpYieldLedger, CmpLedgerError> {
    let ledger: CmpYieldLedger = serde_json::from_slice(payload)
        .map_err(|err| CmpLedgerError::CodecFailed(err.to_string()))?;
    ledger.verify_integrity()?;
    Ok(ledger)
}

pub fn save_ledger_to_extra_fields(
    extra_fields: &mut BTreeMap<String, serde_json::Value>,
    ledger: &CmpYieldLedger,
) -> Result<(), CmpLedgerError> {
    ledger.verify_integrity()?;
    let encoded =
        serde_json::to_value(ledger).map_err(|err| CmpLedgerError::CodecFailed(err.to_string()))?;
    extra_fields.insert(EXTRA_FIELDS_KEY.to_string(), encoded);
    Ok(())
}

pub fn load_ledger_from_extra_fields(
    extra_fields: &BTreeMap<String, serde_json::Value>,
) -> Result<CmpYieldLedger, CmpLedgerError> {
    let Some(raw) = extra_fields.get(EXTRA_FIELDS_KEY) else {
        return Err(CmpLedgerError::MissingExtraField);
    };
    let ledger: CmpYieldLedger = serde_json::from_value(raw.clone())
        .map_err(|err| CmpLedgerError::CodecFailed(err.to_string()))?;
    ledger.verify_integrity()?;
    Ok(ledger)
}
