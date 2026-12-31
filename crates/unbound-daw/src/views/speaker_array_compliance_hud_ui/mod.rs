pub mod copy;
pub mod model;
pub mod render;

#[cfg(test)]
mod tests;

pub use crate::views::speaker_array_compliance_hud_ui::copy::UI_COPY_CATALOG;
pub use crate::views::speaker_array_compliance_hud_ui::model::{
    ComplianceLevel, Draw2dCommandList, MAX_SPEAKER_HUD_PRIMITIVES, MAX_VISIBLE_SPEAKER_ROWS,
    SpeakerArrayComplianceHudViewModel, SpeakerHudRenderStats, SpeakerHudRowView,
    sample_9_1_6_view_model,
};
pub use crate::views::speaker_array_compliance_hud_ui::render::build_speaker_array_compliance_hud_draw_list;
