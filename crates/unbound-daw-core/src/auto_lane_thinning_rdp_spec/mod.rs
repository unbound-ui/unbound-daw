use std::collections::BTreeSet;
use std::error::Error;
use std::fmt;

const DEFAULT_TOLERANCE_NORM: f64 = 0.01;
const DEFAULT_INFLECTION_EPSILON: f64 = 1e-9;
const MIN_SPAN: f64 = 1e-12;
const FNV_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV_PRIME: u64 = 0x100000001b3;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AutoPoint {
    pub time: f64,
    pub value: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ThinningConfig {
    pub tolerance_norm: f64,
    pub time_span: Option<f64>,
    pub value_span: Option<f64>,
    pub keep_endpoints: bool,
    pub keep_inflections: bool,
    pub inflection_epsilon: f64,
    pub max_error_bound: Option<f64>,
}

impl Default for ThinningConfig {
    fn default() -> Self {
        Self {
            tolerance_norm: DEFAULT_TOLERANCE_NORM,
            time_span: None,
            value_span: None,
            keep_endpoints: true,
            keep_inflections: true,
            inflection_epsilon: DEFAULT_INFLECTION_EPSILON,
            max_error_bound: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum ThinningError {
    InsufficientPoints { count: usize },
    NonFinitePoint { index: usize },
    UnsortedTime { index: usize, prev: f64, curr: f64 },
    InvalidTolerance { value: f64 },
    InvalidSpan { field: &'static str, value: f64 },
    InvalidInflectionEpsilon { value: f64 },
    InvalidMaxErrorBound { value: f64 },
    ErrorBoundExceeded { actual: f64, bound: f64 },
}

impl ThinningError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::InsufficientPoints { count } => {
                format!("自动化曲线点数不足：当前 {count} 个点，至少需要 2 个点")
            }
            Self::NonFinitePoint { index } => {
                format!("自动化曲线第 {index} 个点包含非有限数值（NaN 或无穷大）")
            }
            Self::UnsortedTime { index, prev, curr } => {
                format!(
                    "自动化曲线时间戳未严格递增：第 {index} 个点时间 {curr} 不大于前一点时间 {prev}"
                )
            }
            Self::InvalidTolerance { value } => {
                format!("归一化容差阈值无效：{value}，必须为大于等于 0 的有限数值")
            }
            Self::InvalidSpan { field, value } => {
                format!("归一化跨度 {field} 无效：{value}，必须为大于 0 的有限数值")
            }
            Self::InvalidInflectionEpsilon { value } => {
                format!("拐点判定阈值无效：{value}，必须为大于等于 0 的有限数值")
            }
            Self::InvalidMaxErrorBound { value } => {
                format!("最大误差上界无效：{value}，必须为大于等于 0 的有限数值")
            }
            Self::ErrorBoundExceeded { actual, bound } => {
                format!(
                    "抽稀结果超出最大误差上界：实际最大归一化误差 {actual:.6} 大于上界 {bound:.6}"
                )
            }
        }
    }
}

impl fmt::Display for ThinningError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl Error for ThinningError {}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ThinningStats {
    pub original_count: usize,
    pub retained_count: usize,
    pub removed_count: usize,
    pub forced_endpoint_count: usize,
    pub forced_inflection_count: usize,
    pub compression_ratio: f64,
    pub reduction_ratio: f64,
    pub time_span_used: f64,
    pub value_span_used: f64,
    pub max_perp_error_norm: f64,
    pub max_value_error: f64,
    pub max_value_error_norm: f64,
    pub digest_fnv1a64: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ThinningResult {
    pub points: Vec<AutoPoint>,
    pub retained_indices: Vec<usize>,
    pub stats: ThinningStats,
}

impl ThinningConfig {
    pub fn validate(&self) -> Result<(), ThinningError> {
        if !self.tolerance_norm.is_finite() || self.tolerance_norm < 0.0 {
            return Err(ThinningError::InvalidTolerance {
                value: self.tolerance_norm,
            });
        }
        if let Some(span) = self.time_span
            && (!span.is_finite() || span <= 0.0)
        {
            return Err(ThinningError::InvalidSpan {
                field: "时间跨度",
                value: span,
            });
        }
        if let Some(span) = self.value_span
            && (!span.is_finite() || span <= 0.0)
        {
            return Err(ThinningError::InvalidSpan {
                field: "数值跨度",
                value: span,
            });
        }
        if !self.inflection_epsilon.is_finite() || self.inflection_epsilon < 0.0 {
            return Err(ThinningError::InvalidInflectionEpsilon {
                value: self.inflection_epsilon,
            });
        }
        if let Some(bound) = self.max_error_bound
            && (!bound.is_finite() || bound < 0.0)
        {
            return Err(ThinningError::InvalidMaxErrorBound { value: bound });
        }
        Ok(())
    }
}

pub fn validate_curve(points: &[AutoPoint]) -> Result<(), ThinningError> {
    if points.len() < 2 {
        return Err(ThinningError::InsufficientPoints {
            count: points.len(),
        });
    }
    for (index, pt) in points.iter().enumerate() {
        if !pt.time.is_finite() || !pt.value.is_finite() {
            return Err(ThinningError::NonFinitePoint { index });
        }
        if index > 0 {
            let prev = points[index - 1].time;
            if pt.time <= prev {
                return Err(ThinningError::UnsortedTime {
                    index,
                    prev,
                    curr: pt.time,
                });
            }
        }
    }
    Ok(())
}

pub fn resolve_spans(points: &[AutoPoint], config: &ThinningConfig) -> (f64, f64) {
    let time_span = match config.time_span {
        Some(span) => span,
        None => {
            let min_t = points.first().map_or(0.0, |p| p.time);
            let max_t = points.last().map_or(0.0, |p| p.time);
            (max_t - min_t).abs().max(MIN_SPAN)
        }
    };
    let value_span = match config.value_span {
        Some(span) => span,
        None => {
            let mut min_v = f64::INFINITY;
            let mut max_v = f64::NEG_INFINITY;
            for pt in points {
                if pt.value < min_v {
                    min_v = pt.value;
                }
                if pt.value > max_v {
                    max_v = pt.value;
                }
            }
            if min_v.is_finite() && max_v.is_finite() {
                (max_v - min_v).abs().max(MIN_SPAN)
            } else {
                1.0
            }
        }
    };
    (time_span, value_span)
}

pub fn detect_inflection_indices(points: &[AutoPoint], epsilon: f64) -> Vec<usize> {
    if points.len() < 3 {
        return Vec::new();
    }
    let mut result = Vec::new();
    let mut prev_dir: i8 = 0;
    let mut plateau_start: usize = 0;
    for i in 1..points.len() {
        let dt = points[i].time - points[i - 1].time;
        let dv = points[i].value - points[i - 1].value;
        let slope = if dt > 0.0 { dv / dt } else { 0.0 };
        let curr_dir = if slope > epsilon {
            1
        } else if slope < -epsilon {
            -1
        } else {
            0
        };
        if curr_dir != 0 {
            if prev_dir != 0 && curr_dir != prev_dir {
                let idx = if plateau_start > 0 {
                    plateau_start
                } else {
                    i - 1
                };
                if result.last().copied() != Some(idx) && idx > 0 && idx + 1 < points.len() {
                    result.push(idx);
                }
                if plateau_start > 0 && i - 1 != idx && i - 1 < points.len() - 1 {
                    result.push(i - 1);
                }
            }
            prev_dir = curr_dir;
            plateau_start = 0;
        } else if prev_dir != 0 && plateau_start == 0 {
            plateau_start = i - 1;
        }
    }
    result
}

pub fn normalized_perp_distance(
    point: AutoPoint,
    start: AutoPoint,
    end: AutoPoint,
    time_span: f64,
    value_span: f64,
) -> f64 {
    let ts = time_span.max(MIN_SPAN);
    let vs = value_span.max(MIN_SPAN);
    let px = point.time / ts;
    let py = point.value / vs;
    let sx = start.time / ts;
    let sy = start.value / vs;
    let ex = end.time / ts;
    let ey = end.value / vs;
    let dx = ex - sx;
    let dy = ey - sy;
    let seg_len = (dx * dx + dy * dy).sqrt();
    if seg_len <= MIN_SPAN {
        let vx = px - sx;
        let vy = py - sy;
        return (vx * vx + vy * vy).sqrt();
    }
    ((dy * px - dx * py) + (ex * sy - ey * sx)).abs() / seg_len
}

pub fn max_envelope_error(
    original: &[AutoPoint],
    retained_indices: &[usize],
    time_span: f64,
    value_span: f64,
) -> (f64, f64, f64) {
    if original.is_empty() || retained_indices.is_empty() {
        return (0.0, 0.0, 0.0);
    }
    let vs = value_span.max(MIN_SPAN);
    let mut max_perp_norm = 0.0_f64;
    let mut max_val_err = 0.0_f64;
    for pair in retained_indices.windows(2) {
        let start_idx = pair[0];
        let end_idx = pair[1];
        let start = original[start_idx];
        let end = original[end_idx];
        let dt = end.time - start.time;
        for pt in original
            .iter()
            .take(end_idx)
            .skip(start_idx.saturating_add(1))
        {
            let perp = normalized_perp_distance(*pt, start, end, time_span, value_span);
            if perp > max_perp_norm {
                max_perp_norm = perp;
            }
            let interp = if dt.abs() <= MIN_SPAN {
                start.value
            } else {
                let ratio = (pt.time - start.time) / dt;
                start.value + (end.value - start.value) * ratio
            };
            let val_err = (pt.value - interp).abs();
            if val_err > max_val_err {
                max_val_err = val_err;
            }
        }
    }
    (max_perp_norm, max_val_err, max_val_err / vs)
}

pub fn compute_curve_digest(points: &[AutoPoint]) -> u64 {
    let mut hash = FNV_OFFSET_BASIS;
    for pt in points {
        for byte in pt.time.to_le_bytes() {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(FNV_PRIME);
        }
        for byte in pt.value.to_le_bytes() {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(FNV_PRIME);
        }
    }
    hash
}

pub fn thin_automation_lane(
    points: &[AutoPoint],
    config: &ThinningConfig,
) -> Result<ThinningResult, ThinningError> {
    config.validate()?;
    validate_curve(points)?;
    let (time_span, value_span) = resolve_spans(points, config);
    let last_idx = points.len() - 1;
    let mut keep = BTreeSet::new();
    keep.insert(0);
    keep.insert(last_idx);
    let forced_endpoint_count = if config.keep_endpoints { 2 } else { 0 };
    let inflection_indices = if config.keep_inflections {
        detect_inflection_indices(points, config.inflection_epsilon)
    } else {
        Vec::new()
    };
    let mut forced_inflection_count = 0usize;
    for idx in &inflection_indices {
        if keep.insert(*idx) {
            forced_inflection_count += 1;
        }
    }
    let anchors: Vec<usize> = keep.iter().copied().collect();
    let mut stack = Vec::new();
    for pair in anchors.windows(2) {
        stack.push((pair[0], pair[1]));
    }
    while let Some((lo, hi)) = stack.pop() {
        if hi <= lo + 1 {
            continue;
        }
        let mut best_idx = lo;
        let mut best_dist = -1.0_f64;
        for (offset, pt) in points[lo + 1..hi].iter().enumerate() {
            let idx = lo + 1 + offset;
            let dist = normalized_perp_distance(*pt, points[lo], points[hi], time_span, value_span);
            if dist > best_dist {
                best_dist = dist;
                best_idx = idx;
            }
        }
        if best_dist > config.tolerance_norm && best_idx > lo && best_idx < hi {
            keep.insert(best_idx);
            stack.push((lo, best_idx));
            stack.push((best_idx, hi));
        }
    }
    let retained_indices: Vec<usize> = keep.into_iter().collect();
    let (max_perp_error_norm, max_value_error, max_value_error_norm) =
        max_envelope_error(points, &retained_indices, time_span, value_span);
    if let Some(bound) = config.max_error_bound
        && max_perp_error_norm > bound
    {
        return Err(ThinningError::ErrorBoundExceeded {
            actual: max_perp_error_norm,
            bound,
        });
    }
    let out_points: Vec<AutoPoint> = retained_indices.iter().map(|i| points[*i]).collect();
    let original_count = points.len();
    let retained_count = out_points.len();
    let removed_count = original_count.saturating_sub(retained_count);
    let compression_ratio = original_count as f64 / retained_count as f64;
    let reduction_ratio = removed_count as f64 / original_count as f64;
    let digest_fnv1a64 = compute_curve_digest(&out_points);
    Ok(ThinningResult {
        points: out_points,
        retained_indices,
        stats: ThinningStats {
            original_count,
            retained_count,
            removed_count,
            forced_endpoint_count,
            forced_inflection_count,
            compression_ratio,
            reduction_ratio,
            time_span_used: time_span,
            value_span_used: value_span,
            max_perp_error_norm,
            max_value_error,
            max_value_error_norm,
            digest_fnv1a64,
        },
    })
}

#[cfg(test)]
mod tests;
