pub mod copy;
pub mod render;
pub mod state;

#[cfg(test)]
mod tests;

pub use copy::{UI_COPY_CATALOG, UiCopyCatalog};
pub use render::{Draw2dBatch, MAX_DRAW2D_COMMANDS_ANNOTATOR, build_review_annotator_draw2d};
pub use state::{
    AnnotatorMarkerVm, DeviationStripVm, TeacherAnnotatorAction, TeacherReviewAnnotatorVm,
};
