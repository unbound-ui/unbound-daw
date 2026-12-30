use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ConvolutionReverbError {
    #[error("不支持的卷积混响配置版本：{found}（当前最高支持 {max_supported}）")]
    UnsupportedSchemaVersion { found: u32, max_supported: u32 },

    #[error("字段 {field} 包含非有限数值（NaN 或无穷大）")]
    NonFiniteValue { field: String },

    #[error("字段 {field} 不能为空")]
    EmptyIdentifier { field: String },

    #[error("自定义预设键 {key} 与预设内部标识 {preset_id} 不一致")]
    PresetKeyMismatch { key: String, preset_id: String },

    #[error("吸声频段频率必须严格递增且大于零")]
    InvalidAbsorptionBands,

    #[error("JSON 序列化或反序列化失败：{reason}")]
    SerializationFailed { reason: String },
}
