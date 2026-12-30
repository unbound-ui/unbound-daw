use std::collections::BTreeMap;

use crate::session_merge_review::error::SessionMergeReviewError;
use crate::session_merge_review::types::{
    AnnotationId, MAX_REVIEW_ANNOTATIONS, NewReviewAnnotation, ReviewAnnotation, ReviewCategory,
    ReviewFilterQuery, ReviewProgressSummary, ReviewStatus, SESSION_REVIEW_SCHEMA_VERSION,
    SessionReviewDocument,
};

impl SessionReviewDocument {
    pub fn new() -> Self {
        Self {
            schema_version: SESSION_REVIEW_SCHEMA_VERSION,
            annotations: BTreeMap::new(),
            next_annotation_id: 1,
            revision_counter: 0,
        }
    }

    pub fn add_annotation(
        &mut self,
        draft: NewReviewAnnotation,
    ) -> Result<AnnotationId, SessionMergeReviewError> {
        if self.annotations.len() >= MAX_REVIEW_ANNOTATIONS {
            return Err(SessionMergeReviewError::MaxAnnotationsExceeded(
                MAX_REVIEW_ANNOTATIONS,
            ));
        }
        let author = draft.author_name.trim();
        let body = draft.body_text.trim();
        if author.is_empty() || body.is_empty() {
            return Err(SessionMergeReviewError::EmptyAnnotationField);
        }
        if let Some(end_tick) = draft.end_tick
            && end_tick < draft.anchor_tick
        {
            return Err(SessionMergeReviewError::InvalidAnnotationRange);
        }

        let id = AnnotationId(self.next_annotation_id.max(1));
        self.next_annotation_id = id.0.saturating_add(1);
        self.revision_counter = self.revision_counter.saturating_add(1);

        let annotation = ReviewAnnotation {
            id,
            author_name: author.to_string(),
            anchor_tick: draft.anchor_tick,
            end_tick: draft.end_tick,
            bar_beat_label: draft.bar_beat_label,
            timecode_ms: draft.timecode_ms,
            track_id: draft.track_id,
            alternative_label: draft.alternative_label,
            category: draft.category,
            status: ReviewStatus::Open,
            body_text: body.to_string(),
            tags: draft.tags,
            revision_seq: self.revision_counter,
        };
        self.annotations.insert(id, annotation);
        Ok(id)
    }

    pub fn transition_status(
        &mut self,
        id: AnnotationId,
        next: ReviewStatus,
    ) -> Result<(), SessionMergeReviewError> {
        let Some(entry) = self.annotations.get_mut(&id) else {
            return Err(SessionMergeReviewError::UnknownAnnotation(id));
        };
        self.revision_counter = self.revision_counter.saturating_add(1);
        entry.status = next;
        entry.revision_seq = self.revision_counter;
        Ok(())
    }

    pub fn filter_annotations(&self, filter: &ReviewFilterQuery) -> Vec<&ReviewAnnotation> {
        let mut list: Vec<&ReviewAnnotation> = self
            .annotations
            .values()
            .filter(|a| filter.status.is_none_or(|s| a.status == s))
            .filter(|a| filter.category.is_none_or(|c| a.category == c))
            .filter(|a| filter.track_id.is_none_or(|t| a.track_id == Some(t)))
            .collect();
        list.sort_by_key(|a| (a.anchor_tick.get(), a.timecode_ms, a.id.0));
        list
    }

    pub fn progress_summary(&self) -> ReviewProgressSummary {
        let mut summary = ReviewProgressSummary {
            total_count: self.annotations.len(),
            ..ReviewProgressSummary::default()
        };
        let mut category_counts: BTreeMap<ReviewCategory, usize> = BTreeMap::new();
        for ann in self.annotations.values() {
            match ann.status {
                ReviewStatus::Open => summary.open_count += 1,
                ReviewStatus::InProgress => summary.in_progress_count += 1,
                ReviewStatus::Resolved => summary.resolved_count += 1,
            }
            *category_counts.entry(ann.category).or_insert(0) += 1;
        }
        summary.category_counts = category_counts;
        if summary.total_count > 0 {
            summary.completion_percent_milli =
                ((summary.resolved_count as u64 * 100_000) / summary.total_count as u64) as u32;
        }
        summary
    }
}
