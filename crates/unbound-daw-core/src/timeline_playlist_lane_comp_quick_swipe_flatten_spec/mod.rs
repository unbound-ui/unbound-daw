use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MAX_LANES_LIMIT: usize = 128;
const MAX_CLIPS_PER_LANE: usize = 4096;
const MAX_SWIPE_SEGMENTS: usize = 4096;
const MAX_UNDO_HISTORY: usize = 64;
const MAX_CROSSFADE_SAMPLES: u64 = 192000;
const MIN_SAMPLE_RATE: u32 = 8000;
const MAX_SAMPLE_RATE: u32 = 384000;
const MAX_GAIN_DB: f64 = 24.0;
const MIN_GAIN_DB: f64 = -96.0;
const FNV_OFFSET_BASIS: u64 = 14695981039346656037;
const FNV_PRIME: u64 = 1099511628211;

pub type Res<T> = Result<T, CompSpecError>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TrackId(u64);

impl TrackId {
    pub fn new(value: u64) -> Res<Self> {
        if value == 0 {
            return Err(CompSpecError::InvalidIdentifier("轨道编号不能为零"));
        }
        Ok(Self(value))
    }

    pub fn get(self) -> u64 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PlaylistId(u64);

impl PlaylistId {
    pub fn new(value: u64) -> Res<Self> {
        if value == 0 {
            return Err(CompSpecError::InvalidIdentifier("播放列表编号不能为零"));
        }
        Ok(Self(value))
    }

    pub fn get(self) -> u64 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct LaneId(u64);

impl LaneId {
    pub fn new(value: u64) -> Res<Self> {
        if value == 0 {
            return Err(CompSpecError::InvalidIdentifier("泳道编号不能为零"));
        }
        Ok(Self(value))
    }

    pub fn get(self) -> u64 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TakeClipId(u64);

impl TakeClipId {
    pub fn new(value: u64) -> Res<Self> {
        if value == 0 {
            return Err(CompSpecError::InvalidIdentifier("录制片段编号不能为零"));
        }
        Ok(Self(value))
    }

    pub fn get(self) -> u64 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SwipeRegionId(u64);

impl SwipeRegionId {
    pub fn new(value: u64) -> Res<Self> {
        if value == 0 {
            return Err(CompSpecError::InvalidIdentifier("划选区域编号不能为零"));
        }
        Ok(Self(value))
    }

    pub fn get(self) -> u64 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CompVersionId(u64);

impl CompVersionId {
    pub fn new(value: u64) -> Res<Self> {
        if value == 0 {
            return Err(CompSpecError::InvalidIdentifier("拼接版本编号不能为零"));
        }
        Ok(Self(value))
    }

    pub fn get(self) -> u64 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ArchiveId(u64);

impl ArchiveId {
    pub fn new(value: u64) -> Res<Self> {
        if value == 0 {
            return Err(CompSpecError::InvalidIdentifier("归档记录编号不能为零"));
        }
        Ok(Self(value))
    }

    pub fn get(self) -> u64 {
        self.0
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum CompSpecError {
    InvalidIdentifier(&'static str),
    EmptyName(&'static str),
    InvalidSampleRate(u32),
    InvalidRange { start: u64, end: u64 },
    InvalidGainDb(f64),
    InvalidPitchCents(i32),
    InvalidCrossfadeLength(u64),
    InvalidPermille(u16),
    LaneNotFound(u64),
    LaneAlreadyExists(u64),
    LaneLocked(u64),
    LaneLimitExceeded(usize),
    ClipNotFound(u64),
    ClipAlreadyExists(u64),
    ClipLocked(u64),
    ClipOverlap { lane_id: u64, clip_id: u64 },
    ClipLimitExceeded(usize),
    SwipeDisabled,
    SwipeOutsideClip { lane_id: u64, start: u64, end: u64 },
    SwipeSegmentLimitExceeded(usize),
    SwipeRangeEmpty,
    VersionNotFound(u64),
    VersionAlreadyActive(u64),
    CannotDeleteActiveVersion(u64),
    CannotFlattenEmptyComp,
    NoCoverageForFlatten,
    ArchiveNotFound(u64),
    ArchiveIntegrityMismatch { expected: u64, actual: u64 },
    UndoStackEmpty,
    RedoStackEmpty,
    ArithmeticOverflow(&'static str),
    InvalidSnapGrid(u64),
}

impl fmt::Display for CompSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidIdentifier(msg) => write!(f, "标识符无效：{}", msg),
            Self::EmptyName(field) => write!(f, "名称字段不能为空：{}", field),
            Self::InvalidSampleRate(sr) => write!(f, "采样率超出允许范围：{} Hz", sr),
            Self::InvalidRange { start, end } => {
                write!(f, "采样区间无效：起点 {} 不小于终点 {}", start, end)
            }
            Self::InvalidGainDb(db) => write!(f, "增益分贝值无效：{:.2} dB", db),
            Self::InvalidPitchCents(cents) => write!(f, "音高音分偏移超出范围：{} cents", cents),
            Self::InvalidCrossfadeLength(len) => write!(f, "交叉淡化长度无效：{} 采样点", len),
            Self::InvalidPermille(val) => write!(f, "千分比参数超出范围：{}‰", val),
            Self::LaneNotFound(id) => write!(f, "未找到指定泳道：{}", id),
            Self::LaneAlreadyExists(id) => write!(f, "泳道编号已存在：{}", id),
            Self::LaneLocked(id) => write!(f, "泳道已锁定，拒绝修改：{}", id),
            Self::LaneLimitExceeded(limit) => write!(f, "泳道数量超过上限：{}", limit),
            Self::ClipNotFound(id) => write!(f, "未找到指定录制片段：{}", id),
            Self::ClipAlreadyExists(id) => write!(f, "录制片段编号已存在：{}", id),
            Self::ClipLocked(id) => write!(f, "录制片段已锁定，拒绝修改：{}", id),
            Self::ClipOverlap { lane_id, clip_id } => {
                write!(f, "泳道 {} 内片段 {} 与现有片段发生重叠", lane_id, clip_id)
            }
            Self::ClipLimitExceeded(limit) => write!(f, "单泳道片段数量超过上限：{}", limit),
            Self::SwipeDisabled => write!(f, "当前播放列表未启用快速划选模式"),
            Self::SwipeOutsideClip {
                lane_id,
                start,
                end,
            } => {
                write!(
                    f,
                    "划选区间 [{}, {}) 超出泳道 {} 可用片段范围",
                    start, end, lane_id
                )
            }
            Self::SwipeSegmentLimitExceeded(limit) => {
                write!(f, "划选拼接片段数超过上限：{}", limit)
            }
            Self::SwipeRangeEmpty => write!(f, "划选区间为空，无法执行操作"),
            Self::VersionNotFound(id) => write!(f, "未找到指定拼接版本：{}", id),
            Self::VersionAlreadyActive(id) => write!(f, "拼接版本 {} 当前已处于激活状态", id),
            Self::CannotDeleteActiveVersion(id) => write!(f, "无法删除当前激活的拼接版本：{}", id),
            Self::CannotFlattenEmptyComp => write!(f, "当前拼接结果为空，无法执行平坦化"),
            Self::NoCoverageForFlatten => write!(f, "过滤后无有效拼接片段，中止平坦化"),
            Self::ArchiveNotFound(id) => write!(f, "未找到指定归档记录：{}", id),
            Self::ArchiveIntegrityMismatch { expected, actual } => {
                write!(
                    f,
                    "归档指纹校验失败：期望 {:016x}，实际 {:016x}",
                    expected, actual
                )
            }
            Self::UndoStackEmpty => write!(f, "撤销栈为空，无历史操作可撤销"),
            Self::RedoStackEmpty => write!(f, "重做栈为空，无操作可重做"),
            Self::ArithmeticOverflow(op) => write!(f, "数值计算溢出：{}", op),
            Self::InvalidSnapGrid(grid) => write!(f, "吸附网格步长无效：{} 采样点", grid),
        }
    }
}

impl Error for CompSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SampleRange {
    start: u64,
    end: u64,
}

impl SampleRange {
    pub fn new(start: u64, end: u64) -> Res<Self> {
        if start >= end {
            return Err(CompSpecError::InvalidRange { start, end });
        }
        Ok(Self { start, end })
    }

    pub fn start(self) -> u64 {
        self.start
    }

    pub fn end(self) -> u64 {
        self.end
    }

    pub fn len(self) -> u64 {
        self.end.saturating_sub(self.start)
    }

    pub fn is_empty(self) -> bool {
        self.start >= self.end
    }

    pub fn contains_point(self, point: u64) -> bool {
        point >= self.start && point < self.end
    }

    pub fn contains_range(self, other: Self) -> bool {
        other.start >= self.start && other.end <= self.end
    }

    pub fn overlaps(self, other: Self) -> bool {
        self.start < other.end && other.start < self.end
    }

    pub fn touches(self, other: Self) -> bool {
        self.end == other.start || other.end == self.start
    }

    pub fn intersection(self, other: Self) -> Option<Self> {
        let start = self.start.max(other.start);
        let end = self.end.min(other.end);
        if start < end {
            Some(Self { start, end })
        } else {
            None
        }
    }

    pub fn subtract(self, cut: Self) -> Vec<Self> {
        if !self.overlaps(cut) {
            return vec![self];
        }
        let mut out = Vec::new();
        if self.start < cut.start {
            out.push(Self {
                start: self.start,
                end: cut.start,
            });
        }
        if cut.end < self.end {
            out.push(Self {
                start: cut.end,
                end: self.end,
            });
        }
        out
    }

    pub fn union_span(self, other: Self) -> Self {
        Self {
            start: self.start.min(other.start),
            end: self.end.max(other.end),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LaneKind {
    MainComp,
    Take,
    MutedReference,
    ArchivedBackup,
}

impl LaneKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::MainComp => "主拼接泳道",
            Self::Take => "录制泳道",
            Self::MutedReference => "静音参考泳道",
            Self::ArchivedBackup => "归档备份泳道",
        }
    }

    pub fn can_source_swipe(self) -> bool {
        matches!(self, Self::Take | Self::MutedReference)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ClipQualityTag {
    Untagged,
    Selected,
    Favorite,
    Alternate,
    NeedsReview,
    Rejected,
}

impl ClipQualityTag {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Untagged => "未标记",
            Self::Selected => "已选用",
            Self::Favorite => "优选",
            Self::Alternate => "备选",
            Self::NeedsReview => "待复核",
            Self::Rejected => "已弃用",
        }
    }

    pub fn priority_score(self) -> u16 {
        match self {
            Self::Favorite => 1000,
            Self::Selected => 850,
            Self::Alternate => 650,
            Self::Untagged => 500,
            Self::NeedsReview => 300,
            Self::Rejected => 0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CrossfadeCurve {
    Linear,
    EqualPower,
    EqualGain,
    SCurve,
    CosineHalf,
}

impl CrossfadeCurve {
    pub fn code(self) -> u8 {
        match self {
            Self::Linear => 1,
            Self::EqualPower => 2,
            Self::EqualGain => 3,
            Self::SCurve => 4,
            Self::CosineHalf => 5,
        }
    }

    pub fn evaluate_pair(self, progress: f64) -> (f64, f64) {
        let t = progress.clamp(0.0, 1.0);
        let half_pi = std::f64::consts::FRAC_PI_2;
        match self {
            Self::Linear => (1.0 - t, t),
            Self::EqualPower => ((t * half_pi).cos(), (t * half_pi).sin()),
            Self::EqualGain => {
                let fade_out = 1.0 - t;
                let fade_in = t;
                (fade_out.sqrt(), fade_in.sqrt())
            }
            Self::SCurve => {
                let smooth = t * t * (3.0 - 2.0 * t);
                (1.0 - smooth, smooth)
            }
            Self::CosineHalf => {
                let fade_in = 0.5 * (1.0 - (t * std::f64::consts::PI).cos());
                (1.0 - fade_in, fade_in)
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CrossfadeSpec {
    pub length_samples: u64,
    pub curve: CrossfadeCurve,
    pub pre_roll_ratio_permille: u16,
    pub clamp_to_available: bool,
}

impl Default for CrossfadeSpec {
    fn default() -> Self {
        Self {
            length_samples: 256,
            curve: CrossfadeCurve::EqualPower,
            pre_roll_ratio_permille: 500,
            clamp_to_available: true,
        }
    }
}

impl CrossfadeSpec {
    pub fn validate(&self) -> Res<()> {
        if self.length_samples > MAX_CROSSFADE_SAMPLES {
            return Err(CompSpecError::InvalidCrossfadeLength(self.length_samples));
        }
        if self.pre_roll_ratio_permille > 1000 {
            return Err(CompSpecError::InvalidPermille(self.pre_roll_ratio_permille));
        }
        Ok(())
    }

    pub fn effective_length(self, left_len: u64, right_len: u64) -> u64 {
        if !self.clamp_to_available {
            return self.length_samples;
        }
        let max_by_neighbors = (left_len / 2).min(right_len / 2);
        self.length_samples.min(max_by_neighbors)
    }

    pub fn split_offsets(self, effective_len: u64) -> (u64, u64) {
        let pre =
            (u128::from(effective_len) * u128::from(self.pre_roll_ratio_permille) / 1000) as u64;
        let post = effective_len.saturating_sub(pre);
        (pre, post)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TakeClip {
    pub id: TakeClipId,
    pub label: String,
    pub range: SampleRange,
    pub source_asset_id: u64,
    pub source_offset_samples: u64,
    pub gain_db: f64,
    pub pitch_cents: i32,
    pub quality: ClipQualityTag,
    pub locked: bool,
    pub muted: bool,
    pub recorded_at_tick: u64,
    pub zero_crossing_start: bool,
    pub zero_crossing_end: bool,
}

impl TakeClip {
    pub fn new(
        id: TakeClipId,
        label: String,
        range: SampleRange,
        source_asset_id: u64,
        recorded_at_tick: u64,
    ) -> Res<Self> {
        if label.trim().is_empty() {
            return Err(CompSpecError::EmptyName("录制片段名称"));
        }
        if source_asset_id == 0 {
            return Err(CompSpecError::InvalidIdentifier("源音频资产编号不能为零"));
        }
        Ok(Self {
            id,
            label,
            range,
            source_asset_id,
            source_offset_samples: 0,
            gain_db: 0.0,
            pitch_cents: 0,
            quality: ClipQualityTag::Untagged,
            locked: false,
            muted: false,
            recorded_at_tick,
            zero_crossing_start: true,
            zero_crossing_end: true,
        })
    }

    pub fn validate(&self) -> Res<()> {
        if self.label.trim().is_empty() {
            return Err(CompSpecError::EmptyName("录制片段名称"));
        }
        if self.source_asset_id == 0 {
            return Err(CompSpecError::InvalidIdentifier("源音频资产编号不能为零"));
        }
        validate_gain_db(self.gain_db)?;
        if !(-1200..=1200).contains(&self.pitch_cents) {
            return Err(CompSpecError::InvalidPitchCents(self.pitch_cents));
        }
        Ok(())
    }

    pub fn source_offset_at(&self, timeline_sample: u64) -> Option<u64> {
        if !self.range.contains_point(timeline_sample) && timeline_sample != self.range.end() {
            return None;
        }
        let delta = timeline_sample.saturating_sub(self.range.start());
        self.source_offset_samples.checked_add(delta)
    }

    pub fn split_at(&self, split_sample: u64, right_id: TakeClipId) -> Res<(Self, Self)> {
        if split_sample <= self.range.start() || split_sample >= self.range.end() {
            return Err(CompSpecError::InvalidRange {
                start: split_sample,
                end: self.range.end(),
            });
        }
        let left_range = SampleRange::new(self.range.start(), split_sample)?;
        let right_range = SampleRange::new(split_sample, self.range.end())?;
        let left_len = left_range.len();
        let right_offset = self
            .source_offset_samples
            .checked_add(left_len)
            .ok_or(CompSpecError::ArithmeticOverflow("切片源偏移计算"))?;
        let left = Self {
            id: self.id,
            label: self.label.clone(),
            range: left_range,
            source_asset_id: self.source_asset_id,
            source_offset_samples: self.source_offset_samples,
            gain_db: self.gain_db,
            pitch_cents: self.pitch_cents,
            quality: self.quality,
            locked: self.locked,
            muted: self.muted,
            recorded_at_tick: self.recorded_at_tick,
            zero_crossing_start: self.zero_crossing_start,
            zero_crossing_end: false,
        };
        let right = Self {
            id: right_id,
            label: self.label.clone(),
            range: right_range,
            source_asset_id: self.source_asset_id,
            source_offset_samples: right_offset,
            gain_db: self.gain_db,
            pitch_cents: self.pitch_cents,
            quality: self.quality,
            locked: self.locked,
            muted: self.muted,
            recorded_at_tick: self.recorded_at_tick,
            zero_crossing_start: false,
            zero_crossing_end: self.zero_crossing_end,
        };
        Ok((left, right))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PlaylistLane {
    pub id: LaneId,
    pub name: String,
    pub kind: LaneKind,
    pub order: u32,
    pub muted: bool,
    pub solo: bool,
    pub locked: bool,
    pub color_index: u8,
    pub rating_permille: u16,
    pub clips: BTreeMap<TakeClipId, TakeClip>,
}

impl PlaylistLane {
    pub fn new(id: LaneId, name: String, kind: LaneKind, order: u32) -> Res<Self> {
        if name.trim().is_empty() {
            return Err(CompSpecError::EmptyName("泳道名称"));
        }
        Ok(Self {
            id,
            name,
            kind,
            order,
            muted: false,
            solo: false,
            locked: false,
            color_index: (order % 16) as u8,
            rating_permille: 500,
            clips: BTreeMap::new(),
        })
    }

    pub fn insert_clip(&mut self, clip: TakeClip) -> Res<()> {
        if self.locked {
            return Err(CompSpecError::LaneLocked(self.id.get()));
        }
        if self.clips.len() >= MAX_CLIPS_PER_LANE {
            return Err(CompSpecError::ClipLimitExceeded(MAX_CLIPS_PER_LANE));
        }
        clip.validate()?;
        if self.clips.contains_key(&clip.id) {
            return Err(CompSpecError::ClipAlreadyExists(clip.id.get()));
        }
        for existing in self.clips.values() {
            if existing.range.overlaps(clip.range) {
                return Err(CompSpecError::ClipOverlap {
                    lane_id: self.id.get(),
                    clip_id: clip.id.get(),
                });
            }
        }
        self.clips.insert(clip.id, clip);
        Ok(())
    }

    pub fn remove_clip(&mut self, clip_id: TakeClipId) -> Res<TakeClip> {
        if self.locked {
            return Err(CompSpecError::LaneLocked(self.id.get()));
        }
        let existing = self
            .clips
            .get(&clip_id)
            .ok_or(CompSpecError::ClipNotFound(clip_id.get()))?;
        if existing.locked {
            return Err(CompSpecError::ClipLocked(clip_id.get()));
        }
        self.clips
            .remove(&clip_id)
            .ok_or(CompSpecError::ClipNotFound(clip_id.get()))
    }

    pub fn clip_covering(&self, range: SampleRange) -> Option<&TakeClip> {
        self.clips
            .values()
            .find(|clip| !clip.muted && clip.range.contains_range(range))
    }

    pub fn clips_overlapping(&self, range: SampleRange) -> Vec<&TakeClip> {
        let mut matched: Vec<&TakeClip> = self
            .clips
            .values()
            .filter(|clip| !clip.muted && clip.range.overlaps(range))
            .collect();
        matched.sort_by_key(|clip| clip.range.start());
        matched
    }

    pub fn total_clip_samples(&self) -> u64 {
        self.clips
            .values()
            .fold(0u64, |acc, clip| acc.saturating_add(clip.range.len()))
    }

    pub fn full_span(&self) -> Option<SampleRange> {
        let mut iter = self.clips.values();
        let first = iter.next()?;
        let mut span = first.range;
        for clip in iter {
            span = span.union_span(clip.range);
        }
        Some(span)
    }

    pub fn effective_score(&self, clip: &TakeClip) -> u32 {
        let quality = u32::from(clip.quality.priority_score());
        let rating = u32::from(self.rating_permille);
        let mute_penalty = if self.muted || clip.muted { 900 } else { 0 };
        let zc_bonus =
            u32::from(clip.zero_crossing_start) * 20 + u32::from(clip.zero_crossing_end) * 20;
        (quality + rating / 2 + zc_bonus).saturating_sub(mute_penalty)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SnapMode {
    Free,
    ZeroCrossing,
    GridSamples(u64),
    NearestClipBoundary,
}

impl SnapMode {
    pub fn validate(self) -> Res<()> {
        if let Self::GridSamples(step) = self
            && step == 0
        {
            return Err(CompSpecError::InvalidSnapGrid(step));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SwipeSegment {
    pub id: SwipeRegionId,
    pub lane_id: LaneId,
    pub clip_id: TakeClipId,
    pub range: SampleRange,
    pub crossfade_in: CrossfadeSpec,
    pub crossfade_out: CrossfadeSpec,
    pub gain_trim_db: f64,
    pub pinned: bool,
    pub source_offset_delta: i64,
}

impl SwipeSegment {
    pub fn validate(&self) -> Res<()> {
        self.crossfade_in.validate()?;
        self.crossfade_out.validate()?;
        validate_gain_db(self.gain_trim_db)?;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct QuickSwipeGesture {
    pub lane_id: LaneId,
    pub target_range: SampleRange,
    pub snap_mode: SnapMode,
    pub auto_crossfade: bool,
    pub preserve_pinned: bool,
    pub default_crossfade: CrossfadeSpec,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CompAuditIssueKind {
    GapInCoverage,
    BoundaryMismatch,
    ShortCrossfade,
    MutedSourceLane,
    RejectedClipSelected,
    ZeroCrossingMiss,
    ExcessiveGainJump,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CompAuditIssue {
    pub kind: CompAuditIssueKind,
    pub range: SampleRange,
    pub lane_id: Option<LaneId>,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CompAuditReport {
    pub covered_samples: u64,
    pub total_span_samples: u64,
    pub coverage_permille: u16,
    pub segment_count: usize,
    pub crossfade_count: usize,
    pub issues: Vec<CompAuditIssue>,
}

impl CompAuditReport {
    pub fn is_clean(&self) -> bool {
        self.issues.is_empty()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CompVersion {
    pub id: CompVersionId,
    pub name: String,
    pub created_at_tick: u64,
    pub segments: Vec<SwipeSegment>,
    pub active: bool,
    pub notes: String,
    pub fingerprint: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CompVersionDiff {
    pub left_version_id: CompVersionId,
    pub right_version_id: CompVersionId,
    pub added_segments: usize,
    pub removed_segments: usize,
    pub changed_lane_ranges: Vec<SampleRange>,
    pub identical: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PlaylistSnapshot {
    lanes: BTreeMap<LaneId, PlaylistLane>,
    versions: BTreeMap<CompVersionId, CompVersion>,
    active_version_id: Option<CompVersionId>,
    next_swipe_id: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FlattenMode {
    FlattenOnly,
    FlattenAndMergeContiguous,
    FlattenAndArchiveOriginals,
    FlattenKeepMutedBackup,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FlattenOptions {
    pub mode: FlattenMode,
    pub bake_gain_trim: bool,
    pub bake_crossfades: bool,
    pub preserve_locked_lanes: bool,
    pub archive_label: String,
    pub min_segment_samples: u64,
    pub created_at_tick: u64,
}

impl Default for FlattenOptions {
    fn default() -> Self {
        Self {
            mode: FlattenMode::FlattenAndArchiveOriginals,
            bake_gain_trim: true,
            bake_crossfades: true,
            preserve_locked_lanes: true,
            archive_label: String::from("默认平坦化归档"),
            min_segment_samples: 32,
            created_at_tick: 0,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct FlattenedClip {
    pub id: TakeClipId,
    pub source_lane_id: LaneId,
    pub source_clip_id: TakeClipId,
    pub source_asset_id: u64,
    pub range: SampleRange,
    pub source_offset_samples: u64,
    pub effective_gain_db: f64,
    pub fade_in_samples: u64,
    pub fade_out_samples: u64,
    pub fade_in_curve: CrossfadeCurve,
    pub fade_out_curve: CrossfadeCurve,
    pub merged_from_count: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FlattenPlan {
    pub playlist_id: PlaylistId,
    pub version_id: CompVersionId,
    pub mode: FlattenMode,
    pub clips: Vec<FlattenedClip>,
    pub total_samples: u64,
    pub dropped_tiny_segments: usize,
    pub archived_lane_ids: BTreeSet<LaneId>,
    pub warnings: Vec<String>,
    pub plan_fingerprint: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ArchivedTakeRecord {
    pub archive_id: ArchiveId,
    pub playlist_id: PlaylistId,
    pub track_id: TrackId,
    pub label: String,
    pub archived_at_tick: u64,
    pub version_id: CompVersionId,
    pub lane_snapshot: Vec<PlaylistLane>,
    pub original_segments: Vec<SwipeSegment>,
    pub restore_fingerprint: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FlattenReceipt {
    pub archive_id: Option<ArchiveId>,
    pub output_lane_id: LaneId,
    pub output_clip_count: usize,
    pub archived_lane_count: usize,
    pub total_rendered_samples: u64,
    pub receipt_fingerprint: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Playlist {
    pub id: PlaylistId,
    pub track_id: TrackId,
    pub name: String,
    pub sample_rate: u32,
    pub max_lanes: usize,
    pub lanes: BTreeMap<LaneId, PlaylistLane>,
    pub versions: BTreeMap<CompVersionId, CompVersion>,
    pub active_version_id: Option<CompVersionId>,
    pub expanded: bool,
    pub quick_swipe_enabled: bool,
    pub default_crossfade: CrossfadeSpec,
    archives: BTreeMap<ArchiveId, ArchivedTakeRecord>,
    undo_stack: Vec<PlaylistSnapshot>,
    redo_stack: Vec<PlaylistSnapshot>,
    next_swipe_id: u64,
    next_archive_id: u64,
    next_clip_id: u64,
}

impl Playlist {
    pub fn new(id: PlaylistId, track_id: TrackId, name: String, sample_rate: u32) -> Res<Self> {
        if name.trim().is_empty() {
            return Err(CompSpecError::EmptyName("播放列表名称"));
        }
        if !(MIN_SAMPLE_RATE..=MAX_SAMPLE_RATE).contains(&sample_rate) {
            return Err(CompSpecError::InvalidSampleRate(sample_rate));
        }
        Ok(Self {
            id,
            track_id,
            name,
            sample_rate,
            max_lanes: MAX_LANES_LIMIT,
            lanes: BTreeMap::new(),
            versions: BTreeMap::new(),
            active_version_id: None,
            expanded: true,
            quick_swipe_enabled: true,
            default_crossfade: CrossfadeSpec::default(),
            archives: BTreeMap::new(),
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            next_swipe_id: 1,
            next_archive_id: 1,
            next_clip_id: 100000,
        })
    }

    fn capture_snapshot(&self) -> PlaylistSnapshot {
        PlaylistSnapshot {
            lanes: self.lanes.clone(),
            versions: self.versions.clone(),
            active_version_id: self.active_version_id,
            next_swipe_id: self.next_swipe_id,
        }
    }

    fn push_undo(&mut self) {
        let snap = self.capture_snapshot();
        if self.undo_stack.len() >= MAX_UNDO_HISTORY {
            self.undo_stack.remove(0);
        }
        self.undo_stack.push(snap);
        self.redo_stack.clear();
    }

    fn apply_snapshot(&mut self, snap: PlaylistSnapshot) {
        self.lanes = snap.lanes;
        self.versions = snap.versions;
        self.active_version_id = snap.active_version_id;
        self.next_swipe_id = snap.next_swipe_id;
    }

    pub fn undo(&mut self) -> Res<()> {
        let prev = self.undo_stack.pop().ok_or(CompSpecError::UndoStackEmpty)?;
        let current = self.capture_snapshot();
        if self.redo_stack.len() >= MAX_UNDO_HISTORY {
            self.redo_stack.remove(0);
        }
        self.redo_stack.push(current);
        self.apply_snapshot(prev);
        Ok(())
    }

    pub fn redo(&mut self) -> Res<()> {
        let next = self.redo_stack.pop().ok_or(CompSpecError::RedoStackEmpty)?;
        let current = self.capture_snapshot();
        if self.undo_stack.len() >= MAX_UNDO_HISTORY {
            self.undo_stack.remove(0);
        }
        self.undo_stack.push(current);
        self.apply_snapshot(next);
        Ok(())
    }

    pub fn undo_depth(&self) -> usize {
        self.undo_stack.len()
    }

    pub fn redo_depth(&self) -> usize {
        self.redo_stack.len()
    }

    pub fn add_lane(&mut self, lane: PlaylistLane) -> Res<()> {
        if self.lanes.len() >= self.max_lanes {
            return Err(CompSpecError::LaneLimitExceeded(self.max_lanes));
        }
        if self.lanes.contains_key(&lane.id) {
            return Err(CompSpecError::LaneAlreadyExists(lane.id.get()));
        }
        self.push_undo();
        self.lanes.insert(lane.id, lane);
        Ok(())
    }

    pub fn remove_lane(&mut self, lane_id: LaneId) -> Res<PlaylistLane> {
        let existing = self
            .lanes
            .get(&lane_id)
            .ok_or(CompSpecError::LaneNotFound(lane_id.get()))?;
        if existing.locked {
            return Err(CompSpecError::LaneLocked(lane_id.get()));
        }
        self.push_undo();
        let removed = self
            .lanes
            .remove(&lane_id)
            .ok_or(CompSpecError::LaneNotFound(lane_id.get()))?;
        if let Some(active_id) = self.active_version_id
            && let Some(version) = self.versions.get_mut(&active_id)
        {
            version.segments.retain(|seg| seg.lane_id != lane_id);
            version.fingerprint = compute_segments_fingerprint(&version.segments);
        }
        Ok(removed)
    }

    pub fn rename_lane(&mut self, lane_id: LaneId, new_name: String) -> Res<()> {
        if new_name.trim().is_empty() {
            return Err(CompSpecError::EmptyName("泳道名称"));
        }
        let lane = self
            .lanes
            .get_mut(&lane_id)
            .ok_or(CompSpecError::LaneNotFound(lane_id.get()))?;
        if lane.locked {
            return Err(CompSpecError::LaneLocked(lane_id.get()));
        }
        lane.name = new_name;
        Ok(())
    }

    pub fn set_lane_muted(&mut self, lane_id: LaneId, muted: bool) -> Res<()> {
        let lane = self
            .lanes
            .get_mut(&lane_id)
            .ok_or(CompSpecError::LaneNotFound(lane_id.get()))?;
        lane.muted = muted;
        Ok(())
    }

    pub fn set_lane_solo(&mut self, lane_id: LaneId, solo: bool) -> Res<()> {
        let lane = self
            .lanes
            .get_mut(&lane_id)
            .ok_or(CompSpecError::LaneNotFound(lane_id.get()))?;
        lane.solo = solo;
        Ok(())
    }

    pub fn set_lane_locked(&mut self, lane_id: LaneId, locked: bool) -> Res<()> {
        let lane = self
            .lanes
            .get_mut(&lane_id)
            .ok_or(CompSpecError::LaneNotFound(lane_id.get()))?;
        lane.locked = locked;
        Ok(())
    }

    pub fn reorder_lanes(&mut self, ordered_ids: &[LaneId]) -> Res<()> {
        for lane_id in ordered_ids {
            if !self.lanes.contains_key(lane_id) {
                return Err(CompSpecError::LaneNotFound(lane_id.get()));
            }
        }
        self.push_undo();
        for (idx, lane_id) in ordered_ids.iter().enumerate() {
            if let Some(lane) = self.lanes.get_mut(lane_id) {
                lane.order = idx as u32;
            }
        }
        Ok(())
    }

    pub fn add_take_clip(&mut self, lane_id: LaneId, clip: TakeClip) -> Res<()> {
        let lane = self
            .lanes
            .get_mut(&lane_id)
            .ok_or(CompSpecError::LaneNotFound(lane_id.get()))?;
        lane.insert_clip(clip)
    }

    pub fn split_take_clip(
        &mut self,
        lane_id: LaneId,
        clip_id: TakeClipId,
        split_sample: u64,
        right_clip_id: TakeClipId,
    ) -> Res<()> {
        let lane = self
            .lanes
            .get_mut(&lane_id)
            .ok_or(CompSpecError::LaneNotFound(lane_id.get()))?;
        if lane.locked {
            return Err(CompSpecError::LaneLocked(lane_id.get()));
        }
        if lane.clips.contains_key(&right_clip_id) {
            return Err(CompSpecError::ClipAlreadyExists(right_clip_id.get()));
        }
        let original = lane
            .clips
            .get(&clip_id)
            .ok_or(CompSpecError::ClipNotFound(clip_id.get()))?
            .clone();
        if original.locked {
            return Err(CompSpecError::ClipLocked(clip_id.get()));
        }
        let (left, right) = original.split_at(split_sample, right_clip_id)?;
        lane.clips.insert(left.id, left);
        lane.clips.insert(right.id, right);
        Ok(())
    }

    pub fn tag_clip_quality(
        &mut self,
        lane_id: LaneId,
        clip_id: TakeClipId,
        quality: ClipQualityTag,
    ) -> Res<()> {
        let lane = self
            .lanes
            .get_mut(&lane_id)
            .ok_or(CompSpecError::LaneNotFound(lane_id.get()))?;
        let clip = lane
            .clips
            .get_mut(&clip_id)
            .ok_or(CompSpecError::ClipNotFound(clip_id.get()))?;
        clip.quality = quality;
        Ok(())
    }

    pub fn set_clip_gain_db(
        &mut self,
        lane_id: LaneId,
        clip_id: TakeClipId,
        gain_db: f64,
    ) -> Res<()> {
        validate_gain_db(gain_db)?;
        let lane = self
            .lanes
            .get_mut(&lane_id)
            .ok_or(CompSpecError::LaneNotFound(lane_id.get()))?;
        let clip = lane
            .clips
            .get_mut(&clip_id)
            .ok_or(CompSpecError::ClipNotFound(clip_id.get()))?;
        clip.gain_db = gain_db;
        Ok(())
    }

    fn alloc_swipe_id(&mut self) -> Res<SwipeRegionId> {
        let id = SwipeRegionId::new(self.next_swipe_id)?;
        self.next_swipe_id = self
            .next_swipe_id
            .checked_add(1)
            .ok_or(CompSpecError::ArithmeticOverflow("划选编号递增"))?;
        Ok(id)
    }

    fn alloc_archive_id(&mut self) -> Res<ArchiveId> {
        let id = ArchiveId::new(self.next_archive_id)?;
        self.next_archive_id = self
            .next_archive_id
            .checked_add(1)
            .ok_or(CompSpecError::ArithmeticOverflow("归档编号递增"))?;
        Ok(id)
    }

    fn alloc_clip_id(&mut self) -> Res<TakeClipId> {
        let id = TakeClipId::new(self.next_clip_id)?;
        self.next_clip_id = self
            .next_clip_id
            .checked_add(1)
            .ok_or(CompSpecError::ArithmeticOverflow("片段编号递增"))?;
        Ok(id)
    }

    fn ensure_active_version(&mut self) -> Res<CompVersionId> {
        if let Some(id) = self.active_version_id
            && self.versions.contains_key(&id)
        {
            return Ok(id);
        }
        let next_id_num = self
            .versions
            .keys()
            .next_back()
            .map_or(1, |id| id.get().saturating_add(1));
        let version_id = CompVersionId::new(next_id_num)?;
        let version = CompVersion {
            id: version_id,
            name: String::from("主拼接版本 1"),
            created_at_tick: 0,
            segments: Vec::new(),
            active: true,
            notes: String::new(),
            fingerprint: compute_segments_fingerprint(&[]),
        };
        self.versions.insert(version_id, version);
        self.active_version_id = Some(version_id);
        Ok(version_id)
    }

    pub fn active_segments(&self) -> &[SwipeSegment] {
        match self.active_version_id.and_then(|id| self.versions.get(&id)) {
            Some(version) => &version.segments,
            None => &[],
        }
    }

    fn snap_point(&self, point: u64, lane_id: LaneId, snap: SnapMode) -> Res<u64> {
        snap.validate()?;
        match snap {
            SnapMode::Free => Ok(point),
            SnapMode::GridSamples(step) => {
                let half = step / 2;
                let rem = point % step;
                if rem >= half {
                    Ok(point.saturating_add(step - rem))
                } else {
                    Ok(point.saturating_sub(rem))
                }
            }
            SnapMode::NearestClipBoundary => {
                let lane = self
                    .lanes
                    .get(&lane_id)
                    .ok_or(CompSpecError::LaneNotFound(lane_id.get()))?;
                let mut best = point;
                let mut best_dist = u64::MAX;
                for clip in lane.clips.values() {
                    for edge in [clip.range.start(), clip.range.end()] {
                        let dist = point.abs_diff(edge);
                        if dist < best_dist && dist <= 512 {
                            best = edge;
                            best_dist = dist;
                        }
                    }
                }
                Ok(best)
            }
            SnapMode::ZeroCrossing => {
                let lane = self
                    .lanes
                    .get(&lane_id)
                    .ok_or(CompSpecError::LaneNotFound(lane_id.get()))?;
                let mut best = point;
                let mut best_dist = u64::MAX;
                for clip in lane.clips.values() {
                    if clip.zero_crossing_start {
                        let dist = point.abs_diff(clip.range.start());
                        if dist < best_dist && dist <= 256 {
                            best = clip.range.start();
                            best_dist = dist;
                        }
                    }
                    if clip.zero_crossing_end {
                        let dist = point.abs_diff(clip.range.end());
                        if dist < best_dist && dist <= 256 {
                            best = clip.range.end();
                            best_dist = dist;
                        }
                    }
                }
                Ok(best)
            }
        }
    }

    pub fn apply_quick_swipe(&mut self, gesture: QuickSwipeGesture) -> Res<Vec<SwipeRegionId>> {
        if !self.quick_swipe_enabled {
            return Err(CompSpecError::SwipeDisabled);
        }
        gesture.default_crossfade.validate()?;
        gesture.snap_mode.validate()?;

        let lane_exists = self.lanes.contains_key(&gesture.lane_id);
        if !lane_exists {
            return Err(CompSpecError::LaneNotFound(gesture.lane_id.get()));
        }

        let snapped_start = self.snap_point(
            gesture.target_range.start(),
            gesture.lane_id,
            gesture.snap_mode,
        )?;
        let snapped_end = self.snap_point(
            gesture.target_range.end(),
            gesture.lane_id,
            gesture.snap_mode,
        )?;
        if snapped_start >= snapped_end {
            return Err(CompSpecError::SwipeRangeEmpty);
        }
        let target_range = SampleRange::new(snapped_start, snapped_end)?;

        let covering_clips: Vec<(TakeClipId, SampleRange)> = self
            .lanes
            .get(&gesture.lane_id)
            .ok_or(CompSpecError::LaneNotFound(gesture.lane_id.get()))?
            .clips_overlapping(target_range)
            .into_iter()
            .filter_map(|clip| clip.range.intersection(target_range).map(|r| (clip.id, r)))
            .collect();

        if covering_clips.is_empty() {
            return Err(CompSpecError::SwipeOutsideClip {
                lane_id: gesture.lane_id.get(),
                start: target_range.start(),
                end: target_range.end(),
            });
        }

        self.push_undo();
        let active_id = self.ensure_active_version()?;
        let mut current_segments = self
            .versions
            .get(&active_id)
            .map(|v| v.segments.clone())
            .unwrap_or_default();

        let mut next_segments = Vec::new();
        for seg in current_segments.drain(..) {
            if seg.pinned && gesture.preserve_pinned {
                next_segments.push(seg);
                continue;
            }
            let remainders = seg.range.subtract(target_range);
            for (idx, rem) in remainders.into_iter().enumerate() {
                let seg_id = if idx == 0 {
                    seg.id
                } else {
                    self.alloc_swipe_id()?
                };
                next_segments.push(SwipeSegment {
                    id: seg_id,
                    lane_id: seg.lane_id,
                    clip_id: seg.clip_id,
                    range: rem,
                    crossfade_in: seg.crossfade_in,
                    crossfade_out: seg.crossfade_out,
                    gain_trim_db: seg.gain_trim_db,
                    pinned: seg.pinned,
                    source_offset_delta: seg.source_offset_delta,
                });
            }
        }

        let pinned_ranges: Vec<SampleRange> = next_segments
            .iter()
            .filter(|seg| seg.pinned && gesture.preserve_pinned)
            .map(|seg| seg.range)
            .collect();

        let mut inserted_ids = Vec::new();
        for (clip_id, raw_range) in covering_clips {
            let mut free_ranges = vec![raw_range];
            for pinned in &pinned_ranges {
                let mut updated = Vec::new();
                for candidate in free_ranges {
                    updated.extend(candidate.subtract(*pinned));
                }
                free_ranges = updated;
            }
            for free_range in free_ranges {
                if next_segments.len() >= MAX_SWIPE_SEGMENTS {
                    return Err(CompSpecError::SwipeSegmentLimitExceeded(MAX_SWIPE_SEGMENTS));
                }
                let id = self.alloc_swipe_id()?;
                let fade = if gesture.auto_crossfade {
                    gesture.default_crossfade
                } else {
                    CrossfadeSpec {
                        length_samples: 0,
                        curve: CrossfadeCurve::Linear,
                        pre_roll_ratio_permille: 500,
                        clamp_to_available: true,
                    }
                };
                next_segments.push(SwipeSegment {
                    id,
                    lane_id: gesture.lane_id,
                    clip_id,
                    range: free_range,
                    crossfade_in: fade,
                    crossfade_out: fade,
                    gain_trim_db: 0.0,
                    pinned: false,
                    source_offset_delta: 0,
                });
                inserted_ids.push(id);
            }
        }

        next_segments.sort_by_key(|seg| (seg.range.start(), seg.range.end(), seg.id.get()));
        let merged = merge_adjacent_same_source(next_segments);
        let fingerprint = compute_segments_fingerprint(&merged);
        if let Some(version) = self.versions.get_mut(&active_id) {
            version.segments = merged;
            version.fingerprint = fingerprint;
        }
        Ok(inserted_ids)
    }

    pub fn clear_swipe_range(&mut self, range: SampleRange, preserve_pinned: bool) -> Res<usize> {
        let active_id = self
            .active_version_id
            .ok_or(CompSpecError::CannotFlattenEmptyComp)?;
        self.push_undo();
        let current = self
            .versions
            .get(&active_id)
            .map(|v| v.segments.clone())
            .unwrap_or_default();
        let mut next = Vec::new();
        let mut affected = 0usize;
        for seg in current {
            if !seg.range.overlaps(range) || (seg.pinned && preserve_pinned) {
                next.push(seg);
                continue;
            }
            affected += 1;
            for (idx, rem) in seg.range.subtract(range).into_iter().enumerate() {
                let id = if idx == 0 {
                    seg.id
                } else {
                    self.alloc_swipe_id()?
                };
                next.push(SwipeSegment {
                    id,
                    lane_id: seg.lane_id,
                    clip_id: seg.clip_id,
                    range: rem,
                    crossfade_in: seg.crossfade_in,
                    crossfade_out: seg.crossfade_out,
                    gain_trim_db: seg.gain_trim_db,
                    pinned: seg.pinned,
                    source_offset_delta: seg.source_offset_delta,
                });
            }
        }
        next.sort_by_key(|seg| (seg.range.start(), seg.range.end(), seg.id.get()));
        let fingerprint = compute_segments_fingerprint(&next);
        if let Some(version) = self.versions.get_mut(&active_id) {
            version.segments = next;
            version.fingerprint = fingerprint;
        }
        Ok(affected)
    }

    pub fn set_swipe_pinned(&mut self, region_id: SwipeRegionId, pinned: bool) -> Res<()> {
        let active_id = self
            .active_version_id
            .ok_or(CompSpecError::CannotFlattenEmptyComp)?;
        let version = self
            .versions
            .get_mut(&active_id)
            .ok_or(CompSpecError::VersionNotFound(active_id.get()))?;
        let seg = version
            .segments
            .iter_mut()
            .find(|s| s.id == region_id)
            .ok_or(CompSpecError::ClipNotFound(region_id.get()))?;
        seg.pinned = pinned;
        version.fingerprint = compute_segments_fingerprint(&version.segments);
        Ok(())
    }

    pub fn move_swipe_boundary(
        &mut self,
        left_id: SwipeRegionId,
        right_id: SwipeRegionId,
        new_boundary: u64,
    ) -> Res<()> {
        let active_id = self
            .active_version_id
            .ok_or(CompSpecError::CannotFlattenEmptyComp)?;
        self.push_undo();
        let version = self
            .versions
            .get_mut(&active_id)
            .ok_or(CompSpecError::VersionNotFound(active_id.get()))?;
        let left_idx = version
            .segments
            .iter()
            .position(|s| s.id == left_id)
            .ok_or(CompSpecError::ClipNotFound(left_id.get()))?;
        let right_idx = version
            .segments
            .iter()
            .position(|s| s.id == right_id)
            .ok_or(CompSpecError::ClipNotFound(right_id.get()))?;
        let left_start = version.segments[left_idx].range.start();
        let right_end = version.segments[right_idx].range.end();
        if new_boundary <= left_start || new_boundary >= right_end {
            return Err(CompSpecError::InvalidRange {
                start: left_start,
                end: new_boundary,
            });
        }
        let left_lane = version.segments[left_idx].lane_id;
        let left_clip = version.segments[left_idx].clip_id;
        let right_lane = version.segments[right_idx].lane_id;
        let right_clip = version.segments[right_idx].clip_id;
        let new_left = SampleRange::new(left_start, new_boundary)?;
        let new_right = SampleRange::new(new_boundary, right_end)?;
        if let Some(lane) = self.lanes.get(&left_lane)
            && let Some(clip) = lane.clips.get(&left_clip)
            && !clip.range.contains_range(new_left)
        {
            return Err(CompSpecError::SwipeOutsideClip {
                lane_id: left_lane.get(),
                start: new_left.start(),
                end: new_left.end(),
            });
        }
        if let Some(lane) = self.lanes.get(&right_lane)
            && let Some(clip) = lane.clips.get(&right_clip)
            && !clip.range.contains_range(new_right)
        {
            return Err(CompSpecError::SwipeOutsideClip {
                lane_id: right_lane.get(),
                start: new_right.start(),
                end: new_right.end(),
            });
        }
        version.segments[left_idx].range = new_left;
        version.segments[right_idx].range = new_right;
        version.fingerprint = compute_segments_fingerprint(&version.segments);
        Ok(())
    }

    pub fn promote_lane_full_range(&mut self, lane_id: LaneId) -> Res<Vec<SwipeRegionId>> {
        let span = self
            .lanes
            .get(&lane_id)
            .ok_or(CompSpecError::LaneNotFound(lane_id.get()))?
            .full_span()
            .ok_or(CompSpecError::SwipeRangeEmpty)?;
        self.apply_quick_swipe(QuickSwipeGesture {
            lane_id,
            target_range: span,
            snap_mode: SnapMode::Free,
            auto_crossfade: true,
            preserve_pinned: false,
            default_crossfade: self.default_crossfade,
        })
    }

    pub fn auto_select_best_lane_for_range(&self, range: SampleRange) -> Option<LaneId> {
        let mut best: Option<(u32, u32, LaneId)> = None;
        for lane in self.lanes.values() {
            if !lane.kind.can_source_swipe() {
                continue;
            }
            if let Some(clip) = lane.clip_covering(range) {
                let score = lane.effective_score(clip);
                let order_inv = u32::MAX.saturating_sub(lane.order);
                let key = (score, order_inv, lane.id);
                if best.is_none_or(|current| key > current) {
                    best = Some(key);
                }
            }
        }
        best.map(|(_, _, lane_id)| lane_id)
    }

    pub fn save_comp_version(
        &mut self,
        version_id: CompVersionId,
        name: String,
        notes: String,
        created_at_tick: u64,
    ) -> Res<()> {
        if name.trim().is_empty() {
            return Err(CompSpecError::EmptyName("拼接版本名称"));
        }
        let segments = self.active_segments().to_vec();
        let fingerprint = compute_segments_fingerprint(&segments);
        let version = CompVersion {
            id: version_id,
            name,
            created_at_tick,
            segments,
            active: false,
            notes,
            fingerprint,
        };
        self.versions.insert(version_id, version);
        Ok(())
    }

    pub fn switch_comp_version(&mut self, version_id: CompVersionId) -> Res<()> {
        if !self.versions.contains_key(&version_id) {
            return Err(CompSpecError::VersionNotFound(version_id.get()));
        }
        if self.active_version_id == Some(version_id) {
            return Err(CompSpecError::VersionAlreadyActive(version_id.get()));
        }
        self.push_undo();
        for (id, version) in &mut self.versions {
            version.active = *id == version_id;
        }
        self.active_version_id = Some(version_id);
        Ok(())
    }

    pub fn duplicate_comp_version(
        &mut self,
        source_id: CompVersionId,
        target_id: CompVersionId,
        name: String,
        created_at_tick: u64,
    ) -> Res<()> {
        if name.trim().is_empty() {
            return Err(CompSpecError::EmptyName("拼接版本名称"));
        }
        let source = self
            .versions
            .get(&source_id)
            .ok_or(CompSpecError::VersionNotFound(source_id.get()))?
            .clone();
        let fingerprint = compute_segments_fingerprint(&source.segments);
        self.versions.insert(
            target_id,
            CompVersion {
                id: target_id,
                name,
                created_at_tick,
                segments: source.segments,
                active: false,
                notes: source.notes,
                fingerprint,
            },
        );
        Ok(())
    }

    pub fn delete_comp_version(&mut self, version_id: CompVersionId) -> Res<()> {
        if !self.versions.contains_key(&version_id) {
            return Err(CompSpecError::VersionNotFound(version_id.get()));
        }
        if self.active_version_id == Some(version_id) {
            return Err(CompSpecError::CannotDeleteActiveVersion(version_id.get()));
        }
        self.versions.remove(&version_id);
        Ok(())
    }

    pub fn compare_comp_versions(
        &self,
        left_id: CompVersionId,
        right_id: CompVersionId,
    ) -> Res<CompVersionDiff> {
        let left = self
            .versions
            .get(&left_id)
            .ok_or(CompSpecError::VersionNotFound(left_id.get()))?;
        let right = self
            .versions
            .get(&right_id)
            .ok_or(CompSpecError::VersionNotFound(right_id.get()))?;
        let left_keys: BTreeSet<(u64, u64, u64, u64)> = left
            .segments
            .iter()
            .map(|s| {
                (
                    s.range.start(),
                    s.range.end(),
                    s.lane_id.get(),
                    s.clip_id.get(),
                )
            })
            .collect();
        let right_keys: BTreeSet<(u64, u64, u64, u64)> = right
            .segments
            .iter()
            .map(|s| {
                (
                    s.range.start(),
                    s.range.end(),
                    s.lane_id.get(),
                    s.clip_id.get(),
                )
            })
            .collect();
        let removed_segments = left_keys.difference(&right_keys).count();
        let added_segments = right_keys.difference(&left_keys).count();
        let mut changed_lane_ranges = Vec::new();
        for &(start, end, _, _) in left_keys.symmetric_difference(&right_keys) {
            if let Ok(r) = SampleRange::new(start, end) {
                changed_lane_ranges.push(r);
            }
        }
        changed_lane_ranges.sort_by_key(|r| (r.start(), r.end()));
        changed_lane_ranges.dedup();
        let identical = added_segments == 0 && removed_segments == 0;
        Ok(CompVersionDiff {
            left_version_id: left_id,
            right_version_id: right_id,
            added_segments,
            removed_segments,
            changed_lane_ranges,
            identical,
        })
    }

    pub fn audit_active_comp(&self) -> CompAuditReport {
        let segments = self.active_segments();
        if segments.is_empty() {
            return CompAuditReport {
                covered_samples: 0,
                total_span_samples: 0,
                coverage_permille: 0,
                segment_count: 0,
                crossfade_count: 0,
                issues: Vec::new(),
            };
        }

        let mut sorted: Vec<&SwipeSegment> = segments.iter().collect();
        sorted.sort_by_key(|s| (s.range.start(), s.range.end()));

        let span_start = sorted[0].range.start();
        let span_end = sorted
            .iter()
            .map(|s| s.range.end())
            .max()
            .unwrap_or(span_start);
        let total_span_samples = span_end.saturating_sub(span_start);
        let mut covered_samples = 0u64;
        let mut crossfade_count = 0usize;
        let mut issues = Vec::new();

        let mut prev: Option<&SwipeSegment> = None;
        for seg in &sorted {
            covered_samples = covered_samples.saturating_add(seg.range.len());
            if let Some(lane) = self.lanes.get(&seg.lane_id) {
                if lane.muted {
                    issues.push(CompAuditIssue {
                        kind: CompAuditIssueKind::MutedSourceLane,
                        range: seg.range,
                        lane_id: Some(seg.lane_id),
                        message: format!("引用了处于静音状态的泳道 {}", lane.name),
                    });
                }
                if let Some(clip) = lane.clips.get(&seg.clip_id) {
                    if clip.quality == ClipQualityTag::Rejected {
                        issues.push(CompAuditIssue {
                            kind: CompAuditIssueKind::RejectedClipSelected,
                            range: seg.range,
                            lane_id: Some(seg.lane_id),
                            message: format!("选中了标记为已弃用的片段 {}", clip.label),
                        });
                    }
                    if !clip.range.contains_range(seg.range) {
                        issues.push(CompAuditIssue {
                            kind: CompAuditIssueKind::BoundaryMismatch,
                            range: seg.range,
                            lane_id: Some(seg.lane_id),
                            message: String::from("划选区域超出源录制片段边界"),
                        });
                    }
                    if !clip.zero_crossing_start || !clip.zero_crossing_end {
                        issues.push(CompAuditIssue {
                            kind: CompAuditIssueKind::ZeroCrossingMiss,
                            range: seg.range,
                            lane_id: Some(seg.lane_id),
                            message: String::from("片段边界未对齐过零点，可能产生轻微爆音"),
                        });
                    }
                }
            }

            if let Some(p) = prev {
                if p.range.end() < seg.range.start() {
                    if let Ok(gap) = SampleRange::new(p.range.end(), seg.range.start()) {
                        issues.push(CompAuditIssue {
                            kind: CompAuditIssueKind::GapInCoverage,
                            range: gap,
                            lane_id: None,
                            message: format!("拼接区间存在 {} 采样点空白", gap.len()),
                        });
                    }
                } else if p.range.end() == seg.range.start() {
                    let eff = p
                        .crossfade_out
                        .effective_length(p.range.len(), seg.range.len());
                    if eff > 0 {
                        crossfade_count += 1;
                    }
                    if eff < 32 {
                        issues.push(CompAuditIssue {
                            kind: CompAuditIssueKind::ShortCrossfade,
                            range: seg.range,
                            lane_id: Some(seg.lane_id),
                            message: String::from("相邻拼接边界交叉淡化过短"),
                        });
                    }
                    let gain_prev = self.effective_segment_gain_db(p);
                    let gain_curr = self.effective_segment_gain_db(seg);
                    if (gain_curr - gain_prev).abs() > 12.0 {
                        issues.push(CompAuditIssue {
                            kind: CompAuditIssueKind::ExcessiveGainJump,
                            range: seg.range,
                            lane_id: Some(seg.lane_id),
                            message: format!(
                                "相邻片段增益跳变过大：{:.1} dB",
                                (gain_curr - gain_prev).abs()
                            ),
                        });
                    }
                }
            }
            prev = Some(seg);
        }

        let coverage_permille = if total_span_samples == 0 {
            0
        } else {
            ((u128::from(covered_samples) * 1000) / u128::from(total_span_samples)).min(1000) as u16
        };

        CompAuditReport {
            covered_samples,
            total_span_samples,
            coverage_permille,
            segment_count: sorted.len(),
            crossfade_count,
            issues,
        }
    }

    fn effective_segment_gain_db(&self, seg: &SwipeSegment) -> f64 {
        let clip_gain = self
            .lanes
            .get(&seg.lane_id)
            .and_then(|l| l.clips.get(&seg.clip_id))
            .map_or(0.0, |c| c.gain_db);
        (clip_gain + seg.gain_trim_db).clamp(MIN_GAIN_DB, MAX_GAIN_DB)
    }

    pub fn preview_flatten(&self, options: &FlattenOptions) -> Res<FlattenPlan> {
        let version_id = self
            .active_version_id
            .ok_or(CompSpecError::CannotFlattenEmptyComp)?;
        let version = self
            .versions
            .get(&version_id)
            .ok_or(CompSpecError::VersionNotFound(version_id.get()))?;
        if version.segments.is_empty() {
            return Err(CompSpecError::CannotFlattenEmptyComp);
        }

        let mut sorted: Vec<&SwipeSegment> = version.segments.iter().collect();
        sorted.sort_by_key(|s| (s.range.start(), s.range.end()));

        let mut clips = Vec::new();
        let mut dropped_tiny = 0usize;
        let mut warnings = Vec::new();
        let mut synthetic_id = self.next_clip_id;

        for (idx, seg) in sorted.iter().enumerate() {
            if seg.range.len() < options.min_segment_samples {
                dropped_tiny += 1;
                warnings.push(format!(
                    "已跳过过短片段：长度 {} 采样点小于阈值 {}",
                    seg.range.len(),
                    options.min_segment_samples
                ));
                continue;
            }
            let lane = self
                .lanes
                .get(&seg.lane_id)
                .ok_or(CompSpecError::LaneNotFound(seg.lane_id.get()))?;
            let clip = lane
                .clips
                .get(&seg.clip_id)
                .ok_or(CompSpecError::ClipNotFound(seg.clip_id.get()))?;
            let base_offset = clip
                .source_offset_at(seg.range.start())
                .unwrap_or(clip.source_offset_samples);
            let adjusted_offset = if seg.source_offset_delta >= 0 {
                base_offset.saturating_add(seg.source_offset_delta as u64)
            } else {
                base_offset.saturating_sub(seg.source_offset_delta.unsigned_abs())
            };
            let effective_gain_db = if options.bake_gain_trim {
                (clip.gain_db + seg.gain_trim_db).clamp(MIN_GAIN_DB, MAX_GAIN_DB)
            } else {
                clip.gain_db
            };
            let (fade_in_samples, fade_out_samples) = if options.bake_crossfades {
                let prev_len = if idx > 0 {
                    sorted[idx - 1].range.len()
                } else {
                    seg.range.len()
                };
                let next_len = if idx + 1 < sorted.len() {
                    sorted[idx + 1].range.len()
                } else {
                    seg.range.len()
                };
                let fi = seg.crossfade_in.effective_length(prev_len, seg.range.len());
                let fo = seg
                    .crossfade_out
                    .effective_length(seg.range.len(), next_len);
                (fi, fo)
            } else {
                (0, 0)
            };

            let flat_id = TakeClipId::new(synthetic_id)?;
            synthetic_id = synthetic_id
                .checked_add(1)
                .ok_or(CompSpecError::ArithmeticOverflow("平坦化片段编号递增"))?;
            clips.push(FlattenedClip {
                id: flat_id,
                source_lane_id: seg.lane_id,
                source_clip_id: seg.clip_id,
                source_asset_id: clip.source_asset_id,
                range: seg.range,
                source_offset_samples: adjusted_offset,
                effective_gain_db,
                fade_in_samples,
                fade_out_samples,
                fade_in_curve: seg.crossfade_in.curve,
                fade_out_curve: seg.crossfade_out.curve,
                merged_from_count: 1,
            });
        }

        if clips.is_empty() {
            return Err(CompSpecError::NoCoverageForFlatten);
        }

        if options.mode == FlattenMode::FlattenAndMergeContiguous {
            clips = merge_contiguous_flattened_clips(clips);
        }

        let total_samples = clips
            .iter()
            .fold(0u64, |acc, c| acc.saturating_add(c.range.len()));

        let mut archived_lane_ids = BTreeSet::new();
        if matches!(
            options.mode,
            FlattenMode::FlattenAndArchiveOriginals | FlattenMode::FlattenKeepMutedBackup
        ) {
            for lane in self.lanes.values() {
                if lane.kind == LaneKind::Take {
                    if lane.locked && options.preserve_locked_lanes {
                        warnings.push(format!("保留已锁定录制泳道：{}", lane.name));
                        continue;
                    }
                    archived_lane_ids.insert(lane.id);
                }
            }
        }

        let plan_fingerprint = compute_flatten_plan_fingerprint(self.id, version_id, &clips);
        Ok(FlattenPlan {
            playlist_id: self.id,
            version_id,
            mode: options.mode,
            clips,
            total_samples,
            dropped_tiny_segments: dropped_tiny,
            archived_lane_ids,
            warnings,
            plan_fingerprint,
        })
    }

    pub fn execute_flatten(
        &mut self,
        output_lane_id: LaneId,
        options: &FlattenOptions,
    ) -> Res<FlattenReceipt> {
        let plan = self.preview_flatten(options)?;
        self.push_undo();

        let archive_id = if matches!(
            options.mode,
            FlattenMode::FlattenAndArchiveOriginals | FlattenMode::FlattenKeepMutedBackup
        ) {
            let aid = self.alloc_archive_id()?;
            let lane_snapshot: Vec<PlaylistLane> = self
                .lanes
                .values()
                .filter(|lane| plan.archived_lane_ids.contains(&lane.id))
                .cloned()
                .collect();
            let original_segments = self.active_segments().to_vec();
            let restore_fingerprint = compute_archive_fingerprint(
                self.id,
                self.track_id,
                &lane_snapshot,
                &original_segments,
            );
            self.archives.insert(
                aid,
                ArchivedTakeRecord {
                    archive_id: aid,
                    playlist_id: self.id,
                    track_id: self.track_id,
                    label: options.archive_label.clone(),
                    archived_at_tick: options.created_at_tick,
                    version_id: plan.version_id,
                    lane_snapshot,
                    original_segments,
                    restore_fingerprint,
                },
            );
            Some(aid)
        } else {
            None
        };

        let mut output_lane = PlaylistLane::new(
            output_lane_id,
            String::from("平坦化主轨"),
            LaneKind::MainComp,
            0,
        )?;
        for flat in &plan.clips {
            let new_id = self.alloc_clip_id()?;
            let mut clip = TakeClip::new(
                new_id,
                format!("平坦化片段 {}", new_id.get()),
                flat.range,
                flat.source_asset_id,
                options.created_at_tick,
            )?;
            clip.source_offset_samples = flat.source_offset_samples;
            clip.gain_db = flat.effective_gain_db;
            clip.quality = ClipQualityTag::Selected;
            output_lane.insert_clip(clip)?;
        }

        let archived_lane_count = plan.archived_lane_ids.len();
        match options.mode {
            FlattenMode::FlattenAndArchiveOriginals => {
                for lid in &plan.archived_lane_ids {
                    self.lanes.remove(lid);
                }
            }
            FlattenMode::FlattenKeepMutedBackup => {
                for lid in &plan.archived_lane_ids {
                    if let Some(lane) = self.lanes.get_mut(lid) {
                        lane.muted = true;
                        lane.kind = LaneKind::ArchivedBackup;
                    }
                }
            }
            FlattenMode::FlattenOnly | FlattenMode::FlattenAndMergeContiguous => {}
        }

        self.lanes.insert(output_lane_id, output_lane);
        let receipt_fingerprint =
            compute_receipt_fingerprint(output_lane_id, plan.plan_fingerprint, archived_lane_count);
        Ok(FlattenReceipt {
            archive_id,
            output_lane_id,
            output_clip_count: plan.clips.len(),
            archived_lane_count,
            total_rendered_samples: plan.total_samples,
            receipt_fingerprint,
        })
    }

    pub fn archive_record(&self, archive_id: ArchiveId) -> Option<&ArchivedTakeRecord> {
        self.archives.get(&archive_id)
    }

    pub fn archive_count(&self) -> usize {
        self.archives.len()
    }

    pub fn verify_archive_integrity(&self, archive_id: ArchiveId) -> Res<()> {
        let record = self
            .archives
            .get(&archive_id)
            .ok_or(CompSpecError::ArchiveNotFound(archive_id.get()))?;
        let computed = compute_archive_fingerprint(
            record.playlist_id,
            record.track_id,
            &record.lane_snapshot,
            &record.original_segments,
        );
        if computed != record.restore_fingerprint {
            return Err(CompSpecError::ArchiveIntegrityMismatch {
                expected: record.restore_fingerprint,
                actual: computed,
            });
        }
        Ok(())
    }

    pub fn restore_from_archive(&mut self, archive_id: ArchiveId) -> Res<usize> {
        self.verify_archive_integrity(archive_id)?;
        let record = self
            .archives
            .get(&archive_id)
            .ok_or(CompSpecError::ArchiveNotFound(archive_id.get()))?
            .clone();
        self.push_undo();
        let restored_count = record.lane_snapshot.len();
        for lane in record.lane_snapshot {
            self.lanes.insert(lane.id, lane);
        }
        let version_id = self.ensure_active_version()?;
        if let Some(version) = self.versions.get_mut(&version_id) {
            version.segments = record.original_segments;
            version.fingerprint = compute_segments_fingerprint(&version.segments);
        }
        Ok(restored_count)
    }

    pub fn export_canonical_summary(&self) -> String {
        let audit = self.audit_active_comp();
        format!(
            "播放列表={} 轨道={} 采样率={}Hz 泳道={} 版本={} 活动片段={} 覆盖={}‰ 归档={} 撤销深度={}",
            self.name,
            self.track_id.get(),
            self.sample_rate,
            self.lanes.len(),
            self.versions.len(),
            audit.segment_count,
            audit.coverage_permille,
            self.archives.len(),
            self.undo_stack.len()
        )
    }
}

fn validate_gain_db(gain_db: f64) -> Res<()> {
    if !gain_db.is_finite() || !(MIN_GAIN_DB..=MAX_GAIN_DB).contains(&gain_db) {
        return Err(CompSpecError::InvalidGainDb(gain_db));
    }
    Ok(())
}

fn merge_adjacent_same_source(segments: Vec<SwipeSegment>) -> Vec<SwipeSegment> {
    let mut merged: Vec<SwipeSegment> = Vec::new();
    for seg in segments {
        if let Some(last) = merged.last_mut()
            && last.lane_id == seg.lane_id
            && last.clip_id == seg.clip_id
            && last.range.end() == seg.range.start()
            && last.pinned == seg.pinned
            && (last.gain_trim_db - seg.gain_trim_db).abs() < 1e-9
            && last.source_offset_delta == seg.source_offset_delta
        {
            last.range = SampleRange {
                start: last.range.start(),
                end: seg.range.end(),
            };
            last.crossfade_out = seg.crossfade_out;
            continue;
        }
        merged.push(seg);
    }
    merged
}

fn merge_contiguous_flattened_clips(clips: Vec<FlattenedClip>) -> Vec<FlattenedClip> {
    let mut merged: Vec<FlattenedClip> = Vec::new();
    for clip in clips {
        if let Some(last) = merged.last_mut()
            && last.source_asset_id == clip.source_asset_id
            && last.range.end() == clip.range.start()
            && last.source_offset_samples.saturating_add(last.range.len())
                == clip.source_offset_samples
            && (last.effective_gain_db - clip.effective_gain_db).abs() < 1e-9
        {
            last.range = SampleRange {
                start: last.range.start(),
                end: clip.range.end(),
            };
            last.fade_out_samples = clip.fade_out_samples;
            last.fade_out_curve = clip.fade_out_curve;
            last.merged_from_count = last.merged_from_count.saturating_add(1);
            continue;
        }
        merged.push(clip);
    }
    merged
}

fn fnv1a_u64(hash: &mut u64, value: u64) {
    for byte in value.to_le_bytes() {
        *hash ^= u64::from(byte);
        *hash = hash.wrapping_mul(FNV_PRIME);
    }
}

fn fnv1a_bytes(hash: &mut u64, bytes: &[u8]) {
    for byte in bytes {
        *hash ^= u64::from(*byte);
        *hash = hash.wrapping_mul(FNV_PRIME);
    }
}

fn compute_segments_fingerprint(segments: &[SwipeSegment]) -> u64 {
    let mut h = FNV_OFFSET_BASIS;
    fnv1a_u64(&mut h, segments.len() as u64);
    for seg in segments {
        fnv1a_u64(&mut h, seg.id.get());
        fnv1a_u64(&mut h, seg.lane_id.get());
        fnv1a_u64(&mut h, seg.clip_id.get());
        fnv1a_u64(&mut h, seg.range.start());
        fnv1a_u64(&mut h, seg.range.end());
        fnv1a_u64(&mut h, seg.crossfade_in.length_samples);
        fnv1a_u64(&mut h, u64::from(seg.crossfade_in.curve.code()));
        fnv1a_u64(&mut h, seg.crossfade_out.length_samples);
        fnv1a_u64(&mut h, u64::from(seg.crossfade_out.curve.code()));
        fnv1a_u64(&mut h, seg.gain_trim_db.to_bits());
        fnv1a_u64(&mut h, u64::from(seg.pinned));
    }
    h
}

fn compute_flatten_plan_fingerprint(
    playlist_id: PlaylistId,
    version_id: CompVersionId,
    clips: &[FlattenedClip],
) -> u64 {
    let mut h = FNV_OFFSET_BASIS;
    fnv1a_u64(&mut h, playlist_id.get());
    fnv1a_u64(&mut h, version_id.get());
    fnv1a_u64(&mut h, clips.len() as u64);
    for clip in clips {
        fnv1a_u64(&mut h, clip.source_lane_id.get());
        fnv1a_u64(&mut h, clip.source_clip_id.get());
        fnv1a_u64(&mut h, clip.source_asset_id);
        fnv1a_u64(&mut h, clip.range.start());
        fnv1a_u64(&mut h, clip.range.end());
        fnv1a_u64(&mut h, clip.source_offset_samples);
        fnv1a_u64(&mut h, clip.effective_gain_db.to_bits());
        fnv1a_u64(&mut h, clip.fade_in_samples);
        fnv1a_u64(&mut h, clip.fade_out_samples);
    }
    h
}

fn compute_archive_fingerprint(
    playlist_id: PlaylistId,
    track_id: TrackId,
    lanes: &[PlaylistLane],
    segments: &[SwipeSegment],
) -> u64 {
    let mut h = FNV_OFFSET_BASIS;
    fnv1a_u64(&mut h, playlist_id.get());
    fnv1a_u64(&mut h, track_id.get());
    fnv1a_u64(&mut h, lanes.len() as u64);
    for lane in lanes {
        fnv1a_u64(&mut h, lane.id.get());
        fnv1a_bytes(&mut h, lane.name.as_bytes());
        fnv1a_u64(&mut h, u64::from(lane.order));
        fnv1a_u64(&mut h, lane.clips.len() as u64);
        for clip in lane.clips.values() {
            fnv1a_u64(&mut h, clip.id.get());
            fnv1a_u64(&mut h, clip.range.start());
            fnv1a_u64(&mut h, clip.range.end());
            fnv1a_u64(&mut h, clip.source_asset_id);
        }
    }
    fnv1a_u64(&mut h, compute_segments_fingerprint(segments));
    h
}

fn compute_receipt_fingerprint(
    output_lane_id: LaneId,
    plan_fingerprint: u64,
    archived_count: usize,
) -> u64 {
    let mut h = FNV_OFFSET_BASIS;
    fnv1a_u64(&mut h, output_lane_id.get());
    fnv1a_u64(&mut h, plan_fingerprint);
    fnv1a_u64(&mut h, archived_count as u64);
    h
}

#[cfg(test)]
mod tests;
