use std::collections::{BTreeMap, BTreeSet};

use super::error::MarketplaceError;
use super::manifest::validate_listing;

pub const TEMPLATE_MARKETPLACE_EXT_KEY: &str = "template_marketplace_v1";

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum TemplateLicenseTier {
    Free,
    Educational,
    Pro,
    Studio,
}

impl TemplateLicenseTier {
    #[must_use]
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Free => "免费版",
            Self::Educational => "教育版",
            Self::Pro => "专业版",
            Self::Studio => "工作室版",
        }
    }

    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::Free => "free",
            Self::Educational => "educational",
            Self::Pro => "pro",
            Self::Studio => "studio",
        }
    }

    #[must_use]
    pub fn from_code(code: &str) -> Option<Self> {
        match code {
            "free" => Some(Self::Free),
            "educational" => Some(Self::Educational),
            "pro" => Some(Self::Pro),
            "studio" => Some(Self::Studio),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum TemplateCategory {
    PopElectronic,
    OrchestralFilm,
    RockAcoustic,
    PodcastBroadcast,
    MixingMastering,
    ImmersiveSpatial,
}

impl TemplateCategory {
    #[must_use]
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::PopElectronic => "流行与电子",
            Self::OrchestralFilm => "管弦与影视",
            Self::RockAcoustic => "摇滚与原声",
            Self::PodcastBroadcast => "播客与广播",
            Self::MixingMastering => "混音与母带",
            Self::ImmersiveSpatial => "沉浸与空间音频",
        }
    }

    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::PopElectronic => "pop_electronic",
            Self::OrchestralFilm => "orchestral_film",
            Self::RockAcoustic => "rock_acoustic",
            Self::PodcastBroadcast => "podcast_broadcast",
            Self::MixingMastering => "mixing_mastering",
            Self::ImmersiveSpatial => "immersive_spatial",
        }
    }

    #[must_use]
    pub fn from_code(code: &str) -> Option<Self> {
        match code {
            "pop_electronic" => Some(Self::PopElectronic),
            "orchestral_film" => Some(Self::OrchestralFilm),
            "rock_acoustic" => Some(Self::RockAcoustic),
            "podcast_broadcast" => Some(Self::PodcastBroadcast),
            "mixing_mastering" => Some(Self::MixingMastering),
            "immersive_spatial" => Some(Self::ImmersiveSpatial),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum InstallState {
    Available,
    Queued,
    Downloading,
    Verifying,
    Installed,
    UpdateAvailable,
    VerificationFailed,
}

impl InstallState {
    #[must_use]
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Available => "可安装",
            Self::Queued => "排队中",
            Self::Downloading => "下载中",
            Self::Verifying => "校验中",
            Self::Installed => "已安装",
            Self::UpdateAvailable => "有可用更新",
            Self::VerificationFailed => "校验失败",
        }
    }

    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::Available => "available",
            Self::Queued => "queued",
            Self::Downloading => "downloading",
            Self::Verifying => "verifying",
            Self::Installed => "installed",
            Self::UpdateAvailable => "update_available",
            Self::VerificationFailed => "verification_failed",
        }
    }

    #[must_use]
    pub fn from_code(code: &str) -> Option<Self> {
        match code {
            "available" => Some(Self::Available),
            "queued" => Some(Self::Queued),
            "downloading" => Some(Self::Downloading),
            "verifying" => Some(Self::Verifying),
            "installed" => Some(Self::Installed),
            "update_available" => Some(Self::UpdateAvailable),
            "verification_failed" => Some(Self::VerificationFailed),
            _ => None,
        }
    }

    #[must_use]
    pub const fn can_transition_to(self, next: Self) -> bool {
        match (self, next) {
            (Self::Available, Self::Queued)
            | (Self::Queued, Self::Downloading | Self::Available)
            | (Self::Downloading, Self::Verifying | Self::VerificationFailed | Self::Available)
            | (Self::Verifying, Self::Installed | Self::VerificationFailed)
            | (Self::Installed, Self::UpdateAvailable | Self::Available)
            | (Self::UpdateAvailable, Self::Queued | Self::Installed | Self::Available)
            | (Self::VerificationFailed, Self::Queued | Self::Available) => true,
            _ => false,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TemplateDependency {
    pub id: String,
    pub display_name: String,
    pub min_version: String,
    pub required: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TemplateListing {
    pub id: String,
    pub slug: String,
    pub title: String,
    pub author: String,
    pub category: TemplateCategory,
    pub license: TemplateLicenseTier,
    pub price_cents_usd: u32,
    pub track_count: u16,
    pub bpm: u16,
    pub min_app_version: String,
    pub package_version: String,
    pub archive_bytes: u64,
    pub sha256_hex: String,
    pub tags: BTreeSet<String>,
    pub dependencies: Vec<TemplateDependency>,
    pub rating_milli: u16,
    pub download_count: u64,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CatalogIndex {
    pub revision: u64,
    entries: BTreeMap<String, TemplateListing>,
    category_index: BTreeMap<TemplateCategory, BTreeSet<String>>,
    tag_index: BTreeMap<String, BTreeSet<String>>,
}

impl CatalogIndex {
    #[must_use]
    pub fn new(revision: u64) -> Self {
        Self {
            revision,
            entries: BTreeMap::new(),
            category_index: BTreeMap::new(),
            tag_index: BTreeMap::new(),
        }
    }

    pub fn upsert(&mut self, listing: TemplateListing) -> Result<(), MarketplaceError> {
        validate_listing(&listing)?;
        let id = listing.id.clone();
        if self.entries.contains_key(&id) {
            self.remove(&id);
        }
        self.category_index
            .entry(listing.category)
            .or_default()
            .insert(id.clone());
        for tag in &listing.tags {
            self.tag_index
                .entry(tag.clone())
                .or_default()
                .insert(id.clone());
        }
        self.entries.insert(id, listing);
        Ok(())
    }

    pub fn remove(&mut self, id: &str) -> Option<TemplateListing> {
        let removed = self.entries.remove(id)?;
        if let Some(bucket) = self.category_index.get_mut(&removed.category) {
            bucket.remove(id);
            if bucket.is_empty() {
                self.category_index.remove(&removed.category);
            }
        }
        for tag in &removed.tags {
            if let Some(bucket) = self.tag_index.get_mut(tag) {
                bucket.remove(id);
                if bucket.is_empty() {
                    self.tag_index.remove(tag);
                }
            }
        }
        Some(removed)
    }

    #[must_use]
    pub fn get(&self, id: &str) -> Option<&TemplateListing> {
        self.entries.get(id)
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
    pub fn ids_in_category(&self, category: TemplateCategory) -> Vec<String> {
        self.category_index
            .get(&category)
            .map(|set| set.iter().cloned().collect())
            .unwrap_or_default()
    }

    #[must_use]
    pub fn ids_with_tag(&self, tag: &str) -> Vec<String> {
        self.tag_index
            .get(tag)
            .map(|set| set.iter().cloned().collect())
            .unwrap_or_default()
    }

    #[must_use]
    pub fn all_listings(&self) -> Vec<TemplateListing> {
        self.entries.values().cloned().collect()
    }
}
