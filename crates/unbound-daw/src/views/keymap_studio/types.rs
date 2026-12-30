use unbound_daw_core::keymap::{
    BindingTarget, ConflictResolution, EntityKind, KeyChord, KeyConflict, KeyScope, KeymapPresetId,
    MacroId,
};

pub const fn keymap_studio_key(name: &str) -> u64 {
    let bytes = name.as_bytes();
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut i = 0;
    while i < bytes.len() {
        hash ^= bytes[i] as u64;
        hash = hash.wrapping_mul(0x0100_0000_01b3);
        i += 1;
    }
    hash
}

pub const fn indexed_keymap_key(base: u64, index: usize) -> u64 {
    base ^ ((index as u64).wrapping_add(1).wrapping_mul(0x9e37_79b9))
}

pub const KEY_KEYMAP_STUDIO_ROOT: u64 = keymap_studio_key("daw_keymap_studio_root");
pub const KEY_KEYMAP_HEADER: u64 = keymap_studio_key("daw_keymap_header");
pub const KEY_KEYMAP_TABS_ROW: u64 = keymap_studio_key("daw_keymap_tabs_row");
pub const KEY_KEYMAP_PRESET_ROW: u64 = keymap_studio_key("daw_keymap_preset_row");
pub const KEY_KEYMAP_SCOPE_ROW: u64 = keymap_studio_key("daw_keymap_scope_row");
pub const KEY_KEYMAP_CAPTURE_BANNER: u64 = keymap_studio_key("daw_keymap_capture_banner");
pub const KEY_KEYMAP_BINDING_LIST: u64 = keymap_studio_key("daw_keymap_binding_list");
pub const KEY_KEYMAP_MACRO_LIST: u64 = keymap_studio_key("daw_keymap_macro_list");
pub const KEY_KEYMAP_ENTITY_LIST: u64 = keymap_studio_key("daw_keymap_entity_list");

pub const KEY_KEYMAP_TAB_BTN_BASE: u64 = keymap_studio_key("daw_keymap_tab_btn");
pub const KEY_KEYMAP_PRESET_BTN_BASE: u64 = keymap_studio_key("daw_keymap_preset_btn");
pub const KEY_KEYMAP_SCOPE_BTN_BASE: u64 = keymap_studio_key("daw_keymap_scope_btn");
pub const KEY_KEYMAP_RECORD_BTN_BASE: u64 = keymap_studio_key("daw_keymap_record_btn");
pub const KEY_KEYMAP_RESET_BTN_BASE: u64 = keymap_studio_key("daw_keymap_reset_btn");
pub const KEY_KEYMAP_MACRO_RUN_BTN_BASE: u64 = keymap_studio_key("daw_keymap_macro_run_btn");
pub const KEY_KEYMAP_MACRO_BIND_BTN_BASE: u64 = keymap_studio_key("daw_keymap_macro_bind_btn");
pub const KEY_KEYMAP_ENTITY_FILTER_BTN_BASE: u64 =
    keymap_studio_key("daw_keymap_entity_filter_btn");
pub const KEY_KEYMAP_ENTITY_LOCATE_BTN_BASE: u64 =
    keymap_studio_key("daw_keymap_entity_locate_btn");

pub const KEY_KEYMAP_CONFLICT_SWAP_BTN: u64 = keymap_studio_key("daw_keymap_conflict_swap_btn");
pub const KEY_KEYMAP_CONFLICT_REPLACE_BTN: u64 =
    keymap_studio_key("daw_keymap_conflict_replace_btn");
pub const KEY_KEYMAP_CONFLICT_COEXIST_BTN: u64 =
    keymap_studio_key("daw_keymap_conflict_coexist_btn");
pub const KEY_KEYMAP_CAPTURE_CANCEL_BTN: u64 = keymap_studio_key("daw_keymap_capture_cancel_btn");
pub const KEY_KEYMAP_TOOLTIP_OVERLAY: u64 = keymap_studio_key("daw_keymap_tooltip_overlay");

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum KeymapStudioTab {
    #[default]
    Bindings,
    Macros,
    EntitySearch,
}

impl KeymapStudioTab {
    pub const ALL: [Self; 3] = [Self::Bindings, Self::Macros, Self::EntitySearch];
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum KeyCaptureState {
    #[default]
    Idle,
    Listening {
        target: BindingTarget,
        scope: KeyScope,
    },
    ConflictPrompt {
        target: BindingTarget,
        scope: KeyScope,
        chord: KeyChord,
        conflicts: Vec<KeyConflict>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeyCaptureOutcome {
    Started,
    Cancelled,
    Cleared,
    Bound,
    NeedsConflictResolution(Vec<KeyConflict>),
    Swapped,
    Replaced,
    Coexisted,
    Error(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeymapStudioAction {
    SwitchTab(KeymapStudioTab),
    SwitchPreset(KeymapPresetId),
    SetScopeFilter(Option<KeyScope>),
    BeginKeyCapture {
        target: BindingTarget,
        scope: KeyScope,
    },
    FeedKeyCapture(KeyChord),
    ResolveConflict(ConflictResolution),
    CancelKeyCapture,
    ResetSingleBinding(BindingTarget),
    DoubleClickResetBinding(BindingTarget),
    RunMacroPreview(MacroId),
    SetEntityQuery(String),
    SetEntityKindFilter(Option<EntityKind>),
    SelectEntity(String),
    HoverControl {
        target_key: u64,
        param_name: String,
        formatted_value: String,
        gesture_hint: Option<String>,
    },
    TickTooltip(u64),
    ClearHover,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct KeymapStudioViewportMetrics {
    pub width_px: f32,
    pub height_px: f32,
    pub scale_factor: f32,
}

impl KeymapStudioViewportMetrics {
    pub const fn from_viewport(width_px: f32, height_px: f32, scale_factor: f32) -> Self {
        Self {
            width_px,
            height_px,
            scale_factor,
        }
    }

    pub fn is_narrow(self) -> bool {
        self.width_px < crate::views::design_system::NARROW_BREAKPOINT_COMPACT_PX
    }

    pub fn is_stacked(self) -> bool {
        self.width_px < crate::views::design_system::NARROW_BREAKPOINT_STACK_PX
    }
}
