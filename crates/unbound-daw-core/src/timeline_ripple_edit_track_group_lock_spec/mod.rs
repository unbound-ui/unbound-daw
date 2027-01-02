use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TrackId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct GroupId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ClipId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct LaneId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PointId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MarkerId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct TimeRange {
    pub start_tick: u64,
    pub end_tick: u64,
}

impl TimeRange {
    pub fn new(start_tick: u64, end_tick: u64) -> Result<Self, RippleSpecError> {
        if start_tick >= end_tick {
            return Err(RippleSpecError::InvalidTimeRange {
                start_tick,
                end_tick,
            });
        }
        Ok(Self {
            start_tick,
            end_tick,
        })
    }

    pub fn duration(&self) -> u64 {
        self.end_tick.saturating_sub(self.start_tick)
    }

    pub fn contains_tick(&self, tick: u64) -> bool {
        tick >= self.start_tick && tick < self.end_tick
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TrackLockState {
    Unlocked,
    PositionLocked,
    ContentLocked,
    FullLocked,
}

impl TrackLockState {
    pub fn is_locked(self) -> bool {
        !matches!(self, Self::Unlocked)
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Unlocked => "未锁定",
            Self::PositionLocked => "位置锁定",
            Self::ContentLocked => "内容锁定",
            Self::FullLocked => "完全锁定",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SyncLockMode {
    Disabled,
    TrackGroupSync,
    GlobalSync,
}

impl SyncLockMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Disabled => "未启用同步锁",
            Self::TrackGroupSync => "编组同步锁",
            Self::GlobalSync => "全局同步锁",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackSpec {
    pub id: TrackId,
    pub name: String,
    pub group_id: Option<GroupId>,
    pub lock_state: TrackLockState,
    pub sync_lock: SyncLockMode,
    pub automation_follows_clip: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackGroupSpec {
    pub id: GroupId,
    pub name: String,
    pub member_tracks: BTreeSet<TrackId>,
    pub ripple_coupled: bool,
    pub locked: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClipSpec {
    pub id: ClipId,
    pub track_id: TrackId,
    pub start_tick: u64,
    pub end_tick: u64,
    pub source_offset_tick: u64,
}

impl ClipSpec {
    pub fn duration(&self) -> u64 {
        self.end_tick.saturating_sub(self.start_tick)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AutomationPointSpec {
    pub id: PointId,
    pub track_id: TrackId,
    pub lane_id: LaneId,
    pub tick: u64,
    pub value_milli: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MarkerScope {
    Global,
    Track(TrackId),
    Group(GroupId),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimelineMarkerSpec {
    pub id: MarkerId,
    pub tick: u64,
    pub label: String,
    pub scope: MarkerScope,
    pub locked: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RippleScope {
    SingleTrack(TrackId),
    TrackGroup(GroupId),
    AllTracks,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RippleEditKind {
    RippleInsert {
        insert_at_tick: u64,
        duration_tick: u64,
    },
    RippleDelete {
        range: TimeRange,
    },
    TrimRipple {
        clip_id: ClipId,
        delta_tick: i64,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AutomationFollowPolicy {
    FollowAllInScope,
    RespectTrackSetting,
    Frozen,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MarkerFollowPolicy {
    FollowMatchingScope,
    FollowGlobalAndScoped,
    Frozen,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LockConflictPolicy {
    StrictAbort,
    SkipLockedTracks,
    ForceOverrideSoftLock,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RippleEditRequest {
    pub operation_id: u64,
    pub scope: RippleScope,
    pub kind: RippleEditKind,
    pub automation_policy: AutomationFollowPolicy,
    pub marker_policy: MarkerFollowPolicy,
    pub conflict_policy: LockConflictPolicy,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConflictKind {
    TrackLocked {
        track_id: TrackId,
        lock_state: TrackLockState,
    },
    GroupLocked {
        group_id: GroupId,
    },
    SyncLockMismatch {
        source_track_id: TrackId,
        blocked_track_id: TrackId,
        sync_mode: SyncLockMode,
    },
    MarkerLocked {
        marker_id: MarkerId,
        tick: u64,
    },
    ClipUnderflow {
        clip_id: ClipId,
        tick: u64,
        delta_tick: i64,
    },
    AutomationUnderflow {
        point_id: PointId,
        tick: u64,
        delta_tick: i64,
    },
    MarkerUnderflow {
        marker_id: MarkerId,
        tick: u64,
        delta_tick: i64,
    },
    TrimBelowMinimum {
        clip_id: ClipId,
        current_duration: u64,
        delta_tick: i64,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConflictDiagnostic {
    pub kind: ConflictKind,
    pub blocking: bool,
    pub message: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArbitrationVerdict {
    Approved,
    ApprovedWithSkips,
    Blocked,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClipDiff {
    Removed(ClipSpec),
    Updated { before: ClipSpec, after: ClipSpec },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AutomationPointDiff {
    Removed(AutomationPointSpec),
    Updated {
        before: AutomationPointSpec,
        after: AutomationPointSpec,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MarkerDiff {
    Removed(TimelineMarkerSpec),
    Updated {
        before: TimelineMarkerSpec,
        after: TimelineMarkerSpec,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReversibleRippleDiff {
    pub operation_id: u64,
    pub affected_tracks: BTreeSet<TrackId>,
    pub skipped_tracks: BTreeSet<TrackId>,
    pub clip_diffs: Vec<ClipDiff>,
    pub automation_diffs: Vec<AutomationPointDiff>,
    pub marker_diffs: Vec<MarkerDiff>,
    pub diagnostics: Vec<ConflictDiagnostic>,
    pub audit_fingerprint: u64,
}

impl ReversibleRippleDiff {
    pub fn is_empty(&self) -> bool {
        self.clip_diffs.is_empty()
            && self.automation_diffs.is_empty()
            && self.marker_diffs.is_empty()
    }

    pub fn change_count(&self) -> usize {
        self.clip_diffs.len() + self.automation_diffs.len() + self.marker_diffs.len()
    }

    pub fn apply_to(&self, timeline: &mut TimelineSnapshot) -> Result<(), RippleSpecError> {
        for diff in &self.clip_diffs {
            match diff {
                ClipDiff::Removed(before) => match timeline.clips.get(&before.id) {
                    Some(current) if current == before => {}
                    _ => {
                        return Err(RippleSpecError::StateMismatchForDiff(format!(
                            "片段 {} 当前状态与差异集前置快照不一致，无法应用删除",
                            before.id.0
                        )));
                    }
                },
                ClipDiff::Updated { before, .. } => match timeline.clips.get(&before.id) {
                    Some(current) if current == before => {}
                    _ => {
                        return Err(RippleSpecError::StateMismatchForDiff(format!(
                            "片段 {} 当前状态与差异集前置快照不一致，无法应用更新",
                            before.id.0
                        )));
                    }
                },
            }
        }
        for diff in &self.automation_diffs {
            match diff {
                AutomationPointDiff::Removed(before) => {
                    match timeline.automation_points.get(&before.id) {
                        Some(current) if current == before => {}
                        _ => {
                            return Err(RippleSpecError::StateMismatchForDiff(format!(
                                "自动化点 {} 当前状态与差异集前置快照不一致，无法应用删除",
                                before.id.0
                            )));
                        }
                    }
                }
                AutomationPointDiff::Updated { before, .. } => {
                    match timeline.automation_points.get(&before.id) {
                        Some(current) if current == before => {}
                        _ => {
                            return Err(RippleSpecError::StateMismatchForDiff(format!(
                                "自动化点 {} 当前状态与差异集前置快照不一致，无法应用更新",
                                before.id.0
                            )));
                        }
                    }
                }
            }
        }
        for diff in &self.marker_diffs {
            match diff {
                MarkerDiff::Removed(before) => match timeline.markers.get(&before.id) {
                    Some(current) if current == before => {}
                    _ => {
                        return Err(RippleSpecError::StateMismatchForDiff(format!(
                            "时间轴标记 {} 当前状态与差异集前置快照不一致，无法应用删除",
                            before.id.0
                        )));
                    }
                },
                MarkerDiff::Updated { before, .. } => match timeline.markers.get(&before.id) {
                    Some(current) if current == before => {}
                    _ => {
                        return Err(RippleSpecError::StateMismatchForDiff(format!(
                            "时间轴标记 {} 当前状态与差异集前置快照不一致，无法应用更新",
                            before.id.0
                        )));
                    }
                },
            }
        }

        for diff in &self.clip_diffs {
            match diff {
                ClipDiff::Removed(before) => {
                    timeline.clips.remove(&before.id);
                }
                ClipDiff::Updated { after, .. } => {
                    timeline.clips.insert(after.id, after.clone());
                }
            }
        }
        for diff in &self.automation_diffs {
            match diff {
                AutomationPointDiff::Removed(before) => {
                    timeline.automation_points.remove(&before.id);
                }
                AutomationPointDiff::Updated { after, .. } => {
                    timeline.automation_points.insert(after.id, after.clone());
                }
            }
        }
        for diff in &self.marker_diffs {
            match diff {
                MarkerDiff::Removed(before) => {
                    timeline.markers.remove(&before.id);
                }
                MarkerDiff::Updated { after, .. } => {
                    timeline.markers.insert(after.id, after.clone());
                }
            }
        }
        Ok(())
    }

    pub fn revert_from(&self, timeline: &mut TimelineSnapshot) -> Result<(), RippleSpecError> {
        for diff in &self.clip_diffs {
            match diff {
                ClipDiff::Removed(before) => {
                    if timeline.clips.contains_key(&before.id) {
                        return Err(RippleSpecError::StateMismatchForDiff(format!(
                            "片段 {} 已存在于当前时间轴，无法回滚删除记录",
                            before.id.0
                        )));
                    }
                }
                ClipDiff::Updated { after, .. } => match timeline.clips.get(&after.id) {
                    Some(current) if current == after => {}
                    _ => {
                        return Err(RippleSpecError::StateMismatchForDiff(format!(
                            "片段 {} 当前状态与差异集后置快照不一致，无法回滚更新",
                            after.id.0
                        )));
                    }
                },
            }
        }
        for diff in &self.automation_diffs {
            match diff {
                AutomationPointDiff::Removed(before) => {
                    if timeline.automation_points.contains_key(&before.id) {
                        return Err(RippleSpecError::StateMismatchForDiff(format!(
                            "自动化点 {} 已存在于当前时间轴，无法回滚删除记录",
                            before.id.0
                        )));
                    }
                }
                AutomationPointDiff::Updated { after, .. } => {
                    match timeline.automation_points.get(&after.id) {
                        Some(current) if current == after => {}
                        _ => {
                            return Err(RippleSpecError::StateMismatchForDiff(format!(
                                "自动化点 {} 当前状态与差异集后置快照不一致，无法回滚更新",
                                after.id.0
                            )));
                        }
                    }
                }
            }
        }
        for diff in &self.marker_diffs {
            match diff {
                MarkerDiff::Removed(before) => {
                    if timeline.markers.contains_key(&before.id) {
                        return Err(RippleSpecError::StateMismatchForDiff(format!(
                            "时间轴标记 {} 已存在于当前时间轴，无法回滚删除记录",
                            before.id.0
                        )));
                    }
                }
                MarkerDiff::Updated { after, .. } => match timeline.markers.get(&after.id) {
                    Some(current) if current == after => {}
                    _ => {
                        return Err(RippleSpecError::StateMismatchForDiff(format!(
                            "时间轴标记 {} 当前状态与差异集后置快照不一致，无法回滚更新",
                            after.id.0
                        )));
                    }
                },
            }
        }

        for diff in &self.clip_diffs {
            match diff {
                ClipDiff::Removed(before) => {
                    timeline.clips.insert(before.id, before.clone());
                }
                ClipDiff::Updated { before, .. } => {
                    timeline.clips.insert(before.id, before.clone());
                }
            }
        }
        for diff in &self.automation_diffs {
            match diff {
                AutomationPointDiff::Removed(before) => {
                    timeline.automation_points.insert(before.id, before.clone());
                }
                AutomationPointDiff::Updated { before, .. } => {
                    timeline.automation_points.insert(before.id, before.clone());
                }
            }
        }
        for diff in &self.marker_diffs {
            match diff {
                MarkerDiff::Removed(before) => {
                    timeline.markers.insert(before.id, before.clone());
                }
                MarkerDiff::Updated { before, .. } => {
                    timeline.markers.insert(before.id, before.clone());
                }
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RippleArbitrationReport {
    pub verdict: ArbitrationVerdict,
    pub diff: ReversibleRippleDiff,
    pub summary_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RippleSpecError {
    TrackNotFound(TrackId),
    GroupNotFound(GroupId),
    ClipNotFound(ClipId),
    ClipOutsideScope { clip_id: ClipId, track_id: TrackId },
    InvalidTimeRange { start_tick: u64, end_tick: u64 },
    ZeroDurationEdit,
    TickArithmeticOverflow,
    StateMismatchForDiff(String),
    DuplicateEntityId(String),
}

impl fmt::Display for RippleSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TrackNotFound(id) => write!(f, "未找到指定轨道 {}", id.0),
            Self::GroupNotFound(id) => write!(f, "未找到指定轨道编组 {}", id.0),
            Self::ClipNotFound(id) => write!(f, "未找到指定片段 {}", id.0),
            Self::ClipOutsideScope { clip_id, track_id } => write!(
                f,
                "片段 {} 所属轨道 {} 不在当前波纹编辑作用域内",
                clip_id.0, track_id.0
            ),
            Self::InvalidTimeRange {
                start_tick,
                end_tick,
            } => write!(
                f,
                "无效的时间轴区间：起点 {} 必须严格小于终点 {}",
                start_tick, end_tick
            ),
            Self::ZeroDurationEdit => write!(f, "波纹编辑位移量或时长不能为零"),
            Self::TickArithmeticOverflow => write!(f, "时间轴刻点运算发生溢出"),
            Self::StateMismatchForDiff(reason) => write!(f, "差异集状态校验失败：{}", reason),
            Self::DuplicateEntityId(reason) => write!(f, "实体标识重复：{}", reason),
        }
    }
}

impl std::error::Error for RippleSpecError {}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TimelineSnapshot {
    pub tracks: BTreeMap<TrackId, TrackSpec>,
    pub groups: BTreeMap<GroupId, TrackGroupSpec>,
    pub clips: BTreeMap<ClipId, ClipSpec>,
    pub automation_points: BTreeMap<PointId, AutomationPointSpec>,
    pub markers: BTreeMap<MarkerId, TimelineMarkerSpec>,
}

impl TimelineSnapshot {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_track(&mut self, track: TrackSpec) -> Result<(), RippleSpecError> {
        if self.tracks.contains_key(&track.id) {
            return Err(RippleSpecError::DuplicateEntityId(format!(
                "轨道 {} 已存在",
                track.id.0
            )));
        }
        self.tracks.insert(track.id, track);
        Ok(())
    }

    pub fn add_group(&mut self, group: TrackGroupSpec) -> Result<(), RippleSpecError> {
        if self.groups.contains_key(&group.id) {
            return Err(RippleSpecError::DuplicateEntityId(format!(
                "轨道编组 {} 已存在",
                group.id.0
            )));
        }
        self.groups.insert(group.id, group);
        Ok(())
    }

    pub fn add_clip(&mut self, clip: ClipSpec) -> Result<(), RippleSpecError> {
        if clip.start_tick >= clip.end_tick {
            return Err(RippleSpecError::InvalidTimeRange {
                start_tick: clip.start_tick,
                end_tick: clip.end_tick,
            });
        }
        if !self.tracks.contains_key(&clip.track_id) {
            return Err(RippleSpecError::TrackNotFound(clip.track_id));
        }
        if self.clips.contains_key(&clip.id) {
            return Err(RippleSpecError::DuplicateEntityId(format!(
                "片段 {} 已存在",
                clip.id.0
            )));
        }
        self.clips.insert(clip.id, clip);
        Ok(())
    }

    pub fn add_automation_point(
        &mut self,
        point: AutomationPointSpec,
    ) -> Result<(), RippleSpecError> {
        if !self.tracks.contains_key(&point.track_id) {
            return Err(RippleSpecError::TrackNotFound(point.track_id));
        }
        if self.automation_points.contains_key(&point.id) {
            return Err(RippleSpecError::DuplicateEntityId(format!(
                "自动化点 {} 已存在",
                point.id.0
            )));
        }
        self.automation_points.insert(point.id, point);
        Ok(())
    }

    pub fn add_marker(&mut self, marker: TimelineMarkerSpec) -> Result<(), RippleSpecError> {
        if self.markers.contains_key(&marker.id) {
            return Err(RippleSpecError::DuplicateEntityId(format!(
                "时间轴标记 {} 已存在",
                marker.id.0
            )));
        }
        self.markers.insert(marker.id, marker);
        Ok(())
    }
}

pub struct RippleArbitrationEngine;

impl RippleArbitrationEngine {
    pub fn evaluate(
        timeline: &TimelineSnapshot,
        request: &RippleEditRequest,
    ) -> Result<RippleArbitrationReport, RippleSpecError> {
        validate_request_basics(request)?;

        let mut diagnostics = Vec::new();
        let candidate_tracks = resolve_candidate_tracks(timeline, request, &mut diagnostics)?;

        if let RippleEditKind::TrimRipple { clip_id, .. } = request.kind {
            let Some(clip) = timeline.clips.get(&clip_id) else {
                return Err(RippleSpecError::ClipNotFound(clip_id));
            };
            if !candidate_tracks.contains(&clip.track_id) {
                return Err(RippleSpecError::ClipOutsideScope {
                    clip_id,
                    track_id: clip.track_id,
                });
            }
        }

        let mut active_tracks = BTreeSet::new();
        let mut skipped_tracks = BTreeSet::new();

        for track_id in &candidate_tracks {
            let Some(track) = timeline.tracks.get(track_id) else {
                return Err(RippleSpecError::TrackNotFound(*track_id));
            };
            if !track.lock_state.is_locked() {
                active_tracks.insert(*track_id);
                continue;
            }
            match request.conflict_policy {
                LockConflictPolicy::StrictAbort => {
                    diagnostics.push(ConflictDiagnostic {
                        kind: ConflictKind::TrackLocked {
                            track_id: track.id,
                            lock_state: track.lock_state,
                        },
                        blocking: true,
                        message: format!(
                            "轨道「{}」({}) 处于{}状态，严格拦截策略禁止执行波纹偏移",
                            track.name,
                            track.id.0,
                            track.lock_state.label_zh()
                        ),
                    });
                }
                LockConflictPolicy::SkipLockedTracks => {
                    skipped_tracks.insert(track.id);
                    diagnostics.push(ConflictDiagnostic {
                        kind: ConflictKind::TrackLocked {
                            track_id: track.id,
                            lock_state: track.lock_state,
                        },
                        blocking: false,
                        message: format!(
                            "轨道「{}」({}) 处于{}状态，已按跳过锁定轨道策略豁免偏移",
                            track.name,
                            track.id.0,
                            track.lock_state.label_zh()
                        ),
                    });
                }
                LockConflictPolicy::ForceOverrideSoftLock => {
                    if matches!(track.lock_state, TrackLockState::PositionLocked) {
                        active_tracks.insert(track.id);
                        diagnostics.push(ConflictDiagnostic {
                            kind: ConflictKind::TrackLocked {
                                track_id: track.id,
                                lock_state: track.lock_state,
                            },
                            blocking: false,
                            message: format!(
                                "轨道「{}」({}) 的位置锁定已被软锁覆写策略临时解除并纳入波纹偏移",
                                track.name, track.id.0
                            ),
                        });
                    } else {
                        diagnostics.push(ConflictDiagnostic {
                            kind: ConflictKind::TrackLocked {
                                track_id: track.id,
                                lock_state: track.lock_state,
                            },
                            blocking: true,
                            message: format!(
                                "轨道「{}」({}) 处于{}状态，硬锁不可被软锁覆写策略绕过",
                                track.name,
                                track.id.0,
                                track.lock_state.label_zh()
                            ),
                        });
                    }
                }
            }
        }

        check_sync_lock_integrity(
            timeline,
            request,
            &active_tracks,
            &skipped_tracks,
            &mut diagnostics,
        );

        let mut clip_diffs = Vec::new();
        let mut automation_diffs = Vec::new();
        let mut marker_diffs = Vec::new();

        compute_clip_diffs(
            timeline,
            request,
            &active_tracks,
            &mut clip_diffs,
            &mut diagnostics,
        )?;
        compute_automation_diffs(
            timeline,
            request,
            &active_tracks,
            &mut automation_diffs,
            &mut diagnostics,
        )?;
        compute_marker_diffs(
            timeline,
            request,
            &active_tracks,
            &mut marker_diffs,
            &mut diagnostics,
        )?;

        let has_blocking = diagnostics.iter().any(|item| item.blocking);
        let verdict = if has_blocking {
            ArbitrationVerdict::Blocked
        } else if !skipped_tracks.is_empty() || !diagnostics.is_empty() {
            ArbitrationVerdict::ApprovedWithSkips
        } else {
            ArbitrationVerdict::Approved
        };

        let (final_clips, final_auto, final_markers) =
            if matches!(verdict, ArbitrationVerdict::Blocked) {
                (Vec::new(), Vec::new(), Vec::new())
            } else {
                (clip_diffs, automation_diffs, marker_diffs)
            };

        let audit_fingerprint = compute_audit_fingerprint(
            request.operation_id,
            verdict,
            &active_tracks,
            &skipped_tracks,
            &final_clips,
            &final_auto,
            &final_markers,
            &diagnostics,
        );

        let diff = ReversibleRippleDiff {
            operation_id: request.operation_id,
            affected_tracks: if matches!(verdict, ArbitrationVerdict::Blocked) {
                BTreeSet::new()
            } else {
                active_tracks
            },
            skipped_tracks,
            clip_diffs: final_clips,
            automation_diffs: final_auto,
            marker_diffs: final_markers,
            diagnostics,
            audit_fingerprint,
        };

        let summary_zh = build_summary_zh(verdict, &diff);
        Ok(RippleArbitrationReport {
            verdict,
            diff,
            summary_zh,
        })
    }

    pub fn execute(
        timeline: &mut TimelineSnapshot,
        request: &RippleEditRequest,
    ) -> Result<RippleArbitrationReport, RippleSpecError> {
        let report = Self::evaluate(timeline, request)?;
        if !matches!(report.verdict, ArbitrationVerdict::Blocked) {
            report.diff.apply_to(timeline)?;
        }
        Ok(report)
    }

    pub fn undo(
        timeline: &mut TimelineSnapshot,
        diff: &ReversibleRippleDiff,
    ) -> Result<(), RippleSpecError> {
        diff.revert_from(timeline)
    }

    pub fn redo(
        timeline: &mut TimelineSnapshot,
        diff: &ReversibleRippleDiff,
    ) -> Result<(), RippleSpecError> {
        diff.apply_to(timeline)
    }
}

fn validate_request_basics(request: &RippleEditRequest) -> Result<(), RippleSpecError> {
    match request.kind {
        RippleEditKind::RippleInsert { duration_tick, .. } => {
            if duration_tick == 0 {
                return Err(RippleSpecError::ZeroDurationEdit);
            }
        }
        RippleEditKind::RippleDelete { range } => {
            if range.start_tick >= range.end_tick {
                return Err(RippleSpecError::InvalidTimeRange {
                    start_tick: range.start_tick,
                    end_tick: range.end_tick,
                });
            }
        }
        RippleEditKind::TrimRipple { delta_tick, .. } => {
            if delta_tick == 0 {
                return Err(RippleSpecError::ZeroDurationEdit);
            }
        }
    }
    Ok(())
}

fn resolve_candidate_tracks(
    timeline: &TimelineSnapshot,
    request: &RippleEditRequest,
    diagnostics: &mut Vec<ConflictDiagnostic>,
) -> Result<BTreeSet<TrackId>, RippleSpecError> {
    let mut set = BTreeSet::new();
    match request.scope {
        RippleScope::SingleTrack(track_id) => {
            let Some(track) = timeline.tracks.get(&track_id) else {
                return Err(RippleSpecError::TrackNotFound(track_id));
            };
            set.insert(track_id);
            if let Some(group_id) = track.group_id
                && let Some(group) = timeline.groups.get(&group_id)
                && group.ripple_coupled
            {
                if group.locked {
                    diagnostics.push(ConflictDiagnostic {
                        kind: ConflictKind::GroupLocked { group_id },
                        blocking: true,
                        message: format!(
                            "轨道编组「{}」({}) 已启用波纹联动且处于锁定状态，拦截单轨波纹传播",
                            group.name, group_id.0
                        ),
                    });
                }
                for member_id in &group.member_tracks {
                    if timeline.tracks.contains_key(member_id) {
                        set.insert(*member_id);
                    }
                }
            }
        }
        RippleScope::TrackGroup(group_id) => {
            let Some(group) = timeline.groups.get(&group_id) else {
                return Err(RippleSpecError::GroupNotFound(group_id));
            };
            if group.locked {
                diagnostics.push(ConflictDiagnostic {
                    kind: ConflictKind::GroupLocked { group_id },
                    blocking: true,
                    message: format!(
                        "轨道编组「{}」({}) 处于整体锁定状态，禁止执行编组波纹编辑",
                        group.name, group_id.0
                    ),
                });
            }
            for member_id in &group.member_tracks {
                if !timeline.tracks.contains_key(member_id) {
                    return Err(RippleSpecError::TrackNotFound(*member_id));
                }
                set.insert(*member_id);
            }
        }
        RippleScope::AllTracks => {
            for (group_id, group) in &timeline.groups {
                if group.locked {
                    diagnostics.push(ConflictDiagnostic {
                        kind: ConflictKind::GroupLocked {
                            group_id: *group_id,
                        },
                        blocking: matches!(
                            request.conflict_policy,
                            LockConflictPolicy::StrictAbort
                                | LockConflictPolicy::ForceOverrideSoftLock
                        ),
                        message: format!(
                            "全轨波纹编辑遇到锁定编组「{}」({})",
                            group.name, group_id.0
                        ),
                    });
                }
            }
            for track_id in timeline.tracks.keys() {
                set.insert(*track_id);
            }
        }
    }
    Ok(set)
}

fn check_sync_lock_integrity(
    timeline: &TimelineSnapshot,
    request: &RippleEditRequest,
    active_tracks: &BTreeSet<TrackId>,
    skipped_tracks: &BTreeSet<TrackId>,
    diagnostics: &mut Vec<ConflictDiagnostic>,
) {
    let Some(anchor_track_id) = active_tracks.iter().next().copied() else {
        return;
    };

    for skipped_id in skipped_tracks {
        if let Some(skipped_track) = timeline.tracks.get(skipped_id)
            && !matches!(skipped_track.sync_lock, SyncLockMode::Disabled)
        {
            let should_block = match skipped_track.sync_lock {
                SyncLockMode::GlobalSync => true,
                SyncLockMode::TrackGroupSync => {
                    if let Some(gid) = skipped_track.group_id {
                        active_tracks.iter().any(|tid| {
                            timeline.tracks.get(tid).and_then(|t| t.group_id) == Some(gid)
                        })
                    } else {
                        false
                    }
                }
                SyncLockMode::Disabled => false,
            };
            if should_block {
                diagnostics.push(ConflictDiagnostic {
                    kind: ConflictKind::SyncLockMismatch {
                        source_track_id: anchor_track_id,
                        blocked_track_id: *skipped_id,
                        sync_mode: skipped_track.sync_lock,
                    },
                    blocking: true,
                    message: format!(
                        "轨道「{}」({}) 已启用{}但被锁定跳过，继续偏移将破坏声画与节拍同步",
                        skipped_track.name,
                        skipped_track.id.0,
                        skipped_track.sync_lock.label_zh()
                    ),
                });
            }
        }
    }

    if matches!(request.scope, RippleScope::SingleTrack(_)) {
        for (track_id, track) in &timeline.tracks {
            if active_tracks.contains(track_id) || skipped_tracks.contains(track_id) {
                continue;
            }
            if matches!(track.sync_lock, SyncLockMode::GlobalSync) && track.lock_state.is_locked() {
                diagnostics.push(ConflictDiagnostic {
                    kind: ConflictKind::SyncLockMismatch {
                        source_track_id: anchor_track_id,
                        blocked_track_id: *track_id,
                        sync_mode: track.sync_lock,
                    },
                    blocking: matches!(request.conflict_policy, LockConflictPolicy::StrictAbort),
                    message: format!(
                        "外部锁定轨道「{}」({}) 启用了{}，单轨波纹编辑将导致全局同步偏移冲突",
                        track.name,
                        track.id.0,
                        track.sync_lock.label_zh()
                    ),
                });
            }
        }
    }
}

fn shift_tick(tick: u64, delta_tick: i64) -> Result<Option<u64>, RippleSpecError> {
    let base = i128::from(tick);
    let shifted = base
        .checked_add(i128::from(delta_tick))
        .ok_or(RippleSpecError::TickArithmeticOverflow)?;
    if shifted < 0 {
        return Ok(None);
    }
    u64::try_from(shifted)
        .map(Some)
        .map_err(|_| RippleSpecError::TickArithmeticOverflow)
}

fn compute_clip_diffs(
    timeline: &TimelineSnapshot,
    request: &RippleEditRequest,
    active_tracks: &BTreeSet<TrackId>,
    clip_diffs: &mut Vec<ClipDiff>,
    diagnostics: &mut Vec<ConflictDiagnostic>,
) -> Result<(), RippleSpecError> {
    match request.kind {
        RippleEditKind::RippleInsert {
            insert_at_tick,
            duration_tick,
        } => {
            for clip in timeline.clips.values() {
                if !active_tracks.contains(&clip.track_id) {
                    continue;
                }
                if clip.start_tick >= insert_at_tick {
                    let new_start = clip
                        .start_tick
                        .checked_add(duration_tick)
                        .ok_or(RippleSpecError::TickArithmeticOverflow)?;
                    let new_end = clip
                        .end_tick
                        .checked_add(duration_tick)
                        .ok_or(RippleSpecError::TickArithmeticOverflow)?;
                    let mut after = clip.clone();
                    after.start_tick = new_start;
                    after.end_tick = new_end;
                    clip_diffs.push(ClipDiff::Updated {
                        before: clip.clone(),
                        after,
                    });
                } else if clip.end_tick > insert_at_tick {
                    let new_end = clip
                        .end_tick
                        .checked_add(duration_tick)
                        .ok_or(RippleSpecError::TickArithmeticOverflow)?;
                    let mut after = clip.clone();
                    after.end_tick = new_end;
                    clip_diffs.push(ClipDiff::Updated {
                        before: clip.clone(),
                        after,
                    });
                }
            }
        }
        RippleEditKind::RippleDelete { range } => {
            let delta = range.duration();
            for clip in timeline.clips.values() {
                if !active_tracks.contains(&clip.track_id) {
                    continue;
                }
                if clip.end_tick <= range.start_tick {
                    continue;
                }
                if clip.start_tick >= range.start_tick && clip.end_tick <= range.end_tick {
                    clip_diffs.push(ClipDiff::Removed(clip.clone()));
                } else if clip.start_tick >= range.end_tick {
                    let mut after = clip.clone();
                    after.start_tick -= delta;
                    after.end_tick -= delta;
                    clip_diffs.push(ClipDiff::Updated {
                        before: clip.clone(),
                        after,
                    });
                } else if clip.start_tick < range.start_tick && clip.end_tick <= range.end_tick {
                    let mut after = clip.clone();
                    after.end_tick = range.start_tick;
                    clip_diffs.push(ClipDiff::Updated {
                        before: clip.clone(),
                        after,
                    });
                } else if clip.start_tick >= range.start_tick && clip.end_tick > range.end_tick {
                    let trimmed_head = range.end_tick.saturating_sub(clip.start_tick);
                    let mut after = clip.clone();
                    after.start_tick = range.start_tick;
                    after.end_tick = clip.end_tick.saturating_sub(delta);
                    after.source_offset_tick = clip
                        .source_offset_tick
                        .checked_add(trimmed_head)
                        .ok_or(RippleSpecError::TickArithmeticOverflow)?;
                    clip_diffs.push(ClipDiff::Updated {
                        before: clip.clone(),
                        after,
                    });
                } else {
                    let mut after = clip.clone();
                    after.end_tick = clip.end_tick.saturating_sub(delta);
                    clip_diffs.push(ClipDiff::Updated {
                        before: clip.clone(),
                        after,
                    });
                }
            }
        }
        RippleEditKind::TrimRipple {
            clip_id,
            delta_tick,
        } => {
            let Some(target_clip) = timeline.clips.get(&clip_id) else {
                return Err(RippleSpecError::ClipNotFound(clip_id));
            };
            if !active_tracks.contains(&target_clip.track_id) {
                return Ok(());
            }
            let pivot_tick = target_clip.end_tick;
            let new_target_end = match shift_tick(target_clip.end_tick, delta_tick)? {
                Some(v) if v > target_clip.start_tick => v,
                _ => {
                    diagnostics.push(ConflictDiagnostic {
                        kind: ConflictKind::TrimBelowMinimum {
                            clip_id,
                            current_duration: target_clip.duration(),
                            delta_tick,
                        },
                        blocking: true,
                        message: format!(
                            "片段 {} 当前时长为 {}，修剪偏移 {} 后长度小于最小有效刻点，已拦截",
                            clip_id.0,
                            target_clip.duration(),
                            delta_tick
                        ),
                    });
                    return Ok(());
                }
            };

            let mut target_after = target_clip.clone();
            target_after.end_tick = new_target_end;
            clip_diffs.push(ClipDiff::Updated {
                before: target_clip.clone(),
                after: target_after,
            });

            for clip in timeline.clips.values() {
                if clip.id == clip_id || !active_tracks.contains(&clip.track_id) {
                    continue;
                }
                if clip.start_tick < pivot_tick {
                    continue;
                }
                let shifted_start = shift_tick(clip.start_tick, delta_tick)?;
                let shifted_end = shift_tick(clip.end_tick, delta_tick)?;
                match (shifted_start, shifted_end) {
                    (Some(ns), Some(ne)) => {
                        let mut after = clip.clone();
                        after.start_tick = ns;
                        after.end_tick = ne;
                        clip_diffs.push(ClipDiff::Updated {
                            before: clip.clone(),
                            after,
                        });
                    }
                    _ => {
                        diagnostics.push(ConflictDiagnostic {
                            kind: ConflictKind::ClipUnderflow {
                                clip_id: clip.id,
                                tick: clip.start_tick,
                                delta_tick,
                            },
                            blocking: true,
                            message: format!(
                                "片段 {} 起点 {} 施加波纹偏移 {} 后发生负刻点下溢，已拦截",
                                clip.id.0, clip.start_tick, delta_tick
                            ),
                        });
                    }
                }
            }
        }
    }
    Ok(())
}

fn should_shift_automation_for_track(
    timeline: &TimelineSnapshot,
    track_id: TrackId,
    policy: AutomationFollowPolicy,
) -> bool {
    match policy {
        AutomationFollowPolicy::FollowAllInScope => true,
        AutomationFollowPolicy::RespectTrackSetting => timeline
            .tracks
            .get(&track_id)
            .is_some_and(|track| track.automation_follows_clip),
        AutomationFollowPolicy::Frozen => false,
    }
}

fn compute_automation_diffs(
    timeline: &TimelineSnapshot,
    request: &RippleEditRequest,
    active_tracks: &BTreeSet<TrackId>,
    automation_diffs: &mut Vec<AutomationPointDiff>,
    diagnostics: &mut Vec<ConflictDiagnostic>,
) -> Result<(), RippleSpecError> {
    if matches!(request.automation_policy, AutomationFollowPolicy::Frozen) {
        return Ok(());
    }

    match request.kind {
        RippleEditKind::RippleInsert {
            insert_at_tick,
            duration_tick,
        } => {
            for point in timeline.automation_points.values() {
                if !active_tracks.contains(&point.track_id)
                    || !should_shift_automation_for_track(
                        timeline,
                        point.track_id,
                        request.automation_policy,
                    )
                {
                    continue;
                }
                if point.tick >= insert_at_tick {
                    let mut after = point.clone();
                    after.tick = point
                        .tick
                        .checked_add(duration_tick)
                        .ok_or(RippleSpecError::TickArithmeticOverflow)?;
                    automation_diffs.push(AutomationPointDiff::Updated {
                        before: point.clone(),
                        after,
                    });
                }
            }
        }
        RippleEditKind::RippleDelete { range } => {
            let delta = range.duration();
            for point in timeline.automation_points.values() {
                if !active_tracks.contains(&point.track_id)
                    || !should_shift_automation_for_track(
                        timeline,
                        point.track_id,
                        request.automation_policy,
                    )
                {
                    continue;
                }
                if range.contains_tick(point.tick) {
                    automation_diffs.push(AutomationPointDiff::Removed(point.clone()));
                } else if point.tick >= range.end_tick {
                    let mut after = point.clone();
                    after.tick = point.tick.saturating_sub(delta);
                    automation_diffs.push(AutomationPointDiff::Updated {
                        before: point.clone(),
                        after,
                    });
                }
            }
        }
        RippleEditKind::TrimRipple {
            clip_id,
            delta_tick,
        } => {
            let Some(target_clip) = timeline.clips.get(&clip_id) else {
                return Err(RippleSpecError::ClipNotFound(clip_id));
            };
            if !active_tracks.contains(&target_clip.track_id) {
                return Ok(());
            }
            let pivot_tick = target_clip.end_tick;
            for point in timeline.automation_points.values() {
                if !active_tracks.contains(&point.track_id)
                    || !should_shift_automation_for_track(
                        timeline,
                        point.track_id,
                        request.automation_policy,
                    )
                {
                    continue;
                }
                if point.tick < pivot_tick {
                    continue;
                }
                match shift_tick(point.tick, delta_tick)? {
                    Some(new_tick) => {
                        let mut after = point.clone();
                        after.tick = new_tick;
                        automation_diffs.push(AutomationPointDiff::Updated {
                            before: point.clone(),
                            after,
                        });
                    }
                    None => {
                        diagnostics.push(ConflictDiagnostic {
                            kind: ConflictKind::AutomationUnderflow {
                                point_id: point.id,
                                tick: point.tick,
                                delta_tick,
                            },
                            blocking: true,
                            message: format!(
                                "自动化点 {} 刻点 {} 施加偏移 {} 后发生负刻点下溢，已拦截",
                                point.id.0, point.tick, delta_tick
                            ),
                        });
                    }
                }
            }
        }
    }
    Ok(())
}

fn marker_matches_request(
    marker: &TimelineMarkerSpec,
    request: &RippleEditRequest,
    active_tracks: &BTreeSet<TrackId>,
) -> bool {
    match request.marker_policy {
        MarkerFollowPolicy::Frozen => false,
        MarkerFollowPolicy::FollowMatchingScope => match (request.scope, marker.scope) {
            (RippleScope::AllTracks, _) => true,
            (RippleScope::TrackGroup(gid), MarkerScope::Group(mgid)) => gid == mgid,
            (RippleScope::TrackGroup(_), MarkerScope::Track(tid)) => active_tracks.contains(&tid),
            (RippleScope::SingleTrack(_), MarkerScope::Track(tid)) => active_tracks.contains(&tid),
            _ => false,
        },
        MarkerFollowPolicy::FollowGlobalAndScoped => match marker.scope {
            MarkerScope::Global => true,
            MarkerScope::Track(tid) => active_tracks.contains(&tid),
            MarkerScope::Group(gid) => {
                matches!(request.scope, RippleScope::AllTracks)
                    || matches!(request.scope, RippleScope::TrackGroup(req_gid) if req_gid == gid)
            }
        },
    }
}

fn compute_marker_diffs(
    timeline: &TimelineSnapshot,
    request: &RippleEditRequest,
    active_tracks: &BTreeSet<TrackId>,
    marker_diffs: &mut Vec<MarkerDiff>,
    diagnostics: &mut Vec<ConflictDiagnostic>,
) -> Result<(), RippleSpecError> {
    if matches!(request.marker_policy, MarkerFollowPolicy::Frozen) {
        return Ok(());
    }

    for marker in timeline.markers.values() {
        if !marker_matches_request(marker, request, active_tracks) {
            continue;
        }
        match request.kind {
            RippleEditKind::RippleInsert {
                insert_at_tick,
                duration_tick,
            } => {
                if marker.tick < insert_at_tick {
                    continue;
                }
                if marker.locked {
                    diagnostics.push(ConflictDiagnostic {
                        kind: ConflictKind::MarkerLocked {
                            marker_id: marker.id,
                            tick: marker.tick,
                        },
                        blocking: !matches!(
                            request.conflict_policy,
                            LockConflictPolicy::SkipLockedTracks
                        ),
                        message: format!(
                            "时间轴标记「{}」({}) 位于刻点 {} 且已锁定，无法随波纹插入右移",
                            marker.label, marker.id.0, marker.tick
                        ),
                    });
                    continue;
                }
                let mut after = marker.clone();
                after.tick = marker
                    .tick
                    .checked_add(duration_tick)
                    .ok_or(RippleSpecError::TickArithmeticOverflow)?;
                marker_diffs.push(MarkerDiff::Updated {
                    before: marker.clone(),
                    after,
                });
            }
            RippleEditKind::RippleDelete { range } => {
                if marker.tick < range.start_tick {
                    continue;
                }
                if marker.locked {
                    diagnostics.push(ConflictDiagnostic {
                        kind: ConflictKind::MarkerLocked {
                            marker_id: marker.id,
                            tick: marker.tick,
                        },
                        blocking: !matches!(
                            request.conflict_policy,
                            LockConflictPolicy::SkipLockedTracks
                        ),
                        message: format!(
                            "时间轴标记「{}」({}) 位于刻点 {} 且已锁定，无法随波纹删除移除或左移",
                            marker.label, marker.id.0, marker.tick
                        ),
                    });
                    continue;
                }
                if range.contains_tick(marker.tick) {
                    marker_diffs.push(MarkerDiff::Removed(marker.clone()));
                } else {
                    let mut after = marker.clone();
                    after.tick = marker.tick.saturating_sub(range.duration());
                    marker_diffs.push(MarkerDiff::Updated {
                        before: marker.clone(),
                        after,
                    });
                }
            }
            RippleEditKind::TrimRipple {
                clip_id,
                delta_tick,
            } => {
                let Some(target_clip) = timeline.clips.get(&clip_id) else {
                    return Err(RippleSpecError::ClipNotFound(clip_id));
                };
                if !active_tracks.contains(&target_clip.track_id) {
                    return Ok(());
                }
                if marker.tick < target_clip.end_tick {
                    continue;
                }
                if marker.locked {
                    diagnostics.push(ConflictDiagnostic {
                        kind: ConflictKind::MarkerLocked {
                            marker_id: marker.id,
                            tick: marker.tick,
                        },
                        blocking: !matches!(
                            request.conflict_policy,
                            LockConflictPolicy::SkipLockedTracks
                        ),
                        message: format!(
                            "时间轴标记「{}」({}) 位于刻点 {} 且已锁定，无法随波纹修剪偏移",
                            marker.label, marker.id.0, marker.tick
                        ),
                    });
                    continue;
                }
                match shift_tick(marker.tick, delta_tick)? {
                    Some(new_tick) => {
                        let mut after = marker.clone();
                        after.tick = new_tick;
                        marker_diffs.push(MarkerDiff::Updated {
                            before: marker.clone(),
                            after,
                        });
                    }
                    None => {
                        diagnostics.push(ConflictDiagnostic {
                            kind: ConflictKind::MarkerUnderflow {
                                marker_id: marker.id,
                                tick: marker.tick,
                                delta_tick,
                            },
                            blocking: true,
                            message: format!(
                                "时间轴标记「{}」({}) 刻点 {} 施加偏移 {} 后发生负刻点下溢，已拦截",
                                marker.label, marker.id.0, marker.tick, delta_tick
                            ),
                        });
                    }
                }
            }
        }
    }
    Ok(())
}

fn fnv1a_step(hash: u64, value: u64) -> u64 {
    let mut state = hash;
    for byte in value.to_le_bytes() {
        state ^= u64::from(byte);
        state = state.wrapping_mul(0x0000_0100_0000_01b3);
    }
    state
}

#[allow(clippy::too_many_arguments)]
fn compute_audit_fingerprint(
    operation_id: u64,
    verdict: ArbitrationVerdict,
    active_tracks: &BTreeSet<TrackId>,
    skipped_tracks: &BTreeSet<TrackId>,
    clip_diffs: &[ClipDiff],
    automation_diffs: &[AutomationPointDiff],
    marker_diffs: &[MarkerDiff],
    diagnostics: &[ConflictDiagnostic],
) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    hash = fnv1a_step(hash, operation_id);
    let verdict_tag = match verdict {
        ArbitrationVerdict::Approved => 1,
        ArbitrationVerdict::ApprovedWithSkips => 2,
        ArbitrationVerdict::Blocked => 3,
    };
    hash = fnv1a_step(hash, verdict_tag);
    for tid in active_tracks {
        hash = fnv1a_step(hash, 11);
        hash = fnv1a_step(hash, tid.0);
    }
    for tid in skipped_tracks {
        hash = fnv1a_step(hash, 13);
        hash = fnv1a_step(hash, tid.0);
    }
    for diff in clip_diffs {
        match diff {
            ClipDiff::Removed(c) => {
                hash = fnv1a_step(hash, 21);
                hash = fnv1a_step(hash, c.id.0);
                hash = fnv1a_step(hash, c.start_tick);
                hash = fnv1a_step(hash, c.end_tick);
            }
            ClipDiff::Updated { after, .. } => {
                hash = fnv1a_step(hash, 22);
                hash = fnv1a_step(hash, after.id.0);
                hash = fnv1a_step(hash, after.start_tick);
                hash = fnv1a_step(hash, after.end_tick);
                hash = fnv1a_step(hash, after.source_offset_tick);
            }
        }
    }
    for diff in automation_diffs {
        match diff {
            AutomationPointDiff::Removed(p) => {
                hash = fnv1a_step(hash, 31);
                hash = fnv1a_step(hash, p.id.0);
                hash = fnv1a_step(hash, p.tick);
            }
            AutomationPointDiff::Updated { after, .. } => {
                hash = fnv1a_step(hash, 32);
                hash = fnv1a_step(hash, after.id.0);
                hash = fnv1a_step(hash, after.tick);
            }
        }
    }
    for diff in marker_diffs {
        match diff {
            MarkerDiff::Removed(m) => {
                hash = fnv1a_step(hash, 41);
                hash = fnv1a_step(hash, m.id.0);
                hash = fnv1a_step(hash, m.tick);
            }
            MarkerDiff::Updated { after, .. } => {
                hash = fnv1a_step(hash, 42);
                hash = fnv1a_step(hash, after.id.0);
                hash = fnv1a_step(hash, after.tick);
            }
        }
    }
    hash = fnv1a_step(hash, diagnostics.len() as u64);
    hash
}

fn build_summary_zh(verdict: ArbitrationVerdict, diff: &ReversibleRippleDiff) -> String {
    match verdict {
        ArbitrationVerdict::Approved => format!(
            "操作 {} 仲裁通过：受影响轨道 {} 条，变更片段 {} 项、自动化点 {} 项、时间轴标记 {} 项",
            diff.operation_id,
            diff.affected_tracks.len(),
            diff.clip_diffs.len(),
            diff.automation_diffs.len(),
            diff.marker_diffs.len()
        ),
        ArbitrationVerdict::ApprovedWithSkips => format!(
            "操作 {} 附条件放行：受影响轨道 {} 条，跳过锁定轨道 {} 条，产生非阻断诊断 {} 条，总变更 {} 项",
            diff.operation_id,
            diff.affected_tracks.len(),
            diff.skipped_tracks.len(),
            diff.diagnostics.len(),
            diff.change_count()
        ),
        ArbitrationVerdict::Blocked => {
            let blocking_count = diff.diagnostics.iter().filter(|d| d.blocking).count();
            format!(
                "操作 {} 已被拦截：检测到 {} 项阻断级冲突，时间轴保持未修改状态",
                diff.operation_id, blocking_count
            )
        }
    }
}

#[cfg(test)]
mod tests;
