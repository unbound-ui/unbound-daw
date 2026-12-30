pub mod copy;
pub mod render;
pub mod state;

#[cfg(test)]
mod tests;

pub use copy::{UI_COPY_CATALOG, lookup_copy};
pub use render::{
    Draw2dScene, RF_SPECTRUM_UI_MAX_PRIMITIVES, RfSpectrumRenderStats,
    render_rf_spectrum_coord_scene,
};
pub use state::{
    RfSpectrumViewModel, SpectrumCarrierBadge, SpectrumExclusionBlock, SpectrumLayout,
};
