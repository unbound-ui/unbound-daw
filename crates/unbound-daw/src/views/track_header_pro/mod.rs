pub mod badges;
pub mod copy;
pub mod height_tier;
pub mod mini_meter;
pub mod palette_icons;
pub mod view;

#[cfg(test)]
mod tests;

pub use badges::{TrackBadgeKind, TrackStatusFlags, build_track_badge_group};
pub use copy::{
    COPY_BADGE_FREEZE_NAME, COPY_BADGE_MONITOR_NAME, COPY_BADGE_MUTE_NAME, COPY_BADGE_RECORD_NAME,
    COPY_BADGE_SOLO_NAME, COPY_COLOR_NAMES, COPY_COLOR_PALETTE_CLOSE, COPY_COLOR_PALETTE_TITLE,
    COPY_CONFLICT_FROZEN_RECORD, COPY_CONFLICT_MUTE_SOLO, COPY_GAIN_RESET, COPY_GAIN_STEP_DOWN,
    COPY_GAIN_STEP_UP, COPY_INST_BASS, COPY_INST_DRUMS, COPY_INST_EFFECT_BUS, COPY_INST_GUITAR,
    COPY_INST_PIANO, COPY_INST_STRINGS, COPY_INST_SYNTH, COPY_INST_VOCAL_SAMPLE,
    COPY_INSTRUMENT_PICKER_CLOSE, COPY_INSTRUMENT_PICKER_TITLE, COPY_METER_A11Y_LABEL,
    COPY_METER_CLIP_RESET, COPY_PANEL_A11Y_LABEL, COPY_PANEL_TITLE, COPY_STATUS_BADGE_UPDATED,
    COPY_STATUS_CLIP_CLEARED, COPY_STATUS_COLOR_UPDATED, COPY_STATUS_FROZEN_LOCKED,
    COPY_STATUS_GAIN_UPDATED, COPY_STATUS_HEIGHT_UPDATED, COPY_STATUS_INSTRUMENT_UPDATED,
    COPY_STATUS_POPOVER_CLOSED, COPY_STATUS_READY, COPY_STATUS_RECORDING_ACTIVE,
    COPY_STATUS_RECORDING_ARMED, COPY_STATUS_RECORDING_IDLE, COPY_STATUS_UNFROZEN,
    COPY_TIER_COMPACT, COPY_TIER_EXPANDED, COPY_TIER_STANDARD, COPY_ZOOM_GROUP_LABEL,
    UI_COPY_CATALOG, format_badge_a11y, format_color_swatch_a11y, format_frozen_strip_label,
    format_gain_db_compact, format_height_tier_a11y, format_instrument_a11y, format_pan_compact,
    format_track_count_heading,
};
pub use height_tier::{
    DEFAULT_TRACK_HEADER_WIDTH_PX, MAX_TRACK_HEADER_WIDTH_PX, MIN_TRACK_HEADER_WIDTH_PX,
    MINI_METER_WIDTH_PX, TRACK_HEIGHT_COMPACT_PX, TRACK_HEIGHT_EXPANDED_PX,
    TRACK_HEIGHT_STANDARD_PX, TrackDisclosureSpec, TrackHeaderViewportMetrics, TrackHeightTier,
    TrackHeightZoomState,
};
pub use mini_meter::{MiniMeterInput, MiniMeterSample, build_mini_meter_commands};
pub use palette_icons::{
    DARK_SURFACE_REFERENCE_RGBA, InstrumentCategory, InstrumentPopoverState,
    LIGHT_SURFACE_REFERENCE_RGBA, MAX_TRACK_PRO_COLOR_INDEX, PALETTE_GRID_COLS, PALETTE_GRID_ROWS,
    PalettePopoverState, TRACK_COLOR_STRIP_WIDTH_PX, TRACK_PRO_COLOR_COUNT, TRACK_PRO_PALETTE,
    TrackColorSwatch, build_color_palette_popover, build_color_strip_commands,
    build_instrument_picker_popover, contrast_ratio, normalize_color_index, relative_luminance,
    track_pro_swatch,
};
pub use view::{
    GAIN_MICRO_STEP_DB, MAX_TRACK_GAIN_DB, MIN_TRACK_GAIN_DB, PopoverNavKey, TrackHeaderProAction,
    TrackHeaderProError, TrackHeaderProEvent, TrackHeaderProItem, TrackHeaderProState,
    apply_track_header_action, build_track_header_pro_panel, default_demo_tracks,
};
