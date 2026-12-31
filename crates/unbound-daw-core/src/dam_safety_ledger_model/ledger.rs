use std::collections::BTreeMap;

use super::types::{
    DAM_SAFETY_LEDGER_EXTRA_KEY, DAM_SAFETY_LEDGER_SCHEMA_VERSION, DamAlertLevel,
    DamDisposalStatus, DamLedgerError, DamSafetyLedgerModel, DamSafetyLedgerRecord,
    DamSafetyLedgerSummary, FNV1A_64_OFFSET_BASIS, FNV1A_64_PRIME, MAX_DAM_LEDGER_RECORDS,
};

pub fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash: u64 = FNV1A_64_OFFSET_BASIS;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(FNV1A_64_PRIME);
    }
    hash
}

pub fn evaluate_dam_alert_level(
    seepage_flow_l_s: f64,
    min_b_value: f64,
    shear_crack_ratio: f64,
) -> Result<DamAlertLevel, DamLedgerError> {
    if !seepage_flow_l_s.is_finite()
        || seepage_flow_l_s < 0.0
        || !min_b_value.is_finite()
        || min_b_value <= 0.0
        || !shear_crack_ratio.is_finite()
        || !(0.0..=1.0).contains(&shear_crack_ratio)
    {
        return Err(DamLedgerError::InvalidMetric);
    }

    if seepage_flow_l_s >= 50.0 || min_b_value <= 0.70 || shear_crack_ratio >= 0.65 {
        return Ok(DamAlertLevel::EmergencyFloodAction);
    }
    if seepage_flow_l_s >= 20.0 || min_b_value <= 1.00 || shear_crack_ratio >= 0.45 {
        return Ok(DamAlertLevel::StructuralAlert);
    }
    if seepage_flow_l_s >= 5.0 || min_b_value <= 1.30 || shear_crack_ratio >= 0.25 {
        return Ok(DamAlertLevel::SeepageWatch);
    }
    Ok(DamAlertLevel::NormalInspection)
}

fn validate_record_metrics(record: &DamSafetyLedgerRecord) -> Result<(), DamLedgerError> {
    if record.zone_label_zh.trim().is_empty()
        || !record.reservoir_level_m.is_finite()
        || record.reservoir_level_m < 0.0
    {
        return Err(DamLedgerError::InvalidMetric);
    }
    let _ = evaluate_dam_alert_level(
        record.seepage_flow_l_s,
        record.min_b_value,
        record.shear_crack_ratio,
    )?;
    Ok(())
}

fn canonical_f64_bits(value: f64) -> u64 {
    let normalized = if value == 0.0 { 0.0 } else { value };
    normalized.to_bits()
}

fn feed_u32(buf: &mut Vec<u8>, value: u32) {
    buf.extend_from_slice(&value.to_le_bytes());
}

fn feed_u64(buf: &mut Vec<u8>, value: u64) {
    buf.extend_from_slice(&value.to_le_bytes());
}

fn feed_f64(buf: &mut Vec<u8>, value: f64) {
    buf.extend_from_slice(&canonical_f64_bits(value).to_le_bytes());
}

fn feed_str(buf: &mut Vec<u8>, text: &str) {
    let len = u64::try_from(text.len()).unwrap_or(u64::MAX);
    feed_u64(buf, len);
    buf.extend_from_slice(text.as_bytes());
}

fn compute_ledger_checksum(ledger: &DamSafetyLedgerModel) -> Result<u64, DamLedgerError> {
    if ledger.records.len() > MAX_DAM_LEDGER_RECORDS {
        return Err(DamLedgerError::CapacityExceeded);
    }
    if ledger.schema_version != DAM_SAFETY_LEDGER_SCHEMA_VERSION
        || ledger.station_code_zh.trim().is_empty()
    {
        return Err(DamLedgerError::InvalidMetric);
    }

    let mut payload = Vec::new();
    feed_str(&mut payload, DAM_SAFETY_LEDGER_EXTRA_KEY);
    feed_u32(&mut payload, ledger.schema_version);
    feed_str(&mut payload, &ledger.station_code_zh);
    let count = u64::try_from(ledger.records.len()).unwrap_or(u64::MAX);
    feed_u64(&mut payload, count);

    for (key_id, record) in &ledger.records {
        if *key_id != record.record_id {
            return Err(DamLedgerError::InvalidMetric);
        }
        validate_record_metrics(record)?;
        feed_u64(&mut payload, record.record_id);
        feed_u64(&mut payload, record.timestamp_epoch_s);
        feed_str(&mut payload, &record.zone_label_zh);
        feed_f64(&mut payload, record.reservoir_level_m);
        feed_f64(&mut payload, record.seepage_flow_l_s);
        feed_f64(&mut payload, record.min_b_value);
        feed_f64(&mut payload, record.shear_crack_ratio);
        payload.push(record.alert_level.code());
        payload.push(record.disposal_status.code());
        feed_str(&mut payload, &record.summary_zh);
    }

    Ok(fnv1a_64(&payload))
}

pub fn summarize_dam_ledger(ledger: &DamSafetyLedgerModel) -> DamSafetyLedgerSummary {
    let total_records = ledger.records.len();
    let mut unclosed_alerts: usize = 0;
    let mut peak_alert_level = DamAlertLevel::NormalInspection;
    let mut peak_seepage_flow_l_s: f64 = 0.0;
    let mut min_b_value_observed: Option<f64> = None;

    for record in ledger.records.values() {
        if record.alert_level != DamAlertLevel::NormalInspection
            && record.disposal_status != DamDisposalStatus::VerifiedClosed
        {
            unclosed_alerts = unclosed_alerts.saturating_add(1);
        }
        if record.alert_level > peak_alert_level {
            peak_alert_level = record.alert_level;
        }
        if record.seepage_flow_l_s.is_finite() && record.seepage_flow_l_s > peak_seepage_flow_l_s {
            peak_seepage_flow_l_s = record.seepage_flow_l_s;
        }
        if record.min_b_value.is_finite() {
            min_b_value_observed = Some(match min_b_value_observed {
                Some(current) => current.min(record.min_b_value),
                None => record.min_b_value,
            });
        }
    }

    DamSafetyLedgerSummary {
        total_records,
        unclosed_alerts,
        peak_alert_level,
        peak_seepage_flow_l_s,
        min_b_value_observed: min_b_value_observed.unwrap_or(0.0),
    }
}

pub fn seal_dam_ledger(ledger: &mut DamSafetyLedgerModel) -> Result<u64, DamLedgerError> {
    let checksum = compute_ledger_checksum(ledger)?;
    ledger.checksum_fnv1a_64 = checksum;
    Ok(checksum)
}

pub fn verify_dam_ledger(ledger: &DamSafetyLedgerModel) -> Result<(), DamLedgerError> {
    let expected = compute_ledger_checksum(ledger)?;
    if ledger.checksum_fnv1a_64 != expected {
        return Err(DamLedgerError::ChecksumMismatch);
    }
    Ok(())
}

impl DamSafetyLedgerModel {
    pub fn new(station_code_zh: impl Into<String>) -> Result<Self, DamLedgerError> {
        let mut model = Self {
            schema_version: DAM_SAFETY_LEDGER_SCHEMA_VERSION,
            station_code_zh: station_code_zh.into(),
            records: BTreeMap::new(),
            checksum_fnv1a_64: 0,
        };
        seal_dam_ledger(&mut model)?;
        Ok(model)
    }

    pub fn insert_record(&mut self, record: DamSafetyLedgerRecord) -> Result<u64, DamLedgerError> {
        if self.records.contains_key(&record.record_id) {
            return Err(DamLedgerError::DuplicateRecordId);
        }
        if self.records.len() >= MAX_DAM_LEDGER_RECORDS {
            return Err(DamLedgerError::CapacityExceeded);
        }
        validate_record_metrics(&record)?;
        self.records.insert(record.record_id, record);
        seal_dam_ledger(self)
    }

    pub fn update_disposal_status(
        &mut self,
        record_id: u64,
        disposal_status: DamDisposalStatus,
    ) -> Result<u64, DamLedgerError> {
        let record = self
            .records
            .get_mut(&record_id)
            .ok_or(DamLedgerError::RecordNotFound)?;
        record.disposal_status = disposal_status;
        seal_dam_ledger(self)
    }

    pub fn encode_extra_field(&self) -> Result<serde_json::Value, DamLedgerError> {
        verify_dam_ledger(self)?;
        serde_json::to_value(self).map_err(|_| DamLedgerError::InvalidMetric)
    }

    pub fn decode_extra_field(value: &serde_json::Value) -> Result<Self, DamLedgerError> {
        let model: Self =
            serde_json::from_value(value.clone()).map_err(|_| DamLedgerError::InvalidMetric)?;
        verify_dam_ledger(&model)?;
        Ok(model)
    }

    pub fn save_to_extra_fields(
        &self,
        extra_fields: &mut BTreeMap<String, serde_json::Value>,
    ) -> Result<(), DamLedgerError> {
        let encoded = self.encode_extra_field()?;
        extra_fields.insert(DAM_SAFETY_LEDGER_EXTRA_KEY.to_owned(), encoded);
        Ok(())
    }

    pub fn load_from_extra_fields(
        extra_fields: &BTreeMap<String, serde_json::Value>,
    ) -> Result<Option<Self>, DamLedgerError> {
        match extra_fields.get(DAM_SAFETY_LEDGER_EXTRA_KEY) {
            Some(value) => Self::decode_extra_field(value).map(Some),
            None => Ok(None),
        }
    }
}
