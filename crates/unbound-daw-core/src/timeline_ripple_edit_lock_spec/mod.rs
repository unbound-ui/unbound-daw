use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MAX_TRACKS: usize = 4_096;
const MAX_CLIPS: usize = 65_536;
const MAX_MARKERS: usize = 16_384;
const SPLIT_ID_OFFSET: u64 = 1_000_000;

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum RippleEditError {
    EmptyTrackList,
    InvalidTimeRange {
        start: u64,
        end: u64,
    },
    ZeroDurationInsert,
    DuplicateTrackId(u64),
    DuplicateClipId(u64),
    DuplicateMarkerId(u64),
    TrackNotFound(u64),
    ClipNotFound(u64),
    InvalidClipDuration {
        clip_id: u64,
    },
    ClipPositionOverflow {
        clip_id: u64,
    },
    MarkerPositionOverflow {
        marker_id: u64,
    },
    TimelinePositionOverflow,
    TrackLocked {
        track_id: u64,
        policy: LockKind,
    },
    SyncGroupBlockedByLock {
        group_id: u64,
        locked_track_id: u64,
    },
    AllTracksBlockedByLock,
    ClipOverlapAfterEdit {
        track_id: u64,
        first_clip_id: u64,
        second_clip_id: u64,
    },
    CrossfadeExceedsClip {
        clip_id: u64,
    },
    MaxItemsExceeded {
        kind: &'static str,
        limit: usize,
        actual: usize,
    },
    RippleModeOff,
    MissingAnchorTrack,
    InvalidSplitClipId(u64),
    InvalidOperationDelta,
}

impl fmt::Display for RippleEditError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyTrackList => write!(f, "轨道列表为空，无法执行波纹编辑"),
            Self::InvalidTimeRange { start, end } => {
                write!(f, "无效时间范围：起始时间 {start} 必须小于结束时间 {end}")
            }
            Self::ZeroDurationInsert => write!(f, "波纹插入时长必须大于零"),
            Self::DuplicateTrackId(id) => write!(f, "存在重复的轨道标识：{id}"),
            Self::DuplicateClipId(id) => write!(f, "存在重复的片段标识：{id}"),
            Self::DuplicateMarkerId(id) => write!(f, "存在重复的标记标识：{id}"),
            Self::TrackNotFound(id) => write!(f, "未找到指定轨道：{id}"),
            Self::ClipNotFound(id) => write!(f, "未找到指定片段：{id}"),
            Self::InvalidClipDuration { clip_id } => {
                write!(f, "片段 {clip_id} 的时长必须大于零")
            }
            Self::ClipPositionOverflow { clip_id } => {
                write!(f, "片段 {clip_id} 的时间位置计算发生溢出")
            }
            Self::MarkerPositionOverflow { marker_id } => {
                write!(f, "标记 {marker_id} 的时间位置计算发生溢出")
            }
            Self::TimelinePositionOverflow => write!(f, "时间线位置计算发生溢出"),
            Self::TrackLocked { track_id, policy } => {
                write!(
                    f,
                    "轨道 {track_id} 处于{}状态，禁止执行波纹编辑",
                    policy.label_zh()
                )
            }
            Self::SyncGroupBlockedByLock {
                group_id,
                locked_track_id,
            } => write!(
                f,
                "同步组 {group_id} 包含已锁定轨道 {locked_track_id}，波纹操作已中止"
            ),
            Self::AllTracksBlockedByLock => {
                write!(f, "所有受影响轨道均处于锁定状态，无法执行波纹编辑")
            }
            Self::ClipOverlapAfterEdit {
                track_id,
                first_clip_id,
                second_clip_id,
            } => write!(
                f,
                "编辑后轨道 {track_id} 内片段 {first_clip_id} 与片段 {second_clip_id} 发生重叠"
            ),
            Self::CrossfadeExceedsClip { clip_id } => {
                write!(f, "片段 {clip_id} 的淡入淡出长度之和超出片段时长")
            }
            Self::MaxItemsExceeded {
                kind,
                limit,
                actual,
            } => write!(f, "{kind}数量超过上限：允许最多 {limit}，实际为 {actual}"),
            Self::RippleModeOff => write!(f, "波纹模式当前为关闭状态，无法生成波纹编辑计划"),
            Self::MissingAnchorTrack => {
                write!(f, "单轨波纹模式或片段波纹操作需要指定有效的锚定轨道")
            }
            Self::InvalidSplitClipId(id) => write!(f, "无法为片段 {id} 分配不冲突的分割标识"),
            Self::InvalidOperationDelta => write!(f, "波纹偏移量不能为零或超出可表示范围"),
        }
    }
}

impl Error for RippleEditError {}

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum RippleMode {
    Off,
    SingleTrack,
    AllTracks,
    SyncGroup(u64),
}

impl RippleMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Off => "关闭",
            Self::SingleTrack => "单轨波纹",
            Self::AllTracks => "全轨波纹",
            Self::SyncGroup(_) => "同步组波纹",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum LockKind {
    Unlocked,
    SoftLock,
    HardLock,
    EditOnlyLock,
}

impl LockKind {
    pub fn is_locked(self) -> bool {
        !matches!(self, Self::Unlocked)
    }

    pub fn blocks_marker_sync(self) -> bool {
        matches!(self, Self::HardLock)
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Unlocked => "未锁定",
            Self::SoftLock => "软锁定",
            Self::HardLock => "硬锁定",
            Self::EditOnlyLock => "仅防编辑锁定",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum LockConflictPolicy {
    AbortOnLocked,
    SkipLockedTracks,
    BlockSyncGroup,
}

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum StraddlingClipPolicy {
    SplitAndShift,
    ShiftWholeIfStartsInOrAfter,
    TrimAndShift,
}

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum MarkerSyncPolicy {
    Ignore,
    FollowAll,
    FollowUnlockedOnly,
}

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum RippleOperation {
    DeleteRange { start: u64, end: u64 },
    InsertGap { at: u64, duration: u64 },
    RippleDeleteClip { clip_id: u64 },
    SlipGap { at: u64, delta: i64 },
}

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct TimeRange {
    pub start: u64,
    pub end: u64,
}

impl TimeRange {
    pub fn new(start: u64, end: u64) -> Result<Self, RippleEditError> {
        if start >= end {
            return Err(RippleEditError::InvalidTimeRange { start, end });
        }
        Ok(Self { start, end })
    }

    pub fn duration(self) -> u64 {
        self.end.saturating_sub(self.start)
    }

    pub fn contains_point(self, point: u64) -> bool {
        point >= self.start && point < self.end
    }

    pub fn overlaps(self, other: Self) -> bool {
        self.start < other.end && other.start < self.end
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TimelineTrackSpec {
    pub id: u64,
    pub name: String,
    pub lock: LockKind,
    pub sync_group: Option<u64>,
    pub allow_overlap: bool,
}

impl TimelineTrackSpec {
    pub fn new(id: u64, name: impl Into<String>, lock: LockKind) -> Self {
        Self {
            id,
            name: name.into(),
            lock,
            sync_group: None,
            allow_overlap: false,
        }
    }

    pub fn with_sync_group(mut self, group_id: u64) -> Self {
        self.sync_group = Some(group_id);
        self
    }

    pub fn with_allow_overlap(mut self, allow: bool) -> Self {
        self.allow_overlap = allow;
        self
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TimelineClipSpec {
    pub id: u64,
    pub track_id: u64,
    pub start: u64,
    pub duration: u64,
    pub fade_in: u64,
    pub fade_out: u64,
    pub source_offset: u64,
}

impl TimelineClipSpec {
    pub fn new(id: u64, track_id: u64, start: u64, duration: u64) -> Result<Self, RippleEditError> {
        if duration == 0 {
            return Err(RippleEditError::InvalidClipDuration { clip_id: id });
        }
        let clip = Self {
            id,
            track_id,
            start,
            duration,
            fade_in: 0,
            fade_out: 0,
            source_offset: 0,
        };
        let _ = clip.end()?;
        Ok(clip)
    }

    pub fn end(&self) -> Result<u64, RippleEditError> {
        self.start
            .checked_add(self.duration)
            .ok_or(RippleEditError::ClipPositionOverflow { clip_id: self.id })
    }

    pub fn time_range(&self) -> Result<TimeRange, RippleEditError> {
        let end = self.end()?;
        TimeRange::new(self.start, end)
    }

    pub fn validate(&self) -> Result<(), RippleEditError> {
        if self.duration == 0 {
            return Err(RippleEditError::InvalidClipDuration { clip_id: self.id });
        }
        let _ = self.end()?;
        let fade_sum = self
            .fade_in
            .checked_add(self.fade_out)
            .ok_or(RippleEditError::CrossfadeExceedsClip { clip_id: self.id })?;
        if fade_sum > self.duration {
            return Err(RippleEditError::CrossfadeExceedsClip { clip_id: self.id });
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TimelineMarkerSpec {
    pub id: u64,
    pub position: u64,
    pub locked: bool,
    pub label: String,
}

impl TimelineMarkerSpec {
    pub fn new(id: u64, position: u64, locked: bool, label: impl Into<String>) -> Self {
        Self {
            id,
            position,
            locked,
            label: label.into(),
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RipplePolicy {
    pub mode: RippleMode,
    pub lock_conflict: LockConflictPolicy,
    pub straddling: StraddlingClipPolicy,
    pub marker_sync: MarkerSyncPolicy,
    pub anchor_track_id: Option<u64>,
    pub preserve_crossfades: bool,
}

impl RipplePolicy {
    pub fn default_all_tracks() -> Self {
        Self {
            mode: RippleMode::AllTracks,
            lock_conflict: LockConflictPolicy::AbortOnLocked,
            straddling: StraddlingClipPolicy::SplitAndShift,
            marker_sync: MarkerSyncPolicy::FollowUnlockedOnly,
            anchor_track_id: None,
            preserve_crossfades: true,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TimelineSnapshot {
    pub tracks: Vec<TimelineTrackSpec>,
    pub clips: Vec<TimelineClipSpec>,
    pub markers: Vec<TimelineMarkerSpec>,
}

impl TimelineSnapshot {
    pub fn validate(&self) -> Result<(), RippleEditError> {
        if self.tracks.is_empty() {
            return Err(RippleEditError::EmptyTrackList);
        }
        if self.tracks.len() > MAX_TRACKS {
            return Err(RippleEditError::MaxItemsExceeded {
                kind: "轨道",
                limit: MAX_TRACKS,
                actual: self.tracks.len(),
            });
        }
        if self.clips.len() > MAX_CLIPS {
            return Err(RippleEditError::MaxItemsExceeded {
                kind: "片段",
                limit: MAX_CLIPS,
                actual: self.clips.len(),
            });
        }
        if self.markers.len() > MAX_MARKERS {
            return Err(RippleEditError::MaxItemsExceeded {
                kind: "标记",
                limit: MAX_MARKERS,
                actual: self.markers.len(),
            });
        }

        let mut track_ids = BTreeSet::new();
        for track in &self.tracks {
            if !track_ids.insert(track.id) {
                return Err(RippleEditError::DuplicateTrackId(track.id));
            }
        }

        let mut clip_ids = BTreeSet::new();
        for clip in &self.clips {
            if !track_ids.contains(&clip.track_id) {
                return Err(RippleEditError::TrackNotFound(clip.track_id));
            }
            if !clip_ids.insert(clip.id) {
                return Err(RippleEditError::DuplicateClipId(clip.id));
            }
            clip.validate()?;
        }

        let mut marker_ids = BTreeSet::new();
        for marker in &self.markers {
            if !marker_ids.insert(marker.id) {
                return Err(RippleEditError::DuplicateMarkerId(marker.id));
            }
        }

        Ok(())
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ClipMutation {
    Keep {
        clip_id: u64,
    },
    Shift {
        clip_id: u64,
        old_start: u64,
        new_start: u64,
        delta: i64,
    },
    Delete {
        clip_id: u64,
    },
    Trim {
        clip_id: u64,
        old_start: u64,
        old_duration: u64,
        new_start: u64,
        new_duration: u64,
        new_source_offset: u64,
        new_fade_in: u64,
        new_fade_out: u64,
    },
    Split {
        original_clip_id: u64,
        left: TimelineClipSpec,
        right: TimelineClipSpec,
    },
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum MarkerMutation {
    Keep {
        marker_id: u64,
    },
    Shift {
        marker_id: u64,
        old_pos: u64,
        new_pos: u64,
    },
    Delete {
        marker_id: u64,
    },
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SkippedTrackNotice {
    pub track_id: u64,
    pub lock: LockKind,
    pub reason: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RippleEditPlan {
    pub operation: RippleOperation,
    pub affected_tracks: Vec<u64>,
    pub skipped_tracks: Vec<SkippedTrackNotice>,
    pub clip_mutations: Vec<ClipMutation>,
    pub marker_mutations: Vec<MarkerMutation>,
    pub net_timeline_delta: i64,
    pub has_lock_conflicts: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RipplePlanSummary {
    pub shifted_clips: usize,
    pub deleted_clips: usize,
    pub trimmed_clips: usize,
    pub split_clips: usize,
    pub shifted_markers: usize,
    pub deleted_markers: usize,
    pub affected_track_count: usize,
    pub skipped_track_count: usize,
    pub net_delta: i64,
}

pub fn can_ripple_track(track: &TimelineTrackSpec) -> bool {
    !track.lock.is_locked()
}

pub fn inverse_operation_for_gap(
    at: u64,
    duration: u64,
) -> Result<RippleOperation, RippleEditError> {
    if duration == 0 {
        return Err(RippleEditError::ZeroDurationInsert);
    }
    let end = at
        .checked_add(duration)
        .ok_or(RippleEditError::TimelinePositionOverflow)?;
    Ok(RippleOperation::DeleteRange { start: at, end })
}

enum ResolvedOp {
    Delete(TimeRange),
    Insert { at: u64, duration: u64 },
}

fn resolve_operation(
    snapshot: &TimelineSnapshot,
    operation: RippleOperation,
) -> Result<(ResolvedOp, Option<u64>), RippleEditError> {
    match operation {
        RippleOperation::DeleteRange { start, end } => {
            Ok((ResolvedOp::Delete(TimeRange::new(start, end)?), None))
        }
        RippleOperation::InsertGap { at, duration } => {
            if duration == 0 {
                return Err(RippleEditError::ZeroDurationInsert);
            }
            let _ = at
                .checked_add(duration)
                .ok_or(RippleEditError::TimelinePositionOverflow)?;
            Ok((ResolvedOp::Insert { at, duration }, None))
        }
        RippleOperation::RippleDeleteClip { clip_id } => {
            let clip = snapshot
                .clips
                .iter()
                .find(|c| c.id == clip_id)
                .ok_or(RippleEditError::ClipNotFound(clip_id))?;
            Ok((ResolvedOp::Delete(clip.time_range()?), Some(clip.track_id)))
        }
        RippleOperation::SlipGap { at, delta } => {
            if delta == 0 || delta == i64::MIN {
                return Err(RippleEditError::InvalidOperationDelta);
            }
            if delta > 0 {
                let duration = delta as u64;
                let _ = at
                    .checked_add(duration)
                    .ok_or(RippleEditError::TimelinePositionOverflow)?;
                Ok((ResolvedOp::Insert { at, duration }, None))
            } else {
                let duration = (-delta) as u64;
                let end = at
                    .checked_add(duration)
                    .ok_or(RippleEditError::TimelinePositionOverflow)?;
                Ok((ResolvedOp::Delete(TimeRange::new(at, end)?), None))
            }
        }
    }
}

fn allocate_split_id(base_id: u64, used_ids: &mut BTreeSet<u64>) -> Result<u64, RippleEditError> {
    let mut candidate = base_id
        .checked_add(SPLIT_ID_OFFSET)
        .ok_or(RippleEditError::InvalidSplitClipId(base_id))?;
    let mut attempts = 0_usize;
    while !used_ids.insert(candidate) {
        attempts += 1;
        if attempts > MAX_CLIPS {
            return Err(RippleEditError::InvalidSplitClipId(base_id));
        }
        candidate = candidate
            .checked_add(1)
            .ok_or(RippleEditError::InvalidSplitClipId(base_id))?;
    }
    Ok(candidate)
}

fn clamp_fades(
    old_fade_in: u64,
    old_fade_out: u64,
    new_duration: u64,
    preserve: bool,
) -> (u64, u64) {
    if !preserve {
        return (0, 0);
    }
    let fade_in = old_fade_in.min(new_duration);
    let fade_out = old_fade_out.min(new_duration.saturating_sub(fade_in));
    (fade_in, fade_out)
}

pub fn plan_ripple_edit(
    snapshot: &TimelineSnapshot,
    operation: RippleOperation,
    policy: &RipplePolicy,
) -> Result<RippleEditPlan, RippleEditError> {
    snapshot.validate()?;
    if matches!(policy.mode, RippleMode::Off) {
        return Err(RippleEditError::RippleModeOff);
    }

    let (resolved, op_anchor_track) = resolve_operation(snapshot, operation)?;
    let anchor = policy.anchor_track_id.or(op_anchor_track);

    let track_map: BTreeMap<u64, &TimelineTrackSpec> =
        snapshot.tracks.iter().map(|t| (t.id, t)).collect();

    let mut candidate_track_ids = Vec::new();
    match policy.mode {
        RippleMode::Off => return Err(RippleEditError::RippleModeOff),
        RippleMode::SingleTrack => {
            let anchor_id = anchor.ok_or(RippleEditError::MissingAnchorTrack)?;
            if !track_map.contains_key(&anchor_id) {
                return Err(RippleEditError::TrackNotFound(anchor_id));
            }
            candidate_track_ids.push(anchor_id);
        }
        RippleMode::AllTracks => {
            for track in &snapshot.tracks {
                candidate_track_ids.push(track.id);
            }
        }
        RippleMode::SyncGroup(group_id) => {
            for track in &snapshot.tracks {
                if track.sync_group == Some(group_id) {
                    candidate_track_ids.push(track.id);
                }
            }
            if candidate_track_ids.is_empty() {
                return Err(RippleEditError::EmptyTrackList);
            }
        }
    }

    let mut locked_groups = BTreeSet::new();
    for &track_id in &candidate_track_ids {
        if let Some(track) = track_map.get(&track_id)
            && track.lock.is_locked()
            && let Some(gid) = track.sync_group
        {
            locked_groups.insert(gid);
        }
    }

    let mut affected_tracks = Vec::new();
    let mut skipped_tracks = Vec::new();
    let mut has_lock_conflicts = false;

    for &track_id in &candidate_track_ids {
        let track = track_map
            .get(&track_id)
            .ok_or(RippleEditError::TrackNotFound(track_id))?;
        if track.lock.is_locked() {
            has_lock_conflicts = true;
            match policy.lock_conflict {
                LockConflictPolicy::AbortOnLocked => {
                    return Err(RippleEditError::TrackLocked {
                        track_id: track.id,
                        policy: track.lock,
                    });
                }
                LockConflictPolicy::BlockSyncGroup => {
                    if let Some(group_id) = track.sync_group {
                        return Err(RippleEditError::SyncGroupBlockedByLock {
                            group_id,
                            locked_track_id: track.id,
                        });
                    }
                    skipped_tracks.push(SkippedTrackNotice {
                        track_id: track.id,
                        lock: track.lock,
                        reason: format!("轨道处于{}状态，已跳过波纹联动", track.lock.label_zh()),
                    });
                }
                LockConflictPolicy::SkipLockedTracks => {
                    skipped_tracks.push(SkippedTrackNotice {
                        track_id: track.id,
                        lock: track.lock,
                        reason: format!("轨道处于{}状态，已跳过波纹联动", track.lock.label_zh()),
                    });
                }
            }
            continue;
        }
        if matches!(policy.lock_conflict, LockConflictPolicy::BlockSyncGroup)
            && let Some(gid) = track.sync_group
            && locked_groups.contains(&gid)
        {
            let locked_tid = candidate_track_ids
                .iter()
                .copied()
                .find(|tid| {
                    track_map
                        .get(tid)
                        .is_some_and(|t| t.sync_group == Some(gid) && t.lock.is_locked())
                })
                .unwrap_or(track.id);
            return Err(RippleEditError::SyncGroupBlockedByLock {
                group_id: gid,
                locked_track_id: locked_tid,
            });
        }
        affected_tracks.push(track.id);
    }

    if affected_tracks.is_empty() {
        return Err(RippleEditError::AllTracksBlockedByLock);
    }

    let affected_set: BTreeSet<u64> = affected_tracks.iter().copied().collect();
    let mut used_clip_ids: BTreeSet<u64> = snapshot.clips.iter().map(|c| c.id).collect();
    let mut clip_mutations = Vec::with_capacity(snapshot.clips.len());

    let net_timeline_delta = match resolved {
        ResolvedOp::Delete(range) => {
            let dur = range.duration();
            if dur > i64::MAX as u64 {
                return Err(RippleEditError::InvalidOperationDelta);
            }
            -(dur as i64)
        }
        ResolvedOp::Insert { duration, .. } => {
            if duration > i64::MAX as u64 {
                return Err(RippleEditError::InvalidOperationDelta);
            }
            duration as i64
        }
    };

    for clip in &snapshot.clips {
        if !affected_set.contains(&clip.track_id) {
            clip_mutations.push(ClipMutation::Keep { clip_id: clip.id });
            continue;
        }
        let clip_end = clip.end()?;
        match resolved {
            ResolvedOp::Delete(range) => {
                let shift = range.duration();
                if clip_end <= range.start {
                    clip_mutations.push(ClipMutation::Keep { clip_id: clip.id });
                } else if clip.start >= range.end {
                    let new_start = clip.start - shift;
                    clip_mutations.push(ClipMutation::Shift {
                        clip_id: clip.id,
                        old_start: clip.start,
                        new_start,
                        delta: -(shift as i64),
                    });
                } else if clip.start >= range.start && clip_end <= range.end {
                    clip_mutations.push(ClipMutation::Delete { clip_id: clip.id });
                } else if clip.start < range.start && clip_end > range.end {
                    match policy.straddling {
                        StraddlingClipPolicy::SplitAndShift => {
                            let left_dur = range.start - clip.start;
                            let right_dur = clip_end - range.end;
                            let (left_fi, left_fo) = clamp_fades(
                                clip.fade_in,
                                clip.fade_out,
                                left_dur,
                                policy.preserve_crossfades,
                            );
                            let (right_fi, right_fo) = clamp_fades(
                                0,
                                clip.fade_out,
                                right_dur,
                                policy.preserve_crossfades,
                            );
                            let right_offset = clip
                                .source_offset
                                .checked_add(range.end - clip.start)
                                .ok_or(RippleEditError::ClipPositionOverflow {
                                    clip_id: clip.id,
                                })?;
                            let right_id = allocate_split_id(clip.id, &mut used_clip_ids)?;
                            clip_mutations.push(ClipMutation::Split {
                                original_clip_id: clip.id,
                                left: TimelineClipSpec {
                                    id: clip.id,
                                    track_id: clip.track_id,
                                    start: clip.start,
                                    duration: left_dur,
                                    fade_in: left_fi,
                                    fade_out: left_fo,
                                    source_offset: clip.source_offset,
                                },
                                right: TimelineClipSpec {
                                    id: right_id,
                                    track_id: clip.track_id,
                                    start: range.start,
                                    duration: right_dur,
                                    fade_in: right_fi,
                                    fade_out: right_fo,
                                    source_offset: right_offset,
                                },
                            });
                        }
                        StraddlingClipPolicy::TrimAndShift => {
                            let new_duration = clip.duration - shift;
                            let (fi, fo) = clamp_fades(
                                clip.fade_in,
                                clip.fade_out,
                                new_duration,
                                policy.preserve_crossfades,
                            );
                            clip_mutations.push(ClipMutation::Trim {
                                clip_id: clip.id,
                                old_start: clip.start,
                                old_duration: clip.duration,
                                new_start: clip.start,
                                new_duration,
                                new_source_offset: clip.source_offset,
                                new_fade_in: fi,
                                new_fade_out: fo,
                            });
                        }
                        StraddlingClipPolicy::ShiftWholeIfStartsInOrAfter => {
                            clip_mutations.push(ClipMutation::Keep { clip_id: clip.id });
                        }
                    }
                } else if clip.start < range.start && clip_end > range.start {
                    match policy.straddling {
                        StraddlingClipPolicy::ShiftWholeIfStartsInOrAfter => {
                            clip_mutations.push(ClipMutation::Keep { clip_id: clip.id });
                        }
                        StraddlingClipPolicy::SplitAndShift
                        | StraddlingClipPolicy::TrimAndShift => {
                            let new_duration = range.start - clip.start;
                            let (fi, fo) = clamp_fades(
                                clip.fade_in,
                                clip.fade_out,
                                new_duration,
                                policy.preserve_crossfades,
                            );
                            clip_mutations.push(ClipMutation::Trim {
                                clip_id: clip.id,
                                old_start: clip.start,
                                old_duration: clip.duration,
                                new_start: clip.start,
                                new_duration,
                                new_source_offset: clip.source_offset,
                                new_fade_in: fi,
                                new_fade_out: fo,
                            });
                        }
                    }
                } else {
                    match policy.straddling {
                        StraddlingClipPolicy::ShiftWholeIfStartsInOrAfter => {
                            let new_start = clip.start.saturating_sub(shift);
                            clip_mutations.push(ClipMutation::Shift {
                                clip_id: clip.id,
                                old_start: clip.start,
                                new_start,
                                delta: -((clip.start - new_start) as i64),
                            });
                        }
                        StraddlingClipPolicy::SplitAndShift
                        | StraddlingClipPolicy::TrimAndShift => {
                            let trimmed_head = range.end - clip.start;
                            let new_duration = clip.duration - trimmed_head;
                            let new_offset = clip.source_offset.checked_add(trimmed_head).ok_or(
                                RippleEditError::ClipPositionOverflow { clip_id: clip.id },
                            )?;
                            let (fi, fo) = clamp_fades(
                                0,
                                clip.fade_out,
                                new_duration,
                                policy.preserve_crossfades,
                            );
                            clip_mutations.push(ClipMutation::Trim {
                                clip_id: clip.id,
                                old_start: clip.start,
                                old_duration: clip.duration,
                                new_start: range.start,
                                new_duration,
                                new_source_offset: new_offset,
                                new_fade_in: fi,
                                new_fade_out: fo,
                            });
                        }
                    }
                }
            }
            ResolvedOp::Insert { at, duration } => {
                if clip_end <= at {
                    clip_mutations.push(ClipMutation::Keep { clip_id: clip.id });
                } else if clip.start >= at {
                    let new_start = clip
                        .start
                        .checked_add(duration)
                        .ok_or(RippleEditError::ClipPositionOverflow { clip_id: clip.id })?;
                    clip_mutations.push(ClipMutation::Shift {
                        clip_id: clip.id,
                        old_start: clip.start,
                        new_start,
                        delta: duration as i64,
                    });
                } else {
                    match policy.straddling {
                        StraddlingClipPolicy::SplitAndShift => {
                            let left_dur = at - clip.start;
                            let right_dur = clip_end - at;
                            let right_start = at.checked_add(duration).ok_or(
                                RippleEditError::ClipPositionOverflow { clip_id: clip.id },
                            )?;
                            let _ = right_start.checked_add(right_dur).ok_or(
                                RippleEditError::ClipPositionOverflow { clip_id: clip.id },
                            )?;
                            let right_offset = clip.source_offset.checked_add(left_dur).ok_or(
                                RippleEditError::ClipPositionOverflow { clip_id: clip.id },
                            )?;
                            let (left_fi, left_fo) =
                                clamp_fades(clip.fade_in, 0, left_dur, policy.preserve_crossfades);
                            let (right_fi, right_fo) = clamp_fades(
                                0,
                                clip.fade_out,
                                right_dur,
                                policy.preserve_crossfades,
                            );
                            let right_id = allocate_split_id(clip.id, &mut used_clip_ids)?;
                            clip_mutations.push(ClipMutation::Split {
                                original_clip_id: clip.id,
                                left: TimelineClipSpec {
                                    id: clip.id,
                                    track_id: clip.track_id,
                                    start: clip.start,
                                    duration: left_dur,
                                    fade_in: left_fi,
                                    fade_out: left_fo,
                                    source_offset: clip.source_offset,
                                },
                                right: TimelineClipSpec {
                                    id: right_id,
                                    track_id: clip.track_id,
                                    start: right_start,
                                    duration: right_dur,
                                    fade_in: right_fi,
                                    fade_out: right_fo,
                                    source_offset: right_offset,
                                },
                            });
                        }
                        StraddlingClipPolicy::ShiftWholeIfStartsInOrAfter
                        | StraddlingClipPolicy::TrimAndShift => {
                            clip_mutations.push(ClipMutation::Keep { clip_id: clip.id });
                        }
                    }
                }
            }
        }
    }

    let any_hard_lock_skipped = skipped_tracks
        .iter()
        .any(|notice| notice.lock.blocks_marker_sync());

    let mut marker_mutations = Vec::with_capacity(snapshot.markers.len());
    for marker in &snapshot.markers {
        let should_sync = match policy.marker_sync {
            MarkerSyncPolicy::Ignore => false,
            MarkerSyncPolicy::FollowAll => !marker.locked,
            MarkerSyncPolicy::FollowUnlockedOnly => !marker.locked && !any_hard_lock_skipped,
        };
        if !should_sync {
            marker_mutations.push(MarkerMutation::Keep {
                marker_id: marker.id,
            });
            continue;
        }
        match resolved {
            ResolvedOp::Delete(range) => {
                if marker.position < range.start {
                    marker_mutations.push(MarkerMutation::Keep {
                        marker_id: marker.id,
                    });
                } else if marker.position >= range.end {
                    marker_mutations.push(MarkerMutation::Shift {
                        marker_id: marker.id,
                        old_pos: marker.position,
                        new_pos: marker.position - range.duration(),
                    });
                } else {
                    marker_mutations.push(MarkerMutation::Delete {
                        marker_id: marker.id,
                    });
                }
            }
            ResolvedOp::Insert { at, duration } => {
                if marker.position < at {
                    marker_mutations.push(MarkerMutation::Keep {
                        marker_id: marker.id,
                    });
                } else {
                    let new_pos = marker.position.checked_add(duration).ok_or(
                        RippleEditError::MarkerPositionOverflow {
                            marker_id: marker.id,
                        },
                    )?;
                    marker_mutations.push(MarkerMutation::Shift {
                        marker_id: marker.id,
                        old_pos: marker.position,
                        new_pos,
                    });
                }
            }
        }
    }

    let plan = RippleEditPlan {
        operation,
        affected_tracks,
        skipped_tracks,
        clip_mutations,
        marker_mutations,
        net_timeline_delta,
        has_lock_conflicts,
    };

    let after = apply_ripple_plan(snapshot, &plan)?;
    let overlaps = detect_track_overlaps(&after)?;
    if let Some((track_id, first_clip_id, second_clip_id)) = overlaps.first().copied() {
        return Err(RippleEditError::ClipOverlapAfterEdit {
            track_id,
            first_clip_id,
            second_clip_id,
        });
    }

    Ok(plan)
}

pub fn apply_ripple_plan(
    snapshot: &TimelineSnapshot,
    plan: &RippleEditPlan,
) -> Result<TimelineSnapshot, RippleEditError> {
    snapshot.validate()?;
    let clip_map: BTreeMap<u64, &TimelineClipSpec> =
        snapshot.clips.iter().map(|c| (c.id, c)).collect();
    let mut new_clips = Vec::with_capacity(snapshot.clips.len());

    for mutation in &plan.clip_mutations {
        match mutation {
            ClipMutation::Keep { clip_id } => {
                let clip = clip_map
                    .get(clip_id)
                    .ok_or(RippleEditError::ClipNotFound(*clip_id))?;
                new_clips.push((*clip).clone());
            }
            ClipMutation::Shift {
                clip_id, new_start, ..
            } => {
                let clip = clip_map
                    .get(clip_id)
                    .ok_or(RippleEditError::ClipNotFound(*clip_id))?;
                let mut updated = (*clip).clone();
                updated.start = *new_start;
                let _ = updated.end()?;
                new_clips.push(updated);
            }
            ClipMutation::Delete { .. } => {}
            ClipMutation::Trim {
                clip_id,
                new_start,
                new_duration,
                new_source_offset,
                new_fade_in,
                new_fade_out,
                ..
            } => {
                let clip = clip_map
                    .get(clip_id)
                    .ok_or(RippleEditError::ClipNotFound(*clip_id))?;
                let mut updated = (*clip).clone();
                updated.start = *new_start;
                updated.duration = *new_duration;
                updated.source_offset = *new_source_offset;
                updated.fade_in = *new_fade_in;
                updated.fade_out = *new_fade_out;
                updated.validate()?;
                new_clips.push(updated);
            }
            ClipMutation::Split { left, right, .. } => {
                left.validate()?;
                right.validate()?;
                new_clips.push(left.clone());
                new_clips.push(right.clone());
            }
        }
    }

    let marker_map: BTreeMap<u64, &TimelineMarkerSpec> =
        snapshot.markers.iter().map(|m| (m.id, m)).collect();
    let mut new_markers = Vec::with_capacity(snapshot.markers.len());

    for mutation in &plan.marker_mutations {
        match mutation {
            MarkerMutation::Keep { marker_id } => {
                if let Some(marker) = marker_map.get(marker_id) {
                    new_markers.push((*marker).clone());
                }
            }
            MarkerMutation::Shift {
                marker_id, new_pos, ..
            } => {
                if let Some(marker) = marker_map.get(marker_id) {
                    let mut updated = (*marker).clone();
                    updated.position = *new_pos;
                    new_markers.push(updated);
                }
            }
            MarkerMutation::Delete { .. } => {}
        }
    }

    let result = TimelineSnapshot {
        tracks: snapshot.tracks.clone(),
        clips: new_clips,
        markers: new_markers,
    };
    result.validate()?;
    Ok(result)
}

pub fn summarize_ripple_plan(plan: &RippleEditPlan) -> RipplePlanSummary {
    let mut shifted_clips = 0_usize;
    let mut deleted_clips = 0_usize;
    let mut trimmed_clips = 0_usize;
    let mut split_clips = 0_usize;

    for m in &plan.clip_mutations {
        match m {
            ClipMutation::Keep { .. } => {}
            ClipMutation::Shift { .. } => shifted_clips += 1,
            ClipMutation::Delete { .. } => deleted_clips += 1,
            ClipMutation::Trim { .. } => trimmed_clips += 1,
            ClipMutation::Split { .. } => split_clips += 1,
        }
    }

    let mut shifted_markers = 0_usize;
    let mut deleted_markers = 0_usize;
    for m in &plan.marker_mutations {
        match m {
            MarkerMutation::Keep { .. } => {}
            MarkerMutation::Shift { .. } => shifted_markers += 1,
            MarkerMutation::Delete { .. } => deleted_markers += 1,
        }
    }

    RipplePlanSummary {
        shifted_clips,
        deleted_clips,
        trimmed_clips,
        split_clips,
        shifted_markers,
        deleted_markers,
        affected_track_count: plan.affected_tracks.len(),
        skipped_track_count: plan.skipped_tracks.len(),
        net_delta: plan.net_timeline_delta,
    }
}

pub fn detect_track_overlaps(
    snapshot: &TimelineSnapshot,
) -> Result<Vec<(u64, u64, u64)>, RippleEditError> {
    let allow_overlap_map: BTreeMap<u64, bool> = snapshot
        .tracks
        .iter()
        .map(|t| (t.id, t.allow_overlap))
        .collect();
    let mut by_track: BTreeMap<u64, Vec<&TimelineClipSpec>> = BTreeMap::new();
    for clip in &snapshot.clips {
        by_track.entry(clip.track_id).or_default().push(clip);
    }

    let mut overlaps = Vec::new();
    for (track_id, mut clips) in by_track {
        if allow_overlap_map.get(&track_id).copied().unwrap_or(false) {
            continue;
        }
        clips.sort_by_key(|c| (c.start, c.id));
        for pair in clips.windows(2) {
            let first = pair[0];
            let second = pair[1];
            let first_end = first.end()?;
            if first_end > second.start {
                overlaps.push((track_id, first.id, second.id));
            }
        }
    }
    Ok(overlaps)
}

pub fn verify_ripple_invariants(
    before: &TimelineSnapshot,
    after: &TimelineSnapshot,
    plan: &RippleEditPlan,
) -> Result<(), RippleEditError> {
    before.validate()?;
    after.validate()?;

    let skipped_ids: BTreeSet<u64> = plan.skipped_tracks.iter().map(|s| s.track_id).collect();
    let affected_ids: BTreeSet<u64> = plan.affected_tracks.iter().copied().collect();

    for track in &before.tracks {
        if skipped_ids.contains(&track.id) || !affected_ids.contains(&track.id) {
            let before_clips: Vec<&TimelineClipSpec> = before
                .clips
                .iter()
                .filter(|c| c.track_id == track.id)
                .collect();
            let after_clips: Vec<&TimelineClipSpec> = after
                .clips
                .iter()
                .filter(|c| c.track_id == track.id)
                .collect();
            if before_clips != after_clips {
                return Err(RippleEditError::TrackLocked {
                    track_id: track.id,
                    policy: track.lock,
                });
            }
        }
    }

    let overlaps = detect_track_overlaps(after)?;
    if let Some((track_id, first_clip_id, second_clip_id)) = overlaps.first().copied() {
        return Err(RippleEditError::ClipOverlapAfterEdit {
            track_id,
            first_clip_id,
            second_clip_id,
        });
    }

    Ok(())
}

#[cfg(test)]
mod tests;
