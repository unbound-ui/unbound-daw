pub mod copy;
pub mod state;
pub mod types;
pub mod view;

pub use copy::UI_COPY_CATALOG;
pub use state::KeymapStudioState;
pub use types::{
    KEY_KEYMAP_BINDING_LIST, KEY_KEYMAP_CAPTURE_BANNER, KEY_KEYMAP_CAPTURE_CANCEL_BTN,
    KEY_KEYMAP_CONFLICT_COEXIST_BTN, KEY_KEYMAP_CONFLICT_REPLACE_BTN, KEY_KEYMAP_CONFLICT_SWAP_BTN,
    KEY_KEYMAP_ENTITY_LIST, KEY_KEYMAP_HEADER, KEY_KEYMAP_MACRO_LIST, KEY_KEYMAP_PRESET_ROW,
    KEY_KEYMAP_SCOPE_ROW, KEY_KEYMAP_STUDIO_ROOT, KEY_KEYMAP_TABS_ROW, KEY_KEYMAP_TOOLTIP_OVERLAY,
    KeyCaptureOutcome, KeyCaptureState, KeymapStudioAction, KeymapStudioTab,
    KeymapStudioViewportMetrics,
};
pub use view::build_keymap_studio_view;
