use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[cfg(test)]
mod tests;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct GroupId(pub u64);

impl GroupId {
    pub fn new(raw: u64) -> Self {
        Self(raw)
    }

    pub fn get(self) -> u64 {
        self.0
    }
}

impl fmt::Display for GroupId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "G{}", self.0)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct TrackId(pub u64);

impl TrackId {
    pub fn new(raw: u64) -> Self {
        Self(raw)
    }

    pub fn get(self) -> u64 {
        self.0
    }
}

impl fmt::Display for TrackId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "T{}", self.0)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct ClipId(pub u64);

impl ClipId {
    pub fn new(raw: u64) -> Self {
        Self(raw)
    }

    pub fn get(self) -> u64 {
        self.0
    }
}

impl fmt::Display for ClipId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "C{}", self.0)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct TakeId(pub u64);

impl TakeId {
    pub fn new(raw: u64) -> Self {
        Self(raw)
    }

    pub fn get(self) -> u64 {
        self.0
    }
}

impl fmt::Display for TakeId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "TK{}", self.0)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct SliceId(pub u64);

impl SliceId {
    pub fn new(raw: u64) -> Self {
        Self(raw)
    }

    pub fn get(self) -> u64 {
        self.0
    }
}

impl fmt::Display for SliceId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "S{}", self.0)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct TransientId(pub u64);

impl TransientId {
    pub fn new(raw: u64) -> Self {
        Self(raw)
    }

    pub fn get(self) -> u64 {
        self.0
    }
}

impl fmt::Display for TransientId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "TR{}", self.0)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum DrumMicRole {
    KickIn,
    KickOut,
    KickSub,
    SnareTop,
    SnareBottom,
    HiHat,
    RackTom,
    FloorTom,
    OverheadLeft,
    OverheadRight,
    RoomLeft,
    RoomRight,
    RoomMono,
    CrushMic,
    Ambience,
    CymbalSpot,
}

impl DrumMicRole {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::KickIn => "底鼓内麦",
            Self::KickOut => "底鼓外麦",
            Self::KickSub => "底鼓超低麦",
            Self::SnareTop => "军鼓上麦",
            Self::SnareBottom => "军鼓下麦",
            Self::HiHat => "踩镲麦",
            Self::RackTom => "悬挂通鼓麦",
            Self::FloorTom => "落地通鼓麦",
            Self::OverheadLeft => "顶置左麦",
            Self::OverheadRight => "顶置右麦",
            Self::RoomLeft => "房间左麦",
            Self::RoomRight => "房间右麦",
            Self::RoomMono => "房间单声道麦",
            Self::CrushMic => "压缩氛围麦",
            Self::Ambience => "环境远场麦",
            Self::CymbalSpot => "吊镲点麦",
        }
    }

    pub fn default_guide_priority(self) -> u16 {
        match self {
            Self::SnareTop => 1000,
            Self::KickIn => 960,
            Self::OverheadLeft => 880,
            Self::OverheadRight => 860,
            Self::KickOut => 820,
            Self::RackTom => 760,
            Self::FloorTom => 740,
            Self::HiHat => 680,
            Self::SnareBottom => 640,
            Self::RoomMono => 560,
            Self::RoomLeft => 540,
            Self::RoomRight => 520,
            Self::CymbalSpot => 480,
            Self::KickSub => 420,
            Self::CrushMic => 340,
            Self::Ambience => 280,
        }
    }

    pub fn is_close_mic(self) -> bool {
        matches!(
            self,
            Self::KickIn
                | Self::KickOut
                | Self::KickSub
                | Self::SnareTop
                | Self::SnareBottom
                | Self::HiHat
                | Self::RackTom
                | Self::FloorTom
                | Self::CymbalSpot
        )
    }

    pub fn is_overhead_or_room(self) -> bool {
        matches!(
            self,
            Self::OverheadLeft
                | Self::OverheadRight
                | Self::RoomLeft
                | Self::RoomRight
                | Self::RoomMono
                | Self::CrushMic
                | Self::Ambience
        )
    }

    pub fn recommended_polarity_invert_with(self, other: Self) -> bool {
        matches!(
            (self, other),
            (Self::SnareTop, Self::SnareBottom) | (Self::SnareBottom, Self::SnareTop)
        )
    }

    pub fn is_phase_critical_pair_with(self, other: Self) -> bool {
        matches!(
            (self, other),
            (Self::KickIn, Self::KickOut)
                | (Self::KickOut, Self::KickIn)
                | (Self::KickIn, Self::KickSub)
                | (Self::KickSub, Self::KickIn)
                | (Self::SnareTop, Self::SnareBottom)
                | (Self::SnareBottom, Self::SnareTop)
                | (Self::OverheadLeft, Self::OverheadRight)
                | (Self::OverheadRight, Self::OverheadLeft)
                | (Self::RoomLeft, Self::RoomRight)
                | (Self::RoomRight, Self::RoomLeft)
        )
    }

    pub fn default_bleed_sensitivity_permille(self) -> u16 {
        match self {
            Self::SnareTop => 420,
            Self::SnareBottom => 560,
            Self::KickIn => 260,
            Self::KickOut => 480,
            Self::KickSub => 320,
            Self::HiHat => 650,
            Self::RackTom => 540,
            Self::FloorTom => 520,
            Self::OverheadLeft | Self::OverheadRight => 780,
            Self::RoomLeft | Self::RoomRight | Self::RoomMono => 860,
            Self::CrushMic => 900,
            Self::Ambience => 940,
            Self::CymbalSpot => 720,
        }
    }

    pub fn all_roles() -> &'static [DrumMicRole] {
        &[
            Self::KickIn,
            Self::KickOut,
            Self::KickSub,
            Self::SnareTop,
            Self::SnareBottom,
            Self::HiHat,
            Self::RackTom,
            Self::FloorTom,
            Self::OverheadLeft,
            Self::OverheadRight,
            Self::RoomLeft,
            Self::RoomRight,
            Self::RoomMono,
            Self::CrushMic,
            Self::Ambience,
            Self::CymbalSpot,
        ]
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum PolarityMode {
    Normal,
    Inverted,
    AutoEvaluated,
}

impl PolarityMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Normal => "正相",
            Self::Inverted => "反相",
            Self::AutoEvaluated => "自动评估相位",
        }
    }

    pub fn flipped(self) -> Self {
        match self {
            Self::Normal => Self::Inverted,
            Self::Inverted => Self::Normal,
            Self::AutoEvaluated => Self::Inverted,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum GuideSelectionStrategy {
    PriorityRank,
    HighestTransientConfidence,
    WeightedComposite,
    ManualPinned,
}

impl GuideSelectionStrategy {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::PriorityRank => "角色优先级",
            Self::HighestTransientConfidence => "最高瞬态置信度",
            Self::WeightedComposite => "加权综合评分",
            Self::ManualPinned => "手动锁定主轨",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum SyncSliceMode {
    HardLock,
    FollowWithOffset,
    QuantizeToGrid,
    TransientSnapOnly,
}

impl SyncSliceMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::HardLock => "硬锁定同步切片",
            Self::FollowWithOffset => "带声学偏移跟随",
            Self::QuantizeToGrid => "吸附量化网格",
            Self::TransientSnapOnly => "仅瞬态吸附",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum CrossfadeShape {
    EqualPower,
    Linear,
    FastStart,
    SlowStart,
    SCurve,
}

impl CrossfadeShape {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::EqualPower => "等功率淡变",
            Self::Linear => "线性淡变",
            Self::FastStart => "快起淡变",
            Self::SlowStart => "缓起淡变",
            Self::SCurve => "S形平滑淡变",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum TimeStretchPolicy {
    DisablePreserveTransient,
    ZeroCrossingShiftOnly,
    GapFillSilence,
    GapFillRepeatTail,
    CrossfadeBridge,
}

impl TimeStretchPolicy {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::DisablePreserveTransient => "禁用拉伸以保留瞬态",
            Self::ZeroCrossingShiftOnly => "仅过零点平移",
            Self::GapFillSilence => "间隙静音填充",
            Self::GapFillRepeatTail => "间隙尾部微延展",
            Self::CrossfadeBridge => "交叉淡变桥接",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum AlignmentAnchorKind {
    GuidePrimary,
    GuideSecondary,
    ManualOverride,
    GridBarBeat,
    CoincidenceCluster,
}

impl AlignmentAnchorKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::GuidePrimary => "主参考轨主瞬态",
            Self::GuideSecondary => "主参考轨次瞬态",
            Self::ManualOverride => "手动指定锚点",
            Self::GridBarBeat => "小节拍号网格",
            Self::CoincidenceCluster => "多轨重合簇锚点",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum EditOperationKind {
    Split,
    Move,
    Slip,
    TrimStart,
    TrimEnd,
    MuteToggle,
    Delete,
    CrossfadeAdjust,
    GainTrim,
    PolarityFlip,
}

impl EditOperationKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Split => "同步切片",
            Self::Move => "同步移动",
            Self::Slip => "内容滑移",
            Self::TrimStart => "起点裁剪",
            Self::TrimEnd => "终点裁剪",
            Self::MuteToggle => "静音切换",
            Self::Delete => "区间删除",
            Self::CrossfadeAdjust => "交叉淡变调整",
            Self::GainTrim => "增益微调",
            Self::PolarityFlip => "极性翻转",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum GroupLockState {
    Unlocked,
    PhaseLocked,
    PhaseAndSelectionLocked,
    ReadOnlyFrozen,
}

impl GroupLockState {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Unlocked => "已解锁",
            Self::PhaseLocked => "相位已锁定",
            Self::PhaseAndSelectionLocked => "相位与选区双锁定",
            Self::ReadOnlyFrozen => "只读冻结",
        }
    }

    pub fn allows_mutation(self) -> bool {
        !matches!(self, Self::ReadOnlyFrozen)
    }

    pub fn requires_sync_edit(self) -> bool {
        matches!(self, Self::PhaseLocked | Self::PhaseAndSelectionLocked)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum HealthSeverity {
    Info,
    Warning,
    Error,
    Critical,
}

impl HealthSeverity {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Info => "提示",
            Self::Warning => "警告",
            Self::Error => "错误",
            Self::Critical => "严重",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum DriftClassification {
    InPhase,
    MinorCombRisk,
    ModerateCombRisk,
    SeverePhaseCancellation,
    PolarityInverted,
}

impl DriftClassification {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::InPhase => "相位一致",
            Self::MinorCombRisk => "轻微梳状滤波风险",
            Self::ModerateCombRisk => "中度梳状滤波风险",
            Self::SeverePhaseCancellation => "严重相位抵消",
            Self::PolarityInverted => "极性反相",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum GridResolution {
    Quarter,
    Eighth,
    Sixteenth,
    ThirtySecond,
    EighthTriplet,
    SixteenthTriplet,
}

impl GridResolution {
    pub fn subdivisions_per_beat(self) -> (u64, u64) {
        match self {
            Self::Quarter => (1, 1),
            Self::Eighth => (2, 1),
            Self::Sixteenth => (4, 1),
            Self::ThirtySecond => (8, 1),
            Self::EighthTriplet => (3, 1),
            Self::SixteenthTriplet => (6, 1),
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Quarter => "四分音符",
            Self::Eighth => "八分音符",
            Self::Sixteenth => "十六分音符",
            Self::ThirtySecond => "三十二分音符",
            Self::EighthTriplet => "八分三连音",
            Self::SixteenthTriplet => "十六分三连音",
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum DrumGroupSpecError {
    EmptyName(String),
    InvalidSampleRate(u32),
    InvalidTempo(u32),
    InvalidTimeSignature(u8, u8),
    InvalidPermille(String, u16),
    InvalidCorrelation(i32),
    DuplicateTrack(TrackId),
    TrackNotFound(TrackId),
    DuplicateClip(ClipId),
    ClipNotFound(ClipId),
    DuplicateTransient(TransientId),
    TransientNotFound(TransientId),
    DuplicateSlice(SliceId),
    SliceNotFound(SliceId),
    InvalidSampleSpan(u64, u64),
    SpanOutOfBounds(u64, u64, u64),
    OverlappingClips(TrackId, ClipId, ClipId),
    GroupFrozen(GroupId),
    PhaseLockViolation(String),
    MissingGuideTrack(GroupId),
    MultipleManualGuides(Vec<TrackId>),
    GuideTrackIneligible(TrackId),
    InvalidCrossfadePolicy(String),
    InvalidCoincidenceWindow(u64),
    InvalidClusterSupport(usize),
    InvalidStereoPair(TrackId, TrackId),
    DuplicateStereoPair(TrackId, TrackId),
    ExcessiveAcousticDelay(TrackId, i64, u64),
    SnapshotRevisionNotFound(u64),
    EmptyGroup(GroupId),
    TakeMismatch(TrackId, TakeId, TakeId),
    NonPositiveGridStep,
}

impl fmt::Display for DrumGroupSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyName(field) => write!(f, "名称字段不能为空：{}", field),
            Self::InvalidSampleRate(sr) => write!(f, "无效的采样率：{} Hz", sr),
            Self::InvalidTempo(bpm_milli) => write!(f, "无效的速度值：{} 毫拍每分钟", bpm_milli),
            Self::InvalidTimeSignature(num, den) => {
                write!(f, "无效的拍号：{}/{}", num, den)
            }
            Self::InvalidPermille(field, val) => {
                write!(f, "千分比参数超出范围（0..=1000）：{}={}", field, val)
            }
            Self::InvalidCorrelation(corr) => {
                write!(f, "相位相关系数超出范围（-1000..=1000）：{}", corr)
            }
            Self::DuplicateTrack(id) => write!(f, "轨道重复加入编辑组：{}", id),
            Self::TrackNotFound(id) => write!(f, "未找到指定轨道：{}", id),
            Self::DuplicateClip(id) => write!(f, "片段编号重复：{}", id),
            Self::ClipNotFound(id) => write!(f, "未找到指定片段：{}", id),
            Self::DuplicateTransient(id) => write!(f, "瞬态标记编号重复：{}", id),
            Self::TransientNotFound(id) => write!(f, "未找到指定瞬态标记：{}", id),
            Self::DuplicateSlice(id) => write!(f, "切片边界编号重复：{}", id),
            Self::SliceNotFound(id) => write!(f, "未找到指定切片边界：{}", id),
            Self::InvalidSampleSpan(start, end) => {
                write!(f, "无效的采样区间：起点 {} 大于等于终点 {}", start, end)
            }
            Self::SpanOutOfBounds(pos, start, end) => {
                write!(f, "采样位置 {} 不在合法区间 [{}, {}) 内", pos, start, end)
            }
            Self::OverlappingClips(tid, a, b) => {
                write!(f, "轨道 {} 上存在重叠片段：{} 与 {}", tid, a, b)
            }
            Self::GroupFrozen(gid) => write!(f, "编辑组 {} 当前处于只读冻结状态，禁止修改", gid),
            Self::PhaseLockViolation(detail) => write!(f, "违反相位锁定约束：{}", detail),
            Self::MissingGuideTrack(gid) => write!(f, "编辑组 {} 未找到可用的主瞬态参考轨", gid),
            Self::MultipleManualGuides(ids) => {
                write!(f, "同时手动锁定了多条主参考轨，数量：{}", ids.len())
            }
            Self::GuideTrackIneligible(tid) => {
                write!(f, "轨道 {} 未启用主参考轨资格，无法被锁定为主轨", tid)
            }
            Self::InvalidCrossfadePolicy(detail) => write!(f, "交叉淡变策略无效：{}", detail),
            Self::InvalidCoincidenceWindow(w) => write!(f, "重合检测窗口采样数无效：{}", w),
            Self::InvalidClusterSupport(n) => write!(f, "重合簇最少支持轨数无效：{}", n),
            Self::InvalidStereoPair(l, r) => write!(f, "无效的立体声配对轨道：{} 与 {}", l, r),
            Self::DuplicateStereoPair(l, r) => write!(f, "立体声配对已存在：{} 与 {}", l, r),
            Self::ExcessiveAcousticDelay(tid, delay, limit) => {
                write!(
                    f,
                    "轨道 {} 的声学延迟 {} 超出允许上限 {}",
                    tid, delay, limit
                )
            }
            Self::SnapshotRevisionNotFound(rev) => write!(f, "未找到指定快照版本：{}", rev),
            Self::EmptyGroup(gid) => write!(f, "编辑组 {} 为空，无法执行该操作", gid),
            Self::TakeMismatch(tid, want, got) => {
                write!(
                    f,
                    "轨道 {} 的分轨镜头不匹配：需要 {}，实际 {}",
                    tid, want, got
                )
            }
            Self::NonPositiveGridStep => write!(f, "量化网格步长必须大于零"),
        }
    }
}

impl Error for DrumGroupSpecError {}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct SampleSpan {
    pub start: u64,
    pub end: u64,
}

impl SampleSpan {
    pub fn new(start: u64, end: u64) -> Result<Self, DrumGroupSpecError> {
        if start >= end {
            return Err(DrumGroupSpecError::InvalidSampleSpan(start, end));
        }
        Ok(Self { start, end })
    }

    pub fn len(self) -> u64 {
        self.end.saturating_sub(self.start)
    }

    pub fn is_empty(self) -> bool {
        self.start >= self.end
    }

    pub fn contains_point(self, pos: u64) -> bool {
        pos >= self.start && pos < self.end
    }

    pub fn contains_strict_interior(self, pos: u64) -> bool {
        pos > self.start && pos < self.end
    }

    pub fn overlaps(self, other: Self) -> bool {
        self.start < other.end && other.start < self.end
    }

    pub fn intersection(self, other: Self) -> Option<Self> {
        let s = self.start.max(other.start);
        let e = self.end.min(other.end);
        if s < e {
            Some(Self { start: s, end: e })
        } else {
            None
        }
    }

    pub fn split_at(self, pos: u64) -> Result<(Self, Self), DrumGroupSpecError> {
        if !self.contains_strict_interior(pos) {
            return Err(DrumGroupSpecError::SpanOutOfBounds(
                pos, self.start, self.end,
            ));
        }
        Ok((
            Self {
                start: self.start,
                end: pos,
            },
            Self {
                start: pos,
                end: self.end,
            },
        ))
    }

    pub fn shift_clamped(self, delta: i64) -> Self {
        let len = self.len();
        let new_start = if delta >= 0 {
            self.start.saturating_add(delta as u64)
        } else {
            self.start.saturating_sub(delta.unsigned_abs())
        };
        Self {
            start: new_start,
            end: new_start.saturating_add(len),
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PhaseCalibration {
    pub acoustic_delay_samples: i64,
    pub phase_degrees: i32,
    pub correlation_permille: i32,
    pub polarity: PolarityMode,
    pub calibrated_by_reference: Option<TrackId>,
}

impl Default for PhaseCalibration {
    fn default() -> Self {
        Self {
            acoustic_delay_samples: 0,
            phase_degrees: 0,
            correlation_permille: 1000,
            polarity: PolarityMode::Normal,
            calibrated_by_reference: None,
        }
    }
}

impl PhaseCalibration {
    pub fn validate(&self) -> Result<(), DrumGroupSpecError> {
        if !(-1000..=1000).contains(&self.correlation_permille) {
            return Err(DrumGroupSpecError::InvalidCorrelation(
                self.correlation_permille,
            ));
        }
        Ok(())
    }

    pub fn normalized_phase_degrees(&self) -> i32 {
        phase_degrees_normalize(self.phase_degrees)
    }

    pub fn is_polarity_suspect(&self, error_threshold_permille: i32) -> bool {
        self.correlation_permille <= error_threshold_permille
            || is_close_to_phase_inversion(self.normalized_phase_degrees(), 30)
    }

    pub fn classify_drift(
        &self,
        warning_threshold_permille: i32,
        error_threshold_permille: i32,
    ) -> DriftClassification {
        if self.correlation_permille <= error_threshold_permille
            || is_close_to_phase_inversion(self.normalized_phase_degrees(), 25)
        {
            return DriftClassification::PolarityInverted;
        }
        if self.correlation_permille < 0 {
            return DriftClassification::SeverePhaseCancellation;
        }
        if self.correlation_permille < warning_threshold_permille {
            return DriftClassification::ModerateCombRisk;
        }
        let abs_deg = self.normalized_phase_degrees().abs();
        if abs_deg > 25 {
            DriftClassification::MinorCombRisk
        } else {
            DriftClassification::InPhase
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TransientMarker {
    pub id: TransientId,
    pub track_id: TrackId,
    pub sample_pos: u64,
    pub peak_amplitude_permille: u16,
    pub confidence_permille: u16,
    pub sharpness_permille: u16,
    pub is_user_locked: bool,
    pub band_energy_low_permille: u16,
    pub band_energy_mid_permille: u16,
    pub band_energy_high_permille: u16,
}

impl TransientMarker {
    pub fn validate(&self) -> Result<(), DrumGroupSpecError> {
        validate_permille("peak_amplitude_permille", self.peak_amplitude_permille)?;
        validate_permille("confidence_permille", self.confidence_permille)?;
        validate_permille("sharpness_permille", self.sharpness_permille)?;
        validate_permille("band_energy_low_permille", self.band_energy_low_permille)?;
        validate_permille("band_energy_mid_permille", self.band_energy_mid_permille)?;
        validate_permille("band_energy_high_permille", self.band_energy_high_permille)?;
        Ok(())
    }

    pub fn composite_score(&self) -> u64 {
        let base = u64::from(self.confidence_permille) * 45
            + u64::from(self.sharpness_permille) * 35
            + u64::from(self.peak_amplitude_permille) * 20;
        let lock_bonus = if self.is_user_locked { 10_000 } else { 0 };
        base / 100 + lock_bonus
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DrumClipRegion {
    pub id: ClipId,
    pub track_id: TrackId,
    pub take_id: TakeId,
    pub timeline_span: SampleSpan,
    pub source_offset: u64,
    pub fade_in_samples: u64,
    pub fade_out_samples: u64,
    pub fade_shape: CrossfadeShape,
    pub gain_tenth_db: i32,
    pub muted: bool,
    pub locked: bool,
}

impl DrumClipRegion {
    pub fn new(
        id: ClipId,
        track_id: TrackId,
        take_id: TakeId,
        timeline_span: SampleSpan,
        source_offset: u64,
    ) -> Result<Self, DrumGroupSpecError> {
        if timeline_span.is_empty() {
            return Err(DrumGroupSpecError::InvalidSampleSpan(
                timeline_span.start,
                timeline_span.end,
            ));
        }
        Ok(Self {
            id,
            track_id,
            take_id,
            timeline_span,
            source_offset,
            fade_in_samples: 0,
            fade_out_samples: 0,
            fade_shape: CrossfadeShape::EqualPower,
            gain_tenth_db: 0,
            muted: false,
            locked: false,
        })
    }

    pub fn len(&self) -> u64 {
        self.timeline_span.len()
    }

    pub fn is_empty(&self) -> bool {
        self.timeline_span.is_empty()
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DrumTrackMember {
    pub id: TrackId,
    pub name: String,
    pub role: DrumMicRole,
    pub is_guide_eligible: bool,
    pub is_guide_pinned: bool,
    pub guide_priority_override: Option<u16>,
    pub phase_calibration: PhaseCalibration,
    pub bleed_sensitivity_permille: u16,
    pub active_take_id: TakeId,
    pub clips: Vec<DrumClipRegion>,
    pub transients: Vec<TransientMarker>,
}

impl DrumTrackMember {
    pub fn new(
        id: TrackId,
        name: impl Into<String>,
        role: DrumMicRole,
        active_take_id: TakeId,
    ) -> Result<Self, DrumGroupSpecError> {
        let name_str = name.into();
        if name_str.trim().is_empty() {
            return Err(DrumGroupSpecError::EmptyName("track.name".to_string()));
        }
        Ok(Self {
            id,
            name: name_str,
            role,
            is_guide_eligible: !role.is_overhead_or_room()
                || matches!(role, DrumMicRole::OverheadLeft | DrumMicRole::OverheadRight),
            is_guide_pinned: false,
            guide_priority_override: None,
            phase_calibration: PhaseCalibration::default(),
            bleed_sensitivity_permille: role.default_bleed_sensitivity_permille(),
            active_take_id,
            clips: Vec::new(),
            transients: Vec::new(),
        })
    }

    pub fn effective_guide_priority(&self) -> u16 {
        match self.guide_priority_override {
            Some(p) => p,
            None => self.role.default_guide_priority(),
        }
    }

    pub fn sort_clips_and_transients(&mut self) {
        self.clips
            .sort_by_key(|c| (c.timeline_span.start, c.timeline_span.end, c.id));
        self.transients
            .sort_by_key(|t| (t.sample_pos, std::cmp::Reverse(t.confidence_permille), t.id));
    }

    pub fn check_clip_overlaps(&self) -> Result<(), DrumGroupSpecError> {
        let mut sorted: Vec<&DrumClipRegion> = self.clips.iter().collect();
        sorted.sort_by_key(|c| (c.timeline_span.start, c.timeline_span.end, c.id));
        for pair in sorted.windows(2) {
            if pair[0].timeline_span.overlaps(pair[1].timeline_span) {
                return Err(DrumGroupSpecError::OverlappingClips(
                    self.id, pair[0].id, pair[1].id,
                ));
            }
        }
        Ok(())
    }

    pub fn mean_transient_confidence_permille(&self) -> u16 {
        if self.transients.is_empty() {
            return 0;
        }
        let sum: u64 = self
            .transients
            .iter()
            .map(|t| u64::from(t.confidence_permille))
            .sum();
        (sum / self.transients.len() as u64) as u16
    }

    pub fn total_span(&self) -> Option<SampleSpan> {
        let first = self.clips.iter().map(|c| c.timeline_span.start).min()?;
        let last = self.clips.iter().map(|c| c.timeline_span.end).max()?;
        if first < last {
            Some(SampleSpan {
                start: first,
                end: last,
            })
        } else {
            None
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CoincidenceCluster {
    pub anchor_sample: u64,
    pub window_radius_samples: u64,
    pub supporting_tracks: BTreeSet<TrackId>,
    pub guide_hit_id: Option<TransientId>,
    pub confidence_permille: u16,
    pub suggested_shift_samples: i64,
    pub anchor_kind: AlignmentAnchorKind,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SliceBoundary {
    pub id: SliceId,
    pub sample_pos: u64,
    pub anchor_kind: AlignmentAnchorKind,
    pub source_transient_id: Option<TransientId>,
    pub locked: bool,
    pub label: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SyncSliceSegment {
    pub id: SliceId,
    pub original_span: SampleSpan,
    pub target_span: SampleSpan,
    pub fade_in_samples: u64,
    pub fade_out_samples: u64,
    pub fade_shape: CrossfadeShape,
    pub shift_samples: i64,
    pub fill_policy: TimeStretchPolicy,
    pub requires_gap_fill: bool,
    pub crossfade_clamped: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StereoPairConstraint {
    pub left_track: TrackId,
    pub right_track: TrackId,
    pub max_interchannel_drift_samples: u64,
    pub require_identical_edits: bool,
    pub require_matching_polarity: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct QuantizeSettings {
    pub bpm_milli: u32,
    pub numerator: u8,
    pub denominator: u8,
    pub resolution: GridResolution,
    pub swing_permille: u16,
    pub strength_permille: u16,
    pub max_shift_samples: u64,
    pub preserve_groove_pocket_samples: u64,
}

impl Default for QuantizeSettings {
    fn default() -> Self {
        Self {
            bpm_milli: 120_000,
            numerator: 4,
            denominator: 4,
            resolution: GridResolution::Sixteenth,
            swing_permille: 500,
            strength_permille: 850,
            max_shift_samples: 4_800,
            preserve_groove_pocket_samples: 96,
        }
    }
}

impl QuantizeSettings {
    pub fn validate(&self) -> Result<(), DrumGroupSpecError> {
        if self.bpm_milli < 20_000 || self.bpm_milli > 400_000 {
            return Err(DrumGroupSpecError::InvalidTempo(self.bpm_milli));
        }
        if self.numerator == 0 || !matches!(self.denominator, 1 | 2 | 4 | 8 | 16 | 32) {
            return Err(DrumGroupSpecError::InvalidTimeSignature(
                self.numerator,
                self.denominator,
            ));
        }
        validate_permille("quantize.swing_permille", self.swing_permille)?;
        validate_permille("quantize.strength_permille", self.strength_permille)?;
        Ok(())
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CrossfadePolicy {
    pub default_fade_samples: u64,
    pub min_fade_samples: u64,
    pub max_fade_ratio_permille: u16,
    pub shape: CrossfadeShape,
    pub auto_center_on_split: bool,
    pub guard_against_zero_crossing_miss: bool,
}

impl Default for CrossfadePolicy {
    fn default() -> Self {
        Self {
            default_fade_samples: 240,
            min_fade_samples: 24,
            max_fade_ratio_permille: 450,
            shape: CrossfadeShape::EqualPower,
            auto_center_on_split: true,
            guard_against_zero_crossing_miss: true,
        }
    }
}

impl CrossfadePolicy {
    pub fn validate(&self) -> Result<(), DrumGroupSpecError> {
        if self.min_fade_samples > self.default_fade_samples {
            return Err(DrumGroupSpecError::InvalidCrossfadePolicy(
                "最小淡变采样数不能大于默认淡变采样数".to_string(),
            ));
        }
        if self.max_fade_ratio_permille == 0 || self.max_fade_ratio_permille > 500 {
            return Err(DrumGroupSpecError::InvalidCrossfadePolicy(
                "最大淡变占比千分比必须位于 1..=500".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PhaseLockGroupConfig {
    pub sample_rate_hz: u32,
    pub guide_strategy: GuideSelectionStrategy,
    pub slice_mode: SyncSliceMode,
    pub lock_state: GroupLockState,
    pub coincidence_window_samples: u64,
    pub min_guide_confidence_permille: u16,
    pub min_cluster_support_count: usize,
    pub max_auto_shift_samples: u64,
    pub max_allowed_intertrack_drift_samples: u64,
    pub polarity_correlation_warning_permille: i32,
    pub polarity_correlation_error_permille: i32,
    pub crossfade: CrossfadePolicy,
    pub quantize: QuantizeSettings,
}

impl Default for PhaseLockGroupConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000,
            guide_strategy: GuideSelectionStrategy::WeightedComposite,
            slice_mode: SyncSliceMode::HardLock,
            lock_state: GroupLockState::PhaseLocked,
            coincidence_window_samples: 144,
            min_guide_confidence_permille: 550,
            min_cluster_support_count: 2,
            max_auto_shift_samples: 2_400,
            max_allowed_intertrack_drift_samples: 16,
            polarity_correlation_warning_permille: 350,
            polarity_correlation_error_permille: -200,
            crossfade: CrossfadePolicy::default(),
            quantize: QuantizeSettings::default(),
        }
    }
}

impl PhaseLockGroupConfig {
    pub fn validate(&self) -> Result<(), DrumGroupSpecError> {
        if !(8_000..=384_000).contains(&self.sample_rate_hz) {
            return Err(DrumGroupSpecError::InvalidSampleRate(self.sample_rate_hz));
        }
        if self.coincidence_window_samples == 0 {
            return Err(DrumGroupSpecError::InvalidCoincidenceWindow(0));
        }
        if self.min_cluster_support_count == 0 {
            return Err(DrumGroupSpecError::InvalidClusterSupport(0));
        }
        validate_permille(
            "min_guide_confidence_permille",
            self.min_guide_confidence_permille,
        )?;
        if !(-1000..=1000).contains(&self.polarity_correlation_warning_permille) {
            return Err(DrumGroupSpecError::InvalidCorrelation(
                self.polarity_correlation_warning_permille,
            ));
        }
        if !(-1000..=1000).contains(&self.polarity_correlation_error_permille) {
            return Err(DrumGroupSpecError::InvalidCorrelation(
                self.polarity_correlation_error_permille,
            ));
        }
        if self.polarity_correlation_error_permille > self.polarity_correlation_warning_permille {
            return Err(DrumGroupSpecError::PhaseLockViolation(
                "极性错误阈值不能高于警告阈值".to_string(),
            ));
        }
        self.crossfade.validate()?;
        self.quantize.validate()?;
        Ok(())
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GuideTrackScore {
    pub track_id: TrackId,
    pub role: DrumMicRole,
    pub total_score: u64,
    pub priority_score: u64,
    pub confidence_score: u64,
    pub transient_count: usize,
    pub mean_confidence_permille: u16,
    pub is_pinned: bool,
    pub eligible: bool,
    pub reason_zh: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PhaseDiagnostic {
    pub code: String,
    pub severity: HealthSeverity,
    pub track_id: Option<TrackId>,
    pub related_track_id: Option<TrackId>,
    pub sample_pos: Option<u64>,
    pub message_zh: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PhaseLockAuditReport {
    pub group_id: GroupId,
    pub revision: u64,
    pub selected_guide: Option<TrackId>,
    pub track_count: usize,
    pub clip_count: usize,
    pub slice_count: usize,
    pub cluster_count: usize,
    pub max_observed_drift_samples: u64,
    pub worst_correlation_permille: i32,
    pub error_count: usize,
    pub warning_count: usize,
    pub info_count: usize,
    pub passed: bool,
    pub diagnostics: Vec<PhaseDiagnostic>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SyncEditCommand {
    pub operation: EditOperationKind,
    pub primary_sample: u64,
    pub secondary_sample: u64,
    pub delta_samples: i64,
    pub target_slice_id: Option<SliceId>,
    pub target_track_filter: Option<BTreeSet<TrackId>>,
    pub description_zh: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SyncEditResult {
    pub group_revision: u64,
    pub operation: EditOperationKind,
    pub affected_tracks: BTreeSet<TrackId>,
    pub affected_clips: BTreeSet<ClipId>,
    pub created_clip_ids: Vec<ClipId>,
    pub split_points: Vec<u64>,
    pub clamped_adjustments: usize,
    pub warnings_zh: Vec<String>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AlignmentPlan {
    pub guide_track_id: TrackId,
    pub segments: Vec<SyncSliceSegment>,
    pub clusters: Vec<CoincidenceCluster>,
    pub total_gap_samples: u64,
    pub total_overlap_samples: u64,
    pub max_shift_applied_samples: u64,
    pub rejected_shifts: usize,
    pub summary_zh: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GroupSnapshot {
    pub revision: u64,
    pub lock_state: GroupLockState,
    pub selected_guide: Option<TrackId>,
    pub slice_boundaries: Vec<SliceBoundary>,
    pub track_clip_counts: BTreeMap<TrackId, usize>,
    pub track_offsets: BTreeMap<TrackId, i64>,
    pub checksum_fnv64: u64,
}

pub fn validate_permille(field: &str, value: u16) -> Result<(), DrumGroupSpecError> {
    if value > 1000 {
        return Err(DrumGroupSpecError::InvalidPermille(
            field.to_string(),
            value,
        ));
    }
    Ok(())
}

pub fn phase_degrees_normalize(deg: i32) -> i32 {
    let mut d = deg % 360;
    if d > 180 {
        d -= 360;
    } else if d <= -180 {
        d += 360;
    }
    d
}

pub fn is_close_to_phase_inversion(degrees: i32, tolerance_deg: i32) -> bool {
    let norm = phase_degrees_normalize(degrees).abs();
    let tol = tolerance_deg.clamp(0, 90);
    norm >= 180 - tol
}

pub fn ms_to_samples(ms: f64, sample_rate_hz: u32) -> u64 {
    if !ms.is_finite() || ms <= 0.0 || sample_rate_hz == 0 {
        return 0;
    }
    let val = (ms * f64::from(sample_rate_hz)) / 1000.0;
    if !val.is_finite() || val <= 0.0 {
        return 0;
    }
    val.round() as u64
}

pub fn samples_to_ms(samples: u64, sample_rate_hz: u32) -> f64 {
    if sample_rate_hz == 0 {
        return 0.0;
    }
    (samples as f64 * 1000.0) / f64::from(sample_rate_hz)
}

pub fn clamp_crossfade_length(
    requested: u64,
    left_len: u64,
    right_len: u64,
    max_ratio_permille: u16,
) -> u64 {
    let ratio = u64::from(max_ratio_permille.min(500));
    let left_cap = left_len.saturating_mul(ratio) / 1000;
    let right_cap = right_len.saturating_mul(ratio) / 1000;
    let cap = left_cap.min(right_cap);
    requested.min(cap)
}

pub fn compute_swing_offset_samples(
    grid_index: u64,
    step_samples: u64,
    swing_permille: u16,
) -> i64 {
    if grid_index % 2 == 0 || swing_permille == 500 || step_samples == 0 {
        return 0;
    }
    let clamped = i64::from(swing_permille.min(1000));
    let delta_permille = clamped - 500;
    let max_shift = (step_samples as i64) / 2;
    (max_shift.saturating_mul(delta_permille)) / 500
}

pub fn compute_equal_power_gains_permille(
    position_permille: u16,
    shape: CrossfadeShape,
) -> (u16, u16) {
    let p = f64::from(position_permille.min(1000)) / 1000.0;
    let (fade_out, fade_in) = match shape {
        CrossfadeShape::EqualPower => {
            let angle = p * std::f64::consts::FRAC_PI_2;
            (angle.cos(), angle.sin())
        }
        CrossfadeShape::Linear => (1.0 - p, p),
        CrossfadeShape::FastStart => ((1.0 - p).powi(2), p.sqrt()),
        CrossfadeShape::SlowStart => ((1.0 - p).sqrt(), p.powi(2)),
        CrossfadeShape::SCurve => {
            let s = p * p * (3.0 - 2.0 * p);
            (1.0 - s, s)
        }
    };
    let out_pm = (fade_out.clamp(0.0, 1.0) * 1000.0).round() as u16;
    let in_pm = (fade_in.clamp(0.0, 1.0) * 1000.0).round() as u16;
    (out_pm, in_pm)
}

pub fn compute_fnv1a_64_step(mut hash: u64, bytes: &[u8]) -> u64 {
    let prime: u64 = 0x0000_0100_0000_01B3;
    for b in bytes {
        hash ^= u64::from(*b);
        hash = hash.wrapping_mul(prime);
    }
    hash
}

fn fnv1a_offset_basis() -> u64 {
    0xcbf2_9ce4_8422_2325
}

fn canonical_pair_key(a: TrackId, b: TrackId) -> (TrackId, TrackId) {
    if a <= b { (a, b) } else { (b, a) }
}

fn abs_diff_u64(a: u64, b: u64) -> u64 {
    if a >= b { a - b } else { b - a }
}

#[derive(Clone, Debug)]
pub struct PhaseLockedDrumGroup {
    id: GroupId,
    name: String,
    revision: u64,
    next_clip_id: u64,
    next_slice_id: u64,
    config: PhaseLockGroupConfig,
    tracks: BTreeMap<TrackId, DrumTrackMember>,
    stereo_pairs: BTreeMap<(TrackId, TrackId), StereoPairConstraint>,
    selected_guide: Option<TrackId>,
    slice_boundaries: Vec<SliceBoundary>,
    snapshots: BTreeMap<u64, GroupSnapshot>,
    track_backup_by_rev: BTreeMap<u64, BTreeMap<TrackId, DrumTrackMember>>,
}

impl PhaseLockedDrumGroup {
    pub fn new(id: GroupId, name: impl Into<String>) -> Result<Self, DrumGroupSpecError> {
        Self::with_config(id, name, PhaseLockGroupConfig::default())
    }

    pub fn with_config(
        id: GroupId,
        name: impl Into<String>,
        config: PhaseLockGroupConfig,
    ) -> Result<Self, DrumGroupSpecError> {
        let name_str = name.into();
        if name_str.trim().is_empty() {
            return Err(DrumGroupSpecError::EmptyName("group.name".to_string()));
        }
        config.validate()?;
        let mut group = Self {
            id,
            name: name_str,
            revision: 0,
            next_clip_id: 100_000,
            next_slice_id: 1,
            config,
            tracks: BTreeMap::new(),
            stereo_pairs: BTreeMap::new(),
            selected_guide: None,
            slice_boundaries: Vec::new(),
            snapshots: BTreeMap::new(),
            track_backup_by_rev: BTreeMap::new(),
        };
        group.record_snapshot_internal();
        Ok(group)
    }

    pub fn id(&self) -> GroupId {
        self.id
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn config(&self) -> &PhaseLockGroupConfig {
        &self.config
    }

    pub fn selected_guide_track(&self) -> Option<TrackId> {
        self.selected_guide
    }

    pub fn slice_boundaries(&self) -> &[SliceBoundary] {
        &self.slice_boundaries
    }

    pub fn tracks(&self) -> &BTreeMap<TrackId, DrumTrackMember> {
        &self.tracks
    }

    pub fn track_ids(&self) -> Vec<TrackId> {
        self.tracks.keys().copied().collect()
    }

    pub fn track(&self, id: TrackId) -> Option<&DrumTrackMember> {
        self.tracks.get(&id)
    }

    pub fn track_mut(&mut self, id: TrackId) -> Option<&mut DrumTrackMember> {
        self.tracks.get_mut(&id)
    }

    pub fn stereo_pairs(&self) -> &BTreeMap<(TrackId, TrackId), StereoPairConstraint> {
        &self.stereo_pairs
    }

    pub fn total_clip_count(&self) -> usize {
        self.tracks.values().map(|t| t.clips.len()).sum()
    }

    pub fn total_transient_count(&self) -> usize {
        self.tracks.values().map(|t| t.transients.len()).sum()
    }

    fn ensure_mutable(&self) -> Result<(), DrumGroupSpecError> {
        if !self.config.lock_state.allows_mutation() {
            return Err(DrumGroupSpecError::GroupFrozen(self.id));
        }
        Ok(())
    }

    fn bump_revision(&mut self) {
        self.revision = self.revision.saturating_add(1);
        self.record_snapshot_internal();
    }

    fn record_snapshot_internal(&mut self) {
        let snap = self.create_snapshot();
        self.snapshots.insert(self.revision, snap);
        self.track_backup_by_rev
            .insert(self.revision, self.tracks.clone());
        while self.snapshots.len() > 32 {
            if let Some(oldest_key) = self.snapshots.keys().next().copied() {
                self.snapshots.remove(&oldest_key);
                self.track_backup_by_rev.remove(&oldest_key);
            } else {
                break;
            }
        }
    }

    pub fn set_lock_state(&mut self, state: GroupLockState) {
        self.config.lock_state = state;
        self.bump_revision();
    }

    pub fn set_guide_strategy(
        &mut self,
        strategy: GuideSelectionStrategy,
    ) -> Result<(), DrumGroupSpecError> {
        self.ensure_mutable()?;
        self.config.guide_strategy = strategy;
        self.bump_revision();
        Ok(())
    }

    pub fn set_slice_mode(&mut self, mode: SyncSliceMode) -> Result<(), DrumGroupSpecError> {
        self.ensure_mutable()?;
        self.config.slice_mode = mode;
        self.bump_revision();
        Ok(())
    }

    pub fn update_quantize(
        &mut self,
        quantize: QuantizeSettings,
    ) -> Result<(), DrumGroupSpecError> {
        self.ensure_mutable()?;
        quantize.validate()?;
        self.config.quantize = quantize;
        self.bump_revision();
        Ok(())
    }

    pub fn update_crossfade_policy(
        &mut self,
        policy: CrossfadePolicy,
    ) -> Result<(), DrumGroupSpecError> {
        self.ensure_mutable()?;
        policy.validate()?;
        self.config.crossfade = policy;
        self.bump_revision();
        Ok(())
    }

    pub fn add_track(&mut self, mut track: DrumTrackMember) -> Result<(), DrumGroupSpecError> {
        self.ensure_mutable()?;
        if self.tracks.contains_key(&track.id) {
            return Err(DrumGroupSpecError::DuplicateTrack(track.id));
        }
        track.phase_calibration.validate()?;
        validate_permille(
            "bleed_sensitivity_permille",
            track.bleed_sensitivity_permille,
        )?;
        track.check_clip_overlaps()?;
        let mut clip_ids = BTreeSet::new();
        for c in &track.clips {
            if !clip_ids.insert(c.id) {
                return Err(DrumGroupSpecError::DuplicateClip(c.id));
            }
            if c.id.get() >= self.next_clip_id {
                self.next_clip_id = c.id.get().saturating_add(1);
            }
        }
        let mut tr_ids = BTreeSet::new();
        for t in &track.transients {
            t.validate()?;
            if !tr_ids.insert(t.id) {
                return Err(DrumGroupSpecError::DuplicateTransient(t.id));
            }
        }
        track.sort_clips_and_transients();
        self.tracks.insert(track.id, track);
        self.bump_revision();
        Ok(())
    }

    pub fn remove_track(&mut self, id: TrackId) -> Result<DrumTrackMember, DrumGroupSpecError> {
        self.ensure_mutable()?;
        let removed = self
            .tracks
            .remove(&id)
            .ok_or(DrumGroupSpecError::TrackNotFound(id))?;
        self.stereo_pairs.retain(|(l, r), _| *l != id && *r != id);
        if self.selected_guide == Some(id) {
            self.selected_guide = None;
        }
        self.bump_revision();
        Ok(removed)
    }

    pub fn add_stereo_pair(
        &mut self,
        constraint: StereoPairConstraint,
    ) -> Result<(), DrumGroupSpecError> {
        self.ensure_mutable()?;
        if constraint.left_track == constraint.right_track {
            return Err(DrumGroupSpecError::InvalidStereoPair(
                constraint.left_track,
                constraint.right_track,
            ));
        }
        if !self.tracks.contains_key(&constraint.left_track) {
            return Err(DrumGroupSpecError::TrackNotFound(constraint.left_track));
        }
        if !self.tracks.contains_key(&constraint.right_track) {
            return Err(DrumGroupSpecError::TrackNotFound(constraint.right_track));
        }
        let key = canonical_pair_key(constraint.left_track, constraint.right_track);
        if self.stereo_pairs.contains_key(&key) {
            return Err(DrumGroupSpecError::DuplicateStereoPair(key.0, key.1));
        }
        self.stereo_pairs.insert(key, constraint);
        self.bump_revision();
        Ok(())
    }

    pub fn remove_stereo_pair(
        &mut self,
        a: TrackId,
        b: TrackId,
    ) -> Result<StereoPairConstraint, DrumGroupSpecError> {
        self.ensure_mutable()?;
        let key = canonical_pair_key(a, b);
        let removed = self
            .stereo_pairs
            .remove(&key)
            .ok_or(DrumGroupSpecError::InvalidStereoPair(a, b))?;
        self.bump_revision();
        Ok(removed)
    }

    pub fn set_track_guide_pinned(
        &mut self,
        track_id: TrackId,
        pinned: bool,
    ) -> Result<(), DrumGroupSpecError> {
        self.ensure_mutable()?;
        let track = self
            .tracks
            .get_mut(&track_id)
            .ok_or(DrumGroupSpecError::TrackNotFound(track_id))?;
        if pinned && !track.is_guide_eligible {
            return Err(DrumGroupSpecError::GuideTrackIneligible(track_id));
        }
        track.is_guide_pinned = pinned;
        self.bump_revision();
        Ok(())
    }

    pub fn set_track_guide_eligible(
        &mut self,
        track_id: TrackId,
        eligible: bool,
    ) -> Result<(), DrumGroupSpecError> {
        self.ensure_mutable()?;
        let track = self
            .tracks
            .get_mut(&track_id)
            .ok_or(DrumGroupSpecError::TrackNotFound(track_id))?;
        track.is_guide_eligible = eligible;
        if !eligible {
            track.is_guide_pinned = false;
            if self.selected_guide == Some(track_id) {
                self.selected_guide = None;
            }
        }
        self.bump_revision();
        Ok(())
    }

    pub fn set_track_polarity(
        &mut self,
        track_id: TrackId,
        polarity: PolarityMode,
    ) -> Result<(), DrumGroupSpecError> {
        self.ensure_mutable()?;
        let track = self
            .tracks
            .get_mut(&track_id)
            .ok_or(DrumGroupSpecError::TrackNotFound(track_id))?;
        track.phase_calibration.polarity = polarity;
        self.bump_revision();
        Ok(())
    }

    pub fn set_track_acoustic_delay(
        &mut self,
        track_id: TrackId,
        delay_samples: i64,
    ) -> Result<(), DrumGroupSpecError> {
        self.ensure_mutable()?;
        if delay_samples.unsigned_abs() > self.config.max_auto_shift_samples {
            return Err(DrumGroupSpecError::ExcessiveAcousticDelay(
                track_id,
                delay_samples,
                self.config.max_auto_shift_samples,
            ));
        }
        let track = self
            .tracks
            .get_mut(&track_id)
            .ok_or(DrumGroupSpecError::TrackNotFound(track_id))?;
        track.phase_calibration.acoustic_delay_samples = delay_samples;
        self.bump_revision();
        Ok(())
    }

    pub fn set_track_correlation(
        &mut self,
        track_id: TrackId,
        correlation_permille: i32,
        phase_degrees: i32,
    ) -> Result<(), DrumGroupSpecError> {
        self.ensure_mutable()?;
        if !(-1000..=1000).contains(&correlation_permille) {
            return Err(DrumGroupSpecError::InvalidCorrelation(correlation_permille));
        }
        let track = self
            .tracks
            .get_mut(&track_id)
            .ok_or(DrumGroupSpecError::TrackNotFound(track_id))?;
        track.phase_calibration.correlation_permille = correlation_permille;
        track.phase_calibration.phase_degrees = phase_degrees_normalize(phase_degrees);
        self.bump_revision();
        Ok(())
    }

    pub fn add_clip(&mut self, clip: DrumClipRegion) -> Result<(), DrumGroupSpecError> {
        self.ensure_mutable()?;
        if clip.timeline_span.is_empty() {
            return Err(DrumGroupSpecError::InvalidSampleSpan(
                clip.timeline_span.start,
                clip.timeline_span.end,
            ));
        }
        let track = self
            .tracks
            .get_mut(&clip.track_id)
            .ok_or(DrumGroupSpecError::TrackNotFound(clip.track_id))?;
        if track.clips.iter().any(|c| c.id == clip.id) {
            return Err(DrumGroupSpecError::DuplicateClip(clip.id));
        }
        for existing in &track.clips {
            if existing.timeline_span.overlaps(clip.timeline_span) {
                return Err(DrumGroupSpecError::OverlappingClips(
                    clip.track_id,
                    existing.id,
                    clip.id,
                ));
            }
        }
        if clip.id.get() >= self.next_clip_id {
            self.next_clip_id = clip.id.get().saturating_add(1);
        }
        track.clips.push(clip);
        track.sort_clips_and_transients();
        self.bump_revision();
        Ok(())
    }

    pub fn remove_clip(
        &mut self,
        track_id: TrackId,
        clip_id: ClipId,
    ) -> Result<DrumClipRegion, DrumGroupSpecError> {
        self.ensure_mutable()?;
        let track = self
            .tracks
            .get_mut(&track_id)
            .ok_or(DrumGroupSpecError::TrackNotFound(track_id))?;
        let idx = track
            .clips
            .iter()
            .position(|c| c.id == clip_id)
            .ok_or(DrumGroupSpecError::ClipNotFound(clip_id))?;
        let removed = track.clips.remove(idx);
        self.bump_revision();
        Ok(removed)
    }

    pub fn add_transient(&mut self, marker: TransientMarker) -> Result<(), DrumGroupSpecError> {
        self.ensure_mutable()?;
        marker.validate()?;
        let track = self
            .tracks
            .get_mut(&marker.track_id)
            .ok_or(DrumGroupSpecError::TrackNotFound(marker.track_id))?;
        if track.transients.iter().any(|t| t.id == marker.id) {
            return Err(DrumGroupSpecError::DuplicateTransient(marker.id));
        }
        track.transients.push(marker);
        track.sort_clips_and_transients();
        self.bump_revision();
        Ok(())
    }

    pub fn remove_transient(
        &mut self,
        track_id: TrackId,
        transient_id: TransientId,
    ) -> Result<TransientMarker, DrumGroupSpecError> {
        self.ensure_mutable()?;
        let track = self
            .tracks
            .get_mut(&track_id)
            .ok_or(DrumGroupSpecError::TrackNotFound(track_id))?;
        let idx = track
            .transients
            .iter()
            .position(|t| t.id == transient_id)
            .ok_or(DrumGroupSpecError::TransientNotFound(transient_id))?;
        let removed = track.transients.remove(idx);
        self.bump_revision();
        Ok(removed)
    }

    pub fn clear_transients(&mut self, track_id: TrackId) -> Result<usize, DrumGroupSpecError> {
        self.ensure_mutable()?;
        let track = self
            .tracks
            .get_mut(&track_id)
            .ok_or(DrumGroupSpecError::TrackNotFound(track_id))?;
        let removed = track.transients.len();
        track.transients.clear();
        self.bump_revision();
        Ok(removed)
    }

    pub fn switch_group_take(&mut self, take_id: TakeId) -> Result<usize, DrumGroupSpecError> {
        self.ensure_mutable()?;
        if self.tracks.is_empty() {
            return Err(DrumGroupSpecError::EmptyGroup(self.id));
        }
        let mut updated = 0usize;
        for track in self.tracks.values_mut() {
            track.active_take_id = take_id;
            for clip in &mut track.clips {
                clip.take_id = take_id;
                updated = updated.saturating_add(1);
            }
        }
        self.bump_revision();
        Ok(updated)
    }

    pub fn evaluate_guide_candidates(&self) -> Vec<GuideTrackScore> {
        let mut scores = Vec::new();
        for track in self.tracks.values() {
            let priority_score = u64::from(track.effective_guide_priority());
            let mean_conf = track.mean_transient_confidence_permille();
            let transient_count = track.transients.len();
            let density_bonus = (transient_count.min(64) as u64) * 8;
            let bleed_penalty = u64::from(track.bleed_sensitivity_permille) / 4;
            let confidence_score = u64::from(mean_conf) + density_bonus;

            let total_score = if !track.is_guide_eligible {
                0
            } else {
                match self.config.guide_strategy {
                    GuideSelectionStrategy::PriorityRank => {
                        priority_score * 10 + u64::from(mean_conf)
                    }
                    GuideSelectionStrategy::HighestTransientConfidence => {
                        confidence_score * 10 + priority_score
                    }
                    GuideSelectionStrategy::WeightedComposite => {
                        let weighted = (priority_score * 55 + u64::from(mean_conf) * 45) / 100;
                        weighted
                            .saturating_add(density_bonus)
                            .saturating_sub(bleed_penalty)
                    }
                    GuideSelectionStrategy::ManualPinned => {
                        if track.is_guide_pinned {
                            1_000_000 + priority_score
                        } else {
                            priority_score
                        }
                    }
                }
            };

            let reason_zh = if !track.is_guide_eligible {
                "已排除出主参考轨候选集".to_string()
            } else if track.is_guide_pinned {
                "用户手动锁定为主参考轨".to_string()
            } else if transient_count == 0 {
                "尚无瞬态标记，仅依赖角色优先级".to_string()
            } else {
                format!(
                    "角色={}，优先级={}，瞬态数={}，平均置信度={}",
                    track.role.label_zh(),
                    priority_score,
                    transient_count,
                    mean_conf
                )
            };

            scores.push(GuideTrackScore {
                track_id: track.id,
                role: track.role,
                total_score,
                priority_score,
                confidence_score,
                transient_count,
                mean_confidence_permille: mean_conf,
                is_pinned: track.is_guide_pinned,
                eligible: track.is_guide_eligible,
                reason_zh,
            });
        }
        scores.sort_by_key(|s| {
            (
                std::cmp::Reverse(s.eligible),
                std::cmp::Reverse(s.is_pinned),
                std::cmp::Reverse(s.total_score),
                s.track_id,
            )
        });
        scores
    }

    pub fn select_guide_track(&mut self) -> Result<TrackId, DrumGroupSpecError> {
        self.ensure_mutable()?;
        if self.tracks.is_empty() {
            return Err(DrumGroupSpecError::EmptyGroup(self.id));
        }
        let pinned: Vec<TrackId> = self
            .tracks
            .values()
            .filter(|t| t.is_guide_pinned)
            .map(|t| t.id)
            .collect();
        if pinned.len() > 1 {
            return Err(DrumGroupSpecError::MultipleManualGuides(pinned));
        }
        if let Some(pin_id) = pinned.first().copied() {
            let eligible = match self.tracks.get(&pin_id) {
                Some(t) => t.is_guide_eligible,
                None => false,
            };
            if !eligible {
                return Err(DrumGroupSpecError::GuideTrackIneligible(pin_id));
            }
            self.selected_guide = Some(pin_id);
            self.bump_revision();
            return Ok(pin_id);
        }
        if self.config.guide_strategy == GuideSelectionStrategy::ManualPinned {
            return Err(DrumGroupSpecError::MissingGuideTrack(self.id));
        }
        let candidates = self.evaluate_guide_candidates();
        let chosen = candidates
            .into_iter()
            .find(|c| c.eligible)
            .ok_or(DrumGroupSpecError::MissingGuideTrack(self.id))?;
        self.selected_guide = Some(chosen.track_id);
        self.bump_revision();
        Ok(chosen.track_id)
    }

    pub fn explain_guide_selection_zh(&self) -> String {
        let candidates = self.evaluate_guide_candidates();
        match self.selected_guide {
            Some(gid) => {
                if let Some(score) = candidates.iter().find(|c| c.track_id == gid) {
                    format!(
                        "当前主参考轨：{}（{}），策略：{}，得分：{}，说明：{}",
                        gid,
                        score.role.label_zh(),
                        self.config.guide_strategy.label_zh(),
                        score.total_score,
                        score.reason_zh
                    )
                } else {
                    format!("当前主参考轨：{}（轨道已不存在）", gid)
                }
            }
            None => "当前尚未选定主参考轨".to_string(),
        }
    }

    pub fn detect_coincidence_clusters(
        &self,
    ) -> Result<Vec<CoincidenceCluster>, DrumGroupSpecError> {
        if self.tracks.is_empty() {
            return Err(DrumGroupSpecError::EmptyGroup(self.id));
        }
        let guide_id = match self.selected_guide {
            Some(id) if self.tracks.contains_key(&id) => id,
            _ => return Err(DrumGroupSpecError::MissingGuideTrack(self.id)),
        };
        let window = self.config.coincidence_window_samples;
        let guide_track = match self.tracks.get(&guide_id) {
            Some(t) => t,
            None => return Err(DrumGroupSpecError::TrackNotFound(guide_id)),
        };
        let mut clusters = Vec::new();
        for gt in &guide_track.transients {
            if gt.confidence_permille < self.config.min_guide_confidence_permille
                && !gt.is_user_locked
            {
                continue;
            }
            let mut supporting = BTreeSet::new();
            supporting.insert(guide_id);
            let mut offset_sum: i128 = 0;
            let mut offset_count: i128 = 0;
            let mut conf_sum: u64 = u64::from(gt.confidence_permille);
            let mut conf_count: u64 = 1;

            for (tid, track) in &self.tracks {
                if *tid == guide_id {
                    continue;
                }
                let mut best_match: Option<&TransientMarker> = None;
                let mut best_dist = u64::MAX;
                for m in &track.transients {
                    let dist = abs_diff_u64(m.sample_pos, gt.sample_pos);
                    if dist <= window && dist < best_dist {
                        best_dist = dist;
                        best_match = Some(m);
                    }
                }
                if let Some(m) = best_match {
                    supporting.insert(*tid);
                    let diff = gt.sample_pos as i128 - m.sample_pos as i128;
                    offset_sum += diff;
                    offset_count += 1;
                    conf_sum += u64::from(m.confidence_permille);
                    conf_count += 1;
                }
            }

            if supporting.len() >= self.config.min_cluster_support_count {
                let suggested = if offset_count > 0 {
                    (offset_sum / offset_count) as i64
                } else {
                    0
                };
                let avg_conf = (conf_sum / conf_count) as u16;
                let kind = if gt.is_user_locked {
                    AlignmentAnchorKind::ManualOverride
                } else if supporting.len() >= 3 {
                    AlignmentAnchorKind::CoincidenceCluster
                } else {
                    AlignmentAnchorKind::GuidePrimary
                };
                clusters.push(CoincidenceCluster {
                    anchor_sample: gt.sample_pos,
                    window_radius_samples: window,
                    supporting_tracks: supporting,
                    guide_hit_id: Some(gt.id),
                    confidence_permille: avg_conf,
                    suggested_shift_samples: suggested,
                    anchor_kind: kind,
                });
            }
        }
        Ok(clusters)
    }

    pub fn estimate_acoustic_delay_from_transients(
        &self,
        target_track_id: TrackId,
    ) -> Result<Option<i64>, DrumGroupSpecError> {
        let guide_id = self
            .selected_guide
            .ok_or(DrumGroupSpecError::MissingGuideTrack(self.id))?;
        if target_track_id == guide_id {
            return Ok(Some(0));
        }
        let guide_track = self
            .tracks
            .get(&guide_id)
            .ok_or(DrumGroupSpecError::TrackNotFound(guide_id))?;
        let target_track = self
            .tracks
            .get(&target_track_id)
            .ok_or(DrumGroupSpecError::TrackNotFound(target_track_id))?;
        let search_window = self.config.max_auto_shift_samples;
        let mut diffs = Vec::new();
        for gt in &guide_track.transients {
            if gt.confidence_permille < self.config.min_guide_confidence_permille
                && !gt.is_user_locked
            {
                continue;
            }
            let mut closest_diff: Option<(u64, i64)> = None;
            for tm in &target_track.transients {
                let dist = abs_diff_u64(tm.sample_pos, gt.sample_pos);
                if dist <= search_window {
                    let signed = tm.sample_pos as i64 - gt.sample_pos as i64;
                    let replace = match closest_diff {
                        None => true,
                        Some((best_d, _)) => dist < best_d,
                    };
                    if replace {
                        closest_diff = Some((dist, signed));
                    }
                }
            }
            if let Some((_, signed)) = closest_diff {
                diffs.push(signed);
            }
        }
        if diffs.is_empty() {
            return Ok(None);
        }
        diffs.sort();
        let mid = diffs.len() / 2;
        Ok(Some(diffs[mid]))
    }

    pub fn apply_estimated_delays_from_guide(
        &mut self,
    ) -> Result<BTreeMap<TrackId, i64>, DrumGroupSpecError> {
        self.ensure_mutable()?;
        let guide_id = self
            .selected_guide
            .ok_or(DrumGroupSpecError::MissingGuideTrack(self.id))?;
        let ids: Vec<TrackId> = self.tracks.keys().copied().collect();
        let mut applied = BTreeMap::new();
        for tid in ids {
            if tid == guide_id {
                continue;
            }
            if let Some(est) = self.estimate_acoustic_delay_from_transients(tid)? {
                if let Some(t) = self.tracks.get_mut(&tid) {
                    t.phase_calibration.acoustic_delay_samples = est;
                    t.phase_calibration.calibrated_by_reference = Some(guide_id);
                    applied.insert(tid, est);
                }
            }
        }
        if !applied.is_empty() {
            self.bump_revision();
        }
        Ok(applied)
    }

    pub fn evaluate_pairwise_phase_drift(&self) -> Vec<PhaseDiagnostic> {
        let mut out = Vec::new();
        let ids: Vec<TrackId> = self.tracks.keys().copied().collect();
        for i in 0..ids.len() {
            for j in (i + 1)..ids.len() {
                let Some(a) = self.tracks.get(&ids[i]) else {
                    continue;
                };
                let Some(b) = self.tracks.get(&ids[j]) else {
                    continue;
                };
                if !a.role.is_phase_critical_pair_with(b.role) {
                    continue;
                }
                let drift = abs_diff_u64(
                    a.phase_calibration.acoustic_delay_samples.unsigned_abs(),
                    b.phase_calibration.acoustic_delay_samples.unsigned_abs(),
                );
                let signed_drift = (a.phase_calibration.acoustic_delay_samples
                    - b.phase_calibration.acoustic_delay_samples)
                    .unsigned_abs();
                let effective_drift = signed_drift.max(drift);
                if effective_drift > self.config.max_allowed_intertrack_drift_samples {
                    out.push(PhaseDiagnostic {
                        code: "DRIFT_EXCEEDS_LIMIT".to_string(),
                        severity: HealthSeverity::Warning,
                        track_id: Some(a.id),
                        related_track_id: Some(b.id),
                        sample_pos: None,
                        message_zh: format!(
                            "相位关键轨对 {} 与 {} 声学时差 {} 采样，超过阈值 {}",
                            a.name,
                            b.name,
                            effective_drift,
                            self.config.max_allowed_intertrack_drift_samples
                        ),
                    });
                }
                if a.role.recommended_polarity_invert_with(b.role)
                    && a.phase_calibration.polarity == b.phase_calibration.polarity
                {
                    out.push(PhaseDiagnostic {
                        code: "POLARITY_PAIR_HINT".to_string(),
                        severity: HealthSeverity::Info,
                        track_id: Some(a.id),
                        related_track_id: Some(b.id),
                        sample_pos: None,
                        message_zh: format!(
                            "建议检查 {} 与 {} 的相对极性（通常其中一轨需反相）",
                            a.name, b.name
                        ),
                    });
                }
            }
        }
        out
    }

    pub fn recommend_polarity_inversions(&self) -> Vec<(TrackId, String)> {
        let mut recs = Vec::new();
        for track in self.tracks.values() {
            let class = track.phase_calibration.classify_drift(
                self.config.polarity_correlation_warning_permille,
                self.config.polarity_correlation_error_permille,
            );
            if matches!(
                class,
                DriftClassification::PolarityInverted
                    | DriftClassification::SeverePhaseCancellation
            ) {
                recs.push((
                    track.id,
                    format!(
                        "轨道 {}（{}）相关性为 {}‰，状态为{}，建议翻转极性",
                        track.name,
                        track.role.label_zh(),
                        track.phase_calibration.correlation_permille,
                        class.label_zh()
                    ),
                ));
            }
        }
        recs
    }

    pub fn compute_grid_step_samples(&self) -> Result<u64, DrumGroupSpecError> {
        let bpm = f64::from(self.config.quantize.bpm_milli) / 1000.0;
        if bpm <= 0.0 {
            return Err(DrumGroupSpecError::InvalidTempo(
                self.config.quantize.bpm_milli,
            ));
        }
        let samples_per_beat = (f64::from(self.config.sample_rate_hz) * 60.0) / bpm;
        let (sub_num, sub_den) = self.config.quantize.resolution.subdivisions_per_beat();
        let step = (samples_per_beat * (sub_den as f64)) / (sub_num as f64);
        let rounded = step.round() as u64;
        if rounded == 0 {
            return Err(DrumGroupSpecError::NonPositiveGridStep);
        }
        Ok(rounded)
    }

    pub fn nearest_grid_sample(&self, sample_pos: u64) -> Result<u64, DrumGroupSpecError> {
        let step = self.compute_grid_step_samples()?;
        let base_idx = sample_pos / step;
        let rem = sample_pos % step;
        let chosen_idx = if rem * 2 >= step {
            base_idx.saturating_add(1)
        } else {
            base_idx
        };
        let base_sample = chosen_idx.saturating_mul(step);
        let swing_off =
            compute_swing_offset_samples(chosen_idx, step, self.config.quantize.swing_permille);
        if swing_off >= 0 {
            Ok(base_sample.saturating_add(swing_off as u64))
        } else {
            Ok(base_sample.saturating_sub(swing_off.unsigned_abs()))
        }
    }

    pub fn build_slice_boundaries_from_guide(&mut self) -> Result<usize, DrumGroupSpecError> {
        self.ensure_mutable()?;
        let guide_id = self
            .selected_guide
            .ok_or(DrumGroupSpecError::MissingGuideTrack(self.id))?;
        let guide_track = self
            .tracks
            .get(&guide_id)
            .ok_or(DrumGroupSpecError::TrackNotFound(guide_id))?;
        let min_conf = self.config.min_guide_confidence_permille;
        let mut positions =
            BTreeMap::<u64, (AlignmentAnchorKind, Option<TransientId>, bool)>::new();
        for t in &guide_track.transients {
            if t.confidence_permille >= min_conf || t.is_user_locked {
                let kind = if t.is_user_locked {
                    AlignmentAnchorKind::ManualOverride
                } else if t.confidence_permille >= 800 {
                    AlignmentAnchorKind::GuidePrimary
                } else {
                    AlignmentAnchorKind::GuideSecondary
                };
                positions.insert(t.sample_pos, (kind, Some(t.id), t.is_user_locked));
            }
        }
        self.slice_boundaries.clear();
        for (pos, (kind, tid, locked)) in positions {
            let sid = SliceId::new(self.next_slice_id);
            self.next_slice_id = self.next_slice_id.saturating_add(1);
            self.slice_boundaries.push(SliceBoundary {
                id: sid,
                sample_pos: pos,
                anchor_kind: kind,
                source_transient_id: tid,
                locked,
                label: format!("切片-{}", sid),
            });
        }
        let count = self.slice_boundaries.len();
        self.bump_revision();
        Ok(count)
    }

    pub fn add_manual_slice_boundary(
        &mut self,
        sample_pos: u64,
        label: impl Into<String>,
    ) -> Result<SliceId, DrumGroupSpecError> {
        self.ensure_mutable()?;
        if self
            .slice_boundaries
            .iter()
            .any(|b| b.sample_pos == sample_pos)
        {
            return Err(DrumGroupSpecError::PhaseLockViolation(format!(
                "采样位置 {} 已存在切片边界",
                sample_pos
            )));
        }
        let sid = SliceId::new(self.next_slice_id);
        self.next_slice_id = self.next_slice_id.saturating_add(1);
        self.slice_boundaries.push(SliceBoundary {
            id: sid,
            sample_pos,
            anchor_kind: AlignmentAnchorKind::ManualOverride,
            source_transient_id: None,
            locked: true,
            label: label.into(),
        });
        self.slice_boundaries.sort_by_key(|b| (b.sample_pos, b.id));
        self.bump_revision();
        Ok(sid)
    }

    pub fn remove_slice_boundary(&mut self, slice_id: SliceId) -> Result<(), DrumGroupSpecError> {
        self.ensure_mutable()?;
        let idx = self
            .slice_boundaries
            .iter()
            .position(|b| b.id == slice_id)
            .ok_or(DrumGroupSpecError::SliceNotFound(slice_id))?;
        self.slice_boundaries.remove(idx);
        self.bump_revision();
        Ok(())
    }

    pub fn build_alignment_plan(&self) -> Result<AlignmentPlan, DrumGroupSpecError> {
        let guide_id = self
            .selected_guide
            .ok_or(DrumGroupSpecError::MissingGuideTrack(self.id))?;
        let clusters = self.detect_coincidence_clusters()?;
        let mut sorted = self.slice_boundaries.clone();
        sorted.sort_by_key(|b| (b.sample_pos, b.id));
        let mut segments: Vec<SyncSliceSegment> = Vec::new();
        let mut total_gap = 0u64;
        let mut total_overlap = 0u64;
        let mut max_shift = 0u64;
        let mut rejected = 0usize;

        for pair in sorted.windows(2) {
            let start = pair[0].sample_pos;
            let end = pair[1].sample_pos;
            if start >= end {
                continue;
            }
            let original_span = SampleSpan::new(start, end)?;
            let raw_shift = match self.config.slice_mode {
                SyncSliceMode::HardLock | SyncSliceMode::TransientSnapOnly => 0,
                SyncSliceMode::FollowWithOffset => {
                    if let Some(c) = clusters
                        .iter()
                        .find(|c| abs_diff_u64(c.anchor_sample, start) <= c.window_radius_samples)
                    {
                        c.suggested_shift_samples
                    } else {
                        0
                    }
                }
                SyncSliceMode::QuantizeToGrid => {
                    let target_grid = self.nearest_grid_sample(start)?;
                    let diff = target_grid as i64 - start as i64;
                    let pocket = self.config.quantize.preserve_groove_pocket_samples as i64;
                    if diff.abs() <= pocket {
                        0
                    } else {
                        (diff.saturating_mul(i64::from(self.config.quantize.strength_permille)))
                            / 1000
                    }
                }
            };

            let (applied_shift, was_rejected) =
                if raw_shift.unsigned_abs() > self.config.quantize.max_shift_samples {
                    rejected = rejected.saturating_add(1);
                    (0, true)
                } else {
                    (raw_shift, false)
                };
            if applied_shift.unsigned_abs() > max_shift {
                max_shift = applied_shift.unsigned_abs();
            }

            let target_span = original_span.shift_clamped(applied_shift);
            let req_fade = self.config.crossfade.default_fade_samples;
            let clamped_fade = clamp_crossfade_length(
                req_fade,
                target_span.len(),
                target_span.len(),
                self.config.crossfade.max_fade_ratio_permille,
            );
            let fade_clamped = clamped_fade < req_fade;
            let (requires_gap_fill, fill_policy) = if let Some(prev) = segments.last() {
                let prev_end = prev.target_span.end;
                if target_span.start > prev_end {
                    let gap = target_span.start - prev_end;
                    total_gap = total_gap.saturating_add(gap);
                    (true, TimeStretchPolicy::GapFillRepeatTail)
                } else if target_span.start < prev_end {
                    let overlap = prev_end - target_span.start;
                    total_overlap = total_overlap.saturating_add(overlap);
                    (false, TimeStretchPolicy::CrossfadeBridge)
                } else {
                    (false, TimeStretchPolicy::DisablePreserveTransient)
                }
            } else if was_rejected {
                (false, TimeStretchPolicy::ZeroCrossingShiftOnly)
            } else {
                (false, TimeStretchPolicy::DisablePreserveTransient)
            };

            segments.push(SyncSliceSegment {
                id: pair[0].id,
                original_span,
                target_span,
                fade_in_samples: clamped_fade,
                fade_out_samples: clamped_fade,
                fade_shape: self.config.crossfade.shape,
                shift_samples: applied_shift,
                fill_policy,
                requires_gap_fill,
                crossfade_clamped: fade_clamped,
            });
        }

        let summary_zh = format!(
            "主参考轨={}，切片段={}，重合簇={}，最大平移={}采样，超限拒绝={}",
            guide_id,
            segments.len(),
            clusters.len(),
            max_shift,
            rejected
        );

        Ok(AlignmentPlan {
            guide_track_id: guide_id,
            segments,
            clusters,
            total_gap_samples: total_gap,
            total_overlap_samples: total_overlap,
            max_shift_applied_samples: max_shift,
            rejected_shifts: rejected,
            summary_zh,
        })
    }

    pub fn resolve_gap_fill_spans(plan: &AlignmentPlan) -> Vec<SampleSpan> {
        let mut gaps = Vec::new();
        for pair in plan.segments.windows(2) {
            let end_a = pair[0].target_span.end;
            let start_b = pair[1].target_span.start;
            if start_b > end_a {
                if let Ok(span) = SampleSpan::new(end_a, start_b) {
                    gaps.push(span);
                }
            }
        }
        gaps
    }

    pub fn apply_group_split(
        &mut self,
        sample_pos: u64,
    ) -> Result<SyncEditResult, DrumGroupSpecError> {
        self.ensure_mutable()?;
        if self.tracks.is_empty() {
            return Err(DrumGroupSpecError::EmptyGroup(self.id));
        }
        let mut affected_tracks = BTreeSet::new();
        let mut affected_clips = BTreeSet::new();
        let mut created_ids = Vec::new();
        let mut clamped_adjustments = 0usize;
        let mut warnings_zh = Vec::new();
        let fade_req = self.config.crossfade.default_fade_samples;
        let max_ratio = self.config.crossfade.max_fade_ratio_permille;
        let shape = self.config.crossfade.shape;

        for (tid, track) in &mut self.tracks {
            let mut new_clips = Vec::new();
            let mut split_happened = false;
            for clip in track.clips.drain(..) {
                if clip.timeline_span.contains_strict_interior(sample_pos) {
                    if clip.locked {
                        warnings_zh.push(format!("片段 {} 已锁定，跳过切片", clip.id));
                        new_clips.push(clip);
                        continue;
                    }
                    let (left_span, right_span) = clip.timeline_span.split_at(sample_pos)?;
                    let fade_len = clamp_crossfade_length(
                        fade_req,
                        left_span.len(),
                        right_span.len(),
                        max_ratio,
                    );
                    if fade_len < fade_req {
                        clamped_adjustments = clamped_adjustments.saturating_add(1);
                    }
                    let mut left = clip.clone();
                    left.timeline_span = left_span;
                    left.fade_out_samples = fade_len;
                    left.fade_shape = shape;

                    let right_id = ClipId::new(self.next_clip_id);
                    self.next_clip_id = self.next_clip_id.saturating_add(1);
                    let right = DrumClipRegion {
                        id: right_id,
                        track_id: clip.track_id,
                        take_id: clip.take_id,
                        timeline_span: right_span,
                        source_offset: clip.source_offset.saturating_add(left_span.len()),
                        fade_in_samples: fade_len,
                        fade_out_samples: clip.fade_out_samples,
                        fade_shape: shape,
                        gain_tenth_db: clip.gain_tenth_db,
                        muted: clip.muted,
                        locked: clip.locked,
                    };
                    affected_clips.insert(clip.id);
                    affected_clips.insert(right_id);
                    created_ids.push(right_id);
                    new_clips.push(left);
                    new_clips.push(right);
                    split_happened = true;
                } else {
                    new_clips.push(clip);
                }
            }
            if split_happened {
                affected_tracks.insert(*tid);
            }
            track.clips = new_clips;
            track.sort_clips_and_transients();
        }

        if affected_tracks.is_empty() {
            return Err(DrumGroupSpecError::PhaseLockViolation(format!(
                "采样位置 {} 未命中任何可切片的片段内部",
                sample_pos
            )));
        }

        self.bump_revision();
        Ok(SyncEditResult {
            group_revision: self.revision,
            operation: EditOperationKind::Split,
            affected_tracks,
            affected_clips,
            created_clip_ids: created_ids,
            split_points: vec![sample_pos],
            clamped_adjustments,
            warnings_zh,
        })
    }

    pub fn apply_group_move(
        &mut self,
        delta_samples: i64,
    ) -> Result<SyncEditResult, DrumGroupSpecError> {
        self.ensure_mutable()?;
        if self.tracks.is_empty() {
            return Err(DrumGroupSpecError::EmptyGroup(self.id));
        }
        let mut affected_tracks = BTreeSet::new();
        let mut affected_clips = BTreeSet::new();
        let mut clamped_adjustments = 0usize;
        for (tid, track) in &mut self.tracks {
            if track.clips.is_empty() {
                continue;
            }
            for clip in &mut track.clips {
                let prev_start = clip.timeline_span.start;
                let shifted = clip.timeline_span.shift_clamped(delta_samples);
                if delta_samples < 0 && prev_start < delta_samples.unsigned_abs() {
                    clamped_adjustments = clamped_adjustments.saturating_add(1);
                }
                clip.timeline_span = shifted;
                affected_clips.insert(clip.id);
            }
            for tr in &mut track.transients {
                if delta_samples >= 0 {
                    tr.sample_pos = tr.sample_pos.saturating_add(delta_samples as u64);
                } else {
                    tr.sample_pos = tr.sample_pos.saturating_sub(delta_samples.unsigned_abs());
                }
            }
            track.sort_clips_and_transients();
            affected_tracks.insert(*tid);
        }
        for b in &mut self.slice_boundaries {
            if delta_samples >= 0 {
                b.sample_pos = b.sample_pos.saturating_add(delta_samples as u64);
            } else {
                b.sample_pos = b.sample_pos.saturating_sub(delta_samples.unsigned_abs());
            }
        }
        self.bump_revision();
        Ok(SyncEditResult {
            group_revision: self.revision,
            operation: EditOperationKind::Move,
            affected_tracks,
            affected_clips,
            created_clip_ids: Vec::new(),
            split_points: Vec::new(),
            clamped_adjustments,
            warnings_zh: Vec::new(),
        })
    }

    pub fn apply_group_slip(
        &mut self,
        delta_samples: i64,
    ) -> Result<SyncEditResult, DrumGroupSpecError> {
        self.ensure_mutable()?;
        let mut affected_tracks = BTreeSet::new();
        let mut affected_clips = BTreeSet::new();
        let mut clamped_adjustments = 0usize;
        for (tid, track) in &mut self.tracks {
            for clip in &mut track.clips {
                if clip.locked {
                    continue;
                }
                if delta_samples >= 0 {
                    clip.source_offset = clip.source_offset.saturating_add(delta_samples as u64);
                } else {
                    let abs = delta_samples.unsigned_abs();
                    if clip.source_offset < abs {
                        clamped_adjustments = clamped_adjustments.saturating_add(1);
                    }
                    clip.source_offset = clip.source_offset.saturating_sub(abs);
                }
                affected_clips.insert(clip.id);
                affected_tracks.insert(*tid);
            }
        }
        self.bump_revision();
        Ok(SyncEditResult {
            group_revision: self.revision,
            operation: EditOperationKind::Slip,
            affected_tracks,
            affected_clips,
            created_clip_ids: Vec::new(),
            split_points: Vec::new(),
            clamped_adjustments,
            warnings_zh: Vec::new(),
        })
    }

    pub fn apply_group_trim_start(
        &mut self,
        new_start_sample: u64,
    ) -> Result<SyncEditResult, DrumGroupSpecError> {
        self.ensure_mutable()?;
        let mut affected_tracks = BTreeSet::new();
        let mut affected_clips = BTreeSet::new();
        let mut warnings_zh = Vec::new();
        for (tid, track) in &mut self.tracks {
            for clip in &mut track.clips {
                if clip
                    .timeline_span
                    .contains_strict_interior(new_start_sample)
                {
                    let delta = new_start_sample - clip.timeline_span.start;
                    clip.timeline_span.start = new_start_sample;
                    clip.source_offset = clip.source_offset.saturating_add(delta);
                    affected_clips.insert(clip.id);
                    affected_tracks.insert(*tid);
                } else if new_start_sample >= clip.timeline_span.end {
                    warnings_zh.push(format!("裁剪起点超出片段 {} 终点，已跳过", clip.id));
                }
            }
            track.sort_clips_and_transients();
        }
        self.bump_revision();
        Ok(SyncEditResult {
            group_revision: self.revision,
            operation: EditOperationKind::TrimStart,
            affected_tracks,
            affected_clips,
            created_clip_ids: Vec::new(),
            split_points: vec![new_start_sample],
            clamped_adjustments: 0,
            warnings_zh,
        })
    }

    pub fn apply_group_trim_end(
        &mut self,
        new_end_sample: u64,
    ) -> Result<SyncEditResult, DrumGroupSpecError> {
        self.ensure_mutable()?;
        let mut affected_tracks = BTreeSet::new();
        let mut affected_clips = BTreeSet::new();
        let mut warnings_zh = Vec::new();
        for (tid, track) in &mut self.tracks {
            for clip in &mut track.clips {
                if clip.timeline_span.contains_strict_interior(new_end_sample) {
                    clip.timeline_span.end = new_end_sample;
                    affected_clips.insert(clip.id);
                    affected_tracks.insert(*tid);
                } else if new_end_sample <= clip.timeline_span.start {
                    warnings_zh.push(format!("裁剪终点早于片段 {} 起点，已跳过", clip.id));
                }
            }
            track.sort_clips_and_transients();
        }
        self.bump_revision();
        Ok(SyncEditResult {
            group_revision: self.revision,
            operation: EditOperationKind::TrimEnd,
            affected_tracks,
            affected_clips,
            created_clip_ids: Vec::new(),
            split_points: vec![new_end_sample],
            clamped_adjustments: 0,
            warnings_zh,
        })
    }

    pub fn apply_group_mute_toggle(
        &mut self,
        span: SampleSpan,
        muted: bool,
    ) -> Result<SyncEditResult, DrumGroupSpecError> {
        self.ensure_mutable()?;
        let mut affected_tracks = BTreeSet::new();
        let mut affected_clips = BTreeSet::new();
        for (tid, track) in &mut self.tracks {
            for clip in &mut track.clips {
                if clip.timeline_span.overlaps(span) {
                    clip.muted = muted;
                    affected_clips.insert(clip.id);
                    affected_tracks.insert(*tid);
                }
            }
        }
        self.bump_revision();
        Ok(SyncEditResult {
            group_revision: self.revision,
            operation: EditOperationKind::MuteToggle,
            affected_tracks,
            affected_clips,
            created_clip_ids: Vec::new(),
            split_points: Vec::new(),
            clamped_adjustments: 0,
            warnings_zh: Vec::new(),
        })
    }

    pub fn apply_group_polarity_flip(
        &mut self,
        target_tracks: Option<&BTreeSet<TrackId>>,
    ) -> Result<SyncEditResult, DrumGroupSpecError> {
        self.ensure_mutable()?;
        let mut affected_tracks = BTreeSet::new();
        for (tid, track) in &mut self.tracks {
            if let Some(filter) = target_tracks {
                if !filter.contains(tid) {
                    continue;
                }
            }
            track.phase_calibration.polarity = track.phase_calibration.polarity.flipped();
            affected_tracks.insert(*tid);
        }
        self.bump_revision();
        Ok(SyncEditResult {
            group_revision: self.revision,
            operation: EditOperationKind::PolarityFlip,
            affected_tracks,
            affected_clips: BTreeSet::new(),
            created_clip_ids: Vec::new(),
            split_points: Vec::new(),
            clamped_adjustments: 0,
            warnings_zh: Vec::new(),
        })
    }

    pub fn apply_group_delete_span(
        &mut self,
        span: SampleSpan,
    ) -> Result<SyncEditResult, DrumGroupSpecError> {
        self.ensure_mutable()?;
        let mut affected_tracks = BTreeSet::new();
        let mut affected_clips = BTreeSet::new();
        let mut created_ids = Vec::new();
        for (tid, track) in &mut self.tracks {
            let mut next = Vec::new();
            let mut changed = false;
            for clip in track.clips.drain(..) {
                if !clip.timeline_span.overlaps(span) {
                    next.push(clip);
                    continue;
                }
                changed = true;
                affected_clips.insert(clip.id);
                if clip.timeline_span.start < span.start {
                    let left_span = SampleSpan::new(clip.timeline_span.start, span.start)?;
                    let mut left = clip.clone();
                    left.timeline_span = left_span;
                    next.push(left);
                }
                if clip.timeline_span.end > span.end {
                    let right_span = SampleSpan::new(span.end, clip.timeline_span.end)?;
                    let right_id = ClipId::new(self.next_clip_id);
                    self.next_clip_id = self.next_clip_id.saturating_add(1);
                    let offset_delta = span.end - clip.timeline_span.start;
                    next.push(DrumClipRegion {
                        id: right_id,
                        track_id: clip.track_id,
                        take_id: clip.take_id,
                        timeline_span: right_span,
                        source_offset: clip.source_offset.saturating_add(offset_delta),
                        fade_in_samples: clip.fade_in_samples,
                        fade_out_samples: clip.fade_out_samples,
                        fade_shape: clip.fade_shape,
                        gain_tenth_db: clip.gain_tenth_db,
                        muted: clip.muted,
                        locked: clip.locked,
                    });
                    created_ids.push(right_id);
                }
            }
            if changed {
                affected_tracks.insert(*tid);
            }
            track.clips = next;
            track.sort_clips_and_transients();
        }
        self.bump_revision();
        Ok(SyncEditResult {
            group_revision: self.revision,
            operation: EditOperationKind::Delete,
            affected_tracks,
            affected_clips,
            created_clip_ids: created_ids,
            split_points: vec![span.start, span.end],
            clamped_adjustments: 0,
            warnings_zh: Vec::new(),
        })
    }

    pub fn execute_command(
        &mut self,
        cmd: &SyncEditCommand,
    ) -> Result<SyncEditResult, DrumGroupSpecError> {
        match cmd.operation {
            EditOperationKind::Split => self.apply_group_split(cmd.primary_sample),
            EditOperationKind::Move => self.apply_group_move(cmd.delta_samples),
            EditOperationKind::Slip => self.apply_group_slip(cmd.delta_samples),
            EditOperationKind::TrimStart => self.apply_group_trim_start(cmd.primary_sample),
            EditOperationKind::TrimEnd => self.apply_group_trim_end(cmd.primary_sample),
            EditOperationKind::MuteToggle => {
                let span = SampleSpan::new(cmd.primary_sample, cmd.secondary_sample)?;
                self.apply_group_mute_toggle(span, cmd.delta_samples != 0)
            }
            EditOperationKind::Delete => {
                let span = SampleSpan::new(cmd.primary_sample, cmd.secondary_sample)?;
                self.apply_group_delete_span(span)
            }
            EditOperationKind::PolarityFlip => {
                self.apply_group_polarity_flip(cmd.target_track_filter.as_ref())
            }
            EditOperationKind::CrossfadeAdjust | EditOperationKind::GainTrim => {
                self.ensure_mutable()?;
                let mut affected_tracks = BTreeSet::new();
                let mut affected_clips = BTreeSet::new();
                for (tid, track) in &mut self.tracks {
                    if let Some(filter) = &cmd.target_track_filter {
                        if !filter.contains(tid) {
                            continue;
                        }
                    }
                    for clip in &mut track.clips {
                        if cmd.operation == EditOperationKind::CrossfadeAdjust {
                            let req = cmd.primary_sample;
                            let clamped = clamp_crossfade_length(
                                req,
                                clip.len(),
                                clip.len(),
                                self.config.crossfade.max_fade_ratio_permille,
                            );
                            clip.fade_in_samples = clamped;
                            clip.fade_out_samples = clamped;
                        } else {
                            clip.gain_tenth_db =
                                (clip.gain_tenth_db + cmd.delta_samples as i32).clamp(-600, 240);
                        }
                        affected_clips.insert(clip.id);
                        affected_tracks.insert(*tid);
                    }
                }
                self.bump_revision();
                Ok(SyncEditResult {
                    group_revision: self.revision,
                    operation: cmd.operation,
                    affected_tracks,
                    affected_clips,
                    created_clip_ids: Vec::new(),
                    split_points: Vec::new(),
                    clamped_adjustments: 0,
                    warnings_zh: Vec::new(),
                })
            }
        }
    }

    pub fn compute_deterministic_checksum(&self) -> u64 {
        let mut h = fnv1a_offset_basis();
        h = compute_fnv1a_64_step(h, &self.id.get().to_le_bytes());
        h = compute_fnv1a_64_step(h, &self.revision.to_le_bytes());
        for (tid, track) in &self.tracks {
            h = compute_fnv1a_64_step(h, &tid.get().to_le_bytes());
            h = compute_fnv1a_64_step(
                h,
                &track.phase_calibration.acoustic_delay_samples.to_le_bytes(),
            );
            h = compute_fnv1a_64_step(
                h,
                &track.phase_calibration.correlation_permille.to_le_bytes(),
            );
            for clip in &track.clips {
                h = compute_fnv1a_64_step(h, &clip.id.get().to_le_bytes());
                h = compute_fnv1a_64_step(h, &clip.timeline_span.start.to_le_bytes());
                h = compute_fnv1a_64_step(h, &clip.timeline_span.end.to_le_bytes());
                h = compute_fnv1a_64_step(h, &clip.source_offset.to_le_bytes());
            }
        }
        h
    }

    pub fn create_snapshot(&self) -> GroupSnapshot {
        let mut track_clip_counts = BTreeMap::new();
        let mut track_offsets = BTreeMap::new();
        for (tid, track) in &self.tracks {
            track_clip_counts.insert(*tid, track.clips.len());
            track_offsets.insert(*tid, track.phase_calibration.acoustic_delay_samples);
        }
        GroupSnapshot {
            revision: self.revision,
            lock_state: self.config.lock_state,
            selected_guide: self.selected_guide,
            slice_boundaries: self.slice_boundaries.clone(),
            track_clip_counts,
            track_offsets,
            checksum_fnv64: self.compute_deterministic_checksum(),
        }
    }

    pub fn rollback_to_revision_snapshot(&mut self, rev: u64) -> Result<(), DrumGroupSpecError> {
        self.ensure_mutable()?;
        let snap = self
            .snapshots
            .get(&rev)
            .cloned()
            .ok_or(DrumGroupSpecError::SnapshotRevisionNotFound(rev))?;
        let backup_tracks = self
            .track_backup_by_rev
            .get(&rev)
            .cloned()
            .ok_or(DrumGroupSpecError::SnapshotRevisionNotFound(rev))?;
        self.tracks = backup_tracks;
        self.slice_boundaries = snap.slice_boundaries;
        self.selected_guide = snap.selected_guide;
        self.config.lock_state = snap.lock_state;
        self.bump_revision();
        Ok(())
    }

    pub fn run_audit(&self) -> PhaseLockAuditReport {
        let mut diagnostics = Vec::new();
        let mut max_drift = 0u64;
        let mut worst_corr = 1000i32;

        if self.tracks.is_empty() {
            diagnostics.push(PhaseDiagnostic {
                code: "EMPTY_GROUP".to_string(),
                severity: HealthSeverity::Error,
                track_id: None,
                related_track_id: None,
                sample_pos: None,
                message_zh: "编辑组内没有任何鼓组轨道".to_string(),
            });
        }
        if self.selected_guide.is_none() && !self.tracks.is_empty() {
            diagnostics.push(PhaseDiagnostic {
                code: "MISSING_GUIDE".to_string(),
                severity: HealthSeverity::Warning,
                track_id: None,
                related_track_id: None,
                sample_pos: None,
                message_zh: "尚未选定主瞬态参考轨".to_string(),
            });
        }

        for track in self.tracks.values() {
            if let Err(err) = track.check_clip_overlaps() {
                diagnostics.push(PhaseDiagnostic {
                    code: "CLIP_OVERLAP".to_string(),
                    severity: HealthSeverity::Critical,
                    track_id: Some(track.id),
                    related_track_id: None,
                    sample_pos: None,
                    message_zh: err.to_string(),
                });
            }
            let corr = track.phase_calibration.correlation_permille;
            if corr < worst_corr {
                worst_corr = corr;
            }
            let drift = track
                .phase_calibration
                .acoustic_delay_samples
                .unsigned_abs();
            if drift > max_drift {
                max_drift = drift;
            }
            if corr <= self.config.polarity_correlation_error_permille {
                diagnostics.push(PhaseDiagnostic {
                    code: "PHASE_INVERTED".to_string(),
                    severity: HealthSeverity::Error,
                    track_id: Some(track.id),
                    related_track_id: self.selected_guide,
                    sample_pos: None,
                    message_zh: format!(
                        "轨道 {} 相位相关性过低（{}‰），疑似反相抵消",
                        track.name, corr
                    ),
                });
            } else if corr < self.config.polarity_correlation_warning_permille {
                diagnostics.push(PhaseDiagnostic {
                    code: "LOW_CORRELATION".to_string(),
                    severity: HealthSeverity::Warning,
                    track_id: Some(track.id),
                    related_track_id: self.selected_guide,
                    sample_pos: None,
                    message_zh: format!(
                        "轨道 {} 相位相关性偏低（{}‰），存在梳状滤波风险",
                        track.name, corr
                    ),
                });
            }
        }

        for pair in self.stereo_pairs.values() {
            if let (Some(l), Some(r)) = (
                self.tracks.get(&pair.left_track),
                self.tracks.get(&pair.right_track),
            ) {
                let d = (l.phase_calibration.acoustic_delay_samples
                    - r.phase_calibration.acoustic_delay_samples)
                    .unsigned_abs();
                if d > pair.max_interchannel_drift_samples {
                    diagnostics.push(PhaseDiagnostic {
                        code: "STEREO_PAIR_DRIFT".to_string(),
                        severity: HealthSeverity::Error,
                        track_id: Some(l.id),
                        related_track_id: Some(r.id),
                        sample_pos: None,
                        message_zh: format!(
                            "立体声配对 {} / {} 通道时差 {} 超过限制 {}",
                            l.name, r.name, d, pair.max_interchannel_drift_samples
                        ),
                    });
                }
                if pair.require_matching_polarity
                    && l.phase_calibration.polarity != r.phase_calibration.polarity
                {
                    diagnostics.push(PhaseDiagnostic {
                        code: "STEREO_POLARITY_MISMATCH".to_string(),
                        severity: HealthSeverity::Error,
                        track_id: Some(l.id),
                        related_track_id: Some(r.id),
                        sample_pos: None,
                        message_zh: format!("立体声配对 {} / {} 极性不一致", l.name, r.name),
                    });
                }
                if pair.require_identical_edits && l.clips.len() != r.clips.len() {
                    diagnostics.push(PhaseDiagnostic {
                        code: "STEREO_EDIT_DESYNC".to_string(),
                        severity: HealthSeverity::Error,
                        track_id: Some(l.id),
                        related_track_id: Some(r.id),
                        sample_pos: None,
                        message_zh: format!(
                            "立体声配对 {} / {} 片段数量不一致（{} vs {}）",
                            l.name,
                            r.name,
                            l.clips.len(),
                            r.clips.len()
                        ),
                    });
                }
            }
        }

        diagnostics.extend(self.evaluate_pairwise_phase_drift());

        let cluster_count = match self.detect_coincidence_clusters() {
            Ok(c) => c.len(),
            Err(_) => 0,
        };
        let error_count = diagnostics
            .iter()
            .filter(|d| matches!(d.severity, HealthSeverity::Error | HealthSeverity::Critical))
            .count();
        let warning_count = diagnostics
            .iter()
            .filter(|d| d.severity == HealthSeverity::Warning)
            .count();
        let info_count = diagnostics
            .iter()
            .filter(|d| d.severity == HealthSeverity::Info)
            .count();

        PhaseLockAuditReport {
            group_id: self.id,
            revision: self.revision,
            selected_guide: self.selected_guide,
            track_count: self.tracks.len(),
            clip_count: self.total_clip_count(),
            slice_count: self.slice_boundaries.len(),
            cluster_count,
            max_observed_drift_samples: max_drift,
            worst_correlation_permille: worst_corr,
            error_count,
            warning_count,
            info_count,
            passed: error_count == 0,
            diagnostics,
        }
    }

    pub fn format_audit_summary_zh(report: &PhaseLockAuditReport) -> String {
        format!(
            "编辑组 {}（版本 {}）体检{}：轨数={}，片段={}，切片={}，重合簇={}，错误={}，警告={}，提示={}",
            report.group_id,
            report.revision,
            if report.passed { "通过" } else { "未通过" },
            report.track_count,
            report.clip_count,
            report.slice_count,
            report.cluster_count,
            report.error_count,
            report.warning_count,
            report.info_count
        )
    }

    pub fn validate_all(&self) -> Result<(), DrumGroupSpecError> {
        self.config.validate()?;
        for track in self.tracks.values() {
            track.phase_calibration.validate()?;
            track.check_clip_overlaps()?;
            for tr in &track.transients {
                tr.validate()?;
            }
        }
        let report = self.run_audit();
        if !report.passed {
            return Err(DrumGroupSpecError::PhaseLockViolation(
                Self::format_audit_summary_zh(&report),
            ));
        }
        Ok(())
    }
}
