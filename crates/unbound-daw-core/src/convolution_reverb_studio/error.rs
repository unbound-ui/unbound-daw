use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ConvolutionReverbError {
    #[error("不支持的卷积混响数据结构版本: {version}（当前支持 1..={max_supported}）")]
    UnsupportedSchemaVersion { version: u32, max_supported: u32 },
    #[error("参数 {field} 包含非有限数值（NaN 或无穷大）")]
    NonFiniteParameter { field: String },
    #[error("字段 {field} 不能为空")]
    EmptyField { field: String },
    #[error("吸声频段频率必须严格递增且位于 20 Hz 至 20000 Hz 之间（墙面索引 {wall_index}）")]
    InvalidAbsorptionBands { wall_index: usize },
    #[error("未找到指定的空间预设: {preset_id}")]
    PresetNotFound { preset_id: String },
    #[error("自定义预设键 {key} 与预设内部标识 {preset_id} 不一致")]
    PresetIdMismatch { key: String, preset_id: String },
    #[error("卷积混响 JSON 序列化失败: {reason}")]
    SerializationFailed { reason: String },
    #[error("卷积混响 JSON 反序列化失败: {reason}")]
    DeserializationFailed { reason: String },
}
