use std::collections::BTreeMap;
use std::fmt;

use serde::{Deserialize, Deserializer, Serialize};
use thiserror::Error;

use crate::id::{ClipId, TrackId};
use crate::patch::NonEmptyString;
use crate::timebase::PPQ;

pub const GROOVE_POOL_EXTENSION_KEY: &str = "groove_pool_v1";
pub const MIN_GROOVE_STEPS: usize = 1;
pub const MAX_GROOVE_STEPS: usize = 64;
pub const MAX_TIMING_OFFSET_TICKS: i64 = (PPQ / 2) as i64;
pub const MIN_VELOCITY_SCALE: f64 = 0.0;
pub const MAX_VELOCITY_SCALE: f64 = 2.0;
pub const MIN_DURATION_SCALE: f64 = 0.05;
pub const MAX_DURATION_SCALE: f64 = 4.0;
pub const MAX_HUMANIZE_TIMING_TICKS: u16 = 120;
pub const MAX_HUMANIZE_VELOCITY: u8 = 40;
pub const MAX_GROOVE_ID_LEN: usize = 64;
pub const MAX_GROOVE_NAME_LEN: usize = 96;

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum GroovePoolError {
    #[error("invalid groove id '{id}': {reason}")]
    InvalidGrooveId { id: String, reason: String },
    #[error("invalid groove name '{name}': length must be 1..={MAX_GROOVE_NAME_LEN}")]
    InvalidGrooveName { name: String },
    #[error(
        "invalid groove step count {count}: must be in {MIN_GROOVE_STEPS}..={MAX_GROOVE_STEPS}"
    )]
    InvalidStepCount { count: usize },
    #[error("invalid groove point at step {step}: {field} ({value}) is out of range")]
    InvalidGroovePoint {
        step: usize,
        field: &'static str,
        value: String,
    },
    #[error("invalid groove binding parameter '{field}': {value}")]
    InvalidBindingParam { field: &'static str, value: String },
    #[error("groove template '{0}' not found in pool")]
    TemplateNotFound(String),
    #[error("groove template '{groove_id}' is still bound by clip {}", clip_id.get())]
    TemplateInUse { groove_id: String, clip_id: ClipId },
    #[error("track {} not found", .0.get())]
    TrackNotFound(TrackId),
    #[error("midi clip {} not found on track {}", clip_id.get(), track_id.get())]
    ClipNotFound { track_id: TrackId, clip_id: ClipId },
    #[error("clip {} does not exist in project", .0.get())]
    OrphanBindingClip(ClipId),
    #[error("track {} is frozen and cannot be modified", .0.get())]
    TrackFrozen(TrackId),
    #[error("invalid groove pool extension payload: {reason}")]
    InvalidExtensionPayload { reason: String },
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(transparent)]
pub struct GrooveId(String);

impl GrooveId {
    pub fn new(raw: impl Into<String>) -> Result<Self, GroovePoolError> {
        let value = raw.into();
        if value.is_empty() || value.len() > MAX_GROOVE_ID_LEN {
            return Err(GroovePoolError::InvalidGrooveId {
                id: value,
                reason: format!("length must be 1..={MAX_GROOVE_ID_LEN}"),
            });
        }
        if !value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.'))
        {
            return Err(GroovePoolError::InvalidGrooveId {
                id: value,
                reason: "only ASCII alphanumeric, '_', '-', '.' are allowed".to_string(),
            });
        }
        Ok(Self(value))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for GrooveId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl<'de> Deserialize<'de> for GrooveId {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let raw = String::deserialize(deserializer)?;
        Self::new(raw).map_err(serde::de::Error::custom)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GrooveGrid {
    Eighth,
    Sixteenth,
    SixteenthTriplet,
    ThirtySecond,
}

impl GrooveGrid {
    pub const fn step_ticks(self) -> u64 {
        match self {
            Self::Eighth => PPQ / 2,
            Self::Sixteenth => PPQ / 4,
            Self::SixteenthTriplet => PPQ / 6,
            Self::ThirtySecond => PPQ / 8,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GrooveSourceKind {
    Factory,
    ExtractedMidi,
    ExtractedAudio,
    Custom,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct GroovePoint {
    pub timing_offset_ticks: i64,
    pub velocity_scale: f64,
    pub duration_scale: f64,
}

impl GroovePoint {
    pub const fn neutral() -> Self {
        Self {
            timing_offset_ticks: 0,
            velocity_scale: 1.0,
            duration_scale: 1.0,
        }
    }

    pub const fn new(timing_offset_ticks: i64, velocity_scale: f64, duration_scale: f64) -> Self {
        Self {
            timing_offset_ticks,
            velocity_scale,
            duration_scale,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GrooveTemplate {
    pub id: GrooveId,
    pub name: NonEmptyString,
    pub grid: GrooveGrid,
    pub source: GrooveSourceKind,
    pub points: Vec<GroovePoint>,
}

impl GrooveTemplate {
    pub fn step_count(&self) -> usize {
        self.points.len()
    }

    pub fn loop_length_ticks(&self) -> u64 {
        self.grid
            .step_ticks()
            .saturating_mul(self.points.len() as u64)
    }

    pub fn point_at_step(&self, step: usize) -> Option<GroovePoint> {
        if self.points.is_empty() {
            return None;
        }
        Some(self.points[step % self.points.len()])
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GrooveBinding {
    pub groove_id: GrooveId,
    pub quantize_amount: f64,
    pub timing_amount: f64,
    pub velocity_amount: f64,
    pub humanize_timing_ticks: u16,
    pub humanize_velocity: u8,
    pub seed: u64,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct GroovePoolState {
    #[serde(default)]
    pub templates: BTreeMap<GrooveId, GrooveTemplate>,
    #[serde(default)]
    pub bindings: BTreeMap<ClipId, GrooveBinding>,
}

impl GroovePoolState {
    pub fn is_empty(&self) -> bool {
        self.templates.is_empty() && self.bindings.is_empty()
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum GroovePoolCommand {
    LoadFactoryPresets,
    UpsertTemplate {
        template: GrooveTemplate,
    },
    RemoveTemplate {
        groove_id: GrooveId,
    },
    BindClip {
        track_id: TrackId,
        clip_id: ClipId,
        binding: GrooveBinding,
    },
    UnbindClip {
        track_id: TrackId,
        clip_id: ClipId,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct GroovePoolUndoRecord {
    pub before_state: GroovePoolState,
    pub after_state: GroovePoolState,
}
