mod copy;
mod render;
mod state;

#[cfg(test)]
mod tests;

pub use copy::UI_COPY_CATALOG;
pub use render::{build_transparent_fill, render_windblade_aero_spectrum_view};
pub use state::{
    COMBINED_MAX_DRAW2D_COMMANDS, Iec61400BandVm, TonalityStatusVm, W4_MAX_DRAW2D_COMMANDS,
    W5_MAX_DRAW2D_COMMANDS, WindBinPointVm, WindbladeAeroRenderStats,
    WindbladeAeroSpectrumViewState, WindbladeViewport,
};
