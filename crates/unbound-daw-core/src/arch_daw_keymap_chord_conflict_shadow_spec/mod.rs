use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const MODIFIER_CTRL: u8 = 1 << 0;
const MODIFIER_SHIFT: u8 = 1 << 1;
const MODIFIER_ALT: u8 = 1 << 2;
const MODIFIER_META: u8 = 1 << 3;
const MODIFIER_PRIMARY: u8 = 1 << 4;
const MAX_CHORD_STEPS_LIMIT: usize = 4;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV1A_PRIME: u64 = 0x00000100000001b3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PlatformProfile {
    Windows,
    MacOs,
    Linux,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub struct ModifierMask(u8);

impl ModifierMask {
    pub fn none() -> Self {
        Self(0)
    }

    pub fn ctrl() -> Self {
        Self(MODIFIER_CTRL)
    }

    pub fn shift() -> Self {
        Self(MODIFIER_SHIFT)
    }

    pub fn alt() -> Self {
        Self(MODIFIER_ALT)
    }

    pub fn meta() -> Self {
        Self(MODIFIER_META)
    }

    pub fn primary() -> Self {
        Self(MODIFIER_PRIMARY)
    }

    pub fn bits(self) -> u8 {
        self.0
    }

    pub fn combine(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    pub fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }

    pub fn is_empty(self) -> bool {
        self.0 == 0
    }

    pub fn has_non_shift_modifier(self) -> bool {
        (self.0 & (MODIFIER_CTRL | MODIFIER_ALT | MODIFIER_META | MODIFIER_PRIMARY)) != 0
    }

    pub fn resolve_platform(self, platform: PlatformProfile) -> Self {
        let mut raw = self.0;
        if (raw & MODIFIER_PRIMARY) != 0 {
            raw &= !MODIFIER_PRIMARY;
            match platform {
                PlatformProfile::MacOs => raw |= MODIFIER_META,
                PlatformProfile::Windows | PlatformProfile::Linux => raw |= MODIFIER_CTRL,
            }
        }
        Self(raw)
    }

    pub fn display_tokens(self, platform: PlatformProfile) -> Vec<&'static str> {
        let resolved = self.resolve_platform(platform).0;
        let mut out = Vec::new();
        if (resolved & MODIFIER_CTRL) != 0 {
            out.push("Ctrl");
        }
        if (resolved & MODIFIER_ALT) != 0 {
            match platform {
                PlatformProfile::MacOs => out.push("Opt"),
                PlatformProfile::Windows | PlatformProfile::Linux => out.push("Alt"),
            }
        }
        if (resolved & MODIFIER_SHIFT) != 0 {
            out.push("Shift");
        }
        if (resolved & MODIFIER_META) != 0 {
            match platform {
                PlatformProfile::MacOs => out.push("Cmd"),
                PlatformProfile::Windows => out.push("Win"),
                PlatformProfile::Linux => out.push("Super"),
            }
        }
        out
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum KeyCode {
    Letter(char),
    Digit(u8),
    Function(u8),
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
    ArrowUp,
    ArrowDown,
    ArrowLeft,
    ArrowRight,
    NumpadDigit(u8),
    NumpadAdd,
    NumpadSub,
    NumpadMul,
    NumpadDiv,
    NumpadEnter,
    Minus,
    Equal,
    BracketLeft,
    BracketRight,
    Backslash,
    Semicolon,
    Quote,
    Comma,
    Period,
    Slash,
    Backquote,
    MediaPlayPause,
    MediaStop,
    MediaNext,
    MediaPrev,
}

impl KeyCode {
    pub fn validate(self) -> Result<Self, KeymapSpecError> {
        match self {
            Self::Letter(ch) => {
                if ch.is_ascii_alphabetic() {
                    Ok(Self::Letter(ch.to_ascii_uppercase()))
                } else {
                    Err(KeymapSpecError::InvalidKeyCode(format!(
                        "字母键仅允许 ASCII 字母 A-Z，当前为 '{}'",
                        ch
                    )))
                }
            }
            Self::Digit(d) => {
                if d <= 9 {
                    Ok(Self::Digit(d))
                } else {
                    Err(KeymapSpecError::InvalidKeyCode(format!(
                        "数字键必须在 0..=9 范围内，当前为 {}",
                        d
                    )))
                }
            }
            Self::Function(f) => {
                if (1..=24).contains(&f) {
                    Ok(Self::Function(f))
                } else {
                    Err(KeymapSpecError::InvalidKeyCode(format!(
                        "功能键必须在 F1..=F24 范围内，当前为 F{}",
                        f
                    )))
                }
            }
            Self::NumpadDigit(d) => {
                if d <= 9 {
                    Ok(Self::NumpadDigit(d))
                } else {
                    Err(KeymapSpecError::InvalidKeyCode(format!(
                        "小键盘数字键必须在 0..=9 范围内，当前为 {}",
                        d
                    )))
                }
            }
            other => Ok(other),
        }
    }

    pub fn is_text_character(self) -> bool {
        matches!(
            self,
            Self::Letter(_)
                | Self::Digit(_)
                | Self::Space
                | Self::Backspace
                | Self::Delete
                | Self::NumpadDigit(_)
                | Self::NumpadAdd
                | Self::NumpadSub
                | Self::NumpadMul
                | Self::NumpadDiv
                | Self::Minus
                | Self::Equal
                | Self::BracketLeft
                | Self::BracketRight
                | Self::Backslash
                | Self::Semicolon
                | Self::Quote
                | Self::Comma
                | Self::Period
                | Self::Slash
                | Self::Backquote
        )
    }

    pub fn is_virtual_midi_note_key(self) -> bool {
        match self {
            Self::Letter(ch) => matches!(
                ch.to_ascii_uppercase(),
                'A' | 'W'
                    | 'S'
                    | 'E'
                    | 'D'
                    | 'F'
                    | 'T'
                    | 'G'
                    | 'Y'
                    | 'H'
                    | 'U'
                    | 'J'
                    | 'K'
                    | 'O'
                    | 'L'
                    | 'P'
                    | 'Z'
                    | 'X'
                    | 'C'
                    | 'V'
            ),
            Self::Semicolon | Self::Quote => true,
            _ => false,
        }
    }

    pub fn label(self) -> String {
        match self {
            Self::Letter(ch) => ch.to_ascii_uppercase().to_string(),
            Self::Digit(d) => d.to_string(),
            Self::Function(f) => format!("F{}", f),
            Self::Space => String::from("Space"),
            Self::Enter => String::from("Enter"),
            Self::Escape => String::from("Esc"),
            Self::Tab => String::from("Tab"),
            Self::Backspace => String::from("Backspace"),
            Self::Delete => String::from("Delete"),
            Self::Insert => String::from("Insert"),
            Self::Home => String::from("Home"),
            Self::End => String::from("End"),
            Self::PageUp => String::from("PageUp"),
            Self::PageDown => String::from("PageDown"),
            Self::ArrowUp => String::from("Up"),
            Self::ArrowDown => String::from("Down"),
            Self::ArrowLeft => String::from("Left"),
            Self::ArrowRight => String::from("Right"),
            Self::NumpadDigit(d) => format!("Num{}", d),
            Self::NumpadAdd => String::from("Num+"),
            Self::NumpadSub => String::from("Num-"),
            Self::NumpadMul => String::from("Num*"),
            Self::NumpadDiv => String::from("Num/"),
            Self::NumpadEnter => String::from("NumEnter"),
            Self::Minus => String::from("-"),
            Self::Equal => String::from("="),
            Self::BracketLeft => String::from("["),
            Self::BracketRight => String::from("]"),
            Self::Backslash => String::from("\\"),
            Self::Semicolon => String::from(";"),
            Self::Quote => String::from("'"),
            Self::Comma => String::from(","),
            Self::Period => String::from("."),
            Self::Slash => String::from("/"),
            Self::Backquote => String::from("`"),
            Self::MediaPlayPause => String::from("MediaPlayPause"),
            Self::MediaStop => String::from("MediaStop"),
            Self::MediaNext => String::from("MediaNext"),
            Self::MediaPrev => String::from("MediaPrev"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RepeatPolicy {
    IgnoreRepeat,
    AllowRepeat,
    HoldContinuous,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct KeyStroke {
    pub modifiers: ModifierMask,
    pub key: KeyCode,
    pub repeat_policy: RepeatPolicy,
}

impl KeyStroke {
    pub fn new(modifiers: ModifierMask, key: KeyCode) -> Result<Self, KeymapSpecError> {
        let valid_key = key.validate()?;
        Ok(Self {
            modifiers,
            key: valid_key,
            repeat_policy: RepeatPolicy::IgnoreRepeat,
        })
    }

    pub fn with_repeat(
        modifiers: ModifierMask,
        key: KeyCode,
        repeat_policy: RepeatPolicy,
    ) -> Result<Self, KeymapSpecError> {
        let valid_key = key.validate()?;
        Ok(Self {
            modifiers,
            key: valid_key,
            repeat_policy,
        })
    }

    pub fn canonical_pair(self, platform: PlatformProfile) -> CanonicalStroke {
        CanonicalStroke {
            modifiers: self.modifiers.resolve_platform(platform),
            key: match self.key {
                KeyCode::Letter(ch) => KeyCode::Letter(ch.to_ascii_uppercase()),
                other => other,
            },
        }
    }

    pub fn format_for_platform(self, platform: PlatformProfile) -> String {
        let mut parts: Vec<String> = self
            .modifiers
            .display_tokens(platform)
            .into_iter()
            .map(String::from)
            .collect();
        parts.push(self.key.label());
        parts.join("+")
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct CanonicalStroke {
    pub modifiers: ModifierMask,
    pub key: KeyCode,
}

impl CanonicalStroke {
    pub fn format_for_platform(self, platform: PlatformProfile) -> String {
        let mut parts: Vec<String> = self
            .modifiers
            .display_tokens(platform)
            .into_iter()
            .map(String::from)
            .collect();
        parts.push(self.key.label());
        parts.join("+")
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct ChordSequence {
    strokes: Vec<KeyStroke>,
}

impl ChordSequence {
    pub fn single(stroke: KeyStroke) -> Result<Self, KeymapSpecError> {
        Self::new(vec![stroke])
    }

    pub fn new(strokes: Vec<KeyStroke>) -> Result<Self, KeymapSpecError> {
        if strokes.is_empty() {
            return Err(KeymapSpecError::EmptyChordSequence);
        }
        if strokes.len() > MAX_CHORD_STEPS_LIMIT {
            return Err(KeymapSpecError::ChordTooLong {
                length: strokes.len(),
                max_allowed: MAX_CHORD_STEPS_LIMIT,
            });
        }
        let mut validated = Vec::with_capacity(strokes.len());
        for stroke in strokes {
            let valid_key = stroke.key.validate()?;
            validated.push(KeyStroke {
                modifiers: stroke.modifiers,
                key: valid_key,
                repeat_policy: stroke.repeat_policy,
            });
        }
        Ok(Self { strokes: validated })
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

    pub fn canonical(&self, platform: PlatformProfile) -> Vec<CanonicalStroke> {
        self.strokes
            .iter()
            .map(|s| s.canonical_pair(platform))
            .collect()
    }

    pub fn is_strict_prefix_of(&self, other: &Self, platform: PlatformProfile) -> bool {
        let left = self.canonical(platform);
        let right = other.canonical(platform);
        left.len() < right.len() && right.starts_with(&left)
    }

    pub fn format_for_platform(&self, platform: PlatformProfile) -> String {
        let formatted: Vec<String> = self
            .strokes
            .iter()
            .map(|s| s.format_for_platform(platform))
            .collect();
        formatted.join(" -> ")
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ScopeId {
    Global,
    Transport,
    ArrangerTimeline,
    ArrangerClipEdit,
    ArrangerAutomationLane,
    MixerConsole,
    PianoRoll,
    PianoRollVelocityLane,
    ScoreEditor,
    AudioSampleEditor,
    PluginRack,
    PluginWindow,
    BrowserPanel,
    ModalDialog,
    TextInputField,
}

impl ScopeId {
    pub fn parent(self) -> Option<Self> {
        match self {
            Self::Global => None,
            Self::Transport
            | Self::ArrangerTimeline
            | Self::MixerConsole
            | Self::PianoRoll
            | Self::ScoreEditor
            | Self::AudioSampleEditor
            | Self::PluginRack
            | Self::BrowserPanel
            | Self::ModalDialog
            | Self::TextInputField => Some(Self::Global),
            Self::ArrangerClipEdit | Self::ArrangerAutomationLane => Some(Self::ArrangerTimeline),
            Self::PianoRollVelocityLane => Some(Self::PianoRoll),
            Self::PluginWindow => Some(Self::PluginRack),
        }
    }

    pub fn is_focus_barrier(self) -> bool {
        matches!(self, Self::ModalDialog | Self::TextInputField)
    }

    pub fn captures_plain_text(self) -> bool {
        matches!(self, Self::TextInputField)
    }

    pub fn depth(self) -> u8 {
        let mut d = 0u8;
        let mut cur = self;
        while let Some(parent) = cur.parent() {
            d = d.saturating_add(1);
            cur = parent;
        }
        d
    }

    pub fn ancestors_inclusive(self) -> Vec<Self> {
        let mut chain = Vec::new();
        let mut cur = Some(self);
        while let Some(scope) = cur {
            chain.push(scope);
            cur = scope.parent();
        }
        chain
    }

    pub fn is_strict_ancestor_of(self, descendant: Self) -> bool {
        if self == descendant {
            return false;
        }
        let mut cur = descendant.parent();
        while let Some(scope) = cur {
            if scope == self {
                return true;
            }
            cur = scope.parent();
        }
        false
    }

    pub fn name_zh(self) -> &'static str {
        match self {
            Self::Global => "全局作用域",
            Self::Transport => "走带控制作用域",
            Self::ArrangerTimeline => "编曲时间轴作用域",
            Self::ArrangerClipEdit => "编曲片段编辑作用域",
            Self::ArrangerAutomationLane => "编曲自动化包络作用域",
            Self::MixerConsole => "混音台作用域",
            Self::PianoRoll => "钢琴卷帘窗作用域",
            Self::PianoRollVelocityLane => "钢琴卷帘力度轨作用域",
            Self::ScoreEditor => "五线谱编辑器作用域",
            Self::AudioSampleEditor => "音频采样编辑器作用域",
            Self::PluginRack => "插件机架作用域",
            Self::PluginWindow => "插件独立窗口作用域",
            Self::BrowserPanel => "素材浏览器作用域",
            Self::ModalDialog => "模态对话框隔离作用域",
            Self::TextInputField => "文本输入隔离作用域",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActiveContext {
    pub scope_stack: Vec<ScopeId>,
    pub condition_tags: BTreeSet<String>,
    pub virtual_midi_keyboard_active: bool,
}

impl ActiveContext {
    pub fn from_focused_scope(focused: ScopeId) -> Self {
        Self {
            scope_stack: focused.ancestors_inclusive(),
            condition_tags: BTreeSet::new(),
            virtual_midi_keyboard_active: false,
        }
    }

    pub fn with_tags(mut self, tags: &[&str]) -> Self {
        for tag in tags {
            self.condition_tags.insert((*tag).to_string());
        }
        self
    }

    pub fn with_virtual_midi_keyboard(mut self, active: bool) -> Self {
        self.virtual_midi_keyboard_active = active;
        self
    }

    pub fn validate(&self) -> Result<(), KeymapSpecError> {
        if self.scope_stack.is_empty() {
            return Err(KeymapSpecError::EmptyScopeStack);
        }
        Ok(())
    }

    pub fn innermost_scope(&self) -> Option<ScopeId> {
        self.scope_stack.first().copied()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BindingLayer {
    FactoryDefault,
    DawPreset,
    PluginExtension,
    UserCustom,
    TemporaryOverride,
}

impl BindingLayer {
    pub fn name_zh(self) -> &'static str {
        match self {
            Self::FactoryDefault => "出厂默认层",
            Self::DawPreset => "宿主预置映射层",
            Self::PluginExtension => "插件扩展层",
            Self::UserCustom => "用户自定义层",
            Self::TemporaryOverride => "临时会话覆盖层",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ShadowPolicy {
    AllowChildOverride,
    SealFromChildOverride,
    PassthroughToParent,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum WhenClause {
    Always,
    AllTags(BTreeSet<String>),
    AnyTag(BTreeSet<String>),
    NotTag(String),
}

impl WhenClause {
    pub fn matches(&self, tags: &BTreeSet<String>) -> bool {
        match self {
            Self::Always => true,
            Self::AllTags(required) => required.iter().all(|t| tags.contains(t)),
            Self::AnyTag(candidates) => candidates.iter().any(|t| tags.contains(t)),
            Self::NotTag(excluded) => !tags.contains(excluded),
        }
    }

    pub fn may_overlap(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::AllTags(req), Self::NotTag(excl)) | (Self::NotTag(excl), Self::AllTags(req)) => {
                !req.contains(excl)
            }
            (Self::AnyTag(cands), Self::NotTag(excl))
            | (Self::NotTag(excl), Self::AnyTag(cands)) => {
                !(cands.len() == 1 && cands.contains(excl))
            }
            (Self::AnyTag(a), _) if a.is_empty() => false,
            (_, Self::AnyTag(b)) if b.is_empty() => false,
            _ => true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyBinding {
    pub binding_id: String,
    pub command_id: String,
    pub chord: ChordSequence,
    pub scope: ScopeId,
    pub layer: BindingLayer,
    pub priority_weight: u16,
    pub shadow_policy: ShadowPolicy,
    pub when_clause: WhenClause,
    pub enabled: bool,
    pub allow_in_text_input: bool,
    pub passthrough_modal: bool,
}

impl KeyBinding {
    pub fn new(
        binding_id: &str,
        command_id: &str,
        chord: ChordSequence,
        scope: ScopeId,
        layer: BindingLayer,
    ) -> Result<Self, KeymapSpecError> {
        if binding_id.trim().is_empty() {
            return Err(KeymapSpecError::EmptyBindingId);
        }
        if command_id.trim().is_empty() {
            return Err(KeymapSpecError::EmptyCommandId);
        }
        Ok(Self {
            binding_id: binding_id.to_string(),
            command_id: command_id.to_string(),
            chord,
            scope,
            layer,
            priority_weight: 0,
            shadow_policy: ShadowPolicy::AllowChildOverride,
            when_clause: WhenClause::Always,
            enabled: true,
            allow_in_text_input: false,
            passthrough_modal: false,
        })
    }

    pub fn with_priority(mut self, weight: u16) -> Self {
        self.priority_weight = weight;
        self
    }

    pub fn with_shadow_policy(mut self, policy: ShadowPolicy) -> Self {
        self.shadow_policy = policy;
        self
    }

    pub fn with_when_clause(mut self, clause: WhenClause) -> Self {
        self.when_clause = clause;
        self
    }

    pub fn with_allow_in_text_input(mut self, allow: bool) -> Self {
        self.allow_in_text_input = allow;
        self
    }

    pub fn with_passthrough_modal(mut self, passthrough: bool) -> Self {
        self.passthrough_modal = passthrough;
        self
    }

    pub fn with_enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeymapSpecError {
    EmptyBindingId,
    EmptyCommandId,
    DuplicateBindingId(String),
    EmptyChordSequence,
    ChordTooLong {
        length: usize,
        max_allowed: usize,
    },
    InvalidKeyCode(String),
    InvalidTimeoutConfig(String),
    EmptyScopeStack,
    NonMonotonicTimestamp {
        previous_ms: u64,
        current_ms: u64,
    },
    UnknownBindingId(String),
    SealedBindingProtected {
        parent_binding_id: String,
        child_binding_id: String,
    },
}

impl KeymapSpecError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::EmptyBindingId => String::from("快捷键绑定标识不能为空"),
            Self::EmptyCommandId => String::from("目标命令标识不能为空"),
            Self::DuplicateBindingId(id) => format!("快捷键绑定标识重复：{}", id),
            Self::EmptyChordSequence => String::from("快捷键和弦序列至少需要包含 1 个按键"),
            Self::ChordTooLong {
                length,
                max_allowed,
            } => format!(
                "快捷键和弦步数超出上限：当前 {} 步，最多允许 {} 步",
                length, max_allowed
            ),
            Self::InvalidKeyCode(reason) => format!("无效的键码配置：{}", reason),
            Self::InvalidTimeoutConfig(reason) => format!("无效的和弦超时配置：{}", reason),
            Self::EmptyScopeStack => String::from("当前激活作用域栈不能为空"),
            Self::NonMonotonicTimestamp {
                previous_ms,
                current_ms,
            } => format!(
                "单调时钟校验失败：当前时间戳 {} 毫秒早于上一事件 {} 毫秒",
                current_ms, previous_ms
            ),
            Self::UnknownBindingId(id) => format!("未找到指定的快捷键绑定标识：{}", id),
            Self::SealedBindingProtected {
                parent_binding_id,
                child_binding_id,
            } => format!(
                "子作用域绑定 '{}' 禁止遮蔽受保护的父级绑定 '{}'",
                child_binding_id, parent_binding_id
            ),
        }
    }
}

impl fmt::Display for KeymapSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl std::error::Error for KeymapSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ConflictSeverity {
    Info,
    Warning,
    Error,
    Critical,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ConflictKind {
    ExactDuplicateSameScope,
    SameScopeLayerOverride,
    PrefixChordAmbiguity,
    ScopeShadowing,
    SealedScopeViolation,
    OsReservedCollision,
    TextInputCaptureHazard,
    VirtualMidiKeyboardCollision,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConflictDiagnostic {
    pub severity: ConflictSeverity,
    pub kind: ConflictKind,
    pub primary_binding_id: String,
    pub secondary_binding_id: Option<String>,
    pub chord_display: String,
    pub scope: ScopeId,
    pub detail_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConflictAuditReport {
    pub platform: PlatformProfile,
    pub total_active_bindings: usize,
    pub diagnostics: Vec<ConflictDiagnostic>,
    pub severity_counts: BTreeMap<ConflictSeverity, usize>,
    pub shadowed_by_map: BTreeMap<String, String>,
    pub prefix_ambiguous_chords: BTreeSet<String>,
    pub fingerprint: String,
}

impl ConflictAuditReport {
    pub fn has_blocking_issues(&self) -> bool {
        let errors = match self.severity_counts.get(&ConflictSeverity::Error) {
            Some(&count) => count,
            None => 0,
        };
        let criticals = match self.severity_counts.get(&ConflictSeverity::Critical) {
            Some(&count) => count,
            None => 0,
        };
        errors > 0 || criticals > 0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChordTimeoutPolicy {
    pub chord_timeout_ms: u64,
    pub ambiguous_prefix_wait_ms: u64,
    pub max_chord_steps: usize,
    pub cancel_key: KeyCode,
}

impl ChordTimeoutPolicy {
    pub fn daw_default() -> Self {
        Self {
            chord_timeout_ms: 1200,
            ambiguous_prefix_wait_ms: 350,
            max_chord_steps: MAX_CHORD_STEPS_LIMIT,
            cancel_key: KeyCode::Escape,
        }
    }

    pub fn validate(&self) -> Result<(), KeymapSpecError> {
        if self.chord_timeout_ms == 0 {
            return Err(KeymapSpecError::InvalidTimeoutConfig(String::from(
                "多键和弦等待超时时长必须大于 0 毫秒",
            )));
        }
        if self.ambiguous_prefix_wait_ms == 0 {
            return Err(KeymapSpecError::InvalidTimeoutConfig(String::from(
                "前缀歧义消解等待时长必须大于 0 毫秒",
            )));
        }
        if self.ambiguous_prefix_wait_ms > self.chord_timeout_ms {
            return Err(KeymapSpecError::InvalidTimeoutConfig(String::from(
                "前缀歧义等待时长不能超过多键和弦总超时时长",
            )));
        }
        if self.max_chord_steps == 0 || self.max_chord_steps > MAX_CHORD_STEPS_LIMIT {
            return Err(KeymapSpecError::InvalidTimeoutConfig(format!(
                "最大和弦步数必须在 1..={} 之间",
                MAX_CHORD_STEPS_LIMIT
            )));
        }
        self.cancel_key.validate()?;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EffectiveBindingEntry {
    pub binding_id: String,
    pub command_id: String,
    pub chord_display: String,
    pub scope: ScopeId,
    pub layer: BindingLayer,
    pub shadowed_binding_ids: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RebindPreview {
    pub candidate_binding_id: String,
    pub allowed: bool,
    pub diagnostics: Vec<ConflictDiagnostic>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeymapRegistry {
    platform: PlatformProfile,
    bindings: BTreeMap<String, KeyBinding>,
}

impl KeymapRegistry {
    pub fn new(platform: PlatformProfile) -> Self {
        Self {
            platform,
            bindings: BTreeMap::new(),
        }
    }

    pub fn platform(&self) -> PlatformProfile {
        self.platform
    }

    pub fn register(&mut self, binding: KeyBinding) -> Result<(), KeymapSpecError> {
        if binding.binding_id.trim().is_empty() {
            return Err(KeymapSpecError::EmptyBindingId);
        }
        if binding.command_id.trim().is_empty() {
            return Err(KeymapSpecError::EmptyCommandId);
        }
        if self.bindings.contains_key(&binding.binding_id) {
            return Err(KeymapSpecError::DuplicateBindingId(binding.binding_id));
        }
        self.bindings.insert(binding.binding_id.clone(), binding);
        Ok(())
    }

    pub fn register_strict_sealed(&mut self, binding: KeyBinding) -> Result<(), KeymapSpecError> {
        let candidate_canonical = binding.chord.canonical(self.platform);
        for existing in self.bindings.values() {
            if !existing.enabled || !binding.enabled {
                continue;
            }
            if existing.chord.canonical(self.platform) != candidate_canonical {
                continue;
            }
            if !existing.when_clause.may_overlap(&binding.when_clause) {
                continue;
            }
            if existing.shadow_policy == ShadowPolicy::SealFromChildOverride
                && existing.scope.is_strict_ancestor_of(binding.scope)
            {
                return Err(KeymapSpecError::SealedBindingProtected {
                    parent_binding_id: existing.binding_id.clone(),
                    child_binding_id: binding.binding_id,
                });
            }
        }
        self.register(binding)
    }

    pub fn remove(&mut self, binding_id: &str) -> Result<KeyBinding, KeymapSpecError> {
        match self.bindings.remove(binding_id) {
            Some(removed) => Ok(removed),
            None => Err(KeymapSpecError::UnknownBindingId(binding_id.to_string())),
        }
    }

    pub fn get(&self, binding_id: &str) -> Option<&KeyBinding> {
        self.bindings.get(binding_id)
    }

    pub fn len(&self) -> usize {
        self.bindings.len()
    }

    pub fn is_empty(&self) -> bool {
        self.bindings.is_empty()
    }

    pub fn audit_conflicts(&self) -> ConflictAuditReport {
        let active: Vec<&KeyBinding> = self.bindings.values().filter(|b| b.enabled).collect();
        let mut diagnostics = Vec::new();
        let mut shadowed_by_map = BTreeMap::new();
        let mut prefix_ambiguous_chords = BTreeSet::new();

        for binding in &active {
            if let Some(first_stroke) = binding.chord.strokes().first() {
                let canonical_first = first_stroke.canonical_pair(self.platform);
                if is_os_reserved_stroke(canonical_first, self.platform) {
                    diagnostics.push(ConflictDiagnostic {
                        severity: ConflictSeverity::Error,
                        kind: ConflictKind::OsReservedCollision,
                        primary_binding_id: binding.binding_id.clone(),
                        secondary_binding_id: None,
                        chord_display: binding.chord.format_for_platform(self.platform),
                        scope: binding.scope,
                        detail_zh: format!(
                            "绑定 '{}' 的按键 '{}' 与当前系统保留快捷键冲突",
                            binding.binding_id,
                            binding.chord.format_for_platform(self.platform)
                        ),
                    });
                }
                if binding.allow_in_text_input
                    && first_stroke.key.is_text_character()
                    && !canonical_first.modifiers.has_non_shift_modifier()
                {
                    diagnostics.push(ConflictDiagnostic {
                        severity: ConflictSeverity::Warning,
                        kind: ConflictKind::TextInputCaptureHazard,
                        primary_binding_id: binding.binding_id.clone(),
                        secondary_binding_id: None,
                        chord_display: binding.chord.format_for_platform(self.platform),
                        scope: binding.scope,
                        detail_zh: format!(
                            "绑定 '{}' 允许在文本输入作用域内触发无功能修饰键的字符键 '{}'，会阻断正常输入",
                            binding.binding_id,
                            binding.chord.format_for_platform(self.platform)
                        ),
                    });
                }
                if binding.chord.len() == 1
                    && first_stroke.key.is_virtual_midi_note_key()
                    && canonical_first.modifiers.is_empty()
                    && !matches!(
                        binding.scope,
                        ScopeId::ModalDialog | ScopeId::TextInputField
                    )
                {
                    diagnostics.push(ConflictDiagnostic {
                        severity: ConflictSeverity::Info,
                        kind: ConflictKind::VirtualMidiKeyboardCollision,
                        primary_binding_id: binding.binding_id.clone(),
                        secondary_binding_id: None,
                        chord_display: binding.chord.format_for_platform(self.platform),
                        scope: binding.scope,
                        detail_zh: format!(
                            "绑定 '{}' 使用单键 '{}'，在启用虚拟 MIDI 琴键模式时将被琴键输入优先截获",
                            binding.binding_id,
                            binding.chord.format_for_platform(self.platform)
                        ),
                    });
                }
            }
        }

        for i in 0..active.len() {
            for j in (i + 1)..active.len() {
                let a = active[i];
                let b = active[j];
                if !a.when_clause.may_overlap(&b.when_clause) {
                    continue;
                }
                let ca = a.chord.canonical(self.platform);
                let cb = b.chord.canonical(self.platform);

                if ca == cb {
                    if a.scope == b.scope {
                        if a.layer == b.layer && a.priority_weight == b.priority_weight {
                            diagnostics.push(ConflictDiagnostic {
                                severity: ConflictSeverity::Error,
                                kind: ConflictKind::ExactDuplicateSameScope,
                                primary_binding_id: a.binding_id.clone(),
                                secondary_binding_id: Some(b.binding_id.clone()),
                                chord_display: a.chord.format_for_platform(self.platform),
                                scope: a.scope,
                                detail_zh: format!(
                                    "作用域 '{}' 同层级存在完全重复的快捷键映射 '{}'：'{}' 与 '{}'",
                                    a.scope.name_zh(),
                                    a.chord.format_for_platform(self.platform),
                                    a.binding_id,
                                    b.binding_id
                                ),
                            });
                        } else {
                            let (winner, loser) =
                                if binding_precedence_key(a) >= binding_precedence_key(b) {
                                    (a, b)
                                } else {
                                    (b, a)
                                };
                            shadowed_by_map
                                .insert(loser.binding_id.clone(), winner.binding_id.clone());
                            diagnostics.push(ConflictDiagnostic {
                                severity: ConflictSeverity::Info,
                                kind: ConflictKind::SameScopeLayerOverride,
                                primary_binding_id: winner.binding_id.clone(),
                                secondary_binding_id: Some(loser.binding_id.clone()),
                                chord_display: winner.chord.format_for_platform(self.platform),
                                scope: winner.scope,
                                detail_zh: format!(
                                    "同作用域 '{}' 内 '{}'（{}）覆盖了 '{}'（{}）的映射 '{}'",
                                    winner.scope.name_zh(),
                                    winner.binding_id,
                                    winner.layer.name_zh(),
                                    loser.binding_id,
                                    loser.layer.name_zh(),
                                    winner.chord.format_for_platform(self.platform)
                                ),
                            });
                        }
                    } else if a.scope.is_strict_ancestor_of(b.scope)
                        || b.scope.is_strict_ancestor_of(a.scope)
                    {
                        let (ancestor, child) = if a.scope.is_strict_ancestor_of(b.scope) {
                            (a, b)
                        } else {
                            (b, a)
                        };
                        if ancestor.shadow_policy == ShadowPolicy::SealFromChildOverride {
                            diagnostics.push(ConflictDiagnostic {
                                severity: ConflictSeverity::Critical,
                                kind: ConflictKind::SealedScopeViolation,
                                primary_binding_id: child.binding_id.clone(),
                                secondary_binding_id: Some(ancestor.binding_id.clone()),
                                chord_display: child.chord.format_for_platform(self.platform),
                                scope: child.scope,
                                detail_zh: format!(
                                    "子作用域 '{}' 的绑定 '{}' 试图遮蔽受保护祖先 '{}' 的绑定 '{}'（快捷键 '{}'）",
                                    child.scope.name_zh(),
                                    child.binding_id,
                                    ancestor.scope.name_zh(),
                                    ancestor.binding_id,
                                    child.chord.format_for_platform(self.platform)
                                ),
                            });
                        } else {
                            shadowed_by_map
                                .insert(ancestor.binding_id.clone(), child.binding_id.clone());
                            diagnostics.push(ConflictDiagnostic {
                                severity: ConflictSeverity::Warning,
                                kind: ConflictKind::ScopeShadowing,
                                primary_binding_id: child.binding_id.clone(),
                                secondary_binding_id: Some(ancestor.binding_id.clone()),
                                chord_display: child.chord.format_for_platform(self.platform),
                                scope: child.scope,
                                detail_zh: format!(
                                    "子作用域 '{}' 的绑定 '{}' 遮蔽了祖先作用域 '{}' 的绑定 '{}'（快捷键 '{}'）",
                                    child.scope.name_zh(),
                                    child.binding_id,
                                    ancestor.scope.name_zh(),
                                    ancestor.binding_id,
                                    child.chord.format_for_platform(self.platform)
                                ),
                            });
                        }
                    }
                } else if (a.chord.is_strict_prefix_of(&b.chord, self.platform)
                    || b.chord.is_strict_prefix_of(&a.chord, self.platform))
                    && scopes_can_coexist(a.scope, b.scope)
                {
                    let (shorter, longer) = if a.chord.len() < b.chord.len() {
                        (a, b)
                    } else {
                        (b, a)
                    };
                    let prefix_label = shorter.chord.format_for_platform(self.platform);
                    prefix_ambiguous_chords.insert(prefix_label.clone());
                    let severity = if shorter.scope == longer.scope {
                        ConflictSeverity::Error
                    } else {
                        ConflictSeverity::Warning
                    };
                    diagnostics.push(ConflictDiagnostic {
                        severity,
                        kind: ConflictKind::PrefixChordAmbiguity,
                        primary_binding_id: shorter.binding_id.clone(),
                        secondary_binding_id: Some(longer.binding_id.clone()),
                        chord_display: longer.chord.format_for_platform(self.platform),
                        scope: longer.scope,
                        detail_zh: format!(
                            "前缀和弦歧义：'{}'（{}，作用域 '{}'）是 '{}'（{}，作用域 '{}'）的严格前缀",
                            shorter.binding_id,
                            prefix_label,
                            shorter.scope.name_zh(),
                            longer.binding_id,
                            longer.chord.format_for_platform(self.platform),
                            longer.scope.name_zh()
                        ),
                    });
                }
            }
        }

        let mut severity_counts = BTreeMap::new();
        for diag in &diagnostics {
            let entry = severity_counts.entry(diag.severity).or_insert(0usize);
            *entry += 1;
        }

        let fingerprint = compute_audit_fingerprint(self.platform, active.len(), &diagnostics);

        ConflictAuditReport {
            platform: self.platform,
            total_active_bindings: active.len(),
            diagnostics,
            severity_counts,
            shadowed_by_map,
            prefix_ambiguous_chords,
            fingerprint,
        }
    }

    pub fn preview_rebind(&self, candidate: KeyBinding) -> Result<RebindPreview, KeymapSpecError> {
        let mut cloned = self.clone();
        let candidate_id = candidate.binding_id.clone();
        cloned.bindings.insert(candidate_id.clone(), candidate);
        let report = cloned.audit_conflicts();
        let relevant: Vec<ConflictDiagnostic> = report
            .diagnostics
            .into_iter()
            .filter(|d| {
                d.primary_binding_id == candidate_id
                    || d.secondary_binding_id.as_deref() == Some(candidate_id.as_str())
            })
            .collect();
        let allowed = !relevant.iter().any(|d| {
            matches!(
                d.severity,
                ConflictSeverity::Error | ConflictSeverity::Critical
            )
        });
        Ok(RebindPreview {
            candidate_binding_id: candidate_id,
            allowed,
            diagnostics: relevant,
        })
    }

    pub fn resolve_effective_bindings(
        &self,
        context: &ActiveContext,
    ) -> Result<Vec<EffectiveBindingEntry>, KeymapSpecError> {
        context.validate()?;
        let mut grouped: BTreeMap<Vec<CanonicalStroke>, Vec<(usize, &KeyBinding)>> =
            BTreeMap::new();

        for binding in self.bindings.values() {
            if !binding.enabled {
                continue;
            }
            if !binding.when_clause.matches(&context.condition_tags) {
                continue;
            }
            if let Some(stack_pos) = effective_stack_position(binding, context, self.platform) {
                let key = binding.chord.canonical(self.platform);
                grouped.entry(key).or_default().push((stack_pos, binding));
            }
        }

        let mut entries = Vec::new();
        for (_chord_key, mut candidates) in grouped {
            sort_context_candidates(&mut candidates);
            if let Some((_, winner)) = candidates.first() {
                let shadowed_ids: Vec<String> = candidates
                    .iter()
                    .skip(1)
                    .map(|(_, b)| b.binding_id.clone())
                    .collect();
                entries.push(EffectiveBindingEntry {
                    binding_id: winner.binding_id.clone(),
                    command_id: winner.command_id.clone(),
                    chord_display: winner.chord.format_for_platform(self.platform),
                    scope: winner.scope,
                    layer: winner.layer,
                    shadowed_binding_ids: shadowed_ids,
                });
            }
        }
        Ok(entries)
    }

    fn collect_matching_candidates(
        &self,
        prefix: &[CanonicalStroke],
        context: &ActiveContext,
    ) -> (Vec<(usize, &KeyBinding)>, Vec<(usize, &KeyBinding)>) {
        let mut exact = Vec::new();
        let mut longer = Vec::new();

        for binding in self.bindings.values() {
            if !binding.enabled {
                continue;
            }
            if !binding.when_clause.matches(&context.condition_tags) {
                continue;
            }
            let Some(stack_pos) = effective_stack_position(binding, context, self.platform) else {
                continue;
            };
            let canonical = binding.chord.canonical(self.platform);
            if canonical.as_slice() == prefix {
                exact.push((stack_pos, binding));
            } else if canonical.len() > prefix.len() && canonical.starts_with(prefix) {
                longer.push((stack_pos, binding));
            }
        }

        sort_context_candidates(&mut exact);
        sort_context_candidates(&mut longer);
        (exact, longer)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChordDispatchOutcome {
    Matched {
        binding_id: String,
        command_id: String,
        resolved_scope: ScopeId,
        shadowed_binding_ids: Vec<String>,
        passthrough_commands: Vec<String>,
    },
    PendingPrefix {
        buffered_steps: usize,
        candidate_binding_ids: Vec<String>,
        deadline_ms: u64,
        immediate_fallback_binding_id: Option<String>,
    },
    TimeoutFallbackMatched {
        binding_id: String,
        command_id: String,
        resolved_scope: ScopeId,
    },
    Cancelled {
        reason_zh: String,
    },
    BlockedByBarrier {
        barrier_scope: ScopeId,
        reason_zh: String,
    },
    Unmatched,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct PendingFallback {
    binding_id: String,
    command_id: String,
    resolved_scope: ScopeId,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChordStateMachine {
    policy: ChordTimeoutPolicy,
    buffer: Vec<CanonicalStroke>,
    pending_deadline_ms: Option<u64>,
    pending_fallback: Option<PendingFallback>,
    last_timestamp_ms: Option<u64>,
}

impl ChordStateMachine {
    pub fn new(policy: ChordTimeoutPolicy) -> Result<Self, KeymapSpecError> {
        policy.validate()?;
        Ok(Self {
            policy,
            buffer: Vec::new(),
            pending_deadline_ms: None,
            pending_fallback: None,
            last_timestamp_ms: None,
        })
    }

    pub fn policy(&self) -> ChordTimeoutPolicy {
        self.policy
    }

    pub fn pending_buffer(&self) -> &[CanonicalStroke] {
        &self.buffer
    }

    pub fn reset(&mut self) {
        self.buffer.clear();
        self.pending_deadline_ms = None;
        self.pending_fallback = None;
    }

    pub fn tick_timeout(
        &mut self,
        now_ms: u64,
    ) -> Result<Option<ChordDispatchOutcome>, KeymapSpecError> {
        self.check_monotonic(now_ms)?;
        let Some(deadline) = self.pending_deadline_ms else {
            return Ok(None);
        };
        if now_ms < deadline {
            return Ok(None);
        }
        let fallback = self.pending_fallback.take();
        self.buffer.clear();
        self.pending_deadline_ms = None;
        match fallback {
            Some(fb) => Ok(Some(ChordDispatchOutcome::TimeoutFallbackMatched {
                binding_id: fb.binding_id,
                command_id: fb.command_id,
                resolved_scope: fb.resolved_scope,
            })),
            None => Ok(Some(ChordDispatchOutcome::Cancelled {
                reason_zh: String::from("多键和弦等待后续按键超时，已自动重置输入缓冲"),
            })),
        }
    }

    pub fn feed_keystroke(
        &mut self,
        registry: &KeymapRegistry,
        stroke: KeyStroke,
        timestamp_ms: u64,
        context: &ActiveContext,
    ) -> Result<ChordDispatchOutcome, KeymapSpecError> {
        context.validate()?;
        let valid_key = stroke.key.validate()?;
        self.check_monotonic(timestamp_ms)?;

        if let Some(deadline) = self.pending_deadline_ms
            && timestamp_ms >= deadline
        {
            self.reset();
        }

        let canonical = KeyStroke {
            modifiers: stroke.modifiers,
            key: valid_key,
            repeat_policy: stroke.repeat_policy,
        }
        .canonical_pair(registry.platform());

        if !self.buffer.is_empty()
            && canonical.modifiers.is_empty()
            && canonical.key == self.policy.cancel_key
        {
            self.reset();
            return Ok(ChordDispatchOutcome::Cancelled {
                reason_zh: String::from("用户按下取消键，已中止当前多键和弦输入"),
            });
        }

        if self.buffer.is_empty()
            && let Some(barrier_outcome) =
                check_input_barrier(canonical, context, registry, self.policy.cancel_key)
        {
            return Ok(barrier_outcome);
        }

        if self.buffer.len() >= self.policy.max_chord_steps {
            self.reset();
        }

        self.buffer.push(canonical);
        let (exact, longer) = registry.collect_matching_candidates(&self.buffer, context);

        if !longer.is_empty() {
            let candidate_ids: Vec<String> =
                longer.iter().map(|(_, b)| b.binding_id.clone()).collect();
            let (wait_ms, fallback_opt) = if let Some((_, exact_winner)) = exact.first() {
                (
                    self.policy.ambiguous_prefix_wait_ms,
                    Some(PendingFallback {
                        binding_id: exact_winner.binding_id.clone(),
                        command_id: exact_winner.command_id.clone(),
                        resolved_scope: exact_winner.scope,
                    }),
                )
            } else {
                (self.policy.chord_timeout_ms, None)
            };
            let deadline_ms = timestamp_ms.saturating_add(wait_ms);
            let immediate_fallback_binding_id =
                fallback_opt.as_ref().map(|fb| fb.binding_id.clone());
            self.pending_deadline_ms = Some(deadline_ms);
            self.pending_fallback = fallback_opt;
            return Ok(ChordDispatchOutcome::PendingPrefix {
                buffered_steps: self.buffer.len(),
                candidate_binding_ids: candidate_ids,
                deadline_ms,
                immediate_fallback_binding_id,
            });
        }

        if let Some((_, winner)) = exact.first() {
            let mut shadowed_binding_ids = Vec::new();
            let mut passthrough_commands = Vec::new();
            let mut allow_passthrough = winner.shadow_policy == ShadowPolicy::PassthroughToParent;

            for (_, other) in exact.iter().skip(1) {
                if allow_passthrough && other.scope != winner.scope {
                    passthrough_commands.push(other.command_id.clone());
                    if other.shadow_policy != ShadowPolicy::PassthroughToParent {
                        allow_passthrough = false;
                    }
                } else {
                    shadowed_binding_ids.push(other.binding_id.clone());
                }
            }

            let outcome = ChordDispatchOutcome::Matched {
                binding_id: winner.binding_id.clone(),
                command_id: winner.command_id.clone(),
                resolved_scope: winner.scope,
                shadowed_binding_ids,
                passthrough_commands,
            };
            self.reset();
            return Ok(outcome);
        }

        if self.buffer.len() > 1 {
            self.reset();
            return Ok(ChordDispatchOutcome::Cancelled {
                reason_zh: String::from("后续按键未匹配任何多键和弦，已重置输入缓冲"),
            });
        }

        self.reset();
        Ok(ChordDispatchOutcome::Unmatched)
    }

    fn check_monotonic(&mut self, current_ms: u64) -> Result<(), KeymapSpecError> {
        if let Some(prev) = self.last_timestamp_ms
            && current_ms < prev
        {
            return Err(KeymapSpecError::NonMonotonicTimestamp {
                previous_ms: prev,
                current_ms,
            });
        }
        self.last_timestamp_ms = Some(current_ms);
        Ok(())
    }
}

fn binding_precedence_key(binding: &KeyBinding) -> (BindingLayer, u16) {
    (binding.layer, binding.priority_weight)
}

fn sort_context_candidates(candidates: &mut Vec<(usize, &KeyBinding)>) {
    candidates.sort_by(|(pos_a, ba), (pos_b, bb)| {
        let a_sealed_ancestor = ba.shadow_policy == ShadowPolicy::SealFromChildOverride
            && ba.scope.is_strict_ancestor_of(bb.scope);
        let b_sealed_ancestor = bb.shadow_policy == ShadowPolicy::SealFromChildOverride
            && bb.scope.is_strict_ancestor_of(ba.scope);
        if a_sealed_ancestor && !b_sealed_ancestor {
            return std::cmp::Ordering::Less;
        }
        if b_sealed_ancestor && !a_sealed_ancestor {
            return std::cmp::Ordering::Greater;
        }
        pos_a
            .cmp(pos_b)
            .then_with(|| bb.layer.cmp(&ba.layer))
            .then_with(|| bb.priority_weight.cmp(&ba.priority_weight))
            .then_with(|| ba.binding_id.cmp(&bb.binding_id))
    });
}

fn effective_stack_position(
    binding: &KeyBinding,
    context: &ActiveContext,
    platform: PlatformProfile,
) -> Option<usize> {
    let pos = context
        .scope_stack
        .iter()
        .position(|&s| s == binding.scope)?;

    for &inner_scope in &context.scope_stack[..pos] {
        if inner_scope == ScopeId::ModalDialog && !binding.passthrough_modal {
            return None;
        }
        if inner_scope == ScopeId::TextInputField {
            if !binding.allow_in_text_input {
                return None;
            }
            if let Some(first) = binding.chord.strokes().first() {
                let canonical = first.canonical_pair(platform);
                if first.key.is_text_character() && !canonical.modifiers.has_non_shift_modifier() {
                    return None;
                }
            }
        }
    }

    Some(pos)
}

fn check_input_barrier(
    canonical: CanonicalStroke,
    context: &ActiveContext,
    registry: &KeymapRegistry,
    cancel_key: KeyCode,
) -> Option<ChordDispatchOutcome> {
    if let Some(innermost) = context.innermost_scope() {
        if innermost.captures_plain_text()
            && canonical.key.is_text_character()
            && !canonical.modifiers.has_non_shift_modifier()
        {
            return Some(ChordDispatchOutcome::BlockedByBarrier {
                barrier_scope: ScopeId::TextInputField,
                reason_zh: String::from("文本输入作用域已拦截普通字符键，禁止触发宿主快捷键"),
            });
        }
        if innermost == ScopeId::ModalDialog && canonical.key != cancel_key {
            let (exact, longer) = registry.collect_matching_candidates(&[canonical], context);
            if exact.is_empty() && longer.is_empty() {
                return Some(ChordDispatchOutcome::BlockedByBarrier {
                    barrier_scope: ScopeId::ModalDialog,
                    reason_zh: String::from("模态对话框隔离作用域已阻断底层窗口快捷键派发"),
                });
            }
        }
    }
    if context.virtual_midi_keyboard_active
        && canonical.modifiers.is_empty()
        && canonical.key.is_virtual_midi_note_key()
        && !matches!(
            context.innermost_scope(),
            Some(ScopeId::ModalDialog | ScopeId::TextInputField)
        )
    {
        return Some(ChordDispatchOutcome::BlockedByBarrier {
            barrier_scope: match context.innermost_scope() {
                Some(scope) => scope,
                None => ScopeId::Global,
            },
            reason_zh: String::from("虚拟 MIDI 琴键模式已优先截获字母演奏键"),
        });
    }
    None
}

fn scopes_can_coexist(a: ScopeId, b: ScopeId) -> bool {
    a == b || a.is_strict_ancestor_of(b) || b.is_strict_ancestor_of(a)
}

fn is_os_reserved_stroke(stroke: CanonicalStroke, platform: PlatformProfile) -> bool {
    let mods = stroke.modifiers;
    match platform {
        PlatformProfile::Windows => {
            (mods == ModifierMask::alt() && stroke.key == KeyCode::Function(4))
                || (mods == ModifierMask::alt() && stroke.key == KeyCode::Tab)
                || (mods == ModifierMask::ctrl().combine(ModifierMask::alt())
                    && stroke.key == KeyCode::Delete)
        }
        PlatformProfile::MacOs => {
            (mods == ModifierMask::meta() && stroke.key == KeyCode::Letter('Q'))
                || (mods == ModifierMask::meta() && stroke.key == KeyCode::Letter('H'))
                || (mods == ModifierMask::meta() && stroke.key == KeyCode::Tab)
        }
        PlatformProfile::Linux => {
            (mods == ModifierMask::alt() && stroke.key == KeyCode::Function(4))
                || (mods == ModifierMask::alt() && stroke.key == KeyCode::Tab)
        }
    }
}

fn fnv1a_update(mut hash: u64, bytes: &[u8]) -> u64 {
    for &b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(FNV1A_PRIME);
    }
    hash
}

fn compute_audit_fingerprint(
    platform: PlatformProfile,
    active_count: usize,
    diagnostics: &[ConflictDiagnostic],
) -> String {
    let mut h = FNV1A_OFFSET_BASIS;
    h = fnv1a_update(h, &[platform as u8]);
    h = fnv1a_update(h, &(active_count as u64).to_le_bytes());
    for diag in diagnostics {
        h = fnv1a_update(h, &[diag.severity as u8, diag.kind as u8, diag.scope as u8]);
        h = fnv1a_update(h, diag.primary_binding_id.as_bytes());
        if let Some(sec) = &diag.secondary_binding_id {
            h = fnv1a_update(h, sec.as_bytes());
        }
        h = fnv1a_update(h, diag.chord_display.as_bytes());
    }
    format!("keymap-audit-v1:{:016x}", h)
}

#[cfg(test)]
mod tests;
