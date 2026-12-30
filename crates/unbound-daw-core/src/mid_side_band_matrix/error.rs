use std::error::Error;
use std::fmt;

use super::model::MID_SIDE_BAND_MATRIX_SCHEMA_VERSION;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MidSideMatrixError {
    UnsupportedSchemaVersion(u16),
    TooManyBands(usize),
    EmptyBandSet,
    DuplicateBandId(u32),
    InvalidBandFrequencyRange { band_id: u32 },
    OverlappingBandRange { prev_id: u32, next_id: u32 },
    BandNotFound(u32),
    BandReferencedByRoute { band_id: u32, route_id: u32 },
    TooManyRoutes(usize),
    DuplicateRouteId(u32),
    RouteNotFound(u32),
    InvalidGainDb { value_bits: u32 },
    InvalidPan { value_bits: u32 },
    InvalidStereoWidth { value_bits: u32 },
    InvalidPhaseOffset { value_bits: u32 },
    EmptyLabel,
    HistoryEmpty,
    SnapshotNotFound(u64),
    ChecksumMismatch { expected: u64, actual: u64 },
    MalformedPayload(String),
}

impl fmt::Display for MidSideMatrixError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnsupportedSchemaVersion(version) => write!(
                f,
                "不支持的中侧频段矩阵架构版本 {version}，当前仅支持版本 {MID_SIDE_BAND_MATRIX_SCHEMA_VERSION}"
            ),
            Self::TooManyBands(count) => write!(f, "频段数量超出上限：{count}"),
            Self::EmptyBandSet => write!(f, "频段列表不能为空"),
            Self::DuplicateBandId(id) => write!(f, "存在重复的频段编号：{id}"),
            Self::InvalidBandFrequencyRange { band_id } => {
                write!(
                    f,
                    "频段 {band_id} 的频率范围无效，须满足 20 Hz <= 低频 < 高频 <= 24000 Hz"
                )
            }
            Self::OverlappingBandRange { prev_id, next_id } => {
                write!(f, "频段 {prev_id} 与频段 {next_id} 存在重叠或未按升序排列")
            }
            Self::BandNotFound(id) => write!(f, "未找到编号为 {id} 的频段"),
            Self::BandReferencedByRoute { band_id, route_id } => {
                write!(
                    f,
                    "频段 {band_id} 正被路由规则 {route_id} 引用，无法直接删除"
                )
            }
            Self::TooManyRoutes(count) => write!(f, "分轨路由规则数量超出上限：{count}"),
            Self::DuplicateRouteId(id) => write!(f, "存在重复的路由规则编号：{id}"),
            Self::RouteNotFound(id) => write!(f, "未找到编号为 {id} 的路由规则"),
            Self::InvalidGainDb { .. } => {
                write!(
                    f,
                    "增益值超出合法范围，须为有限值且位于 -60.0 dB 至 +12.0 dB"
                )
            }
            Self::InvalidPan { .. } => {
                write!(f, "声像值超出合法范围，须为有限值且位于 -1.0 至 +1.0")
            }
            Self::InvalidStereoWidth { .. } => {
                write!(f, "立体声宽度超出合法范围，须为有限值且位于 0.0 至 2.0")
            }
            Self::InvalidPhaseOffset { .. } => {
                write!(
                    f,
                    "相位偏移超出合法范围，须为有限值且位于 -180.0 度至 +180.0 度"
                )
            }
            Self::EmptyLabel => write!(f, "名称标签不能为空"),
            Self::HistoryEmpty => write!(f, "当前没有可用的撤销或重做快照"),
            Self::SnapshotNotFound(id) => write!(f, "未找到编号为 {id} 的历史快照"),
            Self::ChecksumMismatch { expected, actual } => {
                write!(
                    f,
                    "中侧频段矩阵数据校验和不匹配：期望 {expected:#018x}，实际 {actual:#018x}"
                )
            }
            Self::MalformedPayload(reason) => {
                write!(f, "中侧频段矩阵序列化内容损坏：{reason}")
            }
        }
    }
}

impl Error for MidSideMatrixError {}
