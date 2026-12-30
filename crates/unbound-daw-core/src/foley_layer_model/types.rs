use std::collections::BTreeSet;
use std::f64::consts::FRAC_PI_2;

use serde::{Deserialize, Serialize};

use crate::id::AudioAssetId;

use super::error::FoleyModelError;
use super::persistence::document_content_sha256;
use super::randomizer::next_master_seed;
use super::variation_matrix::{build_variation_matrix, resolve_single_variation};

pub const FOLEY_STUDIO_EXTENSION_KEY: &str = "foley_studio_v1";
pub const FOLEY_STUDIO_SCHEMA_VERSION: u32 = 1;
pub const FOLEY_LAYER_COUNT: usize = 4;
pub const MAX_POOL_ASSETS_PER_LAYER: usize = 16;
pub const MAX_FOLEY_VARIATIONS: usize = 64;

pub const MIN_SYNC_ANCHOR_MS: f64 = -1000.0;
pub const MAX_SYNC_ANCHOR_MS: f64 = 10_000.0;
pub const MIN_LAYER_OFFSET_MS: f64 = -250.0;
pub const MAX_LAYER_OFFSET_MS: f64 = 500.0;
pub const MIN_TRIM_MS: f64 = 0.0;
pub const MAX_TRIM_MS: f64 = 600_000.0;
pub const MIN_LAYER_GAIN_DB: f64 = -60.0;
pub const MAX_LAYER_GAIN_DB: f64 = 24.0;
pub const MIN_LAYER_PAN: f64 = -1.0;
pub const MAX_LAYER_PAN: f64 = 1.0;
pub const MIN_FILTER_CUTOFF_HZ: f64 = 20.0;
pub const MAX_FILTER_CUTOFF_HZ: f64 = 20_000.0;
pub const MIN_PITCH_JITTER_SEMITONES: f64 = -24.0;
pub const MAX_PITCH_JITTER_SEMITONES: f64 = 24.0;
pub const MIN_GAIN_JITTER_DB: f64 = -18.0;
pub const MAX_GAIN_JITTER_DB: f64 = 12.0;
pub const MIN_TIME_JITTER_MS: f64 = -40.0;
pub const MAX_TIME_JITTER_MS: f64 = 40.0;
pub const MIN_CUTOFF_JITTER_OCTAVES: f64 = -3.0;
pub const MAX_CUTOFF_JITTER_OCTAVES: f64 = 3.0;
pub const MIN_VARIATION_DISTANCE_LIMIT: f64 = 0.0;
pub const MAX_VARIATION_DISTANCE_LIMIT: f64 = 2.0;
pub const MIN_SUB_START_HZ: f64 = 20.0;
pub const MAX_SUB_START_HZ: f64 = 500.0;
pub const MIN_SUB_END_HZ: f64 = 15.0;
pub const MAX_SUB_END_HZ: f64 = 300.0;
pub const MIN_SUB_PITCH_DECAY_MS: f64 = 1.0;
pub const MAX_SUB_PITCH_DECAY_MS: f64 = 5000.0;
pub const MIN_SUB_AMP_DECAY_MS: f64 = 1.0;
pub const MAX_SUB_AMP_DECAY_MS: f64 = 10_000.0;
pub const MIN_SUB_HARMONIC_DRIVE: f64 = 0.0;
pub const MAX_SUB_HARMONIC_DRIVE: f64 = 1.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum FoleyLayerRole {
    Onset,
    Body,
    Tail,
    SubImpact,
}

impl FoleyLayerRole {
    pub const ALL: [Self; FOLEY_LAYER_COUNT] =
        [Self::Onset, Self::Body, Self::Tail, Self::SubImpact];

    pub const fn as_index(self) -> usize {
        match self {
            Self::Onset => 0,
            Self::Body => 1,
            Self::Tail => 2,
            Self::SubImpact => 3,
        }
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Onset => "onset",
            Self::Body => "body",
            Self::Tail => "tail",
            Self::SubImpact => "sub_impact",
        }
    }

    pub const fn default_label_zh(self) -> &'static str {
        match self {
            Self::Onset => "起音瞬态",
            Self::Body => "主体质感",
            Self::Tail => "尾音空间",
            Self::SubImpact => "亚低频冲击",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FoleyFadeCurve {
    Linear,
    EqualPowerCosine,
    Exponential,
    SCurve,
}

impl FoleyFadeCurve {
    pub fn evaluate(self, normalized_t: f64) -> f64 {
        let t = if normalized_t.is_finite() {
            normalized_t.clamp(0.0, 1.0)
        } else {
            0.0
        };
        match self {
            Self::Linear => t,
            Self::EqualPowerCosine => (t * FRAC_PI_2).sin(),
            Self::Exponential => t * t,
            Self::SCurve => t * t * (3.0 - 2.0 * t),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RandomDistributionKind {
    Uniform,
    TruncatedGaussian,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ParamJitterRange {
    pub min_delta: f64,
    pub max_delta: f64,
    pub enabled: bool,
    pub distribution: RandomDistributionKind,
}

impl ParamJitterRange {
    pub const fn disabled() -> Self {
        Self {
            min_delta: 0.0,
            max_delta: 0.0,
            enabled: false,
            distribution: RandomDistributionKind::Uniform,
        }
    }

    pub const fn uniform(min_delta: f64, max_delta: f64) -> Self {
        Self {
            min_delta,
            max_delta,
            enabled: true,
            distribution: RandomDistributionKind::Uniform,
        }
    }

    pub const fn gaussian(min_delta: f64, max_delta: f64) -> Self {
        Self {
            min_delta,
            max_delta,
            enabled: true,
            distribution: RandomDistributionKind::TruncatedGaussian,
        }
    }

    pub fn validate(
        &self,
        role: &'static str,
        field: &'static str,
        bound_min: f64,
        bound_max: f64,
    ) -> Result<(), FoleyModelError> {
        ensure_in_range(role, field, self.min_delta, bound_min, bound_max)?;
        ensure_in_range(role, field, self.max_delta, bound_min, bound_max)?;
        if self.min_delta > self.max_delta {
            return Err(FoleyModelError::InvertedRange {
                role,
                field,
                min: self.min_delta,
                max: self.max_delta,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FoleyLayerRandomizeSpec {
    pub pitch_semitones: ParamJitterRange,
    pub gain_db: ParamJitterRange,
    pub time_offset_ms: ParamJitterRange,
    pub filter_cutoff_octaves: ParamJitterRange,
    pub randomize_pool_asset: bool,
    pub seed_locked: bool,
}

impl Default for FoleyLayerRandomizeSpec {
    fn default() -> Self {
        Self {
            pitch_semitones: ParamJitterRange::disabled(),
            gain_db: ParamJitterRange::disabled(),
            time_offset_ms: ParamJitterRange::disabled(),
            filter_cutoff_octaves: ParamJitterRange::disabled(),
            randomize_pool_asset: false,
            seed_locked: false,
        }
    }
}

impl FoleyLayerRandomizeSpec {
    pub fn validate(&self, role: &'static str) -> Result<(), FoleyModelError> {
        self.pitch_semitones.validate(
            role,
            "randomize.pitch_semitones",
            MIN_PITCH_JITTER_SEMITONES,
            MAX_PITCH_JITTER_SEMITONES,
        )?;
        self.gain_db.validate(
            role,
            "randomize.gain_db",
            MIN_GAIN_JITTER_DB,
            MAX_GAIN_JITTER_DB,
        )?;
        self.time_offset_ms.validate(
            role,
            "randomize.time_offset_ms",
            MIN_TIME_JITTER_MS,
            MAX_TIME_JITTER_MS,
        )?;
        self.filter_cutoff_octaves.validate(
            role,
            "randomize.filter_cutoff_octaves",
            MIN_CUTOFF_JITTER_OCTAVES,
            MAX_CUTOFF_JITTER_OCTAVES,
        )?;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FoleyLayerSpec {
    pub role: FoleyLayerRole,
    pub label_zh: String,
    pub enabled: bool,
    pub muted: bool,
    pub soloed: bool,
    pub pool_assets: Vec<AudioAssetId>,
    pub active_asset_index: usize,
    pub sync_anchor_ms: f64,
    pub offset_ms: f64,
    pub trim_start_ms: f64,
    pub trim_end_ms: f64,
    pub fade_in_ms: f64,
    pub fade_out_ms: f64,
    pub fade_in_curve: FoleyFadeCurve,
    pub fade_out_curve: FoleyFadeCurve,
    pub gain_db: f64,
    pub pan: f64,
    pub filter_cutoff_hz: f64,
    pub polarity_invert: bool,
    pub randomize: FoleyLayerRandomizeSpec,
}

impl FoleyLayerSpec {
    pub fn new_default(role: FoleyLayerRole, default_duration_ms: f64) -> Self {
        Self {
            role,
            label_zh: role.default_label_zh().to_string(),
            enabled: true,
            muted: false,
            soloed: false,
            pool_assets: Vec::new(),
            active_asset_index: 0,
            sync_anchor_ms: 0.0,
            offset_ms: 0.0,
            trim_start_ms: 0.0,
            trim_end_ms: default_duration_ms,
            fade_in_ms: 2.0,
            fade_out_ms: 20.0,
            fade_in_curve: FoleyFadeCurve::EqualPowerCosine,
            fade_out_curve: FoleyFadeCurve::Exponential,
            gain_db: 0.0,
            pan: 0.0,
            filter_cutoff_hz: 18_000.0,
            polarity_invert: false,
            randomize: FoleyLayerRandomizeSpec::default(),
        }
    }

    pub fn validate(&self) -> Result<(), FoleyModelError> {
        let role = self.role.as_str();
        if self.pool_assets.len() > MAX_POOL_ASSETS_PER_LAYER {
            return Err(FoleyModelError::PoolAssetLimitExceeded {
                role,
                count: self.pool_assets.len(),
                max: MAX_POOL_ASSETS_PER_LAYER,
            });
        }
        if !self.pool_assets.is_empty() && self.active_asset_index >= self.pool_assets.len() {
            return Err(FoleyModelError::ActiveAssetIndexOutOfBounds {
                role,
                index: self.active_asset_index,
                len: self.pool_assets.len(),
            });
        }
        ensure_in_range(
            role,
            "sync_anchor_ms",
            self.sync_anchor_ms,
            MIN_SYNC_ANCHOR_MS,
            MAX_SYNC_ANCHOR_MS,
        )?;
        ensure_in_range(
            role,
            "offset_ms",
            self.offset_ms,
            MIN_LAYER_OFFSET_MS,
            MAX_LAYER_OFFSET_MS,
        )?;
        ensure_in_range(
            role,
            "trim_start_ms",
            self.trim_start_ms,
            MIN_TRIM_MS,
            MAX_TRIM_MS,
        )?;
        ensure_in_range(
            role,
            "trim_end_ms",
            self.trim_end_ms,
            MIN_TRIM_MS,
            MAX_TRIM_MS,
        )?;
        if self.trim_end_ms <= self.trim_start_ms {
            return Err(FoleyModelError::InvalidTrimWindow {
                role,
                start: self.trim_start_ms,
                end: self.trim_end_ms,
            });
        }
        ensure_in_range(role, "fade_in_ms", self.fade_in_ms, 0.0, MAX_TRIM_MS)?;
        ensure_in_range(role, "fade_out_ms", self.fade_out_ms, 0.0, MAX_TRIM_MS)?;
        let clip_duration = self.trim_end_ms - self.trim_start_ms;
        let fade_sum = self.fade_in_ms + self.fade_out_ms;
        if fade_sum > clip_duration + 1e-9 {
            return Err(FoleyModelError::FadeExceedsDuration {
                role,
                fade_sum,
                clip_duration,
            });
        }
        ensure_in_range(
            role,
            "gain_db",
            self.gain_db,
            MIN_LAYER_GAIN_DB,
            MAX_LAYER_GAIN_DB,
        )?;
        ensure_in_range(role, "pan", self.pan, MIN_LAYER_PAN, MAX_LAYER_PAN)?;
        ensure_in_range(
            role,
            "filter_cutoff_hz",
            self.filter_cutoff_hz,
            MIN_FILTER_CUTOFF_HZ,
            MAX_FILTER_CUTOFF_HZ,
        )?;
        self.randomize.validate(role)?;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ResolvedLayerInstance {
    pub role: FoleyLayerRole,
    pub active: bool,
    pub selected_pool_index: usize,
    pub effective_offset_ms: f64,
    pub effective_pitch_semitones: f64,
    pub effective_gain_db: f64,
    pub effective_filter_cutoff_hz: f64,
    pub fade_in_ms: f64,
    pub fade_out_ms: f64,
    pub polarity_invert: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ResolvedFoleyVariation {
    pub variation_index: u16,
    pub derived_seed: u64,
    pub layers: [ResolvedLayerInstance; FOLEY_LAYER_COUNT],
    pub total_duration_ms: f64,
    pub fingerprint_hex: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FoleyStudioDocument {
    pub schema_version: u32,
    pub patch_name_zh: String,
    pub master_seed: u64,
    pub min_variation_distance: f64,
    pub layers: [FoleyLayerSpec; FOLEY_LAYER_COUNT],
    pub sub_start_hz: f64,
    pub sub_end_hz: f64,
    pub sub_pitch_decay_ms: f64,
    pub sub_amp_decay_ms: f64,
    pub sub_harmonic_drive: f64,
    pub ucs_category_id: String,
    pub fx_name_slug: String,
    pub creator_id: String,
    pub source_id: String,
    pub custom_tags: BTreeSet<String>,
}

impl FoleyStudioDocument {
    pub fn validate(&self) -> Result<(), FoleyModelError> {
        if self.schema_version != FOLEY_STUDIO_SCHEMA_VERSION {
            return Err(FoleyModelError::UnsupportedSchemaVersion {
                version: self.schema_version,
            });
        }
        if self.patch_name_zh.trim().is_empty() {
            return Err(FoleyModelError::EmptyPatchName);
        }
        ensure_ascii_non_empty("ucs_category_id", &self.ucs_category_id)?;
        ensure_ascii_non_empty("fx_name_slug", &self.fx_name_slug)?;
        ensure_ascii_non_empty("creator_id", &self.creator_id)?;
        ensure_ascii_non_empty("source_id", &self.source_id)?;
        ensure_in_range(
            "document",
            "min_variation_distance",
            self.min_variation_distance,
            MIN_VARIATION_DISTANCE_LIMIT,
            MAX_VARIATION_DISTANCE_LIMIT,
        )?;
        ensure_in_range(
            "sub_synth",
            "sub_start_hz",
            self.sub_start_hz,
            MIN_SUB_START_HZ,
            MAX_SUB_START_HZ,
        )?;
        ensure_in_range(
            "sub_synth",
            "sub_end_hz",
            self.sub_end_hz,
            MIN_SUB_END_HZ,
            MAX_SUB_END_HZ,
        )?;
        ensure_in_range(
            "sub_synth",
            "sub_pitch_decay_ms",
            self.sub_pitch_decay_ms,
            MIN_SUB_PITCH_DECAY_MS,
            MAX_SUB_PITCH_DECAY_MS,
        )?;
        ensure_in_range(
            "sub_synth",
            "sub_amp_decay_ms",
            self.sub_amp_decay_ms,
            MIN_SUB_AMP_DECAY_MS,
            MAX_SUB_AMP_DECAY_MS,
        )?;
        ensure_in_range(
            "sub_synth",
            "sub_harmonic_drive",
            self.sub_harmonic_drive,
            MIN_SUB_HARMONIC_DRIVE,
            MAX_SUB_HARMONIC_DRIVE,
        )?;
        for (idx, expected_role) in FoleyLayerRole::ALL.iter().enumerate() {
            let layer = &self.layers[idx];
            if layer.role != *expected_role {
                return Err(FoleyModelError::LayerRoleMismatch {
                    index: idx,
                    expected: expected_role.as_str(),
                    actual: layer.role.as_str(),
                });
            }
            layer.validate()?;
        }
        Ok(())
    }

    pub fn effective_layer_audible(&self, role: FoleyLayerRole) -> bool {
        let any_solo = self.layers.iter().any(|l| l.enabled && l.soloed);
        let layer = &self.layers[role.as_index()];
        if !layer.enabled {
            return false;
        }
        if any_solo {
            return layer.soloed;
        }
        !layer.muted
    }

    pub fn resolve_variation(
        &self,
        variation_index: u16,
    ) -> Result<ResolvedFoleyVariation, FoleyModelError> {
        self.validate()?;
        if usize::from(variation_index) >= MAX_FOLEY_VARIATIONS {
            return Err(FoleyModelError::InvalidVariationIndex {
                index: variation_index,
                max_index: (MAX_FOLEY_VARIATIONS - 1) as u16,
            });
        }
        Ok(resolve_single_variation(self, variation_index, 0))
    }

    pub fn generate_variation_matrix(
        &self,
        count: u16,
    ) -> Result<Vec<ResolvedFoleyVariation>, FoleyModelError> {
        self.validate()?;
        if count == 0 || usize::from(count) > MAX_FOLEY_VARIATIONS {
            return Err(FoleyModelError::InvalidVariationCount {
                count,
                max: MAX_FOLEY_VARIATIONS as u16,
            });
        }
        build_variation_matrix(self, count)
    }

    pub fn reroll_unlocked_seed(&mut self) -> u64 {
        let new_seed = next_master_seed(self.master_seed);
        self.master_seed = new_seed;
        new_seed
    }

    pub fn content_sha256(&self) -> Result<String, FoleyModelError> {
        document_content_sha256(self)
    }
}

pub(crate) fn ensure_in_range(
    role: &'static str,
    field: &'static str,
    value: f64,
    min: f64,
    max: f64,
) -> Result<(), FoleyModelError> {
    if !value.is_finite() {
        return Err(FoleyModelError::NonFiniteValue { role, field });
    }
    if value < min || value > max {
        return Err(FoleyModelError::ValueOutOfRange {
            role,
            field,
            value,
            min,
            max,
        });
    }
    Ok(())
}

fn ensure_ascii_non_empty(field: &'static str, value: &str) -> Result<(), FoleyModelError> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err(FoleyModelError::EmptyMetadataField { field });
    }
    if !trimmed.is_ascii() {
        return Err(FoleyModelError::NonAsciiMetadataField { field });
    }
    Ok(())
}
