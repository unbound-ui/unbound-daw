use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AutomationPoint {
    pub time_us: u64,
    pub value: f64,
}

impl AutomationPoint {
    pub fn new(time_us: u64, value: f64) -> Result<Self, ThinningError> {
        if !value.is_finite() || !(0.0..=1.0).contains(&value) {
            return Err(ThinningError::InvalidValue { index: 0 });
        }
        Ok(Self { time_us, value })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EndpointLockPolicy {
    LockBoth,
    LockStartOnly,
    LockEndOnly,
    LockNone,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MonotonicMode {
    StrictPreserve,
    NonDecreasing,
    NonIncreasing,
    Unconstrained,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PointKeepReason {
    LockedStart,
    LockedEnd,
    RdpDeviation,
    LocalExtremum,
    MaxTimeSpanAnchor,
    MonotonicGuard,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ThinningToleranceConfig {
    pub min_time_delta_us: u64,
    pub max_time_span_us: u64,
    pub value_epsilon: f64,
    pub endpoint_lock: EndpointLockPolicy,
    pub monotonic_mode: MonotonicMode,
    pub preserve_local_extrema: bool,
    pub max_output_points: usize,
    pub enable_time_merge: bool,
}

impl ThinningToleranceConfig {
    pub fn balanced() -> Self {
        Self {
            min_time_delta_us: 2_000,
            max_time_span_us: 2_000_000,
            value_epsilon: 0.005,
            endpoint_lock: EndpointLockPolicy::LockBoth,
            monotonic_mode: MonotonicMode::StrictPreserve,
            preserve_local_extrema: true,
            max_output_points: 4_096,
            enable_time_merge: true,
        }
    }

    pub fn fine() -> Self {
        Self {
            min_time_delta_us: 500,
            max_time_span_us: 500_000,
            value_epsilon: 0.001,
            endpoint_lock: EndpointLockPolicy::LockBoth,
            monotonic_mode: MonotonicMode::StrictPreserve,
            preserve_local_extrema: true,
            max_output_points: 16_384,
            enable_time_merge: true,
        }
    }

    pub fn aggressive() -> Self {
        Self {
            min_time_delta_us: 10_000,
            max_time_span_us: 5_000_000,
            value_epsilon: 0.02,
            endpoint_lock: EndpointLockPolicy::LockBoth,
            monotonic_mode: MonotonicMode::StrictPreserve,
            preserve_local_extrema: false,
            max_output_points: 1_024,
            enable_time_merge: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum ThinningError {
    EmptyInput,
    InvalidValue {
        index: usize,
    },
    NonMonotonicTime {
        index: usize,
        prev_us: u64,
        curr_us: u64,
    },
    InvalidTolerance(&'static str),
    InvalidMaxOutputPoints,
    BudgetExceeded {
        required: usize,
        limit: usize,
    },
    MonotonicViolation {
        index: usize,
    },
    EndpointLockViolation,
}

impl fmt::Display for ThinningError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyInput => write!(f, "自动化输入点列为空"),
            Self::InvalidValue { index } => {
                write!(f, "第 {index} 个控制点数值非法或超出归一化范围")
            }
            Self::NonMonotonicTime {
                index,
                prev_us,
                curr_us,
            } => write!(
                f,
                "第 {index} 个控制点时间戳未单调递增：前一时刻 {prev_us} 微秒，当前时刻 {curr_us} 微秒"
            ),
            Self::InvalidTolerance(msg) => write!(f, "稀疏化容差配置无效：{msg}"),
            Self::InvalidMaxOutputPoints => write!(f, "最大输出控制点数必须大于零"),
            Self::BudgetExceeded { required, limit } => {
                write!(f, "稀疏化保留点数 {required} 超出上限 {limit}")
            }
            Self::MonotonicViolation { index } => {
                write!(f, "第 {index} 个输出控制点违反单调性保持约束")
            }
            Self::EndpointLockViolation => write!(f, "输出控制点违反端点锁定策略"),
        }
    }
}

impl std::error::Error for ThinningError {}

#[derive(Debug, Clone, PartialEq)]
pub struct ThinningReport {
    pub points: Vec<AutomationPoint>,
    pub kept_indices: BTreeSet<usize>,
    pub reasons: BTreeMap<usize, PointKeepReason>,
    pub input_count: usize,
    pub output_count: usize,
    pub removed_count: usize,
    pub max_observed_error: f64,
    pub compression_ratio: f64,
    pub monotonic_preserved: bool,
    pub endpoints_locked_ok: bool,
}

const DEFAULT_EPSILON_MIN: f64 = 0.0;
const DEFAULT_EPSILON_MAX: f64 = 0.5;
const MONO_SLACK: f64 = 1e-12;

pub fn validate_config(config: &ThinningToleranceConfig) -> Result<(), ThinningError> {
    if !config.value_epsilon.is_finite()
        || config.value_epsilon < DEFAULT_EPSILON_MIN
        || config.value_epsilon > DEFAULT_EPSILON_MAX
    {
        return Err(ThinningError::InvalidTolerance(
            "数值容差阈值必须位于 0.0 至 0.5 之间",
        ));
    }
    if config.max_time_span_us > 0 && config.max_time_span_us < config.min_time_delta_us {
        return Err(ThinningError::InvalidTolerance(
            "最大时间跨度锚点阈值不得小于最小时间间隔",
        ));
    }
    if config.max_output_points == 0 {
        return Err(ThinningError::InvalidMaxOutputPoints);
    }
    Ok(())
}

pub fn validate_points(points: &[AutomationPoint]) -> Result<(), ThinningError> {
    if points.is_empty() {
        return Err(ThinningError::EmptyInput);
    }
    let mut prev_us: Option<u64> = None;
    for (index, pt) in points.iter().enumerate() {
        if !pt.value.is_finite() || !(0.0..=1.0).contains(&pt.value) {
            return Err(ThinningError::InvalidValue { index });
        }
        if let Some(prev) = prev_us {
            if pt.time_us < prev {
                return Err(ThinningError::NonMonotonicTime {
                    index,
                    prev_us: prev,
                    curr_us: pt.time_us,
                });
            }
        }
        prev_us = Some(pt.time_us);
    }
    Ok(())
}

pub fn vertical_deviation(
    start: AutomationPoint,
    end: AutomationPoint,
    target: AutomationPoint,
) -> f64 {
    if end.time_us == start.time_us {
        return (target.value - start.value).abs();
    }
    let span = (end.time_us - start.time_us) as f64;
    let offset = target.time_us.saturating_sub(start.time_us) as f64;
    let ratio = (offset / span).clamp(0.0, 1.0);
    let interp = start.value + (end.value - start.value) * ratio;
    (target.value - interp).abs()
}

pub fn perpendicular_deviation(
    start: AutomationPoint,
    end: AutomationPoint,
    target: AutomationPoint,
    time_scale_us: f64,
) -> f64 {
    let scale = if time_scale_us.is_finite() && time_scale_us > 0.0 {
        time_scale_us
    } else {
        1.0
    };
    let dx = (end.time_us as f64 - start.time_us as f64) / scale;
    let dy = end.value - start.value;
    let len = (dx * dx + dy * dy).sqrt();
    if len <= MONO_SLACK {
        let tx = (target.time_us as f64 - start.time_us as f64) / scale;
        let ty = target.value - start.value;
        return (tx * tx + ty * ty).sqrt();
    }
    let px = (target.time_us as f64 - start.time_us as f64) / scale;
    let py = target.value - start.value;
    (dy * px - dx * py).abs() / len
}

fn is_local_extremum(points: &[AutomationPoint], index: usize) -> bool {
    if index == 0 || index + 1 >= points.len() {
        return false;
    }
    let prev = points[index - 1].value;
    let curr = points[index].value;
    let next = points[index + 1].value;
    (curr > prev + MONO_SLACK && curr >= next - MONO_SLACK)
        || (curr >= prev - MONO_SLACK && curr > next + MONO_SLACK)
        || (curr < prev - MONO_SLACK && curr <= next + MONO_SLACK)
        || (curr <= prev + MONO_SLACK && curr < next - MONO_SLACK)
}

fn sign_of_delta(a: f64, b: f64) -> i8 {
    let diff = b - a;
    if diff > MONO_SLACK {
        1
    } else if diff < -MONO_SLACK {
        -1
    } else {
        0
    }
}

fn infer_overall_direction(points: &[AutomationPoint]) -> Option<i8> {
    let mut seen: i8 = 0;
    for pair in points.windows(2) {
        let s = sign_of_delta(pair[0].value, pair[1].value);
        if s == 0 {
            continue;
        }
        if seen == 0 {
            seen = s;
        } else if seen != s {
            return None;
        }
    }
    if seen == 0 { Some(0) } else { Some(seen) }
}

fn check_monotonic_sequence(
    points: &[AutomationPoint],
    mode: MonotonicMode,
    overall: Option<i8>,
) -> Option<usize> {
    for (idx, pair) in points.windows(2).enumerate() {
        let s = sign_of_delta(pair[0].value, pair[1].value);
        let ok = match mode {
            MonotonicMode::Unconstrained => true,
            MonotonicMode::NonDecreasing => s >= 0,
            MonotonicMode::NonIncreasing => s <= 0,
            MonotonicMode::StrictPreserve => match overall {
                Some(dir) if dir > 0 => s >= 0,
                Some(dir) if dir < 0 => s <= 0,
                Some(_) => s == 0,
                None => true,
            },
        };
        if !ok {
            return Some(idx + 1);
        }
    }
    None
}

fn mark_kept(
    kept: &mut BTreeSet<usize>,
    reasons: &mut BTreeMap<usize, PointKeepReason>,
    idx: usize,
    reason: PointKeepReason,
) {
    if kept.insert(idx) {
        reasons.insert(idx, reason);
    }
}

fn verify_endpoints(policy: EndpointLockPolicy, input_len: usize, kept: &BTreeSet<usize>) -> bool {
    if input_len == 0 {
        return false;
    }
    let last = input_len - 1;
    match policy {
        EndpointLockPolicy::LockBoth => kept.contains(&0) && kept.contains(&last),
        EndpointLockPolicy::LockStartOnly => kept.contains(&0),
        EndpointLockPolicy::LockEndOnly => kept.contains(&last),
        EndpointLockPolicy::LockNone => true,
    }
}

fn compute_max_error(points: &[AutomationPoint], kept: &BTreeSet<usize>) -> f64 {
    let ordered: Vec<usize> = kept.iter().copied().collect();
    if ordered.is_empty() {
        return 0.0;
    }
    let mut max_err: f64 = 0.0;
    if let Some(&first) = ordered.first() {
        for idx in 0..first {
            let err = (points[idx].value - points[first].value).abs();
            if err > max_err {
                max_err = err;
            }
        }
    }
    for pair in ordered.windows(2) {
        let s = pair[0];
        let e = pair[1];
        for idx in (s + 1)..e {
            let err = vertical_deviation(points[s], points[e], points[idx]);
            if err > max_err {
                max_err = err;
            }
        }
    }
    if let Some(&last) = ordered.last() {
        for idx in (last + 1)..points.len() {
            let err = (points[idx].value - points[last].value).abs();
            if err > max_err {
                max_err = err;
            }
        }
    }
    max_err
}

fn merge_duplicate_timestamps(points: &[AutomationPoint]) -> Vec<AutomationPoint> {
    let mut merged: Vec<AutomationPoint> = Vec::with_capacity(points.len());
    for &pt in points {
        if let Some(last) = merged.last_mut() {
            if last.time_us == pt.time_us {
                last.value = pt.value;
                continue;
            }
        }
        merged.push(pt);
    }
    merged
}

pub fn thin_automation_rdp(
    raw_points: &[AutomationPoint],
    config: &ThinningToleranceConfig,
) -> Result<ThinningReport, ThinningError> {
    validate_config(config)?;
    validate_points(raw_points)?;

    let owned_points: Vec<AutomationPoint>;
    let points: &[AutomationPoint] = if config.enable_time_merge {
        owned_points = merge_duplicate_timestamps(raw_points);
        &owned_points
    } else {
        raw_points
    };

    let input_count = points.len();
    let overall_dir = infer_overall_direction(points);
    if matches!(
        config.monotonic_mode,
        MonotonicMode::NonDecreasing | MonotonicMode::NonIncreasing
    ) {
        if let Some(bad_idx) = check_monotonic_sequence(points, config.monotonic_mode, overall_dir)
        {
            return Err(ThinningError::MonotonicViolation { index: bad_idx });
        }
    }

    let mut kept: BTreeSet<usize> = BTreeSet::new();
    let mut reasons: BTreeMap<usize, PointKeepReason> = BTreeMap::new();

    if input_count == 1 {
        mark_kept(&mut kept, &mut reasons, 0, PointKeepReason::LockedStart);
    } else {
        let last = input_count - 1;
        match config.endpoint_lock {
            EndpointLockPolicy::LockBoth => {
                mark_kept(&mut kept, &mut reasons, 0, PointKeepReason::LockedStart);
                mark_kept(&mut kept, &mut reasons, last, PointKeepReason::LockedEnd);
            }
            EndpointLockPolicy::LockStartOnly => {
                mark_kept(&mut kept, &mut reasons, 0, PointKeepReason::LockedStart);
            }
            EndpointLockPolicy::LockEndOnly => {
                mark_kept(&mut kept, &mut reasons, last, PointKeepReason::LockedEnd);
            }
            EndpointLockPolicy::LockNone => {}
        }

        let mut stack: Vec<(usize, usize)> = vec![(0, last)];
        while let Some((start, end)) = stack.pop() {
            if end <= start + 1 {
                continue;
            }
            let mut max_dev: f64 = -1.0;
            let mut split_idx: usize = start;
            for idx in (start + 1)..end {
                let dev = vertical_deviation(points[start], points[end], points[idx]);
                if dev > max_dev {
                    max_dev = dev;
                    split_idx = idx;
                }
            }
            if max_dev > config.value_epsilon + MONO_SLACK {
                mark_kept(
                    &mut kept,
                    &mut reasons,
                    split_idx,
                    PointKeepReason::RdpDeviation,
                );
                stack.push((start, split_idx));
                stack.push((split_idx, end));
            }
        }

        if config.preserve_local_extrema {
            for idx in 1..last {
                if is_local_extremum(points, idx) {
                    mark_kept(&mut kept, &mut reasons, idx, PointKeepReason::LocalExtremum);
                }
            }
        }

        if config.max_time_span_us > 0 {
            let mut anchors: Vec<usize> = Vec::new();
            let snapshot: Vec<usize> = kept.iter().copied().collect();
            for pair in snapshot.windows(2) {
                let mut left = pair[0];
                let right = pair[1];
                while points[right].time_us.saturating_sub(points[left].time_us)
                    > config.max_time_span_us
                {
                    let target_time = points[left].time_us.saturating_add(config.max_time_span_us);
                    let mut chosen: Option<usize> = None;
                    for idx in (left + 1)..right {
                        if points[idx].time_us <= target_time {
                            chosen = Some(idx);
                        } else {
                            break;
                        }
                    }
                    match chosen {
                        Some(idx) => {
                            anchors.push(idx);
                            left = idx;
                        }
                        None => break,
                    }
                }
            }
            for idx in anchors {
                mark_kept(
                    &mut kept,
                    &mut reasons,
                    idx,
                    PointKeepReason::MaxTimeSpanAnchor,
                );
            }
        }

        if config.min_time_delta_us > 0 && kept.len() > 2 {
            let ordered: Vec<usize> = kept.iter().copied().collect();
            let mut to_remove: Vec<usize> = Vec::new();
            let mut prev_kept = ordered[0];
            for &idx in &ordered[1..] {
                let reason = reasons.get(&idx).copied();
                let protected = matches!(
                    reason,
                    Some(
                        PointKeepReason::LockedStart
                            | PointKeepReason::LockedEnd
                            | PointKeepReason::LocalExtremum
                    )
                );
                let dt = points[idx]
                    .time_us
                    .saturating_sub(points[prev_kept].time_us);
                if !protected && dt < config.min_time_delta_us {
                    to_remove.push(idx);
                } else {
                    prev_kept = idx;
                }
            }
            for idx in to_remove {
                kept.remove(&idx);
                reasons.remove(&idx);
            }
        }

        if kept.is_empty() {
            let mid = input_count / 2;
            mark_kept(
                &mut kept,
                &mut reasons,
                mid,
                PointKeepReason::MonotonicGuard,
            );
        }
    }

    let endpoints_locked_ok = verify_endpoints(config.endpoint_lock, input_count, &kept);
    if !endpoints_locked_ok {
        return Err(ThinningError::EndpointLockViolation);
    }

    let output_points: Vec<AutomationPoint> = kept.iter().map(|&idx| points[idx]).collect();
    if output_points.len() > config.max_output_points {
        return Err(ThinningError::BudgetExceeded {
            required: output_points.len(),
            limit: config.max_output_points,
        });
    }

    let monotonic_preserved =
        check_monotonic_sequence(&output_points, config.monotonic_mode, overall_dir).is_none();
    if !monotonic_preserved {
        if let Some(bad_idx) =
            check_monotonic_sequence(&output_points, config.monotonic_mode, overall_dir)
        {
            return Err(ThinningError::MonotonicViolation { index: bad_idx });
        }
    }

    let max_observed_error = compute_max_error(points, &kept);
    let output_count = output_points.len();
    let removed_count = input_count.saturating_sub(output_count);
    let compression_ratio = if input_count == 0 {
        1.0
    } else {
        output_count as f64 / input_count as f64
    };

    Ok(ThinningReport {
        points: output_points,
        kept_indices: kept,
        reasons,
        input_count,
        output_count,
        removed_count,
        max_observed_error,
        compression_ratio,
        monotonic_preserved,
        endpoints_locked_ok,
    })
}

#[cfg(test)]
mod tests;
