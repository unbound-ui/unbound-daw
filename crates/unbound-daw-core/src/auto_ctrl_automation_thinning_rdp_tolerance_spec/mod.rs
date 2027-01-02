use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AutomationPoint {
    pub tick: u64,
    pub value: f64,
}

impl AutomationPoint {
    pub fn new(tick: u64, value: f64) -> Self {
        Self { tick, value }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum InflectionKind {
    SegmentEndpoint,
    LocalPeak,
    LocalTrough,
    StepJump,
    ZeroCrossing,
    LockedAnchor,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThinningPreset {
    Lossless,
    Mastering,
    Mixing,
    LiveDraft,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RdpToleranceConfig {
    pub epsilon_value: f64,
    pub min_tick_span: u64,
    pub step_jump_threshold: f64,
    pub preserve_local_extrema: bool,
    pub preserve_zero_crossings: bool,
    pub reference_value: f64,
    pub max_output_points: Option<usize>,
    pub use_vertical_distance: bool,
    pub tick_scale: f64,
}

impl Default for RdpToleranceConfig {
    fn default() -> Self {
        preset_config(ThinningPreset::Mixing)
    }
}

pub fn preset_config(preset: ThinningPreset) -> RdpToleranceConfig {
    match preset {
        ThinningPreset::Lossless => RdpToleranceConfig {
            epsilon_value: 0.0,
            min_tick_span: 16,
            step_jump_threshold: 0.2,
            preserve_local_extrema: true,
            preserve_zero_crossings: true,
            reference_value: 0.0,
            max_output_points: None,
            use_vertical_distance: true,
            tick_scale: 480.0,
        },
        ThinningPreset::Mastering => RdpToleranceConfig {
            epsilon_value: 0.002,
            min_tick_span: 24,
            step_jump_threshold: 0.25,
            preserve_local_extrema: true,
            preserve_zero_crossings: true,
            reference_value: 0.0,
            max_output_points: None,
            use_vertical_distance: true,
            tick_scale: 480.0,
        },
        ThinningPreset::Mixing => RdpToleranceConfig {
            epsilon_value: 0.01,
            min_tick_span: 48,
            step_jump_threshold: 0.3,
            preserve_local_extrema: true,
            preserve_zero_crossings: false,
            reference_value: 0.0,
            max_output_points: None,
            use_vertical_distance: true,
            tick_scale: 480.0,
        },
        ThinningPreset::LiveDraft => RdpToleranceConfig {
            epsilon_value: 0.03,
            min_tick_span: 96,
            step_jump_threshold: 0.4,
            preserve_local_extrema: true,
            preserve_zero_crossings: false,
            reference_value: 0.0,
            max_output_points: None,
            use_vertical_distance: true,
            tick_scale: 480.0,
        },
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum ThinningError {
    TooFewPoints,
    NonFiniteValue {
        index: usize,
    },
    NonMonotonicTick {
        index: usize,
        previous: u64,
        current: u64,
    },
    InvalidTolerance {
        value: f64,
    },
    InvalidStepThreshold {
        value: f64,
    },
    InvalidReferenceValue {
        value: f64,
    },
    InvalidTickScale {
        value: f64,
    },
    InvalidMaxPoints {
        limit: usize,
    },
    LockedIndexOutOfBounds {
        index: usize,
        length: usize,
    },
}

impl fmt::Display for ThinningError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ThinningError::TooFewPoints => {
                write!(formatter, "自动化曲线点数不足，至少需要两个控制点")
            }
            ThinningError::NonFiniteValue { index } => {
                write!(formatter, "第 {index} 个控制点的数值不是有限浮点数")
            }
            ThinningError::NonMonotonicTick {
                index,
                previous,
                current,
            } => write!(
                formatter,
                "第 {index} 个控制点的时间刻未严格递增：前值为 {previous}，当前为 {current}"
            ),
            ThinningError::InvalidTolerance { value } => {
                write!(formatter, "抽稀容差无效：{value}，必须为非负有限浮点数")
            }
            ThinningError::InvalidStepThreshold { value } => {
                write!(formatter, "阶跃阈值无效：{value}，必须为非负有限浮点数")
            }
            ThinningError::InvalidReferenceValue { value } => {
                write!(formatter, "参考基准值无效：{value}，必须为有限浮点数")
            }
            ThinningError::InvalidTickScale { value } => {
                write!(formatter, "时间刻缩放系数无效：{value}，必须为正有限浮点数")
            }
            ThinningError::InvalidMaxPoints { limit } => {
                write!(formatter, "输出点数上限无效：{limit}，至少应为 2")
            }
            ThinningError::LockedIndexOutOfBounds { index, length } => {
                write!(formatter, "锁定拐点索引 {index} 越界，总点数为 {length}")
            }
        }
    }
}

impl std::error::Error for ThinningError {}

#[derive(Debug, Clone, PartialEq)]
pub struct ThinningStats {
    pub input_count: usize,
    pub output_count: usize,
    pub removed_count: usize,
    pub compression_ratio: f64,
    pub max_vertical_error: f64,
    pub mean_vertical_error: f64,
    pub preserved_anchors: BTreeMap<usize, BTreeSet<InflectionKind>>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ThinningResult {
    pub points: Vec<AutomationPoint>,
    pub kept_indices: Vec<usize>,
    pub stats: ThinningStats,
}

pub fn validate_config(config: &RdpToleranceConfig) -> Result<(), ThinningError> {
    if !config.epsilon_value.is_finite() || config.epsilon_value < 0.0 {
        return Err(ThinningError::InvalidTolerance {
            value: config.epsilon_value,
        });
    }
    if !config.step_jump_threshold.is_finite() || config.step_jump_threshold < 0.0 {
        return Err(ThinningError::InvalidStepThreshold {
            value: config.step_jump_threshold,
        });
    }
    if !config.reference_value.is_finite() {
        return Err(ThinningError::InvalidReferenceValue {
            value: config.reference_value,
        });
    }
    if !config.tick_scale.is_finite() || config.tick_scale <= 0.0 {
        return Err(ThinningError::InvalidTickScale {
            value: config.tick_scale,
        });
    }
    if let Some(limit) = config.max_output_points
        && limit < 2
    {
        return Err(ThinningError::InvalidMaxPoints { limit });
    }
    Ok(())
}

pub fn validate_points(points: &[AutomationPoint]) -> Result<(), ThinningError> {
    if points.len() < 2 {
        return Err(ThinningError::TooFewPoints);
    }
    for (index, point) in points.iter().enumerate() {
        if !point.value.is_finite() {
            return Err(ThinningError::NonFiniteValue { index });
        }
        if index > 0 {
            let previous = points[index - 1].tick;
            if point.tick <= previous {
                return Err(ThinningError::NonMonotonicTick {
                    index,
                    previous,
                    current: point.tick,
                });
            }
        }
    }
    Ok(())
}

pub fn interpolate_value(start: AutomationPoint, end: AutomationPoint, tick: u64) -> f64 {
    if end.tick == start.tick {
        return start.value;
    }
    let ratio = (tick as f64 - start.tick as f64) / (end.tick as f64 - start.tick as f64);
    start.value + ratio * (end.value - start.value)
}

pub fn vertical_deviation(
    point: AutomationPoint,
    start: AutomationPoint,
    end: AutomationPoint,
) -> f64 {
    let interpolated = interpolate_value(start, end, point.tick);
    (point.value - interpolated).abs()
}

pub fn perpendicular_deviation(
    point: AutomationPoint,
    start: AutomationPoint,
    end: AutomationPoint,
    tick_scale: f64,
) -> f64 {
    let dx = (end.tick as f64 - start.tick as f64) / tick_scale;
    let dy = end.value - start.value;
    let norm = (dx * dx + dy * dy).sqrt();
    if norm <= f64::EPSILON {
        let pdx = (point.tick as f64 - start.tick as f64) / tick_scale;
        let pdy = point.value - start.value;
        return (pdx * pdx + pdy * pdy).sqrt();
    }
    let px = (point.tick as f64 - start.tick as f64) / tick_scale;
    let py = point.value - start.value;
    (px * dy - py * dx).abs() / norm
}

fn deviation_for_config(
    point: AutomationPoint,
    start: AutomationPoint,
    end: AutomationPoint,
    config: &RdpToleranceConfig,
) -> f64 {
    if config.use_vertical_distance {
        vertical_deviation(point, start, end)
    } else {
        perpendicular_deviation(point, start, end, config.tick_scale)
    }
}

fn record_anchor(
    anchors: &mut BTreeMap<usize, BTreeSet<InflectionKind>>,
    index: usize,
    kind: InflectionKind,
) {
    anchors.entry(index).or_default().insert(kind);
}

pub fn detect_key_inflections(
    points: &[AutomationPoint],
    config: &RdpToleranceConfig,
    manual_locks: &BTreeSet<usize>,
) -> Result<BTreeMap<usize, BTreeSet<InflectionKind>>, ThinningError> {
    validate_config(config)?;
    validate_points(points)?;

    let length = points.len();
    for &index in manual_locks {
        if index >= length {
            return Err(ThinningError::LockedIndexOutOfBounds { index, length });
        }
    }

    let mut anchors: BTreeMap<usize, BTreeSet<InflectionKind>> = BTreeMap::new();
    record_anchor(&mut anchors, 0, InflectionKind::SegmentEndpoint);
    record_anchor(&mut anchors, length - 1, InflectionKind::SegmentEndpoint);

    for &index in manual_locks {
        record_anchor(&mut anchors, index, InflectionKind::LockedAnchor);
    }

    for index in 1..length {
        let prev = points[index - 1];
        let curr = points[index];
        let delta = (curr.value - prev.value).abs();
        let tick_span = curr.tick - prev.tick;
        if config.step_jump_threshold > 0.0
            && delta >= config.step_jump_threshold
            && tick_span <= config.min_tick_span
        {
            record_anchor(&mut anchors, index - 1, InflectionKind::StepJump);
            record_anchor(&mut anchors, index, InflectionKind::StepJump);
        }
        if config.preserve_zero_crossings {
            let prev_rel = prev.value - config.reference_value;
            let curr_rel = curr.value - config.reference_value;
            if (prev_rel < 0.0 && curr_rel > 0.0) || (prev_rel > 0.0 && curr_rel < 0.0) {
                record_anchor(&mut anchors, index - 1, InflectionKind::ZeroCrossing);
                record_anchor(&mut anchors, index, InflectionKind::ZeroCrossing);
            }
        }
    }

    if config.preserve_local_extrema && length >= 3 {
        for index in 1..(length - 1) {
            let prev = points[index - 1].value;
            let curr = points[index].value;
            let next = points[index + 1].value;
            if curr > prev && curr > next {
                record_anchor(&mut anchors, index, InflectionKind::LocalPeak);
            } else if curr < prev && curr < next {
                record_anchor(&mut anchors, index, InflectionKind::LocalTrough);
            }
        }
    }

    Ok(anchors)
}

fn rdp_span(
    points: &[AutomationPoint],
    start: usize,
    end: usize,
    config: &RdpToleranceConfig,
    kept: &mut BTreeSet<usize>,
) {
    let mut stack: Vec<(usize, usize)> = Vec::new();
    stack.push((start, end));

    while let Some((left, right)) = stack.pop() {
        if right <= left + 1 {
            continue;
        }
        let mut best_index = None;
        let mut best_error = -1.0_f64;
        for index in (left + 1)..right {
            let err = deviation_for_config(points[index], points[left], points[right], config);
            if err > best_error {
                best_error = err;
                best_index = Some(index);
            }
        }
        if let Some(split) = best_index
            && best_error > config.epsilon_value
        {
            kept.insert(split);
            stack.push((left, split));
            stack.push((split, right));
        }
    }
}

fn prune_to_limit(
    points: &[AutomationPoint],
    kept: &mut BTreeSet<usize>,
    locked: &BTreeMap<usize, BTreeSet<InflectionKind>>,
    limit: usize,
) {
    while kept.len() > limit {
        let ordered: Vec<usize> = kept.iter().copied().collect();
        let mut candidate: Option<(usize, f64)> = None;
        for pos in 1..(ordered.len() - 1) {
            let idx = ordered[pos];
            if locked.contains_key(&idx) {
                continue;
            }
            let left = ordered[pos - 1];
            let right = ordered[pos + 1];
            let err = vertical_deviation(points[idx], points[left], points[right]);
            match candidate {
                None => candidate = Some((idx, err)),
                Some((_, best_err)) if err < best_err => candidate = Some((idx, err)),
                _ => {}
            }
        }
        match candidate {
            Some((remove_idx, _)) => {
                kept.remove(&remove_idx);
            }
            None => break,
        }
    }
}

fn compute_error_metrics(original: &[AutomationPoint], kept_indices: &[usize]) -> (f64, f64) {
    let mut max_error = 0.0_f64;
    let mut sum_error = 0.0_f64;
    let mut seg = 0_usize;

    for (index, &point) in original.iter().enumerate() {
        while seg + 1 < kept_indices.len() && kept_indices[seg + 1] < index {
            seg += 1;
        }
        let left_idx = kept_indices[seg];
        let right_idx = if seg + 1 < kept_indices.len() {
            kept_indices[seg + 1]
        } else {
            left_idx
        };
        let err = if index == left_idx || index == right_idx {
            0.0
        } else {
            vertical_deviation(point, original[left_idx], original[right_idx])
        };
        if err > max_error {
            max_error = err;
        }
        sum_error += err;
    }

    let mean_error = sum_error / (original.len() as f64);
    (max_error, mean_error)
}

pub fn thin_automation_curve(
    points: &[AutomationPoint],
    config: &RdpToleranceConfig,
    manual_locks: &BTreeSet<usize>,
) -> Result<ThinningResult, ThinningError> {
    let preserved_anchors = detect_key_inflections(points, config, manual_locks)?;
    let anchor_indices: Vec<usize> = preserved_anchors.keys().copied().collect();

    let mut kept: BTreeSet<usize> = preserved_anchors.keys().copied().collect();
    for pair in anchor_indices.windows(2) {
        rdp_span(points, pair[0], pair[1], config, &mut kept);
    }

    if let Some(limit) = config.max_output_points {
        prune_to_limit(points, &mut kept, &preserved_anchors, limit);
    }

    let kept_indices: Vec<usize> = kept.into_iter().collect();
    let thinned_points: Vec<AutomationPoint> =
        kept_indices.iter().map(|&idx| points[idx]).collect();
    let input_count = points.len();
    let output_count = thinned_points.len();
    let removed_count = input_count - output_count;
    let compression_ratio = (output_count as f64) / (input_count as f64);
    let (max_vertical_error, mean_vertical_error) = compute_error_metrics(points, &kept_indices);

    Ok(ThinningResult {
        points: thinned_points,
        kept_indices,
        stats: ThinningStats {
            input_count,
            output_count,
            removed_count,
            compression_ratio,
            max_vertical_error,
            mean_vertical_error,
            preserved_anchors,
        },
    })
}

pub fn verify_tolerance_bound(
    original: &[AutomationPoint],
    result: &ThinningResult,
    tolerance: f64,
) -> bool {
    if original.is_empty() || result.kept_indices.is_empty() || !tolerance.is_finite() {
        return false;
    }
    let (max_error, _) = compute_error_metrics(original, &result.kept_indices);
    max_error <= tolerance + 1e-9
}

#[cfg(test)]
mod tests;
