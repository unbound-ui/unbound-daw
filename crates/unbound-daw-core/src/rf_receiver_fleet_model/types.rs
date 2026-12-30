use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use thiserror::Error;

pub const RF_FLEET_SCHEMA_KEY: &str = "rf_receiver_fleet_model_v1";
pub const RF_FLEET_SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum AntennaBranch {
    AntennaA,
    AntennaB,
    BothActive,
    SignalLost,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum FleetAlertSeverity {
    Normal,
    Warning,
    Critical,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum FleetAlertKind {
    LowRssi,
    LowBattery,
    SquelchMuteTriggered,
    RfOverloadClip,
    PilotToneLost,
    BackupSpareExhausted,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ReceiverTelemetry {
    pub rssi_a_dbm: f32,
    pub rssi_b_dbm: f32,
    pub audio_peak_dbfs: f32,
    pub battery_percent: u8,
    pub battery_remaining_minutes: u16,
    pub active_antenna: AntennaBranch,
    pub squelch_muted: bool,
    pub pilot_tone_locked: bool,
    pub rf_overload: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ReceiverChannelSlot {
    pub slot_id: String,
    pub performer_name: String,
    pub rack_name: String,
    pub zone_id: String,
    pub assigned_freq_khz: u32,
    pub squelch_threshold_dbm: f32,
    pub low_battery_warn_percent: u8,
    pub telemetry: ReceiverTelemetry,
    pub muted_by_operator: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BackupFrequencyPoolEntry {
    pub spare_id: String,
    pub zone_id: String,
    pub freq_khz: u32,
    pub deployed_to_slot: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FleetAlert {
    pub slot_id: String,
    pub kind: FleetAlertKind,
    pub severity: FleetAlertSeverity,
    pub summary_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FailoverEventRecord {
    pub sequence: u64,
    pub slot_id: String,
    pub previous_freq_khz: u32,
    pub new_freq_khz: u32,
    pub spare_id: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RfReceiverFleet {
    pub schema_version: u32,
    pub venue_name: String,
    pub slots: BTreeMap<String, ReceiverChannelSlot>,
    pub backup_pool: BTreeMap<String, BackupFrequencyPoolEntry>,
    pub failover_log: Vec<FailoverEventRecord>,
    pub checksum_fnv1a_64: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum RfFleetError {
    #[error("未找到编号为 {slot_id} 的接收机通道槽位")]
    SlotNotFound { slot_id: String },
    #[error("通道槽位 {slot_id} 已存在，禁止重复注册")]
    DuplicateSlot { slot_id: String },
    #[error("分区 {zone_id} 的热备频点池已耗尽，无法为通道 {slot_id} 执行故障切换")]
    NoAvailableBackupSpare { zone_id: String, slot_id: String },
    #[error("遥测数据包含非法数值或电量超出百分比范围")]
    InvalidTelemetrySample,
    #[error("接收机群控数据校验失败：期望校验和 {expected}，实际校验和 {actual}")]
    ChecksumMismatch { expected: u64, actual: u64 },
    #[error("接收机群控数据反序列化失败：{detail}")]
    DeserializeFailed { detail: String },
}
