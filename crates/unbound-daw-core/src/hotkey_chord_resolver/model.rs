use serde::{Deserialize, Serialize};

use crate::hotkey_chord_resolver::error::HotkeyChordError;

pub const HOTKEY_CHORD_SCHEMA_VERSION: u32 = 1;
pub const HOTKEY_CHORD_STORAGE_KEY: &str = "hotkey_chord_resolver_v1";
pub const MAX_CHORD_LEN: usize = 4;
pub const MAX_BINDINGS: usize = 1024;
pub const DEFAULT_CHORD_TIMEOUT_MS: u32 = 1200;
pub const GLOBAL_SCOPE: &str = "global";

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
#[serde(transparent)]
pub struct ModifierFlags(u8);

impl ModifierFlags {
    pub const NONE: Self = Self(0);
    pub const CTRL: Self = Self(1 << 0);
    pub const SHIFT: Self = Self(1 << 1);
    pub const ALT: Self = Self(1 << 2);
    pub const META: Self = Self(1 << 3);
    pub const ALL_MASK: u8 = 0b0000_1111;

    pub const fn from_bits_truncate(bits: u8) -> Self {
        Self(bits & Self::ALL_MASK)
    }

    pub fn from_bits(bits: u8) -> Result<Self, HotkeyChordError> {
        if bits & !Self::ALL_MASK != 0 {
            return Err(HotkeyChordError::InvalidModifierBits(bits));
        }
        Ok(Self(bits))
    }

    pub const fn bits(self) -> u8 {
        self.0
    }

    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }

    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }

    pub const fn union(self, other: Self) -> Self {
        Self((self.0 | other.0) & Self::ALL_MASK)
    }

    pub const fn normalized(self) -> Self {
        Self(self.0 & Self::ALL_MASK)
    }

    pub fn parse_token(token: &str) -> Option<Self> {
        match token.trim().to_ascii_lowercase().as_str() {
            "ctrl" | "control" => Some(Self::CTRL),
            "shift" => Some(Self::SHIFT),
            "alt" | "option" | "opt" => Some(Self::ALT),
            "meta" | "cmd" | "command" | "super" | "win" => Some(Self::META),
            _ => None,
        }
    }

    pub fn canonical_parts(self) -> Vec<&'static str> {
        let mut parts = Vec::with_capacity(4);
        if self.contains(Self::CTRL) {
            parts.push("Ctrl");
        }
        if self.contains(Self::SHIFT) {
            parts.push("Shift");
        }
        if self.contains(Self::ALT) {
            parts.push("Alt");
        }
        if self.contains(Self::META) {
            parts.push("Meta");
        }
        parts
    }
}

pub fn normalize_scope(scope: &str) -> Result<String, HotkeyChordError> {
    let trimmed = scope.trim().to_ascii_lowercase();
    if trimmed.is_empty() {
        return Err(HotkeyChordError::EmptyScope);
    }
    Ok(trimmed)
}

pub fn normalize_key(key: &str) -> Result<String, HotkeyChordError> {
    let trimmed = key.trim();
    if trimmed.is_empty() {
        return Err(HotkeyChordError::EmptyKey);
    }
    if trimmed.chars().any(char::is_control) {
        return Err(HotkeyChordError::InvalidKeyCharacter(trimmed.to_string()));
    }
    let lowered = trimmed.to_ascii_lowercase();
    let canonical = match lowered.as_str() {
        "esc" | "escape" => "escape".to_string(),
        "ret" | "return" | "enter" => "enter".to_string(),
        "spc" | "space" | "spacebar" => "space".to_string(),
        "del" | "delete" => "delete".to_string(),
        "bs" | "backspace" => "backspace".to_string(),
        "left" | "arrowleft" => "arrowleft".to_string(),
        "right" | "arrowright" => "arrowright".to_string(),
        "up" | "arrowup" => "arrowup".to_string(),
        "down" | "arrowdown" => "arrowdown".to_string(),
        "pgup" | "pageup" => "pageup".to_string(),
        "pgdn" | "pagedown" => "pagedown".to_string(),
        "plus" => "+".to_string(),
        _ => lowered,
    };
    Ok(canonical)
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct KeyStroke {
    pub key: String,
    pub modifiers: ModifierFlags,
}

impl KeyStroke {
    pub fn new(key: impl Into<String>, modifiers: ModifierFlags) -> Result<Self, HotkeyChordError> {
        let raw_key = key.into();
        let normalized_key = normalize_key(&raw_key)?;
        Ok(Self {
            key: normalized_key,
            modifiers: modifiers.normalized(),
        })
    }

    pub fn normalized(&self) -> Result<Self, HotkeyChordError> {
        Self::new(self.key.clone(), self.modifiers)
    }

    pub fn parse(input: &str) -> Result<Self, HotkeyChordError> {
        let trimmed = input.trim();
        if trimmed.is_empty() {
            return Err(HotkeyChordError::EmptyKey);
        }
        let tokens: Vec<&str> = trimmed.split('+').map(str::trim).collect();
        if tokens.is_empty() || tokens.iter().any(|t| t.is_empty()) {
            return Err(HotkeyChordError::EmptyKey);
        }
        let mut modifiers = ModifierFlags::NONE;
        if let Some((last_key, mod_tokens)) = tokens.split_last() {
            for token in mod_tokens {
                match ModifierFlags::parse_token(token) {
                    Some(flag) => modifiers = modifiers.union(flag),
                    None => return Err(HotkeyChordError::UnknownModifier((*token).to_string())),
                }
            }
            Self::new(*last_key, modifiers)
        } else {
            Err(HotkeyChordError::EmptyKey)
        }
    }

    pub fn canonical_string(&self) -> String {
        let mut parts = self.modifiers.canonical_parts();
        let key_display = if self.key.len() == 1 {
            self.key.to_ascii_uppercase()
        } else {
            self.key.clone()
        };
        let mut out = String::new();
        for part in parts.drain(..) {
            out.push_str(part);
            out.push('+');
        }
        out.push_str(&key_display);
        out
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct KeyChord {
    pub strokes: Vec<KeyStroke>,
}

impl KeyChord {
    pub fn new(strokes: Vec<KeyStroke>) -> Result<Self, HotkeyChordError> {
        if strokes.is_empty() || strokes.len() > MAX_CHORD_LEN {
            return Err(HotkeyChordError::InvalidChordLength {
                actual: strokes.len(),
                max: MAX_CHORD_LEN,
            });
        }
        let mut normalized = Vec::with_capacity(strokes.len());
        for stroke in &strokes {
            normalized.push(stroke.normalized()?);
        }
        Ok(Self {
            strokes: normalized,
        })
    }

    pub fn parse(input: &str) -> Result<Self, HotkeyChordError> {
        let parts: Vec<&str> = input.split_whitespace().collect();
        if parts.is_empty() {
            return Err(HotkeyChordError::EmptyChordText);
        }
        if parts.len() > MAX_CHORD_LEN {
            return Err(HotkeyChordError::InvalidChordLength {
                actual: parts.len(),
                max: MAX_CHORD_LEN,
            });
        }
        let mut strokes = Vec::with_capacity(parts.len());
        for part in parts {
            strokes.push(KeyStroke::parse(part)?);
        }
        Self::new(strokes)
    }

    pub fn normalized(&self) -> Result<Self, HotkeyChordError> {
        Self::new(self.strokes.clone())
    }

    pub fn is_strict_prefix_of(&self, other: &Self) -> bool {
        self.strokes.len() < other.strokes.len()
            && other.strokes.starts_with(self.strokes.as_slice())
    }

    pub fn matches_prefix(&self, prefix: &[KeyStroke]) -> bool {
        !prefix.is_empty() && prefix.len() < self.strokes.len() && self.strokes.starts_with(prefix)
    }

    pub fn canonical_string(&self) -> String {
        let mut out = String::new();
        for (idx, stroke) in self.strokes.iter().enumerate() {
            if idx > 0 {
                out.push(' ');
            }
            out.push_str(&stroke.canonical_string());
        }
        out
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum BindingTarget {
    Command(String),
    Macro(String),
}

impl BindingTarget {
    pub fn normalized(&self) -> Result<Self, HotkeyChordError> {
        match self {
            Self::Command(id) => {
                let trimmed = id.trim();
                if trimmed.is_empty() {
                    return Err(HotkeyChordError::EmptyTargetId);
                }
                Ok(Self::Command(trimmed.to_string()))
            }
            Self::Macro(id) => {
                let trimmed = id.trim();
                if trimmed.is_empty() {
                    return Err(HotkeyChordError::EmptyTargetId);
                }
                Ok(Self::Macro(trimmed.to_string()))
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HotkeyBinding {
    pub id: String,
    pub scope: String,
    pub priority: i32,
    pub chord: KeyChord,
    pub target: BindingTarget,
    pub enabled: bool,
}

impl HotkeyBinding {
    pub fn normalized(&self) -> Result<Self, HotkeyChordError> {
        let id = self.id.trim();
        if id.is_empty() {
            return Err(HotkeyChordError::EmptyBindingId);
        }
        Ok(Self {
            id: id.to_string(),
            scope: normalize_scope(&self.scope)?,
            priority: self.priority,
            chord: self.chord.normalized()?,
            target: self.target.normalized()?,
            enabled: self.enabled,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum ConflictKind {
    Exact,
    PrefixShadow,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct ChordConflict {
    pub kind: ConflictKind,
    pub scope: String,
    pub lhs_id: String,
    pub rhs_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ResolveResult {
    Matched {
        binding_id: String,
        target: BindingTarget,
    },
    PendingPrefix {
        candidates: Vec<String>,
    },
    NoMatch,
    TimedOut,
}
