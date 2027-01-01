use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0100_0000_01b3;
const DEFAULT_MIN_CLIP_DURATION_FRAMES: u64 = 64;
const DEFAULT_CROSSFADE_FRAMES: u64 = 128;
const DEFAULT_MAX_UNDO_DEPTH: usize = 64;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ClipId(pub u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TrackId(pub u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct GroupId(pub u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SourceMediaId(pub u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum SyncPointPolicy {
    PreserveTimelinePosition,
    FollowClipStart,
    FollowSourceFrame,
    ClampInsideClip,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum CrossfadeCurve {
    Linear,
    EqualPower,
    SCurve,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum TrimEdge {
    Head,
    Tail,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum EditOperationKind {
    Slip,
    Slide,
    Roll,
    TrimHead,
    TrimTail,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OverlapOrGapKind {
    Overlap { overlap_frames: u64 },
    Gap { gap_frames: u64 },
    Adjacent,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SourceMediaSpec {
    pub id: SourceMediaId,
    pub total_frames: u64,
    pub sample_rate_hz: u32,
    pub zero_crossings: BTreeSet<u64>,
}

impl SourceMediaSpec {
    pub fn new(id: SourceMediaId, total_frames: u64, sample_rate_hz: u32) -> Self {
        Self {
            id,
            total_frames,
            sample_rate_hz,
            zero_crossings: BTreeSet::new(),
        }
    }

    pub fn with_zero_crossings(mut self, points: BTreeSet<u64>) -> Self {
        self.zero_crossings = points;
        self
    }

    pub fn nearest_zero_crossing(&self, target_frame: u64, radius: u64) -> Option<u64> {
        let lower = target_frame.saturating_sub(radius);
        let upper = target_frame.saturating_add(radius).min(self.total_frames);
        let mut best: Option<(u64, u64)> = None;
        for &point in self.zero_crossings.range(lower..=upper) {
            let distance = point.abs_diff(target_frame);
            match best {
                None => best = Some((distance, point)),
                Some((best_dist, best_point)) => {
                    if distance < best_dist || (distance == best_dist && point < best_point) {
                        best = Some((distance, point));
                    }
                }
            }
        }
        best.map(|(_, point)| point)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrackSpec {
    pub id: TrackId,
    pub name: String,
    pub locked: bool,
    pub group_id: Option<GroupId>,
}

impl TrackSpec {
    pub fn new(id: TrackId, name: impl Into<String>) -> Self {
        Self {
            id,
            name: name.into(),
            locked: false,
            group_id: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EditGroupSpec {
    pub id: GroupId,
    pub name: String,
    pub enabled: bool,
    pub member_tracks: BTreeSet<TrackId>,
}

impl EditGroupSpec {
    pub fn new(id: GroupId, name: impl Into<String>, member_tracks: BTreeSet<TrackId>) -> Self {
        Self {
            id,
            name: name.into(),
            enabled: true,
            member_tracks,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TimelineClip {
    pub id: ClipId,
    pub track_id: TrackId,
    pub source_id: SourceMediaId,
    pub timeline_start_frame: u64,
    pub duration_frames: u64,
    pub source_offset_frames: u64,
    pub sync_point_offset_frames: u64,
    pub locked: bool,
}

impl TimelineClip {
    pub fn new(
        id: ClipId,
        track_id: TrackId,
        source_id: SourceMediaId,
        timeline_start_frame: u64,
        duration_frames: u64,
        source_offset_frames: u64,
    ) -> Self {
        Self {
            id,
            track_id,
            source_id,
            timeline_start_frame,
            duration_frames,
            source_offset_frames,
            sync_point_offset_frames: 0,
            locked: false,
        }
    }

    pub fn timeline_end_frame(&self) -> u64 {
        self.timeline_start_frame
            .saturating_add(self.duration_frames)
    }

    pub fn source_end_frame(&self) -> u64 {
        self.source_offset_frames
            .saturating_add(self.duration_frames)
    }

    pub fn sync_point_timeline_frame(&self) -> u64 {
        self.timeline_start_frame
            .saturating_add(self.sync_point_offset_frames)
    }

    pub fn sync_point_source_frame(&self) -> u64 {
        self.source_offset_frames
            .saturating_add(self.sync_point_offset_frames)
    }

    pub fn head_handle_frames(&self) -> u64 {
        self.source_offset_frames
    }

    pub fn tail_handle_frames(&self, source_total_frames: u64) -> u64 {
        source_total_frames.saturating_sub(self.source_end_frame())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CrossfadeSeam {
    pub track_id: TrackId,
    pub left_clip_id: ClipId,
    pub right_clip_id: ClipId,
    pub seam_frame: u64,
    pub length_frames: u64,
    pub curve: CrossfadeCurve,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SeamReport {
    pub track_id: TrackId,
    pub left_clip_id: ClipId,
    pub right_clip_id: ClipId,
    pub boundary_frame: u64,
    pub relation: OverlapOrGapKind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SnapConfig {
    pub grid_interval_frames: Option<u64>,
    pub zero_crossing_radius_frames: Option<u64>,
    pub require_zero_crossing_hit: bool,
}

impl Default for SnapConfig {
    fn default() -> Self {
        Self {
            grid_interval_frames: None,
            zero_crossing_radius_frames: None,
            require_zero_crossing_hit: false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EnginePolicy {
    pub min_clip_duration_frames: u64,
    pub default_crossfade_frames: u64,
    pub default_crossfade_curve: CrossfadeCurve,
    pub allow_overlap: bool,
    pub max_undo_depth: usize,
    pub clamp_slip_to_handles: bool,
    pub auto_rebuild_crossfades: bool,
}

impl Default for EnginePolicy {
    fn default() -> Self {
        Self {
            min_clip_duration_frames: DEFAULT_MIN_CLIP_DURATION_FRAMES,
            default_crossfade_frames: DEFAULT_CROSSFADE_FRAMES,
            default_crossfade_curve: CrossfadeCurve::EqualPower,
            allow_overlap: false,
            max_undo_depth: DEFAULT_MAX_UNDO_DEPTH,
            clamp_slip_to_handles: true,
            auto_rebuild_crossfades: true,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SlipRequest {
    pub clip_id: ClipId,
    pub delta_source_frames: i64,
    pub sync_policy: SyncPointPolicy,
    pub propagate_to_group: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SlideRequest {
    pub clip_id: ClipId,
    pub delta_timeline_frames: i64,
    pub sync_policy: SyncPointPolicy,
    pub propagate_to_group: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RollRequest {
    pub left_clip_id: ClipId,
    pub right_clip_id: ClipId,
    pub delta_seam_frames: i64,
    pub sync_policy: SyncPointPolicy,
    pub propagate_to_group: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TrimRequest {
    pub clip_id: ClipId,
    pub edge: TrimEdge,
    pub delta_frames: i64,
    pub sync_policy: SyncPointPolicy,
    pub snap: SnapConfig,
    pub propagate_to_group: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EditSummary {
    pub operation: EditOperationKind,
    pub affected_clips: BTreeSet<ClipId>,
    pub affected_tracks: BTreeSet<TrackId>,
    pub applied_delta_frames: i64,
    pub clamped: bool,
    pub snapped_to_grid: bool,
    pub snapped_to_zero_crossing: bool,
    pub rebuilt_crossfades: usize,
    pub revision_before: u64,
    pub revision_after: u64,
    pub digest_before: u64,
    pub digest_after: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HistoryTransition {
    pub revision_before: u64,
    pub revision_after: u64,
    pub digest_before: u64,
    pub digest_after: u64,
    pub remaining_undo: usize,
    pub remaining_redo: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TimelineSnapshot {
    pub policy: EnginePolicy,
    pub sources: BTreeMap<SourceMediaId, SourceMediaSpec>,
    pub tracks: BTreeMap<TrackId, TrackSpec>,
    pub groups: BTreeMap<GroupId, EditGroupSpec>,
    pub clips: BTreeMap<ClipId, TimelineClip>,
    pub crossfades: BTreeMap<(ClipId, ClipId), CrossfadeSeam>,
    pub revision: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TimelineEditError {
    DuplicateSource(SourceMediaId),
    DuplicateTrack(TrackId),
    DuplicateGroup(GroupId),
    DuplicateClip(ClipId),
    SourceNotFound(SourceMediaId),
    TrackNotFound(TrackId),
    GroupNotFound(GroupId),
    ClipNotFound(ClipId),
    InvalidSourceSpec {
        source_id: SourceMediaId,
    },
    TrackLocked(TrackId),
    ClipLocked(ClipId),
    SourceHandleExhausted {
        clip_id: ClipId,
        available_frames: u64,
        requested_frames: u64,
    },
    MinClipDurationViolated {
        clip_id: ClipId,
        resulting_frames: u64,
        min_frames: u64,
    },
    TimelineStartUnderflow {
        clip_id: ClipId,
    },
    ClipsNotAdjacent {
        left_clip_id: ClipId,
        right_clip_id: ClipId,
    },
    ClipsNotOnSameTrack {
        left_clip_id: ClipId,
        right_clip_id: ClipId,
    },
    OverlapDetected {
        track_id: TrackId,
        left_clip_id: ClipId,
        right_clip_id: ClipId,
        overlap_frames: u64,
    },
    SyncPointOutOfBounds {
        clip_id: ClipId,
        offset_frames: u64,
        duration_frames: u64,
    },
    ZeroCrossingNotFound {
        clip_id: ClipId,
        target_source_frame: u64,
        radius_frames: u64,
    },
    InvalidSnapGrid,
    GroupLinkageFailed {
        group_id: GroupId,
        track_id: TrackId,
        reason: Box<TimelineEditError>,
    },
    InvalidCrossfadeSeam {
        left_clip_id: ClipId,
        right_clip_id: ClipId,
    },
    EmptyUndoStack,
    EmptyRedoStack,
    ArithmeticOverflow,
}

impl fmt::Display for TimelineEditError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DuplicateSource(id) => write!(f, "源素材编号重复：{}", id.0),
            Self::DuplicateTrack(id) => write!(f, "轨道编号重复：{}", id.0),
            Self::DuplicateGroup(id) => write!(f, "编组编号重复：{}", id.0),
            Self::DuplicateClip(id) => write!(f, "片段编号重复：{}", id.0),
            Self::SourceNotFound(id) => write!(f, "未找到指定源素材：{}", id.0),
            Self::TrackNotFound(id) => write!(f, "未找到指定轨道：{}", id.0),
            Self::GroupNotFound(id) => write!(f, "未找到指定编组：{}", id.0),
            Self::ClipNotFound(id) => write!(f, "未找到指定片段：{}", id.0),
            Self::InvalidSourceSpec { source_id } => {
                write!(
                    f,
                    "源素材参数无效，总帧数与采样率必须大于零：{}",
                    source_id.0
                )
            }
            Self::TrackLocked(id) => write!(f, "轨道已锁定，禁止执行编辑操作：{}", id.0),
            Self::ClipLocked(id) => write!(f, "片段已锁定，禁止执行编辑操作：{}", id.0),
            Self::SourceHandleExhausted {
                clip_id,
                available_frames,
                requested_frames,
            } => write!(
                f,
                "片段 {} 的源素材余量不足：可用 {} 帧，请求 {} 帧",
                clip_id.0, available_frames, requested_frames
            ),
            Self::MinClipDurationViolated {
                clip_id,
                resulting_frames,
                min_frames,
            } => write!(
                f,
                "片段 {} 编辑后长度 {} 帧低于最小允许长度 {} 帧",
                clip_id.0, resulting_frames, min_frames
            ),
            Self::TimelineStartUnderflow { clip_id } => {
                write!(f, "片段 {} 的时间轴起点越界，不能小于零帧", clip_id.0)
            }
            Self::ClipsNotAdjacent {
                left_clip_id,
                right_clip_id,
            } => write!(
                f,
                "片段 {} 与片段 {} 未紧密相邻，无法执行接缝滚动",
                left_clip_id.0, right_clip_id.0
            ),
            Self::ClipsNotOnSameTrack {
                left_clip_id,
                right_clip_id,
            } => write!(
                f,
                "片段 {} 与片段 {} 不在同一轨道，无法执行接缝滚动",
                left_clip_id.0, right_clip_id.0
            ),
            Self::OverlapDetected {
                track_id,
                left_clip_id,
                right_clip_id,
                overlap_frames,
            } => write!(
                f,
                "轨道 {} 上片段 {} 与片段 {} 发生重叠，重叠长度 {} 帧",
                track_id.0, left_clip_id.0, right_clip_id.0, overlap_frames
            ),
            Self::SyncPointOutOfBounds {
                clip_id,
                offset_frames,
                duration_frames,
            } => write!(
                f,
                "片段 {} 的同步锚点偏移 {} 帧超出片段长度 {} 帧",
                clip_id.0, offset_frames, duration_frames
            ),
            Self::ZeroCrossingNotFound {
                clip_id,
                target_source_frame,
                radius_frames,
            } => write!(
                f,
                "片段 {} 在源帧 {} 周围正负 {} 帧半径内未找到过零点",
                clip_id.0, target_source_frame, radius_frames
            ),
            Self::InvalidSnapGrid => write!(f, "网格吸附步长无效，必须大于零帧"),
            Self::GroupLinkageFailed {
                group_id,
                track_id,
                reason,
            } => write!(
                f,
                "编组 {} 联动轨道 {} 失败，已原子回滚：{}",
                group_id.0, track_id.0, reason
            ),
            Self::InvalidCrossfadeSeam {
                left_clip_id,
                right_clip_id,
            } => write!(
                f,
                "交叉淡化接缝无效：左片段 {} 与右片段 {} 状态不合法",
                left_clip_id.0, right_clip_id.0
            ),
            Self::EmptyUndoStack => write!(f, "撤销栈为空，无可撤销的编辑事务"),
            Self::EmptyRedoStack => write!(f, "重做栈为空，无可重做的编辑事务"),
            Self::ArithmeticOverflow => write!(f, "帧位置计算发生算术溢出"),
        }
    }
}

impl Error for TimelineEditError {}

pub fn default_min_clip_duration_frames() -> u64 {
    DEFAULT_MIN_CLIP_DURATION_FRAMES
}

pub fn default_crossfade_frames() -> u64 {
    DEFAULT_CROSSFADE_FRAMES
}

pub fn default_max_undo_depth() -> usize {
    DEFAULT_MAX_UNDO_DEPTH
}

#[derive(Clone, Debug)]
pub struct TimelineEditEngine {
    state: TimelineSnapshot,
    undo_stack: Vec<TimelineSnapshot>,
    redo_stack: Vec<TimelineSnapshot>,
}

impl TimelineEditEngine {
    pub fn new(policy: EnginePolicy) -> Self {
        Self {
            state: TimelineSnapshot {
                policy,
                sources: BTreeMap::new(),
                tracks: BTreeMap::new(),
                groups: BTreeMap::new(),
                clips: BTreeMap::new(),
                crossfades: BTreeMap::new(),
                revision: 0,
            },
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
        }
    }

    pub fn policy(&self) -> EnginePolicy {
        self.state.policy
    }

    pub fn revision(&self) -> u64 {
        self.state.revision
    }

    pub fn undo_depth(&self) -> usize {
        self.undo_stack.len()
    }

    pub fn redo_depth(&self) -> usize {
        self.redo_stack.len()
    }

    pub fn snapshot(&self) -> TimelineSnapshot {
        self.state.clone()
    }

    pub fn clip(&self, clip_id: ClipId) -> Option<&TimelineClip> {
        self.state.clips.get(&clip_id)
    }

    pub fn track(&self, track_id: TrackId) -> Option<&TrackSpec> {
        self.state.tracks.get(&track_id)
    }

    pub fn source(&self, source_id: SourceMediaId) -> Option<&SourceMediaSpec> {
        self.state.sources.get(&source_id)
    }

    pub fn crossfades(&self) -> &BTreeMap<(ClipId, ClipId), CrossfadeSeam> {
        &self.state.crossfades
    }

    pub fn register_source(&mut self, spec: SourceMediaSpec) -> Result<(), TimelineEditError> {
        if spec.total_frames == 0 || spec.sample_rate_hz == 0 {
            return Err(TimelineEditError::InvalidSourceSpec { source_id: spec.id });
        }
        if self.state.sources.contains_key(&spec.id) {
            return Err(TimelineEditError::DuplicateSource(spec.id));
        }
        self.state.sources.insert(spec.id, spec);
        Ok(())
    }

    pub fn add_track(&mut self, track: TrackSpec) -> Result<(), TimelineEditError> {
        if self.state.tracks.contains_key(&track.id) {
            return Err(TimelineEditError::DuplicateTrack(track.id));
        }
        if let Some(group_id) = track.group_id {
            if !self.state.groups.contains_key(&group_id) {
                return Err(TimelineEditError::GroupNotFound(group_id));
            }
        }
        self.state.tracks.insert(track.id, track);
        Ok(())
    }

    pub fn add_group(&mut self, group: EditGroupSpec) -> Result<(), TimelineEditError> {
        if self.state.groups.contains_key(&group.id) {
            return Err(TimelineEditError::DuplicateGroup(group.id));
        }
        for &track_id in &group.member_tracks {
            if !self.state.tracks.contains_key(&track_id) {
                return Err(TimelineEditError::TrackNotFound(track_id));
            }
        }
        for &track_id in &group.member_tracks {
            if let Some(track) = self.state.tracks.get_mut(&track_id) {
                track.group_id = Some(group.id);
            }
        }
        self.state.groups.insert(group.id, group);
        Ok(())
    }

    pub fn set_track_locked(
        &mut self,
        track_id: TrackId,
        locked: bool,
    ) -> Result<(), TimelineEditError> {
        let track = self
            .state
            .tracks
            .get_mut(&track_id)
            .ok_or(TimelineEditError::TrackNotFound(track_id))?;
        track.locked = locked;
        Ok(())
    }

    pub fn set_clip_locked(
        &mut self,
        clip_id: ClipId,
        locked: bool,
    ) -> Result<(), TimelineEditError> {
        let clip = self
            .state
            .clips
            .get_mut(&clip_id)
            .ok_or(TimelineEditError::ClipNotFound(clip_id))?;
        clip.locked = locked;
        Ok(())
    }

    pub fn add_clip(&mut self, clip: TimelineClip) -> Result<(), TimelineEditError> {
        if self.state.clips.contains_key(&clip.id) {
            return Err(TimelineEditError::DuplicateClip(clip.id));
        }
        let mut candidate = self.state.clone();
        candidate.clips.insert(clip.id, clip);
        Self::verify_snapshot_invariants(&candidate)?;
        self.state = candidate;
        Ok(())
    }

    pub fn verify_invariants(&self) -> Result<(), TimelineEditError> {
        Self::verify_snapshot_invariants(&self.state)
    }

    pub fn detect_track_seams(
        &self,
        track_id: TrackId,
    ) -> Result<Vec<SeamReport>, TimelineEditError> {
        if !self.state.tracks.contains_key(&track_id) {
            return Err(TimelineEditError::TrackNotFound(track_id));
        }
        let ordered = Self::sorted_track_clips(&self.state, track_id);
        let mut reports = Vec::new();
        for pair in ordered.windows(2) {
            let left = pair[0];
            let right = pair[1];
            let left_end = left.timeline_end_frame();
            let right_start = right.timeline_start_frame;
            let relation = if left_end > right_start {
                OverlapOrGapKind::Overlap {
                    overlap_frames: left_end - right_start,
                }
            } else if left_end < right_start {
                OverlapOrGapKind::Gap {
                    gap_frames: right_start - left_end,
                }
            } else {
                OverlapOrGapKind::Adjacent
            };
            reports.push(SeamReport {
                track_id,
                left_clip_id: left.id,
                right_clip_id: right.id,
                boundary_frame: right_start,
                relation,
            });
        }
        Ok(reports)
    }

    pub fn state_digest_fnv1a64(&self) -> u64 {
        Self::compute_snapshot_digest(&self.state)
    }

    pub fn apply_slip(&mut self, request: SlipRequest) -> Result<EditSummary, TimelineEditError> {
        let digest_before = Self::compute_snapshot_digest(&self.state);
        let revision_before = self.state.revision;
        let primary_clip = self
            .state
            .clips
            .get(&request.clip_id)
            .cloned()
            .ok_or(TimelineEditError::ClipNotFound(request.clip_id))?;

        let mut candidate = self.state.clone();
        let mut affected_clips = BTreeSet::new();
        let mut affected_tracks = BTreeSet::new();

        let (applied_delta, primary_clamped) = Self::apply_slip_single(
            &mut candidate,
            request.clip_id,
            request.delta_source_frames,
            request.sync_policy,
        )?;
        affected_clips.insert(request.clip_id);
        affected_tracks.insert(primary_clip.track_id);

        let mut any_clamped = primary_clamped;
        if request.propagate_to_group {
            if let Some((group_id, sibling_tracks)) =
                Self::enabled_group_siblings(&candidate, primary_clip.track_id)
            {
                for sibling_track in sibling_tracks {
                    if let Some(sibling_clip_id) = Self::find_aligned_clip(
                        &candidate,
                        sibling_track,
                        primary_clip.timeline_start_frame,
                    ) {
                        let (_, sibling_clamped) = Self::apply_slip_single(
                            &mut candidate,
                            sibling_clip_id,
                            applied_delta,
                            request.sync_policy,
                        )
                        .map_err(|err| {
                            TimelineEditError::GroupLinkageFailed {
                                group_id,
                                track_id: sibling_track,
                                reason: Box::new(err),
                            }
                        })?;
                        any_clamped = any_clamped || sibling_clamped;
                        affected_clips.insert(sibling_clip_id);
                        affected_tracks.insert(sibling_track);
                    }
                }
            }
        }

        let rebuilt_crossfades =
            Self::rebuild_crossfades_for_tracks(&mut candidate, &affected_tracks);
        Self::verify_snapshot_invariants(&candidate)?;

        self.commit_candidate(candidate);
        let digest_after = Self::compute_snapshot_digest(&self.state);
        Ok(EditSummary {
            operation: EditOperationKind::Slip,
            affected_clips,
            affected_tracks,
            applied_delta_frames: applied_delta,
            clamped: any_clamped,
            snapped_to_grid: false,
            snapped_to_zero_crossing: false,
            rebuilt_crossfades,
            revision_before,
            revision_after: self.state.revision,
            digest_before,
            digest_after,
        })
    }

    pub fn apply_slide(&mut self, request: SlideRequest) -> Result<EditSummary, TimelineEditError> {
        let digest_before = Self::compute_snapshot_digest(&self.state);
        let revision_before = self.state.revision;
        let primary_clip = self
            .state
            .clips
            .get(&request.clip_id)
            .cloned()
            .ok_or(TimelineEditError::ClipNotFound(request.clip_id))?;

        let mut candidate = self.state.clone();
        let mut affected_clips = BTreeSet::new();
        let mut affected_tracks = BTreeSet::new();

        let primary_affected = Self::apply_slide_single(
            &mut candidate,
            request.clip_id,
            request.delta_timeline_frames,
            request.sync_policy,
        )?;
        affected_clips.extend(primary_affected);
        affected_tracks.insert(primary_clip.track_id);

        if request.propagate_to_group {
            if let Some((group_id, sibling_tracks)) =
                Self::enabled_group_siblings(&candidate, primary_clip.track_id)
            {
                for sibling_track in sibling_tracks {
                    if let Some(sibling_clip_id) = Self::find_aligned_clip(
                        &candidate,
                        sibling_track,
                        primary_clip.timeline_start_frame,
                    ) {
                        let sibling_affected = Self::apply_slide_single(
                            &mut candidate,
                            sibling_clip_id,
                            request.delta_timeline_frames,
                            request.sync_policy,
                        )
                        .map_err(|err| {
                            TimelineEditError::GroupLinkageFailed {
                                group_id,
                                track_id: sibling_track,
                                reason: Box::new(err),
                            }
                        })?;
                        affected_clips.extend(sibling_affected);
                        affected_tracks.insert(sibling_track);
                    }
                }
            }
        }

        let rebuilt_crossfades =
            Self::rebuild_crossfades_for_tracks(&mut candidate, &affected_tracks);
        Self::verify_snapshot_invariants(&candidate)?;

        self.commit_candidate(candidate);
        let digest_after = Self::compute_snapshot_digest(&self.state);
        Ok(EditSummary {
            operation: EditOperationKind::Slide,
            affected_clips,
            affected_tracks,
            applied_delta_frames: request.delta_timeline_frames,
            clamped: false,
            snapped_to_grid: false,
            snapped_to_zero_crossing: false,
            rebuilt_crossfades,
            revision_before,
            revision_after: self.state.revision,
            digest_before,
            digest_after,
        })
    }

    pub fn apply_roll(&mut self, request: RollRequest) -> Result<EditSummary, TimelineEditError> {
        let digest_before = Self::compute_snapshot_digest(&self.state);
        let revision_before = self.state.revision;
        let primary_left = self
            .state
            .clips
            .get(&request.left_clip_id)
            .cloned()
            .ok_or(TimelineEditError::ClipNotFound(request.left_clip_id))?;
        let primary_right = self
            .state
            .clips
            .get(&request.right_clip_id)
            .cloned()
            .ok_or(TimelineEditError::ClipNotFound(request.right_clip_id))?;

        let seam_frame = primary_left.timeline_end_frame();
        let mut candidate = self.state.clone();
        let mut affected_clips = BTreeSet::new();
        let mut affected_tracks = BTreeSet::new();

        Self::apply_roll_single(
            &mut candidate,
            request.left_clip_id,
            request.right_clip_id,
            request.delta_seam_frames,
            request.sync_policy,
        )?;
        affected_clips.insert(primary_left.id);
        affected_clips.insert(primary_right.id);
        affected_tracks.insert(primary_left.track_id);

        if request.propagate_to_group {
            if let Some((group_id, sibling_tracks)) =
                Self::enabled_group_siblings(&candidate, primary_left.track_id)
            {
                for sibling_track in sibling_tracks {
                    if let Some((sib_left, sib_right)) =
                        Self::find_seam_pair(&candidate, sibling_track, seam_frame)
                    {
                        Self::apply_roll_single(
                            &mut candidate,
                            sib_left,
                            sib_right,
                            request.delta_seam_frames,
                            request.sync_policy,
                        )
                        .map_err(|err| {
                            TimelineEditError::GroupLinkageFailed {
                                group_id,
                                track_id: sibling_track,
                                reason: Box::new(err),
                            }
                        })?;
                        affected_clips.insert(sib_left);
                        affected_clips.insert(sib_right);
                        affected_tracks.insert(sibling_track);
                    }
                }
            }
        }

        let rebuilt_crossfades =
            Self::rebuild_crossfades_for_tracks(&mut candidate, &affected_tracks);
        Self::verify_snapshot_invariants(&candidate)?;

        self.commit_candidate(candidate);
        let digest_after = Self::compute_snapshot_digest(&self.state);
        Ok(EditSummary {
            operation: EditOperationKind::Roll,
            affected_clips,
            affected_tracks,
            applied_delta_frames: request.delta_seam_frames,
            clamped: false,
            snapped_to_grid: false,
            snapped_to_zero_crossing: false,
            rebuilt_crossfades,
            revision_before,
            revision_after: self.state.revision,
            digest_before,
            digest_after,
        })
    }

    pub fn apply_trim(&mut self, request: TrimRequest) -> Result<EditSummary, TimelineEditError> {
        let digest_before = Self::compute_snapshot_digest(&self.state);
        let revision_before = self.state.revision;
        let primary_clip = self
            .state
            .clips
            .get(&request.clip_id)
            .cloned()
            .ok_or(TimelineEditError::ClipNotFound(request.clip_id))?;

        let mut candidate = self.state.clone();
        let mut affected_clips = BTreeSet::new();
        let mut affected_tracks = BTreeSet::new();

        let (applied_delta, snapped_grid, snapped_zero) = Self::apply_trim_single(
            &mut candidate,
            request.clip_id,
            request.edge,
            request.delta_frames,
            request.sync_policy,
            request.snap,
        )?;
        affected_clips.insert(primary_clip.id);
        affected_tracks.insert(primary_clip.track_id);

        if request.propagate_to_group {
            if let Some((group_id, sibling_tracks)) =
                Self::enabled_group_siblings(&candidate, primary_clip.track_id)
            {
                let anchor_timeline = match request.edge {
                    TrimEdge::Head => primary_clip.timeline_start_frame,
                    TrimEdge::Tail => primary_clip.timeline_end_frame(),
                };
                for sibling_track in sibling_tracks {
                    if let Some(sibling_clip_id) = Self::find_edge_aligned_clip(
                        &candidate,
                        sibling_track,
                        request.edge,
                        anchor_timeline,
                    ) {
                        let sibling_snap = SnapConfig::default();
                        Self::apply_trim_single(
                            &mut candidate,
                            sibling_clip_id,
                            request.edge,
                            applied_delta,
                            request.sync_policy,
                            sibling_snap,
                        )
                        .map_err(|err| {
                            TimelineEditError::GroupLinkageFailed {
                                group_id,
                                track_id: sibling_track,
                                reason: Box::new(err),
                            }
                        })?;
                        affected_clips.insert(sibling_clip_id);
                        affected_tracks.insert(sibling_track);
                    }
                }
            }
        }

        let rebuilt_crossfades =
            Self::rebuild_crossfades_for_tracks(&mut candidate, &affected_tracks);
        Self::verify_snapshot_invariants(&candidate)?;

        self.commit_candidate(candidate);
        let digest_after = Self::compute_snapshot_digest(&self.state);
        let operation = match request.edge {
            TrimEdge::Head => EditOperationKind::TrimHead,
            TrimEdge::Tail => EditOperationKind::TrimTail,
        };
        Ok(EditSummary {
            operation,
            affected_clips,
            affected_tracks,
            applied_delta_frames: applied_delta,
            clamped: false,
            snapped_to_grid: snapped_grid,
            snapped_to_zero_crossing: snapped_zero,
            rebuilt_crossfades,
            revision_before,
            revision_after: self.state.revision,
            digest_before,
            digest_after,
        })
    }

    pub fn undo(&mut self) -> Result<HistoryTransition, TimelineEditError> {
        let previous = self
            .undo_stack
            .pop()
            .ok_or(TimelineEditError::EmptyUndoStack)?;
        let revision_before = self.state.revision;
        let digest_before = Self::compute_snapshot_digest(&self.state);
        let current = std::mem::replace(&mut self.state, previous);
        self.redo_stack.push(current);
        let revision_after = self.state.revision;
        let digest_after = Self::compute_snapshot_digest(&self.state);
        Ok(HistoryTransition {
            revision_before,
            revision_after,
            digest_before,
            digest_after,
            remaining_undo: self.undo_stack.len(),
            remaining_redo: self.redo_stack.len(),
        })
    }

    pub fn redo(&mut self) -> Result<HistoryTransition, TimelineEditError> {
        let next = self
            .redo_stack
            .pop()
            .ok_or(TimelineEditError::EmptyRedoStack)?;
        let revision_before = self.state.revision;
        let digest_before = Self::compute_snapshot_digest(&self.state);
        let current = std::mem::replace(&mut self.state, next);
        self.undo_stack.push(current);
        let revision_after = self.state.revision;
        let digest_after = Self::compute_snapshot_digest(&self.state);
        Ok(HistoryTransition {
            revision_before,
            revision_after,
            digest_before,
            digest_after,
            remaining_undo: self.undo_stack.len(),
            remaining_redo: self.redo_stack.len(),
        })
    }

    fn commit_candidate(&mut self, mut candidate: TimelineSnapshot) {
        let previous = self.state.clone();
        candidate.revision = previous.revision.saturating_add(1);
        self.undo_stack.push(previous);
        if self.state.policy.max_undo_depth > 0
            && self.undo_stack.len() > self.state.policy.max_undo_depth
        {
            let overflow = self.undo_stack.len() - self.state.policy.max_undo_depth;
            self.undo_stack.drain(0..overflow);
        }
        self.redo_stack.clear();
        self.state = candidate;
    }

    fn ensure_unlocked(
        snapshot: &TimelineSnapshot,
        clip: &TimelineClip,
    ) -> Result<(), TimelineEditError> {
        let track = snapshot
            .tracks
            .get(&clip.track_id)
            .ok_or(TimelineEditError::TrackNotFound(clip.track_id))?;
        if track.locked {
            return Err(TimelineEditError::TrackLocked(track.id));
        }
        if clip.locked {
            return Err(TimelineEditError::ClipLocked(clip.id));
        }
        Ok(())
    }

    fn apply_slip_single(
        snapshot: &mut TimelineSnapshot,
        clip_id: ClipId,
        delta_source_frames: i64,
        sync_policy: SyncPointPolicy,
    ) -> Result<(i64, bool), TimelineEditError> {
        let clip = snapshot
            .clips
            .get(&clip_id)
            .cloned()
            .ok_or(TimelineEditError::ClipNotFound(clip_id))?;
        Self::ensure_unlocked(snapshot, &clip)?;
        let source = snapshot
            .sources
            .get(&clip.source_id)
            .ok_or(TimelineEditError::SourceNotFound(clip.source_id))?;

        let max_offset = source.total_frames.saturating_sub(clip.duration_frames);
        let head_handle = clip.head_handle_frames();
        let tail_handle = clip.tail_handle_frames(source.total_frames);

        let (new_offset, applied_delta, clamped) = if delta_source_frames >= 0 {
            let requested = delta_source_frames as u64;
            if requested > tail_handle {
                if snapshot.policy.clamp_slip_to_handles {
                    let applied = i64::try_from(tail_handle)
                        .map_err(|_| TimelineEditError::ArithmeticOverflow)?;
                    (max_offset, applied, true)
                } else {
                    return Err(TimelineEditError::SourceHandleExhausted {
                        clip_id,
                        available_frames: tail_handle,
                        requested_frames: requested,
                    });
                }
            } else {
                let offset = clip
                    .source_offset_frames
                    .checked_add(requested)
                    .ok_or(TimelineEditError::ArithmeticOverflow)?;
                (offset, delta_source_frames, false)
            }
        } else {
            let requested = delta_source_frames.unsigned_abs();
            if requested > head_handle {
                if snapshot.policy.clamp_slip_to_handles {
                    let applied_mag = i64::try_from(head_handle)
                        .map_err(|_| TimelineEditError::ArithmeticOverflow)?;
                    (0, -applied_mag, true)
                } else {
                    return Err(TimelineEditError::SourceHandleExhausted {
                        clip_id,
                        available_frames: head_handle,
                        requested_frames: requested,
                    });
                }
            } else {
                (
                    clip.source_offset_frames - requested,
                    delta_source_frames,
                    false,
                )
            }
        };

        let old_sync_source = clip.sync_point_source_frame();
        let old_sync_timeline = clip.sync_point_timeline_frame();
        let mut updated = clip.clone();
        updated.source_offset_frames = new_offset;
        updated.sync_point_offset_frames = Self::recompute_sync_point(
            &clip,
            &updated,
            old_sync_timeline,
            old_sync_source,
            sync_policy,
        )?;
        snapshot.clips.insert(clip_id, updated);
        Ok((applied_delta, clamped))
    }

    fn apply_slide_single(
        snapshot: &mut TimelineSnapshot,
        clip_id: ClipId,
        delta_timeline_frames: i64,
        sync_policy: SyncPointPolicy,
    ) -> Result<BTreeSet<ClipId>, TimelineEditError> {
        let clip = snapshot
            .clips
            .get(&clip_id)
            .cloned()
            .ok_or(TimelineEditError::ClipNotFound(clip_id))?;
        Self::ensure_unlocked(snapshot, &clip)?;

        let new_start =
            Self::checked_shift_u64(clip.timeline_start_frame, delta_timeline_frames, clip_id)?;
        let mut affected = BTreeSet::new();
        affected.insert(clip_id);

        let ordered = Self::sorted_track_clips(snapshot, clip.track_id);
        let pos = ordered
            .iter()
            .position(|item| item.id == clip_id)
            .ok_or(TimelineEditError::ClipNotFound(clip_id))?;

        let left_neighbor = if pos > 0 {
            let candidate_left = ordered[pos - 1];
            if candidate_left.timeline_end_frame() == clip.timeline_start_frame {
                Some(candidate_left.clone())
            } else {
                None
            }
        } else {
            None
        };

        let right_neighbor = if pos + 1 < ordered.len() {
            let candidate_right = ordered[pos + 1];
            if candidate_right.timeline_start_frame == clip.timeline_end_frame() {
                Some(candidate_right.clone())
            } else {
                None
            }
        } else {
            None
        };

        if let Some(left) = left_neighbor {
            Self::ensure_unlocked(snapshot, &left)?;
            let left_source = snapshot
                .sources
                .get(&left.source_id)
                .ok_or(TimelineEditError::SourceNotFound(left.source_id))?;
            let mut updated_left = left.clone();
            if delta_timeline_frames >= 0 {
                let extend = delta_timeline_frames as u64;
                let tail_handle = left.tail_handle_frames(left_source.total_frames);
                if extend > tail_handle {
                    return Err(TimelineEditError::SourceHandleExhausted {
                        clip_id: left.id,
                        available_frames: tail_handle,
                        requested_frames: extend,
                    });
                }
                updated_left.duration_frames = left
                    .duration_frames
                    .checked_add(extend)
                    .ok_or(TimelineEditError::ArithmeticOverflow)?;
            } else {
                let shrink = delta_timeline_frames.unsigned_abs();
                let resulting = left.duration_frames.saturating_sub(shrink);
                if shrink > left.duration_frames
                    || resulting < snapshot.policy.min_clip_duration_frames
                {
                    return Err(TimelineEditError::MinClipDurationViolated {
                        clip_id: left.id,
                        resulting_frames: resulting,
                        min_frames: snapshot.policy.min_clip_duration_frames,
                    });
                }
                updated_left.duration_frames = resulting;
            }
            updated_left.sync_point_offset_frames = Self::recompute_sync_point(
                &left,
                &updated_left,
                left.sync_point_timeline_frame(),
                left.sync_point_source_frame(),
                sync_policy,
            )?;
            affected.insert(left.id);
            snapshot.clips.insert(left.id, updated_left);
        }

        if let Some(right) = right_neighbor {
            Self::ensure_unlocked(snapshot, &right)?;
            let mut updated_right = right.clone();
            if delta_timeline_frames >= 0 {
                let shrink = delta_timeline_frames as u64;
                let resulting = right.duration_frames.saturating_sub(shrink);
                if shrink > right.duration_frames
                    || resulting < snapshot.policy.min_clip_duration_frames
                {
                    return Err(TimelineEditError::MinClipDurationViolated {
                        clip_id: right.id,
                        resulting_frames: resulting,
                        min_frames: snapshot.policy.min_clip_duration_frames,
                    });
                }
                updated_right.timeline_start_frame = right
                    .timeline_start_frame
                    .checked_add(shrink)
                    .ok_or(TimelineEditError::ArithmeticOverflow)?;
                updated_right.source_offset_frames = right
                    .source_offset_frames
                    .checked_add(shrink)
                    .ok_or(TimelineEditError::ArithmeticOverflow)?;
                updated_right.duration_frames = resulting;
            } else {
                let extend = delta_timeline_frames.unsigned_abs();
                let head_handle = right.head_handle_frames();
                if extend > head_handle {
                    return Err(TimelineEditError::SourceHandleExhausted {
                        clip_id: right.id,
                        available_frames: head_handle,
                        requested_frames: extend,
                    });
                }
                if extend > right.timeline_start_frame {
                    return Err(TimelineEditError::TimelineStartUnderflow { clip_id: right.id });
                }
                updated_right.timeline_start_frame = right.timeline_start_frame - extend;
                updated_right.source_offset_frames = right.source_offset_frames - extend;
                updated_right.duration_frames = right
                    .duration_frames
                    .checked_add(extend)
                    .ok_or(TimelineEditError::ArithmeticOverflow)?;
            }
            updated_right.sync_point_offset_frames = Self::recompute_sync_point(
                &right,
                &updated_right,
                right.sync_point_timeline_frame(),
                right.sync_point_source_frame(),
                sync_policy,
            )?;
            affected.insert(right.id);
            snapshot.clips.insert(right.id, updated_right);
        }

        let mut updated_clip = clip.clone();
        updated_clip.timeline_start_frame = new_start;
        updated_clip.sync_point_offset_frames = Self::recompute_sync_point(
            &clip,
            &updated_clip,
            clip.sync_point_timeline_frame(),
            clip.sync_point_source_frame(),
            sync_policy,
        )?;
        snapshot.clips.insert(clip_id, updated_clip);
        Ok(affected)
    }

    fn apply_roll_single(
        snapshot: &mut TimelineSnapshot,
        left_clip_id: ClipId,
        right_clip_id: ClipId,
        delta_seam_frames: i64,
        sync_policy: SyncPointPolicy,
    ) -> Result<(), TimelineEditError> {
        let left = snapshot
            .clips
            .get(&left_clip_id)
            .cloned()
            .ok_or(TimelineEditError::ClipNotFound(left_clip_id))?;
        let right = snapshot
            .clips
            .get(&right_clip_id)
            .cloned()
            .ok_or(TimelineEditError::ClipNotFound(right_clip_id))?;

        if left.track_id != right.track_id {
            return Err(TimelineEditError::ClipsNotOnSameTrack {
                left_clip_id,
                right_clip_id,
            });
        }
        if left.timeline_end_frame() != right.timeline_start_frame {
            return Err(TimelineEditError::ClipsNotAdjacent {
                left_clip_id,
                right_clip_id,
            });
        }

        Self::ensure_unlocked(snapshot, &left)?;
        Self::ensure_unlocked(snapshot, &right)?;

        let left_source = snapshot
            .sources
            .get(&left.source_id)
            .ok_or(TimelineEditError::SourceNotFound(left.source_id))?;

        let mut updated_left = left.clone();
        let mut updated_right = right.clone();

        if delta_seam_frames >= 0 {
            let shift = delta_seam_frames as u64;
            let left_tail_handle = left.tail_handle_frames(left_source.total_frames);
            if shift > left_tail_handle {
                return Err(TimelineEditError::SourceHandleExhausted {
                    clip_id: left.id,
                    available_frames: left_tail_handle,
                    requested_frames: shift,
                });
            }
            let right_resulting = right.duration_frames.saturating_sub(shift);
            if shift > right.duration_frames
                || right_resulting < snapshot.policy.min_clip_duration_frames
            {
                return Err(TimelineEditError::MinClipDurationViolated {
                    clip_id: right.id,
                    resulting_frames: right_resulting,
                    min_frames: snapshot.policy.min_clip_duration_frames,
                });
            }
            updated_left.duration_frames = left
                .duration_frames
                .checked_add(shift)
                .ok_or(TimelineEditError::ArithmeticOverflow)?;
            updated_right.timeline_start_frame = right
                .timeline_start_frame
                .checked_add(shift)
                .ok_or(TimelineEditError::ArithmeticOverflow)?;
            updated_right.source_offset_frames = right
                .source_offset_frames
                .checked_add(shift)
                .ok_or(TimelineEditError::ArithmeticOverflow)?;
            updated_right.duration_frames = right_resulting;
        } else {
            let shift = delta_seam_frames.unsigned_abs();
            let left_resulting = left.duration_frames.saturating_sub(shift);
            if shift > left.duration_frames
                || left_resulting < snapshot.policy.min_clip_duration_frames
            {
                return Err(TimelineEditError::MinClipDurationViolated {
                    clip_id: left.id,
                    resulting_frames: left_resulting,
                    min_frames: snapshot.policy.min_clip_duration_frames,
                });
            }
            let right_head_handle = right.head_handle_frames();
            if shift > right_head_handle {
                return Err(TimelineEditError::SourceHandleExhausted {
                    clip_id: right.id,
                    available_frames: right_head_handle,
                    requested_frames: shift,
                });
            }
            if shift > right.timeline_start_frame {
                return Err(TimelineEditError::TimelineStartUnderflow { clip_id: right.id });
            }
            updated_left.duration_frames = left_resulting;
            updated_right.timeline_start_frame = right.timeline_start_frame - shift;
            updated_right.source_offset_frames = right.source_offset_frames - shift;
            updated_right.duration_frames = right
                .duration_frames
                .checked_add(shift)
                .ok_or(TimelineEditError::ArithmeticOverflow)?;
        }

        updated_left.sync_point_offset_frames = Self::recompute_sync_point(
            &left,
            &updated_left,
            left.sync_point_timeline_frame(),
            left.sync_point_source_frame(),
            sync_policy,
        )?;
        updated_right.sync_point_offset_frames = Self::recompute_sync_point(
            &right,
            &updated_right,
            right.sync_point_timeline_frame(),
            right.sync_point_source_frame(),
            sync_policy,
        )?;

        snapshot.clips.insert(left.id, updated_left);
        snapshot.clips.insert(right.id, updated_right);
        Ok(())
    }

    fn apply_trim_single(
        snapshot: &mut TimelineSnapshot,
        clip_id: ClipId,
        edge: TrimEdge,
        delta_frames: i64,
        sync_policy: SyncPointPolicy,
        snap: SnapConfig,
    ) -> Result<(i64, bool, bool), TimelineEditError> {
        let clip = snapshot
            .clips
            .get(&clip_id)
            .cloned()
            .ok_or(TimelineEditError::ClipNotFound(clip_id))?;
        Self::ensure_unlocked(snapshot, &clip)?;
        let source = snapshot
            .sources
            .get(&clip.source_id)
            .cloned()
            .ok_or(TimelineEditError::SourceNotFound(clip.source_id))?;

        let mut snapped_grid = false;
        let mut snapped_zero = false;
        let mut updated = clip.clone();

        let applied_delta = match edge {
            TrimEdge::Head => {
                let raw_start =
                    Self::checked_shift_u64(clip.timeline_start_frame, delta_frames, clip_id)?;
                let mut target_start = raw_start;
                if let Some(grid) = snap.grid_interval_frames {
                    if grid == 0 {
                        return Err(TimelineEditError::InvalidSnapGrid);
                    }
                    let snapped = Self::snap_to_grid(target_start, grid)?;
                    snapped_grid = snapped != target_start;
                    target_start = snapped;
                }
                let mut effective_delta =
                    Self::signed_diff_u64(target_start, clip.timeline_start_frame)?;
                let mut candidate_source_offset =
                    Self::checked_source_head_shift(&clip, effective_delta)?;

                if let Some(radius) = snap.zero_crossing_radius_frames {
                    if let Some(zc_frame) =
                        source.nearest_zero_crossing(candidate_source_offset, radius)
                    {
                        let zc_shift = Self::signed_diff_u64(zc_frame, candidate_source_offset)?;
                        target_start = Self::checked_shift_u64(target_start, zc_shift, clip_id)?;
                        candidate_source_offset = zc_frame;
                        effective_delta =
                            Self::signed_diff_u64(target_start, clip.timeline_start_frame)?;
                        snapped_zero = zc_shift != 0;
                    } else if snap.require_zero_crossing_hit {
                        return Err(TimelineEditError::ZeroCrossingNotFound {
                            clip_id,
                            target_source_frame: candidate_source_offset,
                            radius_frames: radius,
                        });
                    }
                }

                let timeline_end = clip.timeline_end_frame();
                if target_start >= timeline_end {
                    return Err(TimelineEditError::MinClipDurationViolated {
                        clip_id,
                        resulting_frames: 0,
                        min_frames: snapshot.policy.min_clip_duration_frames,
                    });
                }
                let new_duration = timeline_end - target_start;
                if new_duration < snapshot.policy.min_clip_duration_frames {
                    return Err(TimelineEditError::MinClipDurationViolated {
                        clip_id,
                        resulting_frames: new_duration,
                        min_frames: snapshot.policy.min_clip_duration_frames,
                    });
                }
                if candidate_source_offset
                    .checked_add(new_duration)
                    .ok_or(TimelineEditError::ArithmeticOverflow)?
                    > source.total_frames
                {
                    return Err(TimelineEditError::SourceHandleExhausted {
                        clip_id,
                        available_frames: clip.head_handle_frames(),
                        requested_frames: effective_delta.unsigned_abs(),
                    });
                }

                updated.timeline_start_frame = target_start;
                updated.source_offset_frames = candidate_source_offset;
                updated.duration_frames = new_duration;
                effective_delta
            }
            TrimEdge::Tail => {
                let old_end = clip.timeline_end_frame();
                let raw_end = Self::checked_shift_u64(old_end, delta_frames, clip_id)?;
                let mut target_end = raw_end;
                if let Some(grid) = snap.grid_interval_frames {
                    if grid == 0 {
                        return Err(TimelineEditError::InvalidSnapGrid);
                    }
                    let snapped = Self::snap_to_grid(target_end, grid)?;
                    snapped_grid = snapped != target_end;
                    target_end = snapped;
                }
                if target_end <= clip.timeline_start_frame {
                    return Err(TimelineEditError::MinClipDurationViolated {
                        clip_id,
                        resulting_frames: 0,
                        min_frames: snapshot.policy.min_clip_duration_frames,
                    });
                }
                let mut new_duration = target_end - clip.timeline_start_frame;
                let mut candidate_source_end = clip
                    .source_offset_frames
                    .checked_add(new_duration)
                    .ok_or(TimelineEditError::ArithmeticOverflow)?;
                if candidate_source_end > source.total_frames {
                    let tail_handle = clip.tail_handle_frames(source.total_frames);
                    let requested = new_duration.saturating_sub(clip.duration_frames);
                    return Err(TimelineEditError::SourceHandleExhausted {
                        clip_id,
                        available_frames: tail_handle,
                        requested_frames: requested,
                    });
                }

                if let Some(radius) = snap.zero_crossing_radius_frames {
                    if let Some(zc_frame) =
                        source.nearest_zero_crossing(candidate_source_end, radius)
                    {
                        let zc_shift = Self::signed_diff_u64(zc_frame, candidate_source_end)?;
                        target_end = Self::checked_shift_u64(target_end, zc_shift, clip_id)?;
                        if target_end <= clip.timeline_start_frame {
                            return Err(TimelineEditError::MinClipDurationViolated {
                                clip_id,
                                resulting_frames: 0,
                                min_frames: snapshot.policy.min_clip_duration_frames,
                            });
                        }
                        new_duration = target_end - clip.timeline_start_frame;
                        candidate_source_end = zc_frame;
                        snapped_zero = zc_shift != 0;
                    } else if snap.require_zero_crossing_hit {
                        return Err(TimelineEditError::ZeroCrossingNotFound {
                            clip_id,
                            target_source_frame: candidate_source_end,
                            radius_frames: radius,
                        });
                    }
                }

                if new_duration < snapshot.policy.min_clip_duration_frames {
                    return Err(TimelineEditError::MinClipDurationViolated {
                        clip_id,
                        resulting_frames: new_duration,
                        min_frames: snapshot.policy.min_clip_duration_frames,
                    });
                }
                if candidate_source_end > source.total_frames {
                    return Err(TimelineEditError::SourceHandleExhausted {
                        clip_id,
                        available_frames: clip.tail_handle_frames(source.total_frames),
                        requested_frames: candidate_source_end
                            .saturating_sub(clip.source_end_frame()),
                    });
                }

                updated.duration_frames = new_duration;
                Self::signed_diff_u64(target_end, old_end)?
            }
        };

        updated.sync_point_offset_frames = Self::recompute_sync_point(
            &clip,
            &updated,
            clip.sync_point_timeline_frame(),
            clip.sync_point_source_frame(),
            sync_policy,
        )?;
        snapshot.clips.insert(clip_id, updated);
        Ok((applied_delta, snapped_grid, snapped_zero))
    }

    fn checked_source_head_shift(
        clip: &TimelineClip,
        effective_delta: i64,
    ) -> Result<u64, TimelineEditError> {
        if effective_delta >= 0 {
            clip.source_offset_frames
                .checked_add(effective_delta as u64)
                .ok_or(TimelineEditError::ArithmeticOverflow)
        } else {
            let extend = effective_delta.unsigned_abs();
            let head_handle = clip.head_handle_frames();
            if extend > head_handle {
                return Err(TimelineEditError::SourceHandleExhausted {
                    clip_id: clip.id,
                    available_frames: head_handle,
                    requested_frames: extend,
                });
            }
            Ok(clip.source_offset_frames - extend)
        }
    }

    fn recompute_sync_point(
        old_clip: &TimelineClip,
        new_clip: &TimelineClip,
        old_sync_timeline: u64,
        old_sync_source: u64,
        policy: SyncPointPolicy,
    ) -> Result<u64, TimelineEditError> {
        match policy {
            SyncPointPolicy::PreserveTimelinePosition => {
                if old_sync_timeline < new_clip.timeline_start_frame {
                    return Err(TimelineEditError::SyncPointOutOfBounds {
                        clip_id: new_clip.id,
                        offset_frames: 0,
                        duration_frames: new_clip.duration_frames,
                    });
                }
                let offset = old_sync_timeline - new_clip.timeline_start_frame;
                if offset > new_clip.duration_frames {
                    return Err(TimelineEditError::SyncPointOutOfBounds {
                        clip_id: new_clip.id,
                        offset_frames: offset,
                        duration_frames: new_clip.duration_frames,
                    });
                }
                Ok(offset)
            }
            SyncPointPolicy::FollowClipStart => {
                let offset = old_clip.sync_point_offset_frames;
                if offset > new_clip.duration_frames {
                    return Err(TimelineEditError::SyncPointOutOfBounds {
                        clip_id: new_clip.id,
                        offset_frames: offset,
                        duration_frames: new_clip.duration_frames,
                    });
                }
                Ok(offset)
            }
            SyncPointPolicy::FollowSourceFrame => {
                if old_sync_source < new_clip.source_offset_frames {
                    return Err(TimelineEditError::SyncPointOutOfBounds {
                        clip_id: new_clip.id,
                        offset_frames: 0,
                        duration_frames: new_clip.duration_frames,
                    });
                }
                let offset = old_sync_source - new_clip.source_offset_frames;
                if offset > new_clip.duration_frames {
                    return Err(TimelineEditError::SyncPointOutOfBounds {
                        clip_id: new_clip.id,
                        offset_frames: offset,
                        duration_frames: new_clip.duration_frames,
                    });
                }
                Ok(offset)
            }
            SyncPointPolicy::ClampInsideClip => {
                let clamped = old_sync_timeline
                    .saturating_sub(new_clip.timeline_start_frame)
                    .min(new_clip.duration_frames);
                Ok(clamped)
            }
        }
    }

    fn enabled_group_siblings(
        snapshot: &TimelineSnapshot,
        track_id: TrackId,
    ) -> Option<(GroupId, BTreeSet<TrackId>)> {
        let track = snapshot.tracks.get(&track_id)?;
        let group_id = track.group_id?;
        let group = snapshot.groups.get(&group_id)?;
        if !group.enabled {
            return None;
        }
        let mut siblings = group.member_tracks.clone();
        siblings.remove(&track_id);
        Some((group_id, siblings))
    }

    fn find_aligned_clip(
        snapshot: &TimelineSnapshot,
        track_id: TrackId,
        timeline_start: u64,
    ) -> Option<ClipId> {
        snapshot
            .clips
            .values()
            .find(|clip| clip.track_id == track_id && clip.timeline_start_frame == timeline_start)
            .map(|clip| clip.id)
    }

    fn find_edge_aligned_clip(
        snapshot: &TimelineSnapshot,
        track_id: TrackId,
        edge: TrimEdge,
        anchor_timeline: u64,
    ) -> Option<ClipId> {
        snapshot
            .clips
            .values()
            .find(|clip| {
                if clip.track_id != track_id {
                    return false;
                }
                match edge {
                    TrimEdge::Head => clip.timeline_start_frame == anchor_timeline,
                    TrimEdge::Tail => clip.timeline_end_frame() == anchor_timeline,
                }
            })
            .map(|clip| clip.id)
    }

    fn find_seam_pair(
        snapshot: &TimelineSnapshot,
        track_id: TrackId,
        seam_frame: u64,
    ) -> Option<(ClipId, ClipId)> {
        let ordered = Self::sorted_track_clips(snapshot, track_id);
        for pair in ordered.windows(2) {
            if pair[0].timeline_end_frame() == seam_frame
                && pair[1].timeline_start_frame == seam_frame
            {
                return Some((pair[0].id, pair[1].id));
            }
        }
        None
    }

    fn sorted_track_clips(snapshot: &TimelineSnapshot, track_id: TrackId) -> Vec<&TimelineClip> {
        let mut list: Vec<&TimelineClip> = snapshot
            .clips
            .values()
            .filter(|clip| clip.track_id == track_id)
            .collect();
        list.sort_by_key(|clip| (clip.timeline_start_frame, clip.id));
        list
    }

    fn rebuild_crossfades_for_tracks(
        snapshot: &mut TimelineSnapshot,
        tracks: &BTreeSet<TrackId>,
    ) -> usize {
        if !snapshot.policy.auto_rebuild_crossfades {
            snapshot.crossfades.retain(|_, seam| {
                if !tracks.contains(&seam.track_id) {
                    return true;
                }
                let (Some(left), Some(right)) = (
                    snapshot.clips.get(&seam.left_clip_id),
                    snapshot.clips.get(&seam.right_clip_id),
                ) else {
                    return false;
                };
                left.track_id == seam.track_id
                    && right.track_id == seam.track_id
                    && left.timeline_end_frame() == right.timeline_start_frame
                    && seam.seam_frame == right.timeline_start_frame
                    && seam.length_frames <= left.duration_frames.min(right.duration_frames)
            });
            return 0;
        }
        snapshot
            .crossfades
            .retain(|_, seam| !tracks.contains(&seam.track_id));
        let mut rebuilt = 0usize;
        for &track_id in tracks {
            let ordered = Self::sorted_track_clips(snapshot, track_id);
            let pairs: Vec<(ClipId, ClipId, u64, u64)> = ordered
                .windows(2)
                .filter_map(|pair| {
                    let left = pair[0];
                    let right = pair[1];
                    if left.timeline_end_frame() == right.timeline_start_frame {
                        let max_len = left
                            .duration_frames
                            .min(right.duration_frames)
                            .min(snapshot.policy.default_crossfade_frames);
                        if max_len > 0 {
                            return Some((left.id, right.id, right.timeline_start_frame, max_len));
                        }
                    }
                    None
                })
                .collect();
            for (left_id, right_id, seam_frame, length_frames) in pairs {
                snapshot.crossfades.insert(
                    (left_id, right_id),
                    CrossfadeSeam {
                        track_id,
                        left_clip_id: left_id,
                        right_clip_id: right_id,
                        seam_frame,
                        length_frames,
                        curve: snapshot.policy.default_crossfade_curve,
                    },
                );
                rebuilt += 1;
            }
        }
        rebuilt
    }

    fn verify_snapshot_invariants(snapshot: &TimelineSnapshot) -> Result<(), TimelineEditError> {
        for group in snapshot.groups.values() {
            for &track_id in &group.member_tracks {
                if !snapshot.tracks.contains_key(&track_id) {
                    return Err(TimelineEditError::TrackNotFound(track_id));
                }
            }
        }

        let mut clips_by_track: BTreeMap<TrackId, Vec<&TimelineClip>> = BTreeMap::new();
        for clip in snapshot.clips.values() {
            if !snapshot.tracks.contains_key(&clip.track_id) {
                return Err(TimelineEditError::TrackNotFound(clip.track_id));
            }
            let source = snapshot
                .sources
                .get(&clip.source_id)
                .ok_or(TimelineEditError::SourceNotFound(clip.source_id))?;
            if clip.duration_frames < snapshot.policy.min_clip_duration_frames {
                return Err(TimelineEditError::MinClipDurationViolated {
                    clip_id: clip.id,
                    resulting_frames: clip.duration_frames,
                    min_frames: snapshot.policy.min_clip_duration_frames,
                });
            }
            let source_end = clip
                .source_offset_frames
                .checked_add(clip.duration_frames)
                .ok_or(TimelineEditError::ArithmeticOverflow)?;
            if source_end > source.total_frames {
                return Err(TimelineEditError::SourceHandleExhausted {
                    clip_id: clip.id,
                    available_frames: source
                        .total_frames
                        .saturating_sub(clip.source_offset_frames),
                    requested_frames: clip.duration_frames,
                });
            }
            if clip.sync_point_offset_frames > clip.duration_frames {
                return Err(TimelineEditError::SyncPointOutOfBounds {
                    clip_id: clip.id,
                    offset_frames: clip.sync_point_offset_frames,
                    duration_frames: clip.duration_frames,
                });
            }
            clips_by_track.entry(clip.track_id).or_default().push(clip);
        }

        if !snapshot.policy.allow_overlap {
            for (track_id, mut list) in clips_by_track {
                list.sort_by_key(|clip| (clip.timeline_start_frame, clip.id));
                for pair in list.windows(2) {
                    let left = pair[0];
                    let right = pair[1];
                    let left_end = left.timeline_end_frame();
                    if left_end > right.timeline_start_frame {
                        return Err(TimelineEditError::OverlapDetected {
                            track_id,
                            left_clip_id: left.id,
                            right_clip_id: right.id,
                            overlap_frames: left_end - right.timeline_start_frame,
                        });
                    }
                }
            }
        }

        for seam in snapshot.crossfades.values() {
            let left = snapshot.clips.get(&seam.left_clip_id).ok_or(
                TimelineEditError::InvalidCrossfadeSeam {
                    left_clip_id: seam.left_clip_id,
                    right_clip_id: seam.right_clip_id,
                },
            )?;
            let right = snapshot.clips.get(&seam.right_clip_id).ok_or(
                TimelineEditError::InvalidCrossfadeSeam {
                    left_clip_id: seam.left_clip_id,
                    right_clip_id: seam.right_clip_id,
                },
            )?;
            if left.track_id != seam.track_id
                || right.track_id != seam.track_id
                || left.timeline_end_frame() != right.timeline_start_frame
                || seam.seam_frame != right.timeline_start_frame
                || seam.length_frames > left.duration_frames.min(right.duration_frames)
            {
                return Err(TimelineEditError::InvalidCrossfadeSeam {
                    left_clip_id: seam.left_clip_id,
                    right_clip_id: seam.right_clip_id,
                });
            }
        }

        Ok(())
    }

    fn snap_to_grid(frame: u64, grid: u64) -> Result<u64, TimelineEditError> {
        let remainder = frame % grid;
        let down = frame - remainder;
        if remainder.saturating_mul(2) < grid {
            Ok(down)
        } else {
            down.checked_add(grid)
                .ok_or(TimelineEditError::ArithmeticOverflow)
        }
    }

    fn checked_shift_u64(base: u64, delta: i64, clip_id: ClipId) -> Result<u64, TimelineEditError> {
        if delta >= 0 {
            base.checked_add(delta as u64)
                .ok_or(TimelineEditError::ArithmeticOverflow)
        } else {
            let sub = delta.unsigned_abs();
            if sub > base {
                return Err(TimelineEditError::TimelineStartUnderflow { clip_id });
            }
            Ok(base - sub)
        }
    }

    fn signed_diff_u64(a: u64, b: u64) -> Result<i64, TimelineEditError> {
        if a >= b {
            i64::try_from(a - b).map_err(|_| TimelineEditError::ArithmeticOverflow)
        } else {
            let mag = i64::try_from(b - a).map_err(|_| TimelineEditError::ArithmeticOverflow)?;
            Ok(-mag)
        }
    }

    fn compute_snapshot_digest(snapshot: &TimelineSnapshot) -> u64 {
        let mut hash = FNV1A_OFFSET_BASIS;
        Self::fnv_u64(&mut hash, snapshot.policy.min_clip_duration_frames);
        Self::fnv_u64(&mut hash, snapshot.policy.default_crossfade_frames);
        Self::fnv_u8(
            &mut hash,
            Self::crossfade_curve_tag(snapshot.policy.default_crossfade_curve),
        );
        Self::fnv_u8(&mut hash, u8::from(snapshot.policy.allow_overlap));
        Self::fnv_u8(&mut hash, u8::from(snapshot.policy.clamp_slip_to_handles));
        Self::fnv_u8(&mut hash, u8::from(snapshot.policy.auto_rebuild_crossfades));

        for source in snapshot.sources.values() {
            Self::fnv_u64(&mut hash, source.id.0);
            Self::fnv_u64(&mut hash, source.total_frames);
            Self::fnv_u64(&mut hash, u64::from(source.sample_rate_hz));
            Self::fnv_u64(&mut hash, source.zero_crossings.len() as u64);
            for &point in &source.zero_crossings {
                Self::fnv_u64(&mut hash, point);
            }
        }

        for track in snapshot.tracks.values() {
            Self::fnv_u64(&mut hash, track.id.0);
            Self::fnv_bytes(&mut hash, track.name.as_bytes());
            Self::fnv_u8(&mut hash, u8::from(track.locked));
            Self::fnv_u64(&mut hash, track.group_id.map_or(0, |id| id.0));
        }

        for group in snapshot.groups.values() {
            Self::fnv_u64(&mut hash, group.id.0);
            Self::fnv_bytes(&mut hash, group.name.as_bytes());
            Self::fnv_u8(&mut hash, u8::from(group.enabled));
            for &member in &group.member_tracks {
                Self::fnv_u64(&mut hash, member.0);
            }
        }

        for clip in snapshot.clips.values() {
            Self::fnv_u64(&mut hash, clip.id.0);
            Self::fnv_u64(&mut hash, clip.track_id.0);
            Self::fnv_u64(&mut hash, clip.source_id.0);
            Self::fnv_u64(&mut hash, clip.timeline_start_frame);
            Self::fnv_u64(&mut hash, clip.duration_frames);
            Self::fnv_u64(&mut hash, clip.source_offset_frames);
            Self::fnv_u64(&mut hash, clip.sync_point_offset_frames);
            Self::fnv_u8(&mut hash, u8::from(clip.locked));
        }

        for seam in snapshot.crossfades.values() {
            Self::fnv_u64(&mut hash, seam.track_id.0);
            Self::fnv_u64(&mut hash, seam.left_clip_id.0);
            Self::fnv_u64(&mut hash, seam.right_clip_id.0);
            Self::fnv_u64(&mut hash, seam.seam_frame);
            Self::fnv_u64(&mut hash, seam.length_frames);
            Self::fnv_u8(&mut hash, Self::crossfade_curve_tag(seam.curve));
        }

        hash
    }

    fn crossfade_curve_tag(curve: CrossfadeCurve) -> u8 {
        match curve {
            CrossfadeCurve::Linear => 1,
            CrossfadeCurve::EqualPower => 2,
            CrossfadeCurve::SCurve => 3,
        }
    }

    fn fnv_u8(hash: &mut u64, byte: u8) {
        *hash ^= u64::from(byte);
        *hash = hash.wrapping_mul(FNV1A_PRIME);
    }

    fn fnv_u64(hash: &mut u64, value: u64) {
        for byte in value.to_le_bytes() {
            Self::fnv_u8(hash, byte);
        }
    }

    fn fnv_bytes(hash: &mut u64, bytes: &[u8]) {
        Self::fnv_u64(hash, bytes.len() as u64);
        for &byte in bytes {
            Self::fnv_u8(hash, byte);
        }
    }
}

#[cfg(test)]
mod tests;
