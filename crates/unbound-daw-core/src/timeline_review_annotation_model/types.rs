use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use thiserror::Error;

pub const ANNOTATION_SCHEMA_VERSION: u32 = 1;
pub const MAX_ANNOTATIONS_PER_DOC: usize = 4096;
pub const MAX_REPLIES_PER_THREAD: usize = 128;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum AnnotationCategory {
    Timing,
    Pitch,
    Dynamics,
    Tone,
    Articulation,
    Arrangement,
    Praise,
    General,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum AnnotationStatus {
    Open,
    Acknowledged,
    Resolved,
    Archived,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum AnchorScope {
    Global,
    Track {
        track_index: u16,
    },
    Region {
        track_index: u16,
        region_id_hash: u64,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct TimelineAnchor {
    pub start_sample: u64,
    pub end_sample: u64,
    pub bar_index: u32,
    pub beat_milli: u32,
    pub scope: AnchorScope,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnnotationReply {
    pub reply_id: String,
    pub author_id: String,
    pub author_is_instructor: bool,
    pub created_at_epoch_s: u64,
    pub body: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TimelineAnnotation {
    pub annotation_id: String,
    pub anchor: TimelineAnchor,
    pub author_id: String,
    pub author_is_instructor: bool,
    pub category: AnnotationCategory,
    pub status: AnnotationStatus,
    pub severity_level: u8,
    pub quick_stamp_code: Option<String>,
    pub message: String,
    pub created_at_epoch_s: u64,
    pub updated_at_epoch_s: u64,
    pub tags: BTreeSet<String>,
    pub replies: Vec<AnnotationReply>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnnotationDocument {
    pub schema_version: u32,
    pub assignment_id: String,
    pub submission_id: String,
    pub sample_rate_hz: u32,
    pub annotations: BTreeMap<String, TimelineAnnotation>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AnnotationDiffSummary {
    pub added_ids: BTreeSet<String>,
    pub removed_ids: BTreeSet<String>,
    pub modified_ids: BTreeSet<String>,
    pub newly_resolved_ids: BTreeSet<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub enum AnnotationModelError {
    #[error("标识符不能为空")]
    EmptyIdentifier,
    #[error("不支持的批注文档版本号：{0}")]
    InvalidSchemaVersion(u32),
    #[error("无效的采样率：{0} Hz")]
    InvalidSampleRate(u32),
    #[error("无效的锚点采样区间：起始 {start_sample} 大于结束 {end_sample}")]
    InvalidAnchorRange { start_sample: u64, end_sample: u64 },
    #[error("无效的严重程度等级：{0}（允许范围 0..=5）")]
    InvalidSeverity(u8),
    #[error("批注数量超过文档上限：{0}")]
    DocumentLimitExceeded(usize),
    #[error("线程回复数量超过上限：{0}")]
    ReplyLimitExceeded(usize),
    #[error("批注标识符重复：{0}")]
    DuplicateAnnotation(String),
    #[error("未找到指定批注：{0}")]
    UnknownAnnotation(String),
    #[error("非法批注状态迁移：{from:?} -> {to:?}")]
    InvalidStatusTransition {
        from: AnnotationStatus,
        to: AnnotationStatus,
    },
    #[error("批注 JSON 格式无效：{0}")]
    MalformedJson(String),
}

fn validate_non_empty_id(value: &str) -> Result<(), AnnotationModelError> {
    if value.trim().is_empty() {
        return Err(AnnotationModelError::EmptyIdentifier);
    }
    Ok(())
}

fn validate_reply(reply: &AnnotationReply) -> Result<(), AnnotationModelError> {
    validate_non_empty_id(&reply.reply_id)?;
    validate_non_empty_id(&reply.author_id)?;
    Ok(())
}

fn validate_annotation_item(item: &TimelineAnnotation) -> Result<(), AnnotationModelError> {
    validate_non_empty_id(&item.annotation_id)?;
    validate_non_empty_id(&item.author_id)?;
    if item.anchor.end_sample < item.anchor.start_sample {
        return Err(AnnotationModelError::InvalidAnchorRange {
            start_sample: item.anchor.start_sample,
            end_sample: item.anchor.end_sample,
        });
    }
    if item.severity_level > 5 {
        return Err(AnnotationModelError::InvalidSeverity(item.severity_level));
    }
    if item.replies.len() > MAX_REPLIES_PER_THREAD {
        return Err(AnnotationModelError::ReplyLimitExceeded(item.replies.len()));
    }
    for reply in &item.replies {
        validate_reply(reply)?;
    }
    Ok(())
}

fn is_valid_status_transition(from: AnnotationStatus, to: AnnotationStatus) -> bool {
    matches!(
        (from, to),
        (AnnotationStatus::Open, AnnotationStatus::Acknowledged)
            | (AnnotationStatus::Open, AnnotationStatus::Resolved)
            | (AnnotationStatus::Open, AnnotationStatus::Archived)
            | (AnnotationStatus::Acknowledged, AnnotationStatus::Open)
            | (AnnotationStatus::Acknowledged, AnnotationStatus::Resolved)
            | (AnnotationStatus::Acknowledged, AnnotationStatus::Archived)
            | (AnnotationStatus::Resolved, AnnotationStatus::Open)
            | (AnnotationStatus::Resolved, AnnotationStatus::Archived)
            | (AnnotationStatus::Archived, AnnotationStatus::Open)
    )
}

impl AnnotationDocument {
    pub fn validate(&self) -> Result<(), AnnotationModelError> {
        if self.schema_version != ANNOTATION_SCHEMA_VERSION {
            return Err(AnnotationModelError::InvalidSchemaVersion(
                self.schema_version,
            ));
        }
        validate_non_empty_id(&self.assignment_id)?;
        validate_non_empty_id(&self.submission_id)?;
        if self.sample_rate_hz == 0 {
            return Err(AnnotationModelError::InvalidSampleRate(self.sample_rate_hz));
        }
        if self.annotations.len() > MAX_ANNOTATIONS_PER_DOC {
            return Err(AnnotationModelError::DocumentLimitExceeded(
                self.annotations.len(),
            ));
        }
        for (key, item) in &self.annotations {
            validate_non_empty_id(key)?;
            validate_annotation_item(item)?;
            if key != &item.annotation_id {
                return Err(AnnotationModelError::MalformedJson(format!(
                    "批注映射键 {key} 与 annotation_id {} 不一致",
                    item.annotation_id
                )));
            }
        }
        Ok(())
    }

    pub fn insert_annotation(
        &mut self,
        item: TimelineAnnotation,
    ) -> Result<(), AnnotationModelError> {
        if self.annotations.len() >= MAX_ANNOTATIONS_PER_DOC {
            return Err(AnnotationModelError::DocumentLimitExceeded(
                self.annotations.len() + 1,
            ));
        }
        validate_annotation_item(&item)?;
        if self.annotations.contains_key(&item.annotation_id) {
            return Err(AnnotationModelError::DuplicateAnnotation(
                item.annotation_id,
            ));
        }
        self.annotations.insert(item.annotation_id.clone(), item);
        Ok(())
    }

    pub fn append_reply(
        &mut self,
        annotation_id: &str,
        reply: AnnotationReply,
    ) -> Result<(), AnnotationModelError> {
        validate_non_empty_id(annotation_id)?;
        validate_reply(&reply)?;
        let item = self
            .annotations
            .get_mut(annotation_id)
            .ok_or_else(|| AnnotationModelError::UnknownAnnotation(annotation_id.to_string()))?;
        if item.replies.len() >= MAX_REPLIES_PER_THREAD {
            return Err(AnnotationModelError::ReplyLimitExceeded(
                item.replies.len() + 1,
            ));
        }
        item.updated_at_epoch_s = item.updated_at_epoch_s.max(reply.created_at_epoch_s);
        item.replies.push(reply);
        Ok(())
    }

    pub fn set_status(
        &mut self,
        annotation_id: &str,
        next: AnnotationStatus,
        updated_at_epoch_s: u64,
    ) -> Result<(), AnnotationModelError> {
        validate_non_empty_id(annotation_id)?;
        let item = self
            .annotations
            .get_mut(annotation_id)
            .ok_or_else(|| AnnotationModelError::UnknownAnnotation(annotation_id.to_string()))?;
        if !is_valid_status_transition(item.status, next) {
            return Err(AnnotationModelError::InvalidStatusTransition {
                from: item.status,
                to: next,
            });
        }
        item.status = next;
        item.updated_at_epoch_s = updated_at_epoch_s;
        Ok(())
    }

    pub fn query_range(
        &self,
        start_sample: u64,
        end_sample: u64,
        category: Option<AnnotationCategory>,
        only_open: bool,
    ) -> Vec<&TimelineAnnotation> {
        if end_sample < start_sample {
            return Vec::new();
        }
        let mut results: Vec<&TimelineAnnotation> = self
            .annotations
            .values()
            .filter(|item| {
                item.anchor.start_sample <= end_sample && item.anchor.end_sample >= start_sample
            })
            .filter(|item| category.is_none_or(|expected| item.category == expected))
            .filter(|item| !only_open || item.status == AnnotationStatus::Open)
            .collect();
        results.sort_by(|left, right| {
            left.anchor
                .start_sample
                .cmp(&right.anchor.start_sample)
                .then_with(|| left.anchor.end_sample.cmp(&right.anchor.end_sample))
                .then_with(|| left.annotation_id.cmp(&right.annotation_id))
        });
        results
    }

    pub fn diff_against(&self, previous: &Self) -> AnnotationDiffSummary {
        let mut added_ids = BTreeSet::new();
        let mut removed_ids = BTreeSet::new();
        let mut modified_ids = BTreeSet::new();
        let mut newly_resolved_ids = BTreeSet::new();

        for (id, current) in &self.annotations {
            match previous.annotations.get(id) {
                None => {
                    added_ids.insert(id.clone());
                }
                Some(prev) => {
                    if current != prev {
                        modified_ids.insert(id.clone());
                    }
                    if current.status == AnnotationStatus::Resolved
                        && prev.status != AnnotationStatus::Resolved
                    {
                        newly_resolved_ids.insert(id.clone());
                    }
                }
            }
        }

        for id in previous.annotations.keys() {
            if !self.annotations.contains_key(id) {
                removed_ids.insert(id.clone());
            }
        }

        AnnotationDiffSummary {
            added_ids,
            removed_ids,
            modified_ids,
            newly_resolved_ids,
        }
    }
}
