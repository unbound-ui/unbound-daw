use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum HotBackupError {
    #[error("无效的热备份保险库配置：{reason}")]
    InvalidConfig { reason: String },
    #[error("数据大小 {required_bytes} 字节超出保险库总预算 {max_total_bytes} 字节")]
    PayloadExceedsBudget {
        required_bytes: u64,
        max_total_bytes: u64,
    },
    #[error("备份载荷不能为空")]
    EmptyPayload,
    #[error("快照代际序号必须严格递增：当前 {provided}，最新 {latest}")]
    NonMonotonicGeneration { provided: u64, latest: u64 },
    #[error("WAL 事务序号必须严格递增：当前 {provided}，最新 {latest}")]
    NonMonotonicWalLsn { provided: u64, latest: u64 },
    #[error("未找到编号为 {slot_index} 的热备份槽位")]
    SlotNotFound { slot_index: u16 },
    #[error("热备份槽位 {slot_index} 完整性校验失败：{reason}")]
    SlotCorrupted { slot_index: u16, reason: String },
    #[error("没有可用的健康热备份槽位")]
    NoHealthySlotAvailable,
    #[error(
        "WAL 链式校验中断（第 {frame_index} 帧）：期望前置校验 {expected_prev_crc32c:#010x}，实际 {actual_prev_crc32c:#010x}"
    )]
    WalChainBroken {
        frame_index: usize,
        expected_prev_crc32c: u32,
        actual_prev_crc32c: u32,
    },
    #[error("数据帧发生截断：期望至少 {expected_bytes} 字节，实际 {actual_bytes} 字节")]
    FrameTruncated {
        expected_bytes: usize,
        actual_bytes: usize,
    },
    #[error("魔数校验失败：期望 {expected:?}，实际 {actual:?}")]
    InvalidMagic { expected: [u8; 4], actual: [u8; 4] },
    #[error("CRC32C 校验失败：期望 {expected_crc32c:#010x}，实际 {actual_crc32c:#010x}")]
    ChecksumMismatch {
        expected_crc32c: u32,
        actual_crc32c: u32,
    },
    #[error("FNV64 校验失败：期望 {expected_fnv64:#018x}，实际 {actual_fnv64:#018x}")]
    Fnv64Mismatch {
        expected_fnv64: u64,
        actual_fnv64: u64,
    },
    #[error("所有热备份槽位均已置顶，无法执行环形淘汰")]
    AllSlotsPinned,
    #[error("不支持的热备份模式版本：{0}")]
    UnsupportedSchemaVersion(u32),
    #[error("热备份序列化或反序列化失败：{0}")]
    Serialization(String),
    #[error("持久化热备份扩展字段完整性校验失败")]
    PersistenceIntegrityMismatch,
}
