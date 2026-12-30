pub mod copy;
pub mod render;
pub mod state;

#[cfg(test)]
mod tests;

pub use copy::UI_COPY_CATALOG;
pub use render::{
    CINEMA_BCHAIN_COMBINED_DRAW2D_BUDGET, CINEMA_SPL_CONSOLE_DRAW2D_BUDGET,
    CinemaSplConsoleRenderStats, build_cinema_bchain_spl_console_commands,
};
pub use state::{
    CinemaBChainSplConsoleState, CinemaSplChannelStripVm, CinemaSplConsoleAction,
    reduce_cinema_spl_console_action,
};
