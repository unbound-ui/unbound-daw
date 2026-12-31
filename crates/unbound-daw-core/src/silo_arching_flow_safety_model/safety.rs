use std::collections::BTreeMap;

use super::types::{
    ArchingRiskGrade, MAX_ARCHING_LEDGER_RECORDS, SILO_ARCHING_MODEL_EXTRA_KEY,
    SILO_ARCHING_MODEL_SCHEMA_VERSION, SiloArchingError, SiloArchingFlowSafetyModel,
    SiloArchingThresholds, SiloArchingVerdict, SiloMitigationStatus, SiloWallMicroseismicRecord,
};

pub fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    hash
}

pub fn evaluate_wall_arching_risk(
    rec: &SiloWallMicroseismicRecord,
    thresholds: &SiloArchingThresholds,
) -> Result<SiloArchingVerdict, SiloArchingError> {
    thresholds.validate()?;
    rec.validate()?;
    let b_dropped = rec.microseismic_b_value <= thresholds.b_value_drop_threshold;
    let cake_risk = rec.grain_moisture_pct >= thresholds.moisture_cake_risk_pct;
    let (grade, max_discharge_hold_min, verdict_zh) = if rec.wall_pressure_asymmetry_ratio
        >= thresholds.asymmetry_halt_ratio
        || (rec.stick_slip_rate_per_min >= thresholds.stick_slip_halt_per_min && b_dropped)
    {
        (
            ArchingRiskGrade::EmergencyHaltDischarge,
            5,
            String::from("检出高风险结拱偏心侧压与微震能量集中，立即停卸并组织安全疏通"),
        )
    } else if rec.wall_pressure_asymmetry_ratio >= thresholds.asymmetry_warn_ratio
        || rec.stick_slip_rate_per_min >= thresholds.stick_slip_halt_per_min
    {
        (
            ArchingRiskGrade::ArchingWarning,
            30,
            String::from("疑似出现仓壁结拱或鼠洞前兆，建议切换对称卸料并复核侧壁压力"),
        )
    } else if rec.stick_slip_rate_per_min >= thresholds.stick_slip_watch_per_min
        || (cake_risk && b_dropped)
    {
        (
            ArchingRiskGrade::CohesionWatch,
            120,
            String::from("散料结露黏聚风险上升，保持加密微震监测并评估通风调湿"),
        )
    } else {
        (
            ArchingRiskGrade::FlowNominal,
            720,
            String::from("仓壁微震与散料流动状态平稳，维持常规监控"),
        )
    };
    Ok(SiloArchingVerdict {
        record_id: rec.record_id,
        grade,
        max_discharge_hold_min,
        verdict_zh,
    })
}

fn push_len_prefixed_str(buf: &mut Vec<u8>, text: &str) {
    let bytes = text.as_bytes();
    buf.extend_from_slice(&(bytes.len() as u64).to_le_bytes());
    buf.extend_from_slice(bytes);
}

fn push_f64_canonical(buf: &mut Vec<u8>, value: f64) {
    let normalized = if value == 0.0 { 0.0_f64 } else { value };
    buf.extend_from_slice(&normalized.to_bits().to_le_bytes());
}

impl SiloArchingFlowSafetyModel {
    pub fn new(
        depot_code: impl Into<String>,
        thresholds: SiloArchingThresholds,
    ) -> Result<Self, SiloArchingError> {
        let depot_code = depot_code.into();
        if depot_code.trim().is_empty() {
            return Err(SiloArchingError::EmptyDepotCode);
        }
        thresholds.validate()?;
        let mut model = Self {
            schema_version: SILO_ARCHING_MODEL_SCHEMA_VERSION,
            depot_code,
            thresholds,
            records: BTreeMap::new(),
            checksum_fnv1a_64: 0,
        };
        model.recompute_checksum();
        Ok(model)
    }

    pub fn compute_checksum(&self) -> u64 {
        let mut buf = Vec::new();
        buf.extend_from_slice(&self.schema_version.to_le_bytes());
        push_len_prefixed_str(&mut buf, &self.depot_code);
        push_f64_canonical(&mut buf, self.thresholds.stick_slip_watch_per_min);
        push_f64_canonical(&mut buf, self.thresholds.stick_slip_halt_per_min);
        push_f64_canonical(&mut buf, self.thresholds.asymmetry_warn_ratio);
        push_f64_canonical(&mut buf, self.thresholds.asymmetry_halt_ratio);
        push_f64_canonical(&mut buf, self.thresholds.moisture_cake_risk_pct);
        push_f64_canonical(&mut buf, self.thresholds.b_value_drop_threshold);
        buf.extend_from_slice(&(self.records.len() as u64).to_le_bytes());
        for (key, rec) in &self.records {
            buf.extend_from_slice(&key.to_le_bytes());
            buf.extend_from_slice(&rec.record_id.to_le_bytes());
            push_len_prefixed_str(&mut buf, &rec.silo_zone_zh);
            buf.push(rec.flow_phase.tag_byte());
            push_f64_canonical(&mut buf, rec.stick_slip_rate_per_min);
            push_f64_canonical(&mut buf, rec.wall_pressure_asymmetry_ratio);
            push_f64_canonical(&mut buf, rec.grain_moisture_pct);
            push_f64_canonical(&mut buf, rec.microseismic_b_value);
            push_f64_canonical(&mut buf, rec.peak_wall_accel_g);
            buf.push(rec.status.tag_byte());
            push_len_prefixed_str(&mut buf, &rec.keeper_note_zh);
        }
        fnv1a_64(&buf)
    }

    pub fn recompute_checksum(&mut self) -> u64 {
        let sum = self.compute_checksum();
        self.checksum_fnv1a_64 = sum;
        sum
    }

    pub fn verify_checksum(&self) -> Result<(), SiloArchingError> {
        let actual = self.compute_checksum();
        if actual != self.checksum_fnv1a_64 {
            return Err(SiloArchingError::ChecksumMismatch {
                expected: self.checksum_fnv1a_64,
                actual,
            });
        }
        Ok(())
    }

    pub fn upsert_record(
        &mut self,
        record: SiloWallMicroseismicRecord,
    ) -> Result<SiloArchingVerdict, SiloArchingError> {
        let verdict = evaluate_wall_arching_risk(&record, &self.thresholds)?;
        if !self.records.contains_key(&record.record_id)
            && self.records.len() >= MAX_ARCHING_LEDGER_RECORDS
        {
            return Err(SiloArchingError::RecordCapacityExceeded);
        }
        self.records.insert(record.record_id, record);
        self.recompute_checksum();
        Ok(verdict)
    }

    pub fn update_mitigation_status(
        &mut self,
        record_id: u64,
        status: SiloMitigationStatus,
        keeper_note_zh: impl Into<String>,
    ) -> Result<bool, SiloArchingError> {
        let Some(rec) = self.records.get_mut(&record_id) else {
            return Ok(false);
        };
        rec.status = status;
        rec.keeper_note_zh = keeper_note_zh.into();
        self.recompute_checksum();
        Ok(true)
    }

    pub fn evaluate_all(&self) -> Result<BTreeMap<u64, SiloArchingVerdict>, SiloArchingError> {
        self.thresholds.validate()?;
        let mut verdicts = BTreeMap::new();
        for (id, rec) in &self.records {
            let verdict = evaluate_wall_arching_risk(rec, &self.thresholds)?;
            verdicts.insert(*id, verdict);
        }
        Ok(verdicts)
    }

    pub fn highest_risk_grade(&self) -> Result<ArchingRiskGrade, SiloArchingError> {
        self.thresholds.validate()?;
        let mut highest = ArchingRiskGrade::FlowNominal;
        for rec in self.records.values() {
            let verdict = evaluate_wall_arching_risk(rec, &self.thresholds)?;
            if verdict.grade > highest {
                highest = verdict.grade;
            }
        }
        Ok(highest)
    }

    pub fn to_json_string(&self) -> Result<String, SiloArchingError> {
        if self.depot_code.trim().is_empty() {
            return Err(SiloArchingError::EmptyDepotCode);
        }
        self.thresholds.validate()?;
        if self.records.len() > MAX_ARCHING_LEDGER_RECORDS {
            return Err(SiloArchingError::RecordCapacityExceeded);
        }
        for rec in self.records.values() {
            rec.validate()?;
        }
        self.verify_checksum()?;
        serde_json::to_string(self).map_err(|err| SiloArchingError::CodecFailed(err.to_string()))
    }

    pub fn from_json_str(raw: &str) -> Result<Self, SiloArchingError> {
        let model: Self = serde_json::from_str(raw)
            .map_err(|err| SiloArchingError::CodecFailed(err.to_string()))?;
        if model.schema_version != SILO_ARCHING_MODEL_SCHEMA_VERSION {
            return Err(SiloArchingError::CodecFailed(format!(
                "不支持的台账数据结构版本：{}",
                model.schema_version
            )));
        }
        if model.depot_code.trim().is_empty() {
            return Err(SiloArchingError::EmptyDepotCode);
        }
        model.thresholds.validate()?;
        if model.records.len() > MAX_ARCHING_LEDGER_RECORDS {
            return Err(SiloArchingError::RecordCapacityExceeded);
        }
        for (key, rec) in &model.records {
            if *key != rec.record_id {
                return Err(SiloArchingError::CodecFailed(String::from(
                    "台账索引键与记录编号不一致",
                )));
            }
            rec.validate()?;
        }
        model.verify_checksum()?;
        Ok(model)
    }

    pub fn save_to_extra_fields(
        &self,
        extra_fields: &mut BTreeMap<String, serde_json::Value>,
    ) -> Result<(), SiloArchingError> {
        let encoded = self.to_json_string()?;
        let value: serde_json::Value = serde_json::from_str(&encoded)
            .map_err(|err| SiloArchingError::CodecFailed(err.to_string()))?;
        extra_fields.insert(String::from(SILO_ARCHING_MODEL_EXTRA_KEY), value);
        Ok(())
    }

    pub fn load_from_extra_fields(
        extra_fields: &BTreeMap<String, serde_json::Value>,
    ) -> Result<Option<Self>, SiloArchingError> {
        let Some(value) = extra_fields.get(SILO_ARCHING_MODEL_EXTRA_KEY) else {
            return Ok(None);
        };
        let raw = serde_json::to_string(value)
            .map_err(|err| SiloArchingError::CodecFailed(err.to_string()))?;
        Self::from_json_str(&raw).map(Some)
    }
}
