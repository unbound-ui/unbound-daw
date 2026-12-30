use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::bundle::sha256_hex;

use super::material::{MaterialMorphCoords, sanitize_f32, validate_f32_range, validate_u8_range};

pub const PHYSICAL_MODELING_EXTRA_KEY: &str = "physical_modeling_v1";
pub const PHYSICAL_MODELING_SCHEMA_VERSION: u32 = 1;
pub const FACTORY_PRESET_COUNT: usize = 12;

pub const MIN_EXCITATION_POSITION: f32 = 0.05;
pub const MAX_EXCITATION_POSITION: f32 = 0.95;
pub const MIN_PICKUP_POSITION: f32 = 0.05;
pub const MAX_PICKUP_POSITION: f32 = 0.95;
pub const MIN_DECAY_SECONDS: f32 = 0.05;
pub const MAX_DECAY_SECONDS: f32 = 30.0;
pub const MIN_LOW_CUT_HZ: f32 = 20.0;
pub const MAX_LOW_CUT_HZ: f32 = 1000.0;
pub const MIN_RESONANCE_Q: f32 = 0.5;
pub const MAX_RESONANCE_Q: f32 = 20.0;
pub const MIN_MASTER_GAIN_DB: f32 = -60.0;
pub const MAX_MASTER_GAIN_DB: f32 = 12.0;
pub const MIN_POLYPHONY_LIMIT: u8 = 1;
pub const MAX_POLYPHONY_LIMIT: u8 = 16;
pub const MAX_PITCH_BEND_SEMITONES: u8 = 48;
pub const MIN_TUNING_CENTS: f32 = -100.0;
pub const MAX_TUNING_CENTS: f32 = 100.0;
pub const MIN_ACTIVE_MODES: u8 = 1;
pub const MAX_ACTIVE_MODES: u8 = 32;

#[derive(Debug, Clone, PartialEq, Error)]
pub enum PhysicalModelError {
    #[error("字段 {field} 不能为空")]
    EmptyField { field: &'static str },
    #[error("字段 {field} 包含非有限数值")]
    NonFiniteValue { field: &'static str },
    #[error("字段 {field} 数值 {value} 超出范围 [{min}, {max}]")]
    OutOfRangeF32 {
        field: &'static str,
        value: f32,
        min: f32,
        max: f32,
    },
    #[error("字段 {field} 数值 {value} 超出范围 [{min}, {max}]")]
    OutOfRangeU8 {
        field: &'static str,
        value: u8,
        min: u8,
        max: u8,
    },
    #[error("不支持的物理建模架构版本 {found}，期望 {expected}")]
    UnsupportedSchemaVersion { found: u32, expected: u32 },
    #[error("物理建模持久化数据解析失败: {detail}")]
    InvalidStatePayload { detail: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default, Serialize, Deserialize)]
pub enum ExciterKind {
    Mallet,
    #[default]
    Pluck,
    Bow,
    BlownReed,
}

impl ExciterKind {
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Mallet => "槌击",
            Self::Pluck => "拨弦",
            Self::Bow => "拉弓",
            Self::BlownReed => "气柱",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default, Serialize, Deserialize)]
pub enum ResonatorKind {
    #[default]
    WaveguideString,
    ModalBar,
    CircularMembrane,
    CylindricalTube,
}

impl ResonatorKind {
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::WaveguideString => "波导琴弦",
            Self::ModalBar => "模态共鸣条",
            Self::CircularMembrane => "圆形鼓膜",
            Self::CylindricalTube => "圆柱气柱",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default, Serialize, Deserialize)]
pub enum AcousticBodyKind {
    None,
    WoodChamber,
    #[default]
    SpruceSoundboard,
    BronzeShell,
    KettleCavity,
    GlassVessel,
    BambooBore,
}

impl AcousticBodyKind {
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::None => "无箱体",
            Self::WoodChamber => "木质共鸣腔",
            Self::SpruceSoundboard => "云杉面板",
            Self::BronzeShell => "青铜共鸣筒",
            Self::KettleCavity => "定音鼓锅腔",
            Self::GlassVessel => "玻璃器皿",
            Self::BambooBore => "竹管气腔",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ExciterParams {
    pub kind: ExciterKind,
    pub mallet_hardness: f32,
    pub mallet_mass: f32,
    pub pluck_stiffness: f32,
    pub pluck_width: f32,
    pub bow_pressure: f32,
    pub bow_velocity: f32,
    pub bow_rosin_friction: f32,
    pub reed_air_pressure: f32,
    pub reed_stiffness: f32,
    pub breath_noise_level: f32,
    pub excitation_position: f32,
}

impl Default for ExciterParams {
    fn default() -> Self {
        Self {
            kind: ExciterKind::Pluck,
            mallet_hardness: 0.50,
            mallet_mass: 0.50,
            pluck_stiffness: 0.55,
            pluck_width: 0.35,
            bow_pressure: 0.50,
            bow_velocity: 0.50,
            bow_rosin_friction: 0.60,
            reed_air_pressure: 0.50,
            reed_stiffness: 0.50,
            breath_noise_level: 0.20,
            excitation_position: 0.25,
        }
    }
}

impl ExciterParams {
    pub fn sanitized(&self) -> Self {
        Self {
            kind: self.kind,
            mallet_hardness: sanitize_f32(self.mallet_hardness, 0.0, 1.0, 0.50),
            mallet_mass: sanitize_f32(self.mallet_mass, 0.0, 1.0, 0.50),
            pluck_stiffness: sanitize_f32(self.pluck_stiffness, 0.0, 1.0, 0.55),
            pluck_width: sanitize_f32(self.pluck_width, 0.0, 1.0, 0.35),
            bow_pressure: sanitize_f32(self.bow_pressure, 0.0, 1.0, 0.50),
            bow_velocity: sanitize_f32(self.bow_velocity, 0.0, 1.0, 0.50),
            bow_rosin_friction: sanitize_f32(self.bow_rosin_friction, 0.0, 1.0, 0.60),
            reed_air_pressure: sanitize_f32(self.reed_air_pressure, 0.0, 1.0, 0.50),
            reed_stiffness: sanitize_f32(self.reed_stiffness, 0.0, 1.0, 0.50),
            breath_noise_level: sanitize_f32(self.breath_noise_level, 0.0, 1.0, 0.20),
            excitation_position: sanitize_f32(
                self.excitation_position,
                MIN_EXCITATION_POSITION,
                MAX_EXCITATION_POSITION,
                0.25,
            ),
        }
    }

    pub fn validate(&self) -> Result<(), PhysicalModelError> {
        validate_f32_range("exciter.mallet_hardness", self.mallet_hardness, 0.0, 1.0)?;
        validate_f32_range("exciter.mallet_mass", self.mallet_mass, 0.0, 1.0)?;
        validate_f32_range("exciter.pluck_stiffness", self.pluck_stiffness, 0.0, 1.0)?;
        validate_f32_range("exciter.pluck_width", self.pluck_width, 0.0, 1.0)?;
        validate_f32_range("exciter.bow_pressure", self.bow_pressure, 0.0, 1.0)?;
        validate_f32_range("exciter.bow_velocity", self.bow_velocity, 0.0, 1.0)?;
        validate_f32_range(
            "exciter.bow_rosin_friction",
            self.bow_rosin_friction,
            0.0,
            1.0,
        )?;
        validate_f32_range(
            "exciter.reed_air_pressure",
            self.reed_air_pressure,
            0.0,
            1.0,
        )?;
        validate_f32_range("exciter.reed_stiffness", self.reed_stiffness, 0.0, 1.0)?;
        validate_f32_range(
            "exciter.breath_noise_level",
            self.breath_noise_level,
            0.0,
            1.0,
        )?;
        validate_f32_range(
            "exciter.excitation_position",
            self.excitation_position,
            MIN_EXCITATION_POSITION,
            MAX_EXCITATION_POSITION,
        )?;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ResonatorParams {
    pub kind: ResonatorKind,
    pub material: MaterialMorphCoords,
    pub decay_seconds: f32,
    pub high_freq_damping: f32,
    pub dispersion_amount: f32,
    pub tension_mod: f32,
    pub pickup_left_pos: f32,
    pub pickup_right_pos: f32,
    pub stereo_width: f32,
    pub active_modes: u8,
}

impl Default for ResonatorParams {
    fn default() -> Self {
        Self {
            kind: ResonatorKind::WaveguideString,
            material: MaterialMorphCoords::default(),
            decay_seconds: 2.50,
            high_freq_damping: 0.35,
            dispersion_amount: 0.15,
            tension_mod: 0.0,
            pickup_left_pos: 0.30,
            pickup_right_pos: 0.70,
            stereo_width: 0.65,
            active_modes: 24,
        }
    }
}

impl ResonatorParams {
    pub fn sanitized(&self) -> Self {
        Self {
            kind: self.kind,
            material: self.material.sanitized(),
            decay_seconds: sanitize_f32(
                self.decay_seconds,
                MIN_DECAY_SECONDS,
                MAX_DECAY_SECONDS,
                2.50,
            ),
            high_freq_damping: sanitize_f32(self.high_freq_damping, 0.0, 1.0, 0.35),
            dispersion_amount: sanitize_f32(self.dispersion_amount, 0.0, 1.0, 0.15),
            tension_mod: sanitize_f32(self.tension_mod, -1.0, 1.0, 0.0),
            pickup_left_pos: sanitize_f32(
                self.pickup_left_pos,
                MIN_PICKUP_POSITION,
                MAX_PICKUP_POSITION,
                0.30,
            ),
            pickup_right_pos: sanitize_f32(
                self.pickup_right_pos,
                MIN_PICKUP_POSITION,
                MAX_PICKUP_POSITION,
                0.70,
            ),
            stereo_width: sanitize_f32(self.stereo_width, 0.0, 1.0, 0.65),
            active_modes: self.active_modes.clamp(MIN_ACTIVE_MODES, MAX_ACTIVE_MODES),
        }
    }

    pub fn validate(&self) -> Result<(), PhysicalModelError> {
        self.material.validate()?;
        validate_f32_range(
            "resonator.decay_seconds",
            self.decay_seconds,
            MIN_DECAY_SECONDS,
            MAX_DECAY_SECONDS,
        )?;
        validate_f32_range(
            "resonator.high_freq_damping",
            self.high_freq_damping,
            0.0,
            1.0,
        )?;
        validate_f32_range(
            "resonator.dispersion_amount",
            self.dispersion_amount,
            0.0,
            1.0,
        )?;
        validate_f32_range("resonator.tension_mod", self.tension_mod, -1.0, 1.0)?;
        validate_f32_range(
            "resonator.pickup_left_pos",
            self.pickup_left_pos,
            MIN_PICKUP_POSITION,
            MAX_PICKUP_POSITION,
        )?;
        validate_f32_range(
            "resonator.pickup_right_pos",
            self.pickup_right_pos,
            MIN_PICKUP_POSITION,
            MAX_PICKUP_POSITION,
        )?;
        validate_f32_range("resonator.stereo_width", self.stereo_width, 0.0, 1.0)?;
        validate_u8_range(
            "resonator.active_modes",
            self.active_modes,
            MIN_ACTIVE_MODES,
            MAX_ACTIVE_MODES,
        )?;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct BodyResponseParams {
    pub kind: AcousticBodyKind,
    pub size: f32,
    pub damping: f32,
    pub coupling_mix: f32,
    pub low_cut_hz: f32,
    pub resonance_q: f32,
}

impl Default for BodyResponseParams {
    fn default() -> Self {
        Self {
            kind: AcousticBodyKind::SpruceSoundboard,
            size: 0.50,
            damping: 0.40,
            coupling_mix: 0.45,
            low_cut_hz: 60.0,
            resonance_q: 3.0,
        }
    }
}

impl BodyResponseParams {
    pub fn sanitized(&self) -> Self {
        Self {
            kind: self.kind,
            size: sanitize_f32(self.size, 0.0, 1.0, 0.50),
            damping: sanitize_f32(self.damping, 0.0, 1.0, 0.40),
            coupling_mix: sanitize_f32(self.coupling_mix, 0.0, 1.0, 0.45),
            low_cut_hz: sanitize_f32(self.low_cut_hz, MIN_LOW_CUT_HZ, MAX_LOW_CUT_HZ, 60.0),
            resonance_q: sanitize_f32(self.resonance_q, MIN_RESONANCE_Q, MAX_RESONANCE_Q, 3.0),
        }
    }

    pub fn validate(&self) -> Result<(), PhysicalModelError> {
        validate_f32_range("body.size", self.size, 0.0, 1.0)?;
        validate_f32_range("body.damping", self.damping, 0.0, 1.0)?;
        validate_f32_range("body.coupling_mix", self.coupling_mix, 0.0, 1.0)?;
        validate_f32_range(
            "body.low_cut_hz",
            self.low_cut_hz,
            MIN_LOW_CUT_HZ,
            MAX_LOW_CUT_HZ,
        )?;
        validate_f32_range(
            "body.resonance_q",
            self.resonance_q,
            MIN_RESONANCE_Q,
            MAX_RESONANCE_Q,
        )?;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PhysicalModelPatch {
    pub id: String,
    pub name_zh: String,
    pub category_zh: String,
    pub exciter: ExciterParams,
    pub resonator: ResonatorParams,
    pub body: BodyResponseParams,
    pub master_gain_db: f32,
    pub polyphony_limit: u8,
    pub pitch_bend_range_semitones: u8,
    pub tuning_cents_offset: f32,
}

impl Default for PhysicalModelPatch {
    fn default() -> Self {
        Self {
            id: "default_physical_patch".to_owned(),
            name_zh: "默认物理原声".to_owned(),
            category_zh: "弹拨".to_owned(),
            exciter: ExciterParams::default(),
            resonator: ResonatorParams::default(),
            body: BodyResponseParams::default(),
            master_gain_db: -3.0,
            polyphony_limit: MAX_POLYPHONY_LIMIT,
            pitch_bend_range_semitones: 2,
            tuning_cents_offset: 0.0,
        }
    }
}

impl PhysicalModelPatch {
    pub fn sanitized(&self) -> Self {
        let trimmed_id = self.id.trim();
        let trimmed_name = self.name_zh.trim();
        let trimmed_category = self.category_zh.trim();
        Self {
            id: if trimmed_id.is_empty() {
                "default_physical_patch".to_owned()
            } else {
                trimmed_id.to_owned()
            },
            name_zh: if trimmed_name.is_empty() {
                "未命名物理音色".to_owned()
            } else {
                trimmed_name.to_owned()
            },
            category_zh: if trimmed_category.is_empty() {
                "弹拨".to_owned()
            } else {
                trimmed_category.to_owned()
            },
            exciter: self.exciter.sanitized(),
            resonator: self.resonator.sanitized(),
            body: self.body.sanitized(),
            master_gain_db: sanitize_f32(
                self.master_gain_db,
                MIN_MASTER_GAIN_DB,
                MAX_MASTER_GAIN_DB,
                -3.0,
            ),
            polyphony_limit: self
                .polyphony_limit
                .clamp(MIN_POLYPHONY_LIMIT, MAX_POLYPHONY_LIMIT),
            pitch_bend_range_semitones: self
                .pitch_bend_range_semitones
                .min(MAX_PITCH_BEND_SEMITONES),
            tuning_cents_offset: sanitize_f32(
                self.tuning_cents_offset,
                MIN_TUNING_CENTS,
                MAX_TUNING_CENTS,
                0.0,
            ),
        }
    }

    pub fn validate(&self) -> Result<(), PhysicalModelError> {
        if self.id.trim().is_empty() {
            return Err(PhysicalModelError::EmptyField { field: "id" });
        }
        if self.name_zh.trim().is_empty() {
            return Err(PhysicalModelError::EmptyField { field: "name_zh" });
        }
        if self.category_zh.trim().is_empty() {
            return Err(PhysicalModelError::EmptyField {
                field: "category_zh",
            });
        }
        self.exciter.validate()?;
        self.resonator.validate()?;
        self.body.validate()?;
        validate_f32_range(
            "master_gain_db",
            self.master_gain_db,
            MIN_MASTER_GAIN_DB,
            MAX_MASTER_GAIN_DB,
        )?;
        validate_u8_range(
            "polyphony_limit",
            self.polyphony_limit,
            MIN_POLYPHONY_LIMIT,
            MAX_POLYPHONY_LIMIT,
        )?;
        validate_u8_range(
            "pitch_bend_range_semitones",
            self.pitch_bend_range_semitones,
            0,
            MAX_PITCH_BEND_SEMITONES,
        )?;
        validate_f32_range(
            "tuning_cents_offset",
            self.tuning_cents_offset,
            MIN_TUNING_CENTS,
            MAX_TUNING_CENTS,
        )?;
        Ok(())
    }

    pub fn canonical_hash_hex(&self) -> String {
        let clean = self.sanitized();
        let bytes = serde_json::to_vec(&clean).unwrap_or_default();
        sha256_hex(&bytes)
    }
}

fn default_schema_version() -> u32 {
    PHYSICAL_MODELING_SCHEMA_VERSION
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PhysicalModelingProjectState {
    #[serde(default = "default_schema_version")]
    pub schema_version: u32,
    #[serde(default)]
    pub track_patches: BTreeMap<String, PhysicalModelPatch>,
    #[serde(default)]
    pub user_presets: BTreeMap<String, PhysicalModelPatch>,
}

impl Default for PhysicalModelingProjectState {
    fn default() -> Self {
        Self {
            schema_version: PHYSICAL_MODELING_SCHEMA_VERSION,
            track_patches: BTreeMap::new(),
            user_presets: BTreeMap::new(),
        }
    }
}

impl PhysicalModelingProjectState {
    pub fn sanitized(&self) -> Self {
        let track_patches = self
            .track_patches
            .iter()
            .filter(|(key, _)| !key.trim().is_empty())
            .map(|(key, patch)| (key.trim().to_owned(), patch.sanitized()))
            .collect();
        let user_presets = self
            .user_presets
            .iter()
            .filter(|(key, _)| !key.trim().is_empty())
            .map(|(key, patch)| (key.trim().to_owned(), patch.sanitized()))
            .collect();
        Self {
            schema_version: PHYSICAL_MODELING_SCHEMA_VERSION,
            track_patches,
            user_presets,
        }
    }

    pub fn validate(&self) -> Result<(), PhysicalModelError> {
        if self.schema_version != PHYSICAL_MODELING_SCHEMA_VERSION {
            return Err(PhysicalModelError::UnsupportedSchemaVersion {
                found: self.schema_version,
                expected: PHYSICAL_MODELING_SCHEMA_VERSION,
            });
        }
        for (key, patch) in &self.track_patches {
            if key.trim().is_empty() {
                return Err(PhysicalModelError::EmptyField {
                    field: "track_patches.key",
                });
            }
            patch.validate()?;
        }
        for (key, patch) in &self.user_presets {
            if key.trim().is_empty() {
                return Err(PhysicalModelError::EmptyField {
                    field: "user_presets.key",
                });
            }
            patch.validate()?;
        }
        Ok(())
    }

    pub fn canonical_hash_hex(&self) -> String {
        let clean = self.sanitized();
        let bytes = serde_json::to_vec(&clean).unwrap_or_default();
        sha256_hex(&bytes)
    }
}
