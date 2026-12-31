use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use thiserror::Error;

pub const SILO_ARCHING_MODEL_EXTRA_KEY: &str = "silo_arching_flow_safety_model_v1";
pub const SILO_ARCHING_MODEL_SCHEMA_VERSION: u32 = 1;
pub const MAX_ARCHING_LEDGER_RECORDS: usize = 128;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum SiloFlowPhase {
    StaticStorage,
    GrainLoading,
    FunnelDischarge,
    MassFlowDischarge,
}

impl SiloFlowPhase {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::StaticStorage => "静置储粮",
            Self::GrainLoading => "入仓装粮",
            Self::FunnelDischarge => "漏斗流卸料",
            Self::MassFlowDischarge => "整体流卸料",
        }
    }

    pub(crate) fn tag_byte(self) -> u8 {
        match self {
            Self::StaticStorage => 0,
            Self::GrainLoading => 1,
            Self::FunnelDischarge => 2,
            Self::MassFlowDischarge => 3,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum ArchingRiskGrade {
    FlowNominal,
    CohesionWatch,
    ArchingWarning,
    EmergencyHaltDischarge,
}

impl ArchingRiskGrade {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::FlowNominal => "流动畅通",
            Self::CohesionWatch => "结露关注",
            Self::ArchingWarning => "结拱预警",
            Self::EmergencyHaltDischarge => "停卸疏通",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum SiloMitigationStatus {
    MonitoringOnly,
    AerationActivated,
    DischargePaused,
    ArchClearedVerified,
}

impl SiloMitigationStatus {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::MonitoringOnly => "常规监测",
            Self::AerationActivated => "已启通风调湿",
            Self::DischargePaused => "已暂停卸料",
            Self::ArchClearedVerified => "已疏通复核",
        }
    }

    pub(crate) fn tag_byte(self) -> u8 {
        match self {
            Self::MonitoringOnly => 0,
            Self::AerationActivated => 1,
            Self::DischargePaused => 2,
            Self::ArchClearedVerified => 3,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SiloArchingThresholds {
    pub stick_slip_watch_per_min: f64,
    pub stick_slip_halt_per_min: f64,
    pub asymmetry_warn_ratio: f64,
    pub asymmetry_halt_ratio: f64,
    pub moisture_cake_risk_pct: f64,
    pub b_value_drop_threshold: f64,
}

impl SiloArchingThresholds {
    pub fn validate(&self) -> Result<(), SiloArchingError> {
        if !self.stick_slip_watch_per_min.is_finite()
            || !self.stick_slip_halt_per_min.is_finite()
            || self.stick_slip_watch_per_min <= 0.0
            || self.stick_slip_halt_per_min <= self.stick_slip_watch_per_min
            || !self.asymmetry_warn_ratio.is_finite()
            || !self.asymmetry_halt_ratio.is_finite()
            || self.asymmetry_warn_ratio <= 0.0
            || self.asymmetry_halt_ratio <= self.asymmetry_warn_ratio
            || !self.moisture_cake_risk_pct.is_finite()
            || !(10.0..=30.0).contains(&self.moisture_cake_risk_pct)
            || !self.b_value_drop_threshold.is_finite()
            || !(0.2..=2.0).contains(&self.b_value_drop_threshold)
        {
            return Err(SiloArchingError::InvalidThresholdOrder);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SiloWallMicroseismicRecord {
    pub record_id: u64,
    pub silo_zone_zh: String,
    pub flow_phase: SiloFlowPhase,
    pub stick_slip_rate_per_min: f64,
    pub wall_pressure_asymmetry_ratio: f64,
    pub grain_moisture_pct: f64,
    pub microseismic_b_value: f64,
    pub peak_wall_accel_g: f64,
    pub status: SiloMitigationStatus,
    pub keeper_note_zh: String,
}

impl SiloWallMicroseismicRecord {
    pub fn validate(&self) -> Result<(), SiloArchingError> {
        if !self.stick_slip_rate_per_min.is_finite()
            || self.stick_slip_rate_per_min < 0.0
            || !self.wall_pressure_asymmetry_ratio.is_finite()
            || self.wall_pressure_asymmetry_ratio < 0.0
            || !self.grain_moisture_pct.is_finite()
            || !(5.0..=35.0).contains(&self.grain_moisture_pct)
            || !self.microseismic_b_value.is_finite()
            || self.microseismic_b_value <= 0.0
            || !self.peak_wall_accel_g.is_finite()
            || self.peak_wall_accel_g < 0.0
        {
            return Err(SiloArchingError::InvalidMicroseismicMetric);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SiloArchingVerdict {
    pub record_id: u64,
    pub grade: ArchingRiskGrade,
    pub max_discharge_hold_min: u16,
    pub verdict_zh: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SiloArchingFlowSafetyModel {
    pub schema_version: u32,
    pub depot_code: String,
    pub thresholds: SiloArchingThresholds,
    pub records: BTreeMap<u64, SiloWallMicroseismicRecord>,
    pub checksum_fnv1a_64: u64,
}

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum SiloArchingError {
    #[error("粮库编号不能为空")]
    EmptyDepotCode,
    #[error("结拱预警阈值非法或分级顺序倒置")]
    InvalidThresholdOrder,
    #[error("仓壁微震或偏心侧压观测指标非法")]
    InvalidMicroseismicMetric,
    #[error("仓壁安全台账记录超出上限（最多 128 条）")]
    RecordCapacityExceeded,
    #[error("仓壁安全台账校验和不匹配：期望 {expected:#018x}，实际 {actual:#018x}")]
    ChecksumMismatch { expected: u64, actual: u64 },
    #[error("仓壁安全台账编解码失败：{0}")]
    CodecFailed(String),
}
