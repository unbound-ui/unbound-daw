use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const MAX_UNDO_HISTORY_DEFAULT: usize = 128;
const MAX_STRENGTH_BP: u16 = 10_000;
const MAX_CONFIDENCE_BP: u16 = 10_000;
const DEFAULT_MIN_CLIP_LENGTH_TICKS: u64 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ClipId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TrackId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TransientMarkerId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AnchorOriginKind {
    #[default]
    ClipStart,
    ManualOffset,
    TransientSyncPoint,
    PreservedAfterTrim,
    PreservedAfterSplit,
}

impl AnchorOriginKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::ClipStart => "片段起点",
            Self::ManualOffset => "手动锚点偏移",
            Self::TransientSyncPoint => "瞬态同步点",
            Self::PreservedAfterTrim => "裁剪后保留锚点",
            Self::PreservedAfterSplit => "切分后保留锚点",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrimEdge {
    Head,
    Tail,
}

impl TrimEdge {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Head => "片头边界",
            Self::Tail => "片尾边界",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TrimAnchorPolicy {
    #[default]
    ClampToClipBounds,
    FollowShiftCompensate,
    ResetToHeadOnOutOfBounds,
    RejectOutOfBounds,
}

impl TrimAnchorPolicy {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::ClampToClipBounds => "保持绝对时刻并钳位到片段边界",
            Self::FollowShiftCompensate => "随边界保持相对偏移并钳位",
            Self::ResetToHeadOnOutOfBounds => "越界时重置回片段起点",
            Self::RejectOutOfBounds => "越界时拒绝裁剪",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GridSnapMode {
    #[default]
    AbsoluteGrid,
    RelativeGrid,
    Off,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SnapTieBreaker {
    #[default]
    Nearest,
    Floor,
    Ceil,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GridSpec {
    pub division_ticks: u64,
    pub grid_offset_ticks: u64,
    pub mode: GridSnapMode,
    pub tie_breaker: SnapTieBreaker,
    pub magnetic_radius_ticks: Option<u64>,
}

impl GridSpec {
    pub fn absolute(division_ticks: u64) -> Self {
        Self {
            division_ticks,
            grid_offset_ticks: 0,
            mode: GridSnapMode::AbsoluteGrid,
            tie_breaker: SnapTieBreaker::Nearest,
            magnetic_radius_ticks: None,
        }
    }

    pub fn relative(division_ticks: u64) -> Self {
        Self {
            division_ticks,
            grid_offset_ticks: 0,
            mode: GridSnapMode::RelativeGrid,
            tie_breaker: SnapTieBreaker::Nearest,
            magnetic_radius_ticks: None,
        }
    }

    pub fn validate(self) -> Result<(), SnapOffsetError> {
        if self.mode != GridSnapMode::Off && self.division_ticks == 0 {
            return Err(SnapOffsetError::InvalidGridDivision);
        }
        if self.mode != GridSnapMode::Off && self.grid_offset_ticks >= self.division_ticks {
            return Err(SnapOffsetError::InvalidGridOffset {
                offset_ticks: self.grid_offset_ticks,
                division_ticks: self.division_ticks,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TransientMarker {
    pub id: TransientMarkerId,
    pub offset_ticks: u64,
    pub strength_bp: u16,
    pub confidence_bp: u16,
    pub zero_crossing_aligned: bool,
}

impl TransientMarker {
    pub fn validate(self, clip_length_ticks: u64) -> Result<(), SnapOffsetError> {
        if self.offset_ticks > clip_length_ticks {
            return Err(SnapOffsetError::TransientOutOfBounds {
                marker_id: self.id.0,
                offset_ticks: self.offset_ticks,
                clip_length_ticks,
            });
        }
        if self.strength_bp > MAX_STRENGTH_BP {
            return Err(SnapOffsetError::InvalidBasisPoints {
                value: self.strength_bp,
            });
        }
        if self.confidence_bp > MAX_CONFIDENCE_BP {
            return Err(SnapOffsetError::InvalidBasisPoints {
                value: self.confidence_bp,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClipSnapAnchor {
    pub offset_ticks: u64,
    pub origin: AnchorOriginKind,
    pub linked_transient: Option<TransientMarkerId>,
    pub locked: bool,
    pub label_zh: String,
}

impl Default for ClipSnapAnchor {
    fn default() -> Self {
        Self {
            offset_ticks: 0,
            origin: AnchorOriginKind::ClipStart,
            linked_transient: None,
            locked: false,
            label_zh: String::from("片段起点"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioClipSpan {
    pub clip_id: ClipId,
    pub track_id: TrackId,
    pub start_tick: u64,
    pub length_ticks: u64,
    pub source_start_tick: u64,
    pub source_total_ticks: u64,
    pub anchor: ClipSnapAnchor,
    pub transients: BTreeMap<TransientMarkerId, TransientMarker>,
}

impl AudioClipSpan {
    pub fn new(
        clip_id: ClipId,
        track_id: TrackId,
        start_tick: u64,
        length_ticks: u64,
        source_start_tick: u64,
        source_total_ticks: u64,
    ) -> Result<Self, SnapOffsetError> {
        let clip = Self {
            clip_id,
            track_id,
            start_tick,
            length_ticks,
            source_start_tick,
            source_total_ticks,
            anchor: ClipSnapAnchor::default(),
            transients: BTreeMap::new(),
        };
        clip.validate()?;
        Ok(clip)
    }

    pub fn end_tick(&self) -> Result<u64, SnapOffsetError> {
        self.start_tick
            .checked_add(self.length_ticks)
            .ok_or(SnapOffsetError::TickOverflow)
    }

    pub fn source_end_tick(&self) -> Result<u64, SnapOffsetError> {
        self.source_start_tick
            .checked_add(self.length_ticks)
            .ok_or(SnapOffsetError::TickOverflow)
    }

    pub fn anchor_timeline_tick(&self) -> Result<u64, SnapOffsetError> {
        self.start_tick
            .checked_add(self.anchor.offset_ticks)
            .ok_or(SnapOffsetError::TickOverflow)
    }

    pub fn validate(&self) -> Result<(), SnapOffsetError> {
        if self.length_ticks == 0 {
            return Err(SnapOffsetError::EmptyClipLength(self.clip_id.0));
        }
        let _ = self.end_tick()?;
        let source_end = self.source_end_tick()?;
        if source_end > self.source_total_ticks {
            return Err(SnapOffsetError::SourceRangeExceeded {
                clip_id: self.clip_id.0,
                source_end_tick: source_end,
                source_total_ticks: self.source_total_ticks,
            });
        }
        if self.anchor.offset_ticks > self.length_ticks {
            return Err(SnapOffsetError::AnchorOutOfBounds {
                clip_id: self.clip_id.0,
                offset_ticks: self.anchor.offset_ticks,
                clip_length_ticks: self.length_ticks,
            });
        }
        if let Some(marker_id) = self.anchor.linked_transient {
            match self.transients.get(&marker_id) {
                Some(marker) if marker.offset_ticks == self.anchor.offset_ticks => {}
                _ => {
                    return Err(SnapOffsetError::TransientNotFound {
                        clip_id: self.clip_id.0,
                        marker_id: marker_id.0,
                    });
                }
            }
        }
        for marker in self.transients.values() {
            marker.validate(self.length_ticks)?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SnapOffsetError {
    ClipNotFound(u64),
    DuplicateClipId(u64),
    EmptyClipLength(u64),
    TrackLocked(u64),
    AnchorLocked(u64),
    AnchorOutOfBounds {
        clip_id: u64,
        offset_ticks: u64,
        clip_length_ticks: u64,
    },
    TransientNotFound {
        clip_id: u64,
        marker_id: u64,
    },
    TransientOutOfBounds {
        marker_id: u64,
        offset_ticks: u64,
        clip_length_ticks: u64,
    },
    NoMatchingTransient {
        clip_id: u64,
    },
    InvalidBasisPoints {
        value: u16,
    },
    InvalidGridDivision,
    InvalidGridOffset {
        offset_ticks: u64,
        division_ticks: u64,
    },
    SourceRangeExceeded {
        clip_id: u64,
        source_end_tick: u64,
        source_total_ticks: u64,
    },
    TrimBelowMinimumLength {
        clip_id: u64,
        resulting_length_ticks: u64,
        min_length_ticks: u64,
    },
    TrimWouldCutAnchor {
        clip_id: u64,
        edge: TrimEdge,
    },
    SplitPointOutOfRange {
        clip_id: u64,
        split_tick: u64,
    },
    TickUnderflow,
    TickOverflow,
    NothingToUndo,
    NothingToRedo,
}

impl fmt::Display for SnapOffsetError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ClipNotFound(id) => write!(f, "找不到指定的音频片段编号：{id}"),
            Self::DuplicateClipId(id) => write!(f, "音频片段编号重复：{id}"),
            Self::EmptyClipLength(id) => write!(f, "音频片段长度必须大于零：{id}"),
            Self::TrackLocked(id) => write!(f, "目标轨道已锁定，无法修改吸附锚点或位置：{id}"),
            Self::AnchorLocked(id) => write!(f, "片段吸附锚点已锁定，无法重新设置：{id}"),
            Self::AnchorOutOfBounds {
                clip_id,
                offset_ticks,
                clip_length_ticks,
            } => write!(
                f,
                "片段 {clip_id} 的吸附锚点偏移 {offset_ticks} 超出有效长度 {clip_length_ticks}"
            ),
            Self::TransientNotFound { clip_id, marker_id } => {
                write!(f, "片段 {clip_id} 中找不到瞬态标记：{marker_id}")
            }
            Self::TransientOutOfBounds {
                marker_id,
                offset_ticks,
                clip_length_ticks,
            } => write!(
                f,
                "瞬态标记 {marker_id} 的偏移 {offset_ticks} 超出片段长度 {clip_length_ticks}"
            ),
            Self::NoMatchingTransient { clip_id } => {
                write!(f, "片段 {clip_id} 中没有符合阈值条件的瞬态标记")
            }
            Self::InvalidBasisPoints { value } => {
                write!(f, "瞬态置信度或强度万分比超出范围（0 至 10000）：{value}")
            }
            Self::InvalidGridDivision => write!(f, "网格分度步长必须大于零"),
            Self::InvalidGridOffset {
                offset_ticks,
                division_ticks,
            } => write!(
                f,
                "网格基准偏移 {offset_ticks} 必须小于分度步长 {division_ticks}"
            ),
            Self::SourceRangeExceeded {
                clip_id,
                source_end_tick,
                source_total_ticks,
            } => write!(
                f,
                "片段 {clip_id} 源媒体读取终点 {source_end_tick} 超出母带总长度 {source_total_ticks}"
            ),
            Self::TrimBelowMinimumLength {
                clip_id,
                resulting_length_ticks,
                min_length_ticks,
            } => write!(
                f,
                "片段 {clip_id} 裁剪后长度 {resulting_length_ticks} 小于最小允许长度 {min_length_ticks}"
            ),
            Self::TrimWouldCutAnchor { clip_id, edge } => {
                write!(
                    f,
                    "片段 {clip_id} 的{}裁剪会截断当前已设定的吸附锚点",
                    edge.label_zh()
                )
            }
            Self::SplitPointOutOfRange {
                clip_id,
                split_tick,
            } => write!(f, "切分点 {split_tick} 不在片段 {clip_id} 的有效内部区间"),
            Self::TickUnderflow => write!(f, "时间轴时刻发生负向溢出"),
            Self::TickOverflow => write!(f, "时间轴时刻发生正向溢出"),
            Self::NothingToUndo => write!(f, "撤销栈为空，没有可撤销的锚点或裁剪操作"),
            Self::NothingToRedo => write!(f, "重做栈为空，没有可重做的锚点或裁剪操作"),
        }
    }
}

impl std::error::Error for SnapOffsetError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AnchorSetResult {
    pub clip_id: ClipId,
    pub previous_offset_ticks: u64,
    pub new_offset_ticks: u64,
    pub new_origin: AnchorOriginKind,
    pub linked_transient: Option<TransientMarkerId>,
    pub anchor_timeline_tick: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrimResult {
    pub clip_id: ClipId,
    pub edge: TrimEdge,
    pub previous_start_tick: u64,
    pub previous_length_ticks: u64,
    pub new_start_tick: u64,
    pub new_length_ticks: u64,
    pub previous_anchor_offset_ticks: u64,
    pub new_anchor_offset_ticks: u64,
    pub policy: TrimAnchorPolicy,
    pub anchor_timeline_shifted: bool,
    pub clamped_to_bounds: bool,
    pub reset_to_head: bool,
    pub warnings_zh: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GridAlignResult {
    pub clip_id: ClipId,
    pub previous_start_tick: u64,
    pub new_start_tick: u64,
    pub anchor_before_tick: u64,
    pub anchor_after_tick: u64,
    pub grid_target_tick: u64,
    pub delta_ticks: i128,
    pub snapped: bool,
    pub clamped_to_zero: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SnapOffsetBatchReport {
    pub total_clips: usize,
    pub aligned_clips: usize,
    pub skipped_locked_clips: usize,
    pub clamped_to_zero_clips: usize,
    pub results: BTreeMap<ClipId, GridAlignResult>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SplitResult {
    pub left_clip_id: ClipId,
    pub right_clip_id: ClipId,
    pub split_tick: u64,
    pub anchor_placed_in_left: bool,
    pub left_anchor_offset_ticks: u64,
    pub right_anchor_offset_ticks: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ClipStateSnapshot {
    clip_id: ClipId,
    start_tick: u64,
    length_ticks: u64,
    source_start_tick: u64,
    anchor: ClipSnapAnchor,
    transients: BTreeMap<TransientMarkerId, TransientMarker>,
}

impl ClipStateSnapshot {
    fn from_clip(clip: &AudioClipSpan) -> Self {
        Self {
            clip_id: clip.clip_id,
            start_tick: clip.start_tick,
            length_ticks: clip.length_ticks,
            source_start_tick: clip.source_start_tick,
            anchor: clip.anchor.clone(),
            transients: clip.transients.clone(),
        }
    }

    fn apply_to(&self, clip: &mut AudioClipSpan) {
        clip.start_tick = self.start_tick;
        clip.length_ticks = self.length_ticks;
        clip.source_start_tick = self.source_start_tick;
        clip.anchor = self.anchor.clone();
        clip.transients = self.transients.clone();
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct UndoEntry {
    label_zh: String,
    before: ClipStateSnapshot,
    after: ClipStateSnapshot,
}

#[derive(Debug, Clone)]
pub struct ClipSnapOffsetRegistry {
    clips: BTreeMap<ClipId, AudioClipSpan>,
    locked_tracks: BTreeSet<TrackId>,
    undo_stack: Vec<UndoEntry>,
    redo_stack: Vec<UndoEntry>,
    max_undo_depth: usize,
    min_clip_length_ticks: u64,
}

impl Default for ClipSnapOffsetRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl ClipSnapOffsetRegistry {
    pub fn new() -> Self {
        Self {
            clips: BTreeMap::new(),
            locked_tracks: BTreeSet::new(),
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            max_undo_depth: MAX_UNDO_HISTORY_DEFAULT,
            min_clip_length_ticks: DEFAULT_MIN_CLIP_LENGTH_TICKS,
        }
    }

    pub fn with_limits(max_undo_depth: usize, min_clip_length_ticks: u64) -> Self {
        Self {
            clips: BTreeMap::new(),
            locked_tracks: BTreeSet::new(),
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            max_undo_depth: max_undo_depth.max(1),
            min_clip_length_ticks: min_clip_length_ticks.max(1),
        }
    }

    pub fn insert_clip(&mut self, clip: AudioClipSpan) -> Result<(), SnapOffsetError> {
        clip.validate()?;
        if self.clips.contains_key(&clip.clip_id) {
            return Err(SnapOffsetError::DuplicateClipId(clip.clip_id.0));
        }
        self.clips.insert(clip.clip_id, clip);
        Ok(())
    }

    pub fn get_clip(&self, clip_id: ClipId) -> Option<&AudioClipSpan> {
        self.clips.get(&clip_id)
    }

    pub fn set_track_locked(&mut self, track_id: TrackId, locked: bool) {
        if locked {
            self.locked_tracks.insert(track_id);
        } else {
            self.locked_tracks.remove(&track_id);
        }
    }

    pub fn is_track_locked(&self, track_id: TrackId) -> bool {
        self.locked_tracks.contains(&track_id)
    }

    pub fn undo_depth(&self) -> usize {
        self.undo_stack.len()
    }

    pub fn redo_depth(&self) -> usize {
        self.redo_stack.len()
    }

    pub fn add_transient(
        &mut self,
        clip_id: ClipId,
        marker: TransientMarker,
    ) -> Result<(), SnapOffsetError> {
        let clip = self
            .clips
            .get_mut(&clip_id)
            .ok_or(SnapOffsetError::ClipNotFound(clip_id.0))?;
        if self.locked_tracks.contains(&clip.track_id) {
            return Err(SnapOffsetError::TrackLocked(clip.track_id.0));
        }
        marker.validate(clip.length_ticks)?;
        clip.transients.insert(marker.id, marker);
        Ok(())
    }

    pub fn set_anchor_locked(
        &mut self,
        clip_id: ClipId,
        locked: bool,
    ) -> Result<(), SnapOffsetError> {
        let clip = self
            .clips
            .get_mut(&clip_id)
            .ok_or(SnapOffsetError::ClipNotFound(clip_id.0))?;
        if self.locked_tracks.contains(&clip.track_id) {
            return Err(SnapOffsetError::TrackLocked(clip.track_id.0));
        }
        clip.anchor.locked = locked;
        Ok(())
    }

    pub fn set_manual_anchor(
        &mut self,
        clip_id: ClipId,
        offset_ticks: u64,
        label_zh: String,
    ) -> Result<AnchorSetResult, SnapOffsetError> {
        self.ensure_editable(clip_id, true)?;
        let clip = self
            .clips
            .get_mut(&clip_id)
            .ok_or(SnapOffsetError::ClipNotFound(clip_id.0))?;
        if offset_ticks > clip.length_ticks {
            return Err(SnapOffsetError::AnchorOutOfBounds {
                clip_id: clip_id.0,
                offset_ticks,
                clip_length_ticks: clip.length_ticks,
            });
        }
        let before = ClipStateSnapshot::from_clip(clip);
        let prev = clip.anchor.offset_ticks;
        clip.anchor.offset_ticks = offset_ticks;
        clip.anchor.origin = AnchorOriginKind::ManualOffset;
        clip.anchor.linked_transient = None;
        clip.anchor.label_zh = if label_zh.trim().is_empty() {
            String::from("手动锚点偏移")
        } else {
            label_zh
        };
        let anchor_timeline_tick = clip.anchor_timeline_tick()?;
        let after = ClipStateSnapshot::from_clip(clip);
        self.push_undo(String::from("设置手动吸附锚点"), before, after);
        Ok(AnchorSetResult {
            clip_id,
            previous_offset_ticks: prev,
            new_offset_ticks: offset_ticks,
            new_origin: AnchorOriginKind::ManualOffset,
            linked_transient: None,
            anchor_timeline_tick,
        })
    }

    pub fn reset_anchor_to_head(
        &mut self,
        clip_id: ClipId,
    ) -> Result<AnchorSetResult, SnapOffsetError> {
        self.ensure_editable(clip_id, true)?;
        let clip = self
            .clips
            .get_mut(&clip_id)
            .ok_or(SnapOffsetError::ClipNotFound(clip_id.0))?;
        let before = ClipStateSnapshot::from_clip(clip);
        let prev = clip.anchor.offset_ticks;
        clip.anchor.offset_ticks = 0;
        clip.anchor.origin = AnchorOriginKind::ClipStart;
        clip.anchor.linked_transient = None;
        clip.anchor.label_zh = String::from("片段起点");
        let anchor_timeline_tick = clip.start_tick;
        let after = ClipStateSnapshot::from_clip(clip);
        self.push_undo(String::from("重置吸附锚点到片头"), before, after);
        Ok(AnchorSetResult {
            clip_id,
            previous_offset_ticks: prev,
            new_offset_ticks: 0,
            new_origin: AnchorOriginKind::ClipStart,
            linked_transient: None,
            anchor_timeline_tick,
        })
    }

    pub fn set_anchor_to_transient(
        &mut self,
        clip_id: ClipId,
        marker_id: TransientMarkerId,
    ) -> Result<AnchorSetResult, SnapOffsetError> {
        self.ensure_editable(clip_id, true)?;
        let clip = self
            .clips
            .get_mut(&clip_id)
            .ok_or(SnapOffsetError::ClipNotFound(clip_id.0))?;
        let marker =
            clip.transients
                .get(&marker_id)
                .copied()
                .ok_or(SnapOffsetError::TransientNotFound {
                    clip_id: clip_id.0,
                    marker_id: marker_id.0,
                })?;
        let before = ClipStateSnapshot::from_clip(clip);
        let prev = clip.anchor.offset_ticks;
        clip.anchor.offset_ticks = marker.offset_ticks;
        clip.anchor.origin = AnchorOriginKind::TransientSyncPoint;
        clip.anchor.linked_transient = Some(marker_id);
        clip.anchor.label_zh = format!("瞬态同步点 #{}", marker_id.0);
        let anchor_timeline_tick = clip.anchor_timeline_tick()?;
        let after = ClipStateSnapshot::from_clip(clip);
        self.push_undo(String::from("绑定瞬态同步锚点"), before, after);
        Ok(AnchorSetResult {
            clip_id,
            previous_offset_ticks: prev,
            new_offset_ticks: marker.offset_ticks,
            new_origin: AnchorOriginKind::TransientSyncPoint,
            linked_transient: Some(marker_id),
            anchor_timeline_tick,
        })
    }

    pub fn auto_snap_anchor_to_strongest_transient(
        &mut self,
        clip_id: ClipId,
        min_strength_bp: u16,
        min_confidence_bp: u16,
    ) -> Result<AnchorSetResult, SnapOffsetError> {
        self.ensure_editable(clip_id, true)?;
        if min_strength_bp > MAX_STRENGTH_BP {
            return Err(SnapOffsetError::InvalidBasisPoints {
                value: min_strength_bp,
            });
        }
        if min_confidence_bp > MAX_CONFIDENCE_BP {
            return Err(SnapOffsetError::InvalidBasisPoints {
                value: min_confidence_bp,
            });
        }
        let chosen = {
            let clip = self
                .clips
                .get(&clip_id)
                .ok_or(SnapOffsetError::ClipNotFound(clip_id.0))?;
            clip.transients
                .values()
                .copied()
                .filter(|m| {
                    m.strength_bp >= min_strength_bp && m.confidence_bp >= min_confidence_bp
                })
                .max_by(|a, b| {
                    a.strength_bp
                        .cmp(&b.strength_bp)
                        .then_with(|| a.confidence_bp.cmp(&b.confidence_bp))
                        .then_with(|| a.zero_crossing_aligned.cmp(&b.zero_crossing_aligned))
                        .then_with(|| b.offset_ticks.cmp(&a.offset_ticks))
                })
                .ok_or(SnapOffsetError::NoMatchingTransient { clip_id: clip_id.0 })?
        };
        self.set_anchor_to_transient(clip_id, chosen.id)
    }

    pub fn snap_anchor_to_nearest_transient(
        &mut self,
        clip_id: ClipId,
        target_offset_ticks: u64,
        radius_ticks: u64,
    ) -> Result<AnchorSetResult, SnapOffsetError> {
        self.ensure_editable(clip_id, true)?;
        let chosen = {
            let clip = self
                .clips
                .get(&clip_id)
                .ok_or(SnapOffsetError::ClipNotFound(clip_id.0))?;
            if target_offset_ticks > clip.length_ticks {
                return Err(SnapOffsetError::AnchorOutOfBounds {
                    clip_id: clip_id.0,
                    offset_ticks: target_offset_ticks,
                    clip_length_ticks: clip.length_ticks,
                });
            }
            clip.transients
                .values()
                .copied()
                .filter_map(|m| {
                    let dist = m.offset_ticks.abs_diff(target_offset_ticks);
                    if dist <= radius_ticks {
                        Some((dist, m))
                    } else {
                        None
                    }
                })
                .min_by(|(da, ma), (db, mb)| {
                    da.cmp(db)
                        .then_with(|| mb.strength_bp.cmp(&ma.strength_bp))
                        .then_with(|| mb.zero_crossing_aligned.cmp(&ma.zero_crossing_aligned))
                        .then_with(|| ma.offset_ticks.cmp(&mb.offset_ticks))
                })
                .map(|(_, m)| m)
                .ok_or(SnapOffsetError::NoMatchingTransient { clip_id: clip_id.0 })?
        };
        self.set_anchor_to_transient(clip_id, chosen.id)
    }

    pub fn trim_clip_edge(
        &mut self,
        clip_id: ClipId,
        edge: TrimEdge,
        delta_ticks: i64,
        policy: TrimAnchorPolicy,
    ) -> Result<TrimResult, SnapOffsetError> {
        self.ensure_editable(clip_id, false)?;
        let min_len = self.min_clip_length_ticks;
        let clip = self
            .clips
            .get_mut(&clip_id)
            .ok_or(SnapOffsetError::ClipNotFound(clip_id.0))?;
        let before = ClipStateSnapshot::from_clip(clip);

        let prev_start = clip.start_tick;
        let prev_len = clip.length_ticks;
        let prev_source_start = clip.source_start_tick;
        let prev_anchor_offset = clip.anchor.offset_ticks;
        let prev_anchor_timeline = clip.anchor_timeline_tick()?;

        let (new_start, new_len, new_source_start) = match edge {
            TrimEdge::Head => {
                let start_i128 = i128::from(prev_start) + i128::from(delta_ticks);
                let src_i128 = i128::from(prev_source_start) + i128::from(delta_ticks);
                let len_i128 = i128::from(prev_len) - i128::from(delta_ticks);
                if start_i128 < 0 || src_i128 < 0 {
                    return Err(SnapOffsetError::TickUnderflow);
                }
                if len_i128 < i128::from(min_len) {
                    return Err(SnapOffsetError::TrimBelowMinimumLength {
                        clip_id: clip_id.0,
                        resulting_length_ticks: if len_i128 < 0 { 0 } else { len_i128 as u64 },
                        min_length_ticks: min_len,
                    });
                }
                let ns = u64::try_from(start_i128).map_err(|_| SnapOffsetError::TickOverflow)?;
                let nsrc = u64::try_from(src_i128).map_err(|_| SnapOffsetError::TickOverflow)?;
                let nl = u64::try_from(len_i128).map_err(|_| SnapOffsetError::TickOverflow)?;
                (ns, nl, nsrc)
            }
            TrimEdge::Tail => {
                let len_i128 = i128::from(prev_len) + i128::from(delta_ticks);
                if len_i128 < i128::from(min_len) {
                    return Err(SnapOffsetError::TrimBelowMinimumLength {
                        clip_id: clip_id.0,
                        resulting_length_ticks: if len_i128 < 0 { 0 } else { len_i128 as u64 },
                        min_length_ticks: min_len,
                    });
                }
                let nl = u64::try_from(len_i128).map_err(|_| SnapOffsetError::TickOverflow)?;
                let src_end = prev_source_start
                    .checked_add(nl)
                    .ok_or(SnapOffsetError::TickOverflow)?;
                if src_end > clip.source_total_ticks {
                    return Err(SnapOffsetError::SourceRangeExceeded {
                        clip_id: clip_id.0,
                        source_end_tick: src_end,
                        source_total_ticks: clip.source_total_ticks,
                    });
                }
                (prev_start, nl, prev_source_start)
            }
        };

        let new_end = new_start
            .checked_add(new_len)
            .ok_or(SnapOffsetError::TickOverflow)?;
        let out_of_bounds = prev_anchor_timeline < new_start || prev_anchor_timeline > new_end;
        let mut warnings_zh = Vec::new();
        let mut clamped_to_bounds = false;
        let mut reset_to_head = false;

        let new_anchor_offset = match policy {
            TrimAnchorPolicy::ClampToClipBounds => {
                if prev_anchor_timeline < new_start {
                    clamped_to_bounds = true;
                    warnings_zh.push(String::from("吸附锚点位于新片头左侧，已钳位到片头"));
                    0
                } else if prev_anchor_timeline > new_end {
                    clamped_to_bounds = true;
                    warnings_zh.push(String::from("吸附锚点位于新片尾右侧，已钳位到片尾"));
                    new_len
                } else {
                    prev_anchor_timeline - new_start
                }
            }
            TrimAnchorPolicy::FollowShiftCompensate => {
                if prev_anchor_offset > new_len {
                    clamped_to_bounds = true;
                    warnings_zh.push(String::from("相对吸附偏移超出新片段长度，已钳位到片尾"));
                    new_len
                } else {
                    prev_anchor_offset
                }
            }
            TrimAnchorPolicy::ResetToHeadOnOutOfBounds => {
                if out_of_bounds {
                    reset_to_head = true;
                    warnings_zh.push(String::from("裁剪越过原吸附锚点，已重置到片头"));
                    0
                } else {
                    prev_anchor_timeline - new_start
                }
            }
            TrimAnchorPolicy::RejectOutOfBounds => {
                if out_of_bounds {
                    return Err(SnapOffsetError::TrimWouldCutAnchor {
                        clip_id: clip_id.0,
                        edge,
                    });
                }
                prev_anchor_timeline - new_start
            }
        };

        let mut new_transients = BTreeMap::new();
        for marker in clip.transients.values().copied() {
            let marker_timeline = prev_start
                .checked_add(marker.offset_ticks)
                .ok_or(SnapOffsetError::TickOverflow)?;
            if marker_timeline >= new_start && marker_timeline <= new_end {
                let shifted_offset = marker_timeline - new_start;
                new_transients.insert(
                    marker.id,
                    TransientMarker {
                        id: marker.id,
                        offset_ticks: shifted_offset,
                        strength_bp: marker.strength_bp,
                        confidence_bp: marker.confidence_bp,
                        zero_crossing_aligned: marker.zero_crossing_aligned,
                    },
                );
            }
        }

        clip.start_tick = new_start;
        clip.length_ticks = new_len;
        clip.source_start_tick = new_source_start;
        clip.transients = new_transients;
        clip.anchor.offset_ticks = new_anchor_offset;

        if reset_to_head {
            clip.anchor.origin = AnchorOriginKind::ClipStart;
            clip.anchor.linked_transient = None;
            clip.anchor.label_zh = String::from("片段起点");
        } else {
            let keep_transient = clip.anchor.linked_transient.and_then(|mid| {
                clip.transients
                    .get(&mid)
                    .filter(|m| m.offset_ticks == new_anchor_offset)
                    .map(|_| mid)
            });
            if keep_transient.is_none() {
                clip.anchor.linked_transient = None;
                if clamped_to_bounds {
                    clip.anchor.origin = AnchorOriginKind::PreservedAfterTrim;
                    clip.anchor.label_zh = String::from("裁剪后保留锚点");
                } else if clip.anchor.origin == AnchorOriginKind::TransientSyncPoint {
                    clip.anchor.origin = AnchorOriginKind::PreservedAfterTrim;
                }
            }
        }

        let new_anchor_timeline = clip.anchor_timeline_tick()?;
        let anchor_timeline_shifted = new_anchor_timeline != prev_anchor_timeline;
        let after = ClipStateSnapshot::from_clip(clip);
        self.push_undo(String::from("裁剪片段并联动吸附锚点"), before, after);

        Ok(TrimResult {
            clip_id,
            edge,
            previous_start_tick: prev_start,
            previous_length_ticks: prev_len,
            new_start_tick: new_start,
            new_length_ticks: new_len,
            previous_anchor_offset_ticks: prev_anchor_offset,
            new_anchor_offset_ticks: new_anchor_offset,
            policy,
            anchor_timeline_shifted,
            clamped_to_bounds,
            reset_to_head,
            warnings_zh,
        })
    }

    pub fn align_clip_to_grid(
        &mut self,
        clip_id: ClipId,
        spec: GridSpec,
    ) -> Result<GridAlignResult, SnapOffsetError> {
        spec.validate()?;
        self.ensure_editable(clip_id, false)?;
        let clip = self
            .clips
            .get_mut(&clip_id)
            .ok_or(SnapOffsetError::ClipNotFound(clip_id.0))?;
        let prev_start = clip.start_tick;
        let anchor_offset = clip.anchor.offset_ticks;
        let anchor_before = clip.anchor_timeline_tick()?;

        let grid_target = compute_grid_target(anchor_before, spec)?;
        let (new_start, clamped_to_zero) = if grid_target < anchor_offset {
            (0, true)
        } else {
            (grid_target - anchor_offset, false)
        };
        let snapped = new_start != prev_start || anchor_before == grid_target;
        let anchor_after = new_start
            .checked_add(anchor_offset)
            .ok_or(SnapOffsetError::TickOverflow)?;
        let delta_ticks = i128::from(new_start) - i128::from(prev_start);

        if new_start != prev_start {
            let before = ClipStateSnapshot::from_clip(clip);
            clip.start_tick = new_start;
            let after = ClipStateSnapshot::from_clip(clip);
            self.push_undo(String::from("按吸附锚点对齐网格"), before, after);
        }

        Ok(GridAlignResult {
            clip_id,
            previous_start_tick: prev_start,
            new_start_tick: new_start,
            anchor_before_tick: anchor_before,
            anchor_after_tick: anchor_after,
            grid_target_tick: grid_target,
            delta_ticks,
            snapped,
            clamped_to_zero,
        })
    }

    pub fn align_clips_batch(
        &mut self,
        clip_ids: &[ClipId],
        spec: GridSpec,
    ) -> Result<SnapOffsetBatchReport, SnapOffsetError> {
        spec.validate()?;
        let sorted_ids: BTreeSet<ClipId> = clip_ids.iter().copied().collect();
        let mut results = BTreeMap::new();
        let mut aligned_clips = 0usize;
        let mut skipped_locked_clips = 0usize;
        let mut clamped_to_zero_clips = 0usize;

        for clip_id in &sorted_ids {
            let track_id = self
                .clips
                .get(clip_id)
                .ok_or(SnapOffsetError::ClipNotFound(clip_id.0))?
                .track_id;
            if self.locked_tracks.contains(&track_id) {
                skipped_locked_clips += 1;
                continue;
            }
            let res = self.align_clip_to_grid(*clip_id, spec)?;
            if res.clamped_to_zero {
                clamped_to_zero_clips += 1;
            }
            if res.snapped {
                aligned_clips += 1;
            }
            results.insert(*clip_id, res);
        }

        Ok(SnapOffsetBatchReport {
            total_clips: sorted_ids.len(),
            aligned_clips,
            skipped_locked_clips,
            clamped_to_zero_clips,
            results,
        })
    }

    pub fn split_clip_at_tick(
        &mut self,
        clip_id: ClipId,
        new_right_clip_id: ClipId,
        split_tick: u64,
    ) -> Result<SplitResult, SnapOffsetError> {
        if self.clips.contains_key(&new_right_clip_id) {
            return Err(SnapOffsetError::DuplicateClipId(new_right_clip_id.0));
        }
        self.ensure_editable(clip_id, false)?;
        let left = self
            .clips
            .get(&clip_id)
            .ok_or(SnapOffsetError::ClipNotFound(clip_id.0))?
            .clone();
        let end_tick = left.end_tick()?;
        if split_tick <= left.start_tick || split_tick >= end_tick {
            return Err(SnapOffsetError::SplitPointOutOfRange {
                clip_id: clip_id.0,
                split_tick,
            });
        }
        let left_len = split_tick - left.start_tick;
        let right_len = end_tick - split_tick;
        let anchor_timeline = left.anchor_timeline_tick()?;
        let anchor_in_left = anchor_timeline <= split_tick;

        let mut left_transients = BTreeMap::new();
        let mut right_transients = BTreeMap::new();
        for marker in left.transients.values().copied() {
            let marker_timeline = left
                .start_tick
                .checked_add(marker.offset_ticks)
                .ok_or(SnapOffsetError::TickOverflow)?;
            if marker_timeline < split_tick {
                left_transients.insert(marker.id, marker);
            } else {
                right_transients.insert(
                    marker.id,
                    TransientMarker {
                        id: marker.id,
                        offset_ticks: marker_timeline - split_tick,
                        strength_bp: marker.strength_bp,
                        confidence_bp: marker.confidence_bp,
                        zero_crossing_aligned: marker.zero_crossing_aligned,
                    },
                );
            }
        }

        let (left_anchor, right_anchor) = if anchor_in_left {
            let keep_mid = left.anchor.linked_transient.filter(|mid| {
                left_transients
                    .get(mid)
                    .is_some_and(|m| m.offset_ticks == left.anchor.offset_ticks)
            });
            let la = ClipSnapAnchor {
                offset_ticks: left.anchor.offset_ticks,
                origin: AnchorOriginKind::PreservedAfterSplit,
                linked_transient: keep_mid,
                locked: left.anchor.locked,
                label_zh: left.anchor.label_zh.clone(),
            };
            (la, ClipSnapAnchor::default())
        } else {
            let right_offset = anchor_timeline - split_tick;
            let keep_mid = left.anchor.linked_transient.filter(|mid| {
                right_transients
                    .get(mid)
                    .is_some_and(|m| m.offset_ticks == right_offset)
            });
            let ra = ClipSnapAnchor {
                offset_ticks: right_offset,
                origin: AnchorOriginKind::PreservedAfterSplit,
                linked_transient: keep_mid,
                locked: left.anchor.locked,
                label_zh: left.anchor.label_zh.clone(),
            };
            (ClipSnapAnchor::default(), ra)
        };

        let left_anchor_offset = left_anchor.offset_ticks;
        let right_anchor_offset = right_anchor.offset_ticks;

        let new_left = AudioClipSpan {
            clip_id: left.clip_id,
            track_id: left.track_id,
            start_tick: left.start_tick,
            length_ticks: left_len,
            source_start_tick: left.source_start_tick,
            source_total_ticks: left.source_total_ticks,
            anchor: left_anchor,
            transients: left_transients,
        };
        let new_right = AudioClipSpan {
            clip_id: new_right_clip_id,
            track_id: left.track_id,
            start_tick: split_tick,
            length_ticks: right_len,
            source_start_tick: left
                .source_start_tick
                .checked_add(left_len)
                .ok_or(SnapOffsetError::TickOverflow)?,
            source_total_ticks: left.source_total_ticks,
            anchor: right_anchor,
            transients: right_transients,
        };

        new_left.validate()?;
        new_right.validate()?;
        self.clips.insert(clip_id, new_left);
        self.clips.insert(new_right_clip_id, new_right);

        Ok(SplitResult {
            left_clip_id: clip_id,
            right_clip_id: new_right_clip_id,
            split_tick,
            anchor_placed_in_left: anchor_in_left,
            left_anchor_offset_ticks: left_anchor_offset,
            right_anchor_offset_ticks: right_anchor_offset,
        })
    }

    pub fn undo_last(&mut self) -> Result<String, SnapOffsetError> {
        let entry = self
            .undo_stack
            .pop()
            .ok_or(SnapOffsetError::NothingToUndo)?;
        if let Some(clip) = self.clips.get_mut(&entry.before.clip_id) {
            entry.before.apply_to(clip);
        } else {
            self.undo_stack.push(entry);
            return Err(SnapOffsetError::NothingToUndo);
        }
        let label = entry.label_zh.clone();
        self.redo_stack.push(entry);
        Ok(label)
    }

    pub fn redo_last(&mut self) -> Result<String, SnapOffsetError> {
        let entry = self
            .redo_stack
            .pop()
            .ok_or(SnapOffsetError::NothingToRedo)?;
        if let Some(clip) = self.clips.get_mut(&entry.after.clip_id) {
            entry.after.apply_to(clip);
        } else {
            self.redo_stack.push(entry);
            return Err(SnapOffsetError::NothingToRedo);
        }
        let label = entry.label_zh.clone();
        self.undo_stack.push(entry);
        Ok(label)
    }

    fn ensure_editable(
        &self,
        clip_id: ClipId,
        check_anchor_lock: bool,
    ) -> Result<(), SnapOffsetError> {
        let clip = self
            .clips
            .get(&clip_id)
            .ok_or(SnapOffsetError::ClipNotFound(clip_id.0))?;
        if self.locked_tracks.contains(&clip.track_id) {
            return Err(SnapOffsetError::TrackLocked(clip.track_id.0));
        }
        if check_anchor_lock && clip.anchor.locked {
            return Err(SnapOffsetError::AnchorLocked(clip_id.0));
        }
        Ok(())
    }

    fn push_undo(&mut self, label_zh: String, before: ClipStateSnapshot, after: ClipStateSnapshot) {
        if self.undo_stack.len() >= self.max_undo_depth {
            self.undo_stack.remove(0);
        }
        self.undo_stack.push(UndoEntry {
            label_zh,
            before,
            after,
        });
        self.redo_stack.clear();
    }
}

pub fn compute_grid_target(anchor_tick: u64, spec: GridSpec) -> Result<u64, SnapOffsetError> {
    spec.validate()?;
    match spec.mode {
        GridSnapMode::Off => Ok(anchor_tick),
        GridSnapMode::RelativeGrid => Ok(anchor_tick),
        GridSnapMode::AbsoluteGrid => {
            let div = spec.division_ticks;
            let offset = spec.grid_offset_ticks;
            let snapped = if anchor_tick < offset {
                match spec.tie_breaker {
                    SnapTieBreaker::Floor => 0,
                    SnapTieBreaker::Ceil => offset,
                    SnapTieBreaker::Nearest => {
                        if offset - anchor_tick <= anchor_tick {
                            offset
                        } else {
                            0
                        }
                    }
                }
            } else {
                let shifted = anchor_tick - offset;
                let rem = shifted % div;
                let floor_tick = anchor_tick - rem;
                if rem == 0 {
                    anchor_tick
                } else {
                    let ceil_tick = floor_tick
                        .checked_add(div)
                        .ok_or(SnapOffsetError::TickOverflow)?;
                    match spec.tie_breaker {
                        SnapTieBreaker::Floor => floor_tick,
                        SnapTieBreaker::Ceil => ceil_tick,
                        SnapTieBreaker::Nearest => {
                            let up_dist = div - rem;
                            if rem < up_dist { floor_tick } else { ceil_tick }
                        }
                    }
                }
            };
            if let Some(radius) = spec.magnetic_radius_ticks
                && anchor_tick.abs_diff(snapped) > radius
            {
                return Ok(anchor_tick);
            }
            Ok(snapped)
        }
    }
}

#[cfg(test)]
mod tests;
