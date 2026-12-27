#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ShortcutKey {
    Space,
    Escape,
    Delete,
    Backspace,
    Plus,
    Minus,
    Digit1,
    Digit2,
    Digit3,
    Digit4,
    KeyA,
    KeyE,
    KeyI,
    KeyL,
    KeyM,
    KeyO,
    KeyR,
    KeyS,
    KeyY,
    KeyZ,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct ShortcutModifiers {
    pub primary: bool,
    pub shift: bool,
    pub alt: bool,
}

impl ShortcutModifiers {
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

    pub const PRIMARY_SHIFT: Self = Self {
        primary: true,
        shift: true,
        alt: false,
    };

    pub const fn from_platform(ctrl: bool, meta: bool, shift: bool, alt: bool) -> Self {
        Self {
            primary: ctrl || meta,
            shift,
            alt,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ShortcutContext {
    pub text_input_focused: bool,
    pub has_selected_clip: bool,
    pub has_selected_automation_point: bool,
    pub recording_active: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TextInputFieldKind {
    ProjectTitle,
    TrackRename,
    AutomationValueInput,
    SearchFilter,
    ParamNumericInput,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct TextInputFocusTracker {
    active_input_key: Option<u64>,
    active_field_kind: Option<TextInputFieldKind>,
}

impl TextInputFocusTracker {
    pub fn focus(&mut self, widget_key: u64, kind: TextInputFieldKind) -> bool {
        let next_key = Some(widget_key);
        let next_kind = Some(kind);
        if self.active_input_key == next_key && self.active_field_kind == next_kind {
            return false;
        }
        self.active_input_key = next_key;
        self.active_field_kind = next_kind;
        true
    }

    pub fn blur(&mut self, widget_key: u64) -> bool {
        if self.active_input_key == Some(widget_key) {
            self.active_input_key = None;
            self.active_field_kind = None;
            return true;
        }
        false
    }

    pub fn clear(&mut self) -> bool {
        if self.active_input_key.is_some() || self.active_field_kind.is_some() {
            self.active_input_key = None;
            self.active_field_kind = None;
            return true;
        }
        false
    }

    pub fn sync(&mut self, widget_key: Option<u64>, kind: Option<TextInputFieldKind>) -> bool {
        match (widget_key, kind) {
            (Some(key), Some(field_kind)) => self.focus(key, field_kind),
            (Some(key), None) => self.focus(key, TextInputFieldKind::SearchFilter),
            (None, _) => self.clear(),
        }
    }

    pub fn apply_shortcut_command(&mut self, command: ShortcutCommand) -> bool {
        if command == ShortcutCommand::CancelActiveEdit {
            self.clear()
        } else {
            false
        }
    }

    pub const fn is_text_input_focused(&self) -> bool {
        self.active_input_key.is_some()
    }

    pub const fn active_input_key(&self) -> Option<u64> {
        self.active_input_key
    }

    pub const fn active_field_kind(&self) -> Option<TextInputFieldKind> {
        self.active_field_kind
    }
}

pub const fn build_shortcut_context(
    focus: &TextInputFocusTracker,
    has_selected_clip: bool,
    has_selected_automation_point: bool,
    recording_active: bool,
) -> ShortcutContext {
    ShortcutContext {
        text_input_focused: focus.is_text_input_focused(),
        has_selected_clip,
        has_selected_automation_point,
        recording_active,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ShortcutCommand {
    TogglePlayStop,
    StopTransport,
    ToggleRecord,
    ToggleLoop,
    ToggleAutomationOverlay,
    ToggleSnapToGrid,
    Undo,
    Redo,
    ZoomInTimeline,
    ZoomOutTimeline,
    SelectDrawerTab(usize),
    DeleteSelection,
    OpenProjectDialog,
    SaveProjectDialog,
    ImportMidiDialog,
    ImportAudioDialog,
    ExportWavDialog,
    CancelActiveEdit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShortcutBinding {
    pub key: ShortcutKey,
    pub modifiers: ShortcutModifiers,
    pub command: ShortcutCommand,
    pub label: &'static str,
    pub key_hint: &'static str,
}

pub const DEFAULT_DAW_SHORTCUTS: &[ShortcutBinding] = &[
    ShortcutBinding {
        key: ShortcutKey::Space,
        modifiers: ShortcutModifiers::NONE,
        command: ShortcutCommand::TogglePlayStop,
        label: "播放或暂停",
        key_hint: "空格",
    },
    ShortcutBinding {
        key: ShortcutKey::Escape,
        modifiers: ShortcutModifiers::NONE,
        command: ShortcutCommand::CancelActiveEdit,
        label: "取消当前操作",
        key_hint: "Esc",
    },
    ShortcutBinding {
        key: ShortcutKey::KeyR,
        modifiers: ShortcutModifiers::NONE,
        command: ShortcutCommand::ToggleRecord,
        label: "开始或停止录谱",
        key_hint: "R",
    },
    ShortcutBinding {
        key: ShortcutKey::KeyL,
        modifiers: ShortcutModifiers::NONE,
        command: ShortcutCommand::ToggleLoop,
        label: "开关循环区间",
        key_hint: "L",
    },
    ShortcutBinding {
        key: ShortcutKey::KeyA,
        modifiers: ShortcutModifiers::NONE,
        command: ShortcutCommand::ToggleAutomationOverlay,
        label: "显隐自动化曲线",
        key_hint: "A",
    },
    ShortcutBinding {
        key: ShortcutKey::KeyS,
        modifiers: ShortcutModifiers::NONE,
        command: ShortcutCommand::ToggleSnapToGrid,
        label: "开关网格吸附",
        key_hint: "S",
    },
    ShortcutBinding {
        key: ShortcutKey::KeyZ,
        modifiers: ShortcutModifiers::PRIMARY,
        command: ShortcutCommand::Undo,
        label: "撤销",
        key_hint: "Ctrl+Z",
    },
    ShortcutBinding {
        key: ShortcutKey::KeyZ,
        modifiers: ShortcutModifiers::PRIMARY_SHIFT,
        command: ShortcutCommand::Redo,
        label: "重做",
        key_hint: "Ctrl+Shift+Z",
    },
    ShortcutBinding {
        key: ShortcutKey::KeyY,
        modifiers: ShortcutModifiers::PRIMARY,
        command: ShortcutCommand::Redo,
        label: "重做",
        key_hint: "Ctrl+Y",
    },
    ShortcutBinding {
        key: ShortcutKey::Plus,
        modifiers: ShortcutModifiers::PRIMARY,
        command: ShortcutCommand::ZoomInTimeline,
        label: "放大时间轴",
        key_hint: "Ctrl++",
    },
    ShortcutBinding {
        key: ShortcutKey::Minus,
        modifiers: ShortcutModifiers::PRIMARY,
        command: ShortcutCommand::ZoomOutTimeline,
        label: "缩小时间轴",
        key_hint: "Ctrl+-",
    },
    ShortcutBinding {
        key: ShortcutKey::Digit1,
        modifiers: ShortcutModifiers::NONE,
        command: ShortcutCommand::SelectDrawerTab(0),
        label: "切换钢琴卷帘",
        key_hint: "1",
    },
    ShortcutBinding {
        key: ShortcutKey::Digit2,
        modifiers: ShortcutModifiers::NONE,
        command: ShortcutCommand::SelectDrawerTab(1),
        label: "切换混音台",
        key_hint: "2",
    },
    ShortcutBinding {
        key: ShortcutKey::Digit3,
        modifiers: ShortcutModifiers::NONE,
        command: ShortcutCommand::SelectDrawerTab(2),
        label: "切换白盒参数",
        key_hint: "3",
    },
    ShortcutBinding {
        key: ShortcutKey::Digit4,
        modifiers: ShortcutModifiers::NONE,
        command: ShortcutCommand::SelectDrawerTab(3),
        label: "切换音色匹配",
        key_hint: "4",
    },
    ShortcutBinding {
        key: ShortcutKey::Delete,
        modifiers: ShortcutModifiers::NONE,
        command: ShortcutCommand::DeleteSelection,
        label: "删除选中项",
        key_hint: "Delete",
    },
    ShortcutBinding {
        key: ShortcutKey::Backspace,
        modifiers: ShortcutModifiers::NONE,
        command: ShortcutCommand::DeleteSelection,
        label: "删除选中项",
        key_hint: "Backspace",
    },
    ShortcutBinding {
        key: ShortcutKey::KeyO,
        modifiers: ShortcutModifiers::PRIMARY,
        command: ShortcutCommand::OpenProjectDialog,
        label: "打开工程",
        key_hint: "Ctrl+O",
    },
    ShortcutBinding {
        key: ShortcutKey::KeyS,
        modifiers: ShortcutModifiers::PRIMARY,
        command: ShortcutCommand::SaveProjectDialog,
        label: "保存工程",
        key_hint: "Ctrl+S",
    },
    ShortcutBinding {
        key: ShortcutKey::KeyM,
        modifiers: ShortcutModifiers::PRIMARY_SHIFT,
        command: ShortcutCommand::ImportMidiDialog,
        label: "导入乐谱",
        key_hint: "Ctrl+Shift+M",
    },
    ShortcutBinding {
        key: ShortcutKey::KeyI,
        modifiers: ShortcutModifiers::PRIMARY_SHIFT,
        command: ShortcutCommand::ImportAudioDialog,
        label: "导入音频",
        key_hint: "Ctrl+Shift+I",
    },
    ShortcutBinding {
        key: ShortcutKey::KeyE,
        modifiers: ShortcutModifiers::PRIMARY,
        command: ShortcutCommand::ExportWavDialog,
        label: "导出音频",
        key_hint: "Ctrl+E",
    },
];

pub fn resolve_global_shortcut(
    key: ShortcutKey,
    modifiers: ShortcutModifiers,
    ctx: ShortcutContext,
) -> Option<ShortcutCommand> {
    if ctx.text_input_focused && !modifiers.primary && key != ShortcutKey::Escape {
        return None;
    }

    for binding in DEFAULT_DAW_SHORTCUTS {
        if binding.key == key && binding.modifiers == modifiers {
            if binding.command == ShortcutCommand::DeleteSelection
                && !ctx.has_selected_clip
                && !ctx.has_selected_automation_point
            {
                return None;
            }
            if binding.command == ShortcutCommand::CancelActiveEdit && ctx.recording_active {
                return Some(ShortcutCommand::StopTransport);
            }
            return Some(binding.command);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn platform_modifier_normalizes_ctrl_and_meta() {
        let win = ShortcutModifiers::from_platform(true, false, false, false);
        let mac = ShortcutModifiers::from_platform(false, true, false, false);
        assert_eq!(win, ShortcutModifiers::PRIMARY);
        assert_eq!(mac, ShortcutModifiers::PRIMARY);
    }

    #[test]
    fn resolves_core_transport_and_edit_shortcuts() {
        let ctx = ShortcutContext::default();
        assert_eq!(
            resolve_global_shortcut(ShortcutKey::Space, ShortcutModifiers::NONE, ctx),
            Some(ShortcutCommand::TogglePlayStop)
        );
        assert_eq!(
            resolve_global_shortcut(ShortcutKey::KeyR, ShortcutModifiers::NONE, ctx),
            Some(ShortcutCommand::ToggleRecord)
        );
        assert_eq!(
            resolve_global_shortcut(ShortcutKey::KeyL, ShortcutModifiers::NONE, ctx),
            Some(ShortcutCommand::ToggleLoop)
        );
        assert_eq!(
            resolve_global_shortcut(ShortcutKey::KeyA, ShortcutModifiers::NONE, ctx),
            Some(ShortcutCommand::ToggleAutomationOverlay)
        );
        assert_eq!(
            resolve_global_shortcut(ShortcutKey::KeyS, ShortcutModifiers::NONE, ctx),
            Some(ShortcutCommand::ToggleSnapToGrid)
        );
        assert_eq!(
            resolve_global_shortcut(ShortcutKey::KeyZ, ShortcutModifiers::PRIMARY, ctx),
            Some(ShortcutCommand::Undo)
        );
        assert_eq!(
            resolve_global_shortcut(ShortcutKey::KeyZ, ShortcutModifiers::PRIMARY_SHIFT, ctx),
            Some(ShortcutCommand::Redo)
        );
        assert_eq!(
            resolve_global_shortcut(ShortcutKey::KeyY, ShortcutModifiers::PRIMARY, ctx),
            Some(ShortcutCommand::Redo)
        );
    }

    #[test]
    fn text_input_focus_blocks_unmodified_keys_but_allows_primary_and_escape() {
        let focused = ShortcutContext {
            text_input_focused: true,
            ..ShortcutContext::default()
        };
        assert_eq!(
            resolve_global_shortcut(ShortcutKey::Space, ShortcutModifiers::NONE, focused),
            None
        );
        assert_eq!(
            resolve_global_shortcut(ShortcutKey::KeyR, ShortcutModifiers::NONE, focused),
            None
        );
        assert_eq!(
            resolve_global_shortcut(ShortcutKey::Escape, ShortcutModifiers::NONE, focused),
            Some(ShortcutCommand::CancelActiveEdit)
        );
        assert_eq!(
            resolve_global_shortcut(ShortcutKey::KeyS, ShortcutModifiers::PRIMARY, focused),
            Some(ShortcutCommand::SaveProjectDialog)
        );
    }

    #[test]
    fn delete_requires_active_selection_and_escape_stops_recording() {
        let empty = ShortcutContext::default();
        assert_eq!(
            resolve_global_shortcut(ShortcutKey::Delete, ShortcutModifiers::NONE, empty),
            None
        );
        let with_clip = ShortcutContext {
            has_selected_clip: true,
            ..ShortcutContext::default()
        };
        assert_eq!(
            resolve_global_shortcut(ShortcutKey::Delete, ShortcutModifiers::NONE, with_clip),
            Some(ShortcutCommand::DeleteSelection)
        );
        let recording = ShortcutContext {
            recording_active: true,
            ..ShortcutContext::default()
        };
        assert_eq!(
            resolve_global_shortcut(ShortcutKey::Escape, ShortcutModifiers::NONE, recording),
            Some(ShortcutCommand::StopTransport)
        );
    }

    #[test]
    fn resolves_zoom_drawer_and_file_dialogs() {
        let ctx = ShortcutContext::default();
        assert_eq!(
            resolve_global_shortcut(ShortcutKey::Plus, ShortcutModifiers::PRIMARY, ctx),
            Some(ShortcutCommand::ZoomInTimeline)
        );
        assert_eq!(
            resolve_global_shortcut(ShortcutKey::Minus, ShortcutModifiers::PRIMARY, ctx),
            Some(ShortcutCommand::ZoomOutTimeline)
        );
        assert_eq!(
            resolve_global_shortcut(ShortcutKey::Digit4, ShortcutModifiers::NONE, ctx),
            Some(ShortcutCommand::SelectDrawerTab(3))
        );
        assert_eq!(
            resolve_global_shortcut(ShortcutKey::KeyO, ShortcutModifiers::PRIMARY, ctx),
            Some(ShortcutCommand::OpenProjectDialog)
        );
        assert_eq!(
            resolve_global_shortcut(ShortcutKey::KeyE, ShortcutModifiers::PRIMARY, ctx),
            Some(ShortcutCommand::ExportWavDialog)
        );
        assert_eq!(
            resolve_global_shortcut(ShortcutKey::KeyM, ShortcutModifiers::PRIMARY_SHIFT, ctx),
            Some(ShortcutCommand::ImportMidiDialog)
        );
        assert_eq!(
            resolve_global_shortcut(ShortcutKey::KeyI, ShortcutModifiers::PRIMARY_SHIFT, ctx),
            Some(ShortcutCommand::ImportAudioDialog)
        );
    }
}
