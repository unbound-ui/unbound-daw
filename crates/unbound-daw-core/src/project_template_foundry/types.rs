use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::project_template_foundry::error::TemplateFoundryError;
use crate::project_template_foundry::validator::validate_template_spec;

pub const TEMPLATE_FOUNDRY_EXT_KEY: &str = "project_template_foundry_v1";
pub const TEMPLATE_FOUNDRY_SCHEMA_V1: u32 = 1;
pub const MAX_TEMPLATE_TRACKS: usize = 32;
pub const MAX_TEMPLATE_BUSES: usize = 8;
pub const MAX_CUSTOM_TEMPLATES: usize = 64;
pub const MIN_TEMPLATE_BPM_MILLI: u32 = 20_000;
pub const MAX_TEMPLATE_BPM_MILLI: u32 = 400_000;
pub const MIN_TEMPLATE_GAIN_DB: f32 = -60.0;
pub const MAX_TEMPLATE_GAIN_DB: f32 = 12.0;
pub const MIN_TEMPLATE_PAN: f32 = -1.0;
pub const MAX_TEMPLATE_PAN: f32 = 1.0;
pub const MAX_ESTIMATED_BARS: u16 = 4096;
pub const MAX_TEMPLATE_ID_LEN: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum TemplateCategory {
    ElectronicArrangement,
    PopSongwriting,
    VocalRecordingMix,
    FilmScoring,
    MasteringSuite,
    LivePerformance,
    BlankMinimal,
}

impl TemplateCategory {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::ElectronicArrangement => "电子编曲",
            Self::PopSongwriting => "流行创作",
            Self::VocalRecordingMix => "人声录混",
            Self::FilmScoring => "影视配乐",
            Self::MasteringSuite => "母带交付",
            Self::LivePerformance => "现场演出",
            Self::BlankMinimal => "空白极简",
        }
    }

    pub fn all() -> [TemplateCategory; 7] {
        [
            Self::ElectronicArrangement,
            Self::PopSongwriting,
            Self::VocalRecordingMix,
            Self::FilmScoring,
            Self::MasteringSuite,
            Self::LivePerformance,
            Self::BlankMinimal,
        ]
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TemplateBusBlueprint {
    pub bus_index: u8,
    pub title_zh: String,
    pub role_tag_zh: String,
    pub default_gain_db: f32,
    pub insert_chain_ids: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TemplateTrackBlueprint {
    pub track_index: u16,
    pub title_zh: String,
    pub role_tag_zh: String,
    pub color_slot: u8,
    pub default_gain_db: f32,
    pub pan_norm: f32,
    pub bus_target_index: Option<u8>,
    pub insert_chain_ids: Vec<String>,
    pub armed_for_record: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProjectTemplateSpec {
    pub template_id: String,
    pub title_zh: String,
    pub subtitle_zh: String,
    pub category: TemplateCategory,
    pub bpm_milli: u32,
    pub time_sig_num: u8,
    pub time_sig_den: u8,
    pub key_signature_zh: String,
    pub estimated_bars: u16,
    pub tracks: Vec<TemplateTrackBlueprint>,
    pub buses: Vec<TemplateBusBlueprint>,
    pub recommended_studio_tab: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TemplateFoundryMetadata {
    pub schema_version: u32,
    pub origin_template_id: String,
    pub created_from_demo: bool,
    pub custom_templates: BTreeMap<String, ProjectTemplateSpec>,
    pub pinned_template_ids: BTreeSet<String>,
}

impl Default for TemplateFoundryMetadata {
    fn default() -> Self {
        Self {
            schema_version: TEMPLATE_FOUNDRY_SCHEMA_V1,
            origin_template_id: String::new(),
            created_from_demo: false,
            custom_templates: BTreeMap::new(),
            pinned_template_ids: BTreeSet::new(),
        }
    }
}

impl TemplateFoundryMetadata {
    pub fn new(origin_template_id: impl Into<String>) -> Self {
        Self {
            schema_version: TEMPLATE_FOUNDRY_SCHEMA_V1,
            origin_template_id: origin_template_id.into(),
            created_from_demo: false,
            custom_templates: BTreeMap::new(),
            pinned_template_ids: BTreeSet::new(),
        }
    }

    pub fn save_custom_template(
        &mut self,
        spec: ProjectTemplateSpec,
    ) -> Result<(), TemplateFoundryError> {
        validate_template_spec(&spec)?;
        let already_exists = self.custom_templates.contains_key(&spec.template_id);
        if !already_exists && self.custom_templates.len() >= MAX_CUSTOM_TEMPLATES {
            return Err(TemplateFoundryError::CustomTemplateLimitExceeded {
                actual: self.custom_templates.len() + 1,
                max: MAX_CUSTOM_TEMPLATES,
            });
        }
        self.custom_templates.insert(spec.template_id.clone(), spec);
        Ok(())
    }

    pub fn remove_custom_template(&mut self, template_id: &str) -> Option<ProjectTemplateSpec> {
        self.pinned_template_ids.remove(template_id);
        self.custom_templates.remove(template_id)
    }

    pub fn pin_template(
        &mut self,
        template_id: impl Into<String>,
    ) -> Result<bool, TemplateFoundryError> {
        let id = template_id.into();
        if id.trim().is_empty() {
            return Err(TemplateFoundryError::InvalidTemplateId(id));
        }
        Ok(self.pinned_template_ids.insert(id))
    }

    pub fn unpin_template(&mut self, template_id: &str) -> bool {
        self.pinned_template_ids.remove(template_id)
    }

    pub fn is_pinned(&self, template_id: &str) -> bool {
        self.pinned_template_ids.contains(template_id)
    }

    pub fn toggle_pin(
        &mut self,
        template_id: impl Into<String>,
    ) -> Result<bool, TemplateFoundryError> {
        let id = template_id.into();
        if id.trim().is_empty() {
            return Err(TemplateFoundryError::InvalidTemplateId(id));
        }
        if self.pinned_template_ids.contains(&id) {
            self.pinned_template_ids.remove(&id);
            Ok(false)
        } else {
            self.pinned_template_ids.insert(id);
            Ok(true)
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct InstantiatedBus {
    pub bus_index: u8,
    pub title_zh: String,
    pub role_tag_zh: String,
    pub default_gain_db: f32,
    pub insert_chain_ids: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct InstantiatedTrack {
    pub track_index: u16,
    pub title_zh: String,
    pub role_tag_zh: String,
    pub color_slot: u8,
    pub default_gain_db: f32,
    pub pan_norm: f32,
    pub bus_target_index: Option<u8>,
    pub insert_chain_ids: Vec<String>,
    pub armed_for_record: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct InstantiatedTemplatePlan {
    pub template_id: String,
    pub project_title_zh: String,
    pub category: TemplateCategory,
    pub bpm_milli: u32,
    pub time_sig_num: u8,
    pub time_sig_den: u8,
    pub key_signature_zh: String,
    pub estimated_bars: u16,
    pub tracks: Vec<InstantiatedTrack>,
    pub buses: Vec<InstantiatedBus>,
    pub routing_edges: BTreeMap<u16, u8>,
    pub recommended_studio_tab: String,
    pub metadata: TemplateFoundryMetadata,
}

pub trait ProjectTemplateCatalog {
    fn factory_templates(&self) -> Vec<ProjectTemplateSpec>;
    fn find_template(&self, id: &str) -> Option<ProjectTemplateSpec>;
    fn filter_by_category(&self, category: TemplateCategory) -> Vec<ProjectTemplateSpec>;
}
