use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::hardware_redundancy_failover::HARDWARE_REDUNDANCY_SCHEMA_VERSION;
use crate::hardware_redundancy_failover::error::RedundancyError;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Serialize, Deserialize)]
pub enum NodeRole {
    Primary,
    HotStandby,
    ColdSpare,
    Observer,
}

impl NodeRole {
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Primary => "主节点",
            Self::HotStandby => "热备节点",
            Self::ColdSpare => "冷备节点",
            Self::Observer => "观察节点",
        }
    }

    pub const fn can_become_active(self) -> bool {
        !matches!(self, Self::Observer)
    }

    pub const fn promotion_tier(self) -> u8 {
        match self {
            Self::Primary => 0,
            Self::HotStandby => 1,
            Self::ColdSpare => 2,
            Self::Observer => 255,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub enum NodeHealthStatus {
    Healthy,
    Degraded,
    MissedHeartbeat,
    Isolated,
    Offline,
}

impl NodeHealthStatus {
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Healthy => "健康",
            Self::Degraded => "降级",
            Self::MissedHeartbeat => "心跳丢失",
            Self::Isolated => "已隔离",
            Self::Offline => "离线",
        }
    }

    pub const fn is_promotable(self) -> bool {
        matches!(self, Self::Healthy)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub enum FailoverMode {
    Automatic,
    ManualConfirm,
    LockedOnPrimary,
}

impl FailoverMode {
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Automatic => "自动切换",
            Self::ManualConfirm => "人工确认",
            Self::LockedOnPrimary => "锁定主节点",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub enum FailoverReason {
    HeartbeatTimeout,
    XrunSpike,
    ClockDriftExceeded,
    SplitBrainFenced,
    ManualSwitch,
    AudioSpecMismatch,
    PrimaryOffline,
}

impl FailoverReason {
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::HeartbeatTimeout => "心跳超时",
            Self::XrunSpike => "欠载毛刺超限",
            Self::ClockDriftExceeded => "时钟漂移超限",
            Self::SplitBrainFenced => "裂脑防护隔离",
            Self::ManualSwitch => "手动切换",
            Self::AudioSpecMismatch => "音频规格不匹配",
            Self::PrimaryOffline => "主节点离线",
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct RedundancyNodeSpec {
    pub node_id: String,
    pub display_name: String,
    pub role: NodeRole,
    pub device_fingerprint: String,
    pub sample_rate_hz: u32,
    pub buffer_frames: u32,
    pub priority: u8,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct WatchdogPolicy {
    pub heartbeat_interval_ms: u32,
    pub missed_threshold: u8,
    pub xrun_spike_limit: u16,
    pub max_clock_drift_ppm: u16,
    pub cooldown_ms: u32,
    pub failover_mode: FailoverMode,
    pub fencing_enabled: bool,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct RedundancyConfig {
    pub schema_version: u16,
    pub cluster_id: String,
    pub display_name: String,
    pub nodes: Vec<RedundancyNodeSpec>,
    pub policy: WatchdogPolicy,
    pub extra_metadata: BTreeMap<String, String>,
}

impl RedundancyConfig {
    pub fn validate(&self) -> Result<(), RedundancyError> {
        if self.schema_version != HARDWARE_REDUNDANCY_SCHEMA_VERSION {
            return Err(RedundancyError::UnsupportedSchemaVersion(
                self.schema_version,
            ));
        }
        if self.cluster_id.trim().is_empty() {
            return Err(RedundancyError::InvalidConfig {
                reason: "集群标识不能为空".to_string(),
            });
        }
        if self.display_name.trim().is_empty() {
            return Err(RedundancyError::InvalidConfig {
                reason: "集群显示名称不能为空".to_string(),
            });
        }
        if self.policy.heartbeat_interval_ms == 0 {
            return Err(RedundancyError::InvalidConfig {
                reason: "心跳间隔必须大于 0 毫秒".to_string(),
            });
        }
        if self.policy.missed_threshold == 0 {
            return Err(RedundancyError::InvalidConfig {
                reason: "心跳丢失阈值必须大于 0".to_string(),
            });
        }
        if self.nodes.is_empty() {
            return Err(RedundancyError::InvalidConfig {
                reason: "冗余集群至少需要一个节点".to_string(),
            });
        }

        let mut seen = BTreeSet::new();
        for node in &self.nodes {
            if node.node_id.trim().is_empty() {
                return Err(RedundancyError::InvalidConfig {
                    reason: "节点标识不能为空".to_string(),
                });
            }
            if !seen.insert(node.node_id.clone()) {
                return Err(RedundancyError::DuplicateNodeId {
                    node_id: node.node_id.clone(),
                });
            }
            if node.display_name.trim().is_empty() {
                return Err(RedundancyError::InvalidConfig {
                    reason: format!("节点 {} 的显示名称不能为空", node.node_id),
                });
            }
            if node.device_fingerprint.trim().is_empty() {
                return Err(RedundancyError::InvalidConfig {
                    reason: format!("节点 {} 的设备指纹不能为空", node.node_id),
                });
            }
            if node.sample_rate_hz == 0 {
                return Err(RedundancyError::InvalidConfig {
                    reason: format!("节点 {} 的采样率必须大于 0", node.node_id),
                });
            }
            if node.buffer_frames == 0 {
                return Err(RedundancyError::InvalidConfig {
                    reason: format!("节点 {} 的缓冲帧数必须大于 0", node.node_id),
                });
            }
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct NodeHeartbeat {
    pub node_id: String,
    pub reported_role: NodeRole,
    pub timestamp_ms: u64,
    pub sample_rate_hz: u32,
    pub buffer_frames: u32,
    pub xrun_count: u16,
    pub clock_drift_ppm: i32,
    pub cpu_load_permille: u16,
    pub sequence: u64,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct NodeRuntimeState {
    pub spec: RedundancyNodeSpec,
    pub health: NodeHealthStatus,
    pub last_heartbeat_ms: Option<u64>,
    pub last_sequence: u64,
    pub missed_beats: u32,
    pub last_xrun_count: u16,
    pub last_clock_drift_ppm: i32,
    pub last_cpu_load_permille: u16,
    pub split_brain_flagged: bool,
    pub status_detail: String,
}

impl NodeRuntimeState {
    pub fn from_spec(spec: RedundancyNodeSpec) -> Self {
        Self {
            spec,
            health: NodeHealthStatus::Healthy,
            last_heartbeat_ms: None,
            last_sequence: 0,
            missed_beats: 0,
            last_xrun_count: 0,
            last_clock_drift_ppm: 0,
            last_cpu_load_permille: 0,
            split_brain_flagged: false,
            status_detail: "等待心跳接入".to_string(),
        }
    }
}
