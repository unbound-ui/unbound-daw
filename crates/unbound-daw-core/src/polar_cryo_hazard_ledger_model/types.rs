use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use thiserror::Error;

pub const POLAR_HAZARD_EXTRA_KEY: &str = "polar_cryo_hazard_ledger_model_v1";
pub const POLAR_HAZARD_SCHEMA_VERSION: u32 = 1;
pub const MAX_CRYO_HAZARD_EVENTS: usize = 128;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum PolarMonitoringStandard {
    WmoGlobalCryosphereWatch,
    GtnPermafrostThawProtocol,
    ScarAntarcticCryoseismic,
    GaphazGlacierOutburstGuide,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum CryoEventCategory {
    BackgroundIceNoise,
    CrevasseIcequakeImpulse,
    GlacierFrontCalving,
    SubglacialConduitTremor,
    PermafrostThawSlumpAe,
    GlacialLakeOutburstPrecursor,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum PolarHazardSeverity {
    RoutineObservation,
    ThawAccelerationWatch,
    CalvingOutburstWarning,
    PolarEmergencyEvacuation,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum StationDispatchStatus {
    PendingFieldReview,
    ConfirmedHazardAlert,
    MitigationActive,
    DismissedWeatherArtifact,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct CryoHazardThresholds {
    pub icequake_sta_lta_min: f64,
    pub calving_duration_min_s: f64,
    pub calving_energy_log10_min: f64,
    pub tremor_flatness_max: f64,
    pub tremor_duration_min_s: f64,
    pub permafrost_ae_rate_per_min: f64,
    pub permafrost_thaw_temp_c: f64,
    pub min_snr_db: f64,
}

impl Default for CryoHazardThresholds {
    fn default() -> Self {
        Self {
            icequake_sta_lta_min: 3.5,
            calving_duration_min_s: 5.0,
            calving_energy_log10_min: 6.0,
            tremor_flatness_max: 0.35,
            tremor_duration_min_s: 30.0,
            permafrost_ae_rate_per_min: 12.0,
            permafrost_thaw_temp_c: -0.5,
            min_snr_db: 6.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CryoEventObservation {
    pub event_id: u64,
    pub station_label_zh: String,
    pub dominant_freq_hz: f64,
    pub duration_s: f64,
    pub sta_lta_peak: f64,
    pub spectral_flatness: f64,
    pub radiated_energy_log10_j: f64,
    pub permafrost_ae_rate_per_min: f64,
    pub active_layer_temp_c: f64,
    pub snr_db: f64,
    pub dispatch_status: StationDispatchStatus,
    pub observer_note_zh: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CryoHazardAssessment {
    pub event_id: u64,
    pub category: CryoEventCategory,
    pub severity: PolarHazardSeverity,
    pub response_window_min: u16,
    pub verdict_zh: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PolarCryoHazardLedgerModel {
    pub schema_version: u32,
    pub expedition_season_code: String,
    pub standard: PolarMonitoringStandard,
    pub thresholds: CryoHazardThresholds,
    pub events: BTreeMap<u64, CryoEventObservation>,
    pub checksum_fnv1a_64: u64,
}

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum PolarHazardLedgerError {
    #[error("极地观测季次编号不能为空")]
    EmptySeasonCode,
    #[error("极地灾害预警阈值参数非法")]
    InvalidThreshold,
    #[error("冰冻圈事件观测指标包含非有限数值或越界参数")]
    InvalidObservationMetric,
    #[error("极地灾害预警台账记录超出上限（最多 128 条）")]
    EventCapacityExceeded,
    #[error("极地灾害台账校验和不匹配：期望 {expected:#018x}，实际 {actual:#018x}")]
    ChecksumMismatch { expected: u64, actual: u64 },
    #[error("极地灾害台账编解码失败：{0}")]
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

impl PolarCryoHazardLedgerModel {
    pub fn validate(&self) -> Result<(), PolarHazardLedgerError> {
        if self.expedition_season_code.trim().is_empty() {
            return Err(PolarHazardLedgerError::EmptySeasonCode);
        }
        crate::polar_cryo_hazard_ledger_model::classifier::validate_cryo_thresholds(
            &self.thresholds,
        )?;
        if self.events.len() > MAX_CRYO_HAZARD_EVENTS {
            return Err(PolarHazardLedgerError::EventCapacityExceeded);
        }
        for obs in self.events.values() {
            crate::polar_cryo_hazard_ledger_model::classifier::validate_observation_metrics(obs)?;
        }
        Ok(())
    }

    pub fn upsert_event(
        &mut self,
        obs: CryoEventObservation,
    ) -> Result<(), PolarHazardLedgerError> {
        crate::polar_cryo_hazard_ledger_model::classifier::validate_observation_metrics(&obs)?;
        if !self.events.contains_key(&obs.event_id) && self.events.len() >= MAX_CRYO_HAZARD_EVENTS {
            return Err(PolarHazardLedgerError::EventCapacityExceeded);
        }
        self.events.insert(obs.event_id, obs);
        let _ = self.recompute_checksum()?;
        Ok(())
    }

    pub fn update_dispatch_status(
        &mut self,
        event_id: u64,
        status: StationDispatchStatus,
        observer_note_zh: String,
    ) -> Result<bool, PolarHazardLedgerError> {
        let Some(entry) = self.events.get_mut(&event_id) else {
            return Ok(false);
        };
        entry.dispatch_status = status;
        entry.observer_note_zh = observer_note_zh;
        let _ = self.recompute_checksum()?;
        Ok(true)
    }

    pub fn recompute_checksum(&mut self) -> Result<u64, PolarHazardLedgerError> {
        self.checksum_fnv1a_64 = 0;
        let bytes = serde_json::to_vec(self)
            .map_err(|err| PolarHazardLedgerError::CodecFailed(err.to_string()))?;
        let digest = fnv1a_64(&bytes);
        self.checksum_fnv1a_64 = digest;
        Ok(digest)
    }

    pub fn verify_checksum(&self) -> Result<(), PolarHazardLedgerError> {
        let mut copy = self.clone();
        let expected = copy.checksum_fnv1a_64;
        let actual = copy.recompute_checksum()?;
        if expected != actual {
            return Err(PolarHazardLedgerError::ChecksumMismatch { expected, actual });
        }
        Ok(())
    }

    pub fn to_extra_field_json(&self) -> Result<String, PolarHazardLedgerError> {
        self.validate()?;
        serde_json::to_string(self)
            .map_err(|err| PolarHazardLedgerError::CodecFailed(err.to_string()))
    }

    pub fn from_extra_field_json(payload: &str) -> Result<Self, PolarHazardLedgerError> {
        let model: Self = serde_json::from_str(payload)
            .map_err(|err| PolarHazardLedgerError::CodecFailed(err.to_string()))?;
        model.validate()?;
        model.verify_checksum()?;
        Ok(model)
    }
}
