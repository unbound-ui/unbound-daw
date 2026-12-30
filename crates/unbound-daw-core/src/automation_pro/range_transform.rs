use serde::{Deserialize, Serialize};

use crate::timebase::{Tick, TickRange};

use super::curves::{FreehandStrokeSample, ThinningConfig, thin_freehand_stroke};
use super::{AutomationProError, ProAutomationPoint, ValueBounds, sort_and_dedup_points};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TimeStretchAnchor {
    #[default]
    Start,
    Center,
    End,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum RangeTransformOp {
    Trim {
        delta_value: f64,
    },
    VerticalScale {
        factor: f64,
        pivot_value: f64,
    },
    Tilt {
        start_delta: f64,
        end_delta: f64,
    },
    TimeStretch {
        ratio: f64,
        anchor: TimeStretchAnchor,
    },
    VerticalFlip {
        pivot_value: Option<f64>,
    },
    PruneRedundant {
        tolerance: f64,
    },
}

impl RangeTransformOp {
    pub fn validate(&self, bounds: ValueBounds) -> Result<(), AutomationProError> {
        match *self {
            Self::Trim { delta_value } => {
                if !delta_value.is_finite() {
                    return Err(AutomationProError::NonFiniteValue {
                        field: "delta_value",
                    });
                }
            }
            Self::VerticalScale {
                factor,
                pivot_value,
            } => {
                if !factor.is_finite() {
                    return Err(AutomationProError::NonFiniteValue { field: "factor" });
                }
                if !pivot_value.is_finite() {
                    return Err(AutomationProError::NonFiniteValue {
                        field: "pivot_value",
                    });
                }
            }
            Self::Tilt {
                start_delta,
                end_delta,
            } => {
                if !start_delta.is_finite() {
                    return Err(AutomationProError::NonFiniteValue {
                        field: "start_delta",
                    });
                }
                if !end_delta.is_finite() {
                    return Err(AutomationProError::NonFiniteValue { field: "end_delta" });
                }
            }
            Self::TimeStretch { ratio, .. } => {
                if !ratio.is_finite() {
                    return Err(AutomationProError::NonFiniteValue { field: "ratio" });
                }
                if ratio <= 0.0 || ratio > 16.0 {
                    return Err(AutomationProError::OutOfRange {
                        field: "ratio",
                        value: ratio,
                        min: f64::MIN_POSITIVE,
                        max: 16.0,
                    });
                }
            }
            Self::VerticalFlip { pivot_value } => {
                if let Some(pivot) = pivot_value
                    && !pivot.is_finite()
                {
                    return Err(AutomationProError::NonFiniteValue {
                        field: "pivot_value",
                    });
                }
            }
            Self::PruneRedundant { tolerance } => {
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
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TransformPreview {
    pub original: Vec<ProAutomationPoint>,
    pub transformed: Vec<ProAutomationPoint>,
    pub affected_count: usize,
    pub pruned_count: usize,
    pub clamped_count: usize,
}

fn clamp_and_track(value: f64, bounds: ValueBounds, clamped_count: &mut usize) -> f64 {
    let clamped = bounds.clamp(value);
    if (clamped - value).abs() > 1e-12 {
        *clamped_count += 1;
    }
    clamped
}

pub fn preview_range_transform(
    points: &[ProAutomationPoint],
    range: TickRange,
    op: RangeTransformOp,
    bounds: ValueBounds,
) -> Result<TransformPreview, AutomationProError> {
    op.validate(bounds)?;

    let mut original = points.to_vec();
    sort_and_dedup_points(&mut original, bounds);

    let start_tick = range.start().get();
    let end_tick = range.end().get();
    let span = (end_tick - start_tick).max(1) as f64;

    let mut before: Vec<ProAutomationPoint> = Vec::new();
    let mut inside: Vec<ProAutomationPoint> = Vec::new();
    let mut after: Vec<ProAutomationPoint> = Vec::new();

    for pt in &original {
        let t = pt.tick.get();
        if t < start_tick {
            before.push(pt.clone());
        } else if t <= end_tick {
            inside.push(pt.clone());
        } else {
            after.push(pt.clone());
        }
    }

    let affected_count = inside.len();
    let mut clamped_count = 0usize;
    let mut pruned_count = 0usize;

    let transformed_inside = match op {
        RangeTransformOp::Trim { delta_value } => inside
            .into_iter()
            .map(|mut pt| {
                pt.value = clamp_and_track(pt.value + delta_value, bounds, &mut clamped_count);
                pt
            })
            .collect(),
        RangeTransformOp::VerticalScale {
            factor,
            pivot_value,
        } => inside
            .into_iter()
            .map(|mut pt| {
                let scaled = pivot_value + (pt.value - pivot_value) * factor;
                pt.value = clamp_and_track(scaled, bounds, &mut clamped_count);
                pt
            })
            .collect(),
        RangeTransformOp::Tilt {
            start_delta,
            end_delta,
        } => inside
            .into_iter()
            .map(|mut pt| {
                let progress = (pt.tick.get() - start_tick) as f64 / span;
                let delta = start_delta + (end_delta - start_delta) * progress;
                pt.value = clamp_and_track(pt.value + delta, bounds, &mut clamped_count);
                pt
            })
            .collect(),
        RangeTransformOp::TimeStretch { ratio, anchor } => {
            let anchor_tick = match anchor {
                TimeStretchAnchor::Start => start_tick as f64,
                TimeStretchAnchor::Center => start_tick as f64 + span * 0.5,
                TimeStretchAnchor::End => end_tick as f64,
            };
            inside
                .into_iter()
                .map(|mut pt| {
                    let shifted = anchor_tick + (pt.tick.get() as f64 - anchor_tick) * ratio;
                    let clamped_tick = if shifted < 0.0 {
                        clamped_count += 1;
                        0_u64
                    } else {
                        shifted.round() as u64
                    };
                    pt.tick = Tick::new(clamped_tick);
                    pt
                })
                .collect()
        }
        RangeTransformOp::VerticalFlip { pivot_value } => {
            let pivot = pivot_value.unwrap_or_else(|| bounds.midpoint());
            inside
                .into_iter()
                .map(|mut pt| {
                    let flipped = 2.0 * pivot - pt.value;
                    pt.value = clamp_and_track(flipped, bounds, &mut clamped_count);
                    pt
                })
                .collect()
        }
        RangeTransformOp::PruneRedundant { tolerance } => {
            if inside.len() <= 2 {
                inside
            } else {
                let samples: Vec<FreehandStrokeSample> = inside
                    .iter()
                    .map(|p| FreehandStrokeSample {
                        tick: p.tick,
                        value: p.value,
                    })
                    .collect();
                let cfg = ThinningConfig::new(tolerance, 0, bounds)?;
                let report = thin_freehand_stroke(&samples, cfg)?;
                pruned_count = inside.len().saturating_sub(report.points.len());
                report
                    .points
                    .into_iter()
                    .map(|mut pt| {
                        if let Some(orig) = inside.iter().find(|o| o.tick == pt.tick) {
                            pt.curve = orig.curve;
                        }
                        pt
                    })
                    .collect()
            }
        }
    };

    let mut transformed = Vec::with_capacity(before.len() + transformed_inside.len() + after.len());
    transformed.extend(before);
    transformed.extend(transformed_inside);
    transformed.extend(after);
    sort_and_dedup_points(&mut transformed, bounds);

    Ok(TransformPreview {
        original,
        transformed,
        affected_count,
        pruned_count,
        clamped_count,
    })
}
