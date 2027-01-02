use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

fn max_track_limit() -> usize {
    512
}
fn max_clip_limit() -> usize {
    16_384
}
fn max_group_limit() -> usize {
    256
}
fn max_marker_limit() -> usize {
    4_096
}
fn max_lane_limit() -> usize {
    4_096
}
fn max_undo_limit() -> usize {
    128
}

macro_rules! define_id {
    ($name:ident, $label:expr) => {
        #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub struct $name(String);
        impl $name {
            pub fn new(raw: &str) -> Result<Self, RippleEditError> {
                let trimmed = raw.trim();
                if trimmed.is_empty() {
                    return Err(RippleEditError::EmptyId($label.to_string()));
                }
                Ok(Self(trimmed.to_string()))
            }
            pub fn as_str(&self) -> &str {
                &self.0
            }
        }
        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(&self.0)
            }
        }
    };
}

define_id!(TrackId, "轨道标识符");
define_id!(ClipId, "片段标识符");
define_id!(SyncLockGroupId, "同步锁定组标识符");
define_id!(MarkerId, "标记标识符");
define_id!(AutomationLaneId, "自动化通道标识符");
define_id!(AutomationPointId, "自动化关键帧标识符");
define_id!(EditOpId, "编辑操作标识符");

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RippleEditError {
    EmptyId(String),
    DuplicateTrack(String),
    DuplicateGroup(String),
    DuplicateClip(String),
    DuplicateMarker(String),
    DuplicateAutomationLane(String),
    DuplicateAutomationPoint(String),
    TrackNotFound(String),
    GroupNotFound(String),
    ClipNotFound(String),
    MarkerNotFound(String),
    LaneNotFound(String),
    InvalidTimeRange(i64, i64),
    NegativeTime(i64),
    ZeroDelta,
    InvalidFadeRange(i64, i64, i64),
    InvalidSampleRate(u32),
    InvalidTempo(u32),
    InvalidValue(String),
    SyncLockConflict(String),
    TrackLocked(String),
    GroupLocked(String),
    ClipLocked(String),
    ClipOverlap(String, String),
    NegativeTimelineShift(String, i64),
    SplitClipBlocked(String),
    PartialGroupSelection(String),
    EmptyProject,
    EmptyOperation,
    MaxItemsExceeded(String, usize),
    UndoStackEmpty,
    RedoStackEmpty,
    AlignmentDrift(String, i64, i64),
}

impl fmt::Display for RippleEditError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyId(field) => write!(f, "标识符不能为空：{field}"),
            Self::DuplicateTrack(id) => write!(f, "轨道已存在：{id}"),
            Self::DuplicateGroup(id) => write!(f, "同步锁定组已存在：{id}"),
            Self::DuplicateClip(id) => write!(f, "片段已存在：{id}"),
            Self::DuplicateMarker(id) => write!(f, "标记已存在：{id}"),
            Self::DuplicateAutomationLane(id) => write!(f, "自动化通道已存在：{id}"),
            Self::DuplicateAutomationPoint(id) => write!(f, "自动化关键帧已存在：{id}"),
            Self::TrackNotFound(id) => write!(f, "未找到轨道：{id}"),
            Self::GroupNotFound(id) => write!(f, "未找到同步锁定组：{id}"),
            Self::ClipNotFound(id) => write!(f, "未找到片段：{id}"),
            Self::MarkerNotFound(id) => write!(f, "未找到标记：{id}"),
            Self::LaneNotFound(id) => write!(f, "未找到自动化通道：{id}"),
            Self::InvalidTimeRange(s, e) => write!(f, "无效时间范围：起始 {s} 不能大于结束 {e}"),
            Self::NegativeTime(v) => write!(f, "时间位置不能为负数：{v}"),
            Self::ZeroDelta => write!(f, "波纹编辑位移量不能为零"),
            Self::InvalidFadeRange(fi, fo, d) => {
                write!(f, "淡入淡出范围无效：{fi} + {fo} 超过时长 {d}")
            }
            Self::InvalidSampleRate(r) => write!(f, "采样率无效：{r}"),
            Self::InvalidTempo(b) => write!(f, "速度参数无效：{b}"),
            Self::InvalidValue(m) => write!(f, "参数取值无效：{m}"),
            Self::SyncLockConflict(m) => write!(f, "同步锁定冲突：{m}"),
            Self::TrackLocked(id) => write!(f, "轨道已锁定，禁止波纹编辑：{id}"),
            Self::GroupLocked(id) => write!(f, "同步锁定组已锁定，禁止波纹编辑：{id}"),
            Self::ClipLocked(id) => write!(f, "片段已锁定，禁止波纹编辑：{id}"),
            Self::ClipOverlap(a, b) => write!(f, "片段发生重叠：{a} 与 {b}"),
            Self::NegativeTimelineShift(id, p) => {
                write!(f, "偏移后时间轴出现负值：目标 {id}，位移 {p}")
            }
            Self::SplitClipBlocked(id) => write!(f, "策略禁止拆分相交片段：{id}"),
            Self::PartialGroupSelection(id) => {
                write!(f, "严格原子模式下不能仅选择同步锁定组中的部分轨道：{id}")
            }
            Self::EmptyProject => write!(f, "当前时间轴工程为空"),
            Self::EmptyOperation => write!(f, "波纹编辑操作未影响任何目标"),
            Self::MaxItemsExceeded(k, l) => write!(f, "对象数量超出上限：{k}，上限 {l}"),
            Self::UndoStackEmpty => write!(f, "撤销栈为空，无法撤销"),
            Self::RedoStackEmpty => write!(f, "重做栈为空，无法重做"),
            Self::AlignmentDrift(g, a, l) => {
                write!(f, "同步锁定组对齐偏移超限：组 {g}，实际 {a}，上限 {l}")
            }
        }
    }
}

impl Error for RippleEditError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SamplePos(i64);

impl SamplePos {
    pub fn new(value: i64) -> Result<Self, RippleEditError> {
        if value < 0 {
            return Err(RippleEditError::NegativeTime(value));
        }
        Ok(Self(value))
    }
    pub fn zero() -> Self {
        Self(0)
    }
    pub fn value(self) -> i64 {
        self.0
    }
    pub fn checked_shift(self, delta: SampleDelta) -> Option<Self> {
        let next = self.0.checked_add(delta.value())?;
        if next < 0 { None } else { Some(Self(next)) }
    }
    pub fn saturating_shift(self, delta: SampleDelta) -> Self {
        let next = self.0.saturating_add(delta.value());
        if next < 0 { Self(0) } else { Self(next) }
    }
    pub fn diff(self, other: Self) -> SampleDelta {
        SampleDelta(self.0.saturating_sub(other.0))
    }
}

impl fmt::Display for SamplePos {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}s", self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SampleDelta(i64);

impl SampleDelta {
    pub fn new(value: i64) -> Self {
        Self(value)
    }
    pub fn zero() -> Self {
        Self(0)
    }
    pub fn value(self) -> i64 {
        self.0
    }
    pub fn is_zero(self) -> bool {
        self.0 == 0
    }
    pub fn is_positive(self) -> bool {
        self.0 > 0
    }
    pub fn is_negative(self) -> bool {
        self.0 < 0
    }
    pub fn abs(self) -> i64 {
        self.0.saturating_abs()
    }
    pub fn negated(self) -> Self {
        Self(self.0.saturating_neg())
    }
}

impl fmt::Display for SampleDelta {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.0 >= 0 {
            write!(f, "+{}", self.0)
        } else {
            write!(f, "{}", self.0)
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SampleRate(u32);

impl SampleRate {
    pub fn new(rate: u32) -> Result<Self, RippleEditError> {
        if rate == 0 || rate > 768_000 {
            return Err(RippleEditError::InvalidSampleRate(rate));
        }
        Ok(Self(rate))
    }
    pub fn hz(self) -> u32 {
        self.0
    }
    pub fn ms_to_samples(self, ms: u64) -> i64 {
        let scaled = u128::from(self.0).saturating_mul(u128::from(ms)) / 1000;
        scaled.min(i64::MAX as u128) as i64
    }
    pub fn samples_to_ms(self, samples: i64) -> f64 {
        if self.0 == 0 {
            0.0
        } else {
            (samples as f64) * 1000.0 / (self.0 as f64)
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MusicalGrid {
    pub sample_rate: SampleRate,
    pub bpm_x100: u32,
    pub ppq: u32,
    pub beats_per_bar: u32,
}

impl MusicalGrid {
    pub fn new(
        sample_rate: SampleRate,
        bpm_x100: u32,
        ppq: u32,
        beats_per_bar: u32,
    ) -> Result<Self, RippleEditError> {
        if bpm_x100 == 0 || bpm_x100 > 99_900 {
            return Err(RippleEditError::InvalidTempo(bpm_x100));
        }
        if ppq == 0 {
            return Err(RippleEditError::InvalidValue("PPQ 不能为零".to_string()));
        }
        if beats_per_bar == 0 {
            return Err(RippleEditError::InvalidValue(
                "每小节拍数不能为零".to_string(),
            ));
        }
        Ok(Self {
            sample_rate,
            bpm_x100,
            ppq,
            beats_per_bar,
        })
    }
    pub fn samples_per_beat(&self) -> f64 {
        let bpm = (self.bpm_x100 as f64) / 100.0;
        (self.sample_rate.hz() as f64) * 60.0 / bpm
    }
    pub fn samples_per_tick(&self) -> f64 {
        self.samples_per_beat() / (self.ppq as f64)
    }
    fn snap_step(pos: SamplePos, step: f64) -> SamplePos {
        if step <= 0.0 {
            return pos;
        }
        let snapped = ((pos.value() as f64) / step).round() * step;
        SamplePos(snapped.max(0.0).min(i64::MAX as f64) as i64)
    }
    pub fn snap_to_tick(&self, pos: SamplePos) -> SamplePos {
        Self::snap_step(pos, self.samples_per_tick())
    }
    pub fn snap_to_beat(&self, pos: SamplePos) -> SamplePos {
        Self::snap_step(pos, self.samples_per_beat())
    }
    pub fn snap_to_bar(&self, pos: SamplePos) -> SamplePos {
        Self::snap_step(pos, self.samples_per_beat() * (self.beats_per_bar as f64))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimeRange {
    pub start: SamplePos,
    pub end: SamplePos,
}

impl TimeRange {
    pub fn new(start: SamplePos, end: SamplePos) -> Result<Self, RippleEditError> {
        if start.value() > end.value() {
            return Err(RippleEditError::InvalidTimeRange(
                start.value(),
                end.value(),
            ));
        }
        Ok(Self { start, end })
    }
    pub fn duration(self) -> i64 {
        self.end.value().saturating_sub(self.start.value())
    }
    pub fn is_empty(self) -> bool {
        self.start.value() == self.end.value()
    }
    pub fn contains(self, pos: SamplePos) -> bool {
        pos.value() >= self.start.value() && pos.value() < self.end.value()
    }
    pub fn strictly_inside(self, pos: SamplePos) -> bool {
        pos.value() > self.start.value() && pos.value() < self.end.value()
    }
    pub fn overlaps(self, other: Self) -> bool {
        self.start.value() < other.end.value() && other.start.value() < self.end.value()
    }
    pub fn intersection(self, other: Self) -> Option<Self> {
        let s = self.start.value().max(other.start.value());
        let e = self.end.value().min(other.end.value());
        if s < e {
            Some(Self {
                start: SamplePos(s),
                end: SamplePos(e),
            })
        } else {
            None
        }
    }
    pub fn checked_shift(self, delta: SampleDelta) -> Option<Self> {
        Some(Self {
            start: self.start.checked_shift(delta)?,
            end: self.end.checked_shift(delta)?,
        })
    }
    pub fn saturating_shift(self, delta: SampleDelta) -> Self {
        let dur = self.duration();
        let s = self.start.saturating_shift(delta);
        Self {
            start: s,
            end: SamplePos(s.value().saturating_add(dur)),
        }
    }
    pub fn split_at(self, pos: SamplePos) -> Option<(Self, Self)> {
        if !self.strictly_inside(pos) {
            return None;
        }
        Some((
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
    pub fn merge(self, other: Self) -> Self {
        Self {
            start: SamplePos(self.start.value().min(other.start.value())),
            end: SamplePos(self.end.value().max(other.end.value())),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrackKind {
    Audio,
    Midi,
    Instrument,
    Bus,
    Vca,
    Marker,
    Tempo,
    Automation,
    Folder,
    Video,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyncLockPolicy {
    None,
    FollowAll,
    FollowSameGroup,
    StrictLocked,
    BridgeOnly,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrackState {
    Normal,
    Muted,
    Soloed,
    Armed,
    Frozen,
    Archived,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackSpec {
    pub id: TrackId,
    pub name: String,
    pub kind: TrackKind,
    pub order_index: usize,
    pub sync_lock_enabled: bool,
    pub edit_locked: bool,
    pub group_id: Option<SyncLockGroupId>,
    pub policy: SyncLockPolicy,
    pub state: TrackState,
    pub allow_overlap: bool,
    pub min_gap_samples: i64,
}

impl TrackSpec {
    pub fn new(id: TrackId, name: &str, kind: TrackKind, order_index: usize) -> Self {
        Self {
            id,
            name: name.to_string(),
            kind,
            order_index,
            sync_lock_enabled: true,
            edit_locked: false,
            group_id: None,
            policy: SyncLockPolicy::FollowSameGroup,
            state: TrackState::Normal,
            allow_overlap: false,
            min_gap_samples: 0,
        }
    }
    pub fn is_effective_locked(&self) -> bool {
        self.edit_locked || self.policy == SyncLockPolicy::StrictLocked
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClipKind {
    Audio,
    Midi,
    Pattern,
    Compound,
    Video,
    Reference,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FadeCurve {
    Linear,
    EqualPower,
    Exponential,
    Logarithmic,
    SCurve,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FadeSpec {
    pub in_samples: i64,
    pub out_samples: i64,
    pub curve_in: FadeCurve,
    pub curve_out: FadeCurve,
}

impl FadeSpec {
    pub fn none() -> Self {
        Self {
            in_samples: 0,
            out_samples: 0,
            curve_in: FadeCurve::Linear,
            curve_out: FadeCurve::Linear,
        }
    }
    pub fn new(
        in_samples: i64,
        out_samples: i64,
        curve_in: FadeCurve,
        curve_out: FadeCurve,
    ) -> Result<Self, RippleEditError> {
        if in_samples < 0 || out_samples < 0 {
            return Err(RippleEditError::InvalidFadeRange(
                in_samples,
                out_samples,
                0,
            ));
        }
        Ok(Self {
            in_samples,
            out_samples,
            curve_in,
            curve_out,
        })
    }
    pub fn validate_for_duration(&self, duration: i64) -> Result<(), RippleEditError> {
        if self.in_samples < 0
            || self.out_samples < 0
            || self.in_samples.saturating_add(self.out_samples) > duration
        {
            return Err(RippleEditError::InvalidFadeRange(
                self.in_samples,
                self.out_samples,
                duration,
            ));
        }
        Ok(())
    }
    pub fn adjust_for_duration(&self, duration: i64, mode: CrossfadePreserveMode) -> Self {
        if duration <= 0 {
            return Self::none();
        }
        match mode {
            CrossfadePreserveMode::Drop => Self::none(),
            CrossfadePreserveMode::PreserveDuration => *self,
            CrossfadePreserveMode::ClampToClipLength => {
                let mut f_in = self.in_samples.min(duration);
                let mut f_out = self.out_samples.min(duration);
                if f_in.saturating_add(f_out) > duration {
                    f_out = duration.saturating_sub(f_in);
                    if f_in.saturating_add(f_out) > duration {
                        f_in = duration;
                        f_out = 0;
                    }
                }
                Self {
                    in_samples: f_in,
                    out_samples: f_out,
                    curve_in: self.curve_in,
                    curve_out: self.curve_out,
                }
            }
            CrossfadePreserveMode::ScaleProportionally => {
                let sum = self.in_samples.saturating_add(self.out_samples);
                if sum <= duration || sum == 0 {
                    *self
                } else {
                    let ratio = (duration as f64) / (sum as f64);
                    let f_in = ((self.in_samples as f64) * ratio).floor() as i64;
                    let f_out = duration
                        .saturating_sub(f_in)
                        .min(((self.out_samples as f64) * ratio).floor() as i64);
                    Self {
                        in_samples: f_in.max(0),
                        out_samples: f_out.max(0),
                        curve_in: self.curve_in,
                        curve_out: self.curve_out,
                    }
                }
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClipSpec {
    pub id: ClipId,
    pub track_id: TrackId,
    pub name: String,
    pub kind: ClipKind,
    pub range: TimeRange,
    pub source_offset: i64,
    pub locked: bool,
    pub selected: bool,
    pub muted: bool,
    pub looped: bool,
    pub fade: FadeSpec,
    pub link_group_id: Option<SyncLockGroupId>,
    pub sync_point_offset: i64,
    pub priority: i32,
}

impl ClipSpec {
    pub fn new(
        id: ClipId,
        track_id: TrackId,
        name: &str,
        kind: ClipKind,
        range: TimeRange,
    ) -> Self {
        Self {
            id,
            track_id,
            name: name.to_string(),
            kind,
            range,
            source_offset: 0,
            locked: false,
            selected: false,
            muted: false,
            looped: false,
            fade: FadeSpec::none(),
            link_group_id: None,
            sync_point_offset: 0,
            priority: 0,
        }
    }
    pub fn sync_anchor(&self) -> SamplePos {
        SamplePos(
            self.range
                .start
                .value()
                .saturating_add(self.sync_point_offset),
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MarkerKind {
    Cue,
    LoopStart,
    LoopEnd,
    Section,
    PunchIn,
    PunchOut,
    TimecodeAnchor,
    Warning,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MarkerSpec {
    pub id: MarkerId,
    pub name: String,
    pub kind: MarkerKind,
    pub position: SamplePos,
    pub end_position: Option<SamplePos>,
    pub locked: bool,
    pub follow_ripple: bool,
    pub attached_track_id: Option<TrackId>,
    pub group_id: Option<SyncLockGroupId>,
}

impl MarkerSpec {
    pub fn new(id: MarkerId, name: &str, kind: MarkerKind, position: SamplePos) -> Self {
        Self {
            id,
            name: name.to_string(),
            kind,
            position,
            end_position: None,
            locked: false,
            follow_ripple: true,
            attached_track_id: None,
            group_id: None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AutomationCurve {
    Hold,
    Linear,
    Bezier,
    Fast,
    Slow,
    Smooth,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AutomationPoint {
    pub id: AutomationPointId,
    pub position: SamplePos,
    pub value: f64,
    pub curve: AutomationCurve,
}

impl AutomationPoint {
    pub fn new(
        id: AutomationPointId,
        position: SamplePos,
        value: f64,
        curve: AutomationCurve,
    ) -> Result<Self, RippleEditError> {
        if !value.is_finite() {
            return Err(RippleEditError::InvalidValue(
                "自动化数值必须为有限实数".to_string(),
            ));
        }
        Ok(Self {
            id,
            position,
            value,
            curve,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AutomationLaneSpec {
    pub id: AutomationLaneId,
    pub track_id: TrackId,
    pub param_name: String,
    pub locked: bool,
    pub follow_ripple: bool,
    pub min_value: f64,
    pub max_value: f64,
    pub points: BTreeMap<AutomationPointId, AutomationPoint>,
}

impl AutomationLaneSpec {
    pub fn new(
        id: AutomationLaneId,
        track_id: TrackId,
        param_name: &str,
        min_value: f64,
        max_value: f64,
    ) -> Result<Self, RippleEditError> {
        if !min_value.is_finite() || !max_value.is_finite() || min_value > max_value {
            return Err(RippleEditError::InvalidValue("自动化值域无效".to_string()));
        }
        Ok(Self {
            id,
            track_id,
            param_name: param_name.to_string(),
            locked: false,
            follow_ripple: true,
            min_value,
            max_value,
            points: BTreeMap::new(),
        })
    }
    pub fn add_point(&mut self, point: AutomationPoint) -> Result<(), RippleEditError> {
        if self.points.contains_key(&point.id) {
            return Err(RippleEditError::DuplicateAutomationPoint(
                point.id.to_string(),
            ));
        }
        if point.value < self.min_value || point.value > self.max_value {
            return Err(RippleEditError::InvalidValue(format!(
                "关键帧 {} 数值超出通道范围",
                point.id
            )));
        }
        self.points.insert(point.id.clone(), point);
        Ok(())
    }
    pub fn sorted_points(&self) -> Vec<&AutomationPoint> {
        let mut pts: Vec<&AutomationPoint> = self.points.values().collect();
        pts.sort_by_key(|p| (p.position.value(), p.id.as_str()));
        pts
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyncLockGroupSpec {
    pub id: SyncLockGroupId,
    pub name: String,
    pub member_tracks: BTreeSet<TrackId>,
    pub locked: bool,
    pub follow_markers: bool,
    pub follow_automation: bool,
    pub preserve_phase_offset: bool,
    pub strict_boundary_check: bool,
    pub max_drift_samples: i64,
    pub conflict_policy: ConflictResolution,
}

impl SyncLockGroupSpec {
    pub fn new(id: SyncLockGroupId, name: &str) -> Self {
        Self {
            id,
            name: name.to_string(),
            member_tracks: BTreeSet::new(),
            locked: false,
            follow_markers: true,
            follow_automation: true,
            preserve_phase_offset: true,
            strict_boundary_check: true,
            max_drift_samples: 0,
            conflict_policy: ConflictResolution::Abort,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RippleScope {
    Off,
    SingleTrack,
    SyncLockGroup,
    AllTracks,
    SelectedTracks,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RippleOperationKind {
    InsertGap,
    DeleteRange,
    CutAndClose,
    PastePush,
    TrimExpand,
    TrimShrink,
    MoveClipRipple,
    DuplicatePush,
    DeleteClipClose,
    SplitAndShift,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConflictResolution {
    Abort,
    ClampToZero,
    SplitIntersecting,
    SkipLocked,
    TrimIntersecting,
    PushAhead,
    AllowOverlap,
    PreserveAnchor,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SplitPolicy {
    RejectSplit,
    SplitAndShiftTail,
    KeepLeftTrimmed,
    KeepRightShifted,
    PushWholeClip,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MarkerFollowPolicy {
    Ignore,
    FollowAll,
    FollowWhenInScope,
    FollowLockedOnly,
    FollowInsideRange,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AutomationFollowPolicy {
    Ignore,
    FollowShift,
    FollowAndInsertAnchors,
    DeleteInRangeAndClose,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CrossfadePreserveMode {
    Drop,
    ClampToClipLength,
    PreserveDuration,
    ScaleProportionally,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SnapMode {
    Off,
    Tick,
    Beat,
    Bar,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RippleEditConfig {
    pub scope: RippleScope,
    pub conflict_policy: ConflictResolution,
    pub split_policy: SplitPolicy,
    pub marker_policy: MarkerFollowPolicy,
    pub automation_policy: AutomationFollowPolicy,
    pub crossfade_mode: CrossfadePreserveMode,
    pub snap_mode: SnapMode,
    pub respect_sync_lock_groups: bool,
    pub preserve_relative_offsets: bool,
    pub strict_group_atomicity: bool,
    pub max_shift_samples: Option<i64>,
    pub dry_run: bool,
}

impl Default for RippleEditConfig {
    fn default() -> Self {
        Self {
            scope: RippleScope::SyncLockGroup,
            conflict_policy: ConflictResolution::Abort,
            split_policy: SplitPolicy::SplitAndShiftTail,
            marker_policy: MarkerFollowPolicy::FollowWhenInScope,
            automation_policy: AutomationFollowPolicy::FollowShift,
            crossfade_mode: CrossfadePreserveMode::ClampToClipLength,
            snap_mode: SnapMode::Off,
            respect_sync_lock_groups: true,
            preserve_relative_offsets: true,
            strict_group_atomicity: true,
            max_shift_samples: None,
            dry_run: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RippleEditRequest {
    pub op_id: EditOpId,
    pub kind: RippleOperationKind,
    pub anchor: SamplePos,
    pub delta: SampleDelta,
    pub target_track: Option<TrackId>,
    pub target_group: Option<SyncLockGroupId>,
    pub selected_tracks: BTreeSet<TrackId>,
    pub selected_clips: BTreeSet<ClipId>,
    pub config: RippleEditConfig,
    pub label: String,
}

impl RippleEditRequest {
    pub fn insert_gap(
        op_id: EditOpId,
        anchor: SamplePos,
        gap_samples: i64,
        scope: RippleScope,
    ) -> Self {
        let mut config = RippleEditConfig::default();
        config.scope = scope;
        Self {
            op_id,
            kind: RippleOperationKind::InsertGap,
            anchor,
            delta: SampleDelta::new(gap_samples),
            target_track: None,
            target_group: None,
            selected_tracks: BTreeSet::new(),
            selected_clips: BTreeSet::new(),
            config,
            label: "插入空白波纹".to_string(),
        }
    }
    pub fn delete_range(
        op_id: EditOpId,
        anchor: SamplePos,
        remove_samples: i64,
        scope: RippleScope,
    ) -> Self {
        let mut config = RippleEditConfig::default();
        config.scope = scope;
        Self {
            op_id,
            kind: RippleOperationKind::DeleteRange,
            anchor,
            delta: SampleDelta::new(-remove_samples.abs()),
            target_track: None,
            target_group: None,
            selected_tracks: BTreeSet::new(),
            selected_clips: BTreeSet::new(),
            config,
            label: "删除区间波纹收拢".to_string(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClipActionKind {
    NoChange,
    Shift,
    Delete,
    TrimRight,
    TrimLeft,
    Split,
    SkipLocked,
    ClampShift,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClipPlanEntry {
    pub clip_id: ClipId,
    pub track_id: TrackId,
    pub action: ClipActionKind,
    pub old_range: TimeRange,
    pub new_range: Option<TimeRange>,
    pub split_tail_range: Option<TimeRange>,
    pub applied_delta: SampleDelta,
    pub new_fade: FadeSpec,
    pub reason: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MarkerActionKind {
    NoChange,
    Shift,
    ClampShift,
    SkipLocked,
    Delete,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MarkerPlanEntry {
    pub marker_id: MarkerId,
    pub action: MarkerActionKind,
    pub old_pos: SamplePos,
    pub new_pos: Option<SamplePos>,
    pub old_end_pos: Option<SamplePos>,
    pub new_end_pos: Option<SamplePos>,
    pub applied_delta: SampleDelta,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AutomationPointActionKind {
    NoChange,
    Shift,
    ClampShift,
    Delete,
    SkipLocked,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AutomationPlanEntry {
    pub lane_id: AutomationLaneId,
    pub point_id: AutomationPointId,
    pub action: AutomationPointActionKind,
    pub old_pos: SamplePos,
    pub new_pos: Option<SamplePos>,
    pub applied_delta: SampleDelta,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConflictSeverity {
    Info,
    Warning,
    Blocking,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConflictKind {
    LockedTrack,
    LockedGroup,
    LockedClip,
    SplitRequired,
    NegativeBoundary,
    PotentialOverlap,
    PartialGroup,
    AlignmentDrift,
    MaxShiftExceeded,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConflictEntry {
    pub kind: ConflictKind,
    pub severity: ConflictSeverity,
    pub target_id: String,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AffectedTrackEntry {
    pub track_id: TrackId,
    pub group_id: Option<SyncLockGroupId>,
    pub expanded_by_sync_lock: bool,
    pub locked: bool,
    pub applied_delta: SampleDelta,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AlignmentCheckEntry {
    pub group_id: SyncLockGroupId,
    pub clip_a: ClipId,
    pub clip_b: ClipId,
    pub before_offset: i64,
    pub after_offset: i64,
    pub drift: i64,
    pub within_tolerance: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RippleEditPlan {
    pub op_id: EditOpId,
    pub kind: RippleOperationKind,
    pub scope: RippleScope,
    pub anchor: SamplePos,
    pub requested_delta: SampleDelta,
    pub resolved_tracks: BTreeMap<TrackId, AffectedTrackEntry>,
    pub resolved_groups: BTreeSet<SyncLockGroupId>,
    pub clip_plans: Vec<ClipPlanEntry>,
    pub marker_plans: Vec<MarkerPlanEntry>,
    pub automation_plans: Vec<AutomationPlanEntry>,
    pub conflicts: Vec<ConflictEntry>,
    pub alignment_checks: Vec<AlignmentCheckEntry>,
    pub total_shifted_clips: usize,
    pub total_deleted_clips: usize,
    pub total_split_clips: usize,
    pub total_trimmed_clips: usize,
    pub total_shifted_markers: usize,
    pub total_shifted_points: usize,
    pub max_drift_samples: i64,
    pub can_commit: bool,
}

impl RippleEditPlan {
    pub fn blocking_conflicts(&self) -> Vec<&ConflictEntry> {
        self.conflicts
            .iter()
            .filter(|c| c.severity == ConflictSeverity::Blocking)
            .collect()
    }
    pub fn warning_conflicts(&self) -> Vec<&ConflictEntry> {
        self.conflicts
            .iter()
            .filter(|c| c.severity == ConflictSeverity::Warning)
            .collect()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TimelineSnapshot {
    pub tracks: BTreeMap<TrackId, TrackSpec>,
    pub groups: BTreeMap<SyncLockGroupId, SyncLockGroupSpec>,
    pub clips: BTreeMap<ClipId, ClipSpec>,
    pub markers: BTreeMap<MarkerId, MarkerSpec>,
    pub lanes: BTreeMap<AutomationLaneId, AutomationLaneSpec>,
    pub version: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditEntry {
    pub op_id: EditOpId,
    pub kind: RippleOperationKind,
    pub scope: RippleScope,
    pub label: String,
    pub applied_delta: SampleDelta,
    pub affected_track_count: usize,
    pub affected_clip_count: usize,
    pub version_after: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RippleCommitResult {
    pub plan: RippleEditPlan,
    pub version_after: u64,
    pub undo_depth: usize,
    pub snapshot_taken: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidationReport {
    pub track_count: usize,
    pub group_count: usize,
    pub clip_count: usize,
    pub marker_count: usize,
    pub lane_count: usize,
    pub point_count: usize,
    pub warnings: Vec<String>,
    pub is_valid: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GroupAlignmentReport {
    pub group_id: SyncLockGroupId,
    pub member_count: usize,
    pub pair_count: usize,
    pub max_drift_samples: i64,
    pub misaligned_pairs: Vec<(ClipId, ClipId, i64)>,
    pub is_aligned: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackGapReport {
    pub track_id: TrackId,
    pub clip_count: usize,
    pub gaps: Vec<TimeRange>,
    pub overlaps: Vec<(ClipId, ClipId)>,
    pub total_content_samples: i64,
    pub total_gap_samples: i64,
    pub span: Option<TimeRange>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectDiagnostics {
    pub track_count: usize,
    pub group_count: usize,
    pub clip_count: usize,
    pub marker_count: usize,
    pub lane_count: usize,
    pub point_count: usize,
    pub locked_tracks: usize,
    pub locked_clips: usize,
    pub group_reports: Vec<GroupAlignmentReport>,
    pub track_reports: Vec<TrackGapReport>,
    pub overlap_count: usize,
    pub overall_aligned: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TimelineRippleProject {
    pub grid: MusicalGrid,
    pub tracks: BTreeMap<TrackId, TrackSpec>,
    pub groups: BTreeMap<SyncLockGroupId, SyncLockGroupSpec>,
    pub clips: BTreeMap<ClipId, ClipSpec>,
    pub markers: BTreeMap<MarkerId, MarkerSpec>,
    pub lanes: BTreeMap<AutomationLaneId, AutomationLaneSpec>,
    pub undo_stack: Vec<TimelineSnapshot>,
    pub redo_stack: Vec<TimelineSnapshot>,
    pub audit_log: Vec<AuditEntry>,
    pub version: u64,
    split_counter: u64,
}

impl TimelineRippleProject {
    pub fn new(grid: MusicalGrid) -> Self {
        Self {
            grid,
            tracks: BTreeMap::new(),
            groups: BTreeMap::new(),
            clips: BTreeMap::new(),
            markers: BTreeMap::new(),
            lanes: BTreeMap::new(),
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            audit_log: Vec::new(),
            version: 0,
            split_counter: 0,
        }
    }

    pub fn add_track(&mut self, track: TrackSpec) -> Result<(), RippleEditError> {
        if self.tracks.len() >= max_track_limit() {
            return Err(RippleEditError::MaxItemsExceeded(
                "轨道".to_string(),
                max_track_limit(),
            ));
        }
        if self.tracks.contains_key(&track.id) {
            return Err(RippleEditError::DuplicateTrack(track.id.to_string()));
        }
        if let Some(ref gid) = track.group_id {
            match self.groups.get_mut(gid) {
                Some(group) => {
                    group.member_tracks.insert(track.id.clone());
                }
                None => return Err(RippleEditError::GroupNotFound(gid.to_string())),
            }
        }
        self.tracks.insert(track.id.clone(), track);
        Ok(())
    }

    pub fn add_group(&mut self, group: SyncLockGroupSpec) -> Result<(), RippleEditError> {
        if self.groups.len() >= max_group_limit() {
            return Err(RippleEditError::MaxItemsExceeded(
                "同步锁定组".to_string(),
                max_group_limit(),
            ));
        }
        if self.groups.contains_key(&group.id) {
            return Err(RippleEditError::DuplicateGroup(group.id.to_string()));
        }
        for tid in &group.member_tracks {
            if !self.tracks.contains_key(tid) {
                return Err(RippleEditError::TrackNotFound(tid.to_string()));
            }
        }
        let gid = group.id.clone();
        for tid in &group.member_tracks {
            if let Some(track) = self.tracks.get_mut(tid) {
                track.group_id = Some(gid.clone());
            }
        }
        self.groups.insert(gid, group);
        Ok(())
    }

    pub fn assign_track_to_group(
        &mut self,
        track_id: &TrackId,
        group_id: &SyncLockGroupId,
    ) -> Result<(), RippleEditError> {
        if !self.tracks.contains_key(track_id) {
            return Err(RippleEditError::TrackNotFound(track_id.to_string()));
        }
        if !self.groups.contains_key(group_id) {
            return Err(RippleEditError::GroupNotFound(group_id.to_string()));
        }
        let old_group = self.tracks.get(track_id).and_then(|t| t.group_id.clone());
        if let Some(ref og) = old_group {
            if let Some(g) = self.groups.get_mut(og) {
                g.member_tracks.remove(track_id);
            }
        }
        if let Some(g) = self.groups.get_mut(group_id) {
            g.member_tracks.insert(track_id.clone());
        }
        if let Some(t) = self.tracks.get_mut(track_id) {
            t.group_id = Some(group_id.clone());
        }
        Ok(())
    }

    pub fn detach_track_from_group(&mut self, track_id: &TrackId) -> Result<(), RippleEditError> {
        let track = self
            .tracks
            .get_mut(track_id)
            .ok_or_else(|| RippleEditError::TrackNotFound(track_id.to_string()))?;
        if let Some(gid) = track.group_id.take() {
            if let Some(g) = self.groups.get_mut(&gid) {
                g.member_tracks.remove(track_id);
            }
        }
        Ok(())
    }

    pub fn add_clip(&mut self, clip: ClipSpec) -> Result<(), RippleEditError> {
        if self.clips.len() >= max_clip_limit() {
            return Err(RippleEditError::MaxItemsExceeded(
                "片段".to_string(),
                max_clip_limit(),
            ));
        }
        if self.clips.contains_key(&clip.id) {
            return Err(RippleEditError::DuplicateClip(clip.id.to_string()));
        }
        let track = self
            .tracks
            .get(&clip.track_id)
            .ok_or_else(|| RippleEditError::TrackNotFound(clip.track_id.to_string()))?;
        clip.fade.validate_for_duration(clip.range.duration())?;
        if !track.allow_overlap {
            for existing in self.clips.values() {
                if existing.track_id == clip.track_id && existing.range.overlaps(clip.range) {
                    return Err(RippleEditError::ClipOverlap(
                        existing.id.to_string(),
                        clip.id.to_string(),
                    ));
                }
            }
        }
        self.clips.insert(clip.id.clone(), clip);
        Ok(())
    }

    pub fn add_marker(&mut self, marker: MarkerSpec) -> Result<(), RippleEditError> {
        if self.markers.len() >= max_marker_limit() {
            return Err(RippleEditError::MaxItemsExceeded(
                "标记".to_string(),
                max_marker_limit(),
            ));
        }
        if self.markers.contains_key(&marker.id) {
            return Err(RippleEditError::DuplicateMarker(marker.id.to_string()));
        }
        if let Some(ref end) = marker.end_position {
            if end.value() < marker.position.value() {
                return Err(RippleEditError::InvalidTimeRange(
                    marker.position.value(),
                    end.value(),
                ));
            }
        }
        if let Some(ref tid) = marker.attached_track_id {
            if !self.tracks.contains_key(tid) {
                return Err(RippleEditError::TrackNotFound(tid.to_string()));
            }
        }
        if let Some(ref gid) = marker.group_id {
            if !self.groups.contains_key(gid) {
                return Err(RippleEditError::GroupNotFound(gid.to_string()));
            }
        }
        self.markers.insert(marker.id.clone(), marker);
        Ok(())
    }

    pub fn add_automation_lane(&mut self, lane: AutomationLaneSpec) -> Result<(), RippleEditError> {
        if self.lanes.len() >= max_lane_limit() {
            return Err(RippleEditError::MaxItemsExceeded(
                "自动化通道".to_string(),
                max_lane_limit(),
            ));
        }
        if self.lanes.contains_key(&lane.id) {
            return Err(RippleEditError::DuplicateAutomationLane(
                lane.id.to_string(),
            ));
        }
        if !self.tracks.contains_key(&lane.track_id) {
            return Err(RippleEditError::TrackNotFound(lane.track_id.to_string()));
        }
        self.lanes.insert(lane.id.clone(), lane);
        Ok(())
    }

    pub fn clips_on_track(&self, track_id: &TrackId) -> Vec<&ClipSpec> {
        let mut list: Vec<&ClipSpec> = self
            .clips
            .values()
            .filter(|c| &c.track_id == track_id)
            .collect();
        list.sort_by_key(|c| (c.range.start.value(), c.range.end.value(), c.id.as_str()));
        list
    }

    pub fn snapshot(&self) -> TimelineSnapshot {
        TimelineSnapshot {
            tracks: self.tracks.clone(),
            groups: self.groups.clone(),
            clips: self.clips.clone(),
            markers: self.markers.clone(),
            lanes: self.lanes.clone(),
            version: self.version,
        }
    }

    pub fn restore_snapshot(&mut self, snap: TimelineSnapshot) {
        self.tracks = snap.tracks;
        self.groups = snap.groups;
        self.clips = snap.clips;
        self.markers = snap.markers;
        self.lanes = snap.lanes;
        self.version = snap.version;
    }

    fn push_undo(&mut self, snap: TimelineSnapshot) {
        if self.undo_stack.len() >= max_undo_limit() {
            self.undo_stack.remove(0);
        }
        self.undo_stack.push(snap);
        self.redo_stack.clear();
    }

    pub fn undo(&mut self) -> Result<u64, RippleEditError> {
        let prev = self
            .undo_stack
            .pop()
            .ok_or(RippleEditError::UndoStackEmpty)?;
        let current = self.snapshot();
        self.redo_stack.push(current);
        self.restore_snapshot(prev);
        Ok(self.version)
    }

    pub fn redo(&mut self) -> Result<u64, RippleEditError> {
        let next = self
            .redo_stack
            .pop()
            .ok_or(RippleEditError::RedoStackEmpty)?;
        let current = self.snapshot();
        self.undo_stack.push(current);
        self.restore_snapshot(next);
        Ok(self.version)
    }

    pub fn validate(&self) -> Result<ValidationReport, RippleEditError> {
        let mut warnings = Vec::new();
        for track in self.tracks.values() {
            if let Some(ref gid) = track.group_id {
                let group = self
                    .groups
                    .get(gid)
                    .ok_or_else(|| RippleEditError::GroupNotFound(gid.to_string()))?;
                if !group.member_tracks.contains(&track.id) {
                    warnings.push(format!("轨道 {} 引用了未包含自身的组 {}", track.id, gid));
                }
            }
            if !track.allow_overlap {
                let ordered = self.clips_on_track(&track.id);
                for pair in ordered.windows(2) {
                    if let [a, b] = pair {
                        if a.range.overlaps(b.range) {
                            return Err(RippleEditError::ClipOverlap(
                                a.id.to_string(),
                                b.id.to_string(),
                            ));
                        }
                    }
                }
            }
        }
        for group in self.groups.values() {
            for tid in &group.member_tracks {
                if !self.tracks.contains_key(tid) {
                    return Err(RippleEditError::TrackNotFound(tid.to_string()));
                }
            }
        }
        for clip in self.clips.values() {
            if !self.tracks.contains_key(&clip.track_id) {
                return Err(RippleEditError::TrackNotFound(clip.track_id.to_string()));
            }
            clip.fade.validate_for_duration(clip.range.duration())?;
        }
        let point_count = self.lanes.values().map(|l| l.points.len()).sum();
        Ok(ValidationReport {
            track_count: self.tracks.len(),
            group_count: self.groups.len(),
            clip_count: self.clips.len(),
            marker_count: self.markers.len(),
            lane_count: self.lanes.len(),
            point_count,
            is_valid: true,
            warnings,
        })
    }

    fn snap_pos(&self, pos: SamplePos, mode: SnapMode) -> SamplePos {
        match mode {
            SnapMode::Off => pos,
            SnapMode::Tick => self.grid.snap_to_tick(pos),
            SnapMode::Beat => self.grid.snap_to_beat(pos),
            SnapMode::Bar => self.grid.snap_to_bar(pos),
        }
    }

    fn resolve_target_tracks(
        &self,
        req: &RippleEditRequest,
        conflicts: &mut Vec<ConflictEntry>,
    ) -> Result<
        (
            BTreeMap<TrackId, AffectedTrackEntry>,
            BTreeSet<SyncLockGroupId>,
        ),
        RippleEditError,
    > {
        let mut seed_tracks = BTreeSet::new();
        let mut resolved_groups = BTreeSet::new();
        let mut expanded_set = BTreeSet::new();

        match req.config.scope {
            RippleScope::Off => return Ok((BTreeMap::new(), BTreeSet::new())),
            RippleScope::SingleTrack => {
                let tid = req
                    .target_track
                    .as_ref()
                    .ok_or(RippleEditError::EmptyOperation)?;
                if !self.tracks.contains_key(tid) {
                    return Err(RippleEditError::TrackNotFound(tid.to_string()));
                }
                seed_tracks.insert(tid.clone());
            }
            RippleScope::SyncLockGroup => {
                let gid = if let Some(ref g) = req.target_group {
                    g.clone()
                } else if let Some(ref tid) = req.target_track {
                    let t = self
                        .tracks
                        .get(tid)
                        .ok_or_else(|| RippleEditError::TrackNotFound(tid.to_string()))?;
                    t.group_id.clone().ok_or_else(|| {
                        RippleEditError::SyncLockConflict(format!(
                            "轨道 {tid} 未加入任何同步锁定组"
                        ))
                    })?
                } else {
                    return Err(RippleEditError::EmptyOperation);
                };
                let group = self
                    .groups
                    .get(&gid)
                    .ok_or_else(|| RippleEditError::GroupNotFound(gid.to_string()))?;
                resolved_groups.insert(gid);
                for tid in &group.member_tracks {
                    seed_tracks.insert(tid.clone());
                }
            }
            RippleScope::SelectedTracks => {
                for tid in &req.selected_tracks {
                    if !self.tracks.contains_key(tid) {
                        return Err(RippleEditError::TrackNotFound(tid.to_string()));
                    }
                    seed_tracks.insert(tid.clone());
                }
                if seed_tracks.is_empty() {
                    return Err(RippleEditError::EmptyOperation);
                }
            }
            RippleScope::AllTracks => {
                for tid in self.tracks.keys() {
                    seed_tracks.insert(tid.clone());
                }
            }
        }

        if req.config.respect_sync_lock_groups && req.config.scope != RippleScope::Off {
            let snapshot_seed: Vec<TrackId> = seed_tracks.iter().cloned().collect();
            for tid in snapshot_seed {
                if let Some(track) = self.tracks.get(&tid) {
                    if let Some(ref gid) = track.group_id {
                        if let Some(group) = self.groups.get(gid) {
                            let all_present = group
                                .member_tracks
                                .iter()
                                .all(|m| seed_tracks.contains(m) || expanded_set.contains(m));
                            if !all_present {
                                if req.config.strict_group_atomicity
                                    && req.config.scope == RippleScope::SelectedTracks
                                    && req.config.conflict_policy == ConflictResolution::Abort
                                {
                                    conflicts.push(ConflictEntry {
                                        kind: ConflictKind::PartialGroup,
                                        severity: ConflictSeverity::Blocking,
                                        target_id: gid.to_string(),
                                        message: format!(
                                            "同步锁定组 {gid} 仅选中部分轨道，触发原子性保护"
                                        ),
                                    });
                                }
                                if track.sync_lock_enabled {
                                    resolved_groups.insert(gid.clone());
                                    for member in &group.member_tracks {
                                        if !seed_tracks.contains(member) {
                                            expanded_set.insert(member.clone());
                                        }
                                    }
                                }
                            } else {
                                resolved_groups.insert(gid.clone());
                            }
                        }
                    }
                }
            }
        }

        let mut all_tracks = seed_tracks;
        all_tracks.extend(expanded_set.iter().cloned());

        let mut resolved = BTreeMap::new();
        for tid in all_tracks {
            if let Some(track) = self.tracks.get(&tid) {
                let group_locked =
                    match track.group_id.as_ref().and_then(|gid| self.groups.get(gid)) {
                        Some(g) => g.locked,
                        None => false,
                    };
                let is_locked = track.is_effective_locked() || group_locked;
                if is_locked {
                    let sev = if req.config.conflict_policy == ConflictResolution::SkipLocked {
                        ConflictSeverity::Warning
                    } else {
                        ConflictSeverity::Blocking
                    };
                    let kind = if group_locked {
                        ConflictKind::LockedGroup
                    } else {
                        ConflictKind::LockedTrack
                    };
                    conflicts.push(ConflictEntry {
                        kind,
                        severity: sev,
                        target_id: tid.to_string(),
                        message: if group_locked {
                            format!("轨道 {tid} 所属同步锁定组已锁定")
                        } else {
                            format!("轨道 {tid} 已锁定")
                        },
                    });
                }
                let applied_delta =
                    if is_locked && req.config.conflict_policy == ConflictResolution::SkipLocked {
                        SampleDelta::zero()
                    } else {
                        req.delta
                    };
                resolved.insert(
                    tid.clone(),
                    AffectedTrackEntry {
                        track_id: tid.clone(),
                        group_id: track.group_id.clone(),
                        expanded_by_sync_lock: expanded_set.contains(&tid),
                        locked: is_locked,
                        applied_delta,
                    },
                );
            }
        }
        Ok((resolved, resolved_groups))
    }

    pub fn plan_ripple_edit(
        &self,
        req: &RippleEditRequest,
    ) -> Result<RippleEditPlan, RippleEditError> {
        if self.tracks.is_empty() {
            return Err(RippleEditError::EmptyProject);
        }
        if req.delta.is_zero() {
            return Err(RippleEditError::ZeroDelta);
        }
        let anchor = self.snap_pos(req.anchor, req.config.snap_mode);
        let mut conflicts = Vec::new();
        if let Some(limit) = req.config.max_shift_samples {
            if req.delta.abs() > limit {
                conflicts.push(ConflictEntry {
                    kind: ConflictKind::MaxShiftExceeded,
                    severity: ConflictSeverity::Blocking,
                    target_id: req.op_id.to_string(),
                    message: format!("波纹偏移量 {} 超出允许上限 {}", req.delta.abs(), limit),
                });
            }
        }
        let (resolved_tracks, resolved_groups) = self.resolve_target_tracks(req, &mut conflicts)?;
        let delete_range_opt = if req.delta.is_negative() {
            Some(TimeRange::new(
                anchor,
                SamplePos(anchor.value().saturating_add(req.delta.abs())),
            )?)
        } else {
            None
        };

        let mut clip_plans = Vec::new();
        let (mut total_shifted_clips, mut total_deleted_clips) = (0usize, 0usize);
        let (mut total_split_clips, mut total_trimmed_clips) = (0usize, 0usize);

        for clip in self.clips.values() {
            let Some(track_entry) = resolved_tracks.get(&clip.track_id) else {
                continue;
            };
            if track_entry.locked && req.config.conflict_policy == ConflictResolution::SkipLocked {
                clip_plans.push(ClipPlanEntry {
                    clip_id: clip.id.clone(),
                    track_id: clip.track_id.clone(),
                    action: ClipActionKind::SkipLocked,
                    old_range: clip.range,
                    new_range: Some(clip.range),
                    split_tail_range: None,
                    applied_delta: SampleDelta::zero(),
                    new_fade: clip.fade,
                    reason: "轨道或组已锁定，已跳过".to_string(),
                });
                continue;
            }
            if clip.locked && clip.range.end.value() > anchor.value() {
                let sev = if req.config.conflict_policy == ConflictResolution::SkipLocked {
                    ConflictSeverity::Warning
                } else {
                    ConflictSeverity::Blocking
                };
                conflicts.push(ConflictEntry {
                    kind: ConflictKind::LockedClip,
                    severity: sev,
                    target_id: clip.id.to_string(),
                    message: format!("片段 {} 已锁定，无法执行波纹编辑", clip.id),
                });
                if req.config.conflict_policy == ConflictResolution::SkipLocked {
                    clip_plans.push(ClipPlanEntry {
                        clip_id: clip.id.clone(),
                        track_id: clip.track_id.clone(),
                        action: ClipActionKind::SkipLocked,
                        old_range: clip.range,
                        new_range: Some(clip.range),
                        split_tail_range: None,
                        applied_delta: SampleDelta::zero(),
                        new_fade: clip.fade,
                        reason: "片段已锁定，已跳过".to_string(),
                    });
                    continue;
                }
            }

            if req.delta.is_positive() {
                if clip.range.start.value() >= anchor.value() {
                    total_shifted_clips += 1;
                    clip_plans.push(ClipPlanEntry {
                        clip_id: clip.id.clone(),
                        track_id: clip.track_id.clone(),
                        action: ClipActionKind::Shift,
                        old_range: clip.range,
                        new_range: Some(clip.range.saturating_shift(req.delta)),
                        split_tail_range: None,
                        applied_delta: req.delta,
                        new_fade: clip.fade,
                        reason: "位于锚点之后，整体后移".to_string(),
                    });
                } else if clip.range.strictly_inside(anchor) {
                    match req.config.split_policy {
                        SplitPolicy::RejectSplit => conflicts.push(ConflictEntry {
                            kind: ConflictKind::SplitRequired,
                            severity: ConflictSeverity::Blocking,
                            target_id: clip.id.to_string(),
                            message: format!("片段 {} 跨越锚点，当前策略禁止拆分", clip.id),
                        }),
                        SplitPolicy::SplitAndShiftTail => {
                            if let Some((left, right)) = clip.range.split_at(anchor) {
                                total_split_clips += 1;
                                clip_plans.push(ClipPlanEntry {
                                    clip_id: clip.id.clone(),
                                    track_id: clip.track_id.clone(),
                                    action: ClipActionKind::Split,
                                    old_range: clip.range,
                                    new_range: Some(left),
                                    split_tail_range: Some(right.saturating_shift(req.delta)),
                                    applied_delta: req.delta,
                                    new_fade: clip.fade.adjust_for_duration(
                                        left.duration(),
                                        req.config.crossfade_mode,
                                    ),
                                    reason: "跨越锚点，拆分并后移后半段".to_string(),
                                });
                            }
                        }
                        SplitPolicy::KeepLeftTrimmed => {
                            let left = TimeRange::new(clip.range.start, anchor)?;
                            total_trimmed_clips += 1;
                            clip_plans.push(ClipPlanEntry {
                                clip_id: clip.id.clone(),
                                track_id: clip.track_id.clone(),
                                action: ClipActionKind::TrimRight,
                                old_range: clip.range,
                                new_range: Some(left),
                                split_tail_range: None,
                                applied_delta: SampleDelta::zero(),
                                new_fade: clip.fade.adjust_for_duration(
                                    left.duration(),
                                    req.config.crossfade_mode,
                                ),
                                reason: "跨越锚点，保留左侧并裁剪".to_string(),
                            });
                        }
                        SplitPolicy::KeepRightShifted => {
                            let right = TimeRange::new(anchor, clip.range.end)?;
                            let shifted = right.saturating_shift(req.delta);
                            total_trimmed_clips += 1;
                            clip_plans.push(ClipPlanEntry {
                                clip_id: clip.id.clone(),
                                track_id: clip.track_id.clone(),
                                action: ClipActionKind::TrimLeft,
                                old_range: clip.range,
                                new_range: Some(shifted),
                                split_tail_range: None,
                                applied_delta: req.delta,
                                new_fade: clip.fade.adjust_for_duration(
                                    shifted.duration(),
                                    req.config.crossfade_mode,
                                ),
                                reason: "跨越锚点，裁剪左侧并后移右侧".to_string(),
                            });
                        }
                        SplitPolicy::PushWholeClip => {
                            total_shifted_clips += 1;
                            clip_plans.push(ClipPlanEntry {
                                clip_id: clip.id.clone(),
                                track_id: clip.track_id.clone(),
                                action: ClipActionKind::Shift,
                                old_range: clip.range,
                                new_range: Some(clip.range.saturating_shift(req.delta)),
                                split_tail_range: None,
                                applied_delta: req.delta,
                                new_fade: clip.fade,
                                reason: "跨越锚点，整体后推".to_string(),
                            });
                        }
                    }
                }
            } else if let Some(del_r) = delete_range_opt {
                if clip.range.end.value() <= del_r.start.value() {
                    continue;
                } else if clip.range.start.value() >= del_r.end.value() {
                    if let Some(new_r) = clip.range.checked_shift(req.delta) {
                        total_shifted_clips += 1;
                        clip_plans.push(ClipPlanEntry {
                            clip_id: clip.id.clone(),
                            track_id: clip.track_id.clone(),
                            action: ClipActionKind::Shift,
                            old_range: clip.range,
                            new_range: Some(new_r),
                            split_tail_range: None,
                            applied_delta: req.delta,
                            new_fade: clip.fade,
                            reason: "位于删除区间之后，整体前移".to_string(),
                        });
                    } else {
                        let clamped = clip.range.saturating_shift(req.delta);
                        let sev = if req.config.conflict_policy == ConflictResolution::ClampToZero {
                            ConflictSeverity::Warning
                        } else {
                            ConflictSeverity::Blocking
                        };
                        conflicts.push(ConflictEntry {
                            kind: ConflictKind::NegativeBoundary,
                            severity: sev,
                            target_id: clip.id.to_string(),
                            message: format!("片段 {} 前移将越过时间轴零点", clip.id),
                        });
                        if req.config.conflict_policy == ConflictResolution::ClampToZero {
                            total_shifted_clips += 1;
                            clip_plans.push(ClipPlanEntry {
                                clip_id: clip.id.clone(),
                                track_id: clip.track_id.clone(),
                                action: ClipActionKind::ClampShift,
                                old_range: clip.range,
                                new_range: Some(clamped),
                                split_tail_range: None,
                                applied_delta: clamped.start.diff(clip.range.start),
                                new_fade: clip.fade,
                                reason: "前移触碰零点，已钳位至零点".to_string(),
                            });
                        }
                    }
                } else if clip.range.start.value() >= del_r.start.value()
                    && clip.range.end.value() <= del_r.end.value()
                {
                    total_deleted_clips += 1;
                    clip_plans.push(ClipPlanEntry {
                        clip_id: clip.id.clone(),
                        track_id: clip.track_id.clone(),
                        action: ClipActionKind::Delete,
                        old_range: clip.range,
                        new_range: None,
                        split_tail_range: None,
                        applied_delta: SampleDelta::zero(),
                        new_fade: FadeSpec::none(),
                        reason: "完全落入删除区间，已移除".to_string(),
                    });
                } else if clip.range.start.value() < del_r.start.value()
                    && clip.range.end.value() > del_r.end.value()
                {
                    let new_dur = clip.range.duration().saturating_sub(del_r.duration());
                    let new_r = TimeRange::new(
                        clip.range.start,
                        SamplePos(clip.range.start.value().saturating_add(new_dur)),
                    )?;
                    total_trimmed_clips += 1;
                    clip_plans.push(ClipPlanEntry {
                        clip_id: clip.id.clone(),
                        track_id: clip.track_id.clone(),
                        action: ClipActionKind::TrimRight,
                        old_range: clip.range,
                        new_range: Some(new_r),
                        split_tail_range: None,
                        applied_delta: req.delta,
                        new_fade: clip
                            .fade
                            .adjust_for_duration(new_r.duration(), req.config.crossfade_mode),
                        reason: "中段抽除并闭合".to_string(),
                    });
                } else if clip.range.start.value() < del_r.start.value() {
                    let new_r = TimeRange::new(clip.range.start, del_r.start)?;
                    total_trimmed_clips += 1;
                    clip_plans.push(ClipPlanEntry {
                        clip_id: clip.id.clone(),
                        track_id: clip.track_id.clone(),
                        action: ClipActionKind::TrimRight,
                        old_range: clip.range,
                        new_range: Some(new_r),
                        split_tail_range: None,
                        applied_delta: SampleDelta::zero(),
                        new_fade: clip
                            .fade
                            .adjust_for_duration(new_r.duration(), req.config.crossfade_mode),
                        reason: "尾部落入删除区间，已裁剪右侧".to_string(),
                    });
                } else {
                    let remaining = clip.range.end.value().saturating_sub(del_r.end.value());
                    let new_r = TimeRange::new(
                        del_r.start,
                        SamplePos(del_r.start.value().saturating_add(remaining)),
                    )?;
                    total_trimmed_clips += 1;
                    clip_plans.push(ClipPlanEntry {
                        clip_id: clip.id.clone(),
                        track_id: clip.track_id.clone(),
                        action: ClipActionKind::TrimLeft,
                        old_range: clip.range,
                        new_range: Some(new_r),
                        split_tail_range: None,
                        applied_delta: del_r.start.diff(clip.range.start),
                        new_fade: clip
                            .fade
                            .adjust_for_duration(new_r.duration(), req.config.crossfade_mode),
                        reason: "头部落入删除区间，已裁剪左侧并前移".to_string(),
                    });
                }
            }
        }

        let mut marker_plans = Vec::new();
        let mut total_shifted_markers = 0usize;
        if req.config.marker_policy != MarkerFollowPolicy::Ignore {
            for marker in self.markers.values() {
                let in_scope = match req.config.marker_policy {
                    MarkerFollowPolicy::Ignore => false,
                    MarkerFollowPolicy::FollowAll => true,
                    MarkerFollowPolicy::FollowWhenInScope => {
                        if let Some(ref tid) = marker.attached_track_id {
                            resolved_tracks.contains_key(tid)
                        } else if let Some(ref gid) = marker.group_id {
                            resolved_groups.contains(gid)
                        } else {
                            req.config.scope == RippleScope::AllTracks
                                || !resolved_groups.is_empty()
                        }
                    }
                    MarkerFollowPolicy::FollowLockedOnly => marker.locked,
                    MarkerFollowPolicy::FollowInsideRange => {
                        marker.position.value() >= anchor.value()
                    }
                };
                if !in_scope || !marker.follow_ripple || marker.position.value() < anchor.value() {
                    continue;
                }
                if marker.locked && req.config.marker_policy != MarkerFollowPolicy::FollowLockedOnly
                {
                    marker_plans.push(MarkerPlanEntry {
                        marker_id: marker.id.clone(),
                        action: MarkerActionKind::SkipLocked,
                        old_pos: marker.position,
                        new_pos: Some(marker.position),
                        old_end_pos: marker.end_position,
                        new_end_pos: marker.end_position,
                        applied_delta: SampleDelta::zero(),
                    });
                    continue;
                }
                if let Some(del_r) = delete_range_opt {
                    if del_r.contains(marker.position) {
                        marker_plans.push(MarkerPlanEntry {
                            marker_id: marker.id.clone(),
                            action: MarkerActionKind::Delete,
                            old_pos: marker.position,
                            new_pos: None,
                            old_end_pos: marker.end_position,
                            new_end_pos: None,
                            applied_delta: SampleDelta::zero(),
                        });
                        continue;
                    }
                }
                let new_pos = marker.position.saturating_shift(req.delta);
                let new_end = marker.end_position.map(|e| e.saturating_shift(req.delta));
                total_shifted_markers += 1;
                marker_plans.push(MarkerPlanEntry {
                    marker_id: marker.id.clone(),
                    action: if marker.position.checked_shift(req.delta).is_some() {
                        MarkerActionKind::Shift
                    } else {
                        MarkerActionKind::ClampShift
                    },
                    old_pos: marker.position,
                    new_pos: Some(new_pos),
                    old_end_pos: marker.end_position,
                    new_end_pos: new_end,
                    applied_delta: new_pos.diff(marker.position),
                });
            }
        }

        let mut automation_plans = Vec::new();
        let mut total_shifted_points = 0usize;
        if req.config.automation_policy != AutomationFollowPolicy::Ignore {
            for lane in self.lanes.values() {
                let Some(track_entry) = resolved_tracks.get(&lane.track_id) else {
                    continue;
                };
                if !lane.follow_ripple || track_entry.locked {
                    continue;
                }
                for pt in lane.points.values() {
                    if pt.position.value() < anchor.value() {
                        continue;
                    }
                    if lane.locked {
                        automation_plans.push(AutomationPlanEntry {
                            lane_id: lane.id.clone(),
                            point_id: pt.id.clone(),
                            action: AutomationPointActionKind::SkipLocked,
                            old_pos: pt.position,
                            new_pos: Some(pt.position),
                            applied_delta: SampleDelta::zero(),
                        });
                        continue;
                    }
                    if let Some(del_r) = delete_range_opt {
                        if del_r.contains(pt.position)
                            && req.config.automation_policy
                                == AutomationFollowPolicy::DeleteInRangeAndClose
                        {
                            automation_plans.push(AutomationPlanEntry {
                                lane_id: lane.id.clone(),
                                point_id: pt.id.clone(),
                                action: AutomationPointActionKind::Delete,
                                old_pos: pt.position,
                                new_pos: None,
                                applied_delta: SampleDelta::zero(),
                            });
                            continue;
                        }
                    }
                    let new_pos = pt.position.saturating_shift(req.delta);
                    total_shifted_points += 1;
                    automation_plans.push(AutomationPlanEntry {
                        lane_id: lane.id.clone(),
                        point_id: pt.id.clone(),
                        action: if pt.position.checked_shift(req.delta).is_some() {
                            AutomationPointActionKind::Shift
                        } else {
                            AutomationPointActionKind::ClampShift
                        },
                        old_pos: pt.position,
                        new_pos: Some(new_pos),
                        applied_delta: new_pos.diff(pt.position),
                    });
                }
            }
        }

        let (alignment_checks, max_drift_samples) =
            self.evaluate_plan_alignment(&clip_plans, &resolved_groups, anchor, &mut conflicts);
        let has_blocking = conflicts
            .iter()
            .any(|c| c.severity == ConflictSeverity::Blocking);

        Ok(RippleEditPlan {
            op_id: req.op_id.clone(),
            kind: req.kind,
            scope: req.config.scope,
            anchor,
            requested_delta: req.delta,
            resolved_tracks,
            resolved_groups,
            clip_plans,
            marker_plans,
            automation_plans,
            conflicts,
            alignment_checks,
            total_shifted_clips,
            total_deleted_clips,
            total_split_clips,
            total_trimmed_clips,
            total_shifted_markers,
            total_shifted_points,
            max_drift_samples,
            can_commit: !has_blocking,
        })
    }

    fn evaluate_plan_alignment(
        &self,
        clip_plans: &[ClipPlanEntry],
        resolved_groups: &BTreeSet<SyncLockGroupId>,
        anchor: SamplePos,
        conflicts: &mut Vec<ConflictEntry>,
    ) -> (Vec<AlignmentCheckEntry>, i64) {
        let mut after_starts: BTreeMap<ClipId, i64> = self
            .clips
            .iter()
            .map(|(id, c)| (id.clone(), c.range.start.value()))
            .collect();
        for plan in clip_plans {
            match plan.new_range {
                Some(r) => {
                    after_starts.insert(plan.clip_id.clone(), r.start.value());
                }
                None => {
                    after_starts.remove(&plan.clip_id);
                }
            }
        }
        let mut checks = Vec::new();
        let mut max_drift = 0i64;
        for gid in resolved_groups {
            let Some(group) = self.groups.get(gid) else {
                continue;
            };
            if !group.preserve_phase_offset {
                continue;
            }
            let mut group_clips: Vec<&ClipSpec> = self
                .clips
                .values()
                .filter(|c| {
                    group.member_tracks.contains(&c.track_id)
                        && c.range.start.value() >= anchor.value()
                })
                .collect();
            group_clips.sort_by_key(|c| (c.range.start.value(), c.id.as_str()));
            if let Some(first) = group_clips.first() {
                let Some(first_after) = after_starts.get(&first.id) else {
                    continue;
                };
                for other in group_clips.iter().skip(1) {
                    if other.track_id == first.track_id {
                        continue;
                    }
                    let Some(other_after) = after_starts.get(&other.id) else {
                        continue;
                    };
                    let before_off = other
                        .range
                        .start
                        .value()
                        .saturating_sub(first.range.start.value());
                    let after_off = other_after.saturating_sub(*first_after);
                    let drift = after_off.saturating_sub(before_off).saturating_abs();
                    let within = drift <= group.max_drift_samples;
                    if drift > max_drift {
                        max_drift = drift;
                    }
                    if !within && group.strict_boundary_check {
                        conflicts.push(ConflictEntry {
                            kind: ConflictKind::AlignmentDrift,
                            severity: ConflictSeverity::Blocking,
                            target_id: gid.to_string(),
                            message: format!(
                                "同步锁定组 {gid} 片段 {} 与 {} 相对偏移变化 {drift} 采样",
                                first.id, other.id
                            ),
                        });
                    }
                    checks.push(AlignmentCheckEntry {
                        group_id: gid.clone(),
                        clip_a: first.id.clone(),
                        clip_b: other.id.clone(),
                        before_offset: before_off,
                        after_offset: after_off,
                        drift,
                        within_tolerance: within,
                    });
                }
            }
        }
        (checks, max_drift)
    }

    pub fn apply_ripple_edit(
        &mut self,
        req: &RippleEditRequest,
    ) -> Result<RippleCommitResult, RippleEditError> {
        let plan = self.plan_ripple_edit(req)?;
        if req.config.dry_run {
            return Ok(RippleCommitResult {
                plan,
                version_after: self.version,
                undo_depth: self.undo_stack.len(),
                snapshot_taken: false,
            });
        }
        self.apply_plan(&plan, &req.label)
    }

    pub fn apply_plan(
        &mut self,
        plan: &RippleEditPlan,
        label: &str,
    ) -> Result<RippleCommitResult, RippleEditError> {
        if !plan.can_commit {
            if let Some(block) = plan.blocking_conflicts().first() {
                return match block.kind {
                    ConflictKind::LockedTrack => {
                        Err(RippleEditError::TrackLocked(block.target_id.clone()))
                    }
                    ConflictKind::LockedGroup => {
                        Err(RippleEditError::GroupLocked(block.target_id.clone()))
                    }
                    ConflictKind::LockedClip => {
                        Err(RippleEditError::ClipLocked(block.target_id.clone()))
                    }
                    ConflictKind::SplitRequired => {
                        Err(RippleEditError::SplitClipBlocked(block.target_id.clone()))
                    }
                    ConflictKind::NegativeBoundary => Err(RippleEditError::NegativeTimelineShift(
                        block.target_id.clone(),
                        plan.requested_delta.value(),
                    )),
                    ConflictKind::PartialGroup => Err(RippleEditError::PartialGroupSelection(
                        block.target_id.clone(),
                    )),
                    ConflictKind::AlignmentDrift => Err(RippleEditError::AlignmentDrift(
                        block.target_id.clone(),
                        plan.max_drift_samples,
                        0,
                    )),
                    _ => Err(RippleEditError::SyncLockConflict(block.message.clone())),
                };
            }
        }
        let snap = self.snapshot();
        let mut new_clips = Vec::new();
        for entry in &plan.clip_plans {
            match entry.action {
                ClipActionKind::NoChange | ClipActionKind::SkipLocked => {}
                ClipActionKind::Delete => {
                    self.clips.remove(&entry.clip_id);
                }
                ClipActionKind::Shift
                | ClipActionKind::ClampShift
                | ClipActionKind::TrimRight
                | ClipActionKind::TrimLeft => {
                    if let Some(new_r) = entry.new_range {
                        if let Some(clip) = self.clips.get_mut(&entry.clip_id) {
                            clip.range = new_r;
                            clip.fade = entry.new_fade;
                        }
                    }
                }
                ClipActionKind::Split => {
                    if let (Some(left_r), Some(tail_r)) = (entry.new_range, entry.split_tail_range)
                    {
                        if let Some(clip) = self.clips.get_mut(&entry.clip_id) {
                            let mut tail = clip.clone();
                            clip.range = left_r;
                            clip.fade = entry.new_fade;
                            self.split_counter += 1;
                            tail.id =
                                ClipId::new(&format!("{}_tail_{}", clip.id, self.split_counter))?;
                            tail.range = tail_r;
                            tail.source_offset =
                                clip.source_offset.saturating_add(left_r.duration());
                            tail.fade = FadeSpec::none();
                            new_clips.push(tail);
                        }
                    }
                }
            }
        }
        for tail in new_clips {
            self.clips.insert(tail.id.clone(), tail);
        }
        for mp in &plan.marker_plans {
            match mp.action {
                MarkerActionKind::NoChange | MarkerActionKind::SkipLocked => {}
                MarkerActionKind::Delete => {
                    self.markers.remove(&mp.marker_id);
                }
                MarkerActionKind::Shift | MarkerActionKind::ClampShift => {
                    if let Some(marker) = self.markers.get_mut(&mp.marker_id) {
                        if let Some(np) = mp.new_pos {
                            marker.position = np;
                        }
                        marker.end_position = mp.new_end_pos;
                    }
                }
            }
        }
        for ap in &plan.automation_plans {
            match ap.action {
                AutomationPointActionKind::NoChange | AutomationPointActionKind::SkipLocked => {}
                AutomationPointActionKind::Delete => {
                    if let Some(lane) = self.lanes.get_mut(&ap.lane_id) {
                        lane.points.remove(&ap.point_id);
                    }
                }
                AutomationPointActionKind::Shift | AutomationPointActionKind::ClampShift => {
                    if let Some(lane) = self.lanes.get_mut(&ap.lane_id) {
                        if let Some(pt) = lane.points.get_mut(&ap.point_id) {
                            if let Some(np) = ap.new_pos {
                                pt.position = np;
                            }
                        }
                    }
                }
            }
        }
        self.version = self.version.saturating_add(1);
        self.push_undo(snap);
        self.audit_log.push(AuditEntry {
            op_id: plan.op_id.clone(),
            kind: plan.kind,
            scope: plan.scope,
            label: label.to_string(),
            applied_delta: plan.requested_delta,
            affected_track_count: plan.resolved_tracks.len(),
            affected_clip_count: plan.clip_plans.len(),
            version_after: self.version,
        });
        Ok(RippleCommitResult {
            plan: plan.clone(),
            version_after: self.version,
            undo_depth: self.undo_stack.len(),
            snapshot_taken: true,
        })
    }

    pub fn batch_apply(
        &mut self,
        requests: &[RippleEditRequest],
    ) -> Result<Vec<RippleCommitResult>, RippleEditError> {
        if requests.is_empty() {
            return Err(RippleEditError::EmptyOperation);
        }
        let checkpoint = self.snapshot();
        let undo_len = self.undo_stack.len();
        let redo_backup = self.redo_stack.clone();
        let audit_len = self.audit_log.len();
        let mut results = Vec::with_capacity(requests.len());
        for req in requests {
            match self.apply_ripple_edit(req) {
                Ok(res) => results.push(res),
                Err(err) => {
                    self.restore_snapshot(checkpoint);
                    self.undo_stack.truncate(undo_len);
                    self.redo_stack = redo_backup;
                    self.audit_log.truncate(audit_len);
                    return Err(err);
                }
            }
        }
        Ok(results)
    }

    pub fn capture_phase_baselines(
        &self,
        group_id: &SyncLockGroupId,
    ) -> Result<BTreeMap<(ClipId, ClipId), i64>, RippleEditError> {
        let group = self
            .groups
            .get(group_id)
            .ok_or_else(|| RippleEditError::GroupNotFound(group_id.to_string()))?;
        let mut group_clips: Vec<&ClipSpec> = self
            .clips
            .values()
            .filter(|c| group.member_tracks.contains(&c.track_id))
            .collect();
        group_clips.sort_by_key(|c| (c.range.start.value(), c.id.as_str()));
        let mut map = BTreeMap::new();
        for i in 0..group_clips.len() {
            for j in (i + 1)..group_clips.len() {
                if group_clips[i].track_id != group_clips[j].track_id {
                    let offset = group_clips[j]
                        .range
                        .start
                        .value()
                        .saturating_sub(group_clips[i].range.start.value());
                    map.insert(
                        (group_clips[i].id.clone(), group_clips[j].id.clone()),
                        offset,
                    );
                }
            }
        }
        Ok(map)
    }

    pub fn verify_phase_baselines(
        &self,
        group_id: &SyncLockGroupId,
        baseline: &BTreeMap<(ClipId, ClipId), i64>,
    ) -> Result<Vec<AlignmentCheckEntry>, RippleEditError> {
        let group = self
            .groups
            .get(group_id)
            .ok_or_else(|| RippleEditError::GroupNotFound(group_id.to_string()))?;
        let mut checks = Vec::new();
        for ((a_id, b_id), before_off) in baseline {
            let (Some(ca), Some(cb)) = (self.clips.get(a_id), self.clips.get(b_id)) else {
                continue;
            };
            let after_off = cb
                .range
                .start
                .value()
                .saturating_sub(ca.range.start.value());
            let drift = after_off.saturating_sub(*before_off).saturating_abs();
            checks.push(AlignmentCheckEntry {
                group_id: group_id.clone(),
                clip_a: a_id.clone(),
                clip_b: b_id.clone(),
                before_offset: *before_off,
                after_offset: after_off,
                drift,
                within_tolerance: drift <= group.max_drift_samples,
            });
        }
        Ok(checks)
    }

    pub fn audit_group_alignment(
        &self,
        group_id: &SyncLockGroupId,
    ) -> Result<GroupAlignmentReport, RippleEditError> {
        let group = self
            .groups
            .get(group_id)
            .ok_or_else(|| RippleEditError::GroupNotFound(group_id.to_string()))?;
        let mut group_clips: Vec<&ClipSpec> = self
            .clips
            .values()
            .filter(|c| group.member_tracks.contains(&c.track_id))
            .collect();
        group_clips.sort_by_key(|c| (c.range.start.value(), c.id.as_str()));
        let (mut pair_count, mut max_drift) = (0usize, 0i64);
        let mut misaligned = Vec::new();
        for i in 0..group_clips.len() {
            for j in (i + 1)..group_clips.len() {
                if group_clips[i].track_id != group_clips[j].track_id {
                    pair_count += 1;
                    let diff = group_clips[j]
                        .range
                        .start
                        .value()
                        .saturating_sub(group_clips[i].range.start.value())
                        .saturating_abs();
                    if diff > max_drift {
                        max_drift = diff;
                    }
                    if diff > group.max_drift_samples {
                        misaligned.push((
                            group_clips[i].id.clone(),
                            group_clips[j].id.clone(),
                            diff,
                        ));
                    }
                }
            }
        }
        Ok(GroupAlignmentReport {
            group_id: group_id.clone(),
            member_count: group.member_tracks.len(),
            pair_count,
            max_drift_samples: max_drift,
            is_aligned: misaligned.is_empty(),
            misaligned_pairs: misaligned,
        })
    }

    pub fn audit_track_gaps(&self, track_id: &TrackId) -> Result<TrackGapReport, RippleEditError> {
        if !self.tracks.contains_key(track_id) {
            return Err(RippleEditError::TrackNotFound(track_id.to_string()));
        }
        let ordered = self.clips_on_track(track_id);
        let mut gaps = Vec::new();
        let mut overlaps = Vec::new();
        let mut total_content = 0i64;
        let mut total_gap = 0i64;
        for c in &ordered {
            total_content = total_content.saturating_add(c.range.duration());
        }
        for pair in ordered.windows(2) {
            if let [a, b] = pair {
                if a.range.end.value() < b.range.start.value() {
                    if let Ok(gap) = TimeRange::new(a.range.end, b.range.start) {
                        total_gap = total_gap.saturating_add(gap.duration());
                        gaps.push(gap);
                    }
                } else if a.range.overlaps(b.range) {
                    overlaps.push((a.id.clone(), b.id.clone()));
                }
            }
        }
        let span = match (ordered.first(), ordered.last()) {
            (Some(first), Some(last)) => TimeRange::new(first.range.start, last.range.end).ok(),
            _ => None,
        };
        Ok(TrackGapReport {
            track_id: track_id.clone(),
            clip_count: ordered.len(),
            gaps,
            overlaps,
            total_content_samples: total_content,
            total_gap_samples: total_gap,
            span,
        })
    }

    pub fn diagnose(&self) -> ProjectDiagnostics {
        let mut group_reports = Vec::new();
        for gid in self.groups.keys() {
            if let Ok(rep) = self.audit_group_alignment(gid) {
                group_reports.push(rep);
            }
        }
        let mut track_reports = Vec::new();
        let mut overlap_count = 0usize;
        for tid in self.tracks.keys() {
            if let Ok(rep) = self.audit_track_gaps(tid) {
                overlap_count += rep.overlaps.len();
                track_reports.push(rep);
            }
        }
        let locked_tracks = self
            .tracks
            .values()
            .filter(|t| t.is_effective_locked())
            .count();
        let locked_clips = self.clips.values().filter(|c| c.locked).count();
        let point_count = self.lanes.values().map(|l| l.points.len()).sum();
        let overall_aligned = group_reports.iter().all(|r| r.is_aligned) && overlap_count == 0;
        ProjectDiagnostics {
            track_count: self.tracks.len(),
            group_count: self.groups.len(),
            clip_count: self.clips.len(),
            marker_count: self.markers.len(),
            lane_count: self.lanes.len(),
            point_count,
            locked_tracks,
            locked_clips,
            group_reports,
            track_reports,
            overlap_count,
            overall_aligned,
        }
    }

    pub fn compute_common_safe_delta(
        &self,
        tracks: &BTreeSet<TrackId>,
        anchor: SamplePos,
        requested: SampleDelta,
    ) -> SampleDelta {
        if !requested.is_negative() {
            return requested;
        }
        let mut max_backward = requested.abs();
        for clip in self.clips.values() {
            if tracks.contains(&clip.track_id) && clip.range.start.value() >= anchor.value() {
                max_backward = max_backward.min(clip.range.start.value());
            }
        }
        SampleDelta::new(-max_backward)
    }

    pub fn format_plan_summary(&self, plan: &RippleEditPlan) -> String {
        format!(
            "操作={} 范围={:?} 轨道={} 组={} 移动片段={} 拆分={} 裁剪={} 删除={} 移动标记={} 移动关键帧={} 最大漂移={} 可提交={}",
            plan.op_id,
            plan.scope,
            plan.resolved_tracks.len(),
            plan.resolved_groups.len(),
            plan.total_shifted_clips,
            plan.total_split_clips,
            plan.total_trimmed_clips,
            plan.total_deleted_clips,
            plan.total_shifted_markers,
            plan.total_shifted_points,
            plan.max_drift_samples,
            plan.can_commit
        )
    }
}

#[cfg(test)]
mod tests;
