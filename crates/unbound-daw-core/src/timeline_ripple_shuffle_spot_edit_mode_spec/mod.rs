use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ClipId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TrackId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct GroupId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AutomationLaneId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct SampleRange {
    pub start: u64,
    pub end: u64,
}

impl SampleRange {
    pub fn new(start: u64, end: u64) -> Result<Self, EditModeError> {
        if start >= end {
            return Err(EditModeError::InvalidRange { start, end });
        }
        Ok(Self { start, end })
    }

    pub fn len(&self) -> u64 {
        self.end.saturating_sub(self.start)
    }

    pub fn overlaps(&self, other: &Self) -> bool {
        self.start < other.end && other.start < self.end
    }

    pub fn contains(&self, sample: u64) -> bool {
        sample >= self.start && sample < self.end
    }

    pub fn shift_signed(&self, delta: i64) -> Result<Self, EditModeError> {
        let new_start = apply_signed_delta(self.start, delta)?;
        let new_end = apply_signed_delta(self.end, delta)?;
        Self::new(new_start, new_end)
    }
}

fn apply_signed_delta(value: u64, delta: i64) -> Result<u64, EditModeError> {
    if delta >= 0 {
        value
            .checked_add(delta as u64)
            .ok_or(EditModeError::TimelineOverflow {
                position: value,
                delta,
            })
    } else {
        let mag = delta.unsigned_abs();
        value
            .checked_sub(mag)
            .ok_or(EditModeError::TimelineUnderflow {
                position: value,
                delta,
            })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TrackLockMode {
    Unlocked,
    PositionLocked,
    EditLocked,
    FullLocked,
}

impl TrackLockMode {
    pub fn blocks_position_change(self) -> bool {
        !matches!(self, Self::Unlocked)
    }

    pub fn blocks_structural_edit(self) -> bool {
        matches!(self, Self::EditLocked | Self::FullLocked)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverlapPolicy {
    Reject,
    AllowOverlay,
    TrimExisting,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RippleScope {
    SingleTrack,
    EditGroup,
    AllTracks,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditMode {
    Slip,
    Shuffle,
    Ripple(RippleScope),
    Spot,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimecodeFrameRate {
    Fps24,
    Fps25,
    Fps30,
    Fps48,
    Fps50,
    Fps60,
}

impl TimecodeFrameRate {
    pub fn frames_per_second(self) -> u32 {
        match self {
            Self::Fps24 => 24,
            Self::Fps25 => 25,
            Self::Fps30 => 30,
            Self::Fps48 => 48,
            Self::Fps50 => 50,
            Self::Fps60 => 60,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Timecode {
    pub hours: u32,
    pub minutes: u32,
    pub seconds: u32,
    pub frames: u32,
    pub frame_rate: TimecodeFrameRate,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MusicalPosition {
    pub bar: u32,
    pub beat: u32,
    pub tick: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpotTarget {
    SamplePosition(u64),
    Timecode(Timecode),
    BarBeat(MusicalPosition),
    OriginalTimestamp,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimelineClockSpec {
    pub sample_rate_hz: u32,
    pub bpm_milli: u32,
    pub beats_per_bar: u32,
    pub ppqn: u32,
}

impl TimelineClockSpec {
    pub fn new(
        sample_rate_hz: u32,
        bpm_milli: u32,
        beats_per_bar: u32,
        ppqn: u32,
    ) -> Result<Self, EditModeError> {
        if sample_rate_hz == 0 || bpm_milli == 0 || beats_per_bar == 0 || ppqn == 0 {
            return Err(EditModeError::InvalidClockSpec);
        }
        Ok(Self {
            sample_rate_hz,
            bpm_milli,
            beats_per_bar,
            ppqn,
        })
    }

    pub fn timecode_to_sample(&self, tc: Timecode) -> Result<u64, EditModeError> {
        let fps = tc.frame_rate.frames_per_second();
        if tc.minutes >= 60 || tc.seconds >= 60 || tc.frames >= fps {
            return Err(EditModeError::InvalidTimecode {
                hours: tc.hours,
                minutes: tc.minutes,
                seconds: tc.seconds,
                frames: tc.frames,
                fps,
            });
        }
        let total_seconds =
            (tc.hours as u128) * 3600 + (tc.minutes as u128) * 60 + (tc.seconds as u128);
        let total_frames = total_seconds * (fps as u128) + (tc.frames as u128);
        let samples_num = total_frames * (self.sample_rate_hz as u128);
        let rounded = (samples_num + (fps as u128) / 2) / (fps as u128);
        u64::try_from(rounded).map_err(|_| EditModeError::TimelineOverflow {
            position: u64::MAX,
            delta: 0,
        })
    }

    pub fn sample_to_timecode(&self, sample: u64, frame_rate: TimecodeFrameRate) -> Timecode {
        let fps = frame_rate.frames_per_second() as u128;
        let sr = self.sample_rate_hz as u128;
        let total_frames = ((sample as u128) * fps) / sr;
        let frames = (total_frames % fps) as u32;
        let total_seconds = total_frames / fps;
        let seconds = (total_seconds % 60) as u32;
        let total_minutes = total_seconds / 60;
        let minutes = (total_minutes % 60) as u32;
        let hours = (total_minutes / 60) as u32;
        Timecode {
            hours,
            minutes,
            seconds,
            frames,
            frame_rate,
        }
    }

    pub fn musical_to_sample(&self, pos: MusicalPosition) -> Result<u64, EditModeError> {
        if pos.bar == 0 || pos.beat == 0 || pos.beat > self.beats_per_bar || pos.tick >= self.ppqn {
            return Err(EditModeError::InvalidMusicalPosition {
                bar: pos.bar,
                beat: pos.beat,
                tick: pos.tick,
            });
        }
        let zero_bar = (pos.bar - 1) as u128;
        let zero_beat = (pos.beat - 1) as u128;
        let total_ticks = (zero_bar * (self.beats_per_bar as u128) + zero_beat)
            * (self.ppqn as u128)
            + (pos.tick as u128);
        let numerator = total_ticks * 60_000u128 * (self.sample_rate_hz as u128);
        let denominator = (self.bpm_milli as u128) * (self.ppqn as u128);
        let samples = (numerator + denominator / 2) / denominator;
        u64::try_from(samples).map_err(|_| EditModeError::TimelineOverflow {
            position: u64::MAX,
            delta: 0,
        })
    }

    pub fn sample_to_musical(&self, sample: u64) -> MusicalPosition {
        let numerator = (sample as u128) * (self.bpm_milli as u128) * (self.ppqn as u128);
        let denominator = 60_000u128 * (self.sample_rate_hz as u128);
        let total_ticks = numerator / denominator;
        let ppqn = self.ppqn as u128;
        let bpb = self.beats_per_bar as u128;
        let tick = (total_ticks % ppqn) as u32;
        let total_beats = total_ticks / ppqn;
        let beat = ((total_beats % bpb) + 1) as u32;
        let bar = ((total_beats / bpb) + 1) as u32;
        MusicalPosition { bar, beat, tick }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimelineClip {
    pub id: ClipId,
    pub track_id: TrackId,
    pub range: SampleRange,
    pub source_offset: u64,
    pub original_timestamp: u64,
    pub locked: bool,
    pub label: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AutomationPoint {
    pub id: u64,
    pub lane_id: AutomationLaneId,
    pub track_id: TrackId,
    pub position: u64,
    pub value_milli: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimelineTrack {
    pub id: TrackId,
    pub name: String,
    pub lock_mode: TrackLockMode,
    pub group_id: Option<GroupId>,
    pub clips: BTreeMap<ClipId, TimelineClip>,
    pub automation_points: BTreeMap<u64, AutomationPoint>,
}

impl TimelineTrack {
    pub fn ordered_clip_ids(&self) -> Vec<ClipId> {
        let mut pairs: Vec<(u64, u64, ClipId)> = self
            .clips
            .values()
            .map(|c| (c.range.start, c.range.end, c.id))
            .collect();
        pairs.sort();
        pairs.into_iter().map(|(_, _, id)| id).collect()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EditGroup {
    pub id: GroupId,
    pub name: String,
    pub member_tracks: BTreeSet<TrackId>,
    pub enabled: bool,
    pub sync_ripple: bool,
    pub sync_shuffle: bool,
    pub sync_spot: bool,
    pub sync_slip: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OverlapConflict {
    pub track_id: TrackId,
    pub incoming_clip_id: ClipId,
    pub existing_clip_id: ClipId,
    pub overlap_start: u64,
    pub overlap_end: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EditModeError {
    InvalidRange {
        start: u64,
        end: u64,
    },
    InvalidClockSpec,
    InvalidTimecode {
        hours: u32,
        minutes: u32,
        seconds: u32,
        frames: u32,
        fps: u32,
    },
    InvalidMusicalPosition {
        bar: u32,
        beat: u32,
        tick: u32,
    },
    TrackNotFound(TrackId),
    TrackAlreadyExists(TrackId),
    ClipNotFound(ClipId),
    ClipAlreadyExists(ClipId),
    GroupNotFound(GroupId),
    GroupAlreadyExists(GroupId),
    AutomationPointAlreadyExists(u64),
    TrackLocked {
        track_id: TrackId,
        lock_mode: TrackLockMode,
    },
    ClipLocked {
        clip_id: ClipId,
        track_id: TrackId,
    },
    OverlapRejected(OverlapConflict),
    InvalidReorderIndex {
        track_id: TrackId,
        requested: usize,
        max_index: usize,
    },
    TimelineUnderflow {
        position: u64,
        delta: i64,
    },
    TimelineOverflow {
        position: u64,
        delta: i64,
    },
    HistoryEmpty,
    RedoEmpty,
}

impl fmt::Display for EditModeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidRange { start, end } => {
                write!(
                    f,
                    "无效的采样区间：起始点 {} 必须严格小于结束点 {}",
                    start, end
                )
            }
            Self::InvalidClockSpec => write!(
                f,
                "无效的时间轴时钟配置：采样率、速度、拍号与精度均须大于零"
            ),
            Self::InvalidTimecode {
                hours,
                minutes,
                seconds,
                frames,
                fps,
            } => write!(
                f,
                "无效的时间码 {:02}:{:02}:{:02}:{:02}（帧率 {} 帧每秒）",
                hours, minutes, seconds, frames, fps
            ),
            Self::InvalidMusicalPosition { bar, beat, tick } => {
                write!(
                    f,
                    "无效的小节拍位：第 {} 小节 第 {} 拍 第 {} 刻度",
                    bar, beat, tick
                )
            }
            Self::TrackNotFound(id) => write!(f, "未找到编号为 {} 的轨道", id.0),
            Self::TrackAlreadyExists(id) => write!(f, "编号为 {} 的轨道已存在", id.0),
            Self::ClipNotFound(id) => write!(f, "未找到编号为 {} 的片段", id.0),
            Self::ClipAlreadyExists(id) => write!(f, "编号为 {} 的片段已存在", id.0),
            Self::GroupNotFound(id) => write!(f, "未找到编号为 {} 的编组", id.0),
            Self::GroupAlreadyExists(id) => write!(f, "编号为 {} 的编组已存在", id.0),
            Self::AutomationPointAlreadyExists(id) => {
                write!(f, "编号为 {} 的自动化关键帧已存在", id)
            }
            Self::TrackLocked {
                track_id,
                lock_mode,
            } => {
                let mode_text = match lock_mode {
                    TrackLockMode::Unlocked => "未锁定",
                    TrackLockMode::PositionLocked => "位置锁定",
                    TrackLockMode::EditLocked => "剪辑锁定",
                    TrackLockMode::FullLocked => "完全锁定",
                };
                write!(
                    f,
                    "轨道 {} 处于{}状态，拒绝执行该剪辑操作",
                    track_id.0, mode_text
                )
            }
            Self::ClipLocked { clip_id, track_id } => {
                write!(
                    f,
                    "轨道 {} 上的片段 {} 已锁定，禁止移动或修改",
                    track_id.0, clip_id.0
                )
            }
            Self::OverlapRejected(conflict) => write!(
                f,
                "轨道 {} 上片段 {} 与已有片段 {} 在采样区间 [{}, {}) 发生重叠冲突",
                conflict.track_id.0,
                conflict.incoming_clip_id.0,
                conflict.existing_clip_id.0,
                conflict.overlap_start,
                conflict.overlap_end
            ),
            Self::InvalidReorderIndex {
                track_id,
                requested,
                max_index,
            } => write!(
                f,
                "轨道 {} 的重排目标序号 {} 超出允许范围（最大 {}）",
                track_id.0, requested, max_index
            ),
            Self::TimelineUnderflow { position, delta } => {
                write!(
                    f,
                    "时间轴偏移下溢：位置 {} 叠加偏移量 {} 小于零",
                    position, delta
                )
            }
            Self::TimelineOverflow { position, delta } => {
                write!(
                    f,
                    "时间轴偏移上溢：位置 {} 叠加偏移量 {} 超出上限",
                    position, delta
                )
            }
            Self::HistoryEmpty => write!(f, "撤销栈为空，没有可撤销的剪辑操作"),
            Self::RedoEmpty => write!(f, "重做栈为空，没有可重做的剪辑操作"),
        }
    }
}

impl std::error::Error for EditModeError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimelineSnapshot {
    pub clock: TimelineClockSpec,
    pub edit_mode: EditMode,
    pub overlap_policy: OverlapPolicy,
    pub sync_automation_on_ripple: bool,
    pub tracks: BTreeMap<TrackId, TimelineTrack>,
    pub groups: BTreeMap<GroupId, EditGroup>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClipDiffEntry {
    pub clip_id: ClipId,
    pub before_track: TrackId,
    pub after_track: TrackId,
    pub before_range: SampleRange,
    pub after_range: SampleRange,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AutomationDiffEntry {
    pub point_id: u64,
    pub track_id: TrackId,
    pub before_position: u64,
    pub after_position: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SnapshotDiff {
    pub added_clips: Vec<ClipId>,
    pub removed_clips: Vec<ClipId>,
    pub changed_clips: Vec<ClipDiffEntry>,
    pub added_automation: Vec<u64>,
    pub removed_automation: Vec<u64>,
    pub moved_automation: Vec<AutomationDiffEntry>,
}

impl SnapshotDiff {
    pub fn compute(before: &TimelineSnapshot, after: &TimelineSnapshot) -> Self {
        let mut before_clips: BTreeMap<ClipId, &TimelineClip> = BTreeMap::new();
        for track in before.tracks.values() {
            for (cid, clip) in &track.clips {
                before_clips.insert(*cid, clip);
            }
        }
        let mut after_clips: BTreeMap<ClipId, &TimelineClip> = BTreeMap::new();
        for track in after.tracks.values() {
            for (cid, clip) in &track.clips {
                after_clips.insert(*cid, clip);
            }
        }

        let mut added_clips = Vec::new();
        let mut removed_clips = Vec::new();
        let mut changed_clips = Vec::new();

        for (&cid, a_clip) in &after_clips {
            match before_clips.get(&cid) {
                None => added_clips.push(cid),
                Some(b_clip) => {
                    if b_clip.track_id != a_clip.track_id || b_clip.range != a_clip.range {
                        changed_clips.push(ClipDiffEntry {
                            clip_id: cid,
                            before_track: b_clip.track_id,
                            after_track: a_clip.track_id,
                            before_range: b_clip.range,
                            after_range: a_clip.range,
                        });
                    }
                }
            }
        }
        for &cid in before_clips.keys() {
            if !after_clips.contains_key(&cid) {
                removed_clips.push(cid);
            }
        }

        let mut before_auto: BTreeMap<u64, &AutomationPoint> = BTreeMap::new();
        for track in before.tracks.values() {
            for (pid, pt) in &track.automation_points {
                before_auto.insert(*pid, pt);
            }
        }
        let mut after_auto: BTreeMap<u64, &AutomationPoint> = BTreeMap::new();
        for track in after.tracks.values() {
            for (pid, pt) in &track.automation_points {
                after_auto.insert(*pid, pt);
            }
        }

        let mut added_automation = Vec::new();
        let mut removed_automation = Vec::new();
        let mut moved_automation = Vec::new();

        for (&pid, a_pt) in &after_auto {
            match before_auto.get(&pid) {
                None => added_automation.push(pid),
                Some(b_pt) => {
                    if b_pt.position != a_pt.position {
                        moved_automation.push(AutomationDiffEntry {
                            point_id: pid,
                            track_id: a_pt.track_id,
                            before_position: b_pt.position,
                            after_position: a_pt.position,
                        });
                    }
                }
            }
        }
        for &pid in before_auto.keys() {
            if !after_auto.contains_key(&pid) {
                removed_automation.push(pid);
            }
        }

        Self {
            added_clips,
            removed_clips,
            changed_clips,
            added_automation,
            removed_automation,
            moved_automation,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.added_clips.is_empty()
            && self.removed_clips.is_empty()
            && self.changed_clips.is_empty()
            && self.added_automation.is_empty()
            && self.removed_automation.is_empty()
            && self.moved_automation.is_empty()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HistoryEntry {
    pub revision: u64,
    pub description: String,
    pub before: TimelineSnapshot,
    pub after: TimelineSnapshot,
    pub diff: SnapshotDiff,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IntegrityIssueKind {
    ClipOverlap,
    ShuffleGapDetected,
    ShuffleNonZeroOrigin,
    OrphanedTrackGroupRef,
    OrphanedGroupMemberRef,
    ClipTrackMismatch,
    AutomationTrackMismatch,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IntegrityIssue {
    pub kind: IntegrityIssueKind,
    pub track_id: Option<TrackId>,
    pub clip_id: Option<ClipId>,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IntegrityAuditReport {
    pub total_tracks: usize,
    pub total_clips: usize,
    pub total_automation_points: usize,
    pub total_overlaps: usize,
    pub total_shuffle_gaps: usize,
    pub issues: Vec<IntegrityIssue>,
    pub passed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EditCommand {
    InsertClip {
        clip: TimelineClip,
    },
    DeleteClip {
        clip_id: ClipId,
    },
    MoveClip {
        clip_id: ClipId,
        new_start: u64,
    },
    TrimClipEnd {
        clip_id: ClipId,
        new_end: u64,
    },
    ShuffleReorderClip {
        clip_id: ClipId,
        target_index: usize,
    },
    SpotPlaceClip {
        clip_id: ClipId,
        target: SpotTarget,
        shift_linked_automation: bool,
    },
}

#[derive(Debug, Clone)]
pub struct TimelineEditEngine {
    clock: TimelineClockSpec,
    edit_mode: EditMode,
    overlap_policy: OverlapPolicy,
    sync_automation_on_ripple: bool,
    tracks: BTreeMap<TrackId, TimelineTrack>,
    groups: BTreeMap<GroupId, EditGroup>,
    undo_stack: Vec<HistoryEntry>,
    redo_stack: Vec<HistoryEntry>,
    max_history_depth: usize,
    next_revision: u64,
}

impl TimelineEditEngine {
    pub fn new(
        clock: TimelineClockSpec,
        edit_mode: EditMode,
        overlap_policy: OverlapPolicy,
    ) -> Self {
        Self {
            clock,
            edit_mode,
            overlap_policy,
            sync_automation_on_ripple: true,
            tracks: BTreeMap::new(),
            groups: BTreeMap::new(),
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            max_history_depth: 128,
            next_revision: 1,
        }
    }

    pub fn set_edit_mode(&mut self, mode: EditMode) {
        self.edit_mode = mode;
    }

    pub fn edit_mode(&self) -> EditMode {
        self.edit_mode
    }

    pub fn set_overlap_policy(&mut self, policy: OverlapPolicy) {
        self.overlap_policy = policy;
    }

    pub fn set_sync_automation_on_ripple(&mut self, enabled: bool) {
        self.sync_automation_on_ripple = enabled;
    }

    pub fn set_max_history_depth(&mut self, depth: usize) {
        self.max_history_depth = depth.max(1);
        while self.undo_stack.len() > self.max_history_depth {
            self.undo_stack.remove(0);
        }
    }

    pub fn clock(&self) -> TimelineClockSpec {
        self.clock
    }

    pub fn tracks(&self) -> &BTreeMap<TrackId, TimelineTrack> {
        &self.tracks
    }

    pub fn groups(&self) -> &BTreeMap<GroupId, EditGroup> {
        &self.groups
    }

    pub fn undo_len(&self) -> usize {
        self.undo_stack.len()
    }

    pub fn redo_len(&self) -> usize {
        self.redo_stack.len()
    }

    pub fn add_track(
        &mut self,
        id: TrackId,
        name: impl Into<String>,
        lock_mode: TrackLockMode,
    ) -> Result<(), EditModeError> {
        if self.tracks.contains_key(&id) {
            return Err(EditModeError::TrackAlreadyExists(id));
        }
        self.tracks.insert(
            id,
            TimelineTrack {
                id,
                name: name.into(),
                lock_mode,
                group_id: None,
                clips: BTreeMap::new(),
                automation_points: BTreeMap::new(),
            },
        );
        Ok(())
    }

    pub fn set_track_lock(
        &mut self,
        track_id: TrackId,
        lock_mode: TrackLockMode,
    ) -> Result<(), EditModeError> {
        let track = self
            .tracks
            .get_mut(&track_id)
            .ok_or(EditModeError::TrackNotFound(track_id))?;
        track.lock_mode = lock_mode;
        Ok(())
    }

    pub fn create_edit_group(&mut self, group: EditGroup) -> Result<(), EditModeError> {
        if self.groups.contains_key(&group.id) {
            return Err(EditModeError::GroupAlreadyExists(group.id));
        }
        for &tid in &group.member_tracks {
            if !self.tracks.contains_key(&tid) {
                return Err(EditModeError::TrackNotFound(tid));
            }
        }
        for &tid in &group.member_tracks {
            if let Some(track) = self.tracks.get_mut(&tid) {
                track.group_id = Some(group.id);
            }
        }
        self.groups.insert(group.id, group);
        Ok(())
    }

    pub fn add_automation_point(&mut self, point: AutomationPoint) -> Result<(), EditModeError> {
        let track = self
            .tracks
            .get_mut(&point.track_id)
            .ok_or(EditModeError::TrackNotFound(point.track_id))?;
        if track.automation_points.contains_key(&point.id) {
            return Err(EditModeError::AutomationPointAlreadyExists(point.id));
        }
        track.automation_points.insert(point.id, point);
        Ok(())
    }

    pub fn snapshot(&self) -> TimelineSnapshot {
        TimelineSnapshot {
            clock: self.clock,
            edit_mode: self.edit_mode,
            overlap_policy: self.overlap_policy,
            sync_automation_on_ripple: self.sync_automation_on_ripple,
            tracks: self.tracks.clone(),
            groups: self.groups.clone(),
        }
    }

    fn restore_snapshot(&mut self, snap: TimelineSnapshot) {
        self.clock = snap.clock;
        self.edit_mode = snap.edit_mode;
        self.overlap_policy = snap.overlap_policy;
        self.sync_automation_on_ripple = snap.sync_automation_on_ripple;
        self.tracks = snap.tracks;
        self.groups = snap.groups;
    }

    fn record_history(&mut self, description: String, before: TimelineSnapshot) -> SnapshotDiff {
        let after = self.snapshot();
        let diff = SnapshotDiff::compute(&before, &after);
        let entry = HistoryEntry {
            revision: self.next_revision,
            description,
            before,
            after,
            diff: diff.clone(),
        };
        self.next_revision = self.next_revision.saturating_add(1);
        self.undo_stack.push(entry);
        if self.undo_stack.len() > self.max_history_depth {
            self.undo_stack.remove(0);
        }
        self.redo_stack.clear();
        diff
    }

    pub fn undo(&mut self) -> Result<SnapshotDiff, EditModeError> {
        let entry = self.undo_stack.pop().ok_or(EditModeError::HistoryEmpty)?;
        let reverse_diff = SnapshotDiff::compute(&entry.after, &entry.before);
        self.restore_snapshot(entry.before.clone());
        self.redo_stack.push(entry);
        Ok(reverse_diff)
    }

    pub fn redo(&mut self) -> Result<SnapshotDiff, EditModeError> {
        let entry = self.redo_stack.pop().ok_or(EditModeError::RedoEmpty)?;
        let forward_diff = entry.diff.clone();
        self.restore_snapshot(entry.after.clone());
        self.undo_stack.push(entry);
        Ok(forward_diff)
    }

    pub fn find_clip(&self, clip_id: ClipId) -> Option<&TimelineClip> {
        for track in self.tracks.values() {
            if let Some(clip) = track.clips.get(&clip_id) {
                return Some(clip);
            }
        }
        None
    }

    pub fn detect_overlaps(
        &self,
        track_id: TrackId,
    ) -> Result<Vec<OverlapConflict>, EditModeError> {
        let track = self
            .tracks
            .get(&track_id)
            .ok_or(EditModeError::TrackNotFound(track_id))?;
        let ordered = track.ordered_clip_ids();
        let mut conflicts = Vec::new();
        for i in 0..ordered.len() {
            if let Some(a) = track.clips.get(&ordered[i]) {
                for other_id in ordered.iter().skip(i + 1) {
                    if let Some(b) = track.clips.get(other_id) {
                        if b.range.start >= a.range.end {
                            break;
                        }
                        if a.range.overlaps(&b.range) {
                            let overlap_start = a.range.start.max(b.range.start);
                            let overlap_end = a.range.end.min(b.range.end);
                            conflicts.push(OverlapConflict {
                                track_id,
                                incoming_clip_id: b.id,
                                existing_clip_id: a.id,
                                overlap_start,
                                overlap_end,
                            });
                        }
                    }
                }
            }
        }
        Ok(conflicts)
    }

    pub fn apply_command(
        &mut self,
        description: impl Into<String>,
        cmd: EditCommand,
    ) -> Result<SnapshotDiff, EditModeError> {
        self.apply_transaction(description, vec![cmd])
    }

    pub fn apply_transaction(
        &mut self,
        description: impl Into<String>,
        commands: Vec<EditCommand>,
    ) -> Result<SnapshotDiff, EditModeError> {
        let before = self.snapshot();
        let mut staging = self.clone_state_without_history();
        for cmd in commands {
            staging.execute_command_raw(cmd)?;
        }
        self.tracks = staging.tracks;
        self.groups = staging.groups;
        let diff = self.record_history(description.into(), before);
        Ok(diff)
    }

    fn clone_state_without_history(&self) -> Self {
        Self {
            clock: self.clock,
            edit_mode: self.edit_mode,
            overlap_policy: self.overlap_policy,
            sync_automation_on_ripple: self.sync_automation_on_ripple,
            tracks: self.tracks.clone(),
            groups: self.groups.clone(),
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            max_history_depth: self.max_history_depth,
            next_revision: self.next_revision,
        }
    }

    fn execute_command_raw(&mut self, cmd: EditCommand) -> Result<(), EditModeError> {
        match cmd {
            EditCommand::InsertClip { clip } => self.insert_clip_raw(clip),
            EditCommand::DeleteClip { clip_id } => self.delete_clip_raw(clip_id),
            EditCommand::MoveClip { clip_id, new_start } => self.move_clip_raw(clip_id, new_start),
            EditCommand::TrimClipEnd { clip_id, new_end } => {
                self.trim_clip_end_raw(clip_id, new_end)
            }
            EditCommand::ShuffleReorderClip {
                clip_id,
                target_index,
            } => self.shuffle_reorder_clip_raw(clip_id, target_index),
            EditCommand::SpotPlaceClip {
                clip_id,
                target,
                shift_linked_automation,
            } => self.spot_place_clip_raw(clip_id, target, shift_linked_automation),
        }
    }

    fn ensure_clip_id_unique(&self, clip_id: ClipId) -> Result<(), EditModeError> {
        if self.find_clip(clip_id).is_some() {
            return Err(EditModeError::ClipAlreadyExists(clip_id));
        }
        Ok(())
    }

    fn find_clip_track(&self, clip_id: ClipId) -> Result<TrackId, EditModeError> {
        for (tid, track) in &self.tracks {
            if track.clips.contains_key(&clip_id) {
                return Ok(*tid);
            }
        }
        Err(EditModeError::ClipNotFound(clip_id))
    }

    fn resolve_group_tracks(&self, track_id: TrackId, mode: EditMode) -> BTreeSet<TrackId> {
        let mut affected = BTreeSet::new();
        affected.insert(track_id);
        let group_id = match self.tracks.get(&track_id).and_then(|t| t.group_id) {
            Some(gid) => gid,
            None => return affected,
        };
        let group = match self.groups.get(&group_id) {
            Some(g) if g.enabled => g,
            _ => return affected,
        };
        let should_sync = match mode {
            EditMode::Slip => group.sync_slip,
            EditMode::Shuffle => group.sync_shuffle,
            EditMode::Ripple(_) => group.sync_ripple,
            EditMode::Spot => group.sync_spot,
        };
        if should_sync {
            for &member in &group.member_tracks {
                if self.tracks.contains_key(&member) {
                    affected.insert(member);
                }
            }
        }
        affected
    }

    fn resolve_ripple_tracks(
        &self,
        origin_track: TrackId,
        scope: RippleScope,
    ) -> BTreeSet<TrackId> {
        match scope {
            RippleScope::SingleTrack => {
                let mut set = BTreeSet::new();
                set.insert(origin_track);
                set
            }
            RippleScope::EditGroup => {
                self.resolve_group_tracks(origin_track, EditMode::Ripple(scope))
            }
            RippleScope::AllTracks => self.tracks.keys().copied().collect(),
        }
    }

    fn check_track_structural_editable(&self, track_id: TrackId) -> Result<(), EditModeError> {
        let track = self
            .tracks
            .get(&track_id)
            .ok_or(EditModeError::TrackNotFound(track_id))?;
        if track.lock_mode.blocks_structural_edit() || track.lock_mode.blocks_position_change() {
            return Err(EditModeError::TrackLocked {
                track_id,
                lock_mode: track.lock_mode,
            });
        }
        Ok(())
    }

    fn check_track_position_editable(&self, track_id: TrackId) -> Result<(), EditModeError> {
        let track = self
            .tracks
            .get(&track_id)
            .ok_or(EditModeError::TrackNotFound(track_id))?;
        if track.lock_mode.blocks_position_change() {
            return Err(EditModeError::TrackLocked {
                track_id,
                lock_mode: track.lock_mode,
            });
        }
        Ok(())
    }

    fn enforce_overlap_policy(
        &mut self,
        track_id: TrackId,
        incoming_id: ClipId,
        incoming_range: SampleRange,
    ) -> Result<(), EditModeError> {
        match self.overlap_policy {
            OverlapPolicy::AllowOverlay => Ok(()),
            OverlapPolicy::Reject => {
                let track = self
                    .tracks
                    .get(&track_id)
                    .ok_or(EditModeError::TrackNotFound(track_id))?;
                for existing in track.clips.values() {
                    if existing.id == incoming_id {
                        continue;
                    }
                    if incoming_range.overlaps(&existing.range) {
                        return Err(EditModeError::OverlapRejected(OverlapConflict {
                            track_id,
                            incoming_clip_id: incoming_id,
                            existing_clip_id: existing.id,
                            overlap_start: incoming_range.start.max(existing.range.start),
                            overlap_end: incoming_range.end.min(existing.range.end),
                        }));
                    }
                }
                Ok(())
            }
            OverlapPolicy::TrimExisting => {
                let track = self
                    .tracks
                    .get_mut(&track_id)
                    .ok_or(EditModeError::TrackNotFound(track_id))?;
                let mut to_remove = Vec::new();
                let mut to_update: Vec<(ClipId, SampleRange, u64)> = Vec::new();
                for existing in track.clips.values() {
                    if existing.id == incoming_id || !incoming_range.overlaps(&existing.range) {
                        continue;
                    }
                    if existing.locked {
                        return Err(EditModeError::ClipLocked {
                            clip_id: existing.id,
                            track_id,
                        });
                    }
                    if incoming_range.start <= existing.range.start
                        && incoming_range.end >= existing.range.end
                    {
                        to_remove.push(existing.id);
                    } else if incoming_range.start <= existing.range.start {
                        let cut = incoming_range.end - existing.range.start;
                        let trimmed = SampleRange::new(incoming_range.end, existing.range.end)?;
                        to_update.push((
                            existing.id,
                            trimmed,
                            existing.source_offset.saturating_add(cut),
                        ));
                    } else {
                        let trimmed = SampleRange::new(existing.range.start, incoming_range.start)?;
                        to_update.push((existing.id, trimmed, existing.source_offset));
                    }
                }
                for cid in to_remove {
                    track.clips.remove(&cid);
                }
                for (cid, new_range, new_offset) in to_update {
                    if let Some(c) = track.clips.get_mut(&cid) {
                        c.range = new_range;
                        c.source_offset = new_offset;
                    }
                }
                Ok(())
            }
        }
    }

    fn shift_downstream_on_tracks(
        &mut self,
        affected_tracks: &BTreeSet<TrackId>,
        pivot: u64,
        delta: i64,
        exclude_clip: Option<ClipId>,
    ) -> Result<(), EditModeError> {
        if delta == 0 {
            return Ok(());
        }
        for &tid in affected_tracks {
            let track = self
                .tracks
                .get(&tid)
                .ok_or(EditModeError::TrackNotFound(tid))?;
            if track.lock_mode.blocks_position_change() {
                return Err(EditModeError::TrackLocked {
                    track_id: tid,
                    lock_mode: track.lock_mode,
                });
            }
            for clip in track.clips.values() {
                if Some(clip.id) == exclude_clip {
                    continue;
                }
                if clip.range.start >= pivot {
                    if clip.locked {
                        return Err(EditModeError::ClipLocked {
                            clip_id: clip.id,
                            track_id: tid,
                        });
                    }
                    let _ = clip.range.shift_signed(delta)?;
                }
            }
            if self.sync_automation_on_ripple {
                for pt in track.automation_points.values() {
                    if pt.position >= pivot {
                        let _ = apply_signed_delta(pt.position, delta)?;
                    }
                }
            }
        }

        for &tid in affected_tracks {
            if let Some(track) = self.tracks.get_mut(&tid) {
                let mut shifted_ids = Vec::new();
                for clip in track.clips.values_mut() {
                    if Some(clip.id) == exclude_clip {
                        continue;
                    }
                    if clip.range.start >= pivot {
                        clip.range = clip.range.shift_signed(delta)?;
                        shifted_ids.push(clip.id);
                    }
                }
                if self.sync_automation_on_ripple {
                    for pt in track.automation_points.values_mut() {
                        if pt.position >= pivot {
                            pt.position = apply_signed_delta(pt.position, delta)?;
                        }
                    }
                }
                if matches!(self.overlap_policy, OverlapPolicy::Reject) {
                    let ordered = track.ordered_clip_ids();
                    for idx in 0..ordered.len().saturating_sub(1) {
                        if let (Some(a), Some(b)) = (
                            track.clips.get(&ordered[idx]),
                            track.clips.get(&ordered[idx + 1]),
                        ) {
                            if a.range.overlaps(&b.range) {
                                return Err(EditModeError::OverlapRejected(OverlapConflict {
                                    track_id: tid,
                                    incoming_clip_id: b.id,
                                    existing_clip_id: a.id,
                                    overlap_start: a.range.start.max(b.range.start),
                                    overlap_end: a.range.end.min(b.range.end),
                                }));
                            }
                        }
                    }
                }
                let _ = shifted_ids;
            }
        }
        Ok(())
    }

    fn compact_track_shuffle(&mut self, track_id: TrackId) -> Result<(), EditModeError> {
        self.check_track_position_editable(track_id)?;
        let ordered = {
            let track = self
                .tracks
                .get(&track_id)
                .ok_or(EditModeError::TrackNotFound(track_id))?;
            track.ordered_clip_ids()
        };
        let mut cursor = 0u64;
        let mut moves: Vec<(ClipId, SampleRange, i64)> = Vec::new();
        {
            let track = self
                .tracks
                .get(&track_id)
                .ok_or(EditModeError::TrackNotFound(track_id))?;
            for cid in &ordered {
                if let Some(clip) = track.clips.get(cid) {
                    let len = clip.range.len();
                    let new_range = SampleRange::new(cursor, cursor.saturating_add(len))?;
                    if clip.locked && clip.range != new_range {
                        return Err(EditModeError::ClipLocked {
                            clip_id: clip.id,
                            track_id,
                        });
                    }
                    let delta = (cursor as i128 - clip.range.start as i128) as i64;
                    moves.push((*cid, new_range, delta));
                    cursor = new_range.end;
                }
            }
        }
        if let Some(track) = self.tracks.get_mut(&track_id) {
            let old_ranges: BTreeMap<ClipId, SampleRange> =
                track.clips.iter().map(|(id, c)| (*id, c.range)).collect();
            for (cid, new_range, delta) in moves {
                if let Some(old_range) = old_ranges.get(&cid) {
                    if delta != 0 {
                        for pt in track.automation_points.values_mut() {
                            if old_range.contains(pt.position) {
                                pt.position = apply_signed_delta(pt.position, delta)?;
                            }
                        }
                    }
                }
                if let Some(clip) = track.clips.get_mut(&cid) {
                    clip.range = new_range;
                }
            }
        }
        Ok(())
    }

    fn insert_clip_raw(&mut self, clip: TimelineClip) -> Result<(), EditModeError> {
        let _ = SampleRange::new(clip.range.start, clip.range.end)?;
        self.ensure_clip_id_unique(clip.id)?;
        self.check_track_structural_editable(clip.track_id)?;

        match self.edit_mode {
            EditMode::Slip | EditMode::Spot => {
                self.enforce_overlap_policy(clip.track_id, clip.id, clip.range)?;
                if let Some(track) = self.tracks.get_mut(&clip.track_id) {
                    track.clips.insert(clip.id, clip);
                }
                Ok(())
            }
            EditMode::Ripple(scope) => {
                let pivot = clip.range.start;
                let delta = i64::try_from(clip.range.len()).map_err(|_| {
                    EditModeError::TimelineOverflow {
                        position: pivot,
                        delta: i64::MAX,
                    }
                })?;
                let affected = self.resolve_ripple_tracks(clip.track_id, scope);
                self.shift_downstream_on_tracks(&affected, pivot, delta, Some(clip.id))?;
                self.enforce_overlap_policy(clip.track_id, clip.id, clip.range)?;
                if let Some(track) = self.tracks.get_mut(&clip.track_id) {
                    track.clips.insert(clip.id, clip);
                }
                Ok(())
            }
            EditMode::Shuffle => {
                let affected = self.resolve_group_tracks(clip.track_id, EditMode::Shuffle);
                let tid = clip.track_id;
                if let Some(track) = self.tracks.get_mut(&tid) {
                    track.clips.insert(clip.id, clip);
                }
                for target_tid in affected {
                    self.compact_track_shuffle(target_tid)?;
                }
                Ok(())
            }
        }
    }

    fn delete_clip_raw(&mut self, clip_id: ClipId) -> Result<(), EditModeError> {
        let track_id = self.find_clip_track(clip_id)?;
        self.check_track_structural_editable(track_id)?;
        let removed_clip = {
            let track = self
                .tracks
                .get(&track_id)
                .ok_or(EditModeError::TrackNotFound(track_id))?;
            let clip = track
                .clips
                .get(&clip_id)
                .ok_or(EditModeError::ClipNotFound(clip_id))?;
            if clip.locked {
                return Err(EditModeError::ClipLocked { clip_id, track_id });
            }
            clip.clone()
        };

        if let Some(track) = self.tracks.get_mut(&track_id) {
            track.clips.remove(&clip_id);
        }

        match self.edit_mode {
            EditMode::Slip | EditMode::Spot => Ok(()),
            EditMode::Shuffle => {
                let affected = self.resolve_group_tracks(track_id, EditMode::Shuffle);
                for target_tid in affected {
                    self.compact_track_shuffle(target_tid)?;
                }
                Ok(())
            }
            EditMode::Ripple(scope) => {
                let delta = -i64::try_from(removed_clip.range.len()).map_err(|_| {
                    EditModeError::TimelineUnderflow {
                        position: removed_clip.range.end,
                        delta: i64::MIN,
                    }
                })?;
                let affected = self.resolve_ripple_tracks(track_id, scope);
                self.shift_downstream_on_tracks(&affected, removed_clip.range.end, delta, None)
            }
        }
    }

    fn move_clip_raw(&mut self, clip_id: ClipId, new_start: u64) -> Result<(), EditModeError> {
        let track_id = self.find_clip_track(clip_id)?;
        self.check_track_position_editable(track_id)?;
        let clip_before = {
            let track = self
                .tracks
                .get(&track_id)
                .ok_or(EditModeError::TrackNotFound(track_id))?;
            let clip = track
                .clips
                .get(&clip_id)
                .ok_or(EditModeError::ClipNotFound(clip_id))?;
            if clip.locked {
                return Err(EditModeError::ClipLocked { clip_id, track_id });
            }
            clip.clone()
        };
        let len = clip_before.range.len();
        let new_end = new_start
            .checked_add(len)
            .ok_or(EditModeError::TimelineOverflow {
                position: new_start,
                delta: len as i64,
            })?;
        let new_range = SampleRange::new(new_start, new_end)?;
        let delta = (new_start as i128 - clip_before.range.start as i128) as i64;

        match self.edit_mode {
            EditMode::Slip | EditMode::Spot => {
                let affected = self.resolve_group_tracks(track_id, self.edit_mode);
                if affected.len() > 1 && delta != 0 {
                    for &member_tid in &affected {
                        if member_tid == track_id {
                            continue;
                        }
                        self.check_track_position_editable(member_tid)?;
                    }
                }
                self.enforce_overlap_policy(track_id, clip_id, new_range)?;
                if let Some(track) = self.tracks.get_mut(&track_id) {
                    if let Some(c) = track.clips.get_mut(&clip_id) {
                        c.range = new_range;
                    }
                }
                if affected.len() > 1 && delta != 0 {
                    for &member_tid in &affected {
                        if member_tid == track_id {
                            continue;
                        }
                        let matching_ids: Vec<ClipId> =
                            self.tracks.get(&member_tid).map_or_else(Vec::new, |t| {
                                t.clips
                                    .values()
                                    .filter(|c| c.range.start == clip_before.range.start)
                                    .map(|c| c.id)
                                    .collect()
                            });
                        for mid in matching_ids {
                            let target_range = {
                                let t = self
                                    .tracks
                                    .get(&member_tid)
                                    .ok_or(EditModeError::TrackNotFound(member_tid))?;
                                let mc =
                                    t.clips.get(&mid).ok_or(EditModeError::ClipNotFound(mid))?;
                                if mc.locked {
                                    return Err(EditModeError::ClipLocked {
                                        clip_id: mid,
                                        track_id: member_tid,
                                    });
                                }
                                mc.range.shift_signed(delta)?
                            };
                            self.enforce_overlap_policy(member_tid, mid, target_range)?;
                            if let Some(t) = self.tracks.get_mut(&member_tid) {
                                if let Some(mc) = t.clips.get_mut(&mid) {
                                    mc.range = target_range;
                                }
                            }
                        }
                    }
                }
                Ok(())
            }
            EditMode::Ripple(scope) => {
                let affected = self.resolve_ripple_tracks(track_id, scope);
                self.shift_downstream_on_tracks(
                    &affected,
                    clip_before.range.start,
                    delta,
                    Some(clip_id),
                )?;
                self.enforce_overlap_policy(track_id, clip_id, new_range)?;
                if let Some(track) = self.tracks.get_mut(&track_id) {
                    if let Some(c) = track.clips.get_mut(&clip_id) {
                        c.range = new_range;
                    }
                }
                Ok(())
            }
            EditMode::Shuffle => {
                if let Some(track) = self.tracks.get_mut(&track_id) {
                    if let Some(c) = track.clips.get_mut(&clip_id) {
                        c.range = new_range;
                    }
                }
                let affected = self.resolve_group_tracks(track_id, EditMode::Shuffle);
                for target_tid in affected {
                    self.compact_track_shuffle(target_tid)?;
                }
                Ok(())
            }
        }
    }

    fn trim_clip_end_raw(&mut self, clip_id: ClipId, new_end: u64) -> Result<(), EditModeError> {
        let track_id = self.find_clip_track(clip_id)?;
        self.check_track_structural_editable(track_id)?;
        let clip_before = {
            let track = self
                .tracks
                .get(&track_id)
                .ok_or(EditModeError::TrackNotFound(track_id))?;
            let clip = track
                .clips
                .get(&clip_id)
                .ok_or(EditModeError::ClipNotFound(clip_id))?;
            if clip.locked {
                return Err(EditModeError::ClipLocked { clip_id, track_id });
            }
            clip.clone()
        };
        let new_range = SampleRange::new(clip_before.range.start, new_end)?;
        let delta = (new_end as i128 - clip_before.range.end as i128) as i64;

        match self.edit_mode {
            EditMode::Slip | EditMode::Spot => {
                self.enforce_overlap_policy(track_id, clip_id, new_range)?;
                if let Some(track) = self.tracks.get_mut(&track_id) {
                    if let Some(c) = track.clips.get_mut(&clip_id) {
                        c.range = new_range;
                    }
                }
                Ok(())
            }
            EditMode::Ripple(scope) => {
                let affected = self.resolve_ripple_tracks(track_id, scope);
                self.shift_downstream_on_tracks(
                    &affected,
                    clip_before.range.end,
                    delta,
                    Some(clip_id),
                )?;
                self.enforce_overlap_policy(track_id, clip_id, new_range)?;
                if let Some(track) = self.tracks.get_mut(&track_id) {
                    if let Some(c) = track.clips.get_mut(&clip_id) {
                        c.range = new_range;
                    }
                }
                Ok(())
            }
            EditMode::Shuffle => {
                if let Some(track) = self.tracks.get_mut(&track_id) {
                    if let Some(c) = track.clips.get_mut(&clip_id) {
                        c.range = new_range;
                    }
                }
                let affected = self.resolve_group_tracks(track_id, EditMode::Shuffle);
                for target_tid in affected {
                    self.compact_track_shuffle(target_tid)?;
                }
                Ok(())
            }
        }
    }

    fn shuffle_reorder_clip_raw(
        &mut self,
        clip_id: ClipId,
        target_index: usize,
    ) -> Result<(), EditModeError> {
        let track_id = self.find_clip_track(clip_id)?;
        self.check_track_position_editable(track_id)?;
        let mut ordered = {
            let track = self
                .tracks
                .get(&track_id)
                .ok_or(EditModeError::TrackNotFound(track_id))?;
            track.ordered_clip_ids()
        };
        if ordered.is_empty() || target_index >= ordered.len() {
            return Err(EditModeError::InvalidReorderIndex {
                track_id,
                requested: target_index,
                max_index: ordered.len().saturating_sub(1),
            });
        }
        let current_pos = ordered
            .iter()
            .position(|&id| id == clip_id)
            .ok_or(EditModeError::ClipNotFound(clip_id))?;
        ordered.remove(current_pos);
        ordered.insert(target_index, clip_id);

        let mut cursor = 0u64;
        let mut planned: Vec<(ClipId, SampleRange)> = Vec::new();
        {
            let track = self
                .tracks
                .get(&track_id)
                .ok_or(EditModeError::TrackNotFound(track_id))?;
            for cid in &ordered {
                if let Some(clip) = track.clips.get(cid) {
                    let next_range =
                        SampleRange::new(cursor, cursor.saturating_add(clip.range.len()))?;
                    if clip.locked && clip.range != next_range {
                        return Err(EditModeError::ClipLocked {
                            clip_id: clip.id,
                            track_id,
                        });
                    }
                    planned.push((*cid, next_range));
                    cursor = next_range.end;
                }
            }
        }
        if let Some(track) = self.tracks.get_mut(&track_id) {
            for (cid, next_range) in planned {
                if let Some(clip) = track.clips.get_mut(&cid) {
                    clip.range = next_range;
                }
            }
        }
        Ok(())
    }

    fn spot_place_clip_raw(
        &mut self,
        clip_id: ClipId,
        target: SpotTarget,
        shift_linked_automation: bool,
    ) -> Result<(), EditModeError> {
        let track_id = self.find_clip_track(clip_id)?;
        self.check_track_position_editable(track_id)?;
        let clip_before = {
            let track = self
                .tracks
                .get(&track_id)
                .ok_or(EditModeError::TrackNotFound(track_id))?;
            let clip = track
                .clips
                .get(&clip_id)
                .ok_or(EditModeError::ClipNotFound(clip_id))?;
            if clip.locked {
                return Err(EditModeError::ClipLocked { clip_id, track_id });
            }
            clip.clone()
        };

        let target_sample = match target {
            SpotTarget::SamplePosition(sample) => sample,
            SpotTarget::Timecode(tc) => self.clock.timecode_to_sample(tc)?,
            SpotTarget::BarBeat(pos) => self.clock.musical_to_sample(pos)?,
            SpotTarget::OriginalTimestamp => clip_before.original_timestamp,
        };

        let new_end = target_sample.checked_add(clip_before.range.len()).ok_or(
            EditModeError::TimelineOverflow {
                position: target_sample,
                delta: clip_before.range.len() as i64,
            },
        )?;
        let new_range = SampleRange::new(target_sample, new_end)?;
        let delta = (target_sample as i128 - clip_before.range.start as i128) as i64;

        self.enforce_overlap_policy(track_id, clip_id, new_range)?;

        if let Some(track) = self.tracks.get_mut(&track_id) {
            if shift_linked_automation && delta != 0 {
                for pt in track.automation_points.values_mut() {
                    if clip_before.range.contains(pt.position) {
                        pt.position = apply_signed_delta(pt.position, delta)?;
                    }
                }
            }
            if let Some(clip) = track.clips.get_mut(&clip_id) {
                clip.range = new_range;
            }
        }
        Ok(())
    }

    pub fn audit_integrity(&self, enforce_shuffle_contiguity: bool) -> IntegrityAuditReport {
        let mut issues = Vec::new();
        let mut total_clips = 0usize;
        let mut total_automation_points = 0usize;
        let mut total_overlaps = 0usize;
        let mut total_shuffle_gaps = 0usize;

        for (&tid, track) in &self.tracks {
            total_clips += track.clips.len();
            total_automation_points += track.automation_points.len();

            if let Some(gid) = track.group_id {
                if !self.groups.contains_key(&gid) {
                    issues.push(IntegrityIssue {
                        kind: IntegrityIssueKind::OrphanedTrackGroupRef,
                        track_id: Some(tid),
                        clip_id: None,
                        detail: format!("轨道 {} 引用了不存在的编组 {}", tid.0, gid.0),
                    });
                }
            }

            for clip in track.clips.values() {
                if clip.track_id != tid {
                    issues.push(IntegrityIssue {
                        kind: IntegrityIssueKind::ClipTrackMismatch,
                        track_id: Some(tid),
                        clip_id: Some(clip.id),
                        detail: format!(
                            "片段 {} 所属轨道记录为 {}，但位于轨道 {} 中",
                            clip.id.0, clip.track_id.0, tid.0
                        ),
                    });
                }
            }

            for pt in track.automation_points.values() {
                if pt.track_id != tid {
                    issues.push(IntegrityIssue {
                        kind: IntegrityIssueKind::AutomationTrackMismatch,
                        track_id: Some(tid),
                        clip_id: None,
                        detail: format!(
                            "自动化关键帧 {} 所属轨道记录为 {}，但位于轨道 {} 中",
                            pt.id, pt.track_id.0, tid.0
                        ),
                    });
                }
            }

            let ordered = track.ordered_clip_ids();
            for i in 0..ordered.len() {
                if let Some(a) = track.clips.get(&ordered[i]) {
                    if enforce_shuffle_contiguity && i == 0 && a.range.start != 0 {
                        total_shuffle_gaps += 1;
                        issues.push(IntegrityIssue {
                            kind: IntegrityIssueKind::ShuffleNonZeroOrigin,
                            track_id: Some(tid),
                            clip_id: Some(a.id),
                            detail: format!(
                                "轨道 {} 在紧缩模式下首片段 {} 未从采样点 0 开始（当前 {}）",
                                tid.0, a.id.0, a.range.start
                            ),
                        });
                    }
                    if let Some(next_id) = ordered.get(i + 1) {
                        if let Some(b) = track.clips.get(next_id) {
                            if a.range.overlaps(&b.range) {
                                total_overlaps += 1;
                                issues.push(IntegrityIssue {
                                    kind: IntegrityIssueKind::ClipOverlap,
                                    track_id: Some(tid),
                                    clip_id: Some(b.id),
                                    detail: format!(
                                        "轨道 {} 上片段 {} 与片段 {} 区间重叠",
                                        tid.0, a.id.0, b.id.0
                                    ),
                                });
                            } else if enforce_shuffle_contiguity && b.range.start > a.range.end {
                                total_shuffle_gaps += 1;
                                issues.push(IntegrityIssue {
                                    kind: IntegrityIssueKind::ShuffleGapDetected,
                                    track_id: Some(tid),
                                    clip_id: Some(b.id),
                                    detail: format!(
                                        "轨道 {} 在紧缩模式下片段 {} 与 {} 之间存在 {} 采样空隙",
                                        tid.0,
                                        a.id.0,
                                        b.id.0,
                                        b.range.start - a.range.end
                                    ),
                                });
                            }
                        }
                    }
                }
            }
        }

        for (&gid, group) in &self.groups {
            for &member_tid in &group.member_tracks {
                if !self.tracks.contains_key(&member_tid) {
                    issues.push(IntegrityIssue {
                        kind: IntegrityIssueKind::OrphanedGroupMemberRef,
                        track_id: Some(member_tid),
                        clip_id: None,
                        detail: format!("编组 {} 包含不存在的成员轨道 {}", gid.0, member_tid.0),
                    });
                }
            }
        }

        let passed = issues.is_empty();
        IntegrityAuditReport {
            total_tracks: self.tracks.len(),
            total_clips,
            total_automation_points,
            total_overlaps,
            total_shuffle_gaps,
            issues,
            passed,
        }
    }
}

#[cfg(test)]
mod tests;
