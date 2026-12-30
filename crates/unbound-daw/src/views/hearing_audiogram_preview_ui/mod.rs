pub mod copy;
pub mod render;
pub mod state;

#[cfg(test)]
mod tests;

pub use copy::{UI_COPY_CATALOG, copy_value};
pub use render::{
    AudiogramPreviewRenderReport, Draw2dCommandList, MAX_AUDIOGRAM_PREVIEW_UI_PRIMITIVES,
    render_hearing_audiogram_preview,
};
pub use state::{
    AUDIOGRAM_UI_BANDS, AudiogramPreviewModeTab, HearingAudiogramPreviewState,
    HearingPreviewAction, IntelligibilityLamp, evaluate_intelligibility_lamp,
    reduce_hearing_preview_action,
};
