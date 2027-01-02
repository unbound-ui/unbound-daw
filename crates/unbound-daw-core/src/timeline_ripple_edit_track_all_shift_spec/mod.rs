use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct TrackId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct ClipId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct AutomationLaneId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct AutomationPointId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RippleScope {
    SingleTrack { track_id: TrackId },
    AllTracks,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RippleLockedTrackPolicy {
    Exempt,
    Reject,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RippleBoundaryPolicy {
    StrictStart,
    IncludeCrossing,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RippleAutomationFollow {
    Follow,
    Freeze,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RippleEditConfig {
    pub scope: RippleScope,
    pub anchor_tick: u64,
    pub delta_ticks: i64,
    pub locked_policy: RippleLockedTrackPolicy,
    pub boundary_policy: RippleBoundaryPolicy,
    pub automation_follow: RippleAutomationFollow,
    pub min_tick: u64,
    pub allow_overlap: bool,
}

impl RippleEditConfig {
    pub fn single_track(track_id: TrackId, anchor_tick: u64, delta_ticks: i64) -> Self {
        Self {
            scope: RippleScope::SingleTrack { track_id },
            anchor_tick,
            delta_ticks,
            locked_policy: RippleLockedTrackPolicy::Reject,
            boundary_policy: RippleBoundaryPolicy::StrictStart,
            automation_follow: RippleAutomationFollow::Follow,
            min_tick: 0,
            allow_overlap: false,
        }
    }

    pub fn all_tracks(anchor_tick: u64, delta_ticks: i64) -> Self {
        Self {
            scope: RippleScope::AllTracks,
            anchor_tick,
            delta_ticks,
            locked_policy: RippleLockedTrackPolicy::Exempt,
            boundary_policy: RippleBoundaryPolicy::StrictStart,
            automation_follow: RippleAutomationFollow::Follow,
            min_tick: 0,
            allow_overlap: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Clip {
    pub id: ClipId,
    pub track_id: TrackId,
    pub start_tick: u64,
    pub length_ticks: u64,
    pub locked: bool,
}

impl Clip {
    pub fn new(
        id: ClipId,
        track_id: TrackId,
        start_tick: u64,
        length_ticks: u64,
        locked: bool,
    ) -> Self {
        Self {
            id,
            track_id,
            start_tick,
            length_ticks,
            locked,
        }
    }

    pub fn end_tick(&self) -> Result<u64, RippleEditError> {
        self.start_tick
            .checked_add(self.length_ticks)
            .ok_or(RippleEditError::TickOverflow {
                context: "片段结束位置溢出",
            })
    }

    pub fn validate(&self) -> Result<(), RippleEditError> {
        if self.length_ticks == 0 {
            return Err(RippleEditError::InvalidClipLength { clip_id: self.id });
        }
        let _ = self.end_tick()?;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AutomationPoint {
    pub id: AutomationPointId,
    pub tick: u64,
    pub value_milli: i64,
}

impl AutomationPoint {
    pub fn new(id: AutomationPointId, tick: u64, value_milli: i64) -> Self {
        Self {
            id,
            tick,
            value_milli,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AutomationLane {
    pub id: AutomationLaneId,
    pub track_id: TrackId,
    pub follow_enabled: bool,
    pub points: BTreeMap<AutomationPointId, AutomationPoint>,
}

impl AutomationLane {
    pub fn new(id: AutomationLaneId, track_id: TrackId, follow_enabled: bool) -> Self {
        Self {
            id,
            track_id,
            follow_enabled,
            points: BTreeMap::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Track {
    pub id: TrackId,
    pub locked: bool,
    pub clips: BTreeMap<ClipId, Clip>,
    pub lanes: BTreeMap<AutomationLaneId, AutomationLane>,
}

impl Track {
    pub fn new(id: TrackId, locked: bool) -> Self {
        Self {
            id,
            locked,
            clips: BTreeMap::new(),
            lanes: BTreeMap::new(),
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TimelineState {
    pub tracks: BTreeMap<TrackId, Track>,
}

impl TimelineState {
    pub fn new() -> Self {
        Self {
            tracks: BTreeMap::new(),
        }
    }

    pub fn add_track(&mut self, track: Track) -> Result<(), RippleEditError> {
        if self.tracks.contains_key(&track.id) {
            return Err(RippleEditError::DuplicateTrack(track.id));
        }
        self.tracks.insert(track.id, track);
        Ok(())
    }

    pub fn add_clip(&mut self, clip: Clip) -> Result<(), RippleEditError> {
        clip.validate()?;
        let track = self
            .tracks
            .get_mut(&clip.track_id)
            .ok_or(RippleEditError::TargetTrackMissing(clip.track_id))?;
        if track.clips.contains_key(&clip.id) {
            return Err(RippleEditError::DuplicateClip {
                track_id: track.id,
                clip_id: clip.id,
            });
        }
        track.clips.insert(clip.id, clip);
        Ok(())
    }

    pub fn add_lane(&mut self, lane: AutomationLane) -> Result<(), RippleEditError> {
        let track = self
            .tracks
            .get_mut(&lane.track_id)
            .ok_or(RippleEditError::TargetTrackMissing(lane.track_id))?;
        if track.lanes.contains_key(&lane.id) {
            return Err(RippleEditError::DuplicateLane {
                track_id: track.id,
                lane_id: lane.id,
            });
        }
        track.lanes.insert(lane.id, lane);
        Ok(())
    }

    pub fn add_point(
        &mut self,
        track_id: TrackId,
        lane_id: AutomationLaneId,
        point: AutomationPoint,
    ) -> Result<(), RippleEditError> {
        let track = self
            .tracks
            .get_mut(&track_id)
            .ok_or(RippleEditError::TargetTrackMissing(track_id))?;
        let lane = track
            .lanes
            .get_mut(&lane_id)
            .ok_or(RippleEditError::TargetLaneMissing { track_id, lane_id })?;
        if lane.points.contains_key(&point.id) {
            return Err(RippleEditError::DuplicatePoint {
                track_id,
                lane_id,
                point_id: point.id,
            });
        }
        lane.points.insert(point.id, point);
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RippleSkipReason {
    TrackLocked,
    ClipLocked,
    AutomationFollowDisabled,
    BeforeAnchor,
    ZeroDelta,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShiftedClipRecord {
    pub track_id: TrackId,
    pub clip_id: ClipId,
    pub old_start_tick: u64,
    pub new_start_tick: u64,
    pub delta_ticks: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShiftedPointRecord {
    pub track_id: TrackId,
    pub lane_id: AutomationLaneId,
    pub point_id: AutomationPointId,
    pub old_tick: u64,
    pub new_tick: u64,
    pub delta_ticks: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SkippedTrackRecord {
    pub track_id: TrackId,
    pub reason: RippleSkipReason,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RippleEditPlan {
    pub scope: RippleScope,
    pub anchor_tick: u64,
    pub delta_ticks: i64,
    pub shifted_clips: Vec<ShiftedClipRecord>,
    pub shifted_points: Vec<ShiftedPointRecord>,
    pub skipped_tracks: Vec<SkippedTrackRecord>,
    pub exempt_tracks: BTreeSet<TrackId>,
    pub affected_tracks: BTreeSet<TrackId>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RippleEditReport {
    pub plan: RippleEditPlan,
    pub applied_clip_count: usize,
    pub applied_point_count: usize,
    pub exempt_track_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RippleEditError {
    TargetTrackMissing(TrackId),
    TargetLaneMissing {
        track_id: TrackId,
        lane_id: AutomationLaneId,
    },
    DuplicateTrack(TrackId),
    DuplicateClip {
        track_id: TrackId,
        clip_id: ClipId,
    },
    DuplicateLane {
        track_id: TrackId,
        lane_id: AutomationLaneId,
    },
    DuplicatePoint {
        track_id: TrackId,
        lane_id: AutomationLaneId,
        point_id: AutomationPointId,
    },
    InvalidClipLength {
        clip_id: ClipId,
    },
    TickOverflow {
        context: &'static str,
    },
    TickUnderflow {
        tick: u64,
        delta_ticks: i64,
        min_tick: u64,
    },
    DeltaNegationOverflow {
        delta_ticks: i64,
    },
    LockedTrackBlocked(TrackId),
    ClipOverlap {
        track_id: TrackId,
        left_clip_id: ClipId,
        right_clip_id: ClipId,
        overlap_start: u64,
        overlap_end: u64,
    },
    AutomationPointCollision {
        track_id: TrackId,
        lane_id: AutomationLaneId,
        tick: u64,
    },
}

impl fmt::Display for RippleEditError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TargetTrackMissing(track_id) => {
                write!(f, "目标轨道不存在：{}", track_id.0)
            }
            Self::TargetLaneMissing { track_id, lane_id } => {
                write!(f, "轨道 {} 下的自动化通道 {} 不存在", track_id.0, lane_id.0)
            }
            Self::DuplicateTrack(track_id) => {
                write!(f, "轨道编号重复：{}", track_id.0)
            }
            Self::DuplicateClip { track_id, clip_id } => {
                write!(f, "轨道 {} 下片段编号重复：{}", track_id.0, clip_id.0)
            }
            Self::DuplicateLane { track_id, lane_id } => {
                write!(f, "轨道 {} 下自动化通道编号重复：{}", track_id.0, lane_id.0)
            }
            Self::DuplicatePoint {
                track_id,
                lane_id,
                point_id,
            } => {
                write!(
                    f,
                    "轨道 {} 自动化通道 {} 下控制点编号重复：{}",
                    track_id.0, lane_id.0, point_id.0
                )
            }
            Self::InvalidClipLength { clip_id } => {
                write!(f, "片段 {} 长度必须大于零", clip_id.0)
            }
            Self::TickOverflow { context } => {
                write!(f, "时间刻度溢出：{}", context)
            }
            Self::TickUnderflow {
                tick,
                delta_ticks,
                min_tick,
            } => {
                write!(
                    f,
                    "时间刻度下溢：位置 {} 叠加偏移 {} 后低于最小刻度 {}",
                    tick, delta_ticks, min_tick
                )
            }
            Self::DeltaNegationOverflow { delta_ticks } => {
                write!(f, "波纹偏移量无法取反：{}", delta_ticks)
            }
            Self::LockedTrackBlocked(track_id) => {
                write!(f, "轨道 {} 已锁定，拒绝执行波纹编辑", track_id.0)
            }
            Self::ClipOverlap {
                track_id,
                left_clip_id,
                right_clip_id,
                overlap_start,
                overlap_end,
            } => {
                write!(
                    f,
                    "轨道 {} 上片段 {} 与片段 {} 在区间 [{}, {}) 发生重叠",
                    track_id.0, left_clip_id.0, right_clip_id.0, overlap_start, overlap_end
                )
            }
            Self::AutomationPointCollision {
                track_id,
                lane_id,
                tick,
            } => {
                write!(
                    f,
                    "轨道 {} 自动化通道 {} 在刻度 {} 出现控制点冲突",
                    track_id.0, lane_id.0, tick
                )
            }
        }
    }
}

impl Error for RippleEditError {}

pub fn apply_delta_checked(
    tick: u64,
    delta_ticks: i64,
    min_tick: u64,
) -> Result<u64, RippleEditError> {
    let shifted = if delta_ticks >= 0 {
        tick.checked_add(delta_ticks as u64)
            .ok_or(RippleEditError::TickOverflow {
                context: "正向波纹偏移溢出",
            })?
    } else {
        let magnitude = delta_ticks.unsigned_abs();
        tick.checked_sub(magnitude)
            .ok_or(RippleEditError::TickUnderflow {
                tick,
                delta_ticks,
                min_tick,
            })?
    };

    if shifted < min_tick {
        return Err(RippleEditError::TickUnderflow {
            tick,
            delta_ticks,
            min_tick,
        });
    }

    Ok(shifted)
}

pub fn clip_matches_anchor(
    clip: &Clip,
    anchor_tick: u64,
    policy: RippleBoundaryPolicy,
) -> Result<bool, RippleEditError> {
    let end_tick = clip.end_tick()?;
    let matches = match policy {
        RippleBoundaryPolicy::StrictStart => clip.start_tick >= anchor_tick,
        RippleBoundaryPolicy::IncludeCrossing => end_tick > anchor_tick,
    };
    Ok(matches)
}

pub fn invert_ripple_config(
    config: &RippleEditConfig,
) -> Result<RippleEditConfig, RippleEditError> {
    let inverse_delta =
        config
            .delta_ticks
            .checked_neg()
            .ok_or(RippleEditError::DeltaNegationOverflow {
                delta_ticks: config.delta_ticks,
            })?;

    Ok(RippleEditConfig {
        scope: config.scope,
        anchor_tick: config.anchor_tick,
        delta_ticks: inverse_delta,
        locked_policy: config.locked_policy,
        boundary_policy: config.boundary_policy,
        automation_follow: config.automation_follow,
        min_tick: config.min_tick,
        allow_overlap: config.allow_overlap,
    })
}

pub fn plan_ripple_edit(
    state: &TimelineState,
    config: &RippleEditConfig,
) -> Result<RippleEditPlan, RippleEditError> {
    let target_track_ids: Vec<TrackId> = match config.scope {
        RippleScope::SingleTrack { track_id } => {
            if !state.tracks.contains_key(&track_id) {
                return Err(RippleEditError::TargetTrackMissing(track_id));
            }
            vec![track_id]
        }
        RippleScope::AllTracks => state.tracks.keys().copied().collect(),
    };

    let mut shifted_clips = Vec::new();
    let mut shifted_points = Vec::new();
    let mut skipped_tracks = Vec::new();
    let mut exempt_tracks = BTreeSet::new();
    let mut affected_tracks = BTreeSet::new();

    for track_id in target_track_ids {
        let Some(track) = state.tracks.get(&track_id) else {
            return Err(RippleEditError::TargetTrackMissing(track_id));
        };

        if config.delta_ticks == 0 {
            skipped_tracks.push(SkippedTrackRecord {
                track_id,
                reason: RippleSkipReason::ZeroDelta,
            });
            continue;
        }

        if track.locked {
            match config.locked_policy {
                RippleLockedTrackPolicy::Exempt => {
                    exempt_tracks.insert(track_id);
                    skipped_tracks.push(SkippedTrackRecord {
                        track_id,
                        reason: RippleSkipReason::TrackLocked,
                    });
                    continue;
                }
                RippleLockedTrackPolicy::Reject => {
                    return Err(RippleEditError::LockedTrackBlocked(track_id));
                }
            }
        }

        let mut planned_intervals: Vec<(u64, u64, ClipId)> = Vec::new();
        let mut track_changed = false;

        for clip in track.clips.values() {
            clip.validate()?;
            let should_shift = !clip.locked
                && clip_matches_anchor(clip, config.anchor_tick, config.boundary_policy)?;

            let new_start = if should_shift {
                let shifted =
                    apply_delta_checked(clip.start_tick, config.delta_ticks, config.min_tick)?;
                let _ = shifted.checked_add(clip.length_ticks).ok_or(
                    RippleEditError::TickOverflow {
                        context: "偏移后片段结束位置溢出",
                    },
                )?;
                shifted_clips.push(ShiftedClipRecord {
                    track_id,
                    clip_id: clip.id,
                    old_start_tick: clip.start_tick,
                    new_start_tick: shifted,
                    delta_ticks: config.delta_ticks,
                });
                track_changed = true;
                shifted
            } else {
                clip.start_tick
            };

            let new_end =
                new_start
                    .checked_add(clip.length_ticks)
                    .ok_or(RippleEditError::TickOverflow {
                        context: "片段区间校验结束位置溢出",
                    })?;
            planned_intervals.push((new_start, new_end, clip.id));
        }

        if !config.allow_overlap {
            planned_intervals.sort_by_key(|item| (item.0, item.2));
            for pair in planned_intervals.windows(2) {
                let left = pair[0];
                let right = pair[1];
                if left.1 > right.0 {
                    return Err(RippleEditError::ClipOverlap {
                        track_id,
                        left_clip_id: left.2,
                        right_clip_id: right.2,
                        overlap_start: right.0,
                        overlap_end: left.1.min(right.1),
                    });
                }
            }
        }

        if config.automation_follow == RippleAutomationFollow::Follow {
            for lane in track.lanes.values() {
                if !lane.follow_enabled {
                    continue;
                }
                let mut occupied_ticks: BTreeSet<u64> = BTreeSet::new();
                for point in lane.points.values() {
                    let should_shift = point.tick >= config.anchor_tick;
                    let new_tick = if should_shift {
                        let shifted =
                            apply_delta_checked(point.tick, config.delta_ticks, config.min_tick)?;
                        shifted_points.push(ShiftedPointRecord {
                            track_id,
                            lane_id: lane.id,
                            point_id: point.id,
                            old_tick: point.tick,
                            new_tick: shifted,
                            delta_ticks: config.delta_ticks,
                        });
                        track_changed = true;
                        shifted
                    } else {
                        point.tick
                    };

                    if !occupied_ticks.insert(new_tick) {
                        return Err(RippleEditError::AutomationPointCollision {
                            track_id,
                            lane_id: lane.id,
                            tick: new_tick,
                        });
                    }
                }
            }
        }

        if track_changed {
            affected_tracks.insert(track_id);
        }
    }

    Ok(RippleEditPlan {
        scope: config.scope,
        anchor_tick: config.anchor_tick,
        delta_ticks: config.delta_ticks,
        shifted_clips,
        shifted_points,
        skipped_tracks,
        exempt_tracks,
        affected_tracks,
    })
}

pub fn apply_ripple_edit_in_place(
    state: &mut TimelineState,
    config: &RippleEditConfig,
) -> Result<RippleEditReport, RippleEditError> {
    let plan = plan_ripple_edit(state, config)?;

    for record in &plan.shifted_clips {
        if let Some(track) = state.tracks.get_mut(&record.track_id)
            && let Some(clip) = track.clips.get_mut(&record.clip_id)
        {
            clip.start_tick = record.new_start_tick;
        }
    }

    for record in &plan.shifted_points {
        if let Some(track) = state.tracks.get_mut(&record.track_id)
            && let Some(lane) = track.lanes.get_mut(&record.lane_id)
            && let Some(point) = lane.points.get_mut(&record.point_id)
        {
            point.tick = record.new_tick;
        }
    }

    let applied_clip_count = plan.shifted_clips.len();
    let applied_point_count = plan.shifted_points.len();
    let exempt_track_count = plan.exempt_tracks.len();

    Ok(RippleEditReport {
        plan,
        applied_clip_count,
        applied_point_count,
        exempt_track_count,
    })
}

pub fn apply_ripple_edit(
    state: &TimelineState,
    config: &RippleEditConfig,
) -> Result<(TimelineState, RippleEditReport), RippleEditError> {
    let mut next_state = state.clone();
    let report = apply_ripple_edit_in_place(&mut next_state, config)?;
    Ok((next_state, report))
}

#[cfg(test)]
mod tests;
