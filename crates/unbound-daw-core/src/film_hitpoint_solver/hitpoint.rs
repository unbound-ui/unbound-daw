use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use super::error::FilmSolverError;

pub const ALLOWED_METER_DENOMINATORS: [u8; 6] = [1, 2, 4, 8, 16, 32];
pub const MAX_METER_NUMERATOR: u8 = 32;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HitPointImportance {
    Critical,
    Major,
    Minor,
}

impl HitPointImportance {
    pub const fn default_weight(self) -> f64 {
        match self {
            Self::Critical => 4.0,
            Self::Major => 2.0,
            Self::Minor => 1.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct MeterSignature {
    pub numerator: u8,
    pub denominator: u8,
}

impl MeterSignature {
    pub fn new(numerator: u8, denominator: u8) -> Result<Self, FilmSolverError> {
        if numerator == 0
            || numerator > MAX_METER_NUMERATOR
            || !ALLOWED_METER_DENOMINATORS.contains(&denominator)
        {
            return Err(FilmSolverError::InvalidTimeSignature {
                numerator,
                denominator,
            });
        }
        Ok(Self {
            numerator,
            denominator,
        })
    }

    pub fn validate(self) -> Result<(), FilmSolverError> {
        Self::new(self.numerator, self.denominator).map(|_| ())
    }

    pub fn beat_unit_quarters(self) -> f64 {
        4.0 / f64::from(self.denominator)
    }

    pub fn bar_quarters(self) -> f64 {
        f64::from(self.numerator) * self.beat_unit_quarters()
    }

    pub fn display_label(self) -> String {
        format!("{}/{}", self.numerator, self.denominator)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HitPointMarker {
    pub id: String,
    pub title: String,
    pub time_seconds: f64,
    pub frame_index: u64,
    pub importance: HitPointImportance,
    pub weight_override: Option<f64>,
    pub force_downbeat: bool,
    pub locked: bool,
    pub notes: String,
}

impl HitPointMarker {
    pub fn from_seconds(
        id: impl Into<String>,
        title: impl Into<String>,
        time_seconds: f64,
        frame_rate: f64,
        importance: HitPointImportance,
        force_downbeat: bool,
        notes: impl Into<String>,
    ) -> Result<Self, FilmSolverError> {
        if !frame_rate.is_finite() || frame_rate <= 0.0 {
            return Err(FilmSolverError::InvalidFrameRate(frame_rate));
        }
        let id = id.into();
        if !time_seconds.is_finite() || time_seconds < 0.0 {
            return Err(FilmSolverError::InvalidHitPointTime { id, time_seconds });
        }
        let frame_index = (time_seconds * frame_rate).round().max(0.0) as u64;
        let marker = Self {
            id,
            title: title.into(),
            time_seconds,
            frame_index,
            importance,
            weight_override: None,
            force_downbeat,
            locked: true,
            notes: notes.into(),
        };
        marker.validate()?;
        Ok(marker)
    }

    pub fn from_frame(
        id: impl Into<String>,
        title: impl Into<String>,
        frame_index: u64,
        frame_rate: f64,
        importance: HitPointImportance,
        force_downbeat: bool,
        notes: impl Into<String>,
    ) -> Result<Self, FilmSolverError> {
        if !frame_rate.is_finite() || frame_rate <= 0.0 {
            return Err(FilmSolverError::InvalidFrameRate(frame_rate));
        }
        let time_seconds = (frame_index as f64) / frame_rate;
        let marker = Self {
            id: id.into(),
            title: title.into(),
            time_seconds,
            frame_index,
            importance,
            weight_override: None,
            force_downbeat,
            locked: true,
            notes: notes.into(),
        };
        marker.validate()?;
        Ok(marker)
    }

    pub fn effective_weight(&self) -> f64 {
        match self.weight_override {
            Some(weight) => weight,
            None => self.importance.default_weight(),
        }
    }

    pub fn validate(&self) -> Result<(), FilmSolverError> {
        if self.id.trim().is_empty() {
            return Err(FilmSolverError::EmptyHitPointId);
        }
        if !self.time_seconds.is_finite() || self.time_seconds < 0.0 {
            return Err(FilmSolverError::InvalidHitPointTime {
                id: self.id.clone(),
                time_seconds: self.time_seconds,
            });
        }
        if let Some(weight) = self.weight_override
            && (!weight.is_finite() || weight <= 0.0)
        {
            return Err(FilmSolverError::InvalidWeight {
                field: "weight_override",
                value: weight,
            });
        }
        Ok(())
    }
}

pub fn validate_and_sort_hitpoints(
    markers: &[HitPointMarker],
) -> Result<Vec<HitPointMarker>, FilmSolverError> {
    if markers.is_empty() {
        return Err(FilmSolverError::EmptyHitPointSet);
    }
    let mut seen_ids = BTreeSet::new();
    let mut sorted = Vec::with_capacity(markers.len());
    for marker in markers {
        marker.validate()?;
        if !seen_ids.insert(marker.id.clone()) {
            return Err(FilmSolverError::DuplicateHitPointId(marker.id.clone()));
        }
        sorted.push(marker.clone());
    }
    sorted.sort_by(|a, b| {
        a.time_seconds
            .total_cmp(&b.time_seconds)
            .then_with(|| a.frame_index.cmp(&b.frame_index))
            .then_with(|| a.id.cmp(&b.id))
    });
    Ok(sorted)
}
