use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TrackId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ClipId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MarkerId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TempoPointId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MeterPointId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AutomationPointId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct GroupId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimeRange {
    pub start_tick: u64,
    pub end_tick: u64,
}

impl TimeRange {
    pub fn new(start_tick: u64, end_tick: u64) -> Result<Self, ShiftError> {
        if end_tick <= start_tick {
            return Err(ShiftError::InvalidRange {
                start_tick,
                end_tick,
            });
        }
        Ok(Self {
            start_tick,
            end_tick,
        })
    }

    pub fn len_ticks(self) -> Result<u64, ShiftError> {
        self.end_tick
            .checked_sub(self.start_tick)
            .ok_or(ShiftError::InvalidRange {
                start_tick: self.start_tick,
                end_tick: self.end_tick,
            })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimeEditOperation {
    InsertTime { range: TimeRange },
    RemoveTime { range: TimeRange },
}

impl TimeEditOperation {
    pub fn range(self) -> TimeRange {
        match self {
            Self::InsertTime { range } | Self::RemoveTime { range } => range,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TrackProtection {
    #[default]
    Unlocked,
    Locked,
    Frozen,
}

impl TrackProtection {
    pub fn is_protected(self) -> bool {
        !matches!(self, Self::Unlocked)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum TrackScope {
    #[default]
    AllUnlockedTracks,
    SelectedTracks(BTreeSet<TrackId>),
    EditGroup(GroupId),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SplitPolicy {
    #[default]
    SplitAcrossBoundary,
    KeepIntactShiftIfAfterStart,
    RejectStraddlingClip,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GlobalRulerPolicy {
    pub shift_markers: bool,
    pub shift_tempo_points: bool,
    pub shift_meter_points: bool,
    pub shift_automation: bool,
    pub protect_bar_one_tempo_meter: bool,
}

impl Default for GlobalRulerPolicy {
    fn default() -> Self {
        Self {
            shift_markers: true,
            shift_tempo_points: true,
            shift_meter_points: true,
            shift_automation: true,
            protect_bar_one_tempo_meter: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShiftConfig {
    pub scope: TrackScope,
    pub split_policy: SplitPolicy,
    pub ruler_policy: GlobalRulerPolicy,
    pub max_tick: u64,
    pub allow_partial_locked_exemption: bool,
}

impl Default for ShiftConfig {
    fn default() -> Self {
        Self {
            scope: TrackScope::AllUnlockedTracks,
            split_policy: SplitPolicy::SplitAcrossBoundary,
            ruler_policy: GlobalRulerPolicy::default(),
            max_tick: 100_000_000,
            allow_partial_locked_exemption: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackState {
    pub id: TrackId,
    pub label: String,
    pub protection: TrackProtection,
    pub group_id: Option<GroupId>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClipRecord {
    pub id: ClipId,
    pub track_id: TrackId,
    pub start_tick: u64,
    pub end_tick: u64,
    pub source_offset_ticks: u64,
    pub label: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MarkerRecord {
    pub id: MarkerId,
    pub tick: u64,
    pub label: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TempoPointRecord {
    pub id: TempoPointId,
    pub tick: u64,
    pub bpm_milli: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MeterPointRecord {
    pub id: MeterPointId,
    pub tick: u64,
    pub numerator: u8,
    pub denominator: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AutomationPointRecord {
    pub id: AutomationPointId,
    pub track_id: TrackId,
    pub lane_key: String,
    pub tick: u64,
    pub value_milli: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimelineState {
    pub revision: u64,
    pub next_clip_id: u64,
    pub tracks: BTreeMap<TrackId, TrackState>,
    pub clips: BTreeMap<ClipId, ClipRecord>,
    pub markers: BTreeMap<MarkerId, MarkerRecord>,
    pub tempo_points: BTreeMap<TempoPointId, TempoPointRecord>,
    pub meter_points: BTreeMap<MeterPointId, MeterPointRecord>,
    pub automation_points: BTreeMap<AutomationPointId, AutomationPointRecord>,
}

impl Default for TimelineState {
    fn default() -> Self {
        Self {
            revision: 0,
            next_clip_id: 1,
            tracks: BTreeMap::new(),
            clips: BTreeMap::new(),
            markers: BTreeMap::new(),
            tempo_points: BTreeMap::new(),
            meter_points: BTreeMap::new(),
            automation_points: BTreeMap::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShiftImpactReport {
    pub operation: TimeEditOperation,
    pub delta_ticks: u64,
    pub affected_tracks: BTreeSet<TrackId>,
    pub exempted_locked_tracks: BTreeSet<TrackId>,
    pub shifted_clips: usize,
    pub split_clips: usize,
    pub removed_clips: usize,
    pub shifted_automation_points: usize,
    pub removed_automation_points: usize,
    pub shifted_markers: usize,
    pub removed_markers: usize,
    pub shifted_tempo_points: usize,
    pub removed_tempo_points: usize,
    pub shifted_meter_points: usize,
    pub removed_meter_points: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ShiftError {
    InvalidRange { start_tick: u64, end_tick: u64 },
    TickOverflow,
    TickUnderflow,
    MaxTickExceeded { tick: u64, max_tick: u64 },
    TrackNotFound(TrackId),
    ProtectedTrackConflict(TrackId),
    StraddlingClipRejected(ClipId),
    InvalidClipBounds(ClipId),
    DuplicateClipId(ClipId),
    RevisionConflict { expected: u64, actual: u64 },
    UndoStackEmpty,
    RedoStackEmpty,
    NoUnlockedTracksInScope,
}

impl fmt::Display for ShiftError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidRange {
                start_tick,
                end_tick,
            } => write!(
                f,
                "时间区间无效：结束刻度 {end_tick} 必须大于起始刻度 {start_tick}"
            ),
            Self::TickOverflow => write!(f, "时间刻度发生正向溢出"),
            Self::TickUnderflow => write!(f, "时间刻度发生负向溢出"),
            Self::MaxTickExceeded { tick, max_tick } => {
                write!(f, "时间刻度 {tick} 超出时间轴上限 {max_tick}")
            }
            Self::TrackNotFound(track_id) => write!(f, "找不到目标轨道：{}", track_id.0),
            Self::ProtectedTrackConflict(track_id) => {
                write!(f, "目标轨道 {} 已锁定或冻结，无法执行时间移位", track_id.0)
            }
            Self::StraddlingClipRejected(clip_id) => {
                write!(f, "片段 {} 跨越时间操作边界，当前策略禁止切分", clip_id.0)
            }
            Self::InvalidClipBounds(clip_id) => {
                write!(f, "片段 {} 的起止刻度无效", clip_id.0)
            }
            Self::DuplicateClipId(clip_id) => {
                write!(f, "新分配的片段编号 {} 已存在冲突", clip_id.0)
            }
            Self::RevisionConflict { expected, actual } => {
                write!(f, "时间轴修订号冲突：期望 {expected}，实际 {actual}")
            }
            Self::UndoStackEmpty => write!(f, "撤销栈为空，没有可撤销的时间移位事务"),
            Self::RedoStackEmpty => write!(f, "重做栈为空，没有可重做的时间移位事务"),
            Self::NoUnlockedTracksInScope => {
                write!(f, "当前作用域内没有可编辑的未锁定轨道")
            }
        }
    }
}

impl Error for ShiftError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShiftTransaction {
    pub label: String,
    pub base_revision: u64,
    pub next_revision: u64,
    pub before: TimelineState,
    pub after: TimelineState,
    pub report: ShiftImpactReport,
}

#[derive(Debug, Clone)]
pub struct ShiftSession {
    state: TimelineState,
    undo_stack: Vec<ShiftTransaction>,
    redo_stack: Vec<ShiftTransaction>,
    max_undo_depth: usize,
}

impl ShiftSession {
    pub fn new(state: TimelineState, max_undo_depth: usize) -> Self {
        Self {
            state,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            max_undo_depth,
        }
    }

    pub fn state(&self) -> &TimelineState {
        &self.state
    }

    pub fn undo_len(&self) -> usize {
        self.undo_stack.len()
    }

    pub fn redo_len(&self) -> usize {
        self.redo_stack.len()
    }

    pub fn preview(
        &self,
        op: TimeEditOperation,
        config: &ShiftConfig,
    ) -> Result<ShiftImpactReport, ShiftError> {
        preview_time_shift(&self.state, op, config)
    }

    pub fn apply(
        &mut self,
        label: String,
        expected_revision: u64,
        op: TimeEditOperation,
        config: &ShiftConfig,
    ) -> Result<ShiftImpactReport, ShiftError> {
        if self.state.revision != expected_revision {
            return Err(ShiftError::RevisionConflict {
                expected: expected_revision,
                actual: self.state.revision,
            });
        }
        let (after, report) = apply_time_shift(&self.state, op, config)?;
        let tx = ShiftTransaction {
            label,
            base_revision: self.state.revision,
            next_revision: after.revision,
            before: self.state.clone(),
            after: after.clone(),
            report: report.clone(),
        };
        self.state = after;
        self.undo_stack.push(tx);
        if self.max_undo_depth > 0 && self.undo_stack.len() > self.max_undo_depth {
            let overflow = self.undo_stack.len() - self.max_undo_depth;
            self.undo_stack.drain(0..overflow);
        }
        self.redo_stack.clear();
        Ok(report)
    }

    pub fn undo(&mut self) -> Result<ShiftImpactReport, ShiftError> {
        let tx = self.undo_stack.pop().ok_or(ShiftError::UndoStackEmpty)?;
        self.state = tx.before.clone();
        let report = tx.report.clone();
        self.redo_stack.push(tx);
        Ok(report)
    }

    pub fn redo(&mut self) -> Result<ShiftImpactReport, ShiftError> {
        let tx = self.redo_stack.pop().ok_or(ShiftError::RedoStackEmpty)?;
        self.state = tx.after.clone();
        let report = tx.report.clone();
        self.undo_stack.push(tx);
        Ok(report)
    }
}

pub fn validate_timeline_invariants(state: &TimelineState) -> Result<(), ShiftError> {
    for clip in state.clips.values() {
        if !state.tracks.contains_key(&clip.track_id) {
            return Err(ShiftError::TrackNotFound(clip.track_id));
        }
        if clip.end_tick <= clip.start_tick {
            return Err(ShiftError::InvalidClipBounds(clip.id));
        }
    }
    for point in state.automation_points.values() {
        if !state.tracks.contains_key(&point.track_id) {
            return Err(ShiftError::TrackNotFound(point.track_id));
        }
    }
    Ok(())
}

pub fn preview_time_shift(
    state: &TimelineState,
    op: TimeEditOperation,
    config: &ShiftConfig,
) -> Result<ShiftImpactReport, ShiftError> {
    let (_, report) = apply_time_shift(state, op, config)?;
    Ok(report)
}

pub fn apply_time_shift(
    state: &TimelineState,
    op: TimeEditOperation,
    config: &ShiftConfig,
) -> Result<(TimelineState, ShiftImpactReport), ShiftError> {
    validate_timeline_invariants(state)?;
    let range = op.range();
    let delta = range.len_ticks()?;
    if delta == 0 {
        return Err(ShiftError::InvalidRange {
            start_tick: range.start_tick,
            end_tick: range.end_tick,
        });
    }

    let (affected_tracks, exempted_locked_tracks) = resolve_scope(state, config)?;

    let mut next_state = state.clone();
    let mut report = ShiftImpactReport {
        operation: op,
        delta_ticks: delta,
        affected_tracks: affected_tracks.clone(),
        exempted_locked_tracks,
        shifted_clips: 0,
        split_clips: 0,
        removed_clips: 0,
        shifted_automation_points: 0,
        removed_automation_points: 0,
        shifted_markers: 0,
        removed_markers: 0,
        shifted_tempo_points: 0,
        removed_tempo_points: 0,
        shifted_meter_points: 0,
        removed_meter_points: 0,
    };

    match op {
        TimeEditOperation::InsertTime { range } => {
            apply_insert_clips(
                state,
                &mut next_state,
                &affected_tracks,
                range.start_tick,
                delta,
                config,
                &mut report,
            )?;
            if config.ruler_policy.shift_automation {
                apply_insert_automation(
                    &mut next_state,
                    &affected_tracks,
                    range.start_tick,
                    delta,
                    config.max_tick,
                    &mut report,
                )?;
            }
            if config.ruler_policy.shift_markers {
                for marker in next_state.markers.values_mut() {
                    if marker.tick >= range.start_tick {
                        marker.tick = checked_shift_right(marker.tick, delta, config.max_tick)?;
                        report.shifted_markers += 1;
                    }
                }
            }
            if config.ruler_policy.shift_tempo_points {
                for point in next_state.tempo_points.values_mut() {
                    if config.ruler_policy.protect_bar_one_tempo_meter && point.tick == 0 {
                        continue;
                    }
                    if point.tick >= range.start_tick {
                        point.tick = checked_shift_right(point.tick, delta, config.max_tick)?;
                        report.shifted_tempo_points += 1;
                    }
                }
            }
            if config.ruler_policy.shift_meter_points {
                for point in next_state.meter_points.values_mut() {
                    if config.ruler_policy.protect_bar_one_tempo_meter && point.tick == 0 {
                        continue;
                    }
                    if point.tick >= range.start_tick {
                        point.tick = checked_shift_right(point.tick, delta, config.max_tick)?;
                        report.shifted_meter_points += 1;
                    }
                }
            }
        }
        TimeEditOperation::RemoveTime { range } => {
            apply_remove_clips(
                state,
                &mut next_state,
                &affected_tracks,
                range,
                delta,
                config,
                &mut report,
            )?;
            if config.ruler_policy.shift_automation {
                apply_remove_automation(
                    &mut next_state,
                    &affected_tracks,
                    range,
                    delta,
                    &mut report,
                )?;
            }
            if config.ruler_policy.shift_markers {
                let mut next_markers = BTreeMap::new();
                for (id, mut marker) in next_state.markers {
                    if marker.tick < range.start_tick {
                        next_markers.insert(id, marker);
                    } else if marker.tick >= range.end_tick {
                        marker.tick = checked_shift_left(marker.tick, delta)?;
                        report.shifted_markers += 1;
                        next_markers.insert(id, marker);
                    } else {
                        report.removed_markers += 1;
                    }
                }
                next_state.markers = next_markers;
            }
            if config.ruler_policy.shift_tempo_points {
                let mut next_tempo = BTreeMap::new();
                for (id, mut point) in next_state.tempo_points {
                    if config.ruler_policy.protect_bar_one_tempo_meter && point.tick == 0 {
                        next_tempo.insert(id, point);
                    } else if point.tick < range.start_tick {
                        next_tempo.insert(id, point);
                    } else if point.tick >= range.end_tick {
                        point.tick = checked_shift_left(point.tick, delta)?;
                        report.shifted_tempo_points += 1;
                        next_tempo.insert(id, point);
                    } else {
                        report.removed_tempo_points += 1;
                    }
                }
                next_state.tempo_points = next_tempo;
            }
            if config.ruler_policy.shift_meter_points {
                let mut next_meter = BTreeMap::new();
                for (id, mut point) in next_state.meter_points {
                    if config.ruler_policy.protect_bar_one_tempo_meter && point.tick == 0 {
                        next_meter.insert(id, point);
                    } else if point.tick < range.start_tick {
                        next_meter.insert(id, point);
                    } else if point.tick >= range.end_tick {
                        point.tick = checked_shift_left(point.tick, delta)?;
                        report.shifted_meter_points += 1;
                        next_meter.insert(id, point);
                    } else {
                        report.removed_meter_points += 1;
                    }
                }
                next_state.meter_points = next_meter;
            }
        }
    }

    next_state.revision = state
        .revision
        .checked_add(1)
        .ok_or(ShiftError::TickOverflow)?;
    validate_timeline_invariants(&next_state)?;
    Ok((next_state, report))
}

fn resolve_scope(
    state: &TimelineState,
    config: &ShiftConfig,
) -> Result<(BTreeSet<TrackId>, BTreeSet<TrackId>), ShiftError> {
    let mut candidates = BTreeSet::new();
    match &config.scope {
        TrackScope::AllUnlockedTracks => {
            for track_id in state.tracks.keys() {
                candidates.insert(*track_id);
            }
        }
        TrackScope::SelectedTracks(selected) => {
            for track_id in selected {
                if !state.tracks.contains_key(track_id) {
                    return Err(ShiftError::TrackNotFound(*track_id));
                }
                candidates.insert(*track_id);
            }
        }
        TrackScope::EditGroup(group_id) => {
            for (track_id, track) in &state.tracks {
                if track.group_id == Some(*group_id) {
                    candidates.insert(*track_id);
                }
            }
        }
    }

    let mut affected = BTreeSet::new();
    let mut exempted = BTreeSet::new();
    for track_id in candidates {
        if let Some(track) = state.tracks.get(&track_id) {
            if track.protection.is_protected() {
                if !config.allow_partial_locked_exemption {
                    return Err(ShiftError::ProtectedTrackConflict(track_id));
                }
                exempted.insert(track_id);
            } else {
                affected.insert(track_id);
            }
        }
    }

    if affected.is_empty() {
        return Err(ShiftError::NoUnlockedTracksInScope);
    }

    Ok((affected, exempted))
}

fn checked_shift_right(tick: u64, delta: u64, max_tick: u64) -> Result<u64, ShiftError> {
    let next = tick.checked_add(delta).ok_or(ShiftError::TickOverflow)?;
    if next > max_tick {
        return Err(ShiftError::MaxTickExceeded {
            tick: next,
            max_tick,
        });
    }
    Ok(next)
}

fn checked_shift_left(tick: u64, delta: u64) -> Result<u64, ShiftError> {
    tick.checked_sub(delta).ok_or(ShiftError::TickUnderflow)
}

fn allocate_clip_id(next_state: &mut TimelineState) -> Result<ClipId, ShiftError> {
    let raw = next_state.next_clip_id;
    let id = ClipId(raw);
    if next_state.clips.contains_key(&id) {
        return Err(ShiftError::DuplicateClipId(id));
    }
    next_state.next_clip_id = raw.checked_add(1).ok_or(ShiftError::TickOverflow)?;
    Ok(id)
}

fn apply_insert_clips(
    source: &TimelineState,
    next_state: &mut TimelineState,
    affected_tracks: &BTreeSet<TrackId>,
    anchor: u64,
    delta: u64,
    config: &ShiftConfig,
    report: &mut ShiftImpactReport,
) -> Result<(), ShiftError> {
    let mut new_clips = BTreeMap::new();
    let mut pending_right_halves = Vec::new();

    for (id, clip) in &source.clips {
        if !affected_tracks.contains(&clip.track_id) {
            new_clips.insert(*id, clip.clone());
            continue;
        }
        if clip.end_tick <= anchor {
            new_clips.insert(*id, clip.clone());
        } else if clip.start_tick >= anchor {
            let mut moved = clip.clone();
            moved.start_tick = checked_shift_right(clip.start_tick, delta, config.max_tick)?;
            moved.end_tick = checked_shift_right(clip.end_tick, delta, config.max_tick)?;
            report.shifted_clips += 1;
            new_clips.insert(*id, moved);
        } else {
            match config.split_policy {
                SplitPolicy::SplitAcrossBoundary => {
                    let mut left = clip.clone();
                    left.end_tick = anchor;
                    let left_len = anchor
                        .checked_sub(clip.start_tick)
                        .ok_or(ShiftError::TickUnderflow)?;
                    let right_offset = clip
                        .source_offset_ticks
                        .checked_add(left_len)
                        .ok_or(ShiftError::TickOverflow)?;
                    let right_start = checked_shift_right(anchor, delta, config.max_tick)?;
                    let right_end = checked_shift_right(clip.end_tick, delta, config.max_tick)?;
                    new_clips.insert(*id, left);
                    pending_right_halves.push(ClipRecord {
                        id: ClipId(0),
                        track_id: clip.track_id,
                        start_tick: right_start,
                        end_tick: right_end,
                        source_offset_ticks: right_offset,
                        label: clip.label.clone(),
                    });
                    report.split_clips += 1;
                    report.shifted_clips += 1;
                }
                SplitPolicy::KeepIntactShiftIfAfterStart => {
                    new_clips.insert(*id, clip.clone());
                }
                SplitPolicy::RejectStraddlingClip => {
                    return Err(ShiftError::StraddlingClipRejected(*id));
                }
            }
        }
    }

    next_state.clips = new_clips;
    for mut right in pending_right_halves {
        let right_id = allocate_clip_id(next_state)?;
        right.id = right_id;
        next_state.clips.insert(right_id, right);
    }

    Ok(())
}

fn apply_remove_clips(
    source: &TimelineState,
    next_state: &mut TimelineState,
    affected_tracks: &BTreeSet<TrackId>,
    range: TimeRange,
    delta: u64,
    config: &ShiftConfig,
    report: &mut ShiftImpactReport,
) -> Result<(), ShiftError> {
    let mut new_clips = BTreeMap::new();
    let mut pending_right_halves = Vec::new();

    for (id, clip) in &source.clips {
        if !affected_tracks.contains(&clip.track_id) {
            new_clips.insert(*id, clip.clone());
            continue;
        }
        if clip.end_tick <= range.start_tick {
            new_clips.insert(*id, clip.clone());
        } else if clip.start_tick >= range.end_tick {
            let mut moved = clip.clone();
            moved.start_tick = checked_shift_left(clip.start_tick, delta)?;
            moved.end_tick = checked_shift_left(clip.end_tick, delta)?;
            report.shifted_clips += 1;
            new_clips.insert(*id, moved);
        } else if clip.start_tick >= range.start_tick && clip.end_tick <= range.end_tick {
            report.removed_clips += 1;
        } else if clip.start_tick < range.start_tick && clip.end_tick > range.end_tick {
            match config.split_policy {
                SplitPolicy::SplitAcrossBoundary => {
                    let mut left = clip.clone();
                    left.end_tick = range.start_tick;
                    let skipped = range
                        .end_tick
                        .checked_sub(clip.start_tick)
                        .ok_or(ShiftError::TickUnderflow)?;
                    let right_offset = clip
                        .source_offset_ticks
                        .checked_add(skipped)
                        .ok_or(ShiftError::TickOverflow)?;
                    let right_end = checked_shift_left(clip.end_tick, delta)?;
                    new_clips.insert(*id, left);
                    pending_right_halves.push(ClipRecord {
                        id: ClipId(0),
                        track_id: clip.track_id,
                        start_tick: range.start_tick,
                        end_tick: right_end,
                        source_offset_ticks: right_offset,
                        label: clip.label.clone(),
                    });
                    report.split_clips += 1;
                    report.shifted_clips += 1;
                }
                SplitPolicy::KeepIntactShiftIfAfterStart => {
                    new_clips.insert(*id, clip.clone());
                }
                SplitPolicy::RejectStraddlingClip => {
                    return Err(ShiftError::StraddlingClipRejected(*id));
                }
            }
        } else if clip.start_tick < range.start_tick {
            match config.split_policy {
                SplitPolicy::SplitAcrossBoundary => {
                    let mut trimmed = clip.clone();
                    trimmed.end_tick = range.start_tick;
                    report.split_clips += 1;
                    new_clips.insert(*id, trimmed);
                }
                SplitPolicy::KeepIntactShiftIfAfterStart => {
                    new_clips.insert(*id, clip.clone());
                }
                SplitPolicy::RejectStraddlingClip => {
                    return Err(ShiftError::StraddlingClipRejected(*id));
                }
            }
        } else {
            match config.split_policy {
                SplitPolicy::SplitAcrossBoundary => {
                    let mut trimmed = clip.clone();
                    let advance = range
                        .end_tick
                        .checked_sub(clip.start_tick)
                        .ok_or(ShiftError::TickUnderflow)?;
                    trimmed.source_offset_ticks = clip
                        .source_offset_ticks
                        .checked_add(advance)
                        .ok_or(ShiftError::TickOverflow)?;
                    trimmed.start_tick = range.start_tick;
                    trimmed.end_tick = checked_shift_left(clip.end_tick, delta)?;
                    report.split_clips += 1;
                    report.shifted_clips += 1;
                    new_clips.insert(*id, trimmed);
                }
                SplitPolicy::KeepIntactShiftIfAfterStart => {
                    new_clips.insert(*id, clip.clone());
                }
                SplitPolicy::RejectStraddlingClip => {
                    return Err(ShiftError::StraddlingClipRejected(*id));
                }
            }
        }
    }

    next_state.clips = new_clips;
    for mut right in pending_right_halves {
        let right_id = allocate_clip_id(next_state)?;
        right.id = right_id;
        next_state.clips.insert(right_id, right);
    }

    Ok(())
}

fn apply_insert_automation(
    next_state: &mut TimelineState,
    affected_tracks: &BTreeSet<TrackId>,
    anchor: u64,
    delta: u64,
    max_tick: u64,
    report: &mut ShiftImpactReport,
) -> Result<(), ShiftError> {
    for point in next_state.automation_points.values_mut() {
        if affected_tracks.contains(&point.track_id) && point.tick >= anchor {
            point.tick = checked_shift_right(point.tick, delta, max_tick)?;
            report.shifted_automation_points += 1;
        }
    }
    Ok(())
}

fn apply_remove_automation(
    next_state: &mut TimelineState,
    affected_tracks: &BTreeSet<TrackId>,
    range: TimeRange,
    delta: u64,
    report: &mut ShiftImpactReport,
) -> Result<(), ShiftError> {
    let mut kept = BTreeMap::new();
    for (id, mut point) in next_state.automation_points.clone() {
        if !affected_tracks.contains(&point.track_id) {
            kept.insert(id, point);
            continue;
        }
        if point.tick < range.start_tick {
            kept.insert(id, point);
        } else if point.tick >= range.end_tick {
            point.tick = checked_shift_left(point.tick, delta)?;
            report.shifted_automation_points += 1;
            kept.insert(id, point);
        } else {
            report.removed_automation_points += 1;
        }
    }
    next_state.automation_points = kept;
    Ok(())
}

#[cfg(test)]
mod tests;
