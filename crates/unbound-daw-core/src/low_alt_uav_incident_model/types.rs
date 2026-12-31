use crate::low_alt_uav_incident_model::policy::{
    evaluate_uav_incident_threat, validate_threat_thresholds,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use thiserror::Error;

pub const UAV_INCIDENT_EXTRA_KEY: &str = "low_alt_uav_incident_model_v1";
pub const UAV_INCIDENT_SCHEMA_VERSION: u32 = 1;
pub const MAX_UAV_INCIDENTS: usize = 128;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum AirspaceZonePolicy {
    CoreNoFlyZone,
    AirportApproachBuffer,
    SubstationCriticalPerimeter,
    GeneralWatchZone,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum UavThreatLevel {
    RoutineWatch,
    SuspiciousReview,
    TrackedAlert,
    CriticalCountermeasure,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum IncidentDispositionStatus {
    PendingTriage,
    OpticsCrossChecked,
    ResponseDispatched,
    DismissedNonUav,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct UavThreatThresholds {
    pub min_harmonic_count: u8,
    pub min_comb_snr_db: f64,
    pub min_track_persistence_s: f64,
    pub alert_range_m: f64,
    pub critical_range_m: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UavAcousticIncidentRecord {
    pub incident_id: u64,
    pub sector_label_zh: String,
    pub matched_profile_zh: String,
    pub fundamental_bpf_hz: f64,
    pub matched_harmonics: u8,
    pub comb_snr_db: f64,
    pub doa_azimuth_deg: f64,
    pub estimated_range_m: f64,
    pub track_persistence_s: f64,
    pub disposition: IncidentDispositionStatus,
    pub operator_note_zh: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UavThreatAssessment {
    pub incident_id: u64,
    pub threat_level: UavThreatLevel,
    pub response_sla_seconds: u16,
    pub verdict_zh: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LowAltUavIncidentModel {
    pub schema_version: u32,
    pub duty_shift_code: String,
    pub policy: AirspaceZonePolicy,
    pub thresholds: UavThreatThresholds,
    pub incidents: BTreeMap<u64, UavAcousticIncidentRecord>,
    pub checksum_fnv1a_64: u64,
}

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum UavIncidentModelError {
    #[error("低空安防值班批次编号不能为空")]
    EmptyDutyShiftCode,
    #[error("威胁分级门限非法或警戒半径顺序倒置")]
    InvalidThreatThreshold,
    #[error("无人机声学事件指标包含非有限数值或越界参数")]
    InvalidIncidentMetric,
    #[error("低空安防事件台账超出上限（最多 128 条）")]
    IncidentCapacityExceeded,
    #[error("低空安防事件台账校验和不匹配：期望 {expected:#018x}，实际 {actual:#018x}")]
    ChecksumMismatch { expected: u64, actual: u64 },
    #[error("低空安防事件台账编解码失败：{0}")]
    CodecFailed(String),
}

pub fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    hash
}

impl LowAltUavIncidentModel {
    pub fn default_duty_shift() -> Self {
        Self {
            schema_version: UAV_INCIDENT_SCHEMA_VERSION,
            duty_shift_code: String::from("低空安防白班一号批次"),
            policy: AirspaceZonePolicy::CoreNoFlyZone,
            thresholds: UavThreatThresholds {
                min_harmonic_count: 3,
                min_comb_snr_db: 10.0,
                min_track_persistence_s: 2.0,
                alert_range_m: 300.0,
                critical_range_m: 120.0,
            },
            incidents: BTreeMap::new(),
            checksum_fnv1a_64: 0,
        }
    }

    pub fn validate(&self) -> Result<(), UavIncidentModelError> {
        if self.duty_shift_code.trim().is_empty() {
            return Err(UavIncidentModelError::EmptyDutyShiftCode);
        }
        if self.incidents.len() > MAX_UAV_INCIDENTS {
            return Err(UavIncidentModelError::IncidentCapacityExceeded);
        }
        validate_threat_thresholds(&self.thresholds)?;
        for record in self.incidents.values() {
            let _ = evaluate_uav_incident_threat(record, self.policy, &self.thresholds)?;
        }
        Ok(())
    }

    pub fn recompute_checksum(&mut self) -> Result<u64, UavIncidentModelError> {
        self.checksum_fnv1a_64 = 0;
        let bytes = serde_json::to_vec(self)
            .map_err(|err| UavIncidentModelError::CodecFailed(err.to_string()))?;
        let digest = fnv1a_64(&bytes);
        self.checksum_fnv1a_64 = digest;
        Ok(digest)
    }

    pub fn verify_checksum(&self) -> Result<(), UavIncidentModelError> {
        let mut copy = self.clone();
        let expected = copy.checksum_fnv1a_64;
        let actual = copy.recompute_checksum()?;
        if expected != actual {
            return Err(UavIncidentModelError::ChecksumMismatch { expected, actual });
        }
        Ok(())
    }

    pub fn to_extra_field_json(&self) -> Result<String, UavIncidentModelError> {
        self.validate()?;
        serde_json::to_string(self)
            .map_err(|err| UavIncidentModelError::CodecFailed(err.to_string()))
    }

    pub fn from_extra_field_json(payload: &str) -> Result<Self, UavIncidentModelError> {
        let model: Self = serde_json::from_str(payload)
            .map_err(|err| UavIncidentModelError::CodecFailed(err.to_string()))?;
        model.validate()?;
        model.verify_checksum()?;
        Ok(model)
    }

    pub fn record_incident(
        &mut self,
        record: UavAcousticIncidentRecord,
    ) -> Result<UavThreatAssessment, UavIncidentModelError> {
        if !self.incidents.contains_key(&record.incident_id)
            && self.incidents.len() >= MAX_UAV_INCIDENTS
        {
            return Err(UavIncidentModelError::IncidentCapacityExceeded);
        }
        let assessment = evaluate_uav_incident_threat(&record, self.policy, &self.thresholds)?;
        self.incidents.insert(record.incident_id, record);
        Ok(assessment)
    }

    pub fn update_disposition(
        &mut self,
        incident_id: u64,
        disposition: IncidentDispositionStatus,
        operator_note_zh: String,
    ) -> bool {
        if let Some(record) = self.incidents.get_mut(&incident_id) {
            record.disposition = disposition;
            record.operator_note_zh = operator_note_zh;
            return true;
        }
        false
    }
}
