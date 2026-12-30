use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum PodcastStudioError {
    #[error("字段 {field} 不能为空")]
    EmptyField { field: &'static str },
    #[error("字段 {field} 参数非法：{reason}")]
    InvalidValue { field: &'static str, reason: String },
    #[error("说话人轨道标识重复：{track_id}")]
    DuplicateSpeakerTrackId { track_id: String },
    #[error("章节标识重复：{chapter_id}")]
    DuplicateChapterId { chapter_id: String },
    #[error("章节 {chapter_id} 起止时间无效：{start_ms}ms..{end_ms}ms")]
    InvalidChapterRange {
        chapter_id: String,
        start_ms: u64,
        end_ms: u64,
    },
    #[error(
        "章节时间未按升序无重叠排列：{prev_chapter_id} 结束于 {prev_end_ms}ms，但 {next_chapter_id} 开始于 {next_start_ms}ms"
    )]
    ChaptersNotOrdered {
        prev_chapter_id: String,
        prev_end_ms: u64,
        next_chapter_id: String,
        next_start_ms: u64,
    },
    #[error("章节 {chapter_id} 引用的封面索引 {cover_index} 未在封面目录中注册")]
    MissingCoverAsset {
        chapter_id: String,
        cover_index: u16,
    },
    #[error(
        "静音裁剪区间 #{index} 无效：{start_ms}ms..{end_ms}ms（源时长 {source_duration_ms}ms）"
    )]
    InvalidSilenceCutWindow {
        index: usize,
        start_ms: u64,
        end_ms: u64,
        source_duration_ms: u64,
    },
    #[error(
        "静音裁剪区间存在重叠或乱序：前一段结束于 {prev_end_ms}ms，后一段开始于 {next_start_ms}ms"
    )]
    OverlappingSilenceCutWindows {
        prev_end_ms: u64,
        next_start_ms: u64,
    },
    #[error("非破坏性剪辑表校验失败：{reason}")]
    InvalidEditList { reason: String },
    #[error("字段 {field} 的链接地址无效：{url}")]
    InvalidUrl { field: &'static str, url: String },
    #[error("播客文档序列化失败：{reason}")]
    SerializationError { reason: String },
    #[error("播客文档反序列化失败：{reason}")]
    DeserializationError { reason: String },
    #[error("ID3v2.4 章节帧解码失败：{reason}")]
    Id3DecodeError { reason: String },
}
