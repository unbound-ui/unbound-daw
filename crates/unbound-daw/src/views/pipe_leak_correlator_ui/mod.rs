pub mod copy;
pub mod render;
pub mod state;

#[cfg(test)]
mod tests;

pub use copy::{UI_COPY_CATALOG, copy_text};
pub use render::{PIPE_CORRELATOR_MAX_DRAW_COMMANDS, render_pipe_leak_correlator_view};
pub use state::{
    PipeCorrelatorRenderStats, PipeCorrelatorTab, PipeCorrelatorViewport,
    PipeLeakCorrelatorViewState, PipeSegmentBarVm,
};
