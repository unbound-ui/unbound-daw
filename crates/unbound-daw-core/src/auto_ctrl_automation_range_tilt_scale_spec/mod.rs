use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const MAX_SCALE_FACTOR: f64 = 64.0;
const EPSILON: f64 = 1e-12;
const RATIO_TOLERANCE: f64 = 1e-9;
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AutomationRangeError {
    EmptyPoints,
    InvalidTickRange { start_tick: u64, end_tick: u64 },
    InvalidValueBounds { min_text: String, max_text: String },
    NonFiniteValue { field_name: String },
    InvalidScaleFactor { value_text: String },
    InvalidTiltAmount { value_text: String },
    InvalidPivot { value_text: String },
    DuplicatePointId { point_id: u64 },
    UnsortedTicks { prev_tick: u64, next_tick: u64 },
}

impl fmt::Display for AutomationRangeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyPoints => write!(f, "包络自动化点集合不能为空"),
            Self::InvalidTickRange {
                start_tick,
                end_tick,
            } => write!(
                f,
                "时间区间无效：起始刻度 {start_tick} 必须小于结束刻度 {end_tick}"
            ),
            Self::InvalidValueBounds { min_text, max_text } => {
                write!(f, "数值边界无效：下界 {min_text} 必须小于上界 {max_text}")
            }
            Self::NonFiniteValue { field_name } => {
                write!(f, "字段 {field_name} 包含非有限数值（NaN 或无穷大）")
            }
            Self::InvalidScaleFactor { value_text } => {
                write!(f, "缩放系数 {value_text} 超出允许范围 [0.0, 64.0]")
            }
            Self::InvalidTiltAmount { value_text } => {
                write!(f, "倾斜量 {value_text} 超出允许范围 [-1.0, 1.0]")
            }
            Self::InvalidPivot { value_text } => {
                write!(f, "枢轴归一化位置 {value_text} 超出允许范围 [0.0, 1.0]")
            }
            Self::DuplicatePointId { point_id } => {
                write!(f, "检测到重复的包络点编号：{point_id}")
            }
            Self::UnsortedTicks {
                prev_tick,
                next_tick,
            } => write!(
                f,
                "包络点时间刻度未按升序排列：{prev_tick} 之后出现 {next_tick}"
            ),
        }
    }
}

impl std::error::Error for AutomationRangeError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EnvelopePoint {
    pub id: u64,
    pub tick: u64,
    pub value: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ValueBounds {
    pub min_value: f64,
    pub max_value: f64,
}

impl ValueBounds {
    pub fn new(min_value: f64, max_value: f64) -> Result<Self, AutomationRangeError> {
        if !min_value.is_finite() {
            return Err(AutomationRangeError::NonFiniteValue {
                field_name: String::from("数值下界"),
            });
        }
        if !max_value.is_finite() {
            return Err(AutomationRangeError::NonFiniteValue {
                field_name: String::from("数值上界"),
            });
        }
        if min_value >= max_value {
            return Err(AutomationRangeError::InvalidValueBounds {
                min_text: format!("{min_value}"),
                max_text: format!("{max_value}"),
            });
        }
        Ok(Self {
            min_value,
            max_value,
        })
    }

    pub fn span(self) -> f64 {
        self.max_value - self.min_value
    }

    pub fn clamp(self, value: f64) -> f64 {
        if value < self.min_value {
            self.min_value
        } else if value > self.max_value {
            self.max_value
        } else {
            value
        }
    }

    pub fn normalize(self, value: f64) -> f64 {
        (value - self.min_value) / self.span()
    }

    pub fn denormalize(self, normalized: f64) -> f64 {
        self.min_value + normalized * self.span()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TickRange {
    pub start_tick: u64,
    pub end_tick: u64,
}

impl TickRange {
    pub fn new(start_tick: u64, end_tick: u64) -> Result<Self, AutomationRangeError> {
        if start_tick >= end_tick {
            return Err(AutomationRangeError::InvalidTickRange {
                start_tick,
                end_tick,
            });
        }
        Ok(Self {
            start_tick,
            end_tick,
        })
    }

    pub fn span(self) -> u64 {
        self.end_tick - self.start_tick
    }

    pub fn contains(self, tick: u64) -> bool {
        tick >= self.start_tick && tick <= self.end_tick
    }

    pub fn normalized_pos(self, tick: u64) -> f64 {
        let clamped_tick = tick.clamp(self.start_tick, self.end_tick);
        ((clamped_tick - self.start_tick) as f64) / (self.span() as f64)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScaleMode {
    Tilt,
    Compress,
    Expand,
    TiltAndScale,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClampStrategy {
    HardClamp,
    PreserveRelativeRatio,
    ShiftThenClamp,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RangeTransformSpec {
    pub tick_range: TickRange,
    pub value_bounds: ValueBounds,
    pub mode: ScaleMode,
    pub clamp_strategy: ClampStrategy,
    pub scale_factor: f64,
    pub tilt_amount: f64,
    pub pivot_normalized: f64,
    pub preserve_endpoints: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PointTransformAudit {
    pub point_id: u64,
    pub tick: u64,
    pub original_value: f64,
    pub raw_transformed_value: f64,
    pub final_value: f64,
    pub clamped: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RangeTransformResult {
    pub points: Vec<EnvelopePoint>,
    pub audits: BTreeMap<u64, PointTransformAudit>,
    pub clamped_point_ids: BTreeSet<u64>,
    pub effective_attenuation: f64,
    pub applied_shift: f64,
    pub max_raw_overflow: f64,
    pub relative_ratio_preserved: bool,
    pub deterministic_digest: u64,
}

pub fn validate_spec(spec: &RangeTransformSpec) -> Result<(), AutomationRangeError> {
    let _ = TickRange::new(spec.tick_range.start_tick, spec.tick_range.end_tick)?;
    let _ = ValueBounds::new(spec.value_bounds.min_value, spec.value_bounds.max_value)?;
    if !spec.scale_factor.is_finite() {
        return Err(AutomationRangeError::NonFiniteValue {
            field_name: String::from("缩放系数"),
        });
    }
    if !(0.0..=MAX_SCALE_FACTOR).contains(&spec.scale_factor) {
        return Err(AutomationRangeError::InvalidScaleFactor {
            value_text: format!("{}", spec.scale_factor),
        });
    }
    if !spec.tilt_amount.is_finite() {
        return Err(AutomationRangeError::NonFiniteValue {
            field_name: String::from("倾斜量"),
        });
    }
    if !(-1.0..=1.0).contains(&spec.tilt_amount) {
        return Err(AutomationRangeError::InvalidTiltAmount {
            value_text: format!("{}", spec.tilt_amount),
        });
    }
    if !spec.pivot_normalized.is_finite() {
        return Err(AutomationRangeError::NonFiniteValue {
            field_name: String::from("枢轴归一化位置"),
        });
    }
    if !(0.0..=1.0).contains(&spec.pivot_normalized) {
        return Err(AutomationRangeError::InvalidPivot {
            value_text: format!("{}", spec.pivot_normalized),
        });
    }
    Ok(())
}

pub fn validate_points(points: &[EnvelopePoint]) -> Result<(), AutomationRangeError> {
    if points.is_empty() {
        return Err(AutomationRangeError::EmptyPoints);
    }
    let mut seen_ids = BTreeSet::new();
    let mut prev_tick: Option<u64> = None;
    for pt in points {
        if !pt.value.is_finite() {
            return Err(AutomationRangeError::NonFiniteValue {
                field_name: format!("包络点({})", pt.id),
            });
        }
        if !seen_ids.insert(pt.id) {
            return Err(AutomationRangeError::DuplicatePointId { point_id: pt.id });
        }
        if let Some(prev) = prev_tick
            && pt.tick < prev
        {
            return Err(AutomationRangeError::UnsortedTicks {
                prev_tick: prev,
                next_tick: pt.tick,
            });
        }
        prev_tick = Some(pt.tick);
    }
    Ok(())
}

fn effective_scale_for_mode(mode: ScaleMode, scale_factor: f64) -> f64 {
    match mode {
        ScaleMode::Tilt => 1.0,
        ScaleMode::Compress => scale_factor.clamp(0.0, 1.0),
        ScaleMode::Expand => scale_factor.max(1.0),
        ScaleMode::TiltAndScale => scale_factor,
    }
}

fn effective_tilt_for_mode(mode: ScaleMode, tilt_amount: f64) -> f64 {
    match mode {
        ScaleMode::Tilt | ScaleMode::TiltAndScale => tilt_amount,
        ScaleMode::Compress | ScaleMode::Expand => 0.0,
    }
}

fn compute_raw_value(
    pt: EnvelopePoint,
    spec: &RangeTransformSpec,
    pivot_value: f64,
    scale: f64,
    tilt: f64,
) -> f64 {
    if !spec.tick_range.contains(pt.tick) {
        return pt.value;
    }
    if spec.preserve_endpoints
        && (pt.tick == spec.tick_range.start_tick || pt.tick == spec.tick_range.end_tick)
    {
        return pt.value;
    }
    let pos = spec.tick_range.normalized_pos(pt.tick);
    let scaled = pivot_value + (pt.value - pivot_value) * scale;
    let tilt_offset = tilt * (pos - spec.pivot_normalized) * spec.value_bounds.span();
    scaled + tilt_offset
}

fn compute_max_overflow(value: f64, bounds: ValueBounds) -> f64 {
    if value < bounds.min_value {
        bounds.min_value - value
    } else if value > bounds.max_value {
        value - bounds.max_value
    } else {
        0.0
    }
}

fn compute_attenuation_factor(
    points: &[EnvelopePoint],
    raw_values: &[f64],
    tick_range: TickRange,
    bounds: ValueBounds,
    preserve_endpoints: bool,
) -> f64 {
    let mut alpha = 1.0_f64;
    for (pt, &raw) in points.iter().zip(raw_values.iter()) {
        if !tick_range.contains(pt.tick) {
            continue;
        }
        if preserve_endpoints
            && (pt.tick == tick_range.start_tick || pt.tick == tick_range.end_tick)
        {
            continue;
        }
        let delta = raw - pt.value;
        if delta > EPSILON && raw > bounds.max_value {
            let allowed = (bounds.max_value - pt.value).max(0.0);
            let candidate = allowed / delta;
            if candidate < alpha {
                alpha = candidate;
            }
        } else if delta < -EPSILON && raw < bounds.min_value {
            let allowed = (bounds.min_value - pt.value).min(0.0);
            let candidate = allowed / delta;
            if candidate < alpha {
                alpha = candidate;
            }
        }
    }
    alpha.clamp(0.0, 1.0)
}

pub fn compute_digest(points: &[EnvelopePoint]) -> u64 {
    let mut hash = FNV_OFFSET_BASIS;
    for pt in points {
        for byte in pt.id.to_le_bytes() {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(FNV_PRIME);
        }
        for byte in pt.tick.to_le_bytes() {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(FNV_PRIME);
        }
        let canonical = if pt.value == 0.0 { 0.0_f64 } else { pt.value };
        for byte in canonical.to_bits().to_le_bytes() {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(FNV_PRIME);
        }
    }
    hash
}

pub fn compute_relative_ratio_error(
    original: &[EnvelopePoint],
    transformed: &[EnvelopePoint],
    tick_range: TickRange,
) -> f64 {
    let mut orig_in_range = Vec::new();
    let mut trans_in_range = Vec::new();
    for (o, t) in original.iter().zip(transformed.iter()) {
        if tick_range.contains(o.tick) {
            orig_in_range.push(o.value);
            trans_in_range.push(t.value);
        }
    }
    if orig_in_range.len() < 3 {
        return 0.0;
    }
    let mut max_err = 0.0_f64;
    for i in 0..orig_in_range.len() {
        for j in (i + 1)..orig_in_range.len() {
            let orig_span = orig_in_range[j] - orig_in_range[i];
            let trans_span = trans_in_range[j] - trans_in_range[i];
            if orig_span.abs() <= EPSILON || trans_span.abs() <= EPSILON {
                continue;
            }
            for k in (i + 1)..j {
                let orig_ratio = (orig_in_range[k] - orig_in_range[i]) / orig_span;
                let trans_ratio = (trans_in_range[k] - trans_in_range[i]) / trans_span;
                let err = (orig_ratio - trans_ratio).abs();
                if err > max_err {
                    max_err = err;
                }
            }
        }
    }
    max_err
}

pub fn compute_monotonicity_preserved(
    original: &[EnvelopePoint],
    transformed: &[EnvelopePoint],
    tick_range: TickRange,
) -> bool {
    let mut pairs = Vec::new();
    for (o, t) in original.iter().zip(transformed.iter()) {
        if tick_range.contains(o.tick) {
            pairs.push((o.value, t.value));
        }
    }
    for win in pairs.windows(2) {
        let orig_diff = win[1].0 - win[0].0;
        let trans_diff = win[1].1 - win[0].1;
        if orig_diff > EPSILON && trans_diff < -EPSILON {
            return false;
        }
        if orig_diff < -EPSILON && trans_diff > EPSILON {
            return false;
        }
    }
    true
}

pub fn apply_range_transform(
    points: &[EnvelopePoint],
    spec: &RangeTransformSpec,
) -> Result<RangeTransformResult, AutomationRangeError> {
    validate_spec(spec)?;
    validate_points(points)?;

    let pivot_value = spec.value_bounds.denormalize(spec.pivot_normalized);
    let scale = effective_scale_for_mode(spec.mode, spec.scale_factor);
    let tilt = effective_tilt_for_mode(spec.mode, spec.tilt_amount);

    let mut raw_values = Vec::with_capacity(points.len());
    let mut max_raw_overflow = 0.0_f64;
    let mut min_raw_in_range = f64::INFINITY;
    let mut max_raw_in_range = f64::NEG_INFINITY;

    for &pt in points {
        let raw = compute_raw_value(pt, spec, pivot_value, scale, tilt);
        if spec.tick_range.contains(pt.tick) {
            let overflow = compute_max_overflow(raw, spec.value_bounds);
            if overflow > max_raw_overflow {
                max_raw_overflow = overflow;
            }
            if raw < min_raw_in_range {
                min_raw_in_range = raw;
            }
            if raw > max_raw_in_range {
                max_raw_in_range = raw;
            }
        }
        raw_values.push(raw);
    }

    let mut effective_attenuation = 1.0_f64;
    let mut applied_shift = 0.0_f64;
    let mut final_values = Vec::with_capacity(points.len());

    match spec.clamp_strategy {
        ClampStrategy::HardClamp => {
            for (&pt, &raw) in points.iter().zip(raw_values.iter()) {
                let final_val = if spec.tick_range.contains(pt.tick) {
                    spec.value_bounds.clamp(raw)
                } else {
                    pt.value
                };
                final_values.push(final_val);
            }
        }
        ClampStrategy::PreserveRelativeRatio => {
            effective_attenuation = compute_attenuation_factor(
                points,
                &raw_values,
                spec.tick_range,
                spec.value_bounds,
                spec.preserve_endpoints,
            );
            for (&pt, &raw) in points.iter().zip(raw_values.iter()) {
                let final_val = if spec.tick_range.contains(pt.tick) {
                    let blended = pt.value + (raw - pt.value) * effective_attenuation;
                    spec.value_bounds.clamp(blended)
                } else {
                    pt.value
                };
                final_values.push(final_val);
            }
        }
        ClampStrategy::ShiftThenClamp => {
            if min_raw_in_range.is_finite()
                && max_raw_in_range.is_finite()
                && (max_raw_in_range - min_raw_in_range) <= spec.value_bounds.span() + EPSILON
            {
                if min_raw_in_range < spec.value_bounds.min_value {
                    applied_shift = spec.value_bounds.min_value - min_raw_in_range;
                } else if max_raw_in_range > spec.value_bounds.max_value {
                    applied_shift = spec.value_bounds.max_value - max_raw_in_range;
                }
                for (&pt, &raw) in points.iter().zip(raw_values.iter()) {
                    let final_val = if spec.tick_range.contains(pt.tick) {
                        if spec.preserve_endpoints
                            && (pt.tick == spec.tick_range.start_tick
                                || pt.tick == spec.tick_range.end_tick)
                        {
                            pt.value
                        } else {
                            spec.value_bounds.clamp(raw + applied_shift)
                        }
                    } else {
                        pt.value
                    };
                    final_values.push(final_val);
                }
            } else {
                effective_attenuation = compute_attenuation_factor(
                    points,
                    &raw_values,
                    spec.tick_range,
                    spec.value_bounds,
                    spec.preserve_endpoints,
                );
                for (&pt, &raw) in points.iter().zip(raw_values.iter()) {
                    let final_val = if spec.tick_range.contains(pt.tick) {
                        let blended = pt.value + (raw - pt.value) * effective_attenuation;
                        spec.value_bounds.clamp(blended)
                    } else {
                        pt.value
                    };
                    final_values.push(final_val);
                }
            }
        }
    }

    let mut out_points = Vec::with_capacity(points.len());
    let mut audits = BTreeMap::new();
    let mut clamped_point_ids = BTreeSet::new();

    for ((&pt, &raw), &final_val) in points
        .iter()
        .zip(raw_values.iter())
        .zip(final_values.iter())
    {
        let clamped = spec.tick_range.contains(pt.tick) && (raw - final_val).abs() > EPSILON;
        if clamped {
            clamped_point_ids.insert(pt.id);
        }
        out_points.push(EnvelopePoint {
            id: pt.id,
            tick: pt.tick,
            value: final_val,
        });
        audits.insert(
            pt.id,
            PointTransformAudit {
                point_id: pt.id,
                tick: pt.tick,
                original_value: pt.value,
                raw_transformed_value: raw,
                final_value: final_val,
                clamped,
            },
        );
    }

    let ratio_error = compute_relative_ratio_error(points, &out_points, spec.tick_range);
    let relative_ratio_preserved = matches!(spec.mode, ScaleMode::Compress | ScaleMode::Expand)
        && ratio_error <= RATIO_TOLERANCE;
    let deterministic_digest = compute_digest(&out_points);

    Ok(RangeTransformResult {
        points: out_points,
        audits,
        clamped_point_ids,
        effective_attenuation,
        applied_shift,
        max_raw_overflow,
        relative_ratio_preserved,
        deterministic_digest,
    })
}

#[cfg(test)]
mod tests;
