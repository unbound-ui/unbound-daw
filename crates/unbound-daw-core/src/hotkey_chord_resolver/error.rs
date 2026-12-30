use thiserror::Error;

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum HotkeyChordError {
    #[error("快捷键绑定编号不能为空")]
    EmptyBindingId,
    #[error("快捷键作用域不能为空")]
    EmptyScope,
    #[error("按键名称不能为空")]
    EmptyKey,
    #[error("按键名称包含非法控制字符：{0}")]
    InvalidKeyCharacter(String),
    #[error("修饰键标识无效：0x{0:02x}")]
    InvalidModifierBits(u8),
    #[error("无法解析修饰键令牌：{0}")]
    UnknownModifier(String),
    #[error("按键和弦字符串不能为空")]
    EmptyChordText,
    #[error("按键和弦长度超出范围：实际 {actual}，允许范围 1..={max}")]
    InvalidChordLength { actual: usize, max: usize },
    #[error("绑定目标编号不能为空")]
    EmptyTargetId,
    #[error("快捷键绑定数量已达上限 {max}")]
    TooManyBindings { max: usize },
    #[error("存在重复的快捷键绑定编号：{0}")]
    DuplicateBindingId(String),
    #[error("和弦超时时间必须大于 0 毫秒")]
    InvalidTimeoutMs,
    #[error("快捷键配置架构版本不匹配：期望 {expected}，实际 {actual}")]
    SchemaVersionMismatch { expected: u32, actual: u32 },
    #[error("快捷键配置存储键不匹配：期望 {expected}，实际 {actual}")]
    StorageKeyMismatch { expected: String, actual: String },
    #[error("JSON 序列化或反序列化失败：{0}")]
    Serialization(String),
}
