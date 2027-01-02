use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const DEFAULT_CROSSFADE_MS: u32 = 10;
const MIN_CROSSFADE_MS: u32 = 2;
const MAX_CROSSFADE_MS: u32 = 50;
const DEFAULT_MAX_LANES: usize = 64;
const DEFAULT_MAX_SEGMENTS_PER_LANE: usize = 1024;
const DEFAULT_MAX_HISTORY_DEPTH: usize = 128;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PlaylistTrackId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TakeLaneId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SegmentId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SilenceZoneId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CompGroupId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SilencePolicy {
    StrictIsolate,
    #[default]
    SkipAndBridge,
    MuteActiveOutput,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SeamFadeCurve {
    #[default]
    EqualPower,
    Linear,
    SCurve,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum IsolationKind {
    #[default]
    BreathNoiseGate,
    ManualMuteMask,
    BleedSuppression,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SwipeLaneError {
    TrackProtected(PlaylistTrackId),
    LaneNotFound(TakeLaneId),
    DuplicateLane(TakeLaneId),
    SegmentNotFound(SegmentId),
    InvalidRange {
        start_tick: u64,
        end_tick: u64,
    },
    SplitOutOfBounds {
        split_tick: u64,
        start_tick: u64,
        end_tick: u64,
    },
    SilenceZoneNotFound(SilenceZoneId),
    OverlappingSilenceZone(SilenceZoneId),
    SwipeTargetsSilenceZone(SilenceZoneId),
    CrossfadeOutOfRange {
        duration_ms: u32,
    },
    NothingToUndo,
    NothingToRedo,
    LaneLimitExceeded {
        max_lanes: usize,
    },
    SegmentLimitExceeded {
        max_segments: usize,
    },
    ActiveCompOverlap {
        left_segment: SegmentId,
        right_segment: SegmentId,
    },
    ActiveCompHitsIsolation {
        segment_id: SegmentId,
        zone_id: SilenceZoneId,
    },
}

impl fmt::Display for SwipeLaneError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TrackProtected(id) => {
                write!(f, "目标轨道 {} 已锁定或已冻结，无法执行刷选拼轨", id.0)
            }
            Self::LaneNotFound(id) => write!(f, "找不到指定的录音遍泳道 {}", id.0),
            Self::DuplicateLane(id) => write!(f, "录音遍泳道 {} 已存在", id.0),
            Self::SegmentNotFound(id) => write!(f, "找不到指定的片段 {}", id.0),
            Self::InvalidRange {
                start_tick,
                end_tick,
            } => write!(
                f,
                "时间区间无效：起始时刻 {start_tick} 必须小于结束时刻 {end_tick}"
            ),
            Self::SplitOutOfBounds {
                split_tick,
                start_tick,
                end_tick,
            } => write!(
                f,
                "切割点 {split_tick} 不在片段有效区间 [{start_tick}, {end_tick}) 内部"
            ),
            Self::SilenceZoneNotFound(id) => write!(f, "找不到指定的静音隔离区 {}", id.0),
            Self::OverlappingSilenceZone(id) => {
                write!(f, "静音隔离区与已有隔离区 {} 发生重叠", id.0)
            }
            Self::SwipeTargetsSilenceZone(id) => {
                write!(f, "刷选范围命中静音隔离区 {}，已被隔离保护", id.0)
            }
            Self::CrossfadeOutOfRange { duration_ms } => write!(
                f,
                "交叉淡化时长 {duration_ms} 毫秒超出允许范围（{MIN_CROSSFADE_MS} 至 {MAX_CROSSFADE_MS} 毫秒）"
            ),
            Self::NothingToUndo => write!(f, "操作历史为空，无可撤销记录"),
            Self::NothingToRedo => write!(f, "重做栈为空，无可重做记录"),
            Self::LaneLimitExceeded { max_lanes } => {
                write!(f, "单轨道录音遍泳道数量已达上限 {max_lanes}")
            }
            Self::SegmentLimitExceeded { max_segments } => {
                write!(f, "单泳道片段数量已达上限 {max_segments}")
            }
            Self::ActiveCompOverlap {
                left_segment,
                right_segment,
            } => write!(
                f,
                "激活拼轨片段 {} 与 {} 发生时间重叠",
                left_segment.0, right_segment.0
            ),
            Self::ActiveCompHitsIsolation {
                segment_id,
                zone_id,
            } => write!(
                f,
                "激活拼轨片段 {} 侵入了硬隔离静音区 {}",
                segment_id.0, zone_id.0
            ),
        }
    }
}

impl std::error::Error for SwipeLaneError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct TickRange {
    pub start_tick: u64,
    pub end_tick: u64,
}

impl TickRange {
    pub fn new(start_tick: u64, end_tick: u64) -> Result<Self, SwipeLaneError> {
        if start_tick >= end_tick {
            return Err(SwipeLaneError::InvalidRange {
                start_tick,
                end_tick,
            });
        }
        Ok(Self {
            start_tick,
            end_tick,
        })
    }

    pub fn len(&self) -> u64 {
        self.end_tick.saturating_sub(self.start_tick)
    }

    pub fn is_empty(&self) -> bool {
        self.start_tick >= self.end_tick
    }

    pub fn overlaps(&self, other: Self) -> bool {
        self.start_tick < other.end_tick && other.start_tick < self.end_tick
    }

    pub fn intersection(&self, other: Self) -> Option<Self> {
        let start = self.start_tick.max(other.start_tick);
        let end = self.end_tick.min(other.end_tick);
        if start < end {
            Some(Self {
                start_tick: start,
                end_tick: end,
            })
        } else {
            None
        }
    }

    pub fn subtract(&self, cut: Self) -> Vec<Self> {
        if !self.overlaps(cut) {
            return vec![*self];
        }
        let mut remaining = Vec::new();
        if self.start_tick < cut.start_tick {
            remaining.push(Self {
                start_tick: self.start_tick,
                end_tick: cut.start_tick,
            });
        }
        if cut.end_tick < self.end_tick {
            remaining.push(Self {
                start_tick: cut.end_tick,
                end_tick: self.end_tick,
            });
        }
        remaining
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TakeSegment {
    pub segment_id: SegmentId,
    pub lane_id: TakeLaneId,
    pub start_tick: u64,
    pub end_tick: u64,
    pub source_offset_frames: u64,
    pub selected: bool,
    pub muted: bool,
    pub fade_in_ms: u32,
    pub fade_out_ms: u32,
}

impl TakeSegment {
    pub fn range(&self) -> TickRange {
        TickRange {
            start_tick: self.start_tick,
            end_tick: self.end_tick,
        }
    }

    pub fn is_active_output(&self) -> bool {
        self.selected && !self.muted
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SilenceIsolationZone {
    pub zone_id: SilenceZoneId,
    pub lane_id: TakeLaneId,
    pub start_tick: u64,
    pub end_tick: u64,
    pub kind: IsolationKind,
    pub hard_isolated: bool,
}

impl SilenceIsolationZone {
    pub fn range(&self) -> TickRange {
        TickRange {
            start_tick: self.start_tick,
            end_tick: self.end_tick,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SeamTransition {
    pub left_segment_id: SegmentId,
    pub right_segment_id: SegmentId,
    pub boundary_tick: u64,
    pub duration_ms: u32,
    pub curve: SeamFadeCurve,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TakeLane {
    pub lane_id: TakeLaneId,
    pub label_zh: String,
    pub muted: bool,
    pub segments: BTreeMap<SegmentId, TakeSegment>,
    pub silence_zones: BTreeMap<SilenceZoneId, SilenceIsolationZone>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SwipeOperationReceipt {
    pub split_count: usize,
    pub selected_segment_ids: BTreeSet<SegmentId>,
    pub isolated_skipped_ranges: Vec<TickRange>,
    pub active_seams: Vec<SeamTransition>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompTrackSnapshot {
    pub revision: u64,
    pub lanes: BTreeMap<TakeLaneId, TakeLane>,
    pub next_segment_id: u64,
    pub next_zone_id: u64,
    pub seams: Vec<SeamTransition>,
}

#[derive(Debug, Clone)]
pub struct PlaylistCompSwipeEngine {
    track_id: PlaylistTrackId,
    group_id: Option<CompGroupId>,
    protected: bool,
    silence_policy: SilencePolicy,
    default_fade_ms: u32,
    default_curve: SeamFadeCurve,
    max_lanes: usize,
    max_segments_per_lane: usize,
    max_history_depth: usize,
    revision: u64,
    next_segment_id: u64,
    next_zone_id: u64,
    lanes: BTreeMap<TakeLaneId, TakeLane>,
    seams: Vec<SeamTransition>,
    undo_stack: Vec<CompTrackSnapshot>,
    redo_stack: Vec<CompTrackSnapshot>,
}

impl PlaylistCompSwipeEngine {
    pub fn new(track_id: PlaylistTrackId, silence_policy: SilencePolicy) -> Self {
        Self {
            track_id,
            group_id: None,
            protected: false,
            silence_policy,
            default_fade_ms: DEFAULT_CROSSFADE_MS,
            default_curve: SeamFadeCurve::EqualPower,
            max_lanes: DEFAULT_MAX_LANES,
            max_segments_per_lane: DEFAULT_MAX_SEGMENTS_PER_LANE,
            max_history_depth: DEFAULT_MAX_HISTORY_DEPTH,
            revision: 0,
            next_segment_id: 1,
            next_zone_id: 1,
            lanes: BTreeMap::new(),
            seams: Vec::new(),
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
        }
    }

    pub fn track_id(&self) -> PlaylistTrackId {
        self.track_id
    }

    pub fn group_id(&self) -> Option<CompGroupId> {
        self.group_id
    }

    pub fn set_group_id(&mut self, group_id: Option<CompGroupId>) {
        self.group_id = group_id;
    }

    pub fn is_protected(&self) -> bool {
        self.protected
    }

    pub fn set_protected(&mut self, protected: bool) {
        self.protected = protected;
    }

    pub fn silence_policy(&self) -> SilencePolicy {
        self.silence_policy
    }

    pub fn set_silence_policy(&mut self, silence_policy: SilencePolicy) {
        self.silence_policy = silence_policy;
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn seams(&self) -> &[SeamTransition] {
        &self.seams
    }

    pub fn lane(&self, lane_id: TakeLaneId) -> Option<&TakeLane> {
        self.lanes.get(&lane_id)
    }

    pub fn set_default_crossfade(
        &mut self,
        duration_ms: u32,
        curve: SeamFadeCurve,
    ) -> Result<(), SwipeLaneError> {
        if !(MIN_CROSSFADE_MS..=MAX_CROSSFADE_MS).contains(&duration_ms) {
            return Err(SwipeLaneError::CrossfadeOutOfRange { duration_ms });
        }
        self.default_fade_ms = duration_ms;
        self.default_curve = curve;
        self.recompute_seams();
        Ok(())
    }

    pub fn add_lane(
        &mut self,
        lane_id: TakeLaneId,
        label_zh: String,
    ) -> Result<(), SwipeLaneError> {
        self.ensure_writable()?;
        if self.lanes.contains_key(&lane_id) {
            return Err(SwipeLaneError::DuplicateLane(lane_id));
        }
        if self.lanes.len() >= self.max_lanes {
            return Err(SwipeLaneError::LaneLimitExceeded {
                max_lanes: self.max_lanes,
            });
        }
        self.lanes.insert(
            lane_id,
            TakeLane {
                lane_id,
                label_zh,
                muted: false,
                segments: BTreeMap::new(),
                silence_zones: BTreeMap::new(),
            },
        );
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    pub fn add_segment(
        &mut self,
        lane_id: TakeLaneId,
        start_tick: u64,
        end_tick: u64,
        source_offset_frames: u64,
    ) -> Result<SegmentId, SwipeLaneError> {
        self.ensure_writable()?;
        let _range = TickRange::new(start_tick, end_tick)?;
        let lane = self
            .lanes
            .get_mut(&lane_id)
            .ok_or(SwipeLaneError::LaneNotFound(lane_id))?;
        if lane.segments.len() >= self.max_segments_per_lane {
            return Err(SwipeLaneError::SegmentLimitExceeded {
                max_segments: self.max_segments_per_lane,
            });
        }
        let seg_id = SegmentId(self.next_segment_id);
        self.next_segment_id = self.next_segment_id.saturating_add(1);
        lane.segments.insert(
            seg_id,
            TakeSegment {
                segment_id: seg_id,
                lane_id,
                start_tick,
                end_tick,
                source_offset_frames,
                selected: false,
                muted: false,
                fade_in_ms: self.default_fade_ms,
                fade_out_ms: self.default_fade_ms,
            },
        );
        self.revision = self.revision.saturating_add(1);
        Ok(seg_id)
    }

    pub fn add_silence_zone(
        &mut self,
        lane_id: TakeLaneId,
        start_tick: u64,
        end_tick: u64,
        kind: IsolationKind,
        hard_isolated: bool,
    ) -> Result<SilenceZoneId, SwipeLaneError> {
        self.ensure_writable()?;
        let new_range = TickRange::new(start_tick, end_tick)?;
        let lane = self
            .lanes
            .get_mut(&lane_id)
            .ok_or(SwipeLaneError::LaneNotFound(lane_id))?;
        for existing in lane.silence_zones.values() {
            if existing.range().overlaps(new_range) {
                return Err(SwipeLaneError::OverlappingSilenceZone(existing.zone_id));
            }
        }
        let zone_id = SilenceZoneId(self.next_zone_id);
        self.next_zone_id = self.next_zone_id.saturating_add(1);
        lane.silence_zones.insert(
            zone_id,
            SilenceIsolationZone {
                zone_id,
                lane_id,
                start_tick,
                end_tick,
                kind,
                hard_isolated,
            },
        );
        self.revision = self.revision.saturating_add(1);
        Ok(zone_id)
    }

    pub fn remove_silence_zone(
        &mut self,
        lane_id: TakeLaneId,
        zone_id: SilenceZoneId,
    ) -> Result<(), SwipeLaneError> {
        self.ensure_writable()?;
        let lane = self
            .lanes
            .get_mut(&lane_id)
            .ok_or(SwipeLaneError::LaneNotFound(lane_id))?;
        if lane.silence_zones.remove(&zone_id).is_none() {
            return Err(SwipeLaneError::SilenceZoneNotFound(zone_id));
        }
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    pub fn split_segment_at(
        &mut self,
        lane_id: TakeLaneId,
        segment_id: SegmentId,
        split_tick: u64,
    ) -> Result<(SegmentId, SegmentId), SwipeLaneError> {
        self.ensure_writable()?;
        let snapshot = self.capture_snapshot();
        let pair = self.split_segment_inner(lane_id, segment_id, split_tick)?;
        self.push_undo(snapshot);
        self.redo_stack.clear();
        self.recompute_seams();
        self.revision = self.revision.saturating_add(1);
        Ok(pair)
    }

    pub fn quick_swipe_select(
        &mut self,
        lane_id: TakeLaneId,
        start_tick: u64,
        end_tick: u64,
    ) -> Result<SwipeOperationReceipt, SwipeLaneError> {
        self.ensure_writable()?;
        let requested = TickRange::new(start_tick, end_tick)?;
        if !self.lanes.contains_key(&lane_id) {
            return Err(SwipeLaneError::LaneNotFound(lane_id));
        }

        let hard_zones = self.collect_hard_zones(lane_id);
        let mut active_ranges = vec![requested];
        let mut skipped_ranges = Vec::new();

        match self.silence_policy {
            SilencePolicy::StrictIsolate => {
                for zone in &hard_zones {
                    if requested.overlaps(zone.range()) {
                        return Err(SwipeLaneError::SwipeTargetsSilenceZone(zone.zone_id));
                    }
                }
            }
            SilencePolicy::SkipAndBridge => {
                for zone in &hard_zones {
                    if let Some(hit) = requested.intersection(zone.range()) {
                        skipped_ranges.push(hit);
                    }
                    let mut next = Vec::new();
                    for range in active_ranges {
                        next.extend(range.subtract(zone.range()));
                    }
                    active_ranges = next;
                }
                skipped_ranges.sort();
                active_ranges.sort();
            }
            SilencePolicy::MuteActiveOutput => {
                for zone in &hard_zones {
                    if let Some(hit) = requested.intersection(zone.range()) {
                        skipped_ranges.push(hit);
                    }
                }
                skipped_ranges.sort();
            }
        }

        let snapshot = self.capture_snapshot();
        let mut split_count = 0usize;
        let all_lane_ids: Vec<TakeLaneId> = self.lanes.keys().copied().collect();

        for range in &active_ranges {
            for current_lane_id in &all_lane_ids {
                split_count += self.split_lane_at_boundary(*current_lane_id, range.start_tick)?;
                split_count += self.split_lane_at_boundary(*current_lane_id, range.end_tick)?;
            }
        }

        if self.silence_policy == SilencePolicy::MuteActiveOutput {
            for zone in &hard_zones {
                split_count += self.split_lane_at_boundary(lane_id, zone.start_tick)?;
                split_count += self.split_lane_at_boundary(lane_id, zone.end_tick)?;
            }
        }

        let mut selected_ids = BTreeSet::new();

        for range in &active_ranges {
            for current_lane_id in &all_lane_ids {
                if let Some(lane) = self.lanes.get_mut(current_lane_id) {
                    for seg in lane.segments.values_mut() {
                        if seg.range().overlaps(*range) {
                            if *current_lane_id == lane_id {
                                seg.selected = true;
                                if self.silence_policy == SilencePolicy::MuteActiveOutput {
                                    let hits_zone =
                                        hard_zones.iter().any(|z| seg.range().overlaps(z.range()));
                                    seg.muted = hits_zone;
                                } else {
                                    seg.muted = false;
                                }
                                selected_ids.insert(seg.segment_id);
                            } else {
                                seg.selected = false;
                            }
                        }
                    }
                }
            }
        }

        self.push_undo(snapshot);
        self.redo_stack.clear();
        self.recompute_seams();
        self.revision = self.revision.saturating_add(1);

        Ok(SwipeOperationReceipt {
            split_count,
            selected_segment_ids: selected_ids,
            isolated_skipped_ranges: skipped_ranges,
            active_seams: self.seams.clone(),
        })
    }

    pub fn active_comp_segments(&self) -> Vec<TakeSegment> {
        let mut active = Vec::new();
        for lane in self.lanes.values() {
            if lane.muted {
                continue;
            }
            for seg in lane.segments.values() {
                if seg.is_active_output() {
                    active.push(seg.clone());
                }
            }
        }
        active.sort_by_key(|s| (s.start_tick, s.lane_id.0, s.segment_id.0));
        active
    }

    pub fn validate_invariants(&self) -> Result<(), SwipeLaneError> {
        let active = self.active_comp_segments();
        for pair in active.windows(2) {
            let left = &pair[0];
            let right = &pair[1];
            if left.end_tick > right.start_tick {
                return Err(SwipeLaneError::ActiveCompOverlap {
                    left_segment: left.segment_id,
                    right_segment: right.segment_id,
                });
            }
        }
        for seg in &active {
            if seg.start_tick >= seg.end_tick {
                return Err(SwipeLaneError::InvalidRange {
                    start_tick: seg.start_tick,
                    end_tick: seg.end_tick,
                });
            }
            if let Some(lane) = self.lanes.get(&seg.lane_id) {
                for zone in lane.silence_zones.values() {
                    if zone.hard_isolated && seg.range().overlaps(zone.range()) {
                        return Err(SwipeLaneError::ActiveCompHitsIsolation {
                            segment_id: seg.segment_id,
                            zone_id: zone.zone_id,
                        });
                    }
                }
            }
        }
        Ok(())
    }

    pub fn undo(&mut self) -> Result<u64, SwipeLaneError> {
        let previous = self.undo_stack.pop().ok_or(SwipeLaneError::NothingToUndo)?;
        let current = self.capture_snapshot();
        self.redo_stack.push(current);
        self.restore_snapshot(previous);
        Ok(self.revision)
    }

    pub fn redo(&mut self) -> Result<u64, SwipeLaneError> {
        let next = self.redo_stack.pop().ok_or(SwipeLaneError::NothingToRedo)?;
        let current = self.capture_snapshot();
        self.undo_stack.push(current);
        self.restore_snapshot(next);
        Ok(self.revision)
    }

    pub fn snapshot(&self) -> CompTrackSnapshot {
        self.capture_snapshot()
    }

    fn ensure_writable(&self) -> Result<(), SwipeLaneError> {
        if self.protected {
            return Err(SwipeLaneError::TrackProtected(self.track_id));
        }
        Ok(())
    }

    fn collect_hard_zones(&self, lane_id: TakeLaneId) -> Vec<SilenceIsolationZone> {
        let Some(lane) = self.lanes.get(&lane_id) else {
            return Vec::new();
        };
        let mut zones: Vec<SilenceIsolationZone> = lane
            .silence_zones
            .values()
            .filter(|z| z.hard_isolated)
            .cloned()
            .collect();
        zones.sort_by_key(|z| (z.start_tick, z.end_tick, z.zone_id.0));
        zones
    }

    fn split_lane_at_boundary(
        &mut self,
        lane_id: TakeLaneId,
        tick: u64,
    ) -> Result<usize, SwipeLaneError> {
        let target_ids: Vec<SegmentId> = match self.lanes.get(&lane_id) {
            Some(lane) => lane
                .segments
                .values()
                .filter(|seg| seg.start_tick < tick && tick < seg.end_tick)
                .map(|seg| seg.segment_id)
                .collect(),
            None => return Err(SwipeLaneError::LaneNotFound(lane_id)),
        };
        let mut splits = 0usize;
        for seg_id in target_ids {
            self.split_segment_inner(lane_id, seg_id, tick)?;
            splits += 1;
        }
        Ok(splits)
    }

    fn split_segment_inner(
        &mut self,
        lane_id: TakeLaneId,
        segment_id: SegmentId,
        split_tick: u64,
    ) -> Result<(SegmentId, SegmentId), SwipeLaneError> {
        let lane = self
            .lanes
            .get_mut(&lane_id)
            .ok_or(SwipeLaneError::LaneNotFound(lane_id))?;
        let seg = lane
            .segments
            .get(&segment_id)
            .cloned()
            .ok_or(SwipeLaneError::SegmentNotFound(segment_id))?;
        if split_tick <= seg.start_tick || split_tick >= seg.end_tick {
            return Err(SwipeLaneError::SplitOutOfBounds {
                split_tick,
                start_tick: seg.start_tick,
                end_tick: seg.end_tick,
            });
        }
        if lane.segments.len() >= self.max_segments_per_lane {
            return Err(SwipeLaneError::SegmentLimitExceeded {
                max_segments: self.max_segments_per_lane,
            });
        }

        let right_id = SegmentId(self.next_segment_id);
        self.next_segment_id = self.next_segment_id.saturating_add(1);
        let delta_ticks = split_tick.saturating_sub(seg.start_tick);

        let left = TakeSegment {
            segment_id: seg.segment_id,
            lane_id: seg.lane_id,
            start_tick: seg.start_tick,
            end_tick: split_tick,
            source_offset_frames: seg.source_offset_frames,
            selected: seg.selected,
            muted: seg.muted,
            fade_in_ms: seg.fade_in_ms,
            fade_out_ms: self.default_fade_ms,
        };
        let right = TakeSegment {
            segment_id: right_id,
            lane_id: seg.lane_id,
            start_tick: split_tick,
            end_tick: seg.end_tick,
            source_offset_frames: seg.source_offset_frames.saturating_add(delta_ticks),
            selected: seg.selected,
            muted: seg.muted,
            fade_in_ms: self.default_fade_ms,
            fade_out_ms: seg.fade_out_ms,
        };

        lane.segments.insert(left.segment_id, left);
        lane.segments.insert(right.segment_id, right);
        Ok((segment_id, right_id))
    }

    fn recompute_seams(&mut self) {
        let active = self.active_comp_segments();
        let mut next_seams = Vec::new();
        for pair in active.windows(2) {
            let left = &pair[0];
            let right = &pair[1];
            if left.end_tick == right.start_tick && left.lane_id != right.lane_id {
                next_seams.push(SeamTransition {
                    left_segment_id: left.segment_id,
                    right_segment_id: right.segment_id,
                    boundary_tick: left.end_tick,
                    duration_ms: self.default_fade_ms,
                    curve: self.default_curve,
                });
            }
        }
        self.seams = next_seams;
    }

    fn capture_snapshot(&self) -> CompTrackSnapshot {
        CompTrackSnapshot {
            revision: self.revision,
            lanes: self.lanes.clone(),
            next_segment_id: self.next_segment_id,
            next_zone_id: self.next_zone_id,
            seams: self.seams.clone(),
        }
    }

    fn restore_snapshot(&mut self, snapshot: CompTrackSnapshot) {
        self.revision = snapshot.revision;
        self.lanes = snapshot.lanes;
        self.next_segment_id = snapshot.next_segment_id;
        self.next_zone_id = snapshot.next_zone_id;
        self.seams = snapshot.seams;
    }

    fn push_undo(&mut self, snapshot: CompTrackSnapshot) {
        if self.undo_stack.len() >= self.max_history_depth {
            self.undo_stack.remove(0);
        }
        self.undo_stack.push(snapshot);
    }
}

#[cfg(test)]
mod tests;
