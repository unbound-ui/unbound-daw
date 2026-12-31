use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use thiserror::Error;

pub const CETACEAN_PAM_EXTRA_KEY: &str = "cetacean_pam_array_model_v1";
pub const CETACEAN_PAM_SCHEMA_VERSION: u32 = 1;
pub const MAX_HYDROPHONES: usize = 32;
pub const MAX_SPECIES_PROFILES: usize = 24;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum MarineHearingGroup {
    LowFreqCetacean,
    MidFreqCetacean,
    HighFreqCetacean,
    VeryHighFreqCetacean,
    PhocidPinniped,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum VocalizationKind {
    OdontoceteClick,
    OdontoceteWhistle,
    MysticeteMoan,
    MysticeteSongUnit,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HydrophoneNode {
    pub node_id: u16,
    pub label_zh: String,
    pub x_meters: f64,
    pub y_meters: f64,
    pub depth_meters: f64,
    pub sensitivity_db_re_1v_per_upa: f64,
    pub sample_rate_hz: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CetaceanSpeciesProfile {
    pub species_id: u16,
    pub name_zh: String,
    pub hearing_group: MarineHearingGroup,
    pub vocalization: VocalizationKind,
    pub band_low_hz: f64,
    pub band_high_hz: f64,
    pub min_ici_ms: f64,
    pub max_ici_ms: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct MitigationZoneGeometry {
    pub source_x_meters: f64,
    pub source_y_meters: f64,
    pub exclusion_radius_meters: f64,
    pub monitoring_radius_meters: f64,
    pub pre_watch_minutes: u16,
    pub soft_start_minutes: u16,
    pub silent_clear_minutes: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum ZoneOccupancy {
    OutsideMonitoring,
    InsideMonitoring,
    InsideExclusion,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CetaceanPamArrayModel {
    pub schema_version: u32,
    pub survey_site_zh: String,
    pub water_depth_meters: f64,
    pub zone_geometry: MitigationZoneGeometry,
    pub hydrophones: BTreeMap<u16, HydrophoneNode>,
    pub species_profiles: BTreeMap<u16, CetaceanSpeciesProfile>,
    pub active_hydrophone_ids: BTreeSet<u16>,
    pub checksum_fnv1a_64: u64,
}

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum CetaceanPamModelError {
    #[error("监测海域站点名称不能为空")]
    EmptySurveySite,
    #[error("海域水深必须为有限正数")]
    InvalidWaterDepth,
    #[error("禁区半径与监测区半径无效：必须满足禁区小于等于监测区且大于零")]
    InvalidZoneRadii,
    #[error("水听器节点数量超出上限（最多 32 个）")]
    HydrophoneCapacityExceeded,
    #[error("鲸豚声学分类剖面数量超出上限（最多 24 项）")]
    SpeciesCapacityExceeded,
    #[error("水听器坐标或采样率参数非法")]
    InvalidHydrophoneSpec,
    #[error("物种频带参数非法：必须满足下限频率小于上限频率")]
    InvalidSpeciesBand,
    #[error("模型校验和不匹配：期望 {expected:#018x}，实际 {actual:#018x}")]
    ChecksumMismatch { expected: u64, actual: u64 },
    #[error("模型编解码失败：{0}")]
    CodecFailed(String),
}
