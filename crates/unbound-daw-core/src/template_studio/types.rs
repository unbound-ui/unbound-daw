use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::model::Project;

pub const TEMPLATE_STUDIO_SCHEMA_VERSION_V1: u32 = 1;
pub const TEMPLATE_FILE_EXTENSION: &str = ".udaw-template.json";
pub const TEMPLATE_INDEX_FILE_NAME: &str = "index.json";
pub const TEMPLATE_STUDIO_META_KEY: &str = "template_studio_meta";

pub const MIN_WIZARD_BPM_MILLI: u32 = 40_000;
pub const MAX_WIZARD_BPM_MILLI: u32 = 240_000;
pub const MAX_TEMPLATE_TAGS: usize = 12;

pub const NODE_KIND_OUTPUT: &str = "output";
pub const NODE_KIND_DRUM_KIT: &str = "drum.kit";
pub const NODE_KIND_SYNTH_POLY: &str = "synth.poly";
pub const NODE_KIND_SYNTH_BASS: &str = "synth.bass";
pub const NODE_KIND_SYNTH_LEAD: &str = "synth.lead";
pub const NODE_KIND_SYNTH_PAD: &str = "synth.pad";
pub const NODE_KIND_SYNTH_PLUCK: &str = "synth.pluck";
pub const NODE_KIND_SYNTH_WIND: &str = "synth.wind";
pub const NODE_KIND_FX_PARAMETRIC_EQ: &str = "fx.parametric_eq";
pub const NODE_KIND_FX_COMPRESSOR: &str = "fx.compressor";
pub const NODE_KIND_FX_SOFT_LIMITER: &str = "fx.soft_limiter";
pub const NODE_KIND_FX_STEREO_DELAY: &str = "fx.stereo_delay";
pub const NODE_KIND_FX_STEREO_CHORUS: &str = "fx.stereo_chorus";
pub const NODE_KIND_FX_STEREO_IMAGER: &str = "fx.stereo_imager";
pub const NODE_KIND_FX_REVERB: &str = "fx.reverb";

pub const PORT_AUDIO_IN: &str = "audio_in";
pub const PORT_AUDIO_OUT: &str = "audio_out";

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TemplateCategory {
    Electronic,
    Pop,
    Cinematic,
    PodcastVocal,
    Custom,
}

impl TemplateCategory {
    pub const ALL: [Self; 5] = [
        Self::Electronic,
        Self::Pop,
        Self::Cinematic,
        Self::PodcastVocal,
        Self::Custom,
    ];

    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Electronic => "电子舞曲",
            Self::Pop => "现代流行",
            Self::Cinematic => "影视管弦",
            Self::PodcastVocal => "播客人声",
            Self::Custom => "自定义模板",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CommercialTemplateId {
    EdmFullBus,
    ModernPopHybrid,
    CinematicOrchestralStems,
    PodcastVocalProduction,
}

impl CommercialTemplateId {
    pub const ALL: [Self; 4] = [
        Self::EdmFullBus,
        Self::ModernPopHybrid,
        Self::CinematicOrchestralStems,
        Self::PodcastVocalProduction,
    ];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::EdmFullBus => "commercial_edm_full_bus",
            Self::ModernPopHybrid => "commercial_modern_pop_hybrid",
            Self::CinematicOrchestralStems => "commercial_cinematic_orchestral_stems",
            Self::PodcastVocalProduction => "commercial_podcast_vocal_production",
        }
    }

    pub fn from_id_str(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|item| item.as_str() == id)
    }
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum MusicalKey {
    #[default]
    C,
    CSharp,
    D,
    EFlat,
    E,
    F,
    FSharp,
    G,
    AFlat,
    A,
    BFlat,
    B,
}

impl MusicalKey {
    pub const ALL: [Self; 12] = [
        Self::C,
        Self::CSharp,
        Self::D,
        Self::EFlat,
        Self::E,
        Self::F,
        Self::FSharp,
        Self::G,
        Self::AFlat,
        Self::A,
        Self::BFlat,
        Self::B,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::C => "C",
            Self::CSharp => "C#",
            Self::D => "D",
            Self::EFlat => "Eb",
            Self::E => "E",
            Self::F => "F",
            Self::FSharp => "F#",
            Self::G => "G",
            Self::AFlat => "Ab",
            Self::A => "A",
            Self::BFlat => "Bb",
            Self::B => "B",
        }
    }

    pub const fn next(self) -> Self {
        match self {
            Self::C => Self::CSharp,
            Self::CSharp => Self::D,
            Self::D => Self::EFlat,
            Self::EFlat => Self::E,
            Self::E => Self::F,
            Self::F => Self::FSharp,
            Self::FSharp => Self::G,
            Self::G => Self::AFlat,
            Self::AFlat => Self::A,
            Self::A => Self::BFlat,
            Self::BFlat => Self::B,
            Self::B => Self::C,
        }
    }
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum MusicalScale {
    #[default]
    Major,
    Minor,
    Dorian,
    Mixolydian,
    Pentatonic,
}

impl MusicalScale {
    pub const ALL: [Self; 5] = [
        Self::Major,
        Self::Minor,
        Self::Dorian,
        Self::Mixolydian,
        Self::Pentatonic,
    ];

    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Major => "自然大调",
            Self::Minor => "自然小调",
            Self::Dorian => "多利亚调式",
            Self::Mixolydian => "混合利底亚",
            Self::Pentatonic => "五声音阶",
        }
    }

    pub const fn next(self) -> Self {
        match self {
            Self::Major => Self::Minor,
            Self::Minor => Self::Dorian,
            Self::Dorian => Self::Mixolydian,
            Self::Mixolydian => Self::Pentatonic,
            Self::Pentatonic => Self::Major,
        }
    }
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum LoudnessScenario {
    #[default]
    Streaming,
    Club,
    Cinematic,
    Broadcast,
}

impl LoudnessScenario {
    pub const ALL: [Self; 4] = [
        Self::Streaming,
        Self::Club,
        Self::Cinematic,
        Self::Broadcast,
    ];

    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Streaming => "流媒体发行",
            Self::Club => "舞池演出",
            Self::Cinematic => "影视动态",
            Self::Broadcast => "播客广播",
        }
    }

    pub const fn target_lufs_tenths(self) -> i16 {
        match self {
            Self::Streaming => -140,
            Self::Club => -80,
            Self::Cinematic => -230,
            Self::Broadcast => -160,
        }
    }

    pub const fn ceiling_dbtp_tenths(self) -> i16 {
        match self {
            Self::Streaming => -10,
            Self::Club => -5,
            Self::Cinematic => -20,
            Self::Broadcast => -10,
        }
    }

    pub const fn next(self) -> Self {
        match self {
            Self::Streaming => Self::Club,
            Self::Club => Self::Cinematic,
            Self::Cinematic => Self::Broadcast,
            Self::Broadcast => Self::Streaming,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SanitizeOptions {
    pub clear_midi_clips: bool,
    pub clear_audio_clips: bool,
    pub clear_unused_audio_assets: bool,
    pub reset_playhead_and_loop: bool,
    pub clear_automation_lanes: bool,
    pub preserve_group_buses: bool,
    pub preserve_sends: bool,
    pub preserve_fx_chains: bool,
    pub preserve_colors_and_metadata: bool,
    pub reset_mute_solo_and_arm: bool,
}

impl Default for SanitizeOptions {
    fn default() -> Self {
        Self {
            clear_midi_clips: true,
            clear_audio_clips: true,
            clear_unused_audio_assets: true,
            reset_playhead_and_loop: true,
            clear_automation_lanes: false,
            preserve_group_buses: true,
            preserve_sends: true,
            preserve_fx_chains: true,
            preserve_colors_and_metadata: true,
            reset_mute_solo_and_arm: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct SanitizeReport {
    pub removed_midi_clips: usize,
    pub removed_audio_clips: usize,
    pub removed_audio_assets: usize,
    pub removed_automation_lanes: usize,
    pub reset_loop_region: bool,
    pub preserved_tracks: usize,
    pub preserved_group_buses: usize,
    pub preserved_return_buses: usize,
    pub preserved_sends: usize,
    pub preserved_fx_nodes: usize,
    pub preserved_master_fx: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TemplateMetadata {
    pub id: String,
    pub name: String,
    pub category: TemplateCategory,
    pub description: String,
    pub author: String,
    pub tags: Vec<String>,
    pub bpm_milli: u32,
    pub time_sig_numerator: u8,
    pub time_sig_denominator: u8,
    pub musical_key: MusicalKey,
    pub musical_scale: MusicalScale,
    pub loudness_scenario: LoudnessScenario,
    pub track_count: usize,
    pub group_bus_count: usize,
    pub return_bus_count: usize,
    pub has_master_fx: bool,
    pub is_builtin: bool,
    pub favorite: bool,
    pub pinned: bool,
    pub created_at_unix_secs: u64,
    pub updated_at_unix_secs: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UserTemplateRecord {
    pub schema_version: u32,
    pub metadata: TemplateMetadata,
    pub project: Project,
    #[serde(default)]
    pub extra_fields: BTreeMap<String, serde_json::Value>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TemplateLoadWarning {
    pub file_name: String,
    pub message_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct TemplateFilterQuery {
    pub category: Option<TemplateCategory>,
    pub tag: Option<String>,
    pub favorites_only: bool,
    pub keyword: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TopologySummary {
    pub track_count: usize,
    pub group_bus_count: usize,
    pub return_bus_count: usize,
    pub send_route_count: usize,
    pub has_master_fx: bool,
}

#[derive(Debug, Error)]
pub enum TemplateStudioError {
    #[error("模板名称不能为空")]
    EmptyTemplateName,
    #[error("模板编号不合法：{0}")]
    InvalidTemplateId(String),
    #[error("未找到指定模板：{0}")]
    TemplateNotFound(String),
    #[error("模板速度超出允许范围（40 至 240 BPM）：{0}")]
    InvalidBpmMilli(u32),
    #[error("拍号设置不合法：{numerator}/{denominator}")]
    InvalidTimeSignature { numerator: u8, denominator: u8 },
    #[error("模板版本不受支持（发现 {found:?}，需要 {expected}）")]
    UnsupportedSchemaVersion { found: Option<u32>, expected: u32 },
    #[error("总线路由拓扑异常：{0}")]
    InvalidBusTopology(String),
    #[error("工程构建失败：{0}")]
    ProjectBuild(String),
    #[error("模板数据解析失败：{0}")]
    Serialization(String),
    #[error("读写模板路径失败（{path}）：{message}")]
    Io { path: PathBuf, message: String },
}

pub fn normalize_tags(tags: impl IntoIterator<Item = String>) -> Vec<String> {
    let mut seen = BTreeSet::new();
    let mut out = Vec::new();
    for tag in tags {
        let trimmed = tag.trim();
        if trimmed.is_empty() {
            continue;
        }
        let key = trimmed.to_lowercase();
        if seen.insert(key) {
            out.push(trimmed.to_owned());
            if out.len() >= MAX_TEMPLATE_TAGS {
                break;
            }
        }
    }
    out
}

pub fn validate_template_id(id: &str) -> Result<(), TemplateStudioError> {
    let trimmed = id.trim();
    if trimmed.is_empty()
        || trimmed.len() > 80
        || !trimmed
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '_' || ch == '-')
    {
        return Err(TemplateStudioError::InvalidTemplateId(id.to_owned()));
    }
    Ok(())
}

pub fn slugify_template_id(name: &str, fallback_seq: u64) -> String {
    let mut slug = String::new();
    let mut prev_sep = false;
    for ch in name.chars() {
        if ch.is_ascii_alphanumeric() {
            slug.push(ch.to_ascii_lowercase());
            prev_sep = false;
        } else if (ch == ' ' || ch == '-' || ch == '_') && !prev_sep && !slug.is_empty() {
            slug.push('_');
            prev_sep = true;
        }
    }
    while slug.ends_with('_') {
        slug.pop();
    }
    if slug.is_empty() {
        format!("user_tpl_{fallback_seq}")
    } else {
        let prefix = if slug.len() > 48 {
            &slug[..48]
        } else {
            slug.as_str()
        };
        format!("user_{prefix}_{fallback_seq}")
    }
}
