use serde::{Deserialize, Serialize};

use super::{GranMorphModelError, sanitize_finite_in_range, validate_finite_in_range};

pub const FORMANT_SHIFT_MIN_SEMITONES: f64 = -24.0;
pub const FORMANT_SHIFT_MAX_SEMITONES: f64 = 24.0;
pub const FORMANT_SCALE_MIN: f64 = 0.25;
pub const FORMANT_SCALE_MAX: f64 = 4.0;
pub const FORMANT_PRESERVE_MIN: f64 = 0.0;
pub const FORMANT_PRESERVE_MAX: f64 = 1.0;

const DEFAULT_FORMANT_SHIFT_SEMITONES: f64 = 0.0;
const DEFAULT_FORMANT_SCALE: f64 = 1.0;
const DEFAULT_FORMANT_PRESERVE_STRENGTH: f64 = 0.8;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FormantParams {
    pub enabled: bool,
    pub shift_semitones: f64,
    pub scale: f64,
    pub preserve_strength: f64,
}

impl Default for FormantParams {
    fn default() -> Self {
        Self {
            enabled: true,
            shift_semitones: DEFAULT_FORMANT_SHIFT_SEMITONES,
            scale: DEFAULT_FORMANT_SCALE,
            preserve_strength: DEFAULT_FORMANT_PRESERVE_STRENGTH,
        }
    }
}

impl FormantParams {
    pub fn sanitized(&self) -> Self {
        Self {
            enabled: self.enabled,
            shift_semitones: sanitize_finite_in_range(
                self.shift_semitones,
                DEFAULT_FORMANT_SHIFT_SEMITONES,
                FORMANT_SHIFT_MIN_SEMITONES,
                FORMANT_SHIFT_MAX_SEMITONES,
            ),
            scale: sanitize_finite_in_range(
                self.scale,
                DEFAULT_FORMANT_SCALE,
                FORMANT_SCALE_MIN,
                FORMANT_SCALE_MAX,
            ),
            preserve_strength: sanitize_finite_in_range(
                self.preserve_strength,
                DEFAULT_FORMANT_PRESERVE_STRENGTH,
                FORMANT_PRESERVE_MIN,
                FORMANT_PRESERVE_MAX,
            ),
        }
    }

    pub fn validate(&self) -> Result<(), GranMorphModelError> {
        validate_finite_in_range(
            "formant.shift_semitones",
            self.shift_semitones,
            FORMANT_SHIFT_MIN_SEMITONES,
            FORMANT_SHIFT_MAX_SEMITONES,
        )?;
        validate_finite_in_range(
            "formant.scale",
            self.scale,
            FORMANT_SCALE_MIN,
            FORMANT_SCALE_MAX,
        )?;
        validate_finite_in_range(
            "formant.preserve_strength",
            self.preserve_strength,
            FORMANT_PRESERVE_MIN,
            FORMANT_PRESERVE_MAX,
        )?;
        Ok(())
    }
}
