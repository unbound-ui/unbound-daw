pub mod copy;
pub mod render;
pub mod state;

#[cfg(test)]
mod tests;

pub use copy::UI_COPY_CATALOG;
pub use render::{
    HudDrawOp, build_hud_draw_plan, build_hud_draw_plan_with_theme, estimate_hud_primitives,
};
pub use state::{
    DMX_UNIVERSE_CHANNELS, HUD_GRID_COLS, HUD_GRID_ROWS, SHOW_LIGHTING_HUD_PRIMITIVE_BUDGET,
    SyncHealthBadge, UniverseHudPalette, UniverseHudViewModel,
};
