pub mod copy;
pub mod render;
pub mod state;
pub mod types;

pub use copy::{
    COPY_ACC_MASTER_COLUMN, COPY_ACC_MATRIX_CANVAS, COPY_ACC_MODE_SWITCHER, COPY_ACC_QUANTIZE_BAR,
    COPY_ACC_RECORDING_BAR, COPY_ACC_SESSION_ROOT, COPY_BTN_ADD_SCENE,
    COPY_BTN_RECORD_TO_ARRANGEMENT, COPY_BTN_STOP_ALL, COPY_BTN_STOP_TRACK, COPY_BTN_TRIGGER_SCENE,
    COPY_EMPTY_MATRIX_HINT, COPY_MODE_ARRANGEMENT, COPY_MODE_SESSION, COPY_SESSION_TITLE,
    UI_COPY_CATALOG, format_recording_badge, format_recording_commit_status,
    format_scene_count_badge, format_scene_default_name, format_scene_meta_label, quantize_label,
    slot_state_label, view_mode_label,
};
pub use render::{
    SessionViewHarnessApp, SessionViewPanelProps, build_progress_ring_draw_commands,
    build_session_matrix_draw_commands, build_session_view_panel,
};
pub use state::{
    SessionViewController, SessionViewError, SessionViewState, apply_session_view_action,
};
pub use types::{
    GLOBAL_QUANTIZE_OPTIONS, KEY_SESSION_ADD_SCENE_BTN, KEY_SESSION_ARRANGEMENT_HANDOFF,
    KEY_SESSION_MASTER_COLUMN, KEY_SESSION_MATRIX_CANVAS, KEY_SESSION_MODE_ARRANGEMENT_BTN,
    KEY_SESSION_MODE_SESSION_BTN, KEY_SESSION_MODE_SWITCHER, KEY_SESSION_QUANTIZE_BAR,
    KEY_SESSION_RECORD_ARRANGEMENT_BTN, KEY_SESSION_RECORD_BADGE, KEY_SESSION_RECORD_BAR,
    KEY_SESSION_REDO_BTN, KEY_SESSION_STATUS_BAR, KEY_SESSION_STOP_ALL_BTN, KEY_SESSION_TOOLBAR,
    KEY_SESSION_TRACK_HEADER_STRIP, KEY_SESSION_UNDO_BTN, KEY_SESSION_VIEW_ROOT,
    SESSION_CELL_GAP_PX, SESSION_HEADER_HEIGHT_PX, SESSION_MASTER_COL_WIDTH_PX,
    SESSION_PROGRESS_RING_RADIUS_PX, SESSION_SCENE_ROW_HEIGHT_PX, SESSION_STOP_STRIP_HEIGHT_PX,
    SESSION_TRACK_COL_WIDTH_PX, SLOT_QUANTIZE_OPTIONS, SessionGridLayout, SessionHitTarget,
    SessionViewAction, SlotRenderSnapshot, SlotVisualState, WorkspaceViewMode,
    collect_slot_render_snapshots, compute_beat_pulse, compute_slot_progress_phase,
    hit_test_session_matrix, indexed_session_key, resolve_slot_visual_state, session_key,
    slot_palette_accent, slot_palette_fill, slot_session_key,
};
