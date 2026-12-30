use std::fmt;

use serde::{Deserialize, Serialize};

pub const MIN_SCALE_FACTOR: f32 = 0.5;
pub const MAX_SCALE_FACTOR: f32 = 8.0;
pub const DEFAULT_SCALE_FACTOR: f32 = 1.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HiDpiPreset {
    Scale100,
    Scale125,
    Scale150,
    Scale200,
    Scale300,
}

impl HiDpiPreset {
    pub const ALL: [Self; 5] = [
        Self::Scale100,
        Self::Scale125,
        Self::Scale150,
        Self::Scale200,
        Self::Scale300,
    ];

    #[must_use]
    pub const fn scale_factor(self) -> f32 {
        match self {
            Self::Scale100 => 1.0,
            Self::Scale125 => 1.25,
            Self::Scale150 => 1.5,
            Self::Scale200 => 2.0,
            Self::Scale300 => 3.0,
        }
    }

    #[must_use]
    pub const fn scale_percent(self) -> u16 {
        match self {
            Self::Scale100 => 100,
            Self::Scale125 => 125,
            Self::Scale150 => 150,
            Self::Scale200 => 200,
            Self::Scale300 => 300,
        }
    }

    #[must_use]
    pub const fn scale_milli(self) -> u32 {
        match self {
            Self::Scale100 => 1000,
            Self::Scale125 => 1250,
            Self::Scale150 => 1500,
            Self::Scale200 => 2000,
            Self::Scale300 => 3000,
        }
    }

    #[must_use]
    pub const fn from_scale_milli(scale_milli: u32) -> Option<Self> {
        match scale_milli {
            1000 => Some(Self::Scale100),
            1250 => Some(Self::Scale125),
            1500 => Some(Self::Scale150),
            2000 => Some(Self::Scale200),
            3000 => Some(Self::Scale300),
            _ => None,
        }
    }

    #[must_use]
    pub const fn is_fractional(self) -> bool {
        matches!(self, Self::Scale125 | Self::Scale150)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HiDpiScaleError {
    NonFiniteScale,
    NonPositiveScale,
    OutOfRangeScale,
}

impl fmt::Display for HiDpiScaleError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NonFiniteScale => f.write_str("缩放倍率必须为有限数值"),
            Self::NonPositiveScale => f.write_str("缩放倍率必须大于零"),
            Self::OutOfRangeScale => f.write_str("缩放倍率超出允许范围"),
        }
    }
}

impl std::error::Error for HiDpiScaleError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HiDpiScaleContext {
    scale: f32,
    inv_scale: f32,
    scale_milli: u32,
    preset: Option<HiDpiPreset>,
}

impl Default for HiDpiScaleContext {
    fn default() -> Self {
        Self::from_preset(HiDpiPreset::Scale100)
    }
}

impl HiDpiScaleContext {
    pub fn try_new(scale: f32) -> Result<Self, HiDpiScaleError> {
        if !scale.is_finite() {
            return Err(HiDpiScaleError::NonFiniteScale);
        }
        if scale <= 0.0 {
            return Err(HiDpiScaleError::NonPositiveScale);
        }
        if !(MIN_SCALE_FACTOR..=MAX_SCALE_FACTOR).contains(&scale) {
            return Err(HiDpiScaleError::OutOfRangeScale);
        }
        let scale_f64 = f64::from(scale);
        let scale_milli = (scale_f64 * 1000.0).round() as u32;
        let inv_scale = (1.0 / scale_f64) as f32;
        let preset = HiDpiPreset::from_scale_milli(scale_milli);
        Ok(Self {
            scale,
            inv_scale,
            scale_milli,
            preset,
        })
    }

    #[must_use]
    pub const fn from_preset(preset: HiDpiPreset) -> Self {
        let scale = preset.scale_factor();
        let inv_scale = 1.0 / scale;
        Self {
            scale,
            inv_scale,
            scale_milli: preset.scale_milli(),
            preset: Some(preset),
        }
    }

    #[must_use]
    pub fn from_raw_sanitized(scale: f32) -> Self {
        if !scale.is_finite() || scale <= 0.0 {
            return Self::from_preset(HiDpiPreset::Scale100);
        }
        let clamped = scale.clamp(MIN_SCALE_FACTOR, MAX_SCALE_FACTOR);
        Self::try_new(clamped).unwrap_or_else(|_| Self::from_preset(HiDpiPreset::Scale100))
    }

    #[must_use]
    pub const fn scale_factor(self) -> f32 {
        self.scale
    }

    #[must_use]
    pub const fn physical_pixel_size(self) -> f32 {
        self.inv_scale
    }

    #[must_use]
    pub const fn scale_milli(self) -> u32 {
        self.scale_milli
    }

    #[must_use]
    pub const fn scale_percent(self) -> u16 {
        (self.scale_milli / 10) as u16
    }

    #[must_use]
    pub const fn preset(self) -> Option<HiDpiPreset> {
        self.preset
    }

    #[must_use]
    pub fn is_fractional(self) -> bool {
        let rounded = self.scale.round();
        (self.scale - rounded).abs() > 1e-4
    }

    #[must_use]
    pub fn to_physical(self, logical: f32) -> f32 {
        if !logical.is_finite() {
            return 0.0;
        }
        (f64::from(logical) * f64::from(self.scale)) as f32
    }

    #[must_use]
    pub fn to_physical_f64(self, logical: f32) -> f64 {
        if !logical.is_finite() {
            return 0.0;
        }
        f64::from(logical) * f64::from(self.scale)
    }

    #[must_use]
    pub fn to_logical(self, physical: f32) -> f32 {
        if !physical.is_finite() {
            return 0.0;
        }
        (f64::from(physical) / f64::from(self.scale)) as f32
    }

    #[must_use]
    pub fn logical_from_physical_f64(self, physical: f64) -> f32 {
        if !physical.is_finite() {
            return 0.0;
        }
        (physical / f64::from(self.scale)) as f32
    }

    #[must_use]
    pub const fn quantized_key(self) -> u32 {
        self.scale_milli
    }
}
