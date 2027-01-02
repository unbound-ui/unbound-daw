use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct TrackId(pub u64);

#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct GroupId(pub u64);

#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct ClipId(pub u64);

#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct LaneId(pub u64);

#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct PointId(pub u64);

#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct MarkerId(pub u64);

#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct MeterChangeId(pub u64);

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum RippleMode {
    Off,
    PerTrack,
    AllTracks,
    LinkedGroup,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum TimeLockMode {
    MusicalRelative,
    SmpteAbsolute,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RippleOperation {
    InsertSilence {
        track_id: TrackId,
        anchor_tick: i64,
        duration_ticks: i64,
    },
    RippleDelete {
        track_id: TrackId,
        start_tick: i64,
        end_tick: i64,
    },
    RippleTrim {
        track_id: TrackId,
        clip_id: ClipId,
        new_end_tick: i64,
    },
    RippleShift {
        track_id: TrackId,
        pivot_tick: i64,
        delta_ticks: i64,
    },
}

impl RippleOperation {
    pub fn primary_track_id(&self) -> TrackId {
        match *self {
            Self::InsertSilence { track_id, .. }
            | Self::RippleDelete { track_id, .. }
            | Self::RippleTrim { track_id, .. }
            | Self::RippleShift { track_id, .. } => track_id,
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct GlobalFollowPolicy {
    pub follow_markers: bool,
    pub follow_meter_changes: bool,
    pub allow_global_shift_in_group_mode: bool,
    pub protect_locked_tracks: bool,
    pub protect_smpte_clips: bool,
}

impl Default for GlobalFollowPolicy {
    fn default() -> Self {
        Self {
            follow_markers: true,
            follow_meter_changes: true,
            allow_global_shift_in_group_mode: false,
            protect_locked_tracks: true,
            protect_smpte_clips: true,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrackSpec {
    pub id: TrackId,
    pub name: String,
    pub locked: bool,
    pub group_ids: BTreeSet<GroupId>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TimelineClip {
    pub id: ClipId,
    pub track_id: TrackId,
    pub start_tick: i64,
    pub end_tick: i64,
    pub time_lock: TimeLockMode,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AutomationPoint {
    pub id: PointId,
    pub lane_id: LaneId,
    pub track_id: TrackId,
    pub tick: i64,
    pub value_milli: i32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GlobalMarker {
    pub id: MarkerId,
    pub name: String,
    pub tick: i64,
    pub smpte_locked: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TimeSignatureChange {
    pub id: MeterChangeId,
    pub tick: i64,
    pub numerator: u8,
    pub denominator: u8,
    pub smpte_locked: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TimelineSnapshot {
    pub tracks: BTreeMap<TrackId, TrackSpec>,
    pub clips: BTreeMap<ClipId, TimelineClip>,
    pub automation_points: BTreeMap<PointId, AutomationPoint>,
    pub markers: BTreeMap<MarkerId, GlobalMarker>,
    pub meter_changes: BTreeMap<MeterChangeId, TimeSignatureChange>,
}

impl TimelineSnapshot {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn insert_track(&mut self, track: TrackSpec) {
        self.tracks.insert(track.id, track);
    }

    pub fn insert_clip(&mut self, clip: TimelineClip) -> Result<(), RippleError> {
        if !self.tracks.contains_key(&clip.track_id) {
            return Err(RippleError::TrackNotFound(clip.track_id));
        }
        if clip.start_tick < 0 || clip.end_tick <= clip.start_tick {
            return Err(RippleError::InvalidRange {
                start_tick: clip.start_tick,
                end_tick: clip.end_tick,
            });
        }
        self.clips.insert(clip.id, clip);
        Ok(())
    }

    pub fn insert_automation_point(&mut self, point: AutomationPoint) -> Result<(), RippleError> {
        if !self.tracks.contains_key(&point.track_id) {
            return Err(RippleError::TrackNotFound(point.track_id));
        }
        if point.tick < 0 {
            return Err(RippleError::NegativeTimeUnderflow {
                entity_label: format!("自动化断点 {}", point.id.0),
                target_tick: point.tick,
            });
        }
        self.automation_points.insert(point.id, point);
        Ok(())
    }

    pub fn insert_marker(&mut self, marker: GlobalMarker) -> Result<(), RippleError> {
        if marker.tick < 0 {
            return Err(RippleError::NegativeTimeUnderflow {
                entity_label: format!("全局标记 {}", marker.id.0),
                target_tick: marker.tick,
            });
        }
        self.markers.insert(marker.id, marker);
        Ok(())
    }

    pub fn insert_meter_change(&mut self, meter: TimeSignatureChange) -> Result<(), RippleError> {
        if meter.tick < 0 {
            return Err(RippleError::NegativeTimeUnderflow {
                entity_label: format!("拍号变更点 {}", meter.id.0),
                target_tick: meter.tick,
            });
        }
        if meter.numerator == 0 || !meter.denominator.is_power_of_two() {
            return Err(RippleError::InvalidTimeSignature {
                meter_id: meter.id,
                numerator: meter.numerator,
                denominator: meter.denominator,
            });
        }
        self.meter_changes.insert(meter.id, meter);
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RippleError {
    TrackNotFound(TrackId),
    ClipNotFound(ClipId),
    ClipTrackMismatch {
        clip_id: ClipId,
        target_track: TrackId,
        owner_track: TrackId,
    },
    InvalidRange {
        start_tick: i64,
        end_tick: i64,
    },
    InvalidDuration(i64),
    NegativeAnchor(i64),
    InvalidTimeSignature {
        meter_id: MeterChangeId,
        numerator: u8,
        denominator: u8,
    },
    LockedTrackBlocked {
        track_id: TrackId,
    },
    SmpteLockedClipTrimForbidden(ClipId),
    SmpteClipCollision {
        moving_clip: ClipId,
        locked_clip: ClipId,
        track_id: TrackId,
    },
    ClipOverlapConflict {
        first_clip: ClipId,
        second_clip: ClipId,
        track_id: TrackId,
    },
    NegativeTimeUnderflow {
        entity_label: String,
        target_tick: i64,
    },
    ArithmeticOverflow,
    TransactionStateMismatch,
}

impl fmt::Display for RippleError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TrackNotFound(id) => write!(f, "未找到编号为 {} 的轨道", id.0),
            Self::ClipNotFound(id) => write!(f, "未找到编号为 {} 的时间轴片段", id.0),
            Self::ClipTrackMismatch {
                clip_id,
                target_track,
                owner_track,
            } => write!(
                f,
                "片段 {} 归属于轨道 {}，与请求目标轨道 {} 不一致",
                clip_id.0, owner_track.0, target_track.0
            ),
            Self::InvalidRange {
                start_tick,
                end_tick,
            } => write!(
                f,
                "时间区间非法：起始刻 {} 与结束刻 {} 不满足非负且严格递增约束",
                start_tick, end_tick
            ),
            Self::InvalidDuration(duration) => {
                write!(f, "插入空白时长非法：{} 必须严格大于零", duration)
            }
            Self::NegativeAnchor(anchor) => {
                write!(f, "操作锚点时间非法：{} 不能为负数", anchor)
            }
            Self::InvalidTimeSignature {
                meter_id,
                numerator,
                denominator,
            } => write!(
                f,
                "拍号变更点 {} 的拍号 {}/{} 非法",
                meter_id.0, numerator, denominator
            ),
            Self::LockedTrackBlocked { track_id } => {
                write!(
                    f,
                    "轨道 {} 处于锁定保护状态，已阻断本次波纹位移事务",
                    track_id.0
                )
            }
            Self::SmpteLockedClipTrimForbidden(clip_id) => {
                write!(
                    f,
                    "片段 {} 已启用绝对时间锁定，禁止执行波纹裁剪操作",
                    clip_id.0
                )
            }
            Self::SmpteClipCollision {
                moving_clip,
                locked_clip,
                track_id,
            } => write!(
                f,
                "轨道 {} 上的位移片段 {} 与绝对时间锁定片段 {} 发生时间轴碰撞",
                track_id.0, moving_clip.0, locked_clip.0
            ),
            Self::ClipOverlapConflict {
                first_clip,
                second_clip,
                track_id,
            } => write!(
                f,
                "轨道 {} 上的片段 {} 与片段 {} 在波纹位移后发生重叠冲突",
                track_id.0, first_clip.0, second_clip.0
            ),
            Self::NegativeTimeUnderflow {
                entity_label,
                target_tick,
            } => write!(
                f,
                "{} 位移后目标时间 {} 下溢为负数，已触发边界保护并回滚",
                entity_label, target_tick
            ),
            Self::ArithmeticOverflow => write!(f, "时间轴位移演算过程中发生整数算术溢出"),
            Self::TransactionStateMismatch => {
                write!(f, "事务状态校验失败：当前时间轴快照与事务记录不匹配")
            }
        }
    }
}

impl Error for RippleError {}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClipShiftDelta {
    pub clip_id: ClipId,
    pub track_id: TrackId,
    pub before_start: i64,
    pub before_end: i64,
    pub after_start: i64,
    pub after_end: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClipRemovalRecord {
    pub clip: TimelineClip,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AutomationShiftDelta {
    pub point_id: PointId,
    pub lane_id: LaneId,
    pub track_id: TrackId,
    pub before_tick: i64,
    pub after_tick: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AutomationRemovalRecord {
    pub point: AutomationPoint,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MarkerShiftDelta {
    pub marker_id: MarkerId,
    pub before_tick: i64,
    pub after_tick: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MeterShiftDelta {
    pub meter_id: MeterChangeId,
    pub before_tick: i64,
    pub after_tick: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RippleDiffReport {
    pub mode: RippleMode,
    pub delta_ticks: i64,
    pub pivot_tick: i64,
    pub affected_tracks: BTreeSet<TrackId>,
    pub skipped_locked_tracks: BTreeSet<TrackId>,
    pub skipped_smpte_clips: BTreeSet<ClipId>,
    pub skipped_smpte_markers: BTreeSet<MarkerId>,
    pub skipped_smpte_meters: BTreeSet<MeterChangeId>,
    pub clip_shifts: Vec<ClipShiftDelta>,
    pub removed_clips: Vec<ClipRemovalRecord>,
    pub automation_shifts: Vec<AutomationShiftDelta>,
    pub removed_automation_points: Vec<AutomationRemovalRecord>,
    pub marker_shifts: Vec<MarkerShiftDelta>,
    pub meter_shifts: Vec<MeterShiftDelta>,
}

impl RippleDiffReport {
    pub fn total_shifted_entities(&self) -> usize {
        self.clip_shifts.len()
            + self.automation_shifts.len()
            + self.marker_shifts.len()
            + self.meter_shifts.len()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RippleTransaction {
    pub report: RippleDiffReport,
    pub before_snapshot: TimelineSnapshot,
    pub after_snapshot: TimelineSnapshot,
}

pub struct RippleEditEngine;

impl RippleEditEngine {
    pub fn dry_run(
        snapshot: &TimelineSnapshot,
        mode: RippleMode,
        operation: &RippleOperation,
        policy: &GlobalFollowPolicy,
    ) -> Result<RippleTransaction, RippleError> {
        let primary_track_id = operation.primary_track_id();
        let primary_track = snapshot
            .tracks
            .get(&primary_track_id)
            .ok_or(RippleError::TrackNotFound(primary_track_id))?;

        if primary_track.locked {
            return Err(RippleError::LockedTrackBlocked {
                track_id: primary_track_id,
            });
        }

        let (affected_tracks, skipped_locked_tracks) =
            Self::resolve_target_tracks(snapshot, primary_track, mode, policy)?;

        let mut next = snapshot.clone();
        let mut report = RippleDiffReport {
            mode,
            delta_ticks: 0,
            pivot_tick: 0,
            affected_tracks: affected_tracks.clone(),
            skipped_locked_tracks,
            skipped_smpte_clips: BTreeSet::new(),
            skipped_smpte_markers: BTreeSet::new(),
            skipped_smpte_meters: BTreeSet::new(),
            clip_shifts: Vec::new(),
            removed_clips: Vec::new(),
            automation_shifts: Vec::new(),
            removed_automation_points: Vec::new(),
            marker_shifts: Vec::new(),
            meter_shifts: Vec::new(),
        };

        let should_shift_globals = match mode {
            RippleMode::AllTracks => true,
            RippleMode::LinkedGroup => policy.allow_global_shift_in_group_mode,
            RippleMode::Off | RippleMode::PerTrack => false,
        };

        match *operation {
            RippleOperation::InsertSilence {
                anchor_tick,
                duration_ticks,
                ..
            } => {
                if anchor_tick < 0 {
                    return Err(RippleError::NegativeAnchor(anchor_tick));
                }
                if duration_ticks <= 0 {
                    return Err(RippleError::InvalidDuration(duration_ticks));
                }
                report.pivot_tick = anchor_tick;
                if mode != RippleMode::Off {
                    report.delta_ticks = duration_ticks;
                    Self::apply_uniform_shift(
                        &mut next,
                        &affected_tracks,
                        anchor_tick,
                        duration_ticks,
                        None,
                        should_shift_globals,
                        policy,
                        &mut report,
                    )?;
                }
            }
            RippleOperation::RippleDelete {
                start_tick,
                end_tick,
                ..
            } => {
                if start_tick < 0 || end_tick <= start_tick {
                    return Err(RippleError::InvalidRange {
                        start_tick,
                        end_tick,
                    });
                }
                let span = end_tick
                    .checked_sub(start_tick)
                    .ok_or(RippleError::ArithmeticOverflow)?;
                let delta = span.checked_neg().ok_or(RippleError::ArithmeticOverflow)?;
                report.pivot_tick = start_tick;
                report.delta_ticks = if mode == RippleMode::Off { 0 } else { delta };

                Self::apply_delete_window(
                    &mut next,
                    &affected_tracks,
                    start_tick,
                    end_tick,
                    report.delta_ticks,
                    should_shift_globals,
                    policy,
                    &mut report,
                )?;
            }
            RippleOperation::RippleTrim {
                track_id,
                clip_id,
                new_end_tick,
            } => {
                let target_clip = next
                    .clips
                    .get(&clip_id)
                    .cloned()
                    .ok_or(RippleError::ClipNotFound(clip_id))?;
                if target_clip.track_id != track_id {
                    return Err(RippleError::ClipTrackMismatch {
                        clip_id,
                        target_track: track_id,
                        owner_track: target_clip.track_id,
                    });
                }
                if target_clip.time_lock == TimeLockMode::SmpteAbsolute {
                    return Err(RippleError::SmpteLockedClipTrimForbidden(clip_id));
                }
                if new_end_tick <= target_clip.start_tick {
                    return Err(RippleError::InvalidRange {
                        start_tick: target_clip.start_tick,
                        end_tick: new_end_tick,
                    });
                }

                let old_end = target_clip.end_tick;
                let delta = new_end_tick
                    .checked_sub(old_end)
                    .ok_or(RippleError::ArithmeticOverflow)?;
                report.pivot_tick = old_end;

                if let Some(clip_mut) = next.clips.get_mut(&clip_id) {
                    clip_mut.end_tick = new_end_tick;
                }
                if new_end_tick != old_end {
                    report.clip_shifts.push(ClipShiftDelta {
                        clip_id,
                        track_id,
                        before_start: target_clip.start_tick,
                        before_end: old_end,
                        after_start: target_clip.start_tick,
                        after_end: new_end_tick,
                    });
                }

                if mode != RippleMode::Off && delta != 0 {
                    report.delta_ticks = delta;
                    Self::apply_uniform_shift(
                        &mut next,
                        &affected_tracks,
                        old_end,
                        delta,
                        Some(clip_id),
                        should_shift_globals,
                        policy,
                        &mut report,
                    )?;
                }
            }
            RippleOperation::RippleShift {
                pivot_tick,
                delta_ticks,
                ..
            } => {
                if pivot_tick < 0 {
                    return Err(RippleError::NegativeAnchor(pivot_tick));
                }
                report.pivot_tick = pivot_tick;
                if mode != RippleMode::Off && delta_ticks != 0 {
                    report.delta_ticks = delta_ticks;
                    Self::apply_uniform_shift(
                        &mut next,
                        &affected_tracks,
                        pivot_tick,
                        delta_ticks,
                        None,
                        should_shift_globals,
                        policy,
                        &mut report,
                    )?;
                }
            }
        }

        Self::validate_post_shift_barriers(&next, &affected_tracks, policy)?;

        Ok(RippleTransaction {
            report,
            before_snapshot: snapshot.clone(),
            after_snapshot: next,
        })
    }

    pub fn commit(
        timeline: &mut TimelineSnapshot,
        tx: &RippleTransaction,
    ) -> Result<(), RippleError> {
        if *timeline != tx.before_snapshot {
            return Err(RippleError::TransactionStateMismatch);
        }
        *timeline = tx.after_snapshot.clone();
        Ok(())
    }

    pub fn rollback(
        timeline: &mut TimelineSnapshot,
        tx: &RippleTransaction,
    ) -> Result<(), RippleError> {
        if *timeline != tx.after_snapshot {
            return Err(RippleError::TransactionStateMismatch);
        }
        *timeline = tx.before_snapshot.clone();
        Ok(())
    }

    pub fn apply_or_rollback(
        timeline: &mut TimelineSnapshot,
        mode: RippleMode,
        operation: &RippleOperation,
        policy: &GlobalFollowPolicy,
    ) -> Result<RippleTransaction, RippleError> {
        let tx = Self::dry_run(timeline, mode, operation, policy)?;
        Self::commit(timeline, &tx)?;
        Ok(tx)
    }

    fn resolve_target_tracks(
        snapshot: &TimelineSnapshot,
        primary_track: &TrackSpec,
        mode: RippleMode,
        policy: &GlobalFollowPolicy,
    ) -> Result<(BTreeSet<TrackId>, BTreeSet<TrackId>), RippleError> {
        let mut candidates = BTreeSet::new();
        match mode {
            RippleMode::Off | RippleMode::PerTrack => {
                candidates.insert(primary_track.id);
            }
            RippleMode::AllTracks => {
                for id in snapshot.tracks.keys() {
                    candidates.insert(*id);
                }
            }
            RippleMode::LinkedGroup => {
                candidates.insert(primary_track.id);
                if !primary_track.group_ids.is_empty() {
                    for (id, track) in &snapshot.tracks {
                        let shares_group = track
                            .group_ids
                            .iter()
                            .any(|group| primary_track.group_ids.contains(group));
                        if shares_group {
                            candidates.insert(*id);
                        }
                    }
                }
            }
        }

        let mut affected = BTreeSet::new();
        let mut skipped_locked = BTreeSet::new();
        for track_id in candidates {
            if let Some(track) = snapshot.tracks.get(&track_id) {
                if track.locked {
                    if policy.protect_locked_tracks {
                        return Err(RippleError::LockedTrackBlocked { track_id });
                    }
                    skipped_locked.insert(track_id);
                } else {
                    affected.insert(track_id);
                }
            }
        }

        Ok((affected, skipped_locked))
    }

    #[allow(clippy::too_many_arguments)]
    fn apply_uniform_shift(
        next: &mut TimelineSnapshot,
        affected_tracks: &BTreeSet<TrackId>,
        pivot_tick: i64,
        delta: i64,
        excluded_clip: Option<ClipId>,
        should_shift_globals: bool,
        policy: &GlobalFollowPolicy,
        report: &mut RippleDiffReport,
    ) -> Result<(), RippleError> {
        for clip in next.clips.values_mut() {
            if Some(clip.id) == excluded_clip || !affected_tracks.contains(&clip.track_id) {
                continue;
            }
            if clip.start_tick < pivot_tick {
                continue;
            }
            if clip.time_lock == TimeLockMode::SmpteAbsolute {
                report.skipped_smpte_clips.insert(clip.id);
                continue;
            }

            let new_start = clip
                .start_tick
                .checked_add(delta)
                .ok_or(RippleError::ArithmeticOverflow)?;
            let new_end = clip
                .end_tick
                .checked_add(delta)
                .ok_or(RippleError::ArithmeticOverflow)?;
            if new_start < 0 {
                return Err(RippleError::NegativeTimeUnderflow {
                    entity_label: format!("时间轴片段 {}", clip.id.0),
                    target_tick: new_start,
                });
            }

            report.clip_shifts.push(ClipShiftDelta {
                clip_id: clip.id,
                track_id: clip.track_id,
                before_start: clip.start_tick,
                before_end: clip.end_tick,
                after_start: new_start,
                after_end: new_end,
            });
            clip.start_tick = new_start;
            clip.end_tick = new_end;
        }

        for point in next.automation_points.values_mut() {
            if !affected_tracks.contains(&point.track_id) || point.tick < pivot_tick {
                continue;
            }
            let new_tick = point
                .tick
                .checked_add(delta)
                .ok_or(RippleError::ArithmeticOverflow)?;
            if new_tick < 0 {
                return Err(RippleError::NegativeTimeUnderflow {
                    entity_label: format!("自动化断点 {}", point.id.0),
                    target_tick: new_tick,
                });
            }
            report.automation_shifts.push(AutomationShiftDelta {
                point_id: point.id,
                lane_id: point.lane_id,
                track_id: point.track_id,
                before_tick: point.tick,
                after_tick: new_tick,
            });
            point.tick = new_tick;
        }

        if should_shift_globals {
            Self::shift_global_markers_and_meters(next, pivot_tick, delta, policy, report)?;
        }

        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    fn apply_delete_window(
        next: &mut TimelineSnapshot,
        affected_tracks: &BTreeSet<TrackId>,
        start_tick: i64,
        end_tick: i64,
        delta: i64,
        should_shift_globals: bool,
        policy: &GlobalFollowPolicy,
        report: &mut RippleDiffReport,
    ) -> Result<(), RippleError> {
        let mut clips_to_remove = Vec::new();

        for (clip_id, clip) in &mut next.clips {
            if !affected_tracks.contains(&clip.track_id) {
                continue;
            }
            if clip.time_lock == TimeLockMode::SmpteAbsolute {
                if clip.end_tick > start_tick {
                    report.skipped_smpte_clips.insert(*clip_id);
                }
                continue;
            }

            if clip.start_tick >= start_tick && clip.end_tick <= end_tick {
                clips_to_remove.push(*clip_id);
                report
                    .removed_clips
                    .push(ClipRemovalRecord { clip: clip.clone() });
                continue;
            }

            if clip.start_tick >= end_tick {
                if delta == 0 {
                    continue;
                }
                let new_start = clip
                    .start_tick
                    .checked_add(delta)
                    .ok_or(RippleError::ArithmeticOverflow)?;
                let new_end = clip
                    .end_tick
                    .checked_add(delta)
                    .ok_or(RippleError::ArithmeticOverflow)?;
                if new_start < 0 {
                    return Err(RippleError::NegativeTimeUnderflow {
                        entity_label: format!("时间轴片段 {}", clip.id.0),
                        target_tick: new_start,
                    });
                }
                report.clip_shifts.push(ClipShiftDelta {
                    clip_id: clip.id,
                    track_id: clip.track_id,
                    before_start: clip.start_tick,
                    before_end: clip.end_tick,
                    after_start: new_start,
                    after_end: new_end,
                });
                clip.start_tick = new_start;
                clip.end_tick = new_end;
                continue;
            }

            if clip.start_tick < end_tick && clip.end_tick > start_tick {
                let before_start = clip.start_tick;
                let before_end = clip.end_tick;
                let (new_start, new_end) =
                    if clip.start_tick < start_tick && clip.end_tick <= end_tick {
                        (clip.start_tick, start_tick)
                    } else if clip.start_tick >= start_tick && clip.end_tick > end_tick {
                        if delta == 0 {
                            (end_tick, clip.end_tick)
                        } else {
                            let tail_end = clip
                                .end_tick
                                .checked_add(delta)
                                .ok_or(RippleError::ArithmeticOverflow)?;
                            (start_tick, tail_end)
                        }
                    } else if delta == 0 {
                        (clip.start_tick, start_tick)
                    } else {
                        let contracted_end = clip
                            .end_tick
                            .checked_add(delta)
                            .ok_or(RippleError::ArithmeticOverflow)?;
                        (clip.start_tick, contracted_end)
                    };

                if new_start < 0 {
                    return Err(RippleError::NegativeTimeUnderflow {
                        entity_label: format!("时间轴片段 {}", clip.id.0),
                        target_tick: new_start,
                    });
                }
                if new_end <= new_start {
                    clips_to_remove.push(*clip_id);
                    report
                        .removed_clips
                        .push(ClipRemovalRecord { clip: clip.clone() });
                } else {
                    report.clip_shifts.push(ClipShiftDelta {
                        clip_id: clip.id,
                        track_id: clip.track_id,
                        before_start,
                        before_end,
                        after_start: new_start,
                        after_end: new_end,
                    });
                    clip.start_tick = new_start;
                    clip.end_tick = new_end;
                }
            }
        }

        for clip_id in clips_to_remove {
            next.clips.remove(&clip_id);
        }

        let mut points_to_remove = Vec::new();
        for (point_id, point) in &mut next.automation_points {
            if !affected_tracks.contains(&point.track_id) {
                continue;
            }
            if point.tick >= start_tick && point.tick < end_tick {
                points_to_remove.push(*point_id);
                report
                    .removed_automation_points
                    .push(AutomationRemovalRecord {
                        point: point.clone(),
                    });
            } else if point.tick >= end_tick && delta != 0 {
                let new_tick = point
                    .tick
                    .checked_add(delta)
                    .ok_or(RippleError::ArithmeticOverflow)?;
                if new_tick < 0 {
                    return Err(RippleError::NegativeTimeUnderflow {
                        entity_label: format!("自动化断点 {}", point.id.0),
                        target_tick: new_tick,
                    });
                }
                report.automation_shifts.push(AutomationShiftDelta {
                    point_id: point.id,
                    lane_id: point.lane_id,
                    track_id: point.track_id,
                    before_tick: point.tick,
                    after_tick: new_tick,
                });
                point.tick = new_tick;
            }
        }

        for point_id in points_to_remove {
            next.automation_points.remove(&point_id);
        }

        if should_shift_globals && delta != 0 {
            Self::shift_global_markers_and_meters_for_delete(
                next, start_tick, end_tick, delta, policy, report,
            )?;
        }

        Ok(())
    }

    fn shift_global_markers_and_meters(
        next: &mut TimelineSnapshot,
        pivot_tick: i64,
        delta: i64,
        policy: &GlobalFollowPolicy,
        report: &mut RippleDiffReport,
    ) -> Result<(), RippleError> {
        if policy.follow_markers {
            for marker in next.markers.values_mut() {
                if marker.tick < pivot_tick {
                    continue;
                }
                if marker.smpte_locked {
                    report.skipped_smpte_markers.insert(marker.id);
                    continue;
                }
                let new_tick = marker
                    .tick
                    .checked_add(delta)
                    .ok_or(RippleError::ArithmeticOverflow)?;
                if new_tick < 0 {
                    return Err(RippleError::NegativeTimeUnderflow {
                        entity_label: format!("全局标记 {}", marker.id.0),
                        target_tick: new_tick,
                    });
                }
                report.marker_shifts.push(MarkerShiftDelta {
                    marker_id: marker.id,
                    before_tick: marker.tick,
                    after_tick: new_tick,
                });
                marker.tick = new_tick;
            }
        }

        if policy.follow_meter_changes {
            for meter in next.meter_changes.values_mut() {
                if meter.tick < pivot_tick {
                    continue;
                }
                if meter.smpte_locked {
                    report.skipped_smpte_meters.insert(meter.id);
                    continue;
                }
                let new_tick = meter
                    .tick
                    .checked_add(delta)
                    .ok_or(RippleError::ArithmeticOverflow)?;
                if new_tick < 0 {
                    return Err(RippleError::NegativeTimeUnderflow {
                        entity_label: format!("拍号变更点 {}", meter.id.0),
                        target_tick: new_tick,
                    });
                }
                report.meter_shifts.push(MeterShiftDelta {
                    meter_id: meter.id,
                    before_tick: meter.tick,
                    after_tick: new_tick,
                });
                meter.tick = new_tick;
            }
        }

        Ok(())
    }

    fn shift_global_markers_and_meters_for_delete(
        next: &mut TimelineSnapshot,
        start_tick: i64,
        end_tick: i64,
        delta: i64,
        policy: &GlobalFollowPolicy,
        report: &mut RippleDiffReport,
    ) -> Result<(), RippleError> {
        if policy.follow_markers {
            for marker in next.markers.values_mut() {
                if marker.tick < start_tick {
                    continue;
                }
                if marker.smpte_locked {
                    report.skipped_smpte_markers.insert(marker.id);
                    continue;
                }
                let new_tick = if marker.tick < end_tick {
                    start_tick
                } else {
                    marker
                        .tick
                        .checked_add(delta)
                        .ok_or(RippleError::ArithmeticOverflow)?
                };
                if new_tick < 0 {
                    return Err(RippleError::NegativeTimeUnderflow {
                        entity_label: format!("全局标记 {}", marker.id.0),
                        target_tick: new_tick,
                    });
                }
                if new_tick != marker.tick {
                    report.marker_shifts.push(MarkerShiftDelta {
                        marker_id: marker.id,
                        before_tick: marker.tick,
                        after_tick: new_tick,
                    });
                    marker.tick = new_tick;
                }
            }
        }

        if policy.follow_meter_changes {
            for meter in next.meter_changes.values_mut() {
                if meter.tick < start_tick {
                    continue;
                }
                if meter.smpte_locked {
                    report.skipped_smpte_meters.insert(meter.id);
                    continue;
                }
                let new_tick = if meter.tick < end_tick {
                    start_tick
                } else {
                    meter
                        .tick
                        .checked_add(delta)
                        .ok_or(RippleError::ArithmeticOverflow)?
                };
                if new_tick < 0 {
                    return Err(RippleError::NegativeTimeUnderflow {
                        entity_label: format!("拍号变更点 {}", meter.id.0),
                        target_tick: new_tick,
                    });
                }
                if new_tick != meter.tick {
                    report.meter_shifts.push(MeterShiftDelta {
                        meter_id: meter.id,
                        before_tick: meter.tick,
                        after_tick: new_tick,
                    });
                    meter.tick = new_tick;
                }
            }
        }

        Ok(())
    }

    fn validate_post_shift_barriers(
        snapshot: &TimelineSnapshot,
        affected_tracks: &BTreeSet<TrackId>,
        policy: &GlobalFollowPolicy,
    ) -> Result<(), RippleError> {
        let mut by_track: BTreeMap<TrackId, Vec<&TimelineClip>> = BTreeMap::new();
        for clip in snapshot.clips.values() {
            if affected_tracks.contains(&clip.track_id) {
                by_track.entry(clip.track_id).or_default().push(clip);
            }
        }

        for (track_id, mut track_clips) in by_track {
            track_clips.sort_by_key(|c| (c.start_tick, c.end_tick, c.id));
            for i in 0..track_clips.len() {
                for j in (i + 1)..track_clips.len() {
                    let a = track_clips[i];
                    let b = track_clips[j];
                    if b.start_tick >= a.end_tick {
                        break;
                    }
                    let a_smpte = a.time_lock == TimeLockMode::SmpteAbsolute;
                    let b_smpte = b.time_lock == TimeLockMode::SmpteAbsolute;
                    if policy.protect_smpte_clips && (a_smpte ^ b_smpte) {
                        let (moving_clip, locked_clip) =
                            if a_smpte { (b.id, a.id) } else { (a.id, b.id) };
                        return Err(RippleError::SmpteClipCollision {
                            moving_clip,
                            locked_clip,
                            track_id,
                        });
                    }
                    return Err(RippleError::ClipOverlapConflict {
                        first_clip: a.id,
                        second_clip: b.id,
                        track_id,
                    });
                }
            }
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests;
