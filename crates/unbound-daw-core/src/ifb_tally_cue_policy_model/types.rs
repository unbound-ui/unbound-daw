use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use thiserror::Error;

pub const IFB_TALLY_SCHEMA_KEY: &str = "ifb_tally_cue_policy_model_v1";
pub const IFB_TALLY_SCHEMA_VERSION: u32 = 1;
pub const MAX_IFB_CHANNELS: usize = 32;
pub const MIN_DUCK_DB_X10: i16 = -600;
pub const MAX_DUCK_DB_X10: i16 = 0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum InterruptPriority {
    BackgroundProgram,
    AssistantProducer,
    FloorManager,
    MainDirector,
    EmergencyOverride,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum StudioTallyState {
    OffAir,
    PreviewGreen,
    OnAirRed,
    RehearsalAmber,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum InterlockPolicyKind {
    AllowAll,
    MuteSpeakerOnAir,
    DimSpeakerOnAir,
    BlockNonEmergencyOnAir,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum IfbAlertSeverity {
    Normal,
    Warning,
    Critical,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IfbInterruptSource {
    pub source_id: String,
    pub label: String,
    pub priority: InterruptPriority,
    pub talk_pressed: bool,
    pub duck_depth_db_x10: i16,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IfbChannelConfig {
    pub channel_id: String,
    pub talent_name: String,
    pub studio_room: String,
    pub program_source_id: String,
    pub default_duck_db_x10: i16,
    pub allowed_interrupters: BTreeSet<String>,
    pub active_tally: StudioTallyState,
    pub interlock_policy: InterlockPolicyKind,
    pub mic_live: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IfbArbitrationDecision {
    pub channel_id: String,
    pub winning_source_id: Option<String>,
    pub winning_priority: InterruptPriority,
    pub program_duck_db_x10: i16,
    pub speaker_muted_by_tally: bool,
    pub blocked_by_on_air_interlock: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IfbTallyAlert {
    pub channel_id: String,
    pub severity: IfbAlertSeverity,
    pub summary_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IfbTallyPolicyPlan {
    pub schema_version: u32,
    pub show_name: String,
    pub sources: BTreeMap<String, IfbInterruptSource>,
    pub channels: BTreeMap<String, IfbChannelConfig>,
    pub checksum_fnv1a_64: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum IfbPolicyError {
    #[error("返送通道数量超出系统上限：{limit}")]
    ChannelLimitExceeded { limit: usize },
    #[error("返送通道编号 {channel_id} 已存在，禁止重复注册")]
    DuplicateChannel { channel_id: String },
    #[error("未找到编号为 {channel_id} 的返送通道")]
    UnknownChannel { channel_id: String },
    #[error("未找到编号为 {source_id} 的插话源")]
    UnknownSource { source_id: String },
    #[error("闪避衰减值 {duck_db_x10} 超出允许范围")]
    InvalidDuckDepth { duck_db_x10: i16 },
    #[error("返送策略数据校验失败：期望校验和 {expected}，实际校验和 {actual}")]
    ChecksumMismatch { expected: u64, actual: u64 },
    #[error("返送策略数据反序列化失败：{detail}")]
    DeserializeFailed { detail: String },
}
