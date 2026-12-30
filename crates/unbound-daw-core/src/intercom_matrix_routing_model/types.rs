use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use thiserror::Error;

pub const INTERCOM_MATRIX_SCHEMA_KEY: &str = "intercom_matrix_routing_model_v1";
pub const INTERCOM_MATRIX_SCHEMA_VERSION: u32 = 1;
pub const MAX_INTERCOM_PORTS: usize = 64;
pub const MAX_PARTYLINE_GROUPS: usize = 16;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum IntercomEndpointKind {
    DirectorKeypanel,
    AudioEngineerKeypanel,
    StageManagerBeltpack,
    CameraOperatorHeadset,
    StudioFloorSpeaker,
    RemoteGuestCodec,
    ProgramFeedInput,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum KeyLatchMode {
    Momentary,
    Latching,
    AutoHybrid,
    Disabled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum CrosspointMode {
    Off,
    TalkOnly,
    ListenOnly,
    TalkAndListen,
    ForceInterrupt,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IntercomPort {
    pub port_id: String,
    pub room_name: String,
    pub operator_label: String,
    pub kind: IntercomEndpointKind,
    pub mix_minus_enabled: bool,
    pub speaker_dim_db_x10: i16,
    pub online: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PartylineGroup {
    pub group_id: String,
    pub display_name: String,
    pub member_port_ids: BTreeSet<String>,
    pub allow_self_listen: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeypanelAssignment {
    pub key_index: u8,
    pub target_id: String,
    pub is_partyline_target: bool,
    pub latch_mode: KeyLatchMode,
    pub talk_active: bool,
    pub listen_active: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MatrixCrosspoint {
    pub source_port_id: String,
    pub dest_port_id: String,
    pub mode: CrosspointMode,
    pub gain_db_x10: i16,
    pub dim_on_local_talk: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResolvedBusFeed {
    pub dest_port_id: String,
    pub contributor_gains_db_x10: BTreeMap<String, i16>,
    pub excluded_self_feed: bool,
}

mod crosspoint_map_serde {
    use super::MatrixCrosspoint;
    use serde::{Deserialize, Deserializer, Serialize, Serializer};
    use std::collections::BTreeMap;

    #[derive(Serialize, Deserialize)]
    struct CrosspointEntry {
        key: (String, String),
        value: MatrixCrosspoint,
    }

    pub fn serialize<S>(
        map: &BTreeMap<(String, String), MatrixCrosspoint>,
        serializer: S,
    ) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let entries: Vec<CrosspointEntry> = map
            .iter()
            .map(|(k, v)| CrosspointEntry {
                key: k.clone(),
                value: v.clone(),
            })
            .collect();
        entries.serialize(serializer)
    }

    pub fn deserialize<'de, D>(
        deserializer: D,
    ) -> Result<BTreeMap<(String, String), MatrixCrosspoint>, D::Error>
    where
        D: Deserializer<'de>,
    {
        let entries = Vec::<CrosspointEntry>::deserialize(deserializer)?;
        let mut map = BTreeMap::new();
        for entry in entries {
            map.insert(entry.key, entry.value);
        }
        Ok(map)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IntercomMatrixPlan {
    pub schema_version: u32,
    pub production_title: String,
    pub ports: BTreeMap<String, IntercomPort>,
    pub partylines: BTreeMap<String, PartylineGroup>,
    pub keypanels: BTreeMap<String, Vec<KeypanelAssignment>>,
    #[serde(with = "crosspoint_map_serde")]
    pub crosspoints: BTreeMap<(String, String), MatrixCrosspoint>,
    pub checksum_fnv1a_64: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum IntercomMatrixError {
    #[error("对讲端口数量超出系统上限：{limit}")]
    PortLimitExceeded { limit: usize },
    #[error("群呼总线数量超出系统上限：{limit}")]
    PartylineLimitExceeded { limit: usize },
    #[error("对讲端口编号 {port_id} 已存在，禁止重复注册")]
    DuplicatePort { port_id: String },
    #[error("未找到编号为 {port_id} 的对讲端口")]
    UnknownPort { port_id: String },
    #[error("未找到编号为 {group_id} 的群呼总线")]
    UnknownPartyline { group_id: String },
    #[error("交叉点增益 {gain_db_x10} 超出安全范围")]
    GainOutOfRange { gain_db_x10: i16 },
    #[error("检测到非法自环路由：端口 {port_id} 开启防自回声后不可路由至自身")]
    SelfLoopForbidden { port_id: String },
    #[error("对讲矩阵数据校验失败：期望校验和 {expected}，实际校验和 {actual}")]
    ChecksumMismatch { expected: u64, actual: u64 },
    #[error("对讲矩阵数据反序列化失败：{detail}")]
    DeserializeFailed { detail: String },
}
