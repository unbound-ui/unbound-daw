use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, PartialEq)]
pub enum LaneCollapseSoloError {
    EmptyIdentifier { field: &'static str },
    DuplicateTrackId { track_id: String },
    TrackNotFound { track_id: String },
    DuplicateLaneId { track_id: String, lane_id: String },
    LaneNotFound { track_id: String, lane_id: String },
    DuplicateSliceId { slice_id: String },
    SliceNotFound { slice_id: String },
    InvalidTimeRange { start_tick: u64, end_tick: u64 },
    InvalidPriorityWeight { field: &'static str, value: i32 },
    InvalidPriorityBias { value: i32 },
    InvalidGainDb { gain_db: f64 },
    InvalidQualityScore { score: u8 },
    InvalidLaneOrder { lane_order: u32 },
    LockedTrack { track_id: String },
    LockedLane { lane_id: String },
    SoloLimitExceeded { limit: usize, current: usize },
    SoloDisallowedOnMutedLane { lane_id: String },
    SoloDisallowedOnArchivedLane { lane_id: String },
    InvalidSummaryLimit { limit: usize },
    EmptyTimelineWindow,
}

impl fmt::Display for LaneCollapseSoloError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyIdentifier { field } => {
                write!(f, "标识字段 {field} 不能为空或仅包含空白字符")
            }
            Self::DuplicateTrackId { track_id } => {
                write!(f, "录制轨标识已存在：{track_id}")
            }
            Self::TrackNotFound { track_id } => {
                write!(f, "未找到指定录制轨：{track_id}")
            }
            Self::DuplicateLaneId { track_id, lane_id } => {
                write!(f, "录制轨 {track_id} 中已存在泳道标识：{lane_id}")
            }
            Self::LaneNotFound { track_id, lane_id } => {
                write!(f, "录制轨 {track_id} 中未找到指定泳道：{lane_id}")
            }
            Self::DuplicateSliceId { slice_id } => {
                write!(f, "活动切片标识已存在：{slice_id}")
            }
            Self::SliceNotFound { slice_id } => {
                write!(f, "未找到指定活动切片：{slice_id}")
            }
            Self::InvalidTimeRange {
                start_tick,
                end_tick,
            } => {
                write!(
                    f,
                    "时间范围非法：起始时刻 {start_tick} 必须小于结束时刻 {end_tick}"
                )
            }
            Self::InvalidPriorityWeight { field, value } => {
                write!(f, "优先级权重 {field} 非法：{value}，允许范围为 0 到 1000")
            }
            Self::InvalidPriorityBias { value } => {
                write!(f, "切片优先级偏置非法：{value}，允许范围为 -1000 到 1000")
            }
            Self::InvalidGainDb { gain_db } => {
                write!(
                    f,
                    "切片增益非法：{gain_db} dB，必须为有限值且在 -60.0 到 12.0 之间"
                )
            }
            Self::InvalidQualityScore { score } => {
                write!(f, "切片质量评分非法：{score}，允许范围为 0 到 100")
            }
            Self::InvalidLaneOrder { lane_order } => {
                write!(f, "泳道排序序号非法：{lane_order}，必须小于 100000")
            }
            Self::LockedTrack { track_id } => {
                write!(f, "录制轨已锁定，禁止修改：{track_id}")
            }
            Self::LockedLane { lane_id } => {
                write!(f, "泳道已锁定，禁止修改：{lane_id}")
            }
            Self::SoloLimitExceeded { limit, current } => {
                write!(
                    f,
                    "单轨试听独奏数量超出上限：当前已激活 {current} 条，上限为 {limit} 条"
                )
            }
            Self::SoloDisallowedOnMutedLane { lane_id } => {
                write!(f, "当前策略禁止对已静音泳道启用试听独奏：{lane_id}")
            }
            Self::SoloDisallowedOnArchivedLane { lane_id } => {
                write!(f, "当前策略禁止对已归档泳道启用试听独奏：{lane_id}")
            }
            Self::InvalidSummaryLimit { limit } => {
                write!(f, "折叠汇总最大分段数非法：{limit}，必须大于 0")
            }
            Self::EmptyTimelineWindow => {
                write!(f, "时间轴裁决窗口不能为空")
            }
        }
    }
}

impl Error for LaneCollapseSoloError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LaneCollapseState {
    Expanded,
    Collapsed,
    AutoCollapsedOnIdle,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SoloPreviewMode {
    Off,
    ExclusiveLane,
    AdditiveLane,
    AuditionHold,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LaneSourceKind {
    RecordingTake,
    OverdubTake,
    PunchInTake,
    ImportedAlternate,
    CompBackup,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SliceSelectionState {
    Unassigned,
    ActiveComp,
    Candidate,
    Muted,
    Rejected,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PriorityTieBreaker {
    LatestTakeFirst,
    HighestQualityFirst,
    LowestLaneOrderFirst,
    LongestDurationFirst,
    LexicalSliceId,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ConflictResolutionKind {
    UniqueWinner,
    HigherPriorityWins,
    TieBrokenDeterministically,
    FallbackToUnmuted,
    NoActiveCandidate,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TickRange {
    pub start_tick: u64,
    pub end_tick: u64,
}

impl TickRange {
    pub fn new(start_tick: u64, end_tick: u64) -> Result<Self, LaneCollapseSoloError> {
        if start_tick >= end_tick {
            return Err(LaneCollapseSoloError::InvalidTimeRange {
                start_tick,
                end_tick,
            });
        }
        Ok(Self {
            start_tick,
            end_tick,
        })
    }

    pub fn duration(&self) -> u64 {
        self.end_tick.saturating_sub(self.start_tick)
    }

    pub fn overlaps(&self, other: &Self) -> bool {
        self.start_tick < other.end_tick && other.start_tick < self.end_tick
    }

    pub fn contains_tick(&self, tick: u64) -> bool {
        self.start_tick <= tick && tick < self.end_tick
    }

    pub fn intersection(&self, other: &Self) -> Option<Self> {
        let start = self.start_tick.max(other.start_tick);
        let end = self.end_tick.min(other.end_tick);
        if start < end {
            Some(Self {
                start_tick: start,
                end_tick: end,
            })
        } else {
            None
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TakeSlice {
    pub slice_id: String,
    pub lane_id: String,
    pub track_id: String,
    pub range: TickRange,
    pub take_number: u32,
    pub quality_score: u8,
    pub pinned: bool,
    pub muted: bool,
    pub zero_crossing_aligned: bool,
    pub gain_db: f64,
    pub priority_bias: i32,
    pub selection_state: SliceSelectionState,
}

impl TakeSlice {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        slice_id: impl Into<String>,
        track_id: impl Into<String>,
        lane_id: impl Into<String>,
        range: TickRange,
        take_number: u32,
        quality_score: u8,
        pinned: bool,
        muted: bool,
        zero_crossing_aligned: bool,
        gain_db: f64,
        priority_bias: i32,
        selection_state: SliceSelectionState,
    ) -> Result<Self, LaneCollapseSoloError> {
        let slice_id = validate_non_empty(slice_id.into(), "slice_id")?;
        let track_id = validate_non_empty(track_id.into(), "track_id")?;
        let lane_id = validate_non_empty(lane_id.into(), "lane_id")?;
        if quality_score > 100 {
            return Err(LaneCollapseSoloError::InvalidQualityScore {
                score: quality_score,
            });
        }
        if !gain_db.is_finite() || !(-60.0..=12.0).contains(&gain_db) {
            return Err(LaneCollapseSoloError::InvalidGainDb { gain_db });
        }
        if !(-1000..=1000).contains(&priority_bias) {
            return Err(LaneCollapseSoloError::InvalidPriorityBias {
                value: priority_bias,
            });
        }
        Ok(Self {
            slice_id,
            lane_id,
            track_id,
            range,
            take_number,
            quality_score,
            pinned,
            muted,
            zero_crossing_aligned,
            gain_db,
            priority_bias,
            selection_state,
        })
    }

    pub fn is_eligible(&self) -> bool {
        !self.muted
            && self.selection_state != SliceSelectionState::Muted
            && self.selection_state != SliceSelectionState::Rejected
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RecordingLane {
    pub lane_id: String,
    pub track_id: String,
    pub display_name: String,
    pub source_kind: LaneSourceKind,
    pub lane_order: u32,
    pub muted: bool,
    pub solo_preview: bool,
    pub locked: bool,
    pub archived: bool,
    pub slices: BTreeMap<String, TakeSlice>,
}

impl RecordingLane {
    pub fn new(
        lane_id: impl Into<String>,
        track_id: impl Into<String>,
        display_name: impl Into<String>,
        source_kind: LaneSourceKind,
        lane_order: u32,
    ) -> Result<Self, LaneCollapseSoloError> {
        let lane_id = validate_non_empty(lane_id.into(), "lane_id")?;
        let track_id = validate_non_empty(track_id.into(), "track_id")?;
        let display_name = validate_non_empty(display_name.into(), "display_name")?;
        if lane_order >= 100_000 {
            return Err(LaneCollapseSoloError::InvalidLaneOrder { lane_order });
        }
        Ok(Self {
            lane_id,
            track_id,
            display_name,
            source_kind,
            lane_order,
            muted: false,
            solo_preview: false,
            locked: false,
            archived: false,
            slices: BTreeMap::new(),
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RecordingTrack {
    pub track_id: String,
    pub display_name: String,
    pub collapse_state: LaneCollapseState,
    pub locked: bool,
    pub lanes: BTreeMap<String, RecordingLane>,
}

impl RecordingTrack {
    pub fn new(
        track_id: impl Into<String>,
        display_name: impl Into<String>,
    ) -> Result<Self, LaneCollapseSoloError> {
        let track_id = validate_non_empty(track_id.into(), "track_id")?;
        let display_name = validate_non_empty(display_name.into(), "display_name")?;
        Ok(Self {
            track_id,
            display_name,
            collapse_state: LaneCollapseState::Expanded,
            locked: false,
            lanes: BTreeMap::new(),
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CollapsePolicy {
    pub hide_muted_lanes_in_summary: bool,
    pub hide_archived_lanes_in_summary: bool,
    pub preserve_solo_preview_on_collapse: bool,
    pub max_summary_segments: usize,
    pub auto_collapse_lane_threshold: usize,
}

impl Default for CollapsePolicy {
    fn default() -> Self {
        Self {
            hide_muted_lanes_in_summary: false,
            hide_archived_lanes_in_summary: true,
            preserve_solo_preview_on_collapse: true,
            max_summary_segments: 4096,
            auto_collapse_lane_threshold: 4,
        }
    }
}

impl CollapsePolicy {
    pub fn validate(&self) -> Result<(), LaneCollapseSoloError> {
        if self.max_summary_segments == 0 {
            return Err(LaneCollapseSoloError::InvalidSummaryLimit {
                limit: self.max_summary_segments,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SoloPreviewPolicy {
    pub mode: SoloPreviewMode,
    pub max_simultaneous_lanes: usize,
    pub mute_non_solo_sibling_lanes: bool,
    pub allow_solo_on_muted_lane: bool,
    pub allow_solo_on_archived_lane: bool,
    pub clear_previous_on_exclusive: bool,
}

impl Default for SoloPreviewPolicy {
    fn default() -> Self {
        Self {
            mode: SoloPreviewMode::ExclusiveLane,
            max_simultaneous_lanes: 4,
            mute_non_solo_sibling_lanes: true,
            allow_solo_on_muted_lane: true,
            allow_solo_on_archived_lane: false,
            clear_previous_on_exclusive: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PriorityArbitrationPolicy {
    pub prefer_pinned: bool,
    pub prefer_zero_crossing_aligned: bool,
    pub quality_weight: i32,
    pub take_order_weight: i32,
    pub bias_weight: i32,
    pub manual_lane_order_weight: i32,
    pub tie_breaker: PriorityTieBreaker,
    pub respect_solo_preview_override: bool,
}

impl Default for PriorityArbitrationPolicy {
    fn default() -> Self {
        Self {
            prefer_pinned: true,
            prefer_zero_crossing_aligned: true,
            quality_weight: 20,
            take_order_weight: 10,
            bias_weight: 5,
            manual_lane_order_weight: 2,
            tie_breaker: PriorityTieBreaker::LatestTakeFirst,
            respect_solo_preview_override: true,
        }
    }
}

impl PriorityArbitrationPolicy {
    pub fn validate(&self) -> Result<(), LaneCollapseSoloError> {
        validate_weight("quality_weight", self.quality_weight)?;
        validate_weight("take_order_weight", self.take_order_weight)?;
        validate_weight("bias_weight", self.bias_weight)?;
        validate_weight("manual_lane_order_weight", self.manual_lane_order_weight)?;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PriorityScoreBreakdown {
    pub total_score: i64,
    pub pinned_bonus: i64,
    pub quality_component: i64,
    pub take_order_component: i64,
    pub bias_component: i64,
    pub lane_order_component: i64,
    pub zero_crossing_bonus: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SegmentWinner {
    pub range: TickRange,
    pub winning_slice_id: Option<String>,
    pub winning_lane_id: Option<String>,
    pub effective_source_kind: Option<LaneSourceKind>,
    pub effective_score: Option<i64>,
    pub resolution: ConflictResolutionKind,
    pub competing_slice_ids: Vec<String>,
    pub solo_overridden: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SoloPreviewPlan {
    pub track_id: String,
    pub mode: SoloPreviewMode,
    pub active_solo_lane_ids: BTreeSet<String>,
    pub audible_lane_ids: BTreeSet<String>,
    pub silenced_lane_ids: BTreeSet<String>,
    pub bypassed_collapse: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CollapsedLaneSummary {
    pub track_id: String,
    pub collapse_state: LaneCollapseState,
    pub total_lane_count: usize,
    pub visible_lane_count: usize,
    pub muted_lane_count: usize,
    pub archived_lane_count: usize,
    pub solo_preview_lane_ids: BTreeSet<String>,
    pub total_slice_count: usize,
    pub active_slice_count: usize,
    pub total_covered_ticks: u64,
    pub gap_ticks: u64,
    pub overlap_segment_count: usize,
    pub segments: Vec<SegmentWinner>,
    pub summary_fingerprint: u64,
}

#[derive(Debug, Clone, Default)]
pub struct MultiTrackLaneRegistry {
    tracks: BTreeMap<String, RecordingTrack>,
}

impl MultiTrackLaneRegistry {
    pub fn new() -> Self {
        Self {
            tracks: BTreeMap::new(),
        }
    }

    pub fn track_count(&self) -> usize {
        self.tracks.len()
    }

    pub fn register_track(
        &mut self,
        track_id: impl Into<String>,
        display_name: impl Into<String>,
    ) -> Result<(), LaneCollapseSoloError> {
        let track = RecordingTrack::new(track_id, display_name)?;
        if self.tracks.contains_key(&track.track_id) {
            return Err(LaneCollapseSoloError::DuplicateTrackId {
                track_id: track.track_id,
            });
        }
        self.tracks.insert(track.track_id.clone(), track);
        Ok(())
    }

    pub fn get_track(&self, track_id: &str) -> Result<&RecordingTrack, LaneCollapseSoloError> {
        self.tracks
            .get(track_id)
            .ok_or_else(|| LaneCollapseSoloError::TrackNotFound {
                track_id: track_id.to_owned(),
            })
    }

    pub fn set_track_locked(
        &mut self,
        track_id: &str,
        locked: bool,
    ) -> Result<(), LaneCollapseSoloError> {
        let track = self.get_track_mut(track_id)?;
        track.locked = locked;
        Ok(())
    }

    pub fn add_lane(&mut self, lane: RecordingLane) -> Result<(), LaneCollapseSoloError> {
        let track = self.get_track_mut(&lane.track_id)?;
        if track.locked {
            return Err(LaneCollapseSoloError::LockedTrack {
                track_id: track.track_id.clone(),
            });
        }
        if track.lanes.contains_key(&lane.lane_id) {
            return Err(LaneCollapseSoloError::DuplicateLaneId {
                track_id: track.track_id.clone(),
                lane_id: lane.lane_id,
            });
        }
        track.lanes.insert(lane.lane_id.clone(), lane);
        Ok(())
    }

    pub fn set_lane_locked(
        &mut self,
        track_id: &str,
        lane_id: &str,
        locked: bool,
    ) -> Result<(), LaneCollapseSoloError> {
        let track = self.get_track_mut(track_id)?;
        if track.locked {
            return Err(LaneCollapseSoloError::LockedTrack {
                track_id: track.track_id.clone(),
            });
        }
        let lane =
            track
                .lanes
                .get_mut(lane_id)
                .ok_or_else(|| LaneCollapseSoloError::LaneNotFound {
                    track_id: track_id.to_owned(),
                    lane_id: lane_id.to_owned(),
                })?;
        lane.locked = locked;
        Ok(())
    }

    pub fn set_lane_muted(
        &mut self,
        track_id: &str,
        lane_id: &str,
        muted: bool,
    ) -> Result<(), LaneCollapseSoloError> {
        let track = self.get_track_mut(track_id)?;
        if track.locked {
            return Err(LaneCollapseSoloError::LockedTrack {
                track_id: track.track_id.clone(),
            });
        }
        let lane =
            track
                .lanes
                .get_mut(lane_id)
                .ok_or_else(|| LaneCollapseSoloError::LaneNotFound {
                    track_id: track_id.to_owned(),
                    lane_id: lane_id.to_owned(),
                })?;
        if lane.locked {
            return Err(LaneCollapseSoloError::LockedLane {
                lane_id: lane.lane_id.clone(),
            });
        }
        lane.muted = muted;
        Ok(())
    }

    pub fn set_lane_archived(
        &mut self,
        track_id: &str,
        lane_id: &str,
        archived: bool,
    ) -> Result<(), LaneCollapseSoloError> {
        let track = self.get_track_mut(track_id)?;
        if track.locked {
            return Err(LaneCollapseSoloError::LockedTrack {
                track_id: track.track_id.clone(),
            });
        }
        let lane =
            track
                .lanes
                .get_mut(lane_id)
                .ok_or_else(|| LaneCollapseSoloError::LaneNotFound {
                    track_id: track_id.to_owned(),
                    lane_id: lane_id.to_owned(),
                })?;
        if lane.locked {
            return Err(LaneCollapseSoloError::LockedLane {
                lane_id: lane.lane_id.clone(),
            });
        }
        lane.archived = archived;
        if archived {
            lane.solo_preview = false;
        }
        Ok(())
    }

    pub fn add_slice(&mut self, slice: TakeSlice) -> Result<(), LaneCollapseSoloError> {
        let track = self.get_track_mut(&slice.track_id)?;
        if track.locked {
            return Err(LaneCollapseSoloError::LockedTrack {
                track_id: track.track_id.clone(),
            });
        }
        for existing_lane in track.lanes.values() {
            if existing_lane.slices.contains_key(&slice.slice_id) {
                return Err(LaneCollapseSoloError::DuplicateSliceId {
                    slice_id: slice.slice_id,
                });
            }
        }
        let lane = track.lanes.get_mut(&slice.lane_id).ok_or_else(|| {
            LaneCollapseSoloError::LaneNotFound {
                track_id: slice.track_id.clone(),
                lane_id: slice.lane_id.clone(),
            }
        })?;
        if lane.locked {
            return Err(LaneCollapseSoloError::LockedLane {
                lane_id: lane.lane_id.clone(),
            });
        }
        lane.slices.insert(slice.slice_id.clone(), slice);
        Ok(())
    }

    pub fn remove_slice(
        &mut self,
        track_id: &str,
        slice_id: &str,
    ) -> Result<TakeSlice, LaneCollapseSoloError> {
        let track = self.get_track_mut(track_id)?;
        if track.locked {
            return Err(LaneCollapseSoloError::LockedTrack {
                track_id: track.track_id.clone(),
            });
        }
        let mut target_lane_id = None;
        for (lane_id, lane) in &track.lanes {
            if lane.slices.contains_key(slice_id) {
                target_lane_id = Some(lane_id.clone());
                break;
            }
        }
        let lane_id = target_lane_id.ok_or_else(|| LaneCollapseSoloError::SliceNotFound {
            slice_id: slice_id.to_owned(),
        })?;
        let lane =
            track
                .lanes
                .get_mut(&lane_id)
                .ok_or_else(|| LaneCollapseSoloError::LaneNotFound {
                    track_id: track_id.to_owned(),
                    lane_id: lane_id.clone(),
                })?;
        if lane.locked {
            return Err(LaneCollapseSoloError::LockedLane {
                lane_id: lane.lane_id.clone(),
            });
        }
        lane.slices
            .remove(slice_id)
            .ok_or_else(|| LaneCollapseSoloError::SliceNotFound {
                slice_id: slice_id.to_owned(),
            })
    }

    pub fn set_collapse_state(
        &mut self,
        track_id: &str,
        state: LaneCollapseState,
    ) -> Result<(), LaneCollapseSoloError> {
        let track = self.get_track_mut(track_id)?;
        if track.locked {
            return Err(LaneCollapseSoloError::LockedTrack {
                track_id: track.track_id.clone(),
            });
        }
        track.collapse_state = state;
        Ok(())
    }

    pub fn evaluate_auto_collapse(
        &mut self,
        track_id: &str,
        policy: &CollapsePolicy,
    ) -> Result<LaneCollapseState, LaneCollapseSoloError> {
        policy.validate()?;
        let track = self.get_track_mut(track_id)?;
        if track.locked {
            return Err(LaneCollapseSoloError::LockedTrack {
                track_id: track.track_id.clone(),
            });
        }
        let has_solo = track.lanes.values().any(|lane| lane.solo_preview);
        if track.lanes.len() >= policy.auto_collapse_lane_threshold
            && !(policy.preserve_solo_preview_on_collapse && has_solo)
        {
            track.collapse_state = LaneCollapseState::AutoCollapsedOnIdle;
        }
        Ok(track.collapse_state)
    }

    pub fn request_solo_preview(
        &mut self,
        track_id: &str,
        lane_id: &str,
        policy: &SoloPreviewPolicy,
    ) -> Result<SoloPreviewPlan, LaneCollapseSoloError> {
        let track = self.get_track_mut(track_id)?;
        if track.locked {
            return Err(LaneCollapseSoloError::LockedTrack {
                track_id: track.track_id.clone(),
            });
        }
        let (target_muted, target_archived, target_locked, target_already_solo) =
            {
                let lane = track.lanes.get(lane_id).ok_or_else(|| {
                    LaneCollapseSoloError::LaneNotFound {
                        track_id: track_id.to_owned(),
                        lane_id: lane_id.to_owned(),
                    }
                })?;
                (lane.muted, lane.archived, lane.locked, lane.solo_preview)
            };
        if target_locked {
            return Err(LaneCollapseSoloError::LockedLane {
                lane_id: lane_id.to_owned(),
            });
        }
        if target_archived && !policy.allow_solo_on_archived_lane {
            return Err(LaneCollapseSoloError::SoloDisallowedOnArchivedLane {
                lane_id: lane_id.to_owned(),
            });
        }
        if target_muted && !policy.allow_solo_on_muted_lane {
            return Err(LaneCollapseSoloError::SoloDisallowedOnMutedLane {
                lane_id: lane_id.to_owned(),
            });
        }

        match policy.mode {
            SoloPreviewMode::Off => {
                for lane in track.lanes.values_mut() {
                    lane.solo_preview = false;
                }
            }
            SoloPreviewMode::ExclusiveLane | SoloPreviewMode::AuditionHold => {
                if policy.clear_previous_on_exclusive {
                    for lane in track.lanes.values_mut() {
                        lane.solo_preview = lane.lane_id == lane_id;
                    }
                } else {
                    let current = track.lanes.values().filter(|l| l.solo_preview).count();
                    if !target_already_solo && current >= policy.max_simultaneous_lanes {
                        return Err(LaneCollapseSoloError::SoloLimitExceeded {
                            limit: policy.max_simultaneous_lanes,
                            current,
                        });
                    }
                    if let Some(lane) = track.lanes.get_mut(lane_id) {
                        lane.solo_preview = true;
                    }
                }
            }
            SoloPreviewMode::AdditiveLane => {
                let current = track.lanes.values().filter(|l| l.solo_preview).count();
                if !target_already_solo && current >= policy.max_simultaneous_lanes {
                    return Err(LaneCollapseSoloError::SoloLimitExceeded {
                        limit: policy.max_simultaneous_lanes,
                        current,
                    });
                }
                if let Some(lane) = track.lanes.get_mut(lane_id) {
                    lane.solo_preview = true;
                }
            }
        }

        self.build_solo_preview_plan(track_id, policy)
    }

    pub fn clear_solo_preview(&mut self, track_id: &str) -> Result<(), LaneCollapseSoloError> {
        let track = self.get_track_mut(track_id)?;
        if track.locked {
            return Err(LaneCollapseSoloError::LockedTrack {
                track_id: track.track_id.clone(),
            });
        }
        for lane in track.lanes.values_mut() {
            lane.solo_preview = false;
        }
        Ok(())
    }

    pub fn build_solo_preview_plan(
        &self,
        track_id: &str,
        policy: &SoloPreviewPolicy,
    ) -> Result<SoloPreviewPlan, LaneCollapseSoloError> {
        let track = self.get_track(track_id)?;
        let mut active_solo_lane_ids = BTreeSet::new();
        for lane in track.lanes.values() {
            if lane.solo_preview && policy.mode != SoloPreviewMode::Off {
                active_solo_lane_ids.insert(lane.lane_id.clone());
            }
        }

        let mut audible_lane_ids = BTreeSet::new();
        let mut silenced_lane_ids = BTreeSet::new();
        let has_solo = !active_solo_lane_ids.is_empty();

        for lane in track.lanes.values() {
            let is_audible = if has_solo && policy.mute_non_solo_sibling_lanes {
                active_solo_lane_ids.contains(&lane.lane_id)
            } else {
                !lane.muted && !lane.archived
            };
            if is_audible {
                audible_lane_ids.insert(lane.lane_id.clone());
            } else {
                silenced_lane_ids.insert(lane.lane_id.clone());
            }
        }

        let bypassed_collapse = has_solo && track.collapse_state != LaneCollapseState::Expanded;

        Ok(SoloPreviewPlan {
            track_id: track.track_id.clone(),
            mode: policy.mode,
            active_solo_lane_ids,
            audible_lane_ids,
            silenced_lane_ids,
            bypassed_collapse,
        })
    }

    pub fn arbitrate_window(
        &self,
        track_id: &str,
        window: TickRange,
        solo_policy: &SoloPreviewPolicy,
        priority_policy: &PriorityArbitrationPolicy,
    ) -> Result<Vec<SegmentWinner>, LaneCollapseSoloError> {
        priority_policy.validate()?;
        let track = self.get_track(track_id)?;
        let solo_plan = self.build_solo_preview_plan(track_id, solo_policy)?;
        let solo_active = priority_policy.respect_solo_preview_override
            && !solo_plan.active_solo_lane_ids.is_empty();

        let mut boundaries = BTreeSet::new();
        boundaries.insert(window.start_tick);
        boundaries.insert(window.end_tick);

        for lane in track.lanes.values() {
            for slice in lane.slices.values() {
                if let Some(inter) = slice.range.intersection(&window) {
                    boundaries.insert(inter.start_tick);
                    boundaries.insert(inter.end_tick);
                }
            }
        }

        let ticks: Vec<u64> = boundaries.into_iter().collect();
        if ticks.len() < 2 {
            return Err(LaneCollapseSoloError::EmptyTimelineWindow);
        }

        let mut segments = Vec::new();
        for pair in ticks.windows(2) {
            let seg_range = TickRange::new(pair[0], pair[1])?;
            let mut candidates: Vec<(&RecordingLane, &TakeSlice, PriorityScoreBreakdown)> =
                Vec::new();
            let mut muted_candidates_exist = false;

            for lane in track.lanes.values() {
                if solo_active && !solo_plan.active_solo_lane_ids.contains(&lane.lane_id) {
                    continue;
                }
                if lane.archived
                    && !(solo_active && solo_plan.active_solo_lane_ids.contains(&lane.lane_id))
                {
                    continue;
                }
                for slice in lane.slices.values() {
                    if !slice.range.overlaps(&seg_range) {
                        continue;
                    }
                    let lane_audible = solo_active || !lane.muted;
                    if !lane_audible || !slice.is_eligible() {
                        muted_candidates_exist = true;
                        continue;
                    }
                    let breakdown = compute_slice_priority_breakdown(lane, slice, priority_policy);
                    candidates.push((lane, slice, breakdown));
                }
            }

            if candidates.is_empty() {
                segments.push(SegmentWinner {
                    range: seg_range,
                    winning_slice_id: None,
                    winning_lane_id: None,
                    effective_source_kind: None,
                    effective_score: None,
                    resolution: ConflictResolutionKind::NoActiveCandidate,
                    competing_slice_ids: Vec::new(),
                    solo_overridden: solo_active,
                });
                continue;
            }

            candidates.sort_by(|a, b| {
                b.2.total_score.cmp(&a.2.total_score).then_with(|| {
                    compare_tie_breaker(a.0, a.1, b.0, b.1, priority_policy.tie_breaker)
                })
            });

            let competing_slice_ids: Vec<String> = candidates
                .iter()
                .map(|(_, s, _)| s.slice_id.clone())
                .collect();

            let winner = &candidates[0];
            let resolution = if candidates.len() == 1 {
                if muted_candidates_exist {
                    ConflictResolutionKind::FallbackToUnmuted
                } else {
                    ConflictResolutionKind::UniqueWinner
                }
            } else if candidates[0].2.total_score > candidates[1].2.total_score {
                ConflictResolutionKind::HigherPriorityWins
            } else {
                ConflictResolutionKind::TieBrokenDeterministically
            };

            segments.push(SegmentWinner {
                range: seg_range,
                winning_slice_id: Some(winner.1.slice_id.clone()),
                winning_lane_id: Some(winner.0.lane_id.clone()),
                effective_source_kind: Some(winner.0.source_kind),
                effective_score: Some(winner.2.total_score),
                resolution,
                competing_slice_ids,
                solo_overridden: solo_active,
            });
        }

        Ok(coalesce_adjacent_segments(segments))
    }

    pub fn summarize_collapsed_track(
        &self,
        track_id: &str,
        window: TickRange,
        collapse_policy: &CollapsePolicy,
        solo_policy: &SoloPreviewPolicy,
        priority_policy: &PriorityArbitrationPolicy,
    ) -> Result<CollapsedLaneSummary, LaneCollapseSoloError> {
        collapse_policy.validate()?;
        priority_policy.validate()?;
        let track = self.get_track(track_id)?;
        let solo_plan = self.build_solo_preview_plan(track_id, solo_policy)?;
        let mut segments = self.arbitrate_window(track_id, window, solo_policy, priority_policy)?;
        if segments.len() > collapse_policy.max_summary_segments {
            segments.truncate(collapse_policy.max_summary_segments);
        }

        let mut visible_lane_count = 0usize;
        let mut muted_lane_count = 0usize;
        let mut archived_lane_count = 0usize;
        let mut total_slice_count = 0usize;
        let mut active_slice_ids = BTreeSet::new();

        for lane in track.lanes.values() {
            if lane.muted {
                muted_lane_count += 1;
            }
            if lane.archived {
                archived_lane_count += 1;
            }
            let hidden_by_mute = collapse_policy.hide_muted_lanes_in_summary
                && lane.muted
                && !(collapse_policy.preserve_solo_preview_on_collapse && lane.solo_preview);
            let hidden_by_archive = collapse_policy.hide_archived_lanes_in_summary
                && lane.archived
                && !(collapse_policy.preserve_solo_preview_on_collapse && lane.solo_preview);
            if !hidden_by_mute && !hidden_by_archive {
                visible_lane_count += 1;
            }
            total_slice_count += lane.slices.len();
        }

        let mut total_covered_ticks = 0u64;
        let mut overlap_segment_count = 0usize;
        for seg in &segments {
            if let Some(ref sid) = seg.winning_slice_id {
                total_covered_ticks = total_covered_ticks.saturating_add(seg.range.duration());
                active_slice_ids.insert(sid.clone());
            }
            if seg.competing_slice_ids.len() > 1 {
                overlap_segment_count += 1;
            }
        }

        let gap_ticks = window.duration().saturating_sub(total_covered_ticks);
        let summary_fingerprint = compute_summary_fingerprint(
            track_id,
            track.collapse_state,
            &solo_plan.active_solo_lane_ids,
            &segments,
        );

        Ok(CollapsedLaneSummary {
            track_id: track.track_id.clone(),
            collapse_state: track.collapse_state,
            total_lane_count: track.lanes.len(),
            visible_lane_count,
            muted_lane_count,
            archived_lane_count,
            solo_preview_lane_ids: solo_plan.active_solo_lane_ids,
            total_slice_count,
            active_slice_count: active_slice_ids.len(),
            total_covered_ticks,
            gap_ticks,
            overlap_segment_count,
            segments,
            summary_fingerprint,
        })
    }

    pub fn summarize_all_tracks(
        &self,
        window: TickRange,
        collapse_policy: &CollapsePolicy,
        solo_policy: &SoloPreviewPolicy,
        priority_policy: &PriorityArbitrationPolicy,
    ) -> Result<BTreeMap<String, CollapsedLaneSummary>, LaneCollapseSoloError> {
        let mut out = BTreeMap::new();
        for track_id in self.tracks.keys() {
            let summary = self.summarize_collapsed_track(
                track_id,
                window,
                collapse_policy,
                solo_policy,
                priority_policy,
            )?;
            out.insert(track_id.clone(), summary);
        }
        Ok(out)
    }

    fn get_track_mut(
        &mut self,
        track_id: &str,
    ) -> Result<&mut RecordingTrack, LaneCollapseSoloError> {
        self.tracks
            .get_mut(track_id)
            .ok_or_else(|| LaneCollapseSoloError::TrackNotFound {
                track_id: track_id.to_owned(),
            })
    }
}

pub fn compute_slice_priority_breakdown(
    lane: &RecordingLane,
    slice: &TakeSlice,
    policy: &PriorityArbitrationPolicy,
) -> PriorityScoreBreakdown {
    let pinned_bonus: i64 = if policy.prefer_pinned && slice.pinned {
        1_000_000
    } else {
        0
    };
    let zero_crossing_bonus: i64 =
        if policy.prefer_zero_crossing_aligned && slice.zero_crossing_aligned {
            50
        } else {
            0
        };
    let quality_component = i64::from(slice.quality_score) * i64::from(policy.quality_weight);
    let take_order_component = i64::from(slice.take_number) * i64::from(policy.take_order_weight);
    let bias_component = i64::from(slice.priority_bias) * i64::from(policy.bias_weight);
    let inverted_order = 100_000i64.saturating_sub(i64::from(lane.lane_order));
    let lane_order_component = inverted_order * i64::from(policy.manual_lane_order_weight);

    let total_score = pinned_bonus
        .saturating_add(quality_component)
        .saturating_add(take_order_component)
        .saturating_add(bias_component)
        .saturating_add(lane_order_component)
        .saturating_add(zero_crossing_bonus);

    PriorityScoreBreakdown {
        total_score,
        pinned_bonus,
        quality_component,
        take_order_component,
        bias_component,
        lane_order_component,
        zero_crossing_bonus,
    }
}

fn compare_tie_breaker(
    lane_a: &RecordingLane,
    slice_a: &TakeSlice,
    lane_b: &RecordingLane,
    slice_b: &TakeSlice,
    tie_breaker: PriorityTieBreaker,
) -> std::cmp::Ordering {
    match tie_breaker {
        PriorityTieBreaker::LatestTakeFirst => slice_b
            .take_number
            .cmp(&slice_a.take_number)
            .then_with(|| slice_a.slice_id.cmp(&slice_b.slice_id)),
        PriorityTieBreaker::HighestQualityFirst => slice_b
            .quality_score
            .cmp(&slice_a.quality_score)
            .then_with(|| slice_a.slice_id.cmp(&slice_b.slice_id)),
        PriorityTieBreaker::LowestLaneOrderFirst => lane_a
            .lane_order
            .cmp(&lane_b.lane_order)
            .then_with(|| slice_a.slice_id.cmp(&slice_b.slice_id)),
        PriorityTieBreaker::LongestDurationFirst => slice_b
            .range
            .duration()
            .cmp(&slice_a.range.duration())
            .then_with(|| slice_a.slice_id.cmp(&slice_b.slice_id)),
        PriorityTieBreaker::LexicalSliceId => slice_a.slice_id.cmp(&slice_b.slice_id),
    }
}

fn coalesce_adjacent_segments(segments: Vec<SegmentWinner>) -> Vec<SegmentWinner> {
    let mut merged: Vec<SegmentWinner> = Vec::new();
    for seg in segments {
        if let Some(prev) = merged.last_mut() {
            if prev.range.end_tick == seg.range.start_tick
                && prev.winning_slice_id == seg.winning_slice_id
                && prev.winning_lane_id == seg.winning_lane_id
                && prev.resolution == seg.resolution
                && prev.competing_slice_ids == seg.competing_slice_ids
                && prev.solo_overridden == seg.solo_overridden
            {
                prev.range.end_tick = seg.range.end_tick;
                continue;
            }
        }
        merged.push(seg);
    }
    merged
}

fn compute_summary_fingerprint(
    track_id: &str,
    collapse_state: LaneCollapseState,
    solo_lane_ids: &BTreeSet<String>,
    segments: &[SegmentWinner],
) -> u64 {
    let mut hash = 14_695_981_039_346_656_037u64;
    hash = fnv1a_update(hash, track_id.as_bytes());
    let state_byte = match collapse_state {
        LaneCollapseState::Expanded => 1u8,
        LaneCollapseState::Collapsed => 2u8,
        LaneCollapseState::AutoCollapsedOnIdle => 3u8,
    };
    hash = fnv1a_update(hash, &[state_byte]);
    for lane_id in solo_lane_ids {
        hash = fnv1a_update(hash, lane_id.as_bytes());
        hash = fnv1a_update(hash, &[0xFF]);
    }
    for seg in segments {
        hash = fnv1a_update(hash, &seg.range.start_tick.to_le_bytes());
        hash = fnv1a_update(hash, &seg.range.end_tick.to_le_bytes());
        if let Some(ref sid) = seg.winning_slice_id {
            hash = fnv1a_update(hash, sid.as_bytes());
        } else {
            hash = fnv1a_update(hash, b"none");
        }
        let solo_flag = if seg.solo_overridden { 1u8 } else { 0u8 };
        hash = fnv1a_update(hash, &[solo_flag]);
    }
    hash
}

fn fnv1a_update(mut hash: u64, bytes: &[u8]) -> u64 {
    for &b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(1_099_511_628_211u64);
    }
    hash
}

fn validate_non_empty(value: String, field: &'static str) -> Result<String, LaneCollapseSoloError> {
    if value.trim().is_empty() {
        return Err(LaneCollapseSoloError::EmptyIdentifier { field });
    }
    Ok(value)
}

fn validate_weight(field: &'static str, value: i32) -> Result<(), LaneCollapseSoloError> {
    if !(0..=1000).contains(&value) {
        return Err(LaneCollapseSoloError::InvalidPriorityWeight { field, value });
    }
    Ok(())
}

#[cfg(test)]
mod tests;
