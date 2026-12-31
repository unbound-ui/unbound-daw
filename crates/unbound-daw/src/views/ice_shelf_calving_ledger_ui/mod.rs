pub mod copy;
pub mod render;
pub mod state;

#[cfg(test)]
mod tests;

pub use copy::UI_COPY_CATALOG;
pub use render::{render_ice_shelf_ledger_draw2d, render_ice_shelf_ledger_draw2d_themed};
pub use state::{
    COMBINED_DRAW2D_BUDGET_LIMIT, IceShelfLedgerRenderStats, IceShelfLedgerViewModel,
    MAX_DRAW2D_COMMANDS_W4_REF, MAX_DRAW2D_COMMANDS_W5, MAX_VISIBLE_LEDGER_ROWS,
};
