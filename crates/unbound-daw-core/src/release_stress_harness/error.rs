use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ReleaseCertError {
    #[error("无效的发布门禁阈值 `{field}`: {reason}")]
    InvalidThreshold { field: String, reason: String },
    #[error("不支持的发布认证架构版本: {found} (期望 {expected})")]
    UnsupportedSchemaVersion { found: u32, expected: u32 },
    #[error("发布认证数据完整性校验失败: 期望摘要 {expected:#018x}, 实际摘要 {actual:#018x}")]
    IntegrityMismatch { expected: u64, actual: u64 },
    #[error("发布认证序列化或反序列化失败: {0}")]
    Serialization(String),
    #[error("压力夹具不变量校验失败: {reason}")]
    InvalidFixtureInvariant { reason: String },
}
