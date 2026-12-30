pub mod error;
pub mod export_checklist;
pub mod persistence;
pub mod review_annotations;
pub mod selective_import;
pub mod three_way_merge;
pub mod types;

#[cfg(test)]
mod tests;

pub use error::SessionMergeReviewError;
pub use persistence::{SESSION_REVIEW_CHECKSUM_FIELD, load_session_review, save_session_review};
pub use selective_import::import_selected_tracks;
pub use three_way_merge::{apply_three_way_merge, plan_three_way_merge};
pub use types::{
    AnnotationId, ConflictResolutionStrategy, MAX_REVIEW_ANNOTATIONS, MergeConflictDomain,
    MergeExecutionReport, NewReviewAnnotation, ReviewAnnotation, ReviewCategory, ReviewFilterQuery,
    ReviewProgressSummary, ReviewStatus, SESSION_REVIEW_EXTENSION_KEY,
    SESSION_REVIEW_SCHEMA_VERSION, SelectiveImportReport, SessionMergeConflict,
    SessionReviewDocument, ThreeWayMergePlan, TrackImportMask,
};
