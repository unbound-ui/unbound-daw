use std::fmt;

#[cfg(test)]
mod tests;

const FNV1A_64_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_64_PRIME: u64 = 0x0000_0100_0000_01b3;
const NORMALIZED_MIN: f64 = 0.0;
const NORMALIZED_MAX: f64 = 1.0;
const TIME_EPSILON: f64 = 1e-12;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum EnvelopeCurveKind {
    StepHold,
    Linear,
    Exponential,
    SCurve,
    QuadraticBezier,
}

impl EnvelopeCurveKind {
    pub fn tag(self) -> u8 {
        match self {
            Self::StepHold => 0,
            Self::Linear => 1,
            Self::Exponential => 2,
            Self::SCurve => 3,
            Self::QuadraticBezier => 4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnvelopeMergeMode {
    Override,
    Average,
    Min,
    Max,
    Multiply,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EnvelopeSpecError {
    EmptyEnvelope,
    NonFiniteTime { index: usize },
    NonFiniteValue { index: usize },
    ValueOutOfNormalizedRange { index: usize },
    NonFiniteTension { index: usize },
    TensionOutOfRange { index: usize },
    InvalidBezierControl { index: usize },
    NonMonotonicTime { index: usize },
    NonFiniteQueryTime,
    InvalidSampleInterval,
    InvalidSampleCount,
    InvalidTolerance,
    InvalidValueBounds,
}

impl fmt::Display for EnvelopeSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyEnvelope => write!(f, "包络线节点列表不能为空"),
            Self::NonFiniteTime { index } => {
                write!(f, "第 {} 个节点的时间坐标不是有限数值", index)
            }
            Self::NonFiniteValue { index } => {
                write!(f, "第 {} 个节点的参数值不是有限数值", index)
            }
            Self::ValueOutOfNormalizedRange { index } => {
                write!(f, "第 {} 个节点的参数值超出归一化范围 0.0 至 1.0", index)
            }
            Self::NonFiniteTension { index } => {
                write!(f, "第 {} 个节点的曲线张力不是有限数值", index)
            }
            Self::TensionOutOfRange { index } => {
                write!(f, "第 {} 个节点的曲线张力超出有效范围 -1.0 至 1.0", index)
            }
            Self::InvalidBezierControl { index } => {
                write!(f, "第 {} 个节点的二次贝塞尔控制点无效", index)
            }
            Self::NonMonotonicTime { index } => {
                write!(
                    f,
                    "第 {} 个节点的时间坐标早于前一个节点，违反非递减约束",
                    index
                )
            }
            Self::NonFiniteQueryTime => write!(f, "查询时间不是有限数值"),
            Self::InvalidSampleInterval => write!(f, "区间采样起止时间无效或不是有限数值"),
            Self::InvalidSampleCount => write!(f, "采样点数量必须至少为 2"),
            Self::InvalidTolerance => write!(f, "薄化误差容差必须为有限且非负的数值"),
            Self::InvalidValueBounds => {
                write!(f, "值域上下界无效，必须为有限数值且下界不大于上界")
            }
        }
    }
}

impl std::error::Error for EnvelopeSpecError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ValueBounds {
    pub min: f64,
    pub max: f64,
}

impl ValueBounds {
    pub fn normalized() -> Self {
        Self {
            min: NORMALIZED_MIN,
            max: NORMALIZED_MAX,
        }
    }

    pub fn new(min: f64, max: f64) -> Result<Self, EnvelopeSpecError> {
        if !min.is_finite() || !max.is_finite() || min > max {
            return Err(EnvelopeSpecError::InvalidValueBounds);
        }
        Ok(Self { min, max })
    }

    pub fn clamp(&self, value: f64) -> f64 {
        if !value.is_finite() {
            return self.min;
        }
        value.clamp(self.min, self.max)
    }

    pub fn normalize(&self, value: f64) -> Result<f64, EnvelopeSpecError> {
        if !value.is_finite() {
            return Err(EnvelopeSpecError::NonFiniteQueryTime);
        }
        let span = self.max - self.min;
        if span <= TIME_EPSILON {
            return Ok(NORMALIZED_MIN);
        }
        Ok(((value - self.min) / span).clamp(NORMALIZED_MIN, NORMALIZED_MAX))
    }

    pub fn denormalize(&self, normalized_value: f64) -> Result<f64, EnvelopeSpecError> {
        if !normalized_value.is_finite() {
            return Err(EnvelopeSpecError::NonFiniteQueryTime);
        }
        let clamped = normalized_value.clamp(NORMALIZED_MIN, NORMALIZED_MAX);
        Ok(self.min + (self.max - self.min) * clamped)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EnvelopePoint {
    pub time: f64,
    pub value: f64,
    pub curve: EnvelopeCurveKind,
    pub tension: f64,
    pub bezier_control: Option<(f64, f64)>,
}

impl EnvelopePoint {
    pub fn new(time: f64, value: f64, curve: EnvelopeCurveKind) -> Self {
        Self {
            time,
            value,
            curve,
            tension: 0.0,
            bezier_control: None,
        }
    }

    pub fn with_tension(mut self, tension: f64) -> Self {
        self.tension = tension;
        self
    }

    pub fn with_bezier_control(mut self, control_t: f64, control_y: f64) -> Self {
        self.bezier_control = Some((control_t, control_y));
        self
    }

    pub fn clamped(mut self) -> Self {
        if self.value.is_finite() {
            self.value = self.value.clamp(NORMALIZED_MIN, NORMALIZED_MAX);
        }
        self
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EnvelopeSample {
    pub time: f64,
    pub value: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ThinningReport {
    pub envelope: AutomationEnvelope,
    pub original_count: usize,
    pub retained_count: usize,
    pub removed_count: usize,
    pub compression_ratio: f64,
    pub max_observed_vertical_error: f64,
    pub checksum_fnv1a64: u64,
}

impl ThinningReport {
    pub fn reduction_ratio(&self) -> f64 {
        (1.0 - self.compression_ratio).clamp(0.0, 1.0)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AutomationEnvelope {
    points: Vec<EnvelopePoint>,
    bounds: ValueBounds,
}

impl AutomationEnvelope {
    pub fn new(points: Vec<EnvelopePoint>) -> Result<Self, EnvelopeSpecError> {
        validate_points(&points, false)?;
        Ok(Self {
            points,
            bounds: ValueBounds::normalized(),
        })
    }

    pub fn new_clamped(mut points: Vec<EnvelopePoint>) -> Result<Self, EnvelopeSpecError> {
        validate_points(&points, true)?;
        for point in &mut points {
            point.value = point.value.clamp(NORMALIZED_MIN, NORMALIZED_MAX);
        }
        Ok(Self {
            points,
            bounds: ValueBounds::normalized(),
        })
    }

    pub fn with_bounds(mut self, bounds: ValueBounds) -> Self {
        self.bounds = bounds;
        self
    }

    pub fn points(&self) -> &[EnvelopePoint] {
        &self.points
    }

    pub fn bounds(&self) -> ValueBounds {
        self.bounds
    }

    pub fn len(&self) -> usize {
        self.points.len()
    }

    pub fn is_empty(&self) -> bool {
        self.points.is_empty()
    }

    pub fn start_time(&self) -> f64 {
        self.points.first().map_or(0.0, |p| p.time)
    }

    pub fn end_time(&self) -> f64 {
        self.points.last().map_or(0.0, |p| p.time)
    }

    pub fn evaluate_segment(start: &EnvelopePoint, end: &EnvelopePoint, u: f64) -> f64 {
        let local_u = u.clamp(NORMALIZED_MIN, NORMALIZED_MAX);
        let y0 = start.value.clamp(NORMALIZED_MIN, NORMALIZED_MAX);
        let y1 = end.value.clamp(NORMALIZED_MIN, NORMALIZED_MAX);
        let raw = match start.curve {
            EnvelopeCurveKind::StepHold => {
                if local_u >= NORMALIZED_MAX {
                    y1
                } else {
                    y0
                }
            }
            EnvelopeCurveKind::Linear => y0 + (y1 - y0) * local_u,
            EnvelopeCurveKind::Exponential => {
                let weight = eval_exponential_weight(local_u, start.tension);
                y0 + (y1 - y0) * weight
            }
            EnvelopeCurveKind::SCurve => {
                let weight = eval_scurve_weight(local_u, start.tension);
                y0 + (y1 - y0) * weight
            }
            EnvelopeCurveKind::QuadraticBezier => {
                eval_quadratic_bezier(y0, y1, local_u, start.tension, start.bezier_control)
            }
        };
        raw.clamp(NORMALIZED_MIN, NORMALIZED_MAX)
    }

    pub fn evaluate_at(&self, time: f64) -> Result<f64, EnvelopeSpecError> {
        if !time.is_finite() {
            return Err(EnvelopeSpecError::NonFiniteQueryTime);
        }
        let Some(first) = self.points.first() else {
            return Err(EnvelopeSpecError::EmptyEnvelope);
        };
        let Some(last) = self.points.last() else {
            return Err(EnvelopeSpecError::EmptyEnvelope);
        };
        if time < first.time {
            return Ok(first.value.clamp(NORMALIZED_MIN, NORMALIZED_MAX));
        }
        if time > last.time {
            return Ok(last.value.clamp(NORMALIZED_MIN, NORMALIZED_MAX));
        }

        let right_idx = self.points.partition_point(|p| p.time <= time);
        if right_idx == 0 {
            return Ok(first.value.clamp(NORMALIZED_MIN, NORMALIZED_MAX));
        }
        let left_idx = right_idx - 1;
        let left_pt = &self.points[left_idx];
        if (time - left_pt.time).abs() <= TIME_EPSILON || right_idx >= self.points.len() {
            return Ok(left_pt.value.clamp(NORMALIZED_MIN, NORMALIZED_MAX));
        }
        let right_pt = &self.points[right_idx];
        let span = right_pt.time - left_pt.time;
        if span <= TIME_EPSILON {
            return Ok(right_pt.value.clamp(NORMALIZED_MIN, NORMALIZED_MAX));
        }
        let u = (time - left_pt.time) / span;
        Ok(Self::evaluate_segment(left_pt, right_pt, u))
    }

    pub fn evaluate_at_left_limit(&self, time: f64) -> Result<f64, EnvelopeSpecError> {
        if !time.is_finite() {
            return Err(EnvelopeSpecError::NonFiniteQueryTime);
        }
        let Some(first) = self.points.first() else {
            return Err(EnvelopeSpecError::EmptyEnvelope);
        };
        let Some(last) = self.points.last() else {
            return Err(EnvelopeSpecError::EmptyEnvelope);
        };
        if time <= first.time {
            return Ok(first.value.clamp(NORMALIZED_MIN, NORMALIZED_MAX));
        }
        if time > last.time {
            return Ok(last.value.clamp(NORMALIZED_MIN, NORMALIZED_MAX));
        }

        let first_ge = self.points.partition_point(|p| p.time < time);
        if first_ge == 0 {
            return Ok(first.value.clamp(NORMALIZED_MIN, NORMALIZED_MAX));
        }
        let prev_pt = &self.points[first_ge - 1];
        if first_ge >= self.points.len() {
            return Ok(prev_pt.value.clamp(NORMALIZED_MIN, NORMALIZED_MAX));
        }
        let next_pt = &self.points[first_ge];
        if (next_pt.time - time).abs() <= TIME_EPSILON {
            if prev_pt.curve == EnvelopeCurveKind::StepHold {
                return Ok(prev_pt.value.clamp(NORMALIZED_MIN, NORMALIZED_MAX));
            }
            return Ok(next_pt.value.clamp(NORMALIZED_MIN, NORMALIZED_MAX));
        }
        let span = next_pt.time - prev_pt.time;
        if span <= TIME_EPSILON {
            return Ok(prev_pt.value.clamp(NORMALIZED_MIN, NORMALIZED_MAX));
        }
        let u = (time - prev_pt.time) / span;
        Ok(Self::evaluate_segment(prev_pt, next_pt, u))
    }

    pub fn evaluate_at_denormalized(&self, time: f64) -> Result<f64, EnvelopeSpecError> {
        let normalized_val = self.evaluate_at(time)?;
        self.bounds.denormalize(normalized_val)
    }

    pub fn evaluate_range(
        &self,
        start_time: f64,
        end_time: f64,
        sample_count: usize,
    ) -> Result<Vec<EnvelopeSample>, EnvelopeSpecError> {
        if !start_time.is_finite() || !end_time.is_finite() || start_time > end_time {
            return Err(EnvelopeSpecError::InvalidSampleInterval);
        }
        if sample_count < 2 {
            return Err(EnvelopeSpecError::InvalidSampleCount);
        }
        let mut samples = Vec::with_capacity(sample_count);
        let denom = (sample_count - 1) as f64;
        for idx in 0..sample_count {
            let ratio = idx as f64 / denom;
            let time = if idx == sample_count - 1 {
                end_time
            } else {
                start_time + (end_time - start_time) * ratio
            };
            let value = self.evaluate_at(time)?;
            samples.push(EnvelopeSample { time, value });
        }
        Ok(samples)
    }

    pub fn sample_with_breakpoints(
        &self,
        start_time: f64,
        end_time: f64,
        base_samples: usize,
    ) -> Result<Vec<EnvelopeSample>, EnvelopeSpecError> {
        if !start_time.is_finite() || !end_time.is_finite() || start_time > end_time {
            return Err(EnvelopeSpecError::InvalidSampleInterval);
        }
        if base_samples < 2 {
            return Err(EnvelopeSpecError::InvalidSampleCount);
        }

        let mut times = Vec::with_capacity(base_samples + self.points.len());
        let denom = (base_samples - 1) as f64;
        for idx in 0..base_samples {
            let time = if idx == base_samples - 1 {
                end_time
            } else {
                start_time + (end_time - start_time) * (idx as f64 / denom)
            };
            times.push(time);
        }
        for point in &self.points {
            if point.time >= start_time - TIME_EPSILON && point.time <= end_time + TIME_EPSILON {
                times.push(point.time.clamp(start_time, end_time));
            }
        }
        times.sort_by(f64::total_cmp);
        let unique_times = deduplicate_sorted_times(&times);

        let mut samples = Vec::with_capacity(unique_times.len() + 2);
        for &time in &unique_times {
            let left_val = self.evaluate_at_left_limit(time)?;
            let right_val = self.evaluate_at(time)?;
            if time > start_time + TIME_EPSILON && (left_val - right_val).abs() > TIME_EPSILON {
                samples.push(EnvelopeSample {
                    time,
                    value: left_val,
                });
            }
            samples.push(EnvelopeSample {
                time,
                value: right_val,
            });
        }
        Ok(samples)
    }

    pub fn merge_with(
        &self,
        other: &Self,
        mode: EnvelopeMergeMode,
    ) -> Result<Self, EnvelopeSpecError> {
        let mut raw_times = Vec::with_capacity(self.points.len() + other.points.len());
        for pt in &self.points {
            raw_times.push(pt.time);
        }
        for pt in &other.points {
            raw_times.push(pt.time);
        }
        raw_times.sort_by(f64::total_cmp);
        let unique_times = deduplicate_sorted_times(&raw_times);

        let mut merged_points = Vec::with_capacity(unique_times.len() * 2);
        for (idx, &time) in unique_times.iter().enumerate() {
            let left_a = self.evaluate_at_left_limit(time)?;
            let left_b = other.evaluate_at_left_limit(time)?;
            let right_a = self.evaluate_at(time)?;
            let right_b = other.evaluate_at(time)?;

            let combined_left = combine_values(left_a, left_b, mode);
            let combined_right = combine_values(right_a, right_b, mode);

            let curve = choose_merged_curve(self, other, time, mode);
            if idx > 0 && (combined_left - combined_right).abs() > TIME_EPSILON {
                merged_points.push(EnvelopePoint::new(
                    time,
                    combined_left,
                    EnvelopeCurveKind::StepHold,
                ));
            }
            merged_points.push(EnvelopePoint::new(time, combined_right, curve));
        }

        let mut result = Self::new_clamped(merged_points)?;
        result.bounds = self.bounds;
        Ok(result)
    }

    pub fn thin_rdp(&self, max_vertical_error: f64) -> Result<ThinningReport, EnvelopeSpecError> {
        if !max_vertical_error.is_finite() || max_vertical_error < 0.0 {
            return Err(EnvelopeSpecError::InvalidTolerance);
        }

        let total = self.points.len();
        if total <= 2 {
            let checksum = self.fnv1a64_checksum();
            return Ok(ThinningReport {
                envelope: self.clone(),
                original_count: total,
                retained_count: total,
                removed_count: 0,
                compression_ratio: 1.0,
                max_observed_vertical_error: 0.0,
                checksum_fnv1a64: checksum,
            });
        }

        let mut keep = vec![false; total];
        keep[0] = true;
        keep[total - 1] = true;

        for idx in 0..total {
            if self.points[idx].curve == EnvelopeCurveKind::StepHold {
                keep[idx] = true;
                if idx + 1 < total {
                    keep[idx + 1] = true;
                }
            }
            if idx + 1 < total
                && (self.points[idx + 1].time - self.points[idx].time).abs() <= TIME_EPSILON
            {
                keep[idx] = true;
                keep[idx + 1] = true;
            }
        }

        let mut anchors = Vec::new();
        for (idx, &flag) in keep.iter().enumerate() {
            if flag {
                anchors.push(idx);
            }
        }

        for pair in anchors.windows(2) {
            let seg_start = pair[0];
            let seg_end = pair[1];
            if seg_end > seg_start + 1 {
                rdp_mark_segment(
                    &self.points,
                    seg_start,
                    seg_end,
                    max_vertical_error,
                    &mut keep,
                );
            }
        }

        let mut retained_indices = Vec::new();
        let mut retained_points = Vec::new();
        for (idx, &flag) in keep.iter().enumerate() {
            if flag {
                retained_indices.push(idx);
                retained_points.push(self.points[idx]);
            }
        }

        let mut max_observed = 0.0_f64;
        for pair in retained_indices.windows(2) {
            let left_idx = pair[0];
            let right_idx = pair[1];
            let left_pt = &self.points[left_idx];
            let right_pt = &self.points[right_idx];
            for mid_idx in (left_idx + 1)..right_idx {
                let err = vertical_error_to_chord(left_pt, right_pt, &self.points[mid_idx]);
                if err > max_observed {
                    max_observed = err;
                }
            }
        }

        let mut thinned = Self::new_clamped(retained_points)?;
        thinned.bounds = self.bounds;
        let retained_count = thinned.points.len();
        let removed_count = total.saturating_sub(retained_count);
        let compression_ratio = retained_count as f64 / total as f64;
        let checksum_fnv1a64 = thinned.fnv1a64_checksum();

        Ok(ThinningReport {
            envelope: thinned,
            original_count: total,
            retained_count,
            removed_count,
            compression_ratio,
            max_observed_vertical_error: max_observed,
            checksum_fnv1a64,
        })
    }

    pub fn fnv1a64_checksum(&self) -> u64 {
        let mut hash = FNV1A_64_OFFSET_BASIS;
        hash = fnv1a64_update(hash, &(self.points.len() as u64).to_le_bytes());
        for pt in &self.points {
            hash = fnv1a64_update(hash, &normalize_zero(pt.time).to_le_bytes());
            hash = fnv1a64_update(hash, &normalize_zero(pt.value).to_le_bytes());
            hash = fnv1a64_update(hash, &[pt.curve.tag()]);
            hash = fnv1a64_update(hash, &normalize_zero(pt.tension).to_le_bytes());
            match pt.bezier_control {
                Some((cx, cy)) => {
                    hash = fnv1a64_update(hash, &[1]);
                    hash = fnv1a64_update(hash, &normalize_zero(cx).to_le_bytes());
                    hash = fnv1a64_update(hash, &normalize_zero(cy).to_le_bytes());
                }
                None => {
                    hash = fnv1a64_update(hash, &[0]);
                }
            }
        }
        hash
    }
}

fn validate_points(points: &[EnvelopePoint], allow_clamp: bool) -> Result<(), EnvelopeSpecError> {
    if points.is_empty() {
        return Err(EnvelopeSpecError::EmptyEnvelope);
    }
    let mut prev_time: Option<f64> = None;
    for (index, point) in points.iter().enumerate() {
        if !point.time.is_finite() {
            return Err(EnvelopeSpecError::NonFiniteTime { index });
        }
        if !point.value.is_finite() {
            return Err(EnvelopeSpecError::NonFiniteValue { index });
        }
        if !allow_clamp && (point.value < NORMALIZED_MIN || point.value > NORMALIZED_MAX) {
            return Err(EnvelopeSpecError::ValueOutOfNormalizedRange { index });
        }
        if !point.tension.is_finite() {
            return Err(EnvelopeSpecError::NonFiniteTension { index });
        }
        if point.tension < -1.0 || point.tension > 1.0 {
            return Err(EnvelopeSpecError::TensionOutOfRange { index });
        }
        if let Some((cx, cy)) = point.bezier_control
            && (!cx.is_finite()
                || !cy.is_finite()
                || !(NORMALIZED_MIN..=NORMALIZED_MAX).contains(&cx)
                || !(NORMALIZED_MIN..=NORMALIZED_MAX).contains(&cy))
        {
            return Err(EnvelopeSpecError::InvalidBezierControl { index });
        }
        if let Some(prev) = prev_time
            && point.time < prev
        {
            return Err(EnvelopeSpecError::NonMonotonicTime { index });
        }
        prev_time = Some(point.time);
    }
    Ok(())
}

fn eval_exponential_weight(u: f64, tension: f64) -> f64 {
    let k = 2.0 + tension.clamp(-1.0, 1.0) * 4.0;
    if k.abs() < 1e-9 {
        return u;
    }
    let denom = k.exp() - 1.0;
    if denom.abs() < 1e-12 {
        return u;
    }
    ((k * u).exp() - 1.0) / denom
}

fn eval_scurve_weight(u: f64, tension: f64) -> f64 {
    let clamped_tension = tension.clamp(-1.0, 1.0);
    let exponent = 1.0 + 2.0_f64.powf(clamped_tension);
    if u <= 0.5 {
        0.5 * (2.0 * u).powf(exponent)
    } else {
        1.0 - 0.5 * (2.0 * (1.0 - u)).powf(exponent)
    }
}

fn eval_quadratic_bezier(
    y0: f64,
    y1: f64,
    u: f64,
    tension: f64,
    control: Option<(f64, f64)>,
) -> f64 {
    let (cx, cy) = match control {
        Some((t_ctrl, y_ctrl)) => (
            t_ctrl.clamp(NORMALIZED_MIN, NORMALIZED_MAX),
            y_ctrl.clamp(NORMALIZED_MIN, NORMALIZED_MAX),
        ),
        None => (
            0.5,
            ((y0 + y1) * 0.5 + tension.clamp(-1.0, 1.0) * 0.5)
                .clamp(NORMALIZED_MIN, NORMALIZED_MAX),
        ),
    };

    let coeff_a = 1.0 - 2.0 * cx;
    let s = if coeff_a.abs() < 1e-12 {
        u
    } else {
        let disc = (cx * cx + coeff_a * u).max(0.0);
        ((-cx + disc.sqrt()) / coeff_a).clamp(NORMALIZED_MIN, NORMALIZED_MAX)
    };
    let inv = 1.0 - s;
    inv * inv * y0 + 2.0 * inv * s * cy + s * s * y1
}

fn combine_values(a: f64, b: f64, mode: EnvelopeMergeMode) -> f64 {
    let raw = match mode {
        EnvelopeMergeMode::Override => b,
        EnvelopeMergeMode::Average => 0.5 * (a + b),
        EnvelopeMergeMode::Min => a.min(b),
        EnvelopeMergeMode::Max => a.max(b),
        EnvelopeMergeMode::Multiply => a * b,
    };
    raw.clamp(NORMALIZED_MIN, NORMALIZED_MAX)
}

fn curve_at_time(env: &AutomationEnvelope, time: f64) -> EnvelopeCurveKind {
    let right_idx = env.points.partition_point(|p| p.time <= time);
    if right_idx == 0 {
        return env
            .points
            .first()
            .map_or(EnvelopeCurveKind::Linear, |p| p.curve);
    }
    env.points[right_idx - 1].curve
}

fn choose_merged_curve(
    first: &AutomationEnvelope,
    second: &AutomationEnvelope,
    time: f64,
    mode: EnvelopeMergeMode,
) -> EnvelopeCurveKind {
    let curve_a = curve_at_time(first, time);
    let curve_b = curve_at_time(second, time);
    match mode {
        EnvelopeMergeMode::Override => curve_b,
        EnvelopeMergeMode::Average
        | EnvelopeMergeMode::Min
        | EnvelopeMergeMode::Max
        | EnvelopeMergeMode::Multiply => {
            if curve_a == curve_b {
                curve_a
            } else {
                EnvelopeCurveKind::Linear
            }
        }
    }
}

fn deduplicate_sorted_times(sorted: &[f64]) -> Vec<f64> {
    let mut out: Vec<f64> = Vec::with_capacity(sorted.len());
    for &time in sorted {
        let should_push = match out.last() {
            Some(&prev) => (time - prev).abs() > TIME_EPSILON,
            None => true,
        };
        if should_push {
            out.push(time);
        }
    }
    out
}

fn vertical_error_to_chord(
    start: &EnvelopePoint,
    end: &EnvelopePoint,
    candidate: &EnvelopePoint,
) -> f64 {
    let span = end.time - start.time;
    if span.abs() <= TIME_EPSILON {
        return (candidate.value - start.value).abs();
    }
    let ratio = ((candidate.time - start.time) / span).clamp(NORMALIZED_MIN, NORMALIZED_MAX);
    let chord_y = start.value + (end.value - start.value) * ratio;
    (candidate.value - chord_y).abs()
}

fn rdp_mark_segment(
    points: &[EnvelopePoint],
    seg_start: usize,
    seg_end: usize,
    max_vertical_error: f64,
    keep: &mut [bool],
) {
    let mut stack = vec![(seg_start, seg_end)];
    while let Some((left, right)) = stack.pop() {
        if right <= left + 1 {
            continue;
        }
        let mut best_idx = None;
        let mut best_err = -1.0_f64;
        for idx in (left + 1)..right {
            let err = vertical_error_to_chord(&points[left], &points[right], &points[idx]);
            if err > best_err {
                best_err = err;
                best_idx = Some(idx);
            }
        }
        if let Some(split_idx) = best_idx
            && best_err > max_vertical_error
        {
            keep[split_idx] = true;
            stack.push((split_idx, right));
            stack.push((left, split_idx));
        }
    }
}

fn normalize_zero(value: f64) -> f64 {
    if value == 0.0 { 0.0 } else { value }
}

fn fnv1a64_update(mut hash: u64, bytes: &[u8]) -> u64 {
    for &byte in bytes {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(FNV1A_64_PRIME);
    }
    hash
}
