pub mod copy;
pub mod render;
pub mod state;

#[cfg(test)]
mod tests;

use unbound_ui::widgets::Draw2dCommand;

pub type Draw2dCommandList = Vec<Draw2dCommand>;

pub const MAX_AUDIOGRAM_PREVIEW_UI_PRIMITIVES: usize = 950;
pub const AUDIOGRAM_UI_BANDS: usize = 8;

pub use copy::UI_COPY_CATALOG;
pub use render::render_hearing_audiogram_preview;
pub use state::{
    AudiogramPreviewModeTab, AudiogramPreviewRenderReport, HearingAudiogramPreviewState,
    HearingPreviewAction, IntelligibilityLamp, evaluate_intelligibility_lamp,
    reduce_hearing_preview_action,
};
