use std::collections::BTreeMap;

use super::types::{
    BessLedgerError, BessSafetyAction, BessSafetyEntry, BessSafetyLedger, BessSafetySummary,
    EXTRA_FIELDS_KEY, FNV1A_64_OFFSET_BASIS, FNV1A_64_PRIME, MAX_SAFETY_ENTRIES,
    SafetySignoffState, compute_entry_hash,
};

pub const CSV_HEADER_ZH: &str = "事件编号,告警时间毫秒,电池簇号,模组编号,爆阀冲击次数,峰值温度十分度,处置措施,签认状态,前序链哈希,记录哈希";

fn fold_bytes(hash: &mut u64, bytes: &[u8]) {
    for byte in bytes {
        *hash ^= u64::from(*byte);
        *hash = hash.wrapping_mul(FNV1A_64_PRIME);
    }
}

impl Default for BessSafetyLedger {
    fn default() -> Self {
        Self::new()
    }
}

impl BessSafetyLedger {
    pub fn new() -> Self {
        let mut ledger = Self {
            entries: BTreeMap::new(),
            ledger_hash_fnv1a64: 0,
        };
        ledger.ledger_hash_fnv1a64 = ledger.recompute_hash();
        ledger
    }

    pub fn record_entry(&mut self, mut entry: BessSafetyEntry) -> Result<(), BessLedgerError> {
        if self.entries.contains_key(&entry.event_id) {
            return Err(BessLedgerError::DuplicateEventId);
        }
        if self.entries.len() >= MAX_SAFETY_ENTRIES {
            return Err(BessLedgerError::CapacityExceeded);
        }

        let computed = compute_entry_hash(&entry);
        if entry.record_hash_fnv1a64 == 0 {
            entry.record_hash_fnv1a64 = computed;
        } else if entry.record_hash_fnv1a64 != computed {
            return Err(BessLedgerError::ChecksumMismatch);
        }

        self.entries.insert(entry.event_id, entry);
        self.ledger_hash_fnv1a64 = self.recompute_hash();
        Ok(())
    }

    pub fn summary(&self) -> BessSafetySummary {
        let mut cooling_count = 0_u32;
        let mut isolate_count = 0_u32;
        let mut suppression_count = 0_u32;
        let mut closed_count = 0_u32;

        for entry in self.entries.values() {
            match entry.action {
                BessSafetyAction::ContinueMonitoring => {}
                BessSafetyAction::IncreaseLiquidCooling => cooling_count += 1,
                BessSafetyAction::IsolateRackContactor => isolate_count += 1,
                BessSafetyAction::TriggerFireSuppression => suppression_count += 1,
            }
            if entry.signoff_state == SafetySignoffState::ClosedVerified {
                closed_count += 1;
            }
        }

        BessSafetySummary {
            total_events: self.entries.len() as u32,
            cooling_count,
            isolate_count,
            suppression_count,
            closed_count,
        }
    }

    pub fn recompute_hash(&self) -> u64 {
        let mut hash = FNV1A_64_OFFSET_BASIS;
        fold_bytes(&mut hash, &(self.entries.len() as u64).to_le_bytes());
        for (event_id, entry) in &self.entries {
            fold_bytes(&mut hash, &event_id.to_le_bytes());
            fold_bytes(&mut hash, &entry.prev_chain_hash_fnv1a64.to_le_bytes());
            fold_bytes(&mut hash, &entry.record_hash_fnv1a64.to_le_bytes());
        }
        hash
    }

    pub fn verify_integrity(&self) -> Result<(), BessLedgerError> {
        if self.entries.len() > MAX_SAFETY_ENTRIES {
            return Err(BessLedgerError::CapacityExceeded);
        }
        for (event_id, entry) in &self.entries {
            if *event_id != entry.event_id {
                return Err(BessLedgerError::ChecksumMismatch);
            }
            let expected = compute_entry_hash(entry);
            if entry.record_hash_fnv1a64 != expected {
                return Err(BessLedgerError::ChecksumMismatch);
            }
        }
        if self.ledger_hash_fnv1a64 != self.recompute_hash() {
            return Err(BessLedgerError::ChecksumMismatch);
        }
        Ok(())
    }
}

pub fn export_safety_ledger_csv(ledger: &BessSafetyLedger) -> String {
    let mut out = String::from(CSV_HEADER_ZH);
    out.push('\n');
    for entry in ledger.entries.values() {
        out.push_str(&format!(
            "{},{},{},{},{},{},{},{},{:#018x},{:#018x}\n",
            entry.event_id,
            entry.timestamp_ms,
            entry.rack_id,
            entry.module_id,
            entry.valve_pop_events,
            entry.peak_temp_deci_c,
            entry.action.label_zh(),
            entry.signoff_state.label_zh(),
            entry.prev_chain_hash_fnv1a64,
            entry.record_hash_fnv1a64,
        ));
    }
    out
}

pub fn encode_extra_fields(ledger: &BessSafetyLedger) -> Result<Vec<u8>, BessLedgerError> {
    ledger.verify_integrity()?;
    serde_json::to_vec(ledger).map_err(|_| BessLedgerError::CodecFailed)
}

pub fn decode_extra_fields(payload: &[u8]) -> Result<BessSafetyLedger, BessLedgerError> {
    let ledger: BessSafetyLedger =
        serde_json::from_slice(payload).map_err(|_| BessLedgerError::CodecFailed)?;
    ledger.verify_integrity()?;
    Ok(ledger)
}

pub fn save_ledger_to_extra_fields(
    extra_fields: &mut BTreeMap<String, serde_json::Value>,
    ledger: &BessSafetyLedger,
) -> Result<(), BessLedgerError> {
    ledger.verify_integrity()?;
    let encoded = serde_json::to_value(ledger).map_err(|_| BessLedgerError::CodecFailed)?;
    extra_fields.insert(EXTRA_FIELDS_KEY.to_string(), encoded);
    Ok(())
}

pub fn load_ledger_from_extra_fields(
    extra_fields: &BTreeMap<String, serde_json::Value>,
) -> Result<Option<BessSafetyLedger>, BessLedgerError> {
    let Some(raw) = extra_fields.get(EXTRA_FIELDS_KEY) else {
        return Ok(None);
    };
    let ledger: BessSafetyLedger =
        serde_json::from_value(raw.clone()).map_err(|_| BessLedgerError::CodecFailed)?;
    ledger.verify_integrity()?;
    Ok(Some(ledger))
}
