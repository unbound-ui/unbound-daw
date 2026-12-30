use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum UpdaterError {
    #[error("发布包清单字段无效：{field}（{reason}）")]
    InvalidManifest { field: String, reason: String },
    #[error("发布包清单存在非法相对路径：{path}（{reason}）")]
    InvalidRelativePath { path: String, reason: String },
    #[error("发布包摘要格式无效：{path}")]
    InvalidDigestHex { path: String },
    #[error("签名密钥未知：{key_id}")]
    UnknownKeyId { key_id: String },
    #[error("签名密钥已被吊销：{key_id}")]
    RevokedKeyId { key_id: String },
    #[error("发布包签名格式无效：{reason}")]
    InvalidSignatureFormat { reason: String },
    #[error("发布包 Ed25519 签名验证失败")]
    SignatureVerificationFailed,
    #[error("发布包时间戳晚于当前时间：发布={published_epoch_secs}，当前={now_epoch_secs}")]
    ManifestFromFuture {
        published_epoch_secs: u64,
        now_epoch_secs: u64,
    },
    #[error("目标平台不匹配：当前={current}，目标={target}")]
    PlatformMismatch { current: String, target: String },
    #[error("非法更新状态转换：当前状态={state}，事件={event}")]
    InvalidStateTransition { state: String, event: String },
    #[error("无可用回滚槽位")]
    NoRollbackSlotAvailable,
    #[error("不支持的持久化架构版本：{found}，预期={expected}")]
    UnsupportedSchemaVersion { found: u32, expected: u32 },
    #[error("持久化数据完整性校验失败")]
    PersistenceIntegrityMismatch,
    #[error("序列化或反序列化失败：{0}")]
    Serialization(String),
}
