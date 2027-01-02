use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, PartialEq)]
pub enum RdpThinningError {
    EmptyInput,
    NonFinitePoint {
        index: usize,
    },
    UnsortedTime {
        index: usize,
        previous_tick: f64,
        current_tick: f64,
    },
    InvalidTolerance {
        message: String,
    },
    InvalidMetricConfig {
        message: String,
    },
    InvalidSlopeThreshold {
        message: String,
    },
    InvalidAnchorIndex {
        index: usize,
        len: usize,
    },
    MaxPointsBelowMinimum {
        max_points: usize,
        required_min: usize,
    },
}

impl fmt::Display for RdpThinningError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyInput => write!(f, "自动化录制点序列不能为空"),
            Self::NonFinitePoint { index } => {
                write!(f, "索引 {index} 处的自动化录制点包含非有限数值")
            }
            Self::UnsortedTime {
                index,
                previous_tick,
                current_tick,
            } => write!(
                f,
                "索引 {index} 处的时间戳 {current_tick} 小于前一点时间戳 {previous_tick}"
            ),
            Self::InvalidTolerance { message } => write!(f, "误差容限配置非法：{message}"),
            Self::InvalidMetricConfig { message } => write!(f, "误差度量配置非法：{message}"),
            Self::InvalidSlopeThreshold { message } => write!(f, "斜率突变阈值配置非法：{message}"),
            Self::InvalidAnchorIndex { index, len } => {
                write!(f, "显式锚点索引 {index} 越界，序列长度为 {len}")
            }
            Self::MaxPointsBelowMinimum {
                max_points,
                required_min,
            } => write!(
                f,
                "最大保留点数 {max_points} 小于强制锚点与端点总数 {required_min}"
            ),
        }
    }
}

impl Error for RdpThinningError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AutomationPoint {
    pub tick: f64,
    pub value: f64,
}

impl AutomationPoint {
    pub fn new(tick: f64, value: f64) -> Result<Self, RdpThinningError> {
        if !tick.is_finite() || !value.is_finite() {
            return Err(RdpThinningError::NonFinitePoint { index: 0 });
        }
        Ok(Self { tick, value })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ErrorMetric {
    Vertical,
    Perpendicular,
}

impl ErrorMetric {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Vertical => "垂直残差",
            Self::Perpendicular => "正交距离",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ToleranceProfile {
    pub metric: ErrorMetric,
    pub base_epsilon: f64,
    pub time_scale: f64,
    pub value_scale: f64,
    pub adaptive_ratio: f64,
}

impl ToleranceProfile {
    pub fn default_vertical(base_epsilon: f64) -> Self {
        Self {
            metric: ErrorMetric::Vertical,
            base_epsilon,
            time_scale: 1.0,
            value_scale: 1.0,
            adaptive_ratio: 0.0,
        }
    }

    pub fn default_perpendicular(base_epsilon: f64, time_scale: f64, value_scale: f64) -> Self {
        Self {
            metric: ErrorMetric::Perpendicular,
            base_epsilon,
            time_scale,
            value_scale,
            adaptive_ratio: 0.0,
        }
    }

    pub fn validate(&self) -> Result<(), RdpThinningError> {
        if !self.base_epsilon.is_finite() || self.base_epsilon < 0.0 {
            return Err(RdpThinningError::InvalidTolerance {
                message: String::from("基础容限必须为非负有限值"),
            });
        }
        if !self.adaptive_ratio.is_finite()
            || self.adaptive_ratio < 0.0
            || self.adaptive_ratio > 1.0
        {
            return Err(RdpThinningError::InvalidTolerance {
                message: String::from("自适应比例必须位于区间 [0.0, 1.0] 内"),
            });
        }
        if !self.time_scale.is_finite() || self.time_scale <= 0.0 {
            return Err(RdpThinningError::InvalidMetricConfig {
                message: String::from("时间归一化缩放因子必须为正有限值"),
            });
        }
        if !self.value_scale.is_finite() || self.value_scale <= 0.0 {
            return Err(RdpThinningError::InvalidMetricConfig {
                message: String::from("数值归一化缩放因子必须为正有限值"),
            });
        }
        Ok(())
    }

    pub fn effective_epsilon(&self, value_span: f64) -> f64 {
        let safe_span = if value_span.is_finite() && value_span > 0.0 {
            value_span
        } else {
            0.0
        };
        let adaptive = safe_span * self.adaptive_ratio;
        if adaptive > self.base_epsilon {
            adaptive
        } else {
            self.base_epsilon
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SlopeBreakPolicy {
    pub enabled: bool,
    pub min_slope_delta: f64,
    pub min_time_gap: f64,
    pub preserve_extrema: bool,
}

impl SlopeBreakPolicy {
    pub fn strict(min_slope_delta: f64, min_time_gap: f64) -> Self {
        Self {
            enabled: true,
            min_slope_delta,
            min_time_gap,
            preserve_extrema: true,
        }
    }

    pub fn disabled() -> Self {
        Self {
            enabled: false,
            min_slope_delta: 0.0,
            min_time_gap: 1e-6,
            preserve_extrema: false,
        }
    }

    pub fn validate(&self) -> Result<(), RdpThinningError> {
        if !self.min_slope_delta.is_finite() || self.min_slope_delta < 0.0 {
            return Err(RdpThinningError::InvalidSlopeThreshold {
                message: String::from("斜率突变差值阈值必须为非负有限值"),
            });
        }
        if !self.min_time_gap.is_finite() || self.min_time_gap <= 0.0 {
            return Err(RdpThinningError::InvalidSlopeThreshold {
                message: String::from("最小时间间隔必须为正有限值"),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AnchorPolicy {
    pub lock_endpoints: bool,
    pub explicit_anchors: BTreeSet<usize>,
}

impl AnchorPolicy {
    pub fn endpoints_only() -> Self {
        Self {
            lock_endpoints: true,
            explicit_anchors: BTreeSet::new(),
        }
    }

    pub fn validate(&self, len: usize) -> Result<(), RdpThinningError> {
        for &index in &self.explicit_anchors {
            if index >= len {
                return Err(RdpThinningError::InvalidAnchorIndex { index, len });
            }
        }
        Ok(())
    }

    pub fn resolve_anchors(&self, len: usize) -> BTreeSet<usize> {
        let mut resolved = self.explicit_anchors.clone();
        if self.lock_endpoints && len > 0 {
            resolved.insert(0);
            resolved.insert(len - 1);
        }
        resolved
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RdpThinningConfig {
    pub tolerance: ToleranceProfile,
    pub slope_break: SlopeBreakPolicy,
    pub anchors: AnchorPolicy,
    pub max_points: Option<usize>,
}

impl RdpThinningConfig {
    pub fn standard(base_epsilon: f64) -> Self {
        Self {
            tolerance: ToleranceProfile::default_vertical(base_epsilon),
            slope_break: SlopeBreakPolicy::disabled(),
            anchors: AnchorPolicy::endpoints_only(),
            max_points: None,
        }
    }

    pub fn validate(&self, len: usize) -> Result<(), RdpThinningError> {
        self.tolerance.validate()?;
        self.slope_break.validate()?;
        self.anchors.validate(len)?;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum KeepReason {
    EndpointStart,
    EndpointEnd,
    ExplicitAnchor,
    SlopeBreak,
    LocalExtremum,
    RdpError,
}

impl KeepReason {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::EndpointStart => "起点锚定",
            Self::EndpointEnd => "终点锚定",
            Self::ExplicitAnchor => "显式锚点",
            Self::SlopeBreak => "斜率突变",
            Self::LocalExtremum => "局部极值",
            Self::RdpError => "误差超限",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ThinningResult {
    pub kept_points: Vec<AutomationPoint>,
    pub kept_indices: Vec<usize>,
    pub reasons: BTreeMap<usize, KeepReason>,
    pub forced_anchor_indices: BTreeSet<usize>,
    pub slope_break_indices: BTreeSet<usize>,
    pub extremum_indices: BTreeSet<usize>,
    pub max_residual_error: f64,
    pub effective_epsilon: f64,
    pub original_count: usize,
    pub reduction_ratio: f64,
}

pub fn validate_points(points: &[AutomationPoint]) -> Result<(), RdpThinningError> {
    if points.is_empty() {
        return Err(RdpThinningError::EmptyInput);
    }
    let mut prev_tick = points[0].tick;
    if !points[0].tick.is_finite() || !points[0].value.is_finite() {
        return Err(RdpThinningError::NonFinitePoint { index: 0 });
    }
    for (index, point) in points.iter().enumerate().skip(1) {
        if !point.tick.is_finite() || !point.value.is_finite() {
            return Err(RdpThinningError::NonFinitePoint { index });
        }
        if point.tick < prev_tick {
            return Err(RdpThinningError::UnsortedTime {
                index,
                previous_tick: prev_tick,
                current_tick: point.tick,
            });
        }
        prev_tick = point.tick;
    }
    Ok(())
}

pub fn segment_residual_error(
    point: AutomationPoint,
    start: AutomationPoint,
    end: AutomationPoint,
    profile: &ToleranceProfile,
) -> f64 {
    let dt = end.tick - start.tick;
    let dv = end.value - start.value;
    match profile.metric {
        ErrorMetric::Vertical => {
            if dt.abs() <= f64::EPSILON {
                return (point.value - start.value)
                    .abs()
                    .max((point.value - end.value).abs());
            }
            let ratio = ((point.tick - start.tick) / dt).clamp(0.0, 1.0);
            let interpolated = start.value + ratio * dv;
            (point.value - interpolated).abs()
        }
        ErrorMetric::Perpendicular => {
            let sx = dt / profile.time_scale;
            let sy = dv / profile.value_scale;
            let px = (point.tick - start.tick) / profile.time_scale;
            let py = (point.value - start.value) / profile.value_scale;
            let seg_len_sq = sx * sx + sy * sy;
            if seg_len_sq <= f64::EPSILON * f64::EPSILON {
                return (px * px + py * py).sqrt();
            }
            let cross = (px * sy - py * sx).abs();
            cross / seg_len_sq.sqrt()
        }
    }
}

pub fn detect_slope_breaks(
    points: &[AutomationPoint],
    policy: &SlopeBreakPolicy,
) -> BTreeSet<usize> {
    let mut breaks = BTreeSet::new();
    if !policy.enabled || points.len() < 3 {
        return breaks;
    }
    for index in 1..(points.len() - 1) {
        let prev = points[index - 1];
        let curr = points[index];
        let next = points[index + 1];
        let dt_left = curr.tick - prev.tick;
        let dt_right = next.tick - curr.tick;
        if dt_left < policy.min_time_gap || dt_right < policy.min_time_gap {
            continue;
        }
        let slope_left = (curr.value - prev.value) / dt_left;
        let slope_right = (next.value - curr.value) / dt_right;
        if (slope_right - slope_left).abs() >= policy.min_slope_delta {
            breaks.insert(index);
        }
    }
    breaks
}

pub fn detect_local_extrema(points: &[AutomationPoint]) -> BTreeSet<usize> {
    let mut extrema = BTreeSet::new();
    if points.len() < 3 {
        return extrema;
    }
    for index in 1..(points.len() - 1) {
        let prev_v = points[index - 1].value;
        let curr_v = points[index].value;
        let next_v = points[index + 1].value;
        let is_peak = curr_v > prev_v && curr_v > next_v;
        let is_trough = curr_v < prev_v && curr_v < next_v;
        if is_peak || is_trough {
            extrema.insert(index);
        }
    }
    extrema
}

pub fn compute_max_residual_error(
    original: &[AutomationPoint],
    kept_indices: &[usize],
    profile: &ToleranceProfile,
) -> f64 {
    if original.is_empty() || kept_indices.len() < 2 {
        return 0.0;
    }
    let mut max_err = 0.0_f64;
    for pair in kept_indices.windows(2) {
        let start_idx = pair[0];
        let end_idx = pair[1];
        if end_idx <= start_idx + 1 {
            continue;
        }
        let start_pt = original[start_idx];
        let end_pt = original[end_idx];
        for pt in &original[(start_idx + 1)..end_idx] {
            let err = segment_residual_error(*pt, start_pt, end_pt, profile);
            if err > max_err {
                max_err = err;
            }
        }
    }
    max_err
}

fn compute_value_span(points: &[AutomationPoint]) -> f64 {
    let mut min_v = f64::INFINITY;
    let mut max_v = f64::NEG_INFINITY;
    for point in points {
        if point.value < min_v {
            min_v = point.value;
        }
        if point.value > max_v {
            max_v = point.value;
        }
    }
    if min_v.is_finite() && max_v.is_finite() && max_v > min_v {
        max_v - min_v
    } else {
        0.0
    }
}

fn rdp_thin_span(
    points: &[AutomationPoint],
    start: usize,
    end: usize,
    epsilon: f64,
    profile: &ToleranceProfile,
    kept: &mut BTreeSet<usize>,
    reasons: &mut BTreeMap<usize, KeepReason>,
) {
    if end <= start + 1 {
        return;
    }
    let mut stack = vec![(start, end)];
    while let Some((seg_start, seg_end)) = stack.pop() {
        if seg_end <= seg_start + 1 {
            continue;
        }
        let start_pt = points[seg_start];
        let end_pt = points[seg_end];
        let mut best_err = -1.0_f64;
        let mut best_idx = None;
        for (idx, pt) in points.iter().enumerate().take(seg_end).skip(seg_start + 1) {
            let err = segment_residual_error(*pt, start_pt, end_pt, profile);
            if err > best_err {
                best_err = err;
                best_idx = Some(idx);
            }
        }
        if let Some(split_idx) = best_idx
            && best_err > epsilon
        {
            kept.insert(split_idx);
            reasons.entry(split_idx).or_insert(KeepReason::RdpError);
            stack.push((split_idx, seg_end));
            stack.push((seg_start, split_idx));
        }
    }
}

fn prune_to_max_points(
    points: &[AutomationPoint],
    max_points: usize,
    mandatory: &BTreeSet<usize>,
    profile: &ToleranceProfile,
    kept: &mut BTreeSet<usize>,
    reasons: &mut BTreeMap<usize, KeepReason>,
) -> Result<(), RdpThinningError> {
    if kept.len() <= max_points {
        return Ok(());
    }
    if max_points < mandatory.len() {
        return Err(RdpThinningError::MaxPointsBelowMinimum {
            max_points,
            required_min: mandatory.len(),
        });
    }
    while kept.len() > max_points {
        let ordered: Vec<usize> = kept.iter().copied().collect();
        let mut drop_candidate: Option<(usize, f64)> = None;
        for window in ordered.windows(3) {
            let prev_idx = window[0];
            let curr_idx = window[1];
            let next_idx = window[2];
            if mandatory.contains(&curr_idx) {
                continue;
            }
            let err = segment_residual_error(
                points[curr_idx],
                points[prev_idx],
                points[next_idx],
                profile,
            );
            match drop_candidate {
                None => drop_candidate = Some((curr_idx, err)),
                Some((_, best_err)) if err < best_err => drop_candidate = Some((curr_idx, err)),
                Some(_) => {}
            }
        }
        match drop_candidate {
            Some((idx, _)) => {
                kept.remove(&idx);
                reasons.remove(&idx);
            }
            None => {
                return Err(RdpThinningError::MaxPointsBelowMinimum {
                    max_points,
                    required_min: kept.len(),
                });
            }
        }
    }
    Ok(())
}

pub fn thin_automation_points(
    points: &[AutomationPoint],
    config: &RdpThinningConfig,
) -> Result<ThinningResult, RdpThinningError> {
    validate_points(points)?;
    let len = points.len();
    config.validate(len)?;

    let value_span = compute_value_span(points);
    let effective_epsilon = config.tolerance.effective_epsilon(value_span);

    let mut kept = BTreeSet::new();
    let mut reasons = BTreeMap::new();
    let mut mandatory = config.anchors.resolve_anchors(len);

    if config.anchors.lock_endpoints {
        reasons.insert(0, KeepReason::EndpointStart);
        if len > 1 {
            reasons.insert(len - 1, KeepReason::EndpointEnd);
        }
    }
    for &idx in &config.anchors.explicit_anchors {
        reasons.entry(idx).or_insert(KeepReason::ExplicitAnchor);
    }

    let slope_break_indices = detect_slope_breaks(points, &config.slope_break);
    for &idx in &slope_break_indices {
        mandatory.insert(idx);
        reasons.entry(idx).or_insert(KeepReason::SlopeBreak);
    }

    let extremum_indices = if config.slope_break.preserve_extrema {
        detect_local_extrema(points)
    } else {
        BTreeSet::new()
    };
    for &idx in &extremum_indices {
        mandatory.insert(idx);
        reasons.entry(idx).or_insert(KeepReason::LocalExtremum);
    }

    for &idx in &mandatory {
        kept.insert(idx);
    }

    if len > 1 {
        let mut span_boundaries = mandatory.clone();
        span_boundaries.insert(0);
        span_boundaries.insert(len - 1);
        let ordered_bounds: Vec<usize> = span_boundaries.into_iter().collect();
        for pair in ordered_bounds.windows(2) {
            rdp_thin_span(
                points,
                pair[0],
                pair[1],
                effective_epsilon,
                &config.tolerance,
                &mut kept,
                &mut reasons,
            );
        }
    }

    if let Some(max_points) = config.max_points {
        prune_to_max_points(
            points,
            max_points,
            &mandatory,
            &config.tolerance,
            &mut kept,
            &mut reasons,
        )?;
    }

    let kept_indices: Vec<usize> = kept.into_iter().collect();
    let kept_points: Vec<AutomationPoint> = kept_indices.iter().map(|&idx| points[idx]).collect();
    let max_residual_error = compute_max_residual_error(points, &kept_indices, &config.tolerance);
    let reduction_ratio = 1.0 - (kept_points.len() as f64 / len as f64);

    Ok(ThinningResult {
        kept_points,
        kept_indices,
        reasons,
        forced_anchor_indices: mandatory,
        slope_break_indices,
        extremum_indices,
        max_residual_error,
        effective_epsilon,
        original_count: len,
        reduction_ratio,
    })
}

pub fn summarize_reason_counts(
    reasons: &BTreeMap<usize, KeepReason>,
) -> BTreeMap<KeepReason, usize> {
    let mut counts = BTreeMap::new();
    for &reason in reasons.values() {
        let entry = counts.entry(reason).or_insert(0);
        *entry += 1;
    }
    counts
}

pub fn fingerprint_points(points: &[AutomationPoint]) -> u64 {
    let mut hash = 0xcbf29ce484222325_u64;
    for point in points {
        for byte in point.tick.to_bits().to_le_bytes() {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(0x100000001b3_u64);
        }
        for byte in point.value.to_bits().to_le_bytes() {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(0x100000001b3_u64);
        }
    }
    hash
}

#[cfg(test)]
mod tests;
