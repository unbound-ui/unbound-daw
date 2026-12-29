pub mod browser_pane;
pub mod copy;
pub mod inspector_pane;
pub mod persistence;
pub mod presets;
pub mod shell_view;
pub mod splitter;
pub mod state;
pub mod types;

#[cfg(test)]
mod tests;

pub use browser_pane::build_browser_pane;
pub use copy::{
    UI_COPY_CATALOG, bottom_group_label, browser_category_label, format_browser_count,
    format_clip_length, format_clip_position, format_db_value, format_pan_value,
    format_transpose_semitones, preset_label, splitter_accessible_label,
};
pub use inspector_pane::{build_inspector_pane, build_meter_summary_commands};
pub use persistence::{
    LayoutLoadDiagnostic, LayoutLoadReport, LayoutPersistenceError, PersistedWorkspaceLayout,
    WORKSPACE_LAYOUT_SCHEMA_VERSION_V1, decode_layout_with_fallback, encode_layout_json,
    load_layout_with_fallback, save_layout_atomic,
};
pub use presets::{WorkspacePresetSpec, preset_spec};
pub use shell_view::{
    build_workspace_shell_view, build_workspace_shell_with_chrome, build_workspace_shell_with_slots,
};
pub use splitter::{build_splitter_draw_commands, build_splitter_handle};
pub use state::{
    ActiveSplitterDrag, WorkspaceShellState, apply_workspace_shell_action, clamp_bottom_height,
    clamp_left_width, clamp_right_width, default_browser_items,
};
pub use types::{
    BOTTOM_DRAWER_COLLAPSED_HEIGHT_PX, BOTTOM_DRAWER_DEFAULT_HEIGHT_PX,
    BOTTOM_DRAWER_MAX_HEIGHT_PX, BOTTOM_DRAWER_MIN_HEIGHT_PX, BottomDrawerGroup, BrowserCategory,
    BrowserItem, CENTER_MAIN_MIN_HEIGHT_PX, CENTER_MAIN_MIN_WIDTH_PX, ClipInspectorData,
    InspectorContext, KEY_BROWSER_CATEGORY_BTN_BASE, KEY_BROWSER_CATEGORY_TABS,
    KEY_BROWSER_FILTER_BAR, KEY_BROWSER_FILTER_CLEAR_BTN, KEY_BROWSER_FILTER_INPUT,
    KEY_BROWSER_ITEM_ACTIVATE_BASE, KEY_BROWSER_ITEM_ROW_BASE, KEY_BROWSER_LIST_SCROLL,
    KEY_BROWSER_PANE, KEY_INSPECTOR_CLIP_CARD, KEY_INSPECTOR_CLIP_ELASTIC_BTN,
    KEY_INSPECTOR_CLIP_TRANSPOSE_DOWN_BTN, KEY_INSPECTOR_CLIP_TRANSPOSE_UP_BTN,
    KEY_INSPECTOR_METER_CANVAS, KEY_INSPECTOR_METER_CARD, KEY_INSPECTOR_MODE_SWITCH,
    KEY_INSPECTOR_PANE, KEY_INSPECTOR_SCROLL, KEY_INSPECTOR_TRACK_CARD,
    KEY_INSPECTOR_TRACK_COLOR_CANVAS, KEY_INSPECTOR_TRACK_FREEZE_BTN, KEY_INSPECTOR_TRACK_MUTE_BTN,
    KEY_INSPECTOR_TRACK_SOLO_BTN, KEY_SPLITTER_BOTTOM, KEY_SPLITTER_LEFT, KEY_SPLITTER_RIGHT,
    KEY_WORKSPACE_BOTTOM_DRAWER, KEY_WORKSPACE_BOTTOM_GROUP_BASE, KEY_WORKSPACE_BOTTOM_NAV,
    KEY_WORKSPACE_BOTTOM_SLOT, KEY_WORKSPACE_CENTER_COL, KEY_WORKSPACE_CENTER_SLOT,
    KEY_WORKSPACE_MAIN_ROW, KEY_WORKSPACE_PRESET_BAR, KEY_WORKSPACE_PRESET_BTN_BASE,
    KEY_WORKSPACE_RESET_LAYOUT_BTN, KEY_WORKSPACE_SHELL_ROOT, KEY_WORKSPACE_STATUS_STRIP,
    KEY_WORKSPACE_TOGGLE_BOTTOM_BTN, KEY_WORKSPACE_TOGGLE_LEFT_BTN, KEY_WORKSPACE_TOGGLE_RIGHT_BTN,
    KEY_WORKSPACE_TOP_BAR, LEFT_BROWSER_DEFAULT_WIDTH_PX, LEFT_BROWSER_MAX_WIDTH_PX,
    LEFT_BROWSER_MIN_WIDTH_PX, MeterSummaryData, PaneGeometry, RIGHT_INSPECTOR_DEFAULT_WIDTH_PX,
    RIGHT_INSPECTOR_MAX_WIDTH_PX, RIGHT_INSPECTOR_MIN_WIDTH_PX, SHELL_OUTER_PADDING_PX,
    SPLITTER_THICKNESS_PX, STATUS_STRIP_HEIGHT_PX, SplitterAxis, SplitterId, SplitterVisualState,
    TOP_TOOLBAR_HEIGHT_PX, TrackInspectorData, ViewportSpec, WorkspaceLayoutPreset,
    WorkspaceShellAction, WorkspaceShellError, WorkspaceShellEvent, indexed_shell_key,
    workspace_shell_key,
};
