use std::collections::BTreeMap;

use super::{
    ErosionStage, ICE_THROW_MODERATE_WIND_THRESHOLD_MS, IcingDiagnosisEntry, IcingSeverity,
    ScadaIcingError, WINDBLADE_SCADA_ICING_EXTRA_FIELD_KEY, WINDBLADE_SCADA_SCHEMA_VERSION,
    fnv1a_64_ledger,
};

#[derive(Clone, Debug, PartialEq)]
pub struct WindbladeScadaLedger {
    pub schema_version: u32,
    pub turbine_id: String,
    pub entries: BTreeMap<u64, IcingDiagnosisEntry>,
    pub checksum_fnv1a64: u64,
}

impl WindbladeScadaLedger {
    pub fn new(turbine_id: impl Into<String>) -> Self {
        let mut ledger = Self {
            schema_version: WINDBLADE_SCADA_SCHEMA_VERSION,
            turbine_id: turbine_id.into(),
            entries: BTreeMap::new(),
            checksum_fnv1a64: 0,
        };
        ledger.recompute_checksum();
        ledger
    }

    pub fn record_entry(&mut self, entry: IcingDiagnosisEntry) {
        self.entries.insert(entry.entry_id, entry);
        self.recompute_checksum();
    }

    pub fn recompute_checksum(&mut self) -> u64 {
        let mut buf = Vec::new();
        buf.extend_from_slice(&self.schema_version.to_le_bytes());
        buf.extend_from_slice(self.turbine_id.as_bytes());
        for (id, e) in &self.entries {
            buf.extend_from_slice(&id.to_le_bytes());
            buf.extend_from_slice(&e.power_deficit_ratio.to_bits().to_le_bytes());
            buf.extend_from_slice(&e.acoustic_icing_index.to_bits().to_le_bytes());
            buf.extend_from_slice(&e.acoustic_erosion_index.to_bits().to_le_bytes());
        }
        let sum = fnv1a_64_ledger(&buf);
        self.checksum_fnv1a64 = sum;
        sum
    }

    pub fn verify_checksum(&self) -> Result<(), ScadaIcingError> {
        let mut probe = self.clone();
        let actual = probe.recompute_checksum();
        if actual != self.checksum_fnv1a64 {
            return Err(ScadaIcingError::ChecksumMismatch {
                expected: self.checksum_fnv1a64,
                actual,
            });
        }
        Ok(())
    }

    pub fn insert_to_extra_fields(&self, extra_fields: &mut BTreeMap<String, String>) {
        let serialized = format!(
            "v={};id={};entries={};sum={:016x}",
            self.schema_version,
            self.turbine_id,
            self.entries.len(),
            self.checksum_fnv1a64
        );
        extra_fields.insert(
            WINDBLADE_SCADA_ICING_EXTRA_FIELD_KEY.to_string(),
            serialized,
        );
    }

    pub fn attempt_unlock_ice_throw_gate(
        &mut self,
        entry_id: u64,
        wind_speed_ms: f64,
    ) -> Result<bool, ScadaIcingError> {
        if !wind_speed_ms.is_finite() || wind_speed_ms < 0.0 {
            return Err(ScadaIcingError::InvalidWindSpeed);
        }
        let Some(entry) = self.entries.get_mut(&entry_id) else {
            return Ok(false);
        };
        let high_risk = matches!(entry.icing_severity, IcingSeverity::SevereShutdown)
            || (matches!(entry.icing_severity, IcingSeverity::ModerateGlaze)
                && wind_speed_ms >= ICE_THROW_MODERATE_WIND_THRESHOLD_MS);
        if high_risk {
            return Err(ScadaIcingError::IceThrowZoneViolation);
        }
        entry.ice_throw_gate_locked = false;
        self.recompute_checksum();
        Ok(true)
    }

    pub fn max_icing_severity(&self) -> IcingSeverity {
        match self
            .entries
            .values()
            .map(|entry| entry.icing_severity)
            .max()
        {
            Some(severity) => severity,
            None => IcingSeverity::Clear,
        }
    }

    pub fn max_erosion_stage(&self) -> ErosionStage {
        match self.entries.values().map(|entry| entry.erosion_stage).max() {
            Some(stage) => stage,
            None => ErosionStage::Nominal,
        }
    }

    pub fn locked_gate_count(&self) -> usize {
        self.entries
            .values()
            .filter(|entry| entry.ice_throw_gate_locked)
            .count()
    }

    pub fn severity_counts(&self) -> BTreeMap<IcingSeverity, usize> {
        let mut counts = BTreeMap::new();
        for entry in self.entries.values() {
            *counts.entry(entry.icing_severity).or_insert(0) += 1;
        }
        counts
    }

    pub fn summary_zh(&self) -> String {
        let max_icing = self.max_icing_severity().label_zh();
        let max_erosion = self.max_erosion_stage().label_zh();
        format!(
            "风机 {} 台账共 {} 条记录，最高结冰等级：{}，最高前缘侵蚀：{}，锁定门控数：{}",
            self.turbine_id,
            self.entries.len(),
            max_icing,
            max_erosion,
            self.locked_gate_count()
        )
    }
}
