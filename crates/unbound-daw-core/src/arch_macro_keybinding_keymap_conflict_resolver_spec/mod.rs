use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MAX_CHORD_STEPS: usize = 4;
const MAX_SCOPE_DEPTH: usize = 16;
const MAX_GUARD_DEPTH: usize = 12;
const MAX_MACRO_STEPS: usize = 128;
const MAX_MACRO_DEPTH: usize = 8;
const MAX_MACRO_EXPANSION_STEPS: usize = 512;
const DEFAULT_CHORD_TIMEOUT_MS: u64 = 1200;
const MIN_CHORD_TIMEOUT_MS: u64 = 100;
const MAX_CHORD_TIMEOUT_MS: u64 = 10000;
const FNV_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV_PRIME: u64 = 0x100000001b3;

const MOD_PRIMARY: u16 = 1 << 0;
const MOD_SECONDARY: u16 = 1 << 1;
const MOD_ALT: u16 = 1 << 2;
const MOD_SHIFT: u16 = 1 << 3;
const MOD_META: u16 = 1 << 4;
const MOD_CTRL: u16 = 1 << 5;
const MOD_FN: u16 = 1 << 6;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum KeymapErrorCode {
    EmptyIdentifier,
    InvalidModifier,
    InvalidKeyCode,
    InvalidChord,
    ChordTooLong,
    InvalidTimeout,
    DuplicateScope,
    ScopeNotFound,
    ScopeCycle,
    ScopeDepthExceeded,
    OrphanScopeParent,
    InvalidGuard,
    GuardDepthExceeded,
    DuplicateBinding,
    BindingNotFound,
    ReservedShortcut,
    DuplicateMacro,
    MacroNotFound,
    MacroCycle,
    MacroStepLimitExceeded,
    MacroDepthExceeded,
    MacroExpansionLimitExceeded,
    UnknownCommand,
    InvalidSnapshotFormat,
    InvalidRepeatCount,
    MacroSelfTrigger,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeymapError {
    pub code: KeymapErrorCode,
    pub message: String,
}

impl KeymapError {
    pub fn new(code: KeymapErrorCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }
}

impl fmt::Display for KeymapError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.message)
    }
}

impl Error for KeymapError {}

fn validate_non_empty_id(value: &str, label: &str) -> Result<String, KeymapError> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err(KeymapError::new(
            KeymapErrorCode::EmptyIdentifier,
            format!("{}不能为空", label),
        ));
    }
    if trimmed.contains('\n') || trimmed.contains('\r') || trimmed.contains('\t') {
        return Err(KeymapError::new(
            KeymapErrorCode::EmptyIdentifier,
            format!("{}包含非法控制字符：{}", label, trimmed),
        ));
    }
    Ok(trimmed.to_string())
}

fn fnv1a_update(mut hash: u64, bytes: &[u8]) -> u64 {
    for &b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

fn fnv1a_update_str(hash: u64, s: &str) -> u64 {
    let h = fnv1a_update(hash, s.as_bytes());
    fnv1a_update(h, &[0xff])
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PlatformKind {
    Windows,
    MacOs,
    Linux,
    Standard,
}

impl PlatformKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Windows => "windows",
            Self::MacOs => "macos",
            Self::Linux => "linux",
            Self::Standard => "standard",
        }
    }

    pub fn parse(raw: &str) -> Result<Self, KeymapError> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "windows" | "win" | "win32" | "win64" => Ok(Self::Windows),
            "macos" | "mac" | "darwin" | "osx" => Ok(Self::MacOs),
            "linux" | "x11" | "wayland" => Ok(Self::Linux),
            "standard" | "any" | "all" | "cross" => Ok(Self::Standard),
            other => Err(KeymapError::new(
                KeymapErrorCode::InvalidModifier,
                format!("不支持的目标平台标识：{}", other),
            )),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CanonicalModifier {
    Primary,
    Secondary,
    Alt,
    Shift,
    Meta,
    Ctrl,
    Fn,
}

impl CanonicalModifier {
    pub fn bit(self) -> u16 {
        match self {
            Self::Primary => MOD_PRIMARY,
            Self::Secondary => MOD_SECONDARY,
            Self::Alt => MOD_ALT,
            Self::Shift => MOD_SHIFT,
            Self::Meta => MOD_META,
            Self::Ctrl => MOD_CTRL,
            Self::Fn => MOD_FN,
        }
    }

    pub fn canonical_name(self) -> &'static str {
        match self {
            Self::Primary => "Primary",
            Self::Secondary => "Secondary",
            Self::Alt => "Alt",
            Self::Shift => "Shift",
            Self::Meta => "Meta",
            Self::Ctrl => "Ctrl",
            Self::Fn => "Fn",
        }
    }

    pub fn display_label(self, platform: PlatformKind) -> &'static str {
        match (platform, self) {
            (PlatformKind::MacOs, Self::Primary) => "Cmd",
            (PlatformKind::MacOs, Self::Secondary) => "Ctrl",
            (PlatformKind::MacOs, Self::Alt) => "Option",
            (PlatformKind::MacOs, Self::Shift) => "Shift",
            (PlatformKind::MacOs, Self::Meta) => "Cmd",
            (PlatformKind::MacOs, Self::Ctrl) => "Ctrl",
            (PlatformKind::MacOs, Self::Fn) => "Fn",
            (PlatformKind::Windows, Self::Primary) => "Ctrl",
            (PlatformKind::Windows, Self::Secondary) => "Win",
            (PlatformKind::Windows, Self::Alt) => "Alt",
            (PlatformKind::Windows, Self::Shift) => "Shift",
            (PlatformKind::Windows, Self::Meta) => "Win",
            (PlatformKind::Windows, Self::Ctrl) => "Ctrl",
            (PlatformKind::Windows, Self::Fn) => "Fn",
            (PlatformKind::Linux, Self::Primary) => "Ctrl",
            (PlatformKind::Linux, Self::Secondary) => "Super",
            (PlatformKind::Linux, Self::Alt) => "Alt",
            (PlatformKind::Linux, Self::Shift) => "Shift",
            (PlatformKind::Linux, Self::Meta) => "Super",
            (PlatformKind::Linux, Self::Ctrl) => "Ctrl",
            (PlatformKind::Linux, Self::Fn) => "Fn",
            (PlatformKind::Standard, _) => self.canonical_name(),
        }
    }

    pub fn normalize_token(raw: &str, platform: PlatformKind) -> Result<Self, KeymapError> {
        let lower = raw.trim().to_ascii_lowercase();
        match lower.as_str() {
            "primary" | "accel" | "accelerator" | "mod" => Ok(Self::Primary),
            "secondary" => Ok(Self::Secondary),
            "alt" | "option" | "opt" => Ok(Self::Alt),
            "shift" | "shft" => Ok(Self::Shift),
            "fn" | "function" => Ok(Self::Fn),
            "cmd" | "command" => match platform {
                PlatformKind::MacOs => Ok(Self::Primary),
                PlatformKind::Standard => Ok(Self::Meta),
                PlatformKind::Windows | PlatformKind::Linux => Ok(Self::Secondary),
            },
            "ctrl" | "control" | "ctl" => match platform {
                PlatformKind::Windows | PlatformKind::Linux => Ok(Self::Primary),
                PlatformKind::MacOs => Ok(Self::Secondary),
                PlatformKind::Standard => Ok(Self::Ctrl),
            },
            "meta" | "super" | "win" | "windows" | "logo" | "gui" => match platform {
                PlatformKind::MacOs => Ok(Self::Primary),
                PlatformKind::Windows | PlatformKind::Linux => Ok(Self::Secondary),
                PlatformKind::Standard => Ok(Self::Meta),
            },
            other => Err(KeymapError::new(
                KeymapErrorCode::InvalidModifier,
                format!("无法识别的修饰键标识：{}", other),
            )),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct ModifierMask(u16);

impl ModifierMask {
    pub fn empty() -> Self {
        Self(0)
    }

    pub fn from_bits(bits: u16) -> Self {
        let allowed =
            MOD_PRIMARY | MOD_SECONDARY | MOD_ALT | MOD_SHIFT | MOD_META | MOD_CTRL | MOD_FN;
        Self(bits & allowed)
    }

    pub fn bits(self) -> u16 {
        self.0
    }

    pub fn is_empty(self) -> bool {
        self.0 == 0
    }

    pub fn contains(self, modifier: CanonicalModifier) -> bool {
        (self.0 & modifier.bit()) != 0
    }

    pub fn with(self, modifier: CanonicalModifier) -> Self {
        Self(self.0 | modifier.bit())
    }

    pub fn without(self, modifier: CanonicalModifier) -> Self {
        Self(self.0 & !modifier.bit())
    }

    pub fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    pub fn intersection(self, other: Self) -> Self {
        Self(self.0 & other.0)
    }

    pub fn is_subset_of(self, other: Self) -> bool {
        (self.0 & other.0) == self.0
    }

    pub fn count(self) -> u32 {
        self.0.count_ones()
    }

    pub fn normalize_for_platform(self, platform: PlatformKind) -> Self {
        let mut out = Self::empty();
        for m in self.iter() {
            let mapped = match (platform, m) {
                (PlatformKind::MacOs, CanonicalModifier::Meta) => CanonicalModifier::Primary,
                (PlatformKind::MacOs, CanonicalModifier::Ctrl) => CanonicalModifier::Secondary,
                (PlatformKind::Windows | PlatformKind::Linux, CanonicalModifier::Ctrl) => {
                    CanonicalModifier::Primary
                }
                (PlatformKind::Windows | PlatformKind::Linux, CanonicalModifier::Meta) => {
                    CanonicalModifier::Secondary
                }
                (_, other) => other,
            };
            out = out.with(mapped);
        }
        out
    }

    pub fn iter(self) -> Vec<CanonicalModifier> {
        let ordered = [
            CanonicalModifier::Primary,
            CanonicalModifier::Secondary,
            CanonicalModifier::Ctrl,
            CanonicalModifier::Meta,
            CanonicalModifier::Alt,
            CanonicalModifier::Shift,
            CanonicalModifier::Fn,
        ];
        let mut out = Vec::new();
        for m in ordered {
            if self.contains(m) {
                out.push(m);
            }
        }
        out
    }

    pub fn format_canonical(self) -> String {
        let mut parts = Vec::new();
        for m in self.iter() {
            parts.push(m.canonical_name());
        }
        parts.join("+")
    }

    pub fn format_for_platform(self, platform: PlatformKind) -> String {
        let mut parts = Vec::new();
        for m in self.iter() {
            parts.push(m.display_label(platform));
        }
        parts.join("+")
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum KeyCode {
    Char(char),
    Function(u8),
    Numpad(u8),
    ArrowUp,
    ArrowDown,
    ArrowLeft,
    ArrowRight,
    Home,
    End,
    PageUp,
    PageDown,
    Tab,
    Enter,
    Space,
    Backspace,
    Delete,
    Insert,
    Escape,
    Plus,
    Minus,
    Comma,
    Period,
    Slash,
    Backslash,
    Semicolon,
    Quote,
    BracketLeft,
    BracketRight,
    Backtick,
    Equal,
    MediaPlayPause,
    MediaStop,
    MediaNext,
    MediaPrev,
}

impl KeyCode {
    pub fn parse(raw: &str) -> Result<Self, KeymapError> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err(KeymapError::new(
                KeymapErrorCode::InvalidKeyCode,
                "键码不能为空",
            ));
        }
        let lower = trimmed.to_ascii_lowercase();
        match lower.as_str() {
            "up" | "arrowup" => return Ok(Self::ArrowUp),
            "down" | "arrowdown" => return Ok(Self::ArrowDown),
            "left" | "arrowleft" => return Ok(Self::ArrowLeft),
            "right" | "arrowright" => return Ok(Self::ArrowRight),
            "home" => return Ok(Self::Home),
            "end" => return Ok(Self::End),
            "pageup" | "pgup" => return Ok(Self::PageUp),
            "pagedown" | "pgdn" => return Ok(Self::PageDown),
            "tab" => return Ok(Self::Tab),
            "enter" | "return" => return Ok(Self::Enter),
            "space" | "spacebar" => return Ok(Self::Space),
            "backspace" | "bksp" => return Ok(Self::Backspace),
            "delete" | "del" => return Ok(Self::Delete),
            "insert" | "ins" => return Ok(Self::Insert),
            "escape" | "esc" => return Ok(Self::Escape),
            "plus" | "+" => return Ok(Self::Plus),
            "minus" | "-" => return Ok(Self::Minus),
            "comma" | "," => return Ok(Self::Comma),
            "period" | "dot" | "." => return Ok(Self::Period),
            "slash" => return Ok(Self::Slash),
            "backslash" | "\\" => return Ok(Self::Backslash),
            "semicolon" | ";" => return Ok(Self::Semicolon),
            "quote" | "'" => return Ok(Self::Quote),
            "bracketleft" | "[" => return Ok(Self::BracketLeft),
            "bracketright" | "]" => return Ok(Self::BracketRight),
            "backtick" | "grave" | "`" => return Ok(Self::Backtick),
            "equal" | "equals" | "=" => return Ok(Self::Equal),
            "mediaplaypause" | "playpause" => return Ok(Self::MediaPlayPause),
            "mediastop" | "stop" => return Ok(Self::MediaStop),
            "medianext" | "nexttrack" => return Ok(Self::MediaNext),
            "mediaprev" | "prevtrack" => return Ok(Self::MediaPrev),
            _ => {}
        }
        if let Some(rest) = lower.strip_prefix('f')
            && !rest.is_empty()
            && rest.chars().all(|c| c.is_ascii_digit())
            && let Ok(num) = rest.parse::<u8>()
            && (1..=24).contains(&num)
        {
            return Ok(Self::Function(num));
        }
        if let Some(rest) = lower.strip_prefix("numpad")
            && rest.len() == 1
            && let Ok(num) = rest.parse::<u8>()
            && num <= 9
        {
            return Ok(Self::Numpad(num));
        }
        let mut chars = lower.chars();
        if let Some(ch) = chars.next()
            && chars.next().is_none()
            && ch.is_ascii_alphanumeric()
        {
            return Ok(Self::Char(ch.to_ascii_uppercase()));
        }
        Err(KeymapError::new(
            KeymapErrorCode::InvalidKeyCode,
            format!("无法识别的键码：{}", trimmed),
        ))
    }

    pub fn canonical_name(self) -> String {
        match self {
            Self::Char(c) => c.to_ascii_uppercase().to_string(),
            Self::Function(n) => format!("F{}", n),
            Self::Numpad(n) => format!("Numpad{}", n),
            Self::ArrowUp => "ArrowUp".to_string(),
            Self::ArrowDown => "ArrowDown".to_string(),
            Self::ArrowLeft => "ArrowLeft".to_string(),
            Self::ArrowRight => "ArrowRight".to_string(),
            Self::Home => "Home".to_string(),
            Self::End => "End".to_string(),
            Self::PageUp => "PageUp".to_string(),
            Self::PageDown => "PageDown".to_string(),
            Self::Tab => "Tab".to_string(),
            Self::Enter => "Enter".to_string(),
            Self::Space => "Space".to_string(),
            Self::Backspace => "Backspace".to_string(),
            Self::Delete => "Delete".to_string(),
            Self::Insert => "Insert".to_string(),
            Self::Escape => "Escape".to_string(),
            Self::Plus => "Plus".to_string(),
            Self::Minus => "Minus".to_string(),
            Self::Comma => "Comma".to_string(),
            Self::Period => "Period".to_string(),
            Self::Slash => "Slash".to_string(),
            Self::Backslash => "Backslash".to_string(),
            Self::Semicolon => "Semicolon".to_string(),
            Self::Quote => "Quote".to_string(),
            Self::BracketLeft => "BracketLeft".to_string(),
            Self::BracketRight => "BracketRight".to_string(),
            Self::Backtick => "Backtick".to_string(),
            Self::Equal => "Equal".to_string(),
            Self::MediaPlayPause => "MediaPlayPause".to_string(),
            Self::MediaStop => "MediaStop".to_string(),
            Self::MediaNext => "MediaNext".to_string(),
            Self::MediaPrev => "MediaPrev".to_string(),
        }
    }

    pub fn is_printable_bare(self) -> bool {
        matches!(
            self,
            Self::Char(_)
                | Self::Plus
                | Self::Minus
                | Self::Comma
                | Self::Period
                | Self::Slash
                | Self::Backslash
                | Self::Semicolon
                | Self::Quote
                | Self::BracketLeft
                | Self::BracketRight
                | Self::Backtick
                | Self::Equal
                | Self::Space
        )
    }

    pub fn validate(self) -> Result<(), KeymapError> {
        match self {
            Self::Function(n) if !(1..=24).contains(&n) => Err(KeymapError::new(
                KeymapErrorCode::InvalidKeyCode,
                format!("功能键编号超出范围（1-24）：{}", n),
            )),
            Self::Numpad(n) if n > 9 => Err(KeymapError::new(
                KeymapErrorCode::InvalidKeyCode,
                format!("小键盘数字超出范围（0-9）：{}", n),
            )),
            Self::Char(c) if !c.is_ascii_alphanumeric() => Err(KeymapError::new(
                KeymapErrorCode::InvalidKeyCode,
                format!("字符键仅支持 ASCII 字母或数字：{}", c),
            )),
            _ => Ok(()),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct KeyStroke {
    pub modifiers: ModifierMask,
    pub key: KeyCode,
}

impl KeyStroke {
    pub fn new(modifiers: ModifierMask, key: KeyCode) -> Result<Self, KeymapError> {
        key.validate()?;
        let normalized_key = match key {
            KeyCode::Char(c) => KeyCode::Char(c.to_ascii_uppercase()),
            other => other,
        };
        Ok(Self {
            modifiers,
            key: normalized_key,
        })
    }

    pub fn parse(raw: &str, platform: PlatformKind) -> Result<Self, KeymapError> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err(KeymapError::new(
                KeymapErrorCode::InvalidChord,
                "按键组合不能为空",
            ));
        }
        let segments: Vec<&str> = trimmed
            .split('+')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .collect();
        if segments.is_empty() {
            return Err(KeymapError::new(
                KeymapErrorCode::InvalidChord,
                format!("无效的按键组合：{}", trimmed),
            ));
        }
        let mut mask = ModifierMask::empty();
        for seg in &segments[..segments.len() - 1] {
            let m = CanonicalModifier::normalize_token(seg, platform)?;
            mask = mask.with(m);
        }
        let key = KeyCode::parse(segments[segments.len() - 1])?;
        Self::new(mask.normalize_for_platform(platform), key)
    }

    pub fn normalize_for_platform(self, platform: PlatformKind) -> Self {
        Self {
            modifiers: self.modifiers.normalize_for_platform(platform),
            key: self.key,
        }
    }

    pub fn format_canonical(self) -> String {
        if self.modifiers.is_empty() {
            self.key.canonical_name()
        } else {
            format!(
                "{}+{}",
                self.modifiers.format_canonical(),
                self.key.canonical_name()
            )
        }
    }

    pub fn format_for_platform(self, platform: PlatformKind) -> String {
        if self.modifiers.is_empty() {
            self.key.canonical_name()
        } else {
            format!(
                "{}+{}",
                self.modifiers.format_for_platform(platform),
                self.key.canonical_name()
            )
        }
    }

    pub fn has_non_shift_modifier(self) -> bool {
        let non_shift = self.modifiers.without(CanonicalModifier::Shift);
        !non_shift.is_empty()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ChordPrefixRelation {
    Identical,
    LeftPrefixesRight,
    RightPrefixesLeft,
    Disjoint,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct KeyChord {
    steps: Vec<KeyStroke>,
    timeout_ms: u64,
}

impl KeyChord {
    pub fn new(steps: Vec<KeyStroke>) -> Result<Self, KeymapError> {
        Self::with_timeout(steps, DEFAULT_CHORD_TIMEOUT_MS)
    }

    pub fn with_timeout(steps: Vec<KeyStroke>, timeout_ms: u64) -> Result<Self, KeymapError> {
        if steps.is_empty() {
            return Err(KeymapError::new(
                KeymapErrorCode::InvalidChord,
                "和弦键序至少包含一个按键步骤",
            ));
        }
        if steps.len() > MAX_CHORD_STEPS {
            return Err(KeymapError::new(
                KeymapErrorCode::ChordTooLong,
                format!(
                    "和弦键序长度超出上限（最大 {} 步，实际 {} 步）",
                    MAX_CHORD_STEPS,
                    steps.len()
                ),
            ));
        }
        if !(MIN_CHORD_TIMEOUT_MS..=MAX_CHORD_TIMEOUT_MS).contains(&timeout_ms) {
            return Err(KeymapError::new(
                KeymapErrorCode::InvalidTimeout,
                format!(
                    "和弦超时时间超出范围（{}-{} 毫秒，实际 {} 毫秒）",
                    MIN_CHORD_TIMEOUT_MS, MAX_CHORD_TIMEOUT_MS, timeout_ms
                ),
            ));
        }
        Ok(Self { steps, timeout_ms })
    }

    pub fn parse(raw: &str, platform: PlatformKind) -> Result<Self, KeymapError> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err(KeymapError::new(
                KeymapErrorCode::InvalidChord,
                "和弦键序文本不能为空",
            ));
        }
        let parts: Vec<&str> = if trimmed.contains('>') {
            trimmed
                .split('>')
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .collect()
        } else {
            trimmed
                .split_whitespace()
                .filter(|s| !s.is_empty())
                .collect()
        };
        let mut steps = Vec::with_capacity(parts.len());
        for part in parts {
            steps.push(KeyStroke::parse(part, platform)?);
        }
        Self::new(steps)
    }

    pub fn steps(&self) -> &[KeyStroke] {
        &self.steps
    }

    pub fn len(&self) -> usize {
        self.steps.len()
    }

    pub fn is_empty(&self) -> bool {
        self.steps.is_empty()
    }

    pub fn timeout_ms(&self) -> u64 {
        self.timeout_ms
    }

    pub fn normalize_for_platform(&self, platform: PlatformKind) -> Self {
        let steps = self
            .steps
            .iter()
            .map(|s| s.normalize_for_platform(platform))
            .collect();
        Self {
            steps,
            timeout_ms: self.timeout_ms,
        }
    }

    pub fn format_canonical(&self) -> String {
        self.steps
            .iter()
            .map(|s| s.format_canonical())
            .collect::<Vec<_>>()
            .join(" > ")
    }

    pub fn format_for_platform(&self, platform: PlatformKind) -> String {
        self.steps
            .iter()
            .map(|s| s.format_for_platform(platform))
            .collect::<Vec<_>>()
            .join(" > ")
    }

    pub fn prefix_relation(&self, other: &Self) -> ChordPrefixRelation {
        let min_len = self.steps.len().min(other.steps.len());
        for i in 0..min_len {
            if self.steps[i] != other.steps[i] {
                return ChordPrefixRelation::Disjoint;
            }
        }
        if self.steps.len() == other.steps.len() {
            ChordPrefixRelation::Identical
        } else if self.steps.len() < other.steps.len() {
            ChordPrefixRelation::LeftPrefixesRight
        } else {
            ChordPrefixRelation::RightPrefixesLeft
        }
    }

    pub fn starts_with_prefix(&self, prefix: &[KeyStroke]) -> bool {
        if prefix.len() > self.steps.len() {
            return false;
        }
        self.steps[..prefix.len()] == *prefix
    }

    pub fn is_bare_printable_first_step(&self) -> bool {
        match self.steps.first() {
            Some(s) => !s.has_non_shift_modifier() && s.key.is_printable_bare(),
            None => false,
        }
    }

    pub fn fingerprint(&self) -> String {
        let h = fnv1a_update_str(FNV_OFFSET_BASIS, &self.format_canonical());
        format!("{:016x}", h)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChordMatchOutcome {
    Matched(KeyChord),
    Pending {
        entered: Vec<KeyStroke>,
        deadline_ms: u64,
        candidate_count: usize,
    },
    NoMatch,
    TimedOut {
        dropped: Vec<KeyStroke>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChordStateMachine {
    entered: Vec<KeyStroke>,
    deadline_ms: Option<u64>,
    timeout_ms: u64,
}

impl ChordStateMachine {
    pub fn new(timeout_ms: u64) -> Result<Self, KeymapError> {
        if !(MIN_CHORD_TIMEOUT_MS..=MAX_CHORD_TIMEOUT_MS).contains(&timeout_ms) {
            return Err(KeymapError::new(
                KeymapErrorCode::InvalidTimeout,
                format!(
                    "状态机超时时间超出范围（{}-{} 毫秒，实际 {} 毫秒）",
                    MIN_CHORD_TIMEOUT_MS, MAX_CHORD_TIMEOUT_MS, timeout_ms
                ),
            ));
        }
        Ok(Self {
            entered: Vec::new(),
            deadline_ms: None,
            timeout_ms,
        })
    }

    pub fn reset(&mut self) {
        self.entered.clear();
        self.deadline_ms = None;
    }

    pub fn entered(&self) -> &[KeyStroke] {
        &self.entered
    }

    pub fn deadline_ms(&self) -> Option<u64> {
        self.deadline_ms
    }

    pub fn check_timeout(&mut self, now_ms: u64) -> Option<Vec<KeyStroke>> {
        if let Some(deadline) = self.deadline_ms
            && now_ms > deadline
            && !self.entered.is_empty()
        {
            let dropped = std::mem::take(&mut self.entered);
            self.deadline_ms = None;
            return Some(dropped);
        }
        None
    }

    pub fn feed(
        &mut self,
        stroke: KeyStroke,
        now_ms: u64,
        candidates: &[KeyChord],
    ) -> ChordMatchOutcome {
        if let Some(dropped) = self.check_timeout(now_ms) {
            return ChordMatchOutcome::TimedOut { dropped };
        }
        self.entered.push(stroke);
        let mut exact_match: Option<KeyChord> = None;
        let mut prefix_count = 0usize;
        for chord in candidates {
            if chord.steps() == self.entered.as_slice() {
                exact_match = Some(chord.clone());
            } else if chord.starts_with_prefix(&self.entered) {
                prefix_count += 1;
            }
        }
        if prefix_count > 0 {
            let deadline_ms = now_ms.saturating_add(self.timeout_ms);
            self.deadline_ms = Some(deadline_ms);
            return ChordMatchOutcome::Pending {
                entered: self.entered.clone(),
                deadline_ms,
                candidate_count: prefix_count + usize::from(exact_match.is_some()),
            };
        }
        if let Some(matched) = exact_match {
            self.reset();
            return ChordMatchOutcome::Matched(matched);
        }
        self.reset();
        ChordMatchOutcome::NoMatch
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ScopeId(String);

impl ScopeId {
    pub fn new(raw: &str) -> Result<Self, KeymapError> {
        Ok(Self(validate_non_empty_id(raw, "作用域标识")?))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for ScopeId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ScopeLayer {
    Global,
    Workspace,
    View,
    Panel,
    Editor,
    Modal,
    Tool,
    Transient,
}

impl ScopeLayer {
    pub fn rank(self) -> u8 {
        match self {
            Self::Global => 10,
            Self::Workspace => 20,
            Self::View => 30,
            Self::Panel => 40,
            Self::Editor => 50,
            Self::Modal => 60,
            Self::Tool => 70,
            Self::Transient => 80,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Global => "global",
            Self::Workspace => "workspace",
            Self::View => "view",
            Self::Panel => "panel",
            Self::Editor => "editor",
            Self::Modal => "modal",
            Self::Tool => "tool",
            Self::Transient => "transient",
        }
    }

    pub fn parse(raw: &str) -> Result<Self, KeymapError> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "global" => Ok(Self::Global),
            "workspace" => Ok(Self::Workspace),
            "view" => Ok(Self::View),
            "panel" => Ok(Self::Panel),
            "editor" => Ok(Self::Editor),
            "modal" => Ok(Self::Modal),
            "tool" => Ok(Self::Tool),
            "transient" => Ok(Self::Transient),
            other => Err(KeymapError::new(
                KeymapErrorCode::ScopeNotFound,
                format!("无法识别的作用域层级：{}", other),
            )),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ScopeMode {
    Normal,
    TextInput,
    Playback,
    Recording,
    ModalLock,
}

impl ScopeMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Normal => "normal",
            Self::TextInput => "text_input",
            Self::Playback => "playback",
            Self::Recording => "recording",
            Self::ModalLock => "modal_lock",
        }
    }

    pub fn parse(raw: &str) -> Result<Self, KeymapError> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "normal" => Ok(Self::Normal),
            "text_input" | "text" => Ok(Self::TextInput),
            "playback" | "play" => Ok(Self::Playback),
            "recording" | "record" => Ok(Self::Recording),
            "modal_lock" | "modal" => Ok(Self::ModalLock),
            other => Err(KeymapError::new(
                KeymapErrorCode::InvalidGuard,
                format!("无法识别的作用域模式：{}", other),
            )),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScopeNode {
    pub id: ScopeId,
    pub display_name: String,
    pub parent: Option<ScopeId>,
    pub layer: ScopeLayer,
    pub priority_offset: i32,
    pub inherit_parent: bool,
    pub allow_passthrough: bool,
    pub active_modes: BTreeSet<ScopeMode>,
    pub disabled: bool,
    pub tags: BTreeSet<String>,
}

impl ScopeNode {
    pub fn new(id: ScopeId, display_name: impl Into<String>, layer: ScopeLayer) -> Self {
        Self {
            id,
            display_name: display_name.into(),
            parent: None,
            layer,
            priority_offset: 0,
            inherit_parent: true,
            allow_passthrough: true,
            active_modes: BTreeSet::new(),
            disabled: false,
            tags: BTreeSet::new(),
        }
    }

    pub fn with_parent(mut self, parent: ScopeId) -> Self {
        self.parent = Some(parent);
        self
    }

    pub fn with_priority_offset(mut self, offset: i32) -> Self {
        self.priority_offset = offset;
        self
    }

    pub fn with_inherit_parent(mut self, inherit: bool) -> Self {
        self.inherit_parent = inherit;
        self
    }

    pub fn with_allow_passthrough(mut self, allow: bool) -> Self {
        self.allow_passthrough = allow;
        self
    }

    pub fn supports_mode(&self, mode: ScopeMode) -> bool {
        self.active_modes.is_empty() || self.active_modes.contains(&mode)
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ScopeRegistry {
    scopes: BTreeMap<ScopeId, ScopeNode>,
}

impl ScopeRegistry {
    pub fn new() -> Self {
        Self {
            scopes: BTreeMap::new(),
        }
    }

    pub fn register(&mut self, node: ScopeNode) -> Result<(), KeymapError> {
        if self.scopes.contains_key(&node.id) {
            return Err(KeymapError::new(
                KeymapErrorCode::DuplicateScope,
                format!("作用域已存在：{}", node.id),
            ));
        }
        if let Some(ref parent) = node.parent
            && parent == &node.id
        {
            return Err(KeymapError::new(
                KeymapErrorCode::ScopeCycle,
                format!("作用域不能将自身设为父级：{}", node.id),
            ));
        }
        self.scopes.insert(node.id.clone(), node);
        Ok(())
    }

    pub fn upsert(&mut self, node: ScopeNode) -> Result<(), KeymapError> {
        if let Some(ref parent) = node.parent
            && parent == &node.id
        {
            return Err(KeymapError::new(
                KeymapErrorCode::ScopeCycle,
                format!("作用域不能将自身设为父级：{}", node.id),
            ));
        }
        let backup = self.scopes.insert(node.id.clone(), node.clone());
        if let Err(err) = self.validate_hierarchy(&node.id) {
            if let Some(prev) = backup {
                self.scopes.insert(node.id, prev);
            } else {
                self.scopes.remove(&node.id);
            }
            return Err(err);
        }
        Ok(())
    }

    pub fn remove(&mut self, id: &ScopeId) -> Result<ScopeNode, KeymapError> {
        for (other_id, node) in &self.scopes {
            if node.parent.as_ref() == Some(id) {
                return Err(KeymapError::new(
                    KeymapErrorCode::OrphanScopeParent,
                    format!("无法删除作用域 {}，仍被子作用域 {} 引用", id, other_id),
                ));
            }
        }
        self.scopes.remove(id).ok_or_else(|| {
            KeymapError::new(
                KeymapErrorCode::ScopeNotFound,
                format!("未找到作用域：{}", id),
            )
        })
    }

    pub fn get(&self, id: &ScopeId) -> Option<&ScopeNode> {
        self.scopes.get(id)
    }

    pub fn len(&self) -> usize {
        self.scopes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.scopes.is_empty()
    }

    pub fn all_ids(&self) -> Vec<ScopeId> {
        self.scopes.keys().cloned().collect()
    }

    pub fn iter(&self) -> impl Iterator<Item = (&ScopeId, &ScopeNode)> {
        self.scopes.iter()
    }

    fn validate_hierarchy(&self, start: &ScopeId) -> Result<(), KeymapError> {
        let mut visited = BTreeSet::new();
        let mut current = Some(start.clone());
        let mut depth = 0usize;
        while let Some(id) = current {
            if !visited.insert(id.clone()) {
                return Err(KeymapError::new(
                    KeymapErrorCode::ScopeCycle,
                    format!("检测到作用域继承环：{}", id),
                ));
            }
            if depth >= MAX_SCOPE_DEPTH {
                return Err(KeymapError::new(
                    KeymapErrorCode::ScopeDepthExceeded,
                    format!(
                        "作用域继承深度超出上限（最大 {} 层）：{}",
                        MAX_SCOPE_DEPTH, start
                    ),
                ));
            }
            let node = self.scopes.get(&id).ok_or_else(|| {
                KeymapError::new(
                    KeymapErrorCode::OrphanScopeParent,
                    format!("作用域 {} 引用的父级不存在", id),
                )
            })?;
            current = node.parent.clone();
            depth += 1;
        }
        Ok(())
    }

    pub fn validate_all(&self) -> Result<(), KeymapError> {
        for id in self.scopes.keys() {
            self.validate_hierarchy(id)?;
        }
        Ok(())
    }

    pub fn resolve_chain(&self, leaf: &ScopeId) -> Result<Vec<ScopeId>, KeymapError> {
        let mut chain = Vec::new();
        let mut visited = BTreeSet::new();
        let mut current = Some(leaf.clone());
        while let Some(id) = current {
            if !visited.insert(id.clone()) {
                return Err(KeymapError::new(
                    KeymapErrorCode::ScopeCycle,
                    format!("解析继承链时检测到循环：{}", id),
                ));
            }
            if chain.len() >= MAX_SCOPE_DEPTH {
                return Err(KeymapError::new(
                    KeymapErrorCode::ScopeDepthExceeded,
                    format!(
                        "解析作用域 {} 继承链时超出最大深度 {}",
                        leaf, MAX_SCOPE_DEPTH
                    ),
                ));
            }
            let node = self.scopes.get(&id).ok_or_else(|| {
                KeymapError::new(
                    KeymapErrorCode::ScopeNotFound,
                    format!("作用域不存在：{}", id),
                )
            })?;
            chain.push(id);
            if !node.inherit_parent {
                break;
            }
            current = node.parent.clone();
        }
        Ok(chain)
    }

    pub fn depth(&self, id: &ScopeId) -> Result<usize, KeymapError> {
        let chain = self.resolve_chain(id)?;
        Ok(chain.len().saturating_sub(1))
    }

    pub fn is_ancestor(
        &self,
        ancestor: &ScopeId,
        descendant: &ScopeId,
    ) -> Result<bool, KeymapError> {
        let chain = self.resolve_chain(descendant)?;
        Ok(chain.iter().skip(1).any(|id| id == ancestor))
    }

    pub fn common_ancestor(
        &self,
        left: &ScopeId,
        right: &ScopeId,
    ) -> Result<Option<ScopeId>, KeymapError> {
        let left_chain = self.resolve_chain(left)?;
        let right_set: BTreeSet<ScopeId> = self.resolve_chain(right)?.into_iter().collect();
        for id in left_chain {
            if right_set.contains(&id) {
                return Ok(Some(id));
            }
        }
        Ok(None)
    }

    pub fn topological_order(&self) -> Result<Vec<ScopeId>, KeymapError> {
        self.validate_all()?;
        let mut with_depth = Vec::with_capacity(self.scopes.len());
        for (id, node) in &self.scopes {
            let d = self.depth(id)?;
            with_depth.push((d, node.layer.rank(), id.clone()));
        }
        with_depth.sort();
        Ok(with_depth.into_iter().map(|(_, _, id)| id).collect())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BindingId(String);

impl BindingId {
    pub fn new(raw: &str) -> Result<Self, KeymapError> {
        Ok(Self(validate_non_empty_id(raw, "绑定标识")?))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for BindingId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CommandId(String);

impl CommandId {
    pub fn new(raw: &str) -> Result<Self, KeymapError> {
        Ok(Self(validate_non_empty_id(raw, "命令标识")?))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for CommandId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BindingSource {
    SystemDefault,
    FactoryPreset,
    PluginContributed,
    MacroDefined,
    UserOverride,
    TemporarySession,
}

impl BindingSource {
    pub fn precedence(self) -> u8 {
        match self {
            Self::SystemDefault => 10,
            Self::FactoryPreset => 20,
            Self::PluginContributed => 30,
            Self::MacroDefined => 40,
            Self::UserOverride => 50,
            Self::TemporarySession => 60,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::SystemDefault => "system_default",
            Self::FactoryPreset => "factory_preset",
            Self::PluginContributed => "plugin_contributed",
            Self::MacroDefined => "macro_defined",
            Self::UserOverride => "user_override",
            Self::TemporarySession => "temporary_session",
        }
    }

    pub fn parse(raw: &str) -> Result<Self, KeymapError> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "system_default" => Ok(Self::SystemDefault),
            "factory_preset" => Ok(Self::FactoryPreset),
            "plugin_contributed" => Ok(Self::PluginContributed),
            "macro_defined" => Ok(Self::MacroDefined),
            "user_override" => Ok(Self::UserOverride),
            "temporary_session" => Ok(Self::TemporarySession),
            other => Err(KeymapError::new(
                KeymapErrorCode::InvalidSnapshotFormat,
                format!("无法识别的绑定来源：{}", other),
            )),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct GuardContext {
    pub focus: Option<String>,
    pub mode: Option<ScopeMode>,
    pub has_selection: bool,
    pub is_playing: bool,
    pub is_recording: bool,
    pub track_selected: bool,
    pub flags: BTreeMap<String, bool>,
}

impl GuardContext {
    pub fn with_focus(mut self, focus: impl Into<String>) -> Self {
        self.focus = Some(focus.into());
        self
    }

    pub fn with_mode(mut self, mode: ScopeMode) -> Self {
        self.mode = Some(mode);
        self
    }

    pub fn with_flag(mut self, key: impl Into<String>, value: bool) -> Self {
        self.flags.insert(key.into(), value);
        self
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum WhenPredicate {
    Always,
    Never,
    HasFocus(String),
    ModeIs(ScopeMode),
    HasSelection,
    IsPlaying,
    IsRecording,
    TrackSelected,
    Flag(String),
    Not(Box<WhenPredicate>),
    And(Vec<WhenPredicate>),
    Or(Vec<WhenPredicate>),
}

impl WhenPredicate {
    pub fn validate(&self) -> Result<(), KeymapError> {
        self.validate_depth(0)
    }

    fn validate_depth(&self, depth: usize) -> Result<(), KeymapError> {
        if depth > MAX_GUARD_DEPTH {
            return Err(KeymapError::new(
                KeymapErrorCode::GuardDepthExceeded,
                format!("条件表达式嵌套深度超出上限（最大 {} 层）", MAX_GUARD_DEPTH),
            ));
        }
        match self {
            Self::HasFocus(name) if name.trim().is_empty() => Err(KeymapError::new(
                KeymapErrorCode::InvalidGuard,
                "焦点条件名称不能为空",
            )),
            Self::Flag(name) if name.trim().is_empty() => Err(KeymapError::new(
                KeymapErrorCode::InvalidGuard,
                "标志条件名称不能为空",
            )),
            Self::Not(inner) => inner.validate_depth(depth + 1),
            Self::And(items) | Self::Or(items) => {
                if items.is_empty() {
                    return Err(KeymapError::new(
                        KeymapErrorCode::InvalidGuard,
                        "逻辑组合条件不能为空列表",
                    ));
                }
                for item in items {
                    item.validate_depth(depth + 1)?;
                }
                Ok(())
            }
            _ => Ok(()),
        }
    }

    pub fn evaluate(&self, ctx: &GuardContext) -> bool {
        match self {
            Self::Always => true,
            Self::Never => false,
            Self::HasFocus(target) => ctx.focus.as_deref() == Some(target.as_str()),
            Self::ModeIs(mode) => ctx.mode == Some(*mode),
            Self::HasSelection => ctx.has_selection,
            Self::IsPlaying => ctx.is_playing,
            Self::IsRecording => ctx.is_recording,
            Self::TrackSelected => ctx.track_selected,
            Self::Flag(key) => match ctx.flags.get(key) {
                Some(&v) => v,
                None => false,
            },
            Self::Not(inner) => !inner.evaluate(ctx),
            Self::And(items) => items.iter().all(|i| i.evaluate(ctx)),
            Self::Or(items) => items.iter().any(|i| i.evaluate(ctx)),
        }
    }

    pub fn canonical_text(&self) -> String {
        match self {
            Self::Always => "always".to_string(),
            Self::Never => "never".to_string(),
            Self::HasFocus(v) => format!("focus:{}", v),
            Self::ModeIs(m) => format!("mode:{}", m.as_str()),
            Self::HasSelection => "has_selection".to_string(),
            Self::IsPlaying => "is_playing".to_string(),
            Self::IsRecording => "is_recording".to_string(),
            Self::TrackSelected => "track_selected".to_string(),
            Self::Flag(k) => format!("flag:{}", k),
            Self::Not(inner) => format!("!({})", inner.canonical_text()),
            Self::And(items) => {
                let parts: Vec<String> = items.iter().map(Self::canonical_text).collect();
                format!("({})", parts.join("&&"))
            }
            Self::Or(items) => {
                let parts: Vec<String> = items.iter().map(Self::canonical_text).collect();
                format!("({})", parts.join("||"))
            }
        }
    }

    pub fn may_overlap(&self, other: &Self) -> bool {
        if matches!(self, Self::Never) || matches!(other, Self::Never) {
            return false;
        }
        if matches!(self, Self::Always) || matches!(other, Self::Always) {
            return true;
        }
        if self == other {
            return true;
        }
        match (self, other) {
            (Self::HasFocus(a), Self::HasFocus(b)) => a == b,
            (Self::ModeIs(a), Self::ModeIs(b)) => a == b,
            (Self::Not(a), b) if a.as_ref() == b => false,
            (a, Self::Not(b)) if b.as_ref() == a => false,
            _ => true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyBinding {
    pub id: BindingId,
    pub scope: ScopeId,
    pub chord: KeyChord,
    pub command: CommandId,
    pub source: BindingSource,
    pub when_guard: WhenPredicate,
    pub weight: i32,
    pub enabled: bool,
    pub description: String,
    pub platform_filter: Option<PlatformKind>,
    pub unbind_tombstone: bool,
    pub repeatable: bool,
}

impl KeyBinding {
    pub fn new(
        id: BindingId,
        scope: ScopeId,
        chord: KeyChord,
        command: CommandId,
        source: BindingSource,
    ) -> Self {
        Self {
            id,
            scope,
            chord,
            command,
            source,
            when_guard: WhenPredicate::Always,
            weight: 0,
            enabled: true,
            description: String::new(),
            platform_filter: None,
            unbind_tombstone: false,
            repeatable: false,
        }
    }

    pub fn with_guard(mut self, guard: WhenPredicate) -> Self {
        self.when_guard = guard;
        self
    }

    pub fn with_weight(mut self, weight: i32) -> Self {
        self.weight = weight;
        self
    }

    pub fn with_platform(mut self, platform: PlatformKind) -> Self {
        self.platform_filter = Some(platform);
        self
    }

    pub fn with_description(mut self, description: impl Into<String>) -> Self {
        self.description = description.into();
        self
    }

    pub fn as_tombstone(mut self) -> Self {
        self.unbind_tombstone = true;
        self
    }

    pub fn matches_platform(&self, platform: PlatformKind) -> bool {
        match self.platform_filter {
            None | Some(PlatformKind::Standard) => true,
            Some(filter) => filter == platform,
        }
    }

    pub fn effective_rank(
        &self,
        scope_distance: usize,
        scope_layer_rank: u8,
        scope_offset: i32,
    ) -> (i32, i32, i32, i32) {
        let distance_score = match i32::try_from(scope_distance) {
            Ok(v) => -v,
            Err(_) => i32::MIN,
        };
        (
            i32::from(self.source.precedence()),
            distance_score,
            i32::from(scope_layer_rank) + scope_offset,
            self.weight,
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedBinding {
    pub binding: KeyBinding,
    pub matched_scope: ScopeId,
    pub scope_distance: usize,
    pub rank: (i32, i32, i32, i32),
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LayeredKeymap {
    scopes: ScopeRegistry,
    bindings: BTreeMap<BindingId, KeyBinding>,
}

impl LayeredKeymap {
    pub fn new(scopes: ScopeRegistry) -> Self {
        Self {
            scopes,
            bindings: BTreeMap::new(),
        }
    }

    pub fn scopes(&self) -> &ScopeRegistry {
        &self.scopes
    }

    pub fn scopes_mut(&mut self) -> &mut ScopeRegistry {
        &mut self.scopes
    }

    pub fn add_binding(&mut self, binding: KeyBinding) -> Result<(), KeymapError> {
        if !self.scopes.get(&binding.scope).is_some() {
            return Err(KeymapError::new(
                KeymapErrorCode::ScopeNotFound,
                format!("绑定 {} 引用的作用域不存在：{}", binding.id, binding.scope),
            ));
        }
        binding.when_guard.validate()?;
        if self.bindings.contains_key(&binding.id) {
            return Err(KeymapError::new(
                KeymapErrorCode::DuplicateBinding,
                format!("绑定标识已存在：{}", binding.id),
            ));
        }
        self.bindings.insert(binding.id.clone(), binding);
        Ok(())
    }

    pub fn upsert_binding(&mut self, binding: KeyBinding) -> Result<(), KeymapError> {
        if self.scopes.get(&binding.scope).is_none() {
            return Err(KeymapError::new(
                KeymapErrorCode::ScopeNotFound,
                format!("绑定 {} 引用的作用域不存在：{}", binding.id, binding.scope),
            ));
        }
        binding.when_guard.validate()?;
        self.bindings.insert(binding.id.clone(), binding);
        Ok(())
    }

    pub fn remove_binding(&mut self, id: &BindingId) -> Result<KeyBinding, KeymapError> {
        self.bindings.remove(id).ok_or_else(|| {
            KeymapError::new(
                KeymapErrorCode::BindingNotFound,
                format!("未找到绑定：{}", id),
            )
        })
    }

    pub fn get_binding(&self, id: &BindingId) -> Option<&KeyBinding> {
        self.bindings.get(id)
    }

    pub fn get_binding_mut(&mut self, id: &BindingId) -> Option<&mut KeyBinding> {
        self.bindings.get_mut(id)
    }

    pub fn len(&self) -> usize {
        self.bindings.len()
    }

    pub fn is_empty(&self) -> bool {
        self.bindings.is_empty()
    }

    pub fn iter_bindings(&self) -> impl Iterator<Item = (&BindingId, &KeyBinding)> {
        self.bindings.iter()
    }

    pub fn resolve(
        &self,
        scope: &ScopeId,
        chord: &KeyChord,
        platform: PlatformKind,
        ctx: &GuardContext,
    ) -> Result<Option<ResolvedBinding>, KeymapError> {
        let chain = self.scopes.resolve_chain(scope)?;
        let target_norm = chord.normalize_for_platform(platform);
        let mut candidates: Vec<ResolvedBinding> = Vec::new();
        for (distance, scope_id) in chain.iter().enumerate() {
            let Some(scope_node) = self.scopes.get(scope_id) else {
                continue;
            };
            if scope_node.disabled {
                continue;
            }
            if let Some(mode) = ctx.mode
                && !scope_node.supports_mode(mode)
            {
                continue;
            }
            for binding in self.bindings.values() {
                if !binding.enabled || binding.scope != *scope_id {
                    continue;
                }
                if !binding.matches_platform(platform) {
                    continue;
                }
                if binding.chord.normalize_for_platform(platform).steps() != target_norm.steps() {
                    continue;
                }
                if !binding.when_guard.evaluate(ctx) {
                    continue;
                }
                let rank = binding.effective_rank(
                    distance,
                    scope_node.layer.rank(),
                    scope_node.priority_offset,
                );
                candidates.push(ResolvedBinding {
                    binding: binding.clone(),
                    matched_scope: scope_id.clone(),
                    scope_distance: distance,
                    rank,
                });
            }
            if !scope_node.allow_passthrough {
                break;
            }
        }
        candidates.sort_by(|a, b| {
            b.rank
                .cmp(&a.rank)
                .then_with(|| a.binding.id.cmp(&b.binding.id))
        });
        let Some(best) = candidates.into_iter().next() else {
            return Ok(None);
        };
        if best.binding.unbind_tombstone {
            return Ok(None);
        }
        Ok(Some(best))
    }

    pub fn bindings_for_command(&self, command: &CommandId) -> Vec<&KeyBinding> {
        self.bindings
            .values()
            .filter(|b| b.enabled && !b.unbind_tombstone && b.command == *command)
            .collect()
    }

    pub fn chords_with_prefix(
        &self,
        scope: &ScopeId,
        prefix: &[KeyStroke],
        platform: PlatformKind,
    ) -> Result<Vec<KeyChord>, KeymapError> {
        let chain = self.scopes.resolve_chain(scope)?;
        let scope_set: BTreeSet<ScopeId> = chain.into_iter().collect();
        let norm_prefix: Vec<KeyStroke> = prefix
            .iter()
            .map(|s| s.normalize_for_platform(platform))
            .collect();
        let mut out = BTreeSet::new();
        for binding in self.bindings.values() {
            if !binding.enabled || binding.unbind_tombstone {
                continue;
            }
            if !scope_set.contains(&binding.scope) || !binding.matches_platform(platform) {
                continue;
            }
            let norm = binding.chord.normalize_for_platform(platform);
            if norm.starts_with_prefix(&norm_prefix) {
                out.insert(norm);
            }
        }
        Ok(out.into_iter().collect())
    }

    pub fn effective_table(
        &self,
        scope: &ScopeId,
        platform: PlatformKind,
        ctx: &GuardContext,
    ) -> Result<BTreeMap<String, ResolvedBinding>, KeymapError> {
        let chain = self.scopes.resolve_chain(scope)?;
        let scope_set: BTreeSet<ScopeId> = chain.into_iter().collect();
        let mut chords = BTreeMap::new();
        for binding in self.bindings.values() {
            if !binding.enabled || !scope_set.contains(&binding.scope) {
                continue;
            }
            if !binding.matches_platform(platform) {
                continue;
            }
            let norm = binding.chord.normalize_for_platform(platform);
            chords.entry(norm.format_canonical()).or_insert(norm);
        }
        let mut table = BTreeMap::new();
        for (key, chord) in chords {
            if let Some(resolved) = self.resolve(scope, &chord, platform, ctx)? {
                table.insert(key, resolved);
            }
        }
        Ok(table)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MacroId(String);

impl MacroId {
    pub fn new(raw: &str) -> Result<Self, KeymapError> {
        Ok(Self(validate_non_empty_id(raw, "宏标识")?))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for MacroId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MacroCondition {
    FlagEquals { key: String, required: bool },
    HasSelection,
    IsPlaying,
    IsRecording,
}

impl MacroCondition {
    pub fn evaluate(&self, ctx: &GuardContext) -> bool {
        match self {
            Self::FlagEquals { key, required } => {
                let current = match ctx.flags.get(key) {
                    Some(&v) => v,
                    None => false,
                };
                current == *required
            }
            Self::HasSelection => ctx.has_selection,
            Self::IsPlaying => ctx.is_playing,
            Self::IsRecording => ctx.is_recording,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MacroOnError {
    Abort,
    Continue,
    RollbackFlags,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MacroStepKind {
    InvokeCommand {
        command: CommandId,
        args: BTreeMap<String, String>,
    },
    CallMacro {
        target: MacroId,
    },
    DelayMs {
        millis: u64,
    },
    EmitKey {
        stroke: KeyStroke,
    },
    SetFlag {
        key: String,
        value: bool,
    },
    WaitCondition {
        condition: MacroCondition,
        timeout_ms: u64,
    },
    RepeatBlock {
        times: u32,
        steps: Vec<MacroStep>,
    },
    BranchIf {
        condition: MacroCondition,
        then_steps: Vec<MacroStep>,
        else_steps: Vec<MacroStep>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MacroStep {
    pub label: String,
    pub kind: MacroStepKind,
    pub on_error: MacroOnError,
}

impl MacroStep {
    pub fn invoke(command: CommandId) -> Self {
        Self {
            label: command.to_string(),
            kind: MacroStepKind::InvokeCommand {
                command,
                args: BTreeMap::new(),
            },
            on_error: MacroOnError::Abort,
        }
    }

    pub fn invoke_with_args(command: CommandId, args: BTreeMap<String, String>) -> Self {
        Self {
            label: command.to_string(),
            kind: MacroStepKind::InvokeCommand { command, args },
            on_error: MacroOnError::Abort,
        }
    }

    pub fn call_macro(target: MacroId) -> Self {
        Self {
            label: format!("call:{}", target),
            kind: MacroStepKind::CallMacro { target },
            on_error: MacroOnError::Abort,
        }
    }

    pub fn delay_ms(millis: u64) -> Self {
        Self {
            label: format!("delay:{}ms", millis),
            kind: MacroStepKind::DelayMs { millis },
            on_error: MacroOnError::Continue,
        }
    }

    pub fn emit_key(stroke: KeyStroke) -> Self {
        Self {
            label: format!("key:{}", stroke.format_canonical()),
            kind: MacroStepKind::EmitKey { stroke },
            on_error: MacroOnError::Abort,
        }
    }

    pub fn set_flag(key: impl Into<String>, value: bool) -> Self {
        let k = key.into();
        Self {
            label: format!("flag:{}={}", k, value),
            kind: MacroStepKind::SetFlag { key: k, value },
            on_error: MacroOnError::RollbackFlags,
        }
    }

    pub fn repeat_block(times: u32, steps: Vec<MacroStep>) -> Self {
        Self {
            label: format!("repeat:{}", times),
            kind: MacroStepKind::RepeatBlock { times, steps },
            on_error: MacroOnError::Abort,
        }
    }

    pub fn branch_if(
        condition: MacroCondition,
        then_steps: Vec<MacroStep>,
        else_steps: Vec<MacroStep>,
    ) -> Self {
        Self {
            label: "branch_if".to_string(),
            kind: MacroStepKind::BranchIf {
                condition,
                then_steps,
                else_steps,
            },
            on_error: MacroOnError::Abort,
        }
    }

    pub fn with_on_error(mut self, on_error: MacroOnError) -> Self {
        self.on_error = on_error;
        self
    }

    pub fn with_label(mut self, label: impl Into<String>) -> Self {
        self.label = label.into();
        self
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MacroDefinition {
    pub id: MacroId,
    pub display_name: String,
    pub trigger_chord: Option<KeyChord>,
    pub steps: Vec<MacroStep>,
    pub scope: Option<ScopeId>,
    pub enabled: bool,
    pub description: String,
}

impl MacroDefinition {
    pub fn new(id: MacroId, display_name: impl Into<String>, steps: Vec<MacroStep>) -> Self {
        Self {
            id,
            display_name: display_name.into(),
            trigger_chord: None,
            steps,
            scope: None,
            enabled: true,
            description: String::new(),
        }
    }

    pub fn with_trigger(mut self, chord: KeyChord) -> Self {
        self.trigger_chord = Some(chord);
        self
    }

    pub fn with_scope(mut self, scope: ScopeId) -> Self {
        self.scope = Some(scope);
        self
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlattenedMacroStep {
    pub index: usize,
    pub origin_macro: MacroId,
    pub depth: usize,
    pub step: MacroStep,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MacroExecutionPlan {
    pub root_macro: MacroId,
    pub steps: Vec<FlattenedMacroStep>,
    pub estimated_duration_ms: u64,
    pub commands_used: BTreeSet<CommandId>,
    pub flags_written: BTreeSet<String>,
    pub emitted_keys: Vec<KeyStroke>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MacroRunReport {
    pub macro_id: MacroId,
    pub executed_commands: Vec<CommandId>,
    pub emitted_keys: Vec<KeyStroke>,
    pub total_delay_ms: u64,
    pub final_flags: BTreeMap<String, bool>,
    pub rolled_back: bool,
    pub failed_step: Option<String>,
    pub failure_reason: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MacroRegistry {
    macros: BTreeMap<MacroId, MacroDefinition>,
}

impl MacroRegistry {
    pub fn new() -> Self {
        Self {
            macros: BTreeMap::new(),
        }
    }

    pub fn register(&mut self, def: MacroDefinition) -> Result<(), KeymapError> {
        if self.macros.contains_key(&def.id) {
            return Err(KeymapError::new(
                KeymapErrorCode::DuplicateMacro,
                format!("宏定义已存在：{}", def.id),
            ));
        }
        Self::validate_steps(&def.steps, 0, &mut 0usize)?;
        self.macros.insert(def.id.clone(), def);
        Ok(())
    }

    pub fn upsert(&mut self, def: MacroDefinition) -> Result<(), KeymapError> {
        Self::validate_steps(&def.steps, 0, &mut 0usize)?;
        self.macros.insert(def.id.clone(), def);
        Ok(())
    }

    pub fn remove(&mut self, id: &MacroId) -> Result<MacroDefinition, KeymapError> {
        self.macros.remove(id).ok_or_else(|| {
            KeymapError::new(
                KeymapErrorCode::MacroNotFound,
                format!("未找到宏定义：{}", id),
            )
        })
    }

    pub fn get(&self, id: &MacroId) -> Option<&MacroDefinition> {
        self.macros.get(id)
    }

    pub fn len(&self) -> usize {
        self.macros.len()
    }

    pub fn is_empty(&self) -> bool {
        self.macros.is_empty()
    }

    pub fn iter(&self) -> impl Iterator<Item = (&MacroId, &MacroDefinition)> {
        self.macros.iter()
    }

    fn validate_steps(
        steps: &[MacroStep],
        depth: usize,
        count: &mut usize,
    ) -> Result<(), KeymapError> {
        if depth > MAX_MACRO_DEPTH {
            return Err(KeymapError::new(
                KeymapErrorCode::MacroDepthExceeded,
                format!("宏步骤嵌套深度超出上限（最大 {} 层）", MAX_MACRO_DEPTH),
            ));
        }
        for step in steps {
            *count += 1;
            if *count > MAX_MACRO_STEPS {
                return Err(KeymapError::new(
                    KeymapErrorCode::MacroStepLimitExceeded,
                    format!("宏步骤总数超出上限（最大 {} 步）", MAX_MACRO_STEPS),
                ));
            }
            match &step.kind {
                MacroStepKind::RepeatBlock {
                    times,
                    steps: inner,
                } => {
                    if *times == 0 || *times > 100 {
                        return Err(KeymapError::new(
                            KeymapErrorCode::InvalidRepeatCount,
                            format!("宏重复次数超出范围（1-100，实际 {}）", times),
                        ));
                    }
                    Self::validate_steps(inner, depth + 1, count)?;
                }
                MacroStepKind::BranchIf {
                    then_steps,
                    else_steps,
                    ..
                } => {
                    Self::validate_steps(then_steps, depth + 1, count)?;
                    Self::validate_steps(else_steps, depth + 1, count)?;
                }
                MacroStepKind::WaitCondition { timeout_ms, .. } if *timeout_ms == 0 => {
                    return Err(KeymapError::new(
                        KeymapErrorCode::InvalidTimeout,
                        "等待条件超时时间必须大于 0 毫秒",
                    ));
                }
                _ => {}
            }
        }
        Ok(())
    }

    pub fn call_graph(&self) -> BTreeMap<MacroId, BTreeSet<MacroId>> {
        let mut graph = BTreeMap::new();
        for (id, def) in &self.macros {
            let mut callees = BTreeSet::new();
            Self::collect_callees(&def.steps, &mut callees);
            graph.insert(id.clone(), callees);
        }
        graph
    }

    fn collect_callees(steps: &[MacroStep], out: &mut BTreeSet<MacroId>) {
        for step in steps {
            match &step.kind {
                MacroStepKind::CallMacro { target } => {
                    out.insert(target.clone());
                }
                MacroStepKind::RepeatBlock { steps: inner, .. } => {
                    Self::collect_callees(inner, out);
                }
                MacroStepKind::BranchIf {
                    then_steps,
                    else_steps,
                    ..
                } => {
                    Self::collect_callees(then_steps, out);
                    Self::collect_callees(else_steps, out);
                }
                _ => {}
            }
        }
    }

    pub fn detect_cycles(&self) -> Vec<Vec<MacroId>> {
        let graph = self.call_graph();
        let mut cycles = Vec::new();
        for start in graph.keys() {
            let mut path = Vec::new();
            let mut visiting = BTreeSet::new();
            self.dfs_cycle(start, &graph, &mut path, &mut visiting, &mut cycles);
        }
        cycles.sort();
        cycles.dedup();
        cycles
    }

    fn dfs_cycle(
        &self,
        current: &MacroId,
        graph: &BTreeMap<MacroId, BTreeSet<MacroId>>,
        path: &mut Vec<MacroId>,
        visiting: &mut BTreeSet<MacroId>,
        cycles: &mut Vec<Vec<MacroId>>,
    ) {
        if let Some(pos) = path.iter().position(|id| id == current) {
            let mut cycle = path[pos..].to_vec();
            cycle.push(current.clone());
            cycles.push(cycle);
            return;
        }
        if visiting.contains(current) {
            return;
        }
        visiting.insert(current.clone());
        path.push(current.clone());
        if let Some(callees) = graph.get(current) {
            for next in callees {
                self.dfs_cycle(next, graph, path, visiting, cycles);
            }
        }
        path.pop();
        visiting.remove(current);
    }

    pub fn expand(&self, root: &MacroId) -> Result<MacroExecutionPlan, KeymapError> {
        let mut stack = BTreeSet::new();
        let mut out_steps = Vec::new();
        let mut estimated_duration_ms = 0u64;
        let mut commands_used = BTreeSet::new();
        let mut flags_written = BTreeSet::new();
        let mut emitted_keys = Vec::new();
        self.expand_into(
            root,
            0,
            &mut stack,
            &mut out_steps,
            &mut estimated_duration_ms,
            &mut commands_used,
            &mut flags_written,
            &mut emitted_keys,
        )?;
        Ok(MacroExecutionPlan {
            root_macro: root.clone(),
            steps: out_steps,
            estimated_duration_ms,
            commands_used,
            flags_written,
            emitted_keys,
        })
    }

    #[allow(clippy::too_many_arguments)]
    fn expand_into(
        &self,
        macro_id: &MacroId,
        depth: usize,
        stack: &mut BTreeSet<MacroId>,
        out_steps: &mut Vec<FlattenedMacroStep>,
        estimated_duration_ms: &mut u64,
        commands_used: &mut BTreeSet<CommandId>,
        flags_written: &mut BTreeSet<String>,
        emitted_keys: &mut Vec<KeyStroke>,
    ) -> Result<(), KeymapError> {
        if depth > MAX_MACRO_DEPTH {
            return Err(KeymapError::new(
                KeymapErrorCode::MacroDepthExceeded,
                format!(
                    "宏展开深度超出上限（最大 {} 层）：{}",
                    MAX_MACRO_DEPTH, macro_id
                ),
            ));
        }
        if !stack.insert(macro_id.clone()) {
            return Err(KeymapError::new(
                KeymapErrorCode::MacroCycle,
                format!("宏调用存在循环依赖：{}", macro_id),
            ));
        }
        let def = self.macros.get(macro_id).ok_or_else(|| {
            KeymapError::new(
                KeymapErrorCode::MacroNotFound,
                format!("宏展开时未找到目标宏：{}", macro_id),
            )
        })?;
        self.expand_step_list(
            macro_id,
            &def.steps,
            depth,
            stack,
            out_steps,
            estimated_duration_ms,
            commands_used,
            flags_written,
            emitted_keys,
        )?;
        stack.remove(macro_id);
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    fn expand_step_list(
        &self,
        origin: &MacroId,
        steps: &[MacroStep],
        depth: usize,
        stack: &mut BTreeSet<MacroId>,
        out_steps: &mut Vec<FlattenedMacroStep>,
        estimated_duration_ms: &mut u64,
        commands_used: &mut BTreeSet<CommandId>,
        flags_written: &mut BTreeSet<String>,
        emitted_keys: &mut Vec<KeyStroke>,
    ) -> Result<(), KeymapError> {
        for step in steps {
            if out_steps.len() >= MAX_MACRO_EXPANSION_STEPS {
                return Err(KeymapError::new(
                    KeymapErrorCode::MacroExpansionLimitExceeded,
                    format!(
                        "宏展开步骤总数超出上限（最大 {} 步）：{}",
                        MAX_MACRO_EXPANSION_STEPS, origin
                    ),
                ));
            }
            match &step.kind {
                MacroStepKind::CallMacro { target } => {
                    self.expand_into(
                        target,
                        depth + 1,
                        stack,
                        out_steps,
                        estimated_duration_ms,
                        commands_used,
                        flags_written,
                        emitted_keys,
                    )?;
                }
                MacroStepKind::RepeatBlock {
                    times,
                    steps: inner,
                } => {
                    for _ in 0..*times {
                        self.expand_step_list(
                            origin,
                            inner,
                            depth + 1,
                            stack,
                            out_steps,
                            estimated_duration_ms,
                            commands_used,
                            flags_written,
                            emitted_keys,
                        )?;
                    }
                }
                MacroStepKind::BranchIf {
                    then_steps,
                    else_steps,
                    ..
                } => {
                    let index = out_steps.len();
                    out_steps.push(FlattenedMacroStep {
                        index,
                        origin_macro: origin.clone(),
                        depth,
                        step: step.clone(),
                    });
                    self.collect_branch_metadata(
                        then_steps,
                        commands_used,
                        flags_written,
                        emitted_keys,
                    );
                    self.collect_branch_metadata(
                        else_steps,
                        commands_used,
                        flags_written,
                        emitted_keys,
                    );
                }
                MacroStepKind::InvokeCommand { command, .. } => {
                    commands_used.insert(command.clone());
                    let index = out_steps.len();
                    out_steps.push(FlattenedMacroStep {
                        index,
                        origin_macro: origin.clone(),
                        depth,
                        step: step.clone(),
                    });
                }
                MacroStepKind::DelayMs { millis } => {
                    *estimated_duration_ms = estimated_duration_ms.saturating_add(*millis);
                    let index = out_steps.len();
                    out_steps.push(FlattenedMacroStep {
                        index,
                        origin_macro: origin.clone(),
                        depth,
                        step: step.clone(),
                    });
                }
                MacroStepKind::SetFlag { key, .. } => {
                    flags_written.insert(key.clone());
                    let index = out_steps.len();
                    out_steps.push(FlattenedMacroStep {
                        index,
                        origin_macro: origin.clone(),
                        depth,
                        step: step.clone(),
                    });
                }
                MacroStepKind::EmitKey { stroke } => {
                    emitted_keys.push(*stroke);
                    let index = out_steps.len();
                    out_steps.push(FlattenedMacroStep {
                        index,
                        origin_macro: origin.clone(),
                        depth,
                        step: step.clone(),
                    });
                }
                MacroStepKind::WaitCondition { timeout_ms, .. } => {
                    *estimated_duration_ms = estimated_duration_ms.saturating_add(*timeout_ms);
                    let index = out_steps.len();
                    out_steps.push(FlattenedMacroStep {
                        index,
                        origin_macro: origin.clone(),
                        depth,
                        step: step.clone(),
                    });
                }
            }
        }
        Ok(())
    }

    fn collect_branch_metadata(
        &self,
        steps: &[MacroStep],
        commands_used: &mut BTreeSet<CommandId>,
        flags_written: &mut BTreeSet<String>,
        emitted_keys: &mut Vec<KeyStroke>,
    ) {
        for step in steps {
            match &step.kind {
                MacroStepKind::InvokeCommand { command, .. } => {
                    commands_used.insert(command.clone());
                }
                MacroStepKind::SetFlag { key, .. } => {
                    flags_written.insert(key.clone());
                }
                MacroStepKind::EmitKey { stroke } => {
                    emitted_keys.push(*stroke);
                }
                MacroStepKind::RepeatBlock { steps: inner, .. } => {
                    self.collect_branch_metadata(inner, commands_used, flags_written, emitted_keys);
                }
                MacroStepKind::BranchIf {
                    then_steps,
                    else_steps,
                    ..
                } => {
                    self.collect_branch_metadata(
                        then_steps,
                        commands_used,
                        flags_written,
                        emitted_keys,
                    );
                    self.collect_branch_metadata(
                        else_steps,
                        commands_used,
                        flags_written,
                        emitted_keys,
                    );
                }
                _ => {}
            }
        }
    }

    pub fn simulate_execution(
        &self,
        root: &MacroId,
        initial_ctx: &GuardContext,
        known_commands: Option<&BTreeSet<CommandId>>,
    ) -> Result<MacroRunReport, KeymapError> {
        let plan = self.expand(root)?;
        let mut ctx = initial_ctx.clone();
        let flag_backup = ctx.flags.clone();
        let mut report = MacroRunReport {
            macro_id: root.clone(),
            executed_commands: Vec::new(),
            emitted_keys: Vec::new(),
            total_delay_ms: 0,
            final_flags: ctx.flags.clone(),
            rolled_back: false,
            failed_step: None,
            failure_reason: None,
        };
        self.run_steps_sim(
            &plan
                .steps
                .iter()
                .map(|s| s.step.clone())
                .collect::<Vec<_>>(),
            &mut ctx,
            &flag_backup,
            known_commands,
            &mut report,
        );
        report.final_flags = ctx.flags;
        Ok(report)
    }

    fn run_steps_sim(
        &self,
        steps: &[MacroStep],
        ctx: &mut GuardContext,
        flag_backup: &BTreeMap<String, bool>,
        known_commands: Option<&BTreeSet<CommandId>>,
        report: &mut MacroRunReport,
    ) -> bool {
        for step in steps {
            match &step.kind {
                MacroStepKind::InvokeCommand { command, .. } => {
                    if let Some(known) = known_commands
                        && !known.contains(command)
                    {
                        report.failed_step = Some(step.label.clone());
                        report.failure_reason = Some(format!("未知命令：{}", command));
                        match step.on_error {
                            MacroOnError::Abort => return false,
                            MacroOnError::Continue => continue,
                            MacroOnError::RollbackFlags => {
                                ctx.flags = flag_backup.clone();
                                report.rolled_back = true;
                                return false;
                            }
                        }
                    }
                    report.executed_commands.push(command.clone());
                }
                MacroStepKind::DelayMs { millis } => {
                    report.total_delay_ms = report.total_delay_ms.saturating_add(*millis);
                }
                MacroStepKind::EmitKey { stroke } => {
                    report.emitted_keys.push(*stroke);
                }
                MacroStepKind::SetFlag { key, value } => {
                    ctx.flags.insert(key.clone(), *value);
                }
                MacroStepKind::WaitCondition { condition, .. } => {
                    if !condition.evaluate(ctx) {
                        report.failed_step = Some(step.label.clone());
                        report.failure_reason = Some("等待条件未满足".to_string());
                        match step.on_error {
                            MacroOnError::Abort => return false,
                            MacroOnError::Continue => continue,
                            MacroOnError::RollbackFlags => {
                                ctx.flags = flag_backup.clone();
                                report.rolled_back = true;
                                return false;
                            }
                        }
                    }
                }
                MacroStepKind::BranchIf {
                    condition,
                    then_steps,
                    else_steps,
                } => {
                    let branch = if condition.evaluate(ctx) {
                        then_steps
                    } else {
                        else_steps
                    };
                    if !self.run_steps_sim(branch, ctx, flag_backup, known_commands, report) {
                        return false;
                    }
                }
                MacroStepKind::RepeatBlock {
                    times,
                    steps: inner,
                } => {
                    for _ in 0..*times {
                        if !self.run_steps_sim(inner, ctx, flag_backup, known_commands, report) {
                            return false;
                        }
                    }
                }
                MacroStepKind::CallMacro { .. } => {}
            }
        }
        true
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ConflictKind {
    ExactDuplicate,
    ChordPrefixShadow,
    InheritedShadow,
    PlatformNormalizedCollision,
    ReservedSystemShortcut,
    MacroSelfTrigger,
    MacroCommandCycle,
    MacroDanglingCommand,
    UnboundOverride,
}

impl ConflictKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::ExactDuplicate => "exact_duplicate",
            Self::ChordPrefixShadow => "chord_prefix_shadow",
            Self::InheritedShadow => "inherited_shadow",
            Self::PlatformNormalizedCollision => "platform_normalized_collision",
            Self::ReservedSystemShortcut => "reserved_system_shortcut",
            Self::MacroSelfTrigger => "macro_self_trigger",
            Self::MacroCommandCycle => "macro_command_cycle",
            Self::MacroDanglingCommand => "macro_dangling_command",
            Self::UnboundOverride => "unbound_override",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ConflictSeverity {
    Info,
    Warning,
    Error,
    Critical,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConflictEntry {
    pub conflict_id: String,
    pub kind: ConflictKind,
    pub severity: ConflictSeverity,
    pub platform: PlatformKind,
    pub chord: Option<KeyChord>,
    pub binding_ids: Vec<BindingId>,
    pub macro_ids: Vec<MacroId>,
    pub summary: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ResolutionStrategy {
    PreferHigherSourcePrecedence,
    PreferDeeperScope,
    PreferHigherWeight,
    DisableLowerPriority,
    ManualReviewRequired,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ResolutionAction {
    KeepBinding(BindingId),
    DisableBinding(BindingId),
    KeepLongestChord(BindingId),
    RequireManualReview(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolutionDecision {
    pub conflict_id: String,
    pub kind: ConflictKind,
    pub strategy: ResolutionStrategy,
    pub actions: Vec<ResolutionAction>,
    pub rationale: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConflictReport {
    pub platform: PlatformKind,
    pub conflicts: Vec<ConflictEntry>,
}

impl ConflictReport {
    pub fn count_by_severity(&self, severity: ConflictSeverity) -> usize {
        self.conflicts
            .iter()
            .filter(|c| c.severity == severity)
            .count()
    }

    pub fn has_blocking(&self) -> bool {
        self.conflicts.iter().any(|c| {
            matches!(
                c.severity,
                ConflictSeverity::Error | ConflictSeverity::Critical
            )
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeymapDiff {
    pub disabled_bindings: Vec<BindingId>,
    pub kept_bindings: Vec<BindingId>,
    pub unresolved_conflicts: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolutionOutcome {
    pub report: ConflictReport,
    pub resolved_keymap: LayeredKeymap,
    pub decisions: Vec<ResolutionDecision>,
    pub diff: KeymapDiff,
}

#[derive(Debug, Clone, Default)]
pub struct ConflictResolver {
    reserved_shortcuts: BTreeMap<PlatformKind, BTreeSet<String>>,
    known_commands: BTreeSet<CommandId>,
}

impl ConflictResolver {
    pub fn new() -> Self {
        Self {
            reserved_shortcuts: BTreeMap::new(),
            known_commands: BTreeSet::new(),
        }
    }

    pub fn register_reserved(&mut self, platform: PlatformKind, chord: &KeyChord) {
        let norm = chord.normalize_for_platform(platform).format_canonical();
        self.reserved_shortcuts
            .entry(platform)
            .or_default()
            .insert(norm);
    }

    pub fn register_known_command(&mut self, command: CommandId) {
        self.known_commands.insert(command);
    }

    fn compute_conflict_id(kind: ConflictKind, platform: PlatformKind, seed: &str) -> String {
        let mut h = FNV_OFFSET_BASIS;
        h = fnv1a_update_str(h, kind.as_str());
        h = fnv1a_update_str(h, platform.as_str());
        h = fnv1a_update_str(h, seed);
        format!("C-{:016x}", h)
    }

    fn is_reserved(&self, platform: PlatformKind, chord: &KeyChord) -> bool {
        let norm = chord.normalize_for_platform(platform).format_canonical();
        if let Some(set) = self.reserved_shortcuts.get(&platform)
            && set.contains(&norm)
        {
            return true;
        }
        match self.reserved_shortcuts.get(&PlatformKind::Standard) {
            Some(set) => set.contains(&norm),
            None => false,
        }
    }

    pub fn analyze(
        &self,
        keymap: &LayeredKeymap,
        macros: &MacroRegistry,
        platform: PlatformKind,
    ) -> Result<ConflictReport, KeymapError> {
        let mut conflicts = Vec::new();
        let active_bindings: Vec<&KeyBinding> = keymap
            .iter_bindings()
            .map(|(_, b)| b)
            .filter(|b| b.enabled && b.matches_platform(platform))
            .collect();

        for b in &active_bindings {
            if b.unbind_tombstone {
                continue;
            }
            if self.is_reserved(platform, &b.chord) {
                let norm = b.chord.normalize_for_platform(platform).format_canonical();
                conflicts.push(ConflictEntry {
                    conflict_id: Self::compute_conflict_id(
                        ConflictKind::ReservedSystemShortcut,
                        platform,
                        &format!("{}|{}", b.id, norm),
                    ),
                    kind: ConflictKind::ReservedSystemShortcut,
                    severity: ConflictSeverity::Critical,
                    platform,
                    chord: Some(b.chord.clone()),
                    binding_ids: vec![b.id.clone()],
                    macro_ids: Vec::new(),
                    summary: format!("绑定 {} 与系统保留快捷键 {} 冲突", b.id, norm),
                });
            }
        }

        for i in 0..active_bindings.len() {
            let a = active_bindings[i];
            if a.unbind_tombstone {
                continue;
            }
            let a_norm = a.chord.normalize_for_platform(platform);
            let a_raw = a.chord.format_canonical();
            for b in active_bindings.iter().skip(i + 1) {
                if b.unbind_tombstone {
                    continue;
                }
                if !a.when_guard.may_overlap(&b.when_guard) {
                    continue;
                }
                let b_norm = b.chord.normalize_for_platform(platform);
                let relation = a_norm.prefix_relation(&b_norm);
                match relation {
                    ChordPrefixRelation::Identical => {
                        if a.scope == b.scope {
                            let same_raw = a_raw == b.chord.format_canonical();
                            let kind = if same_raw {
                                ConflictKind::ExactDuplicate
                            } else {
                                ConflictKind::PlatformNormalizedCollision
                            };
                            let severity = if a.command == b.command {
                                ConflictSeverity::Warning
                            } else {
                                ConflictSeverity::Error
                            };
                            let seed = format!("{}|{}|{}", a.id, b.id, a_norm.format_canonical());
                            let summary = if kind == ConflictKind::ExactDuplicate {
                                format!(
                                    "作用域 {} 内存在重复快捷键 {}：{} 与 {}",
                                    a.scope,
                                    a_norm.format_canonical(),
                                    a.id,
                                    b.id
                                )
                            } else {
                                format!(
                                    "跨平台归一化后发生快捷键碰撞 {}：{} 与 {}",
                                    a_norm.format_canonical(),
                                    a.id,
                                    b.id
                                )
                            };
                            conflicts.push(ConflictEntry {
                                conflict_id: Self::compute_conflict_id(kind, platform, &seed),
                                kind,
                                severity,
                                platform,
                                chord: Some(a_norm.clone()),
                                binding_ids: vec![a.id.clone(), b.id.clone()],
                                macro_ids: Vec::new(),
                                summary,
                            });
                        } else {
                            let a_anc_b = keymap.scopes().is_ancestor(&a.scope, &b.scope)?;
                            let b_anc_a = keymap.scopes().is_ancestor(&b.scope, &a.scope)?;
                            if a_anc_b || b_anc_a {
                                let seed = format!(
                                    "shadow|{}|{}|{}",
                                    a.id,
                                    b.id,
                                    a_norm.format_canonical()
                                );
                                conflicts.push(ConflictEntry {
                                    conflict_id: Self::compute_conflict_id(
                                        ConflictKind::InheritedShadow,
                                        platform,
                                        &seed,
                                    ),
                                    kind: ConflictKind::InheritedShadow,
                                    severity: ConflictSeverity::Info,
                                    platform,
                                    chord: Some(a_norm.clone()),
                                    binding_ids: vec![a.id.clone(), b.id.clone()],
                                    macro_ids: Vec::new(),
                                    summary: format!(
                                        "子作用域遮蔽父作用域快捷键 {}：{} 与 {}",
                                        a_norm.format_canonical(),
                                        a.id,
                                        b.id
                                    ),
                                });
                            }
                        }
                    }
                    ChordPrefixRelation::LeftPrefixesRight
                    | ChordPrefixRelation::RightPrefixesLeft => {
                        let same_or_related = a.scope == b.scope
                            || keymap.scopes().is_ancestor(&a.scope, &b.scope)?
                            || keymap.scopes().is_ancestor(&b.scope, &a.scope)?;
                        if same_or_related {
                            let seed = format!(
                                "prefix|{}|{}|{}|{}",
                                a.id,
                                b.id,
                                a_norm.format_canonical(),
                                b_norm.format_canonical()
                            );
                            conflicts.push(ConflictEntry {
                                conflict_id: Self::compute_conflict_id(
                                    ConflictKind::ChordPrefixShadow,
                                    platform,
                                    &seed,
                                ),
                                kind: ConflictKind::ChordPrefixShadow,
                                severity: ConflictSeverity::Warning,
                                platform,
                                chord: Some(a_norm.clone()),
                                binding_ids: vec![a.id.clone(), b.id.clone()],
                                macro_ids: Vec::new(),
                                summary: format!(
                                    "和弦前缀遮蔽：{} ({}) 与 {} ({})",
                                    a.id,
                                    a_norm.format_canonical(),
                                    b.id,
                                    b_norm.format_canonical()
                                ),
                            });
                        }
                    }
                    ChordPrefixRelation::Disjoint => {}
                }
            }
        }

        for b in &active_bindings {
            if b.unbind_tombstone {
                continue;
            }
            let has_active_match = active_bindings.iter().any(|other| {
                !other.unbind_tombstone
                    && other.id != b.id
                    && other.scope != b.scope
                    && other.chord.normalize_for_platform(platform).steps()
                        == b.chord.normalize_for_platform(platform).steps()
            });
            if b.source == BindingSource::UserOverride && !has_active_match {
                let norm = b.chord.normalize_for_platform(platform).format_canonical();
                let seed = format!("unbound|{}|{}", b.id, norm);
                conflicts.push(ConflictEntry {
                    conflict_id: Self::compute_conflict_id(
                        ConflictKind::UnboundOverride,
                        platform,
                        &seed,
                    ),
                    kind: ConflictKind::UnboundOverride,
                    severity: ConflictSeverity::Info,
                    platform,
                    chord: Some(b.chord.clone()),
                    binding_ids: vec![b.id.clone()],
                    macro_ids: Vec::new(),
                    summary: format!("用户覆盖绑定 {} ({}) 未关联任何基础作用域绑定", b.id, norm),
                });
            }
        }

        for cycle in macros.detect_cycles() {
            let names: Vec<&str> = cycle.iter().map(MacroId::as_str).collect();
            let seed = names.join("->");
            conflicts.push(ConflictEntry {
                conflict_id: Self::compute_conflict_id(
                    ConflictKind::MacroCommandCycle,
                    platform,
                    &seed,
                ),
                kind: ConflictKind::MacroCommandCycle,
                severity: ConflictSeverity::Critical,
                platform,
                chord: None,
                binding_ids: Vec::new(),
                macro_ids: cycle,
                summary: format!("检测到宏命令循环调用：{}", seed),
            });
        }

        for (macro_id, def) in macros.iter() {
            if !def.enabled {
                continue;
            }
            if let Ok(plan) = macros.expand(macro_id) {
                if let Some(ref trigger) = def.trigger_chord {
                    let norm_trigger = trigger.normalize_for_platform(platform);
                    if norm_trigger.len() == 1 {
                        let first = norm_trigger.steps()[0];
                        if plan
                            .emitted_keys
                            .iter()
                            .any(|k| k.normalize_for_platform(platform) == first)
                        {
                            conflicts.push(ConflictEntry {
                                conflict_id: Self::compute_conflict_id(
                                    ConflictKind::MacroSelfTrigger,
                                    platform,
                                    &format!("{}|{}", macro_id, norm_trigger.format_canonical()),
                                ),
                                kind: ConflictKind::MacroSelfTrigger,
                                severity: ConflictSeverity::Critical,
                                platform,
                                chord: Some(norm_trigger),
                                binding_ids: Vec::new(),
                                macro_ids: vec![macro_id.clone()],
                                summary: format!(
                                    "宏 {} 输出的按键可能自触发其自身快捷键",
                                    macro_id
                                ),
                            });
                        }
                    }
                }
                if !self.known_commands.is_empty() {
                    for cmd in &plan.commands_used {
                        if !self.known_commands.contains(cmd) {
                            conflicts.push(ConflictEntry {
                                conflict_id: Self::compute_conflict_id(
                                    ConflictKind::MacroDanglingCommand,
                                    platform,
                                    &format!("{}|{}", macro_id, cmd),
                                ),
                                kind: ConflictKind::MacroDanglingCommand,
                                severity: ConflictSeverity::Error,
                                platform,
                                chord: None,
                                binding_ids: Vec::new(),
                                macro_ids: vec![macro_id.clone()],
                                summary: format!("宏 {} 引用了未注册的命令：{}", macro_id, cmd),
                            });
                        }
                    }
                }
            }
        }

        conflicts.sort_by(|a, b| a.conflict_id.cmp(&b.conflict_id));
        Ok(ConflictReport {
            platform,
            conflicts,
        })
    }

    pub fn resolve_with_policy(
        &self,
        keymap: &LayeredKeymap,
        macros: &MacroRegistry,
        platform: PlatformKind,
        strategy: ResolutionStrategy,
    ) -> Result<ResolutionOutcome, KeymapError> {
        let report = self.analyze(keymap, macros, platform)?;
        let mut resolved = keymap.clone();
        let mut decisions = Vec::new();
        let mut disabled_set = BTreeSet::new();
        let mut kept_set = BTreeSet::new();
        let mut unresolved = Vec::new();

        for conflict in &report.conflicts {
            match conflict.kind {
                ConflictKind::ExactDuplicate | ConflictKind::PlatformNormalizedCollision => {
                    if conflict.binding_ids.len() == 2 {
                        let a_id = &conflict.binding_ids[0];
                        let b_id = &conflict.binding_ids[1];
                        let a_opt = resolved.get_binding(a_id).cloned();
                        let b_opt = resolved.get_binding(b_id).cloned();
                        if let (Some(a), Some(b)) = (a_opt, b_opt) {
                            if strategy == ResolutionStrategy::ManualReviewRequired {
                                unresolved.push(conflict.conflict_id.clone());
                                decisions.push(ResolutionDecision {
                                    conflict_id: conflict.conflict_id.clone(),
                                    kind: conflict.kind,
                                    strategy,
                                    actions: vec![ResolutionAction::RequireManualReview(
                                        conflict.summary.clone(),
                                    )],
                                    rationale: "策略要求人工复核重复绑定".to_string(),
                                });
                                continue;
                            }
                            let a_depth = match resolved.scopes().depth(&a.scope) {
                                Ok(d) => d,
                                Err(_) => 0,
                            };
                            let b_depth = match resolved.scopes().depth(&b.scope) {
                                Ok(d) => d,
                                Err(_) => 0,
                            };
                            let a_wins = match strategy {
                                ResolutionStrategy::PreferDeeperScope => {
                                    (a_depth, a.source.precedence(), a.weight, &b.id)
                                        >= (b_depth, b.source.precedence(), b.weight, &a.id)
                                }
                                ResolutionStrategy::PreferHigherWeight => {
                                    (a.weight, a.source.precedence(), a_depth, &b.id)
                                        >= (b.weight, b.source.precedence(), b_depth, &a.id)
                                }
                                _ => {
                                    (a.source.precedence(), a_depth, a.weight, &b.id)
                                        >= (b.source.precedence(), b_depth, b.weight, &a.id)
                                }
                            };
                            let (winner, loser) = if a_wins { (a, b) } else { (b, a) };
                            if let Some(target) = resolved.get_binding_mut(&loser.id) {
                                target.enabled = false;
                            }
                            kept_set.insert(winner.id.clone());
                            disabled_set.insert(loser.id.clone());
                            decisions.push(ResolutionDecision {
                                conflict_id: conflict.conflict_id.clone(),
                                kind: conflict.kind,
                                strategy,
                                actions: vec![
                                    ResolutionAction::KeepBinding(winner.id.clone()),
                                    ResolutionAction::DisableBinding(loser.id.clone()),
                                ],
                                rationale: format!(
                                    "保留优先级更高的绑定 {}，禁用 {}",
                                    winner.id, loser.id
                                ),
                            });
                        }
                    }
                }
                ConflictKind::ChordPrefixShadow => {
                    if conflict.binding_ids.len() == 2 {
                        let a_id = &conflict.binding_ids[0];
                        let b_id = &conflict.binding_ids[1];
                        let a_opt = resolved.get_binding(a_id).cloned();
                        let b_opt = resolved.get_binding(b_id).cloned();
                        if let (Some(a), Some(b)) = (a_opt, b_opt) {
                            let (longer, shorter) = if a.chord.len() >= b.chord.len() {
                                (a, b)
                            } else {
                                (b, a)
                            };
                            kept_set.insert(longer.id.clone());
                            decisions.push(ResolutionDecision {
                                conflict_id: conflict.conflict_id.clone(),
                                kind: conflict.kind,
                                strategy,
                                actions: vec![ResolutionAction::KeepLongestChord(
                                    longer.id.clone(),
                                )],
                                rationale: format!(
                                    "保留最长和弦 {} 并配合超时回退兼容短键 {}",
                                    longer.id, shorter.id
                                ),
                            });
                        }
                    }
                }
                ConflictKind::ReservedSystemShortcut
                | ConflictKind::MacroSelfTrigger
                | ConflictKind::MacroCommandCycle
                | ConflictKind::MacroDanglingCommand => {
                    unresolved.push(conflict.conflict_id.clone());
                    decisions.push(ResolutionDecision {
                        conflict_id: conflict.conflict_id.clone(),
                        kind: conflict.kind,
                        strategy: ResolutionStrategy::ManualReviewRequired,
                        actions: vec![ResolutionAction::RequireManualReview(
                            conflict.summary.clone(),
                        )],
                        rationale: "严重冲突必须人工确认处理".to_string(),
                    });
                }
                ConflictKind::InheritedShadow | ConflictKind::UnboundOverride => {
                    if let Some(first) = conflict.binding_ids.first() {
                        kept_set.insert(first.clone());
                    }
                }
            }
        }

        unresolved.sort();
        unresolved.dedup();

        Ok(ResolutionOutcome {
            report,
            resolved_keymap: resolved,
            decisions,
            diff: KeymapDiff {
                disabled_bindings: disabled_set.into_iter().collect(),
                kept_bindings: kept_set.into_iter().collect(),
                unresolved_conflicts: unresolved,
            },
        })
    }
}

pub fn export_snapshot(
    keymap: &LayeredKeymap,
    platform: PlatformKind,
) -> Result<String, KeymapError> {
    let mut lines = Vec::new();
    lines.push("KEYMAP_SNAPSHOT_V1".to_string());
    lines.push(format!("PLATFORM|{}", platform.as_str()));
    let topo = keymap.scopes().topological_order()?;
    for id in topo {
        if let Some(node) = keymap.scopes().get(&id) {
            let parent = match node.parent.as_ref() {
                Some(p) => p.as_str(),
                None => "-",
            };
            lines.push(format!(
                "SCOPE|{}|{}|{}|{}|{}|{}|{}",
                node.id,
                parent,
                node.layer.as_str(),
                node.priority_offset,
                u8::from(node.inherit_parent),
                u8::from(node.allow_passthrough),
                node.display_name
            ));
        }
    }
    for (_, b) in keymap.iter_bindings() {
        let pf = match b.platform_filter {
            Some(p) => p.as_str(),
            None => "-",
        };
        lines.push(format!(
            "BINDING|{}|{}|{}|{}|{}|{}|{}|{}|{}",
            b.id,
            b.scope,
            b.chord.normalize_for_platform(platform).format_canonical(),
            b.command,
            b.source.as_str(),
            b.weight,
            u8::from(b.enabled),
            u8::from(b.unbind_tombstone),
            pf
        ));
    }
    Ok(lines.join("\n"))
}

pub fn import_snapshot(text: &str) -> Result<(PlatformKind, LayeredKeymap), KeymapError> {
    let mut lines = text.lines().enumerate();
    let Some((_, header)) = lines.next() else {
        return Err(KeymapError::new(
            KeymapErrorCode::InvalidSnapshotFormat,
            "快照文本为空",
        ));
    };
    if header.trim() != "KEYMAP_SNAPSHOT_V1" {
        return Err(KeymapError::new(
            KeymapErrorCode::InvalidSnapshotFormat,
            format!("不支持的快照头：{}", header.trim()),
        ));
    }
    let mut platform = PlatformKind::Standard;
    let mut scopes = ScopeRegistry::new();
    let mut pending_bindings: Vec<KeyBinding> = Vec::new();
    for (idx, raw) in lines {
        let line_no = idx + 1;
        let line = raw.trim();
        if line.is_empty() {
            continue;
        }
        let cols: Vec<&str> = line.split('|').collect();
        match cols[0] {
            "PLATFORM" if cols.len() == 2 => {
                platform = PlatformKind::parse(cols[1])?;
            }
            "SCOPE" if cols.len() == 8 => {
                let id = ScopeId::new(cols[1])?;
                let layer = ScopeLayer::parse(cols[3])?;
                let priority_offset = cols[4].parse::<i32>().map_err(|_| {
                    KeymapError::new(
                        KeymapErrorCode::InvalidSnapshotFormat,
                        format!("第 {} 行作用域优先级偏移非法：{}", line_no, cols[4]),
                    )
                })?;
                let inherit_parent = cols[5] == "1";
                let allow_passthrough = cols[6] == "1";
                let mut node = ScopeNode::new(id, cols[7], layer)
                    .with_priority_offset(priority_offset)
                    .with_inherit_parent(inherit_parent)
                    .with_allow_passthrough(allow_passthrough);
                if cols[2] != "-" {
                    node = node.with_parent(ScopeId::new(cols[2])?);
                }
                scopes.register(node)?;
            }
            "BINDING" if cols.len() == 10 => {
                let id = BindingId::new(cols[1])?;
                let scope = ScopeId::new(cols[2])?;
                let chord = KeyChord::parse(cols[3], platform)?;
                let command = CommandId::new(cols[4])?;
                let source = BindingSource::parse(cols[5])?;
                let weight = cols[6].parse::<i32>().map_err(|_| {
                    KeymapError::new(
                        KeymapErrorCode::InvalidSnapshotFormat,
                        format!("第 {} 行绑定权重非法：{}", line_no, cols[6]),
                    )
                })?;
                let enabled = cols[7] == "1";
                let tombstone = cols[8] == "1";
                let mut binding =
                    KeyBinding::new(id, scope, chord, command, source).with_weight(weight);
                binding.enabled = enabled;
                binding.unbind_tombstone = tombstone;
                if cols[9] != "-" {
                    binding.platform_filter = Some(PlatformKind::parse(cols[9])?);
                }
                pending_bindings.push(binding);
            }
            other => {
                return Err(KeymapError::new(
                    KeymapErrorCode::InvalidSnapshotFormat,
                    format!("第 {} 行格式无法识别：{}", line_no, other),
                ));
            }
        }
    }
    scopes.validate_all()?;
    let mut keymap = LayeredKeymap::new(scopes);
    for binding in pending_bindings {
        keymap.add_binding(binding)?;
    }
    Ok((platform, keymap))
}

#[cfg(test)]
mod tests;
