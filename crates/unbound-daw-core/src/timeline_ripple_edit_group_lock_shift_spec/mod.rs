use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

pub type Tick = i64;

const MIN_VALID_TICK: Tick = 0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct TrackId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct EditGroupId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct ClipId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct EnvelopeId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct MarkerId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct RegionId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct TempoAnchorId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct CrossfadeId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TickRange {
    pub start: Tick,
    pub end: Tick,
}

impl TickRange {
    pub fn new(start: Tick, end: Tick) -> Result<Self, RippleError> {
        if start < MIN_VALID_TICK || end <= start {
            return Err(RippleError::InvalidTickRange { start, end });
        }
        Ok(Self { start, end })
    }

    pub fn len(&self) -> Tick {
        self.end - self.start
    }

    pub fn midpoint(&self) -> Tick {
        self.start + (self.end - self.start) / 2
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RippleScope {
    Off,
    PerTrack,
    EditGroup,
    AllTracks,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrackLock {
    Unlocked,
    PositionLocked,
    Full,
}

impl TrackLock {
    pub fn is_position_immune(&self) -> bool {
        !matches!(self, Self::Unlocked)
    }

    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Unlocked => "未锁定",
            Self::PositionLocked => "位置锁定",
            Self::Full => "完全锁定",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StraddlePolicy {
    SplitAtPivot,
    RejectOverlap,
    ShiftWholeIfPastCenter,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CrossfadeCurve {
    SymmetricLinear,
    EqualPower,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CrossfadeRepairConfig {
    pub enabled: bool,
    pub max_overlap_repair_ticks: Tick,
    pub default_crossfade_ticks: Tick,
    pub curve: CrossfadeCurve,
}

impl Default for CrossfadeRepairConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            max_overlap_repair_ticks: 48,
            default_crossfade_ticks: 24,
            curve: CrossfadeCurve::EqualPower,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AutomationRippleConfig {
    pub sync_automation: bool,
    pub insert_guard_points: bool,
    pub guard_epsilon_ticks: Tick,
}

impl Default for AutomationRippleConfig {
    fn default() -> Self {
        Self {
            sync_automation: true,
            insert_guard_points: true,
            guard_epsilon_ticks: 1,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RippleConfig {
    pub scope: RippleScope,
    pub straddle_policy: StraddlePolicy,
    pub ripple_markers: bool,
    pub ripple_loop_range: bool,
    pub automation: AutomationRippleConfig,
    pub crossfade_repair: CrossfadeRepairConfig,
}

impl Default for RippleConfig {
    fn default() -> Self {
        Self {
            scope: RippleScope::PerTrack,
            straddle_policy: StraddlePolicy::SplitAtPivot,
            ripple_markers: false,
            ripple_loop_range: true,
            automation: AutomationRippleConfig::default(),
            crossfade_repair: CrossfadeRepairConfig::default(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClipBlueprint {
    pub relative_start_ticks: Tick,
    pub duration_ticks: Tick,
    pub source_offset_ticks: Tick,
    pub label: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RippleOperation {
    InsertTime {
        target_track: TrackId,
        at_tick: Tick,
        duration_ticks: Tick,
        inserted_clip: Option<ClipBlueprint>,
    },
    DeleteRange {
        target_track: TrackId,
        range: TickRange,
    },
    TrimTail {
        target_track: TrackId,
        clip_id: ClipId,
        new_end_tick: Tick,
    },
    MoveClip {
        clip_id: ClipId,
        destination_track: TrackId,
        new_start_tick: Tick,
    },
    PasteRipple {
        target_track: TrackId,
        at_tick: Tick,
        clips: Vec<ClipBlueprint>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimelineTrack {
    pub id: TrackId,
    pub name: String,
    pub lock: TrackLock,
    pub sync_lock_exempt: bool,
    pub edit_group: Option<EditGroupId>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EditGroup {
    pub id: EditGroupId,
    pub name: String,
    pub enabled: bool,
    pub member_tracks: BTreeSet<TrackId>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimelineClip {
    pub id: ClipId,
    pub track_id: TrackId,
    pub start_tick: Tick,
    pub end_tick: Tick,
    pub source_offset_ticks: Tick,
    pub label: String,
}

impl TimelineClip {
    pub fn len(&self) -> Tick {
        self.end_tick - self.start_tick
    }

    pub fn midpoint(&self) -> Tick {
        self.start_tick + (self.end_tick - self.start_tick) / 2
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AutomationPoint {
    pub tick: Tick,
    pub value_milli: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AutomationEnvelope {
    pub id: EnvelopeId,
    pub track_id: TrackId,
    pub parameter_name: String,
    pub points: Vec<AutomationPoint>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimelineMarker {
    pub id: MarkerId,
    pub tick: Tick,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimelineRegion {
    pub id: RegionId,
    pub start_tick: Tick,
    pub end_tick: Tick,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TempoAnchor {
    pub id: TempoAnchorId,
    pub tick: Tick,
    pub bpm_centi: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CrossfadeZone {
    pub id: CrossfadeId,
    pub track_id: TrackId,
    pub left_clip: ClipId,
    pub right_clip: ClipId,
    pub start_tick: Tick,
    pub end_tick: Tick,
    pub curve: CrossfadeCurve,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RippleTimelineState {
    pub tracks: BTreeMap<TrackId, TimelineTrack>,
    pub edit_groups: BTreeMap<EditGroupId, EditGroup>,
    pub clips: BTreeMap<ClipId, TimelineClip>,
    pub envelopes: BTreeMap<EnvelopeId, AutomationEnvelope>,
    pub markers: BTreeMap<MarkerId, TimelineMarker>,
    pub regions: BTreeMap<RegionId, TimelineRegion>,
    pub tempo_anchors: BTreeMap<TempoAnchorId, TempoAnchor>,
    pub loop_range: Option<TickRange>,
    pub crossfades: BTreeMap<CrossfadeId, CrossfadeZone>,
    next_clip_id: u64,
    next_crossfade_id: u64,
}

impl RippleTimelineState {
    pub fn new() -> Self {
        Self {
            tracks: BTreeMap::new(),
            edit_groups: BTreeMap::new(),
            clips: BTreeMap::new(),
            envelopes: BTreeMap::new(),
            markers: BTreeMap::new(),
            regions: BTreeMap::new(),
            tempo_anchors: BTreeMap::new(),
            loop_range: None,
            crossfades: BTreeMap::new(),
            next_clip_id: 1,
            next_crossfade_id: 1,
        }
    }

    pub fn add_track(&mut self, track: TimelineTrack) {
        self.tracks.insert(track.id, track);
    }

    pub fn add_edit_group(&mut self, group: EditGroup) {
        self.edit_groups.insert(group.id, group);
    }

    pub fn add_clip(&mut self, clip: TimelineClip) -> Result<(), RippleError> {
        let _ = TickRange::new(clip.start_tick, clip.end_tick)?;
        if !self.tracks.contains_key(&clip.track_id) {
            return Err(RippleError::TrackNotFound(clip.track_id));
        }
        if clip.id.0 >= self.next_clip_id {
            self.next_clip_id = clip.id.0.saturating_add(1);
        }
        self.clips.insert(clip.id, clip);
        Ok(())
    }

    pub fn add_envelope(&mut self, mut envelope: AutomationEnvelope) -> Result<(), RippleError> {
        if !self.tracks.contains_key(&envelope.track_id) {
            return Err(RippleError::TrackNotFound(envelope.track_id));
        }
        for pt in &envelope.points {
            if pt.tick < MIN_VALID_TICK {
                return Err(RippleError::NegativeTimestampOutOfBounds {
                    entity: format!("自动化控制点（包络 {}）", envelope.id.0),
                    tick: pt.tick,
                });
            }
        }
        normalize_points(&mut envelope.points);
        self.envelopes.insert(envelope.id, envelope);
        Ok(())
    }

    pub fn add_marker(&mut self, marker: TimelineMarker) -> Result<(), RippleError> {
        if marker.tick < MIN_VALID_TICK {
            return Err(RippleError::NegativeTimestampOutOfBounds {
                entity: format!("工程标记（编号 {}）", marker.id.0),
                tick: marker.tick,
            });
        }
        self.markers.insert(marker.id, marker);
        Ok(())
    }

    pub fn add_region(&mut self, region: TimelineRegion) -> Result<(), RippleError> {
        let _ = TickRange::new(region.start_tick, region.end_tick)?;
        self.regions.insert(region.id, region);
        Ok(())
    }

    pub fn add_tempo_anchor(&mut self, anchor: TempoAnchor) -> Result<(), RippleError> {
        if anchor.tick < MIN_VALID_TICK {
            return Err(RippleError::NegativeTimestampOutOfBounds {
                entity: format!("曲速锚点（编号 {}）", anchor.id.0),
                tick: anchor.tick,
            });
        }
        self.tempo_anchors.insert(anchor.id, anchor);
        Ok(())
    }

    fn allocate_clip_id(&mut self) -> ClipId {
        let id = ClipId(self.next_clip_id);
        self.next_clip_id = self.next_clip_id.saturating_add(1);
        id
    }

    fn allocate_crossfade_id(&mut self) -> CrossfadeId {
        let id = CrossfadeId(self.next_crossfade_id);
        self.next_crossfade_id = self.next_crossfade_id.saturating_add(1);
        id
    }
}

impl Default for RippleTimelineState {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RippleError {
    InvalidTickRange {
        start: Tick,
        end: Tick,
    },
    NegativeTimestampOutOfBounds {
        entity: String,
        tick: Tick,
    },
    TrackNotFound(TrackId),
    ClipNotFound(ClipId),
    ClipTrackMismatch {
        clip_id: ClipId,
        actual_track: TrackId,
        requested_track: TrackId,
    },
    TrackLockedConflict {
        track_id: TrackId,
        lock: TrackLock,
    },
    InvalidEditGroup {
        group_id: EditGroupId,
    },
    TrackNotInEditGroup {
        track_id: TrackId,
    },
    StraddleClipRejected {
        clip_id: ClipId,
        pivot_tick: Tick,
    },
    EmptyPastePayload,
    InvalidDuration {
        duration_ticks: Tick,
    },
    OverlapExceedsRepairLimit {
        track_id: TrackId,
        left_clip: ClipId,
        right_clip: ClipId,
        overlap_ticks: Tick,
        limit_ticks: Tick,
    },
    InvalidCrossfadeConfig,
    InvalidAutomationConfig,
    UndoStateMismatch {
        reason: String,
    },
}

impl fmt::Display for RippleError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidTickRange { start, end } => {
                write!(
                    f,
                    "非法时间区间：起始刻度 {} 必须非负且严格小于结束刻度 {}",
                    start, end
                )
            }
            Self::NegativeTimestampOutOfBounds { entity, tick } => {
                write!(f, "负时间戳越界：{} 计算结果刻度 {} 小于零点", entity, tick)
            }
            Self::TrackNotFound(id) => write!(f, "未找到指定轨道：轨道编号 {}", id.0),
            Self::ClipNotFound(id) => write!(f, "未找到指定音频片段：片段编号 {}", id.0),
            Self::ClipTrackMismatch {
                clip_id,
                actual_track,
                requested_track,
            } => write!(
                f,
                "片段轨道不匹配：片段编号 {} 实际属于轨道 {}，而非请求轨道 {}",
                clip_id.0, actual_track.0, requested_track.0
            ),
            Self::TrackLockedConflict { track_id, lock } => write!(
                f,
                "锁轨冲突：轨道编号 {} 处于{}状态，禁止执行当前波纹编辑操作",
                track_id.0,
                lock.label_zh()
            ),
            Self::InvalidEditGroup { group_id } => {
                write!(f, "无效编辑编组：编组编号 {} 不存在或未启用", group_id.0)
            }
            Self::TrackNotInEditGroup { track_id } => {
                write!(
                    f,
                    "编辑编组无效：轨道编号 {} 未归属任何有效编辑编组",
                    track_id.0
                )
            }
            Self::StraddleClipRejected {
                clip_id,
                pivot_tick,
            } => write!(
                f,
                "跨越锚点策略拒绝：片段编号 {} 跨越波纹锚点刻度 {}，当前配置禁止自动切分",
                clip_id.0, pivot_tick
            ),
            Self::EmptyPastePayload => {
                write!(f, "粘贴波纹内容为空：至少需要提供一个有效片段")
            }
            Self::InvalidDuration { duration_ticks } => {
                write!(
                    f,
                    "非法时长参数：波纹操作时长 {} 必须大于零",
                    duration_ticks
                )
            }
            Self::OverlapExceedsRepairLimit {
                track_id,
                left_clip,
                right_clip,
                overlap_ticks,
                limit_ticks,
            } => write!(
                f,
                "微重叠超出修复上限：轨道 {} 上片段 {} 与片段 {} 重叠 {} 刻度，超过允许上限 {} 刻度",
                track_id.0, left_clip.0, right_clip.0, overlap_ticks, limit_ticks
            ),
            Self::InvalidCrossfadeConfig => {
                write!(
                    f,
                    "非法交叉淡化配置：最大重叠修复上限与默认淡化时长必须为非负值"
                )
            }
            Self::InvalidAutomationConfig => {
                write!(f, "非法自动化配置：保护点间隔刻度必须大于零")
            }
            Self::UndoStateMismatch { reason } => {
                write!(f, "撤销状态不一致：{}", reason)
            }
        }
    }
}

impl std::error::Error for RippleError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClipDelta {
    Added(TimelineClip),
    Removed(TimelineClip),
    Updated {
        before: TimelineClip,
        after: TimelineClip,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnvelopeDelta {
    pub envelope_id: EnvelopeId,
    pub before_points: Vec<AutomationPoint>,
    pub after_points: Vec<AutomationPoint>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MarkerDelta {
    Removed(TimelineMarker),
    Moved {
        before: TimelineMarker,
        after: TimelineMarker,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RegionDelta {
    Removed(TimelineRegion),
    Updated {
        before: TimelineRegion,
        after: TimelineRegion,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TempoAnchorDelta {
    Removed(TempoAnchor),
    Moved {
        before: TempoAnchor,
        after: TempoAnchor,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CrossfadeDelta {
    Added(CrossfadeZone),
    Removed(CrossfadeZone),
    Updated {
        before: CrossfadeZone,
        after: CrossfadeZone,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RippleUndoDelta {
    pub clip_deltas: Vec<ClipDelta>,
    pub envelope_deltas: Vec<EnvelopeDelta>,
    pub marker_deltas: Vec<MarkerDelta>,
    pub region_deltas: Vec<RegionDelta>,
    pub tempo_anchor_deltas: Vec<TempoAnchorDelta>,
    pub loop_range_before: Option<TickRange>,
    pub loop_range_after: Option<TickRange>,
    pub crossfade_deltas: Vec<CrossfadeDelta>,
    next_clip_id_before: u64,
    next_clip_id_after: u64,
    next_crossfade_id_before: u64,
    next_crossfade_id_after: u64,
}

impl RippleUndoDelta {
    pub fn apply_undo(&self, state: &mut RippleTimelineState) -> Result<(), RippleError> {
        if state.loop_range != self.loop_range_after {
            return Err(RippleError::UndoStateMismatch {
                reason: String::from("循环区域边界与期望后态不符"),
            });
        }
        let mut working = state.clone();

        for delta in &self.clip_deltas {
            match delta {
                ClipDelta::Added(clip) => match working.clips.get(&clip.id) {
                    Some(curr) if curr == clip => {
                        working.clips.remove(&clip.id);
                    }
                    _ => {
                        return Err(RippleError::UndoStateMismatch {
                            reason: format!("新增片段 {} 与当前状态不符", clip.id.0),
                        });
                    }
                },
                ClipDelta::Removed(clip) => {
                    if working.clips.contains_key(&clip.id) {
                        return Err(RippleError::UndoStateMismatch {
                            reason: format!("已删除片段 {} 意外存在于当前状态", clip.id.0),
                        });
                    }
                    working.clips.insert(clip.id, clip.clone());
                }
                ClipDelta::Updated { before, after } => match working.clips.get(&after.id) {
                    Some(curr) if curr == after => {
                        working.clips.insert(before.id, before.clone());
                    }
                    _ => {
                        return Err(RippleError::UndoStateMismatch {
                            reason: format!("变更片段 {} 与期望后态不符", after.id.0),
                        });
                    }
                },
            }
        }

        for delta in &self.envelope_deltas {
            match working.envelopes.get_mut(&delta.envelope_id) {
                Some(env) if env.points == delta.after_points => {
                    env.points = delta.before_points.clone();
                }
                _ => {
                    return Err(RippleError::UndoStateMismatch {
                        reason: format!("自动化包络 {} 与期望后态不符", delta.envelope_id.0),
                    });
                }
            }
        }

        for delta in &self.marker_deltas {
            match delta {
                MarkerDelta::Removed(marker) => {
                    working.markers.insert(marker.id, marker.clone());
                }
                MarkerDelta::Moved { before, after } => match working.markers.get(&after.id) {
                    Some(curr) if curr == after => {
                        working.markers.insert(before.id, before.clone());
                    }
                    _ => {
                        return Err(RippleError::UndoStateMismatch {
                            reason: format!("工程标记 {} 与期望后态不符", after.id.0),
                        });
                    }
                },
            }
        }

        for delta in &self.region_deltas {
            match delta {
                RegionDelta::Removed(region) => {
                    working.regions.insert(region.id, region.clone());
                }
                RegionDelta::Updated { before, after } => match working.regions.get(&after.id) {
                    Some(curr) if curr == after => {
                        working.regions.insert(before.id, before.clone());
                    }
                    _ => {
                        return Err(RippleError::UndoStateMismatch {
                            reason: format!("时间线区域 {} 与期望后态不符", after.id.0),
                        });
                    }
                },
            }
        }

        for delta in &self.tempo_anchor_deltas {
            match delta {
                TempoAnchorDelta::Removed(anchor) => {
                    working.tempo_anchors.insert(anchor.id, anchor.clone());
                }
                TempoAnchorDelta::Moved { before, after } => {
                    match working.tempo_anchors.get(&after.id) {
                        Some(curr) if curr == after => {
                            working.tempo_anchors.insert(before.id, before.clone());
                        }
                        _ => {
                            return Err(RippleError::UndoStateMismatch {
                                reason: format!("曲速锚点 {} 与期望后态不符", after.id.0),
                            });
                        }
                    }
                }
            }
        }

        for delta in &self.crossfade_deltas {
            match delta {
                CrossfadeDelta::Added(cf) => {
                    working.crossfades.remove(&cf.id);
                }
                CrossfadeDelta::Removed(cf) => {
                    working.crossfades.insert(cf.id, cf.clone());
                }
                CrossfadeDelta::Updated { before, .. } => {
                    working.crossfades.insert(before.id, before.clone());
                }
            }
        }

        working.loop_range = self.loop_range_before;
        working.next_clip_id = self.next_clip_id_before;
        working.next_crossfade_id = self.next_crossfade_id_before;
        *state = working;
        Ok(())
    }

    pub fn apply_redo(&self, state: &mut RippleTimelineState) -> Result<(), RippleError> {
        if state.loop_range != self.loop_range_before {
            return Err(RippleError::UndoStateMismatch {
                reason: String::from("重做前循环区域边界与期望前态不符"),
            });
        }
        let mut working = state.clone();

        for delta in &self.clip_deltas {
            match delta {
                ClipDelta::Added(clip) => {
                    working.clips.insert(clip.id, clip.clone());
                }
                ClipDelta::Removed(clip) => {
                    working.clips.remove(&clip.id);
                }
                ClipDelta::Updated { before, after } => match working.clips.get(&before.id) {
                    Some(curr) if curr == before => {
                        working.clips.insert(after.id, after.clone());
                    }
                    _ => {
                        return Err(RippleError::UndoStateMismatch {
                            reason: format!("重做片段 {} 与期望前态不符", before.id.0),
                        });
                    }
                },
            }
        }

        for delta in &self.envelope_deltas {
            match working.envelopes.get_mut(&delta.envelope_id) {
                Some(env) if env.points == delta.before_points => {
                    env.points = delta.after_points.clone();
                }
                _ => {
                    return Err(RippleError::UndoStateMismatch {
                        reason: format!("重做自动化包络 {} 与期望前态不符", delta.envelope_id.0),
                    });
                }
            }
        }

        for delta in &self.marker_deltas {
            match delta {
                MarkerDelta::Removed(marker) => {
                    working.markers.remove(&marker.id);
                }
                MarkerDelta::Moved { after, .. } => {
                    working.markers.insert(after.id, after.clone());
                }
            }
        }

        for delta in &self.region_deltas {
            match delta {
                RegionDelta::Removed(region) => {
                    working.regions.remove(&region.id);
                }
                RegionDelta::Updated { after, .. } => {
                    working.regions.insert(after.id, after.clone());
                }
            }
        }

        for delta in &self.tempo_anchor_deltas {
            match delta {
                TempoAnchorDelta::Removed(anchor) => {
                    working.tempo_anchors.remove(&anchor.id);
                }
                TempoAnchorDelta::Moved { after, .. } => {
                    working.tempo_anchors.insert(after.id, after.clone());
                }
            }
        }

        for delta in &self.crossfade_deltas {
            match delta {
                CrossfadeDelta::Added(cf) => {
                    working.crossfades.insert(cf.id, cf.clone());
                }
                CrossfadeDelta::Removed(cf) => {
                    working.crossfades.remove(&cf.id);
                }
                CrossfadeDelta::Updated { after, .. } => {
                    working.crossfades.insert(after.id, after.clone());
                }
            }
        }

        working.loop_range = self.loop_range_after;
        working.next_clip_id = self.next_clip_id_after;
        working.next_crossfade_id = self.next_crossfade_id_after;
        *state = working;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RippleAuditSummary {
    pub affected_tracks: BTreeSet<TrackId>,
    pub locked_exempt_tracks: BTreeSet<TrackId>,
    pub shifted_clip_count: usize,
    pub split_clip_count: usize,
    pub removed_clip_count: usize,
    pub added_clip_count: usize,
    pub shifted_automation_points: usize,
    pub inserted_guard_points: usize,
    pub shifted_marker_count: usize,
    pub shifted_region_count: usize,
    pub shifted_tempo_anchor_count: usize,
    pub loop_range_updated: bool,
    pub repaired_overlap_count: usize,
    pub rebuilt_crossfade_count: usize,
    pub net_delta_ticks: Tick,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RippleExecutionResult {
    pub delta: RippleUndoDelta,
    pub audit: RippleAuditSummary,
}

struct ScopeResolution {
    affected: BTreeSet<TrackId>,
    exempt: BTreeSet<TrackId>,
}

struct OperationCounters {
    shifted_clip_count: usize,
    split_clip_count: usize,
    removed_clip_count: usize,
    added_clip_count: usize,
    shifted_automation_points: usize,
    inserted_guard_points: usize,
    shifted_marker_count: usize,
    shifted_region_count: usize,
    shifted_tempo_anchor_count: usize,
    loop_range_updated: bool,
    repaired_overlap_count: usize,
    rebuilt_crossfade_count: usize,
}

impl OperationCounters {
    fn new() -> Self {
        Self {
            shifted_clip_count: 0,
            split_clip_count: 0,
            removed_clip_count: 0,
            added_clip_count: 0,
            shifted_automation_points: 0,
            inserted_guard_points: 0,
            shifted_marker_count: 0,
            shifted_region_count: 0,
            shifted_tempo_anchor_count: 0,
            loop_range_updated: false,
            repaired_overlap_count: 0,
            rebuilt_crossfade_count: 0,
        }
    }
}

pub fn execute_ripple_edit(
    state: &mut RippleTimelineState,
    operation: &RippleOperation,
    config: &RippleConfig,
) -> Result<RippleExecutionResult, RippleError> {
    validate_config(config)?;
    let before_snapshot = state.clone();
    let mut working = state.clone();
    let mut counters = OperationCounters::new();
    let mut all_affected = BTreeSet::new();
    let mut all_exempt = BTreeSet::new();

    let net_delta_ticks = match operation {
        RippleOperation::InsertTime {
            target_track,
            at_tick,
            duration_ticks,
            inserted_clip,
        } => {
            if *at_tick < MIN_VALID_TICK {
                return Err(RippleError::NegativeTimestampOutOfBounds {
                    entity: String::from("插入时间锚点"),
                    tick: *at_tick,
                });
            }
            if *duration_ticks <= 0 {
                return Err(RippleError::InvalidDuration {
                    duration_ticks: *duration_ticks,
                });
            }
            ensure_track_editable(&working, *target_track)?;
            let res = resolve_scope(&working, *target_track, config.scope)?;
            all_affected.extend(res.affected.iter().copied());
            all_exempt.extend(res.exempt.iter().copied());

            if config.scope != RippleScope::Off {
                apply_positive_shift(
                    &mut working,
                    &res.affected,
                    *at_tick,
                    *duration_ticks,
                    None,
                    config,
                    &mut counters,
                )?;
            }

            if let Some(blueprint) = inserted_clip {
                insert_blueprint(
                    &mut working,
                    *target_track,
                    *at_tick,
                    blueprint,
                    &mut counters,
                )?;
                all_affected.insert(*target_track);
            }

            if config.scope == RippleScope::Off {
                0
            } else {
                *duration_ticks
            }
        }
        RippleOperation::DeleteRange {
            target_track,
            range,
        } => {
            let valid_range = TickRange::new(range.start, range.end)?;
            ensure_track_editable(&working, *target_track)?;
            let res = resolve_scope(&working, *target_track, config.scope)?;
            all_affected.extend(res.affected.iter().copied());
            all_exempt.extend(res.exempt.iter().copied());

            if config.scope == RippleScope::Off {
                let mut single = BTreeSet::new();
                single.insert(*target_track);
                apply_local_delete_no_ripple(
                    &mut working,
                    &single,
                    valid_range,
                    config.straddle_policy,
                    &mut counters,
                )?;
                all_affected.insert(*target_track);
                0
            } else {
                apply_delete_shift(
                    &mut working,
                    &res.affected,
                    valid_range,
                    None,
                    config,
                    &mut counters,
                )?;
                -valid_range.len()
            }
        }
        RippleOperation::TrimTail {
            target_track,
            clip_id,
            new_end_tick,
        } => {
            ensure_track_editable(&working, *target_track)?;
            let (clip_start, old_end) = match working.clips.get(clip_id) {
                Some(clip) => {
                    if clip.track_id != *target_track {
                        return Err(RippleError::ClipTrackMismatch {
                            clip_id: *clip_id,
                            actual_track: clip.track_id,
                            requested_track: *target_track,
                        });
                    }
                    (clip.start_tick, clip.end_tick)
                }
                None => return Err(RippleError::ClipNotFound(*clip_id)),
            };
            let _ = TickRange::new(clip_start, *new_end_tick)?;
            let delta = *new_end_tick - old_end;
            let res = resolve_scope(&working, *target_track, config.scope)?;
            all_affected.extend(res.affected.iter().copied());
            all_exempt.extend(res.exempt.iter().copied());
            all_affected.insert(*target_track);

            if let Some(clip) = working.clips.get_mut(clip_id) {
                clip.end_tick = *new_end_tick;
            }
            if delta != 0 {
                counters.shifted_clip_count += 1;
            }

            if config.scope != RippleScope::Off && delta > 0 {
                apply_positive_shift(
                    &mut working,
                    &res.affected,
                    old_end,
                    delta,
                    Some(*clip_id),
                    config,
                    &mut counters,
                )?;
            } else if config.scope != RippleScope::Off && delta < 0 {
                let close_range = TickRange::new(*new_end_tick, old_end)?;
                apply_delete_shift(
                    &mut working,
                    &res.affected,
                    close_range,
                    Some(*clip_id),
                    config,
                    &mut counters,
                )?;
            }

            if config.scope == RippleScope::Off {
                0
            } else {
                delta
            }
        }
        RippleOperation::MoveClip {
            clip_id,
            destination_track,
            new_start_tick,
        } => {
            if *new_start_tick < MIN_VALID_TICK {
                return Err(RippleError::NegativeTimestampOutOfBounds {
                    entity: format!("移动目标片段（编号 {}）", clip_id.0),
                    tick: *new_start_tick,
                });
            }
            let moving_clip = match working.clips.get(clip_id) {
                Some(clip) => clip.clone(),
                None => return Err(RippleError::ClipNotFound(*clip_id)),
            };
            ensure_track_editable(&working, moving_clip.track_id)?;
            ensure_track_editable(&working, *destination_track)?;

            let clip_len = moving_clip.len();
            let new_end_tick =
                new_start_tick
                    .checked_add(clip_len)
                    .ok_or(RippleError::InvalidDuration {
                        duration_ticks: clip_len,
                    })?;

            working.clips.remove(clip_id);

            let src_res = resolve_scope(&working, moving_clip.track_id, config.scope)?;
            all_affected.extend(src_res.affected.iter().copied());
            all_exempt.extend(src_res.exempt.iter().copied());
            all_affected.insert(moving_clip.track_id);

            if config.scope != RippleScope::Off {
                let old_range = TickRange::new(moving_clip.start_tick, moving_clip.end_tick)?;
                apply_delete_shift(
                    &mut working,
                    &src_res.affected,
                    old_range,
                    None,
                    config,
                    &mut counters,
                )?;
            }

            let dst_res = resolve_scope(&working, *destination_track, config.scope)?;
            all_affected.extend(dst_res.affected.iter().copied());
            all_exempt.extend(dst_res.exempt.iter().copied());
            all_affected.insert(*destination_track);

            if config.scope != RippleScope::Off {
                apply_positive_shift(
                    &mut working,
                    &dst_res.affected,
                    *new_start_tick,
                    clip_len,
                    None,
                    config,
                    &mut counters,
                )?;
            }

            let mut placed = moving_clip;
            placed.track_id = *destination_track;
            placed.start_tick = *new_start_tick;
            placed.end_tick = new_end_tick;
            working.clips.insert(placed.id, placed);
            counters.shifted_clip_count += 1;
            0
        }
        RippleOperation::PasteRipple {
            target_track,
            at_tick,
            clips,
        } => {
            if *at_tick < MIN_VALID_TICK {
                return Err(RippleError::NegativeTimestampOutOfBounds {
                    entity: String::from("粘贴波纹锚点"),
                    tick: *at_tick,
                });
            }
            if clips.is_empty() {
                return Err(RippleError::EmptyPastePayload);
            }
            ensure_track_editable(&working, *target_track)?;

            let mut total_span: Tick = 0;
            for bp in clips {
                if bp.relative_start_ticks < 0 {
                    return Err(RippleError::NegativeTimestampOutOfBounds {
                        entity: String::from("粘贴片段相对偏移"),
                        tick: bp.relative_start_ticks,
                    });
                }
                if bp.duration_ticks <= 0 {
                    return Err(RippleError::InvalidDuration {
                        duration_ticks: bp.duration_ticks,
                    });
                }
                let local_end = bp
                    .relative_start_ticks
                    .checked_add(bp.duration_ticks)
                    .ok_or(RippleError::InvalidDuration {
                        duration_ticks: bp.duration_ticks,
                    })?;
                if local_end > total_span {
                    total_span = local_end;
                }
            }

            let res = resolve_scope(&working, *target_track, config.scope)?;
            all_affected.extend(res.affected.iter().copied());
            all_exempt.extend(res.exempt.iter().copied());
            all_affected.insert(*target_track);

            if config.scope != RippleScope::Off {
                apply_positive_shift(
                    &mut working,
                    &res.affected,
                    *at_tick,
                    total_span,
                    None,
                    config,
                    &mut counters,
                )?;
            }

            for bp in clips {
                insert_blueprint(&mut working, *target_track, *at_tick, bp, &mut counters)?;
            }

            if config.scope == RippleScope::Off {
                0
            } else {
                total_span
            }
        }
    };

    repair_overlaps_and_crossfades(
        &mut working,
        &all_affected,
        &config.crossfade_repair,
        &mut counters,
    )?;

    let delta = compute_undo_delta(&before_snapshot, &working);
    *state = working;

    let audit = RippleAuditSummary {
        affected_tracks: all_affected,
        locked_exempt_tracks: all_exempt,
        shifted_clip_count: counters.shifted_clip_count,
        split_clip_count: counters.split_clip_count,
        removed_clip_count: counters.removed_clip_count,
        added_clip_count: counters.added_clip_count,
        shifted_automation_points: counters.shifted_automation_points,
        inserted_guard_points: counters.inserted_guard_points,
        shifted_marker_count: counters.shifted_marker_count,
        shifted_region_count: counters.shifted_region_count,
        shifted_tempo_anchor_count: counters.shifted_tempo_anchor_count,
        loop_range_updated: counters.loop_range_updated,
        repaired_overlap_count: counters.repaired_overlap_count,
        rebuilt_crossfade_count: counters.rebuilt_crossfade_count,
        net_delta_ticks,
    };

    Ok(RippleExecutionResult { delta, audit })
}

fn validate_config(config: &RippleConfig) -> Result<(), RippleError> {
    if config.crossfade_repair.max_overlap_repair_ticks < 0
        || config.crossfade_repair.default_crossfade_ticks < 0
    {
        return Err(RippleError::InvalidCrossfadeConfig);
    }
    if config.automation.sync_automation
        && config.automation.insert_guard_points
        && config.automation.guard_epsilon_ticks <= 0
    {
        return Err(RippleError::InvalidAutomationConfig);
    }
    Ok(())
}

fn ensure_track_editable(
    state: &RippleTimelineState,
    track_id: TrackId,
) -> Result<(), RippleError> {
    match state.tracks.get(&track_id) {
        None => Err(RippleError::TrackNotFound(track_id)),
        Some(track) => {
            if track.lock.is_position_immune() {
                Err(RippleError::TrackLockedConflict {
                    track_id,
                    lock: track.lock,
                })
            } else {
                Ok(())
            }
        }
    }
}

fn resolve_scope(
    state: &RippleTimelineState,
    source_track: TrackId,
    scope: RippleScope,
) -> Result<ScopeResolution, RippleError> {
    let mut affected = BTreeSet::new();
    let mut exempt = BTreeSet::new();

    match scope {
        RippleScope::Off => {}
        RippleScope::PerTrack => {
            affected.insert(source_track);
        }
        RippleScope::EditGroup => {
            let track = state
                .tracks
                .get(&source_track)
                .ok_or(RippleError::TrackNotFound(source_track))?;
            let group_id = track.edit_group.ok_or(RippleError::TrackNotInEditGroup {
                track_id: source_track,
            })?;
            let group = state
                .edit_groups
                .get(&group_id)
                .ok_or(RippleError::InvalidEditGroup { group_id })?;
            if !group.enabled {
                return Err(RippleError::InvalidEditGroup { group_id });
            }
            for &member_id in &group.member_tracks {
                if let Some(member) = state.tracks.get(&member_id) {
                    if member.lock.is_position_immune() || member.sync_lock_exempt {
                        exempt.insert(member_id);
                    } else {
                        affected.insert(member_id);
                    }
                }
            }
            affected.insert(source_track);
        }
        RippleScope::AllTracks => {
            for (&track_id, track) in &state.tracks {
                if track_id == source_track {
                    affected.insert(track_id);
                } else if track.lock.is_position_immune() || track.sync_lock_exempt {
                    exempt.insert(track_id);
                } else {
                    affected.insert(track_id);
                }
            }
        }
    }

    Ok(ScopeResolution { affected, exempt })
}

fn insert_blueprint(
    state: &mut RippleTimelineState,
    track_id: TrackId,
    base_tick: Tick,
    blueprint: &ClipBlueprint,
    counters: &mut OperationCounters,
) -> Result<ClipId, RippleError> {
    if blueprint.relative_start_ticks < 0 {
        return Err(RippleError::NegativeTimestampOutOfBounds {
            entity: String::from("插入片段起始偏移"),
            tick: blueprint.relative_start_ticks,
        });
    }
    if blueprint.duration_ticks <= 0 {
        return Err(RippleError::InvalidDuration {
            duration_ticks: blueprint.duration_ticks,
        });
    }
    let start_tick = base_tick
        .checked_add(blueprint.relative_start_ticks)
        .ok_or(RippleError::InvalidDuration {
            duration_ticks: blueprint.relative_start_ticks,
        })?;
    let end_tick =
        start_tick
            .checked_add(blueprint.duration_ticks)
            .ok_or(RippleError::InvalidDuration {
                duration_ticks: blueprint.duration_ticks,
            })?;
    let id = state.allocate_clip_id();
    let clip = TimelineClip {
        id,
        track_id,
        start_tick,
        end_tick,
        source_offset_ticks: blueprint.source_offset_ticks,
        label: blueprint.label.clone(),
    };
    state.clips.insert(id, clip);
    counters.added_clip_count += 1;
    Ok(id)
}

fn apply_positive_shift(
    state: &mut RippleTimelineState,
    affected_tracks: &BTreeSet<TrackId>,
    pivot: Tick,
    delta: Tick,
    skip_clip: Option<ClipId>,
    config: &RippleConfig,
    counters: &mut OperationCounters,
) -> Result<(), RippleError> {
    let candidate_ids: Vec<ClipId> = state
        .clips
        .values()
        .filter(|c| affected_tracks.contains(&c.track_id) && Some(c.id) != skip_clip)
        .map(|c| c.id)
        .collect();

    let mut new_clips = Vec::new();
    for clip_id in candidate_ids {
        let clip = match state.clips.get(&clip_id) {
            Some(c) => c.clone(),
            None => continue,
        };
        if clip.end_tick <= pivot {
            continue;
        }
        if clip.start_tick >= pivot {
            let new_start =
                clip.start_tick
                    .checked_add(delta)
                    .ok_or(RippleError::InvalidDuration {
                        duration_ticks: delta,
                    })?;
            let new_end = clip
                .end_tick
                .checked_add(delta)
                .ok_or(RippleError::InvalidDuration {
                    duration_ticks: delta,
                })?;
            if let Some(target) = state.clips.get_mut(&clip_id) {
                target.start_tick = new_start;
                target.end_tick = new_end;
            }
            counters.shifted_clip_count += 1;
        } else {
            match config.straddle_policy {
                StraddlePolicy::RejectOverlap => {
                    return Err(RippleError::StraddleClipRejected {
                        clip_id: clip.id,
                        pivot_tick: pivot,
                    });
                }
                StraddlePolicy::SplitAtPivot => {
                    let left_len = pivot - clip.start_tick;
                    let right_start =
                        pivot
                            .checked_add(delta)
                            .ok_or(RippleError::InvalidDuration {
                                duration_ticks: delta,
                            })?;
                    let right_end =
                        clip.end_tick
                            .checked_add(delta)
                            .ok_or(RippleError::InvalidDuration {
                                duration_ticks: delta,
                            })?;
                    if let Some(target) = state.clips.get_mut(&clip_id) {
                        target.end_tick = pivot;
                    }
                    let right_id = state.allocate_clip_id();
                    new_clips.push(TimelineClip {
                        id: right_id,
                        track_id: clip.track_id,
                        start_tick: right_start,
                        end_tick: right_end,
                        source_offset_ticks: clip.source_offset_ticks + left_len,
                        label: format!("{}_后段", clip.label),
                    });
                    counters.split_clip_count += 1;
                    counters.shifted_clip_count += 1;
                }
                StraddlePolicy::ShiftWholeIfPastCenter => {
                    if clip.midpoint() >= pivot {
                        let new_start = clip.start_tick.checked_add(delta).ok_or(
                            RippleError::InvalidDuration {
                                duration_ticks: delta,
                            },
                        )?;
                        let new_end = clip.end_tick.checked_add(delta).ok_or(
                            RippleError::InvalidDuration {
                                duration_ticks: delta,
                            },
                        )?;
                        if let Some(target) = state.clips.get_mut(&clip_id) {
                            target.start_tick = new_start;
                            target.end_tick = new_end;
                        }
                        counters.shifted_clip_count += 1;
                    }
                }
            }
        }
    }

    for clip in new_clips {
        state.clips.insert(clip.id, clip);
    }

    if config.automation.sync_automation {
        shift_envelopes_positive(
            state,
            affected_tracks,
            pivot,
            delta,
            &config.automation,
            counters,
        )?;
    }

    let should_ripple_globals = config.scope == RippleScope::AllTracks || config.ripple_markers;
    if should_ripple_globals {
        shift_globals_positive(state, pivot, delta, counters)?;
    }

    if config.ripple_loop_range {
        shift_loop_positive(state, pivot, delta, counters)?;
    }

    Ok(())
}

fn apply_local_delete_no_ripple(
    state: &mut RippleTimelineState,
    affected_tracks: &BTreeSet<TrackId>,
    range: TickRange,
    policy: StraddlePolicy,
    counters: &mut OperationCounters,
) -> Result<(), RippleError> {
    let candidate_ids: Vec<ClipId> = state
        .clips
        .values()
        .filter(|c| affected_tracks.contains(&c.track_id))
        .map(|c| c.id)
        .collect();

    let mut new_clips = Vec::new();
    for clip_id in candidate_ids {
        let clip = match state.clips.get(&clip_id) {
            Some(c) => c.clone(),
            None => continue,
        };
        if clip.end_tick <= range.start || clip.start_tick >= range.end {
            continue;
        }
        if clip.start_tick >= range.start && clip.end_tick <= range.end {
            state.clips.remove(&clip_id);
            counters.removed_clip_count += 1;
            continue;
        }
        match policy {
            StraddlePolicy::RejectOverlap => {
                return Err(RippleError::StraddleClipRejected {
                    clip_id: clip.id,
                    pivot_tick: range.start,
                });
            }
            StraddlePolicy::SplitAtPivot => {
                if clip.start_tick < range.start && clip.end_tick > range.end {
                    if let Some(target) = state.clips.get_mut(&clip_id) {
                        target.end_tick = range.start;
                    }
                    let right_id = state.allocate_clip_id();
                    new_clips.push(TimelineClip {
                        id: right_id,
                        track_id: clip.track_id,
                        start_tick: range.end,
                        end_tick: clip.end_tick,
                        source_offset_ticks: clip.source_offset_ticks
                            + (range.end - clip.start_tick),
                        label: format!("{}_后段", clip.label),
                    });
                    counters.split_clip_count += 1;
                } else if clip.start_tick < range.start {
                    if let Some(target) = state.clips.get_mut(&clip_id) {
                        target.end_tick = range.start;
                    }
                    counters.shifted_clip_count += 1;
                } else {
                    if let Some(target) = state.clips.get_mut(&clip_id) {
                        target.source_offset_ticks += range.end - clip.start_tick;
                        target.start_tick = range.end;
                    }
                    counters.shifted_clip_count += 1;
                }
            }
            StraddlePolicy::ShiftWholeIfPastCenter => {
                if clip.midpoint() >= range.start && clip.midpoint() < range.end {
                    state.clips.remove(&clip_id);
                    counters.removed_clip_count += 1;
                }
            }
        }
    }

    for clip in new_clips {
        state.clips.insert(clip.id, clip);
    }

    Ok(())
}

fn apply_delete_shift(
    state: &mut RippleTimelineState,
    affected_tracks: &BTreeSet<TrackId>,
    range: TickRange,
    skip_clip: Option<ClipId>,
    config: &RippleConfig,
    counters: &mut OperationCounters,
) -> Result<(), RippleError> {
    let span = range.len();
    let candidate_ids: Vec<ClipId> = state
        .clips
        .values()
        .filter(|c| affected_tracks.contains(&c.track_id) && Some(c.id) != skip_clip)
        .map(|c| c.id)
        .collect();

    let mut new_clips = Vec::new();
    for clip_id in candidate_ids {
        let clip = match state.clips.get(&clip_id) {
            Some(c) => c.clone(),
            None => continue,
        };
        if clip.end_tick <= range.start {
            continue;
        }
        if clip.start_tick >= range.end {
            let new_start = clip.start_tick - span;
            if new_start < MIN_VALID_TICK {
                return Err(RippleError::NegativeTimestampOutOfBounds {
                    entity: format!("音频片段（编号 {}）", clip.id.0),
                    tick: new_start,
                });
            }
            if let Some(target) = state.clips.get_mut(&clip_id) {
                target.start_tick = new_start;
                target.end_tick = clip.end_tick - span;
            }
            counters.shifted_clip_count += 1;
        } else if clip.start_tick >= range.start && clip.end_tick <= range.end {
            state.clips.remove(&clip_id);
            counters.removed_clip_count += 1;
        } else {
            match config.straddle_policy {
                StraddlePolicy::RejectOverlap => {
                    return Err(RippleError::StraddleClipRejected {
                        clip_id: clip.id,
                        pivot_tick: range.start,
                    });
                }
                StraddlePolicy::SplitAtPivot => {
                    if clip.start_tick < range.start && clip.end_tick > range.end {
                        if let Some(target) = state.clips.get_mut(&clip_id) {
                            target.end_tick = range.start;
                        }
                        let right_id = state.allocate_clip_id();
                        new_clips.push(TimelineClip {
                            id: right_id,
                            track_id: clip.track_id,
                            start_tick: range.start,
                            end_tick: clip.end_tick - span,
                            source_offset_ticks: clip.source_offset_ticks
                                + (range.end - clip.start_tick),
                            label: format!("{}_后段", clip.label),
                        });
                        counters.split_clip_count += 1;
                        counters.shifted_clip_count += 1;
                    } else if clip.start_tick < range.start {
                        if let Some(target) = state.clips.get_mut(&clip_id) {
                            target.end_tick = range.start;
                        }
                        counters.shifted_clip_count += 1;
                    } else {
                        if let Some(target) = state.clips.get_mut(&clip_id) {
                            target.source_offset_ticks += range.end - clip.start_tick;
                            target.start_tick = range.start;
                            target.end_tick = clip.end_tick - span;
                        }
                        counters.shifted_clip_count += 1;
                    }
                }
                StraddlePolicy::ShiftWholeIfPastCenter => {
                    if clip.midpoint() >= range.start {
                        let new_start = clip.start_tick - span;
                        if new_start < MIN_VALID_TICK {
                            return Err(RippleError::NegativeTimestampOutOfBounds {
                                entity: format!("音频片段（编号 {}）", clip.id.0),
                                tick: new_start,
                            });
                        }
                        if let Some(target) = state.clips.get_mut(&clip_id) {
                            target.start_tick = new_start;
                            target.end_tick = clip.end_tick - span;
                        }
                        counters.shifted_clip_count += 1;
                    }
                }
            }
        }
    }

    for clip in new_clips {
        state.clips.insert(clip.id, clip);
    }

    if config.automation.sync_automation {
        shift_envelopes_delete(state, affected_tracks, range, &config.automation, counters)?;
    }

    let should_ripple_globals = config.scope == RippleScope::AllTracks || config.ripple_markers;
    if should_ripple_globals {
        shift_globals_delete(state, range, counters)?;
    }

    if config.ripple_loop_range {
        shift_loop_delete(state, range, counters)?;
    }

    Ok(())
}

fn interpolate_envelope_value(points: &[AutomationPoint], tick: Tick) -> Option<i64> {
    if points.is_empty() {
        return None;
    }
    let mut left: Option<AutomationPoint> = None;
    let mut right: Option<AutomationPoint> = None;
    for &pt in points {
        if pt.tick == tick {
            return Some(pt.value_milli);
        }
        if pt.tick < tick {
            left = Some(pt);
        } else if right.is_none() {
            right = Some(pt);
            break;
        }
    }
    match (left, right) {
        (Some(l), Some(r)) => {
            let dt = (r.tick - l.tick) as i128;
            let dv = (r.value_milli - l.value_milli) as i128;
            let offset = (tick - l.tick) as i128;
            let interp = l.value_milli as i128 + (dv * offset) / dt;
            Some(interp as i64)
        }
        _ => None,
    }
}

fn normalize_points(points: &mut Vec<AutomationPoint>) {
    points.sort_by_key(|p| p.tick);
    let mut deduped: Vec<AutomationPoint> = Vec::with_capacity(points.len());
    for pt in points.drain(..) {
        if let Some(last) = deduped.last_mut()
            && last.tick == pt.tick
        {
            last.value_milli = pt.value_milli;
            continue;
        }
        deduped.push(pt);
    }
    *points = deduped;
}

fn shift_envelopes_positive(
    state: &mut RippleTimelineState,
    affected_tracks: &BTreeSet<TrackId>,
    pivot: Tick,
    delta: Tick,
    cfg: &AutomationRippleConfig,
    counters: &mut OperationCounters,
) -> Result<(), RippleError> {
    let env_ids: Vec<EnvelopeId> = state
        .envelopes
        .values()
        .filter(|e| affected_tracks.contains(&e.track_id))
        .map(|e| e.id)
        .collect();

    for env_id in env_ids {
        let env = match state.envelopes.get_mut(&env_id) {
            Some(e) => e,
            None => continue,
        };
        normalize_points(&mut env.points);
        let has_left = env.points.iter().any(|p| p.tick < pivot);
        let has_right = env.points.iter().any(|p| p.tick > pivot);
        let has_exact = env.points.iter().any(|p| p.tick == pivot);
        let guard_val = if cfg.insert_guard_points && has_left && has_right && !has_exact {
            interpolate_envelope_value(&env.points, pivot)
        } else {
            None
        };

        let mut updated = Vec::with_capacity(env.points.len() + 2);
        for pt in &env.points {
            if pt.tick >= pivot {
                let shifted_tick =
                    pt.tick
                        .checked_add(delta)
                        .ok_or(RippleError::InvalidDuration {
                            duration_ticks: delta,
                        })?;
                updated.push(AutomationPoint {
                    tick: shifted_tick,
                    value_milli: pt.value_milli,
                });
                counters.shifted_automation_points += 1;
            } else {
                updated.push(*pt);
            }
        }

        if let Some(val) = guard_val {
            let right_guard_tick =
                pivot
                    .checked_add(delta)
                    .ok_or(RippleError::InvalidDuration {
                        duration_ticks: delta,
                    })?;
            updated.push(AutomationPoint {
                tick: pivot,
                value_milli: val,
            });
            updated.push(AutomationPoint {
                tick: right_guard_tick,
                value_milli: val,
            });
            counters.inserted_guard_points += 2;
        }

        normalize_points(&mut updated);
        env.points = updated;
    }

    Ok(())
}

fn shift_envelopes_delete(
    state: &mut RippleTimelineState,
    affected_tracks: &BTreeSet<TrackId>,
    range: TickRange,
    cfg: &AutomationRippleConfig,
    counters: &mut OperationCounters,
) -> Result<(), RippleError> {
    let span = range.len();
    let env_ids: Vec<EnvelopeId> = state
        .envelopes
        .values()
        .filter(|e| affected_tracks.contains(&e.track_id))
        .map(|e| e.id)
        .collect();

    for env_id in env_ids {
        let env = match state.envelopes.get_mut(&env_id) {
            Some(e) => e,
            None => continue,
        };
        normalize_points(&mut env.points);
        let left_val = interpolate_envelope_value(&env.points, range.start);
        let right_val = interpolate_envelope_value(&env.points, range.end);

        let mut updated = Vec::with_capacity(env.points.len() + 2);
        for pt in &env.points {
            if pt.tick < range.start {
                updated.push(*pt);
            } else if pt.tick >= range.end {
                let shifted = pt.tick - span;
                if shifted < MIN_VALID_TICK {
                    return Err(RippleError::NegativeTimestampOutOfBounds {
                        entity: format!("自动化控制点（包络 {}）", env.id.0),
                        tick: shifted,
                    });
                }
                updated.push(AutomationPoint {
                    tick: shifted,
                    value_milli: pt.value_milli,
                });
                counters.shifted_automation_points += 1;
            }
        }

        if cfg.insert_guard_points
            && let (Some(lv), Some(rv)) = (left_val, right_val)
            && lv != rv
        {
            let guard_left_tick = if range.start >= cfg.guard_epsilon_ticks {
                range.start - cfg.guard_epsilon_ticks
            } else {
                MIN_VALID_TICK
            };
            if guard_left_tick < range.start {
                updated.push(AutomationPoint {
                    tick: guard_left_tick,
                    value_milli: lv,
                });
                counters.inserted_guard_points += 1;
            }
            updated.push(AutomationPoint {
                tick: range.start,
                value_milli: rv,
            });
            counters.inserted_guard_points += 1;
        }

        normalize_points(&mut updated);
        env.points = updated;
    }

    Ok(())
}

fn shift_globals_positive(
    state: &mut RippleTimelineState,
    pivot: Tick,
    delta: Tick,
    counters: &mut OperationCounters,
) -> Result<(), RippleError> {
    for marker in state.markers.values_mut() {
        if marker.tick >= pivot {
            marker.tick = marker
                .tick
                .checked_add(delta)
                .ok_or(RippleError::InvalidDuration {
                    duration_ticks: delta,
                })?;
            counters.shifted_marker_count += 1;
        }
    }

    for region in state.regions.values_mut() {
        if region.start_tick >= pivot {
            region.start_tick =
                region
                    .start_tick
                    .checked_add(delta)
                    .ok_or(RippleError::InvalidDuration {
                        duration_ticks: delta,
                    })?;
            region.end_tick =
                region
                    .end_tick
                    .checked_add(delta)
                    .ok_or(RippleError::InvalidDuration {
                        duration_ticks: delta,
                    })?;
            counters.shifted_region_count += 1;
        } else if region.end_tick > pivot {
            region.end_tick =
                region
                    .end_tick
                    .checked_add(delta)
                    .ok_or(RippleError::InvalidDuration {
                        duration_ticks: delta,
                    })?;
            counters.shifted_region_count += 1;
        }
    }

    for anchor in state.tempo_anchors.values_mut() {
        if anchor.tick > MIN_VALID_TICK && anchor.tick >= pivot {
            anchor.tick = anchor
                .tick
                .checked_add(delta)
                .ok_or(RippleError::InvalidDuration {
                    duration_ticks: delta,
                })?;
            counters.shifted_tempo_anchor_count += 1;
        }
    }

    Ok(())
}

fn shift_globals_delete(
    state: &mut RippleTimelineState,
    range: TickRange,
    counters: &mut OperationCounters,
) -> Result<(), RippleError> {
    let span = range.len();
    let mut remove_markers = Vec::new();
    for (&id, marker) in &mut state.markers {
        if marker.tick >= range.start && marker.tick < range.end {
            remove_markers.push(id);
        } else if marker.tick >= range.end {
            marker.tick -= span;
            counters.shifted_marker_count += 1;
        }
    }
    for id in remove_markers {
        state.markers.remove(&id);
    }

    let mut remove_regions = Vec::new();
    for (&id, region) in &mut state.regions {
        if region.end_tick <= range.start {
            continue;
        }
        if region.start_tick >= range.end {
            region.start_tick -= span;
            region.end_tick -= span;
            counters.shifted_region_count += 1;
        } else if region.start_tick >= range.start && region.end_tick <= range.end {
            remove_regions.push(id);
        } else if region.start_tick < range.start && region.end_tick > range.end {
            region.end_tick -= span;
            counters.shifted_region_count += 1;
        } else if region.start_tick < range.start {
            region.end_tick = range.start;
            counters.shifted_region_count += 1;
        } else {
            region.start_tick = range.start;
            region.end_tick -= span;
            counters.shifted_region_count += 1;
        }
    }
    for id in remove_regions {
        state.regions.remove(&id);
    }

    let mut remove_anchors = Vec::new();
    for (&id, anchor) in &mut state.tempo_anchors {
        if anchor.tick == MIN_VALID_TICK {
            continue;
        }
        if anchor.tick >= range.start && anchor.tick < range.end {
            remove_anchors.push(id);
        } else if anchor.tick >= range.end {
            anchor.tick -= span;
            counters.shifted_tempo_anchor_count += 1;
        }
    }
    for id in remove_anchors {
        state.tempo_anchors.remove(&id);
    }

    Ok(())
}

fn shift_loop_positive(
    state: &mut RippleTimelineState,
    pivot: Tick,
    delta: Tick,
    counters: &mut OperationCounters,
) -> Result<(), RippleError> {
    if let Some(loop_r) = &mut state.loop_range {
        if loop_r.start >= pivot {
            loop_r.start = loop_r
                .start
                .checked_add(delta)
                .ok_or(RippleError::InvalidDuration {
                    duration_ticks: delta,
                })?;
            loop_r.end = loop_r
                .end
                .checked_add(delta)
                .ok_or(RippleError::InvalidDuration {
                    duration_ticks: delta,
                })?;
            counters.loop_range_updated = true;
        } else if loop_r.end > pivot {
            loop_r.end = loop_r
                .end
                .checked_add(delta)
                .ok_or(RippleError::InvalidDuration {
                    duration_ticks: delta,
                })?;
            counters.loop_range_updated = true;
        }
    }
    Ok(())
}

fn shift_loop_delete(
    state: &mut RippleTimelineState,
    range: TickRange,
    counters: &mut OperationCounters,
) -> Result<(), RippleError> {
    let span = range.len();
    let next_loop = match state.loop_range {
        None => None,
        Some(lr) => {
            if lr.end <= range.start {
                Some(lr)
            } else if lr.start >= range.end {
                counters.loop_range_updated = true;
                Some(TickRange::new(lr.start - span, lr.end - span)?)
            } else if lr.start >= range.start && lr.end <= range.end {
                counters.loop_range_updated = true;
                None
            } else if lr.start < range.start && lr.end > range.end {
                counters.loop_range_updated = true;
                Some(TickRange::new(lr.start, lr.end - span)?)
            } else if lr.start < range.start {
                counters.loop_range_updated = true;
                Some(TickRange::new(lr.start, range.start)?)
            } else {
                counters.loop_range_updated = true;
                Some(TickRange::new(range.start, lr.end - span)?)
            }
        }
    };
    state.loop_range = next_loop;
    Ok(())
}

fn repair_overlaps_and_crossfades(
    state: &mut RippleTimelineState,
    affected_tracks: &BTreeSet<TrackId>,
    cfg: &CrossfadeRepairConfig,
    counters: &mut OperationCounters,
) -> Result<(), RippleError> {
    let stale_cf_ids: Vec<CrossfadeId> = state
        .crossfades
        .values()
        .filter(|cf| {
            affected_tracks.contains(&cf.track_id)
                || !state.clips.contains_key(&cf.left_clip)
                || !state.clips.contains_key(&cf.right_clip)
        })
        .map(|cf| cf.id)
        .collect();
    for cf_id in stale_cf_ids {
        state.crossfades.remove(&cf_id);
    }

    for &track_id in affected_tracks {
        let mut track_clips: Vec<ClipId> = state
            .clips
            .values()
            .filter(|c| c.track_id == track_id)
            .map(|c| c.id)
            .collect();
        track_clips.sort_by_key(|cid| {
            state
                .clips
                .get(cid)
                .map_or((0, 0, cid.0), |c| (c.start_tick, c.end_tick, c.id.0))
        });

        for idx in 0..track_clips.len() {
            let cid = track_clips[idx];
            if let Some(c) = state.clips.get(&cid) {
                if c.start_tick < MIN_VALID_TICK {
                    return Err(RippleError::NegativeTimestampOutOfBounds {
                        entity: format!("音频片段（编号 {}）", c.id.0),
                        tick: c.start_tick,
                    });
                }
                if c.end_tick <= c.start_tick {
                    return Err(RippleError::InvalidTickRange {
                        start: c.start_tick,
                        end: c.end_tick,
                    });
                }
            }
        }

        for pair_idx in 1..track_clips.len() {
            let left_id = track_clips[pair_idx - 1];
            let right_id = track_clips[pair_idx];
            let (left_start, left_end, right_start, right_end) =
                match (state.clips.get(&left_id), state.clips.get(&right_id)) {
                    (Some(l), Some(r)) => (l.start_tick, l.end_tick, r.start_tick, r.end_tick),
                    _ => continue,
                };

            let mut seam_tick: Option<Tick> = None;

            if left_end > right_start {
                let overlap = left_end - right_start;
                if !cfg.enabled || overlap > cfg.max_overlap_repair_ticks {
                    return Err(RippleError::OverlapExceedsRepairLimit {
                        track_id,
                        left_clip: left_id,
                        right_clip: right_id,
                        overlap_ticks: overlap,
                        limit_ticks: cfg.max_overlap_repair_ticks,
                    });
                }
                let seam = right_start + overlap / 2;
                if seam <= left_start || seam >= right_end {
                    return Err(RippleError::OverlapExceedsRepairLimit {
                        track_id,
                        left_clip: left_id,
                        right_clip: right_id,
                        overlap_ticks: overlap,
                        limit_ticks: cfg.max_overlap_repair_ticks,
                    });
                }
                if let Some(left_mut) = state.clips.get_mut(&left_id) {
                    left_mut.end_tick = seam;
                }
                if let Some(right_mut) = state.clips.get_mut(&right_id) {
                    right_mut.source_offset_ticks += seam - right_start;
                    right_mut.start_tick = seam;
                }
                counters.repaired_overlap_count += 1;
                seam_tick = Some(seam);
            } else if left_end == right_start && cfg.enabled && cfg.default_crossfade_ticks > 0 {
                seam_tick = Some(left_end);
            }

            if let Some(seam) = seam_tick
                && cfg.enabled
                && cfg.default_crossfade_ticks > 0
            {
                let (l_len, r_len) = match (state.clips.get(&left_id), state.clips.get(&right_id)) {
                    (Some(l), Some(r)) => (l.len(), r.len()),
                    _ => continue,
                };
                let half_desired = (cfg.default_crossfade_ticks / 2).max(1);
                let half_left = (l_len / 2).min(half_desired);
                let half_right = (r_len / 2).min(half_desired);
                let half = half_left.min(half_right);
                if half > 0 {
                    let cf_id = state.allocate_crossfade_id();
                    state.crossfades.insert(
                        cf_id,
                        CrossfadeZone {
                            id: cf_id,
                            track_id,
                            left_clip: left_id,
                            right_clip: right_id,
                            start_tick: seam - half,
                            end_tick: seam + half,
                            curve: cfg.curve,
                        },
                    );
                    counters.rebuilt_crossfade_count += 1;
                }
            }
        }
    }

    Ok(())
}

fn compute_undo_delta(
    before: &RippleTimelineState,
    after: &RippleTimelineState,
) -> RippleUndoDelta {
    let mut clip_deltas = Vec::new();
    for (&id, old_clip) in &before.clips {
        match after.clips.get(&id) {
            None => clip_deltas.push(ClipDelta::Removed(old_clip.clone())),
            Some(new_clip) if new_clip != old_clip => clip_deltas.push(ClipDelta::Updated {
                before: old_clip.clone(),
                after: new_clip.clone(),
            }),
            _ => {}
        }
    }
    for (&id, new_clip) in &after.clips {
        if !before.clips.contains_key(&id) {
            clip_deltas.push(ClipDelta::Added(new_clip.clone()));
        }
    }

    let mut envelope_deltas = Vec::new();
    for (&id, old_env) in &before.envelopes {
        if let Some(new_env) = after.envelopes.get(&id)
            && new_env.points != old_env.points
        {
            envelope_deltas.push(EnvelopeDelta {
                envelope_id: id,
                before_points: old_env.points.clone(),
                after_points: new_env.points.clone(),
            });
        }
    }

    let mut marker_deltas = Vec::new();
    for (&id, old_m) in &before.markers {
        match after.markers.get(&id) {
            None => marker_deltas.push(MarkerDelta::Removed(old_m.clone())),
            Some(new_m) if new_m != old_m => marker_deltas.push(MarkerDelta::Moved {
                before: old_m.clone(),
                after: new_m.clone(),
            }),
            _ => {}
        }
    }

    let mut region_deltas = Vec::new();
    for (&id, old_r) in &before.regions {
        match after.regions.get(&id) {
            None => region_deltas.push(RegionDelta::Removed(old_r.clone())),
            Some(new_r) if new_r != old_r => region_deltas.push(RegionDelta::Updated {
                before: old_r.clone(),
                after: new_r.clone(),
            }),
            _ => {}
        }
    }

    let mut tempo_anchor_deltas = Vec::new();
    for (&id, old_t) in &before.tempo_anchors {
        match after.tempo_anchors.get(&id) {
            None => tempo_anchor_deltas.push(TempoAnchorDelta::Removed(old_t.clone())),
            Some(new_t) if new_t != old_t => tempo_anchor_deltas.push(TempoAnchorDelta::Moved {
                before: old_t.clone(),
                after: new_t.clone(),
            }),
            _ => {}
        }
    }

    let mut crossfade_deltas = Vec::new();
    for (&id, old_cf) in &before.crossfades {
        match after.crossfades.get(&id) {
            None => crossfade_deltas.push(CrossfadeDelta::Removed(old_cf.clone())),
            Some(new_cf) if new_cf != old_cf => crossfade_deltas.push(CrossfadeDelta::Updated {
                before: old_cf.clone(),
                after: new_cf.clone(),
            }),
            _ => {}
        }
    }
    for (&id, new_cf) in &after.crossfades {
        if !before.crossfades.contains_key(&id) {
            crossfade_deltas.push(CrossfadeDelta::Added(new_cf.clone()));
        }
    }

    RippleUndoDelta {
        clip_deltas,
        envelope_deltas,
        marker_deltas,
        region_deltas,
        tempo_anchor_deltas,
        loop_range_before: before.loop_range,
        loop_range_after: after.loop_range,
        crossfade_deltas,
        next_clip_id_before: before.next_clip_id,
        next_clip_id_after: after.next_clip_id,
        next_crossfade_id_before: before.next_crossfade_id,
        next_crossfade_id_after: after.next_crossfade_id,
    }
}

#[cfg(test)]
mod tests;
