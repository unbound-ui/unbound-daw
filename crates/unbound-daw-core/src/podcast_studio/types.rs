use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::podcast_studio::chapters::validate_chapters;
use crate::podcast_studio::error::PodcastStudioError;

pub const PODCAST_STUDIO_EXTENSION_KEY: &str = "podcast_studio_v1";
pub const MAX_PODCAST_SPEAKERS: usize = 32;
pub const MAX_PODCAST_CHAPTERS: usize = 512;
pub const MIN_DUGAN_WEIGHT: f64 = 0.25;
pub const MAX_DUGAN_WEIGHT: f64 = 4.0;
pub const MIN_SPEAKER_TARGET_LUFS: f64 = -36.0;
pub const MAX_SPEAKER_TARGET_LUFS: f64 = -6.0;
pub const MIN_SILENCE_THRESHOLD_DBFS: f64 = -90.0;
pub const MAX_SILENCE_THRESHOLD_DBFS: f64 = -6.0;
pub const MAX_CROSSFADE_MS: u16 = 500;
pub const PODCASTING20_CHAPTERS_VERSION: &str = "1.2.0";

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum SpeakerRole {
    Host,
    CoHost,
    Guest,
    Narrator,
    MusicBed,
    Sfx,
}

impl SpeakerRole {
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Host => "主持人",
            Self::CoHost => "联合主持人",
            Self::Guest => "嘉宾",
            Self::Narrator => "旁白",
            Self::MusicBed => "背景配乐",
            Self::Sfx => "音效",
        }
    }

    pub const fn rss_role_tag(self) -> &'static str {
        match self {
            Self::Host => "host",
            Self::CoHost => "co-host",
            Self::Guest => "guest",
            Self::Narrator => "narrator",
            Self::MusicBed => "music",
            Self::Sfx => "sound-effects",
        }
    }

    pub const fn is_dialogue_role(self) -> bool {
        matches!(
            self,
            Self::Host | Self::CoHost | Self::Guest | Self::Narrator
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum PodcastDeliveryStandard {
    ApplePodcastsStereo,
    ApplePodcastsMono,
    AesTd1008Stereo,
    AesTd1008Mono,
    SpotifyPodcast,
}

impl PodcastDeliveryStandard {
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::ApplePodcastsStereo => "Apple Podcasts 立体声（-16 LUFS）",
            Self::ApplePodcastsMono => "Apple Podcasts 单声道（-19 LUFS）",
            Self::AesTd1008Stereo => "AES TD1008 立体声（-16 LUFS）",
            Self::AesTd1008Mono => "AES TD1008 单声道（-19 LUFS）",
            Self::SpotifyPodcast => "Spotify 播客标准（-14 LUFS）",
        }
    }

    pub const fn all() -> [Self; 5] {
        [
            Self::ApplePodcastsStereo,
            Self::ApplePodcastsMono,
            Self::AesTd1008Stereo,
            Self::AesTd1008Mono,
            Self::SpotifyPodcast,
        ]
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpeakerRoleTrack {
    pub track_id: String,
    pub display_name: String,
    pub role: SpeakerRole,
    pub color_slot: u8,
    pub target_lufs: f64,
    pub dugan_weight: f64,
    pub exempt_from_silence_trim: bool,
}

impl SpeakerRoleTrack {
    pub fn validate(&self) -> Result<(), PodcastStudioError> {
        if self.track_id.trim().is_empty() {
            return Err(PodcastStudioError::EmptyField { field: "track_id" });
        }
        if self.display_name.trim().is_empty() {
            return Err(PodcastStudioError::EmptyField {
                field: "display_name",
            });
        }
        if !self.target_lufs.is_finite()
            || !(MIN_SPEAKER_TARGET_LUFS..=MAX_SPEAKER_TARGET_LUFS).contains(&self.target_lufs)
        {
            return Err(PodcastStudioError::InvalidValue {
                field: "target_lufs",
                reason: format!(
                    "目标响度需在 {MIN_SPEAKER_TARGET_LUFS}..={MAX_SPEAKER_TARGET_LUFS} LUFS 范围内"
                ),
            });
        }
        if !self.dugan_weight.is_finite()
            || !(MIN_DUGAN_WEIGHT..=MAX_DUGAN_WEIGHT).contains(&self.dugan_weight)
        {
            return Err(PodcastStudioError::InvalidValue {
                field: "dugan_weight",
                reason: format!(
                    "Dugan 自动混音权重需在 {MIN_DUGAN_WEIGHT}..={MAX_DUGAN_WEIGHT} 范围内"
                ),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EpisodeChapterMarker {
    pub id: String,
    pub title: String,
    pub summary: String,
    pub cover_index: Option<u16>,
    pub start_ms: u64,
    pub end_ms: u64,
    pub link_url: Option<String>,
    pub show_in_toc: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SilenceTrimRule {
    pub threshold_dbfs: f64,
    pub min_silence_ms: u32,
    pub keep_pause_ms: u32,
    pub crossfade_ms: u16,
    pub trim_breath_peaks: bool,
}

impl Default for SilenceTrimRule {
    fn default() -> Self {
        Self {
            threshold_dbfs: -42.0,
            min_silence_ms: 600,
            keep_pause_ms: 180,
            crossfade_ms: 15,
            trim_breath_peaks: false,
        }
    }
}

impl SilenceTrimRule {
    pub fn validate(&self) -> Result<(), PodcastStudioError> {
        if !self.threshold_dbfs.is_finite()
            || !(MIN_SILENCE_THRESHOLD_DBFS..=MAX_SILENCE_THRESHOLD_DBFS)
                .contains(&self.threshold_dbfs)
        {
            return Err(PodcastStudioError::InvalidValue {
                field: "threshold_dbfs",
                reason: format!(
                    "静音门限需在 {MIN_SILENCE_THRESHOLD_DBFS}..={MAX_SILENCE_THRESHOLD_DBFS} dBFS 范围内"
                ),
            });
        }
        if self.min_silence_ms == 0 {
            return Err(PodcastStudioError::InvalidValue {
                field: "min_silence_ms",
                reason: "最短静音时长必须大于 0 毫秒".to_string(),
            });
        }
        if self.keep_pause_ms > self.min_silence_ms {
            return Err(PodcastStudioError::InvalidValue {
                field: "keep_pause_ms",
                reason: "保留停顿时长不能超过最短静音时长".to_string(),
            });
        }
        if self.crossfade_ms > MAX_CROSSFADE_MS {
            return Err(PodcastStudioError::InvalidValue {
                field: "crossfade_ms",
                reason: format!("交叉淡化时长不能超过 {MAX_CROSSFADE_MS} 毫秒"),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SilenceCutWindow {
    pub start_ms: u64,
    pub end_ms: u64,
    pub exempt: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct DialogueCutSegment {
    pub source_start_ms: u64,
    pub source_end_ms: u64,
    pub edited_start_ms: u64,
    pub edited_end_ms: u64,
    pub fade_in_ms: u16,
    pub fade_out_ms: u16,
}

impl DialogueCutSegment {
    pub const fn duration_ms(&self) -> u64 {
        self.source_end_ms.saturating_sub(self.source_start_ms)
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct NonDestructiveEditList {
    pub source_duration_ms: u64,
    pub edited_duration_ms: u64,
    pub segments: Vec<DialogueCutSegment>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CoverAssetRef {
    pub asset_uri: String,
    pub mime_type: String,
    pub width_px: u32,
    pub height_px: u32,
    pub alt_text: String,
}

impl CoverAssetRef {
    pub fn validate(&self) -> Result<(), PodcastStudioError> {
        if self.asset_uri.trim().is_empty() {
            return Err(PodcastStudioError::EmptyField {
                field: "cover_catalog.asset_uri",
            });
        }
        if self.mime_type.trim().is_empty() {
            return Err(PodcastStudioError::EmptyField {
                field: "cover_catalog.mime_type",
            });
        }
        if self.width_px == 0 || self.height_px == 0 {
            return Err(PodcastStudioError::InvalidValue {
                field: "cover_catalog.dimensions",
                reason: "封面宽高必须大于 0 像素".to_string(),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PodcastStudioDocument {
    pub show_title: String,
    pub episode_title: String,
    pub author: String,
    pub language_tag: String,
    pub delivery_standard: PodcastDeliveryStandard,
    pub speakers: Vec<SpeakerRoleTrack>,
    pub chapters: Vec<EpisodeChapterMarker>,
    pub trim_rule: SilenceTrimRule,
    pub edit_list: NonDestructiveEditList,
    pub cover_catalog: BTreeMap<u16, CoverAssetRef>,
}

impl PodcastStudioDocument {
    pub fn validate(&self) -> Result<(), PodcastStudioError> {
        if self.show_title.trim().is_empty() {
            return Err(PodcastStudioError::EmptyField {
                field: "show_title",
            });
        }
        if self.episode_title.trim().is_empty() {
            return Err(PodcastStudioError::EmptyField {
                field: "episode_title",
            });
        }
        if self.author.trim().is_empty() {
            return Err(PodcastStudioError::EmptyField { field: "author" });
        }
        if self.language_tag.trim().is_empty() {
            return Err(PodcastStudioError::EmptyField {
                field: "language_tag",
            });
        }
        if self.speakers.len() > MAX_PODCAST_SPEAKERS {
            return Err(PodcastStudioError::InvalidValue {
                field: "speakers",
                reason: format!("说话人轨道数量不能超过 {MAX_PODCAST_SPEAKERS}"),
            });
        }

        let mut seen_tracks = BTreeSet::new();
        for speaker in &self.speakers {
            speaker.validate()?;
            if !seen_tracks.insert(speaker.track_id.as_str()) {
                return Err(PodcastStudioError::DuplicateSpeakerTrackId {
                    track_id: speaker.track_id.clone(),
                });
            }
        }

        for asset in self.cover_catalog.values() {
            asset.validate()?;
        }

        self.trim_rule.validate()?;
        self.edit_list.validate()?;
        validate_chapters(&self.chapters, &self.cover_catalog)?;
        Ok(())
    }

    pub fn effective_duration_ms(&self) -> u64 {
        if self.edit_list.edited_duration_ms > 0 {
            return self.edit_list.edited_duration_ms;
        }
        self.chapters
            .iter()
            .map(|chapter| chapter.end_ms)
            .max()
            .unwrap_or(0)
    }

    pub fn effective_chapters(&self) -> Vec<EpisodeChapterMarker> {
        if self.edit_list.source_duration_ms == 0 && self.edit_list.segments.is_empty() {
            return self.chapters.clone();
        }
        self.remap_chapters_after_edit()
    }
}

pub(crate) fn validate_http_url(field: &'static str, url: &str) -> Result<(), PodcastStudioError> {
    let trimmed = url.trim();
    if trimmed.is_empty() {
        return Err(PodcastStudioError::EmptyField { field });
    }
    let has_valid_scheme = trimmed.starts_with("https:") || trimmed.starts_with("http:");
    let has_authority = trimmed
        .split_once(':')
        .map(|(_, rest)| rest.len() > 2 && rest.as_bytes().starts_with(b"//"))
        .unwrap_or(false);
    if !has_valid_scheme || !has_authority {
        return Err(PodcastStudioError::InvalidUrl {
            field,
            url: url.to_string(),
        });
    }
    Ok(())
}
