use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum AdCaptionModelError {
    #[error("不支持的档案版本号：期望 {expected}，实际 {actual}")]
    UnsupportedSchemaVersion { expected: u32, actual: u32 },
    #[error("语言标识不能为空")]
    EmptyLanguageTag,
    #[error("帧率参数无效")]
    InvalidFrameRate,
    #[error("字幕条数超出上限：{count} > {max}")]
    TooManyCues { count: usize, max: usize },
    #[error("说话人角色数超出上限：{count} > {max}")]
    TooManySpeakers { count: usize, max: usize },
    #[error("时间区间无效：start_ms={start_ms}, end_ms={end_ms}")]
    InvalidTimeSpan { start_ms: u64, end_ms: u64 },
    #[error("口述闪避量超出范围（-30.0..=0.0 dB）")]
    InvalidDuckingDb,
    #[error("合规策略阈值无效")]
    InvalidPolicyBounds,
    #[error("重复的字幕编号：{0}")]
    DuplicateCueId(u64),
    #[error("未找到指定字幕编号：{0}")]
    CueNotFound(u64),
    #[error("JSON 编解码失败：{0}")]
    CodecFailure(String),
}
