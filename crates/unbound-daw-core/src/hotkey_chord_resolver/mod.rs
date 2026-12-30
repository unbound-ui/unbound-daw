use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

pub const HOTKEY_CHORD_SCHEMA_VERSION: u32 = 1;
pub const MAX_CHORD_SEQUENCE_LEN: usize = 4;

const FNV_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV_PRIME: u64 = 0x100000001b3;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HotkeyResolverError {
    EmptyChordExpression,
    EmptyKeyStroke,
    EmptyKeyToken,
    UnknownModifier(String),
    UnknownKeyCode(String),
    MissingPrimaryKey(String),
    MultiplePrimaryKeys { first: String, second: String },
    DuplicateModifier { modifier: String, raw: String },
    SequenceTooLong { len: usize, max: usize },
    EmptyBindingId,
    EmptyCommandId,
    DuplicateBindingId(String),
    EmptyScopeStack,
}

impl fmt::Display for HotkeyResolverError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyChordExpression => write!(f, "快捷键组合表达式不能为空"),
            Self::EmptyKeyStroke => write!(f, "快捷键序列中存在空的按键段"),
            Self::EmptyKeyToken => write!(f, "按键段中存在空的主键或修饰键标记"),
            Self::UnknownModifier(raw) => write!(f, "无法识别的修饰键：{raw}"),
            Self::UnknownKeyCode(raw) => write!(f, "无法识别的主键：{raw}"),
            Self::MissingPrimaryKey(raw) => write!(f, "按键段缺少主键：{raw}"),
            Self::MultiplePrimaryKeys { first, second } => {
                write!(f, "单个按键段不能包含多个主键：{first} 与 {second}")
            }
            Self::DuplicateModifier { modifier, raw } => {
                write!(f, "按键段包含重复修饰键：{modifier}（原始输入：{raw}）")
            }
            Self::SequenceTooLong { len, max } => {
                write!(f, "多键快捷键序列长度超限：当前 {len}，最大允许 {max}")
            }
            Self::EmptyBindingId => write!(f, "绑定标识符不能为空"),
            Self::EmptyCommandId => write!(f, "命令标识符不能为空"),
            Self::DuplicateBindingId(id) => write!(f, "绑定标识符重复：{id}"),
            Self::EmptyScopeStack => write!(f, "活动上下文作用域栈不能为空"),
        }
    }
}

impl std::error::Error for HotkeyResolverError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub enum KeyPlatform {
    #[default]
    Windows,
    MacOs,
    Linux,
}

impl KeyPlatform {
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Windows => "Windows",
            Self::MacOs => "macOS",
            Self::Linux => "Linux",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct NormalizedModifiers {
    pub primary: bool,
    pub alt: bool,
    pub shift: bool,
    pub meta: bool,
}

impl NormalizedModifiers {
    pub const NONE: Self = Self {
        primary: false,
        alt: false,
        shift: false,
        meta: false,
    };

    pub const PRIMARY: Self = Self {
        primary: true,
        alt: false,
        shift: false,
        meta: false,
    };

    pub const ALT: Self = Self {
        primary: false,
        alt: true,
        shift: false,
        meta: false,
    };

    pub const SHIFT: Self = Self {
        primary: false,
        alt: false,
        shift: true,
        meta: false,
    };

    pub const META: Self = Self {
        primary: false,
        alt: false,
        shift: false,
        meta: true,
    };

    pub const fn is_empty(self) -> bool {
        !self.primary && !self.alt && !self.shift && !self.meta
    }

    pub const fn count(self) -> usize {
        self.primary as usize + self.alt as usize + self.shift as usize + self.meta as usize
    }

    pub const fn bitmask(self) -> u8 {
        ((self.primary as u8) << 3)
            | ((self.alt as u8) << 2)
            | ((self.shift as u8) << 1)
            | (self.meta as u8)
    }

    pub fn canonical_tokens(self) -> Vec<&'static str> {
        let mut tokens = Vec::with_capacity(4);
        if self.primary {
            tokens.push("Primary");
        }
        if self.alt {
            tokens.push("Alt");
        }
        if self.shift {
            tokens.push("Shift");
        }
        if self.meta {
            tokens.push("Meta");
        }
        tokens
    }

    pub fn platform_tokens(self, platform: KeyPlatform) -> Vec<&'static str> {
        let mut tokens = Vec::with_capacity(4);
        if self.primary {
            tokens.push(match platform {
                KeyPlatform::MacOs => "Cmd",
                KeyPlatform::Windows | KeyPlatform::Linux => "Ctrl",
            });
        }
        if self.alt {
            tokens.push(match platform {
                KeyPlatform::MacOs => "Option",
                KeyPlatform::Windows | KeyPlatform::Linux => "Alt",
            });
        }
        if self.shift {
            tokens.push("Shift");
        }
        if self.meta {
            tokens.push(match platform {
                KeyPlatform::MacOs => "Ctrl",
                KeyPlatform::Windows => "Win",
                KeyPlatform::Linux => "Super",
            });
        }
        tokens
    }

    pub fn canonical_label(self) -> String {
        self.canonical_tokens().join("+")
    }

    pub fn platform_label(self, platform: KeyPlatform) -> String {
        self.platform_tokens(platform).join("+")
    }

    pub fn from_token(raw: &str, platform: KeyPlatform) -> Result<Self, HotkeyResolverError> {
        let lower = raw.trim().to_ascii_lowercase();
        match lower.as_str() {
            "primary" | "mod" | "cmdorctrl" | "commandorcontrol" | "accel" => Ok(Self::PRIMARY),
            "cmd" | "command" => Ok(Self::PRIMARY),
            "ctrl" | "control" => Ok(match platform {
                KeyPlatform::MacOs => Self::META,
                KeyPlatform::Windows | KeyPlatform::Linux => Self::PRIMARY,
            }),
            "alt" | "option" | "opt" => Ok(Self::ALT),
            "shift" | "shft" => Ok(Self::SHIFT),
            "meta" | "super" | "win" | "windows" | "gui" => Ok(Self::META),
            _ => Err(HotkeyResolverError::UnknownModifier(raw.to_string())),
        }
    }

    fn merge(
        &mut self,
        other: Self,
        strict: bool,
        raw_stroke: &str,
    ) -> Result<(), HotkeyResolverError> {
        if other.primary {
            if strict && self.primary {
                return Err(HotkeyResolverError::DuplicateModifier {
                    modifier: "Primary".to_string(),
                    raw: raw_stroke.to_string(),
                });
            }
            self.primary = true;
        }
        if other.alt {
            if strict && self.alt {
                return Err(HotkeyResolverError::DuplicateModifier {
                    modifier: "Alt".to_string(),
                    raw: raw_stroke.to_string(),
                });
            }
            self.alt = true;
        }
        if other.shift {
            if strict && self.shift {
                return Err(HotkeyResolverError::DuplicateModifier {
                    modifier: "Shift".to_string(),
                    raw: raw_stroke.to_string(),
                });
            }
            self.shift = true;
        }
        if other.meta {
            if strict && self.meta {
                return Err(HotkeyResolverError::DuplicateModifier {
                    modifier: "Meta".to_string(),
                    raw: raw_stroke.to_string(),
                });
            }
            self.meta = true;
        }
        Ok(())
    }
}

pub fn normalize_modifier_tokens(
    tokens: &[&str],
    platform: KeyPlatform,
    strict: bool,
) -> Result<NormalizedModifiers, HotkeyResolverError> {
    let mut mods = NormalizedModifiers::NONE;
    let joined = tokens.join("+");
    for token in tokens {
        let trimmed = token.trim();
        if trimmed.is_empty() {
            return Err(HotkeyResolverError::EmptyKeyToken);
        }
        let parsed = NormalizedModifiers::from_token(trimmed, platform)?;
        mods.merge(parsed, strict, &joined)?;
    }
    Ok(mods)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum KeyCode {
    A,
    B,
    C,
    D,
    E,
    F,
    G,
    H,
    I,
    J,
    K,
    L,
    M,
    N,
    O,
    P,
    Q,
    R,
    S,
    T,
    U,
    V,
    W,
    X,
    Y,
    Z,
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
    Backslash,
    Semicolon,
    Quote,
    BracketLeft,
    BracketRight,
    Minus,
    Equal,
    Grave,
}

impl KeyCode {
    pub const fn canonical_label(self) -> &'static str {
        match self {
            Self::A => "A",
            Self::B => "B",
            Self::C => "C",
            Self::D => "D",
            Self::E => "E",
            Self::F => "F",
            Self::G => "G",
            Self::H => "H",
            Self::I => "I",
            Self::J => "J",
            Self::K => "K",
            Self::L => "L",
            Self::M => "M",
            Self::N => "N",
            Self::O => "O",
            Self::P => "P",
            Self::Q => "Q",
            Self::R => "R",
            Self::S => "S",
            Self::T => "T",
            Self::U => "U",
            Self::V => "V",
            Self::W => "W",
            Self::X => "X",
            Self::Y => "Y",
            Self::Z => "Z",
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
            Self::Space => "Space",
            Self::Enter => "Enter",
            Self::Escape => "Escape",
            Self::Tab => "Tab",
            Self::Backspace => "Backspace",
            Self::Delete => "Delete",
            Self::Insert => "Insert",
            Self::Home => "Home",
            Self::End => "End",
            Self::PageUp => "PageUp",
            Self::PageDown => "PageDown",
            Self::ArrowUp => "ArrowUp",
            Self::ArrowDown => "ArrowDown",
            Self::ArrowLeft => "ArrowLeft",
            Self::ArrowRight => "ArrowRight",
            Self::Comma => "Comma",
            Self::Period => "Period",
            Self::Slash => "Slash",
            Self::Backslash => "Backslash",
            Self::Semicolon => "Semicolon",
            Self::Quote => "Quote",
            Self::BracketLeft => "BracketLeft",
            Self::BracketRight => "BracketRight",
            Self::Minus => "Minus",
            Self::Equal => "Equal",
            Self::Grave => "Grave",
        }
    }

    pub fn parse(raw: &str) -> Result<Self, HotkeyResolverError> {
        let lower = raw.trim().to_ascii_lowercase();
        match lower.as_str() {
            "a" => Ok(Self::A),
            "b" => Ok(Self::B),
            "c" => Ok(Self::C),
            "d" => Ok(Self::D),
            "e" => Ok(Self::E),
            "f" => Ok(Self::F),
            "g" => Ok(Self::G),
            "h" => Ok(Self::H),
            "i" => Ok(Self::I),
            "j" => Ok(Self::J),
            "k" => Ok(Self::K),
            "l" => Ok(Self::L),
            "m" => Ok(Self::M),
            "n" => Ok(Self::N),
            "o" => Ok(Self::O),
            "p" => Ok(Self::P),
            "q" => Ok(Self::Q),
            "r" => Ok(Self::R),
            "s" => Ok(Self::S),
            "t" => Ok(Self::T),
            "u" => Ok(Self::U),
            "v" => Ok(Self::V),
            "w" => Ok(Self::W),
            "x" => Ok(Self::X),
            "y" => Ok(Self::Y),
            "z" => Ok(Self::Z),
            "0" | "digit0" | "num0" => Ok(Self::Digit0),
            "1" | "digit1" | "num1" => Ok(Self::Digit1),
            "2" | "digit2" | "num2" => Ok(Self::Digit2),
            "3" | "digit3" | "num3" => Ok(Self::Digit3),
            "4" | "digit4" | "num4" => Ok(Self::Digit4),
            "5" | "digit5" | "num5" => Ok(Self::Digit5),
            "6" | "digit6" | "num6" => Ok(Self::Digit6),
            "7" | "digit7" | "num7" => Ok(Self::Digit7),
            "8" | "digit8" | "num8" => Ok(Self::Digit8),
            "9" | "digit9" | "num9" => Ok(Self::Digit9),
            "f1" => Ok(Self::F1),
            "f2" => Ok(Self::F2),
            "f3" => Ok(Self::F3),
            "f4" => Ok(Self::F4),
            "f5" => Ok(Self::F5),
            "f6" => Ok(Self::F6),
            "f7" => Ok(Self::F7),
            "f8" => Ok(Self::F8),
            "f9" => Ok(Self::F9),
            "f10" => Ok(Self::F10),
            "f11" => Ok(Self::F11),
            "f12" => Ok(Self::F12),
            "space" | "spacebar" => Ok(Self::Space),
            "enter" | "return" => Ok(Self::Enter),
            "escape" | "esc" => Ok(Self::Escape),
            "tab" => Ok(Self::Tab),
            "backspace" | "bs" => Ok(Self::Backspace),
            "delete" | "del" => Ok(Self::Delete),
            "insert" | "ins" => Ok(Self::Insert),
            "home" => Ok(Self::Home),
            "end" => Ok(Self::End),
            "pageup" | "pgup" => Ok(Self::PageUp),
            "pagedown" | "pgdn" => Ok(Self::PageDown),
            "arrowup" | "up" => Ok(Self::ArrowUp),
            "arrowdown" | "down" => Ok(Self::ArrowDown),
            "arrowleft" | "left" => Ok(Self::ArrowLeft),
            "arrowright" | "right" => Ok(Self::ArrowRight),
            "comma" | "," => Ok(Self::Comma),
            "period" | "dot" | "." => Ok(Self::Period),
            "slash" => Ok(Self::Slash),
            "backslash" | "\\" => Ok(Self::Backslash),
            "semicolon" | ";" => Ok(Self::Semicolon),
            "quote" | "'" => Ok(Self::Quote),
            "bracketleft" | "[" => Ok(Self::BracketLeft),
            "bracketright" | "]" => Ok(Self::BracketRight),
            "minus" | "hyphen" | "-" => Ok(Self::Minus),
            "equal" | "equals" | "=" => Ok(Self::Equal),
            "grave" | "backquote" | "`" => Ok(Self::Grave),
            _ => Err(HotkeyResolverError::UnknownKeyCode(raw.to_string())),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct KeyStroke {
    pub modifiers: NormalizedModifiers,
    pub key: KeyCode,
}

impl KeyStroke {
    pub const fn new(modifiers: NormalizedModifiers, key: KeyCode) -> Self {
        Self { modifiers, key }
    }

    pub fn parse(raw: &str, platform: KeyPlatform) -> Result<Self, HotkeyResolverError> {
        Self::parse_inner(raw, platform, false)
    }

    pub fn parse_strict(raw: &str, platform: KeyPlatform) -> Result<Self, HotkeyResolverError> {
        Self::parse_inner(raw, platform, true)
    }

    fn parse_inner(
        raw: &str,
        platform: KeyPlatform,
        strict: bool,
    ) -> Result<Self, HotkeyResolverError> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err(HotkeyResolverError::EmptyKeyStroke);
        }
        let mut modifiers = NormalizedModifiers::NONE;
        let mut primary_key: Option<KeyCode> = None;

        for part in trimmed.split('+') {
            let token = part.trim();
            if token.is_empty() {
                return Err(HotkeyResolverError::EmptyKeyToken);
            }
            if let Ok(parsed_mod) = NormalizedModifiers::from_token(token, platform) {
                modifiers.merge(parsed_mod, strict, trimmed)?;
            } else {
                let parsed_key = KeyCode::parse(token)?;
                if let Some(first_key) = primary_key {
                    return Err(HotkeyResolverError::MultiplePrimaryKeys {
                        first: first_key.canonical_label().to_string(),
                        second: parsed_key.canonical_label().to_string(),
                    });
                }
                primary_key = Some(parsed_key);
            }
        }

        match primary_key {
            Some(key) => Ok(Self { modifiers, key }),
            None => Err(HotkeyResolverError::MissingPrimaryKey(trimmed.to_string())),
        }
    }

    pub fn canonical_label(self) -> String {
        if self.modifiers.is_empty() {
            self.key.canonical_label().to_string()
        } else {
            format!(
                "{}+{}",
                self.modifiers.canonical_label(),
                self.key.canonical_label()
            )
        }
    }

    pub fn platform_label(self, platform: KeyPlatform) -> String {
        if self.modifiers.is_empty() {
            self.key.canonical_label().to_string()
        } else {
            format!(
                "{}+{}",
                self.modifiers.platform_label(platform),
                self.key.canonical_label()
            )
        }
    }
}

impl fmt::Display for KeyStroke {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.canonical_label())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct HotkeyChord {
    strokes: Vec<KeyStroke>,
}

impl HotkeyChord {
    pub fn new(strokes: Vec<KeyStroke>) -> Result<Self, HotkeyResolverError> {
        if strokes.is_empty() {
            return Err(HotkeyResolverError::EmptyChordExpression);
        }
        if strokes.len() > MAX_CHORD_SEQUENCE_LEN {
            return Err(HotkeyResolverError::SequenceTooLong {
                len: strokes.len(),
                max: MAX_CHORD_SEQUENCE_LEN,
            });
        }
        Ok(Self { strokes })
    }

    pub fn single(stroke: KeyStroke) -> Self {
        Self {
            strokes: vec![stroke],
        }
    }

    pub fn parse(raw: &str, platform: KeyPlatform) -> Result<Self, HotkeyResolverError> {
        Self::parse_inner(raw, platform, false)
    }

    pub fn parse_strict(raw: &str, platform: KeyPlatform) -> Result<Self, HotkeyResolverError> {
        Self::parse_inner(raw, platform, true)
    }

    fn parse_inner(
        raw: &str,
        platform: KeyPlatform,
        strict: bool,
    ) -> Result<Self, HotkeyResolverError> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err(HotkeyResolverError::EmptyChordExpression);
        }
        let segments: Vec<&str> = if trimmed.contains('>') {
            trimmed.split('>').collect()
        } else if trimmed.contains(',') && trimmed.len() > 1 {
            trimmed.split(',').collect()
        } else {
            trimmed.split_whitespace().collect()
        };

        let mut strokes = Vec::with_capacity(segments.len());
        for segment in segments {
            let seg = segment.trim();
            if seg.is_empty() {
                return Err(HotkeyResolverError::EmptyKeyStroke);
            }
            let stroke = KeyStroke::parse_inner(seg, platform, strict)?;
            strokes.push(stroke);
        }
        Self::new(strokes)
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

    pub fn is_multi_key(&self) -> bool {
        self.strokes.len() > 1
    }

    pub fn starts_with(&self, prefix: &Self) -> bool {
        if prefix.strokes.len() > self.strokes.len() {
            return false;
        }
        self.strokes
            .iter()
            .zip(prefix.strokes.iter())
            .all(|(left, right)| left == right)
    }

    pub fn is_proper_prefix_of(&self, other: &Self) -> bool {
        self.strokes.len() < other.strokes.len() && other.starts_with(self)
    }

    pub fn canonical_label(&self) -> String {
        self.strokes
            .iter()
            .map(|stroke| stroke.canonical_label())
            .collect::<Vec<String>>()
            .join(" ")
    }

    pub fn platform_label(&self, platform: KeyPlatform) -> String {
        self.strokes
            .iter()
            .map(|stroke| stroke.platform_label(platform))
            .collect::<Vec<String>>()
            .join(" ")
    }
}

impl fmt::Display for HotkeyChord {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.canonical_label())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub enum HotkeyScope {
    #[default]
    Global,
    Transport,
    Browser,
    Timeline,
    Mixer,
    Inspector,
    PianoRoll,
    Notation,
    Automation,
    MacroEditor,
    Modal,
}

impl HotkeyScope {
    pub const ALL: [Self; 11] = [
        Self::Global,
        Self::Transport,
        Self::Browser,
        Self::Timeline,
        Self::Mixer,
        Self::Inspector,
        Self::PianoRoll,
        Self::Notation,
        Self::Automation,
        Self::MacroEditor,
        Self::Modal,
    ];

    pub const fn priority(self) -> u16 {
        match self {
            Self::Global => 10,
            Self::Transport => 20,
            Self::Browser => 30,
            Self::Timeline => 40,
            Self::Mixer => 45,
            Self::Inspector => 50,
            Self::PianoRoll => 60,
            Self::Notation => 65,
            Self::Automation => 70,
            Self::MacroEditor => 80,
            Self::Modal => 100,
        }
    }

    pub const fn parent(self) -> Option<Self> {
        match self {
            Self::Global => None,
            Self::Transport
            | Self::Browser
            | Self::Timeline
            | Self::Mixer
            | Self::Inspector
            | Self::MacroEditor
            | Self::Modal => Some(Self::Global),
            Self::PianoRoll | Self::Notation | Self::Automation => Some(Self::Timeline),
        }
    }

    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Global => "全局",
            Self::Transport => "走带控制",
            Self::Browser => "素材浏览器",
            Self::Timeline => "时间轴",
            Self::Mixer => "混音台",
            Self::Inspector => "检查器",
            Self::PianoRoll => "钢琴卷帘",
            Self::Notation => "乐谱视图",
            Self::Automation => "自动化曲线",
            Self::MacroEditor => "宏脚本编辑器",
            Self::Modal => "模态弹窗",
        }
    }

    pub const fn canonical_key(self) -> &'static str {
        match self {
            Self::Global => "global",
            Self::Transport => "transport",
            Self::Browser => "browser",
            Self::Timeline => "timeline",
            Self::Mixer => "mixer",
            Self::Inspector => "inspector",
            Self::PianoRoll => "piano_roll",
            Self::Notation => "notation",
            Self::Automation => "automation",
            Self::MacroEditor => "macro_editor",
            Self::Modal => "modal",
        }
    }

    pub fn is_ancestor_of(self, candidate: Self) -> bool {
        let mut current = candidate.parent();
        while let Some(node) = current {
            if node == self {
                return true;
            }
            current = node.parent();
        }
        false
    }

    pub fn overrides(self, other: Self) -> bool {
        self.priority() > other.priority()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HotkeyBinding {
    pub id: String,
    pub command_id: String,
    pub scope: HotkeyScope,
    pub chord: HotkeyChord,
    pub weight: u16,
    pub allows_override: bool,
    pub allows_modal_escape: bool,
}

impl HotkeyBinding {
    pub fn new(
        id: impl Into<String>,
        command_id: impl Into<String>,
        scope: HotkeyScope,
        chord: HotkeyChord,
    ) -> Result<Self, HotkeyResolverError> {
        let binding_id = id.into().trim().to_string();
        if binding_id.is_empty() {
            return Err(HotkeyResolverError::EmptyBindingId);
        }
        let command = command_id.into().trim().to_string();
        if command.is_empty() {
            return Err(HotkeyResolverError::EmptyCommandId);
        }
        Ok(Self {
            id: binding_id,
            command_id: command,
            scope,
            chord,
            weight: 0,
            allows_override: true,
            allows_modal_escape: false,
        })
    }

    pub fn with_weight(mut self, weight: u16) -> Self {
        self.weight = weight;
        self
    }

    pub fn with_allows_override(mut self, allows_override: bool) -> Self {
        self.allows_override = allows_override;
        self
    }

    pub fn with_allows_modal_escape(mut self, allows_modal_escape: bool) -> Self {
        self.allows_modal_escape = allows_modal_escape;
        self
    }

    fn sort_key(&self) -> (u16, String, u16, String) {
        (
            self.scope.priority(),
            self.chord.canonical_label(),
            u16::MAX - self.weight,
            self.id.clone(),
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ConflictKind {
    SameScopeDuplicate,
    SameScopePrefixCollision,
    CrossScopeShadow,
    CrossScopePrefixShadow,
    ReservedKeyViolation,
}

impl ConflictKind {
    pub const fn canonical_key(self) -> &'static str {
        match self {
            Self::SameScopeDuplicate => "same_scope_duplicate",
            Self::SameScopePrefixCollision => "same_scope_prefix_collision",
            Self::CrossScopeShadow => "cross_scope_shadow",
            Self::CrossScopePrefixShadow => "cross_scope_prefix_shadow",
            Self::ReservedKeyViolation => "reserved_key_violation",
        }
    }

    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::SameScopeDuplicate => "同作用域重复绑定",
            Self::SameScopePrefixCollision => "同作用域多键前缀冲突",
            Self::CrossScopeShadow => "跨作用域遮蔽",
            Self::CrossScopePrefixShadow => "跨作用域前缀遮蔽",
            Self::ReservedKeyViolation => "保留键冲突",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ConflictSeverity {
    Blocking,
    Warning,
    Info,
}

impl ConflictSeverity {
    pub const fn canonical_key(self) -> &'static str {
        match self {
            Self::Blocking => "blocking",
            Self::Warning => "warning",
            Self::Info => "info",
        }
    }

    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Blocking => "阻塞",
            Self::Warning => "警告",
            Self::Info => "提示",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ReservedKeyKind {
    FocusTraverseForward,
    FocusTraverseBackward,
    RegionJumpForward,
    RegionJumpBackward,
    ModalEscape,
    SystemCloseWindow,
}

impl ReservedKeyKind {
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::FocusTraverseForward => "无障碍焦点顺移",
            Self::FocusTraverseBackward => "无障碍焦点逆移",
            Self::RegionJumpForward => "区域焦点顺跳",
            Self::RegionJumpBackward => "区域焦点逆跳",
            Self::ModalEscape => "模态取消键保留",
            Self::SystemCloseWindow => "系统关闭窗口保留键",
        }
    }
}

pub fn check_reserved_key(binding: &HotkeyBinding) -> Option<ReservedKeyKind> {
    let first = binding.chord.strokes().first()?;
    match (first.key, first.modifiers) {
        (KeyCode::Tab, NormalizedModifiers::NONE) => Some(ReservedKeyKind::FocusTraverseForward),
        (KeyCode::Tab, NormalizedModifiers::SHIFT) => Some(ReservedKeyKind::FocusTraverseBackward),
        (KeyCode::F6, NormalizedModifiers::NONE) => Some(ReservedKeyKind::RegionJumpForward),
        (KeyCode::F6, NormalizedModifiers::SHIFT) => Some(ReservedKeyKind::RegionJumpBackward),
        (KeyCode::F4, NormalizedModifiers::ALT) => Some(ReservedKeyKind::SystemCloseWindow),
        (KeyCode::Escape, NormalizedModifiers::NONE) => {
            if binding.scope == HotkeyScope::Modal && binding.allows_modal_escape {
                None
            } else {
                Some(ReservedKeyKind::ModalEscape)
            }
        }
        _ => None,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConflictRecord {
    pub kind: ConflictKind,
    pub severity: ConflictSeverity,
    pub scope: HotkeyScope,
    pub other_scope: Option<HotkeyScope>,
    pub chord: String,
    pub other_chord: Option<String>,
    pub primary_binding_id: String,
    pub primary_command_id: String,
    pub secondary_binding_id: Option<String>,
    pub secondary_command_id: Option<String>,
    pub message_zh: String,
}

impl ConflictRecord {
    fn sort_key(&self) -> (u8, u8, String, String, String, String) {
        let sev_rank = match self.severity {
            ConflictSeverity::Blocking => 0,
            ConflictSeverity::Warning => 1,
            ConflictSeverity::Info => 2,
        };
        let kind_rank = match self.kind {
            ConflictKind::SameScopeDuplicate => 0,
            ConflictKind::SameScopePrefixCollision => 1,
            ConflictKind::ReservedKeyViolation => 2,
            ConflictKind::CrossScopeShadow => 3,
            ConflictKind::CrossScopePrefixShadow => 4,
        };
        let secondary_id = match &self.secondary_binding_id {
            Some(id) => id.clone(),
            None => String::new(),
        };
        let other_chord = match &self.other_chord {
            Some(val) => val.clone(),
            None => String::new(),
        };
        (
            sev_rank,
            kind_rank,
            self.scope.canonical_key().to_string(),
            self.chord.clone(),
            self.primary_binding_id.clone(),
            format!("{secondary_id}|{other_chord}"),
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConflictReport {
    pub schema_version: u32,
    pub total_bindings: usize,
    pub unique_chords: usize,
    pub conflicts: Vec<ConflictRecord>,
    pub blocking_count: usize,
    pub warning_count: usize,
    pub info_count: usize,
    pub deterministic_fingerprint: u64,
}

impl ConflictReport {
    pub fn is_clean(&self) -> bool {
        self.conflicts.is_empty()
    }

    pub fn is_zero_blocking(&self) -> bool {
        self.blocking_count == 0
    }

    pub fn to_deterministic_json(&self) -> String {
        let mut out = String::new();
        out.push('{');
        out.push_str(&format!("\"schema_version\":{},", self.schema_version));
        out.push_str(&format!("\"total_bindings\":{},", self.total_bindings));
        out.push_str(&format!("\"unique_chords\":{},", self.unique_chords));
        out.push_str(&format!("\"blocking_count\":{},", self.blocking_count));
        out.push_str(&format!("\"warning_count\":{},", self.warning_count));
        out.push_str(&format!("\"info_count\":{},", self.info_count));
        out.push_str(&format!(
            "\"deterministic_fingerprint\":\"{:016x}\",",
            self.deterministic_fingerprint
        ));
        out.push_str("\"conflicts\":[");
        for (idx, record) in self.conflicts.iter().enumerate() {
            if idx > 0 {
                out.push(',');
            }
            out.push('{');
            out.push_str(&format!("\"kind\":\"{}\",", record.kind.canonical_key()));
            out.push_str(&format!(
                "\"severity\":\"{}\",",
                record.severity.canonical_key()
            ));
            out.push_str(&format!("\"scope\":\"{}\",", record.scope.canonical_key()));
            match record.other_scope {
                Some(scope) => {
                    out.push_str(&format!("\"other_scope\":\"{}\",", scope.canonical_key()));
                }
                None => out.push_str("\"other_scope\":null,"),
            }
            out.push_str(&format!("\"chord\":\"{}\",", json_escape(&record.chord)));
            match &record.other_chord {
                Some(other) => {
                    out.push_str(&format!("\"other_chord\":\"{}\",", json_escape(other)));
                }
                None => out.push_str("\"other_chord\":null,"),
            }
            out.push_str(&format!(
                "\"primary_binding_id\":\"{}\",",
                json_escape(&record.primary_binding_id)
            ));
            out.push_str(&format!(
                "\"primary_command_id\":\"{}\",",
                json_escape(&record.primary_command_id)
            ));
            match &record.secondary_binding_id {
                Some(sec) => {
                    out.push_str(&format!(
                        "\"secondary_binding_id\":\"{}\",",
                        json_escape(sec)
                    ));
                }
                None => out.push_str("\"secondary_binding_id\":null,"),
            }
            match &record.secondary_command_id {
                Some(cmd) => {
                    out.push_str(&format!(
                        "\"secondary_command_id\":\"{}\",",
                        json_escape(cmd)
                    ));
                }
                None => out.push_str("\"secondary_command_id\":null,"),
            }
            out.push_str(&format!(
                "\"message_zh\":\"{}\"",
                json_escape(&record.message_zh)
            ));
            out.push('}');
        }
        out.push_str("]}");
        out
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ResolutionResult {
    Matched {
        binding: HotkeyBinding,
        shadowed_ids: Vec<String>,
    },
    PendingPrefix {
        candidates: Vec<HotkeyBinding>,
    },
    NoMatch,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeterministicCheckReport {
    pub is_deterministic: bool,
    pub fingerprint: u64,
    pub roundtrip_failures: Vec<String>,
    pub binding_count: usize,
}

#[derive(Debug, Clone, Default)]
pub struct HotkeyChordResolver {
    bindings: BTreeMap<String, HotkeyBinding>,
}

impl HotkeyChordResolver {
    pub fn new() -> Self {
        Self {
            bindings: BTreeMap::new(),
        }
    }

    pub fn from_bindings(bindings: Vec<HotkeyBinding>) -> Result<Self, HotkeyResolverError> {
        let mut resolver = Self::new();
        for binding in bindings {
            resolver.register(binding)?;
        }
        Ok(resolver)
    }

    pub fn register(&mut self, binding: HotkeyBinding) -> Result<(), HotkeyResolverError> {
        if binding.id.trim().is_empty() {
            return Err(HotkeyResolverError::EmptyBindingId);
        }
        if binding.command_id.trim().is_empty() {
            return Err(HotkeyResolverError::EmptyCommandId);
        }
        if self.bindings.contains_key(&binding.id) {
            return Err(HotkeyResolverError::DuplicateBindingId(binding.id));
        }
        self.bindings.insert(binding.id.clone(), binding);
        Ok(())
    }

    pub fn unregister(&mut self, binding_id: &str) -> Option<HotkeyBinding> {
        self.bindings.remove(binding_id)
    }

    pub fn len(&self) -> usize {
        self.bindings.len()
    }

    pub fn is_empty(&self) -> bool {
        self.bindings.is_empty()
    }

    pub fn sorted_bindings(&self) -> Vec<&HotkeyBinding> {
        let mut items: Vec<&HotkeyBinding> = self.bindings.values().collect();
        items.sort_by_key(|binding| binding.sort_key());
        items
    }

    fn effective_scope_set(active_scopes: &[HotkeyScope]) -> BTreeSet<HotkeyScope> {
        let mut expanded = BTreeSet::new();
        for &scope in active_scopes {
            expanded.insert(scope);
            let mut parent = scope.parent();
            while let Some(node) = parent {
                expanded.insert(node);
                parent = node.parent();
            }
        }
        expanded.insert(HotkeyScope::Global);
        expanded
    }

    pub fn resolve(
        &self,
        chord: &HotkeyChord,
        active_scopes: &[HotkeyScope],
    ) -> Result<ResolutionResult, HotkeyResolverError> {
        if active_scopes.is_empty() {
            return Err(HotkeyResolverError::EmptyScopeStack);
        }
        let scope_set = Self::effective_scope_set(active_scopes);

        let mut exact_matches: Vec<&HotkeyBinding> = Vec::new();
        let mut prefix_matches: Vec<&HotkeyBinding> = Vec::new();

        for binding in self.bindings.values() {
            if !scope_set.contains(&binding.scope) {
                continue;
            }
            if &binding.chord == chord {
                exact_matches.push(binding);
            } else if chord.is_proper_prefix_of(&binding.chord) {
                prefix_matches.push(binding);
            }
        }

        if !prefix_matches.is_empty() && exact_matches.is_empty() {
            prefix_matches.sort_by(|left, right| {
                right
                    .scope
                    .priority()
                    .cmp(&left.scope.priority())
                    .then_with(|| right.weight.cmp(&left.weight))
                    .then_with(|| left.id.cmp(&right.id))
            });
            return Ok(ResolutionResult::PendingPrefix {
                candidates: prefix_matches.into_iter().cloned().collect(),
            });
        }

        if exact_matches.is_empty() {
            return Ok(ResolutionResult::NoMatch);
        }

        exact_matches.sort_by(|left, right| {
            right
                .scope
                .priority()
                .cmp(&left.scope.priority())
                .then_with(|| right.weight.cmp(&left.weight))
                .then_with(|| left.id.cmp(&right.id))
        });

        let mut iter = exact_matches.into_iter();
        if let Some(winner) = iter.next() {
            let mut shadowed_ids: Vec<String> = iter.map(|item| item.id.clone()).collect();
            for candidate in prefix_matches {
                if candidate.scope.priority() >= winner.scope.priority() {
                    shadowed_ids.push(candidate.id.clone());
                }
            }
            shadowed_ids.sort();
            shadowed_ids.dedup();
            return Ok(ResolutionResult::Matched {
                binding: winner.clone(),
                shadowed_ids,
            });
        }

        Ok(ResolutionResult::NoMatch)
    }

    pub fn audit(&self) -> ConflictReport {
        let mut conflicts = Vec::new();
        let mut unique_chords = BTreeSet::new();
        let items: Vec<&HotkeyBinding> = self.bindings.values().collect();

        for binding in &items {
            unique_chords.insert(binding.chord.canonical_label());
            if let Some(reserved_kind) = check_reserved_key(binding) {
                conflicts.push(ConflictRecord {
                    kind: ConflictKind::ReservedKeyViolation,
                    severity: ConflictSeverity::Blocking,
                    scope: binding.scope,
                    other_scope: None,
                    chord: binding.chord.canonical_label(),
                    other_chord: None,
                    primary_binding_id: binding.id.clone(),
                    primary_command_id: binding.command_id.clone(),
                    secondary_binding_id: None,
                    secondary_command_id: None,
                    message_zh: format!(
                        "作用域「{}」的绑定「{}」占用了保留键「{}」（{}）",
                        binding.scope.label_zh(),
                        binding.id,
                        binding.chord.canonical_label(),
                        reserved_kind.label_zh()
                    ),
                });
            }
        }

        for i in 0..items.len() {
            for j in (i + 1)..items.len() {
                let left = items[i];
                let right = items[j];
                if left.scope == right.scope {
                    if left.chord == right.chord {
                        let chord_label = left.chord.canonical_label();
                        conflicts.push(ConflictRecord {
                            kind: ConflictKind::SameScopeDuplicate,
                            severity: ConflictSeverity::Blocking,
                            scope: left.scope,
                            other_scope: Some(right.scope),
                            chord: chord_label.clone(),
                            other_chord: Some(chord_label.clone()),
                            primary_binding_id: left.id.clone(),
                            primary_command_id: left.command_id.clone(),
                            secondary_binding_id: Some(right.id.clone()),
                            secondary_command_id: Some(right.command_id.clone()),
                            message_zh: format!(
                                "作用域「{}」存在重复快捷键「{}」：绑定「{}」与「{}」冲突",
                                left.scope.label_zh(),
                                chord_label,
                                left.id,
                                right.id
                            ),
                        });
                    } else if left.chord.is_proper_prefix_of(&right.chord)
                        || right.chord.is_proper_prefix_of(&left.chord)
                    {
                        let (prefix_b, full_b) = if left.chord.is_proper_prefix_of(&right.chord) {
                            (left, right)
                        } else {
                            (right, left)
                        };
                        conflicts.push(ConflictRecord {
                            kind: ConflictKind::SameScopePrefixCollision,
                            severity: ConflictSeverity::Blocking,
                            scope: prefix_b.scope,
                            other_scope: Some(full_b.scope),
                            chord: prefix_b.chord.canonical_label(),
                            other_chord: Some(full_b.chord.canonical_label()),
                            primary_binding_id: prefix_b.id.clone(),
                            primary_command_id: prefix_b.command_id.clone(),
                            secondary_binding_id: Some(full_b.id.clone()),
                            secondary_command_id: Some(full_b.command_id.clone()),
                            message_zh: format!(
                                "作用域「{}」存在多键前缀冲突：「{}」（{}）是「{}」（{}）的真前缀",
                                prefix_b.scope.label_zh(),
                                prefix_b.chord.canonical_label(),
                                prefix_b.id,
                                full_b.chord.canonical_label(),
                                full_b.id
                            ),
                        });
                    }
                } else {
                    let scopes_related = left.scope.is_ancestor_of(right.scope)
                        || right.scope.is_ancestor_of(left.scope)
                        || left.scope == HotkeyScope::Modal
                        || right.scope == HotkeyScope::Modal;
                    if !scopes_related {
                        continue;
                    }
                    let (higher, lower) = if left.scope.priority() >= right.scope.priority() {
                        (left, right)
                    } else {
                        (right, left)
                    };
                    if higher.chord == lower.chord {
                        let severity = if lower.allows_override {
                            ConflictSeverity::Info
                        } else {
                            ConflictSeverity::Warning
                        };
                        conflicts.push(ConflictRecord {
                            kind: ConflictKind::CrossScopeShadow,
                            severity,
                            scope: higher.scope,
                            other_scope: Some(lower.scope),
                            chord: higher.chord.canonical_label(),
                            other_chord: Some(lower.chord.canonical_label()),
                            primary_binding_id: higher.id.clone(),
                            primary_command_id: higher.command_id.clone(),
                            secondary_binding_id: Some(lower.id.clone()),
                            secondary_command_id: Some(lower.command_id.clone()),
                            message_zh: format!(
                                "高优先级作用域「{}」的绑定「{}」遮蔽了「{}」的绑定「{}」（快捷键：{}）",
                                higher.scope.label_zh(),
                                higher.id,
                                lower.scope.label_zh(),
                                lower.id,
                                higher.chord.canonical_label()
                            ),
                        });
                    } else if higher.chord.is_proper_prefix_of(&lower.chord)
                        || lower.chord.is_proper_prefix_of(&higher.chord)
                    {
                        conflicts.push(ConflictRecord {
                            kind: ConflictKind::CrossScopePrefixShadow,
                            severity: ConflictSeverity::Warning,
                            scope: higher.scope,
                            other_scope: Some(lower.scope),
                            chord: higher.chord.canonical_label(),
                            other_chord: Some(lower.chord.canonical_label()),
                            primary_binding_id: higher.id.clone(),
                            primary_command_id: higher.command_id.clone(),
                            secondary_binding_id: Some(lower.id.clone()),
                            secondary_command_id: Some(lower.command_id.clone()),
                            message_zh: format!(
                                "跨作用域多键前缀遮蔽：「{}」（{}）的「{}」与「{}」（{}）的「{}」相互影响",
                                higher.scope.label_zh(),
                                higher.id,
                                higher.chord.canonical_label(),
                                lower.scope.label_zh(),
                                lower.id,
                                lower.chord.canonical_label()
                            ),
                        });
                    }
                }
            }
        }

        conflicts.sort_by_key(|record| record.sort_key());

        let mut blocking_count = 0usize;
        let mut warning_count = 0usize;
        let mut info_count = 0usize;
        for record in &conflicts {
            match record.severity {
                ConflictSeverity::Blocking => blocking_count += 1,
                ConflictSeverity::Warning => warning_count += 1,
                ConflictSeverity::Info => info_count += 1,
            }
        }

        let fingerprint = self.compute_fingerprint_with_conflicts(&conflicts);

        ConflictReport {
            schema_version: HOTKEY_CHORD_SCHEMA_VERSION,
            total_bindings: items.len(),
            unique_chords: unique_chords.len(),
            conflicts,
            blocking_count,
            warning_count,
            info_count,
            deterministic_fingerprint: fingerprint,
        }
    }

    pub fn canonical_fingerprint(&self) -> u64 {
        let report = self.audit();
        report.deterministic_fingerprint
    }

    fn compute_fingerprint_with_conflicts(&self, conflicts: &[ConflictRecord]) -> u64 {
        let mut hash = FNV_OFFSET_BASIS;
        hash_u32(&mut hash, HOTKEY_CHORD_SCHEMA_VERSION);
        for binding in self.sorted_bindings() {
            hash_str(&mut hash, &binding.id);
            hash_str(&mut hash, &binding.command_id);
            hash_str(&mut hash, binding.scope.canonical_key());
            hash_str(&mut hash, &binding.chord.canonical_label());
            hash_u16(&mut hash, binding.weight);
            hash_byte(&mut hash, binding.allows_override as u8);
            hash_byte(&mut hash, binding.allows_modal_escape as u8);
        }
        for record in conflicts {
            hash_str(&mut hash, record.kind.canonical_key());
            hash_str(&mut hash, record.severity.canonical_key());
            hash_str(&mut hash, record.scope.canonical_key());
            hash_str(&mut hash, &record.chord);
            hash_str(&mut hash, &record.primary_binding_id);
            if let Some(sec) = &record.secondary_binding_id {
                hash_str(&mut hash, sec);
            }
        }
        hash
    }

    pub fn verify_determinism(&self) -> DeterministicCheckReport {
        let first_report = self.audit();
        let second_report = self.audit();
        let mut roundtrip_failures = Vec::new();

        for binding in self.sorted_bindings() {
            let label = binding.chord.canonical_label();
            match HotkeyChord::parse(&label, KeyPlatform::Windows) {
                Ok(reparsed) => {
                    if reparsed != binding.chord {
                        roundtrip_failures.push(format!(
                            "绑定「{}」的快捷键往返解析不一致：{}",
                            binding.id, label
                        ));
                    }
                }
                Err(err) => {
                    roundtrip_failures.push(format!(
                        "绑定「{}」的快捷键无法重新解析（{}）：{}",
                        binding.id, label, err
                    ));
                }
            }
        }

        let is_deterministic = first_report.deterministic_fingerprint
            == second_report.deterministic_fingerprint
            && first_report.to_deterministic_json() == second_report.to_deterministic_json()
            && roundtrip_failures.is_empty();

        DeterministicCheckReport {
            is_deterministic,
            fingerprint: first_report.deterministic_fingerprint,
            roundtrip_failures,
            binding_count: self.bindings.len(),
        }
    }

    pub fn to_deterministic_json(&self) -> String {
        let report = self.audit();
        report.to_deterministic_json()
    }
}

fn hash_byte(state: &mut u64, value: u8) {
    *state ^= value as u64;
    *state = state.wrapping_mul(FNV_PRIME);
}

fn hash_u16(state: &mut u64, value: u16) {
    for byte in value.to_le_bytes() {
        hash_byte(state, byte);
    }
}

fn hash_u32(state: &mut u64, value: u32) {
    for byte in value.to_le_bytes() {
        hash_byte(state, byte);
    }
}

fn hash_str(state: &mut u64, value: &str) {
    for byte in value.as_bytes() {
        hash_byte(state, *byte);
    }
    hash_byte(state, 0xff);
}

fn json_escape(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c => out.push(c),
        }
    }
    out
}

#[cfg(test)]
mod tests;
