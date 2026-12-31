use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MAX_LANE_POINTS: usize = 8192;
const MAX_TRIM_PASSES: usize = 256;
const MAX_SNAPSHOTS: usize = 128;
const MAX_ABS_DELTA: f64 = 120.0;
const SUBNORMAL_FLUSH_EPS: f64 = 1e-24;
const DEFAULT_MERGE_EPSILON: f64 = 1e-6;
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TrimPassError {
    EmptyLane,
    InvalidTimeRange,
    InvalidDelta,
    InvalidBounds,
    InvalidPoint,
    InvalidEpsilon,
    PassLimitExceeded,
    PointLimitExceeded,
    SnapshotLimitExceeded,
    SnapshotNotFound,
    SnapshotIdMismatch,
    TrackMismatch,
    UnsortedPoints,
    DuplicatePassId,
    PassNotFound,
    FingerprintMismatch,
}

impl fmt::Display for TrimPassError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let message = match self {
            Self::EmptyLane => "基础自动化通道不能为空",
            Self::InvalidTimeRange => "修剪时间区间非法，起点不能大于终点",
            Self::InvalidDelta => "修剪偏移值必须为有限数值且处于允许范围内",
            Self::InvalidBounds => "参数值域上下界非法，必须为有限数值且下界不大于上界",
            Self::InvalidPoint => "自动化关键点数值必须为有限数值",
            Self::InvalidEpsilon => "合并抽稀误差阈值必须为有限非负数值",
            Self::PassLimitExceeded => "修剪叠加层数量超过上限",
            Self::PointLimitExceeded => "自动化关键点数量超过上限",
            Self::SnapshotLimitExceeded => "回滚快照数量超过上限",
            Self::SnapshotNotFound => "未找到指定编号的回滚快照",
            Self::SnapshotIdMismatch => "回滚快照与当前轨道或参数标识不匹配",
            Self::TrackMismatch => "修剪叠加层与当前轨道或参数标识不匹配",
            Self::UnsortedPoints => "关键点时间戳必须按严格递增顺序排列",
            Self::DuplicatePassId => "修剪叠加层编号重复",
            Self::PassNotFound => "未找到指定编号的修剪叠加层",
            Self::FingerprintMismatch => "回滚校验指纹不一致，无法确认无损恢复",
        };
        f.write_str(message)
    }
}

impl Error for TrimPassError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrimCurveMode {
    Step,
    Linear,
    Smooth,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrimCombineMode {
    Additive,
    Multiplicative,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrimPassState {
    Active,
    Bypassed,
    Committed,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AutoPoint {
    pub time_tick: u64,
    pub value: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TrimDeltaPoint {
    pub time_tick: u64,
    pub delta: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TrimRange {
    pub start_tick: u64,
    pub end_tick: u64,
}

impl TrimRange {
    pub fn new(start_tick: u64, end_tick: u64) -> Result<Self, TrimPassError> {
        if start_tick > end_tick {
            return Err(TrimPassError::InvalidTimeRange);
        }
        Ok(Self {
            start_tick,
            end_tick,
        })
    }

    pub fn contains(&self, tick: u64) -> bool {
        tick >= self.start_tick && tick <= self.end_tick
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ParameterBounds {
    pub min_value: f64,
    pub max_value: f64,
}

impl ParameterBounds {
    pub fn new(min_value: f64, max_value: f64) -> Result<Self, TrimPassError> {
        if !min_value.is_finite() || !max_value.is_finite() || min_value > max_value {
            return Err(TrimPassError::InvalidBounds);
        }
        Ok(Self {
            min_value,
            max_value,
        })
    }

    pub fn clamp_with_flag(&self, value: f64) -> (f64, bool) {
        let safe = flush_finite(value);
        if safe < self.min_value {
            (self.min_value, true)
        } else if safe > self.max_value {
            (self.max_value, true)
        } else {
            (safe, false)
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TrimPass {
    pub pass_id: u64,
    pub track_id: u64,
    pub param_id: u64,
    pub range: TrimRange,
    pub curve_mode: TrimCurveMode,
    pub combine_mode: TrimCombineMode,
    pub state: TrimPassState,
    pub points: Vec<TrimDeltaPoint>,
}

impl TrimPass {
    pub fn new(
        pass_id: u64,
        track_id: u64,
        param_id: u64,
        range: TrimRange,
        curve_mode: TrimCurveMode,
        combine_mode: TrimCombineMode,
        points: Vec<TrimDeltaPoint>,
    ) -> Result<Self, TrimPassError> {
        let pass = Self {
            pass_id,
            track_id,
            param_id,
            range,
            curve_mode,
            combine_mode,
            state: TrimPassState::Active,
            points,
        };
        pass.validate()?;
        Ok(pass)
    }

    pub fn validate(&self) -> Result<(), TrimPassError> {
        if self.range.start_tick > self.range.end_tick {
            return Err(TrimPassError::InvalidTimeRange);
        }
        if self.points.is_empty() {
            return Err(TrimPassError::EmptyLane);
        }
        if self.points.len() > MAX_LANE_POINTS {
            return Err(TrimPassError::PointLimitExceeded);
        }
        let mut prev_tick: Option<u64> = None;
        for pt in &self.points {
            if !pt.delta.is_finite() || pt.delta.abs() > MAX_ABS_DELTA {
                return Err(TrimPassError::InvalidDelta);
            }
            if !self.range.contains(pt.time_tick) {
                return Err(TrimPassError::InvalidTimeRange);
            }
            if let Some(prev) = prev_tick
                && pt.time_tick <= prev
            {
                return Err(TrimPassError::UnsortedPoints);
            }
            prev_tick = Some(pt.time_tick);
        }
        Ok(())
    }

    pub fn evaluate_at(&self, tick: u64) -> f64 {
        if self.state != TrimPassState::Active || !self.range.contains(tick) {
            return 0.0;
        }
        let Some(first) = self.points.first() else {
            return 0.0;
        };
        let Some(last) = self.points.last() else {
            return 0.0;
        };
        if tick <= first.time_tick {
            return flush_finite(first.delta);
        }
        if tick >= last.time_tick {
            return flush_finite(last.delta);
        }
        let idx = self.points.partition_point(|pt| pt.time_tick <= tick);
        if idx == 0 {
            return flush_finite(first.delta);
        }
        let left = self.points[idx - 1];
        if left.time_tick == tick {
            return flush_finite(left.delta);
        }
        let right = self.points[idx];
        let span = right.time_tick.saturating_sub(left.time_tick);
        if span == 0 {
            return flush_finite(left.delta);
        }
        let t = tick.saturating_sub(left.time_tick) as f64 / span as f64;
        interpolate_value(left.delta, right.delta, t, self.curve_mode)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RollbackSnapshot {
    pub snapshot_id: u64,
    pub track_id: u64,
    pub param_id: u64,
    pub base_points: Vec<AutoPoint>,
    pub pass_ids: BTreeSet<u64>,
    pub fingerprint: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CoalesceReport {
    pub merged_pass_count: usize,
    pub input_point_count: usize,
    pub output_point_count: usize,
    pub clamped_point_count: usize,
    pub removed_redundant_count: usize,
    pub snapshot_id: u64,
    pub fingerprint_before: u64,
    pub fingerprint_after: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TrimSession {
    pub track_id: u64,
    pub param_id: u64,
    pub bounds: ParameterBounds,
    pub base_lane: Vec<AutoPoint>,
    pub passes: BTreeMap<u64, TrimPass>,
    pub snapshots: BTreeMap<u64, RollbackSnapshot>,
    next_snapshot_id: u64,
}

impl TrimSession {
    pub fn new(
        track_id: u64,
        param_id: u64,
        bounds: ParameterBounds,
        base_lane: Vec<AutoPoint>,
    ) -> Result<Self, TrimPassError> {
        validate_lane(&base_lane, bounds)?;
        Ok(Self {
            track_id,
            param_id,
            bounds,
            base_lane,
            passes: BTreeMap::new(),
            snapshots: BTreeMap::new(),
            next_snapshot_id: 1,
        })
    }

    pub fn add_pass(&mut self, pass: TrimPass) -> Result<(), TrimPassError> {
        pass.validate()?;
        if pass.track_id != self.track_id || pass.param_id != self.param_id {
            return Err(TrimPassError::TrackMismatch);
        }
        if self.passes.len() >= MAX_TRIM_PASSES {
            return Err(TrimPassError::PassLimitExceeded);
        }
        if self.passes.contains_key(&pass.pass_id) {
            return Err(TrimPassError::DuplicatePassId);
        }
        self.passes.insert(pass.pass_id, pass);
        Ok(())
    }

    pub fn set_pass_state(
        &mut self,
        pass_id: u64,
        state: TrimPassState,
    ) -> Result<(), TrimPassError> {
        let Some(pass) = self.passes.get_mut(&pass_id) else {
            return Err(TrimPassError::PassNotFound);
        };
        pass.state = state;
        Ok(())
    }

    pub fn remove_pass(&mut self, pass_id: u64) -> Result<TrimPass, TrimPassError> {
        self.passes
            .remove(&pass_id)
            .ok_or(TrimPassError::PassNotFound)
    }

    pub fn active_pass_count(&self) -> usize {
        self.passes
            .values()
            .filter(|pass| pass.state == TrimPassState::Active)
            .count()
    }

    pub fn evaluate_base(&self, tick: u64) -> f64 {
        let Some(first) = self.base_lane.first() else {
            return self.bounds.min_value;
        };
        let Some(last) = self.base_lane.last() else {
            return self.bounds.min_value;
        };
        if tick <= first.time_tick {
            return flush_finite(first.value);
        }
        if tick >= last.time_tick {
            return flush_finite(last.value);
        }
        let idx = self.base_lane.partition_point(|pt| pt.time_tick <= tick);
        if idx == 0 {
            return flush_finite(first.value);
        }
        let left = self.base_lane[idx - 1];
        if left.time_tick == tick {
            return flush_finite(left.value);
        }
        let right = self.base_lane[idx];
        let span = right.time_tick.saturating_sub(left.time_tick);
        if span == 0 {
            return flush_finite(left.value);
        }
        let t = tick.saturating_sub(left.time_tick) as f64 / span as f64;
        interpolate_value(left.value, right.value, t, TrimCurveMode::Linear)
    }

    pub fn evaluate_effective(&self, tick: u64) -> (f64, bool) {
        let mut current = self.evaluate_base(tick);
        let mut clamped_any = false;
        for pass in self.passes.values() {
            if pass.state != TrimPassState::Active || !pass.range.contains(tick) {
                continue;
            }
            let delta = pass.evaluate_at(tick);
            let combined = match pass.combine_mode {
                TrimCombineMode::Additive => current + delta,
                TrimCombineMode::Multiplicative => current * (1.0 + delta),
            };
            let (clamped, did_clamp) = self.bounds.clamp_with_flag(combined);
            current = clamped;
            if did_clamp {
                clamped_any = true;
            }
        }
        let (final_value, final_clamp) = self.bounds.clamp_with_flag(current);
        (final_value, clamped_any || final_clamp)
    }

    pub fn create_snapshot(&mut self) -> Result<u64, TrimPassError> {
        if self.snapshots.len() >= MAX_SNAPSHOTS {
            return Err(TrimPassError::SnapshotLimitExceeded);
        }
        let snapshot_id = self.next_snapshot_id;
        self.next_snapshot_id = self.next_snapshot_id.saturating_add(1);
        let pass_ids: BTreeSet<u64> = self.passes.keys().copied().collect();
        let fingerprint = fingerprint_state(&self.base_lane, &pass_ids);
        let snapshot = RollbackSnapshot {
            snapshot_id,
            track_id: self.track_id,
            param_id: self.param_id,
            base_points: self.base_lane.clone(),
            pass_ids,
            fingerprint,
        };
        self.snapshots.insert(snapshot_id, snapshot);
        Ok(snapshot_id)
    }

    pub fn coalesce_active_passes_default(&mut self) -> Result<CoalesceReport, TrimPassError> {
        self.coalesce_active_passes(DEFAULT_MERGE_EPSILON)
    }

    pub fn coalesce_active_passes(
        &mut self,
        merge_epsilon: f64,
    ) -> Result<CoalesceReport, TrimPassError> {
        if !merge_epsilon.is_finite() || merge_epsilon < 0.0 {
            return Err(TrimPassError::InvalidEpsilon);
        }
        let active_ids: Vec<u64> = self
            .passes
            .values()
            .filter(|pass| pass.state == TrimPassState::Active)
            .map(|pass| pass.pass_id)
            .collect();
        let snapshot_id = self.create_snapshot()?;
        let fingerprint_before = self
            .snapshots
            .get(&snapshot_id)
            .map_or(0, |snap| snap.fingerprint);
        if active_ids.is_empty() {
            return Ok(CoalesceReport {
                merged_pass_count: 0,
                input_point_count: self.base_lane.len(),
                output_point_count: self.base_lane.len(),
                clamped_point_count: 0,
                removed_redundant_count: 0,
                snapshot_id,
                fingerprint_before,
                fingerprint_after: fingerprint_before,
            });
        }

        let mut tick_set = BTreeSet::new();
        for pt in &self.base_lane {
            tick_set.insert(pt.time_tick);
        }
        for pass_id in &active_ids {
            if let Some(pass) = self.passes.get(pass_id) {
                tick_set.insert(pass.range.start_tick);
                tick_set.insert(pass.range.end_tick);
                if pass.range.start_tick > 0 {
                    tick_set.insert(pass.range.start_tick - 1);
                }
                if pass.range.end_tick < u64::MAX {
                    tick_set.insert(pass.range.end_tick + 1);
                }
                for pt in &pass.points {
                    tick_set.insert(pt.time_tick);
                }
            }
        }
        if tick_set.len() > MAX_LANE_POINTS {
            return Err(TrimPassError::PointLimitExceeded);
        }

        let mut merged_points = Vec::with_capacity(tick_set.len());
        let mut clamped_point_count = 0usize;
        for tick in tick_set {
            let (value, clamped) = self.evaluate_effective(tick);
            if clamped {
                clamped_point_count = clamped_point_count.saturating_add(1);
            }
            merged_points.push(AutoPoint {
                time_tick: tick,
                value,
            });
        }
        let input_point_count = merged_points.len();
        let simplified = simplify_collinear_points(&merged_points, merge_epsilon);
        let removed_redundant_count = input_point_count.saturating_sub(simplified.len());
        let output_point_count = simplified.len();
        self.base_lane = simplified;
        for pass_id in &active_ids {
            if let Some(pass) = self.passes.get_mut(pass_id) {
                pass.state = TrimPassState::Committed;
            }
        }
        let remaining_ids: BTreeSet<u64> = self.passes.keys().copied().collect();
        let fingerprint_after = fingerprint_state(&self.base_lane, &remaining_ids);

        Ok(CoalesceReport {
            merged_pass_count: active_ids.len(),
            input_point_count,
            output_point_count,
            clamped_point_count,
            removed_redundant_count,
            snapshot_id,
            fingerprint_before,
            fingerprint_after,
        })
    }

    pub fn rollback_to(&mut self, snapshot_id: u64) -> Result<Vec<AutoPoint>, TrimPassError> {
        let Some(snapshot) = self.snapshots.get(&snapshot_id) else {
            return Err(TrimPassError::SnapshotNotFound);
        };
        if snapshot.track_id != self.track_id || snapshot.param_id != self.param_id {
            return Err(TrimPassError::SnapshotIdMismatch);
        }
        let recomputed = fingerprint_state(&snapshot.base_points, &snapshot.pass_ids);
        if recomputed != snapshot.fingerprint {
            return Err(TrimPassError::FingerprintMismatch);
        }
        self.base_lane = snapshot.base_points.clone();
        for pass in self.passes.values_mut() {
            if pass.state == TrimPassState::Committed && snapshot.pass_ids.contains(&pass.pass_id) {
                pass.state = TrimPassState::Active;
            }
        }
        Ok(self.base_lane.clone())
    }

    pub fn verify_lossless_roundtrip(&self, snapshot_id: u64) -> Result<bool, TrimPassError> {
        let Some(snapshot) = self.snapshots.get(&snapshot_id) else {
            return Err(TrimPassError::SnapshotNotFound);
        };
        if snapshot.track_id != self.track_id || snapshot.param_id != self.param_id {
            return Err(TrimPassError::SnapshotIdMismatch);
        }
        let current_pass_ids: BTreeSet<u64> = self.passes.keys().copied().collect();
        let current_fp = fingerprint_state(&self.base_lane, &current_pass_ids);
        Ok(current_fp == snapshot.fingerprint && self.base_lane == snapshot.base_points)
    }
}

pub fn fingerprint_lane(points: &[AutoPoint]) -> u64 {
    let mut hash = FNV_OFFSET_BASIS;
    hash = fnv_feed_u64(hash, points.len() as u64);
    for pt in points {
        hash = fnv_feed_u64(hash, pt.time_tick);
        let normalized = if pt.value == 0.0 { 0.0 } else { pt.value };
        hash = fnv_feed_u64(hash, normalized.to_bits());
    }
    hash
}

fn fingerprint_state(points: &[AutoPoint], pass_ids: &BTreeSet<u64>) -> u64 {
    let mut hash = fingerprint_lane(points);
    hash = fnv_feed_u64(hash, pass_ids.len() as u64);
    for pass_id in pass_ids {
        hash = fnv_feed_u64(hash, *pass_id);
    }
    hash
}

fn fnv_feed_u64(mut hash: u64, value: u64) -> u64 {
    for byte in value.to_le_bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

fn flush_finite(value: f64) -> f64 {
    if !value.is_finite() {
        return 0.0;
    }
    if value.abs() < SUBNORMAL_FLUSH_EPS {
        0.0
    } else {
        value
    }
}

fn interpolate_value(a: f64, b: f64, t: f64, mode: TrimCurveMode) -> f64 {
    let safe_t = t.clamp(0.0, 1.0);
    let raw = match mode {
        TrimCurveMode::Step => a,
        TrimCurveMode::Linear => a + (b - a) * safe_t,
        TrimCurveMode::Smooth => {
            let s = safe_t * safe_t * (3.0 - 2.0 * safe_t);
            a + (b - a) * s
        }
    };
    flush_finite(raw)
}

fn validate_lane(points: &[AutoPoint], bounds: ParameterBounds) -> Result<(), TrimPassError> {
    if points.is_empty() {
        return Err(TrimPassError::EmptyLane);
    }
    if points.len() > MAX_LANE_POINTS {
        return Err(TrimPassError::PointLimitExceeded);
    }
    let mut prev_tick: Option<u64> = None;
    for pt in points {
        if !pt.value.is_finite() {
            return Err(TrimPassError::InvalidPoint);
        }
        if pt.value < bounds.min_value || pt.value > bounds.max_value {
            return Err(TrimPassError::InvalidBounds);
        }
        if let Some(prev) = prev_tick
            && pt.time_tick <= prev
        {
            return Err(TrimPassError::UnsortedPoints);
        }
        prev_tick = Some(pt.time_tick);
    }
    Ok(())
}

fn simplify_collinear_points(points: &[AutoPoint], epsilon: f64) -> Vec<AutoPoint> {
    if points.len() <= 2 {
        return points.to_vec();
    }
    let mut kept = Vec::with_capacity(points.len());
    kept.push(points[0]);
    for idx in 1..points.len() - 1 {
        let Some(&prev) = kept.last() else {
            continue;
        };
        let curr = points[idx];
        let next = points[idx + 1];
        let span = next.time_tick.saturating_sub(prev.time_tick);
        if span == 0 {
            kept.push(curr);
            continue;
        }
        let t = curr.time_tick.saturating_sub(prev.time_tick) as f64 / span as f64;
        let interp_val = prev.value + (next.value - prev.value) * t;
        if (curr.value - interp_val).abs() > epsilon {
            kept.push(curr);
        }
    }
    kept.push(points[points.len() - 1]);
    kept
}

#[cfg(test)]
mod tests;
