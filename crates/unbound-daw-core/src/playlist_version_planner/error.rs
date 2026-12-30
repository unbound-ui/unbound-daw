use super::types::{PlaylistTrackId, PlaylistVersionId};
use thiserror::Error;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum PlaylistVersionError {
    #[error("未找到轨道播放列表库: {0:?}")]
    TrackNotFound(PlaylistTrackId),
    #[error("未找到播放列表版本: {0:?}")]
    VersionNotFound(PlaylistVersionId),
    #[error("当前活动版本不可删除: {0:?}")]
    CannotDeleteActiveVersion(PlaylistVersionId),
    #[error("固定版本不可删除: {0:?}")]
    CannotDeletePinnedVersion(PlaylistVersionId),
    #[error("单轨版本数量超出上限: {0}")]
    VersionLimitExceeded(usize),
    #[error("版本内片段数量超出上限: {0}")]
    ItemLimitExceeded(usize),
    #[error("提升区间无效: start={start}, len={len}")]
    InvalidPromoteWindow { start: u64, len: u64 },
    #[error("源版本与目标版本相同: {0:?}")]
    SameVersion(PlaylistVersionId),
    #[error("版本数据编解码失败: {0}")]
    Codec(String),
}
