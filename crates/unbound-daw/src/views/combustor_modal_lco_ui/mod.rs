pub mod copy;
pub mod render;
pub mod state;

#[cfg(test)]
mod tests;

pub use copy::UI_COPY_CATALOG;
pub use render::render_combustor_modal_lco_view;
pub use state::{
    COMBUSTOR_MODAL_MAX_DRAW_COMMANDS, CombustorModalLcoViewState, CombustorModalRenderStats,
    CombustorModalTab, CombustorModalViewport, CombustorModeBarVm,
};
