pub mod copy;
pub mod render;
pub mod state;

#[cfg(test)]
mod tests;

use unbound_ui::widgets::Draw2dCommand;

pub type Draw2dCommandList = Vec<Draw2dCommand>;

pub use copy::UI_COPY_CATALOG;
pub use render::{count_ad_caption_primitives, render_ad_caption_view};
pub use state::{
    AdCaptionRenderReport, AdCaptionViewAction, AdCaptionViewState, CaptionFilterMode,
    CaptionRowSeverity, CaptionTimelineRowView, MAX_AD_CAPTION_UI_PRIMITIVES,
    MAX_VISIBLE_CAPTION_ROWS, reduce_ad_caption_action,
};
