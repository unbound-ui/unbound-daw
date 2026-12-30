use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum TemplateFoundryError {
    #[error("无效的模板标识: {0}")]
    InvalidTemplateId(String),
    #[error("模板字段不能为空: {0}")]
    EmptyField(String),
    #[error("模板名称必须包含简体中文: {0}")]
    NonChineseName(String),
    #[error("BPM 越界 (millibpm): {0}")]
    InvalidBpm(u32),
    #[error("拍号无效: {0}/{1}")]
    InvalidTimeSignature(u8, u8),
    #[error("预计小节数越界: {0}")]
    InvalidEstimatedBars(u16),
    #[error("轨道数量超出上限 {max}: {actual}")]
    TooManyTracks { actual: usize, max: usize },
    #[error("总线数量超出上限 {max}: {actual}")]
    TooManyBuses { actual: usize, max: usize },
    #[error("自定义模板数量超出上限 {max}: {actual}")]
    CustomTemplateLimitExceeded { actual: usize, max: usize },
    #[error("重复的轨道编号: {0}")]
    DuplicateTrackIndex(u16),
    #[error("重复的总线编号: {0}")]
    DuplicateBusIndex(u8),
    #[error("总线编号超出允许范围: {0}")]
    InvalidBusIndex(u8),
    #[error("轨道 {track_index} 引用了不存在的总线目标 {bus_index}")]
    DanglingBusTarget { track_index: u16, bus_index: u8 },
    #[error("增益数值越界或非有限值 ({label}): {value}")]
    InvalidGainDb { label: String, value: String },
    #[error("声像数值越界或非有限值 (轨道 {track_index}): {value}")]
    InvalidPan { track_index: u16, value: String },
    #[error("效果器链标识不能为空: {0}")]
    EmptyInsertId(String),
    #[error("不支持的模板工坊架构版本: {0}")]
    UnsupportedSchemaVersion(u32),
    #[error("自定义模板键与内部标识不一致: key={key}, template_id={template_id}")]
    CustomTemplateKeyMismatch { key: String, template_id: String },
    #[error("模板未找到: {0}")]
    TemplateNotFound(String),
    #[error("JSON 序列化或反序列化失败: {0}")]
    Serialization(String),
}
