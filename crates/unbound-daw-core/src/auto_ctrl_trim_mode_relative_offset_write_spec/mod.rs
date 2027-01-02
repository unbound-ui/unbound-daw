use core::fmt;
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TrimAutomationMode {
    Read,
    TrimTouch,
    TrimLatch,
    TrimWrite,
}

impl TrimAutomationMode {
    pub fn is_trim_writing(self) -> bool {
        !matches!(self, Self::Read)
    }

    pub fn returns_to_zero_on_release(self) -> bool {
        matches!(self, Self::TrimTouch)
    }

    pub fn requires_latch_hold(self) -> bool {
        matches!(self, Self::TrimLatch | Self::TrimWrite)
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Read => "只读模式",
            Self::TrimTouch => "微调触控模式",
            Self::TrimLatch => "微调锁定模式",
            Self::TrimWrite => "微调覆写模式",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverlayMergeMode {
    AdditiveLinear,
    MultiplicativeGain,
    DecibelAdditive,
}

#[derive(Debug, Clone, PartialEq)]
pub enum TrimSpecError {
    InvalidRange { detail: String },
    NonFiniteValue { field: &'static str, value: f64 },
    EmptyBaseEnvelope,
    InvalidTickOrder { start_tick: u64, end_tick: u64 },
    ModeDoesNotAllowWrite { mode: TrimAutomationMode },
    NoOffsetRecorded,
    AllZeroOffset,
    InvalidPolicy { detail: String },
    TooManyCommitPoints { count: usize, limit: usize },
    PassNotActive,
}

impl fmt::Display for TrimSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidRange { detail } => write!(f, "参数值范围非法：{detail}"),
            Self::NonFiniteValue { field, value } => {
                write!(f, "字段“{field}”包含非有限数值：{value}")
            }
            Self::EmptyBaseEnvelope => write!(f, "底层绝对包络为空，无法执行相对微调叠加"),
            Self::InvalidTickOrder {
                start_tick,
                end_tick,
            } => write!(f, "时间范围非法：起始刻 {start_tick} 大于结束刻 {end_tick}"),
            Self::ModeDoesNotAllowWrite { mode } => {
                write!(f, "当前自动化模式“{}”不允许写入相对微调", mode.label_zh())
            }
            Self::NoOffsetRecorded => write!(f, "当前微调通道未记录任何相对偏移点"),
            Self::AllZeroOffset => write!(f, "所有相对偏移均为零，已拒绝空提交"),
            Self::InvalidPolicy { detail } => write!(f, "合并提交策略非法：{detail}"),
            Self::TooManyCommitPoints { count, limit } => {
                write!(f, "提交点数超出上限：当前 {count}，上限 {limit}")
            }
            Self::PassNotActive => write!(f, "当前微调写入通道未处于激活状态"),
        }
    }
}

impl Error for TrimSpecError {}

fn ensure_finite(field: &'static str, value: f64) -> Result<f64, TrimSpecError> {
    if value.is_finite() {
        Ok(value)
    } else {
        Err(TrimSpecError::NonFiniteValue { field, value })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ValueRangeSpec {
    pub min_value: f64,
    pub max_value: f64,
    pub default_value: f64,
    pub epsilon: f64,
}

impl ValueRangeSpec {
    pub fn new(
        min_value: f64,
        max_value: f64,
        default_value: f64,
        epsilon: f64,
    ) -> Result<Self, TrimSpecError> {
        ensure_finite("min_value", min_value)?;
        ensure_finite("max_value", max_value)?;
        ensure_finite("default_value", default_value)?;
        ensure_finite("epsilon", epsilon)?;

        if min_value >= max_value {
            return Err(TrimSpecError::InvalidRange {
                detail: format!("最小值 {min_value} 必须小于最大值 {max_value}"),
            });
        }
        if default_value < min_value || default_value > max_value {
            return Err(TrimSpecError::InvalidRange {
                detail: format!(
                    "默认值 {default_value} 必须位于 [{min_value}, {max_value}] 区间内"
                ),
            });
        }
        if epsilon <= 0.0 {
            return Err(TrimSpecError::InvalidRange {
                detail: format!("容差阈值 {epsilon} 必须大于零"),
            });
        }

        Ok(Self {
            min_value,
            max_value,
            default_value,
            epsilon,
        })
    }

    pub fn normalized() -> Result<Self, TrimSpecError> {
        Self::new(0.0, 1.0, 0.5, 1e-6)
    }

    pub fn decibel_fader() -> Result<Self, TrimSpecError> {
        Self::new(-96.0, 12.0, 0.0, 1e-4)
    }

    pub fn clamp_and_track(self, raw: f64) -> Result<ClampedSample, TrimSpecError> {
        ensure_finite("raw_value", raw)?;
        let clamped_low = raw < self.min_value;
        let clamped_high = raw > self.max_value;
        let value = raw.clamp(self.min_value, self.max_value);
        let overflow_delta = raw - value;
        Ok(ClampedSample {
            value,
            was_clamped: clamped_low || clamped_high,
            clamped_low,
            clamped_high,
            overflow_delta,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ClampedSample {
    pub value: f64,
    pub was_clamped: bool,
    pub clamped_low: bool,
    pub clamped_high: bool,
    pub overflow_delta: f64,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct AbsoluteEnvelope {
    points: BTreeMap<u64, f64>,
}

impl AbsoluteEnvelope {
    pub fn new() -> Self {
        Self {
            points: BTreeMap::new(),
        }
    }

    pub fn from_points(
        raw_points: BTreeMap<u64, f64>,
        range: ValueRangeSpec,
    ) -> Result<(Self, usize), TrimSpecError> {
        let mut points = BTreeMap::new();
        let mut clamped_count = 0usize;
        for (tick, raw_value) in raw_points {
            let clamped = range.clamp_and_track(raw_value)?;
            if clamped.was_clamped {
                clamped_count += 1;
            }
            points.insert(tick, clamped.value);
        }
        Ok((Self { points }, clamped_count))
    }

    pub fn len(&self) -> usize {
        self.points.len()
    }

    pub fn is_empty(&self) -> bool {
        self.points.is_empty()
    }

    pub fn points(&self) -> &BTreeMap<u64, f64> {
        &self.points
    }

    pub fn upsert_point(
        &mut self,
        tick: u64,
        raw_value: f64,
        range: ValueRangeSpec,
    ) -> Result<ClampedSample, TrimSpecError> {
        let clamped = range.clamp_and_track(raw_value)?;
        self.points.insert(tick, clamped.value);
        Ok(clamped)
    }

    pub fn sample_at(&self, tick: u64) -> Result<f64, TrimSpecError> {
        let Some((&first_tick, &first_val)) = self.points.first_key_value() else {
            return Err(TrimSpecError::EmptyBaseEnvelope);
        };
        if tick <= first_tick {
            return Ok(first_val);
        }
        if let Some((&last_tick, &last_val)) = self.points.last_key_value()
            && tick >= last_tick
        {
            return Ok(last_val);
        }
        if let Some(&exact) = self.points.get(&tick) {
            return Ok(exact);
        }

        let prev = self.points.range(..tick).next_back();
        let next = self.points.range(tick..).next();
        match (prev, next) {
            (Some((&t0, &v0)), Some((&t1, &v1))) if t1 > t0 => {
                let ratio = (tick - t0) as f64 / (t1 - t0) as f64;
                Ok(v0 + (v1 - v0) * ratio)
            }
            (Some((_, &v0)), _) => Ok(v0),
            (_, Some((_, &v1))) => Ok(v1),
            (None, None) => Err(TrimSpecError::EmptyBaseEnvelope),
        }
    }

    pub fn snapshot_span(&self, start_tick: u64, end_tick: u64) -> UndoSnapshot {
        let mut prior_points = BTreeMap::new();
        for (&tick, &value) in self.points.range(start_tick..=end_tick) {
            prior_points.insert(tick, Some(value));
        }
        UndoSnapshot {
            start_tick,
            end_tick,
            prior_points,
        }
    }

    pub fn apply_merged_points(&mut self, merged: &BTreeMap<u64, f64>) {
        for (&tick, &value) in merged {
            self.points.insert(tick, value);
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct UndoSnapshot {
    pub start_tick: u64,
    pub end_tick: u64,
    pub prior_points: BTreeMap<u64, Option<f64>>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TrimOffsetBuffer {
    mode: TrimAutomationMode,
    active: bool,
    touching: bool,
    latched: bool,
    start_tick: u64,
    last_tick: u64,
    current_offset: f64,
    offsets: BTreeMap<u64, f64>,
}

impl TrimOffsetBuffer {
    pub fn begin_pass(mode: TrimAutomationMode, start_tick: u64) -> Result<Self, TrimSpecError> {
        if !mode.is_trim_writing() {
            return Err(TrimSpecError::ModeDoesNotAllowWrite { mode });
        }
        Ok(Self {
            mode,
            active: true,
            touching: false,
            latched: false,
            start_tick,
            last_tick: start_tick,
            current_offset: 0.0,
            offsets: BTreeMap::new(),
        })
    }

    pub fn mode(&self) -> TrimAutomationMode {
        self.mode
    }

    pub fn is_active(&self) -> bool {
        self.active
    }

    pub fn is_touching(&self) -> bool {
        self.touching
    }

    pub fn is_latched(&self) -> bool {
        self.latched
    }

    pub fn start_tick(&self) -> u64 {
        self.start_tick
    }

    pub fn last_tick(&self) -> u64 {
        self.last_tick
    }

    pub fn current_offset(&self) -> f64 {
        self.current_offset
    }

    pub fn offsets(&self) -> &BTreeMap<u64, f64> {
        &self.offsets
    }

    pub fn touch_offset(&mut self, tick: u64, offset_delta: f64) -> Result<(), TrimSpecError> {
        if !self.active {
            return Err(TrimSpecError::PassNotActive);
        }
        if tick < self.start_tick {
            return Err(TrimSpecError::InvalidTickOrder {
                start_tick: self.start_tick,
                end_tick: tick,
            });
        }
        ensure_finite("offset_delta", offset_delta)?;
        self.touching = true;
        self.last_tick = self.last_tick.max(tick);
        self.current_offset = offset_delta;
        self.offsets.insert(tick, offset_delta);
        Ok(())
    }

    pub fn release_touch(&mut self, tick: u64) -> Result<(), TrimSpecError> {
        if !self.active {
            return Err(TrimSpecError::PassNotActive);
        }
        if tick < self.start_tick {
            return Err(TrimSpecError::InvalidTickOrder {
                start_tick: self.start_tick,
                end_tick: tick,
            });
        }
        self.touching = false;
        self.last_tick = self.last_tick.max(tick);
        if self.mode.returns_to_zero_on_release() {
            self.current_offset = 0.0;
            self.latched = false;
            self.offsets.insert(tick, 0.0);
        } else if self.mode.requires_latch_hold() {
            self.latched = true;
            self.offsets.insert(tick, self.current_offset);
        }
        Ok(())
    }

    pub fn sample_offset_at(&self, tick: u64) -> f64 {
        if let Some(&exact) = self.offsets.get(&tick) {
            return exact;
        }
        let prev = self.offsets.range(..tick).next_back();
        let next = self.offsets.range(tick..).next();
        match (prev, next) {
            (Some((&t0, &v0)), Some((&t1, &v1))) if t1 > t0 => {
                if self.mode.requires_latch_hold() {
                    v0
                } else {
                    let ratio = (tick - t0) as f64 / (t1 - t0) as f64;
                    v0 + (v1 - v0) * ratio
                }
            }
            (Some((_, &v0)), None) => {
                if self.mode.requires_latch_hold() {
                    v0
                } else {
                    0.0
                }
            }
            (None, _) => 0.0,
            (Some((_, &v0)), Some(_)) => v0,
        }
    }

    pub fn finish_pass(&mut self) {
        self.active = false;
        self.touching = false;
    }

    pub fn clear(&mut self) {
        self.offsets.clear();
        self.current_offset = 0.0;
        self.touching = false;
        self.latched = false;
        self.last_tick = self.start_tick;
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OverlayPointResult {
    pub tick: u64,
    pub base_value: f64,
    pub offset_delta: f64,
    pub unclamped_value: f64,
    pub final_value: f64,
    pub was_clamped: bool,
    pub clamped_low: bool,
    pub clamped_high: bool,
    pub overflow_delta: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TrimOverlayPlan {
    pub start_tick: u64,
    pub end_tick: u64,
    pub merge_mode: OverlayMergeMode,
    pub points: Vec<OverlayPointResult>,
    pub clamped_low_count: usize,
    pub clamped_high_count: usize,
    pub max_overflow_abs: f64,
    pub touches_boundary: bool,
}

impl TrimOverlayPlan {
    pub fn evaluate(
        base: &AbsoluteEnvelope,
        pass: &TrimOffsetBuffer,
        range: ValueRangeSpec,
        merge_mode: OverlayMergeMode,
    ) -> Result<Self, TrimSpecError> {
        if base.is_empty() {
            return Err(TrimSpecError::EmptyBaseEnvelope);
        }
        if pass.offsets().is_empty() {
            return Err(TrimSpecError::NoOffsetRecorded);
        }
        let start_tick = pass.start_tick();
        let end_tick = pass.last_tick();
        if start_tick > end_tick {
            return Err(TrimSpecError::InvalidTickOrder {
                start_tick,
                end_tick,
            });
        }

        let mut tick_grid = BTreeSet::new();
        tick_grid.insert(start_tick);
        tick_grid.insert(end_tick);
        for (&tick, _) in base.points().range(start_tick..=end_tick) {
            tick_grid.insert(tick);
        }
        for (&tick, _) in pass.offsets() {
            if tick >= start_tick && tick <= end_tick {
                tick_grid.insert(tick);
            }
        }

        let mut results = Vec::with_capacity(tick_grid.len());
        let mut clamped_low_count = 0usize;
        let mut clamped_high_count = 0usize;
        let mut max_overflow_abs = 0.0_f64;

        for tick in tick_grid {
            let base_value = base.sample_at(tick)?;
            let offset_delta = pass.sample_offset_at(tick);
            let unclamped_value = match merge_mode {
                OverlayMergeMode::AdditiveLinear | OverlayMergeMode::DecibelAdditive => {
                    base_value + offset_delta
                }
                OverlayMergeMode::MultiplicativeGain => base_value * (1.0 + offset_delta),
            };
            let clamped = range.clamp_and_track(unclamped_value)?;
            if clamped.clamped_low {
                clamped_low_count += 1;
            }
            if clamped.clamped_high {
                clamped_high_count += 1;
            }
            max_overflow_abs = max_overflow_abs.max(clamped.overflow_delta.abs());

            results.push(OverlayPointResult {
                tick,
                base_value,
                offset_delta,
                unclamped_value,
                final_value: clamped.value,
                was_clamped: clamped.was_clamped,
                clamped_low: clamped.clamped_low,
                clamped_high: clamped.clamped_high,
                overflow_delta: clamped.overflow_delta,
            });
        }

        Ok(Self {
            start_tick,
            end_tick,
            merge_mode,
            points: results,
            clamped_low_count,
            clamped_high_count,
            max_overflow_abs,
            touches_boundary: clamped_low_count > 0 || clamped_high_count > 0,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TrimCommitPolicy {
    pub coalesce_tolerance: f64,
    pub min_tick_spacing: u64,
    pub preserve_endpoints: bool,
    pub keep_clamped_peaks: bool,
    pub reject_if_all_zero_offset: bool,
    pub max_commit_points: usize,
}

impl TrimCommitPolicy {
    pub fn validate(self) -> Result<Self, TrimSpecError> {
        ensure_finite("coalesce_tolerance", self.coalesce_tolerance)?;
        if self.coalesce_tolerance < 0.0 {
            return Err(TrimSpecError::InvalidPolicy {
                detail: format!("合并容差 {} 不能为负数", self.coalesce_tolerance),
            });
        }
        if self.max_commit_points == 0 {
            return Err(TrimSpecError::InvalidPolicy {
                detail: "最大提交点数上限必须大于零".to_string(),
            });
        }
        Ok(self)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TrimCommitReceipt {
    pub commit_id: u64,
    pub mode: TrimAutomationMode,
    pub merge_mode: OverlayMergeMode,
    pub start_tick: u64,
    pub end_tick: u64,
    pub evaluated_points: usize,
    pub committed_points: usize,
    pub coalesced_removed_points: usize,
    pub clamped_low_count: usize,
    pub clamped_high_count: usize,
    pub max_overflow_abs: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TrimCommitResult {
    pub updated_envelope: AbsoluteEnvelope,
    pub receipt: TrimCommitReceipt,
    pub undo_snapshot: UndoSnapshot,
}

fn is_collinear_within_tolerance(
    prev: OverlayPointResult,
    curr: OverlayPointResult,
    next: OverlayPointResult,
    tolerance: f64,
) -> bool {
    if next.tick <= prev.tick {
        return false;
    }
    let ratio = (curr.tick - prev.tick) as f64 / (next.tick - prev.tick) as f64;
    let interp = prev.final_value + (next.final_value - prev.final_value) * ratio;
    (curr.final_value - interp).abs() <= tolerance
}

fn coalesce_overlay_points(
    points: &[OverlayPointResult],
    policy: TrimCommitPolicy,
) -> BTreeMap<u64, f64> {
    let mut kept = BTreeMap::new();
    if points.is_empty() {
        return kept;
    }

    let last_idx = points.len() - 1;
    let mut prev_kept_idx = 0usize;
    let mut prev_kept_tick = points[0].tick;

    if policy.preserve_endpoints || points.len() == 1 {
        kept.insert(points[0].tick, points[0].final_value);
    }

    for idx in 1..last_idx {
        let curr = points[idx];
        let must_keep_clamp = policy.keep_clamped_peaks && curr.was_clamped;
        if must_keep_clamp {
            kept.insert(curr.tick, curr.final_value);
            prev_kept_idx = idx;
            prev_kept_tick = curr.tick;
            continue;
        }
        if curr.tick.saturating_sub(prev_kept_tick) < policy.min_tick_spacing {
            continue;
        }
        let next = points[idx + 1];
        if !is_collinear_within_tolerance(
            points[prev_kept_idx],
            curr,
            next,
            policy.coalesce_tolerance,
        ) {
            kept.insert(curr.tick, curr.final_value);
            prev_kept_idx = idx;
            prev_kept_tick = curr.tick;
        }
    }

    if last_idx > 0 && policy.preserve_endpoints {
        kept.insert(points[last_idx].tick, points[last_idx].final_value);
    } else if last_idx > 0 {
        let last = points[last_idx];
        if !kept.contains_key(&last.tick)
            && (last.tick.saturating_sub(prev_kept_tick) >= policy.min_tick_spacing
                || (policy.keep_clamped_peaks && last.was_clamped))
        {
            kept.insert(last.tick, last.final_value);
        }
    }

    kept
}

pub fn commit_trim_pass(
    base: &AbsoluteEnvelope,
    pass: &TrimOffsetBuffer,
    range: ValueRangeSpec,
    merge_mode: OverlayMergeMode,
    policy: TrimCommitPolicy,
    commit_id: u64,
) -> Result<TrimCommitResult, TrimSpecError> {
    policy.validate()?;
    let plan = TrimOverlayPlan::evaluate(base, pass, range, merge_mode)?;

    if policy.reject_if_all_zero_offset
        && plan
            .points
            .iter()
            .all(|pt| pt.offset_delta.abs() <= range.epsilon)
    {
        return Err(TrimSpecError::AllZeroOffset);
    }

    let merged = coalesce_overlay_points(&plan.points, policy);
    if merged.len() > policy.max_commit_points {
        return Err(TrimSpecError::TooManyCommitPoints {
            count: merged.len(),
            limit: policy.max_commit_points,
        });
    }

    let mut undo_snapshot = base.snapshot_span(plan.start_tick, plan.end_tick);
    for &tick in merged.keys() {
        undo_snapshot
            .prior_points
            .entry(tick)
            .or_insert_with(|| base.points().get(&tick).copied());
    }

    let mut updated_envelope = base.clone();
    updated_envelope.apply_merged_points(&merged);

    let evaluated_points = plan.points.len();
    let committed_points = merged.len();
    let coalesced_removed_points = evaluated_points.saturating_sub(committed_points);

    Ok(TrimCommitResult {
        updated_envelope,
        receipt: TrimCommitReceipt {
            commit_id,
            mode: pass.mode(),
            merge_mode,
            start_tick: plan.start_tick,
            end_tick: plan.end_tick,
            evaluated_points,
            committed_points,
            coalesced_removed_points,
            clamped_low_count: plan.clamped_low_count,
            clamped_high_count: plan.clamped_high_count,
            max_overflow_abs: plan.max_overflow_abs,
        },
        undo_snapshot,
    })
}

pub fn rollback_commit(
    envelope: &AbsoluteEnvelope,
    undo_snapshot: &UndoSnapshot,
) -> AbsoluteEnvelope {
    let mut restored = envelope.clone();
    let ticks_in_span: Vec<u64> = restored
        .points
        .range(undo_snapshot.start_tick..=undo_snapshot.end_tick)
        .map(|(&tick, _)| tick)
        .collect();
    for tick in ticks_in_span {
        restored.points.remove(&tick);
    }
    for (&tick, &prior) in &undo_snapshot.prior_points {
        if let Some(value) = prior {
            restored.points.insert(tick, value);
        } else {
            restored.points.remove(&tick);
        }
    }
    restored
}

#[cfg(test)]
mod tests;
