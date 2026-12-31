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
    KeyB,
    KeyC,
    KeyD,
    KeyE,
    KeyG,
    KeyI,
    KeyK,
    KeyL,
    KeyM,
    KeyN,
    KeyO,
    KeyQ,
    KeyR,
    KeyS,
    KeyT,
    KeyX,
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

pub const CHORD_TIMEOUT_MS: u64 = 600;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SnapChordMode {
    Bar,
    Beat,
    Transient,
    Off,
}

impl SnapChordMode {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Bar => "小节吸附",
            Self::Beat => "拍吸附",
            Self::Transient => "瞬态吸附",
            Self::Off => "自由关闭吸附",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StudioShortcutCommand {
    QuantizeSelection,
    ToggleTakeLanes,
    OneClickComp,
    CycleInputMonitor,
    CycleCrossfadeCurve,
    SetSnapMode(SnapChordMode),
}

impl StudioShortcutCommand {
    pub const fn label(self) -> &'static str {
        match self {
            Self::QuantizeSelection => "量化选中音符",
            Self::ToggleTakeLanes => "折叠或展开录制泳道",
            Self::OneClickComp => "一键合成优选片段",
            Self::CycleInputMonitor => "切换输入直通监听",
            Self::CycleCrossfadeCurve => "切换交叉淡化曲线",
            Self::SetSnapMode(mode) => mode.label(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StudioShortcutBinding {
    pub key: ShortcutKey,
    pub modifiers: ShortcutModifiers,
    pub command: StudioShortcutCommand,
    pub label: &'static str,
    pub key_hint: &'static str,
}

pub const STUDIO_DAW_SHORTCUTS: &[StudioShortcutBinding] = &[
    StudioShortcutBinding {
        key: ShortcutKey::KeyQ,
        modifiers: ShortcutModifiers::NONE,
        command: StudioShortcutCommand::QuantizeSelection,
        label: "量化选中音符",
        key_hint: "Q",
    },
    StudioShortcutBinding {
        key: ShortcutKey::KeyT,
        modifiers: ShortcutModifiers::ALT,
        command: StudioShortcutCommand::ToggleTakeLanes,
        label: "折叠或展开录制泳道",
        key_hint: "Alt+T",
    },
    StudioShortcutBinding {
        key: ShortcutKey::KeyC,
        modifiers: ShortcutModifiers::PRIMARY_SHIFT,
        command: StudioShortcutCommand::OneClickComp,
        label: "一键合成优选片段",
        key_hint: "Ctrl+Shift+C",
    },
    StudioShortcutBinding {
        key: ShortcutKey::KeyM,
        modifiers: ShortcutModifiers::SHIFT,
        command: StudioShortcutCommand::CycleInputMonitor,
        label: "切换输入直通监听",
        key_hint: "Shift+M",
    },
    StudioShortcutBinding {
        key: ShortcutKey::KeyX,
        modifiers: ShortcutModifiers::ALT,
        command: StudioShortcutCommand::CycleCrossfadeCurve,
        label: "切换交叉淡化曲线",
        key_hint: "Alt+X",
    },
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChordShortcutBinding {
    pub prefix_key: ShortcutKey,
    pub suffix_key: ShortcutKey,
    pub command: StudioShortcutCommand,
    pub label: &'static str,
    pub key_hint: &'static str,
}

pub const SNAP_CHORD_SHORTCUTS: &[ChordShortcutBinding] = &[
    ChordShortcutBinding {
        prefix_key: ShortcutKey::KeyG,
        suffix_key: ShortcutKey::KeyB,
        command: StudioShortcutCommand::SetSnapMode(SnapChordMode::Bar),
        label: "小节吸附",
        key_hint: "G B",
    },
    ChordShortcutBinding {
        prefix_key: ShortcutKey::KeyG,
        suffix_key: ShortcutKey::KeyN,
        command: StudioShortcutCommand::SetSnapMode(SnapChordMode::Beat),
        label: "拍吸附",
        key_hint: "G N",
    },
    ChordShortcutBinding {
        prefix_key: ShortcutKey::KeyG,
        suffix_key: ShortcutKey::KeyT,
        command: StudioShortcutCommand::SetSnapMode(SnapChordMode::Transient),
        label: "瞬态吸附",
        key_hint: "G T",
    },
    ChordShortcutBinding {
        prefix_key: ShortcutKey::KeyG,
        suffix_key: ShortcutKey::KeyO,
        command: StudioShortcutCommand::SetSnapMode(SnapChordMode::Off),
        label: "自由关闭吸附",
        key_hint: "G O",
    },
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ResolvedShortcutCommand {
    Global(ShortcutCommand),
    Studio(StudioShortcutCommand),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChordArbiterOutcome {
    None,
    PendingPrefix { started_at_ms: u64, timeout_ms: u64 },
    Resolved(ResolvedShortcutCommand),
    CancelledAndResolved(ResolvedShortcutCommand),
    Cancelled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum ChordArbiterState {
    #[default]
    Idle,
    AwaitSnapSuffix {
        started_at_ms: u64,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ChordShortcutArbiter {
    state: ChordArbiterState,
    timeout_ms: u64,
}

impl ChordShortcutArbiter {
    pub const fn new() -> Self {
        Self {
            state: ChordArbiterState::Idle,
            timeout_ms: CHORD_TIMEOUT_MS,
        }
    }

    pub const fn with_timeout_ms(timeout_ms: u64) -> Self {
        Self {
            state: ChordArbiterState::Idle,
            timeout_ms,
        }
    }

    pub const fn timeout_ms(&self) -> u64 {
        if self.timeout_ms == 0 {
            CHORD_TIMEOUT_MS
        } else {
            self.timeout_ms
        }
    }

    pub const fn is_pending(&self) -> bool {
        matches!(self.state, ChordArbiterState::AwaitSnapSuffix { .. })
    }

    pub fn reset(&mut self) {
        self.state = ChordArbiterState::Idle;
    }

    pub fn poll_timeout(&mut self, now_ms: u64) -> Option<ResolvedShortcutCommand> {
        let timeout_ms = self.timeout_ms();
        match self.state {
            ChordArbiterState::Idle => None,
            ChordArbiterState::AwaitSnapSuffix { started_at_ms } => {
                if now_ms.saturating_sub(started_at_ms) >= timeout_ms {
                    self.state = ChordArbiterState::Idle;
                    Some(ResolvedShortcutCommand::Global(
                        ShortcutCommand::ToggleSnapToGrid,
                    ))
                } else {
                    None
                }
            }
        }
    }

    pub fn handle_key(
        &mut self,
        key: ShortcutKey,
        modifiers: ShortcutModifiers,
        ctx: ShortcutContext,
        now_ms: u64,
    ) -> ChordArbiterOutcome {
        let timeout_ms = self.timeout_ms();
        match self.state {
            ChordArbiterState::Idle => {
                self.handle_idle_key(key, modifiers, ctx, now_ms, timeout_ms)
            }
            ChordArbiterState::AwaitSnapSuffix { started_at_ms } => {
                if now_ms.saturating_sub(started_at_ms) >= timeout_ms {
                    self.state = ChordArbiterState::Idle;
                    return self.handle_idle_key(key, modifiers, ctx, now_ms, timeout_ms);
                }

                self.state = ChordArbiterState::Idle;

                if ctx.text_input_focused {
                    if key == ShortcutKey::Escape && modifiers == ShortcutModifiers::NONE {
                        if ctx.recording_active {
                            return ChordArbiterOutcome::Resolved(ResolvedShortcutCommand::Global(
                                ShortcutCommand::StopTransport,
                            ));
                        }
                        return ChordArbiterOutcome::Cancelled;
                    }
                    if !modifiers.primary {
                        return ChordArbiterOutcome::None;
                    }
                    return match resolve_combined_shortcut(key, modifiers, ctx) {
                        Some(cmd) => ChordArbiterOutcome::CancelledAndResolved(cmd),
                        None => ChordArbiterOutcome::Cancelled,
                    };
                }

                if key == ShortcutKey::Escape && modifiers == ShortcutModifiers::NONE {
                    if ctx.recording_active {
                        return ChordArbiterOutcome::Resolved(ResolvedShortcutCommand::Global(
                            ShortcutCommand::StopTransport,
                        ));
                    }
                    return ChordArbiterOutcome::Cancelled;
                }

                if key == ShortcutKey::KeyG && modifiers == ShortcutModifiers::NONE {
                    return ChordArbiterOutcome::Resolved(ResolvedShortcutCommand::Global(
                        ShortcutCommand::ToggleSnapToGrid,
                    ));
                }

                if modifiers == ShortcutModifiers::NONE {
                    for binding in SNAP_CHORD_SHORTCUTS {
                        if binding.prefix_key == ShortcutKey::KeyG && binding.suffix_key == key {
                            return ChordArbiterOutcome::Resolved(ResolvedShortcutCommand::Studio(
                                binding.command,
                            ));
                        }
                    }
                }

                match resolve_combined_shortcut(key, modifiers, ctx) {
                    Some(cmd) => ChordArbiterOutcome::CancelledAndResolved(cmd),
                    None => ChordArbiterOutcome::Cancelled,
                }
            }
        }
    }

    fn handle_idle_key(
        &mut self,
        key: ShortcutKey,
        modifiers: ShortcutModifiers,
        ctx: ShortcutContext,
        now_ms: u64,
        timeout_ms: u64,
    ) -> ChordArbiterOutcome {
        if key == ShortcutKey::KeyG
            && modifiers == ShortcutModifiers::NONE
            && !ctx.text_input_focused
        {
            self.state = ChordArbiterState::AwaitSnapSuffix {
                started_at_ms: now_ms,
            };
            return ChordArbiterOutcome::PendingPrefix {
                started_at_ms: now_ms,
                timeout_ms,
            };
        }

        match resolve_combined_shortcut(key, modifiers, ctx) {
            Some(cmd) => ChordArbiterOutcome::Resolved(cmd),
            None => ChordArbiterOutcome::None,
        }
    }
}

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

pub fn resolve_studio_shortcut(
    key: ShortcutKey,
    modifiers: ShortcutModifiers,
    ctx: ShortcutContext,
) -> Option<StudioShortcutCommand> {
    if ctx.text_input_focused && !modifiers.primary && key != ShortcutKey::Escape {
        return None;
    }

    for binding in STUDIO_DAW_SHORTCUTS {
        if binding.key == key && binding.modifiers == modifiers {
            return Some(binding.command);
        }
    }
    None
}

pub fn resolve_combined_shortcut(
    key: ShortcutKey,
    modifiers: ShortcutModifiers,
    ctx: ShortcutContext,
) -> Option<ResolvedShortcutCommand> {
    if let Some(cmd) = resolve_global_shortcut(key, modifiers, ctx) {
        return Some(ResolvedShortcutCommand::Global(cmd));
    }
    resolve_studio_shortcut(key, modifiers, ctx).map(ResolvedShortcutCommand::Studio)
}

pub fn has_shortcut_binding_conflicts() -> bool {
    let mut i = 0;
    while i < DEFAULT_DAW_SHORTCUTS.len() {
        let a = DEFAULT_DAW_SHORTCUTS[i];
        let mut j = i + 1;
        while j < DEFAULT_DAW_SHORTCUTS.len() {
            let b = DEFAULT_DAW_SHORTCUTS[j];
            if a.key == b.key && a.modifiers == b.modifiers {
                return true;
            }
            j += 1;
        }
        let mut k = 0;
        while k < STUDIO_DAW_SHORTCUTS.len() {
            let s = STUDIO_DAW_SHORTCUTS[k];
            if a.key == s.key && a.modifiers == s.modifiers {
                return true;
            }
            k += 1;
        }
        i += 1;
    }

    let mut m = 0;
    while m < STUDIO_DAW_SHORTCUTS.len() {
        let a = STUDIO_DAW_SHORTCUTS[m];
        let mut n = m + 1;
        while n < STUDIO_DAW_SHORTCUTS.len() {
            let b = STUDIO_DAW_SHORTCUTS[n];
            if a.key == b.key && a.modifiers == b.modifiers {
                return true;
            }
            n += 1;
        }
        m += 1;
    }

    let mut p = 0;
    while p < SNAP_CHORD_SHORTCUTS.len() {
        let a = SNAP_CHORD_SHORTCUTS[p];
        let mut q = p + 1;
        while q < SNAP_CHORD_SHORTCUTS.len() {
            let b = SNAP_CHORD_SHORTCUTS[q];
            if a.prefix_key == b.prefix_key && a.suffix_key == b.suffix_key {
                return true;
            }
            q += 1;
        }
        p += 1;
    }

    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_shortcut_conflicts_across_all_tables() {
        assert!(!has_shortcut_binding_conflicts());
    }

    #[test]
    fn resolves_studio_comping_and_midi_shortcuts() {
        let ctx = ShortcutContext::default();
        assert_eq!(
            resolve_studio_shortcut(ShortcutKey::KeyQ, ShortcutModifiers::NONE, ctx),
            Some(StudioShortcutCommand::QuantizeSelection)
        );
        assert_eq!(
            resolve_studio_shortcut(ShortcutKey::KeyT, ShortcutModifiers::ALT, ctx),
            Some(StudioShortcutCommand::ToggleTakeLanes)
        );
        assert_eq!(
            resolve_studio_shortcut(ShortcutKey::KeyC, ShortcutModifiers::PRIMARY_SHIFT, ctx),
            Some(StudioShortcutCommand::OneClickComp)
        );
        assert_eq!(
            resolve_studio_shortcut(ShortcutKey::KeyM, ShortcutModifiers::SHIFT, ctx),
            Some(StudioShortcutCommand::CycleInputMonitor)
        );
        assert_eq!(
            resolve_studio_shortcut(ShortcutKey::KeyX, ShortcutModifiers::ALT, ctx),
            Some(StudioShortcutCommand::CycleCrossfadeCurve)
        );
    }

    #[test]
    fn g_prefix_chord_resolves_all_snap_modes_within_window() {
        let ctx = ShortcutContext::default();
        let cases = [
            (ShortcutKey::KeyB, SnapChordMode::Bar),
            (ShortcutKey::KeyN, SnapChordMode::Beat),
            (ShortcutKey::KeyT, SnapChordMode::Transient),
            (ShortcutKey::KeyO, SnapChordMode::Off),
        ];

        for (suffix, expected_mode) in cases {
            let mut arbiter = ChordShortcutArbiter::new();
            assert_eq!(
                arbiter.handle_key(ShortcutKey::KeyG, ShortcutModifiers::NONE, ctx, 100),
                ChordArbiterOutcome::PendingPrefix {
                    started_at_ms: 100,
                    timeout_ms: CHORD_TIMEOUT_MS,
                }
            );
            assert!(arbiter.is_pending());
            assert_eq!(
                arbiter.handle_key(suffix, ShortcutModifiers::NONE, ctx, 699),
                ChordArbiterOutcome::Resolved(ResolvedShortcutCommand::Studio(
                    StudioShortcutCommand::SetSnapMode(expected_mode)
                ))
            );
            assert!(!arbiter.is_pending());
        }
    }

    #[test]
    fn g_prefix_timeout_emits_toggle_snap_to_grid() {
        let ctx = ShortcutContext::default();
        let mut arbiter = ChordShortcutArbiter::new();
        let _ = arbiter.handle_key(ShortcutKey::KeyG, ShortcutModifiers::NONE, ctx, 1000);
        assert_eq!(arbiter.poll_timeout(1599), None);
        assert!(arbiter.is_pending());
        assert_eq!(
            arbiter.poll_timeout(1600),
            Some(ResolvedShortcutCommand::Global(
                ShortcutCommand::ToggleSnapToGrid
            ))
        );
        assert!(!arbiter.is_pending());
    }

    #[test]
    fn double_g_toggles_snap_immediately() {
        let ctx = ShortcutContext::default();
        let mut arbiter = ChordShortcutArbiter::new();
        let _ = arbiter.handle_key(ShortcutKey::KeyG, ShortcutModifiers::NONE, ctx, 10);
        assert_eq!(
            arbiter.handle_key(ShortcutKey::KeyG, ShortcutModifiers::NONE, ctx, 50),
            ChordArbiterOutcome::Resolved(ResolvedShortcutCommand::Global(
                ShortcutCommand::ToggleSnapToGrid
            ))
        );
        assert!(!arbiter.is_pending());
    }

    #[test]
    fn g_prefix_escape_cancels_or_stops_recording() {
        let mut arbiter = ChordShortcutArbiter::new();
        let normal_ctx = ShortcutContext::default();
        let _ = arbiter.handle_key(ShortcutKey::KeyG, ShortcutModifiers::NONE, normal_ctx, 0);
        assert_eq!(
            arbiter.handle_key(
                ShortcutKey::Escape,
                ShortcutModifiers::NONE,
                normal_ctx,
                100
            ),
            ChordArbiterOutcome::Cancelled
        );

        let rec_ctx = ShortcutContext {
            recording_active: true,
            ..ShortcutContext::default()
        };
        let _ = arbiter.handle_key(ShortcutKey::KeyG, ShortcutModifiers::NONE, rec_ctx, 200);
        assert_eq!(
            arbiter.handle_key(ShortcutKey::Escape, ShortcutModifiers::NONE, rec_ctx, 300),
            ChordArbiterOutcome::Resolved(ResolvedShortcutCommand::Global(
                ShortcutCommand::StopTransport
            ))
        );
    }

    #[test]
    fn text_input_focus_blocks_non_primary_studio_and_chord_keys() {
        let focused = ShortcutContext {
            text_input_focused: true,
            ..ShortcutContext::default()
        };
        let mut arbiter = ChordShortcutArbiter::new();
        assert_eq!(
            arbiter.handle_key(ShortcutKey::KeyG, ShortcutModifiers::NONE, focused, 0),
            ChordArbiterOutcome::None
        );
        assert!(!arbiter.is_pending());
        assert_eq!(
            resolve_studio_shortcut(ShortcutKey::KeyQ, ShortcutModifiers::NONE, focused),
            None
        );
        assert_eq!(
            resolve_studio_shortcut(ShortcutKey::KeyM, ShortcutModifiers::SHIFT, focused),
            None
        );
        assert_eq!(
            resolve_studio_shortcut(ShortcutKey::KeyT, ShortcutModifiers::ALT, focused),
            None
        );
        assert_eq!(
            resolve_studio_shortcut(ShortcutKey::KeyC, ShortcutModifiers::PRIMARY_SHIFT, focused),
            Some(StudioShortcutCommand::OneClickComp)
        );
        assert_eq!(
            resolve_global_shortcut(ShortcutKey::Escape, ShortcutModifiers::NONE, focused),
            Some(ShortcutCommand::CancelActiveEdit)
        );
    }

    #[test]
    fn unrecognized_suffix_cancels_prefix_and_forwards_command() {
        let ctx = ShortcutContext::default();
        let mut arbiter = ChordShortcutArbiter::new();
        let _ = arbiter.handle_key(ShortcutKey::KeyG, ShortcutModifiers::NONE, ctx, 0);
        assert_eq!(
            arbiter.handle_key(ShortcutKey::Space, ShortcutModifiers::NONE, ctx, 120),
            ChordArbiterOutcome::CancelledAndResolved(ResolvedShortcutCommand::Global(
                ShortcutCommand::TogglePlayStop
            ))
        );
        assert!(!arbiter.is_pending());
    }

    #[test]
    fn all_labels_are_non_empty_simplified_chinese() {
        for binding in STUDIO_DAW_SHORTCUTS {
            assert!(!binding.label.is_empty());
            assert_eq!(binding.label, binding.command.label());
        }
        for binding in SNAP_CHORD_SHORTCUTS {
            assert!(!binding.label.is_empty());
            assert_eq!(binding.label, binding.command.label());
        }
    }
}
