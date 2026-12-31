use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use thiserror::Error;

use crate::combustor_envelope_ledger_model::envelope::{
    evaluate_operating_point, fnv1a_64, validate_envelope_thresholds,
};

pub const COMBUSTOR_ENVELOPE_EXTRA_KEY: &str = "combustor_envelope_ledger_model_v1";
pub const COMBUSTOR_ENVELOPE_SCHEMA_VERSION: u32 = 1;
pub const MAX_ENVELOPE_LEDGER_RECORDS: usize = 128;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum ProtectionStandardProfile {
    Iso3977HeavyDutyTurbine,
    Api616PetrochemicalTurbine,
    AsmePtc22Commissioning,
    AeroCombustorTestRig,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum EnvelopeProtectionGrade {
    NominalSafeEnvelope,
    PrecursorWatch,
    LoadRunbackTuning,
    EmergencyTripProtection,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum FuelStagingActionStatus {
    MonitoringOnly,
    PilotSplitAdjusted,
    LoadRunbackExecuted,
    EmergencyTripVerified,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct CombustorEnvelopeThresholds {
    pub rumble_warn_kpa_rms: f64,
    pub humming_warn_kpa_rms: f64,
    pub screech_warn_kpa_rms: f64,
    pub runback_pressure_kpa_rms: f64,
    pub trip_pressure_kpa_rms: f64,
    pub rayleigh_precursor_limit: f64,
    pub lean_blowout_equiv_floor: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CombustorOperatingPointRecord {
    pub record_id: u64,
    pub operating_condition_zh: String,
    pub load_pct: f64,
    pub equivalence_ratio: f64,
    pub pilot_fuel_split_pct: f64,
    pub dominant_freq_hz: f64,
    pub dynamic_pressure_kpa_rms: f64,
    pub normalized_rayleigh_index: f64,
    pub lco_growth_rate_per_s: f64,
    pub action_status: FuelStagingActionStatus,
    pub operator_note_zh: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CombustorEnvelopeVerdict {
    pub record_id: u64,
    pub grade: EnvelopeProtectionGrade,
    pub recommended_pilot_delta_pct: f64,
    pub max_hold_seconds: u32,
    pub verdict_zh: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CombustorEnvelopeLedgerModel {
    pub schema_version: u32,
    pub campaign_code: String,
    pub standard: ProtectionStandardProfile,
    pub thresholds: CombustorEnvelopeThresholds,
    pub records: BTreeMap<u64, CombustorOperatingPointRecord>,
    pub checksum_fnv1a_64: u64,
}

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum CombustorEnvelopeError {
    #[error("燃烧室试车或运行批次编号不能为空")]
    EmptyCampaignCode,
    #[error("安全包线保护阈值非法或分级顺序倒置")]
    InvalidThresholdOrder,
    #[error("工况点压力脉动或瑞利观测指标非法")]
    InvalidOperatingPointMetric,
    #[error("工况包线台账记录数量超出上限（最多 128 条）")]
    RecordCapacityExceeded,
    #[error("工况包线台账校验和不匹配：期望 {expected:#018x}，实际 {actual:#018x}")]
    ChecksumMismatch { expected: u64, actual: u64 },
    #[error("工况包线台账编解码失败：{0}")]
    CodecFailed(String),
}

impl CombustorEnvelopeLedgerModel {
    pub fn validate(&self) -> Result<(), CombustorEnvelopeError> {
        if self.campaign_code.trim().is_empty() {
            return Err(CombustorEnvelopeError::EmptyCampaignCode);
        }
        validate_envelope_thresholds(&self.thresholds)?;
        if self.records.len() > MAX_ENVELOPE_LEDGER_RECORDS {
            return Err(CombustorEnvelopeError::RecordCapacityExceeded);
        }
        for rec in self.records.values() {
            let _ = evaluate_operating_point(rec, &self.thresholds)?;
        }
        Ok(())
    }

    pub fn recompute_checksum(&mut self) -> Result<u64, CombustorEnvelopeError> {
        self.checksum_fnv1a_64 = 0;
        let bytes = serde_json::to_vec(self)
            .map_err(|err| CombustorEnvelopeError::CodecFailed(err.to_string()))?;
        let digest = fnv1a_64(&bytes);
        self.checksum_fnv1a_64 = digest;
        Ok(digest)
    }

    pub fn verify_checksum(&self) -> Result<(), CombustorEnvelopeError> {
        let mut copy = self.clone();
        let expected = copy.checksum_fnv1a_64;
        let actual = copy.recompute_checksum()?;
        if expected != actual {
            return Err(CombustorEnvelopeError::ChecksumMismatch { expected, actual });
        }
        Ok(())
    }

    pub fn to_extra_field_json(&self) -> Result<String, CombustorEnvelopeError> {
        self.validate()?;
        serde_json::to_string(self)
            .map_err(|err| CombustorEnvelopeError::CodecFailed(err.to_string()))
    }

    pub fn from_extra_field_json(payload: &str) -> Result<Self, CombustorEnvelopeError> {
        let model: Self = serde_json::from_str(payload)
            .map_err(|err| CombustorEnvelopeError::CodecFailed(err.to_string()))?;
        model.validate()?;
        model.verify_checksum()?;
        Ok(model)
    }
}
