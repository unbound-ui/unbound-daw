use thiserror::Error;

use crate::adr_dialogue_sync_model::types::{AdrCueId, AdrTakeId};

#[derive(Debug, Clone, Error, PartialEq, Eq)]
pub enum AdrSyncError {
    #[error("无效的时间范围: in={in_samples}, out={out_samples}")]
    InvalidSpan { in_samples: u64, out_samples: u64 },
    #[error("未找到 ADR 提示条目: {0:?}")]
    CueNotFound(AdrCueId),
    #[error("未找到镜次记录: cue={cue:?}, take={take:?}")]
    TakeNotFound { cue: AdrCueId, take: AdrTakeId },
    #[error("ADR 提示数量超出上限: {max}")]
    CueCapacityExceeded { max: usize },
    #[error("单个提示镜次数量超出上限: {max}")]
    TakeCapacityExceeded { max: usize },
    #[error("口型同步偏移超出安全容差: offset={offset}, max={max}")]
    LipSyncOffsetOutOfRange { offset: i64, max: u64 },
    #[error("提示条目已锁定，拒绝修改: {0:?}")]
    CueLocked(AdrCueId),
    #[error("序列化/反序列化失败: {0}")]
    Codec(String),
}
