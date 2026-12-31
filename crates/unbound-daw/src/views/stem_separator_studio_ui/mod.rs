pub mod copy;
pub mod render;
pub mod state;

#[cfg(test)]
mod tests;

pub use copy::{
    COPY_ACC_CANVAS, COPY_ACC_ROOT, COPY_BADGE_DISABLED, COPY_BADGE_ENABLED, COPY_BADGE_MUTED,
    COPY_BADGE_SOLO, COPY_BAND_TABLE_SECTION, COPY_EMPTY_BANDS, COPY_LANE_HARMONIC_MID,
    COPY_LANE_HARMONIC_SIDE, COPY_LANE_PERCUSSIVE_MID, COPY_LANE_PERCUSSIVE_SIDE, COPY_MASK_BINARY,
    COPY_MASK_SOFT_RATIO, COPY_MASK_WIENER, COPY_METER_SECTION, COPY_MODE_COMBINED, COPY_MODE_HPSS,
    COPY_MODE_MS, COPY_PARAM_FFT_SIZE, COPY_PARAM_HARMONIC_WINDOW, COPY_PARAM_HOP_SIZE,
    COPY_PARAM_MASK_EXPONENT, COPY_PARAM_PERCUSSIVE_WINDOW, COPY_PARAM_RESIDUAL_FLOOR,
    COPY_PARAM_SECTION, COPY_SUBTITLE, COPY_TITLE, UI_COPY_CATALOG,
};
pub use render::{
    KEY_STEM_SEP_STUDIO_CANVAS, KEY_STEM_SEP_STUDIO_ROOT, build_stem_sep_console_commands,
    build_stem_sep_studio_view, count_console_primitives, render_stem_sep_console,
};
pub use state::{
    ConsoleBandRow, ConsoleLayout, ConsoleMaskCurve, ConsoleMeterRow, ConsoleModeTab,
    ConsoleRenderStats, MAX_CONSOLE_PRIMITIVES, MAX_VISIBLE_BAND_ROWS, StemSepConsoleViewModel,
    clamp_unit_ratio, normalize_db_to_ratio,
};
