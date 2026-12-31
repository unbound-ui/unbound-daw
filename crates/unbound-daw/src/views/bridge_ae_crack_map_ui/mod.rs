mod copy;
mod render;
mod state;

#[cfg(test)]
mod tests;

pub use copy::UI_COPY_CATALOG;
pub use render::{render_bridge_ae_crack_map, render_bridge_ae_crack_map_with_data};
pub use state::{
    BRIDGE_AE_CRACK_MAP_MAX_DRAW_CMDS, BValueTrendPointVm, CableBreakPinVm, CrackFailureModeVm,
    CrackMapDetailData, CrackMapRenderStats, CrackMapViewState, CrackMapViewport, RaAfPointVm,
};
