use std::fmt;

use super::queue::TransferTaskState;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TransferError {
    QueueFull(usize),
    ChunkLimitExceeded(usize),
    DuplicateTaskId(String),
    DuplicateIdempotencyKey(String),
    TaskNotFound(String),
    ChunkNotFound(u32),
    InvalidTransition {
        from: TransferTaskState,
        to: TransferTaskState,
    },
    InvalidField(String),
    InvalidChunkSize(u32),
    ChecksumMismatch {
        chunk_index: u32,
        expected_crc32c: u32,
        actual_crc32c: u32,
    },
    DigestMismatch {
        chunk_index: u32,
        expected_hex: String,
        actual_hex: String,
    },
    InvalidDigestHex(String),
    CodecError(String),
    IntegrityCorrupted,
}

impl fmt::Display for TransferError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::QueueFull(limit) => write!(f, "传输队列已达上限：{limit} 个任务"),
            Self::ChunkLimitExceeded(limit) => write!(f, "单个任务分片数已达上限：{limit}"),
            Self::DuplicateTaskId(id) => write!(f, "任务编号重复：{id}"),
            Self::DuplicateIdempotencyKey(key) => write!(f, "幂等键重复：{key}"),
            Self::TaskNotFound(id) => write!(f, "未找到传输任务：{id}"),
            Self::ChunkNotFound(index) => write!(f, "未找到分片索引：{index}"),
            Self::InvalidTransition { from, to } => {
                write!(
                    f,
                    "非法任务状态转换：{} -> {}",
                    from.label_zh(),
                    to.label_zh()
                )
            }
            Self::InvalidField(msg) => write!(f, "字段校验失败：{msg}"),
            Self::InvalidChunkSize(size) => write!(f, "非法分片字节数：{size}"),
            Self::ChecksumMismatch {
                chunk_index,
                expected_crc32c,
                actual_crc32c,
            } => write!(
                f,
                "分片 {chunk_index} CRC32C 校验失败：期望 {expected_crc32c:#010x}，实际 {actual_crc32c:#010x}"
            ),
            Self::DigestMismatch {
                chunk_index,
                expected_hex,
                actual_hex,
            } => write!(
                f,
                "分片 {chunk_index} SHA-256 摘要不匹配：期望 {expected_hex}，实际 {actual_hex}"
            ),
            Self::InvalidDigestHex(raw) => write!(f, "非法十六进制摘要：{raw}"),
            Self::CodecError(msg) => write!(f, "快照编解码失败：{msg}"),
            Self::IntegrityCorrupted => write!(f, "快照完整性校验失败，数据可能已损坏或被篡改"),
        }
    }
}

impl std::error::Error for TransferError {}
