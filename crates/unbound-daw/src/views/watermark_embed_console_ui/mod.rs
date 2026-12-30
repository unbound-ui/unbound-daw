pub mod copy;
pub mod render;
pub mod state;

#[cfg(test)]
mod tests;

pub use copy::{UI_COPY_CATALOG, copy_value};
pub use render::{WATERMARK_EMBED_CONSOLE_PRIMITIVE_BUDGET, WatermarkEmbedConsoleView};
pub use state::{
    Draw2dRect, MAX_GUARD_INTERVAL_MS, MAX_GUARD_LEVEL_DBFS, MAX_STRENGTH_DB,
    MIN_GUARD_INTERVAL_MS, MIN_GUARD_LEVEL_DBFS, MIN_STRENGTH_DB, WATERMARK_SCHEME_COUNT,
    WatermarkEmbedConsoleState, WatermarkThemePalette, clamp_f32,
};
