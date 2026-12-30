use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ReleaseCertError {
    #[error("不支持的发布认证架构版本：发现 {found}，期望 {expected}")]
    UnsupportedSchemaVersion { found: u32, expected: u32 },
    #[error("无效的轨道数量 {track_count}，允许范围 1..={max_tracks}")]
    InvalidTrackCount {
        track_count: usize,
        max_tracks: usize,
    },
    #[error("无效的 SLA 阈值配置：{reason_zh}")]
    InvalidThreshold { reason_zh: String },
    #[error("持久化校验和不匹配：期望 {expected:#018x}，实际 {actual:#018x}")]
    ChecksumMismatch { expected: u64, actual: u64 },
    #[error("报告摘要指纹不匹配：期望 {expected:#018x}，实际 {actual:#018x}")]
    FingerprintMismatch { expected: u64, actual: u64 },
    #[error("JSON 序列化或反序列化失败：{0}")]
    InvalidJson(String),
}
