use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::id::NoteId;
use crate::model::MidiClip;
use crate::mpe_expression::error::MpeExpressionError;
use crate::mpe_expression::zone::MpeZoneConfig;

pub const MPE_EXPRESSION_EXTENSION_KEY: &str = "unbound_mpe_expression_v1";
pub const MPE_EXPRESSION_SCHEMA_VERSION: u32 = 1;
pub const MIN_PITCH_BEND_SEMITONES: f64 = -48.0;
pub const MAX_PITCH_BEND_SEMITONES: f64 = 48.0;
pub const MIN_NORMALIZED_EXPR: f64 = 0.0;
pub const MAX_NORMALIZED_EXPR: f64 = 1.0;
pub const DEFAULT_SLIDE_VALUE: f64 = 0.5;
pub const DEFAULT_PRESSURE_VALUE: f64 = 0.0;
pub const DEFAULT_PITCH_BEND_SEMITONES: f64 = 0.0;
pub const DEFAULT_RELEASE_VELOCITY: u8 = 64;
pub const DEFAULT_CHANCE_PERCENT: f64 = 100.0;
pub const MAX_VELOCITY_RANDOM_RANGE: u8 = 64;
pub const MAX_KEYFRAMES_PER_LANE: usize = 256;
pub const MIN_EXPONENTIAL_CURVATURE: f64 = -4.0;
pub const MAX_EXPONENTIAL_CURVATURE: f64 = 4.0;
const KEYFRAME_TIME_EPSILON: f64 = 1e-6;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExpressionLaneKind {
    PitchBend,
    Slide,
    Pressure,
}

impl ExpressionLaneKind {
    pub const ALL: [Self; 3] = [Self::PitchBend, Self::Slide, Self::Pressure];

    pub const fn value_bounds(self) -> (f64, f64) {
        match self {
            Self::PitchBend => (MIN_PITCH_BEND_SEMITONES, MAX_PITCH_BEND_SEMITONES),
            Self::Slide | Self::Pressure => (MIN_NORMALIZED_EXPR, MAX_NORMALIZED_EXPR),
        }
    }

    pub const fn default_value(self) -> f64 {
        match self {
            Self::PitchBend => DEFAULT_PITCH_BEND_SEMITONES,
            Self::Slide => DEFAULT_SLIDE_VALUE,
            Self::Pressure => DEFAULT_PRESSURE_VALUE,
        }
    }

    pub fn normalize(self, value: f64) -> f64 {
        let (min, max) = self.value_bounds();
        ((value - min) / (max - min)).clamp(0.0, 1.0)
    }

    pub fn denormalize(self, norm: f64) -> f64 {
        let (min, max) = self.value_bounds();
        min + norm.clamp(0.0, 1.0) * (max - min)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(tag = "mode", rename_all = "snake_case")]
pub enum ExpressionCurveMode {
    #[default]
    Linear,
    Exponential {
        curvature: f64,
    },
    SCurve,
    Step,
}

impl ExpressionCurveMode {
    pub fn validate(self) -> Result<(), MpeExpressionError> {
        if let Self::Exponential { curvature } = self {
            if !curvature.is_finite() {
                return Err(MpeExpressionError::NonFiniteValue {
                    field: "curvature",
                    value: curvature,
                });
            }
            if !(MIN_EXPONENTIAL_CURVATURE..=MAX_EXPONENTIAL_CURVATURE).contains(&curvature) {
                return Err(MpeExpressionError::OutOfRange {
                    field: "curvature",
                    value: curvature,
                    min: MIN_EXPONENTIAL_CURVATURE,
                    max: MAX_EXPONENTIAL_CURVATURE,
                });
            }
        }
        Ok(())
    }

    pub fn shape_progress(self, t: f64) -> f64 {
        let u = t.clamp(0.0, 1.0);
        match self {
            Self::Linear => u,
            Self::Exponential { curvature } => {
                if curvature.abs() < 1e-6 {
                    u
                } else {
                    let k = curvature.clamp(MIN_EXPONENTIAL_CURVATURE, MAX_EXPONENTIAL_CURVATURE);
                    ((k * u).exp() - 1.0) / (k.exp() - 1.0)
                }
            }
            Self::SCurve => u * u * (3.0 - 2.0 * u),
            Self::Step => {
                if u >= 1.0 {
                    1.0
                } else {
                    0.0
                }
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ExpressionKeyframe {
    pub time_norm: f64,
    pub value: f64,
    #[serde(default)]
    pub curve: ExpressionCurveMode,
}

impl ExpressionKeyframe {
    pub fn new(
        kind: ExpressionLaneKind,
        time_norm: f64,
        value: f64,
        curve: ExpressionCurveMode,
    ) -> Result<Self, MpeExpressionError> {
        let kf = Self {
            time_norm,
            value,
            curve,
        };
        kf.validate(kind)?;
        Ok(kf)
    }

    pub fn validate(&self, kind: ExpressionLaneKind) -> Result<(), MpeExpressionError> {
        if !self.time_norm.is_finite() {
            return Err(MpeExpressionError::NonFiniteValue {
                field: "time_norm",
                value: self.time_norm,
            });
        }
        if !(0.0..=1.0).contains(&self.time_norm) {
            return Err(MpeExpressionError::OutOfRange {
                field: "time_norm",
                value: self.time_norm,
                min: 0.0,
                max: 1.0,
            });
        }
        if !self.value.is_finite() {
            return Err(MpeExpressionError::NonFiniteValue {
                field: "value",
                value: self.value,
            });
        }
        let (min, max) = kind.value_bounds();
        if !(min..=max).contains(&self.value) {
            return Err(MpeExpressionError::OutOfRange {
                field: "value",
                value: self.value,
                min,
                max,
            });
        }
        self.curve.validate()
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ExpressionLane {
    pub kind: ExpressionLaneKind,
    pub keyframes: Vec<ExpressionKeyframe>,
}

impl ExpressionLane {
    pub fn new(kind: ExpressionLaneKind) -> Self {
        Self {
            kind,
            keyframes: Vec::new(),
        }
    }

    pub fn with_keyframes(
        kind: ExpressionLaneKind,
        keyframes: Vec<ExpressionKeyframe>,
    ) -> Result<Self, MpeExpressionError> {
        let lane = Self { kind, keyframes };
        lane.validate()?;
        Ok(lane)
    }

    pub fn validate(&self) -> Result<(), MpeExpressionError> {
        if self.keyframes.len() > MAX_KEYFRAMES_PER_LANE {
            return Err(MpeExpressionError::TooManyKeyframes {
                count: self.keyframes.len(),
                max: MAX_KEYFRAMES_PER_LANE,
            });
        }
        let mut prev_time: Option<f64> = None;
        for kf in &self.keyframes {
            kf.validate(self.kind)?;
            if let Some(prev) = prev_time
                && kf.time_norm < prev
            {
                return Err(MpeExpressionError::NonMonotonicTime {
                    prev,
                    next: kf.time_norm,
                });
            }
            prev_time = Some(kf.time_norm);
        }
        Ok(())
    }

    pub fn upsert_keyframe(
        &mut self,
        time_norm: f64,
        value: f64,
        curve: ExpressionCurveMode,
    ) -> Result<(), MpeExpressionError> {
        let kf = ExpressionKeyframe::new(self.kind, time_norm, value, curve)?;
        if let Some(existing) = self
            .keyframes
            .iter_mut()
            .find(|item| (item.time_norm - kf.time_norm).abs() <= KEYFRAME_TIME_EPSILON)
        {
            *existing = kf;
            return Ok(());
        }
        if self.keyframes.len() >= MAX_KEYFRAMES_PER_LANE {
            return Err(MpeExpressionError::TooManyKeyframes {
                count: self.keyframes.len() + 1,
                max: MAX_KEYFRAMES_PER_LANE,
            });
        }
        let pos = self
            .keyframes
            .partition_point(|item| item.time_norm < kf.time_norm);
        self.keyframes.insert(pos, kf);
        Ok(())
    }

    pub fn remove_keyframe_near(&mut self, time_norm: f64, tolerance: f64) -> bool {
        if !time_norm.is_finite() || !tolerance.is_finite() || tolerance < 0.0 {
            return false;
        }
        let best = self.keyframes.iter().enumerate().min_by(|(_, a), (_, b)| {
            let da = (a.time_norm - time_norm).abs();
            let db = (b.time_norm - time_norm).abs();
            da.total_cmp(&db)
        });
        if let Some((idx, kf)) = best
            && (kf.time_norm - time_norm).abs() <= tolerance
        {
            self.keyframes.remove(idx);
            return true;
        }
        false
    }

    pub fn evaluate(&self, time_norm: f64) -> f64 {
        if self.keyframes.is_empty() {
            return self.kind.default_value();
        }
        let t = time_norm.clamp(0.0, 1.0);
        if let Some(first) = self.keyframes.first()
            && t <= first.time_norm
        {
            return first.value;
        }
        if let Some(last) = self.keyframes.last()
            && t >= last.time_norm
        {
            return last.value;
        }
        let upper_idx = self.keyframes.partition_point(|kf| kf.time_norm < t);
        if upper_idx == 0 {
            return self.keyframes[0].value;
        }
        let a = &self.keyframes[upper_idx - 1];
        let b = &self.keyframes[upper_idx];
        let span = b.time_norm - a.time_norm;
        if span <= KEYFRAME_TIME_EPSILON {
            return b.value;
        }
        let local_t = ((t - a.time_norm) / span).clamp(0.0, 1.0);
        let shaped = a.curve.shape_progress(local_t);
        let (min, max) = self.kind.value_bounds();
        (a.value + (b.value - a.value) * shaped).clamp(min, max)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct EvaluatedNoteExpression {
    pub pitch_bend_semitones: f64,
    pub slide: f64,
    pub pressure: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NoteExpression {
    pub note_id: NoteId,
    pub pitch_bend: ExpressionLane,
    pub slide: ExpressionLane,
    pub pressure: ExpressionLane,
    pub release_velocity: u8,
    pub chance_percent: f64,
    pub velocity_range: u8,
}

impl NoteExpression {
    pub fn new(note_id: NoteId) -> Self {
        Self {
            note_id,
            pitch_bend: ExpressionLane::new(ExpressionLaneKind::PitchBend),
            slide: ExpressionLane::new(ExpressionLaneKind::Slide),
            pressure: ExpressionLane::new(ExpressionLaneKind::Pressure),
            release_velocity: DEFAULT_RELEASE_VELOCITY,
            chance_percent: DEFAULT_CHANCE_PERCENT,
            velocity_range: 0,
        }
    }

    pub fn lane(&self, kind: ExpressionLaneKind) -> &ExpressionLane {
        match kind {
            ExpressionLaneKind::PitchBend => &self.pitch_bend,
            ExpressionLaneKind::Slide => &self.slide,
            ExpressionLaneKind::Pressure => &self.pressure,
        }
    }

    pub fn lane_mut(&mut self, kind: ExpressionLaneKind) -> &mut ExpressionLane {
        match kind {
            ExpressionLaneKind::PitchBend => &mut self.pitch_bend,
            ExpressionLaneKind::Slide => &mut self.slide,
            ExpressionLaneKind::Pressure => &mut self.pressure,
        }
    }

    pub fn evaluate_at(&self, time_norm: f64) -> EvaluatedNoteExpression {
        EvaluatedNoteExpression {
            pitch_bend_semitones: self.pitch_bend.evaluate(time_norm),
            slide: self.slide.evaluate(time_norm),
            pressure: self.pressure.evaluate(time_norm),
        }
    }

    pub fn set_release_velocity(&mut self, value: u8) -> Result<(), MpeExpressionError> {
        if !(1..=127).contains(&value) {
            return Err(MpeExpressionError::OutOfRange {
                field: "release_velocity",
                value: f64::from(value),
                min: 1.0,
                max: 127.0,
            });
        }
        self.release_velocity = value;
        Ok(())
    }

    pub fn set_chance_percent(&mut self, value: f64) -> Result<(), MpeExpressionError> {
        if !value.is_finite() {
            return Err(MpeExpressionError::NonFiniteValue {
                field: "chance_percent",
                value,
            });
        }
        if !(0.0..=100.0).contains(&value) {
            return Err(MpeExpressionError::OutOfRange {
                field: "chance_percent",
                value,
                min: 0.0,
                max: 100.0,
            });
        }
        self.chance_percent = value;
        Ok(())
    }

    pub fn set_velocity_range(&mut self, value: u8) -> Result<(), MpeExpressionError> {
        if value > MAX_VELOCITY_RANDOM_RANGE {
            return Err(MpeExpressionError::OutOfRange {
                field: "velocity_range",
                value: f64::from(value),
                min: 0.0,
                max: f64::from(MAX_VELOCITY_RANDOM_RANGE),
            });
        }
        self.velocity_range = value;
        Ok(())
    }

    pub fn validate(&self) -> Result<(), MpeExpressionError> {
        if self.pitch_bend.kind != ExpressionLaneKind::PitchBend {
            return Err(MpeExpressionError::InvalidZoneConfiguration {
                reason: "pitch_bend lane kind mismatch".to_owned(),
            });
        }
        if self.slide.kind != ExpressionLaneKind::Slide {
            return Err(MpeExpressionError::InvalidZoneConfiguration {
                reason: "slide lane kind mismatch".to_owned(),
            });
        }
        if self.pressure.kind != ExpressionLaneKind::Pressure {
            return Err(MpeExpressionError::InvalidZoneConfiguration {
                reason: "pressure lane kind mismatch".to_owned(),
            });
        }
        self.pitch_bend.validate()?;
        self.slide.validate()?;
        self.pressure.validate()?;
        if !(1..=127).contains(&self.release_velocity) {
            return Err(MpeExpressionError::OutOfRange {
                field: "release_velocity",
                value: f64::from(self.release_velocity),
                min: 1.0,
                max: 127.0,
            });
        }
        if !self.chance_percent.is_finite() {
            return Err(MpeExpressionError::NonFiniteValue {
                field: "chance_percent",
                value: self.chance_percent,
            });
        }
        if !(0.0..=100.0).contains(&self.chance_percent) {
            return Err(MpeExpressionError::OutOfRange {
                field: "chance_percent",
                value: self.chance_percent,
                min: 0.0,
                max: 100.0,
            });
        }
        if self.velocity_range > MAX_VELOCITY_RANDOM_RANGE {
            return Err(MpeExpressionError::OutOfRange {
                field: "velocity_range",
                value: f64::from(self.velocity_range),
                min: 0.0,
                max: f64::from(MAX_VELOCITY_RANDOM_RANGE),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClipMpeExpressionStore {
    pub schema_version: u32,
    pub zone_config: MpeZoneConfig,
    pub notes: BTreeMap<NoteId, NoteExpression>,
}

impl Default for ClipMpeExpressionStore {
    fn default() -> Self {
        Self::new(MpeZoneConfig::default())
    }
}

impl ClipMpeExpressionStore {
    pub fn new(zone_config: MpeZoneConfig) -> Self {
        Self {
            schema_version: MPE_EXPRESSION_SCHEMA_VERSION,
            zone_config,
            notes: BTreeMap::new(),
        }
    }

    pub fn entry_or_create(&mut self, note_id: NoteId) -> &mut NoteExpression {
        self.notes
            .entry(note_id)
            .or_insert_with(|| NoteExpression::new(note_id))
    }

    pub fn get(&self, note_id: NoteId) -> Option<&NoteExpression> {
        self.notes.get(&note_id)
    }

    pub fn evaluate_note(&self, note_id: NoteId, time_norm: f64) -> EvaluatedNoteExpression {
        self.notes.get(&note_id).map_or(
            EvaluatedNoteExpression {
                pitch_bend_semitones: DEFAULT_PITCH_BEND_SEMITONES,
                slide: DEFAULT_SLIDE_VALUE,
                pressure: DEFAULT_PRESSURE_VALUE,
            },
            |expr| expr.evaluate_at(time_norm),
        )
    }

    pub fn validate(&self) -> Result<(), MpeExpressionError> {
        self.zone_config.validate()?;
        for (id, expr) in &self.notes {
            if expr.note_id != *id {
                return Err(MpeExpressionError::NoteNotFound(*id));
            }
            expr.validate()?;
        }
        Ok(())
    }

    pub fn to_json(&self) -> Result<String, MpeExpressionError> {
        self.validate()?;
        serde_json::to_string(self).map_err(|err| MpeExpressionError::Json(err.to_string()))
    }

    pub fn from_json(json: &str) -> Result<Self, MpeExpressionError> {
        let store: Self =
            serde_json::from_str(json).map_err(|err| MpeExpressionError::Json(err.to_string()))?;
        store.validate()?;
        Ok(store)
    }

    pub fn load_from_clip(clip: &MidiClip) -> Result<Self, MpeExpressionError> {
        match clip.extra_fields.get(MPE_EXPRESSION_EXTENSION_KEY) {
            Some(value) => {
                let store: Self = serde_json::from_value(value.clone())
                    .map_err(|err| MpeExpressionError::Json(err.to_string()))?;
                store.validate()?;
                Ok(store)
            }
            None => Ok(Self::default()),
        }
    }

    pub fn store_into_clip(&self, clip: &mut MidiClip) -> Result<(), MpeExpressionError> {
        self.validate()?;
        let value =
            serde_json::to_value(self).map_err(|err| MpeExpressionError::Json(err.to_string()))?;
        clip.extra_fields
            .insert(MPE_EXPRESSION_EXTENSION_KEY.to_owned(), value);
        Ok(())
    }
}
