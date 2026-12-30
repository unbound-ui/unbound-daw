use thiserror::Error;

use crate::edl_aaf_interchange_model::types::EditEventNumber;

#[derive(Debug, Clone, Error, PartialEq, Eq)]
pub enum InterchangeError {
    #[error("不支持的时间基准: {num}/{den}")]
    InvalidFrameRate { num: u32, den: u32 },
    #[error("EDL 第 {line} 行解析失败: {reason}")]
    EdlParse { line: usize, reason: String },
    #[error("事件时间范围非法: event={event:?}")]
    InvalidEventSpan { event: EditEventNumber },
    #[error("事件数量超出上限: {max}")]
    EventCapacityExceeded { max: usize },
    #[error("拟音标记数量超出上限: {max}")]
    MarkerCapacityExceeded { max: usize },
    #[error("清单编解码失败: {0}")]
    Codec(String),
}
