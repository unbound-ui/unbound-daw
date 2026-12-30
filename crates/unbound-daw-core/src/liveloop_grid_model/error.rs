use thiserror::Error;

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum LiveLoopGridError {
    #[error("轨道数量超出上限：{count}（最大 {max}）")]
    TooManyTracks { count: usize, max: usize },
    #[error("场景数量超出上限：{count}（最大 {max}）")]
    TooManyScenes { count: usize, max: usize },
    #[error("轨道标识重复：{track_id}")]
    DuplicateTrackId { track_id: String },
    #[error("场景标识重复：{scene_id}")]
    DuplicateSceneId { scene_id: String },
    #[error("引用了不存在的轨道标识：{track_id}")]
    UnknownTrack { track_id: String },
    #[error("引用了不存在的场景标识：{scene_id}")]
    UnknownScene { scene_id: String },
    #[error("速度超出合法范围：{bpm}（需在 20.0..=300.0 之间）")]
    InvalidBpm { bpm: String },
    #[error("拍号非法：{numerator}/{denominator}")]
    InvalidTimeSignature { numerator: u8, denominator: u8 },
    #[error("循环片段长度非法：{bars} 小节（需在 1..=64 之间）")]
    InvalidClipBars { bars: u16 },
    #[error("叠录反馈增益非法：{feedback_db} dB（需在 -60.0..=0.0 之间）")]
    InvalidFeedbackGain { feedback_db: String },
    #[error("序列化或反序列化失败：{reason}")]
    CodecFailure { reason: String },
    #[error("架构版本不匹配：期望 {expected}，实际 {actual}")]
    SchemaVersionMismatch { expected: u32, actual: u32 },
}
