use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

pub type Tick = u64;

#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TrackId(pub u64);

#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct GroupId(pub u64);

#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ClipId(pub u64);

#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MarkerId(pub u64);

#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AutomationLaneId(pub u64);

#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AutomationPointId(pub u64);

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum TimelineEditMode {
    Normal,
    RippleSingleTrack,
    RippleTrackGroup,
    RippleAllTracks,
    Shuffle,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum LockConflictPolicy {
    Reject,
    SkipLocked,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum MarkerFollowPolicy {
    FollowAllTracksOnly,
    FollowAlways,
    Pinned,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum AutomationFollowPolicy {
    FollowWithClipScope,
    Pinned,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum TrimEdge {
    Head,
    Tail,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EditConfig {
    pub mode: TimelineEditMode,
    pub lock_policy: LockConflictPolicy,
    pub marker_follow: MarkerFollowPolicy,
    pub automation_follow: AutomationFollowPolicy,
    pub shuffle_start_tick: Tick,
    pub allow_overlap_in_normal: bool,
}

impl Default for EditConfig {
    fn default() -> Self {
        Self {
            mode: TimelineEditMode::Normal,
            lock_policy: LockConflictPolicy::Reject,
            marker_follow: MarkerFollowPolicy::FollowAllTracksOnly,
            automation_follow: AutomationFollowPolicy::FollowWithClipScope,
            shuffle_start_tick: 0,
            allow_overlap_in_normal: false,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TimelineTrack {
    pub id: TrackId,
    pub name: String,
    pub group_id: Option<GroupId>,
    pub locked: bool,
}

impl TimelineTrack {
    pub fn new(id: TrackId, name: impl Into<String>, group_id: Option<GroupId>) -> Self {
        Self {
            id,
            name: name.into(),
            group_id,
            locked: false,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TimelineClip {
    pub id: ClipId,
    pub track_id: TrackId,
    pub start_tick: Tick,
    pub duration_ticks: Tick,
    pub source_offset_ticks: Tick,
    pub locked: bool,
}

impl TimelineClip {
    pub fn new(id: ClipId, track_id: TrackId, start_tick: Tick, duration_ticks: Tick) -> Self {
        Self {
            id,
            track_id,
            start_tick,
            duration_ticks,
            source_offset_ticks: 0,
            locked: false,
        }
    }

    pub fn end_tick(&self) -> Result<Tick, RippleShuffleError> {
        self.start_tick
            .checked_add(self.duration_ticks)
            .ok_or_else(|| RippleShuffleError::TickOverflow {
                entity: format!("片段 {}", self.id.0),
            })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TimelineMarker {
    pub id: MarkerId,
    pub position_tick: Tick,
    pub label: String,
    pub locked: bool,
}

impl TimelineMarker {
    pub fn new(id: MarkerId, position_tick: Tick, label: impl Into<String>) -> Self {
        Self {
            id,
            position_tick,
            label: label.into(),
            locked: false,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AutomationPoint {
    pub id: AutomationPointId,
    pub lane_id: AutomationLaneId,
    pub track_id: TrackId,
    pub position_tick: Tick,
    pub value_bp: i32,
    pub locked: bool,
}

impl AutomationPoint {
    pub fn new(
        id: AutomationPointId,
        lane_id: AutomationLaneId,
        track_id: TrackId,
        position_tick: Tick,
        value_bp: i32,
    ) -> Self {
        Self {
            id,
            lane_id,
            track_id,
            position_tick,
            value_bp,
            locked: false,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TimelineEditOp {
    InsertClip {
        clip: TimelineClip,
    },
    DeleteClip {
        clip_id: ClipId,
    },
    CutRange {
        track_id: TrackId,
        start_tick: Tick,
        end_tick: Tick,
    },
    TrimClip {
        clip_id: ClipId,
        edge: TrimEdge,
        delta_ticks: i64,
    },
    MoveClip {
        clip_id: ClipId,
        target_track_id: TrackId,
        target_start_tick: Tick,
    },
    ShuffleReorder {
        track_id: TrackId,
        clip_id: ClipId,
        target_index: usize,
    },
    ShuffleCompactTrack {
        track_id: TrackId,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClipDelta {
    pub clip_id: ClipId,
    pub before: Option<TimelineClip>,
    pub after: Option<TimelineClip>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MarkerDelta {
    pub marker_id: MarkerId,
    pub before: Option<TimelineMarker>,
    pub after: Option<TimelineMarker>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AutomationDelta {
    pub point_id: AutomationPointId,
    pub before: Option<AutomationPoint>,
    pub after: Option<AutomationPoint>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UndoDelta {
    pub operation_label: String,
    pub mode: TimelineEditMode,
    pub shift_ticks: i64,
    pub affected_tracks: BTreeSet<TrackId>,
    pub clip_deltas: Vec<ClipDelta>,
    pub marker_deltas: Vec<MarkerDelta>,
    pub automation_deltas: Vec<AutomationDelta>,
}

impl UndoDelta {
    pub fn is_empty(&self) -> bool {
        self.clip_deltas.is_empty()
            && self.marker_deltas.is_empty()
            && self.automation_deltas.is_empty()
    }

    pub fn touched_clip_count(&self) -> usize {
        self.clip_deltas.len()
    }

    pub fn touched_marker_count(&self) -> usize {
        self.marker_deltas.len()
    }

    pub fn touched_automation_count(&self) -> usize {
        self.automation_deltas.len()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RippleShuffleError {
    TrackAlreadyExists(TrackId),
    TrackNotFound(TrackId),
    ClipAlreadyExists(ClipId),
    ClipNotFound(ClipId),
    ClipNotOnTrack {
        clip_id: ClipId,
        track_id: TrackId,
    },
    MarkerAlreadyExists(MarkerId),
    AutomationPointAlreadyExists(AutomationPointId),
    InvalidClipDuration(ClipId),
    InvalidTimeRange {
        start_tick: Tick,
        end_tick: Tick,
    },
    NegativeTimeOffset {
        entity: String,
        base_tick: Tick,
        delta_ticks: i64,
    },
    TickOverflow {
        entity: String,
    },
    TrackLocked(TrackId),
    ClipLocked(ClipId),
    MarkerLocked(MarkerId),
    AutomationPointLocked(AutomationPointId),
    ClipOverlapConflict {
        track_id: TrackId,
        first_clip: ClipId,
        second_clip: ClipId,
    },
    ShuffleIndexOutOfBounds {
        track_id: TrackId,
        requested: usize,
        len: usize,
    },
    TrimDurationUnderflow {
        clip_id: ClipId,
        current_duration: Tick,
        delta_ticks: i64,
    },
    TrimSourceOffsetUnderflow {
        clip_id: ClipId,
        current_offset: Tick,
        delta_ticks: i64,
    },
    UndoRedoEmpty(String),
}

impl fmt::Display for RippleShuffleError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TrackAlreadyExists(id) => write!(f, "轨道已存在：轨道编号 {}", id.0),
            Self::TrackNotFound(id) => write!(f, "未找到指定轨道：轨道编号 {}", id.0),
            Self::ClipAlreadyExists(id) => write!(f, "片段已存在：片段编号 {}", id.0),
            Self::ClipNotFound(id) => write!(f, "未找到指定片段：片段编号 {}", id.0),
            Self::ClipNotOnTrack { clip_id, track_id } => {
                write!(
                    f,
                    "片段不属于目标轨道：片段编号 {} 不在轨道编号 {} 上",
                    clip_id.0, track_id.0
                )
            }
            Self::MarkerAlreadyExists(id) => write!(f, "时间轴标记已存在：标记编号 {}", id.0),
            Self::AutomationPointAlreadyExists(id) => {
                write!(f, "自动化断点已存在：断点编号 {}", id.0)
            }
            Self::InvalidClipDuration(id) => {
                write!(f, "片段时长无效（必须大于零）：片段编号 {}", id.0)
            }
            Self::InvalidTimeRange {
                start_tick,
                end_tick,
            } => write!(
                f,
                "非法时间区间：起始时刻 {} 必须严格小于结束时刻 {}",
                start_tick, end_tick
            ),
            Self::NegativeTimeOffset {
                entity,
                base_tick,
                delta_ticks,
            } => write!(
                f,
                "时间偏移越界（禁止负时间）：{} 基准时刻 {} 叠加偏移 {} 小于零",
                entity, base_tick, delta_ticks
            ),
            Self::TickOverflow { entity } => write!(f, "时间刻度算术溢出：{}", entity),
            Self::TrackLocked(id) => write!(f, "轨道已锁定，禁止编辑或波纹推动：轨道编号 {}", id.0),
            Self::ClipLocked(id) => write!(f, "片段已锁定，禁止编辑或波纹推动：片段编号 {}", id.0),
            Self::MarkerLocked(id) => {
                write!(f, "时间轴标记已锁定，禁止跟随波纹偏移：标记编号 {}", id.0)
            }
            Self::AutomationPointLocked(id) => {
                write!(f, "自动化断点已锁定，禁止跟随波纹偏移：断点编号 {}", id.0)
            }
            Self::ClipOverlapConflict {
                track_id,
                first_clip,
                second_clip,
            } => write!(
                f,
                "片段时间重叠冲突：轨道 {} 上片段 {} 与片段 {} 发生重叠",
                track_id.0, first_clip.0, second_clip.0
            ),
            Self::ShuffleIndexOutOfBounds {
                track_id,
                requested,
                len,
            } => write!(
                f,
                "紧排重序目标索引越界：轨道 {} 请求索引 {}，当前仅含 {} 个片段",
                track_id.0, requested, len
            ),
            Self::TrimDurationUnderflow {
                clip_id,
                current_duration,
                delta_ticks,
            } => write!(
                f,
                "裁剪后片段时长不足：片段 {} 当前时长 {} 无法应用裁剪增量 {}",
                clip_id.0, current_duration, delta_ticks
            ),
            Self::TrimSourceOffsetUnderflow {
                clip_id,
                current_offset,
                delta_ticks,
            } => write!(
                f,
                "裁剪头部导致素材偏移为负：片段 {} 当前素材偏移 {} 无法应用偏移 {}",
                clip_id.0, current_offset, delta_ticks
            ),
            Self::UndoRedoEmpty(reason) => write!(f, "撤销或重做历史为空：{}", reason),
        }
    }
}

impl Error for RippleShuffleError {}

#[derive(Clone, Debug, PartialEq, Eq)]
struct WorkingState {
    clips: BTreeMap<ClipId, TimelineClip>,
    markers: BTreeMap<MarkerId, TimelineMarker>,
    automation_points: BTreeMap<AutomationPointId, AutomationPoint>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TimelineRippleShuffleEngine {
    config: EditConfig,
    tracks: BTreeMap<TrackId, TimelineTrack>,
    clips: BTreeMap<ClipId, TimelineClip>,
    markers: BTreeMap<MarkerId, TimelineMarker>,
    automation_points: BTreeMap<AutomationPointId, AutomationPoint>,
    undo_stack: Vec<UndoDelta>,
    redo_stack: Vec<UndoDelta>,
}

impl TimelineRippleShuffleEngine {
    pub fn new(config: EditConfig) -> Self {
        Self {
            config,
            tracks: BTreeMap::new(),
            clips: BTreeMap::new(),
            markers: BTreeMap::new(),
            automation_points: BTreeMap::new(),
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
        }
    }

    pub fn config(&self) -> &EditConfig {
        &self.config
    }

    pub fn set_config(&mut self, config: EditConfig) {
        self.config = config;
    }

    pub fn add_track(&mut self, track: TimelineTrack) -> Result<(), RippleShuffleError> {
        if self.tracks.contains_key(&track.id) {
            return Err(RippleShuffleError::TrackAlreadyExists(track.id));
        }
        self.tracks.insert(track.id, track);
        Ok(())
    }

    pub fn track(&self, track_id: TrackId) -> Option<&TimelineTrack> {
        self.tracks.get(&track_id)
    }

    pub fn set_track_locked(
        &mut self,
        track_id: TrackId,
        locked: bool,
    ) -> Result<(), RippleShuffleError> {
        let track = self
            .tracks
            .get_mut(&track_id)
            .ok_or(RippleShuffleError::TrackNotFound(track_id))?;
        track.locked = locked;
        Ok(())
    }

    pub fn set_track_group(
        &mut self,
        track_id: TrackId,
        group_id: Option<GroupId>,
    ) -> Result<(), RippleShuffleError> {
        let track = self
            .tracks
            .get_mut(&track_id)
            .ok_or(RippleShuffleError::TrackNotFound(track_id))?;
        track.group_id = group_id;
        Ok(())
    }

    pub fn add_clip_raw(&mut self, clip: TimelineClip) -> Result<(), RippleShuffleError> {
        if !self.tracks.contains_key(&clip.track_id) {
            return Err(RippleShuffleError::TrackNotFound(clip.track_id));
        }
        if self.clips.contains_key(&clip.id) {
            return Err(RippleShuffleError::ClipAlreadyExists(clip.id));
        }
        if clip.duration_ticks == 0 {
            return Err(RippleShuffleError::InvalidClipDuration(clip.id));
        }
        let _ = clip.end_tick()?;
        let track_id = clip.track_id;
        let mut next_clips = self.clips.clone();
        next_clips.insert(clip.id, clip);
        if !self.config.allow_overlap_in_normal || self.config.mode == TimelineEditMode::Shuffle {
            check_track_no_overlap(&next_clips, track_id)?;
        }
        self.clips = next_clips;
        Ok(())
    }

    pub fn set_clip_locked(
        &mut self,
        clip_id: ClipId,
        locked: bool,
    ) -> Result<(), RippleShuffleError> {
        let clip = self
            .clips
            .get_mut(&clip_id)
            .ok_or(RippleShuffleError::ClipNotFound(clip_id))?;
        clip.locked = locked;
        Ok(())
    }

    pub fn clip(&self, clip_id: ClipId) -> Option<&TimelineClip> {
        self.clips.get(&clip_id)
    }

    pub fn clips_on_track(&self, track_id: TrackId) -> Vec<TimelineClip> {
        sorted_clips_on_track(&self.clips, track_id)
    }

    pub fn add_marker(&mut self, marker: TimelineMarker) -> Result<(), RippleShuffleError> {
        if self.markers.contains_key(&marker.id) {
            return Err(RippleShuffleError::MarkerAlreadyExists(marker.id));
        }
        self.markers.insert(marker.id, marker);
        Ok(())
    }

    pub fn marker(&self, marker_id: MarkerId) -> Option<&TimelineMarker> {
        self.markers.get(&marker_id)
    }

    pub fn markers(&self) -> Vec<TimelineMarker> {
        let mut list: Vec<TimelineMarker> = self.markers.values().cloned().collect();
        list.sort_by_key(|m| (m.position_tick, m.id));
        list
    }

    pub fn add_automation_point(
        &mut self,
        point: AutomationPoint,
    ) -> Result<(), RippleShuffleError> {
        if !self.tracks.contains_key(&point.track_id) {
            return Err(RippleShuffleError::TrackNotFound(point.track_id));
        }
        if self.automation_points.contains_key(&point.id) {
            return Err(RippleShuffleError::AutomationPointAlreadyExists(point.id));
        }
        self.automation_points.insert(point.id, point);
        Ok(())
    }

    pub fn automation_point(&self, point_id: AutomationPointId) -> Option<&AutomationPoint> {
        self.automation_points.get(&point_id)
    }

    pub fn automation_points_on_track(&self, track_id: TrackId) -> Vec<AutomationPoint> {
        let mut list: Vec<AutomationPoint> = self
            .automation_points
            .values()
            .filter(|p| p.track_id == track_id)
            .cloned()
            .collect();
        list.sort_by_key(|p| (p.position_tick, p.lane_id, p.id));
        list
    }

    pub fn undo_depth(&self) -> usize {
        self.undo_stack.len()
    }

    pub fn redo_depth(&self) -> usize {
        self.redo_stack.len()
    }

    pub fn validate_invariants(&self) -> Result<(), RippleShuffleError> {
        for clip in self.clips.values() {
            if clip.duration_ticks == 0 {
                return Err(RippleShuffleError::InvalidClipDuration(clip.id));
            }
            if !self.tracks.contains_key(&clip.track_id) {
                return Err(RippleShuffleError::TrackNotFound(clip.track_id));
            }
            let _ = clip.end_tick()?;
        }
        let enforce_no_overlap =
            !self.config.allow_overlap_in_normal || self.config.mode == TimelineEditMode::Shuffle;
        if enforce_no_overlap {
            for track_id in self.tracks.keys().copied() {
                check_track_no_overlap(&self.clips, track_id)?;
            }
        }
        Ok(())
    }

    pub fn is_track_shuffle_contiguous(
        &self,
        track_id: TrackId,
    ) -> Result<bool, RippleShuffleError> {
        if !self.tracks.contains_key(&track_id) {
            return Err(RippleShuffleError::TrackNotFound(track_id));
        }
        let clips = sorted_clips_on_track(&self.clips, track_id);
        let mut cursor = self.config.shuffle_start_tick;
        for clip in clips {
            if clip.start_tick != cursor {
                return Ok(false);
            }
            cursor = clip.end_tick()?;
        }
        Ok(true)
    }

    pub fn apply_edit(&mut self, op: TimelineEditOp) -> Result<UndoDelta, RippleShuffleError> {
        let mut work = WorkingState {
            clips: self.clips.clone(),
            markers: self.markers.clone(),
            automation_points: self.automation_points.clone(),
        };
        let (label, shift_ticks, affected_tracks) = match op {
            TimelineEditOp::InsertClip { clip } => self.exec_insert_clip(&mut work, clip)?,
            TimelineEditOp::DeleteClip { clip_id } => self.exec_delete_clip(&mut work, clip_id)?,
            TimelineEditOp::CutRange {
                track_id,
                start_tick,
                end_tick,
            } => self.exec_cut_range(&mut work, track_id, start_tick, end_tick)?,
            TimelineEditOp::TrimClip {
                clip_id,
                edge,
                delta_ticks,
            } => self.exec_trim_clip(&mut work, clip_id, edge, delta_ticks)?,
            TimelineEditOp::MoveClip {
                clip_id,
                target_track_id,
                target_start_tick,
            } => self.exec_move_clip(&mut work, clip_id, target_track_id, target_start_tick)?,
            TimelineEditOp::ShuffleReorder {
                track_id,
                clip_id,
                target_index,
            } => self.exec_shuffle_reorder(&mut work, track_id, clip_id, target_index)?,
            TimelineEditOp::ShuffleCompactTrack { track_id } => {
                self.exec_shuffle_compact(&mut work, track_id)?
            }
        };

        let delta = build_undo_delta(
            label,
            self.config.mode,
            shift_ticks,
            affected_tracks,
            &self.clips,
            &work.clips,
            &self.markers,
            &work.markers,
            &self.automation_points,
            &work.automation_points,
        );

        self.clips = work.clips;
        self.markers = work.markers;
        self.automation_points = work.automation_points;
        self.undo_stack.push(delta.clone());
        self.redo_stack.clear();
        Ok(delta)
    }

    pub fn undo(&mut self) -> Result<UndoDelta, RippleShuffleError> {
        let delta = self
            .undo_stack
            .pop()
            .ok_or_else(|| RippleShuffleError::UndoRedoEmpty("当前没有可撤销的编辑步骤".into()))?;
        apply_delta_direction(
            &delta,
            false,
            &mut self.clips,
            &mut self.markers,
            &mut self.automation_points,
        );
        self.redo_stack.push(delta.clone());
        Ok(delta)
    }

    pub fn redo(&mut self) -> Result<UndoDelta, RippleShuffleError> {
        let delta = self
            .redo_stack
            .pop()
            .ok_or_else(|| RippleShuffleError::UndoRedoEmpty("当前没有可重做的编辑步骤".into()))?;
        apply_delta_direction(
            &delta,
            true,
            &mut self.clips,
            &mut self.markers,
            &mut self.automation_points,
        );
        self.undo_stack.push(delta.clone());
        Ok(delta)
    }

    fn require_track(&self, track_id: TrackId) -> Result<&TimelineTrack, RippleShuffleError> {
        self.tracks
            .get(&track_id)
            .ok_or(RippleShuffleError::TrackNotFound(track_id))
    }

    fn require_unlocked_track(
        &self,
        track_id: TrackId,
    ) -> Result<&TimelineTrack, RippleShuffleError> {
        let track = self.require_track(track_id)?;
        if track.locked {
            return Err(RippleShuffleError::TrackLocked(track_id));
        }
        Ok(track)
    }

    fn resolve_ripple_tracks(&self, primary_track: TrackId) -> BTreeSet<TrackId> {
        let mut set = BTreeSet::new();
        match self.config.mode {
            TimelineEditMode::Normal => {}
            TimelineEditMode::RippleSingleTrack | TimelineEditMode::Shuffle => {
                set.insert(primary_track);
            }
            TimelineEditMode::RippleTrackGroup => {
                if let Some(track) = self.tracks.get(&primary_track) {
                    if let Some(group_id) = track.group_id {
                        for item in self.tracks.values() {
                            if item.group_id == Some(group_id) {
                                set.insert(item.id);
                            }
                        }
                    } else {
                        set.insert(primary_track);
                    }
                }
            }
            TimelineEditMode::RippleAllTracks => {
                for id in self.tracks.keys().copied() {
                    set.insert(id);
                }
            }
        }
        set
    }

    fn should_follow_markers(&self) -> bool {
        match self.config.marker_follow {
            MarkerFollowPolicy::Pinned => false,
            MarkerFollowPolicy::FollowAllTracksOnly => {
                self.config.mode == TimelineEditMode::RippleAllTracks
            }
            MarkerFollowPolicy::FollowAlways => self.config.mode != TimelineEditMode::Normal,
        }
    }

    fn propagate_ripple(
        &self,
        work: &mut WorkingState,
        anchor_tick: Tick,
        shift_ticks: i64,
        ripple_tracks: &BTreeSet<TrackId>,
        exclude_clip: Option<ClipId>,
        shift_clips: bool,
    ) -> Result<(), RippleShuffleError> {
        if shift_ticks == 0 {
            return Ok(());
        }

        if shift_clips {
            let clip_ids: Vec<ClipId> = work.clips.keys().copied().collect();
            for clip_id in clip_ids {
                if exclude_clip == Some(clip_id) {
                    continue;
                }
                let clip_snapshot = match work.clips.get(&clip_id) {
                    Some(c) => c.clone(),
                    None => continue,
                };
                if !ripple_tracks.contains(&clip_snapshot.track_id) {
                    continue;
                }
                if clip_snapshot.start_tick < anchor_tick {
                    continue;
                }
                let track_locked = matches!(
                    self.tracks.get(&clip_snapshot.track_id),
                    Some(t) if t.locked
                );
                if track_locked {
                    match self.config.lock_policy {
                        LockConflictPolicy::Reject => {
                            return Err(RippleShuffleError::TrackLocked(clip_snapshot.track_id));
                        }
                        LockConflictPolicy::SkipLocked => continue,
                    }
                }
                if clip_snapshot.locked {
                    match self.config.lock_policy {
                        LockConflictPolicy::Reject => {
                            return Err(RippleShuffleError::ClipLocked(clip_snapshot.id));
                        }
                        LockConflictPolicy::SkipLocked => continue,
                    }
                }
                let new_start = apply_shift_tick(
                    clip_snapshot.start_tick,
                    shift_ticks,
                    &format!("片段 {}", clip_snapshot.id.0),
                )?;
                let mut updated = clip_snapshot;
                updated.start_tick = new_start;
                let _ = updated.end_tick()?;
                work.clips.insert(clip_id, updated);
            }
        }

        if self.config.automation_follow == AutomationFollowPolicy::FollowWithClipScope {
            let point_ids: Vec<AutomationPointId> =
                work.automation_points.keys().copied().collect();
            for point_id in point_ids {
                let point_snapshot = match work.automation_points.get(&point_id) {
                    Some(p) => p.clone(),
                    None => continue,
                };
                if !ripple_tracks.contains(&point_snapshot.track_id) {
                    continue;
                }
                if point_snapshot.position_tick < anchor_tick {
                    continue;
                }
                let track_locked = matches!(
                    self.tracks.get(&point_snapshot.track_id),
                    Some(t) if t.locked
                );
                if track_locked {
                    match self.config.lock_policy {
                        LockConflictPolicy::Reject => {
                            return Err(RippleShuffleError::TrackLocked(point_snapshot.track_id));
                        }
                        LockConflictPolicy::SkipLocked => continue,
                    }
                }
                if point_snapshot.locked {
                    match self.config.lock_policy {
                        LockConflictPolicy::Reject => {
                            return Err(RippleShuffleError::AutomationPointLocked(
                                point_snapshot.id,
                            ));
                        }
                        LockConflictPolicy::SkipLocked => continue,
                    }
                }
                let new_pos = apply_shift_tick(
                    point_snapshot.position_tick,
                    shift_ticks,
                    &format!("自动化断点 {}", point_snapshot.id.0),
                )?;
                let mut updated = point_snapshot;
                updated.position_tick = new_pos;
                work.automation_points.insert(point_id, updated);
            }
        }

        if self.should_follow_markers() {
            let marker_ids: Vec<MarkerId> = work.markers.keys().copied().collect();
            for marker_id in marker_ids {
                let marker_snapshot = match work.markers.get(&marker_id) {
                    Some(m) => m.clone(),
                    None => continue,
                };
                if marker_snapshot.position_tick < anchor_tick {
                    continue;
                }
                if marker_snapshot.locked {
                    match self.config.lock_policy {
                        LockConflictPolicy::Reject => {
                            return Err(RippleShuffleError::MarkerLocked(marker_snapshot.id));
                        }
                        LockConflictPolicy::SkipLocked => continue,
                    }
                }
                let new_pos = apply_shift_tick(
                    marker_snapshot.position_tick,
                    shift_ticks,
                    &format!("时间轴标记 {}", marker_snapshot.id.0),
                )?;
                let mut updated = marker_snapshot;
                updated.position_tick = new_pos;
                work.markers.insert(marker_id, updated);
            }
        }

        Ok(())
    }

    fn remove_automation_in_range(
        &self,
        work: &mut WorkingState,
        tracks: &BTreeSet<TrackId>,
        start_tick: Tick,
        end_tick: Tick,
    ) -> Result<(), RippleShuffleError> {
        if self.config.automation_follow != AutomationFollowPolicy::FollowWithClipScope {
            return Ok(());
        }
        let point_ids: Vec<AutomationPointId> = work.automation_points.keys().copied().collect();
        for point_id in point_ids {
            let point = match work.automation_points.get(&point_id) {
                Some(p) => p.clone(),
                None => continue,
            };
            if !tracks.contains(&point.track_id) {
                continue;
            }
            if point.position_tick >= start_tick && point.position_tick < end_tick {
                let track_locked = matches!(
                    self.tracks.get(&point.track_id),
                    Some(t) if t.locked
                );
                if track_locked {
                    match self.config.lock_policy {
                        LockConflictPolicy::Reject => {
                            return Err(RippleShuffleError::TrackLocked(point.track_id));
                        }
                        LockConflictPolicy::SkipLocked => continue,
                    }
                }
                if point.locked {
                    match self.config.lock_policy {
                        LockConflictPolicy::Reject => {
                            return Err(RippleShuffleError::AutomationPointLocked(point.id));
                        }
                        LockConflictPolicy::SkipLocked => continue,
                    }
                }
                work.automation_points.remove(&point_id);
            }
        }
        Ok(())
    }

    fn pack_shuffle_track(
        &self,
        work: &mut WorkingState,
        track_id: TrackId,
        explicit_order: Option<&[ClipId]>,
    ) -> Result<(), RippleShuffleError> {
        self.require_unlocked_track(track_id)?;
        let ordered_clips: Vec<TimelineClip> = match explicit_order {
            Some(ids) => {
                let mut list = Vec::with_capacity(ids.len());
                for id in ids {
                    let clip = work
                        .clips
                        .get(id)
                        .ok_or(RippleShuffleError::ClipNotFound(*id))?
                        .clone();
                    if clip.track_id != track_id {
                        return Err(RippleShuffleError::ClipNotOnTrack {
                            clip_id: *id,
                            track_id,
                        });
                    }
                    list.push(clip);
                }
                list
            }
            None => sorted_clips_on_track(&work.clips, track_id),
        };

        let mut cursor = self.config.shuffle_start_tick;
        for mut clip in ordered_clips {
            if clip.start_tick != cursor && clip.locked {
                match self.config.lock_policy {
                    LockConflictPolicy::Reject => {
                        return Err(RippleShuffleError::ClipLocked(clip.id));
                    }
                    LockConflictPolicy::SkipLocked => {
                        if clip.start_tick < cursor {
                            return Err(RippleShuffleError::ClipOverlapConflict {
                                track_id,
                                first_clip: clip.id,
                                second_clip: clip.id,
                            });
                        }
                        cursor = clip.end_tick()?;
                        continue;
                    }
                }
            }
            clip.start_tick = cursor;
            cursor = clip.end_tick()?;
            work.clips.insert(clip.id, clip);
        }
        check_track_no_overlap(&work.clips, track_id)?;
        Ok(())
    }

    fn exec_insert_clip(
        &self,
        work: &mut WorkingState,
        clip: TimelineClip,
    ) -> Result<(String, i64, BTreeSet<TrackId>), RippleShuffleError> {
        self.require_unlocked_track(clip.track_id)?;
        if work.clips.contains_key(&clip.id) {
            return Err(RippleShuffleError::ClipAlreadyExists(clip.id));
        }
        if clip.duration_ticks == 0 {
            return Err(RippleShuffleError::InvalidClipDuration(clip.id));
        }
        let _ = clip.end_tick()?;
        let track_id = clip.track_id;
        let shift = to_i64_positive(clip.duration_ticks, &format!("片段 {}", clip.id.0))?;
        let mut affected = self.resolve_ripple_tracks(track_id);
        affected.insert(track_id);

        match self.config.mode {
            TimelineEditMode::Normal => {
                work.clips.insert(clip.id, clip);
                if !self.config.allow_overlap_in_normal {
                    check_track_no_overlap(&work.clips, track_id)?;
                }
                Ok(("普通模式插入片段".into(), 0, affected))
            }
            TimelineEditMode::RippleSingleTrack
            | TimelineEditMode::RippleTrackGroup
            | TimelineEditMode::RippleAllTracks => {
                self.propagate_ripple(work, clip.start_tick, shift, &affected, None, true)?;
                work.clips.insert(clip.id, clip);
                for tid in &affected {
                    check_track_no_overlap(&work.clips, *tid)?;
                }
                Ok(("波纹模式插入片段".into(), shift, affected))
            }
            TimelineEditMode::Shuffle => {
                let anchor = clip.start_tick;
                work.clips.insert(clip.id, clip);
                self.pack_shuffle_track(work, track_id, None)?;
                self.propagate_ripple(work, anchor, shift, &affected, None, false)?;
                Ok(("紧排模式插入片段".into(), shift, affected))
            }
        }
    }

    fn exec_delete_clip(
        &self,
        work: &mut WorkingState,
        clip_id: ClipId,
    ) -> Result<(String, i64, BTreeSet<TrackId>), RippleShuffleError> {
        let clip = work
            .clips
            .get(&clip_id)
            .ok_or(RippleShuffleError::ClipNotFound(clip_id))?
            .clone();
        self.require_unlocked_track(clip.track_id)?;
        if clip.locked {
            return Err(RippleShuffleError::ClipLocked(clip.id));
        }
        let clip_end = clip.end_tick()?;
        let shift = negate_tick(clip.duration_ticks, &format!("片段 {}", clip.id.0))?;
        let mut affected = self.resolve_ripple_tracks(clip.track_id);
        affected.insert(clip.track_id);

        work.clips.remove(&clip_id);

        match self.config.mode {
            TimelineEditMode::Normal => Ok(("普通模式删除片段".into(), 0, affected)),
            TimelineEditMode::RippleSingleTrack
            | TimelineEditMode::RippleTrackGroup
            | TimelineEditMode::RippleAllTracks => {
                let mut single_track = BTreeSet::new();
                single_track.insert(clip.track_id);
                self.remove_automation_in_range(work, &single_track, clip.start_tick, clip_end)?;
                self.propagate_ripple(work, clip_end, shift, &affected, None, true)?;
                for tid in &affected {
                    check_track_no_overlap(&work.clips, *tid)?;
                }
                Ok(("波纹模式删除片段".into(), shift, affected))
            }
            TimelineEditMode::Shuffle => {
                let mut single_track = BTreeSet::new();
                single_track.insert(clip.track_id);
                self.remove_automation_in_range(work, &single_track, clip.start_tick, clip_end)?;
                self.pack_shuffle_track(work, clip.track_id, None)?;
                self.propagate_ripple(work, clip_end, shift, &affected, None, false)?;
                Ok(("紧排模式删除片段".into(), shift, affected))
            }
        }
    }

    fn exec_cut_range(
        &self,
        work: &mut WorkingState,
        track_id: TrackId,
        start_tick: Tick,
        end_tick: Tick,
    ) -> Result<(String, i64, BTreeSet<TrackId>), RippleShuffleError> {
        if start_tick >= end_tick {
            return Err(RippleShuffleError::InvalidTimeRange {
                start_tick,
                end_tick,
            });
        }
        self.require_unlocked_track(track_id)?;
        let cut_len = end_tick - start_tick;
        let shift = negate_tick(cut_len, "剪切区间")?;
        let mut affected = self.resolve_ripple_tracks(track_id);
        affected.insert(track_id);

        let cut_tracks: BTreeSet<TrackId> = match self.config.mode {
            TimelineEditMode::Normal | TimelineEditMode::Shuffle => {
                let mut s = BTreeSet::new();
                s.insert(track_id);
                s
            }
            TimelineEditMode::RippleSingleTrack
            | TimelineEditMode::RippleTrackGroup
            | TimelineEditMode::RippleAllTracks => affected.clone(),
        };

        let clip_ids: Vec<ClipId> = work.clips.keys().copied().collect();
        for clip_id in clip_ids {
            let clip = match work.clips.get(&clip_id) {
                Some(c) => c.clone(),
                None => continue,
            };
            if !cut_tracks.contains(&clip.track_id) {
                continue;
            }
            let clip_end = clip.end_tick()?;
            if clip_end <= start_tick || clip.start_tick >= end_tick {
                continue;
            }
            let track_locked = matches!(
                self.tracks.get(&clip.track_id),
                Some(t) if t.locked
            );
            if track_locked {
                match self.config.lock_policy {
                    LockConflictPolicy::Reject => {
                        return Err(RippleShuffleError::TrackLocked(clip.track_id));
                    }
                    LockConflictPolicy::SkipLocked => continue,
                }
            }
            if clip.locked {
                match self.config.lock_policy {
                    LockConflictPolicy::Reject => {
                        return Err(RippleShuffleError::ClipLocked(clip.id));
                    }
                    LockConflictPolicy::SkipLocked => continue,
                }
            }
            if clip.start_tick >= start_tick && clip_end <= end_tick {
                work.clips.remove(&clip_id);
            } else if clip.start_tick < start_tick && clip_end <= end_tick {
                let mut updated = clip;
                updated.duration_ticks = start_tick - updated.start_tick;
                work.clips.insert(clip_id, updated);
            } else if clip.start_tick >= start_tick && clip_end > end_tick {
                let trimmed = end_tick - clip.start_tick;
                let mut updated = clip;
                updated.start_tick = end_tick;
                updated.duration_ticks -= trimmed;
                updated.source_offset_ticks = updated
                    .source_offset_ticks
                    .checked_add(trimmed)
                    .ok_or_else(|| RippleShuffleError::TickOverflow {
                        entity: format!("片段 {} 素材偏移", clip_id.0),
                    })?;
                work.clips.insert(clip_id, updated);
            } else {
                let mut updated = clip;
                updated.duration_ticks -= cut_len;
                work.clips.insert(clip_id, updated);
            }
        }

        self.remove_automation_in_range(work, &cut_tracks, start_tick, end_tick)?;

        match self.config.mode {
            TimelineEditMode::Normal => Ok(("普通模式剪切区间".into(), 0, affected)),
            TimelineEditMode::RippleSingleTrack
            | TimelineEditMode::RippleTrackGroup
            | TimelineEditMode::RippleAllTracks => {
                self.propagate_ripple(work, end_tick, shift, &affected, None, true)?;
                for tid in &affected {
                    check_track_no_overlap(&work.clips, *tid)?;
                }
                Ok(("波纹模式剪切区间".into(), shift, affected))
            }
            TimelineEditMode::Shuffle => {
                self.pack_shuffle_track(work, track_id, None)?;
                self.propagate_ripple(work, end_tick, shift, &affected, None, false)?;
                Ok(("紧排模式剪切区间".into(), shift, affected))
            }
        }
    }

    fn exec_trim_clip(
        &self,
        work: &mut WorkingState,
        clip_id: ClipId,
        edge: TrimEdge,
        delta_ticks: i64,
    ) -> Result<(String, i64, BTreeSet<TrackId>), RippleShuffleError> {
        let clip = work
            .clips
            .get(&clip_id)
            .ok_or(RippleShuffleError::ClipNotFound(clip_id))?
            .clone();
        self.require_unlocked_track(clip.track_id)?;
        if clip.locked {
            return Err(RippleShuffleError::ClipLocked(clip.id));
        }
        let mut affected = self.resolve_ripple_tracks(clip.track_id);
        affected.insert(clip.track_id);
        if delta_ticks == 0 {
            return Ok(("裁剪片段（无位移）".into(), 0, affected));
        }

        let old_end = clip.end_tick()?;
        match edge {
            TrimEdge::Tail => {
                let new_duration = apply_duration_delta(clip.id, clip.duration_ticks, delta_ticks)?;
                let mut updated = clip.clone();
                updated.duration_ticks = new_duration;
                let _ = updated.end_tick()?;
                work.clips.insert(clip_id, updated);

                match self.config.mode {
                    TimelineEditMode::Normal => {
                        if !self.config.allow_overlap_in_normal {
                            check_track_no_overlap(&work.clips, clip.track_id)?;
                        }
                        Ok(("普通模式裁剪片段尾部".into(), 0, affected))
                    }
                    TimelineEditMode::RippleSingleTrack
                    | TimelineEditMode::RippleTrackGroup
                    | TimelineEditMode::RippleAllTracks => {
                        self.propagate_ripple(
                            work,
                            old_end,
                            delta_ticks,
                            &affected,
                            Some(clip_id),
                            true,
                        )?;
                        for tid in &affected {
                            check_track_no_overlap(&work.clips, *tid)?;
                        }
                        Ok(("波纹模式裁剪片段尾部".into(), delta_ticks, affected))
                    }
                    TimelineEditMode::Shuffle => {
                        self.pack_shuffle_track(work, clip.track_id, None)?;
                        self.propagate_ripple(
                            work,
                            old_end,
                            delta_ticks,
                            &affected,
                            Some(clip_id),
                            false,
                        )?;
                        Ok(("紧排模式裁剪片段尾部".into(), delta_ticks, affected))
                    }
                }
            }
            TrimEdge::Head => {
                let duration_change =
                    delta_ticks
                        .checked_neg()
                        .ok_or_else(|| RippleShuffleError::TickOverflow {
                            entity: format!("片段 {} 头部裁剪增量", clip.id.0),
                        })?;
                let new_duration =
                    apply_duration_delta(clip.id, clip.duration_ticks, duration_change)?;
                let new_source_offset =
                    apply_source_offset_delta(clip.id, clip.source_offset_ticks, delta_ticks)?;

                match self.config.mode {
                    TimelineEditMode::Normal => {
                        let new_start = apply_shift_tick(
                            clip.start_tick,
                            delta_ticks,
                            &format!("片段 {} 头部", clip.id.0),
                        )?;
                        let mut updated = clip.clone();
                        updated.start_tick = new_start;
                        updated.duration_ticks = new_duration;
                        updated.source_offset_ticks = new_source_offset;
                        let _ = updated.end_tick()?;
                        work.clips.insert(clip_id, updated);
                        if !self.config.allow_overlap_in_normal {
                            check_track_no_overlap(&work.clips, clip.track_id)?;
                        }
                        Ok(("普通模式裁剪片段头部".into(), 0, affected))
                    }
                    TimelineEditMode::RippleSingleTrack
                    | TimelineEditMode::RippleTrackGroup
                    | TimelineEditMode::RippleAllTracks => {
                        let mut updated = clip.clone();
                        updated.duration_ticks = new_duration;
                        updated.source_offset_ticks = new_source_offset;
                        let _ = updated.end_tick()?;
                        work.clips.insert(clip_id, updated);
                        self.propagate_ripple(
                            work,
                            old_end,
                            duration_change,
                            &affected,
                            Some(clip_id),
                            true,
                        )?;
                        for tid in &affected {
                            check_track_no_overlap(&work.clips, *tid)?;
                        }
                        Ok(("波纹模式裁剪片段头部".into(), duration_change, affected))
                    }
                    TimelineEditMode::Shuffle => {
                        let mut updated = clip.clone();
                        updated.duration_ticks = new_duration;
                        updated.source_offset_ticks = new_source_offset;
                        let _ = updated.end_tick()?;
                        work.clips.insert(clip_id, updated);
                        self.pack_shuffle_track(work, clip.track_id, None)?;
                        self.propagate_ripple(
                            work,
                            old_end,
                            duration_change,
                            &affected,
                            Some(clip_id),
                            false,
                        )?;
                        Ok(("紧排模式裁剪片段头部".into(), duration_change, affected))
                    }
                }
            }
        }
    }

    fn exec_move_clip(
        &self,
        work: &mut WorkingState,
        clip_id: ClipId,
        target_track_id: TrackId,
        target_start_tick: Tick,
    ) -> Result<(String, i64, BTreeSet<TrackId>), RippleShuffleError> {
        let clip = work
            .clips
            .get(&clip_id)
            .ok_or(RippleShuffleError::ClipNotFound(clip_id))?
            .clone();
        self.require_unlocked_track(clip.track_id)?;
        self.require_unlocked_track(target_track_id)?;
        if clip.locked {
            return Err(RippleShuffleError::ClipLocked(clip.id));
        }

        let old_track_id = clip.track_id;
        let old_start = clip.start_tick;
        let old_end = clip.end_tick()?;
        let mut affected = self.resolve_ripple_tracks(old_track_id);
        affected.extend(self.resolve_ripple_tracks(target_track_id));
        affected.insert(old_track_id);
        affected.insert(target_track_id);

        match self.config.mode {
            TimelineEditMode::Normal => {
                let mut updated = clip;
                updated.track_id = target_track_id;
                updated.start_tick = target_start_tick;
                let _ = updated.end_tick()?;
                work.clips.insert(clip_id, updated);
                if !self.config.allow_overlap_in_normal {
                    check_track_no_overlap(&work.clips, target_track_id)?;
                }
                Ok(("普通模式移动片段".into(), 0, affected))
            }
            TimelineEditMode::RippleSingleTrack
            | TimelineEditMode::RippleTrackGroup
            | TimelineEditMode::RippleAllTracks => {
                if old_track_id == target_track_id {
                    let delta =
                        diff_ticks(old_start, target_start_tick, &format!("片段 {}", clip_id.0))?;
                    let mut updated = clip;
                    updated.start_tick = target_start_tick;
                    let _ = updated.end_tick()?;
                    work.clips.insert(clip_id, updated);
                    let ripple_set = self.resolve_ripple_tracks(old_track_id);
                    self.propagate_ripple(work, old_end, delta, &ripple_set, Some(clip_id), true)?;
                    for tid in &affected {
                        check_track_no_overlap(&work.clips, *tid)?;
                    }
                    Ok(("波纹模式同轨移动片段".into(), delta, affected))
                } else {
                    let close_shift =
                        negate_tick(clip.duration_ticks, &format!("片段 {}", clip_id.0))?;
                    let open_shift =
                        to_i64_positive(clip.duration_ticks, &format!("片段 {}", clip_id.0))?;
                    work.clips.remove(&clip_id);
                    let src_ripple = self.resolve_ripple_tracks(old_track_id);
                    self.propagate_ripple(work, old_end, close_shift, &src_ripple, None, true)?;
                    let dst_ripple = self.resolve_ripple_tracks(target_track_id);
                    self.propagate_ripple(
                        work,
                        target_start_tick,
                        open_shift,
                        &dst_ripple,
                        None,
                        true,
                    )?;
                    let mut updated = clip;
                    updated.track_id = target_track_id;
                    updated.start_tick = target_start_tick;
                    let _ = updated.end_tick()?;
                    work.clips.insert(clip_id, updated);
                    for tid in &affected {
                        check_track_no_overlap(&work.clips, *tid)?;
                    }
                    Ok(("波纹模式跨轨移动片段".into(), open_shift, affected))
                }
            }
            TimelineEditMode::Shuffle => {
                let mut updated = clip;
                updated.track_id = target_track_id;
                updated.start_tick = target_start_tick;
                let _ = updated.end_tick()?;
                work.clips.insert(clip_id, updated);
                self.pack_shuffle_track(work, old_track_id, None)?;
                if target_track_id != old_track_id {
                    self.pack_shuffle_track(work, target_track_id, None)?;
                }
                Ok(("紧排模式移动片段".into(), 0, affected))
            }
        }
    }

    fn exec_shuffle_reorder(
        &self,
        work: &mut WorkingState,
        track_id: TrackId,
        clip_id: ClipId,
        target_index: usize,
    ) -> Result<(String, i64, BTreeSet<TrackId>), RippleShuffleError> {
        self.require_unlocked_track(track_id)?;
        let clip = work
            .clips
            .get(&clip_id)
            .ok_or(RippleShuffleError::ClipNotFound(clip_id))?;
        if clip.track_id != track_id {
            return Err(RippleShuffleError::ClipNotOnTrack { clip_id, track_id });
        }
        if clip.locked {
            return Err(RippleShuffleError::ClipLocked(clip_id));
        }

        let mut ordered_ids: Vec<ClipId> = sorted_clips_on_track(&work.clips, track_id)
            .into_iter()
            .map(|c| c.id)
            .collect();
        if target_index >= ordered_ids.len() {
            return Err(RippleShuffleError::ShuffleIndexOutOfBounds {
                track_id,
                requested: target_index,
                len: ordered_ids.len(),
            });
        }
        let current_index = ordered_ids
            .iter()
            .position(|id| *id == clip_id)
            .ok_or(RippleShuffleError::ClipNotOnTrack { clip_id, track_id })?;
        ordered_ids.remove(current_index);
        ordered_ids.insert(target_index, clip_id);

        self.pack_shuffle_track(work, track_id, Some(&ordered_ids))?;
        let mut affected = BTreeSet::new();
        affected.insert(track_id);
        Ok(("紧排模式拖拽重排片段".into(), 0, affected))
    }

    fn exec_shuffle_compact(
        &self,
        work: &mut WorkingState,
        track_id: TrackId,
    ) -> Result<(String, i64, BTreeSet<TrackId>), RippleShuffleError> {
        self.pack_shuffle_track(work, track_id, None)?;
        let mut affected = BTreeSet::new();
        affected.insert(track_id);
        Ok(("紧排模式消除轨道间隙".into(), 0, affected))
    }
}

fn sorted_clips_on_track(
    clips: &BTreeMap<ClipId, TimelineClip>,
    track_id: TrackId,
) -> Vec<TimelineClip> {
    let mut list: Vec<TimelineClip> = clips
        .values()
        .filter(|c| c.track_id == track_id)
        .cloned()
        .collect();
    list.sort_by_key(|c| (c.start_tick, c.id));
    list
}

fn check_track_no_overlap(
    clips: &BTreeMap<ClipId, TimelineClip>,
    track_id: TrackId,
) -> Result<(), RippleShuffleError> {
    let list = sorted_clips_on_track(clips, track_id);
    for pair in list.windows(2) {
        let first = &pair[0];
        let second = &pair[1];
        let first_end = first.end_tick()?;
        if first_end > second.start_tick {
            return Err(RippleShuffleError::ClipOverlapConflict {
                track_id,
                first_clip: first.id,
                second_clip: second.id,
            });
        }
    }
    Ok(())
}

fn apply_shift_tick(
    base_tick: Tick,
    delta_ticks: i64,
    entity: &str,
) -> Result<Tick, RippleShuffleError> {
    let next = i128::from(base_tick) + i128::from(delta_ticks);
    if next < 0 {
        return Err(RippleShuffleError::NegativeTimeOffset {
            entity: entity.to_string(),
            base_tick,
            delta_ticks,
        });
    }
    if next > i128::from(u64::MAX) {
        return Err(RippleShuffleError::TickOverflow {
            entity: entity.to_string(),
        });
    }
    Ok(next as Tick)
}

fn apply_duration_delta(
    clip_id: ClipId,
    current_duration: Tick,
    delta_ticks: i64,
) -> Result<Tick, RippleShuffleError> {
    let next = i128::from(current_duration) + i128::from(delta_ticks);
    if next <= 0 {
        return Err(RippleShuffleError::TrimDurationUnderflow {
            clip_id,
            current_duration,
            delta_ticks,
        });
    }
    if next > i128::from(u64::MAX) {
        return Err(RippleShuffleError::TickOverflow {
            entity: format!("片段 {} 时长", clip_id.0),
        });
    }
    Ok(next as Tick)
}

fn apply_source_offset_delta(
    clip_id: ClipId,
    current_offset: Tick,
    delta_ticks: i64,
) -> Result<Tick, RippleShuffleError> {
    let next = i128::from(current_offset) + i128::from(delta_ticks);
    if next < 0 {
        return Err(RippleShuffleError::TrimSourceOffsetUnderflow {
            clip_id,
            current_offset,
            delta_ticks,
        });
    }
    if next > i128::from(u64::MAX) {
        return Err(RippleShuffleError::TickOverflow {
            entity: format!("片段 {} 素材偏移", clip_id.0),
        });
    }
    Ok(next as Tick)
}

fn to_i64_positive(value: Tick, entity: &str) -> Result<i64, RippleShuffleError> {
    i64::try_from(value).map_err(|_| RippleShuffleError::TickOverflow {
        entity: entity.to_string(),
    })
}

fn negate_tick(value: Tick, entity: &str) -> Result<i64, RippleShuffleError> {
    let positive = to_i64_positive(value, entity)?;
    positive
        .checked_neg()
        .ok_or_else(|| RippleShuffleError::TickOverflow {
            entity: entity.to_string(),
        })
}

fn diff_ticks(from_tick: Tick, to_tick: Tick, entity: &str) -> Result<i64, RippleShuffleError> {
    let diff = i128::from(to_tick) - i128::from(from_tick);
    i64::try_from(diff).map_err(|_| RippleShuffleError::TickOverflow {
        entity: entity.to_string(),
    })
}

#[allow(clippy::too_many_arguments)]
fn build_undo_delta(
    operation_label: String,
    mode: TimelineEditMode,
    shift_ticks: i64,
    affected_tracks: BTreeSet<TrackId>,
    before_clips: &BTreeMap<ClipId, TimelineClip>,
    after_clips: &BTreeMap<ClipId, TimelineClip>,
    before_markers: &BTreeMap<MarkerId, TimelineMarker>,
    after_markers: &BTreeMap<MarkerId, TimelineMarker>,
    before_points: &BTreeMap<AutomationPointId, AutomationPoint>,
    after_points: &BTreeMap<AutomationPointId, AutomationPoint>,
) -> UndoDelta {
    let mut all_clip_ids = BTreeSet::new();
    all_clip_ids.extend(before_clips.keys().copied());
    all_clip_ids.extend(after_clips.keys().copied());
    let mut clip_deltas = Vec::new();
    for id in all_clip_ids {
        let before = before_clips.get(&id).cloned();
        let after = after_clips.get(&id).cloned();
        if before != after {
            clip_deltas.push(ClipDelta {
                clip_id: id,
                before,
                after,
            });
        }
    }

    let mut all_marker_ids = BTreeSet::new();
    all_marker_ids.extend(before_markers.keys().copied());
    all_marker_ids.extend(after_markers.keys().copied());
    let mut marker_deltas = Vec::new();
    for id in all_marker_ids {
        let before = before_markers.get(&id).cloned();
        let after = after_markers.get(&id).cloned();
        if before != after {
            marker_deltas.push(MarkerDelta {
                marker_id: id,
                before,
                after,
            });
        }
    }

    let mut all_point_ids = BTreeSet::new();
    all_point_ids.extend(before_points.keys().copied());
    all_point_ids.extend(after_points.keys().copied());
    let mut automation_deltas = Vec::new();
    for id in all_point_ids {
        let before = before_points.get(&id).cloned();
        let after = after_points.get(&id).cloned();
        if before != after {
            automation_deltas.push(AutomationDelta {
                point_id: id,
                before,
                after,
            });
        }
    }

    UndoDelta {
        operation_label,
        mode,
        shift_ticks,
        affected_tracks,
        clip_deltas,
        marker_deltas,
        automation_deltas,
    }
}

fn apply_delta_direction(
    delta: &UndoDelta,
    forward: bool,
    clips: &mut BTreeMap<ClipId, TimelineClip>,
    markers: &mut BTreeMap<MarkerId, TimelineMarker>,
    points: &mut BTreeMap<AutomationPointId, AutomationPoint>,
) {
    for item in &delta.clip_deltas {
        let target = if forward { &item.after } else { &item.before };
        match target {
            Some(value) => {
                clips.insert(item.clip_id, value.clone());
            }
            None => {
                clips.remove(&item.clip_id);
            }
        }
    }
    for item in &delta.marker_deltas {
        let target = if forward { &item.after } else { &item.before };
        match target {
            Some(value) => {
                markers.insert(item.marker_id, value.clone());
            }
            None => {
                markers.remove(&item.marker_id);
            }
        }
    }
    for item in &delta.automation_deltas {
        let target = if forward { &item.after } else { &item.before };
        match target {
            Some(value) => {
                points.insert(item.point_id, value.clone());
            }
            None => {
                points.remove(&item.point_id);
            }
        }
    }
}

#[cfg(test)]
mod tests;
