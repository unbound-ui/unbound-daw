use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Error)]
pub enum DenoiseProfileError {
    #[error("降噪档案名称不能为空")]
    EmptyName,
    #[error("说话人档案数量超出上限：{count} > {max}")]
    TooManyProfiles { count: usize, max: usize },
    #[error("频段数量超出范围：{count}（允许 1..={max}）")]
    InvalidBandCount { count: usize, max: usize },
    #[error("频段中心频率必须严格递增且大于 0：{freq_hz}")]
    InvalidBandFrequency { freq_hz: f32 },
    #[error("抑制量超出允许范围（0.0..=36.0 dB）：{reduction_db}")]
    InvalidReductionDb { reduction_db: f32 },
    #[error("采样率不受支持：{sample_rate_hz}")]
    UnsupportedSampleRate { sample_rate_hz: u32 },
    #[error("档案版本不兼容：期望 {expected}，实际 {actual}")]
    UnsupportedSchemaVersion { expected: u32, actual: u32 },
    #[error("JSON 序列化或反序列化失败：{detail}")]
    CodecFailure { detail: String },
}
