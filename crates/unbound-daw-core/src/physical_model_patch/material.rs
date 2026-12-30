use serde::{Deserialize, Serialize};

use super::topology::PhysicalModelError;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum PhysicalMaterialPreset {
    Steel,
    Wood,
    Glass,
    Nylon,
    Sheepskin,
}

impl PhysicalMaterialPreset {
    pub const fn all() -> [Self; 5] {
        [
            Self::Steel,
            Self::Wood,
            Self::Glass,
            Self::Nylon,
            Self::Sheepskin,
        ]
    }

    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Steel => "精钢",
            Self::Wood => "木材",
            Self::Glass => "玻璃",
            Self::Nylon => "尼龙",
            Self::Sheepskin => "羊皮",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct MaterialMorphCoords {
    pub stiffness_x: f32,
    pub damping_y: f32,
    pub inharmonicity: f32,
    pub density: f32,
}

impl Default for MaterialMorphCoords {
    fn default() -> Self {
        Self::from_preset(PhysicalMaterialPreset::Wood)
    }
}

impl MaterialMorphCoords {
    pub fn from_preset(preset: PhysicalMaterialPreset) -> Self {
        match preset {
            PhysicalMaterialPreset::Steel => Self {
                stiffness_x: 0.95,
                damping_y: 0.22,
                inharmonicity: 0.65,
                density: 0.95,
            },
            PhysicalMaterialPreset::Wood => Self {
                stiffness_x: 0.50,
                damping_y: 0.55,
                inharmonicity: 0.20,
                density: 0.45,
            },
            PhysicalMaterialPreset::Glass => Self {
                stiffness_x: 0.88,
                damping_y: 0.10,
                inharmonicity: 0.52,
                density: 0.68,
            },
            PhysicalMaterialPreset::Nylon => Self {
                stiffness_x: 0.15,
                damping_y: 0.35,
                inharmonicity: 0.08,
                density: 0.22,
            },
            PhysicalMaterialPreset::Sheepskin => Self {
                stiffness_x: 0.12,
                damping_y: 0.88,
                inharmonicity: 0.42,
                density: 0.28,
            },
        }
    }

    pub fn interpolate_2d(stiffness_x: f32, damping_y: f32) -> Self {
        let x = sanitize_f32(stiffness_x, 0.0, 1.0, 0.5);
        let y = sanitize_f32(damping_y, 0.0, 1.0, 0.5);
        let inharmonicity = sanitize_f32(bilinear(x, y, 0.06, 0.62, 0.40, 0.48), 0.0, 1.0, 0.25);
        let density = sanitize_f32(bilinear(x, y, 0.20, 0.85, 0.26, 0.88), 0.0, 1.0, 0.50);
        Self {
            stiffness_x: x,
            damping_y: y,
            inharmonicity,
            density,
        }
    }

    pub fn sanitized(&self) -> Self {
        Self {
            stiffness_x: sanitize_f32(self.stiffness_x, 0.0, 1.0, 0.5),
            damping_y: sanitize_f32(self.damping_y, 0.0, 1.0, 0.5),
            inharmonicity: sanitize_f32(self.inharmonicity, 0.0, 1.0, 0.2),
            density: sanitize_f32(self.density, 0.0, 1.0, 0.45),
        }
    }

    pub fn validate(&self) -> Result<(), PhysicalModelError> {
        validate_f32_range("material.stiffness_x", self.stiffness_x, 0.0, 1.0)?;
        validate_f32_range("material.damping_y", self.damping_y, 0.0, 1.0)?;
        validate_f32_range("material.inharmonicity", self.inharmonicity, 0.0, 1.0)?;
        validate_f32_range("material.density", self.density, 0.0, 1.0)?;
        Ok(())
    }
}

fn bilinear(x: f32, y: f32, v00: f32, v10: f32, v01: f32, v11: f32) -> f32 {
    let top = v00 + (v10 - v00) * x;
    let bottom = v01 + (v11 - v01) * x;
    top + (bottom - top) * y
}

pub(crate) fn sanitize_f32(value: f32, min: f32, max: f32, default: f32) -> f32 {
    if value.is_nan() {
        default
    } else if value == f32::INFINITY {
        max
    } else if value == f32::NEG_INFINITY {
        min
    } else {
        let clamped = value.clamp(min, max);
        if clamped == 0.0 { 0.0 } else { clamped }
    }
}

pub(crate) fn validate_f32_range(
    field: &'static str,
    value: f32,
    min: f32,
    max: f32,
) -> Result<(), PhysicalModelError> {
    if !value.is_finite() {
        return Err(PhysicalModelError::NonFiniteValue { field });
    }
    if value < min || value > max {
        return Err(PhysicalModelError::OutOfRangeF32 {
            field,
            value,
            min,
            max,
        });
    }
    Ok(())
}

pub(crate) fn validate_u8_range(
    field: &'static str,
    value: u8,
    min: u8,
    max: u8,
) -> Result<(), PhysicalModelError> {
    if value < min || value > max {
        return Err(PhysicalModelError::OutOfRangeU8 {
            field,
            value,
            min,
            max,
        });
    }
    Ok(())
}
