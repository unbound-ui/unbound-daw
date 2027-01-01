use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MAX_TIMELINE_TICKS: u64 = 1_000_000_000_000;
const MAX_UNDO_SNAPSHOTS: usize = 128;
const MAX_AUTOMATION_VALUE_BP: i32 = 10_000;
const MIN_AUTOMATION_VALUE_BP: i32 = -10_000;
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RippleEditError {
    RevisionConflict { expected: u64, actual: u64 },
    InvalidRange { start_tick: u64, end_tick: u64 },
    InvalidGapLength { length_ticks: u64 },
    TimelineOverflow { tick: u64 },
    TrackNotFound { track_id: u64 },
    GroupNotFound { group_id: u64 },
    GroupRippleDisabled { group_id: u64 },
    TrackLocked { track_id: u64 },
    CrossfadeProtected { crossfade_id: u64 },
    InvalidCrossfadeBounds { crossfade_id: u64 },
    InvalidClipDuration { clip_id: u64 },
    InvalidAutomationValue { keyframe_id: u64, value_bp: i32 },
    DuplicateId { kind: String, id: u64 },
    ClipIdExhausted,
    EmptyUndoStack,
    EmptyRedoStack,
    EmptyTrackName { track_id: u64 },
}

impl RippleEditError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::RevisionConflict { expected, actual } => {
                format!("时间线修订号冲突：期望版本 {expected}，实际版本 {actual}")
            }
            Self::InvalidRange {
                start_tick,
                end_tick,
            } => format!(
                "无效的波纹编辑区间：起点 {start_tick} 必须小于终点 {end_tick} 且不超过时间线上限"
            ),
            Self::InvalidGapLength { length_ticks } => {
                format!("无效的插入空白长度：{length_ticks}，必须大于 0")
            }
            Self::TimelineOverflow { tick } => {
                format!("时间线刻度溢出：计算结果超出上限或发生溢出（基准刻度 {tick}）")
            }
            Self::TrackNotFound { track_id } => {
                format!("未找到目标轨道：轨道编号 {track_id}")
            }
            Self::GroupNotFound { group_id } => {
                format!("未找到目标编组：编组编号 {group_id}")
            }
            Self::GroupRippleDisabled { group_id } => {
                format!("目标编组未启用波纹联动：编组编号 {group_id}")
            }
            Self::TrackLocked { track_id } => {
                format!("目标轨道已锁定，无法执行波纹编辑：轨道编号 {track_id}")
            }
            Self::CrossfadeProtected { crossfade_id } => {
                format!("交叉淡化边界受保护，操作被拒绝：交叉淡化编号 {crossfade_id}")
            }
            Self::InvalidCrossfadeBounds { crossfade_id } => {
                format!("无效的交叉淡化边界：交叉淡化编号 {crossfade_id}")
            }
            Self::InvalidClipDuration { clip_id } => {
                format!("片段时长必须大于 0：片段编号 {clip_id}")
            }
            Self::InvalidAutomationValue {
                keyframe_id,
                value_bp,
            } => format!(
                "自动化关键帧数值越界：关键帧编号 {keyframe_id}，数值 {value_bp} 超出允许范围"
            ),
            Self::DuplicateId { kind, id } => {
                format!("检测到重复编号：{kind}（编号 {id}）")
            }
            Self::ClipIdExhausted => "新片段编号空间已耗尽，无法完成拆分".to_string(),
            Self::EmptyUndoStack => "撤销栈为空，无法执行撤销".to_string(),
            Self::EmptyRedoStack => "重做栈为空，无法执行重做".to_string(),
            Self::EmptyTrackName { track_id } => {
                format!("轨道名称不能为空：轨道编号 {track_id}")
            }
        }
    }
}

impl fmt::Display for RippleEditError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl Error for RippleEditError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RippleScope {
    SingleTrack { track_id: u64 },
    AllTracks,
    Group { group_id: u64 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RippleOperation {
    DeleteRange { start_tick: u64, end_tick: u64 },
    InsertGap { at_tick: u64, length_ticks: u64 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LockedTrackPolicy {
    Reject,
    Skip,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CrossfadePolicy {
    RejectIfCrossed,
    PreserveAndShift,
    ClampToBoundary,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MarkerShiftPolicy {
    FollowRipple,
    DeleteOrShift,
    Pinned,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RippleOptions {
    pub shift_automation: bool,
    pub marker_policy: MarkerShiftPolicy,
    pub locked_policy: LockedTrackPolicy,
    pub crossfade_policy: CrossfadePolicy,
    pub expected_revision: Option<u64>,
}

impl Default for RippleOptions {
    fn default() -> Self {
        Self {
            shift_automation: true,
            marker_policy: MarkerShiftPolicy::FollowRipple,
            locked_policy: LockedTrackPolicy::Skip,
            crossfade_policy: CrossfadePolicy::RejectIfCrossed,
            expected_revision: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackSpec {
    pub id: u64,
    pub name: String,
    pub locked: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackGroup {
    pub id: u64,
    pub name: String,
    pub track_ids: BTreeSet<u64>,
    pub link_ripple: bool,
    pub link_automation: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimelineClip {
    pub id: u64,
    pub track_id: u64,
    pub start_tick: u64,
    pub duration_ticks: u64,
    pub source_offset_ticks: u64,
}

impl TimelineClip {
    pub fn end_tick(&self) -> Result<u64, RippleEditError> {
        let end = self.start_tick.checked_add(self.duration_ticks).ok_or(
            RippleEditError::TimelineOverflow {
                tick: self.start_tick,
            },
        )?;
        if end > MAX_TIMELINE_TICKS {
            return Err(RippleEditError::TimelineOverflow { tick: end });
        }
        Ok(end)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CrossfadeEdge {
    pub id: u64,
    pub track_id: u64,
    pub left_clip_id: u64,
    pub right_clip_id: u64,
    pub start_tick: u64,
    pub end_tick: u64,
    pub protected: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AutomationKeyframe {
    pub id: u64,
    pub track_id: u64,
    pub lane_id: u64,
    pub tick: u64,
    pub value_bp: i32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimelineMarker {
    pub id: u64,
    pub name: String,
    pub tick: u64,
    pub pinned: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TimelineState {
    pub revision: u64,
    pub tracks: BTreeMap<u64, TrackSpec>,
    pub groups: BTreeMap<u64, TrackGroup>,
    pub clips: BTreeMap<u64, TimelineClip>,
    pub crossfades: BTreeMap<u64, CrossfadeEdge>,
    pub automation: BTreeMap<u64, AutomationKeyframe>,
    pub markers: BTreeMap<u64, TimelineMarker>,
}

impl TimelineState {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_track(&mut self, track: TrackSpec) -> Result<(), RippleEditError> {
        if track.name.trim().is_empty() {
            return Err(RippleEditError::EmptyTrackName { track_id: track.id });
        }
        if self.tracks.contains_key(&track.id) {
            return Err(RippleEditError::DuplicateId {
                kind: "轨道".to_string(),
                id: track.id,
            });
        }
        self.tracks.insert(track.id, track);
        Ok(())
    }

    pub fn add_group(&mut self, group: TrackGroup) -> Result<(), RippleEditError> {
        if self.groups.contains_key(&group.id) {
            return Err(RippleEditError::DuplicateId {
                kind: "编组".to_string(),
                id: group.id,
            });
        }
        for track_id in &group.track_ids {
            if !self.tracks.contains_key(track_id) {
                return Err(RippleEditError::TrackNotFound {
                    track_id: *track_id,
                });
            }
        }
        self.groups.insert(group.id, group);
        Ok(())
    }

    pub fn add_clip(&mut self, clip: TimelineClip) -> Result<(), RippleEditError> {
        if !self.tracks.contains_key(&clip.track_id) {
            return Err(RippleEditError::TrackNotFound {
                track_id: clip.track_id,
            });
        }
        if clip.duration_ticks == 0 {
            return Err(RippleEditError::InvalidClipDuration { clip_id: clip.id });
        }
        let _ = clip.end_tick()?;
        if self.clips.contains_key(&clip.id) {
            return Err(RippleEditError::DuplicateId {
                kind: "片段".to_string(),
                id: clip.id,
            });
        }
        self.clips.insert(clip.id, clip);
        Ok(())
    }

    pub fn add_crossfade(&mut self, crossfade: CrossfadeEdge) -> Result<(), RippleEditError> {
        if !self.tracks.contains_key(&crossfade.track_id) {
            return Err(RippleEditError::TrackNotFound {
                track_id: crossfade.track_id,
            });
        }
        if crossfade.start_tick >= crossfade.end_tick || crossfade.end_tick > MAX_TIMELINE_TICKS {
            return Err(RippleEditError::InvalidCrossfadeBounds {
                crossfade_id: crossfade.id,
            });
        }
        if self.crossfades.contains_key(&crossfade.id) {
            return Err(RippleEditError::DuplicateId {
                kind: "交叉淡化".to_string(),
                id: crossfade.id,
            });
        }
        self.crossfades.insert(crossfade.id, crossfade);
        Ok(())
    }

    pub fn add_keyframe(&mut self, keyframe: AutomationKeyframe) -> Result<(), RippleEditError> {
        if !self.tracks.contains_key(&keyframe.track_id) {
            return Err(RippleEditError::TrackNotFound {
                track_id: keyframe.track_id,
            });
        }
        if keyframe.tick > MAX_TIMELINE_TICKS {
            return Err(RippleEditError::TimelineOverflow {
                tick: keyframe.tick,
            });
        }
        if keyframe.value_bp < MIN_AUTOMATION_VALUE_BP
            || keyframe.value_bp > MAX_AUTOMATION_VALUE_BP
        {
            return Err(RippleEditError::InvalidAutomationValue {
                keyframe_id: keyframe.id,
                value_bp: keyframe.value_bp,
            });
        }
        if self.automation.contains_key(&keyframe.id) {
            return Err(RippleEditError::DuplicateId {
                kind: "自动化关键帧".to_string(),
                id: keyframe.id,
            });
        }
        self.automation.insert(keyframe.id, keyframe);
        Ok(())
    }

    pub fn add_marker(&mut self, marker: TimelineMarker) -> Result<(), RippleEditError> {
        if marker.tick > MAX_TIMELINE_TICKS {
            return Err(RippleEditError::TimelineOverflow { tick: marker.tick });
        }
        if self.markers.contains_key(&marker.id) {
            return Err(RippleEditError::DuplicateId {
                kind: "时间标记".to_string(),
                id: marker.id,
            });
        }
        self.markers.insert(marker.id, marker);
        Ok(())
    }

    pub fn validate(&self) -> Result<(), RippleEditError> {
        for track in self.tracks.values() {
            if track.name.trim().is_empty() {
                return Err(RippleEditError::EmptyTrackName { track_id: track.id });
            }
        }
        for group in self.groups.values() {
            for track_id in &group.track_ids {
                if !self.tracks.contains_key(track_id) {
                    return Err(RippleEditError::TrackNotFound {
                        track_id: *track_id,
                    });
                }
            }
        }
        for clip in self.clips.values() {
            if !self.tracks.contains_key(&clip.track_id) {
                return Err(RippleEditError::TrackNotFound {
                    track_id: clip.track_id,
                });
            }
            if clip.duration_ticks == 0 {
                return Err(RippleEditError::InvalidClipDuration { clip_id: clip.id });
            }
            let _ = clip.end_tick()?;
        }
        for cf in self.crossfades.values() {
            if !self.tracks.contains_key(&cf.track_id) {
                return Err(RippleEditError::TrackNotFound {
                    track_id: cf.track_id,
                });
            }
            if cf.start_tick >= cf.end_tick || cf.end_tick > MAX_TIMELINE_TICKS {
                return Err(RippleEditError::InvalidCrossfadeBounds {
                    crossfade_id: cf.id,
                });
            }
        }
        for kf in self.automation.values() {
            if !self.tracks.contains_key(&kf.track_id) {
                return Err(RippleEditError::TrackNotFound {
                    track_id: kf.track_id,
                });
            }
            if kf.tick > MAX_TIMELINE_TICKS {
                return Err(RippleEditError::TimelineOverflow { tick: kf.tick });
            }
            if kf.value_bp < MIN_AUTOMATION_VALUE_BP || kf.value_bp > MAX_AUTOMATION_VALUE_BP {
                return Err(RippleEditError::InvalidAutomationValue {
                    keyframe_id: kf.id,
                    value_bp: kf.value_bp,
                });
            }
        }
        for marker in self.markers.values() {
            if marker.tick > MAX_TIMELINE_TICKS {
                return Err(RippleEditError::TimelineOverflow { tick: marker.tick });
            }
        }
        Ok(())
    }

    pub fn digest_fnv1a64(&self) -> u64 {
        let mut hash = FNV_OFFSET_BASIS;
        feed_u64(&mut hash, self.revision);
        feed_u64(&mut hash, self.tracks.len() as u64);
        for track in self.tracks.values() {
            feed_u64(&mut hash, track.id);
            feed_str(&mut hash, &track.name);
            feed_bool(&mut hash, track.locked);
        }
        feed_u64(&mut hash, self.groups.len() as u64);
        for group in self.groups.values() {
            feed_u64(&mut hash, group.id);
            feed_str(&mut hash, &group.name);
            feed_bool(&mut hash, group.link_ripple);
            feed_bool(&mut hash, group.link_automation);
            feed_u64(&mut hash, group.track_ids.len() as u64);
            for track_id in &group.track_ids {
                feed_u64(&mut hash, *track_id);
            }
        }
        feed_u64(&mut hash, self.clips.len() as u64);
        for clip in self.clips.values() {
            feed_u64(&mut hash, clip.id);
            feed_u64(&mut hash, clip.track_id);
            feed_u64(&mut hash, clip.start_tick);
            feed_u64(&mut hash, clip.duration_ticks);
            feed_u64(&mut hash, clip.source_offset_ticks);
        }
        feed_u64(&mut hash, self.crossfades.len() as u64);
        for cf in self.crossfades.values() {
            feed_u64(&mut hash, cf.id);
            feed_u64(&mut hash, cf.track_id);
            feed_u64(&mut hash, cf.left_clip_id);
            feed_u64(&mut hash, cf.right_clip_id);
            feed_u64(&mut hash, cf.start_tick);
            feed_u64(&mut hash, cf.end_tick);
            feed_bool(&mut hash, cf.protected);
        }
        feed_u64(&mut hash, self.automation.len() as u64);
        for kf in self.automation.values() {
            feed_u64(&mut hash, kf.id);
            feed_u64(&mut hash, kf.track_id);
            feed_u64(&mut hash, kf.lane_id);
            feed_u64(&mut hash, kf.tick);
            feed_i32(&mut hash, kf.value_bp);
        }
        feed_u64(&mut hash, self.markers.len() as u64);
        for marker in self.markers.values() {
            feed_u64(&mut hash, marker.id);
            feed_str(&mut hash, &marker.name);
            feed_u64(&mut hash, marker.tick);
            feed_bool(&mut hash, marker.pinned);
        }
        hash
    }

    pub fn digest_hex(&self) -> String {
        format!("{:016x}", self.digest_fnv1a64())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RippleSnapshot {
    pub snapshot_id: u64,
    pub label: String,
    pub state: TimelineState,
    pub state_digest: u64,
}

impl RippleSnapshot {
    pub fn build_from_state(snapshot_id: u64, label: &str, state: &TimelineState) -> Self {
        Self {
            snapshot_id,
            label: label.to_string(),
            state: state.clone(),
            state_digest: state.digest_fnv1a64(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RippleReport {
    pub revision_before: u64,
    pub revision_after: u64,
    pub affected_tracks: BTreeSet<u64>,
    pub skipped_locked_tracks: BTreeSet<u64>,
    pub removed_clips: usize,
    pub trimmed_clips: usize,
    pub split_clips: usize,
    pub shifted_clips: usize,
    pub removed_keyframes: usize,
    pub shifted_keyframes: usize,
    pub removed_markers: usize,
    pub shifted_markers: usize,
    pub protected_crossfades: usize,
    pub clamped_crossfades: usize,
    pub removed_crossfades: usize,
    pub shifted_crossfades: usize,
    pub digest_before: u64,
    pub digest_after: u64,
    pub snapshot_id: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RippleOutcome {
    pub state: TimelineState,
    pub report: RippleReport,
    pub undo_snapshot: RippleSnapshot,
}

#[derive(Debug, Clone, Default)]
pub struct UndoStack {
    undo_entries: Vec<RippleSnapshot>,
    redo_entries: Vec<RippleSnapshot>,
}

impl UndoStack {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn push_snapshot(&mut self, snapshot: RippleSnapshot) {
        if self.undo_entries.len() >= MAX_UNDO_SNAPSHOTS {
            self.undo_entries.remove(0);
        }
        self.undo_entries.push(snapshot);
        self.redo_entries.clear();
    }

    pub fn undo(&mut self, current: &TimelineState) -> Result<TimelineState, RippleEditError> {
        let previous = self
            .undo_entries
            .pop()
            .ok_or(RippleEditError::EmptyUndoStack)?;
        let redo_id = previous.snapshot_id;
        self.redo_entries.push(RippleSnapshot::build_from_state(
            redo_id,
            "重做快照",
            current,
        ));
        Ok(previous.state)
    }

    pub fn redo(&mut self, current: &TimelineState) -> Result<TimelineState, RippleEditError> {
        let next = self
            .redo_entries
            .pop()
            .ok_or(RippleEditError::EmptyRedoStack)?;
        let undo_id = next.snapshot_id;
        self.undo_entries.push(RippleSnapshot::build_from_state(
            undo_id,
            "撤销快照",
            current,
        ));
        Ok(next.state)
    }

    pub fn undo_len(&self) -> usize {
        self.undo_entries.len()
    }

    pub fn redo_len(&self) -> usize {
        self.redo_entries.len()
    }
}

pub fn apply_ripple_edit(
    state: &TimelineState,
    scope: &RippleScope,
    operation: &RippleOperation,
    options: &RippleOptions,
    snapshot_id: u64,
    snapshot_label: &str,
) -> Result<RippleOutcome, RippleEditError> {
    if let Some(expected) = options.expected_revision
        && expected != state.revision
    {
        return Err(RippleEditError::RevisionConflict {
            expected,
            actual: state.revision,
        });
    }
    state.validate()?;
    validate_operation(operation)?;

    let (affected_tracks, skipped_locked_tracks, automation_linked) =
        resolve_scope(state, scope, options.locked_policy)?;
    let digest_before = state.digest_fnv1a64();
    let undo_snapshot = RippleSnapshot::build_from_state(snapshot_id, snapshot_label, state);

    let mut next_state = state.clone();
    let mut report = RippleReport {
        revision_before: state.revision,
        revision_after: state.revision,
        affected_tracks: affected_tracks.clone(),
        skipped_locked_tracks,
        digest_before,
        digest_after: digest_before,
        snapshot_id,
        ..RippleReport::default()
    };

    let should_shift_automation = options.shift_automation && automation_linked;
    let shift_markers = matches!(scope, RippleScope::AllTracks)
        && options.marker_policy != MarkerShiftPolicy::Pinned;

    match *operation {
        RippleOperation::DeleteRange {
            start_tick,
            end_tick,
        } => {
            apply_delete_range(
                &mut next_state,
                &affected_tracks,
                start_tick,
                end_tick,
                should_shift_automation,
                shift_markers,
                options,
                &mut report,
            )?;
        }
        RippleOperation::InsertGap {
            at_tick,
            length_ticks,
        } => {
            apply_insert_gap(
                &mut next_state,
                &affected_tracks,
                at_tick,
                length_ticks,
                should_shift_automation,
                shift_markers,
                options,
                &mut report,
            )?;
        }
    }

    next_state.revision =
        state
            .revision
            .checked_add(1)
            .ok_or(RippleEditError::TimelineOverflow {
                tick: state.revision,
            })?;
    next_state.validate()?;
    report.revision_after = next_state.revision;
    report.digest_after = next_state.digest_fnv1a64();

    Ok(RippleOutcome {
        state: next_state,
        report,
        undo_snapshot,
    })
}

fn validate_operation(operation: &RippleOperation) -> Result<(), RippleEditError> {
    match *operation {
        RippleOperation::DeleteRange {
            start_tick,
            end_tick,
        } => {
            if start_tick >= end_tick || end_tick > MAX_TIMELINE_TICKS {
                return Err(RippleEditError::InvalidRange {
                    start_tick,
                    end_tick,
                });
            }
            Ok(())
        }
        RippleOperation::InsertGap {
            at_tick,
            length_ticks,
        } => {
            if length_ticks == 0 {
                return Err(RippleEditError::InvalidGapLength { length_ticks });
            }
            let end = at_tick
                .checked_add(length_ticks)
                .ok_or(RippleEditError::TimelineOverflow { tick: at_tick })?;
            if end > MAX_TIMELINE_TICKS {
                return Err(RippleEditError::TimelineOverflow { tick: end });
            }
            Ok(())
        }
    }
}

fn resolve_scope(
    state: &TimelineState,
    scope: &RippleScope,
    locked_policy: LockedTrackPolicy,
) -> Result<(BTreeSet<u64>, BTreeSet<u64>, bool), RippleEditError> {
    let mut affected = BTreeSet::new();
    let mut skipped = BTreeSet::new();
    let automation_linked;

    match *scope {
        RippleScope::SingleTrack { track_id } => {
            let track = state
                .tracks
                .get(&track_id)
                .ok_or(RippleEditError::TrackNotFound { track_id })?;
            if track.locked {
                return Err(RippleEditError::TrackLocked { track_id });
            }
            affected.insert(track_id);
            automation_linked = true;
        }
        RippleScope::AllTracks => {
            for track in state.tracks.values() {
                if track.locked {
                    if locked_policy == LockedTrackPolicy::Reject {
                        return Err(RippleEditError::TrackLocked { track_id: track.id });
                    }
                    skipped.insert(track.id);
                } else {
                    affected.insert(track.id);
                }
            }
            automation_linked = true;
        }
        RippleScope::Group { group_id } => {
            let group = state
                .groups
                .get(&group_id)
                .ok_or(RippleEditError::GroupNotFound { group_id })?;
            if !group.link_ripple {
                return Err(RippleEditError::GroupRippleDisabled { group_id });
            }
            for track_id in &group.track_ids {
                let track = state
                    .tracks
                    .get(track_id)
                    .ok_or(RippleEditError::TrackNotFound {
                        track_id: *track_id,
                    })?;
                if track.locked {
                    if locked_policy == LockedTrackPolicy::Reject {
                        return Err(RippleEditError::TrackLocked { track_id: track.id });
                    }
                    skipped.insert(track.id);
                } else {
                    affected.insert(track.id);
                }
            }
            automation_linked = group.link_automation;
        }
    }

    Ok((affected, skipped, automation_linked))
}

#[allow(clippy::too_many_arguments)]
fn apply_delete_range(
    state: &mut TimelineState,
    affected_tracks: &BTreeSet<u64>,
    start_tick: u64,
    end_tick: u64,
    shift_automation: bool,
    shift_markers: bool,
    options: &RippleOptions,
    report: &mut RippleReport,
) -> Result<(), RippleEditError> {
    let delta = end_tick - start_tick;

    let mut next_clips = BTreeMap::new();
    for (id, mut clip) in std::mem::take(&mut state.clips) {
        if !affected_tracks.contains(&clip.track_id) {
            next_clips.insert(id, clip);
            continue;
        }
        let clip_end = clip.end_tick()?;
        if clip_end <= start_tick {
            next_clips.insert(id, clip);
        } else if clip.start_tick >= end_tick {
            clip.start_tick = clip.start_tick - delta;
            report.shifted_clips += 1;
            next_clips.insert(id, clip);
        } else if clip.start_tick >= start_tick && clip_end <= end_tick {
            report.removed_clips += 1;
        } else if clip.start_tick < start_tick && clip_end > end_tick {
            clip.duration_ticks -= delta;
            report.trimmed_clips += 1;
            next_clips.insert(id, clip);
        } else if clip.start_tick < start_tick {
            clip.duration_ticks = start_tick - clip.start_tick;
            report.trimmed_clips += 1;
            next_clips.insert(id, clip);
        } else {
            let trimmed_head = end_tick - clip.start_tick;
            clip.start_tick = start_tick;
            clip.duration_ticks = clip_end - end_tick;
            clip.source_offset_ticks = clip.source_offset_ticks.checked_add(trimmed_head).ok_or(
                RippleEditError::TimelineOverflow {
                    tick: clip.source_offset_ticks,
                },
            )?;
            report.trimmed_clips += 1;
            next_clips.insert(id, clip);
        }
    }
    state.clips = next_clips;

    let mut next_crossfades = BTreeMap::new();
    for (id, mut cf) in std::mem::take(&mut state.crossfades) {
        if !affected_tracks.contains(&cf.track_id) {
            next_crossfades.insert(id, cf);
            continue;
        }
        if cf.end_tick <= start_tick {
            next_crossfades.insert(id, cf);
        } else if cf.start_tick >= end_tick {
            cf.start_tick -= delta;
            cf.end_tick -= delta;
            report.shifted_crossfades += 1;
            if cf.protected {
                report.protected_crossfades += 1;
            }
            next_crossfades.insert(id, cf);
        } else if cf.protected {
            match options.crossfade_policy {
                CrossfadePolicy::RejectIfCrossed => {
                    return Err(RippleEditError::CrossfadeProtected {
                        crossfade_id: cf.id,
                    });
                }
                CrossfadePolicy::PreserveAndShift => {
                    let duration = cf.end_tick - cf.start_tick;
                    if cf.start_tick >= start_tick {
                        cf.start_tick = start_tick;
                        cf.end_tick = start_tick
                            .checked_add(duration)
                            .ok_or(RippleEditError::TimelineOverflow { tick: start_tick })?;
                        report.shifted_crossfades += 1;
                    }
                    report.protected_crossfades += 1;
                    next_crossfades.insert(id, cf);
                }
                CrossfadePolicy::ClampToBoundary => {
                    clamp_crossfade_after_delete(
                        &mut cf,
                        start_tick,
                        end_tick,
                        delta,
                        report,
                        &mut next_crossfades,
                    );
                }
            }
        } else {
            clamp_crossfade_after_delete(
                &mut cf,
                start_tick,
                end_tick,
                delta,
                report,
                &mut next_crossfades,
            );
        }
    }
    state.crossfades = next_crossfades;

    if shift_automation {
        let mut next_auto = BTreeMap::new();
        for (id, mut kf) in std::mem::take(&mut state.automation) {
            if !affected_tracks.contains(&kf.track_id) {
                next_auto.insert(id, kf);
                continue;
            }
            if kf.tick < start_tick {
                next_auto.insert(id, kf);
            } else if kf.tick >= end_tick {
                kf.tick -= delta;
                report.shifted_keyframes += 1;
                next_auto.insert(id, kf);
            } else {
                report.removed_keyframes += 1;
            }
        }
        state.automation = next_auto;
    }

    if shift_markers {
        let mut next_markers = BTreeMap::new();
        for (id, mut marker) in std::mem::take(&mut state.markers) {
            if marker.pinned || marker.tick < start_tick {
                next_markers.insert(id, marker);
            } else if marker.tick >= end_tick {
                marker.tick -= delta;
                report.shifted_markers += 1;
                next_markers.insert(id, marker);
            } else if options.marker_policy == MarkerShiftPolicy::FollowRipple {
                marker.tick = start_tick;
                report.shifted_markers += 1;
                next_markers.insert(id, marker);
            } else {
                report.removed_markers += 1;
            }
        }
        state.markers = next_markers;
    }

    Ok(())
}

fn clamp_crossfade_after_delete(
    cf: &mut CrossfadeEdge,
    start_tick: u64,
    end_tick: u64,
    delta: u64,
    report: &mut RippleReport,
    out: &mut BTreeMap<u64, CrossfadeEdge>,
) {
    if cf.start_tick >= start_tick && cf.end_tick <= end_tick {
        report.removed_crossfades += 1;
    } else if cf.start_tick < start_tick && cf.end_tick > end_tick {
        cf.end_tick -= delta;
        report.clamped_crossfades += 1;
        out.insert(cf.id, cf.clone());
    } else if cf.start_tick < start_tick {
        if start_tick > cf.start_tick {
            cf.end_tick = start_tick;
            report.clamped_crossfades += 1;
            out.insert(cf.id, cf.clone());
        } else {
            report.removed_crossfades += 1;
        }
    } else if cf.end_tick > end_tick {
        cf.start_tick = start_tick;
        cf.end_tick = start_tick + (cf.end_tick - end_tick);
        report.clamped_crossfades += 1;
        out.insert(cf.id, cf.clone());
    } else {
        report.removed_crossfades += 1;
    }
}

#[allow(clippy::too_many_arguments)]
fn apply_insert_gap(
    state: &mut TimelineState,
    affected_tracks: &BTreeSet<u64>,
    at_tick: u64,
    length_ticks: u64,
    shift_automation: bool,
    shift_markers: bool,
    options: &RippleOptions,
    report: &mut RippleReport,
) -> Result<(), RippleEditError> {
    let mut next_clip_id = state
        .clips
        .keys()
        .next_back()
        .copied()
        .unwrap_or(0)
        .checked_add(1)
        .ok_or(RippleEditError::ClipIdExhausted)?;

    let mut next_clips = BTreeMap::new();
    for (id, mut clip) in std::mem::take(&mut state.clips) {
        if !affected_tracks.contains(&clip.track_id) {
            next_clips.insert(id, clip);
            continue;
        }
        let clip_end = clip.end_tick()?;
        if clip_end <= at_tick {
            next_clips.insert(id, clip);
        } else if clip.start_tick >= at_tick {
            clip.start_tick = checked_add_tick(clip.start_tick, length_ticks)?;
            let _ = clip.end_tick()?;
            report.shifted_clips += 1;
            next_clips.insert(id, clip);
        } else {
            let left_duration = at_tick - clip.start_tick;
            let right_duration = clip_end - at_tick;
            let right_start = checked_add_tick(at_tick, length_ticks)?;
            let right_offset = checked_add_tick(clip.source_offset_ticks, left_duration)?;
            let right_id = next_clip_id;
            next_clip_id = next_clip_id
                .checked_add(1)
                .ok_or(RippleEditError::ClipIdExhausted)?;

            clip.duration_ticks = left_duration;
            let right_clip = TimelineClip {
                id: right_id,
                track_id: clip.track_id,
                start_tick: right_start,
                duration_ticks: right_duration,
                source_offset_ticks: right_offset,
            };
            let _ = right_clip.end_tick()?;
            report.split_clips += 1;
            next_clips.insert(id, clip);
            next_clips.insert(right_id, right_clip);
        }
    }
    state.clips = next_clips;

    let mut next_crossfades = BTreeMap::new();
    for (id, mut cf) in std::mem::take(&mut state.crossfades) {
        if !affected_tracks.contains(&cf.track_id) {
            next_crossfades.insert(id, cf);
            continue;
        }
        if cf.end_tick <= at_tick {
            next_crossfades.insert(id, cf);
        } else if cf.start_tick >= at_tick {
            cf.start_tick = checked_add_tick(cf.start_tick, length_ticks)?;
            cf.end_tick = checked_add_tick(cf.end_tick, length_ticks)?;
            report.shifted_crossfades += 1;
            if cf.protected {
                report.protected_crossfades += 1;
            }
            next_crossfades.insert(id, cf);
        } else if cf.protected {
            match options.crossfade_policy {
                CrossfadePolicy::RejectIfCrossed => {
                    return Err(RippleEditError::CrossfadeProtected {
                        crossfade_id: cf.id,
                    });
                }
                CrossfadePolicy::PreserveAndShift => {
                    cf.start_tick = checked_add_tick(cf.start_tick, length_ticks)?;
                    cf.end_tick = checked_add_tick(cf.end_tick, length_ticks)?;
                    report.shifted_crossfades += 1;
                    report.protected_crossfades += 1;
                    next_crossfades.insert(id, cf);
                }
                CrossfadePolicy::ClampToBoundary => {
                    cf.end_tick = at_tick;
                    report.clamped_crossfades += 1;
                    next_crossfades.insert(id, cf);
                }
            }
        } else {
            cf.end_tick = at_tick;
            report.clamped_crossfades += 1;
            next_crossfades.insert(id, cf);
        }
    }
    state.crossfades = next_crossfades;

    if shift_automation {
        let mut next_auto = BTreeMap::new();
        for (id, mut kf) in std::mem::take(&mut state.automation) {
            if affected_tracks.contains(&kf.track_id) && kf.tick >= at_tick {
                kf.tick = checked_add_tick(kf.tick, length_ticks)?;
                report.shifted_keyframes += 1;
            }
            next_auto.insert(id, kf);
        }
        state.automation = next_auto;
    }

    if shift_markers {
        let mut next_markers = BTreeMap::new();
        for (id, mut marker) in std::mem::take(&mut state.markers) {
            if !marker.pinned && marker.tick >= at_tick {
                marker.tick = checked_add_tick(marker.tick, length_ticks)?;
                report.shifted_markers += 1;
            }
            next_markers.insert(id, marker);
        }
        state.markers = next_markers;
    }

    Ok(())
}

fn checked_add_tick(base: u64, delta: u64) -> Result<u64, RippleEditError> {
    let sum = base
        .checked_add(delta)
        .ok_or(RippleEditError::TimelineOverflow { tick: base })?;
    if sum > MAX_TIMELINE_TICKS {
        return Err(RippleEditError::TimelineOverflow { tick: sum });
    }
    Ok(sum)
}

fn feed_bytes(hash: &mut u64, bytes: &[u8]) {
    for byte in bytes {
        *hash ^= u64::from(*byte);
        *hash = hash.wrapping_mul(FNV_PRIME);
    }
}

fn feed_u64(hash: &mut u64, value: u64) {
    feed_bytes(hash, &value.to_le_bytes());
}

fn feed_i32(hash: &mut u64, value: i32) {
    feed_bytes(hash, &value.to_le_bytes());
}

fn feed_bool(hash: &mut u64, value: bool) {
    feed_bytes(hash, &[u8::from(value)]);
}

fn feed_str(hash: &mut u64, value: &str) {
    feed_u64(hash, value.len() as u64);
    feed_bytes(hash, value.as_bytes());
}

#[cfg(test)]
mod tests;
