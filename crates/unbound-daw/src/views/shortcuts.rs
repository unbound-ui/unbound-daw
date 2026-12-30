#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ShortcutKey {
    Space,
    Tab,
    Escape,
    Delete,
    Backspace,
    Enter,
    ArrowUp,
    ArrowDown,
    ArrowLeft,
    ArrowRight,
    PageUp,
    PageDown,
    Home,
    End,
    F1,
    F2,
    Question,
    Plus,
    Minus,
    Digit0,
    Digit1,
    Digit2,
    Digit3,
    Digit4,
    KeyA,
    KeyD,
    KeyE,
    KeyG,
    KeyI,
    KeyK,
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

    pub const SHIFT: Self = Self {
        primary: false,
        shift: true,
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NativeFocusEvent {
    Focus { widget_key: u64 },
    Blur { widget_key: u64 },
    Commit { widget_key: u64 },
    Cancel { widget_key: u64 },
    PointerDownOutside,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FocusTransitionOutcome {
    pub changed: bool,
    pub text_input_focused: bool,
    pub active_field_kind: Option<TextInputFieldKind>,
    pub should_restore_global_shortcuts: bool,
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

    pub fn reduce_native_focus_event<F>(
        &mut self,
        event: NativeFocusEvent,
        resolve_kind: F,
    ) -> FocusTransitionOutcome
    where
        F: FnOnce(u64) -> Option<TextInputFieldKind>,
    {
        let was_focused = self.is_text_input_focused();
        let changed = match event {
            NativeFocusEvent::Focus { widget_key } => match resolve_kind(widget_key) {
                Some(kind) => self.focus(widget_key, kind),
                None => self.clear(),
            },
            NativeFocusEvent::Blur { widget_key }
            | NativeFocusEvent::Commit { widget_key }
            | NativeFocusEvent::Cancel { widget_key } => self.blur(widget_key),
            NativeFocusEvent::PointerDownOutside => self.clear(),
        };
        let is_focused = self.is_text_input_focused();
        FocusTransitionOutcome {
            changed,
            text_input_focused: is_focused,
            active_field_kind: self.active_field_kind,
            should_restore_global_shortcuts: was_focused && !is_focused,
        }
    }

    pub fn reduce_daw_focus_event(&mut self, event: NativeFocusEvent) -> FocusTransitionOutcome {
        self.reduce_native_focus_event(event, crate::views::resolve_text_input_field_kind)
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
    ToggleWorkspaceViewMode,
    StopTransport,
    ToggleRecord,
    ToggleLoop,
    ToggleAutomationOverlay,
    ToggleSnapToGrid,
    SplitAtPlayhead,
    DuplicateClip,
    OpenCommandPalette,
    OpenShortcutCheatsheet,
    ZoomReset,
    RenameSelection,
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
        key: ShortcutKey::Tab,
        modifiers: ShortcutModifiers::NONE,
        command: ShortcutCommand::ToggleWorkspaceViewMode,
        label: "切换编曲与演奏视图",
        key_hint: "Tab",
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
        key: ShortcutKey::KeyG,
        modifiers: ShortcutModifiers::NONE,
        command: ShortcutCommand::ToggleSnapToGrid,
        label: "开关网格吸附",
        key_hint: "G",
    },
    ShortcutBinding {
        key: ShortcutKey::KeyS,
        modifiers: ShortcutModifiers::NONE,
        command: ShortcutCommand::SplitAtPlayhead,
        label: "在播放头切分片段",
        key_hint: "S",
    },
    ShortcutBinding {
        key: ShortcutKey::KeyD,
        modifiers: ShortcutModifiers::PRIMARY,
        command: ShortcutCommand::DuplicateClip,
        label: "复制选中片段",
        key_hint: "Ctrl+D",
    },
    ShortcutBinding {
        key: ShortcutKey::KeyK,
        modifiers: ShortcutModifiers::PRIMARY,
        command: ShortcutCommand::OpenCommandPalette,
        label: "打开命令面板",
        key_hint: "Ctrl+K",
    },
    ShortcutBinding {
        key: ShortcutKey::F1,
        modifiers: ShortcutModifiers::NONE,
        command: ShortcutCommand::OpenShortcutCheatsheet,
        label: "打开快捷键速查表",
        key_hint: "F1",
    },
    ShortcutBinding {
        key: ShortcutKey::Question,
        modifiers: ShortcutModifiers::SHIFT,
        command: ShortcutCommand::OpenShortcutCheatsheet,
        label: "打开快捷键速查表",
        key_hint: "Shift+?",
    },
    ShortcutBinding {
        key: ShortcutKey::Digit0,
        modifiers: ShortcutModifiers::PRIMARY,
        command: ShortcutCommand::ZoomReset,
        label: "重置时间轴缩放",
        key_hint: "Ctrl+0",
    },
    ShortcutBinding {
        key: ShortcutKey::F2,
        modifiers: ShortcutModifiers::NONE,
        command: ShortcutCommand::RenameSelection,
        label: "重命名选中项",
        key_hint: "F2",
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
