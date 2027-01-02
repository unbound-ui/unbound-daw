use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const MAX_TAKE_LANES_PER_TRACK: usize = 64;
const MAX_COMP_FRAGMENTS_PER_TRACK: usize = 4096;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct TrackId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct TakeLaneId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct CompFragmentId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TakeLaneState {
    Active,
    Muted,
    Solo,
    Archived,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SoloToggleMode {
    Exclusive,
    Additive,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TakeLaneEntry {
    pub lane_id: TakeLaneId,
    pub rank: u32,
    pub label_zh: String,
    pub state: TakeLaneState,
    pub locked: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CompFragment {
    pub fragment_id: CompFragmentId,
    pub lane_id: TakeLaneId,
    pub start_tick: u64,
    pub end_tick: u64,
    pub crossfade_in_ticks: u64,
    pub crossfade_out_ticks: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CoverageGap {
    pub start_tick: u64,
    pub end_tick: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CoverageOverlap {
    pub left_fragment_id: CompFragmentId,
    pub right_fragment_id: CompFragmentId,
    pub start_tick: u64,
    pub end_tick: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CoverageReport {
    pub window_start_tick: u64,
    pub window_end_tick: u64,
    pub covered_ticks: u64,
    pub gaps: Vec<CoverageGap>,
    pub overlaps: Vec<CoverageOverlap>,
    pub is_seamless: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ResolvedTakeSegment {
    pub start_tick: u64,
    pub end_tick: u64,
    pub lane_id: TakeLaneId,
    pub fragment_id: CompFragmentId,
    pub rank: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TakeLaneRankSpecError {
    EmptyLaneLabel {
        lane_id: TakeLaneId,
    },
    DuplicateLaneId {
        lane_id: TakeLaneId,
    },
    DuplicateRank {
        rank: u32,
    },
    LaneNotFound {
        lane_id: TakeLaneId,
    },
    LaneArchived {
        lane_id: TakeLaneId,
    },
    LaneLocked {
        lane_id: TakeLaneId,
    },
    LaneLimitExceeded {
        limit: usize,
    },
    InvalidTickRange {
        start_tick: u64,
        end_tick: u64,
    },
    DuplicateFragmentId {
        fragment_id: CompFragmentId,
    },
    InvalidCrossfadeLength {
        fragment_id: CompFragmentId,
        duration: u64,
        fade_sum: u64,
    },
    FragmentLimitExceeded {
        limit: usize,
    },
    RankOutOfBounds {
        requested: u32,
        max_rank: u32,
    },
    CoverageGapDetected {
        start_tick: u64,
        end_tick: u64,
    },
    CoverageOverlapDetected {
        start_tick: u64,
        end_tick: u64,
    },
    NoActiveLaneAvailable,
}

impl fmt::Display for TakeLaneRankSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyLaneLabel { lane_id } => {
                write!(f, "录制轨 {} 的名称不能为空", lane_id.0)
            }
            Self::DuplicateLaneId { lane_id } => {
                write!(f, "录制轨编号 {} 已存在", lane_id.0)
            }
            Self::DuplicateRank { rank } => {
                write!(f, "录制轨优先级排位 {} 重复", rank)
            }
            Self::LaneNotFound { lane_id } => {
                write!(f, "未找到录制轨编号 {}", lane_id.0)
            }
            Self::LaneArchived { lane_id } => {
                write!(f, "录制轨 {} 已归档，无法执行当前操作", lane_id.0)
            }
            Self::LaneLocked { lane_id } => {
                write!(f, "录制轨 {} 已锁定，无法修改排位或独奏状态", lane_id.0)
            }
            Self::LaneLimitExceeded { limit } => {
                write!(f, "单条音轨的录制轨数量已达上限（{}）", limit)
            }
            Self::InvalidTickRange {
                start_tick,
                end_tick,
            } => {
                write!(
                    f,
                    "无效时间区间：起始 {} 必须小于结束 {}",
                    start_tick, end_tick
                )
            }
            Self::DuplicateFragmentId { fragment_id } => {
                write!(f, "剪辑碎片编号 {} 已存在", fragment_id.0)
            }
            Self::InvalidCrossfadeLength {
                fragment_id,
                duration,
                fade_sum,
            } => {
                write!(
                    f,
                    "剪辑碎片 {} 的淡化总长度（{}）超过碎片时长（{}）",
                    fragment_id.0, fade_sum, duration
                )
            }
            Self::FragmentLimitExceeded { limit } => {
                write!(f, "单条音轨的剪辑碎片数量已达上限（{}）", limit)
            }
            Self::RankOutOfBounds {
                requested,
                max_rank,
            } => {
                write!(
                    f,
                    "目标排位 {} 超出有效范围（最大 {}）",
                    requested, max_rank
                )
            }
            Self::CoverageGapDetected {
                start_tick,
                end_tick,
            } => {
                write!(
                    f,
                    "检测到覆盖空隙：{} 至 {} tick 缺少有效剪辑碎片",
                    start_tick, end_tick
                )
            }
            Self::CoverageOverlapDetected {
                start_tick,
                end_tick,
            } => {
                write!(
                    f,
                    "检测到非法重叠：{} 至 {} tick 存在多个剪辑碎片冲突",
                    start_tick, end_tick
                )
            }
            Self::NoActiveLaneAvailable => write!(f, "当前音轨没有可用的活跃或独奏录制轨"),
        }
    }
}

impl std::error::Error for TakeLaneRankSpecError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackTakeLaneRankSpec {
    track_id: TrackId,
    lanes: BTreeMap<TakeLaneId, TakeLaneEntry>,
    fragments: BTreeMap<CompFragmentId, CompFragment>,
    solo_mode: SoloToggleMode,
    revision: u64,
}

impl TrackTakeLaneRankSpec {
    pub fn new(track_id: TrackId, solo_mode: SoloToggleMode) -> Self {
        Self {
            track_id,
            lanes: BTreeMap::new(),
            fragments: BTreeMap::new(),
            solo_mode,
            revision: 0,
        }
    }

    pub fn max_take_lanes() -> usize {
        MAX_TAKE_LANES_PER_TRACK
    }

    pub fn max_comp_fragments() -> usize {
        MAX_COMP_FRAGMENTS_PER_TRACK
    }

    pub fn track_id(&self) -> TrackId {
        self.track_id
    }

    pub fn solo_mode(&self) -> SoloToggleMode {
        self.solo_mode
    }

    pub fn set_solo_mode(&mut self, solo_mode: SoloToggleMode) {
        if self.solo_mode != solo_mode {
            self.solo_mode = solo_mode;
            self.revision = self.revision.saturating_add(1);
        }
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn lane(&self, lane_id: TakeLaneId) -> Option<&TakeLaneEntry> {
        self.lanes.get(&lane_id)
    }

    pub fn lanes_by_rank(&self) -> Vec<&TakeLaneEntry> {
        let mut entries: Vec<&TakeLaneEntry> = self.lanes.values().collect();
        entries.sort_by_key(|entry| (entry.rank, entry.lane_id));
        entries
    }

    pub fn register_lane(&mut self, entry: TakeLaneEntry) -> Result<(), TakeLaneRankSpecError> {
        if entry.label_zh.trim().is_empty() {
            return Err(TakeLaneRankSpecError::EmptyLaneLabel {
                lane_id: entry.lane_id,
            });
        }
        if self.lanes.len() >= MAX_TAKE_LANES_PER_TRACK {
            return Err(TakeLaneRankSpecError::LaneLimitExceeded {
                limit: MAX_TAKE_LANES_PER_TRACK,
            });
        }
        if self.lanes.contains_key(&entry.lane_id) {
            return Err(TakeLaneRankSpecError::DuplicateLaneId {
                lane_id: entry.lane_id,
            });
        }
        if self
            .lanes
            .values()
            .any(|existing| existing.rank == entry.rank)
        {
            return Err(TakeLaneRankSpecError::DuplicateRank { rank: entry.rank });
        }
        self.lanes.insert(entry.lane_id, entry);
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    pub fn move_lane_rank(
        &mut self,
        lane_id: TakeLaneId,
        target_rank: u32,
    ) -> Result<(), TakeLaneRankSpecError> {
        let Some(entry) = self.lanes.get(&lane_id) else {
            return Err(TakeLaneRankSpecError::LaneNotFound { lane_id });
        };
        if entry.state == TakeLaneState::Archived {
            return Err(TakeLaneRankSpecError::LaneArchived { lane_id });
        }
        if entry.locked {
            return Err(TakeLaneRankSpecError::LaneLocked { lane_id });
        }
        let max_rank = self.lanes.len().saturating_sub(1) as u32;
        if target_rank > max_rank {
            return Err(TakeLaneRankSpecError::RankOutOfBounds {
                requested: target_rank,
                max_rank,
            });
        }
        let mut ordered: Vec<TakeLaneId> = self
            .lanes_by_rank()
            .into_iter()
            .map(|item| item.lane_id)
            .collect();
        let Some(current_idx) = ordered.iter().position(|id| *id == lane_id) else {
            return Err(TakeLaneRankSpecError::LaneNotFound { lane_id });
        };
        let target_idx = target_rank as usize;
        if current_idx == target_idx {
            return Ok(());
        }
        let moving = ordered.remove(current_idx);
        ordered.insert(target_idx, moving);
        for (idx, id) in ordered.into_iter().enumerate() {
            if let Some(lane) = self.lanes.get_mut(&id) {
                lane.rank = idx as u32;
            }
        }
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    pub fn set_lane_state(
        &mut self,
        lane_id: TakeLaneId,
        next_state: TakeLaneState,
    ) -> Result<(), TakeLaneRankSpecError> {
        let Some(entry) = self.lanes.get(&lane_id) else {
            return Err(TakeLaneRankSpecError::LaneNotFound { lane_id });
        };
        if entry.locked && next_state != entry.state {
            return Err(TakeLaneRankSpecError::LaneLocked { lane_id });
        }
        if entry.state == next_state {
            return Ok(());
        }
        if next_state == TakeLaneState::Solo && self.solo_mode == SoloToggleMode::Exclusive {
            for lane in self.lanes.values_mut() {
                if lane.lane_id != lane_id && lane.state == TakeLaneState::Solo {
                    lane.state = TakeLaneState::Active;
                }
            }
        }
        if let Some(lane) = self.lanes.get_mut(&lane_id) {
            lane.state = next_state;
        }
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    pub fn toggle_solo(&mut self, lane_id: TakeLaneId) -> Result<bool, TakeLaneRankSpecError> {
        let Some(entry) = self.lanes.get(&lane_id) else {
            return Err(TakeLaneRankSpecError::LaneNotFound { lane_id });
        };
        if entry.state == TakeLaneState::Archived {
            return Err(TakeLaneRankSpecError::LaneArchived { lane_id });
        }
        if entry.locked {
            return Err(TakeLaneRankSpecError::LaneLocked { lane_id });
        }
        let now_solo = entry.state != TakeLaneState::Solo;
        if now_solo {
            if self.solo_mode == SoloToggleMode::Exclusive {
                for lane in self.lanes.values_mut() {
                    if lane.lane_id != lane_id && lane.state == TakeLaneState::Solo {
                        lane.state = TakeLaneState::Active;
                    }
                }
            }
            if let Some(lane) = self.lanes.get_mut(&lane_id) {
                lane.state = TakeLaneState::Solo;
            }
        } else if let Some(lane) = self.lanes.get_mut(&lane_id) {
            lane.state = TakeLaneState::Active;
        }
        self.revision = self.revision.saturating_add(1);
        Ok(now_solo)
    }

    pub fn add_fragment(&mut self, fragment: CompFragment) -> Result<(), TakeLaneRankSpecError> {
        if fragment.start_tick >= fragment.end_tick {
            return Err(TakeLaneRankSpecError::InvalidTickRange {
                start_tick: fragment.start_tick,
                end_tick: fragment.end_tick,
            });
        }
        let Some(lane) = self.lanes.get(&fragment.lane_id) else {
            return Err(TakeLaneRankSpecError::LaneNotFound {
                lane_id: fragment.lane_id,
            });
        };
        if lane.state == TakeLaneState::Archived {
            return Err(TakeLaneRankSpecError::LaneArchived {
                lane_id: fragment.lane_id,
            });
        }
        if self.fragments.len() >= MAX_COMP_FRAGMENTS_PER_TRACK {
            return Err(TakeLaneRankSpecError::FragmentLimitExceeded {
                limit: MAX_COMP_FRAGMENTS_PER_TRACK,
            });
        }
        if self.fragments.contains_key(&fragment.fragment_id) {
            return Err(TakeLaneRankSpecError::DuplicateFragmentId {
                fragment_id: fragment.fragment_id,
            });
        }
        let duration = fragment.end_tick - fragment.start_tick;
        let fade_sum = fragment
            .crossfade_in_ticks
            .saturating_add(fragment.crossfade_out_ticks);
        if fade_sum > duration {
            return Err(TakeLaneRankSpecError::InvalidCrossfadeLength {
                fragment_id: fragment.fragment_id,
                duration,
                fade_sum,
            });
        }
        self.fragments.insert(fragment.fragment_id, fragment);
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    pub fn remove_fragment(
        &mut self,
        fragment_id: CompFragmentId,
    ) -> Result<CompFragment, TakeLaneRankSpecError> {
        let Some(removed) = self.fragments.remove(&fragment_id) else {
            return Err(TakeLaneRankSpecError::InvalidTickRange {
                start_tick: 0,
                end_tick: 0,
            });
        };
        self.revision = self.revision.saturating_add(1);
        Ok(removed)
    }

    pub fn effective_ranked_lanes(&self) -> Vec<TakeLaneId> {
        let ranked = self.lanes_by_rank();
        let has_solo = ranked
            .iter()
            .any(|entry| entry.state == TakeLaneState::Solo);
        ranked
            .into_iter()
            .filter(|entry| {
                if has_solo {
                    entry.state == TakeLaneState::Solo
                } else {
                    entry.state == TakeLaneState::Active
                }
            })
            .map(|entry| entry.lane_id)
            .collect()
    }

    pub fn primary_active_lane(&self) -> Result<TakeLaneId, TakeLaneRankSpecError> {
        self.effective_ranked_lanes()
            .into_iter()
            .next()
            .ok_or(TakeLaneRankSpecError::NoActiveLaneAvailable)
    }

    fn effective_fragments_in_window(
        &self,
        window_start_tick: u64,
        window_end_tick: u64,
    ) -> Result<Vec<CompFragment>, TakeLaneRankSpecError> {
        if window_start_tick >= window_end_tick {
            return Err(TakeLaneRankSpecError::InvalidTickRange {
                start_tick: window_start_tick,
                end_tick: window_end_tick,
            });
        }
        let effective: BTreeSet<TakeLaneId> = self.effective_ranked_lanes().into_iter().collect();
        let mut clipped: Vec<CompFragment> = self
            .fragments
            .values()
            .filter(|frag| effective.contains(&frag.lane_id))
            .filter_map(|frag| {
                let start = frag.start_tick.max(window_start_tick);
                let end = frag.end_tick.min(window_end_tick);
                if start < end {
                    Some(CompFragment {
                        fragment_id: frag.fragment_id,
                        lane_id: frag.lane_id,
                        start_tick: start,
                        end_tick: end,
                        crossfade_in_ticks: frag.crossfade_in_ticks,
                        crossfade_out_ticks: frag.crossfade_out_ticks,
                    })
                } else {
                    None
                }
            })
            .collect();
        clipped.sort_by_key(|frag| (frag.start_tick, frag.end_tick, frag.fragment_id));
        Ok(clipped)
    }

    pub fn validate_seamless_coverage(
        &self,
        window_start_tick: u64,
        window_end_tick: u64,
    ) -> Result<CoverageReport, TakeLaneRankSpecError> {
        let clipped = self.effective_fragments_in_window(window_start_tick, window_end_tick)?;
        let mut boundaries: BTreeSet<u64> = BTreeSet::new();
        boundaries.insert(window_start_tick);
        boundaries.insert(window_end_tick);
        for frag in &clipped {
            boundaries.insert(frag.start_tick);
            boundaries.insert(frag.end_tick);
        }
        let points: Vec<u64> = boundaries.into_iter().collect();
        let mut gaps: Vec<CoverageGap> = Vec::new();
        let mut overlaps: Vec<CoverageOverlap> = Vec::new();
        let mut covered_ticks: u64 = 0;

        for pair in points.windows(2) {
            let seg_start = pair[0];
            let seg_end = pair[1];
            if seg_start >= seg_end {
                continue;
            }
            let active: Vec<&CompFragment> = clipped
                .iter()
                .filter(|frag| frag.start_tick <= seg_start && frag.end_tick >= seg_end)
                .collect();
            match active.len() {
                0 => {
                    if let Some(last) = gaps.last_mut()
                        && last.end_tick == seg_start
                    {
                        last.end_tick = seg_end;
                    } else {
                        gaps.push(CoverageGap {
                            start_tick: seg_start,
                            end_tick: seg_end,
                        });
                    }
                }
                1 => {
                    covered_ticks = covered_ticks.saturating_add(seg_end - seg_start);
                }
                _ => {
                    covered_ticks = covered_ticks.saturating_add(seg_end - seg_start);
                    let left = active[0].fragment_id;
                    let right = active[1].fragment_id;
                    if let Some(last) = overlaps.last_mut()
                        && last.end_tick == seg_start
                        && last.left_fragment_id == left
                        && last.right_fragment_id == right
                    {
                        last.end_tick = seg_end;
                    } else {
                        overlaps.push(CoverageOverlap {
                            left_fragment_id: left,
                            right_fragment_id: right,
                            start_tick: seg_start,
                            end_tick: seg_end,
                        });
                    }
                }
            }
        }

        let is_seamless = gaps.is_empty() && overlaps.is_empty();
        Ok(CoverageReport {
            window_start_tick,
            window_end_tick,
            covered_ticks,
            gaps,
            overlaps,
            is_seamless,
        })
    }

    pub fn assert_seamless_coverage(
        &self,
        window_start_tick: u64,
        window_end_tick: u64,
    ) -> Result<CoverageReport, TakeLaneRankSpecError> {
        let report = self.validate_seamless_coverage(window_start_tick, window_end_tick)?;
        if let Some(gap) = report.gaps.first() {
            return Err(TakeLaneRankSpecError::CoverageGapDetected {
                start_tick: gap.start_tick,
                end_tick: gap.end_tick,
            });
        }
        if let Some(overlap) = report.overlaps.first() {
            return Err(TakeLaneRankSpecError::CoverageOverlapDetected {
                start_tick: overlap.start_tick,
                end_tick: overlap.end_tick,
            });
        }
        Ok(report)
    }

    pub fn resolve_active_timeline(
        &self,
        window_start_tick: u64,
        window_end_tick: u64,
    ) -> Result<Vec<ResolvedTakeSegment>, TakeLaneRankSpecError> {
        let clipped = self.effective_fragments_in_window(window_start_tick, window_end_tick)?;
        let mut boundaries: BTreeSet<u64> = BTreeSet::new();
        boundaries.insert(window_start_tick);
        boundaries.insert(window_end_tick);
        for frag in &clipped {
            boundaries.insert(frag.start_tick);
            boundaries.insert(frag.end_tick);
        }
        let points: Vec<u64> = boundaries.into_iter().collect();
        let mut resolved: Vec<ResolvedTakeSegment> = Vec::new();

        for pair in points.windows(2) {
            let seg_start = pair[0];
            let seg_end = pair[1];
            if seg_start >= seg_end {
                continue;
            }
            let winner = clipped
                .iter()
                .filter(|frag| frag.start_tick <= seg_start && frag.end_tick >= seg_end)
                .filter_map(|frag| {
                    self.lanes
                        .get(&frag.lane_id)
                        .map(|lane| (lane.rank, frag.lane_id, frag.fragment_id))
                })
                .min();
            if let Some((rank, lane_id, fragment_id)) = winner {
                if let Some(last) = resolved.last_mut()
                    && last.end_tick == seg_start
                    && last.lane_id == lane_id
                    && last.fragment_id == fragment_id
                {
                    last.end_tick = seg_end;
                } else {
                    resolved.push(ResolvedTakeSegment {
                        start_tick: seg_start,
                        end_tick: seg_end,
                        lane_id,
                        fragment_id,
                        rank,
                    });
                }
            }
        }
        Ok(resolved)
    }
}

#[cfg(test)]
mod tests;
