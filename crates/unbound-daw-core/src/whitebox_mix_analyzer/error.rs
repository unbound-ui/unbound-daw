use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum MixAdvisorError {
    #[error("无效的采样率：{0} Hz")]
    InvalidSampleRate(u32),
    #[error("音轨 {track_id} 的特征字段 {field} 包含非有限数值")]
    NonFiniteFeature { track_id: String, field: String },
    #[error("架构版本不匹配：期望 {expected}，实际 {found}")]
    SchemaMismatch { expected: u32, found: u32 },
    #[error("序列化或反序列化失败：{0}")]
    CodecError(String),
    #[error("诊断结果数量超出上限：最大 {max}，实际 {actual}")]
    FindingLimitExceeded { max: usize, actual: usize },
}
