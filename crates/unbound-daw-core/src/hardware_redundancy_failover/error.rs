use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum RedundancyError {
    #[error("不支持的硬件冗余配置模式版本：{0}")]
    UnsupportedSchemaVersion(u16),
    #[error("硬件冗余配置无效：{reason}")]
    InvalidConfig { reason: String },
    #[error("节点标识重复：{node_id}")]
    DuplicateNodeId { node_id: String },
    #[error("未找到指定节点：{node_id}")]
    NodeNotFound { node_id: String },
    #[error("目标节点 {node_id} 当前已是活动节点")]
    AlreadyActive { node_id: String },
    #[error("目标节点 {node_id} 处于不可晋升状态：{status}")]
    NodeNotEligible { node_id: String, status: String },
    #[error(
        "节点 {node_id} 音频参数不兼容：期望 {expected_rate_hz}Hz/{expected_frames}帧，实际 {actual_rate_hz}Hz/{actual_frames}帧"
    )]
    AudioSpecMismatch {
        node_id: String,
        expected_rate_hz: u32,
        expected_frames: u32,
        actual_rate_hz: u32,
        actual_frames: u32,
    },
    #[error("冷却防抖窗口未结束，剩余 {remaining_ms} 毫秒")]
    CooldownActive { remaining_ms: u32 },
    #[error("当前策略已锁定主节点，禁止切换到 {target_node_id}")]
    LockedOnPrimary { target_node_id: String },
    #[error("硬件冗余状态序列化或反序列化失败：{0}")]
    Serialization(String),
}
