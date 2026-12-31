pub mod copy;
pub mod render;
pub mod state;

#[cfg(test)]
mod tests;

pub use copy::{UI_COPY_CATALOG, lookup_copy};
pub use render::{build_transparent_fill, render_windblade_icing_ledger_view};
pub use state::{
    COMBINED_MAX_DRAW2D_COMMANDS, ErosionStageVm, IcingLedgerFilter, IcingSeverityVm,
    MAX_VISIBLE_LEDGER_ROWS, PowerCurveBinVm, W4_MAX_DRAW2D_COMMANDS, W5_MAX_DRAW2D_COMMANDS,
    WindbladeIcingLedgerViewState, WindbladeLedgerRenderStats, WindbladeLedgerRowVm,
    WindbladeLedgerViewport,
};
