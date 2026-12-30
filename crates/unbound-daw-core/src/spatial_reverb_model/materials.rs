use serde::{Deserialize, Serialize};

use super::error::SpatialReverbModelError;

pub const ABSORPTION_BAND_FREQS_HZ: [f64; 4] = [250.0, 1000.0, 4000.0, 8000.0];
pub const MIN_ABSORPTION_COEFF: f64 = 0.02;
pub const MAX_ABSORPTION_COEFF: f64 = 0.98;
pub const MIN_SCATTERING_COEFF: f64 = 0.05;
pub const MAX_SCATTERING_COEFF: f64 = 0.95;
pub const WALL_FACE_COUNT: usize = 6;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum WallFace {
    Front,
    Back,
    Left,
    Right,
    Ceiling,
    Floor,
}

impl WallFace {
    pub const ALL: [Self; WALL_FACE_COUNT] = [
        Self::Front,
        Self::Back,
        Self::Left,
        Self::Right,
        Self::Ceiling,
        Self::Floor,
    ];

    pub const fn index(self) -> usize {
        match self {
            Self::Front => 0,
            Self::Back => 1,
            Self::Left => 2,
            Self::Right => 3,
            Self::Ceiling => 4,
            Self::Floor => 5,
        }
    }

    pub const fn from_index(index: usize) -> Option<Self> {
        match index {
            0 => Some(Self::Front),
            1 => Some(Self::Back),
            2 => Some(Self::Left),
            3 => Some(Self::Right),
            4 => Some(Self::Ceiling),
            5 => Some(Self::Floor),
            _ => None,
        }
    }

    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Front => "前墙",
            Self::Back => "后墙",
            Self::Left => "左墙",
            Self::Right => "右墙",
            Self::Ceiling => "天花板",
            Self::Floor => "地面",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum WallMaterialPreset {
    AcousticFoam,
    HeavyVelvet,
    WoodPaneling,
    PlasterWall,
    PaintedConcrete,
    GlassWindow,
    MarbleStone,
    CarpetFloor,
}

impl WallMaterialPreset {
    pub const ALL: [Self; 8] = [
        Self::AcousticFoam,
        Self::HeavyVelvet,
        Self::WoodPaneling,
        Self::PlasterWall,
        Self::PaintedConcrete,
        Self::GlassWindow,
        Self::MarbleStone,
        Self::CarpetFloor,
    ];

    pub const fn code(self) -> u8 {
        match self {
            Self::AcousticFoam => 0,
            Self::HeavyVelvet => 1,
            Self::WoodPaneling => 2,
            Self::PlasterWall => 3,
            Self::PaintedConcrete => 4,
            Self::GlassWindow => 5,
            Self::MarbleStone => 6,
            Self::CarpetFloor => 7,
        }
    }

    pub const fn default_absorption_bands(self) -> [f64; 4] {
        match self {
            Self::AcousticFoam => [0.45, 0.85, 0.94, 0.96],
            Self::HeavyVelvet => [0.35, 0.72, 0.82, 0.86],
            Self::WoodPaneling => [0.22, 0.14, 0.11, 0.10],
            Self::PlasterWall => [0.06, 0.05, 0.06, 0.08],
            Self::PaintedConcrete => [0.03, 0.04, 0.05, 0.06],
            Self::GlassWindow => [0.24, 0.12, 0.06, 0.04],
            Self::MarbleStone => [0.02, 0.02, 0.03, 0.04],
            Self::CarpetFloor => [0.12, 0.34, 0.62, 0.74],
        }
    }

    pub const fn default_scattering(self) -> f64 {
        match self {
            Self::AcousticFoam => 0.55,
            Self::HeavyVelvet => 0.65,
            Self::WoodPaneling => 0.45,
            Self::PlasterWall => 0.25,
            Self::PaintedConcrete => 0.20,
            Self::GlassWindow => 0.10,
            Self::MarbleStone => 0.12,
            Self::CarpetFloor => 0.50,
        }
    }

    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::AcousticFoam => "吸音海绵",
            Self::HeavyVelvet => "厚重天鹅绒帘",
            Self::WoodPaneling => "声学木饰板",
            Self::PlasterWall => "石膏抹灰墙",
            Self::PaintedConcrete => "涂装混凝土",
            Self::GlassWindow => "玻璃幕窗",
            Self::MarbleStone => "大理石岩面",
            Self::CarpetFloor => "吸音地毯",
        }
    }

    pub const fn to_spec(self) -> WallMaterialSpec {
        WallMaterialSpec::from_preset(self)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct WallMaterialSpec {
    pub preset: WallMaterialPreset,
    pub absorption_bands: [f64; 4],
    pub scattering: f64,
}

impl WallMaterialSpec {
    pub const fn from_preset(preset: WallMaterialPreset) -> Self {
        Self {
            preset,
            absorption_bands: preset.default_absorption_bands(),
            scattering: preset.default_scattering(),
        }
    }

    pub fn mean_absorption(&self) -> f64 {
        (self.absorption_bands[0]
            + self.absorption_bands[1]
            + self.absorption_bands[2]
            + self.absorption_bands[3])
            * 0.25
    }

    pub fn validate_strict(&self) -> Result<(), SpatialReverbModelError> {
        for coeff in self.absorption_bands {
            if !coeff.is_finite() {
                return Err(SpatialReverbModelError::NonFiniteValue {
                    field: "wall_material.absorption_bands",
                });
            }
            if !(MIN_ABSORPTION_COEFF..=MAX_ABSORPTION_COEFF).contains(&coeff) {
                return Err(SpatialReverbModelError::OutOfRange {
                    field: "wall_material.absorption_bands",
                    value: coeff,
                    min: MIN_ABSORPTION_COEFF,
                    max: MAX_ABSORPTION_COEFF,
                });
            }
        }
        if !self.scattering.is_finite() {
            return Err(SpatialReverbModelError::NonFiniteValue {
                field: "wall_material.scattering",
            });
        }
        if !(MIN_SCATTERING_COEFF..=MAX_SCATTERING_COEFF).contains(&self.scattering) {
            return Err(SpatialReverbModelError::OutOfRange {
                field: "wall_material.scattering",
                value: self.scattering,
                min: MIN_SCATTERING_COEFF,
                max: MAX_SCATTERING_COEFF,
            });
        }
        Ok(())
    }

    pub fn validate_and_clamp(&mut self) -> Result<(), SpatialReverbModelError> {
        for coeff in &mut self.absorption_bands {
            if !coeff.is_finite() {
                return Err(SpatialReverbModelError::NonFiniteValue {
                    field: "wall_material.absorption_bands",
                });
            }
            *coeff = coeff.clamp(MIN_ABSORPTION_COEFF, MAX_ABSORPTION_COEFF);
        }
        if !self.scattering.is_finite() {
            return Err(SpatialReverbModelError::NonFiniteValue {
                field: "wall_material.scattering",
            });
        }
        self.scattering = self
            .scattering
            .clamp(MIN_SCATTERING_COEFF, MAX_SCATTERING_COEFF);
        Ok(())
    }
}
