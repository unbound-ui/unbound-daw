use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::model::Project;
use crate::project_archive::error::ProjectArchiveError;

pub const PROJECT_ARCHIVE_METADATA_KEY: &str = "m8_project_archive_metadata";
pub const MAX_METADATA_TEXT_LEN: usize = 256;
pub const MAX_PRODUCTION_NOTES_LEN: usize = 16_384;
pub const MAX_CUSTOM_TAGS: usize = 32;
pub const MAX_CUSTOM_TAG_LEN: usize = 64;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectArchiveMetadata {
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub producer: String,
    #[serde(default)]
    pub key_signature: String,
    #[serde(default)]
    pub bpm_summary: String,
    #[serde(default)]
    pub copyright: String,
    #[serde(default)]
    pub isrc: String,
    #[serde(default)]
    pub custom_tags: Vec<String>,
    #[serde(default)]
    pub production_notes: String,
    #[serde(default)]
    pub archived_at_unix_secs: Option<u64>,
    #[serde(flatten)]
    pub extra_fields: BTreeMap<String, serde_json::Value>,
}

impl ProjectArchiveMetadata {
    pub fn from_project_defaults(project: &Project) -> Self {
        let bpm_milli = project.timebase.bpm_milli().get();
        let bpm_whole = bpm_milli / 1_000;
        let bpm_frac = (bpm_milli % 1_000) / 10;
        let bpm_summary = if bpm_frac == 0 {
            format!("{bpm_whole} BPM")
        } else {
            format!("{bpm_whole}.{bpm_frac:02} BPM")
        };
        Self {
            title: project.name.as_str().to_owned(),
            author: String::new(),
            producer: String::new(),
            key_signature: String::new(),
            bpm_summary,
            copyright: String::new(),
            isrc: String::new(),
            custom_tags: Vec::new(),
            production_notes: String::new(),
            archived_at_unix_secs: None,
            extra_fields: BTreeMap::new(),
        }
    }

    pub fn normalized(&self) -> Self {
        let mut seen = BTreeSet::new();
        let mut normalized_tags = Vec::new();
        for tag in &self.custom_tags {
            let trimmed = tag.trim();
            if !trimmed.is_empty() && seen.insert(trimmed.to_lowercase()) {
                normalized_tags.push(trimmed.to_owned());
            }
        }
        Self {
            title: self.title.trim().to_owned(),
            author: self.author.trim().to_owned(),
            producer: self.producer.trim().to_owned(),
            key_signature: self.key_signature.trim().to_owned(),
            bpm_summary: self.bpm_summary.trim().to_owned(),
            copyright: self.copyright.trim().to_owned(),
            isrc: self.isrc.trim().to_owned(),
            custom_tags: normalized_tags,
            production_notes: self.production_notes.trim_end().to_owned(),
            archived_at_unix_secs: self.archived_at_unix_secs,
            extra_fields: self.extra_fields.clone(),
        }
    }

    pub fn validate(&self) -> Result<(), ProjectArchiveError> {
        let short_fields = [
            ("title", self.title.as_str()),
            ("author", self.author.as_str()),
            ("producer", self.producer.as_str()),
            ("key_signature", self.key_signature.as_str()),
            ("bpm_summary", self.bpm_summary.as_str()),
            ("copyright", self.copyright.as_str()),
            ("isrc", self.isrc.as_str()),
        ];
        for (field, value) in short_fields {
            if value.chars().count() > MAX_METADATA_TEXT_LEN {
                return Err(ProjectArchiveError::InvalidMetadata {
                    field: field.to_owned(),
                    reason: format!("exceeds maximum length of {MAX_METADATA_TEXT_LEN} characters"),
                });
            }
        }
        if self.production_notes.chars().count() > MAX_PRODUCTION_NOTES_LEN {
            return Err(ProjectArchiveError::InvalidMetadata {
                field: "production_notes".to_owned(),
                reason: format!("exceeds maximum length of {MAX_PRODUCTION_NOTES_LEN} characters"),
            });
        }
        if self.custom_tags.len() > MAX_CUSTOM_TAGS {
            return Err(ProjectArchiveError::InvalidMetadata {
                field: "custom_tags".to_owned(),
                reason: format!("exceeds maximum of {MAX_CUSTOM_TAGS} tags"),
            });
        }
        for tag in &self.custom_tags {
            if tag.trim().chars().count() > MAX_CUSTOM_TAG_LEN {
                return Err(ProjectArchiveError::InvalidMetadata {
                    field: "custom_tags".to_owned(),
                    reason: format!(
                        "tag exceeds maximum length of {MAX_CUSTOM_TAG_LEN} characters"
                    ),
                });
            }
        }
        Ok(())
    }

    pub fn is_empty(&self) -> bool {
        self.title.trim().is_empty()
            && self.author.trim().is_empty()
            && self.producer.trim().is_empty()
            && self.key_signature.trim().is_empty()
            && self.bpm_summary.trim().is_empty()
            && self.copyright.trim().is_empty()
            && self.isrc.trim().is_empty()
            && self.custom_tags.is_empty()
            && self.production_notes.trim().is_empty()
    }
}

pub fn load_project_archive_metadata(
    project: &Project,
) -> Result<ProjectArchiveMetadata, ProjectArchiveError> {
    let Some(raw) = project.extra_fields.get(PROJECT_ARCHIVE_METADATA_KEY) else {
        return Ok(ProjectArchiveMetadata::from_project_defaults(project));
    };
    let mut parsed: ProjectArchiveMetadata = serde_json::from_value(raw.clone())?;
    if parsed.title.trim().is_empty() {
        parsed.title = project.name.as_str().to_owned();
    }
    if parsed.bpm_summary.trim().is_empty() {
        parsed.bpm_summary = ProjectArchiveMetadata::from_project_defaults(project).bpm_summary;
    }
    parsed.validate()?;
    Ok(parsed)
}

pub fn store_project_archive_metadata(
    project: &mut Project,
    metadata: &ProjectArchiveMetadata,
) -> Result<(), ProjectArchiveError> {
    let normalized = metadata.normalized();
    normalized.validate()?;
    let serialized = serde_json::to_value(normalized)?;
    project
        .extra_fields
        .insert(PROJECT_ARCHIVE_METADATA_KEY.to_owned(), serialized);
    Ok(())
}
