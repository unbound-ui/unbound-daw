use std::collections::BTreeMap;
use std::error::Error;
use std::fmt;

pub const CANONICAL_PPQ: u32 = 960;
pub const MAX_LEGACY_PPQ: u32 = 9_600;
pub const MAX_MIDI_CHANNEL: u8 = 15;
pub const MAX_CC_NUMBER: u8 = 127;
pub const MAX_CC_VALUE_7BIT: u16 = 127;
pub const MAX_CC_VALUE_14BIT: u16 = 16_383;
pub const MAX_LANE_POINTS: usize = 65_536;
pub const MAX_TOLERANCE_VALUE: f64 = 16_383.0;
pub const COMPILED_CURVE_POINTS: usize = 64;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CcThinningError {
    InvalidPpq {
        ppq: u32,
    },
    InvalidChannel {
        channel: u8,
    },
    InvalidCcNumber {
        cc_number: u8,
    },
    ValueOutOfRange {
        value: u16,
        max_value: u16,
    },
    NonMonotonicTick {
        previous_tick: u64,
        current_tick: u64,
    },
    PointCountExceeded {
        count: usize,
        limit: usize,
    },
    InvalidTolerance {
        reason: &'static str,
    },
    InvalidTimeSpan {
        start_tick: u64,
        end_tick: u64,
    },
    EmptyLane,
    TickOverflow,
    LosslessReplayMismatch {
        tick: u64,
        expected: u16,
        actual: u16,
    },
    ProtectedCcModified {
        cc_number: u8,
        tick: u64,
    },
}

impl fmt::Display for CcThinningError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPpq { ppq } => {
                write!(
                    f,
                    "不支持的 PPQ 时间基准：{ppq}（允许范围 1..={MAX_LEGACY_PPQ}）"
                )
            }
            Self::InvalidChannel { channel } => {
                write!(
                    f,
                    "MIDI 通道超出范围：{channel}（允许范围 0..={MAX_MIDI_CHANNEL}）"
                )
            }
            Self::InvalidCcNumber { cc_number } => {
                write!(
                    f,
                    "MIDI CC 控制器编号超出范围：{cc_number}（允许范围 0..={MAX_CC_NUMBER}）"
                )
            }
            Self::ValueOutOfRange { value, max_value } => {
                write!(f, "CC 数值超出允许上限：{value} > {max_value}")
            }
            Self::NonMonotonicTick {
                previous_tick,
                current_tick,
            } => {
                write!(
                    f,
                    "CC 事件时间戳未按升序排列：前一点 {previous_tick} tick，当前点 {current_tick} tick"
                )
            }
            Self::PointCountExceeded { count, limit } => {
                write!(f, "CC 泳道关键点数量超限：{count} > {limit}")
            }
            Self::InvalidTolerance { reason } => {
                write!(f, "抽稀容差配置无效：{reason}")
            }
            Self::InvalidTimeSpan {
                start_tick,
                end_tick,
            } => {
                write!(
                    f,
                    "编译时间区间无效：起始 {start_tick} tick >= 结束 {end_tick} tick"
                )
            }
            Self::EmptyLane => write!(f, "CC 泳道为空，无法执行抽稀或编译"),
            Self::TickOverflow => write!(f, "PPQ 换算后的时间戳超出 u64 表示范围"),
            Self::LosslessReplayMismatch {
                tick,
                expected,
                actual,
            } => {
                write!(
                    f,
                    "无损回放校验失败：位置 {tick} tick 期望值 {expected}，实际回放值 {actual}"
                )
            }
            Self::ProtectedCcModified { cc_number, tick } => {
                write!(
                    f,
                    "受保护的开关型控制器 CC{cc_number} 在 {tick} tick 处发生数值偏移"
                )
            }
        }
    }
}

impl Error for CcThinningError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CcResolution {
    SevenBit,
    FourteenBit,
}

impl CcResolution {
    pub const fn max_value(self) -> u16 {
        match self {
            Self::SevenBit => MAX_CC_VALUE_7BIT,
            Self::FourteenBit => MAX_CC_VALUE_14BIT,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CcCurveShape {
    Step,
    Linear,
    Smooth,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CcProtectionClass {
    Continuous,
    DiscreteSwitch,
}

pub const fn classify_cc(cc_number: u8) -> CcProtectionClass {
    match cc_number {
        64..=69 | 84 | 96..=101 | 120..=127 => CcProtectionClass::DiscreteSwitch,
        _ => CcProtectionClass::Continuous,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CcPoint {
    pub tick: u64,
    pub value: u16,
    pub shape: CcCurveShape,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CcLane {
    pub channel: u8,
    pub cc_number: u8,
    pub resolution: CcResolution,
    pub ppq: u32,
    pub points: Vec<CcPoint>,
}

impl CcLane {
    pub fn new(
        channel: u8,
        cc_number: u8,
        resolution: CcResolution,
        ppq: u32,
        points: Vec<CcPoint>,
    ) -> Result<Self, CcThinningError> {
        let lane = Self {
            channel,
            cc_number,
            resolution,
            ppq,
            points,
        };
        lane.validate()?;
        Ok(lane)
    }

    pub fn validate(&self) -> Result<(), CcThinningError> {
        if self.ppq == 0 || self.ppq > MAX_LEGACY_PPQ {
            return Err(CcThinningError::InvalidPpq { ppq: self.ppq });
        }
        if self.channel > MAX_MIDI_CHANNEL {
            return Err(CcThinningError::InvalidChannel {
                channel: self.channel,
            });
        }
        if self.cc_number > MAX_CC_NUMBER {
            return Err(CcThinningError::InvalidCcNumber {
                cc_number: self.cc_number,
            });
        }
        if self.points.len() > MAX_LANE_POINTS {
            return Err(CcThinningError::PointCountExceeded {
                count: self.points.len(),
                limit: MAX_LANE_POINTS,
            });
        }
        let max_value = self.resolution.max_value();
        let mut previous_tick: Option<u64> = None;
        for point in &self.points {
            if point.value > max_value {
                return Err(CcThinningError::ValueOutOfRange {
                    value: point.value,
                    max_value,
                });
            }
            if let Some(prev) = previous_tick
                && point.tick < prev
            {
                return Err(CcThinningError::NonMonotonicTick {
                    previous_tick: prev,
                    current_tick: point.tick,
                });
            }
            previous_tick = Some(point.tick);
        }
        Ok(())
    }

    pub fn normalize_to_canonical_ppq(&self) -> Result<Self, CcThinningError> {
        self.validate()?;
        if self.ppq == CANONICAL_PPQ {
            return Ok(self.clone());
        }
        let mut normalized = Vec::with_capacity(self.points.len());
        let target = u128::from(CANONICAL_PPQ);
        let source = u128::from(self.ppq);
        for point in &self.points {
            let scaled = if CANONICAL_PPQ.is_multiple_of(self.ppq) {
                let factor = u128::from(CANONICAL_PPQ / self.ppq);
                u128::from(point.tick)
                    .checked_mul(factor)
                    .ok_or(CcThinningError::TickOverflow)?
            } else {
                let numerator = u128::from(point.tick)
                    .checked_mul(target)
                    .ok_or(CcThinningError::TickOverflow)?;
                let rounded = numerator
                    .checked_add(source / 2)
                    .ok_or(CcThinningError::TickOverflow)?;
                rounded / source
            };
            let tick = u64::try_from(scaled).map_err(|_| CcThinningError::TickOverflow)?;
            normalized.push(CcPoint {
                tick,
                value: point.value,
                shape: point.shape,
            });
        }
        Self::new(
            self.channel,
            self.cc_number,
            self.resolution,
            CANONICAL_PPQ,
            normalized,
        )
    }

    pub fn evaluate_at_tick(&self, tick: u64) -> Option<u16> {
        let first = self.points.first()?;
        if tick <= first.tick {
            return Some(first.value);
        }
        let last = self.points.last()?;
        if tick >= last.tick {
            return Some(last.value);
        }
        let right_idx = self.points.partition_point(|p| p.tick < tick);
        let right = &self.points[right_idx];
        if right.tick == tick {
            return Some(right.value);
        }
        let left = &self.points[right_idx - 1];
        if left.tick == right.tick {
            return Some(right.value);
        }
        let span = (right.tick - left.tick) as f64;
        let t = ((tick - left.tick) as f64 / span).clamp(0.0, 1.0);
        let interpolated = match left.shape {
            CcCurveShape::Step => f64::from(left.value),
            CcCurveShape::Linear => {
                f64::from(left.value) + (f64::from(right.value) - f64::from(left.value)) * t
            }
            CcCurveShape::Smooth => {
                let eased = t * t * (3.0 - 2.0 * t);
                f64::from(left.value) + (f64::from(right.value) - f64::from(left.value)) * eased
            }
        };
        let clamped = interpolated
            .round()
            .clamp(0.0, f64::from(self.resolution.max_value()));
        Some(clamped as u16)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThinningStrategy {
    LosslessDeduplicate,
    RamerDouglasPeucker,
    GridQuantizedBucket,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ThinningPolicy {
    pub strategy: ThinningStrategy,
    pub max_value_error: f64,
    pub preserve_endpoints: bool,
    pub preserve_extrema: bool,
    pub preserve_step_transitions: bool,
    pub protect_discrete_switches: bool,
    pub min_tick_spacing: u64,
}

impl ThinningPolicy {
    pub const fn lossless() -> Self {
        Self {
            strategy: ThinningStrategy::LosslessDeduplicate,
            max_value_error: 0.0,
            preserve_endpoints: true,
            preserve_extrema: true,
            preserve_step_transitions: true,
            protect_discrete_switches: true,
            min_tick_spacing: 0,
        }
    }

    pub const fn balanced_display() -> Self {
        Self {
            strategy: ThinningStrategy::RamerDouglasPeucker,
            max_value_error: 1.5,
            preserve_endpoints: true,
            preserve_extrema: true,
            preserve_step_transitions: true,
            protect_discrete_switches: true,
            min_tick_spacing: 0,
        }
    }

    pub fn validate(&self) -> Result<(), CcThinningError> {
        if !self.max_value_error.is_finite() {
            return Err(CcThinningError::InvalidTolerance {
                reason: "容差必须为有限数值",
            });
        }
        if self.max_value_error < 0.0 {
            return Err(CcThinningError::InvalidTolerance {
                reason: "容差不得为负数",
            });
        }
        if self.max_value_error > MAX_TOLERANCE_VALUE {
            return Err(CcThinningError::InvalidTolerance {
                reason: "容差超过 14-bit CC 最大量程 16383",
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThinningReport {
    pub original_points: usize,
    pub retained_points: usize,
    pub removed_points: usize,
    pub compression_ratio_bps: u32,
    pub max_abs_error: u16,
    pub mae_milli: u64,
    pub protected_bypassed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThinnedCcLane {
    pub lane: CcLane,
    pub report: ThinningReport,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReplayAudit {
    pub sampled_ticks: usize,
    pub max_abs_error: u16,
    pub within_tolerance: bool,
    pub endpoints_matched: bool,
    pub switches_preserved: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CompiledCcCurve {
    pub start_tick: u64,
    pub end_tick: u64,
    pub samples: [f32; COMPILED_CURVE_POINTS],
    pub default_value: f32,
    pub active: bool,
}

impl CompiledCcCurve {
    pub fn compile(lane: &CcLane, start_tick: u64, end_tick: u64) -> Result<Self, CcThinningError> {
        lane.validate()?;
        if lane.points.is_empty() {
            return Err(CcThinningError::EmptyLane);
        }
        if start_tick >= end_tick {
            return Err(CcThinningError::InvalidTimeSpan {
                start_tick,
                end_tick,
            });
        }
        let max_val = f32::from(lane.resolution.max_value());
        let span = (end_tick - start_tick) as f64;
        let denom = (COMPILED_CURVE_POINTS - 1) as f64;
        let mut samples = [0.0_f32; COMPILED_CURVE_POINTS];
        for (idx, slot) in samples.iter_mut().enumerate() {
            let offset = (span * (idx as f64) / denom).round() as u64;
            let tick = start_tick.saturating_add(offset).min(end_tick);
            let value = lane.evaluate_at_tick(tick).unwrap_or(0);
            *slot = (f32::from(value) / max_val).clamp(0.0, 1.0);
        }
        Ok(Self {
            start_tick,
            end_tick,
            samples,
            default_value: samples[0],
            active: true,
        })
    }

    pub fn sample_normalized(&self, time_norm: f32) -> f32 {
        if !self.active {
            return self.default_value;
        }
        let clamped = time_norm.clamp(0.0, 1.0);
        let scaled = clamped * ((COMPILED_CURVE_POINTS - 1) as f32);
        let base_idx = scaled as usize;
        let next_idx = (base_idx + 1).min(COMPILED_CURVE_POINTS - 1);
        let frac = scaled - (base_idx as f32);
        let a = self.samples[base_idx];
        let b = self.samples[next_idx];
        a + (b - a) * frac
    }
}

fn vertical_error(start: &CcPoint, end: &CcPoint, candidate: &CcPoint) -> f64 {
    if start.tick == end.tick {
        return (f64::from(candidate.value) - f64::from(start.value)).abs();
    }
    let t = ((candidate.tick.saturating_sub(start.tick)) as f64
        / (end.tick.saturating_sub(start.tick)) as f64)
        .clamp(0.0, 1.0);
    let predicted = match start.shape {
        CcCurveShape::Step => f64::from(start.value),
        CcCurveShape::Linear => {
            f64::from(start.value) + (f64::from(end.value) - f64::from(start.value)) * t
        }
        CcCurveShape::Smooth => {
            let eased = t * t * (3.0 - 2.0 * t);
            f64::from(start.value) + (f64::from(end.value) - f64::from(start.value)) * eased
        }
    };
    (f64::from(candidate.value) - predicted).abs()
}

fn mark_local_extrema(points: &[CcPoint], keep: &mut [bool]) {
    if points.len() < 3 {
        return;
    }
    for idx in 1..(points.len() - 1) {
        let prev = points[idx - 1].value;
        let curr = points[idx].value;
        let next = points[idx + 1].value;
        let is_peak = (curr > prev && curr >= next) || (curr >= prev && curr > next);
        let is_valley = (curr < prev && curr <= next) || (curr <= prev && curr < next);
        if is_peak || is_valley {
            keep[idx] = true;
        }
    }
}

fn mark_step_transitions(points: &[CcPoint], keep: &mut [bool]) {
    if points.len() < 2 {
        return;
    }
    for idx in 0..(points.len() - 1) {
        if points[idx].shape == CcCurveShape::Step && points[idx].value != points[idx + 1].value {
            keep[idx] = true;
            keep[idx + 1] = true;
        }
    }
}

fn deduplicate_lossless(points: &[CcPoint], keep: &mut [bool]) {
    if points.len() <= 2 {
        for flag in keep.iter_mut() {
            *flag = true;
        }
        return;
    }
    let mut last_kept = 0usize;
    keep[0] = true;
    keep[points.len() - 1] = true;
    for idx in 1..(points.len() - 1) {
        let prev = &points[last_kept];
        let curr = &points[idx];
        let next = &points[idx + 1];
        let same_shape = prev.shape == curr.shape;
        let same_value_run = prev.value == curr.value && curr.value == next.value && same_shape;
        let same_tick_dup = curr.tick == prev.tick && curr.value == prev.value;
        let collinear = prev.shape == CcCurveShape::Linear
            && curr.shape == CcCurveShape::Linear
            && vertical_error(prev, next, curr) == 0.0;
        if !(same_value_run || same_tick_dup || collinear) {
            keep[idx] = true;
            last_kept = idx;
        }
    }
}

fn rdp_mark_kept(points: &[CcPoint], tolerance: f64, keep: &mut [bool]) {
    let n = points.len();
    if n <= 2 {
        for flag in keep.iter_mut() {
            *flag = true;
        }
        return;
    }
    keep[0] = true;
    keep[n - 1] = true;

    let mut stack = Vec::new();
    let mut anchor = 0usize;
    for idx in 1..n {
        if keep[idx] {
            if idx > anchor + 1 {
                stack.push((anchor, idx));
            }
            anchor = idx;
        }
    }

    while let Some((start_idx, end_idx)) = stack.pop() {
        if end_idx <= start_idx + 1 {
            continue;
        }
        let start = &points[start_idx];
        let end = &points[end_idx];
        let mut max_err = -1.0_f64;
        let mut max_idx = start_idx;
        for (idx, pt) in points.iter().enumerate().take(end_idx).skip(start_idx + 1) {
            let err = vertical_error(start, end, pt);
            if err > max_err {
                max_err = err;
                max_idx = idx;
            }
        }
        if max_err > tolerance && max_idx > start_idx && max_idx < end_idx {
            keep[max_idx] = true;
            stack.push((start_idx, max_idx));
            stack.push((max_idx, end_idx));
        }
    }
}

fn bucket_mark_kept(points: &[CcPoint], spacing: u64, keep: &mut [bool]) {
    let n = points.len();
    if n <= 2 {
        for flag in keep.iter_mut() {
            *flag = true;
        }
        return;
    }
    keep[0] = true;
    keep[n - 1] = true;
    if spacing == 0 {
        for flag in keep.iter_mut() {
            *flag = true;
        }
        return;
    }
    let mut last_kept_tick = points[0].tick;
    for idx in 1..(n - 1) {
        if keep[idx] {
            last_kept_tick = points[idx].tick;
            continue;
        }
        if points[idx].tick.saturating_sub(last_kept_tick) >= spacing {
            keep[idx] = true;
            last_kept_tick = points[idx].tick;
        }
    }
}

fn enforce_exact_value_bound(
    original: &[CcPoint],
    max_error: f64,
    keep: &mut [bool],
    lane_template: &CcLane,
) {
    loop {
        let mut retained = Vec::new();
        for (idx, pt) in original.iter().enumerate() {
            if keep[idx] {
                retained.push(*pt);
            }
        }
        let temp_lane = CcLane {
            channel: lane_template.channel,
            cc_number: lane_template.cc_number,
            resolution: lane_template.resolution,
            ppq: lane_template.ppq,
            points: retained,
        };
        let mut worst_idx: Option<usize> = None;
        let mut worst_err: f64 = 0.0;
        for (idx, pt) in original.iter().enumerate() {
            if keep[idx] {
                continue;
            }
            if let Some(replayed) = temp_lane.evaluate_at_tick(pt.tick) {
                let err = (f64::from(pt.value) - f64::from(replayed)).abs();
                if err > max_error && err > worst_err {
                    worst_err = err;
                    worst_idx = Some(idx);
                }
            }
        }
        match worst_idx {
            Some(idx) => keep[idx] = true,
            None => break,
        }
    }
}

fn compute_error_stats(original: &CcLane, thinned: &CcLane) -> (u16, u64) {
    if original.points.is_empty() {
        return (0, 0);
    }
    let mut max_err: u16 = 0;
    let mut sum_err: u128 = 0;
    for pt in &original.points {
        let replayed = thinned.evaluate_at_tick(pt.tick).unwrap_or(pt.value);
        let diff = pt.value.abs_diff(replayed);
        if diff > max_err {
            max_err = diff;
        }
        sum_err += u128::from(diff);
    }
    let count = u128::from(original.points.len() as u64);
    let mae_milli = ((sum_err * 1_000 + count / 2) / count) as u64;
    (max_err, mae_milli)
}

pub fn thin_cc_lane(
    lane: &CcLane,
    policy: &ThinningPolicy,
) -> Result<ThinnedCcLane, CcThinningError> {
    lane.validate()?;
    policy.validate()?;
    if lane.points.is_empty() {
        return Err(CcThinningError::EmptyLane);
    }

    let protected_bypassed = policy.protect_discrete_switches
        && classify_cc(lane.cc_number) == CcProtectionClass::DiscreteSwitch;

    let original_points = lane.points.len();
    let mut keep = vec![false; original_points];

    if policy.preserve_endpoints || protected_bypassed {
        keep[0] = true;
        keep[original_points - 1] = true;
    }

    if protected_bypassed {
        for flag in keep.iter_mut() {
            *flag = true;
        }
    } else {
        if policy.preserve_extrema {
            mark_local_extrema(&lane.points, &mut keep);
        }
        if policy.preserve_step_transitions {
            mark_step_transitions(&lane.points, &mut keep);
        }
        match policy.strategy {
            ThinningStrategy::LosslessDeduplicate => {
                deduplicate_lossless(&lane.points, &mut keep);
                enforce_exact_value_bound(&lane.points, 0.0, &mut keep, lane);
            }
            ThinningStrategy::RamerDouglasPeucker => {
                rdp_mark_kept(&lane.points, policy.max_value_error, &mut keep);
                enforce_exact_value_bound(&lane.points, policy.max_value_error, &mut keep, lane);
            }
            ThinningStrategy::GridQuantizedBucket => {
                bucket_mark_kept(&lane.points, policy.min_tick_spacing, &mut keep);
                enforce_exact_value_bound(&lane.points, policy.max_value_error, &mut keep, lane);
            }
        }
    }

    let mut retained_points = Vec::with_capacity(original_points);
    for (idx, pt) in lane.points.iter().enumerate() {
        if keep[idx] {
            retained_points.push(*pt);
        }
    }
    let thinned_lane = CcLane::new(
        lane.channel,
        lane.cc_number,
        lane.resolution,
        lane.ppq,
        retained_points,
    )?;
    let retained_count = thinned_lane.points.len();
    let removed_points = original_points.saturating_sub(retained_count);
    let compression_ratio_bps =
        (((removed_points as u128) * 10_000) / (original_points as u128)) as u32;
    let (max_abs_error, mae_milli) = compute_error_stats(lane, &thinned_lane);

    let report = ThinningReport {
        original_points,
        retained_points: retained_count,
        removed_points,
        compression_ratio_bps,
        max_abs_error,
        mae_milli,
        protected_bypassed,
    };

    Ok(ThinnedCcLane {
        lane: thinned_lane,
        report,
    })
}

pub fn verify_replay_contract(
    original: &CcLane,
    thinned: &CcLane,
    policy: &ThinningPolicy,
) -> Result<ReplayAudit, CcThinningError> {
    original.validate()?;
    thinned.validate()?;
    policy.validate()?;
    if original.points.is_empty() || thinned.points.is_empty() {
        return Err(CcThinningError::EmptyLane);
    }

    let orig_first = &original.points[0];
    let orig_last = &original.points[original.points.len() - 1];
    let thin_first = &thinned.points[0];
    let thin_last = &thinned.points[thinned.points.len() - 1];
    let endpoints_matched = orig_first.tick == thin_first.tick
        && orig_first.value == thin_first.value
        && orig_last.tick == thin_last.tick
        && orig_last.value == thin_last.value;

    let is_switch = classify_cc(original.cc_number) == CcProtectionClass::DiscreteSwitch;
    let mut max_abs_error: u16 = 0;

    for pt in &original.points {
        let actual = thinned.evaluate_at_tick(pt.tick).unwrap_or(pt.value);
        let diff = pt.value.abs_diff(actual);
        if diff > max_abs_error {
            max_abs_error = diff;
        }
        if is_switch && policy.protect_discrete_switches && diff != 0 {
            return Err(CcThinningError::ProtectedCcModified {
                cc_number: original.cc_number,
                tick: pt.tick,
            });
        }
        if policy.strategy == ThinningStrategy::LosslessDeduplicate && diff != 0 {
            return Err(CcThinningError::LosslessReplayMismatch {
                tick: pt.tick,
                expected: pt.value,
                actual,
            });
        }
    }

    let within_tolerance = f64::from(max_abs_error) <= policy.max_value_error;
    Ok(ReplayAudit {
        sampled_ticks: original.points.len(),
        max_abs_error,
        within_tolerance,
        endpoints_matched,
        switches_preserved: true,
    })
}

pub fn batch_thin_lanes(
    lanes: &[CcLane],
    policy: &ThinningPolicy,
) -> Result<(Vec<ThinnedCcLane>, BTreeMap<u8, ThinningReport>), CcThinningError> {
    policy.validate()?;
    let mut results = Vec::with_capacity(lanes.len());
    let mut summary = BTreeMap::new();
    for lane in lanes {
        let thinned = thin_cc_lane(lane, policy)?;
        summary.insert(lane.cc_number, thinned.report.clone());
        results.push(thinned);
    }
    Ok((results, summary))
}

#[cfg(test)]
mod tests;
