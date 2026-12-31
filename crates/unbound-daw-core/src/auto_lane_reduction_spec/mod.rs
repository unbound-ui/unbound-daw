use std::collections::BTreeMap;
use std::error::Error;
use std::fmt;

#[cfg(test)]
mod tests;

pub const DEFAULT_PPQ: u32 = 960;
pub const DEFAULT_MAX_VALUE_ERROR: f64 = 0.01;
pub const DEFAULT_JUMP_THRESHOLD: f64 = 0.15;
pub const DEFAULT_MIN_COMPRESSION_RATIO: f64 = 0.70;
pub const DEFAULT_SAME_TICK_JUMP_EPSILON: f64 = 1.0e-6;
pub const MIN_POINTS_FOR_REDUCTION: usize = 2;
pub const MAX_LANE_POINTS: usize = 65_536;
pub const SUBNORMAL_FLUSH_THRESHOLD: f64 = 1.0e-24;
pub const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
pub const FNV1A_PRIME: u64 = 0x0100_0000_01b3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ReductionCurveShape {
    Linear,
    Step,
    Exponential,
    Smooth,
}

impl ReductionCurveShape {
    pub fn tag(self) -> u8 {
        match self {
            Self::Linear => 1,
            Self::Step => 2,
            Self::Exponential => 3,
            Self::Smooth => 4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AutomationBreakpoint {
    pub tick_ppq: u64,
    pub value: f64,
    pub curve_shape: ReductionCurveShape,
    pub locked: bool,
}

impl AutomationBreakpoint {
    pub fn new(tick_ppq: u64, value: f64, curve_shape: ReductionCurveShape, locked: bool) -> Self {
        Self {
            tick_ppq,
            value,
            curve_shape,
            locked,
        }
    }

    pub fn linear(tick_ppq: u64, value: f64) -> Self {
        Self::new(tick_ppq, value, ReductionCurveShape::Linear, false)
    }

    pub fn step(tick_ppq: u64, value: f64) -> Self {
        Self::new(tick_ppq, value, ReductionCurveShape::Step, false)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ProtectionReason {
    StartEndpoint,
    EndEndpoint,
    StepCurve,
    JumpDiscontinuity,
    LockedBreakpoint,
    SameTickBoundary,
}

impl ProtectionReason {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::StartEndpoint => "起始端点",
            Self::EndEndpoint => "结束端点",
            Self::StepCurve => "阶跃曲线断点",
            Self::JumpDiscontinuity => "大幅跳变点",
            Self::LockedBreakpoint => "锁定断点",
            Self::SameTickBoundary => "同刻跳变边界",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProtectedBreakpoint {
    pub index: usize,
    pub tick_ppq: u64,
    pub reason: ProtectionReason,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LaneReductionConfig {
    pub ppq: u32,
    pub max_value_error: f64,
    pub jump_threshold: f64,
    pub protect_endpoints: bool,
    pub protect_step_curves: bool,
    pub protect_locked: bool,
    pub min_value: f64,
    pub max_value: f64,
    pub min_compression_ratio: f64,
    pub same_tick_jump_epsilon: f64,
}

impl LaneReductionConfig {
    pub fn standard() -> Self {
        Self {
            ppq: DEFAULT_PPQ,
            max_value_error: DEFAULT_MAX_VALUE_ERROR,
            jump_threshold: DEFAULT_JUMP_THRESHOLD,
            protect_endpoints: true,
            protect_step_curves: true,
            protect_locked: true,
            min_value: 0.0,
            max_value: 1.0,
            min_compression_ratio: DEFAULT_MIN_COMPRESSION_RATIO,
            same_tick_jump_epsilon: DEFAULT_SAME_TICK_JUMP_EPSILON,
        }
    }

    pub fn lossless_linear() -> Self {
        Self {
            max_value_error: 0.0,
            ..Self::standard()
        }
    }

    pub fn validate(&self) -> Result<(), LaneReductionError> {
        if self.ppq == 0 {
            return Err(LaneReductionError::InvalidPpq { ppq: self.ppq });
        }
        if !self.max_value_error.is_finite() || self.max_value_error < 0.0 {
            return Err(LaneReductionError::InvalidErrorBound {
                value: self.max_value_error,
            });
        }
        if !self.jump_threshold.is_finite() || self.jump_threshold < 0.0 {
            return Err(LaneReductionError::InvalidJumpThreshold {
                value: self.jump_threshold,
            });
        }
        if !self.min_value.is_finite()
            || !self.max_value.is_finite()
            || self.min_value >= self.max_value
        {
            return Err(LaneReductionError::InvalidValueRange {
                min_value: self.min_value,
                max_value: self.max_value,
            });
        }
        if !self.min_compression_ratio.is_finite()
            || self.min_compression_ratio < 0.0
            || self.min_compression_ratio > 1.0
        {
            return Err(LaneReductionError::InvalidCompressionTarget {
                ratio: self.min_compression_ratio,
            });
        }
        if !self.same_tick_jump_epsilon.is_finite() || self.same_tick_jump_epsilon < 0.0 {
            return Err(LaneReductionError::InvalidJumpEpsilon {
                value: self.same_tick_jump_epsilon,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum LaneReductionError {
    InvalidPpq {
        ppq: u32,
    },
    InvalidErrorBound {
        value: f64,
    },
    InvalidJumpThreshold {
        value: f64,
    },
    InvalidValueRange {
        min_value: f64,
        max_value: f64,
    },
    InvalidCompressionTarget {
        ratio: f64,
    },
    InvalidJumpEpsilon {
        value: f64,
    },
    InvalidTempoBpm {
        bpm: f64,
    },
    TooManyPoints {
        count: usize,
        limit: usize,
    },
    NonFiniteBreakpointValue {
        index: usize,
        tick_ppq: u64,
        value: f64,
    },
    UnsortedTimestamps {
        index: usize,
        prev_tick_ppq: u64,
        curr_tick_ppq: u64,
    },
    OutOfRangeValue {
        index: usize,
        tick_ppq: u64,
        value: f64,
        min_value: f64,
        max_value: f64,
    },
    SnapshotMismatch {
        expected_digest: u64,
        actual_digest: u64,
    },
    SnapshotEmpty,
}

impl fmt::Display for LaneReductionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPpq { ppq } => {
                write!(f, "每拍脉冲数（PPQ）必须大于 0，当前值为 {ppq}")
            }
            Self::InvalidErrorBound { value } => {
                write!(f, "最大允许误差界必须为有限非负数，当前值为 {value}")
            }
            Self::InvalidJumpThreshold { value } => {
                write!(f, "跳变保护阈值必须为有限非负数，当前值为 {value}")
            }
            Self::InvalidValueRange {
                min_value,
                max_value,
            } => {
                write!(
                    f,
                    "参数值域无效：最小值 {min_value} 必须小于最大值 {max_value}，且两者均须为有限数值"
                )
            }
            Self::InvalidCompressionTarget { ratio } => {
                write!(f, "目标压缩率必须位于 [0.0, 1.0] 范围内，当前值为 {ratio}")
            }
            Self::InvalidJumpEpsilon { value } => {
                write!(f, "同刻跳变容差必须为有限非负数，当前值为 {value}")
            }
            Self::InvalidTempoBpm { bpm } => {
                write!(f, "曲速（BPM）必须为有限正数，当前值为 {bpm}")
            }
            Self::TooManyPoints { count, limit } => {
                write!(f, "自动化断点数量 {count} 超过上限 {limit}")
            }
            Self::NonFiniteBreakpointValue {
                index,
                tick_ppq,
                value,
            } => {
                write!(
                    f,
                    "第 {index} 个断点（时间 {tick_ppq} PPQ）的值不是有限数值：{value}"
                )
            }
            Self::UnsortedTimestamps {
                index,
                prev_tick_ppq,
                curr_tick_ppq,
            } => {
                write!(
                    f,
                    "自动化断点时间未按非递减排序：索引 {index} 的时间 {curr_tick_ppq} PPQ 小于前一点 {prev_tick_ppq} PPQ"
                )
            }
            Self::OutOfRangeValue {
                index,
                tick_ppq,
                value,
                min_value,
                max_value,
            } => {
                write!(
                    f,
                    "第 {index} 个断点（时间 {tick_ppq} PPQ）的值 {value} 超出允许值域 [{min_value}, {max_value}]"
                )
            }
            Self::SnapshotMismatch {
                expected_digest,
                actual_digest,
            } => {
                write!(
                    f,
                    "撤回快照校验失败：期望摘要 {expected_digest:#018x}，实际摘要 {actual_digest:#018x}"
                )
            }
            Self::SnapshotEmpty => write!(f, "撤回快照为空，无法恢复自动化断点"),
        }
    }
}

impl Error for LaneReductionError {}

#[derive(Debug, Clone, PartialEq)]
pub struct ReductionUndoSnapshot {
    pub lane_id: String,
    pub ppq: u32,
    pub original_points: Vec<AutomationBreakpoint>,
    pub original_digest: u64,
    pub reduced_digest: u64,
}

impl ReductionUndoSnapshot {
    pub fn restore(&self) -> Result<Vec<AutomationBreakpoint>, LaneReductionError> {
        restore_from_snapshot(self)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ReductionAuditReport {
    pub input_count: usize,
    pub output_count: usize,
    pub removed_count: usize,
    pub protected_count: usize,
    pub compression_ratio: f64,
    pub max_vertical_error: f64,
    pub worst_error_tick_ppq: Option<u64>,
    pub meets_error_bound: bool,
    pub meets_compression_target: bool,
    pub original_digest: u64,
    pub reduced_digest: u64,
    pub protected_reasons: BTreeMap<ProtectionReason, usize>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LaneReductionResult {
    pub points: Vec<AutomationBreakpoint>,
    pub protected: Vec<ProtectedBreakpoint>,
    pub audit: ReductionAuditReport,
    pub undo_snapshot: ReductionUndoSnapshot,
}

pub fn flush_subnormal(value: f64) -> f64 {
    if value.abs() < SUBNORMAL_FLUSH_THRESHOLD || value == 0.0 {
        0.0
    } else {
        value
    }
}

fn fnv1a_update(hash: &mut u64, bytes: &[u8]) {
    for &byte in bytes {
        *hash ^= u64::from(byte);
        *hash = hash.wrapping_mul(FNV1A_PRIME);
    }
}

pub fn compute_lane_digest(ppq: u32, points: &[AutomationBreakpoint]) -> u64 {
    let mut hash = FNV1A_OFFSET_BASIS;
    fnv1a_update(&mut hash, &ppq.to_le_bytes());
    fnv1a_update(&mut hash, &(points.len() as u64).to_le_bytes());
    for point in points {
        fnv1a_update(&mut hash, &point.tick_ppq.to_le_bytes());
        let normalized = flush_subnormal(point.value);
        fnv1a_update(&mut hash, &normalized.to_le_bytes());
        fnv1a_update(&mut hash, &[point.curve_shape.tag()]);
        fnv1a_update(&mut hash, &[u8::from(point.locked)]);
    }
    hash
}

pub fn ppq_ticks_to_seconds(ticks_ppq: u64, ppq: u32, bpm: f64) -> Result<f64, LaneReductionError> {
    if ppq == 0 {
        return Err(LaneReductionError::InvalidPpq { ppq });
    }
    if !bpm.is_finite() || bpm <= 0.0 {
        return Err(LaneReductionError::InvalidTempoBpm { bpm });
    }
    let beats = ticks_ppq as f64 / f64::from(ppq);
    let seconds = beats * (60.0 / bpm);
    Ok(flush_subnormal(seconds))
}

pub fn validate_breakpoints(
    points: &[AutomationBreakpoint],
    config: &LaneReductionConfig,
) -> Result<(), LaneReductionError> {
    if points.len() > MAX_LANE_POINTS {
        return Err(LaneReductionError::TooManyPoints {
            count: points.len(),
            limit: MAX_LANE_POINTS,
        });
    }
    for (index, point) in points.iter().enumerate() {
        if !point.value.is_finite() {
            return Err(LaneReductionError::NonFiniteBreakpointValue {
                index,
                tick_ppq: point.tick_ppq,
                value: point.value,
            });
        }
        if point.value < config.min_value || point.value > config.max_value {
            return Err(LaneReductionError::OutOfRangeValue {
                index,
                tick_ppq: point.tick_ppq,
                value: point.value,
                min_value: config.min_value,
                max_value: config.max_value,
            });
        }
        if let Some(prev) = index.checked_sub(1).and_then(|p| points.get(p))
            && point.tick_ppq < prev.tick_ppq
        {
            return Err(LaneReductionError::UnsortedTimestamps {
                index,
                prev_tick_ppq: prev.tick_ppq,
                curr_tick_ppq: point.tick_ppq,
            });
        }
    }
    Ok(())
}

pub fn vertical_error_on_ppq(
    point: AutomationBreakpoint,
    start: AutomationBreakpoint,
    end: AutomationBreakpoint,
) -> f64 {
    if end.tick_ppq <= start.tick_ppq {
        return (point.value - start.value).abs();
    }
    let span = (end.tick_ppq - start.tick_ppq) as f64;
    let offset = point.tick_ppq.saturating_sub(start.tick_ppq) as f64;
    let ratio = (offset / span).clamp(0.0, 1.0);
    let interpolated = start.value + (end.value - start.value) * ratio;
    flush_subnormal((point.value - interpolated).abs())
}

pub fn detect_protected_indices(
    points: &[AutomationBreakpoint],
    config: &LaneReductionConfig,
) -> BTreeMap<usize, ProtectionReason> {
    let mut protected = BTreeMap::new();
    let count = points.len();
    if count == 0 {
        return protected;
    }

    if config.protect_endpoints {
        protected.insert(0, ProtectionReason::StartEndpoint);
        if count > 1 {
            protected.insert(count - 1, ProtectionReason::EndEndpoint);
        }
    }

    for (index, point) in points.iter().enumerate() {
        if config.protect_step_curves && point.curve_shape == ReductionCurveShape::Step {
            protected
                .entry(index)
                .or_insert(ProtectionReason::StepCurve);
            if index + 1 < count {
                protected
                    .entry(index + 1)
                    .or_insert(ProtectionReason::StepCurve);
            }
        }
        if config.protect_locked && point.locked {
            protected
                .entry(index)
                .or_insert(ProtectionReason::LockedBreakpoint);
        }
    }

    for index in 1..count {
        let prev = points[index - 1];
        let curr = points[index];
        let delta = (curr.value - prev.value).abs();
        if curr.tick_ppq == prev.tick_ppq && delta > config.same_tick_jump_epsilon {
            protected
                .entry(index - 1)
                .or_insert(ProtectionReason::SameTickBoundary);
            protected
                .entry(index)
                .or_insert(ProtectionReason::SameTickBoundary);
        } else if config.jump_threshold > 0.0 && delta >= config.jump_threshold {
            protected
                .entry(index - 1)
                .or_insert(ProtectionReason::JumpDiscontinuity);
            protected
                .entry(index)
                .or_insert(ProtectionReason::JumpDiscontinuity);
        }
    }

    protected
}

fn rdp_mark_segment(
    points: &[AutomationBreakpoint],
    start_idx: usize,
    end_idx: usize,
    max_error: f64,
    keep: &mut [bool],
) {
    if end_idx <= start_idx + 1 {
        return;
    }
    let mut stack = Vec::new();
    stack.push((start_idx, end_idx));

    while let Some((left, right)) = stack.pop() {
        if right <= left + 1 {
            continue;
        }
        let start = points[left];
        let end = points[right];
        let mut worst_idx = left;
        let mut worst_err = -1.0;

        for (offset, candidate) in points[(left + 1)..right].iter().enumerate() {
            let err = vertical_error_on_ppq(*candidate, start, end);
            if err > worst_err {
                worst_err = err;
                worst_idx = left + 1 + offset;
            }
        }

        if worst_err > max_error && worst_idx > left && worst_idx < right {
            keep[worst_idx] = true;
            if worst_idx + 1 < right {
                stack.push((worst_idx, right));
            }
            if left + 1 < worst_idx {
                stack.push((left, worst_idx));
            }
        }
    }
}

fn measure_max_vertical_error(
    points: &[AutomationBreakpoint],
    kept_indices: &[usize],
) -> (f64, Option<u64>) {
    if points.len() < MIN_POINTS_FOR_REDUCTION || kept_indices.len() < MIN_POINTS_FOR_REDUCTION {
        return (0.0, None);
    }
    let mut max_err = 0.0;
    let mut worst_tick = None;

    for pair in kept_indices.windows(2) {
        let start_idx = pair[0];
        let end_idx = pair[1];
        if end_idx <= start_idx + 1 {
            continue;
        }
        let start = points[start_idx];
        let end = points[end_idx];
        for candidate in &points[(start_idx + 1)..end_idx] {
            let err = vertical_error_on_ppq(*candidate, start, end);
            if err > max_err {
                max_err = err;
                worst_tick = Some(candidate.tick_ppq);
            }
        }
    }

    (flush_subnormal(max_err), worst_tick)
}

pub fn reduce_automation_lane(
    lane_id: &str,
    points: &[AutomationBreakpoint],
    config: &LaneReductionConfig,
) -> Result<LaneReductionResult, LaneReductionError> {
    config.validate()?;
    validate_breakpoints(points, config)?;

    let sanitized: Vec<AutomationBreakpoint> = points
        .iter()
        .map(|point| AutomationBreakpoint {
            tick_ppq: point.tick_ppq,
            value: flush_subnormal(point.value),
            curve_shape: point.curve_shape,
            locked: point.locked,
        })
        .collect();

    let original_digest = compute_lane_digest(config.ppq, &sanitized);
    let input_count = sanitized.len();

    if input_count == 0 {
        let audit = ReductionAuditReport {
            input_count: 0,
            output_count: 0,
            removed_count: 0,
            protected_count: 0,
            compression_ratio: 0.0,
            max_vertical_error: 0.0,
            worst_error_tick_ppq: None,
            meets_error_bound: true,
            meets_compression_target: config.min_compression_ratio == 0.0,
            original_digest,
            reduced_digest: original_digest,
            protected_reasons: BTreeMap::new(),
        };
        let undo_snapshot = ReductionUndoSnapshot {
            lane_id: lane_id.to_owned(),
            ppq: config.ppq,
            original_points: Vec::new(),
            original_digest,
            reduced_digest: original_digest,
        };
        return Ok(LaneReductionResult {
            points: Vec::new(),
            protected: Vec::new(),
            audit,
            undo_snapshot,
        });
    }

    let protected_map = detect_protected_indices(&sanitized, config);
    let mut keep = vec![false; input_count];
    keep[0] = true;
    keep[input_count - 1] = true;

    let mut protected = Vec::with_capacity(protected_map.len());
    let mut protected_reasons: BTreeMap<ProtectionReason, usize> = BTreeMap::new();
    for (&index, &reason) in &protected_map {
        keep[index] = true;
        protected.push(ProtectedBreakpoint {
            index,
            tick_ppq: sanitized[index].tick_ppq,
            reason,
        });
        *protected_reasons.entry(reason).or_insert(0) += 1;
    }

    if input_count > MIN_POINTS_FOR_REDUCTION {
        let mut anchors = Vec::new();
        for (index, &is_kept) in keep.iter().enumerate() {
            if is_kept {
                anchors.push(index);
            }
        }
        for pair in anchors.windows(2) {
            rdp_mark_segment(
                &sanitized,
                pair[0],
                pair[1],
                config.max_value_error,
                &mut keep,
            );
        }
    }

    let mut kept_indices = Vec::new();
    let mut reduced_points = Vec::new();
    for (index, &is_kept) in keep.iter().enumerate() {
        if is_kept {
            kept_indices.push(index);
            reduced_points.push(sanitized[index]);
        }
    }

    let reduced_digest = compute_lane_digest(config.ppq, &reduced_points);
    let output_count = reduced_points.len();
    let removed_count = input_count.saturating_sub(output_count);
    let compression_ratio = if input_count == 0 {
        0.0
    } else {
        removed_count as f64 / input_count as f64
    };
    let (max_vertical_error, worst_error_tick_ppq) =
        measure_max_vertical_error(&sanitized, &kept_indices);
    let meets_error_bound = max_vertical_error <= config.max_value_error;
    let meets_compression_target = compression_ratio >= config.min_compression_ratio;

    let audit = ReductionAuditReport {
        input_count,
        output_count,
        removed_count,
        protected_count: protected.len(),
        compression_ratio,
        max_vertical_error,
        worst_error_tick_ppq,
        meets_error_bound,
        meets_compression_target,
        original_digest,
        reduced_digest,
        protected_reasons,
    };

    let undo_snapshot = ReductionUndoSnapshot {
        lane_id: lane_id.to_owned(),
        ppq: config.ppq,
        original_points: sanitized,
        original_digest,
        reduced_digest,
    };

    Ok(LaneReductionResult {
        points: reduced_points,
        protected,
        audit,
        undo_snapshot,
    })
}

pub fn restore_from_snapshot(
    snapshot: &ReductionUndoSnapshot,
) -> Result<Vec<AutomationBreakpoint>, LaneReductionError> {
    if snapshot.original_points.is_empty() {
        return Err(LaneReductionError::SnapshotEmpty);
    }
    let actual_digest = compute_lane_digest(snapshot.ppq, &snapshot.original_points);
    if actual_digest != snapshot.original_digest {
        return Err(LaneReductionError::SnapshotMismatch {
            expected_digest: snapshot.original_digest,
            actual_digest,
        });
    }
    Ok(snapshot.original_points.clone())
}
