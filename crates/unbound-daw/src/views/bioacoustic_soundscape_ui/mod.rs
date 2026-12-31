pub mod copy;
pub mod render;
pub mod state;

#[cfg(test)]
mod tests;

pub use copy::UI_COPY_CATALOG;
pub use render::render_bioacoustic_soundscape_view;
pub use state::{
    BIOACOUSTIC_COMBINED_MAX_DRAW_COMMANDS, BIOACOUSTIC_SOUNDSCAPE_MAX_DRAW_COMMANDS,
    BioacousticSoundscapeAction, BioacousticSoundscapeViewState, SoundscapePanelMode,
    SoundscapeRenderStats, SoundscapeViewport, apply_soundscape_action,
};
