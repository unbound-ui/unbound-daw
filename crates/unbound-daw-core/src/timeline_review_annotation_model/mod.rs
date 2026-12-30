pub mod codec;
pub mod types;

#[cfg(test)]
mod tests;

pub use types::{
    ANNOTATION_SCHEMA_VERSION, AnchorScope, AnnotationCategory, AnnotationDiffSummary,
    AnnotationDocument, AnnotationModelError, AnnotationReply, AnnotationStatus,
    MAX_ANNOTATIONS_PER_DOC, MAX_REPLIES_PER_THREAD, TimelineAnchor, TimelineAnnotation,
};
