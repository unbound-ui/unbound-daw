pub mod color;
pub mod mix_filter;
pub mod preset;
pub mod rename;
pub mod types;

pub use color::{
    BatchColorMode, ColorPreviewEntry, DARK_THEME_SURFACE_RGBA, LIGHT_THEME_SURFACE_RGBA,
    MIN_THEME_CONTRAST_RATIO, TRACK_BATCH_PALETTE, TrackBatchColorSpec, apply_batch_color,
    contrast_ratio, interpolate_palette_gradient, palette_spec, preview_batch_color,
    relative_luminance,
};
pub use mix_filter::{
    BatchGainAdjust, GainPreviewEntry, PanPreviewEntry, PanSpreadSpec, TrackVisibilityFilter,
    TrackVisibilitySummary, apply_batch_gain, apply_pan_spread, apply_track_visibility_flags,
    compute_symmetric_pan_spread, evaluate_track_visibility, preview_batch_gain,
    preview_pan_spread,
};
pub use preset::{
    TrackChannelPreset, TrackPresetLibrary, TrackPresetSendEntry, apply_track_preset,
    capture_track_preset, deserialize_track_preset_json, load_track_preset,
    save_track_preset_atomic, serialize_track_preset_json,
};
pub use rename::{
    BatchRenamePreview, BatchRenameRule, RenamePreviewEntry, RenameValidationIssue, SequenceRule,
    SequenceStyle, WildcardSimplifyRule, apply_batch_rename, apply_wildcard_simplify,
    preview_batch_rename,
};
pub use types::{
    MAX_TRACK_BATCH_COLOR_INDEX, MAX_TRACK_NAME_CHARS, TRACK_BATCH_PALETTE_COUNT,
    TRACK_CATEGORY_EXTRA_KEY, TRACK_HIDDEN_EXTRA_KEY, TRACK_ICON_EXTRA_KEY,
    TRACK_PRESET_SCHEMA_VERSION, TRACK_PRO_COLOR_EXTRA_KEY, TrackBatchError, TrackBatchHistory,
    TrackBatchSnapshot, TrackBatchUndoRecord, TrackInstrumentCategory, effective_track_color_index,
    effective_track_icon_key, is_track_hidden, write_track_category, write_track_color_index,
    write_track_icon_key,
};
