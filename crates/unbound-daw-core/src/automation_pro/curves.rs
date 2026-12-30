use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::automation::{AutomationCurve, AutomationLane, AutomationPoint};
use crate::id::AutomationPointId;
use crate::patch::FiniteF64;
use crate::timebase::Tick;

use super::{AutomationProError, ProAutomationPoint, ValueBounds, sort_and_dedup_points};

pub const PRO_CURVE_EXTRA_KEY: &str = "automation_pro_curve";
pub const MIN_S_CURVE_STEEPNESS: f64 = -1.0;
pub const MAX_S_CURVE_STEEPNESS: f64 = 1.0;
pub const MIN_BEZIER_CONTROL_Y: f64 = -0.5;
pub const MAX_BEZIER_CONTROL_Y: f64 = 1.5;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct BezierControlPoints {
    pub c1_t: f64,
    pub c1_v: f64,
    pub c2_t: f64,
    pub c2_v: f64,
}

impl BezierControlPoints {
    pub const EASE_IN_OUT: Self = Self {
        c1_t: 0.42,
        c1_v: 0.0,
        c2_t: 0.58,
        c2_v: 1.0,
    };

    pub const EASE_OUT_FAST: Self = Self {
        c1_t: 0.16,
        c1_v: 0.85,
        c2_t: 0.35,
        c2_v: 1.0,
    };

    pub fn new(c1_t: f64, c1_v: f64, c2_t: f64, c2_v: f64) -> Result<Self, AutomationProError> {
        let candidate = Self {
            c1_t,
            c1_v,
            c2_t,
            c2_v,
        };
        candidate.validate()?;
        Ok(candidate)
    }

    pub fn validate(&self) -> Result<(), AutomationProError> {
        for (field, val, min, max) in [
            ("c1_t", self.c1_t, 0.0, 1.0),
            ("c2_t", self.c2_t, 0.0, 1.0),
            (
                "c1_v",
                self.c1_v,
                MIN_BEZIER_CONTROL_Y,
                MAX_BEZIER_CONTROL_Y,
            ),
            (
                "c2_v",
                self.c2_v,
                MIN_BEZIER_CONTROL_Y,
                MAX_BEZIER_CONTROL_Y,
            ),
        ] {
            if !val.is_finite() {
                return Err(AutomationProError::NonFiniteValue { field });
            }
            if val < min || val > max {
                return Err(AutomationProError::OutOfRange {
                    field,
                    value: val,
                    min,
                    max,
                });
            }
        }
        Ok(())
    }
}

impl Default for BezierControlPoints {
    fn default() -> Self {
        Self::EASE_IN_OUT
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ProCurveKind {
    Step,
    #[default]
    Linear,
    Exponential {
        tension: f64,
    },
    SCurve {
        steepness: f64,
    },
    CubicBezier(BezierControlPoints),
}

impl ProCurveKind {
    pub fn validate(&self) -> Result<(), AutomationProError> {
        match *self {
            Self::Step | Self::Linear => Ok(()),
            Self::Exponential { tension } => {
                if !tension.is_finite() {
                    return Err(AutomationProError::NonFiniteValue { field: "tension" });
                }
                if !(-1.0..=1.0).contains(&tension) {
                    return Err(AutomationProError::OutOfRange {
                        field: "tension",
                        value: tension,
                        min: -1.0,
                        max: 1.0,
                    });
                }
                Ok(())
            }
            Self::SCurve { steepness } => {
                if !steepness.is_finite() {
                    return Err(AutomationProError::NonFiniteValue { field: "steepness" });
                }
                if !(MIN_S_CURVE_STEEPNESS..=MAX_S_CURVE_STEEPNESS).contains(&steepness) {
                    return Err(AutomationProError::OutOfRange {
                        field: "steepness",
                        value: steepness,
                        min: MIN_S_CURVE_STEEPNESS,
                        max: MAX_S_CURVE_STEEPNESS,
                    });
                }
                Ok(())
            }
            Self::CubicBezier(ctrl) => ctrl.validate(),
        }
    }

    pub fn to_core_curve_and_extra(
        &self,
    ) -> Result<(AutomationCurve, BTreeMap<String, Value>), AutomationProError> {
        self.validate()?;
        let mut extra = BTreeMap::new();
        let core_curve = match *self {
            Self::Step => AutomationCurve::Step,
            Self::Linear => AutomationCurve::Linear,
            Self::Exponential { tension } => AutomationCurve::Exponential {
                tension: FiniteF64::new(tension)
                    .map_err(|_| AutomationProError::NonFiniteValue { field: "tension" })?,
            },
            Self::SCurve { steepness } => {
                extra.insert(
                    PRO_CURVE_EXTRA_KEY.to_string(),
                    json!({ "kind": "s_curve", "steepness": steepness }),
                );
                AutomationCurve::Linear
            }
            Self::CubicBezier(ctrl) => {
                extra.insert(
                    PRO_CURVE_EXTRA_KEY.to_string(),
                    json!({
                        "kind": "cubic_bezier",
                        "c1_t": ctrl.c1_t,
                        "c1_v": ctrl.c1_v,
                        "c2_t": ctrl.c2_t,
                        "c2_v": ctrl.c2_v,
                    }),
                );
                AutomationCurve::Linear
            }
        };
        Ok((core_curve, extra))
    }

    pub fn from_core_curve_and_extra(
        core_curve: AutomationCurve,
        extra: &BTreeMap<String, Value>,
    ) -> Self {
        if let Some(val) = extra.get(PRO_CURVE_EXTRA_KEY)
            && let Ok(parsed) = serde_json::from_value::<Self>(val.clone())
            && parsed.validate().is_ok()
        {
            return parsed;
        }
        match core_curve {
            AutomationCurve::Step => Self::Step,
            AutomationCurve::Linear => Self::Linear,
            AutomationCurve::Exponential { tension } => Self::Exponential {
                tension: tension.get().clamp(-1.0, 1.0),
            },
        }
    }
}

fn cubic_bezier_coord(u: f64, p1: f64, p2: f64) -> f64 {
    let inv = 1.0 - u;
    3.0 * inv * inv * u * p1 + 3.0 * inv * u * u * p2 + u * u * u
}

fn cubic_bezier_deriv(u: f64, p1: f64, p2: f64) -> f64 {
    let inv = 1.0 - u;
    3.0 * inv * inv * p1 + 6.0 * inv * u * (p2 - p1) + 3.0 * u * u * (1.0 - p2)
}

fn solve_bezier_u_for_t(target_t: f64, c1_t: f64, c2_t: f64) -> f64 {
    let t = target_t.clamp(0.0, 1.0);
    if t <= 0.0 {
        return 0.0;
    }
    if t >= 1.0 {
        return 1.0;
    }
    let mut u = t;
    for _ in 0..8 {
        let x = cubic_bezier_coord(u, c1_t, c2_t) - t;
        if x.abs() < 1e-9 {
            return u;
        }
        let dx = cubic_bezier_deriv(u, c1_t, c2_t);
        if dx.abs() < 1e-9 {
            break;
        }
        u = (u - x / dx).clamp(0.0, 1.0);
    }
    let mut lo = 0.0_f64;
    let mut hi = 1.0_f64;
    let mut mid = t;
    for _ in 0..32 {
        mid = 0.5 * (lo + hi);
        let x = cubic_bezier_coord(mid, c1_t, c2_t);
        if (x - t).abs() < 1e-9 {
            break;
        }
        if x < t {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    mid
}

pub fn evaluate_pro_curve(v0: f64, v1: f64, progress: f64, curve: ProCurveKind) -> f64 {
    if !v0.is_finite() || !v1.is_finite() {
        return 0.0;
    }
    let t = progress.clamp(0.0, 1.0);
    if t <= 0.0 {
        return v0;
    }
    if t >= 1.0 {
        return match curve {
            ProCurveKind::Step => v0,
            _ => v1,
        };
    }
    let shaped = match curve {
        ProCurveKind::Step => 0.0,
        ProCurveKind::Linear => t,
        ProCurveKind::Exponential { tension } => {
            let clamped = tension.clamp(-1.0, 1.0);
            if clamped.abs() < 1e-9 {
                t
            } else {
                let power = 2.0_f64.powf(clamped * 3.0);
                t.powf(power)
            }
        }
        ProCurveKind::SCurve { steepness } => {
            let clamped = steepness.clamp(MIN_S_CURVE_STEEPNESS, MAX_S_CURVE_STEEPNESS);
            let smooth = t * t * (3.0 - 2.0 * t);
            if clamped >= 0.0 {
                let power = 1.0 + clamped * 3.0;
                if t < 0.5 {
                    0.5 * (2.0 * t).powf(power)
                } else {
                    1.0 - 0.5 * (2.0 * (1.0 - t)).powf(power)
                }
            } else {
                let blend = -clamped;
                let inv_power = 1.0 / (1.0 + blend * 2.0);
                let flat_mid = if t < 0.5 {
                    0.5 * (2.0 * t).powf(inv_power)
                } else {
                    1.0 - 0.5 * (2.0 * (1.0 - t)).powf(inv_power)
                };
                smooth * (1.0 - blend) + flat_mid * blend
            }
        }
        ProCurveKind::CubicBezier(ctrl) => {
            let u = solve_bezier_u_for_t(t, ctrl.c1_t, ctrl.c2_t);
            cubic_bezier_coord(u, ctrl.c1_v, ctrl.c2_v)
        }
    };
    v0 + (v1 - v0) * shaped
}

pub fn sample_pro_curve_segment(
    tick0: Tick,
    v0: f64,
    tick1: Tick,
    v1: f64,
    curve: ProCurveKind,
    sample_count: usize,
) -> Result<Vec<(Tick, f64)>, AutomationProError> {
    if sample_count < 2 {
        return Err(AutomationProError::InvalidSampleCount(sample_count));
    }
    if tick0.get() > tick1.get() {
        return Err(AutomationProError::InvalidTickOrder {
            start: tick0.get(),
            end: tick1.get(),
        });
    }
    if !v0.is_finite() || !v1.is_finite() {
        return Err(AutomationProError::NonFiniteValue { field: "endpoint" });
    }
    curve.validate()?;

    let span = tick1.get() - tick0.get();
    let denom = (sample_count - 1) as f64;
    let mut out = Vec::with_capacity(sample_count);
    for idx in 0..sample_count {
        let progress = idx as f64 / denom;
        let tick = if idx + 1 == sample_count {
            tick1
        } else {
            Tick::new(tick0.get() + (span as f64 * progress).round() as u64)
        };
        let value = if idx + 1 == sample_count {
            v1
        } else {
            evaluate_pro_curve(v0, v1, progress, curve)
        };
        out.push((tick, value));
    }
    Ok(out)
}

pub fn evaluate_lane_at_tick(points: &[ProAutomationPoint], tick: Tick) -> Option<f64> {
    if points.is_empty() {
        return None;
    }
    let target = tick.get();
    if target <= points[0].tick.get() {
        return Some(points[0].value);
    }
    let last = points.last()?;
    if target >= last.tick.get() {
        return Some(last.value);
    }
    let idx = points.partition_point(|p| p.tick.get() <= target);
    let left = &points[idx - 1];
    let right = &points[idx];
    if left.tick.get() == target {
        return Some(left.value);
    }
    let span = right.tick.get().saturating_sub(left.tick.get());
    if span == 0 {
        return Some(right.value);
    }
    let progress = (target - left.tick.get()) as f64 / span as f64;
    Some(evaluate_pro_curve(
        left.value,
        right.value,
        progress,
        left.curve,
    ))
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct FreehandStrokeSample {
    pub tick: Tick,
    pub value: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ThinningConfig {
    pub tolerance: f64,
    pub min_tick_spacing: u64,
    pub bounds: ValueBounds,
}

impl ThinningConfig {
    pub fn new(
        tolerance: f64,
        min_tick_spacing: u64,
        bounds: ValueBounds,
    ) -> Result<Self, AutomationProError> {
        if !tolerance.is_finite() {
            return Err(AutomationProError::NonFiniteValue { field: "tolerance" });
        }
        if tolerance < 0.0 || tolerance > bounds.span() {
            return Err(AutomationProError::OutOfRange {
                field: "tolerance",
                value: tolerance,
                min: 0.0,
                max: bounds.span(),
            });
        }
        Ok(Self {
            tolerance,
            min_tick_spacing,
            bounds,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ThinningReport {
    pub points: Vec<ProAutomationPoint>,
    pub original_count: usize,
    pub simplified_count: usize,
    pub compression_ratio: f64,
    pub max_vertical_error: f64,
}

fn vertical_error_to_segment(
    sample: &FreehandStrokeSample,
    start: &FreehandStrokeSample,
    end: &FreehandStrokeSample,
) -> f64 {
    let dt = end.tick.get().saturating_sub(start.tick.get());
    if dt == 0 {
        return (sample.value - start.value).abs();
    }
    let progress = sample.tick.get().saturating_sub(start.tick.get()) as f64 / dt as f64;
    let interp = start.value + (end.value - start.value) * progress;
    (sample.value - interp).abs()
}

fn rdp_vertical_indices(
    samples: &[FreehandStrokeSample],
    start_idx: usize,
    end_idx: usize,
    tolerance: f64,
    keep: &mut [bool],
) {
    if end_idx <= start_idx + 1 {
        return;
    }
    let start = &samples[start_idx];
    let end = &samples[end_idx];
    let mut max_err = -1.0_f64;
    let mut max_idx = start_idx;
    for (offset, sample) in samples[start_idx + 1..end_idx].iter().enumerate() {
        let err = vertical_error_to_segment(sample, start, end);
        if err > max_err {
            max_err = err;
            max_idx = start_idx + 1 + offset;
        }
    }
    if max_err > tolerance {
        keep[max_idx] = true;
        rdp_vertical_indices(samples, start_idx, max_idx, tolerance, keep);
        rdp_vertical_indices(samples, max_idx, end_idx, tolerance, keep);
    }
}

pub fn thin_freehand_stroke(
    samples: &[FreehandStrokeSample],
    config: ThinningConfig,
) -> Result<ThinningReport, AutomationProError> {
    if samples.is_empty() {
        return Err(AutomationProError::EmptyPoints);
    }
    if !config.tolerance.is_finite() {
        return Err(AutomationProError::NonFiniteValue { field: "tolerance" });
    }
    if config.tolerance < 0.0 || config.tolerance > config.bounds.span() {
        return Err(AutomationProError::OutOfRange {
            field: "tolerance",
            value: config.tolerance,
            min: 0.0,
            max: config.bounds.span(),
        });
    }

    let mut cleaned: Vec<FreehandStrokeSample> = Vec::with_capacity(samples.len());
    for s in samples {
        if !s.value.is_finite() {
            return Err(AutomationProError::NonFiniteValue { field: "sample" });
        }
        cleaned.push(FreehandStrokeSample {
            tick: s.tick,
            value: config.bounds.clamp(s.value),
        });
    }
    cleaned.sort_by_key(|s| s.tick.get());
    let mut monotonic: Vec<FreehandStrokeSample> = Vec::with_capacity(cleaned.len());
    for s in cleaned {
        if let Some(last) = monotonic.last_mut()
            && last.tick == s.tick
        {
            last.value = s.value;
            continue;
        }
        monotonic.push(s);
    }

    let original_count = monotonic.len();
    if original_count <= 2 {
        let points: Vec<ProAutomationPoint> = monotonic
            .iter()
            .map(|s| ProAutomationPoint {
                tick: s.tick,
                value: s.value,
                curve: ProCurveKind::Linear,
            })
            .collect();
        return Ok(ThinningReport {
            simplified_count: points.len(),
            points,
            original_count,
            compression_ratio: 0.0,
            max_vertical_error: 0.0,
        });
    }

    let mut keep = vec![false; original_count];
    keep[0] = true;
    keep[original_count - 1] = true;
    rdp_vertical_indices(
        &monotonic,
        0,
        original_count - 1,
        config.tolerance,
        &mut keep,
    );

    let mut kept_indices: Vec<usize> = keep
        .iter()
        .enumerate()
        .filter_map(|(i, &flag)| flag.then_some(i))
        .collect();

    if config.min_tick_spacing > 0 && kept_indices.len() > 2 {
        let mut spaced = Vec::with_capacity(kept_indices.len());
        spaced.push(kept_indices[0]);
        for &idx in &kept_indices[1..kept_indices.len() - 1] {
            let prev_idx = *spaced.last().unwrap_or(&0);
            let dt = monotonic[idx]
                .tick
                .get()
                .saturating_sub(monotonic[prev_idx].tick.get());
            if dt >= config.min_tick_spacing {
                spaced.push(idx);
            }
        }
        spaced.push(kept_indices[kept_indices.len() - 1]);
        kept_indices = spaced;
    }

    let points: Vec<ProAutomationPoint> = kept_indices
        .iter()
        .map(|&idx| ProAutomationPoint {
            tick: monotonic[idx].tick,
            value: monotonic[idx].value,
            curve: ProCurveKind::Linear,
        })
        .collect();

    let mut max_vertical_error = 0.0_f64;
    for s in &monotonic {
        if let Some(approx) = evaluate_lane_at_tick(&points, s.tick) {
            let err = (s.value - approx).abs();
            if err > max_vertical_error {
                max_vertical_error = err;
            }
        }
    }

    let simplified_count = points.len();
    let compression_ratio = 1.0 - (simplified_count as f64 / original_count as f64);

    Ok(ThinningReport {
        points,
        original_count,
        simplified_count,
        compression_ratio,
        max_vertical_error,
    })
}

pub fn from_core_automation_lane(
    lane: &AutomationLane,
    bounds: ValueBounds,
) -> Vec<ProAutomationPoint> {
    let mut pts: Vec<ProAutomationPoint> = lane
        .points
        .values()
        .map(ProAutomationPoint::from_core_point)
        .collect();
    sort_and_dedup_points(&mut pts, bounds);
    pts
}

pub fn to_core_automation_points(
    points: &[ProAutomationPoint],
    start_id: u64,
) -> Result<BTreeMap<AutomationPointId, AutomationPoint>, AutomationProError> {
    let mut out = BTreeMap::new();
    for (idx, pt) in points.iter().enumerate() {
        let raw_id = start_id
            .checked_add(idx as u64)
            .ok_or(AutomationProError::TickOverflow)?;
        let id = AutomationPointId::new(raw_id.max(1));
        out.insert(id, pt.to_core_point(id)?);
    }
    Ok(out)
}
