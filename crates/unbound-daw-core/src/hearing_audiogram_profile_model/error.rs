use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum AudiogramModelError {
    #[error("不支持的听力图档案版本：期望 {expected}，实际 {actual}")]
    UnsupportedSchemaVersion { expected: u32, actual: u32 },
    #[error("档案标识或显示名称不能为空")]
    EmptyIdentifier,
    #[error("听力图档案数量超出上限：{count} > {max}")]
    TooManyProfiles { count: usize, max: usize },
    #[error("听阈数值超出有效范围（-10.0..=120.0 dB HL）")]
    InvalidThresholdDbHl,
    #[error("耳鸣陷波参数超出范围")]
    InvalidTinnitusNotch,
    #[error("辅音增强增益超出范围（0.0..=12.0 dB）")]
    InvalidConsonantBoost,
    #[error("清晰度合规阈值无效")]
    InvalidIntelligibilitySpec,
    #[error("未找到指定听力图档案：{0}")]
    ProfileNotFound(String),
    #[error("JSON 编解码失败：{0}")]
    CodecFailure(String),
}
