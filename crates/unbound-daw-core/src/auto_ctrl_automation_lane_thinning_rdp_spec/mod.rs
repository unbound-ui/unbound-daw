use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AutomationPoint {
    pub tick: f64,
    pub value: f64,
    pub locked: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ThinningTolerance {
    pub max_vertical_error: f64,
    pub max_perpendicular_error: f64,
    pub time_normalization_span: f64,
    pub max_slope_delta: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DeviationMetrics {
    pub vertical_error: f64,
    pub perpendicular_error: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ThinningReport {
    pub kept_indices: Vec<usize>,
    pub kept_points: Vec<AutomationPoint>,
    pub max_vertical_error: f64,
    pub max_perpendicular_error: f64,
    pub max_slope_delta: f64,
    pub removed_count: usize,
    pub locked_kept_count: usize,
    pub endpoint_protected: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ThinningError {
    EmptyInput,
    NonFinitePoint {
        index: usize,
    },
    NegativeTimestamp {
        index: usize,
        tick: f64,
    },
    NonMonotonicTimestamp {
        prev_index: usize,
        prev_tick: f64,
        index: usize,
        tick: f64,
    },
    InvalidTolerance {
        field: &'static str,
        value: f64,
    },
    InvalidKeptIndex {
        index: usize,
        len: usize,
    },
    NonMonotonicKeptIndices {
        prev_index: usize,
        index: usize,
    },
    MissingEndpointProtection {
        endpoint: &'static str,
    },
    DroppedLockedNode {
        index: usize,
    },
    MaxVerticalErrorExceeded {
        index: usize,
        actual: f64,
        limit: f64,
    },
    MaxPerpendicularErrorExceeded {
        index: usize,
        actual: f64,
        limit: f64,
    },
    MaxSlopeDeltaExceeded {
        index: usize,
        actual: f64,
        limit: f64,
    },
}

impl fmt::Display for ThinningError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyInput => {
                write!(f, "自动化包络节点列表为空，无法执行抽稀校验")
            }
            Self::NonFinitePoint { index } => {
                write!(f, "节点索引 {} 包含非有限数值", index)
            }
            Self::NegativeTimestamp { index, tick } => {
                write!(f, "节点索引 {} 的时间戳 {} 为负数", index, tick)
            }
            Self::NonMonotonicTimestamp {
                prev_index,
                prev_tick,
                index,
                tick,
            } => {
                write!(
                    f,
                    "时间戳未保持严格单调递增：索引 {} ({}) 后出现索引 {} ({})",
                    prev_index, prev_tick, index, tick
                )
            }
            Self::InvalidTolerance { field, value } => {
                write!(f, "抽稀容差参数 {} 无效：{}", field, value)
            }
            Self::InvalidKeptIndex { index, len } => {
                write!(f, "保留节点索引 {} 超出有效范围（长度 {}）", index, len)
            }
            Self::NonMonotonicKeptIndices { prev_index, index } => {
                write!(
                    f,
                    "保留节点索引未保持严格单调递增：{} 后出现 {}",
                    prev_index, index
                )
            }
            Self::MissingEndpointProtection { endpoint } => {
                write!(f, "首尾端点保护校验失败：缺少{}节点", endpoint)
            }
            Self::DroppedLockedNode { index } => {
                write!(f, "锁定节点保护校验失败：索引 {} 的锁定节点被移除", index)
            }
            Self::MaxVerticalErrorExceeded {
                index,
                actual,
                limit,
            } => {
                write!(
                    f,
                    "最大垂直偏差超限：索引 {} 偏差 {} 超过容差 {}",
                    index, actual, limit
                )
            }
            Self::MaxPerpendicularErrorExceeded {
                index,
                actual,
                limit,
            } => {
                write!(
                    f,
                    "最大归一化垂直偏差超限：索引 {} 偏差 {} 超过容差 {}",
                    index, actual, limit
                )
            }
            Self::MaxSlopeDeltaExceeded {
                index,
                actual,
                limit,
            } => {
                write!(
                    f,
                    "斜率保真校验失败：索引 {} 斜率偏差 {} 超过容差 {}",
                    index, actual, limit
                )
            }
        }
    }
}

impl std::error::Error for ThinningError {}

pub fn validate_tolerance(tolerance: &ThinningTolerance) -> Result<(), ThinningError> {
    if !tolerance.max_vertical_error.is_finite() || tolerance.max_vertical_error < 0.0 {
        return Err(ThinningError::InvalidTolerance {
            field: "垂直偏差容差",
            value: tolerance.max_vertical_error,
        });
    }
    if !tolerance.max_perpendicular_error.is_finite() || tolerance.max_perpendicular_error < 0.0 {
        return Err(ThinningError::InvalidTolerance {
            field: "归一化垂直偏差容差",
            value: tolerance.max_perpendicular_error,
        });
    }
    if !tolerance.time_normalization_span.is_finite() || tolerance.time_normalization_span <= 0.0 {
        return Err(ThinningError::InvalidTolerance {
            field: "时间归一化跨度",
            value: tolerance.time_normalization_span,
        });
    }
    if !tolerance.max_slope_delta.is_finite() || tolerance.max_slope_delta < 0.0 {
        return Err(ThinningError::InvalidTolerance {
            field: "斜率偏差容差",
            value: tolerance.max_slope_delta,
        });
    }
    Ok(())
}

pub fn validate_monotonic_points(points: &[AutomationPoint]) -> Result<(), ThinningError> {
    if points.is_empty() {
        return Err(ThinningError::EmptyInput);
    }
    let mut prev_tick: Option<(usize, f64)> = None;
    for (index, point) in points.iter().enumerate() {
        if !point.tick.is_finite() || !point.value.is_finite() {
            return Err(ThinningError::NonFinitePoint { index });
        }
        if point.tick < 0.0 {
            return Err(ThinningError::NegativeTimestamp {
                index,
                tick: point.tick,
            });
        }
        if let Some((prev_index, last_tick)) = prev_tick
            && point.tick <= last_tick
        {
            return Err(ThinningError::NonMonotonicTimestamp {
                prev_index,
                prev_tick: last_tick,
                index,
                tick: point.tick,
            });
        }
        prev_tick = Some((index, point.tick));
    }
    Ok(())
}

pub fn compute_deviation_metrics(
    point: AutomationPoint,
    start: AutomationPoint,
    end: AutomationPoint,
    time_normalization_span: f64,
) -> DeviationMetrics {
    let dt = end.tick - start.tick;
    let dv = end.value - start.value;
    if dt <= 0.0 {
        let diff = (point.value - start.value).abs();
        return DeviationMetrics {
            vertical_error: diff,
            perpendicular_error: diff,
        };
    }

    let ratio = ((point.tick - start.tick) / dt).clamp(0.0, 1.0);
    let interp_value = start.value + ratio * dv;
    let vertical_error = (point.value - interp_value).abs();

    let norm_dt = dt / time_normalization_span;
    let norm_pt_dt = (point.tick - start.tick) / time_normalization_span;
    let norm_pt_dv = point.value - start.value;
    let cross = (norm_dt * norm_pt_dv - dv * norm_pt_dt).abs();
    let hypot = norm_dt.hypot(dv);
    let perpendicular_error = if hypot <= 0.0 {
        vertical_error
    } else {
        cross / hypot
    };

    DeviationMetrics {
        vertical_error,
        perpendicular_error,
    }
}

fn normalized_slope(a: AutomationPoint, b: AutomationPoint, time_normalization_span: f64) -> f64 {
    let dt = (b.tick - a.tick) / time_normalization_span;
    if dt <= 0.0 {
        0.0
    } else {
        (b.value - a.value) / dt
    }
}

fn point_slope_delta(
    points: &[AutomationPoint],
    index: usize,
    seg_slope: f64,
    time_normalization_span: f64,
) -> f64 {
    let left_delta = if index > 0 {
        (normalized_slope(points[index - 1], points[index], time_normalization_span) - seg_slope)
            .abs()
    } else {
        0.0
    };
    let right_delta = if index + 1 < points.len() {
        (normalized_slope(points[index], points[index + 1], time_normalization_span) - seg_slope)
            .abs()
    } else {
        0.0
    };
    left_delta.max(right_delta)
}

fn rdp_span(
    points: &[AutomationPoint],
    start_idx: usize,
    end_idx: usize,
    tolerance: &ThinningTolerance,
    kept: &mut BTreeSet<usize>,
) {
    let mut stack = vec![(start_idx, end_idx)];
    while let Some((lo, hi)) = stack.pop() {
        if hi <= lo + 1 {
            continue;
        }
        let start = points[lo];
        let end = points[hi];
        let seg_slope = normalized_slope(start, end, tolerance.time_normalization_span);

        let mut split_idx: Option<usize> = None;
        let mut best_score = -1.0_f64;

        for (offset, &pt) in points[lo + 1..hi].iter().enumerate() {
            let idx = lo + 1 + offset;
            let metrics =
                compute_deviation_metrics(pt, start, end, tolerance.time_normalization_span);
            let slope_delta =
                point_slope_delta(points, idx, seg_slope, tolerance.time_normalization_span);

            let exceeds = metrics.perpendicular_error > tolerance.max_perpendicular_error
                || metrics.vertical_error > tolerance.max_vertical_error
                || slope_delta > tolerance.max_slope_delta;

            if exceeds {
                let norm_perp = if tolerance.max_perpendicular_error > 0.0 {
                    metrics.perpendicular_error / tolerance.max_perpendicular_error
                } else {
                    metrics.perpendicular_error
                };
                let norm_vert = if tolerance.max_vertical_error > 0.0 {
                    metrics.vertical_error / tolerance.max_vertical_error
                } else {
                    metrics.vertical_error
                };
                let norm_slope = if tolerance.max_slope_delta > 0.0 {
                    slope_delta / tolerance.max_slope_delta
                } else {
                    slope_delta
                };
                let score = norm_perp.max(norm_vert).max(norm_slope);
                if score > best_score {
                    best_score = score;
                    split_idx = Some(idx);
                }
            }
        }

        if let Some(mid) = split_idx {
            kept.insert(mid);
            stack.push((lo, mid));
            stack.push((mid, hi));
        }
    }
}

pub fn rdp_thin_automation_lane(
    points: &[AutomationPoint],
    tolerance: &ThinningTolerance,
) -> Result<ThinningReport, ThinningError> {
    validate_tolerance(tolerance)?;
    validate_monotonic_points(points)?;

    let mut kept = BTreeSet::new();
    let last_idx = points.len() - 1;
    kept.insert(0);
    kept.insert(last_idx);

    for (index, point) in points.iter().enumerate() {
        if point.locked {
            kept.insert(index);
        }
    }

    let anchors: Vec<usize> = kept.iter().copied().collect();
    for pair in anchors.windows(2) {
        rdp_span(points, pair[0], pair[1], tolerance, &mut kept);
    }

    let kept_indices: Vec<usize> = kept.into_iter().collect();
    verify_thinning_report(points, &kept_indices, tolerance)
}

pub fn verify_thinning_report(
    points: &[AutomationPoint],
    kept_indices: &[usize],
    tolerance: &ThinningTolerance,
) -> Result<ThinningReport, ThinningError> {
    validate_tolerance(tolerance)?;
    validate_monotonic_points(points)?;

    let mut kept_set = BTreeSet::new();
    let mut prev: Option<usize> = None;
    for &idx in kept_indices {
        if idx >= points.len() {
            return Err(ThinningError::InvalidKeptIndex {
                index: idx,
                len: points.len(),
            });
        }
        if let Some(prev_idx) = prev
            && idx <= prev_idx
        {
            return Err(ThinningError::NonMonotonicKeptIndices {
                prev_index: prev_idx,
                index: idx,
            });
        }
        kept_set.insert(idx);
        prev = Some(idx);
    }

    let last_idx = points.len() - 1;
    if !kept_set.contains(&0) {
        return Err(ThinningError::MissingEndpointProtection { endpoint: "首" });
    }
    if !kept_set.contains(&last_idx) {
        return Err(ThinningError::MissingEndpointProtection { endpoint: "尾" });
    }

    let mut locked_kept_count = 0usize;
    for (index, point) in points.iter().enumerate() {
        if point.locked {
            if !kept_set.contains(&index) {
                return Err(ThinningError::DroppedLockedNode { index });
            }
            locked_kept_count += 1;
        }
    }

    let mut max_vertical_error = 0.0_f64;
    let mut max_perpendicular_error = 0.0_f64;
    let mut max_slope_delta = 0.0_f64;
    let mut error_by_index: BTreeMap<usize, DeviationMetrics> = BTreeMap::new();

    for pair in kept_indices.windows(2) {
        let lo = pair[0];
        let hi = pair[1];
        let start = points[lo];
        let end = points[hi];
        let seg_slope = normalized_slope(start, end, tolerance.time_normalization_span);

        for idx in lo + 1..hi {
            let metrics = compute_deviation_metrics(
                points[idx],
                start,
                end,
                tolerance.time_normalization_span,
            );
            error_by_index.insert(idx, metrics);

            if metrics.vertical_error > tolerance.max_vertical_error {
                return Err(ThinningError::MaxVerticalErrorExceeded {
                    index: idx,
                    actual: metrics.vertical_error,
                    limit: tolerance.max_vertical_error,
                });
            }
            if metrics.perpendicular_error > tolerance.max_perpendicular_error {
                return Err(ThinningError::MaxPerpendicularErrorExceeded {
                    index: idx,
                    actual: metrics.perpendicular_error,
                    limit: tolerance.max_perpendicular_error,
                });
            }

            let slope_delta =
                point_slope_delta(points, idx, seg_slope, tolerance.time_normalization_span);
            if slope_delta > tolerance.max_slope_delta {
                return Err(ThinningError::MaxSlopeDeltaExceeded {
                    index: idx,
                    actual: slope_delta,
                    limit: tolerance.max_slope_delta,
                });
            }

            if metrics.vertical_error > max_vertical_error {
                max_vertical_error = metrics.vertical_error;
            }
            if metrics.perpendicular_error > max_perpendicular_error {
                max_perpendicular_error = metrics.perpendicular_error;
            }
            if slope_delta > max_slope_delta {
                max_slope_delta = slope_delta;
            }
        }
    }

    let kept_points: Vec<AutomationPoint> = kept_indices.iter().map(|&i| points[i]).collect();
    let removed_count = points.len().saturating_sub(kept_indices.len());
    let _ = error_by_index.len();

    Ok(ThinningReport {
        kept_indices: kept_indices.to_vec(),
        kept_points,
        max_vertical_error,
        max_perpendicular_error,
        max_slope_delta,
        removed_count,
        locked_kept_count,
        endpoint_protected: true,
    })
}

#[cfg(test)]
mod tests;
