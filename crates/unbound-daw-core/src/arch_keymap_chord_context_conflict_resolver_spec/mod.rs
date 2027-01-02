use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt::{self, Display, Formatter};

const MAX_CHORD_STEPS: usize = 4;
const MIN_CHORD_TIMEOUT_MS: u32 = 150;
const MAX_CHORD_TIMEOUT_MS: u32 = 5_000;
const DEFAULT_CHORD_TIMEOUT_MS: u32 = 1_200;
const MAX_AUDIT_HISTORY: usize = 128;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeymapSpecError {
    EmptyBindingId,
    DuplicateBindingId(String),
    BindingNotFound(String),
    EmptyCommandId(String),
    EmptyChordSequence,
    ChordTooLong {
        max_steps: usize,
        actual: usize,
    },
    InvalidControlChar(char),
    ContradictoryContextClause(String),
    InvalidTimeoutMs {
        min_ms: u32,
        max_ms: u32,
        actual_ms: u32,
    },
    ProtectedBindingLocked(String),
    NonMonotonicTimestamp {
        previous_ms: u64,
        current_ms: u64,
    },
}

impl Display for KeymapSpecError {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyBindingId => write!(f, "快捷键绑定标识不能为空"),
            Self::DuplicateBindingId(id) => write!(f, "快捷键绑定标识重复：{}", id),
            Self::BindingNotFound(id) => write!(f, "未找到指定的快捷键绑定：{}", id),
            Self::EmptyCommandId(id) => write!(f, "绑定 {} 关联的命令标识不能为空", id),
            Self::EmptyChordSequence => write!(f, "快捷键和弦序列至少需要包含一个按键"),
            Self::ChordTooLong { max_steps, actual } => {
                write!(
                    f,
                    "快捷键和弦序列步数超出上限：最多允许 {} 步，实际为 {} 步",
                    max_steps, actual
                )
            }
            Self::InvalidControlChar(ch) => {
                write!(f, "按键字符无效：不允许控制字符 U+{:04X}", *ch as u32)
            }
            Self::ContradictoryContextClause(name) => {
                write!(f, "上下文条件谓词存在矛盾：{} 同时被要求和禁止", name)
            }
            Self::InvalidTimeoutMs {
                min_ms,
                max_ms,
                actual_ms,
            } => {
                write!(
                    f,
                    "和弦超时时间超出合法范围：允许 {} 至 {} 毫秒，实际为 {} 毫秒",
                    min_ms, max_ms, actual_ms
                )
            }
            Self::ProtectedBindingLocked(id) => {
                write!(
                    f,
                    "系统受保护快捷键绑定已锁定，禁止低优先级覆盖或删除：{}",
                    id
                )
            }
            Self::NonMonotonicTimestamp {
                previous_ms,
                current_ms,
            } => {
                write!(
                    f,
                    "按键时间戳非单调递增：上次为 {} 毫秒，当前为 {} 毫秒",
                    previous_ms, current_ms
                )
            }
        }
    }
}

impl Error for KeymapSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum KeyCode {
    Char(char),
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
    Space,
    Enter,
    Escape,
    Tab,
    Backspace,
    Delete,
    Insert,
    Home,
    End,
    PageUp,
    PageDown,
    Up,
    Down,
    Left,
    Right,
    Numpad(u8),
    NumpadPlus,
    NumpadMinus,
    NumpadMultiply,
    NumpadDivide,
    NumpadEnter,
    NumpadDot,
    BracketLeft,
    BracketRight,
    Comma,
    Period,
    Slash,
    Semicolon,
    Quote,
    Minus,
    Equal,
    Backquote,
    MediaPlayPause,
    MediaStop,
    MediaNext,
    MediaPrev,
}

impl KeyCode {
    pub fn normalized(self) -> Result<Self, KeymapSpecError> {
        match self {
            Self::Char(ch) => {
                if ch.is_control() {
                    return Err(KeymapSpecError::InvalidControlChar(ch));
                }
                Ok(Self::Char(ch.to_ascii_uppercase()))
            }
            Self::Numpad(digit) => Ok(Self::Numpad(digit % 10)),
            other => Ok(other),
        }
    }

    pub fn is_text_printable(self) -> bool {
        matches!(
            self,
            Self::Char(_)
                | Self::Space
                | Self::Numpad(_)
                | Self::NumpadPlus
                | Self::NumpadMinus
                | Self::NumpadMultiply
                | Self::NumpadDivide
                | Self::NumpadDot
                | Self::BracketLeft
                | Self::BracketRight
                | Self::Comma
                | Self::Period
                | Self::Slash
                | Self::Semicolon
                | Self::Quote
                | Self::Minus
                | Self::Equal
                | Self::Backquote
        )
    }

    pub fn is_text_navigation(self) -> bool {
        matches!(
            self,
            Self::Backspace
                | Self::Delete
                | Self::Left
                | Self::Right
                | Self::Up
                | Self::Down
                | Self::Home
                | Self::End
                | Self::Enter
                | Self::Tab
        )
    }

    pub fn canonical_label(self) -> String {
        match self {
            Self::Char(ch) => ch.to_ascii_uppercase().to_string(),
            Self::F1 => String::from("F1"),
            Self::F2 => String::from("F2"),
            Self::F3 => String::from("F3"),
            Self::F4 => String::from("F4"),
            Self::F5 => String::from("F5"),
            Self::F6 => String::from("F6"),
            Self::F7 => String::from("F7"),
            Self::F8 => String::from("F8"),
            Self::F9 => String::from("F9"),
            Self::F10 => String::from("F10"),
            Self::F11 => String::from("F11"),
            Self::F12 => String::from("F12"),
            Self::Space => String::from("Space"),
            Self::Enter => String::from("Enter"),
            Self::Escape => String::from("Escape"),
            Self::Tab => String::from("Tab"),
            Self::Backspace => String::from("Backspace"),
            Self::Delete => String::from("Delete"),
            Self::Insert => String::from("Insert"),
            Self::Home => String::from("Home"),
            Self::End => String::from("End"),
            Self::PageUp => String::from("PageUp"),
            Self::PageDown => String::from("PageDown"),
            Self::Up => String::from("Up"),
            Self::Down => String::from("Down"),
            Self::Left => String::from("Left"),
            Self::Right => String::from("Right"),
            Self::Numpad(n) => format!("Num{}", n),
            Self::NumpadPlus => String::from("Num+"),
            Self::NumpadMinus => String::from("Num-"),
            Self::NumpadMultiply => String::from("Num*"),
            Self::NumpadDivide => String::from("Num/"),
            Self::NumpadEnter => String::from("NumEnter"),
            Self::NumpadDot => String::from("Num."),
            Self::BracketLeft => String::from("["),
            Self::BracketRight => String::from("]"),
            Self::Comma => String::from(","),
            Self::Period => String::from("."),
            Self::Slash => String::from("/"),
            Self::Semicolon => String::from(";"),
            Self::Quote => String::from("'"),
            Self::Minus => String::from("-"),
            Self::Equal => String::from("="),
            Self::Backquote => String::from("`"),
            Self::MediaPlayPause => String::from("MediaPlayPause"),
            Self::MediaStop => String::from("MediaStop"),
            Self::MediaNext => String::from("MediaNext"),
            Self::MediaPrev => String::from("MediaPrev"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub struct ModifierMask {
    bits: u8,
}

impl ModifierMask {
    pub fn none() -> Self {
        Self { bits: 0 }
    }

    pub fn ctrl() -> Self {
        Self { bits: 0b0001 }
    }

    pub fn shift() -> Self {
        Self { bits: 0b0010 }
    }

    pub fn alt() -> Self {
        Self { bits: 0b0100 }
    }

    pub fn meta() -> Self {
        Self { bits: 0b1000 }
    }

    pub fn from_bits(bits: u8) -> Self {
        Self {
            bits: bits & 0b1111,
        }
    }

    pub fn bits(self) -> u8 {
        self.bits
    }

    pub fn is_empty(self) -> bool {
        self.bits == 0
    }

    pub fn contains(self, other: Self) -> bool {
        (self.bits & other.bits) == other.bits
    }

    pub fn union(self, other: Self) -> Self {
        Self {
            bits: (self.bits | other.bits) & 0b1111,
        }
    }

    pub fn has_command_modifier(self) -> bool {
        self.contains(Self::ctrl()) || self.contains(Self::alt()) || self.contains(Self::meta())
    }

    pub fn canonical_prefix(self) -> String {
        let mut parts = Vec::new();
        if self.contains(Self::ctrl()) {
            parts.push("Ctrl");
        }
        if self.contains(Self::shift()) {
            parts.push("Shift");
        }
        if self.contains(Self::alt()) {
            parts.push("Alt");
        }
        if self.contains(Self::meta()) {
            parts.push("Meta");
        }
        parts.join("+")
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct KeyStroke {
    code: KeyCode,
    modifiers: ModifierMask,
}

impl KeyStroke {
    pub fn new(code: KeyCode, modifiers: ModifierMask) -> Result<Self, KeymapSpecError> {
        let normalized = code.normalized()?;
        Ok(Self {
            code: normalized,
            modifiers,
        })
    }

    pub fn code(self) -> KeyCode {
        self.code
    }

    pub fn modifiers(self) -> ModifierMask {
        self.modifiers
    }

    pub fn is_text_input_sensitive(self) -> bool {
        if self.modifiers.has_command_modifier() {
            return false;
        }
        self.code.is_text_printable() || self.code.is_text_navigation()
    }

    pub fn canonical_notation(self) -> String {
        let prefix = self.modifiers.canonical_prefix();
        let key = self.code.canonical_label();
        if prefix.is_empty() {
            key
        } else {
            format!("{}+{}", prefix, key)
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct ChordSequence {
    strokes: Vec<KeyStroke>,
}

impl ChordSequence {
    pub fn new(strokes: Vec<KeyStroke>) -> Result<Self, KeymapSpecError> {
        if strokes.is_empty() {
            return Err(KeymapSpecError::EmptyChordSequence);
        }
        if strokes.len() > MAX_CHORD_STEPS {
            return Err(KeymapSpecError::ChordTooLong {
                max_steps: MAX_CHORD_STEPS,
                actual: strokes.len(),
            });
        }
        Ok(Self { strokes })
    }

    pub fn single(stroke: KeyStroke) -> Self {
        Self {
            strokes: vec![stroke],
        }
    }

    pub fn strokes(&self) -> &[KeyStroke] {
        &self.strokes
    }

    pub fn len(&self) -> usize {
        self.strokes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.strokes.is_empty()
    }

    pub fn first_stroke(&self) -> Option<KeyStroke> {
        self.strokes.first().copied()
    }

    pub fn starts_with_strokes(&self, prefix: &[KeyStroke]) -> bool {
        self.strokes.len() >= prefix.len() && self.strokes[..prefix.len()] == *prefix
    }

    pub fn is_proper_prefix_of(&self, other: &Self) -> bool {
        self.strokes.len() < other.strokes.len() && other.starts_with_strokes(&self.strokes)
    }

    pub fn canonical_notation(&self) -> String {
        let items: Vec<String> = self
            .strokes
            .iter()
            .map(|stroke| stroke.canonical_notation())
            .collect();
        items.join(" ")
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ContextScope {
    Global,
    Transport,
    Arrangement,
    Mixer,
    Browser,
    PianoRoll,
    AudioEditor,
    AutomationLane,
    ScoreEditor,
    PluginHost,
    ModalDialog,
    TextInput,
}

impl ContextScope {
    pub fn parent(self) -> Option<Self> {
        match self {
            Self::Global => None,
            Self::Transport
            | Self::Arrangement
            | Self::Mixer
            | Self::Browser
            | Self::ModalDialog => Some(Self::Global),
            Self::PianoRoll | Self::AudioEditor | Self::AutomationLane | Self::ScoreEditor => {
                Some(Self::Arrangement)
            }
            Self::PluginHost => Some(Self::Mixer),
            Self::TextInput => Some(Self::ModalDialog),
        }
    }

    pub fn specificity_depth(self) -> u8 {
        match self {
            Self::Global => 0,
            Self::Transport
            | Self::Arrangement
            | Self::Mixer
            | Self::Browser
            | Self::ModalDialog => 1,
            Self::PianoRoll
            | Self::AudioEditor
            | Self::AutomationLane
            | Self::ScoreEditor
            | Self::PluginHost
            | Self::TextInput => 2,
        }
    }

    pub fn ancestor_chain(self) -> Vec<Self> {
        let mut chain = Vec::new();
        let mut current = Some(self);
        while let Some(scope) = current {
            chain.push(scope);
            current = scope.parent();
        }
        chain
    }

    pub fn is_ancestor_of(self, descendant: Self) -> bool {
        descendant.ancestor_chain().contains(&self)
    }

    pub fn distance_to_ancestor(self, target: Self) -> Option<u8> {
        let mut current = Some(self);
        let mut dist: u8 = 0;
        while let Some(scope) = current {
            if scope == target {
                return Some(dist);
            }
            current = scope.parent();
            dist = dist.saturating_add(1);
        }
        None
    }

    pub fn scopes_overlap(self, other: Self) -> bool {
        self.is_ancestor_of(other) || other.is_ancestor_of(self)
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Global => "全局",
            Self::Transport => "走带控制",
            Self::Arrangement => "编排视图",
            Self::Mixer => "调音台",
            Self::Browser => "素材浏览器",
            Self::PianoRoll => "钢琴卷帘",
            Self::AudioEditor => "音频编辑器",
            Self::AutomationLane => "自动化包络轨",
            Self::ScoreEditor => "乐谱编辑器",
            Self::PluginHost => "插件宿主窗口",
            Self::ModalDialog => "模态对话框",
            Self::TextInput => "文本输入焦点",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum ContextPredicate {
    Playing,
    Recording,
    SelectionNonEmpty,
    LoopEnabled,
    MidiLearnActive,
    SnapEnabled,
    SoloActive,
    Custom(String),
}

impl ContextPredicate {
    pub fn label(&self) -> String {
        match self {
            Self::Playing => String::from("正在播放"),
            Self::Recording => String::from("正在录制"),
            Self::SelectionNonEmpty => String::from("存在选中项"),
            Self::LoopEnabled => String::from("循环已启用"),
            Self::MidiLearnActive => String::from("MIDI学习模式"),
            Self::SnapEnabled => String::from("网格吸附已启用"),
            Self::SoloActive => String::from("独奏已激活"),
            Self::Custom(tag) => format!("自定义({})", tag),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ContextClause {
    required: BTreeSet<ContextPredicate>,
    forbidden: BTreeSet<ContextPredicate>,
}

impl ContextClause {
    pub fn unconditional() -> Self {
        Self::default()
    }

    pub fn new(
        required: BTreeSet<ContextPredicate>,
        forbidden: BTreeSet<ContextPredicate>,
    ) -> Result<Self, KeymapSpecError> {
        if let Some(conflict) = required.intersection(&forbidden).next() {
            return Err(KeymapSpecError::ContradictoryContextClause(
                conflict.label(),
            ));
        }
        Ok(Self {
            required,
            forbidden,
        })
    }

    pub fn required(&self) -> &BTreeSet<ContextPredicate> {
        &self.required
    }

    pub fn forbidden(&self) -> &BTreeSet<ContextPredicate> {
        &self.forbidden
    }

    pub fn specificity(&self) -> usize {
        self.required.len().saturating_add(self.forbidden.len())
    }

    pub fn matches(&self, active: &BTreeSet<ContextPredicate>) -> bool {
        self.required.is_subset(active) && self.forbidden.is_disjoint(active)
    }

    pub fn can_coexist_with(&self, other: &Self) -> bool {
        self.required.is_disjoint(&other.forbidden) && other.required.is_disjoint(&self.forbidden)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContextState {
    pub active_scope: ContextScope,
    pub active_predicates: BTreeSet<ContextPredicate>,
    pub text_input_focused: bool,
    pub modal_active: bool,
}

impl ContextState {
    pub fn new(active_scope: ContextScope) -> Self {
        Self {
            active_scope,
            active_predicates: BTreeSet::new(),
            text_input_focused: matches!(active_scope, ContextScope::TextInput),
            modal_active: matches!(
                active_scope,
                ContextScope::ModalDialog | ContextScope::TextInput
            ),
        }
    }

    pub fn with_predicate(mut self, predicate: ContextPredicate) -> Self {
        self.active_predicates.insert(predicate);
        self
    }

    pub fn with_text_input(mut self, focused: bool) -> Self {
        self.text_input_focused = focused;
        self
    }

    pub fn with_modal(mut self, active: bool) -> Self {
        self.modal_active = active;
        self
    }

    pub fn effective_scope(&self) -> ContextScope {
        if self.text_input_focused {
            ContextScope::TextInput
        } else if self.modal_active && self.active_scope != ContextScope::TextInput {
            ContextScope::ModalDialog
        } else {
            self.active_scope
        }
    }

    pub fn scope_distance(&self, binding_scope: ContextScope) -> Option<u8> {
        let effective = self.effective_scope();
        effective.distance_to_ancestor(binding_scope)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BindingLayer {
    FactoryDefault,
    DawPreset,
    PluginExtension,
    ProjectOverride,
    UserCustom,
    AccessibilityLock,
}

impl BindingLayer {
    pub fn weight(self) -> u8 {
        match self {
            Self::FactoryDefault => 10,
            Self::DawPreset => 20,
            Self::PluginExtension => 30,
            Self::ProjectOverride => 40,
            Self::UserCustom => 50,
            Self::AccessibilityLock => 60,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::FactoryDefault => "出厂默认层",
            Self::DawPreset => "宿主预设层",
            Self::PluginExtension => "插件扩展层",
            Self::ProjectOverride => "工程覆盖层",
            Self::UserCustom => "用户自定义层",
            Self::AccessibilityLock => "无障碍锁定层",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BindingAction {
    pub command_id: String,
    pub argument: Option<String>,
    pub repeatable: bool,
    pub block_text_input_passthrough: bool,
}

impl BindingAction {
    pub fn new(command_id: impl Into<String>) -> Self {
        Self {
            command_id: command_id.into(),
            argument: None,
            repeatable: false,
            block_text_input_passthrough: false,
        }
    }

    pub fn with_argument(mut self, arg: impl Into<String>) -> Self {
        self.argument = Some(arg.into());
        self
    }

    pub fn with_repeatable(mut self, repeatable: bool) -> Self {
        self.repeatable = repeatable;
        self
    }

    pub fn with_block_text_input_passthrough(mut self, block: bool) -> Self {
        self.block_text_input_passthrough = block;
        self
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyBinding {
    pub binding_id: String,
    pub chord: ChordSequence,
    pub scope: ContextScope,
    pub clause: ContextClause,
    pub layer: BindingLayer,
    pub priority_bias: i16,
    pub action: BindingAction,
    pub enabled: bool,
    pub protected_system: bool,
}

impl KeyBinding {
    pub fn validate(&self) -> Result<(), KeymapSpecError> {
        if self.binding_id.trim().is_empty() {
            return Err(KeymapSpecError::EmptyBindingId);
        }
        if self.action.command_id.trim().is_empty() {
            return Err(KeymapSpecError::EmptyCommandId(self.binding_id.clone()));
        }
        if self.chord.is_empty() {
            return Err(KeymapSpecError::EmptyChordSequence);
        }
        if self.chord.len() > MAX_CHORD_STEPS {
            return Err(KeymapSpecError::ChordTooLong {
                max_steps: MAX_CHORD_STEPS,
                actual: self.chord.len(),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArbitrationPolicy {
    PreferHigherLayerOverScope,
    PreferCloserScopeOverLayer,
    StrictRejectAmbiguous,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PrefixShadowMode {
    WaitForChordThenFallback,
    ImmediateSingleStrokeWins,
    RejectPrefixShadow,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChordTimeoutPolicy {
    pub chord_timeout_ms: u32,
    pub prefix_shadow_mode: PrefixShadowMode,
    pub escape_cancels_pending: bool,
}

impl Default for ChordTimeoutPolicy {
    fn default() -> Self {
        Self {
            chord_timeout_ms: DEFAULT_CHORD_TIMEOUT_MS,
            prefix_shadow_mode: PrefixShadowMode::WaitForChordThenFallback,
            escape_cancels_pending: true,
        }
    }
}

impl ChordTimeoutPolicy {
    pub fn validate(&self) -> Result<(), KeymapSpecError> {
        if self.chord_timeout_ms < MIN_CHORD_TIMEOUT_MS
            || self.chord_timeout_ms > MAX_CHORD_TIMEOUT_MS
        {
            return Err(KeymapSpecError::InvalidTimeoutMs {
                min_ms: MIN_CHORD_TIMEOUT_MS,
                max_ms: MAX_CHORD_TIMEOUT_MS,
                actual_ms: self.chord_timeout_ms,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ConflictKind {
    ExactDuplicate,
    LayerShadowing,
    ScopeShadowing,
    PrefixCollision,
    ProtectedSystemOverride,
    TextInputHijack,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ConflictSeverity {
    Info,
    Warning,
    Error,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConflictReport {
    pub kind: ConflictKind,
    pub severity: ConflictSeverity,
    pub primary_binding_id: String,
    pub secondary_binding_id: Option<String>,
    pub chord_notation: String,
    pub scope_summary: String,
    pub explanation_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeymapAuditSummary {
    pub total_bindings: usize,
    pub enabled_bindings: usize,
    pub severity_counts: BTreeMap<ConflictSeverity, usize>,
    pub kind_counts: BTreeMap<ConflictKind, usize>,
    pub reports: Vec<ConflictReport>,
}

impl KeymapAuditSummary {
    pub fn error_count(&self) -> usize {
        match self.severity_counts.get(&ConflictSeverity::Error) {
            Some(&count) => count,
            None => 0,
        }
    }

    pub fn warning_count(&self) -> usize {
        match self.severity_counts.get(&ConflictSeverity::Warning) {
            Some(&count) => count,
            None => 0,
        }
    }

    pub fn info_count(&self) -> usize {
        match self.severity_counts.get(&ConflictSeverity::Info) {
            Some(&count) => count,
            None => 0,
        }
    }

    pub fn is_clean_for_release(&self) -> bool {
        self.error_count() == 0
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChordMachineState {
    Idle,
    Pending {
        buffer: Vec<KeyStroke>,
        started_at_ms: u64,
        deadline_ms: u64,
        candidate_ids: BTreeSet<String>,
        fallback_binding_id: Option<String>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ResolutionOutcome {
    Matched {
        binding_id: String,
        command_id: String,
        argument: Option<String>,
        matched_chord: ChordSequence,
        shadowed_ids: Vec<String>,
    },
    PendingChord {
        buffered_len: usize,
        remaining_ms: u32,
        candidate_count: usize,
        has_fallback: bool,
    },
    FallbackDispatched {
        binding_id: String,
        command_id: String,
        argument: Option<String>,
        reason_zh: String,
    },
    Cancelled {
        cleared_strokes: usize,
        reason_zh: String,
    },
    Ambiguous {
        chord: ChordSequence,
        tied_binding_ids: Vec<String>,
    },
    PassThroughToTextInput {
        stroke: KeyStroke,
    },
    Unmatched {
        chord: ChordSequence,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolutionAuditEntry {
    pub timestamp_ms: u64,
    pub scope: ContextScope,
    pub stroke_notation: String,
    pub outcome_tag: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CanonicalBindingRow {
    pub binding_id: String,
    pub chord_notation: String,
    pub scope: ContextScope,
    pub layer: BindingLayer,
    pub priority_bias: i16,
    pub command_id: String,
    pub enabled: bool,
    pub protected_system: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeymapDiff {
    pub added_ids: BTreeSet<String>,
    pub removed_ids: BTreeSet<String>,
    pub modified_ids: BTreeSet<String>,
}

impl KeymapDiff {
    pub fn is_empty(&self) -> bool {
        self.added_ids.is_empty() && self.removed_ids.is_empty() && self.modified_ids.is_empty()
    }
}

#[derive(Debug, Clone)]
struct RankedCandidate<'a> {
    binding: &'a KeyBinding,
    scope_distance: u8,
    clause_specificity: usize,
}

pub struct KeymapResolver {
    bindings: BTreeMap<String, KeyBinding>,
    arbitration_policy: ArbitrationPolicy,
    timeout_policy: ChordTimeoutPolicy,
    machine_state: ChordMachineState,
    last_timestamp_ms: Option<u64>,
    audit_history: Vec<ResolutionAuditEntry>,
}

impl KeymapResolver {
    pub fn new(
        arbitration_policy: ArbitrationPolicy,
        timeout_policy: ChordTimeoutPolicy,
    ) -> Result<Self, KeymapSpecError> {
        timeout_policy.validate()?;
        Ok(Self {
            bindings: BTreeMap::new(),
            arbitration_policy,
            timeout_policy,
            machine_state: ChordMachineState::Idle,
            last_timestamp_ms: None,
            audit_history: Vec::new(),
        })
    }

    pub fn arbitration_policy(&self) -> ArbitrationPolicy {
        self.arbitration_policy
    }

    pub fn timeout_policy(&self) -> ChordTimeoutPolicy {
        self.timeout_policy
    }

    pub fn machine_state(&self) -> &ChordMachineState {
        &self.machine_state
    }

    pub fn audit_history(&self) -> &[ResolutionAuditEntry] {
        &self.audit_history
    }

    pub fn binding_count(&self) -> usize {
        self.bindings.len()
    }

    pub fn get_binding(&self, binding_id: &str) -> Option<&KeyBinding> {
        self.bindings.get(binding_id)
    }

    pub fn register_binding(&mut self, binding: KeyBinding) -> Result<(), KeymapSpecError> {
        binding.validate()?;
        if self.bindings.contains_key(&binding.binding_id) {
            return Err(KeymapSpecError::DuplicateBindingId(binding.binding_id));
        }
        for existing in self.bindings.values() {
            if existing.enabled
                && existing.protected_system
                && existing.chord == binding.chord
                && existing.scope.scopes_overlap(binding.scope)
                && existing.clause.can_coexist_with(&binding.clause)
                && binding.layer != BindingLayer::AccessibilityLock
            {
                return Err(KeymapSpecError::ProtectedBindingLocked(
                    existing.binding_id.clone(),
                ));
            }
        }
        self.bindings.insert(binding.binding_id.clone(), binding);
        Ok(())
    }

    pub fn unregister_binding(&mut self, binding_id: &str) -> Result<KeyBinding, KeymapSpecError> {
        let is_protected = match self.bindings.get(binding_id) {
            Some(item) => item.protected_system,
            None => return Err(KeymapSpecError::BindingNotFound(String::from(binding_id))),
        };
        if is_protected {
            return Err(KeymapSpecError::ProtectedBindingLocked(String::from(
                binding_id,
            )));
        }
        match self.bindings.remove(binding_id) {
            Some(removed) => Ok(removed),
            None => Err(KeymapSpecError::BindingNotFound(String::from(binding_id))),
        }
    }

    pub fn set_binding_enabled(
        &mut self,
        binding_id: &str,
        enabled: bool,
    ) -> Result<(), KeymapSpecError> {
        let binding = match self.bindings.get_mut(binding_id) {
            Some(item) => item,
            None => return Err(KeymapSpecError::BindingNotFound(String::from(binding_id))),
        };
        if binding.protected_system && !enabled {
            return Err(KeymapSpecError::ProtectedBindingLocked(String::from(
                binding_id,
            )));
        }
        binding.enabled = enabled;
        Ok(())
    }

    pub fn audit_conflicts(&self) -> KeymapAuditSummary {
        let enabled_list: Vec<&KeyBinding> =
            self.bindings.values().filter(|item| item.enabled).collect();
        let mut reports = Vec::new();

        for binding in &enabled_list {
            if let Some(first) = binding.chord.first_stroke() {
                if first.is_text_input_sensitive()
                    && binding.scope != ContextScope::TextInput
                    && binding.action.block_text_input_passthrough
                    && binding.scope.is_ancestor_of(ContextScope::TextInput)
                {
                    reports.push(ConflictReport {
                        kind: ConflictKind::TextInputHijack,
                        severity: ConflictSeverity::Warning,
                        primary_binding_id: binding.binding_id.clone(),
                        secondary_binding_id: None,
                        chord_notation: binding.chord.canonical_notation(),
                        scope_summary: String::from(binding.scope.label_zh()),
                        explanation_zh: format!(
                            "绑定 {} 在 {} 作用域阻断文本输入透传，可能劫持常规输入字符 {}",
                            binding.binding_id,
                            binding.scope.label_zh(),
                            first.canonical_notation()
                        ),
                    });
                }
            }
        }

        for i in 0..enabled_list.len() {
            for j in (i + 1)..enabled_list.len() {
                let a = enabled_list[i];
                let b = enabled_list[j];
                if !a.scope.scopes_overlap(b.scope) || !a.clause.can_coexist_with(&b.clause) {
                    continue;
                }

                if a.chord == b.chord {
                    let scope_summary = format!("{} / {}", a.scope.label_zh(), b.scope.label_zh());
                    if (a.protected_system && b.layer != BindingLayer::AccessibilityLock)
                        || (b.protected_system && a.layer != BindingLayer::AccessibilityLock)
                    {
                        reports.push(ConflictReport {
                            kind: ConflictKind::ProtectedSystemOverride,
                            severity: ConflictSeverity::Error,
                            primary_binding_id: a.binding_id.clone(),
                            secondary_binding_id: Some(b.binding_id.clone()),
                            chord_notation: a.chord.canonical_notation(),
                            scope_summary,
                            explanation_zh: format!(
                                "绑定 {} 与 {} 触发受保护系统快捷键覆盖冲突",
                                a.binding_id, b.binding_id
                            ),
                        });
                    } else if a.scope == b.scope && a.layer == b.layer {
                        reports.push(ConflictReport {
                            kind: ConflictKind::ExactDuplicate,
                            severity: ConflictSeverity::Error,
                            primary_binding_id: a.binding_id.clone(),
                            secondary_binding_id: Some(b.binding_id.clone()),
                            chord_notation: a.chord.canonical_notation(),
                            scope_summary,
                            explanation_zh: format!(
                                "同层级（{}）同作用域（{}）存在完全重复绑定：{} 与 {}",
                                a.layer.label_zh(),
                                a.scope.label_zh(),
                                a.binding_id,
                                b.binding_id
                            ),
                        });
                    } else if a.scope == b.scope {
                        reports.push(ConflictReport {
                            kind: ConflictKind::LayerShadowing,
                            severity: ConflictSeverity::Info,
                            primary_binding_id: a.binding_id.clone(),
                            secondary_binding_id: Some(b.binding_id.clone()),
                            chord_notation: a.chord.canonical_notation(),
                            scope_summary,
                            explanation_zh: format!(
                                "同作用域跨层级遮蔽：{}（{}）与 {}（{}）",
                                a.binding_id,
                                a.layer.label_zh(),
                                b.binding_id,
                                b.layer.label_zh()
                            ),
                        });
                    } else {
                        reports.push(ConflictReport {
                            kind: ConflictKind::ScopeShadowing,
                            severity: ConflictSeverity::Info,
                            primary_binding_id: a.binding_id.clone(),
                            secondary_binding_id: Some(b.binding_id.clone()),
                            chord_notation: a.chord.canonical_notation(),
                            scope_summary,
                            explanation_zh: format!(
                                "父子作用域遮蔽：{}（{}）与 {}（{}）",
                                a.binding_id,
                                a.scope.label_zh(),
                                b.binding_id,
                                b.scope.label_zh()
                            ),
                        });
                    }
                } else if a.chord.is_proper_prefix_of(&b.chord)
                    || b.chord.is_proper_prefix_of(&a.chord)
                {
                    let severity = match self.timeout_policy.prefix_shadow_mode {
                        PrefixShadowMode::RejectPrefixShadow => ConflictSeverity::Error,
                        PrefixShadowMode::WaitForChordThenFallback
                        | PrefixShadowMode::ImmediateSingleStrokeWins => ConflictSeverity::Warning,
                    };
                    reports.push(ConflictReport {
                        kind: ConflictKind::PrefixCollision,
                        severity,
                        primary_binding_id: a.binding_id.clone(),
                        secondary_binding_id: Some(b.binding_id.clone()),
                        chord_notation: format!(
                            "{} <-> {}",
                            a.chord.canonical_notation(),
                            b.chord.canonical_notation()
                        ),
                        scope_summary: format!("{} / {}", a.scope.label_zh(), b.scope.label_zh()),
                        explanation_zh: format!(
                            "和弦前缀冲突：{}（{}）与 {}（{}）存在前缀重叠",
                            a.binding_id,
                            a.chord.canonical_notation(),
                            b.binding_id,
                            b.chord.canonical_notation()
                        ),
                    });
                }
            }
        }

        let mut severity_counts = BTreeMap::new();
        let mut kind_counts = BTreeMap::new();
        for report in &reports {
            *severity_counts.entry(report.severity).or_insert(0) += 1;
            *kind_counts.entry(report.kind).or_insert(0) += 1;
        }

        KeymapAuditSummary {
            total_bindings: self.bindings.len(),
            enabled_bindings: enabled_list.len(),
            severity_counts,
            kind_counts,
            reports,
        }
    }

    pub fn resolve_chord_static(
        &self,
        chord: &ChordSequence,
        context: &ContextState,
    ) -> ResolutionOutcome {
        let mut candidates = self.collect_exact_candidates(chord.strokes(), context);
        if candidates.is_empty() {
            return ResolutionOutcome::Unmatched {
                chord: chord.clone(),
            };
        }
        self.arbitrate_candidates(chord.clone(), &mut candidates)
    }

    pub fn feed_stroke(
        &mut self,
        stroke: KeyStroke,
        context: &ContextState,
        now_ms: u64,
    ) -> Result<ResolutionOutcome, KeymapSpecError> {
        if let Some(prev) = self.last_timestamp_ms {
            if now_ms < prev {
                return Err(KeymapSpecError::NonMonotonicTimestamp {
                    previous_ms: prev,
                    current_ms: now_ms,
                });
            }
        }
        self.last_timestamp_ms = Some(now_ms);

        let _ = self.tick_timeout(now_ms);

        if matches!(self.machine_state, ChordMachineState::Pending { .. })
            && self.timeout_policy.escape_cancels_pending
            && stroke.code() == KeyCode::Escape
            && stroke.modifiers().is_empty()
        {
            if let Some(cancelled) = self.cancel_pending() {
                self.record_audit(now_ms, context.effective_scope(), stroke, "已取消待定和弦");
                return Ok(cancelled);
            }
        }

        if context.text_input_focused
            && matches!(self.machine_state, ChordMachineState::Idle)
            && stroke.is_text_input_sensitive()
        {
            let single_chord = ChordSequence::single(stroke);
            let direct = self.collect_exact_candidates(single_chord.strokes(), context);
            let blocks_passthrough = direct.iter().any(|cand| {
                cand.binding.scope == ContextScope::TextInput
                    || cand.binding.action.block_text_input_passthrough
            });
            if !blocks_passthrough {
                self.record_audit(now_ms, context.effective_scope(), stroke, "透传至文本输入");
                return Ok(ResolutionOutcome::PassThroughToTextInput { stroke });
            }
        }

        let mut buffer = match &self.machine_state {
            ChordMachineState::Idle => Vec::new(),
            ChordMachineState::Pending { buffer, .. } => buffer.clone(),
        };
        buffer.push(stroke);

        let mut exact = self.collect_exact_candidates(&buffer, context);
        let longer = self.collect_longer_prefix_candidates(&buffer, context);

        let outcome = if !longer.is_empty() {
            match self.timeout_policy.prefix_shadow_mode {
                PrefixShadowMode::ImmediateSingleStrokeWins if !exact.is_empty() => {
                    let chord = ChordSequence::new(buffer)?;
                    let res = self.arbitrate_candidates(chord, &mut exact);
                    self.machine_state = ChordMachineState::Idle;
                    res
                }
                PrefixShadowMode::RejectPrefixShadow if !exact.is_empty() => {
                    let chord = ChordSequence::new(buffer)?;
                    let mut tied: Vec<String> =
                        exact.iter().map(|c| c.binding.binding_id.clone()).collect();
                    for item in &longer {
                        tied.push(item.binding.binding_id.clone());
                    }
                    tied.sort();
                    tied.dedup();
                    self.machine_state = ChordMachineState::Idle;
                    ResolutionOutcome::Ambiguous {
                        chord,
                        tied_binding_ids: tied,
                    }
                }
                _ => {
                    let fallback_id = if exact.is_empty() {
                        None
                    } else {
                        exact.sort_by(|a, b| self.compare_candidates(a, b));
                        exact.first().map(|c| c.binding.binding_id.clone())
                    };
                    let candidate_ids: BTreeSet<String> = longer
                        .iter()
                        .map(|c| c.binding.binding_id.clone())
                        .collect();
                    let deadline_ms =
                        now_ms.saturating_add(u64::from(self.timeout_policy.chord_timeout_ms));
                    let buffered_len = buffer.len();
                    let candidate_count = candidate_ids.len();
                    let has_fallback = fallback_id.is_some();
                    self.machine_state = ChordMachineState::Pending {
                        buffer,
                        started_at_ms: now_ms,
                        deadline_ms,
                        candidate_ids,
                        fallback_binding_id: fallback_id,
                    };
                    ResolutionOutcome::PendingChord {
                        buffered_len,
                        remaining_ms: self.timeout_policy.chord_timeout_ms,
                        candidate_count,
                        has_fallback,
                    }
                }
            }
        } else if !exact.is_empty() {
            let chord = ChordSequence::new(buffer)?;
            let res = self.arbitrate_candidates(chord, &mut exact);
            self.machine_state = ChordMachineState::Idle;
            res
        } else {
            let previous_fallback = match &self.machine_state {
                ChordMachineState::Pending {
                    fallback_binding_id,
                    ..
                } => fallback_binding_id.clone(),
                ChordMachineState::Idle => None,
            };
            self.machine_state = ChordMachineState::Idle;
            if let Some(fallback_id) = previous_fallback {
                if let Some(binding) = self.bindings.get(&fallback_id) {
                    ResolutionOutcome::FallbackDispatched {
                        binding_id: binding.binding_id.clone(),
                        command_id: binding.action.command_id.clone(),
                        argument: binding.action.argument.clone(),
                        reason_zh: String::from("后续按键未命中任何和弦，回退触发前缀绑定"),
                    }
                } else {
                    let chord = ChordSequence::new(buffer)?;
                    ResolutionOutcome::Unmatched { chord }
                }
            } else {
                let chord = ChordSequence::new(buffer)?;
                ResolutionOutcome::Unmatched { chord }
            }
        };

        let tag = outcome_tag_zh(&outcome);
        self.record_audit(now_ms, context.effective_scope(), stroke, tag);
        Ok(outcome)
    }

    pub fn tick_timeout(&mut self, now_ms: u64) -> Option<ResolutionOutcome> {
        let expired = match &self.machine_state {
            ChordMachineState::Pending {
                buffer,
                deadline_ms,
                fallback_binding_id,
                ..
            } if now_ms >= *deadline_ms => Some((buffer.len(), fallback_binding_id.clone())),
            _ => None,
        };

        let (cleared_strokes, fallback_id) = expired?;
        self.machine_state = ChordMachineState::Idle;

        if let Some(id) = fallback_id {
            if let Some(binding) = self.bindings.get(&id) {
                return Some(ResolutionOutcome::FallbackDispatched {
                    binding_id: binding.binding_id.clone(),
                    command_id: binding.action.command_id.clone(),
                    argument: binding.action.argument.clone(),
                    reason_zh: String::from("和弦等待超时，自动回退触发前缀单键绑定"),
                });
            }
        }

        Some(ResolutionOutcome::Cancelled {
            cleared_strokes,
            reason_zh: String::from("和弦等待超时且无回退绑定，已重置状态机"),
        })
    }

    pub fn cancel_pending(&mut self) -> Option<ResolutionOutcome> {
        let cleared = match &self.machine_state {
            ChordMachineState::Pending { buffer, .. } => buffer.len(),
            ChordMachineState::Idle => return None,
        };
        self.machine_state = ChordMachineState::Idle;
        Some(ResolutionOutcome::Cancelled {
            cleared_strokes: cleared,
            reason_zh: String::from("用户主动取消待定和弦序列"),
        })
    }

    pub fn export_canonical_table(&self) -> Vec<CanonicalBindingRow> {
        let mut rows: Vec<CanonicalBindingRow> = self
            .bindings
            .values()
            .map(|b| CanonicalBindingRow {
                binding_id: b.binding_id.clone(),
                chord_notation: b.chord.canonical_notation(),
                scope: b.scope,
                layer: b.layer,
                priority_bias: b.priority_bias,
                command_id: b.action.command_id.clone(),
                enabled: b.enabled,
                protected_system: b.protected_system,
            })
            .collect();
        rows.sort_by(|a, b| {
            a.scope
                .cmp(&b.scope)
                .then_with(|| a.chord_notation.cmp(&b.chord_notation))
                .then_with(|| b.layer.weight().cmp(&a.layer.weight()))
                .then_with(|| a.binding_id.cmp(&b.binding_id))
        });
        rows
    }

    pub fn diff_keymap(&self, other: &Self) -> KeymapDiff {
        let mut added_ids = BTreeSet::new();
        let mut removed_ids = BTreeSet::new();
        let mut modified_ids = BTreeSet::new();

        for (id, binding) in &other.bindings {
            match self.bindings.get(id) {
                None => {
                    added_ids.insert(id.clone());
                }
                Some(current) => {
                    if current != binding {
                        modified_ids.insert(id.clone());
                    }
                }
            }
        }

        for id in self.bindings.keys() {
            if !other.bindings.contains_key(id) {
                removed_ids.insert(id.clone());
            }
        }

        KeymapDiff {
            added_ids,
            removed_ids,
            modified_ids,
        }
    }

    fn collect_exact_candidates<'a>(
        &'a self,
        strokes: &[KeyStroke],
        context: &ContextState,
    ) -> Vec<RankedCandidate<'a>> {
        let mut result = Vec::new();
        for binding in self.bindings.values() {
            if !binding.enabled {
                continue;
            }
            if binding.chord.strokes() != strokes {
                continue;
            }
            let Some(distance) = context.scope_distance(binding.scope) else {
                continue;
            };
            if !binding.clause.matches(&context.active_predicates) {
                continue;
            }
            result.push(RankedCandidate {
                binding,
                scope_distance: distance,
                clause_specificity: binding.clause.specificity(),
            });
        }
        result
    }

    fn collect_longer_prefix_candidates<'a>(
        &'a self,
        prefix: &[KeyStroke],
        context: &ContextState,
    ) -> Vec<RankedCandidate<'a>> {
        let mut result = Vec::new();
        for binding in self.bindings.values() {
            if !binding.enabled {
                continue;
            }
            if binding.chord.len() <= prefix.len() || !binding.chord.starts_with_strokes(prefix) {
                continue;
            }
            let Some(distance) = context.scope_distance(binding.scope) else {
                continue;
            };
            if !binding.clause.matches(&context.active_predicates) {
                continue;
            }
            result.push(RankedCandidate {
                binding,
                scope_distance: distance,
                clause_specificity: binding.clause.specificity(),
            });
        }
        result
    }

    fn compare_candidates(&self, a: &RankedCandidate<'_>, b: &RankedCandidate<'_>) -> Ordering {
        let primary = match self.arbitration_policy {
            ArbitrationPolicy::PreferHigherLayerOverScope => b
                .binding
                .layer
                .weight()
                .cmp(&a.binding.layer.weight())
                .then_with(|| a.scope_distance.cmp(&b.scope_distance)),
            ArbitrationPolicy::PreferCloserScopeOverLayer
            | ArbitrationPolicy::StrictRejectAmbiguous => a
                .scope_distance
                .cmp(&b.scope_distance)
                .then_with(|| b.binding.layer.weight().cmp(&a.binding.layer.weight())),
        };

        primary
            .then_with(|| b.clause_specificity.cmp(&a.clause_specificity))
            .then_with(|| b.binding.priority_bias.cmp(&a.binding.priority_bias))
            .then_with(|| a.binding.binding_id.cmp(&b.binding.binding_id))
    }

    fn candidates_are_strictly_tied(
        &self,
        a: &RankedCandidate<'_>,
        b: &RankedCandidate<'_>,
    ) -> bool {
        a.binding.layer.weight() == b.binding.layer.weight()
            && a.scope_distance == b.scope_distance
            && a.clause_specificity == b.clause_specificity
            && a.binding.priority_bias == b.binding.priority_bias
    }

    fn arbitrate_candidates(
        &self,
        chord: ChordSequence,
        candidates: &mut [RankedCandidate<'_>],
    ) -> ResolutionOutcome {
        candidates.sort_by(|a, b| self.compare_candidates(a, b));

        if self.arbitration_policy == ArbitrationPolicy::StrictRejectAmbiguous
            && candidates.len() >= 2
            && self.candidates_are_strictly_tied(&candidates[0], &candidates[1])
        {
            let top = &candidates[0];
            let mut tied_ids = Vec::new();
            for item in candidates.iter() {
                if self.candidates_are_strictly_tied(top, item) {
                    tied_ids.push(item.binding.binding_id.clone());
                }
            }
            return ResolutionOutcome::Ambiguous {
                chord,
                tied_binding_ids: tied_ids,
            };
        }

        let winner = &candidates[0];
        let shadowed_ids: Vec<String> = candidates[1..]
            .iter()
            .map(|c| c.binding.binding_id.clone())
            .collect();
        ResolutionOutcome::Matched {
            binding_id: winner.binding.binding_id.clone(),
            command_id: winner.binding.action.command_id.clone(),
            argument: winner.binding.action.argument.clone(),
            matched_chord: chord,
            shadowed_ids,
        }
    }

    fn record_audit(
        &mut self,
        timestamp_ms: u64,
        scope: ContextScope,
        stroke: KeyStroke,
        outcome_tag: &str,
    ) {
        if self.audit_history.len() >= MAX_AUDIT_HISTORY {
            self.audit_history.remove(0);
        }
        self.audit_history.push(ResolutionAuditEntry {
            timestamp_ms,
            scope,
            stroke_notation: stroke.canonical_notation(),
            outcome_tag: String::from(outcome_tag),
        });
    }
}

fn outcome_tag_zh(outcome: &ResolutionOutcome) -> &'static str {
    match outcome {
        ResolutionOutcome::Matched { .. } => "命中绑定",
        ResolutionOutcome::PendingChord { .. } => "等待和弦后续按键",
        ResolutionOutcome::FallbackDispatched { .. } => "回退触发前缀绑定",
        ResolutionOutcome::Cancelled { .. } => "已取消待定和弦",
        ResolutionOutcome::Ambiguous { .. } => "仲裁歧义拦截",
        ResolutionOutcome::PassThroughToTextInput { .. } => "透传至文本输入",
        ResolutionOutcome::Unmatched { .. } => "未命中任何绑定",
    }
}

#[cfg(test)]
mod tests;
