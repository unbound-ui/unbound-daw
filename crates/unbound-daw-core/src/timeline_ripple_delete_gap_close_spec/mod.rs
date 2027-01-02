use core::fmt;
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;

const MAX_RIPPLE_TRACKS: usize = 256;
const MAX_CLIPS_PER_TRACK: usize = 4096;
const MAX_AUTOMATION_POINTS_PER_TRACK: usize = 8192;
const MAX_MARKER_COUNT: usize = 1024;
const MAX_RIPPLE_SPAN_TICKS: u64 = 10_000_000_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TrackId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ClipId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AutomationPointId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct EditGroupId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MarkerId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RippleDeleteScope {
    SingleTrack,
    EditGroup(EditGroupId),
    AllUnlockedTracks,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LockedTrackPolicy {
    SkipProtected,
    AbortOnProtectedConflict,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpanningClipPolicy {
    SplitAndCloseGap,
    PreserveSpanningClip,
    RejectSpanningClip,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GapCloseError {
    EmptyDeletionRange,
    InvalidDeletionRange {
        start_tick: u64,
        end_tick: u64,
    },
    DeletionRangeTooLarge {
        span_ticks: u64,
    },
    TooManyTracks {
        count: usize,
    },
    TooManyClipsOnTrack {
        track_id: TrackId,
        count: usize,
    },
    TooManyAutomationPoints {
        track_id: TrackId,
        count: usize,
    },
    TooManyMarkers {
        count: usize,
    },
    DuplicateTrackId(TrackId),
    DuplicateClipId(ClipId),
    DuplicateAutomationPointId(AutomationPointId),
    DuplicateMarkerId(MarkerId),
    InvalidClipRange {
        clip_id: ClipId,
        start_tick: u64,
        end_tick: u64,
    },
    ClipOverlapOnTrack {
        track_id: TrackId,
        first_clip_id: ClipId,
        second_clip_id: ClipId,
    },
    TargetTrackNotFound(TrackId),
    ProtectedTrackConflict(TrackId),
    SpanningClipConflict {
        track_id: TrackId,
        clip_id: ClipId,
    },
    SyntheticClipIdConflict(ClipId),
    SourceOffsetOverflow {
        clip_id: ClipId,
    },
    TickUnderflow,
    PostConditionProtectedTrackMutated(TrackId),
    PostConditionGapNotClosed {
        track_id: TrackId,
        expected_gap_start: u64,
        found_clip_start: u64,
    },
    PostConditionRelativeDrift {
        entity_id: u64,
    },
}

impl fmt::Display for GapCloseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyDeletionRange => write!(f, "删除区间长度必须大于零"),
            Self::InvalidDeletionRange {
                start_tick,
                end_tick,
            } => write!(
                f,
                "删除区间起止位置无效：起点 {start_tick}，终点 {end_tick}"
            ),
            Self::DeletionRangeTooLarge { span_ticks } => {
                write!(f, "删除区间跨度超出允许上限：{span_ticks}")
            }
            Self::TooManyTracks { count } => {
                write!(f, "轨道数量超出允许上限：{count}")
            }
            Self::TooManyClipsOnTrack { track_id, count } => {
                write!(f, "轨道 {} 的片段数量超出上限：{count}", track_id.0)
            }
            Self::TooManyAutomationPoints { track_id, count } => {
                write!(f, "轨道 {} 的自动化节点数量超出上限：{count}", track_id.0)
            }
            Self::TooManyMarkers { count } => {
                write!(f, "编曲标记数量超出允许上限：{count}")
            }
            Self::DuplicateTrackId(track_id) => {
                write!(f, "存在重复的轨道编号：{}", track_id.0)
            }
            Self::DuplicateClipId(clip_id) => {
                write!(f, "存在重复的片段编号：{}", clip_id.0)
            }
            Self::DuplicateAutomationPointId(point_id) => {
                write!(f, "存在重复的自动化节点编号：{}", point_id.0)
            }
            Self::DuplicateMarkerId(marker_id) => {
                write!(f, "存在重复的标记编号：{}", marker_id.0)
            }
            Self::InvalidClipRange {
                clip_id,
                start_tick,
                end_tick,
            } => write!(
                f,
                "片段 {} 起止时间范围无效：起点 {start_tick}，终点 {end_tick}",
                clip_id.0
            ),
            Self::ClipOverlapOnTrack {
                track_id,
                first_clip_id,
                second_clip_id,
            } => write!(
                f,
                "轨道 {} 上的片段 {} 与片段 {} 时间区间发生非法重叠",
                track_id.0, first_clip_id.0, second_clip_id.0
            ),
            Self::TargetTrackNotFound(track_id) => {
                write!(f, "找不到目标轨道：{}", track_id.0)
            }
            Self::ProtectedTrackConflict(track_id) => {
                write!(
                    f,
                    "轨道 {} 处于锁定或冻结状态，禁止执行波纹删除",
                    track_id.0
                )
            }
            Self::SpanningClipConflict { track_id, clip_id } => {
                write!(
                    f,
                    "轨道 {} 上存在跨越删除区间的片段 {}，当前策略禁止执行",
                    track_id.0, clip_id.0
                )
            }
            Self::SyntheticClipIdConflict(clip_id) => {
                write!(f, "切分生成的新片段编号与现有编号冲突：{}", clip_id.0)
            }
            Self::SourceOffsetOverflow { clip_id } => {
                write!(f, "片段 {} 切片后的源素材偏移量发生正向溢出", clip_id.0)
            }
            Self::TickUnderflow => write!(f, "时间位置在波纹前移后发生负向溢出"),
            Self::PostConditionProtectedTrackMutated(track_id) => {
                write!(
                    f,
                    "波纹删除后置校验失败：受保护轨道 {} 被意外修改",
                    track_id.0
                )
            }
            Self::PostConditionGapNotClosed {
                track_id,
                expected_gap_start,
                found_clip_start,
            } => write!(
                f,
                "波纹删除后置校验失败：轨道 {} 间隙未完全闭合，期望起点 {expected_gap_start}，实际起点 {found_clip_start}",
                track_id.0
            ),
            Self::PostConditionRelativeDrift { entity_id } => {
                write!(
                    f,
                    "波纹删除后置校验失败：实体 {entity_id} 的相对间距发生漂移"
                )
            }
        }
    }
}

impl Error for GapCloseError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RippleClip {
    pub clip_id: ClipId,
    pub start_tick: u64,
    pub end_tick: u64,
    pub source_offset_ticks: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RippleAutomationPoint {
    pub point_id: AutomationPointId,
    pub tick: u64,
    pub value_milli: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RippleMarker {
    pub marker_id: MarkerId,
    pub tick: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RippleTrackState {
    pub track_id: TrackId,
    pub locked: bool,
    pub frozen: bool,
    pub group_id: Option<EditGroupId>,
    pub clips: Vec<RippleClip>,
    pub automation_points: Vec<RippleAutomationPoint>,
}

impl RippleTrackState {
    pub fn is_protected(&self) -> bool {
        self.locked || self.frozen
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RippleTimelineSnapshot {
    pub tracks: BTreeMap<TrackId, RippleTrackState>,
    pub markers: BTreeMap<MarkerId, RippleMarker>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RippleDeleteRequest {
    pub anchor_track_id: TrackId,
    pub start_tick: u64,
    pub end_tick: u64,
    pub scope: RippleDeleteScope,
    pub locked_policy: LockedTrackPolicy,
    pub spanning_policy: SpanningClipPolicy,
    pub ripple_markers: bool,
    pub next_synthetic_clip_id: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackGapCloseAction {
    pub track_id: TrackId,
    pub removed_clip_ids: BTreeSet<ClipId>,
    pub trimmed_clip_ids: BTreeSet<ClipId>,
    pub split_clip_pairs: BTreeMap<ClipId, ClipId>,
    pub shifted_clip_count: usize,
    pub removed_automation_count: usize,
    pub shifted_automation_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RippleDeletePlan {
    pub delete_start_tick: u64,
    pub delete_end_tick: u64,
    pub gap_ticks: u64,
    pub affected_tracks: BTreeSet<TrackId>,
    pub skipped_protected_tracks: BTreeSet<TrackId>,
    pub track_actions: BTreeMap<TrackId, TrackGapCloseAction>,
    pub removed_marker_ids: BTreeSet<MarkerId>,
    pub shifted_marker_count: usize,
    pub after_snapshot: RippleTimelineSnapshot,
}

pub fn validate_snapshot(snapshot: &RippleTimelineSnapshot) -> Result<(), GapCloseError> {
    if snapshot.tracks.len() > MAX_RIPPLE_TRACKS {
        return Err(GapCloseError::TooManyTracks {
            count: snapshot.tracks.len(),
        });
    }
    if snapshot.markers.len() > MAX_MARKER_COUNT {
        return Err(GapCloseError::TooManyMarkers {
            count: snapshot.markers.len(),
        });
    }

    let mut seen_clips = BTreeSet::new();
    let mut seen_points = BTreeSet::new();

    for (&key_track_id, track) in &snapshot.tracks {
        if key_track_id != track.track_id {
            return Err(GapCloseError::DuplicateTrackId(track.track_id));
        }
        if track.clips.len() > MAX_CLIPS_PER_TRACK {
            return Err(GapCloseError::TooManyClipsOnTrack {
                track_id: track.track_id,
                count: track.clips.len(),
            });
        }
        if track.automation_points.len() > MAX_AUTOMATION_POINTS_PER_TRACK {
            return Err(GapCloseError::TooManyAutomationPoints {
                track_id: track.track_id,
                count: track.automation_points.len(),
            });
        }

        let mut sorted_clips = track.clips.clone();
        sorted_clips.sort_by_key(|c| (c.start_tick, c.end_tick, c.clip_id));

        let mut prev_clip: Option<&RippleClip> = None;
        for clip in &sorted_clips {
            if clip.end_tick <= clip.start_tick {
                return Err(GapCloseError::InvalidClipRange {
                    clip_id: clip.clip_id,
                    start_tick: clip.start_tick,
                    end_tick: clip.end_tick,
                });
            }
            if !seen_clips.insert(clip.clip_id) {
                return Err(GapCloseError::DuplicateClipId(clip.clip_id));
            }
            if let Some(prev) = prev_clip
                && prev.end_tick > clip.start_tick
            {
                return Err(GapCloseError::ClipOverlapOnTrack {
                    track_id: track.track_id,
                    first_clip_id: prev.clip_id,
                    second_clip_id: clip.clip_id,
                });
            }
            prev_clip = Some(clip);
        }

        for point in &track.automation_points {
            if !seen_points.insert(point.point_id) {
                return Err(GapCloseError::DuplicateAutomationPointId(point.point_id));
            }
        }
    }

    for (&key_marker_id, marker) in &snapshot.markers {
        if key_marker_id != marker.marker_id {
            return Err(GapCloseError::DuplicateMarkerId(marker.marker_id));
        }
    }

    Ok(())
}

pub fn validate_request(
    snapshot: &RippleTimelineSnapshot,
    request: &RippleDeleteRequest,
) -> Result<(BTreeSet<TrackId>, BTreeSet<TrackId>), GapCloseError> {
    if request.end_tick < request.start_tick {
        return Err(GapCloseError::InvalidDeletionRange {
            start_tick: request.start_tick,
            end_tick: request.end_tick,
        });
    }
    let span_ticks = request.end_tick - request.start_tick;
    if span_ticks == 0 {
        return Err(GapCloseError::EmptyDeletionRange);
    }
    if span_ticks > MAX_RIPPLE_SPAN_TICKS {
        return Err(GapCloseError::DeletionRangeTooLarge { span_ticks });
    }

    let anchor_track = snapshot
        .tracks
        .get(&request.anchor_track_id)
        .ok_or(GapCloseError::TargetTrackNotFound(request.anchor_track_id))?;

    if anchor_track.is_protected() {
        return Err(GapCloseError::ProtectedTrackConflict(
            request.anchor_track_id,
        ));
    }

    let mut affected = BTreeSet::new();
    let mut skipped_protected = BTreeSet::new();

    match request.scope {
        RippleDeleteScope::SingleTrack => {
            affected.insert(anchor_track.track_id);
        }
        RippleDeleteScope::EditGroup(group_id) => {
            for (&track_id, track) in &snapshot.tracks {
                if track.group_id == Some(group_id) || track_id == anchor_track.track_id {
                    if track.is_protected() {
                        match request.locked_policy {
                            LockedTrackPolicy::SkipProtected => {
                                skipped_protected.insert(track_id);
                            }
                            LockedTrackPolicy::AbortOnProtectedConflict => {
                                return Err(GapCloseError::ProtectedTrackConflict(track_id));
                            }
                        }
                    } else {
                        affected.insert(track_id);
                    }
                }
            }
        }
        RippleDeleteScope::AllUnlockedTracks => {
            for (&track_id, track) in &snapshot.tracks {
                if track.is_protected() {
                    match request.locked_policy {
                        LockedTrackPolicy::SkipProtected => {
                            skipped_protected.insert(track_id);
                        }
                        LockedTrackPolicy::AbortOnProtectedConflict => {
                            return Err(GapCloseError::ProtectedTrackConflict(track_id));
                        }
                    }
                } else {
                    affected.insert(track_id);
                }
            }
        }
    }

    Ok((affected, skipped_protected))
}

pub fn plan_ripple_delete(
    snapshot: &RippleTimelineSnapshot,
    request: &RippleDeleteRequest,
) -> Result<RippleDeletePlan, GapCloseError> {
    validate_snapshot(snapshot)?;
    let (affected_tracks, skipped_protected_tracks) = validate_request(snapshot, request)?;

    let del_start = request.start_tick;
    let del_end = request.end_tick;
    let gap_ticks = del_end - del_start;

    let mut used_clip_ids = BTreeSet::new();
    for track in snapshot.tracks.values() {
        for clip in &track.clips {
            used_clip_ids.insert(clip.clip_id);
        }
    }

    let mut next_synth_id = request.next_synthetic_clip_id;
    let mut after_tracks = BTreeMap::new();
    let mut track_actions = BTreeMap::new();

    for (&track_id, track) in &snapshot.tracks {
        if !affected_tracks.contains(&track_id) {
            after_tracks.insert(track_id, track.clone());
            continue;
        }

        let mut removed_clip_ids = BTreeSet::new();
        let mut trimmed_clip_ids = BTreeSet::new();
        let mut split_clip_pairs = BTreeMap::new();
        let mut shifted_clip_count = 0usize;
        let mut new_clips = Vec::new();

        let mut sorted_clips = track.clips.clone();
        sorted_clips.sort_by_key(|c| (c.start_tick, c.end_tick, c.clip_id));

        for clip in sorted_clips {
            if clip.end_tick <= del_start {
                new_clips.push(clip);
            } else if clip.start_tick >= del_end {
                let new_start = clip
                    .start_tick
                    .checked_sub(gap_ticks)
                    .ok_or(GapCloseError::TickUnderflow)?;
                let new_end = clip
                    .end_tick
                    .checked_sub(gap_ticks)
                    .ok_or(GapCloseError::TickUnderflow)?;
                new_clips.push(RippleClip {
                    clip_id: clip.clip_id,
                    start_tick: new_start,
                    end_tick: new_end,
                    source_offset_ticks: clip.source_offset_ticks,
                });
                shifted_clip_count += 1;
            } else if clip.start_tick >= del_start && clip.end_tick <= del_end {
                removed_clip_ids.insert(clip.clip_id);
            } else if clip.start_tick < del_start && clip.end_tick > del_end {
                match request.spanning_policy {
                    SpanningClipPolicy::RejectSpanningClip => {
                        return Err(GapCloseError::SpanningClipConflict {
                            track_id,
                            clip_id: clip.clip_id,
                        });
                    }
                    SpanningClipPolicy::PreserveSpanningClip => {
                        new_clips.push(clip);
                    }
                    SpanningClipPolicy::SplitAndCloseGap => {
                        let right_id = ClipId(next_synth_id);
                        if !used_clip_ids.insert(right_id) {
                            return Err(GapCloseError::SyntheticClipIdConflict(right_id));
                        }
                        next_synth_id = next_synth_id
                            .checked_add(1)
                            .ok_or(GapCloseError::SyntheticClipIdConflict(right_id))?;

                        let right_offset_delta = del_end - clip.start_tick;
                        let right_source_offset = clip
                            .source_offset_ticks
                            .checked_add(right_offset_delta)
                            .ok_or(GapCloseError::SourceOffsetOverflow {
                                clip_id: clip.clip_id,
                            })?;
                        let right_end = clip
                            .end_tick
                            .checked_sub(gap_ticks)
                            .ok_or(GapCloseError::TickUnderflow)?;

                        new_clips.push(RippleClip {
                            clip_id: clip.clip_id,
                            start_tick: clip.start_tick,
                            end_tick: del_start,
                            source_offset_ticks: clip.source_offset_ticks,
                        });
                        new_clips.push(RippleClip {
                            clip_id: right_id,
                            start_tick: del_start,
                            end_tick: right_end,
                            source_offset_ticks: right_source_offset,
                        });
                        split_clip_pairs.insert(clip.clip_id, right_id);
                        shifted_clip_count += 1;
                    }
                }
            } else if clip.start_tick < del_start {
                new_clips.push(RippleClip {
                    clip_id: clip.clip_id,
                    start_tick: clip.start_tick,
                    end_tick: del_start,
                    source_offset_ticks: clip.source_offset_ticks,
                });
                trimmed_clip_ids.insert(clip.clip_id);
            } else {
                let offset_delta = del_end - clip.start_tick;
                let new_source_offset = clip.source_offset_ticks.checked_add(offset_delta).ok_or(
                    GapCloseError::SourceOffsetOverflow {
                        clip_id: clip.clip_id,
                    },
                )?;
                let new_end = clip
                    .end_tick
                    .checked_sub(gap_ticks)
                    .ok_or(GapCloseError::TickUnderflow)?;
                new_clips.push(RippleClip {
                    clip_id: clip.clip_id,
                    start_tick: del_start,
                    end_tick: new_end,
                    source_offset_ticks: new_source_offset,
                });
                trimmed_clip_ids.insert(clip.clip_id);
                shifted_clip_count += 1;
            }
        }

        if new_clips.len() > MAX_CLIPS_PER_TRACK {
            return Err(GapCloseError::TooManyClipsOnTrack {
                track_id,
                count: new_clips.len(),
            });
        }

        new_clips.sort_by_key(|c| (c.start_tick, c.end_tick, c.clip_id));
        let mut prev_clip: Option<&RippleClip> = None;
        for clip in &new_clips {
            if clip.end_tick <= clip.start_tick {
                return Err(GapCloseError::InvalidClipRange {
                    clip_id: clip.clip_id,
                    start_tick: clip.start_tick,
                    end_tick: clip.end_tick,
                });
            }
            if let Some(prev) = prev_clip
                && prev.end_tick > clip.start_tick
            {
                return Err(GapCloseError::ClipOverlapOnTrack {
                    track_id,
                    first_clip_id: prev.clip_id,
                    second_clip_id: clip.clip_id,
                });
            }
            prev_clip = Some(clip);
        }

        let mut new_points = Vec::new();
        let mut removed_automation_count = 0usize;
        let mut shifted_automation_count = 0usize;
        for point in &track.automation_points {
            if point.tick < del_start {
                new_points.push(point.clone());
            } else if point.tick < del_end {
                removed_automation_count += 1;
            } else {
                let shifted_tick = point
                    .tick
                    .checked_sub(gap_ticks)
                    .ok_or(GapCloseError::TickUnderflow)?;
                new_points.push(RippleAutomationPoint {
                    point_id: point.point_id,
                    tick: shifted_tick,
                    value_milli: point.value_milli,
                });
                shifted_automation_count += 1;
            }
        }
        new_points.sort_by_key(|p| (p.tick, p.point_id));

        after_tracks.insert(
            track_id,
            RippleTrackState {
                track_id,
                locked: track.locked,
                frozen: track.frozen,
                group_id: track.group_id,
                clips: new_clips,
                automation_points: new_points,
            },
        );

        track_actions.insert(
            track_id,
            TrackGapCloseAction {
                track_id,
                removed_clip_ids,
                trimmed_clip_ids,
                split_clip_pairs,
                shifted_clip_count,
                removed_automation_count,
                shifted_automation_count,
            },
        );
    }

    let mut after_markers = BTreeMap::new();
    let mut removed_marker_ids = BTreeSet::new();
    let mut shifted_marker_count = 0usize;

    if request.ripple_markers {
        for (&marker_id, marker) in &snapshot.markers {
            if marker.tick < del_start {
                after_markers.insert(marker_id, marker.clone());
            } else if marker.tick < del_end {
                removed_marker_ids.insert(marker_id);
            } else {
                let shifted_tick = marker
                    .tick
                    .checked_sub(gap_ticks)
                    .ok_or(GapCloseError::TickUnderflow)?;
                after_markers.insert(
                    marker_id,
                    RippleMarker {
                        marker_id,
                        tick: shifted_tick,
                    },
                );
                shifted_marker_count += 1;
            }
        }
    } else {
        after_markers = snapshot.markers.clone();
    }

    let plan = RippleDeletePlan {
        delete_start_tick: del_start,
        delete_end_tick: del_end,
        gap_ticks,
        affected_tracks,
        skipped_protected_tracks,
        track_actions,
        removed_marker_ids,
        shifted_marker_count,
        after_snapshot: RippleTimelineSnapshot {
            tracks: after_tracks,
            markers: after_markers,
        },
    };

    verify_ripple_delete_postconditions(snapshot, request, &plan)?;
    Ok(plan)
}

pub fn verify_ripple_delete_postconditions(
    before: &RippleTimelineSnapshot,
    request: &RippleDeleteRequest,
    plan: &RippleDeletePlan,
) -> Result<(), GapCloseError> {
    validate_snapshot(&plan.after_snapshot)?;

    for &protected_id in &plan.skipped_protected_tracks {
        let before_track = before.tracks.get(&protected_id);
        let after_track = plan.after_snapshot.tracks.get(&protected_id);
        if before_track != after_track {
            return Err(GapCloseError::PostConditionProtectedTrackMutated(
                protected_id,
            ));
        }
    }

    let del_start = request.start_tick;
    let del_end = request.end_tick;
    let expected_gap = del_end - del_start;

    for &track_id in &plan.affected_tracks {
        let before_track = before
            .tracks
            .get(&track_id)
            .ok_or(GapCloseError::TargetTrackNotFound(track_id))?;
        let after_track = plan
            .after_snapshot
            .tracks
            .get(&track_id)
            .ok_or(GapCloseError::TargetTrackNotFound(track_id))?;

        let after_by_id: BTreeMap<ClipId, &RippleClip> =
            after_track.clips.iter().map(|c| (c.clip_id, c)).collect();

        for clip in &before_track.clips {
            if clip.start_tick >= del_end {
                let expected_start = clip.start_tick - expected_gap;
                let after_clip = after_by_id.get(&clip.clip_id).ok_or(
                    GapCloseError::PostConditionRelativeDrift {
                        entity_id: clip.clip_id.0,
                    },
                )?;
                if after_clip.start_tick != expected_start {
                    return Err(GapCloseError::PostConditionGapNotClosed {
                        track_id,
                        expected_gap_start: expected_start,
                        found_clip_start: after_clip.start_tick,
                    });
                }
            } else if clip.end_tick <= del_start {
                let after_clip = after_by_id.get(&clip.clip_id).ok_or(
                    GapCloseError::PostConditionRelativeDrift {
                        entity_id: clip.clip_id.0,
                    },
                )?;
                if after_clip.start_tick != clip.start_tick || after_clip.end_tick != clip.end_tick
                {
                    return Err(GapCloseError::PostConditionRelativeDrift {
                        entity_id: clip.clip_id.0,
                    });
                }
            }
        }

        let after_points: BTreeMap<AutomationPointId, &RippleAutomationPoint> = after_track
            .automation_points
            .iter()
            .map(|p| (p.point_id, p))
            .collect();
        for point in &before_track.automation_points {
            if point.tick >= del_end {
                let expected_tick = point.tick - expected_gap;
                let after_point = after_points.get(&point.point_id).ok_or(
                    GapCloseError::PostConditionRelativeDrift {
                        entity_id: point.point_id.0,
                    },
                )?;
                if after_point.tick != expected_tick {
                    return Err(GapCloseError::PostConditionRelativeDrift {
                        entity_id: point.point_id.0,
                    });
                }
            }
        }
    }

    if request.ripple_markers {
        for (&marker_id, marker) in &before.markers {
            if marker.tick >= del_end {
                let expected_tick = marker.tick - expected_gap;
                let after_marker = plan.after_snapshot.markers.get(&marker_id).ok_or(
                    GapCloseError::PostConditionRelativeDrift {
                        entity_id: marker_id.0,
                    },
                )?;
                if after_marker.tick != expected_tick {
                    return Err(GapCloseError::PostConditionRelativeDrift {
                        entity_id: marker_id.0,
                    });
                }
            }
        }
    }

    Ok(())
}

pub fn compute_total_shifted_entities(plan: &RippleDeletePlan) -> usize {
    let track_shifted: usize = plan
        .track_actions
        .values()
        .map(|a| a.shifted_clip_count + a.shifted_automation_count)
        .sum();
    track_shifted + plan.shifted_marker_count
}

#[cfg(test)]
mod tests;
