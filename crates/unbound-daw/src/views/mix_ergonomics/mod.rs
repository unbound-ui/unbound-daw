pub mod copy;
pub mod render;
pub mod state;
pub mod types;

#[cfg(test)]
mod tests;

pub use copy::UI_COPY_CATALOG;
pub use render::{
    MixErgonomicsHarnessApp, build_mix_ergonomics_view, build_strip_workbench_canvas_commands,
};
pub use state::MixErgonomicsViewState;
pub use types::{
    MAX_MIX_ERGO_FRAME_PRIMITIVES, MixErgonomicsAction, MixErgonomicsPalette, MixErgonomicsTheme,
    MixErgonomicsViewportMetrics,
};
