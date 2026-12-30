use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use super::error::AdCaptionModelError;

pub const AD_CAPTION_SCHEMA_VERSION: u32 = 1;
pub const AD_CAPTION_EXTRA_FIELD_KEY: &str = "audio_description_caption_model_v1";
pub const MAX_CAPTION_CUES: usize = 4096;
pub const MAX_SPEAKER_ROLES: usize = 64;
pub const DEFAULT_MAX_CPS: f32 = 20.0;
pub const DEFAULT_MIN_CUE_DURATION_MS: u32 = 800;
pub const DEFAULT_MAX_CUE_DURATION_MS: u32 = 7000;
pub const DEFAULT_MIN_GAP_MS: u32 = 80;
pub const DEFAULT_MAX_WPM: f32 = 180.0;
pub const MIN_DUCKING_DB: f32 = -30.0;
pub const MAX_DUCKING_DB: f32 = 0.0;
pub const MAX_FRAME_RATE_FPS: f32 = 240.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum CaptionTrackKind {
    AudioDescription,
    SdhCaption,
    DialogueTranscript,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum CueSemanticTag {
    Dialogue,
    AudioDescriptionNarration,
    SoundEffect,
    MusicMood,
    OffScreenSpeaker,
    SilenceCue,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum CaptionExportFormat {
    WebVtt,
    SubRipSrt,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum CueComplianceIssueKind {
    ExceedsMaxCps,
    DurationTooShort,
    DurationTooLong,
    OverlapWithNextCue,
    InsufficientGap,
    EmptyCueText,
    MissingSpeakerLabel,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CaptionCompliancePolicy {
    pub max_chars_per_sec: f32,
    pub max_words_per_min: f32,
    pub min_duration_ms: u32,
    pub max_duration_ms: u32,
    pub min_gap_ms: u32,
    pub require_speaker_for_sdh: bool,
    pub allow_same_track_overlap: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CaptionCueEntry {
    pub cue_id: u64,
    pub track_kind: CaptionTrackKind,
    pub semantic_tag: CueSemanticTag,
    pub speaker_id: String,
    pub start_ms: u64,
    pub end_ms: u64,
    pub text: String,
    pub ad_ducking_db: f32,
    pub locked: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CueComplianceIssue {
    pub cue_id: u64,
    pub kind: CueComplianceIssueKind,
    pub measured_value: f32,
    pub limit_value: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CaptionComplianceReport {
    pub total_cues: usize,
    pub compliant_cues: usize,
    pub peak_cps: f32,
    pub issues: Vec<CueComplianceIssue>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AudioDescriptionCaptionProject {
    pub schema_version: u32,
    pub language_bcp47: String,
    pub frame_rate_fps: f32,
    pub policy: CaptionCompliancePolicy,
    pub speaker_display_names: BTreeMap<String, String>,
    pub cues: BTreeMap<u64, CaptionCueEntry>,
    pub muted_tags: BTreeSet<CueSemanticTag>,
}

impl CaptionCompliancePolicy {
    pub fn broadcast_default() -> Self {
        Self {
            max_chars_per_sec: DEFAULT_MAX_CPS,
            max_words_per_min: DEFAULT_MAX_WPM,
            min_duration_ms: DEFAULT_MIN_CUE_DURATION_MS,
            max_duration_ms: DEFAULT_MAX_CUE_DURATION_MS,
            min_gap_ms: DEFAULT_MIN_GAP_MS,
            require_speaker_for_sdh: true,
            allow_same_track_overlap: false,
        }
    }

    pub fn validate(&self) -> Result<(), AdCaptionModelError> {
        if !self.max_chars_per_sec.is_finite() || self.max_chars_per_sec <= 0.0 {
            return Err(AdCaptionModelError::InvalidPolicyBounds);
        }
        if !self.max_words_per_min.is_finite() || self.max_words_per_min <= 0.0 {
            return Err(AdCaptionModelError::InvalidPolicyBounds);
        }
        if self.min_duration_ms == 0 || self.min_duration_ms > self.max_duration_ms {
            return Err(AdCaptionModelError::InvalidPolicyBounds);
        }
        Ok(())
    }
}

pub(crate) fn validate_cue_fields(cue: &CaptionCueEntry) -> Result<(), AdCaptionModelError> {
    if cue.start_ms >= cue.end_ms {
        return Err(AdCaptionModelError::InvalidTimeSpan {
            start_ms: cue.start_ms,
            end_ms: cue.end_ms,
        });
    }
    if !cue.ad_ducking_db.is_finite()
        || !(MIN_DUCKING_DB..=MAX_DUCKING_DB).contains(&cue.ad_ducking_db)
    {
        return Err(AdCaptionModelError::InvalidDuckingDb);
    }
    Ok(())
}

impl AudioDescriptionCaptionProject {
    pub fn new(
        language_bcp47: impl Into<String>,
        frame_rate_fps: f32,
    ) -> Result<Self, AdCaptionModelError> {
        let language = language_bcp47.into();
        if language.trim().is_empty() {
            return Err(AdCaptionModelError::EmptyLanguageTag);
        }
        if !frame_rate_fps.is_finite()
            || frame_rate_fps <= 0.0
            || frame_rate_fps > MAX_FRAME_RATE_FPS
        {
            return Err(AdCaptionModelError::InvalidFrameRate);
        }
        Ok(Self {
            schema_version: AD_CAPTION_SCHEMA_VERSION,
            language_bcp47: language,
            frame_rate_fps,
            policy: CaptionCompliancePolicy::broadcast_default(),
            speaker_display_names: BTreeMap::new(),
            cues: BTreeMap::new(),
            muted_tags: BTreeSet::new(),
        })
    }

    pub fn register_speaker(
        &mut self,
        speaker_id: impl Into<String>,
        display_name: impl Into<String>,
    ) -> Result<(), AdCaptionModelError> {
        let id = speaker_id.into();
        let name = display_name.into();
        if !self.speaker_display_names.contains_key(&id)
            && self.speaker_display_names.len() >= MAX_SPEAKER_ROLES
        {
            return Err(AdCaptionModelError::TooManySpeakers {
                count: self.speaker_display_names.len() + 1,
                max: MAX_SPEAKER_ROLES,
            });
        }
        self.speaker_display_names.insert(id, name);
        Ok(())
    }

    pub fn upsert_cue(&mut self, cue: CaptionCueEntry) -> Result<(), AdCaptionModelError> {
        validate_cue_fields(&cue)?;
        if !self.cues.contains_key(&cue.cue_id) && self.cues.len() >= MAX_CAPTION_CUES {
            return Err(AdCaptionModelError::TooManyCues {
                count: self.cues.len() + 1,
                max: MAX_CAPTION_CUES,
            });
        }
        self.cues.insert(cue.cue_id, cue);
        Ok(())
    }

    pub fn remove_cue(&mut self, cue_id: u64) -> Result<CaptionCueEntry, AdCaptionModelError> {
        self.cues
            .remove(&cue_id)
            .ok_or(AdCaptionModelError::CueNotFound(cue_id))
    }

    pub(crate) fn validate_structure(&self) -> Result<(), AdCaptionModelError> {
        if self.schema_version != AD_CAPTION_SCHEMA_VERSION {
            return Err(AdCaptionModelError::UnsupportedSchemaVersion {
                expected: AD_CAPTION_SCHEMA_VERSION,
                actual: self.schema_version,
            });
        }
        if self.language_bcp47.trim().is_empty() {
            return Err(AdCaptionModelError::EmptyLanguageTag);
        }
        if !self.frame_rate_fps.is_finite()
            || self.frame_rate_fps <= 0.0
            || self.frame_rate_fps > MAX_FRAME_RATE_FPS
        {
            return Err(AdCaptionModelError::InvalidFrameRate);
        }
        self.policy.validate()?;
        if self.speaker_display_names.len() > MAX_SPEAKER_ROLES {
            return Err(AdCaptionModelError::TooManySpeakers {
                count: self.speaker_display_names.len(),
                max: MAX_SPEAKER_ROLES,
            });
        }
        if self.cues.len() > MAX_CAPTION_CUES {
            return Err(AdCaptionModelError::TooManyCues {
                count: self.cues.len(),
                max: MAX_CAPTION_CUES,
            });
        }
        for cue in self.cues.values() {
            validate_cue_fields(cue)?;
        }
        Ok(())
    }
}
