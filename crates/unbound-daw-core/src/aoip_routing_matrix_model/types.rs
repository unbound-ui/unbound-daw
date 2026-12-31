use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use thiserror::Error;

pub const AOIP_ROUTING_SCHEMA_VERSION: u32 = 1;
pub const MAX_ROOMS: usize = 32;
pub const MAX_MATRIX_ENDPOINTS: usize = 256;
pub const MIN_GAIN_CENTIDB: i16 = -6000;
pub const MAX_GAIN_CENTIDB: i16 = 1200;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct RoomId(pub u16);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct NodeId(pub u16);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct ChannelKey {
    pub node: NodeId,
    pub channel_index: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct SnapshotId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DscpClass {
    Ef46,
    Af41,
    Af31,
    Cs6Clock,
    BestEffort0,
}

impl DscpClass {
    pub fn code_point(self) -> u8 {
        match self {
            Self::Ef46 => 46,
            Self::Af41 => 34,
            Self::Af31 => 26,
            Self::Cs6Clock => 48,
            Self::BestEffort0 => 0,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Ef46 => "EF (46) 实时音频",
            Self::Af41 => "AF41 (34) 高优先媒体",
            Self::Af31 => "AF31 (26) 常规媒体",
            Self::Cs6Clock => "CS6 (48) PTP 时钟同步",
            Self::BestEffort0 => "CS0 (0) 尽力而为",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LinkLeg {
    Primary,
    Secondary,
}

impl LinkLeg {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Primary => "主链路",
            Self::Secondary => "备链路",
        }
    }

    pub fn other(self) -> Self {
        match self {
            Self::Primary => Self::Secondary,
            Self::Secondary => Self::Primary,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LinkHealth {
    Up,
    Degraded,
    Down,
}

impl LinkHealth {
    pub fn is_usable(self) -> bool {
        !matches!(self, Self::Down)
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Up => "正常",
            Self::Degraded => "降级",
            Self::Down => "中断",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FailoverPolicy {
    HitlessMergeSt2022_7,
    AutoPreferPrimary { recover_hold_ms: u32 },
    AutoPreferSecondary { recover_hold_ms: u32 },
    ManualLock(LinkLeg),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PtpLockState {
    FreeRun,
    Acquiring,
    Locked,
    Holdover,
    Fault,
}

impl PtpLockState {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::FreeRun => "自由运行",
            Self::Acquiring => "正在锁定",
            Self::Locked => "已锁定",
            Self::Holdover => "保持模式",
            Self::Fault => "时钟故障",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoomNode {
    pub node_id: NodeId,
    pub room_id: RoomId,
    pub display_name_zh: String,
    pub tx_channels: u16,
    pub rx_channels: u16,
    pub dscp_audio: DscpClass,
    pub dscp_ptp: DscpClass,
    pub primary_health: LinkHealth,
    pub secondary_health: LinkHealth,
    pub failover_policy: FailoverPolicy,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct CrosspointState {
    pub source: ChannelKey,
    pub destination: ChannelKey,
    pub gain_centidb: i16,
    pub muted: bool,
    pub locked: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoutingSnapshot {
    pub id: SnapshotId,
    pub name_zh: String,
    pub crosspoints: BTreeMap<ChannelKey, CrosspointState>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PtpDomainStatus {
    pub domain: u8,
    pub lock_state: PtpLockState,
    pub offset_from_master_ns: i64,
    pub path_delay_ns: u64,
    pub drift_ppb: i32,
}

#[derive(Debug, Clone, Error, PartialEq, Eq)]
pub enum AoipRoutingError {
    #[error("房间数量超出上限 {MAX_ROOMS}")]
    RoomLimitExceeded,
    #[error("节点不存在: {0:?}")]
    UnknownNode(NodeId),
    #[error("通道索引越界: node={node:?}, ch={channel_index}")]
    ChannelOutOfRange { node: NodeId, channel_index: u16 },
    #[error("接收交叉点已锁定，拒绝覆盖: {0:?}")]
    CrosspointLocked(ChannelKey),
    #[error("交叉点增益超出安全范围 (-6000..=1200 cB): {0}")]
    InvalidGainCentiDb(i16),
    #[error("快照不存在: {0:?}")]
    UnknownSnapshot(SnapshotId),
    #[error("主备双链路均不可用: {0:?}")]
    NoHealthyLink(NodeId),
}
