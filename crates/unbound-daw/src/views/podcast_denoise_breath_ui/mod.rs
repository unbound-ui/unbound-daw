pub mod copy;
pub mod render;
pub mod state;

#[cfg(test)]
mod tests;

pub use copy::UI_COPY_CATALOG;
pub use render::{
    Draw2dCommandList, MAX_PRIMITIVES_DENOISE_BREATH_UI, build_denoise_breath_view_primitives,
};
pub use state::{
    BreathMarkerDisplay, DenoiseBandDisplay, DenoiseBreathAction, MAX_BAND_DISPLAY_COUNT,
    MAX_MARKER_DISPLAY_COUNT, MAX_STRENGTH_PERCENT, MIN_STRENGTH_PERCENT,
    PodcastDenoiseBreathViewState, reduce_denoise_breath_action,
};
