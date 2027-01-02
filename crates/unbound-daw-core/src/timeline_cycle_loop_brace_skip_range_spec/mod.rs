use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const MAX_WRAP_ITERATIONS: u32 = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CyclePolarity {
    NormalLoop,
    SkipRange,
}

impl CyclePolarity {
    pub fn flipped(self) -> Self {
        match self {
            Self::NormalLoop => Self::SkipRange,
            Self::SkipRange => Self::NormalLoop,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::NormalLoop => "正向循环括号",
            Self::SkipRange => "反向跳过区间",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BraceEndpoint {
    Left,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CycleSkipConflictPolicy {
    RejectOverlap,
    TrimExisting,
    KeepActiveMode,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlayheadMotionDirection {
    Forward,
    Reverse,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlayheadWrapReason {
    NormalAdvance,
    CycleBraceWrap,
    SkipRangeJump,
    SkipRangeBoundaryClamp,
    PostCycleExit,
    TimelineEndClamp,
}

impl PlayheadWrapReason {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::NormalAdvance => "正常推进",
            Self::CycleBraceWrap => "循环括号折返",
            Self::SkipRangeJump => "跳过区间跃迁",
            Self::SkipRangeBoundaryClamp => "跳过边界钳位",
            Self::PostCycleExit => "离开循环区间",
            Self::TimelineEndClamp => "时间线边界钳位",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BraceRange {
    pub start_tick: u64,
    pub end_tick: u64,
    pub polarity: CyclePolarity,
}

impl BraceRange {
    pub fn new(
        start_tick: u64,
        end_tick: u64,
        polarity: CyclePolarity,
    ) -> Result<Self, CycleSkipError> {
        if start_tick >= end_tick {
            return Err(CycleSkipError::InvalidRangeBounds);
        }
        Ok(Self {
            start_tick,
            end_tick,
            polarity,
        })
    }

    pub fn duration_ticks(&self) -> u64 {
        self.end_tick.saturating_sub(self.start_tick)
    }

    pub fn contains_tick(&self, tick: u64) -> bool {
        tick >= self.start_tick && tick < self.end_tick
    }

    pub fn overlaps(&self, other: &Self) -> bool {
        self.start_tick < other.end_tick && other.start_tick < self.end_tick
    }

    pub fn is_adjacent_to(&self, other: &Self) -> bool {
        self.end_tick == other.start_tick || other.end_tick == self.start_tick
    }

    pub fn overlap_span(&self, other: &Self) -> u64 {
        if !self.overlaps(other) {
            return 0;
        }
        let left = self.start_tick.max(other.start_tick);
        let right = self.end_tick.min(other.end_tick);
        right.saturating_sub(left)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BraceDragResult {
    pub updated_range: BraceRange,
    pub flipped_polarity: bool,
    pub clamped_to_bound: bool,
    pub removed_skip_ids: Vec<u64>,
    pub split_skip_ids: Vec<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayheadStepResult {
    pub from_tick: u64,
    pub raw_target_tick: u64,
    pub resolved_tick: u64,
    pub wrap_count: u32,
    pub skipped_ids: Vec<u64>,
    pub reason: PlayheadWrapReason,
    pub crossed_brace_exit: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BraceSnapshotDigest {
    pub enabled: bool,
    pub active_cycle: Option<BraceRange>,
    pub skip_count: usize,
    pub skip_ids: BTreeSet<u64>,
    pub total_skipped_ticks: u64,
    pub effective_cycle_span: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CycleSkipError {
    InvalidRangeBounds,
    SpanTooShort { actual: u64, min: u64 },
    ExceedsTimelineEnd { tick: u64, limit: u64 },
    TickOverflow,
    CycleSkipOverlap { skip_id: u64 },
    SkipRangeOverlap { existing_id: u64 },
    SkipRangeNotFound { skip_id: u64 },
    NoActiveCycleBrace,
    InvalidConfiguration,
}

impl fmt::Display for CycleSkipError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidRangeBounds => {
                write!(f, "循环或跳过区间的起止位置无效，起点必须严格小于终点")
            }
            Self::SpanTooShort { actual, min } => {
                write!(f, "区间跨度过短（当前 {actual} 刻度，最小要求 {min} 刻度）")
            }
            Self::ExceedsTimelineEnd { tick, limit } => {
                write!(
                    f,
                    "时间位置超出时间线最大长度限制（位置 {tick}，上限 {limit}）"
                )
            }
            Self::TickOverflow => {
                write!(f, "时间线刻度计算发生整数溢出")
            }
            Self::CycleSkipOverlap { skip_id } => {
                write!(f, "正向循环括号与既有反向跳过区间（编号 {skip_id}）重叠")
            }
            Self::SkipRangeOverlap { existing_id } => {
                write!(
                    f,
                    "新建反向跳过区间与既有跳过区间（编号 {existing_id}）重叠"
                )
            }
            Self::SkipRangeNotFound { skip_id } => {
                write!(f, "找不到指定编号（{skip_id}）的反向跳过区间")
            }
            Self::NoActiveCycleBrace => {
                write!(f, "当前未设置正向循环括号，无法执行边界操作")
            }
            Self::InvalidConfiguration => {
                write!(f, "循环与跳过区间守卫配置参数无效")
            }
        }
    }
}

impl std::error::Error for CycleSkipError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CycleSkipGuardState {
    enabled: bool,
    active_cycle: Option<BraceRange>,
    skip_ranges: BTreeMap<u64, BraceRange>,
    min_span_ticks: u64,
    max_timeline_ticks: u64,
    conflict_policy: CycleSkipConflictPolicy,
    next_range_id: u64,
}

impl CycleSkipGuardState {
    pub fn new(
        min_span_ticks: u64,
        max_timeline_ticks: u64,
        conflict_policy: CycleSkipConflictPolicy,
    ) -> Result<Self, CycleSkipError> {
        if min_span_ticks == 0 || max_timeline_ticks == 0 || min_span_ticks > max_timeline_ticks {
            return Err(CycleSkipError::InvalidConfiguration);
        }
        Ok(Self {
            enabled: true,
            active_cycle: None,
            skip_ranges: BTreeMap::new(),
            min_span_ticks,
            max_timeline_ticks,
            conflict_policy,
            next_range_id: 1,
        })
    }

    pub fn is_enabled(&self) -> bool {
        self.enabled
    }

    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    pub fn conflict_policy(&self) -> CycleSkipConflictPolicy {
        self.conflict_policy
    }

    pub fn set_conflict_policy(&mut self, policy: CycleSkipConflictPolicy) {
        self.conflict_policy = policy;
    }

    pub fn min_span_ticks(&self) -> u64 {
        self.min_span_ticks
    }

    pub fn max_timeline_ticks(&self) -> u64 {
        self.max_timeline_ticks
    }

    pub fn active_cycle(&self) -> Option<BraceRange> {
        self.active_cycle
    }

    pub fn skip_ranges(&self) -> &BTreeMap<u64, BraceRange> {
        &self.skip_ranges
    }

    fn validate_range(&self, range: &BraceRange) -> Result<(), CycleSkipError> {
        if range.start_tick >= range.end_tick {
            return Err(CycleSkipError::InvalidRangeBounds);
        }
        let span = range.duration_ticks();
        if span < self.min_span_ticks {
            return Err(CycleSkipError::SpanTooShort {
                actual: span,
                min: self.min_span_ticks,
            });
        }
        if range.end_tick > self.max_timeline_ticks {
            return Err(CycleSkipError::ExceedsTimelineEnd {
                tick: range.end_tick,
                limit: self.max_timeline_ticks,
            });
        }
        Ok(())
    }

    fn allocate_range_id(&mut self) -> Result<u64, CycleSkipError> {
        let id = self.next_range_id;
        self.next_range_id = self
            .next_range_id
            .checked_add(1)
            .ok_or(CycleSkipError::TickOverflow)?;
        Ok(id)
    }

    fn first_overlapping_skip(
        &self,
        candidate: &BraceRange,
        exclude_id: Option<u64>,
    ) -> Option<u64> {
        for (id, existing) in &self.skip_ranges {
            if exclude_id == Some(*id) {
                continue;
            }
            if existing.overlaps(candidate) {
                return Some(*id);
            }
        }
        None
    }

    fn trim_skips_against(
        &mut self,
        mask: &BraceRange,
    ) -> Result<(Vec<u64>, Vec<u64>), CycleSkipError> {
        let mut removed = Vec::new();
        let mut split_created = Vec::new();
        let mut to_insert = Vec::new();

        let keys: Vec<u64> = self.skip_ranges.keys().copied().collect();
        for id in keys {
            let Some(existing) = self.skip_ranges.get(&id).copied() else {
                continue;
            };
            if !existing.overlaps(mask) {
                continue;
            }
            if mask.start_tick <= existing.start_tick && mask.end_tick >= existing.end_tick {
                self.skip_ranges.remove(&id);
                removed.push(id);
                continue;
            }
            if mask.start_tick > existing.start_tick && mask.end_tick < existing.end_tick {
                let left_span = mask.start_tick.saturating_sub(existing.start_tick);
                let right_span = existing.end_tick.saturating_sub(mask.end_tick);
                let left_ok = left_span >= self.min_span_ticks;
                let right_ok = right_span >= self.min_span_ticks;
                match (left_ok, right_ok) {
                    (true, true) => {
                        if let Some(slot) = self.skip_ranges.get_mut(&id) {
                            slot.end_tick = mask.start_tick;
                        }
                        let right_range = BraceRange::new(
                            mask.end_tick,
                            existing.end_tick,
                            CyclePolarity::SkipRange,
                        )?;
                        to_insert.push(right_range);
                    }
                    (true, false) => {
                        if let Some(slot) = self.skip_ranges.get_mut(&id) {
                            slot.end_tick = mask.start_tick;
                        }
                    }
                    (false, true) => {
                        if let Some(slot) = self.skip_ranges.get_mut(&id) {
                            slot.start_tick = mask.end_tick;
                        }
                    }
                    (false, false) => {
                        self.skip_ranges.remove(&id);
                        removed.push(id);
                    }
                }
                continue;
            }
            if mask.start_tick <= existing.start_tick && mask.end_tick < existing.end_tick {
                let remain = existing.end_tick.saturating_sub(mask.end_tick);
                if remain >= self.min_span_ticks {
                    if let Some(slot) = self.skip_ranges.get_mut(&id) {
                        slot.start_tick = mask.end_tick;
                    }
                } else {
                    self.skip_ranges.remove(&id);
                    removed.push(id);
                }
                continue;
            }
            let remain = mask.start_tick.saturating_sub(existing.start_tick);
            if remain >= self.min_span_ticks {
                if let Some(slot) = self.skip_ranges.get_mut(&id) {
                    slot.end_tick = mask.start_tick;
                }
            } else {
                self.skip_ranges.remove(&id);
                removed.push(id);
            }
        }

        for extra in to_insert {
            let new_id = self.allocate_range_id()?;
            self.skip_ranges.insert(new_id, extra);
            split_created.push(new_id);
        }

        Ok((removed, split_created))
    }

    pub fn set_cycle_brace(
        &mut self,
        start_tick: u64,
        end_tick: u64,
    ) -> Result<(Vec<u64>, Vec<u64>), CycleSkipError> {
        let candidate = BraceRange::new(start_tick, end_tick, CyclePolarity::NormalLoop)?;
        self.validate_range(&candidate)?;

        let mut removed = Vec::new();
        let mut split_created = Vec::new();

        if let Some(skip_id) = self.first_overlapping_skip(&candidate, None) {
            match self.conflict_policy {
                CycleSkipConflictPolicy::RejectOverlap => {
                    return Err(CycleSkipError::CycleSkipOverlap { skip_id });
                }
                CycleSkipConflictPolicy::TrimExisting | CycleSkipConflictPolicy::KeepActiveMode => {
                    let outcome = self.trim_skips_against(&candidate)?;
                    removed = outcome.0;
                    split_created = outcome.1;
                }
            }
        }

        self.active_cycle = Some(candidate);
        Ok((removed, split_created))
    }

    pub fn clear_cycle_brace(&mut self) {
        self.active_cycle = None;
    }

    pub fn add_skip_range(
        &mut self,
        start_tick: u64,
        end_tick: u64,
    ) -> Result<u64, CycleSkipError> {
        let candidate = BraceRange::new(start_tick, end_tick, CyclePolarity::SkipRange)?;
        self.validate_range(&candidate)?;

        if let Some(existing_id) = self.first_overlapping_skip(&candidate, None) {
            match self.conflict_policy {
                CycleSkipConflictPolicy::RejectOverlap => {
                    return Err(CycleSkipError::SkipRangeOverlap { existing_id });
                }
                CycleSkipConflictPolicy::TrimExisting => {
                    let _ = self.trim_skips_against(&candidate)?;
                }
                CycleSkipConflictPolicy::KeepActiveMode => {
                    return Err(CycleSkipError::SkipRangeOverlap { existing_id });
                }
            }
        }

        if let Some(active) = self.active_cycle {
            if active.overlaps(&candidate) {
                match self.conflict_policy {
                    CycleSkipConflictPolicy::RejectOverlap
                    | CycleSkipConflictPolicy::KeepActiveMode => {
                        return Err(CycleSkipError::CycleSkipOverlap { skip_id: 0 });
                    }
                    CycleSkipConflictPolicy::TrimExisting => {
                        self.active_cycle = None;
                    }
                }
            }
        }

        let new_id = self.allocate_range_id()?;
        self.skip_ranges.insert(new_id, candidate);
        Ok(new_id)
    }

    pub fn remove_skip_range(&mut self, skip_id: u64) -> Result<BraceRange, CycleSkipError> {
        self.skip_ranges
            .remove(&skip_id)
            .ok_or(CycleSkipError::SkipRangeNotFound { skip_id })
    }

    pub fn drag_cycle_endpoint(
        &mut self,
        endpoint: BraceEndpoint,
        target_tick: u64,
    ) -> Result<BraceDragResult, CycleSkipError> {
        let current = self
            .active_cycle
            .ok_or(CycleSkipError::NoActiveCycleBrace)?;

        let clamped_to_bound = target_tick > self.max_timeline_ticks;
        let bounded_target = target_tick.min(self.max_timeline_ticks);

        let (raw_a, raw_b, anchor) = match endpoint {
            BraceEndpoint::Left => (bounded_target, current.end_tick, current.end_tick),
            BraceEndpoint::Right => (current.start_tick, bounded_target, current.start_tick),
        };

        let flipped_polarity = match endpoint {
            BraceEndpoint::Left => raw_a > anchor,
            BraceEndpoint::Right => raw_b < anchor,
        };

        let (new_start, new_end) = if raw_a <= raw_b {
            (raw_a, raw_b)
        } else {
            (raw_b, raw_a)
        };

        let target_polarity = if flipped_polarity {
            current.polarity.flipped()
        } else {
            current.polarity
        };

        let updated = BraceRange::new(new_start, new_end, target_polarity)?;
        self.validate_range(&updated)?;

        let mut removed_skip_ids = Vec::new();
        let mut split_skip_ids = Vec::new();

        if let Some(skip_id) = self.first_overlapping_skip(&updated, None) {
            match self.conflict_policy {
                CycleSkipConflictPolicy::RejectOverlap => {
                    return Err(CycleSkipError::CycleSkipOverlap { skip_id });
                }
                CycleSkipConflictPolicy::TrimExisting | CycleSkipConflictPolicy::KeepActiveMode => {
                    let outcome = self.trim_skips_against(&updated)?;
                    removed_skip_ids = outcome.0;
                    split_skip_ids = outcome.1;
                }
            }
        }

        self.active_cycle = Some(updated);
        Ok(BraceDragResult {
            updated_range: updated,
            flipped_polarity,
            clamped_to_bound,
            removed_skip_ids,
            split_skip_ids,
        })
    }

    pub fn swap_active_polarity(&mut self) -> Result<BraceRange, CycleSkipError> {
        let mut current = self
            .active_cycle
            .ok_or(CycleSkipError::NoActiveCycleBrace)?;
        current.polarity = current.polarity.flipped();
        self.active_cycle = Some(current);
        Ok(current)
    }

    fn find_skip_containing(&self, tick: u64) -> Option<(u64, BraceRange)> {
        for (id, range) in &self.skip_ranges {
            if range.contains_tick(tick) {
                return Some((*id, *range));
            }
        }
        None
    }

    fn find_skip_crossed_forward(&self, from_tick: u64, to_tick: u64) -> Option<(u64, BraceRange)> {
        let mut best: Option<(u64, BraceRange)> = None;
        for (id, range) in &self.skip_ranges {
            let enters = range.start_tick >= from_tick && range.start_tick < to_tick;
            let starts_inside = range.contains_tick(from_tick);
            if enters || starts_inside {
                match best {
                    None => best = Some((*id, *range)),
                    Some((_, current_best)) => {
                        if range.start_tick < current_best.start_tick {
                            best = Some((*id, *range));
                        }
                    }
                }
            }
        }
        best
    }

    fn find_skip_crossed_reverse(&self, from_tick: u64, to_tick: u64) -> Option<(u64, BraceRange)> {
        let mut best: Option<(u64, BraceRange)> = None;
        for (id, range) in &self.skip_ranges {
            let enters = range.end_tick <= from_tick && range.end_tick > to_tick;
            let starts_inside = from_tick > range.start_tick && from_tick < range.end_tick;
            if enters || starts_inside {
                match best {
                    None => best = Some((*id, *range)),
                    Some((_, current_best)) => {
                        if range.end_tick > current_best.end_tick {
                            best = Some((*id, *range));
                        }
                    }
                }
            }
        }
        best
    }

    pub fn advance_playhead(
        &self,
        from_tick: u64,
        delta_ticks: u64,
        direction: PlayheadMotionDirection,
    ) -> Result<PlayheadStepResult, CycleSkipError> {
        if from_tick > self.max_timeline_ticks {
            return Err(CycleSkipError::ExceedsTimelineEnd {
                tick: from_tick,
                limit: self.max_timeline_ticks,
            });
        }

        match direction {
            PlayheadMotionDirection::Forward => self.advance_forward(from_tick, delta_ticks),
            PlayheadMotionDirection::Reverse => self.advance_reverse(from_tick, delta_ticks),
        }
    }

    fn advance_forward(
        &self,
        from_tick: u64,
        delta_ticks: u64,
    ) -> Result<PlayheadStepResult, CycleSkipError> {
        let raw_target = from_tick
            .checked_add(delta_ticks)
            .ok_or(CycleSkipError::TickOverflow)?;

        if !self.enabled {
            let clamped = raw_target.min(self.max_timeline_ticks);
            let reason = if raw_target > self.max_timeline_ticks {
                PlayheadWrapReason::TimelineEndClamp
            } else {
                PlayheadWrapReason::NormalAdvance
            };
            return Ok(PlayheadStepResult {
                from_tick,
                raw_target_tick: raw_target,
                resolved_tick: clamped,
                wrap_count: 0,
                skipped_ids: Vec::new(),
                reason,
                crossed_brace_exit: false,
            });
        }

        let mut current_tick = from_tick;
        let mut remaining = delta_ticks;
        let mut wrap_count: u32 = 0;
        let mut skipped_ids = Vec::new();
        let mut reason = PlayheadWrapReason::NormalAdvance;
        let mut crossed_brace_exit = false;

        let active_loop = self
            .active_cycle
            .filter(|r| r.polarity == CyclePolarity::NormalLoop);
        let active_skip = self
            .active_cycle
            .filter(|r| r.polarity == CyclePolarity::SkipRange);

        for _ in 0..MAX_WRAP_ITERATIONS {
            if let Some(skip_brace) = active_skip {
                if skip_brace.contains_tick(current_tick) {
                    current_tick = skip_brace.end_tick;
                    reason = PlayheadWrapReason::SkipRangeJump;
                    continue;
                }
            }

            if let Some((skip_id, skip_range)) = self.find_skip_containing(current_tick) {
                current_tick = skip_range.end_tick;
                if !skipped_ids.contains(&skip_id) {
                    skipped_ids.push(skip_id);
                }
                reason = PlayheadWrapReason::SkipRangeJump;
                continue;
            }

            if remaining == 0 {
                break;
            }

            let step_end = current_tick
                .checked_add(remaining)
                .ok_or(CycleSkipError::TickOverflow)?;

            if let Some(loop_brace) = active_loop {
                let inside_loop =
                    current_tick >= loop_brace.start_tick && current_tick < loop_brace.end_tick;
                if inside_loop && step_end >= loop_brace.end_tick {
                    let to_end = loop_brace.end_tick.saturating_sub(current_tick);
                    remaining = remaining.saturating_sub(to_end);
                    current_tick = loop_brace.start_tick;
                    wrap_count = wrap_count.saturating_add(1);
                    reason = PlayheadWrapReason::CycleBraceWrap;
                    continue;
                }
                if !inside_loop && current_tick >= loop_brace.end_tick {
                    crossed_brace_exit = true;
                    reason = PlayheadWrapReason::PostCycleExit;
                }
            }

            if let Some(skip_brace) = active_skip {
                let enters =
                    skip_brace.start_tick >= current_tick && skip_brace.start_tick < step_end;
                if enters {
                    let consumed = skip_brace.start_tick.saturating_sub(current_tick);
                    remaining = remaining.saturating_sub(consumed);
                    current_tick = skip_brace.end_tick;
                    reason = PlayheadWrapReason::SkipRangeJump;
                    continue;
                }
            }

            if let Some((skip_id, skip_range)) =
                self.find_skip_crossed_forward(current_tick, step_end)
            {
                let consumed = skip_range.start_tick.saturating_sub(current_tick);
                remaining = remaining.saturating_sub(consumed);
                current_tick = skip_range.end_tick;
                if !skipped_ids.contains(&skip_id) {
                    skipped_ids.push(skip_id);
                }
                reason = PlayheadWrapReason::SkipRangeJump;
                continue;
            }

            current_tick = step_end;
            break;
        }

        if current_tick > self.max_timeline_ticks {
            current_tick = self.max_timeline_ticks;
            reason = PlayheadWrapReason::TimelineEndClamp;
        }

        Ok(PlayheadStepResult {
            from_tick,
            raw_target_tick: raw_target,
            resolved_tick: current_tick,
            wrap_count,
            skipped_ids,
            reason,
            crossed_brace_exit,
        })
    }

    fn advance_reverse(
        &self,
        from_tick: u64,
        delta_ticks: u64,
    ) -> Result<PlayheadStepResult, CycleSkipError> {
        let raw_target = from_tick.saturating_sub(delta_ticks);

        if !self.enabled {
            return Ok(PlayheadStepResult {
                from_tick,
                raw_target_tick: raw_target,
                resolved_tick: raw_target,
                wrap_count: 0,
                skipped_ids: Vec::new(),
                reason: PlayheadWrapReason::NormalAdvance,
                crossed_brace_exit: false,
            });
        }

        let mut current_tick = from_tick;
        let mut remaining = delta_ticks;
        let mut wrap_count: u32 = 0;
        let mut skipped_ids = Vec::new();
        let mut reason = PlayheadWrapReason::NormalAdvance;

        let active_loop = self
            .active_cycle
            .filter(|r| r.polarity == CyclePolarity::NormalLoop);
        let active_skip = self
            .active_cycle
            .filter(|r| r.polarity == CyclePolarity::SkipRange);

        for _ in 0..MAX_WRAP_ITERATIONS {
            if let Some(skip_brace) = active_skip {
                if current_tick > skip_brace.start_tick && current_tick < skip_brace.end_tick {
                    current_tick = skip_brace.start_tick;
                    reason = PlayheadWrapReason::SkipRangeJump;
                    continue;
                }
            }

            if let Some((skip_id, skip_range)) = self.find_skip_containing(current_tick) {
                if current_tick > skip_range.start_tick {
                    current_tick = skip_range.start_tick;
                    if !skipped_ids.contains(&skip_id) {
                        skipped_ids.push(skip_id);
                    }
                    reason = PlayheadWrapReason::SkipRangeJump;
                    continue;
                }
            }

            if remaining == 0 {
                break;
            }

            let step_end = current_tick.saturating_sub(remaining);

            if let Some(loop_brace) = active_loop {
                let inside_loop =
                    current_tick > loop_brace.start_tick && current_tick <= loop_brace.end_tick;
                if inside_loop && step_end <= loop_brace.start_tick {
                    let to_start = current_tick.saturating_sub(loop_brace.start_tick);
                    remaining = remaining.saturating_sub(to_start);
                    current_tick = loop_brace.end_tick;
                    wrap_count = wrap_count.saturating_add(1);
                    reason = PlayheadWrapReason::CycleBraceWrap;
                    continue;
                }
            }

            if let Some(skip_brace) = active_skip {
                let enters = skip_brace.end_tick <= current_tick && skip_brace.end_tick > step_end;
                if enters {
                    let consumed = current_tick.saturating_sub(skip_brace.end_tick);
                    remaining = remaining.saturating_sub(consumed);
                    current_tick = skip_brace.start_tick;
                    reason = PlayheadWrapReason::SkipRangeJump;
                    continue;
                }
            }

            if let Some((skip_id, skip_range)) =
                self.find_skip_crossed_reverse(current_tick, step_end)
            {
                let consumed = current_tick.saturating_sub(skip_range.end_tick);
                remaining = remaining.saturating_sub(consumed);
                current_tick = skip_range.start_tick;
                if !skipped_ids.contains(&skip_id) {
                    skipped_ids.push(skip_id);
                }
                reason = PlayheadWrapReason::SkipRangeJump;
                continue;
            }

            current_tick = step_end;
            remaining = 0;
            break;
        }

        if remaining > 0 {
            reason = PlayheadWrapReason::SkipRangeBoundaryClamp;
        }

        Ok(PlayheadStepResult {
            from_tick,
            raw_target_tick: raw_target,
            resolved_tick: current_tick,
            wrap_count,
            skipped_ids,
            reason,
            crossed_brace_exit: false,
        })
    }

    pub fn effective_cycle_span(&self) -> u64 {
        let Some(active) = self.active_cycle else {
            return 0;
        };
        if active.polarity != CyclePolarity::NormalLoop {
            return 0;
        }
        let mut overlapped: u64 = 0;
        for skip in self.skip_ranges.values() {
            overlapped = overlapped.saturating_add(active.overlap_span(skip));
        }
        active.duration_ticks().saturating_sub(overlapped)
    }

    pub fn snapshot_digest(&self) -> BraceSnapshotDigest {
        let mut skip_ids = BTreeSet::new();
        let mut total_skipped_ticks: u64 = 0;
        for (id, range) in &self.skip_ranges {
            skip_ids.insert(*id);
            total_skipped_ticks = total_skipped_ticks.saturating_add(range.duration_ticks());
        }
        BraceSnapshotDigest {
            enabled: self.enabled,
            active_cycle: self.active_cycle,
            skip_count: self.skip_ranges.len(),
            skip_ids,
            total_skipped_ticks,
            effective_cycle_span: self.effective_cycle_span(),
        }
    }
}

#[cfg(test)]
mod tests;
