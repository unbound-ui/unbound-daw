use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const MAX_CHORD_LEN: usize = 4;
const MIN_TIMEOUT_MS: u64 = 100;
const MAX_TIMEOUT_MS: u64 = 5000;
const DEFAULT_TIMEOUT_MS: u64 = 1200;
const MAX_F_KEY: u8 = 24;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeybindingSpecError {
    EmptyIdentifier { field: &'static str },
    InvalidIdentifier { field: &'static str, value: String },
    EmptyChord,
    ChordTooLong { length: usize, max: usize },
    InvalidKeyToken { token: String },
    InvalidModifierToken { token: String },
    InvalidFunctionKey { number: u8 },
    ScopeNotFound { scope_id: String },
    ParentScopeNotFound { scope_id: String, parent_id: String },
    ScopeCycleDetected { scope_id: String },
    DuplicateScope { scope_id: String },
    DuplicateBindingId { binding_id: String },
    InvalidTimeoutMs { timeout_ms: u64 },
    UnresolvedConflict { count: usize },
    EmptyPresetId,
}

impl fmt::Display for KeybindingSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyIdentifier { field } => {
                write!(f, "字段 {field} 不能为空")
            }
            Self::InvalidIdentifier { field, value } => {
                write!(f, "字段 {field} 包含非法标识符：{value}")
            }
            Self::EmptyChord => write!(f, "快捷键和弦序列不能为空"),
            Self::ChordTooLong { length, max } => {
                write!(f, "快捷键和弦长度 {length} 超过上限 {max}")
            }
            Self::InvalidKeyToken { token } => {
                write!(f, "无法识别的按键标识：{token}")
            }
            Self::InvalidModifierToken { token } => {
                write!(f, "无法识别的修饰键标识：{token}")
            }
            Self::InvalidFunctionKey { number } => {
                write!(f, "功能键编号 {number} 超出有效范围 1..={MAX_F_KEY}")
            }
            Self::ScopeNotFound { scope_id } => {
                write!(f, "未找到作用域：{scope_id}")
            }
            Self::ParentScopeNotFound {
                scope_id,
                parent_id,
            } => {
                write!(f, "作用域 {scope_id} 指定的父作用域不存在：{parent_id}")
            }
            Self::ScopeCycleDetected { scope_id } => {
                write!(f, "作用域继承链检测到循环引用：{scope_id}")
            }
            Self::DuplicateScope { scope_id } => {
                write!(f, "作用域已存在，不能重复注册：{scope_id}")
            }
            Self::DuplicateBindingId { binding_id } => {
                write!(f, "绑定标识已存在，不能重复注册：{binding_id}")
            }
            Self::InvalidTimeoutMs { timeout_ms } => {
                write!(
                    f,
                    "和弦超时时间 {timeout_ms} 毫秒超出有效范围 {MIN_TIMEOUT_MS}..={MAX_TIMEOUT_MS}"
                )
            }
            Self::UnresolvedConflict { count } => {
                write!(f, "合并预设失败，检测到 {count} 处未解决冲突")
            }
            Self::EmptyPresetId => write!(f, "预设标识不能为空"),
        }
    }
}

impl std::error::Error for KeybindingSpecError {}

pub fn validate_identifier(
    field: &'static str,
    value: &str,
) -> Result<String, KeybindingSpecError> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err(KeybindingSpecError::EmptyIdentifier { field });
    }
    let valid = trimmed
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-' || b == b'.' || b == b':');
    if !valid {
        return Err(KeybindingSpecError::InvalidIdentifier {
            field,
            value: trimmed.to_string(),
        });
    }
    Ok(trimmed.to_string())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PlatformKind {
    MacOs,
    Windows,
    Linux,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum NormalizedModifier {
    Ctrl,
    Alt,
    Shift,
    Meta,
}

impl NormalizedModifier {
    pub fn canonical_label(self) -> &'static str {
        match self {
            Self::Ctrl => "Ctrl",
            Self::Alt => "Alt",
            Self::Shift => "Shift",
            Self::Meta => "Meta",
        }
    }

    pub fn from_token(token: &str, platform: PlatformKind) -> Result<Self, KeybindingSpecError> {
        let lower = token.trim().to_ascii_lowercase();
        match lower.as_str() {
            "ctrl" | "control" => Ok(Self::Ctrl),
            "alt" | "option" | "opt" => Ok(Self::Alt),
            "shift" => Ok(Self::Shift),
            "meta" | "cmd" | "command" | "super" | "win" => Ok(Self::Meta),
            "primary" | "accel" => match platform {
                PlatformKind::MacOs => Ok(Self::Meta),
                PlatformKind::Windows | PlatformKind::Linux => Ok(Self::Ctrl),
            },
            _ => Err(KeybindingSpecError::InvalidModifierToken {
                token: token.trim().to_string(),
            }),
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CanonicalModifiers {
    flags: BTreeSet<NormalizedModifier>,
}

impl CanonicalModifiers {
    pub fn new() -> Self {
        Self {
            flags: BTreeSet::new(),
        }
    }

    pub fn insert(&mut self, modifier: NormalizedModifier) {
        self.flags.insert(modifier);
    }

    pub fn contains(&self, modifier: NormalizedModifier) -> bool {
        self.flags.contains(&modifier)
    }

    pub fn is_empty(&self) -> bool {
        self.flags.is_empty()
    }

    pub fn has_command_modifier(&self) -> bool {
        self.contains(NormalizedModifier::Ctrl)
            || self.contains(NormalizedModifier::Alt)
            || self.contains(NormalizedModifier::Meta)
    }

    pub fn iter(&self) -> impl Iterator<Item = NormalizedModifier> + '_ {
        self.flags.iter().copied()
    }

    pub fn format_canonical(&self) -> String {
        let mut parts = Vec::with_capacity(self.flags.len());
        for flag in &self.flags {
            parts.push(flag.canonical_label());
        }
        parts.join("+")
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum KeyCode {
    Char(char),
    Function(u8),
    Enter,
    Escape,
    Space,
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
    Named(String),
}

impl KeyCode {
    pub fn normalize(self) -> Result<Self, KeybindingSpecError> {
        match self {
            Self::Char(ch) => {
                if ch.is_ascii_control() || ch.is_whitespace() {
                    return Err(KeybindingSpecError::InvalidKeyToken {
                        token: ch.to_string(),
                    });
                }
                Ok(Self::Char(ch.to_ascii_lowercase()))
            }
            Self::Function(num) => {
                if num == 0 || num > MAX_F_KEY {
                    return Err(KeybindingSpecError::InvalidFunctionKey { number: num });
                }
                Ok(Self::Function(num))
            }
            Self::Named(raw) => {
                let normalized = raw.trim().to_ascii_lowercase();
                if normalized.is_empty() {
                    return Err(KeybindingSpecError::InvalidKeyToken { token: raw });
                }
                let valid = normalized
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-');
                if !valid {
                    return Err(KeybindingSpecError::InvalidKeyToken { token: raw });
                }
                Ok(Self::Named(normalized))
            }
            other => Ok(other),
        }
    }

    pub fn from_token(token: &str) -> Result<Self, KeybindingSpecError> {
        let trimmed = token.trim();
        if trimmed.is_empty() {
            return Err(KeybindingSpecError::InvalidKeyToken {
                token: String::new(),
            });
        }
        let lower = trimmed.to_ascii_lowercase();
        match lower.as_str() {
            "enter" | "return" => return Ok(Self::Enter),
            "esc" | "escape" => return Ok(Self::Escape),
            "space" => return Ok(Self::Space),
            "tab" => return Ok(Self::Tab),
            "backspace" => return Ok(Self::Backspace),
            "delete" | "del" => return Ok(Self::Delete),
            "up" | "arrowup" => return Ok(Self::ArrowUp),
            "down" | "arrowdown" => return Ok(Self::ArrowDown),
            "left" | "arrowleft" => return Ok(Self::ArrowLeft),
            "right" | "arrowright" => return Ok(Self::ArrowRight),
            "home" => return Ok(Self::Home),
            "end" => return Ok(Self::End),
            "pageup" | "pgup" => return Ok(Self::PageUp),
            "pagedown" | "pgdn" => return Ok(Self::PageDown),
            _ => {}
        }
        if let Some(rest) = lower.strip_prefix('f')
            && !rest.is_empty()
            && rest.bytes().all(|b| b.is_ascii_digit())
            && let Ok(num) = rest.parse::<u8>()
        {
            return Self::Function(num).normalize();
        }
        let mut chars = trimmed.chars();
        if let (Some(ch), None) = (chars.next(), chars.next()) {
            return Self::Char(ch).normalize();
        }
        Self::Named(lower).normalize()
    }

    pub fn is_printable_single_key(&self) -> bool {
        matches!(self, Self::Char(_) | Self::Space)
    }

    pub fn canonical_label(&self) -> String {
        match self {
            Self::Char(ch) => ch.to_ascii_uppercase().to_string(),
            Self::Function(num) => format!("F{num}"),
            Self::Enter => "Enter".to_string(),
            Self::Escape => "Escape".to_string(),
            Self::Space => "Space".to_string(),
            Self::Tab => "Tab".to_string(),
            Self::Backspace => "Backspace".to_string(),
            Self::Delete => "Delete".to_string(),
            Self::ArrowUp => "ArrowUp".to_string(),
            Self::ArrowDown => "ArrowDown".to_string(),
            Self::ArrowLeft => "ArrowLeft".to_string(),
            Self::ArrowRight => "ArrowRight".to_string(),
            Self::Home => "Home".to_string(),
            Self::End => "End".to_string(),
            Self::PageUp => "PageUp".to_string(),
            Self::PageDown => "PageDown".to_string(),
            Self::Named(name) => name.clone(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct KeyStroke {
    modifiers: CanonicalModifiers,
    key: KeyCode,
}

impl KeyStroke {
    pub fn new(modifiers: CanonicalModifiers, key: KeyCode) -> Result<Self, KeybindingSpecError> {
        Ok(Self {
            modifiers,
            key: key.normalize()?,
        })
    }

    pub fn modifiers(&self) -> &CanonicalModifiers {
        &self.modifiers
    }

    pub fn key(&self) -> &KeyCode {
        &self.key
    }

    pub fn is_escape_only(&self) -> bool {
        self.modifiers.is_empty() && self.key == KeyCode::Escape
    }

    pub fn is_unmodified_printable(&self) -> bool {
        !self.modifiers.has_command_modifier() && self.key.is_printable_single_key()
    }

    pub fn parse(spec: &str, platform: PlatformKind) -> Result<Self, KeybindingSpecError> {
        let trimmed = spec.trim();
        if trimmed.is_empty() {
            return Err(KeybindingSpecError::InvalidKeyToken {
                token: String::new(),
            });
        }
        let parts: Vec<&str> = trimmed.split('+').map(str::trim).collect();
        if parts.iter().any(|p| p.is_empty()) {
            return Err(KeybindingSpecError::InvalidKeyToken {
                token: trimmed.to_string(),
            });
        }
        let (key_token, mod_tokens) =
            parts
                .split_last()
                .ok_or_else(|| KeybindingSpecError::InvalidKeyToken {
                    token: trimmed.to_string(),
                })?;
        let mut modifiers = CanonicalModifiers::new();
        for token in mod_tokens {
            modifiers.insert(NormalizedModifier::from_token(token, platform)?);
        }
        let key = KeyCode::from_token(key_token)?;
        Self::new(modifiers, key)
    }

    pub fn format_canonical(&self) -> String {
        if self.modifiers.is_empty() {
            self.key.canonical_label()
        } else {
            format!(
                "{}+{}",
                self.modifiers.format_canonical(),
                self.key.canonical_label()
            )
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ChordSequence {
    steps: Vec<KeyStroke>,
}

impl ChordSequence {
    pub fn new(steps: Vec<KeyStroke>) -> Result<Self, KeybindingSpecError> {
        if steps.is_empty() {
            return Err(KeybindingSpecError::EmptyChord);
        }
        if steps.len() > MAX_CHORD_LEN {
            return Err(KeybindingSpecError::ChordTooLong {
                length: steps.len(),
                max: MAX_CHORD_LEN,
            });
        }
        Ok(Self { steps })
    }

    pub fn parse(spec: &str, platform: PlatformKind) -> Result<Self, KeybindingSpecError> {
        let trimmed = spec.trim();
        if trimmed.is_empty() {
            return Err(KeybindingSpecError::EmptyChord);
        }
        let mut steps = Vec::new();
        for part in trimmed.split_whitespace() {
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

    pub fn is_strict_prefix_of(&self, other: &Self) -> bool {
        self.steps.len() < other.steps.len() && other.steps.starts_with(&self.steps)
    }

    pub fn starts_with_steps(&self, prefix: &[KeyStroke]) -> bool {
        prefix.len() <= self.steps.len() && self.steps.starts_with(prefix)
    }

    pub fn format_canonical(&self) -> String {
        self.steps
            .iter()
            .map(KeyStroke::format_canonical)
            .collect::<Vec<String>>()
            .join(" ")
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BindingLayer {
    Default = 0,
    Preset = 1,
    UserOverride = 2,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContextScope {
    pub scope_id: String,
    pub parent_id: Option<String>,
    pub priority: u16,
    pub is_text_input: bool,
}

#[derive(Debug, Clone, Default)]
pub struct ContextScopeRegistry {
    scopes: BTreeMap<String, ContextScope>,
}

impl ContextScopeRegistry {
    pub fn new() -> Self {
        Self {
            scopes: BTreeMap::new(),
        }
    }

    pub fn register(
        &mut self,
        scope_id: &str,
        parent_id: Option<&str>,
        priority: u16,
        is_text_input: bool,
    ) -> Result<(), KeybindingSpecError> {
        let valid_id = validate_identifier("scope_id", scope_id)?;
        if self.scopes.contains_key(&valid_id) {
            return Err(KeybindingSpecError::DuplicateScope { scope_id: valid_id });
        }
        let valid_parent = match parent_id {
            Some(pid) => {
                let checked = validate_identifier("parent_id", pid)?;
                if checked == valid_id {
                    return Err(KeybindingSpecError::ScopeCycleDetected { scope_id: valid_id });
                }
                if !self.scopes.contains_key(&checked) {
                    return Err(KeybindingSpecError::ParentScopeNotFound {
                        scope_id: valid_id,
                        parent_id: checked,
                    });
                }
                Some(checked)
            }
            None => None,
        };
        self.scopes.insert(
            valid_id.clone(),
            ContextScope {
                scope_id: valid_id,
                parent_id: valid_parent,
                priority,
                is_text_input,
            },
        );
        Ok(())
    }

    pub fn get(&self, scope_id: &str) -> Option<&ContextScope> {
        self.scopes.get(scope_id)
    }

    pub fn contains(&self, scope_id: &str) -> bool {
        self.scopes.contains_key(scope_id)
    }

    pub fn resolve_inheritance_chain(
        &self,
        scope_id: &str,
    ) -> Result<Vec<String>, KeybindingSpecError> {
        let mut chain = Vec::new();
        let mut visited = BTreeSet::new();
        let mut current = Some(scope_id.to_string());
        while let Some(id) = current {
            if !visited.insert(id.clone()) {
                return Err(KeybindingSpecError::ScopeCycleDetected { scope_id: id });
            }
            let scope = self
                .scopes
                .get(&id)
                .ok_or_else(|| KeybindingSpecError::ScopeNotFound {
                    scope_id: id.clone(),
                })?;
            chain.push(scope.scope_id.clone());
            current = scope.parent_id.clone();
        }
        Ok(chain)
    }

    pub fn is_text_input_scope(&self, scope_id: &str) -> bool {
        let Ok(chain) = self.resolve_inheritance_chain(scope_id) else {
            return false;
        };
        chain
            .iter()
            .any(|id| self.scopes.get(id).is_some_and(|scope| scope.is_text_input))
    }

    pub fn standard_daw_registry() -> Result<Self, KeybindingSpecError> {
        let mut reg = Self::new();
        reg.register("global", None, 10, false)?;
        reg.register("arrangement", Some("global"), 20, false)?;
        reg.register("piano_roll", Some("arrangement"), 30, false)?;
        reg.register("note_velocity_lane", Some("piano_roll"), 40, false)?;
        reg.register("mixer", Some("global"), 20, false)?;
        reg.register("plugin_chain", Some("mixer"), 30, false)?;
        reg.register("text_input", Some("global"), 100, true)?;
        Ok(reg)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyBindingEntry {
    pub binding_id: String,
    pub command_id: String,
    pub scope_id: String,
    pub chord: ChordSequence,
    pub layer: BindingLayer,
    pub enabled: bool,
    pub description: String,
}

impl KeyBindingEntry {
    pub fn new(
        binding_id: &str,
        command_id: &str,
        scope_id: &str,
        chord: ChordSequence,
        layer: BindingLayer,
        enabled: bool,
        description: &str,
    ) -> Result<Self, KeybindingSpecError> {
        Ok(Self {
            binding_id: validate_identifier("binding_id", binding_id)?,
            command_id: validate_identifier("command_id", command_id)?,
            scope_id: validate_identifier("scope_id", scope_id)?,
            chord,
            layer,
            enabled,
            description: description.trim().to_string(),
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeymapPreset {
    pub preset_id: String,
    pub name: String,
    pub platform: PlatformKind,
    pub entries: BTreeMap<String, KeyBindingEntry>,
}

impl KeymapPreset {
    pub fn new(
        preset_id: &str,
        name: &str,
        platform: PlatformKind,
    ) -> Result<Self, KeybindingSpecError> {
        let trimmed_id = preset_id.trim();
        if trimmed_id.is_empty() {
            return Err(KeybindingSpecError::EmptyPresetId);
        }
        let valid_id = validate_identifier("preset_id", trimmed_id)?;
        Ok(Self {
            preset_id: valid_id,
            name: name.trim().to_string(),
            platform,
            entries: BTreeMap::new(),
        })
    }

    pub fn insert_entry(&mut self, entry: KeyBindingEntry) -> Result<(), KeybindingSpecError> {
        if self.entries.contains_key(&entry.binding_id) {
            return Err(KeybindingSpecError::DuplicateBindingId {
                binding_id: entry.binding_id,
            });
        }
        self.entries.insert(entry.binding_id.clone(), entry);
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MatchResolution {
    pub binding_id: String,
    pub command_id: String,
    pub scope_id: String,
    pub scope_distance: usize,
    pub scope_priority: u16,
    pub layer: BindingLayer,
    pub chord: ChordSequence,
}

fn binding_rank_key(
    entry: &KeyBindingEntry,
    scope_distance: usize,
    scope_priority: u16,
) -> (std::cmp::Reverse<u8>, usize, std::cmp::Reverse<u16>, &str) {
    (
        std::cmp::Reverse(entry.layer as u8),
        scope_distance,
        std::cmp::Reverse(scope_priority),
        entry.binding_id.as_str(),
    )
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PrefixArbitrationPolicy {
    PreferChordPrefix,
    PreferExactMatch,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CancelReason {
    EscapePressed,
    Timeout,
    NoCandidate,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChordStepOutcome {
    Matched(MatchResolution),
    Pending {
        entered: Vec<KeyStroke>,
        remaining_ms: u64,
        candidate_count: usize,
    },
    Cancelled {
        reason: CancelReason,
    },
    NoMatch,
}

#[derive(Debug, Clone)]
pub struct ChordStateMachine {
    entered: Vec<KeyStroke>,
    deadline_ms: Option<u64>,
    timeout_ms: u64,
    policy: PrefixArbitrationPolicy,
}

impl ChordStateMachine {
    pub fn new(
        timeout_ms: u64,
        policy: PrefixArbitrationPolicy,
    ) -> Result<Self, KeybindingSpecError> {
        if !(MIN_TIMEOUT_MS..=MAX_TIMEOUT_MS).contains(&timeout_ms) {
            return Err(KeybindingSpecError::InvalidTimeoutMs { timeout_ms });
        }
        Ok(Self {
            entered: Vec::new(),
            deadline_ms: None,
            timeout_ms,
            policy,
        })
    }

    pub fn with_defaults() -> Self {
        Self {
            entered: Vec::new(),
            deadline_ms: None,
            timeout_ms: DEFAULT_TIMEOUT_MS,
            policy: PrefixArbitrationPolicy::PreferChordPrefix,
        }
    }

    pub fn is_pending(&self) -> bool {
        !self.entered.is_empty()
    }

    pub fn entered_steps(&self) -> &[KeyStroke] {
        &self.entered
    }

    pub fn reset(&mut self) {
        self.entered.clear();
        self.deadline_ms = None;
    }

    pub fn tick(&mut self, now_ms: u64) -> Option<ChordStepOutcome> {
        if let Some(deadline) = self.deadline_ms
            && now_ms >= deadline
        {
            self.reset();
            return Some(ChordStepOutcome::Cancelled {
                reason: CancelReason::Timeout,
            });
        }
        None
    }

    pub fn process_key(
        &mut self,
        stroke: KeyStroke,
        now_ms: u64,
        active_scope: &str,
        registry: &ContextScopeRegistry,
        preset: &KeymapPreset,
    ) -> Result<ChordStepOutcome, KeybindingSpecError> {
        if let Some(deadline) = self.deadline_ms
            && now_ms >= deadline
        {
            self.reset();
        }

        if self.is_pending() && stroke.is_escape_only() {
            self.reset();
            return Ok(ChordStepOutcome::Cancelled {
                reason: CancelReason::EscapePressed,
            });
        }

        let chain = registry.resolve_inheritance_chain(active_scope)?;
        let mut scope_meta = BTreeMap::new();
        for (distance, scope_id) in chain.iter().enumerate() {
            let priority = registry.get(scope_id).map_or(0, |s| s.priority);
            scope_meta.insert(scope_id.as_str(), (distance, priority));
        }

        let mut candidate_seq = self.entered.clone();
        candidate_seq.push(stroke);

        let mut exact_matches: Vec<(&KeyBindingEntry, usize, u16)> = Vec::new();
        let mut prefix_count = 0usize;

        for entry in preset.entries.values() {
            if !entry.enabled {
                continue;
            }
            let Some(&(distance, priority)) = scope_meta.get(entry.scope_id.as_str()) else {
                continue;
            };
            if entry.chord.starts_with_steps(&candidate_seq) {
                if entry.chord.len() == candidate_seq.len() {
                    exact_matches.push((entry, distance, priority));
                } else {
                    prefix_count += 1;
                }
            }
        }

        exact_matches
            .sort_by(|a, b| binding_rank_key(a.0, a.1, a.2).cmp(&binding_rank_key(b.0, b.1, b.2)));

        let has_exact = !exact_matches.is_empty();
        let has_prefix = prefix_count > 0;

        if has_prefix && (!has_exact || self.policy == PrefixArbitrationPolicy::PreferChordPrefix) {
            self.entered = candidate_seq;
            self.deadline_ms = Some(now_ms.saturating_add(self.timeout_ms));
            let remaining_ms = self.timeout_ms;
            return Ok(ChordStepOutcome::Pending {
                entered: self.entered.clone(),
                remaining_ms,
                candidate_count: prefix_count,
            });
        }

        if let Some((entry, distance, priority)) = exact_matches.first() {
            self.reset();
            return Ok(ChordStepOutcome::Matched(MatchResolution {
                binding_id: entry.binding_id.clone(),
                command_id: entry.command_id.clone(),
                scope_id: entry.scope_id.clone(),
                scope_distance: *distance,
                scope_priority: *priority,
                layer: entry.layer,
                chord: entry.chord.clone(),
            }));
        }

        if self.is_pending() {
            self.reset();
            Ok(ChordStepOutcome::Cancelled {
                reason: CancelReason::NoCandidate,
            })
        } else {
            Ok(ChordStepOutcome::NoMatch)
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ConflictSeverity {
    Info,
    Warning,
    Error,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ConflictKind {
    ExactDuplicate,
    PrefixShadow,
    InheritedShadow,
    ModalTextTrap,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BindingConflict {
    pub kind: ConflictKind,
    pub severity: ConflictSeverity,
    pub scope_id: String,
    pub primary_binding_id: String,
    pub secondary_binding_id: Option<String>,
    pub detail: String,
}

pub fn detect_conflicts(
    preset: &KeymapPreset,
    registry: &ContextScopeRegistry,
) -> Vec<BindingConflict> {
    let mut conflicts = Vec::new();
    let enabled: Vec<&KeyBindingEntry> = preset.entries.values().filter(|e| e.enabled).collect();

    for entry in &enabled {
        if registry.is_text_input_scope(&entry.scope_id)
            && entry.chord.len() == 1
            && entry.chord.steps()[0].is_unmodified_printable()
        {
            conflicts.push(BindingConflict {
                kind: ConflictKind::ModalTextTrap,
                severity: ConflictSeverity::Warning,
                scope_id: entry.scope_id.clone(),
                primary_binding_id: entry.binding_id.clone(),
                secondary_binding_id: None,
                detail: format!(
                    "文本输入作用域 {} 中绑定了无修饰可打印键 {}",
                    entry.scope_id,
                    entry.chord.format_canonical()
                ),
            });
        }
    }

    for i in 0..enabled.len() {
        for j in (i + 1)..enabled.len() {
            let a = enabled[i];
            let b = enabled[j];

            if a.scope_id == b.scope_id {
                if a.chord == b.chord && a.command_id != b.command_id {
                    let severity = if a.layer == b.layer {
                        ConflictSeverity::Error
                    } else {
                        ConflictSeverity::Warning
                    };
                    conflicts.push(BindingConflict {
                        kind: ConflictKind::ExactDuplicate,
                        severity,
                        scope_id: a.scope_id.clone(),
                        primary_binding_id: a.binding_id.clone(),
                        secondary_binding_id: Some(b.binding_id.clone()),
                        detail: format!(
                            "作用域 {} 中和弦 {} 存在重复绑定：{} 与 {}",
                            a.scope_id,
                            a.chord.format_canonical(),
                            a.command_id,
                            b.command_id
                        ),
                    });
                } else if a.chord.is_strict_prefix_of(&b.chord)
                    || b.chord.is_strict_prefix_of(&a.chord)
                {
                    conflicts.push(BindingConflict {
                        kind: ConflictKind::PrefixShadow,
                        severity: ConflictSeverity::Warning,
                        scope_id: a.scope_id.clone(),
                        primary_binding_id: a.binding_id.clone(),
                        secondary_binding_id: Some(b.binding_id.clone()),
                        detail: format!(
                            "作用域 {} 中和弦 {} 与 {} 存在前缀遮蔽",
                            a.scope_id,
                            a.chord.format_canonical(),
                            b.chord.format_canonical()
                        ),
                    });
                }
            } else if a.chord == b.chord && a.command_id != b.command_id {
                let a_chain = registry
                    .resolve_inheritance_chain(&a.scope_id)
                    .unwrap_or_default();
                let b_chain = registry
                    .resolve_inheritance_chain(&b.scope_id)
                    .unwrap_or_default();
                if a_chain.contains(&b.scope_id) || b_chain.contains(&a.scope_id) {
                    conflicts.push(BindingConflict {
                        kind: ConflictKind::InheritedShadow,
                        severity: ConflictSeverity::Info,
                        scope_id: a.scope_id.clone(),
                        primary_binding_id: a.binding_id.clone(),
                        secondary_binding_id: Some(b.binding_id.clone()),
                        detail: format!(
                            "跨继承作用域 {} 与 {} 在和弦 {} 上存在覆盖关系",
                            a.scope_id,
                            b.scope_id,
                            a.chord.format_canonical()
                        ),
                    });
                }
            }
        }
    }

    conflicts
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MergeStrategy {
    KeepExisting,
    OverwriteIncoming,
    SkipConflicting,
    AbortOnError,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepairRecord {
    pub disabled_binding_id: String,
    pub kept_binding_id: String,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MergeReport {
    pub merged_preset: KeymapPreset,
    pub added_count: usize,
    pub replaced_count: usize,
    pub skipped_count: usize,
    pub conflicts: Vec<BindingConflict>,
    pub repairs: Vec<RepairRecord>,
}

pub fn merge_presets(
    base: &KeymapPreset,
    incoming: &KeymapPreset,
    registry: &ContextScopeRegistry,
    strategy: MergeStrategy,
) -> Result<MergeReport, KeybindingSpecError> {
    let mut merged = base.clone();
    let mut added_count = 0usize;
    let mut replaced_count = 0usize;
    let mut skipped_count = 0usize;

    for entry in incoming.entries.values() {
        if !registry.contains(&entry.scope_id) {
            return Err(KeybindingSpecError::ScopeNotFound {
                scope_id: entry.scope_id.clone(),
            });
        }

        let exact_clash_id = merged
            .entries
            .values()
            .find(|existing| {
                existing.enabled
                    && entry.enabled
                    && existing.scope_id == entry.scope_id
                    && existing.chord == entry.chord
                    && existing.command_id != entry.command_id
            })
            .map(|e| e.binding_id.clone());

        if let Some(clash_id) = exact_clash_id {
            match strategy {
                MergeStrategy::KeepExisting | MergeStrategy::SkipConflicting => {
                    skipped_count += 1;
                    continue;
                }
                MergeStrategy::OverwriteIncoming => {
                    merged.entries.remove(&clash_id);
                    merged
                        .entries
                        .insert(entry.binding_id.clone(), entry.clone());
                    replaced_count += 1;
                    continue;
                }
                MergeStrategy::AbortOnError => {
                    merged
                        .entries
                        .insert(entry.binding_id.clone(), entry.clone());
                    let conflicts = detect_conflicts(&merged, registry);
                    let error_count = conflicts
                        .iter()
                        .filter(|c| c.severity == ConflictSeverity::Error)
                        .count();
                    return Err(KeybindingSpecError::UnresolvedConflict {
                        count: error_count.max(1),
                    });
                }
            }
        }

        if merged.entries.contains_key(&entry.binding_id) {
            match strategy {
                MergeStrategy::KeepExisting => {
                    skipped_count += 1;
                }
                MergeStrategy::OverwriteIncoming => {
                    merged
                        .entries
                        .insert(entry.binding_id.clone(), entry.clone());
                    replaced_count += 1;
                }
                MergeStrategy::SkipConflicting => {
                    skipped_count += 1;
                }
                MergeStrategy::AbortOnError => {
                    return Err(KeybindingSpecError::DuplicateBindingId {
                        binding_id: entry.binding_id.clone(),
                    });
                }
            }
        } else {
            merged
                .entries
                .insert(entry.binding_id.clone(), entry.clone());
            added_count += 1;
        }
    }

    let conflicts = detect_conflicts(&merged, registry);
    Ok(MergeReport {
        merged_preset: merged,
        added_count,
        replaced_count,
        skipped_count,
        conflicts,
        repairs: Vec::new(),
    })
}

pub fn repair_exact_conflicts(
    preset: &mut KeymapPreset,
    registry: &ContextScopeRegistry,
) -> Vec<RepairRecord> {
    let mut repairs = Vec::new();
    let conflicts = detect_conflicts(preset, registry);

    for conflict in conflicts {
        if conflict.kind != ConflictKind::ExactDuplicate {
            continue;
        }
        let Some(secondary_id) = conflict.secondary_binding_id else {
            continue;
        };
        let (Some(primary), Some(secondary)) = (
            preset.entries.get(&conflict.primary_binding_id),
            preset.entries.get(&secondary_id),
        ) else {
            continue;
        };
        if !primary.enabled || !secondary.enabled {
            continue;
        }
        let (keep_id, disable_id) = if (secondary.layer as u8) > (primary.layer as u8) {
            (secondary.binding_id.clone(), primary.binding_id.clone())
        } else {
            (primary.binding_id.clone(), secondary.binding_id.clone())
        };
        if let Some(target) = preset.entries.get_mut(&disable_id) {
            target.enabled = false;
            repairs.push(RepairRecord {
                disabled_binding_id: disable_id.clone(),
                kept_binding_id: keep_id.clone(),
                reason: format!("保留更高优先级绑定 {keep_id}，停用冲突绑定 {disable_id}"),
            });
        }
    }

    repairs
}

#[cfg(test)]
mod tests;
