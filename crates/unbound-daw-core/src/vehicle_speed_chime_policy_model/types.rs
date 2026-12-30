use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use thiserror::Error;

pub const VEHICLE_SPEED_CHIME_POLICY_EXTRA_KEY: &str = "vehicle_speed_chime_policy_model_v1";
pub const VEHICLE_POLICY_SCHEMA_VERSION: u32 = 1;
pub const MAX_SPEED_CURVE_POINTS: usize = 16;
pub const MAX_ADAS_CHIME_RULES: usize = 24;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum RoadSurfaceProfile {
    SmoothAsphalt,
    CoarseChipSeal,
    WetHighway,
    Cobblestone,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum AdasAlertPriority {
    CriticalCollision = 4,
    LaneDeparture = 3,
    BlindSpotWarning = 2,
    NavigationPrompt = 1,
    CabinInfoChime = 0,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum ChimeDirectionSector {
    FrontCenter,
    FrontLeft,
    FrontRight,
    SideLeft,
    SideRight,
    RearLeft,
    RearRight,
    AllAround,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SpeedCompensationNode {
    pub speed_kmh: f64,
    pub low_band_boost_db: f64,
    pub mid_band_boost_db: f64,
    pub high_band_boost_db: f64,
    pub master_trim_db: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct EvaluatedSdvcGains {
    pub speed_kmh: f64,
    pub road_surface: RoadSurfaceProfile,
    pub low_band_boost_db: f64,
    pub mid_band_boost_db: f64,
    pub high_band_boost_db: f64,
    pub master_trim_db: f64,
    pub estimated_cabin_noise_dba: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AdasChimeRoutingRule {
    pub rule_id: String,
    pub display_name: String,
    pub priority: AdasAlertPriority,
    pub direction: ChimeDirectionSector,
    pub music_duck_db: f64,
    pub attack_ms: f64,
    pub hold_ms: f64,
    pub release_ms: f64,
    pub chime_level_db_fs: f64,
    pub route_to_driver_headrest_only: bool,
    pub enabled: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ActiveChimeArbitrationDecision {
    pub winning_rule_id: Option<String>,
    pub effective_priority: Option<AdasAlertPriority>,
    pub direction: Option<ChimeDirectionSector>,
    pub target_music_duck_db: f64,
    pub chime_level_db_fs: f64,
    pub preempted_rule_ids: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VehicleSpeedChimePolicyModel {
    pub schema_version: u32,
    pub policy_name: String,
    pub sdvc_enabled: bool,
    pub max_total_boost_db: f64,
    pub active_surface: RoadSurfaceProfile,
    pub surface_offset_db: BTreeMap<RoadSurfaceProfile, f64>,
    pub speed_nodes: Vec<SpeedCompensationNode>,
    pub chime_rules: BTreeMap<String, AdasChimeRoutingRule>,
}

#[derive(Debug, Error, Clone, PartialEq)]
pub enum VehiclePolicyError {
    #[error("车速补偿节点数量无效：至少需要 2 个且不得超过 {MAX_SPEED_CURVE_POINTS} 个")]
    InvalidSpeedNodeCount,
    #[error("车速补偿节点必须按车速严格递增且处于 0.0 至 260.0 km/h 之间")]
    NonMonotonicSpeedNodes,
    #[error("增益补偿值超出安全限幅范围")]
    GainOutOfBounds,
    #[error("ADAS 警示音规则数量超出上限（最多 {MAX_ADAS_CHIME_RULES} 条）")]
    ChimeRuleCapacityExceeded,
    #[error("ADAS 警示音规则 {rule_id} 参数非法：{reason}")]
    InvalidChimeRule { rule_id: String, reason: String },
    #[error("策略序列化失败：{0}")]
    SerializationFailed(String),
    #[error("策略反序列化失败：{0}")]
    DeserializationFailed(String),
}
