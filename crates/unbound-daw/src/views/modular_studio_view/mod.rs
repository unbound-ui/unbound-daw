pub mod render;
pub mod state;

#[cfg(test)]
mod tests;

pub use render::{
    KEY_MODULAR_STUDIO_ROOT, ModularStudioRenderStats, build_modular_studio_view,
    build_modular_studio_view_with_stats,
};
pub use state::{MODULAR_STUDIO_COMBINED_BUDGET, ModularStudioState};
