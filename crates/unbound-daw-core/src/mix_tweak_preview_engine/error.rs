use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, PartialEq)]
pub enum TweakRollbackError {
    EmptyDraft,
    NoSelectedEntries,
    PatchLimitExceeded {
        max: usize,
        actual: usize,
    },
    OutOfRange {
        key: String,
        value: f32,
        min: f32,
        max: f32,
    },
    InvalidRangeBounds {
        key: String,
        min: f32,
        max: f32,
    },
    NonFiniteValue {
        key: String,
    },
    InvalidSnapshotCapacity {
        actual: usize,
    },
    EmptySnapshotId,
    SnapshotNotFound(String),
    SchemaMismatch {
        expected: u32,
        found: u32,
    },
    CodecError(String),
}

impl fmt::Display for TweakRollbackError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyDraft => write!(f, "微调草稿为空，无法执行预览或提交"),
            Self::NoSelectedEntries => write!(f, "未选中任何参数微调项"),
            Self::PatchLimitExceeded { max, actual } => {
                write!(
                    f,
                    "补丁条目数量超出上限：最多允许 {max} 项，实际 {actual} 项"
                )
            }
            Self::OutOfRange {
                key,
                value,
                min,
                max,
            } => write!(f, "参数 {key} 的取值 {value} 超出允许范围 [{min}, {max}]"),
            Self::InvalidRangeBounds { key, min, max } => {
                write!(f, "参数 {key} 的范围上下界非法：[{min}, {max}]")
            }
            Self::NonFiniteValue { key } => write!(f, "参数 {key} 包含非有限数值（NaN 或无穷大）"),
            Self::InvalidSnapshotCapacity { actual } => {
                write!(f, "回滚快照容量非法：{actual}，必须在 1 以上")
            }
            Self::EmptySnapshotId => write!(f, "回滚快照标识不能为空"),
            Self::SnapshotNotFound(id) => write!(f, "未找到指定的回滚快照：{id}"),
            Self::SchemaMismatch { expected, found } => {
                write!(
                    f,
                    "持久化数据结构版本不匹配：期望版本 {expected}，实际版本 {found}"
                )
            }
            Self::CodecError(detail) => write!(f, "编解码失败：{detail}"),
        }
    }
}

impl Error for TweakRollbackError {}
