pub mod curves;
pub mod follow_clip;
pub mod lfo_stamp;
pub mod range_transform;

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::automation::{AutomationLane, AutomationPoint, AutomationTarget};
use crate::id::{AutomationLaneId, AutomationPointId};
use crate::patch::FiniteF64;
use crate::timebase::Tick;

pub use curves::{
    BezierControlPoints, FreehandStrokeSample, ProCurveKind, ThinningConfig, ThinningReport,
    evaluate_lane_at_tick, evaluate_pro_curve, from_core_automation_lane, sample_pro_curve_segment,
    thin_freehand_stroke, to_core_automation_points,
};
pub use follow_clip::{
    ClipSpan, FollowClipEdit, FollowClipMode, FollowClipResult, MultiLaneStack, MultiLaneSubtrack,
    apply_follow_clip_edit,
};
pub use lfo_stamp::{
    BeatDivision, LfoStampConfig, RhythmModifier, StampFadeEnvelope, StampWaveform, cycle_ticks,
    stamp_into_lane, stamp_lfo_waveform,
};
pub use range_transform::{
    RangeTransformOp, TimeStretchAnchor, TransformPreview, preview_range_transform,
};

#[derive(Debug, Clone, PartialEq, Error)]
pub enum AutomationProError {
    #[error("invalid value bounds: min {min} must be strictly less than max {max}")]
    InvalidBounds { min: f64, max: f64 },
    #[error("non-finite value encountered for {field}")]
    NonFiniteValue { field: &'static str },
    #[error("value {value} for {field} is out of allowed range {min}..={max}")]
    OutOfRange {
        field: &'static str,
        value: f64,
        min: f64,
        max: f64,
    },
    #[error("invalid sample count: {0} (must be >= 2)")]
    InvalidSampleCount(usize),
    #[error("invalid tick order: start {start} must be <= end {end}")]
    InvalidTickOrder { start: u64, end: u64 },
    #[error("empty input points")]
    EmptyPoints,
    #[error("invalid fade envelope: fade_in + fade_out ({sum}) exceeds 1.0")]
    InvalidFadeEnvelope { sum: f64 },
    #[error("tick arithmetic overflow")]
    TickOverflow,
    #[error("sub-lane {0:?} not found")]
    SublaneNotFound(AutomationLaneId),
    #[error("duplicate sub-lane {0:?}")]
    DuplicateSublane(AutomationLaneId),
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ValueBounds {
    min: f64,
    max: f64,
}

impl ValueBounds {
    pub const NORMALIZED: Self = Self { min: 0.0, max: 1.0 };
    pub const GAIN_DB: Self = Self {
        min: -60.0,
        max: 12.0,
    };
    pub const BIPOLAR: Self = Self {
        min: -1.0,
        max: 1.0,
    };

    pub fn new(min: f64, max: f64) -> Result<Self, AutomationProError> {
        if !min.is_finite() || !max.is_finite() || min >= max {
            return Err(AutomationProError::InvalidBounds { min, max });
        }
        Ok(Self { min, max })
    }

    pub const fn min(self) -> f64 {
        self.min
    }

    pub const fn max(self) -> f64 {
        self.max
    }

    pub fn span(self) -> f64 {
        self.max - self.min
    }

    pub fn midpoint(self) -> f64 {
        self.min + (self.max - self.min) * 0.5
    }

    pub fn clamp(self, value: f64) -> f64 {
        value.clamp(self.min, self.max)
    }

    pub fn contains(self, value: f64) -> bool {
        value.is_finite() && value >= self.min && value <= self.max
    }

    pub fn normalize(self, value: f64) -> f64 {
        ((value - self.min) / self.span()).clamp(0.0, 1.0)
    }

    pub fn denormalize(self, normalized: f64) -> f64 {
        self.clamp(self.min + normalized.clamp(0.0, 1.0) * self.span())
    }
}

impl Default for ValueBounds {
    fn default() -> Self {
        Self::NORMALIZED
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProAutomationPoint {
    pub tick: Tick,
    pub value: f64,
    #[serde(default)]
    pub curve: ProCurveKind,
}

impl ProAutomationPoint {
    pub fn new(
        tick: Tick,
        value: f64,
        curve: ProCurveKind,
        bounds: ValueBounds,
    ) -> Result<Self, AutomationProError> {
        if !value.is_finite() {
            return Err(AutomationProError::NonFiniteValue { field: "value" });
        }
        curve.validate()?;
        Ok(Self {
            tick,
            value: bounds.clamp(value),
            curve,
        })
    }

    pub fn to_core_point(
        &self,
        id: AutomationPointId,
    ) -> Result<AutomationPoint, AutomationProError> {
        let value = FiniteF64::new(self.value)
            .map_err(|_| AutomationProError::NonFiniteValue { field: "value" })?;
        let (curve, extra_fields) = self.curve.to_core_curve_and_extra()?;
        Ok(AutomationPoint {
            id,
            tick: self.tick,
            value,
            curve,
            extra_fields,
        })
    }

    pub fn from_core_point(point: &AutomationPoint) -> Self {
        let curve = ProCurveKind::from_core_curve_and_extra(point.curve, &point.extra_fields);
        Self {
            tick: point.tick,
            value: point.value.get(),
            curve,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProAutomationLane {
    pub id: AutomationLaneId,
    pub target: AutomationTarget,
    pub enabled: bool,
    pub bounds: ValueBounds,
    pub points: Vec<ProAutomationPoint>,
}

impl ProAutomationLane {
    pub fn new(
        id: AutomationLaneId,
        target: AutomationTarget,
        bounds: ValueBounds,
        points: Vec<ProAutomationPoint>,
    ) -> Self {
        let mut sorted = points;
        sort_and_dedup_points(&mut sorted, bounds);
        Self {
            id,
            target,
            enabled: true,
            bounds,
            points: sorted,
        }
    }

    pub fn to_core_lane(&self, start_point_id: u64) -> Result<AutomationLane, AutomationProError> {
        let mut map = BTreeMap::new();
        for (idx, pt) in self.points.iter().enumerate() {
            let raw_id = start_point_id
                .checked_add(idx as u64)
                .ok_or(AutomationProError::TickOverflow)?;
            let id = AutomationPointId::new(raw_id.max(1));
            let core_pt = pt.to_core_point(id)?;
            map.insert(id, core_pt);
        }
        Ok(AutomationLane {
            id: self.id,
            target: self.target.clone(),
            enabled: self.enabled,
            points: map,
            extra_fields: BTreeMap::new(),
        })
    }

    pub fn from_core_lane(lane: &AutomationLane, bounds: ValueBounds) -> Self {
        let points = from_core_automation_lane(lane, bounds);
        Self {
            id: lane.id,
            target: lane.target.clone(),
            enabled: lane.enabled,
            bounds,
            points,
        }
    }
}

pub(crate) fn sort_and_dedup_points(points: &mut Vec<ProAutomationPoint>, bounds: ValueBounds) {
    points.retain(|p| p.value.is_finite());
    for pt in points.iter_mut() {
        pt.value = bounds.clamp(pt.value);
    }
    points.sort_by_key(|p| p.tick.get());
    let mut deduped: Vec<ProAutomationPoint> = Vec::with_capacity(points.len());
    for pt in points.drain(..) {
        if let Some(last) = deduped.last_mut()
            && last.tick == pt.tick
        {
            *last = pt;
            continue;
        }
        deduped.push(pt);
    }
    *points = deduped;
}
