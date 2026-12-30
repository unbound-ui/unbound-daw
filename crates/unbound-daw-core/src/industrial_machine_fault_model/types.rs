use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use thiserror::Error;

pub const INDUSTRIAL_FAULT_MODEL_EXTRA_KEY: &str = "industrial_machine_fault_model_v1";
pub const INDUSTRIAL_FAULT_SCHEMA_VERSION: u32 = 1;
pub const MAX_MACHINE_ASSETS: usize = 64;
pub const MAX_SPECTRUM_PEAKS: usize = 256;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum MachineClass {
    NuclearMainPump,
    SteamTurbine,
    WindGearbox,
    CncSpindle,
    CentrifugalCompressor,
    SemiconductorDryPump,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum BearingFaultKind {
    OuterRaceBpfo,
    InnerRaceBpfi,
    BallSpinBsf,
    CageTrainFtf,
    GearMeshGmf,
    ShaftUnbalance1x,
    ShaftMisalignment2x,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct BearingGeometrySpec {
    pub rolling_element_count: u32,
    pub ball_diameter_mm: f64,
    pub pitch_diameter_mm: f64,
    pub contact_angle_deg: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct FaultFrequencySet {
    pub shaft_hz: f64,
    pub bpfo_hz: f64,
    pub bpfi_hz: f64,
    pub bsf_hz: f64,
    pub ftf_hz: f64,
    pub gmf_hz: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MachineAssetSpec {
    pub asset_id: String,
    pub display_name: String,
    pub machine_class: MachineClass,
    pub rated_rpm: f64,
    pub bearing: BearingGeometrySpec,
    pub gear_tooth_count: Option<u32>,
    pub harmonic_tolerance_pct: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct DetectedSpectralPeak {
    pub frequency_hz: f64,
    pub amplitude_dbfs: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FaultPeakMatch {
    pub asset_id: String,
    pub fault_kind: BearingFaultKind,
    pub harmonic_order: u8,
    pub expected_hz: f64,
    pub observed_hz: f64,
    pub error_pct: f64,
    pub amplitude_dbfs: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct IndustrialMachineFaultModel {
    pub schema_version: u32,
    pub plant_name: String,
    pub assets: BTreeMap<String, MachineAssetSpec>,
    pub checksum_fnv1a_64: u64,
}

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum MachineFaultModelError {
    #[error("机台资产数量超出上限（最多 64 台）")]
    AssetCapacityExceeded,
    #[error("未找到指定机台资产：{0}")]
    AssetNotFound(String),
    #[error("机台资产标识或显示名称不能为空")]
    EmptyIdentifier,
    #[error("转速参数无效：必须为正有限值")]
    InvalidRpm,
    #[error("轴承几何参数无效：{0}")]
    InvalidBearingGeometry(String),
    #[error("容差百分比无效：必须处于 0.1 至 15.0 之间")]
    InvalidTolerancePercent,
    #[error("频谱峰值数量超出上限（最多 256 个）")]
    PeakCapacityExceeded,
    #[error("模型校验和不匹配：期望 {expected:#018x}，实际 {actual:#018x}")]
    ChecksumMismatch { expected: u64, actual: u64 },
    #[error("模型编解码失败：{0}")]
    CodecFailed(String),
}
