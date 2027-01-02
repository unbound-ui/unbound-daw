use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum KeybindingError {
    InvalidCommandId(String),
    InvalidContextId(String),
    InvalidChord(String),
    EmptyChordSequence,
    ChordTooLong { actual: usize, max_allowed: usize },
    DuplicateBindingId(String),
    BindingNotFound(String),
    UnknownContext(String),
    ContextCycleDetected { context_id: String },
    InvalidTimeoutMs(u64),
    InvalidMaxStrokes(usize),
    InvalidWhenExpr(String),
    UnresolvableConflict { context_id: String, summary: String },
    SerializationError(String),
}

impl fmt::Display for KeybindingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidCommandId(id) => write!(f, "无效的命令标识：{}", id),
            Self::InvalidContextId(id) => write!(f, "无效的上下文标识：{}", id),
            Self::InvalidChord(raw) => write!(f, "无效的快捷键和弦定义：{}", raw),
            Self::EmptyChordSequence => write!(f, "快捷键和弦序列不能为空"),
            Self::ChordTooLong {
                actual,
                max_allowed,
            } => write!(
                f,
                "快捷键和弦长度超出上限：当前 {} 击，允许最多 {} 击",
                actual, max_allowed
            ),
            Self::DuplicateBindingId(id) => write!(f, "快捷键绑定标识重复：{}", id),
            Self::BindingNotFound(id) => write!(f, "未找到指定的快捷键绑定：{}", id),
            Self::UnknownContext(id) => write!(f, "未注册的宿主上下文：{}", id),
            Self::ContextCycleDetected { context_id } => {
                write!(f, "检测到宿主上下文继承环路：{}", context_id)
            }
            Self::InvalidTimeoutMs(ms) => {
                write!(
                    f,
                    "和弦等待超时时间非法：{} 毫秒，有效范围为 50 至 10000 毫秒",
                    ms
                )
            }
            Self::InvalidMaxStrokes(limit) => {
                write!(f, "最大和弦击键数非法：{}，有效范围为 1 至 8", limit)
            }
            Self::InvalidWhenExpr(expr) => write!(f, "无效的条件表达式：{}", expr),
            Self::UnresolvableConflict {
                context_id,
                summary,
            } => write!(
                f,
                "上下文 {} 存在无法自动消解的冲突：{}",
                context_id, summary
            ),
            Self::SerializationError(detail) => write!(f, "配置序列化或反序列化失败：{}", detail),
        }
    }
}

impl Error for KeybindingError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PlatformProfile {
    Windows,
    MacOs,
    Linux,
}

impl PlatformProfile {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Windows => "windows",
            Self::MacOs => "macos",
            Self::Linux => "linux",
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Windows => "Windows",
            Self::MacOs => "macOS",
            Self::Linux => "Linux",
        }
    }

    pub fn primary_modifier_name(self) -> &'static str {
        match self {
            Self::MacOs => "Meta",
            Self::Windows | Self::Linux => "Ctrl",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum KeyCode {
    Alpha(char),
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
    Comma,
    Period,
    Slash,
    Semicolon,
    Quote,
    BracketLeft,
    BracketRight,
    Backslash,
    Minus,
    Equal,
    Backquote,
    NumpadDigit(u8),
    NumpadPlus,
    NumpadMinus,
    NumpadMultiply,
    NumpadDivide,
    NumpadEnter,
    MediaPlayPause,
    MediaStop,
    MediaNext,
    MediaPrev,
}

impl KeyCode {
    pub fn parse_token(raw: &str) -> Result<Self, KeybindingError> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err(KeybindingError::InvalidChord(String::from("键名不能为空")));
        }
        let lower = trimmed.to_ascii_lowercase();
        let key = match lower.as_str() {
            "space" | "spacebar" => Self::Space,
            "enter" | "return" => Self::Enter,
            "esc" | "escape" => Self::Escape,
            "tab" => Self::Tab,
            "backspace" | "bksp" => Self::Backspace,
            "del" | "delete" => Self::Delete,
            "ins" | "insert" => Self::Insert,
            "home" => Self::Home,
            "end" => Self::End,
            "pageup" | "pgup" => Self::PageUp,
            "pagedown" | "pgdn" => Self::PageDown,
            "up" | "arrowup" => Self::ArrowUp,
            "down" | "arrowdown" => Self::ArrowDown,
            "left" | "arrowleft" => Self::ArrowLeft,
            "right" | "arrowright" => Self::ArrowRight,
            "," | "comma" => Self::Comma,
            "." | "period" => Self::Period,
            "/" | "slash" => Self::Slash,
            ";" | "semicolon" => Self::Semicolon,
            "'" | "quote" => Self::Quote,
            "[" | "bracketleft" => Self::BracketLeft,
            "]" | "bracketright" => Self::BracketRight,
            "\\" | "backslash" => Self::Backslash,
            "-" | "minus" => Self::Minus,
            "=" | "equal" => Self::Equal,
            "`" | "backquote" => Self::Backquote,
            "numpadplus" | "num+" => Self::NumpadPlus,
            "numpadminus" | "num-" => Self::NumpadMinus,
            "numpadmultiply" | "num*" => Self::NumpadMultiply,
            "numpaddivide" | "num/" => Self::NumpadDivide,
            "numpadenter" | "numenter" => Self::NumpadEnter,
            "mediaplaypause" => Self::MediaPlayPause,
            "mediastop" => Self::MediaStop,
            "medianext" => Self::MediaNext,
            "mediaprev" => Self::MediaPrev,
            _ => {
                if lower.len() == 1 {
                    let mut chars = lower.chars();
                    if let Some(ch) = chars.next() {
                        if ch.is_ascii_alphabetic() {
                            return Ok(Self::Alpha(ch.to_ascii_uppercase()));
                        }
                        if ch.is_ascii_digit() {
                            return Ok(Self::Digit((ch as u8) - b'0'));
                        }
                    }
                    return Err(KeybindingError::InvalidChord(format!(
                        "无法识别的键名：{}",
                        raw
                    )));
                }
                if let Some(rest) = lower.strip_prefix('f') {
                    if let Ok(num) = rest.parse::<u8>()
                        && (1..=24).contains(&num)
                    {
                        return Ok(Self::Function(num));
                    }
                }
                if let Some(rest) = lower.strip_prefix("numpad") {
                    if rest.len() == 1 {
                        let byte = rest.as_bytes()[0];
                        if byte.is_ascii_digit() {
                            return Ok(Self::NumpadDigit(byte - b'0'));
                        }
                    }
                }
                return Err(KeybindingError::InvalidChord(format!(
                    "无法识别的键名：{}",
                    raw
                )));
            }
        };
        Ok(key)
    }

    pub fn canonical_string(self) -> String {
        match self {
            Self::Alpha(ch) => ch.to_ascii_uppercase().to_string(),
            Self::Digit(d) => d.to_string(),
            Self::Function(n) => format!("F{}", n),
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
            Self::ArrowUp => String::from("ArrowUp"),
            Self::ArrowDown => String::from("ArrowDown"),
            Self::ArrowLeft => String::from("ArrowLeft"),
            Self::ArrowRight => String::from("ArrowRight"),
            Self::Comma => String::from("Comma"),
            Self::Period => String::from("Period"),
            Self::Slash => String::from("Slash"),
            Self::Semicolon => String::from("Semicolon"),
            Self::Quote => String::from("Quote"),
            Self::BracketLeft => String::from("BracketLeft"),
            Self::BracketRight => String::from("BracketRight"),
            Self::Backslash => String::from("Backslash"),
            Self::Minus => String::from("Minus"),
            Self::Equal => String::from("Equal"),
            Self::Backquote => String::from("Backquote"),
            Self::NumpadDigit(d) => format!("Numpad{}", d),
            Self::NumpadPlus => String::from("NumpadPlus"),
            Self::NumpadMinus => String::from("NumpadMinus"),
            Self::NumpadMultiply => String::from("NumpadMultiply"),
            Self::NumpadDivide => String::from("NumpadDivide"),
            Self::NumpadEnter => String::from("NumpadEnter"),
            Self::MediaPlayPause => String::from("MediaPlayPause"),
            Self::MediaStop => String::from("MediaStop"),
            Self::MediaNext => String::from("MediaNext"),
            Self::MediaPrev => String::from("MediaPrev"),
        }
    }

    pub fn is_printable_base(self) -> bool {
        matches!(
            self,
            Self::Alpha(_)
                | Self::Digit(_)
                | Self::Space
                | Self::Comma
                | Self::Period
                | Self::Slash
                | Self::Semicolon
                | Self::Quote
                | Self::BracketLeft
                | Self::BracketRight
                | Self::Backslash
                | Self::Minus
                | Self::Equal
                | Self::Backquote
                | Self::NumpadDigit(_)
                | Self::NumpadPlus
                | Self::NumpadMinus
                | Self::NumpadMultiply
                | Self::NumpadDivide
        )
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Modifiers {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub meta: bool,
}

impl Modifiers {
    pub fn none() -> Self {
        Self::default()
    }

    pub fn from_bits(bits: u8) -> Self {
        Self {
            ctrl: (bits & 0x01) != 0,
            alt: (bits & 0x02) != 0,
            shift: (bits & 0x04) != 0,
            meta: (bits & 0x08) != 0,
        }
    }

    pub fn to_bits(self) -> u8 {
        let mut bits = 0u8;
        if self.ctrl {
            bits |= 0x01;
        }
        if self.alt {
            bits |= 0x02;
        }
        if self.shift {
            bits |= 0x04;
        }
        if self.meta {
            bits |= 0x08;
        }
        bits
    }

    pub fn is_empty(self) -> bool {
        self.to_bits() == 0
    }

    pub fn has_shortcut_modifier(self) -> bool {
        self.ctrl || self.alt || self.meta
    }

    pub fn count(self) -> usize {
        self.to_bits().count_ones() as usize
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct KeyStroke {
    pub modifiers: Modifiers,
    pub key: KeyCode,
    pub repeat: bool,
}

impl KeyStroke {
    pub fn new(modifiers: Modifiers, key: KeyCode) -> Self {
        Self {
            modifiers,
            key,
            repeat: false,
        }
    }

    pub fn with_repeat(mut self, repeat: bool) -> Self {
        self.repeat = repeat;
        self
    }

    pub fn parse_for_platform(
        raw: &str,
        platform: PlatformProfile,
    ) -> Result<Self, KeybindingError> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err(KeybindingError::InvalidChord(String::from(
                "按键组合不能为空",
            )));
        }
        let mut modifiers = Modifiers::none();
        let mut key_part: Option<KeyCode> = None;

        for token in trimmed.split('+') {
            let part = token.trim();
            if part.is_empty() {
                return Err(KeybindingError::InvalidChord(format!(
                    "快捷键包含空分隔项：{}",
                    raw
                )));
            }
            let lower = part.to_ascii_lowercase();
            match lower.as_str() {
                "ctrl" | "control" => modifiers.ctrl = true,
                "alt" | "option" | "opt" => modifiers.alt = true,
                "shift" => modifiers.shift = true,
                "meta" | "cmd" | "command" | "super" | "win" => modifiers.meta = true,
                "primary" | "accel" => match platform {
                    PlatformProfile::MacOs => modifiers.meta = true,
                    PlatformProfile::Windows | PlatformProfile::Linux => modifiers.ctrl = true,
                },
                _ => {
                    if key_part.is_some() {
                        return Err(KeybindingError::InvalidChord(format!(
                            "单次按键组合只能包含一个主键：{}",
                            raw
                        )));
                    }
                    key_part = Some(KeyCode::parse_token(part)?);
                }
            }
        }

        let key = key_part
            .ok_or_else(|| KeybindingError::InvalidChord(format!("按键组合缺少主键：{}", raw)))?;
        Ok(Self::new(modifiers, key))
    }

    pub fn canonical_string(self) -> String {
        let mut parts: Vec<String> = Vec::with_capacity(5);
        if self.modifiers.ctrl {
            parts.push(String::from("Ctrl"));
        }
        if self.modifiers.alt {
            parts.push(String::from("Alt"));
        }
        if self.modifiers.shift {
            parts.push(String::from("Shift"));
        }
        if self.modifiers.meta {
            parts.push(String::from("Meta"));
        }
        parts.push(self.key.canonical_string());
        parts.join("+")
    }

    pub fn matches_ignoring_repeat(self, other: Self) -> bool {
        self.modifiers == other.modifiers && self.key == other.key
    }

    pub fn is_printable_text_candidate(self) -> bool {
        self.key.is_printable_base() && !self.modifiers.has_shortcut_modifier()
    }
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct KeyChord {
    strokes: Vec<KeyStroke>,
}

impl KeyChord {
    pub fn from_strokes(
        strokes: Vec<KeyStroke>,
        max_strokes: usize,
    ) -> Result<Self, KeybindingError> {
        if strokes.is_empty() {
            return Err(KeybindingError::EmptyChordSequence);
        }
        if strokes.len() > max_strokes {
            return Err(KeybindingError::ChordTooLong {
                actual: strokes.len(),
                max_allowed: max_strokes,
            });
        }
        let normalized: Vec<KeyStroke> = strokes
            .into_iter()
            .map(|s| KeyStroke::new(s.modifiers, s.key))
            .collect();
        Ok(Self {
            strokes: normalized,
        })
    }

    pub fn parse(
        raw: &str,
        platform: PlatformProfile,
        max_strokes: usize,
    ) -> Result<Self, KeybindingError> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err(KeybindingError::EmptyChordSequence);
        }
        let mut strokes = Vec::new();
        for segment in trimmed.split_whitespace() {
            strokes.push(KeyStroke::parse_for_platform(segment, platform)?);
        }
        Self::from_strokes(strokes, max_strokes)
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

    pub fn is_prefix_of(&self, other: &Self) -> bool {
        if self.strokes.len() >= other.strokes.len() {
            return false;
        }
        self.strokes
            .iter()
            .zip(other.strokes.iter())
            .all(|(a, b)| a.matches_ignoring_repeat(*b))
    }

    pub fn matches_slice(&self, seq: &[KeyStroke]) -> bool {
        if self.strokes.len() != seq.len() {
            return false;
        }
        self.strokes
            .iter()
            .zip(seq.iter())
            .all(|(a, b)| a.matches_ignoring_repeat(*b))
    }

    pub fn is_prefix_match(&self, prefix: &[KeyStroke]) -> bool {
        if prefix.len() >= self.strokes.len() {
            return false;
        }
        self.strokes
            .iter()
            .zip(prefix.iter())
            .all(|(a, b)| a.matches_ignoring_repeat(*b))
    }

    pub fn canonical_string(&self) -> String {
        self.strokes
            .iter()
            .map(|s| s.canonical_string())
            .collect::<Vec<String>>()
            .join(" ")
    }
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ContextScope {
    Global,
    Arrangement,
    PianoRoll,
    Mixer,
    AudioEditor,
    PluginRack,
    Browser,
    TextInput,
    ModalDialog,
    TransportBar,
    Custom(String),
}

impl ContextScope {
    pub fn as_str(&self) -> &str {
        match self {
            Self::Global => "global",
            Self::Arrangement => "arrangement",
            Self::PianoRoll => "piano_roll",
            Self::Mixer => "mixer",
            Self::AudioEditor => "audio_editor",
            Self::PluginRack => "plugin_rack",
            Self::Browser => "browser",
            Self::TextInput => "text_input",
            Self::ModalDialog => "modal_dialog",
            Self::TransportBar => "transport_bar",
            Self::Custom(name) => name.as_str(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ContextNode {
    pub id: String,
    pub parent: Option<String>,
    pub scope: ContextScope,
    pub priority_tier: u16,
    pub label_zh: String,
}

impl ContextNode {
    pub fn new(
        id: impl Into<String>,
        parent: Option<String>,
        scope: ContextScope,
        priority_tier: u16,
        label_zh: impl Into<String>,
    ) -> Result<Self, KeybindingError> {
        let id_str = id.into();
        validate_identifier(&id_str, true)?;
        if let Some(ref p) = parent {
            validate_identifier(p, true)?;
        }
        Ok(Self {
            id: id_str,
            parent,
            scope,
            priority_tier,
            label_zh: label_zh.into(),
        })
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ContextRegistry {
    nodes: BTreeMap<String, ContextNode>,
}

impl ContextRegistry {
    pub fn new() -> Self {
        Self {
            nodes: BTreeMap::new(),
        }
    }

    pub fn register(&mut self, node: ContextNode) -> Result<(), KeybindingError> {
        validate_identifier(&node.id, true)?;
        if let Some(ref parent_id) = node.parent {
            if parent_id == &node.id {
                return Err(KeybindingError::ContextCycleDetected {
                    context_id: node.id,
                });
            }
            if !self.nodes.contains_key(parent_id) {
                return Err(KeybindingError::UnknownContext(parent_id.clone()));
            }
        }
        self.nodes.insert(node.id.clone(), node);
        self.detect_cycles()?;
        Ok(())
    }

    pub fn get(&self, id: &str) -> Option<&ContextNode> {
        self.nodes.get(id)
    }

    pub fn contains(&self, id: &str) -> bool {
        self.nodes.contains_key(id)
    }

    pub fn all_ids(&self) -> Vec<String> {
        self.nodes.keys().cloned().collect()
    }

    pub fn len(&self) -> usize {
        self.nodes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }

    pub fn detect_cycles(&self) -> Result<(), KeybindingError> {
        for start in self.nodes.keys() {
            let mut visited = BTreeSet::new();
            let mut cursor = Some(start.as_str());
            while let Some(current) = cursor {
                if !visited.insert(current) {
                    return Err(KeybindingError::ContextCycleDetected {
                        context_id: current.to_string(),
                    });
                }
                cursor = self.nodes.get(current).and_then(|n| n.parent.as_deref());
            }
        }
        Ok(())
    }

    pub fn resolve_chain(&self, context_id: &str) -> Result<Vec<String>, KeybindingError> {
        if !self.nodes.contains_key(context_id) {
            return Err(KeybindingError::UnknownContext(context_id.to_string()));
        }
        let mut chain = Vec::new();
        let mut visited = BTreeSet::new();
        let mut cursor = Some(context_id);
        while let Some(current) = cursor {
            if !visited.insert(current) {
                return Err(KeybindingError::ContextCycleDetected {
                    context_id: current.to_string(),
                });
            }
            chain.push(current.to_string());
            cursor = self.nodes.get(current).and_then(|n| n.parent.as_deref());
        }
        Ok(chain)
    }

    pub fn inheritance_distance(&self, active_context: &str, rule_context: &str) -> Option<usize> {
        let chain = self.resolve_chain(active_context).ok()?;
        chain.iter().position(|id| id == rule_context)
    }

    pub fn is_same_or_ancestor(&self, ancestor: &str, candidate: &str) -> bool {
        if let Ok(chain) = self.resolve_chain(candidate) {
            return chain.iter().any(|id| id == ancestor);
        }
        false
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ContextState {
    pub active_context: String,
    pub flags: BTreeSet<String>,
    pub vars: BTreeMap<String, String>,
    pub text_input_focused: bool,
    pub modal_active: bool,
    pub recording: bool,
}

impl ContextState {
    pub fn new(active_context: impl Into<String>) -> Self {
        Self {
            active_context: active_context.into(),
            flags: BTreeSet::new(),
            vars: BTreeMap::new(),
            text_input_focused: false,
            modal_active: false,
            recording: false,
        }
    }

    pub fn with_flag(mut self, flag: impl Into<String>) -> Self {
        self.flags.insert(flag.into());
        self
    }

    pub fn with_var(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.vars.insert(key.into(), value.into());
        self
    }

    pub fn with_text_input_focused(mut self, focused: bool) -> Self {
        self.text_input_focused = focused;
        self
    }

    pub fn with_modal_active(mut self, active: bool) -> Self {
        self.modal_active = active;
        self
    }

    pub fn with_recording(mut self, recording: bool) -> Self {
        self.recording = recording;
        self
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WhenExpr {
    Always,
    Flag(String),
    Eq { key: String, value: String },
    Not(Box<WhenExpr>),
    And(Vec<WhenExpr>),
    Or(Vec<WhenExpr>),
}

impl WhenExpr {
    pub fn eval(&self, state: &ContextState) -> bool {
        match self {
            Self::Always => true,
            Self::Flag(name) => match name.as_str() {
                "text_input_focused" => state.text_input_focused,
                "modal_active" => state.modal_active,
                "recording" => state.recording,
                _ => state.flags.contains(name),
            },
            Self::Eq { key, value } => match state.vars.get(key) {
                Some(actual) => actual == value,
                None => false,
            },
            Self::Not(inner) => !inner.eval(state),
            Self::And(items) => items.iter().all(|item| item.eval(state)),
            Self::Or(items) => items.iter().any(|item| item.eval(state)),
        }
    }

    pub fn specificity_score(&self) -> u32 {
        match self {
            Self::Always => 0,
            Self::Flag(_) => 2,
            Self::Eq { .. } => 3,
            Self::Not(inner) => 1 + inner.specificity_score(),
            Self::And(items) => items.iter().map(Self::specificity_score).sum(),
            Self::Or(items) => match items.iter().map(Self::specificity_score).max() {
                Some(score) => score,
                None => 0,
            },
        }
    }

    pub fn collect_keys(&self, out: &mut BTreeSet<String>) {
        match self {
            Self::Always => {}
            Self::Flag(name) => {
                out.insert(name.clone());
            }
            Self::Eq { key, .. } => {
                out.insert(key.clone());
            }
            Self::Not(inner) => inner.collect_keys(out),
            Self::And(items) | Self::Or(items) => {
                for item in items {
                    item.collect_keys(out);
                }
            }
        }
    }

    pub fn canonical_string(&self) -> String {
        match self {
            Self::Always => String::from("always"),
            Self::Flag(name) => name.clone(),
            Self::Eq { key, value } => format!("{}=='{}'", key, value),
            Self::Not(inner) => match inner.as_ref() {
                Self::And(_) | Self::Or(_) => format!("!({})", inner.canonical_string()),
                _ => format!("!{}", inner.canonical_string()),
            },
            Self::And(items) => items
                .iter()
                .map(Self::canonical_string)
                .collect::<Vec<String>>()
                .join(" && "),
            Self::Or(items) => items
                .iter()
                .map(Self::canonical_string)
                .collect::<Vec<String>>()
                .join(" || "),
        }
    }

    pub fn is_mutually_exclusive_with(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Not(a), b) if a.as_ref() == b => true,
            (a, Self::Not(b)) if b.as_ref() == a => true,
            (Self::Eq { key: ka, value: va }, Self::Eq { key: kb, value: vb })
                if ka == kb && va != vb =>
            {
                true
            }
            (Self::And(items_a), b) => items_a
                .iter()
                .any(|item| item.is_mutually_exclusive_with(b)),
            (a, Self::And(items_b)) => items_b
                .iter()
                .any(|item| a.is_mutually_exclusive_with(item)),
            _ => false,
        }
    }

    pub fn parse(raw: &str) -> Result<Self, KeybindingError> {
        let trimmed = raw.trim();
        if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("always") {
            return Ok(Self::Always);
        }
        let tokens = tokenize_when(trimmed)?;
        let mut parser = WhenParser { tokens, pos: 0 };
        let expr = parser.parse_or()?;
        if parser.pos != parser.tokens.len() {
            return Err(KeybindingError::InvalidWhenExpr(format!(
                "表达式末尾存在多余符号：{}",
                raw
            )));
        }
        Ok(expr)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum WhenToken {
    Ident(String),
    StrLit(String),
    Not,
    And,
    Or,
    EqEq,
    LParen,
    RParen,
}

fn tokenize_when(raw: &str) -> Result<Vec<WhenToken>, KeybindingError> {
    let chars: Vec<char> = raw.chars().collect();
    let mut i = 0usize;
    let mut tokens = Vec::new();
    while i < chars.len() {
        let ch = chars[i];
        if ch.is_whitespace() {
            i += 1;
            continue;
        }
        match ch {
            '!' => {
                tokens.push(WhenToken::Not);
                i += 1;
            }
            '(' => {
                tokens.push(WhenToken::LParen);
                i += 1;
            }
            ')' => {
                tokens.push(WhenToken::RParen);
                i += 1;
            }
            '&' => {
                if i + 1 < chars.len() && chars[i + 1] == '&' {
                    tokens.push(WhenToken::And);
                    i += 2;
                } else {
                    return Err(KeybindingError::InvalidWhenExpr(format!(
                        "条件表达式不支持单个 &，请使用 &&：{}",
                        raw
                    )));
                }
            }
            '|' => {
                if i + 1 < chars.len() && chars[i + 1] == '|' {
                    tokens.push(WhenToken::Or);
                    i += 2;
                } else {
                    return Err(KeybindingError::InvalidWhenExpr(format!(
                        "条件表达式不支持单个 |，请使用 ||：{}",
                        raw
                    )));
                }
            }
            '=' => {
                if i + 1 < chars.len() && chars[i + 1] == '=' {
                    tokens.push(WhenToken::EqEq);
                    i += 2;
                } else {
                    return Err(KeybindingError::InvalidWhenExpr(format!(
                        "条件表达式不支持单个 =，请使用 ==：{}",
                        raw
                    )));
                }
            }
            '\'' => {
                i += 1;
                let start = i;
                while i < chars.len() && chars[i] != '\'' {
                    i += 1;
                }
                if i >= chars.len() {
                    return Err(KeybindingError::InvalidWhenExpr(format!(
                        "条件表达式字符串字面量未闭合：{}",
                        raw
                    )));
                }
                let literal: String = chars[start..i].iter().collect();
                tokens.push(WhenToken::StrLit(literal));
                i += 1;
            }
            _ if ch.is_ascii_alphanumeric() || ch == '_' || ch == '.' => {
                let start = i;
                while i < chars.len()
                    && (chars[i].is_ascii_alphanumeric() || chars[i] == '_' || chars[i] == '.')
                {
                    i += 1;
                }
                let ident: String = chars[start..i].iter().collect();
                tokens.push(WhenToken::Ident(ident));
            }
            _ => {
                return Err(KeybindingError::InvalidWhenExpr(format!(
                    "条件表达式包含非法字符 '{}'：{}",
                    ch, raw
                )));
            }
        }
    }
    Ok(tokens)
}

struct WhenParser {
    tokens: Vec<WhenToken>,
    pos: usize,
}

impl WhenParser {
    fn peek(&self) -> Option<&WhenToken> {
        self.tokens.get(self.pos)
    }

    fn bump(&mut self) -> Option<WhenToken> {
        if self.pos < self.tokens.len() {
            let tok = self.tokens[self.pos].clone();
            self.pos += 1;
            Some(tok)
        } else {
            None
        }
    }

    fn parse_or(&mut self) -> Result<WhenExpr, KeybindingError> {
        let mut items = vec![self.parse_and()?];
        while matches!(self.peek(), Some(WhenToken::Or)) {
            self.bump();
            items.push(self.parse_and()?);
        }
        if items.len() == 1 {
            Ok(items.remove(0))
        } else {
            Ok(WhenExpr::Or(items))
        }
    }

    fn parse_and(&mut self) -> Result<WhenExpr, KeybindingError> {
        let mut items = vec![self.parse_unary()?];
        while matches!(self.peek(), Some(WhenToken::And)) {
            self.bump();
            items.push(self.parse_unary()?);
        }
        if items.len() == 1 {
            Ok(items.remove(0))
        } else {
            Ok(WhenExpr::And(items))
        }
    }

    fn parse_unary(&mut self) -> Result<WhenExpr, KeybindingError> {
        if matches!(self.peek(), Some(WhenToken::Not)) {
            self.bump();
            let inner = self.parse_unary()?;
            return Ok(WhenExpr::Not(Box::new(inner)));
        }
        self.parse_primary()
    }

    fn parse_primary(&mut self) -> Result<WhenExpr, KeybindingError> {
        match self.bump() {
            Some(WhenToken::LParen) => {
                let inner = self.parse_or()?;
                if !matches!(self.bump(), Some(WhenToken::RParen)) {
                    return Err(KeybindingError::InvalidWhenExpr(String::from(
                        "条件表达式缺少右括号 ')'",
                    )));
                }
                Ok(inner)
            }
            Some(WhenToken::Ident(name)) => {
                if matches!(self.peek(), Some(WhenToken::EqEq)) {
                    self.bump();
                    match self.bump() {
                        Some(WhenToken::StrLit(val)) => Ok(WhenExpr::Eq {
                            key: name,
                            value: val,
                        }),
                        Some(WhenToken::Ident(val)) => Ok(WhenExpr::Eq {
                            key: name,
                            value: val,
                        }),
                        _ => Err(KeybindingError::InvalidWhenExpr(String::from(
                            "比较运算符 '==' 右侧必须为标识符或字符串",
                        ))),
                    }
                } else if name.eq_ignore_ascii_case("always") {
                    Ok(WhenExpr::Always)
                } else {
                    Ok(WhenExpr::Flag(name))
                }
            }
            _ => Err(KeybindingError::InvalidWhenExpr(String::from(
                "条件表达式语法不完整",
            ))),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BindingSource {
    BuiltInDefault,
    PresetPack,
    PluginScoped,
    TemporaryMacro,
    UserOverride,
}

impl BindingSource {
    pub fn rank(self) -> u8 {
        match self {
            Self::BuiltInDefault => 0,
            Self::PresetPack => 1,
            Self::PluginScoped => 2,
            Self::TemporaryMacro => 3,
            Self::UserOverride => 4,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::BuiltInDefault => "builtin_default",
            Self::PresetPack => "preset_pack",
            Self::PluginScoped => "plugin_scoped",
            Self::TemporaryMacro => "temporary_macro",
            Self::UserOverride => "user_override",
        }
    }

    pub fn from_str_token(raw: &str) -> Result<Self, KeybindingError> {
        match raw.trim() {
            "builtin_default" => Ok(Self::BuiltInDefault),
            "preset_pack" => Ok(Self::PresetPack),
            "plugin_scoped" => Ok(Self::PluginScoped),
            "temporary_macro" => Ok(Self::TemporaryMacro),
            "user_override" => Ok(Self::UserOverride),
            other => Err(KeybindingError::SerializationError(format!(
                "未知的绑定来源标识：{}",
                other
            ))),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeybindingEntry {
    pub id: String,
    pub command_id: String,
    pub context_id: String,
    pub chord: KeyChord,
    pub when: WhenExpr,
    pub source: BindingSource,
    pub priority: u16,
    pub enabled: bool,
    pub allow_repeat: bool,
    pub allow_in_text_input: bool,
    pub bypass_modal: bool,
    pub args: BTreeMap<String, String>,
    pub description_zh: String,
}

impl KeybindingEntry {
    pub fn new(
        id: impl Into<String>,
        command_id: impl Into<String>,
        context_id: impl Into<String>,
        chord: KeyChord,
    ) -> Result<Self, KeybindingError> {
        let id_str = id.into();
        let cmd_str = command_id.into();
        let ctx_str = context_id.into();
        validate_identifier(&id_str, true)?;
        validate_identifier(&cmd_str, false)?;
        validate_identifier(&ctx_str, true)?;
        Ok(Self {
            id: id_str,
            command_id: cmd_str,
            context_id: ctx_str,
            chord,
            when: WhenExpr::Always,
            source: BindingSource::BuiltInDefault,
            priority: 100,
            enabled: true,
            allow_repeat: false,
            allow_in_text_input: false,
            bypass_modal: false,
            args: BTreeMap::new(),
            description_zh: String::new(),
        })
    }

    pub fn with_when(mut self, when: WhenExpr) -> Self {
        self.when = when;
        self
    }

    pub fn with_source(mut self, source: BindingSource) -> Self {
        self.source = source;
        self
    }

    pub fn with_priority(mut self, priority: u16) -> Self {
        self.priority = priority;
        self
    }

    pub fn with_allow_repeat(mut self, allow: bool) -> Self {
        self.allow_repeat = allow;
        self
    }

    pub fn with_allow_in_text_input(mut self, allow: bool) -> Self {
        self.allow_in_text_input = allow;
        self
    }

    pub fn with_bypass_modal(mut self, bypass: bool) -> Self {
        self.bypass_modal = bypass;
        self
    }

    pub fn with_arg(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.args.insert(key.into(), value.into());
        self
    }

    pub fn with_description_zh(mut self, desc: impl Into<String>) -> Self {
        self.description_zh = desc.into();
        self
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct KeybindingTable {
    entries: BTreeMap<String, KeybindingEntry>,
}

impl KeybindingTable {
    pub fn new() -> Self {
        Self {
            entries: BTreeMap::new(),
        }
    }

    pub fn register(
        &mut self,
        entry: KeybindingEntry,
        registry: &ContextRegistry,
    ) -> Result<(), KeybindingError> {
        if !registry.contains(&entry.context_id) {
            return Err(KeybindingError::UnknownContext(entry.context_id));
        }
        if self.entries.contains_key(&entry.id) {
            return Err(KeybindingError::DuplicateBindingId(entry.id));
        }
        self.entries.insert(entry.id.clone(), entry);
        Ok(())
    }

    pub fn remove(&mut self, binding_id: &str) -> Result<KeybindingEntry, KeybindingError> {
        self.entries
            .remove(binding_id)
            .ok_or_else(|| KeybindingError::BindingNotFound(binding_id.to_string()))
    }

    pub fn get(&self, binding_id: &str) -> Option<&KeybindingEntry> {
        self.entries.get(binding_id)
    }

    pub fn set_enabled(&mut self, binding_id: &str, enabled: bool) -> Result<(), KeybindingError> {
        let entry = self
            .entries
            .get_mut(binding_id)
            .ok_or_else(|| KeybindingError::BindingNotFound(binding_id.to_string()))?;
        entry.enabled = enabled;
        Ok(())
    }

    pub fn rebind(&mut self, binding_id: &str, new_chord: KeyChord) -> Result<(), KeybindingError> {
        let entry = self
            .entries
            .get_mut(binding_id)
            .ok_or_else(|| KeybindingError::BindingNotFound(binding_id.to_string()))?;
        entry.chord = new_chord;
        entry.source = BindingSource::UserOverride;
        Ok(())
    }

    pub fn entries(&self) -> impl Iterator<Item = &KeybindingEntry> {
        self.entries.values()
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn enabled_len(&self) -> usize {
        self.entries.values().filter(|e| e.enabled).count()
    }

    pub fn bindings_for_command(&self, command_id: &str) -> Vec<&KeybindingEntry> {
        self.entries
            .values()
            .filter(|e| e.command_id == command_id)
            .collect()
    }

    pub fn compute_digest_fnv1a64(&self) -> u64 {
        let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
        let prime: u64 = 0x0000_0100_0000_01b3;
        for entry in self.entries.values() {
            let line = format!(
                "{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}\n",
                entry.id,
                entry.command_id,
                entry.context_id,
                entry.chord.canonical_string(),
                entry.when.canonical_string(),
                entry.source.as_str(),
                entry.priority,
                entry.enabled,
                entry.allow_repeat,
                entry.allow_in_text_input,
                entry.bypass_modal
            );
            for byte in line.as_bytes() {
                hash ^= u64::from(*byte);
                hash = hash.wrapping_mul(prime);
            }
        }
        hash
    }

    pub fn export_canonical_lines(&self) -> String {
        let mut out = String::new();
        for entry in self.entries.values() {
            out.push_str(&format!(
                "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\n",
                entry.id,
                entry.command_id,
                entry.context_id,
                entry.chord.canonical_string(),
                entry.when.canonical_string(),
                entry.source.as_str(),
                entry.priority,
                if entry.enabled { "1" } else { "0" },
                if entry.allow_repeat { "1" } else { "0" },
                if entry.allow_in_text_input { "1" } else { "0" },
                if entry.bypass_modal { "1" } else { "0" }
            ));
        }
        out
    }

    pub fn import_canonical_lines(
        data: &str,
        registry: &ContextRegistry,
        platform: PlatformProfile,
        max_strokes: usize,
    ) -> Result<Self, KeybindingError> {
        let mut table = Self::new();
        for (idx, line) in data.lines().enumerate() {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            let fields: Vec<&str> = line.split('\t').collect();
            if fields.len() != 11 {
                return Err(KeybindingError::SerializationError(format!(
                    "第 {} 行字段数量不正确：期望 11 列，实际 {} 列",
                    idx + 1,
                    fields.len()
                )));
            }
            let chord = KeyChord::parse(fields[3], platform, max_strokes)?;
            let when = WhenExpr::parse(fields[4])?;
            let source = BindingSource::from_str_token(fields[5])?;
            let priority = fields[6].parse::<u16>().map_err(|_| {
                KeybindingError::SerializationError(format!(
                    "第 {} 行优先级无法解析：{}",
                    idx + 1,
                    fields[6]
                ))
            })?;
            let parse_flag = |val: &str, col: &str| -> Result<bool, KeybindingError> {
                match val {
                    "1" | "true" => Ok(true),
                    "0" | "false" => Ok(false),
                    other => Err(KeybindingError::SerializationError(format!(
                        "第 {} 行{}标志无效：{}",
                        idx + 1,
                        col,
                        other
                    ))),
                }
            };
            let enabled = parse_flag(fields[7], "启用")?;
            let allow_repeat = parse_flag(fields[8], "重复触发")?;
            let allow_in_text_input = parse_flag(fields[9], "文本输入放行")?;
            let bypass_modal = parse_flag(fields[10], "穿透模态")?;
            let mut entry = KeybindingEntry::new(fields[0], fields[1], fields[2], chord)?
                .with_when(when)
                .with_source(source)
                .with_priority(priority)
                .with_allow_repeat(allow_repeat)
                .with_allow_in_text_input(allow_in_text_input)
                .with_bypass_modal(bypass_modal);
            entry.enabled = enabled;
            table.register(entry, registry)?;
        }
        Ok(table)
    }

    pub fn render_summary_zh(&self) -> String {
        let digest = self.compute_digest_fnv1a64();
        format!(
            "快捷键表摘要：总计 {} 条，启用 {} 条，确定性指纹 {:016x}",
            self.len(),
            self.enabled_len(),
            digest
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ConflictKind {
    ExactDuplicate,
    PrefixShadow,
    SameChordAmbiguousWhen,
    TextInputInterference,
    GlobalModalOcclusion,
}

impl ConflictKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::ExactDuplicate => "完全重复绑定",
            Self::PrefixShadow => "和弦前缀遮蔽",
            Self::SameChordAmbiguousWhen => "同和弦条件重叠",
            Self::TextInputInterference => "文本输入按键抢占",
            Self::GlobalModalOcclusion => "模态框全局穿透风险",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ConflictSeverity {
    Info,
    Warning,
    Error,
}

impl ConflictSeverity {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Info => "提示",
            Self::Warning => "警告",
            Self::Error => "错误",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConflictRecord {
    pub kind: ConflictKind,
    pub severity: ConflictSeverity,
    pub context_id: String,
    pub binding_a: String,
    pub binding_b: Option<String>,
    pub chord_a: String,
    pub chord_b: Option<String>,
    pub message_zh: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConflictSummary {
    pub total_bindings: usize,
    pub total_conflicts: usize,
    pub error_count: usize,
    pub warning_count: usize,
    pub info_count: usize,
    pub counts_by_kind: BTreeMap<ConflictKind, usize>,
    pub records: Vec<ConflictRecord>,
}

impl ConflictSummary {
    pub fn has_errors(&self) -> bool {
        self.error_count > 0
    }

    pub fn render_report_zh(&self) -> String {
        let mut lines = Vec::new();
        lines.push(format!(
            "快捷键冲突检测报告：共扫描 {} 条启用绑定，发现 {} 项问题（错误 {}、警告 {}、提示 {}）",
            self.total_bindings,
            self.total_conflicts,
            self.error_count,
            self.warning_count,
            self.info_count
        ));
        for rec in &self.records {
            lines.push(format!(
                "[{}][{}][{}] {}",
                rec.severity.label_zh(),
                rec.kind.label_zh(),
                rec.context_id,
                rec.message_zh
            ));
        }
        lines.join("\n")
    }
}

pub struct ConflictDetector;

impl ConflictDetector {
    pub fn analyze(table: &KeybindingTable, registry: &ContextRegistry) -> ConflictSummary {
        let enabled: Vec<&KeybindingEntry> = table.entries().filter(|e| e.enabled).collect();
        let mut records = Vec::new();

        for entry in &enabled {
            if let Some(first) = entry.chord.first_stroke()
                && first.is_printable_text_candidate()
                && entry.allow_in_text_input
            {
                records.push(ConflictRecord {
                    kind: ConflictKind::TextInputInterference,
                    severity: ConflictSeverity::Warning,
                    context_id: entry.context_id.clone(),
                    binding_a: entry.id.clone(),
                    binding_b: None,
                    chord_a: entry.chord.canonical_string(),
                    chord_b: None,
                    message_zh: format!(
                        "绑定 {} 使用可打印按键 {} 且允许在文本输入中触发，可能抢占正常打字",
                        entry.id,
                        entry.chord.canonical_string()
                    ),
                });
            }
            if entry.context_id == "global" && entry.bypass_modal {
                records.push(ConflictRecord {
                    kind: ConflictKind::GlobalModalOcclusion,
                    severity: ConflictSeverity::Info,
                    context_id: entry.context_id.clone(),
                    binding_a: entry.id.clone(),
                    binding_b: None,
                    chord_a: entry.chord.canonical_string(),
                    chord_b: None,
                    message_zh: format!(
                        "全局绑定 {} 开启了穿透模态对话框，确认该操作在弹窗期间安全可执行",
                        entry.id
                    ),
                });
            }
        }

        for i in 0..enabled.len() {
            for j in (i + 1)..enabled.len() {
                let a = enabled[i];
                let b = enabled[j];

                if a.context_id == b.context_id {
                    if a.chord == b.chord {
                        if a.when.is_mutually_exclusive_with(&b.when) {
                            continue;
                        }
                        let exact_when = a.when == b.when;
                        let same_rank =
                            a.source.rank() == b.source.rank() && a.priority == b.priority;
                        if exact_when && same_rank {
                            records.push(ConflictRecord {
                                kind: ConflictKind::ExactDuplicate,
                                severity: ConflictSeverity::Error,
                                context_id: a.context_id.clone(),
                                binding_a: a.id.clone(),
                                binding_b: Some(b.id.clone()),
                                chord_a: a.chord.canonical_string(),
                                chord_b: Some(b.chord.canonical_string()),
                                message_zh: format!(
                                    "绑定 {} 与 {} 在相同上下文、来源与优先级下重复映射 {}",
                                    a.id,
                                    b.id,
                                    a.chord.canonical_string()
                                ),
                            });
                        } else if !exact_when && same_rank {
                            records.push(ConflictRecord {
                                kind: ConflictKind::SameChordAmbiguousWhen,
                                severity: ConflictSeverity::Warning,
                                context_id: a.context_id.clone(),
                                binding_a: a.id.clone(),
                                binding_b: Some(b.id.clone()),
                                chord_a: a.chord.canonical_string(),
                                chord_b: Some(b.chord.canonical_string()),
                                message_zh: format!(
                                    "绑定 {} 与 {} 共享和弦 {} 且条件未证明互斥",
                                    a.id,
                                    b.id,
                                    a.chord.canonical_string()
                                ),
                            });
                        }
                    } else if a.chord.is_prefix_of(&b.chord) || b.chord.is_prefix_of(&a.chord) {
                        if a.when.is_mutually_exclusive_with(&b.when) {
                            continue;
                        }
                        let (shorter, longer) = if a.chord.len() < b.chord.len() {
                            (a, b)
                        } else {
                            (b, a)
                        };
                        records.push(ConflictRecord {
                            kind: ConflictKind::PrefixShadow,
                            severity: ConflictSeverity::Warning,
                            context_id: a.context_id.clone(),
                            binding_a: shorter.id.clone(),
                            binding_b: Some(longer.id.clone()),
                            chord_a: shorter.chord.canonical_string(),
                            chord_b: Some(longer.chord.canonical_string()),
                            message_zh: format!(
                                "短和弦绑定 {}（{}）会遮蔽长和弦绑定 {}（{}）",
                                shorter.id,
                                shorter.chord.canonical_string(),
                                longer.id,
                                longer.chord.canonical_string()
                            ),
                        });
                    }
                } else if registry.is_same_or_ancestor(&a.context_id, &b.context_id)
                    || registry.is_same_or_ancestor(&b.context_id, &a.context_id)
                {
                    let (shorter, longer) = if a.chord.len() < b.chord.len() {
                        (a, b)
                    } else {
                        (b, a)
                    };
                    if shorter.chord.is_prefix_of(&longer.chord)
                        && !shorter.when.is_mutually_exclusive_with(&longer.when)
                    {
                        let target_ctx =
                            if registry.is_same_or_ancestor(&a.context_id, &b.context_id) {
                                &b.context_id
                            } else {
                                &a.context_id
                            };
                        records.push(ConflictRecord {
                            kind: ConflictKind::PrefixShadow,
                            severity: ConflictSeverity::Warning,
                            context_id: target_ctx.clone(),
                            binding_a: shorter.id.clone(),
                            binding_b: Some(longer.id.clone()),
                            chord_a: shorter.chord.canonical_string(),
                            chord_b: Some(longer.chord.canonical_string()),
                            message_zh: format!(
                                "跨上下文前缀遮蔽：{}（{}）可能拦截 {}（{}）",
                                shorter.id,
                                shorter.chord.canonical_string(),
                                longer.id,
                                longer.chord.canonical_string()
                            ),
                        });
                    }
                }
            }
        }

        records.sort_by(|x, y| {
            y.severity
                .cmp(&x.severity)
                .then_with(|| x.context_id.cmp(&y.context_id))
                .then_with(|| x.kind.cmp(&y.kind))
                .then_with(|| x.binding_a.cmp(&y.binding_a))
                .then_with(|| x.binding_b.cmp(&y.binding_b))
        });

        let mut error_count = 0usize;
        let mut warning_count = 0usize;
        let mut info_count = 0usize;
        let mut counts_by_kind: BTreeMap<ConflictKind, usize> = BTreeMap::new();
        for rec in &records {
            match rec.severity {
                ConflictSeverity::Error => error_count += 1,
                ConflictSeverity::Warning => warning_count += 1,
                ConflictSeverity::Info => info_count += 1,
            }
            *counts_by_kind.entry(rec.kind).or_insert(0) += 1;
        }

        ConflictSummary {
            total_bindings: enabled.len(),
            total_conflicts: records.len(),
            error_count,
            warning_count,
            info_count,
            counts_by_kind,
            records,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DispatchConfig {
    pub chord_timeout_ms: u64,
    pub max_chord_strokes: usize,
    pub max_trace_entries: usize,
    pub platform: PlatformProfile,
    pub passthrough_printable_in_text_input: bool,
    pub escape_cancels_pending_chord: bool,
    pub allow_prefix_fallback_on_timeout: bool,
}

impl DispatchConfig {
    pub fn new(platform: PlatformProfile) -> Self {
        Self {
            chord_timeout_ms: 1500,
            max_chord_strokes: 4,
            max_trace_entries: 64,
            platform,
            passthrough_printable_in_text_input: true,
            escape_cancels_pending_chord: true,
            allow_prefix_fallback_on_timeout: true,
        }
    }

    pub fn validate(&self) -> Result<(), KeybindingError> {
        if !(50..=10000).contains(&self.chord_timeout_ms) {
            return Err(KeybindingError::InvalidTimeoutMs(self.chord_timeout_ms));
        }
        if !(1..=8).contains(&self.max_chord_strokes) {
            return Err(KeybindingError::InvalidMaxStrokes(self.max_chord_strokes));
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PendingChordState {
    pub strokes: Vec<KeyStroke>,
    pub started_at_ms: u64,
    pub last_stroke_ms: u64,
    pub context_at_start: String,
    pub candidate_binding_ids: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DispatchOutcome {
    Executed {
        binding_id: String,
        command_id: String,
        chord: String,
        context_id: String,
        args: BTreeMap<String, String>,
        matched_via_fallback: bool,
    },
    PendingChord {
        sequence: String,
        candidate_count: usize,
        expires_at_ms: u64,
    },
    CancelledByEscape {
        previous_sequence: String,
    },
    TimedOut {
        previous_sequence: String,
        fallback_executed: Option<String>,
    },
    PassedThroughToTextInput {
        stroke: String,
    },
    IgnoredRepeat {
        binding_id: String,
        stroke: String,
    },
    BlockedByModal {
        stroke: String,
        context_id: String,
    },
    NoMatch {
        sequence: String,
        context_id: String,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DispatchTraceEntry {
    pub timestamp_ms: u64,
    pub context_id: String,
    pub input: String,
    pub outcome_summary: String,
}

pub struct ChordDispatcher {
    config: DispatchConfig,
    pending: Option<PendingChordState>,
    trace: Vec<DispatchTraceEntry>,
}

impl ChordDispatcher {
    pub fn new(config: DispatchConfig) -> Result<Self, KeybindingError> {
        config.validate()?;
        Ok(Self {
            config,
            pending: None,
            trace: Vec::new(),
        })
    }

    pub fn config(&self) -> DispatchConfig {
        self.config
    }

    pub fn pending(&self) -> Option<&PendingChordState> {
        self.pending.as_ref()
    }

    pub fn trace(&self) -> &[DispatchTraceEntry] {
        &self.trace
    }

    pub fn cancel_pending(&mut self) -> Option<String> {
        self.pending
            .take()
            .map(|p| format_stroke_sequence(&p.strokes))
    }

    pub fn poll_timeout(
        &mut self,
        now_ms: u64,
        table: &KeybindingTable,
        registry: &ContextRegistry,
        state: &ContextState,
    ) -> Option<DispatchOutcome> {
        let should_timeout = match self.pending.as_ref() {
            Some(p) => now_ms.saturating_sub(p.last_stroke_ms) >= self.config.chord_timeout_ms,
            None => false,
        };
        if !should_timeout {
            return None;
        }
        let expired = self.pending.take()?;
        let prev_seq = format_stroke_sequence(&expired.strokes);
        let fallback_executed = if self.config.allow_prefix_fallback_on_timeout {
            self.find_best_exact(&expired.strokes, table, registry, state)
                .map(|entry| entry.command_id.clone())
        } else {
            None
        };
        let outcome = DispatchOutcome::TimedOut {
            previous_sequence: prev_seq.clone(),
            fallback_executed: fallback_executed.clone(),
        };
        let summary = match fallback_executed {
            Some(ref cmd) => format!("和弦 {} 超时并回退执行 {}", prev_seq, cmd),
            None => format!("和弦 {} 超时取消", prev_seq),
        };
        self.push_trace(now_ms, &state.active_context, &prev_seq, summary);
        Some(outcome)
    }

    pub fn handle_key(
        &mut self,
        stroke: KeyStroke,
        timestamp_ms: u64,
        table: &KeybindingTable,
        registry: &ContextRegistry,
        state: &ContextState,
    ) -> DispatchOutcome {
        let _ = self.poll_timeout(timestamp_ms, table, registry, state);

        if self.pending.is_some()
            && self.config.escape_cancels_pending_chord
            && stroke.key == KeyCode::Escape
            && stroke.modifiers.is_empty()
        {
            let prev = match self.cancel_pending() {
                Some(seq) => seq,
                None => String::new(),
            };
            self.push_trace(
                timestamp_ms,
                &state.active_context,
                "Escape",
                format!("按 Escape 取消待定和弦 {}", prev),
            );
            return DispatchOutcome::CancelledByEscape {
                previous_sequence: prev,
            };
        }

        if self.pending.is_none()
            && state.text_input_focused
            && self.config.passthrough_printable_in_text_input
            && stroke.is_printable_text_candidate()
        {
            let text = stroke.canonical_string();
            let exact = self.find_best_exact(&[stroke], table, registry, state);
            let allowed_in_text = match exact {
                Some(e) => e.allow_in_text_input,
                None => false,
            };
            if !allowed_in_text {
                self.push_trace(
                    timestamp_ms,
                    &state.active_context,
                    &text,
                    String::from("文本输入焦点下透传可打印字符"),
                );
                return DispatchOutcome::PassedThroughToTextInput { stroke: text };
            }
        }

        let mut sequence = match self.pending.as_ref() {
            Some(p) => p.strokes.clone(),
            None => Vec::new(),
        };
        sequence.push(KeyStroke::new(stroke.modifiers, stroke.key));

        let exact_match = self.find_best_exact(&sequence, table, registry, state);
        let prefix_candidates = self.find_prefix_candidates(&sequence, table, registry, state);

        if !prefix_candidates.is_empty() && sequence.len() < self.config.max_chord_strokes {
            let seq_str = format_stroke_sequence(&sequence);
            let started_at = match self.pending.as_ref() {
                Some(p) => p.started_at_ms,
                None => timestamp_ms,
            };
            let candidate_ids: Vec<String> =
                prefix_candidates.iter().map(|e| e.id.clone()).collect();
            let count = candidate_ids.len();
            self.pending = Some(PendingChordState {
                strokes: sequence,
                started_at_ms: started_at,
                last_stroke_ms: timestamp_ms,
                context_at_start: state.active_context.clone(),
                candidate_binding_ids: candidate_ids,
            });
            let expires_at = timestamp_ms.saturating_add(self.config.chord_timeout_ms);
            self.push_trace(
                timestamp_ms,
                &state.active_context,
                &seq_str,
                format!("进入和弦等待状态，候选 {} 条", count),
            );
            return DispatchOutcome::PendingChord {
                sequence: seq_str,
                candidate_count: count,
                expires_at_ms: expires_at,
            };
        }

        if let Some(entry) = exact_match {
            self.pending = None;
            if stroke.repeat && !entry.allow_repeat {
                let text = stroke.canonical_string();
                self.push_trace(
                    timestamp_ms,
                    &state.active_context,
                    &text,
                    format!("忽略绑定 {} 的长按重复按键", entry.id),
                );
                return DispatchOutcome::IgnoredRepeat {
                    binding_id: entry.id.clone(),
                    stroke: text,
                };
            }
            let chord_str = entry.chord.canonical_string();
            self.push_trace(
                timestamp_ms,
                &state.active_context,
                &chord_str,
                format!("命中并执行命令 {}", entry.command_id),
            );
            return DispatchOutcome::Executed {
                binding_id: entry.id.clone(),
                command_id: entry.command_id.clone(),
                chord: chord_str,
                context_id: entry.context_id.clone(),
                args: entry.args.clone(),
                matched_via_fallback: false,
            };
        }

        if let Some(previous) = self.pending.take() {
            if self.config.allow_prefix_fallback_on_timeout
                && let Some(fallback) =
                    self.find_best_exact(&previous.strokes, table, registry, state)
            {
                let chord_str = fallback.chord.canonical_string();
                self.push_trace(
                    timestamp_ms,
                    &state.active_context,
                    &format_stroke_sequence(&sequence),
                    format!("后续键未匹配，回退执行前缀命令 {}", fallback.command_id),
                );
                return DispatchOutcome::Executed {
                    binding_id: fallback.id.clone(),
                    command_id: fallback.command_id.clone(),
                    chord: chord_str,
                    context_id: fallback.context_id.clone(),
                    args: fallback.args.clone(),
                    matched_via_fallback: true,
                };
            }
        }

        let seq_str = format_stroke_sequence(&sequence);
        if state.modal_active {
            self.push_trace(
                timestamp_ms,
                &state.active_context,
                &seq_str,
                String::from("被活跃模态对话框拦截"),
            );
            return DispatchOutcome::BlockedByModal {
                stroke: seq_str,
                context_id: state.active_context.clone(),
            };
        }

        self.push_trace(
            timestamp_ms,
            &state.active_context,
            &seq_str,
            String::from("未命中任何可用快捷键绑定"),
        );
        DispatchOutcome::NoMatch {
            sequence: seq_str,
            context_id: state.active_context.clone(),
        }
    }

    fn is_entry_eligible(
        entry: &KeybindingEntry,
        registry: &ContextRegistry,
        state: &ContextState,
    ) -> Option<usize> {
        if !entry.enabled {
            return None;
        }
        let distance = registry.inheritance_distance(&state.active_context, &entry.context_id)?;
        if state.modal_active && !entry.bypass_modal && entry.context_id != "modal_dialog" {
            return None;
        }
        if state.text_input_focused && !entry.allow_in_text_input {
            let is_printable = match entry.chord.first_stroke() {
                Some(s) => s.is_printable_text_candidate(),
                None => false,
            };
            if is_printable {
                return None;
            }
        }
        if !entry.when.eval(state) {
            return None;
        }
        Some(distance)
    }

    fn find_best_exact<'a>(
        &self,
        sequence: &[KeyStroke],
        table: &'a KeybindingTable,
        registry: &ContextRegistry,
        state: &ContextState,
    ) -> Option<&'a KeybindingEntry> {
        let mut best: Option<(usize, u8, u16, u32, &'a KeybindingEntry)> = None;
        for entry in table.entries() {
            if !entry.chord.matches_slice(sequence) {
                continue;
            }
            let Some(distance) = Self::is_entry_eligible(entry, registry, state) else {
                continue;
            };
            let key = (
                distance,
                u8::MAX.saturating_sub(entry.source.rank()),
                u16::MAX.saturating_sub(entry.priority),
                u32::MAX.saturating_sub(entry.when.specificity_score()),
            );
            let replace = match best {
                None => true,
                Some((bd, br, bp, bs, be)) => {
                    key < (bd, br, bp, bs) || (key == (bd, br, bp, bs) && entry.id < be.id)
                }
            };
            if replace {
                best = Some((key.0, key.1, key.2, key.3, entry));
            }
        }
        best.map(|tuple| tuple.4)
    }

    fn find_prefix_candidates<'a>(
        &self,
        prefix: &[KeyStroke],
        table: &'a KeybindingTable,
        registry: &ContextRegistry,
        state: &ContextState,
    ) -> Vec<&'a KeybindingEntry> {
        table
            .entries()
            .filter(|entry| {
                entry.chord.is_prefix_match(prefix)
                    && Self::is_entry_eligible(entry, registry, state).is_some()
            })
            .collect()
    }

    fn push_trace(
        &mut self,
        timestamp_ms: u64,
        context_id: &str,
        input: &str,
        outcome_summary: String,
    ) {
        if self.config.max_trace_entries == 0 {
            return;
        }
        if self.trace.len() >= self.config.max_trace_entries {
            self.trace.remove(0);
        }
        self.trace.push(DispatchTraceEntry {
            timestamp_ms,
            context_id: context_id.to_string(),
            input: input.to_string(),
            outcome_summary,
        });
    }
}

pub struct DawKeybindingSpec {
    pub registry: ContextRegistry,
    pub table: KeybindingTable,
    pub config: DispatchConfig,
}

impl DawKeybindingSpec {
    pub fn build_default(platform: PlatformProfile) -> Result<Self, KeybindingError> {
        let config = DispatchConfig::new(platform);
        config.validate()?;

        let mut registry = ContextRegistry::new();
        registry.register(ContextNode::new(
            "global",
            None,
            ContextScope::Global,
            0,
            "全局作用域",
        )?)?;
        registry.register(ContextNode::new(
            "transport_bar",
            Some(String::from("global")),
            ContextScope::TransportBar,
            10,
            "走带控制栏",
        )?)?;
        registry.register(ContextNode::new(
            "arrangement",
            Some(String::from("global")),
            ContextScope::Arrangement,
            20,
            "编曲时间线",
        )?)?;
        registry.register(ContextNode::new(
            "piano_roll",
            Some(String::from("arrangement")),
            ContextScope::PianoRoll,
            30,
            "钢琴卷帘编辑器",
        )?)?;
        registry.register(ContextNode::new(
            "audio_editor",
            Some(String::from("arrangement")),
            ContextScope::AudioEditor,
            30,
            "音频波形编辑器",
        )?)?;
        registry.register(ContextNode::new(
            "mixer",
            Some(String::from("global")),
            ContextScope::Mixer,
            20,
            "混音台",
        )?)?;
        registry.register(ContextNode::new(
            "plugin_rack",
            Some(String::from("mixer")),
            ContextScope::PluginRack,
            30,
            "插件机架",
        )?)?;
        registry.register(ContextNode::new(
            "browser",
            Some(String::from("global")),
            ContextScope::Browser,
            20,
            "素材浏览器",
        )?)?;
        registry.register(ContextNode::new(
            "text_input",
            Some(String::from("global")),
            ContextScope::TextInput,
            90,
            "文本输入焦点",
        )?)?;
        registry.register(ContextNode::new(
            "modal_dialog",
            Some(String::from("global")),
            ContextScope::ModalDialog,
            100,
            "模态对话框",
        )?)?;

        let mut table = KeybindingTable::new();
        let max = config.max_chord_strokes;
        let defaults = vec![
            (
                "global.transport_toggle",
                "transport.toggle_play",
                "global",
                "Space",
                "always",
                false,
                false,
                false,
                "切换播放与停止",
            ),
            (
                "global.transport_record",
                "transport.toggle_record",
                "global",
                "R",
                "always",
                false,
                false,
                false,
                "切换录音武装状态",
            ),
            (
                "global.save_project",
                "project.save",
                "global",
                "Primary+S",
                "always",
                false,
                true,
                true,
                "保存工程",
            ),
            (
                "global.undo",
                "edit.undo",
                "global",
                "Primary+Z",
                "always",
                true,
                true,
                false,
                "撤销上一步操作",
            ),
            (
                "global.redo",
                "edit.redo",
                "global",
                "Primary+Shift+Z",
                "always",
                true,
                true,
                false,
                "重做操作",
            ),
            (
                "arrangement.split_clip",
                "arrangement.split_at_playhead",
                "arrangement",
                "S",
                "has_selection",
                false,
                false,
                false,
                "在播放头位置切割片段",
            ),
            (
                "arrangement.chord_export_stems",
                "export.stems",
                "arrangement",
                "Primary+K Primary+E",
                "always",
                false,
                false,
                false,
                "打开分轨导出",
            ),
            (
                "arrangement.chord_show_shortcuts",
                "help.open_shortcuts",
                "global",
                "Primary+K Primary+S",
                "always",
                false,
                true,
                true,
                "打开快捷键配置",
            ),
            (
                "piano_roll.quantize",
                "midi.quantize_notes",
                "piano_roll",
                "Q",
                "has_selection",
                false,
                false,
                false,
                "量化选中音符",
            ),
            (
                "mixer.mute_selected",
                "mixer.toggle_mute",
                "mixer",
                "M",
                "has_selection",
                false,
                false,
                false,
                "切换选中轨道静音",
            ),
            (
                "modal.confirm",
                "dialog.confirm",
                "modal_dialog",
                "Enter",
                "always",
                false,
                true,
                true,
                "确认对话框",
            ),
            (
                "modal.cancel",
                "dialog.cancel",
                "modal_dialog",
                "Escape",
                "always",
                false,
                true,
                true,
                "取消并关闭对话框",
            ),
        ];

        for (id, cmd, ctx, chord_str, when_str, repeat, allow_text, bypass_modal, desc) in defaults
        {
            let chord = KeyChord::parse(chord_str, platform, max)?;
            let when = WhenExpr::parse(when_str)?;
            let entry = KeybindingEntry::new(id, cmd, ctx, chord)?
                .with_when(when)
                .with_allow_repeat(repeat)
                .with_allow_in_text_input(allow_text)
                .with_bypass_modal(bypass_modal)
                .with_description_zh(desc);
            table.register(entry, &registry)?;
        }

        Ok(Self {
            registry,
            table,
            config,
        })
    }

    pub fn analyze_conflicts(&self) -> ConflictSummary {
        ConflictDetector::analyze(&self.table, &self.registry)
    }

    pub fn create_dispatcher(&self) -> Result<ChordDispatcher, KeybindingError> {
        ChordDispatcher::new(self.config)
    }
}

fn validate_identifier(raw: &str, allow_snake: bool) -> Result<(), KeybindingError> {
    if raw.is_empty() {
        return Err(if allow_snake {
            KeybindingError::InvalidContextId(String::from("标识不能为空"))
        } else {
            KeybindingError::InvalidCommandId(String::from("命令标识不能为空"))
        });
    }
    for ch in raw.chars() {
        let valid = ch.is_ascii_alphanumeric() || ch == '_' || ch == '.' || ch == '-';
        if !valid {
            return Err(if allow_snake {
                KeybindingError::InvalidContextId(raw.to_string())
            } else {
                KeybindingError::InvalidCommandId(raw.to_string())
            });
        }
    }
    Ok(())
}

fn format_stroke_sequence(strokes: &[KeyStroke]) -> String {
    strokes
        .iter()
        .map(|s| s.canonical_string())
        .collect::<Vec<String>>()
        .join(" ")
}

#[cfg(test)]
mod tests;
