#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const MAX_TIMELINE_TICKS: u64 = 4_800_000_000;
const MAX_RIPPLE_SHIFT_TICKS: u64 = 480_000_000;
const MAX_TRACKS: usize = 2_048;
const MAX_CLIPS_PER_TRACK: usize = 65_536;
const MAX_MARKERS: usize = 16_384;
const MAX_AUTOMATION_LANES: usize = 8_192;
const MAX_AUTOMATION_POINTS_PER_LANE: usize = 131_072;
const MAX_UNDO_ITEMS: usize = 524_288;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TrackId(pub u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ClipId(pub u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MarkerId(pub u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct LaneId(pub u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PointId(pub u64);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TimelineClip {
    pub id: ClipId,
    pub start_tick: u64,
    pub length_ticks: u64,
    pub source_offset_ticks: u64,
    pub locked: bool,
}

impl TimelineClip {
    pub fn end_tick(&self) -> Result<u64, RippleError> {
        self.start_tick
            .checked_add(self.length_ticks)
            .ok_or(RippleError::TimelineOverflow {
                entity: "片段",
                id: self.id.0,
            })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrackState {
    pub id: TrackId,
    pub name: String,
    pub locked: bool,
    pub ripple_exempt: bool,
    pub clips: Vec<TimelineClip>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TimelineMarker {
    pub id: MarkerId,
    pub label: String,
    pub position_tick: u64,
    pub locked: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AutomationPoint {
    pub id: PointId,
    pub tick: u64,
    pub value_milli: i32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AutomationLane {
    pub id: LaneId,
    pub track_id: TrackId,
    pub parameter: String,
    pub locked: bool,
    pub points: Vec<AutomationPoint>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TimelineState {
    pub tracks: Vec<TrackState>,
    pub markers: Vec<TimelineMarker>,
    pub automation_lanes: Vec<AutomationLane>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RippleScope {
    SingleTrack { track_id: TrackId },
    SelectedTracks { track_ids: Vec<TrackId> },
    AllTracks,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RippleOperation {
    InsertGap {
        anchor_tick: u64,
        duration_ticks: u64,
    },
    DeleteRange {
        start_tick: u64,
        end_tick: u64,
    },
    SlipOffset {
        anchor_tick: u64,
        delta_ticks: i64,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LockedTrackPolicy {
    ExemptLocked,
    StrictReject,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MarkerSyncPolicy {
    FollowAllTracksOnly,
    AlwaysSync,
    Disabled,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AutomationSyncPolicy {
    FollowAffectedTracks,
    FollowAllUnlocked,
    Disabled,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RippleConfig {
    pub locked_track_policy: LockedTrackPolicy,
    pub marker_sync_policy: MarkerSyncPolicy,
    pub automation_sync_policy: AutomationSyncPolicy,
    pub allow_clip_trim_on_delete: bool,
}

impl Default for RippleConfig {
    fn default() -> Self {
        Self {
            locked_track_policy: LockedTrackPolicy::ExemptLocked,
            marker_sync_policy: MarkerSyncPolicy::FollowAllTracksOnly,
            automation_sync_policy: AutomationSyncPolicy::FollowAffectedTracks,
            allow_clip_trim_on_delete: true,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RippleRequest {
    pub scope: RippleScope,
    pub operation: RippleOperation,
    pub config: RippleConfig,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClipChange {
    pub track_id: TrackId,
    pub clip_id: ClipId,
    pub before: TimelineClip,
    pub after: Option<TimelineClip>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MarkerChange {
    pub marker_id: MarkerId,
    pub before: TimelineMarker,
    pub after: Option<TimelineMarker>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AutomationPointChange {
    pub lane_id: LaneId,
    pub point_id: PointId,
    pub before: AutomationPoint,
    pub after: Option<AutomationPoint>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RipplePlan {
    pub operation: RippleOperation,
    pub affected_tracks: Vec<TrackId>,
    pub exempt_tracks: Vec<TrackId>,
    pub exempt_markers: Vec<MarkerId>,
    pub exempt_lanes: Vec<LaneId>,
    pub clip_changes: Vec<ClipChange>,
    pub marker_changes: Vec<MarkerChange>,
    pub automation_changes: Vec<AutomationPointChange>,
    pub net_delta_ticks: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RippleUndoPlan {
    pub inverse_operation: RippleOperation,
    pub prior_tracks: Vec<TrackState>,
    pub prior_markers: Vec<TimelineMarker>,
    pub prior_automation_lanes: Vec<AutomationLane>,
    pub clip_restore_count: usize,
    pub marker_restore_count: usize,
    pub automation_restore_count: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RippleExecutionResult {
    pub next_timeline: TimelineState,
    pub plan: RipplePlan,
    pub undo_plan: RippleUndoPlan,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RippleError {
    EmptySelection,
    UnknownTrack {
        track_id: u64,
    },
    DuplicateTrack {
        track_id: u64,
    },
    DuplicateClip {
        track_id: u64,
        clip_id: u64,
    },
    DuplicateMarker {
        marker_id: u64,
    },
    DuplicateLane {
        lane_id: u64,
    },
    DuplicatePoint {
        lane_id: u64,
        point_id: u64,
    },
    OrphanAutomationLane {
        lane_id: u64,
        track_id: u64,
    },
    InvalidClipLength {
        clip_id: u64,
    },
    InvalidDeleteRange {
        start_tick: u64,
        end_tick: u64,
    },
    ZeroDurationOperation,
    ShiftMagnitudeExceeded {
        magnitude: u64,
        limit: u64,
    },
    LimitExceeded {
        category: &'static str,
        actual: usize,
        limit: usize,
    },
    LockedTrackConflict {
        track_id: u64,
    },
    LockedClipConflict {
        track_id: u64,
        clip_id: u64,
    },
    ClipTrimDisallowed {
        track_id: u64,
        clip_id: u64,
    },
    ClipOverlapConflict {
        track_id: u64,
        left_clip_id: u64,
        right_clip_id: u64,
    },
    TimelineUnderflow {
        entity: &'static str,
        id: u64,
        delta_ticks: i64,
    },
    TimelineOverflow {
        entity: &'static str,
        id: u64,
    },
    UndoItemLimitExceeded {
        actual: usize,
        limit: usize,
    },
    UndoTrackMissing {
        track_id: u64,
    },
    UndoLaneMissing {
        lane_id: u64,
    },
}

impl fmt::Display for RippleError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptySelection => write!(f, "未选择任何目标轨道，无法执行波纹编辑"),
            Self::UnknownTrack { track_id } => write!(f, "未找到编号为 {track_id} 的轨道"),
            Self::DuplicateTrack { track_id } => write!(f, "存在重复的轨道编号 {track_id}"),
            Self::DuplicateClip { track_id, clip_id } => {
                write!(f, "轨道 {track_id} 内存在重复的片段编号 {clip_id}")
            }
            Self::DuplicateMarker { marker_id } => write!(f, "存在重复的标记点编号 {marker_id}"),
            Self::DuplicateLane { lane_id } => write!(f, "存在重复的自动化通道编号 {lane_id}"),
            Self::DuplicatePoint { lane_id, point_id } => {
                write!(f, "自动化通道 {lane_id} 内存在重复的关键点编号 {point_id}")
            }
            Self::OrphanAutomationLane { lane_id, track_id } => {
                write!(f, "自动化通道 {lane_id} 关联的轨道 {track_id} 不存在")
            }
            Self::InvalidClipLength { clip_id } => {
                write!(f, "片段 {clip_id} 长度必须大于零")
            }
            Self::InvalidDeleteRange {
                start_tick,
                end_tick,
            } => {
                write!(
                    f,
                    "波纹删除区间非法：起始 {start_tick} 必须小于结束 {end_tick}"
                )
            }
            Self::ZeroDurationOperation => write!(f, "波纹编辑偏移或时长必须非零"),
            Self::ShiftMagnitudeExceeded { magnitude, limit } => {
                write!(f, "单次波纹偏移量 {magnitude} 超出安全上限 {limit}")
            }
            Self::LimitExceeded {
                category,
                actual,
                limit,
            } => {
                write!(f, "{category}数量 {actual} 超出系统上限 {limit}")
            }
            Self::LockedTrackConflict { track_id } => {
                write!(f, "轨道 {track_id} 已锁定，禁止执行波纹编辑")
            }
            Self::LockedClipConflict { track_id, clip_id } => {
                write!(
                    f,
                    "轨道 {track_id} 中的片段 {clip_id} 已锁定，无法联动移动或裁剪"
                )
            }
            Self::ClipTrimDisallowed { track_id, clip_id } => {
                write!(
                    f,
                    "当前策略禁止在波纹删除时裁剪轨道 {track_id} 的片段 {clip_id}"
                )
            }
            Self::ClipOverlapConflict {
                track_id,
                left_clip_id,
                right_clip_id,
            } => {
                write!(
                    f,
                    "轨道 {track_id} 在波纹编辑后出现片段重叠冲突：{left_clip_id} 与 {right_clip_id}"
                )
            }
            Self::TimelineUnderflow {
                entity,
                id,
                delta_ticks,
            } => {
                write!(f, "{entity} {id} 应用偏移 {delta_ticks} 后越过时间线起点")
            }
            Self::TimelineOverflow { entity, id } => {
                write!(f, "{entity} {id} 在波纹编辑后超出时间线最大长度")
            }
            Self::UndoItemLimitExceeded { actual, limit } => {
                write!(f, "撤销计划记录项数 {actual} 超出上限 {limit}")
            }
            Self::UndoTrackMissing { track_id } => {
                write!(f, "执行撤销失败：时间线缺少轨道 {track_id}")
            }
            Self::UndoLaneMissing { lane_id } => {
                write!(f, "执行撤销失败：时间线缺少自动化通道 {lane_id}")
            }
        }
    }
}

impl std::error::Error for RippleError {}

pub fn execute_ripple_edit(
    timeline: &TimelineState,
    request: &RippleRequest,
) -> Result<RippleExecutionResult, RippleError> {
    validate_timeline_integrity(timeline)?;
    let (anchor_tick, net_delta_ticks, delete_range) = validate_operation(request.operation)?;
    let (affected_tracks, exempt_tracks) =
        resolve_track_scope(timeline, &request.scope, request.config.locked_track_policy)?;

    let affected_set: BTreeSet<TrackId> = affected_tracks.iter().copied().collect();
    let mut next_tracks = timeline.tracks.clone();
    let mut clip_changes = Vec::new();
    let mut prior_tracks = Vec::new();

    for track in &mut next_tracks {
        if !affected_set.contains(&track.id) {
            continue;
        }
        let before_track = track.clone();
        let (updated_clips, mut track_changes) = apply_operation_to_track(
            track,
            request.operation,
            anchor_tick,
            net_delta_ticks,
            delete_range,
            request.config.allow_clip_trim_on_delete,
        )?;
        validate_no_clip_overlap(track.id, &updated_clips)?;
        if !track_changes.is_empty() {
            prior_tracks.push(before_track);
            clip_changes.append(&mut track_changes);
            track.clips = updated_clips;
        }
    }

    let should_sync_markers = match request.config.marker_sync_policy {
        MarkerSyncPolicy::FollowAllTracksOnly => matches!(request.scope, RippleScope::AllTracks),
        MarkerSyncPolicy::AlwaysSync => true,
        MarkerSyncPolicy::Disabled => false,
    };

    let mut next_markers = timeline.markers.clone();
    let mut marker_changes = Vec::new();
    let mut exempt_markers = Vec::new();
    let mut prior_markers = Vec::new();

    if should_sync_markers {
        let mut rebuilt_markers = Vec::with_capacity(next_markers.len());
        for marker in &next_markers {
            if marker.locked {
                if is_position_impacted(marker.position_tick, request.operation) {
                    exempt_markers.push(marker.id);
                }
                rebuilt_markers.push(marker.clone());
                continue;
            }
            let updated = apply_operation_to_position(
                marker.position_tick,
                request.operation,
                "标记点",
                marker.id.0,
            )?;
            match updated {
                Some(new_pos) if new_pos == marker.position_tick => {
                    rebuilt_markers.push(marker.clone());
                }
                Some(new_pos) => {
                    let mut after_marker = marker.clone();
                    after_marker.position_tick = new_pos;
                    prior_markers.push(marker.clone());
                    marker_changes.push(MarkerChange {
                        marker_id: marker.id,
                        before: marker.clone(),
                        after: Some(after_marker.clone()),
                    });
                    rebuilt_markers.push(after_marker);
                }
                None => {
                    prior_markers.push(marker.clone());
                    marker_changes.push(MarkerChange {
                        marker_id: marker.id,
                        before: marker.clone(),
                        after: None,
                    });
                }
            }
        }
        next_markers = rebuilt_markers;
    }

    let mut next_lanes = timeline.automation_lanes.clone();
    let mut automation_changes = Vec::new();
    let mut exempt_lanes = Vec::new();
    let mut prior_automation_lanes = Vec::new();
    let locked_track_set: BTreeSet<TrackId> = timeline
        .tracks
        .iter()
        .filter(|track| track.locked || track.ripple_exempt)
        .map(|track| track.id)
        .collect();

    for lane in &mut next_lanes {
        let follow_lane = match request.config.automation_sync_policy {
            AutomationSyncPolicy::FollowAffectedTracks => affected_set.contains(&lane.track_id),
            AutomationSyncPolicy::FollowAllUnlocked => !locked_track_set.contains(&lane.track_id),
            AutomationSyncPolicy::Disabled => false,
        };
        if !follow_lane {
            continue;
        }
        if lane.locked {
            if lane
                .points
                .iter()
                .any(|point| is_position_impacted(point.tick, request.operation))
            {
                exempt_lanes.push(lane.id);
            }
            continue;
        }

        let before_lane = lane.clone();
        let mut rebuilt_points = Vec::with_capacity(lane.points.len());
        let mut lane_changed = false;

        for point in &lane.points {
            let updated = apply_operation_to_position(
                point.tick,
                request.operation,
                "自动化关键点",
                point.id.0,
            )?;
            match updated {
                Some(new_tick) if new_tick == point.tick => {
                    rebuilt_points.push(point.clone());
                }
                Some(new_tick) => {
                    let mut after_point = point.clone();
                    after_point.tick = new_tick;
                    automation_changes.push(AutomationPointChange {
                        lane_id: lane.id,
                        point_id: point.id,
                        before: point.clone(),
                        after: Some(after_point.clone()),
                    });
                    rebuilt_points.push(after_point);
                    lane_changed = true;
                }
                None => {
                    automation_changes.push(AutomationPointChange {
                        lane_id: lane.id,
                        point_id: point.id,
                        before: point.clone(),
                        after: None,
                    });
                    lane_changed = true;
                }
            }
        }

        if lane_changed {
            rebuilt_points.sort_by_key(|point| (point.tick, point.id));
            prior_automation_lanes.push(before_lane);
            lane.points = rebuilt_points;
        }
    }

    let undo_item_count = clip_changes
        .len()
        .saturating_add(marker_changes.len())
        .saturating_add(automation_changes.len());
    if undo_item_count > MAX_UNDO_ITEMS {
        return Err(RippleError::UndoItemLimitExceeded {
            actual: undo_item_count,
            limit: MAX_UNDO_ITEMS,
        });
    }

    let inverse_operation = build_inverse_operation(request.operation);
    let undo_plan = RippleUndoPlan {
        inverse_operation,
        prior_tracks,
        prior_markers,
        prior_automation_lanes,
        clip_restore_count: clip_changes.len(),
        marker_restore_count: marker_changes.len(),
        automation_restore_count: automation_changes.len(),
    };

    let plan = RipplePlan {
        operation: request.operation,
        affected_tracks,
        exempt_tracks,
        exempt_markers,
        exempt_lanes,
        clip_changes,
        marker_changes,
        automation_changes,
        net_delta_ticks,
    };

    let next_timeline = TimelineState {
        tracks: next_tracks,
        markers: next_markers,
        automation_lanes: next_lanes,
    };

    Ok(RippleExecutionResult {
        next_timeline,
        plan,
        undo_plan,
    })
}

pub fn apply_ripple_undo(
    current: &TimelineState,
    undo_plan: &RippleUndoPlan,
) -> Result<TimelineState, RippleError> {
    let mut restored_tracks = current.tracks.clone();
    let track_index: BTreeMap<TrackId, usize> = restored_tracks
        .iter()
        .enumerate()
        .map(|(index, track)| (track.id, index))
        .collect();

    for prior_track in &undo_plan.prior_tracks {
        let index =
            track_index
                .get(&prior_track.id)
                .copied()
                .ok_or(RippleError::UndoTrackMissing {
                    track_id: prior_track.id.0,
                })?;
        restored_tracks[index] = prior_track.clone();
    }

    let mut restored_markers = current.markers.clone();
    let mut marker_map: BTreeMap<MarkerId, TimelineMarker> = restored_markers
        .drain(..)
        .map(|marker| (marker.id, marker))
        .collect();
    for prior_marker in &undo_plan.prior_markers {
        marker_map.insert(prior_marker.id, prior_marker.clone());
    }
    let mut next_markers = Vec::with_capacity(marker_map.len());
    let mut seen_markers = BTreeSet::new();
    for marker in &current.markers {
        if let Some(restored) = marker_map.remove(&marker.id) {
            seen_markers.insert(marker.id);
            next_markers.push(restored);
        }
    }
    for (marker_id, restored) in marker_map {
        if seen_markers.insert(marker_id) {
            next_markers.push(restored);
        }
    }
    next_markers.sort_by_key(|marker| (marker.position_tick, marker.id));

    let mut restored_lanes = current.automation_lanes.clone();
    let lane_index: BTreeMap<LaneId, usize> = restored_lanes
        .iter()
        .enumerate()
        .map(|(index, lane)| (lane.id, index))
        .collect();
    for prior_lane in &undo_plan.prior_automation_lanes {
        let index =
            lane_index
                .get(&prior_lane.id)
                .copied()
                .ok_or(RippleError::UndoLaneMissing {
                    lane_id: prior_lane.id.0,
                })?;
        restored_lanes[index] = prior_lane.clone();
    }

    Ok(TimelineState {
        tracks: restored_tracks,
        markers: next_markers,
        automation_lanes: restored_lanes,
    })
}

fn validate_timeline_integrity(timeline: &TimelineState) -> Result<(), RippleError> {
    if timeline.tracks.len() > MAX_TRACKS {
        return Err(RippleError::LimitExceeded {
            category: "轨道",
            actual: timeline.tracks.len(),
            limit: MAX_TRACKS,
        });
    }
    if timeline.markers.len() > MAX_MARKERS {
        return Err(RippleError::LimitExceeded {
            category: "标记点",
            actual: timeline.markers.len(),
            limit: MAX_MARKERS,
        });
    }
    if timeline.automation_lanes.len() > MAX_AUTOMATION_LANES {
        return Err(RippleError::LimitExceeded {
            category: "自动化通道",
            actual: timeline.automation_lanes.len(),
            limit: MAX_AUTOMATION_LANES,
        });
    }

    let mut track_ids = BTreeSet::new();
    for track in &timeline.tracks {
        if !track_ids.insert(track.id) {
            return Err(RippleError::DuplicateTrack {
                track_id: track.id.0,
            });
        }
        if track.clips.len() > MAX_CLIPS_PER_TRACK {
            return Err(RippleError::LimitExceeded {
                category: "单轨片段",
                actual: track.clips.len(),
                limit: MAX_CLIPS_PER_TRACK,
            });
        }
        let mut clip_ids = BTreeSet::new();
        for clip in &track.clips {
            if !clip_ids.insert(clip.id) {
                return Err(RippleError::DuplicateClip {
                    track_id: track.id.0,
                    clip_id: clip.id.0,
                });
            }
            if clip.length_ticks == 0 {
                return Err(RippleError::InvalidClipLength { clip_id: clip.id.0 });
            }
            let end = clip.end_tick()?;
            if end > MAX_TIMELINE_TICKS {
                return Err(RippleError::TimelineOverflow {
                    entity: "片段",
                    id: clip.id.0,
                });
            }
        }
        validate_no_clip_overlap(track.id, &track.clips)?;
    }

    let mut marker_ids = BTreeSet::new();
    for marker in &timeline.markers {
        if !marker_ids.insert(marker.id) {
            return Err(RippleError::DuplicateMarker {
                marker_id: marker.id.0,
            });
        }
        if marker.position_tick > MAX_TIMELINE_TICKS {
            return Err(RippleError::TimelineOverflow {
                entity: "标记点",
                id: marker.id.0,
            });
        }
    }

    let mut lane_ids = BTreeSet::new();
    for lane in &timeline.automation_lanes {
        if !lane_ids.insert(lane.id) {
            return Err(RippleError::DuplicateLane { lane_id: lane.id.0 });
        }
        if !track_ids.contains(&lane.track_id) {
            return Err(RippleError::OrphanAutomationLane {
                lane_id: lane.id.0,
                track_id: lane.track_id.0,
            });
        }
        if lane.points.len() > MAX_AUTOMATION_POINTS_PER_LANE {
            return Err(RippleError::LimitExceeded {
                category: "自动化关键点",
                actual: lane.points.len(),
                limit: MAX_AUTOMATION_POINTS_PER_LANE,
            });
        }
        let mut point_ids = BTreeSet::new();
        for point in &lane.points {
            if !point_ids.insert(point.id) {
                return Err(RippleError::DuplicatePoint {
                    lane_id: lane.id.0,
                    point_id: point.id.0,
                });
            }
            if point.tick > MAX_TIMELINE_TICKS {
                return Err(RippleError::TimelineOverflow {
                    entity: "自动化关键点",
                    id: point.id.0,
                });
            }
        }
    }

    Ok(())
}

fn validate_operation(
    operation: RippleOperation,
) -> Result<(u64, i64, Option<(u64, u64)>), RippleError> {
    match operation {
        RippleOperation::InsertGap {
            anchor_tick,
            duration_ticks,
        } => {
            if duration_ticks == 0 {
                return Err(RippleError::ZeroDurationOperation);
            }
            if duration_ticks > MAX_RIPPLE_SHIFT_TICKS {
                return Err(RippleError::ShiftMagnitudeExceeded {
                    magnitude: duration_ticks,
                    limit: MAX_RIPPLE_SHIFT_TICKS,
                });
            }
            let delta =
                i64::try_from(duration_ticks).map_err(|_| RippleError::ShiftMagnitudeExceeded {
                    magnitude: duration_ticks,
                    limit: MAX_RIPPLE_SHIFT_TICKS,
                })?;
            Ok((anchor_tick, delta, None))
        }
        RippleOperation::DeleteRange {
            start_tick,
            end_tick,
        } => {
            if start_tick >= end_tick {
                return Err(RippleError::InvalidDeleteRange {
                    start_tick,
                    end_tick,
                });
            }
            let span = end_tick.saturating_sub(start_tick);
            if span > MAX_RIPPLE_SHIFT_TICKS {
                return Err(RippleError::ShiftMagnitudeExceeded {
                    magnitude: span,
                    limit: MAX_RIPPLE_SHIFT_TICKS,
                });
            }
            let signed_span =
                i64::try_from(span).map_err(|_| RippleError::ShiftMagnitudeExceeded {
                    magnitude: span,
                    limit: MAX_RIPPLE_SHIFT_TICKS,
                })?;
            let negative_delta =
                signed_span
                    .checked_neg()
                    .ok_or(RippleError::ShiftMagnitudeExceeded {
                        magnitude: span,
                        limit: MAX_RIPPLE_SHIFT_TICKS,
                    })?;
            Ok((end_tick, negative_delta, Some((start_tick, end_tick))))
        }
        RippleOperation::SlipOffset {
            anchor_tick,
            delta_ticks,
        } => {
            if delta_ticks == 0 {
                return Err(RippleError::ZeroDurationOperation);
            }
            let magnitude = delta_ticks.unsigned_abs();
            if magnitude > MAX_RIPPLE_SHIFT_TICKS {
                return Err(RippleError::ShiftMagnitudeExceeded {
                    magnitude,
                    limit: MAX_RIPPLE_SHIFT_TICKS,
                });
            }
            Ok((anchor_tick, delta_ticks, None))
        }
    }
}

fn resolve_track_scope(
    timeline: &TimelineState,
    scope: &RippleScope,
    locked_policy: LockedTrackPolicy,
) -> Result<(Vec<TrackId>, Vec<TrackId>), RippleError> {
    let track_map: BTreeMap<TrackId, &TrackState> = timeline
        .tracks
        .iter()
        .map(|track| (track.id, track))
        .collect();
    let mut affected = Vec::new();
    let mut exempt = Vec::new();

    match scope {
        RippleScope::SingleTrack { track_id } => {
            let track = track_map.get(track_id).ok_or(RippleError::UnknownTrack {
                track_id: track_id.0,
            })?;
            if track.locked {
                return Err(RippleError::LockedTrackConflict {
                    track_id: track_id.0,
                });
            }
            affected.push(*track_id);
        }
        RippleScope::SelectedTracks { track_ids } => {
            if track_ids.is_empty() {
                return Err(RippleError::EmptySelection);
            }
            let mut seen = BTreeSet::new();
            for track_id in track_ids {
                if !seen.insert(*track_id) {
                    continue;
                }
                let track = track_map.get(track_id).ok_or(RippleError::UnknownTrack {
                    track_id: track_id.0,
                })?;
                if track.locked {
                    return Err(RippleError::LockedTrackConflict {
                        track_id: track_id.0,
                    });
                }
                if track.ripple_exempt {
                    exempt.push(*track_id);
                } else {
                    affected.push(*track_id);
                }
            }
        }
        RippleScope::AllTracks => {
            for track in &timeline.tracks {
                if track.locked {
                    if locked_policy == LockedTrackPolicy::StrictReject {
                        return Err(RippleError::LockedTrackConflict {
                            track_id: track.id.0,
                        });
                    }
                    exempt.push(track.id);
                    continue;
                }
                if track.ripple_exempt {
                    exempt.push(track.id);
                    continue;
                }
                affected.push(track.id);
            }
        }
    }

    Ok((affected, exempt))
}

fn apply_operation_to_track(
    track: &TrackState,
    operation: RippleOperation,
    anchor_tick: u64,
    net_delta_ticks: i64,
    delete_range: Option<(u64, u64)>,
    allow_clip_trim: bool,
) -> Result<(Vec<TimelineClip>, Vec<ClipChange>), RippleError> {
    let mut updated_clips = Vec::with_capacity(track.clips.len());
    let mut changes = Vec::new();

    for clip in &track.clips {
        let clip_end = clip.end_tick()?;
        let updated = if let Some((del_start, del_end)) = delete_range {
            apply_delete_range_to_clip(
                track.id,
                clip,
                clip_end,
                del_start,
                del_end,
                allow_clip_trim,
            )?
        } else if clip.start_tick >= anchor_tick {
            if clip.locked {
                return Err(RippleError::LockedClipConflict {
                    track_id: track.id.0,
                    clip_id: clip.id.0,
                });
            }
            let shifted_start =
                shift_tick_checked(clip.start_tick, net_delta_ticks, "片段", clip.id.0)?;
            let shifted_end = shifted_start.checked_add(clip.length_ticks).ok_or(
                RippleError::TimelineOverflow {
                    entity: "片段",
                    id: clip.id.0,
                },
            )?;
            if shifted_end > MAX_TIMELINE_TICKS {
                return Err(RippleError::TimelineOverflow {
                    entity: "片段",
                    id: clip.id.0,
                });
            }
            let mut moved = clip.clone();
            moved.start_tick = shifted_start;
            Some(moved)
        } else if matches!(operation, RippleOperation::SlipOffset { delta_ticks, .. } if delta_ticks < 0)
            && clip_end > anchor_tick
        {
            return Err(RippleError::ClipOverlapConflict {
                track_id: track.id.0,
                left_clip_id: clip.id.0,
                right_clip_id: clip.id.0,
            });
        } else {
            Some(clip.clone())
        };

        match updated {
            Some(after_clip) if after_clip == *clip => {
                updated_clips.push(after_clip);
            }
            Some(after_clip) => {
                changes.push(ClipChange {
                    track_id: track.id,
                    clip_id: clip.id,
                    before: clip.clone(),
                    after: Some(after_clip.clone()),
                });
                updated_clips.push(after_clip);
            }
            None => {
                changes.push(ClipChange {
                    track_id: track.id,
                    clip_id: clip.id,
                    before: clip.clone(),
                    after: None,
                });
            }
        }
    }

    updated_clips.sort_by_key(|clip| (clip.start_tick, clip.id));
    Ok((updated_clips, changes))
}

fn apply_delete_range_to_clip(
    track_id: TrackId,
    clip: &TimelineClip,
    clip_end: u64,
    del_start: u64,
    del_end: u64,
    allow_clip_trim: bool,
) -> Result<Option<TimelineClip>, RippleError> {
    if clip_end <= del_start {
        return Ok(Some(clip.clone()));
    }

    if clip.locked {
        return Err(RippleError::LockedClipConflict {
            track_id: track_id.0,
            clip_id: clip.id.0,
        });
    }

    let span = del_end.saturating_sub(del_start);
    if clip.start_tick >= del_end {
        let mut moved = clip.clone();
        moved.start_tick = clip.start_tick.saturating_sub(span);
        return Ok(Some(moved));
    }

    if clip.start_tick >= del_start && clip_end <= del_end {
        return Ok(None);
    }

    if !allow_clip_trim {
        return Err(RippleError::ClipTrimDisallowed {
            track_id: track_id.0,
            clip_id: clip.id.0,
        });
    }

    if clip.start_tick < del_start && clip_end > del_end {
        let mut trimmed = clip.clone();
        trimmed.length_ticks = clip.length_ticks.saturating_sub(span);
        return Ok(Some(trimmed));
    }

    if clip.start_tick < del_start {
        let mut trimmed = clip.clone();
        trimmed.length_ticks = del_start.saturating_sub(clip.start_tick);
        return Ok(Some(trimmed));
    }

    let removed_head = del_end.saturating_sub(clip.start_tick);
    let mut trimmed = clip.clone();
    trimmed.start_tick = del_start;
    trimmed.length_ticks = clip_end.saturating_sub(del_end);
    trimmed.source_offset_ticks = clip.source_offset_ticks.saturating_add(removed_head);
    Ok(Some(trimmed))
}

fn apply_operation_to_position(
    position: u64,
    operation: RippleOperation,
    entity: &'static str,
    id: u64,
) -> Result<Option<u64>, RippleError> {
    match operation {
        RippleOperation::InsertGap {
            anchor_tick,
            duration_ticks,
        } => {
            if position >= anchor_tick {
                let shifted = position
                    .checked_add(duration_ticks)
                    .ok_or(RippleError::TimelineOverflow { entity, id })?;
                if shifted > MAX_TIMELINE_TICKS {
                    return Err(RippleError::TimelineOverflow { entity, id });
                }
                Ok(Some(shifted))
            } else {
                Ok(Some(position))
            }
        }
        RippleOperation::DeleteRange {
            start_tick,
            end_tick,
        } => {
            if position < start_tick {
                Ok(Some(position))
            } else if position < end_tick {
                Ok(None)
            } else {
                let span = end_tick.saturating_sub(start_tick);
                Ok(Some(position.saturating_sub(span)))
            }
        }
        RippleOperation::SlipOffset {
            anchor_tick,
            delta_ticks,
        } => {
            if position >= anchor_tick {
                Ok(Some(shift_tick_checked(position, delta_ticks, entity, id)?))
            } else {
                Ok(Some(position))
            }
        }
    }
}

fn is_position_impacted(position: u64, operation: RippleOperation) -> bool {
    match operation {
        RippleOperation::InsertGap { anchor_tick, .. } => position >= anchor_tick,
        RippleOperation::DeleteRange { start_tick, .. } => position >= start_tick,
        RippleOperation::SlipOffset { anchor_tick, .. } => position >= anchor_tick,
    }
}

fn shift_tick_checked(
    tick: u64,
    delta_ticks: i64,
    entity: &'static str,
    id: u64,
) -> Result<u64, RippleError> {
    if delta_ticks >= 0 {
        let add = delta_ticks.unsigned_abs();
        let next = tick
            .checked_add(add)
            .ok_or(RippleError::TimelineOverflow { entity, id })?;
        if next > MAX_TIMELINE_TICKS {
            return Err(RippleError::TimelineOverflow { entity, id });
        }
        Ok(next)
    } else {
        let sub = delta_ticks.unsigned_abs();
        tick.checked_sub(sub).ok_or(RippleError::TimelineUnderflow {
            entity,
            id,
            delta_ticks,
        })
    }
}

fn validate_no_clip_overlap(track_id: TrackId, clips: &[TimelineClip]) -> Result<(), RippleError> {
    let mut sorted: Vec<&TimelineClip> = clips.iter().collect();
    sorted.sort_by_key(|clip| (clip.start_tick, clip.id));
    for pair in sorted.windows(2) {
        let left = pair[0];
        let right = pair[1];
        let left_end = left.end_tick()?;
        if left_end > right.start_tick {
            return Err(RippleError::ClipOverlapConflict {
                track_id: track_id.0,
                left_clip_id: left.id.0,
                right_clip_id: right.id.0,
            });
        }
    }
    Ok(())
}

fn build_inverse_operation(operation: RippleOperation) -> RippleOperation {
    match operation {
        RippleOperation::InsertGap {
            anchor_tick,
            duration_ticks,
        } => RippleOperation::DeleteRange {
            start_tick: anchor_tick,
            end_tick: anchor_tick.saturating_add(duration_ticks),
        },
        RippleOperation::DeleteRange {
            start_tick,
            end_tick,
        } => RippleOperation::InsertGap {
            anchor_tick: start_tick,
            duration_ticks: end_tick.saturating_sub(start_tick),
        },
        RippleOperation::SlipOffset {
            anchor_tick,
            delta_ticks,
        } => RippleOperation::SlipOffset {
            anchor_tick,
            delta_ticks: delta_ticks.saturating_neg(),
        },
    }
}
