pub mod catalog;

#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use serde::{Deserialize, Serialize};
use thiserror::Error;

pub use catalog::{BUILTIN_STUDIO_COUNT, register_builtin_studios};

pub const MAX_STUDIO_ID_LEN: usize = 64;
pub const MIN_VIEWPORT_WIDTH_PX: u32 = 320;
pub const MIN_VIEWPORT_HEIGHT_PX: u32 = 240;
pub const MAX_VIEWPORT_WIDTH_PX: u32 = 3840;
pub const MAX_VIEWPORT_HEIGHT_PX: u32 = 2160;
pub const MIN_COMMERCIAL_CATALOG_CAPACITY: usize = 64;

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum StudioRegistryError {
    #[error("invalid studio id '{raw}': {reason}")]
    InvalidStudioId { raw: String, reason: String },
    #[error("duplicate studio id '{id}'")]
    DuplicateStudioId { id: String },
    #[error("studio not found: '{id}'")]
    StudioNotFound { id: String },
    #[error("invalid studio metadata for '{id}': {reason}")]
    InvalidMetadata { id: String, reason: String },
    #[error("invalid viewport contract for '{id}': {reason}")]
    InvalidViewportContract { id: String, reason: String },
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct StudioId(String);

impl StudioId {
    pub fn new(raw: impl Into<String>) -> Result<Self, StudioRegistryError> {
        let value = raw.into();
        let trimmed = value.trim();
        if trimmed.is_empty() {
            return Err(StudioRegistryError::InvalidStudioId {
                raw: value,
                reason: "id must not be empty".to_owned(),
            });
        }
        if trimmed.len() > MAX_STUDIO_ID_LEN {
            return Err(StudioRegistryError::InvalidStudioId {
                raw: value,
                reason: format!("id exceeds max length {MAX_STUDIO_ID_LEN}"),
            });
        }
        if trimmed != value {
            return Err(StudioRegistryError::InvalidStudioId {
                raw: value,
                reason: "id must not contain leading or trailing whitespace".to_owned(),
            });
        }
        let valid_chars = trimmed
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-');
        if !valid_chars {
            return Err(StudioRegistryError::InvalidStudioId {
                raw: value,
                reason: "id must contain only lowercase ascii letters, digits, '_' or '-'"
                    .to_owned(),
            });
        }
        Ok(Self(value))
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        self.0.as_str()
    }
}

impl fmt::Display for StudioId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StudioCategory {
    Synthesis,
    SamplingAndDrums,
    EffectsAndModulation,
    DynamicsAndMastering,
    SpatialAndReverb,
    VocalAndHarmony,
    MidiAndSequencing,
    MixingAndConsole,
    ControlAndPerformance,
    SoundDesignAndFoley,
    NotationAndTheory,
    WorkflowAndUtility,
}

impl StudioCategory {
    pub const ALL: [Self; 12] = [
        Self::Synthesis,
        Self::SamplingAndDrums,
        Self::EffectsAndModulation,
        Self::DynamicsAndMastering,
        Self::SpatialAndReverb,
        Self::VocalAndHarmony,
        Self::MidiAndSequencing,
        Self::MixingAndConsole,
        Self::ControlAndPerformance,
        Self::SoundDesignAndFoley,
        Self::NotationAndTheory,
        Self::WorkflowAndUtility,
    ];

    #[must_use]
    pub const fn slug(self) -> &'static str {
        match self {
            Self::Synthesis => "synthesis",
            Self::SamplingAndDrums => "sampling_and_drums",
            Self::EffectsAndModulation => "effects_and_modulation",
            Self::DynamicsAndMastering => "dynamics_and_mastering",
            Self::SpatialAndReverb => "spatial_and_reverb",
            Self::VocalAndHarmony => "vocal_and_harmony",
            Self::MidiAndSequencing => "midi_and_sequencing",
            Self::MixingAndConsole => "mixing_and_console",
            Self::ControlAndPerformance => "control_and_performance",
            Self::SoundDesignAndFoley => "sound_design_and_foley",
            Self::NotationAndTheory => "notation_and_theory",
            Self::WorkflowAndUtility => "workflow_and_utility",
        }
    }

    #[must_use]
    pub const fn display_name_zh(self) -> &'static str {
        match self {
            Self::Synthesis => "合成器",
            Self::SamplingAndDrums => "采样与鼓组",
            Self::EffectsAndModulation => "效果与调制",
            Self::DynamicsAndMastering => "动态与母带",
            Self::SpatialAndReverb => "空间与混响",
            Self::VocalAndHarmony => "人声与和声",
            Self::MidiAndSequencing => "编曲与音序",
            Self::MixingAndConsole => "混音与控台",
            Self::ControlAndPerformance => "演奏与控制",
            Self::SoundDesignAndFoley => "音效与拟音",
            Self::NotationAndTheory => "乐谱与乐理",
            Self::WorkflowAndUtility => "效率与工具",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StudioThemeVariant {
    Dark,
    Light,
    WarmAnalog,
    HighContrast,
}

impl StudioThemeVariant {
    pub const ALL: [Self; 4] = [
        Self::Dark,
        Self::Light,
        Self::WarmAnalog,
        Self::HighContrast,
    ];

    #[must_use]
    pub const fn display_name_zh(self) -> &'static str {
        match self {
            Self::Dark => "深色工作室",
            Self::Light => "浅色日间",
            Self::WarmAnalog => "暖色模拟",
            Self::HighContrast => "高对比度",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct StudioThemeCompatibility {
    pub dark: bool,
    pub light: bool,
    pub warm_analog: bool,
    pub high_contrast: bool,
}

impl StudioThemeCompatibility {
    #[must_use]
    pub const fn all_four() -> Self {
        Self {
            dark: true,
            light: true,
            warm_analog: true,
            high_contrast: true,
        }
    }

    #[must_use]
    pub const fn supports(self, variant: StudioThemeVariant) -> bool {
        match variant {
            StudioThemeVariant::Dark => self.dark,
            StudioThemeVariant::Light => self.light,
            StudioThemeVariant::WarmAnalog => self.warm_analog,
            StudioThemeVariant::HighContrast => self.high_contrast,
        }
    }

    #[must_use]
    pub const fn supports_all_four(self) -> bool {
        self.dark && self.light && self.warm_analog && self.high_contrast
    }
}

impl Default for StudioThemeCompatibility {
    fn default() -> Self {
        Self::all_four()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ViewportContract {
    pub min_width_px: u32,
    pub min_height_px: u32,
    pub recommended_width_px: u32,
    pub recommended_height_px: u32,
    pub supports_compact_dock: bool,
    pub supports_floating: bool,
    pub allow_horizontal_wrap: bool,
}

impl ViewportContract {
    #[must_use]
    pub const fn standard(
        min_width_px: u32,
        min_height_px: u32,
        recommended_width_px: u32,
        recommended_height_px: u32,
    ) -> Self {
        Self {
            min_width_px,
            min_height_px,
            recommended_width_px,
            recommended_height_px,
            supports_compact_dock: true,
            supports_floating: true,
            allow_horizontal_wrap: true,
        }
    }

    pub fn validate(&self, studio_id: &str) -> Result<(), StudioRegistryError> {
        if self.min_width_px < MIN_VIEWPORT_WIDTH_PX || self.min_width_px > MAX_VIEWPORT_WIDTH_PX {
            return Err(StudioRegistryError::InvalidViewportContract {
                id: studio_id.to_owned(),
                reason: format!(
                    "min_width_px {} out of range [{MIN_VIEWPORT_WIDTH_PX}, {MAX_VIEWPORT_WIDTH_PX}]",
                    self.min_width_px
                ),
            });
        }
        if self.min_height_px < MIN_VIEWPORT_HEIGHT_PX
            || self.min_height_px > MAX_VIEWPORT_HEIGHT_PX
        {
            return Err(StudioRegistryError::InvalidViewportContract {
                id: studio_id.to_owned(),
                reason: format!(
                    "min_height_px {} out of range [{MIN_VIEWPORT_HEIGHT_PX}, {MAX_VIEWPORT_HEIGHT_PX}]",
                    self.min_height_px
                ),
            });
        }
        if self.recommended_width_px < self.min_width_px
            || self.recommended_width_px > MAX_VIEWPORT_WIDTH_PX
        {
            return Err(StudioRegistryError::InvalidViewportContract {
                id: studio_id.to_owned(),
                reason: "recommended_width_px must be >= min_width_px and <= 3840".to_owned(),
            });
        }
        if self.recommended_height_px < self.min_height_px
            || self.recommended_height_px > MAX_VIEWPORT_HEIGHT_PX
        {
            return Err(StudioRegistryError::InvalidViewportContract {
                id: studio_id.to_owned(),
                reason: "recommended_height_px must be >= min_height_px and <= 2160".to_owned(),
            });
        }
        Ok(())
    }

    #[must_use]
    pub const fn fits_viewport(&self, width_px: u32, height_px: u32) -> bool {
        width_px >= self.min_width_px && height_px >= self.min_height_px
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StudioMetadata {
    pub id: StudioId,
    pub display_name_zh: String,
    pub short_name_zh: String,
    pub subtitle_zh: String,
    pub category: StudioCategory,
    pub tags: BTreeSet<String>,
    pub viewport: ViewportContract,
    pub theme_support: StudioThemeCompatibility,
    pub dsp_node_kind: Option<String>,
    pub priority_rank: u16,
    pub builtin: bool,
}

impl StudioMetadata {
    pub fn validate(&self) -> Result<(), StudioRegistryError> {
        if self.display_name_zh.trim().is_empty() {
            return Err(StudioRegistryError::InvalidMetadata {
                id: self.id.as_str().to_owned(),
                reason: "display_name_zh must not be empty".to_owned(),
            });
        }
        if self.short_name_zh.trim().is_empty() {
            return Err(StudioRegistryError::InvalidMetadata {
                id: self.id.as_str().to_owned(),
                reason: "short_name_zh must not be empty".to_owned(),
            });
        }
        if self.subtitle_zh.trim().is_empty() {
            return Err(StudioRegistryError::InvalidMetadata {
                id: self.id.as_str().to_owned(),
                reason: "subtitle_zh must not be empty".to_owned(),
            });
        }
        self.viewport.validate(self.id.as_str())?;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct StudioQuery {
    pub keyword: Option<String>,
    pub category: Option<StudioCategory>,
    pub tag: Option<String>,
    pub required_theme: Option<StudioThemeVariant>,
    pub max_min_width_px: Option<u32>,
    pub max_min_height_px: Option<u32>,
    pub require_floating: bool,
}

#[derive(Debug, Clone, Default)]
pub struct StudioRegistry {
    entries: BTreeMap<StudioId, StudioMetadata>,
    by_category: BTreeMap<StudioCategory, BTreeSet<StudioId>>,
    by_tag: BTreeMap<String, BTreeSet<StudioId>>,
}

impl StudioRegistry {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_builtin_catalog() -> Result<Self, StudioRegistryError> {
        let mut registry = Self::new();
        register_builtin_studios(&mut registry)?;
        Ok(registry)
    }

    pub fn register(&mut self, mut meta: StudioMetadata) -> Result<(), StudioRegistryError> {
        meta.validate()?;
        if self.entries.contains_key(&meta.id) {
            return Err(StudioRegistryError::DuplicateStudioId {
                id: meta.id.as_str().to_owned(),
            });
        }
        let normalized_tags: BTreeSet<String> = meta
            .tags
            .iter()
            .map(|t| t.trim().to_ascii_lowercase())
            .filter(|t| !t.is_empty())
            .collect();
        meta.tags = normalized_tags;

        let id = meta.id.clone();
        self.by_category
            .entry(meta.category)
            .or_default()
            .insert(id.clone());
        for tag in &meta.tags {
            self.by_tag
                .entry(tag.clone())
                .or_default()
                .insert(id.clone());
        }
        self.entries.insert(id, meta);
        Ok(())
    }

    pub fn unregister(&mut self, id: &StudioId) -> Result<StudioMetadata, StudioRegistryError> {
        let Some(removed) = self.entries.remove(id) else {
            return Err(StudioRegistryError::StudioNotFound {
                id: id.as_str().to_owned(),
            });
        };
        if let Some(set) = self.by_category.get_mut(&removed.category) {
            set.remove(id);
            if set.is_empty() {
                self.by_category.remove(&removed.category);
            }
        }
        for tag in &removed.tags {
            if let Some(set) = self.by_tag.get_mut(tag) {
                set.remove(id);
                if set.is_empty() {
                    self.by_tag.remove(tag);
                }
            }
        }
        Ok(removed)
    }

    #[must_use]
    pub fn get(&self, id: &str) -> Option<&StudioMetadata> {
        let key = StudioId::new(id).ok()?;
        self.entries.get(&key)
    }

    #[must_use]
    pub fn get_by_id(&self, id: &StudioId) -> Option<&StudioMetadata> {
        self.entries.get(id)
    }

    #[must_use]
    pub fn contains(&self, id: &str) -> bool {
        self.get(id).is_some()
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    #[must_use]
    pub fn all_sorted(&self) -> Vec<&StudioMetadata> {
        let mut items: Vec<&StudioMetadata> = self.entries.values().collect();
        items.sort_by(|a, b| {
            a.priority_rank
                .cmp(&b.priority_rank)
                .then_with(|| a.id.cmp(&b.id))
        });
        items
    }

    #[must_use]
    pub fn by_category(&self, category: StudioCategory) -> Vec<&StudioMetadata> {
        let Some(ids) = self.by_category.get(&category) else {
            return Vec::new();
        };
        let mut items: Vec<&StudioMetadata> =
            ids.iter().filter_map(|id| self.entries.get(id)).collect();
        items.sort_by(|a, b| {
            a.priority_rank
                .cmp(&b.priority_rank)
                .then_with(|| a.id.cmp(&b.id))
        });
        items
    }

    #[must_use]
    pub fn by_tag(&self, tag: &str) -> Vec<&StudioMetadata> {
        let normalized = tag.trim().to_ascii_lowercase();
        let Some(ids) = self.by_tag.get(&normalized) else {
            return Vec::new();
        };
        let mut items: Vec<&StudioMetadata> =
            ids.iter().filter_map(|id| self.entries.get(id)).collect();
        items.sort_by(|a, b| {
            a.priority_rank
                .cmp(&b.priority_rank)
                .then_with(|| a.id.cmp(&b.id))
        });
        items
    }

    #[must_use]
    pub fn category_counts(&self) -> BTreeMap<StudioCategory, usize> {
        let mut counts = BTreeMap::new();
        for cat in StudioCategory::ALL {
            let count = self.by_category.get(&cat).map_or(0, BTreeSet::len);
            counts.insert(cat, count);
        }
        counts
    }

    #[must_use]
    pub fn search(&self, query: &StudioQuery) -> Vec<&StudioMetadata> {
        let kw = query
            .keyword
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_lowercase);
        let tag_filter = query
            .tag
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_ascii_lowercase);

        let mut results: Vec<&StudioMetadata> = self
            .entries
            .values()
            .filter(|meta| {
                if let Some(cat) = query.category
                    && meta.category != cat
                {
                    return false;
                }
                if let Some(theme) = query.required_theme
                    && !meta.theme_support.supports(theme)
                {
                    return false;
                }
                if let Some(max_w) = query.max_min_width_px
                    && meta.viewport.min_width_px > max_w
                {
                    return false;
                }
                if let Some(max_h) = query.max_min_height_px
                    && meta.viewport.min_height_px > max_h
                {
                    return false;
                }
                if query.require_floating && !meta.viewport.supports_floating {
                    return false;
                }
                if let Some(ref tag) = tag_filter
                    && !meta.tags.contains(tag)
                {
                    return false;
                }
                if let Some(ref keyword) = kw {
                    let id_hit = meta.id.as_str().contains(keyword.as_str());
                    let name_hit = meta
                        .display_name_zh
                        .to_lowercase()
                        .contains(keyword.as_str());
                    let short_hit = meta.short_name_zh.to_lowercase().contains(keyword.as_str());
                    let sub_hit = meta.subtitle_zh.to_lowercase().contains(keyword.as_str());
                    let tag_hit = meta.tags.iter().any(|t| t.contains(keyword.as_str()));
                    if !(id_hit || name_hit || short_hit || sub_hit || tag_hit) {
                        return false;
                    }
                }
                true
            })
            .collect();

        results.sort_by(|a, b| {
            a.priority_rank
                .cmp(&b.priority_rank)
                .then_with(|| a.id.cmp(&b.id))
        });
        results
    }

    #[must_use]
    pub fn missing_theme_support(&self, variant: StudioThemeVariant) -> Vec<&StudioId> {
        self.entries
            .values()
            .filter(|m| !m.theme_support.supports(variant))
            .map(|m| &m.id)
            .collect()
    }

    pub fn validate_all(&self) -> Result<(), StudioRegistryError> {
        for (key, meta) in &self.entries {
            if key != &meta.id {
                return Err(StudioRegistryError::InvalidMetadata {
                    id: key.as_str().to_owned(),
                    reason: "registry key does not match metadata id".to_owned(),
                });
            }
            meta.validate()?;
        }
        Ok(())
    }
}
