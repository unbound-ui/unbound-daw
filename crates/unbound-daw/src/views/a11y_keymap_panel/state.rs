use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::views::a11y_keymap_panel::copy::{
    COPY_CAPTURE_BOUND, COPY_CAPTURE_CANCELLED, COPY_CAPTURE_CLEARED, COPY_CAPTURE_COEXIST_BLOCKED,
    COPY_CAPTURE_COEXISTED, COPY_CAPTURE_REPLACED, COPY_CAPTURE_SWAPPED, COPY_KEY_BACKSPACE,
    COPY_KEY_DELETE, COPY_KEY_DOWN, COPY_KEY_END, COPY_KEY_ENTER, COPY_KEY_ESCAPE, COPY_KEY_HOME,
    COPY_KEY_LEFT, COPY_KEY_NUMPAD_ENTER, COPY_KEY_NUMPAD_MUL, COPY_KEY_PAGE_DOWN,
    COPY_KEY_PAGE_UP, COPY_KEY_RIGHT, COPY_KEY_SPACE, COPY_KEY_TAB, COPY_KEY_UP,
    COPY_PRESET_ABLETON, COPY_PRESET_DESC_ABLETON, COPY_PRESET_DESC_LOGIC,
    COPY_PRESET_DESC_PRO_TOOLS, COPY_PRESET_DESC_STANDARD, COPY_PRESET_LOGIC,
    COPY_PRESET_PRO_TOOLS, COPY_PRESET_STANDARD, COPY_REDO_DONE, COPY_REDO_EMPTY,
    COPY_RESERVED_ESCAPE_GUIDE, COPY_RESERVED_F6_GUIDE, COPY_RESERVED_TAB_GUIDE,
    COPY_RESET_ALL_DONE, COPY_SCOPE_BROWSER, COPY_SCOPE_GLOBAL, COPY_SCOPE_INSPECTOR,
    COPY_SCOPE_MIXER, COPY_SCOPE_MODAL, COPY_SCOPE_NOTATION, COPY_SCOPE_PIANO_ROLL,
    COPY_SCOPE_TIMELINE, COPY_SCOPE_TRANSPORT, COPY_STATUS_READY, COPY_TRANSFER_IMPORT_FALLBACK,
    COPY_UNDO_DONE, COPY_UNDO_EMPTY, format_conflict_headline, format_export_success,
    format_import_success, format_preset_switched, format_recording_target,
    format_reserved_blocked, format_single_reset,
};
use crate::views::studio_theme::DawThemeId;

pub const KEYMAP_CONFIG_SCHEMA_VERSION: u32 = 1;
pub const MAX_UNDO_HISTORY: usize = 64;
pub const MIN_BUTTON_HIT_TARGET_PX: f32 = 24.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum A11yKeyScope {
    #[default]
    Global,
    Transport,
    Browser,
    Timeline,
    PianoRoll,
    Mixer,
    Inspector,
    Modal,
    Notation,
}

impl A11yKeyScope {
    pub const ALL: [Self; 9] = [
        Self::Global,
        Self::Transport,
        Self::Browser,
        Self::Timeline,
        Self::PianoRoll,
        Self::Mixer,
        Self::Inspector,
        Self::Modal,
        Self::Notation,
    ];

    #[must_use]
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Global => COPY_SCOPE_GLOBAL,
            Self::Transport => COPY_SCOPE_TRANSPORT,
            Self::Browser => COPY_SCOPE_BROWSER,
            Self::Timeline => COPY_SCOPE_TIMELINE,
            Self::PianoRoll => COPY_SCOPE_PIANO_ROLL,
            Self::Mixer => COPY_SCOPE_MIXER,
            Self::Inspector => COPY_SCOPE_INSPECTOR,
            Self::Modal => COPY_SCOPE_MODAL,
            Self::Notation => COPY_SCOPE_NOTATION,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum A11yPresetId {
    #[default]
    Standard,
    AbletonStyle,
    LogicStyle,
    ProToolsStyle,
}

impl A11yPresetId {
    pub const ALL: [Self; 4] = [
        Self::Standard,
        Self::AbletonStyle,
        Self::LogicStyle,
        Self::ProToolsStyle,
    ];

    #[must_use]
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Standard => COPY_PRESET_STANDARD,
            Self::AbletonStyle => COPY_PRESET_ABLETON,
            Self::LogicStyle => COPY_PRESET_LOGIC,
            Self::ProToolsStyle => COPY_PRESET_PRO_TOOLS,
        }
    }

    #[must_use]
    pub const fn description_zh(self) -> &'static str {
        match self {
            Self::Standard => COPY_PRESET_DESC_STANDARD,
            Self::AbletonStyle => COPY_PRESET_DESC_ABLETON,
            Self::LogicStyle => COPY_PRESET_DESC_LOGIC,
            Self::ProToolsStyle => COPY_PRESET_DESC_PRO_TOOLS,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum A11yKeyCode {
    KeyA,
    KeyB,
    KeyC,
    KeyD,
    KeyE,
    KeyF,
    KeyG,
    KeyH,
    KeyI,
    KeyJ,
    KeyK,
    KeyL,
    KeyM,
    KeyN,
    KeyO,
    KeyP,
    KeyQ,
    KeyR,
    KeyS,
    KeyT,
    KeyU,
    KeyV,
    KeyW,
    KeyX,
    KeyY,
    KeyZ,
    Digit0,
    Digit1,
    Digit2,
    Digit3,
    Digit4,
    Digit5,
    Digit6,
    Digit7,
    Digit8,
    Digit9,
    F1,
    F2,
    F3,
    F4,
    F5,
    F6,
    F7,
    F8,
    F9,
    F10,
    F11,
    F12,
    Numpad0,
    Numpad1,
    Numpad2,
    Numpad3,
    Numpad4,
    Numpad5,
    Numpad6,
    Numpad7,
    Numpad8,
    Numpad9,
    NumpadEnter,
    NumpadMultiply,
    Space,
    Enter,
    Escape,
    Tab,
    Backspace,
    Delete,
    ArrowUp,
    ArrowDown,
    ArrowLeft,
    ArrowRight,
    Home,
    End,
    PageUp,
    PageDown,
    Minus,
    Equal,
    BracketLeft,
    BracketRight,
    Semicolon,
    Backquote,
    Comma,
    Period,
    Slash,
}

impl A11yKeyCode {
    #[must_use]
    pub const fn display_label(self) -> &'static str {
        match self {
            Self::KeyA => "A",
            Self::KeyB => "B",
            Self::KeyC => "C",
            Self::KeyD => "D",
            Self::KeyE => "E",
            Self::KeyF => "F",
            Self::KeyG => "G",
            Self::KeyH => "H",
            Self::KeyI => "I",
            Self::KeyJ => "J",
            Self::KeyK => "K",
            Self::KeyL => "L",
            Self::KeyM => "M",
            Self::KeyN => "N",
            Self::KeyO => "O",
            Self::KeyP => "P",
            Self::KeyQ => "Q",
            Self::KeyR => "R",
            Self::KeyS => "S",
            Self::KeyT => "T",
            Self::KeyU => "U",
            Self::KeyV => "V",
            Self::KeyW => "W",
            Self::KeyX => "X",
            Self::KeyY => "Y",
            Self::KeyZ => "Z",
            Self::Digit0 => "0",
            Self::Digit1 => "1",
            Self::Digit2 => "2",
            Self::Digit3 => "3",
            Self::Digit4 => "4",
            Self::Digit5 => "5",
            Self::Digit6 => "6",
            Self::Digit7 => "7",
            Self::Digit8 => "8",
            Self::Digit9 => "9",
            Self::F1 => "F1",
            Self::F2 => "F2",
            Self::F3 => "F3",
            Self::F4 => "F4",
            Self::F5 => "F5",
            Self::F6 => "F6",
            Self::F7 => "F7",
            Self::F8 => "F8",
            Self::F9 => "F9",
            Self::F10 => "F10",
            Self::F11 => "F11",
            Self::F12 => "F12",
            Self::Numpad0 => "小键盘0",
            Self::Numpad1 => "小键盘1",
            Self::Numpad2 => "小键盘2",
            Self::Numpad3 => "小键盘3",
            Self::Numpad4 => "小键盘4",
            Self::Numpad5 => "小键盘5",
            Self::Numpad6 => "小键盘6",
            Self::Numpad7 => "小键盘7",
            Self::Numpad8 => "小键盘8",
            Self::Numpad9 => "小键盘9",
            Self::NumpadEnter => COPY_KEY_NUMPAD_ENTER,
            Self::NumpadMultiply => COPY_KEY_NUMPAD_MUL,
            Self::Space => COPY_KEY_SPACE,
            Self::Enter => COPY_KEY_ENTER,
            Self::Escape => COPY_KEY_ESCAPE,
            Self::Tab => COPY_KEY_TAB,
            Self::Backspace => COPY_KEY_BACKSPACE,
            Self::Delete => COPY_KEY_DELETE,
            Self::ArrowUp => COPY_KEY_UP,
            Self::ArrowDown => COPY_KEY_DOWN,
            Self::ArrowLeft => COPY_KEY_LEFT,
            Self::ArrowRight => COPY_KEY_RIGHT,
            Self::Home => COPY_KEY_HOME,
            Self::End => COPY_KEY_END,
            Self::PageUp => COPY_KEY_PAGE_UP,
            Self::PageDown => COPY_KEY_PAGE_DOWN,
            Self::Minus => "-",
            Self::Equal => "=",
            Self::BracketLeft => "[",
            Self::BracketRight => "]",
            Self::Semicolon => ";",
            Self::Backquote => "`",
            Self::Comma => ",",
            Self::Period => ".",
            Self::Slash => "/",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default, Serialize, Deserialize)]
pub struct A11yKeyModifiers {
    #[serde(default)]
    pub primary: bool,
    #[serde(default)]
    pub shift: bool,
    #[serde(default)]
    pub alt: bool,
}

impl A11yKeyModifiers {
    pub const NONE: Self = Self {
        primary: false,
        shift: false,
        alt: false,
    };

    pub const PRIMARY: Self = Self {
        primary: true,
        shift: false,
        alt: false,
    };

    pub const SHIFT: Self = Self {
        primary: false,
        shift: true,
        alt: false,
    };

    pub const ALT: Self = Self {
        primary: false,
        shift: false,
        alt: true,
    };

    pub const PRIMARY_SHIFT: Self = Self {
        primary: true,
        shift: true,
        alt: false,
    };

    pub const PRIMARY_ALT: Self = Self {
        primary: true,
        shift: false,
        alt: true,
    };

    #[must_use]
    pub const fn is_empty(self) -> bool {
        !self.primary && !self.shift && !self.alt
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct A11yKeyChord {
    pub code: A11yKeyCode,
    #[serde(default)]
    pub modifiers: A11yKeyModifiers,
}

impl A11yKeyChord {
    #[must_use]
    pub const fn new(code: A11yKeyCode, modifiers: A11yKeyModifiers) -> Self {
        Self { code, modifiers }
    }

    #[must_use]
    pub const fn bare(code: A11yKeyCode) -> Self {
        Self::new(code, A11yKeyModifiers::NONE)
    }

    #[must_use]
    pub const fn reserved_reason(self) -> Option<ReservedKeyReason> {
        match self.code {
            A11yKeyCode::Tab if !self.modifiers.primary && !self.modifiers.alt => {
                Some(ReservedKeyReason::FocusTraversalTab)
            }
            A11yKeyCode::F6 if !self.modifiers.primary && !self.modifiers.alt => {
                Some(ReservedKeyReason::RegionJumpF6)
            }
            A11yKeyCode::Escape if self.modifiers.is_empty() => {
                Some(ReservedKeyReason::ModalCancelEscape)
            }
            _ => None,
        }
    }

    #[must_use]
    pub fn format_display(self) -> String {
        let mut parts: Vec<&str> = Vec::with_capacity(4);
        if self.modifiers.primary {
            parts.push("Ctrl");
        }
        if self.modifiers.alt {
            parts.push("Alt");
        }
        if self.modifiers.shift {
            parts.push("Shift");
        }
        parts.push(self.code.display_label());
        parts.join("+")
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ReservedKeyReason {
    FocusTraversalTab,
    RegionJumpF6,
    ModalCancelEscape,
}

impl ReservedKeyReason {
    #[must_use]
    pub const fn guidance_zh(self) -> &'static str {
        match self {
            Self::FocusTraversalTab => COPY_RESERVED_TAB_GUIDE,
            Self::RegionJumpF6 => COPY_RESERVED_F6_GUIDE,
            Self::ModalCancelEscape => COPY_RESERVED_ESCAPE_GUIDE,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeymapCommandDescriptor {
    pub id: &'static str,
    pub title: &'static str,
    pub category: &'static str,
    pub scope: A11yKeyScope,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ConflictKind {
    SameScope,
    GlobalShadowsLocal,
    LocalShadowedByGlobal,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeymapConflictEntry {
    pub command_id: String,
    pub command_title: String,
    pub scope: A11yKeyScope,
    pub chord: A11yKeyChord,
    pub kind: ConflictKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShadowingNotice {
    pub other_command_id: String,
    pub other_command_title: String,
    pub other_scope: A11yKeyScope,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConflictResolutionStrategy {
    Swap,
    Replace,
    CoexistScoped,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum CaptureMode {
    #[default]
    Idle,
    Recording {
        command_id: String,
        scope: A11yKeyScope,
    },
    ConflictDialog {
        command_id: String,
        scope: A11yKeyScope,
        chord: A11yKeyChord,
        conflicts: Vec<KeymapConflictEntry>,
        can_coexist: bool,
    },
    ReservedBlocked {
        command_id: String,
        scope: A11yKeyScope,
        chord: A11yKeyChord,
        reason: ReservedKeyReason,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum ConfigTransferState {
    #[default]
    Idle,
    Exported {
        summary: String,
        payload_json: String,
    },
    Imported {
        summary: String,
        applied_overrides: usize,
        fallback_used: bool,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BindingRowView {
    pub command_id: String,
    pub title: String,
    pub category: String,
    pub scope: A11yKeyScope,
    pub active_chord: Option<A11yKeyChord>,
    pub default_chord: Option<A11yKeyChord>,
    pub is_customized: bool,
    pub shadowing: Vec<ShadowingNotice>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeymapUndoSnapshot {
    pub preset: A11yPresetId,
    pub overrides: BTreeMap<String, Option<A11yKeyChord>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PersistedKeymapConfig {
    pub schema_version: u32,
    pub preset: A11yPresetId,
    pub overrides: BTreeMap<String, Option<A11yKeyChord>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum A11yKeymapPanelAction {
    SelectTheme(DawThemeId),
    SwitchPreset(A11yPresetId),
    SetScopeFilter(Option<A11yKeyScope>),
    SetSearchQuery(String),
    ToggleCustomOnly,
    ToggleShadowedOnly,
    FocusRow(usize),
    MoveFocus(isize),
    ActivateFocusedRow,
    BeginRecording(String),
    FeedKeyChord(A11yKeyChord),
    ResolveConflict(ConflictResolutionStrategy),
    CancelRecording,
    ResetSingleBinding(String),
    ResetAllBindings,
    Undo,
    Redo,
    ExportConfig,
    ImportConfig(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeyCaptureStepResult {
    Updated,
    Started,
    Cancelled,
    Cleared,
    Bound,
    ConflictDetected(usize),
    ReservedBlocked(ReservedKeyReason),
    Resolved(ConflictResolutionStrategy),
    NoOp,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct A11yKeymapPanelState {
    pub theme: DawThemeId,
    pub preset: A11yPresetId,
    pub overrides: BTreeMap<String, Option<A11yKeyChord>>,
    pub scope_filter: Option<A11yKeyScope>,
    pub search_query: String,
    pub custom_only: bool,
    pub shadowed_only: bool,
    pub focused_row: usize,
    pub capture: CaptureMode,
    pub undo_stack: Vec<KeymapUndoSnapshot>,
    pub redo_stack: Vec<KeymapUndoSnapshot>,
    pub transfer_state: ConfigTransferState,
    pub status_notice: String,
}

impl Default for A11yKeymapPanelState {
    fn default() -> Self {
        Self::new(DawThemeId::Dark, A11yPresetId::Standard)
    }
}

pub const COMMAND_CATALOG: &[KeymapCommandDescriptor] = &[
    KeymapCommandDescriptor {
        id: "global.save_project",
        title: "保存工程",
        category: "工程文件",
        scope: A11yKeyScope::Global,
    },
    KeymapCommandDescriptor {
        id: "global.undo",
        title: "撤销编辑",
        category: "编辑历史",
        scope: A11yKeyScope::Global,
    },
    KeymapCommandDescriptor {
        id: "global.redo",
        title: "重做编辑",
        category: "编辑历史",
        scope: A11yKeyScope::Global,
    },
    KeymapCommandDescriptor {
        id: "global.command_palette",
        title: "打开命令面板",
        category: "全局导航",
        scope: A11yKeyScope::Global,
    },
    KeymapCommandDescriptor {
        id: "global.toggle_keymap_panel",
        title: "打开快捷键工作台",
        category: "全局导航",
        scope: A11yKeyScope::Global,
    },
    KeymapCommandDescriptor {
        id: "transport.play_pause",
        title: "播放或暂停",
        category: "走带",
        scope: A11yKeyScope::Transport,
    },
    KeymapCommandDescriptor {
        id: "transport.record",
        title: "开始或停止录制",
        category: "走带",
        scope: A11yKeyScope::Transport,
    },
    KeymapCommandDescriptor {
        id: "transport.loop_toggle",
        title: "开关循环区间",
        category: "走带",
        scope: A11yKeyScope::Transport,
    },
    KeymapCommandDescriptor {
        id: "transport.return_zero",
        title: "回到工程起点",
        category: "走带",
        scope: A11yKeyScope::Transport,
    },
    KeymapCommandDescriptor {
        id: "transport.metronome",
        title: "开关节拍器",
        category: "走带",
        scope: A11yKeyScope::Transport,
    },
    KeymapCommandDescriptor {
        id: "browser.focus_search",
        title: "定位素材检索框",
        category: "素材浏览",
        scope: A11yKeyScope::Browser,
    },
    KeymapCommandDescriptor {
        id: "browser.audition_item",
        title: "试听当前素材",
        category: "素材浏览",
        scope: A11yKeyScope::Browser,
    },
    KeymapCommandDescriptor {
        id: "browser.insert_to_track",
        title: "插入素材至当前轨道",
        category: "素材浏览",
        scope: A11yKeyScope::Browser,
    },
    KeymapCommandDescriptor {
        id: "timeline.split_clip",
        title: "切分选中片段",
        category: "时间轴编曲",
        scope: A11yKeyScope::Timeline,
    },
    KeymapCommandDescriptor {
        id: "timeline.duplicate_clip",
        title: "复制并顺延片段",
        category: "时间轴编曲",
        scope: A11yKeyScope::Timeline,
    },
    KeymapCommandDescriptor {
        id: "timeline.toggle_automation",
        title: "显示或隐藏自动化包络",
        category: "时间轴编曲",
        scope: A11yKeyScope::Timeline,
    },
    KeymapCommandDescriptor {
        id: "timeline.mute_clip",
        title: "静音选中片段",
        category: "时间轴编曲",
        scope: A11yKeyScope::Timeline,
    },
    KeymapCommandDescriptor {
        id: "piano_roll.quantize",
        title: "量化选中音符",
        category: "音符编辑",
        scope: A11yKeyScope::PianoRoll,
    },
    KeymapCommandDescriptor {
        id: "piano_roll.transpose_octave_up",
        title: "升高一个八度",
        category: "音符编辑",
        scope: A11yKeyScope::PianoRoll,
    },
    KeymapCommandDescriptor {
        id: "piano_roll.transpose_octave_down",
        title: "降低一个八度",
        category: "音符编辑",
        scope: A11yKeyScope::PianoRoll,
    },
    KeymapCommandDescriptor {
        id: "piano_roll.legato",
        title: "连音延伸至下一音符",
        category: "音符编辑",
        scope: A11yKeyScope::PianoRoll,
    },
    KeymapCommandDescriptor {
        id: "mixer.toggle_solo",
        title: "切换轨道独奏",
        category: "混音控制",
        scope: A11yKeyScope::Mixer,
    },
    KeymapCommandDescriptor {
        id: "mixer.toggle_mute",
        title: "切换轨道静音",
        category: "混音控制",
        scope: A11yKeyScope::Mixer,
    },
    KeymapCommandDescriptor {
        id: "mixer.toggle_sends",
        title: "展开或收起发送通道",
        category: "混音控制",
        scope: A11yKeyScope::Mixer,
    },
    KeymapCommandDescriptor {
        id: "inspector.toggle_panel",
        title: "展开或收起右侧检查器",
        category: "参数检查",
        scope: A11yKeyScope::Inspector,
    },
    KeymapCommandDescriptor {
        id: "inspector.reset_param",
        title: "重置当前参数值",
        category: "参数检查",
        scope: A11yKeyScope::Inspector,
    },
    KeymapCommandDescriptor {
        id: "modal.confirm_primary",
        title: "确认当前对话框操作",
        category: "弹窗交互",
        scope: A11yKeyScope::Modal,
    },
    KeymapCommandDescriptor {
        id: "modal.apply_and_stay",
        title: "应用更改并保持打开",
        category: "弹窗交互",
        scope: A11yKeyScope::Modal,
    },
    KeymapCommandDescriptor {
        id: "notation.toggle_view",
        title: "切换乐谱视图",
        category: "乐谱编排",
        scope: A11yKeyScope::Notation,
    },
    KeymapCommandDescriptor {
        id: "notation.add_tie",
        title: "添加延音连线",
        category: "乐谱编排",
        scope: A11yKeyScope::Notation,
    },
];

#[must_use]
pub fn preset_default_bindings(preset: A11yPresetId) -> BTreeMap<String, A11yKeyChord> {
    let mut map = BTreeMap::new();
    let pairs: &[(&str, A11yKeyChord)] = match preset {
        A11yPresetId::Standard => &[
            (
                "global.save_project",
                A11yKeyChord::new(A11yKeyCode::KeyS, A11yKeyModifiers::PRIMARY),
            ),
            (
                "global.undo",
                A11yKeyChord::new(A11yKeyCode::KeyZ, A11yKeyModifiers::PRIMARY),
            ),
            (
                "global.redo",
                A11yKeyChord::new(A11yKeyCode::KeyZ, A11yKeyModifiers::PRIMARY_SHIFT),
            ),
            (
                "global.command_palette",
                A11yKeyChord::new(A11yKeyCode::KeyK, A11yKeyModifiers::PRIMARY),
            ),
            (
                "global.toggle_keymap_panel",
                A11yKeyChord::new(A11yKeyCode::Slash, A11yKeyModifiers::PRIMARY),
            ),
            (
                "transport.play_pause",
                A11yKeyChord::bare(A11yKeyCode::Space),
            ),
            ("transport.record", A11yKeyChord::bare(A11yKeyCode::KeyR)),
            (
                "transport.loop_toggle",
                A11yKeyChord::bare(A11yKeyCode::KeyL),
            ),
            (
                "transport.return_zero",
                A11yKeyChord::bare(A11yKeyCode::Home),
            ),
            ("transport.metronome", A11yKeyChord::bare(A11yKeyCode::KeyC)),
            (
                "browser.focus_search",
                A11yKeyChord::new(A11yKeyCode::KeyF, A11yKeyModifiers::PRIMARY),
            ),
            (
                "browser.audition_item",
                A11yKeyChord::bare(A11yKeyCode::KeyP),
            ),
            (
                "browser.insert_to_track",
                A11yKeyChord::new(A11yKeyCode::Enter, A11yKeyModifiers::PRIMARY),
            ),
            ("timeline.split_clip", A11yKeyChord::bare(A11yKeyCode::KeyE)),
            (
                "timeline.duplicate_clip",
                A11yKeyChord::new(A11yKeyCode::KeyD, A11yKeyModifiers::PRIMARY),
            ),
            (
                "timeline.toggle_automation",
                A11yKeyChord::bare(A11yKeyCode::KeyA),
            ),
            (
                "timeline.mute_clip",
                A11yKeyChord::bare(A11yKeyCode::Digit0),
            ),
            ("piano_roll.quantize", A11yKeyChord::bare(A11yKeyCode::KeyQ)),
            (
                "piano_roll.transpose_octave_up",
                A11yKeyChord::new(A11yKeyCode::ArrowUp, A11yKeyModifiers::SHIFT),
            ),
            (
                "piano_roll.transpose_octave_down",
                A11yKeyChord::new(A11yKeyCode::ArrowDown, A11yKeyModifiers::SHIFT),
            ),
            ("piano_roll.legato", A11yKeyChord::bare(A11yKeyCode::KeyG)),
            ("mixer.toggle_solo", A11yKeyChord::bare(A11yKeyCode::KeyS)),
            ("mixer.toggle_mute", A11yKeyChord::bare(A11yKeyCode::KeyM)),
            (
                "mixer.toggle_sends",
                A11yKeyChord::new(A11yKeyCode::Tab, A11yKeyModifiers::PRIMARY),
            ),
            (
                "inspector.toggle_panel",
                A11yKeyChord::bare(A11yKeyCode::KeyI),
            ),
            (
                "inspector.reset_param",
                A11yKeyChord::new(A11yKeyCode::Backspace, A11yKeyModifiers::ALT),
            ),
            (
                "modal.confirm_primary",
                A11yKeyChord::new(A11yKeyCode::Enter, A11yKeyModifiers::PRIMARY),
            ),
            (
                "modal.apply_and_stay",
                A11yKeyChord::new(A11yKeyCode::Enter, A11yKeyModifiers::ALT),
            ),
            (
                "notation.toggle_view",
                A11yKeyChord::bare(A11yKeyCode::KeyN),
            ),
            ("notation.add_tie", A11yKeyChord::bare(A11yKeyCode::KeyT)),
        ],
        A11yPresetId::AbletonStyle => &[
            (
                "global.save_project",
                A11yKeyChord::new(A11yKeyCode::KeyS, A11yKeyModifiers::PRIMARY),
            ),
            (
                "global.undo",
                A11yKeyChord::new(A11yKeyCode::KeyZ, A11yKeyModifiers::PRIMARY),
            ),
            (
                "global.redo",
                A11yKeyChord::new(A11yKeyCode::KeyY, A11yKeyModifiers::PRIMARY),
            ),
            (
                "global.command_palette",
                A11yKeyChord::new(A11yKeyCode::KeyK, A11yKeyModifiers::PRIMARY),
            ),
            (
                "global.toggle_keymap_panel",
                A11yKeyChord::new(A11yKeyCode::Comma, A11yKeyModifiers::PRIMARY),
            ),
            (
                "transport.play_pause",
                A11yKeyChord::bare(A11yKeyCode::Space),
            ),
            ("transport.record", A11yKeyChord::bare(A11yKeyCode::F9)),
            (
                "transport.loop_toggle",
                A11yKeyChord::new(A11yKeyCode::KeyL, A11yKeyModifiers::PRIMARY),
            ),
            (
                "transport.return_zero",
                A11yKeyChord::bare(A11yKeyCode::Home),
            ),
            ("transport.metronome", A11yKeyChord::bare(A11yKeyCode::KeyO)),
            (
                "browser.focus_search",
                A11yKeyChord::new(A11yKeyCode::KeyF, A11yKeyModifiers::PRIMARY),
            ),
            (
                "browser.audition_item",
                A11yKeyChord::bare(A11yKeyCode::ArrowRight),
            ),
            (
                "browser.insert_to_track",
                A11yKeyChord::new(A11yKeyCode::Enter, A11yKeyModifiers::PRIMARY),
            ),
            (
                "timeline.split_clip",
                A11yKeyChord::new(A11yKeyCode::KeyE, A11yKeyModifiers::PRIMARY),
            ),
            (
                "timeline.duplicate_clip",
                A11yKeyChord::new(A11yKeyCode::KeyD, A11yKeyModifiers::PRIMARY),
            ),
            (
                "timeline.toggle_automation",
                A11yKeyChord::bare(A11yKeyCode::KeyA),
            ),
            (
                "timeline.mute_clip",
                A11yKeyChord::bare(A11yKeyCode::Digit0),
            ),
            (
                "piano_roll.quantize",
                A11yKeyChord::new(A11yKeyCode::KeyU, A11yKeyModifiers::PRIMARY),
            ),
            (
                "piano_roll.transpose_octave_up",
                A11yKeyChord::new(A11yKeyCode::ArrowUp, A11yKeyModifiers::SHIFT),
            ),
            (
                "piano_roll.transpose_octave_down",
                A11yKeyChord::new(A11yKeyCode::ArrowDown, A11yKeyModifiers::SHIFT),
            ),
            ("piano_roll.legato", A11yKeyChord::bare(A11yKeyCode::KeyG)),
            ("mixer.toggle_solo", A11yKeyChord::bare(A11yKeyCode::KeyS)),
            ("mixer.toggle_mute", A11yKeyChord::bare(A11yKeyCode::Digit0)),
            (
                "mixer.toggle_sends",
                A11yKeyChord::new(A11yKeyCode::Tab, A11yKeyModifiers::PRIMARY),
            ),
            (
                "inspector.toggle_panel",
                A11yKeyChord::new(A11yKeyCode::KeyI, A11yKeyModifiers::PRIMARY_ALT),
            ),
            (
                "inspector.reset_param",
                A11yKeyChord::new(A11yKeyCode::Delete, A11yKeyModifiers::ALT),
            ),
            (
                "modal.confirm_primary",
                A11yKeyChord::new(A11yKeyCode::Enter, A11yKeyModifiers::PRIMARY),
            ),
            (
                "modal.apply_and_stay",
                A11yKeyChord::new(A11yKeyCode::Enter, A11yKeyModifiers::ALT),
            ),
            (
                "notation.toggle_view",
                A11yKeyChord::bare(A11yKeyCode::KeyN),
            ),
            ("notation.add_tie", A11yKeyChord::bare(A11yKeyCode::KeyT)),
        ],
        A11yPresetId::LogicStyle => &[
            (
                "global.save_project",
                A11yKeyChord::new(A11yKeyCode::KeyS, A11yKeyModifiers::PRIMARY),
            ),
            (
                "global.undo",
                A11yKeyChord::new(A11yKeyCode::KeyZ, A11yKeyModifiers::PRIMARY),
            ),
            (
                "global.redo",
                A11yKeyChord::new(A11yKeyCode::KeyZ, A11yKeyModifiers::PRIMARY_SHIFT),
            ),
            (
                "global.command_palette",
                A11yKeyChord::new(A11yKeyCode::KeyK, A11yKeyModifiers::PRIMARY),
            ),
            (
                "global.toggle_keymap_panel",
                A11yKeyChord::new(A11yKeyCode::KeyK, A11yKeyModifiers::ALT),
            ),
            (
                "transport.play_pause",
                A11yKeyChord::bare(A11yKeyCode::Space),
            ),
            ("transport.record", A11yKeyChord::bare(A11yKeyCode::KeyR)),
            (
                "transport.loop_toggle",
                A11yKeyChord::bare(A11yKeyCode::KeyC),
            ),
            (
                "transport.return_zero",
                A11yKeyChord::bare(A11yKeyCode::NumpadEnter),
            ),
            ("transport.metronome", A11yKeyChord::bare(A11yKeyCode::KeyK)),
            (
                "browser.focus_search",
                A11yKeyChord::new(A11yKeyCode::KeyF, A11yKeyModifiers::PRIMARY),
            ),
            (
                "browser.audition_item",
                A11yKeyChord::bare(A11yKeyCode::KeyP),
            ),
            (
                "browser.insert_to_track",
                A11yKeyChord::new(A11yKeyCode::Enter, A11yKeyModifiers::PRIMARY),
            ),
            (
                "timeline.split_clip",
                A11yKeyChord::new(A11yKeyCode::KeyT, A11yKeyModifiers::PRIMARY),
            ),
            (
                "timeline.duplicate_clip",
                A11yKeyChord::new(A11yKeyCode::KeyR, A11yKeyModifiers::PRIMARY),
            ),
            (
                "timeline.toggle_automation",
                A11yKeyChord::bare(A11yKeyCode::KeyA),
            ),
            ("timeline.mute_clip", A11yKeyChord::bare(A11yKeyCode::KeyM)),
            ("piano_roll.quantize", A11yKeyChord::bare(A11yKeyCode::KeyQ)),
            (
                "piano_roll.transpose_octave_up",
                A11yKeyChord::new(A11yKeyCode::ArrowUp, A11yKeyModifiers::SHIFT),
            ),
            (
                "piano_roll.transpose_octave_down",
                A11yKeyChord::new(A11yKeyCode::ArrowDown, A11yKeyModifiers::SHIFT),
            ),
            ("piano_roll.legato", A11yKeyChord::bare(A11yKeyCode::KeyL)),
            ("mixer.toggle_solo", A11yKeyChord::bare(A11yKeyCode::KeyS)),
            ("mixer.toggle_mute", A11yKeyChord::bare(A11yKeyCode::KeyM)),
            ("mixer.toggle_sends", A11yKeyChord::bare(A11yKeyCode::KeyX)),
            (
                "inspector.toggle_panel",
                A11yKeyChord::bare(A11yKeyCode::KeyI),
            ),
            (
                "inspector.reset_param",
                A11yKeyChord::new(A11yKeyCode::Backspace, A11yKeyModifiers::ALT),
            ),
            (
                "modal.confirm_primary",
                A11yKeyChord::new(A11yKeyCode::Enter, A11yKeyModifiers::PRIMARY),
            ),
            (
                "modal.apply_and_stay",
                A11yKeyChord::new(A11yKeyCode::Enter, A11yKeyModifiers::ALT),
            ),
            (
                "notation.toggle_view",
                A11yKeyChord::bare(A11yKeyCode::KeyN),
            ),
            ("notation.add_tie", A11yKeyChord::bare(A11yKeyCode::KeyT)),
        ],
        A11yPresetId::ProToolsStyle => &[
            (
                "global.save_project",
                A11yKeyChord::new(A11yKeyCode::KeyS, A11yKeyModifiers::PRIMARY),
            ),
            (
                "global.undo",
                A11yKeyChord::new(A11yKeyCode::KeyZ, A11yKeyModifiers::PRIMARY),
            ),
            (
                "global.redo",
                A11yKeyChord::new(A11yKeyCode::KeyZ, A11yKeyModifiers::PRIMARY_SHIFT),
            ),
            (
                "global.command_palette",
                A11yKeyChord::new(A11yKeyCode::KeyK, A11yKeyModifiers::PRIMARY),
            ),
            (
                "global.toggle_keymap_panel",
                A11yKeyChord::new(A11yKeyCode::Equal, A11yKeyModifiers::PRIMARY),
            ),
            (
                "transport.play_pause",
                A11yKeyChord::bare(A11yKeyCode::Space),
            ),
            ("transport.record", A11yKeyChord::bare(A11yKeyCode::Numpad3)),
            (
                "transport.loop_toggle",
                A11yKeyChord::bare(A11yKeyCode::Numpad4),
            ),
            (
                "transport.return_zero",
                A11yKeyChord::bare(A11yKeyCode::NumpadEnter),
            ),
            (
                "transport.metronome",
                A11yKeyChord::bare(A11yKeyCode::Numpad7),
            ),
            (
                "browser.focus_search",
                A11yKeyChord::new(A11yKeyCode::KeyF, A11yKeyModifiers::PRIMARY),
            ),
            (
                "browser.audition_item",
                A11yKeyChord::bare(A11yKeyCode::KeyP),
            ),
            (
                "browser.insert_to_track",
                A11yKeyChord::new(A11yKeyCode::Enter, A11yKeyModifiers::PRIMARY),
            ),
            ("timeline.split_clip", A11yKeyChord::bare(A11yKeyCode::KeyB)),
            (
                "timeline.duplicate_clip",
                A11yKeyChord::new(A11yKeyCode::KeyD, A11yKeyModifiers::PRIMARY),
            ),
            (
                "timeline.toggle_automation",
                A11yKeyChord::new(A11yKeyCode::KeyA, A11yKeyModifiers::ALT),
            ),
            (
                "timeline.mute_clip",
                A11yKeyChord::new(A11yKeyCode::KeyM, A11yKeyModifiers::PRIMARY),
            ),
            (
                "piano_roll.quantize",
                A11yKeyChord::new(A11yKeyCode::Digit0, A11yKeyModifiers::ALT),
            ),
            (
                "piano_roll.transpose_octave_up",
                A11yKeyChord::new(A11yKeyCode::ArrowUp, A11yKeyModifiers::SHIFT),
            ),
            (
                "piano_roll.transpose_octave_down",
                A11yKeyChord::new(A11yKeyCode::ArrowDown, A11yKeyModifiers::SHIFT),
            ),
            ("piano_roll.legato", A11yKeyChord::bare(A11yKeyCode::KeyG)),
            (
                "mixer.toggle_solo",
                A11yKeyChord::new(A11yKeyCode::KeyS, A11yKeyModifiers::SHIFT),
            ),
            (
                "mixer.toggle_mute",
                A11yKeyChord::new(A11yKeyCode::KeyM, A11yKeyModifiers::SHIFT),
            ),
            (
                "mixer.toggle_sends",
                A11yKeyChord::new(A11yKeyCode::KeyV, A11yKeyModifiers::PRIMARY_ALT),
            ),
            (
                "inspector.toggle_panel",
                A11yKeyChord::bare(A11yKeyCode::KeyI),
            ),
            (
                "inspector.reset_param",
                A11yKeyChord::new(A11yKeyCode::Backspace, A11yKeyModifiers::ALT),
            ),
            (
                "modal.confirm_primary",
                A11yKeyChord::new(A11yKeyCode::Enter, A11yKeyModifiers::PRIMARY),
            ),
            (
                "modal.apply_and_stay",
                A11yKeyChord::new(A11yKeyCode::Enter, A11yKeyModifiers::ALT),
            ),
            (
                "notation.toggle_view",
                A11yKeyChord::bare(A11yKeyCode::KeyN),
            ),
            ("notation.add_tie", A11yKeyChord::bare(A11yKeyCode::KeyT)),
        ],
    };

    for &(id, chord) in pairs {
        map.insert(id.to_string(), chord);
    }
    map
}

#[must_use]
pub fn find_command_descriptor(command_id: &str) -> Option<&'static KeymapCommandDescriptor> {
    COMMAND_CATALOG.iter().find(|cmd| cmd.id == command_id)
}

impl A11yKeymapPanelState {
    #[must_use]
    pub fn new(theme: DawThemeId, preset: A11yPresetId) -> Self {
        Self {
            theme,
            preset,
            overrides: BTreeMap::new(),
            scope_filter: None,
            search_query: String::new(),
            custom_only: false,
            shadowed_only: false,
            focused_row: 0,
            capture: CaptureMode::Idle,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            transfer_state: ConfigTransferState::Idle,
            status_notice: COPY_STATUS_READY.to_string(),
        }
    }

    #[must_use]
    pub fn default_chord_for(&self, command_id: &str) -> Option<A11yKeyChord> {
        preset_default_bindings(self.preset)
            .get(command_id)
            .copied()
    }

    #[must_use]
    pub fn active_chord_for(&self, command_id: &str) -> Option<A11yKeyChord> {
        if let Some(overridden) = self.overrides.get(command_id) {
            return *overridden;
        }
        self.default_chord_for(command_id)
    }

    #[must_use]
    pub fn is_customized(&self, command_id: &str) -> bool {
        self.active_chord_for(command_id) != self.default_chord_for(command_id)
    }

    #[must_use]
    pub fn customized_count(&self) -> usize {
        COMMAND_CATALOG
            .iter()
            .filter(|cmd| self.is_customized(cmd.id))
            .count()
    }

    #[must_use]
    pub fn can_undo(&self) -> bool {
        !self.undo_stack.is_empty()
    }

    #[must_use]
    pub fn can_redo(&self) -> bool {
        !self.redo_stack.is_empty()
    }

    #[must_use]
    pub fn detect_conflicts_for(
        &self,
        command_id: &str,
        scope: A11yKeyScope,
        chord: A11yKeyChord,
    ) -> Vec<KeymapConflictEntry> {
        let mut conflicts = Vec::new();
        for cmd in COMMAND_CATALOG {
            if cmd.id == command_id {
                continue;
            }
            if self.active_chord_for(cmd.id) != Some(chord) {
                continue;
            }
            let kind = if cmd.scope == scope {
                Some(ConflictKind::SameScope)
            } else if scope == A11yKeyScope::Global && cmd.scope != A11yKeyScope::Global {
                Some(ConflictKind::GlobalShadowsLocal)
            } else if scope != A11yKeyScope::Global && cmd.scope == A11yKeyScope::Global {
                Some(ConflictKind::LocalShadowedByGlobal)
            } else {
                None
            };
            if let Some(conflict_kind) = kind {
                conflicts.push(KeymapConflictEntry {
                    command_id: cmd.id.to_string(),
                    command_title: cmd.title.to_string(),
                    scope: cmd.scope,
                    chord,
                    kind: conflict_kind,
                });
            }
        }
        conflicts
    }

    #[must_use]
    pub fn evaluate_all_rows(&self) -> Vec<BindingRowView> {
        let defaults = preset_default_bindings(self.preset);
        let mut active_map: BTreeMap<&'static str, Option<A11yKeyChord>> = BTreeMap::new();
        for cmd in COMMAND_CATALOG {
            let chord = if let Some(ov) = self.overrides.get(cmd.id) {
                *ov
            } else {
                defaults.get(cmd.id).copied()
            };
            active_map.insert(cmd.id, chord);
        }

        let mut rows = Vec::with_capacity(COMMAND_CATALOG.len());
        for cmd in COMMAND_CATALOG {
            let active_chord = active_map.get(cmd.id).copied().flatten();
            let default_chord = defaults.get(cmd.id).copied();
            let mut shadowing = Vec::new();
            if let Some(chord) = active_chord {
                for other in COMMAND_CATALOG {
                    if other.id == cmd.id {
                        continue;
                    }
                    let is_global_local_pair = (cmd.scope == A11yKeyScope::Global
                        && other.scope != A11yKeyScope::Global)
                        || (cmd.scope != A11yKeyScope::Global
                            && other.scope == A11yKeyScope::Global);
                    if is_global_local_pair
                        && active_map.get(other.id).copied().flatten() == Some(chord)
                    {
                        shadowing.push(ShadowingNotice {
                            other_command_id: other.id.to_string(),
                            other_command_title: other.title.to_string(),
                            other_scope: other.scope,
                        });
                    }
                }
            }
            rows.push(BindingRowView {
                command_id: cmd.id.to_string(),
                title: cmd.title.to_string(),
                category: cmd.category.to_string(),
                scope: cmd.scope,
                active_chord,
                default_chord,
                is_customized: active_chord != default_chord,
                shadowing,
            });
        }
        rows
    }

    #[must_use]
    pub fn filtered_rows(&self) -> Vec<BindingRowView> {
        let query = self.search_query.trim().to_ascii_lowercase();
        self.evaluate_all_rows()
            .into_iter()
            .filter(|row| {
                if let Some(scope) = self.scope_filter
                    && row.scope != scope
                {
                    return false;
                }
                if self.custom_only && !row.is_customized {
                    return false;
                }
                if self.shadowed_only && row.shadowing.is_empty() {
                    return false;
                }
                if query.is_empty() {
                    return true;
                }
                let chord_text = row
                    .active_chord
                    .map(A11yKeyChord::format_display)
                    .unwrap_or_default()
                    .to_ascii_lowercase();
                row.title.to_ascii_lowercase().contains(&query)
                    || row.category.to_ascii_lowercase().contains(&query)
                    || row.scope.label_zh().to_ascii_lowercase().contains(&query)
                    || chord_text.contains(&query)
            })
            .collect()
    }

    #[must_use]
    pub fn shadowed_count(&self) -> usize {
        self.evaluate_all_rows()
            .iter()
            .filter(|row| !row.shadowing.is_empty())
            .count()
    }

    #[must_use]
    pub fn same_scope_conflict_count(&self) -> usize {
        let mut seen: BTreeSet<(A11yKeyScope, A11yKeyChord)> = BTreeSet::new();
        let mut conflicts = 0usize;
        for cmd in COMMAND_CATALOG {
            if let Some(chord) = self.active_chord_for(cmd.id)
                && !seen.insert((cmd.scope, chord))
            {
                conflicts += 1;
            }
        }
        conflicts
    }

    #[must_use]
    pub fn reserved_key_violation_count(&self) -> usize {
        COMMAND_CATALOG
            .iter()
            .filter(|cmd| {
                self.active_chord_for(cmd.id)
                    .and_then(A11yKeyChord::reserved_reason)
                    .is_some()
            })
            .count()
    }

    fn push_undo_snapshot(&mut self) {
        if self.undo_stack.len() >= MAX_UNDO_HISTORY {
            self.undo_stack.remove(0);
        }
        self.undo_stack.push(KeymapUndoSnapshot {
            preset: self.preset,
            overrides: self.overrides.clone(),
        });
        self.redo_stack.clear();
    }

    fn set_override_normalized(&mut self, command_id: &str, chord: Option<A11yKeyChord>) {
        if self.default_chord_for(command_id) == chord {
            self.overrides.remove(command_id);
        } else {
            self.overrides.insert(command_id.to_string(), chord);
        }
    }

    fn clamp_focus(&mut self) {
        let count = self.filtered_rows().len();
        if count == 0 {
            self.focused_row = 0;
        } else if self.focused_row >= count {
            self.focused_row = count - 1;
        }
    }

    pub fn apply(&mut self, action: A11yKeymapPanelAction) -> KeyCaptureStepResult {
        match action {
            A11yKeymapPanelAction::SelectTheme(theme) => {
                self.theme = theme;
                KeyCaptureStepResult::Updated
            }
            A11yKeymapPanelAction::SwitchPreset(preset) => {
                if self.preset == preset && self.overrides.is_empty() {
                    return KeyCaptureStepResult::NoOp;
                }
                self.push_undo_snapshot();
                self.preset = preset;
                self.overrides.clear();
                self.capture = CaptureMode::Idle;
                self.status_notice = format_preset_switched(preset.label_zh());
                self.clamp_focus();
                KeyCaptureStepResult::Updated
            }
            A11yKeymapPanelAction::SetScopeFilter(scope) => {
                self.scope_filter = scope;
                self.clamp_focus();
                KeyCaptureStepResult::Updated
            }
            A11yKeymapPanelAction::SetSearchQuery(query) => {
                self.search_query = query;
                self.clamp_focus();
                KeyCaptureStepResult::Updated
            }
            A11yKeymapPanelAction::ToggleCustomOnly => {
                self.custom_only = !self.custom_only;
                self.clamp_focus();
                KeyCaptureStepResult::Updated
            }
            A11yKeymapPanelAction::ToggleShadowedOnly => {
                self.shadowed_only = !self.shadowed_only;
                self.clamp_focus();
                KeyCaptureStepResult::Updated
            }
            A11yKeymapPanelAction::FocusRow(index) => {
                let count = self.filtered_rows().len();
                if count == 0 {
                    self.focused_row = 0;
                    return KeyCaptureStepResult::NoOp;
                }
                self.focused_row = index.min(count - 1);
                KeyCaptureStepResult::Updated
            }
            A11yKeymapPanelAction::MoveFocus(delta) => {
                let count = self.filtered_rows().len();
                if count == 0 {
                    self.focused_row = 0;
                    return KeyCaptureStepResult::NoOp;
                }
                let next = (self.focused_row as isize + delta).clamp(0, (count - 1) as isize);
                self.focused_row = next as usize;
                KeyCaptureStepResult::Updated
            }
            A11yKeymapPanelAction::ActivateFocusedRow => {
                let rows = self.filtered_rows();
                if let Some(row) = rows.get(self.focused_row) {
                    let command_id = row.command_id.clone();
                    self.apply(A11yKeymapPanelAction::BeginRecording(command_id))
                } else {
                    KeyCaptureStepResult::NoOp
                }
            }
            A11yKeymapPanelAction::BeginRecording(command_id) => {
                let Some(desc) = find_command_descriptor(&command_id) else {
                    return KeyCaptureStepResult::NoOp;
                };
                self.capture = CaptureMode::Recording {
                    command_id,
                    scope: desc.scope,
                };
                self.status_notice = format_recording_target(desc.title, desc.scope.label_zh());
                KeyCaptureStepResult::Started
            }
            A11yKeymapPanelAction::FeedKeyChord(chord) => self.handle_feed_key_chord(chord),
            A11yKeymapPanelAction::ResolveConflict(strategy) => {
                self.handle_resolve_conflict(strategy)
            }
            A11yKeymapPanelAction::CancelRecording => {
                if matches!(self.capture, CaptureMode::Idle) {
                    return KeyCaptureStepResult::NoOp;
                }
                self.capture = CaptureMode::Idle;
                self.status_notice = COPY_CAPTURE_CANCELLED.to_string();
                KeyCaptureStepResult::Cancelled
            }
            A11yKeymapPanelAction::ResetSingleBinding(command_id) => {
                let Some(desc) = find_command_descriptor(&command_id) else {
                    return KeyCaptureStepResult::NoOp;
                };
                if !self.is_customized(&command_id) {
                    return KeyCaptureStepResult::NoOp;
                }
                self.push_undo_snapshot();
                self.overrides.remove(&command_id);
                self.capture = CaptureMode::Idle;
                self.status_notice = format_single_reset(desc.title);
                KeyCaptureStepResult::Updated
            }
            A11yKeymapPanelAction::ResetAllBindings => {
                if self.overrides.is_empty() {
                    return KeyCaptureStepResult::NoOp;
                }
                self.push_undo_snapshot();
                self.overrides.clear();
                self.capture = CaptureMode::Idle;
                self.status_notice = COPY_RESET_ALL_DONE.to_string();
                self.clamp_focus();
                KeyCaptureStepResult::Updated
            }
            A11yKeymapPanelAction::Undo => {
                let Some(prev) = self.undo_stack.pop() else {
                    self.status_notice = COPY_UNDO_EMPTY.to_string();
                    return KeyCaptureStepResult::NoOp;
                };
                self.redo_stack.push(KeymapUndoSnapshot {
                    preset: self.preset,
                    overrides: self.overrides.clone(),
                });
                self.preset = prev.preset;
                self.overrides = prev.overrides;
                self.capture = CaptureMode::Idle;
                self.status_notice = COPY_UNDO_DONE.to_string();
                self.clamp_focus();
                KeyCaptureStepResult::Updated
            }
            A11yKeymapPanelAction::Redo => {
                let Some(next) = self.redo_stack.pop() else {
                    self.status_notice = COPY_REDO_EMPTY.to_string();
                    return KeyCaptureStepResult::NoOp;
                };
                self.undo_stack.push(KeymapUndoSnapshot {
                    preset: self.preset,
                    overrides: self.overrides.clone(),
                });
                self.preset = next.preset;
                self.overrides = next.overrides;
                self.capture = CaptureMode::Idle;
                self.status_notice = COPY_REDO_DONE.to_string();
                self.clamp_focus();
                KeyCaptureStepResult::Updated
            }
            A11yKeymapPanelAction::ExportConfig => {
                let payload_json = self.export_config_json();
                let summary =
                    format_export_success(self.preset.label_zh(), self.customized_count());
                self.status_notice = summary.clone();
                self.transfer_state = ConfigTransferState::Exported {
                    summary,
                    payload_json,
                };
                KeyCaptureStepResult::Updated
            }
            A11yKeymapPanelAction::ImportConfig(raw_json) => {
                self.import_config_json(&raw_json);
                KeyCaptureStepResult::Updated
            }
        }
    }

    fn handle_feed_key_chord(&mut self, chord: A11yKeyChord) -> KeyCaptureStepResult {
        let CaptureMode::Recording { command_id, scope } = self.capture.clone() else {
            return KeyCaptureStepResult::NoOp;
        };

        if chord == A11yKeyChord::bare(A11yKeyCode::Escape) {
            self.capture = CaptureMode::Idle;
            self.status_notice = COPY_CAPTURE_CANCELLED.to_string();
            return KeyCaptureStepResult::Cancelled;
        }

        if chord == A11yKeyChord::bare(A11yKeyCode::Backspace) {
            self.push_undo_snapshot();
            self.set_override_normalized(&command_id, None);
            self.capture = CaptureMode::Idle;
            self.status_notice = COPY_CAPTURE_CLEARED.to_string();
            return KeyCaptureStepResult::Cleared;
        }

        if let Some(reason) = chord.reserved_reason() {
            self.capture = CaptureMode::ReservedBlocked {
                command_id,
                scope,
                chord,
                reason,
            };
            self.status_notice =
                format_reserved_blocked(&chord.format_display(), reason.guidance_zh());
            return KeyCaptureStepResult::ReservedBlocked(reason);
        }

        let conflicts = self.detect_conflicts_for(&command_id, scope, chord);
        if !conflicts.is_empty() {
            let can_coexist = conflicts
                .iter()
                .all(|entry| entry.kind != ConflictKind::SameScope);
            let headline = conflicts
                .first()
                .map(|first| {
                    format_conflict_headline(
                        &chord.format_display(),
                        &first.command_title,
                        first.scope.label_zh(),
                    )
                })
                .unwrap_or_default();
            let count = conflicts.len();
            self.capture = CaptureMode::ConflictDialog {
                command_id,
                scope,
                chord,
                conflicts,
                can_coexist,
            };
            self.status_notice = headline;
            return KeyCaptureStepResult::ConflictDetected(count);
        }

        self.push_undo_snapshot();
        self.set_override_normalized(&command_id, Some(chord));
        self.capture = CaptureMode::Idle;
        self.status_notice = COPY_CAPTURE_BOUND.to_string();
        KeyCaptureStepResult::Bound
    }

    fn handle_resolve_conflict(
        &mut self,
        strategy: ConflictResolutionStrategy,
    ) -> KeyCaptureStepResult {
        let CaptureMode::ConflictDialog {
            command_id,
            chord,
            conflicts,
            can_coexist,
            ..
        } = self.capture.clone()
        else {
            return KeyCaptureStepResult::NoOp;
        };

        match strategy {
            ConflictResolutionStrategy::Swap => {
                self.push_undo_snapshot();
                let previous_chord = self.active_chord_for(&command_id);
                if let Some(first) = conflicts.first() {
                    self.set_override_normalized(&first.command_id, previous_chord);
                }
                self.set_override_normalized(&command_id, Some(chord));
                self.capture = CaptureMode::Idle;
                self.status_notice = COPY_CAPTURE_SWAPPED.to_string();
                KeyCaptureStepResult::Resolved(ConflictResolutionStrategy::Swap)
            }
            ConflictResolutionStrategy::Replace => {
                self.push_undo_snapshot();
                for entry in &conflicts {
                    self.set_override_normalized(&entry.command_id, None);
                }
                self.set_override_normalized(&command_id, Some(chord));
                self.capture = CaptureMode::Idle;
                self.status_notice = COPY_CAPTURE_REPLACED.to_string();
                KeyCaptureStepResult::Resolved(ConflictResolutionStrategy::Replace)
            }
            ConflictResolutionStrategy::CoexistScoped => {
                if !can_coexist {
                    self.status_notice = COPY_CAPTURE_COEXIST_BLOCKED.to_string();
                    return KeyCaptureStepResult::NoOp;
                }
                self.push_undo_snapshot();
                self.set_override_normalized(&command_id, Some(chord));
                self.capture = CaptureMode::Idle;
                self.status_notice = COPY_CAPTURE_COEXISTED.to_string();
                KeyCaptureStepResult::Resolved(ConflictResolutionStrategy::CoexistScoped)
            }
        }
    }

    #[must_use]
    pub fn export_config_json(&self) -> String {
        let payload = PersistedKeymapConfig {
            schema_version: KEYMAP_CONFIG_SCHEMA_VERSION,
            preset: self.preset,
            overrides: self.overrides.clone(),
        };
        serde_json::to_string_pretty(&payload).unwrap_or_default()
    }

    pub fn import_config_json(&mut self, raw_json: &str) -> bool {
        let parsed = serde_json::from_str::<PersistedKeymapConfig>(raw_json);
        match parsed {
            Ok(config) if config.schema_version == KEYMAP_CONFIG_SCHEMA_VERSION => {
                let mut valid_overrides = BTreeMap::new();
                for (command_id, chord_opt) in config.overrides {
                    if find_command_descriptor(&command_id).is_none() {
                        continue;
                    }
                    if let Some(chord) = chord_opt
                        && chord.reserved_reason().is_some()
                    {
                        continue;
                    }
                    valid_overrides.insert(command_id, chord_opt);
                }
                self.push_undo_snapshot();
                self.preset = config.preset;
                self.overrides = valid_overrides;
                let applied = self.customized_count();
                let summary = format_import_success(self.preset.label_zh(), applied);
                self.status_notice = summary.clone();
                self.transfer_state = ConfigTransferState::Imported {
                    summary,
                    applied_overrides: applied,
                    fallback_used: false,
                };
                self.capture = CaptureMode::Idle;
                self.clamp_focus();
                true
            }
            _ => {
                self.push_undo_snapshot();
                self.preset = A11yPresetId::Standard;
                self.overrides.clear();
                self.capture = CaptureMode::Idle;
                self.status_notice = COPY_TRANSFER_IMPORT_FALLBACK.to_string();
                self.transfer_state = ConfigTransferState::Imported {
                    summary: COPY_TRANSFER_IMPORT_FALLBACK.to_string(),
                    applied_overrides: 0,
                    fallback_used: true,
                };
                self.clamp_focus();
                false
            }
        }
    }
}
