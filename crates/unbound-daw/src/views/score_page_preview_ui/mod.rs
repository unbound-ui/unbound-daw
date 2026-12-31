pub mod copy;
pub mod render;
pub mod state;

#[cfg(test)]
mod tests;

pub use copy::UI_COPY_CATALOG;
pub use render::{
    ScorePagePreviewColors, build_score_page_preview_frame, handle_preview_pointer_down,
    render_score_page_preview,
};
pub use state::{
    DEFAULT_BINDING_GUTTER_MM, DEFAULT_MARGIN_BOTTOM_MM, DEFAULT_MARGIN_LEFT_MM,
    DEFAULT_MARGIN_RIGHT_MM, DEFAULT_MARGIN_TOP_MM, DEFAULT_PAGE_HEIGHT_MM, DEFAULT_PAGE_WIDTH_MM,
    MAX_PREVIEW_DRAW2D_PRIMITIVES, MEASURES_PER_SYSTEM_DEFAULT, PreviewZoomMode,
    STAFF_LINES_PER_STAVE, STAVES_PER_SYSTEM_DEFAULT, SYSTEMS_PER_PAGE_DEFAULT,
    ScorePagePreviewAction, ScorePagePreviewLayout, ScorePagePreviewState,
    ScorePreviewDrawBudgetReport, ScorePreviewFrame, apply_preview_action,
};
