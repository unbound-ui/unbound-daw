use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Error)]
pub enum SpatialBedError {
    #[error("不支持的空间音频数据结构版本: {version}（当前支持 1..={max_supported}）")]
    UnsupportedSchemaVersion { version: u32, max_supported: u32 },
    #[error("参数 {field} 包含非有限数值（NaN 或无穷大）")]
    NonFiniteParameter { field: String },
    #[error("参数 {field} 超出合法范围 [{min}, {max}]，实际值: {value}")]
    OutOfRange {
        field: String,
        value: f64,
        min: f64,
        max: f64,
    },
    #[error("字段 {field} 不能为空")]
    EmptyField { field: String },
    #[error("对象 {object_id} 的关键帧在 tick {tick} 处重复")]
    DuplicateKeyframeTick { object_id: String, tick: u64 },
    #[error("对象 {object_id} 的关键帧未按 tick 严格递增: {prev_tick} -> {next_tick}")]
    UnsortedKeyframes {
        object_id: String,
        prev_tick: u64,
        next_tick: u64,
    },
    #[error("对象 {object_id} 绑定的声床通道 {channel} 不属于当前布局 {layout}")]
    InvalidBedChannelAssignment {
        object_id: String,
        layout: String,
        channel: String,
    },
    #[error("未找到指定的空间音频对象: {object_id}")]
    ObjectNotFound { object_id: String },
    #[error("集合键 {key} 与内部标识 {expected_id} 不一致")]
    MismatchedMapKey { key: String, expected_id: String },
    #[error("对象 {object_id} 引用了不存在的封装格式: {pack_format_id}")]
    UnknownPackFormat {
        object_id: String,
        pack_format_id: String,
    },
    #[error("不支持的 LFE 分频截止频率: {cutoff_hz} Hz（允许值: 60 / 80 / 100 / 120 Hz）")]
    InvalidLfeCutoffHz { cutoff_hz: u32 },
    #[error("零长度笛卡尔向量无法转换为球面坐标")]
    InvalidCartesianZeroVector,
    #[error("空间音频状态 JSON 序列化失败: {reason}")]
    SerializationFailed { reason: String },
    #[error("空间音频状态 JSON 反序列化失败: {reason}")]
    DeserializationFailed { reason: String },
}
