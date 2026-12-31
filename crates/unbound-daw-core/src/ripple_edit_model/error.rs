use thiserror::Error;

use super::types::{RippleClipId, RippleTrackId};

#[derive(Debug, Error, PartialEq, Eq)]
pub enum RippleEditError {
    #[error("未找到指定轨道: {0:?}")]
    TrackNotFound(RippleTrackId),
    #[error("未找到指定片段: {0:?}")]
    ClipNotFound(RippleClipId),
    #[error("目标片段已锁定，无法执行波纹编辑: {0:?}")]
    ClipLocked(RippleClipId),
    #[error("时间区间无效: start={start}, len={len}")]
    InvalidRange { start: u64, len: u64 },
    #[error("分裂位置不在片段内部: {0}")]
    SplitOutOfBounds(u64),
    #[error("片段编号已存在: {0:?}")]
    DuplicateClipId(RippleClipId),
    #[error("轨道片段数量超出上限: {0}")]
    TrackClipLimitExceeded(usize),
    #[error("时间采样位置发生溢出")]
    SampleOverflow,
    #[error("无可供撤销的事务记录")]
    EmptyJournal,
    #[error("JSON 序列化或反序列化失败: {0}")]
    Codec(String),
}
