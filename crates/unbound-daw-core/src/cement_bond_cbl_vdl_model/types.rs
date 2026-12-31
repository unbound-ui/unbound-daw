use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use thiserror::Error;

pub const CEMENT_BOND_EXTRA_KEY: &str = "cement_bond_cbl_vdl_model_v1";
pub const CEMENT_BOND_SCHEMA_VERSION: u32 = 1;
pub const MAX_CEMENT_INTERVALS: usize = 256;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum CementEvaluationStandard {
    Syt6592ChinaCementBond,
    ApiTr10Tr1WellIntegrity,
    Iso10426GeothermalWell,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum CementBondGrade {
    ExcellentIsolation,
    GoodAcceptable,
    ModerateMicroannulus,
    PoorChannelingReject,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum WellAcceptanceSignoff {
    PendingReview,
    AcceptedForPerforation,
    SqueezeCementRequired,
    RelogUnderPressure,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct CblCalibrationSpec {
    pub casing_outer_diameter_mm: f64,
    pub casing_wall_thickness_mm: f64,
    pub receiver_spacing_m: f64,
    pub free_pipe_amplitude_mv: f64,
    pub full_bond_attenuation_db_m: f64,
    pub excellent_bond_index_min: f64,
    pub good_bond_index_min: f64,
    pub moderate_bond_index_min: f64,
    pub min_vdl_formation_arrival_ratio: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CementIntervalRecord {
    pub interval_id: u64,
    pub zone_label_zh: String,
    pub top_depth_m: f64,
    pub bottom_depth_m: f64,
    pub mean_cbl_amplitude_mv: f64,
    pub vdl_casing_wave_ratio: f64,
    pub vdl_formation_arrival_ratio: f64,
    pub transit_time_us: f64,
    pub signoff: WellAcceptanceSignoff,
    pub engineer_note_zh: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CementBondEvaluation {
    pub interval_id: u64,
    pub interval_length_m: f64,
    pub attenuation_db_m: f64,
    pub bond_index: f64,
    pub first_interface_good: bool,
    pub second_interface_good: bool,
    pub grade: CementBondGrade,
    pub verdict_zh: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CementBondCblVdlModel {
    pub schema_version: u32,
    pub well_completion_code: String,
    pub standard: CementEvaluationStandard,
    pub calibration: CblCalibrationSpec,
    pub intervals: BTreeMap<u64, CementIntervalRecord>,
    pub checksum_fnv1a_64: u64,
}

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum CementBondError {
    #[error("完井固井验收编号不能为空")]
    EmptyCompletionCode,
    #[error("自由套管标定幅值、源距或分级胶结指数门限非法")]
    InvalidCalibrationSpec,
    #[error("固井井段起止深度、首波幅值或变密度波列比值非法")]
    InvalidIntervalRecord,
    #[error("固井评价井段数量超出上限（最多 256 段）")]
    IntervalCapacityExceeded,
    #[error("固井质量台账校验和不匹配：期望 {expected:#018x}，实际 {actual:#018x}")]
    ChecksumMismatch { expected: u64, actual: u64 },
    #[error("固井质量台账编解码失败：{0}")]
    CodecFailed(String),
}
