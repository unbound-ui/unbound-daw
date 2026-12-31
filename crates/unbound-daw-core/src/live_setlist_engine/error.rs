use std::fmt;

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum LiveSetlistError {
    UnsupportedSchemaVersion {
        found: u16,
        expected: u16,
    },
    EmptyIdentifier {
        field: &'static str,
    },
    DuplicateSongId {
        song_id: String,
    },
    DuplicateCueId {
        song_id: String,
        cue_id: String,
    },
    InvalidBpm {
        song_id: String,
        bpm_millies: u32,
    },
    InvalidTimeSignature {
        song_id: String,
        numerator: u8,
        denominator: u8,
    },
    InvalidCueRange {
        song_id: String,
        cue_id: String,
        start_tick: u64,
        end_tick: u64,
    },
    InvalidPreloadProgress {
        progress_permille: u16,
    },
    IndexOutOfBounds {
        index: usize,
        len: usize,
    },
    ShowLocked,
    EmptySetlist,
    CueNotFound {
        cue_id: String,
    },
    CueJumpNotAllowed {
        cue_id: String,
    },
    NoActiveSong,
    JsonParse {
        offset: usize,
        message: String,
    },
    JsonFieldMissing {
        field: &'static str,
    },
    JsonFieldType {
        field: &'static str,
        expected: &'static str,
    },
    JsonInvalidValue {
        field: &'static str,
        value: String,
    },
}

impl fmt::Display for LiveSetlistError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnsupportedSchemaVersion { found, expected } => {
                write!(f, "不支持的演出曲目表版本：{found}，期望版本：{expected}")
            }
            Self::EmptyIdentifier { field } => {
                write!(f, "字段 {field} 不能为空")
            }
            Self::DuplicateSongId { song_id } => {
                write!(f, "曲目编号重复：{song_id}")
            }
            Self::DuplicateCueId { song_id, cue_id } => {
                write!(f, "曲目 {song_id} 中的段落标记编号重复：{cue_id}")
            }
            Self::InvalidBpm {
                song_id,
                bpm_millies,
            } => {
                write!(f, "曲目 {song_id} 的速度值无效：{bpm_millies}")
            }
            Self::InvalidTimeSignature {
                song_id,
                numerator,
                denominator,
            } => {
                write!(f, "曲目 {song_id} 的拍号无效：{numerator}/{denominator}")
            }
            Self::InvalidCueRange {
                song_id,
                cue_id,
                start_tick,
                end_tick,
            } => {
                write!(
                    f,
                    "曲目 {song_id} 的段落标记 {cue_id} 时间范围无效：{start_tick}..{end_tick}"
                )
            }
            Self::InvalidPreloadProgress { progress_permille } => {
                write!(f, "预加载进度超出范围（0..=1000）：{progress_permille}")
            }
            Self::IndexOutOfBounds { index, len } => {
                write!(f, "曲目索引越界：{index}，当前总数：{len}")
            }
            Self::ShowLocked => {
                write!(f, "演出锁定已开启，当前禁止修改曲目表顺序或增删曲目")
            }
            Self::EmptySetlist => {
                write!(f, "演出曲目表为空，无法执行切换操作")
            }
            Self::CueNotFound { cue_id } => {
                write!(f, "未找到段落标记：{cue_id}")
            }
            Self::CueJumpNotAllowed { cue_id } => {
                write!(f, "段落标记 {cue_id} 已禁用跳转")
            }
            Self::NoActiveSong => {
                write!(f, "当前没有正在演出的曲目")
            }
            Self::JsonParse { offset, message } => {
                write!(f, "解析曲目表数据失败（位置 {offset}）：{message}")
            }
            Self::JsonFieldMissing { field } => {
                write!(f, "曲目表数据缺少必需字段：{field}")
            }
            Self::JsonFieldType { field, expected } => {
                write!(f, "曲目表字段 {field} 类型错误，期望 {expected}")
            }
            Self::JsonInvalidValue { field, value } => {
                write!(f, "曲目表字段 {field} 取值无效：{value}")
            }
        }
    }
}

impl std::error::Error for LiveSetlistError {}
