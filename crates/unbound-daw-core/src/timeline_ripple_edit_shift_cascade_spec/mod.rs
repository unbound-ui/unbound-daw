use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TrackId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ClipId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct EditGroupId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AutomationPointId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RippleScope {
    #[default]
    SingleTrack,
    LockedGroup(EditGroupId),
    AllTracks,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum NegativeOriginPolicy {
    #[default]
    RejectUnderflow,
    ClampToZero,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ClipEligibility {
    #[default]
    AnchorAndAfter,
    StrictlyAfterAnchor,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RippleShiftError {
    AnchorTrackMissing(TrackId),
    AnchorTrackLocked(TrackId),
    AnchorTrackFrozen(TrackId),
    EmptyTimeline,
    DuplicateClipId(ClipId),
    InvalidClipDuration {
        clip_id: ClipId,
        duration: u64,
    },
    ClipTrackMismatch {
        clip_id: ClipId,
        expected: TrackId,
        actual: TrackId,
    },
    AutomationTrackMismatch {
        point_id: AutomationPointId,
        expected: TrackId,
        actual: TrackId,
    },
    NegativeShiftUnderflow {
        track_id: TrackId,
        clip_id: ClipId,
        original_start: u64,
        delta: i64,
    },
    AutomationNegativeUnderflow {
        track_id: TrackId,
        point_id: AutomationPointId,
        original_tick: u64,
        delta: i64,
    },
    TickOverflow {
        track_id: TrackId,
        original_tick: u64,
        delta: i64,
    },
    ClipEndOverflow {
        clip_id: ClipId,
        start_tick: u64,
        duration_ticks: u64,
    },
}

impl fmt::Display for RippleShiftError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::AnchorTrackMissing(track_id) => {
                write!(f, "找不到波纹编辑锚点轨道：{}", track_id.0)
            }
            Self::AnchorTrackLocked(track_id) => {
                write!(f, "锚点轨道已锁定，禁止执行波纹平移：{}", track_id.0)
            }
            Self::AnchorTrackFrozen(track_id) => {
                write!(f, "锚点轨道已冻结，禁止执行波纹平移：{}", track_id.0)
            }
            Self::EmptyTimeline => write!(f, "时间轴为空，无可执行的波纹平移对象"),
            Self::DuplicateClipId(clip_id) => {
                write!(f, "时间轴存在重复片段编号：{}", clip_id.0)
            }
            Self::InvalidClipDuration { clip_id, duration } => {
                write!(
                    f,
                    "片段时长必须大于零：片段 {}，时长 {}",
                    clip_id.0, duration
                )
            }
            Self::ClipTrackMismatch {
                clip_id,
                expected,
                actual,
            } => {
                write!(
                    f,
                    "片段 {} 所属轨道不匹配：期望 {}，实际 {}",
                    clip_id.0, expected.0, actual.0
                )
            }
            Self::AutomationTrackMismatch {
                point_id,
                expected,
                actual,
            } => {
                write!(
                    f,
                    "自动化节点 {} 所属轨道不匹配：期望 {}，实际 {}",
                    point_id.0, expected.0, actual.0
                )
            }
            Self::NegativeShiftUnderflow {
                track_id,
                clip_id,
                original_start,
                delta,
            } => {
                write!(
                    f,
                    "轨道 {} 片段 {} 平移后起点小于零：起点 {}，位移 {}",
                    track_id.0, clip_id.0, original_start, delta
                )
            }
            Self::AutomationNegativeUnderflow {
                track_id,
                point_id,
                original_tick,
                delta,
            } => {
                write!(
                    f,
                    "轨道 {} 自动化节点 {} 平移后时间小于零：原时间 {}，位移 {}",
                    track_id.0, point_id.0, original_tick, delta
                )
            }
            Self::TickOverflow {
                track_id,
                original_tick,
                delta,
            } => {
                write!(
                    f,
                    "轨道 {} 时间戳发生正向溢出：原时间 {}，位移 {}",
                    track_id.0, original_tick, delta
                )
            }
            Self::ClipEndOverflow {
                clip_id,
                start_tick,
                duration_ticks,
            } => {
                write!(
                    f,
                    "片段 {} 结束时间发生正向溢出：起点 {}，时长 {}",
                    clip_id.0, start_tick, duration_ticks
                )
            }
        }
    }
}

impl std::error::Error for RippleShiftError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimelineClip {
    pub id: ClipId,
    pub track_id: TrackId,
    pub start_tick: u64,
    pub duration_ticks: u64,
    pub pinned: bool,
}

impl TimelineClip {
    pub fn end_tick(&self) -> Result<u64, RippleShiftError> {
        self.start_tick
            .checked_add(self.duration_ticks)
            .ok_or(RippleShiftError::ClipEndOverflow {
                clip_id: self.id,
                start_tick: self.start_tick,
                duration_ticks: self.duration_ticks,
            })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AutomationPoint {
    pub id: AutomationPointId,
    pub track_id: TrackId,
    pub tick: u64,
    pub value_milli: i32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackState {
    pub id: TrackId,
    pub locked: bool,
    pub frozen: bool,
    pub group_id: Option<EditGroupId>,
    pub clips: BTreeMap<ClipId, TimelineClip>,
    pub automation_points: BTreeMap<AutomationPointId, AutomationPoint>,
}

impl TrackState {
    pub fn new(id: TrackId) -> Self {
        Self {
            id,
            locked: false,
            frozen: false,
            group_id: None,
            clips: BTreeMap::new(),
            automation_points: BTreeMap::new(),
        }
    }

    pub fn is_protected(&self) -> bool {
        self.locked || self.frozen
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RippleRequest {
    pub anchor_track_id: TrackId,
    pub anchor_tick: u64,
    pub delta_ticks: i64,
    pub scope: RippleScope,
    pub eligibility: ClipEligibility,
    pub negative_policy: NegativeOriginPolicy,
    pub include_automation: bool,
    pub respect_pinned_clips: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClipShiftOutcome {
    pub clip_id: ClipId,
    pub track_id: TrackId,
    pub before_start: u64,
    pub after_start: u64,
    pub applied_delta: i64,
    pub clamped_to_zero: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AutomationShiftOutcome {
    pub point_id: AutomationPointId,
    pub track_id: TrackId,
    pub before_tick: u64,
    pub after_tick: u64,
    pub clamped_to_zero: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RippleCascadePlan {
    pub anchor_track_id: TrackId,
    pub anchor_tick: u64,
    pub requested_delta: i64,
    pub scope: RippleScope,
    pub affected_tracks: BTreeSet<TrackId>,
    pub skipped_locked_tracks: BTreeSet<TrackId>,
    pub skipped_frozen_tracks: BTreeSet<TrackId>,
    pub skipped_pinned_clips: BTreeSet<ClipId>,
    pub clip_shifts: Vec<ClipShiftOutcome>,
    pub automation_shifts: Vec<AutomationShiftOutcome>,
    pub clamped_count: usize,
}

impl RippleCascadePlan {
    pub fn total_shifted_entities(&self) -> usize {
        self.clip_shifts.len() + self.automation_shifts.len()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RippleTimeline {
    pub tracks: BTreeMap<TrackId, TrackState>,
}

impl RippleTimeline {
    pub fn new() -> Self {
        Self {
            tracks: BTreeMap::new(),
        }
    }

    pub fn insert_track(&mut self, track: TrackState) {
        self.tracks.insert(track.id, track);
    }

    pub fn insert_clip(&mut self, clip: TimelineClip) -> Result<(), RippleShiftError> {
        if clip.duration_ticks == 0 {
            return Err(RippleShiftError::InvalidClipDuration {
                clip_id: clip.id,
                duration: clip.duration_ticks,
            });
        }
        let _ = clip.end_tick()?;
        for existing_track in self.tracks.values() {
            if existing_track.clips.contains_key(&clip.id) {
                return Err(RippleShiftError::DuplicateClipId(clip.id));
            }
        }
        let track = self
            .tracks
            .get_mut(&clip.track_id)
            .ok_or(RippleShiftError::AnchorTrackMissing(clip.track_id))?;
        track.clips.insert(clip.id, clip);
        Ok(())
    }

    pub fn insert_automation(&mut self, point: AutomationPoint) -> Result<(), RippleShiftError> {
        let track = self
            .tracks
            .get_mut(&point.track_id)
            .ok_or(RippleShiftError::AnchorTrackMissing(point.track_id))?;
        track.automation_points.insert(point.id, point);
        Ok(())
    }

    pub fn verify_invariants(&self) -> Result<(), RippleShiftError> {
        let mut seen_clips = BTreeSet::new();
        for (&track_id, track) in &self.tracks {
            for (&clip_id, clip) in &track.clips {
                if clip.track_id != track_id {
                    return Err(RippleShiftError::ClipTrackMismatch {
                        clip_id,
                        expected: track_id,
                        actual: clip.track_id,
                    });
                }
                if clip.duration_ticks == 0 {
                    return Err(RippleShiftError::InvalidClipDuration {
                        clip_id: clip_id,
                        duration: clip.duration_ticks,
                    });
                }
                let _ = clip.end_tick()?;
                if !seen_clips.insert(clip_id) {
                    return Err(RippleShiftError::DuplicateClipId(clip_id));
                }
            }
            for (&point_id, point) in &track.automation_points {
                if point.track_id != track_id {
                    return Err(RippleShiftError::AutomationTrackMismatch {
                        point_id,
                        expected: track_id,
                        actual: point.track_id,
                    });
                }
            }
        }
        Ok(())
    }

    pub fn preview_ripple(
        &self,
        request: &RippleRequest,
    ) -> Result<RippleCascadePlan, RippleShiftError> {
        if self.tracks.is_empty() {
            return Err(RippleShiftError::EmptyTimeline);
        }
        self.verify_invariants()?;

        let anchor_track = self.tracks.get(&request.anchor_track_id).ok_or(
            RippleShiftError::AnchorTrackMissing(request.anchor_track_id),
        )?;

        if anchor_track.locked {
            return Err(RippleShiftError::AnchorTrackLocked(request.anchor_track_id));
        }
        if anchor_track.frozen {
            return Err(RippleShiftError::AnchorTrackFrozen(request.anchor_track_id));
        }

        let mut affected_tracks = BTreeSet::new();
        let mut skipped_locked_tracks = BTreeSet::new();
        let mut skipped_frozen_tracks = BTreeSet::new();
        let mut skipped_pinned_clips = BTreeSet::new();
        let mut clip_shifts = Vec::new();
        let mut automation_shifts = Vec::new();
        let mut clamped_count = 0usize;

        for (&track_id, track) in &self.tracks {
            if !track_in_scope(track_id, track, request.anchor_track_id, request.scope) {
                continue;
            }
            if track.locked {
                skipped_locked_tracks.insert(track_id);
                continue;
            }
            if track.frozen {
                skipped_frozen_tracks.insert(track_id);
                continue;
            }

            affected_tracks.insert(track_id);

            for clip in track.clips.values() {
                if !tick_eligible(clip.start_tick, request.anchor_tick, request.eligibility) {
                    continue;
                }
                if request.respect_pinned_clips && clip.pinned {
                    skipped_pinned_clips.insert(clip.id);
                    continue;
                }

                let (after_start, clamped_to_zero) = compute_shifted_tick(
                    track_id,
                    clip.start_tick,
                    request.delta_ticks,
                    request.negative_policy,
                    ShiftTarget::Clip(clip.id),
                )?;

                let end_after = after_start.checked_add(clip.duration_ticks).ok_or(
                    RippleShiftError::ClipEndOverflow {
                        clip_id: clip.id,
                        start_tick: after_start,
                        duration_ticks: clip.duration_ticks,
                    },
                )?;
                let _ = end_after;

                if clamped_to_zero {
                    clamped_count += 1;
                }

                let applied_delta = compute_applied_delta(clip.start_tick, after_start);
                clip_shifts.push(ClipShiftOutcome {
                    clip_id: clip.id,
                    track_id,
                    before_start: clip.start_tick,
                    after_start,
                    applied_delta,
                    clamped_to_zero,
                });
            }

            if request.include_automation {
                for point in track.automation_points.values() {
                    if !tick_eligible(point.tick, request.anchor_tick, request.eligibility) {
                        continue;
                    }
                    let (after_tick, clamped_to_zero) = compute_shifted_tick(
                        track_id,
                        point.tick,
                        request.delta_ticks,
                        request.negative_policy,
                        ShiftTarget::Automation(point.id),
                    )?;
                    if clamped_to_zero {
                        clamped_count += 1;
                    }
                    automation_shifts.push(AutomationShiftOutcome {
                        point_id: point.id,
                        track_id,
                        before_tick: point.tick,
                        after_tick,
                        clamped_to_zero,
                    });
                }
            }
        }

        Ok(RippleCascadePlan {
            anchor_track_id: request.anchor_track_id,
            anchor_tick: request.anchor_tick,
            requested_delta: request.delta_ticks,
            scope: request.scope,
            affected_tracks,
            skipped_locked_tracks,
            skipped_frozen_tracks,
            skipped_pinned_clips,
            clip_shifts,
            automation_shifts,
            clamped_count,
        })
    }

    pub fn apply_ripple(
        &mut self,
        request: &RippleRequest,
    ) -> Result<RippleCascadePlan, RippleShiftError> {
        let plan = self.preview_ripple(request)?;
        for shift in &plan.clip_shifts {
            if let Some(track) = self.tracks.get_mut(&shift.track_id)
                && let Some(clip) = track.clips.get_mut(&shift.clip_id)
            {
                clip.start_tick = shift.after_start;
            }
        }
        for shift in &plan.automation_shifts {
            if let Some(track) = self.tracks.get_mut(&shift.track_id)
                && let Some(point) = track.automation_points.get_mut(&shift.point_id)
            {
                point.tick = shift.after_tick;
            }
        }
        Ok(plan)
    }
}

enum ShiftTarget {
    Clip(ClipId),
    Automation(AutomationPointId),
}

fn track_in_scope(
    track_id: TrackId,
    track: &TrackState,
    anchor_track_id: TrackId,
    scope: RippleScope,
) -> bool {
    match scope {
        RippleScope::SingleTrack => track_id == anchor_track_id,
        RippleScope::LockedGroup(group_id) => {
            track_id == anchor_track_id || track.group_id == Some(group_id)
        }
        RippleScope::AllTracks => true,
    }
}

fn tick_eligible(tick: u64, anchor_tick: u64, eligibility: ClipEligibility) -> bool {
    match eligibility {
        ClipEligibility::AnchorAndAfter => tick >= anchor_tick,
        ClipEligibility::StrictlyAfterAnchor => tick > anchor_tick,
    }
}

fn compute_shifted_tick(
    track_id: TrackId,
    original_tick: u64,
    delta_ticks: i64,
    policy: NegativeOriginPolicy,
    target: ShiftTarget,
) -> Result<(u64, bool), RippleShiftError> {
    if delta_ticks >= 0 {
        let step = delta_ticks as u64;
        let shifted = original_tick
            .checked_add(step)
            .ok_or(RippleShiftError::TickOverflow {
                track_id,
                original_tick,
                delta: delta_ticks,
            })?;
        Ok((shifted, false))
    } else {
        let magnitude = delta_ticks.unsigned_abs();
        if let Some(shifted) = original_tick.checked_sub(magnitude) {
            Ok((shifted, false))
        } else {
            match policy {
                NegativeOriginPolicy::ClampToZero => Ok((0, true)),
                NegativeOriginPolicy::RejectUnderflow => match target {
                    ShiftTarget::Clip(clip_id) => Err(RippleShiftError::NegativeShiftUnderflow {
                        track_id,
                        clip_id,
                        original_start: original_tick,
                        delta: delta_ticks,
                    }),
                    ShiftTarget::Automation(point_id) => {
                        Err(RippleShiftError::AutomationNegativeUnderflow {
                            track_id,
                            point_id,
                            original_tick,
                            delta: delta_ticks,
                        })
                    }
                },
            }
        }
    }
}

fn compute_applied_delta(before: u64, after: u64) -> i64 {
    if after >= before {
        let diff = after - before;
        if diff > i64::MAX as u64 {
            i64::MAX
        } else {
            diff as i64
        }
    } else {
        let diff = before - after;
        if diff > i64::MAX as u64 {
            i64::MIN
        } else {
            -(diff as i64)
        }
    }
}

#[cfg(test)]
mod tests;
