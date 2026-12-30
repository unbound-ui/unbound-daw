pub mod copy;
pub mod render;
pub mod state;

#[cfg(test)]
mod tests;

pub use copy::{UI_COPY_CATALOG, copy_text};
pub use render::{Draw2dScene, render_intercom_keypanel_matrix_scene};
pub use state::{
    INTERCOM_KEYPANEL_UI_MAX_PRIMITIVES, IntercomKeypanelMatrixViewModel,
    IntercomKeypanelRenderStats, KeypanelButtonVm, MAX_KEYPANEL_BUTTONS, MAX_MATRIX_DIM,
    MAX_PARTYLINE_LABELS, MatrixCellVm,
};
