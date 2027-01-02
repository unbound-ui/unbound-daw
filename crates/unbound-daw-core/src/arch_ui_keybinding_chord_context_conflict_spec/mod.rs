use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum ModifierKey {
    Ctrl,
    Alt,
    Shift,
    Meta,
}

impl ModifierKey {
    pub fn bit(self) -> u8 {
        match self {
            Self::Ctrl => 0b0001,
            Self::Alt => 0b0010,
            Self::Shift => 0b0100,
            Self::Meta => 0b1000,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Ctrl => "Ctrl",
            Self::Alt => "Alt",
            Self::Shift => "Shift",
            Self::Meta => "Meta",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Ord, PartialOrd)]
pub struct ModifierMask(u8);

impl ModifierMask {
    pub fn none() -> Self {
        Self(0)
    }

    pub fn from_bits(bits: u8) -> Self {
        Self(bits & 0b1111)
    }

    pub fn bits(self) -> u8 {
        self.0
    }

    pub fn with(self, key: ModifierKey) -> Self {
        Self(self.0 | key.bit())
    }

    pub fn without(self, key: ModifierKey) -> Self {
        Self(self.0 & !key.bit())
    }

    pub fn contains(self, key: ModifierKey) -> bool {
        (self.0 & key.bit()) != 0
    }

    pub fn is_empty(self) -> bool {
        self.0 == 0
    }

    pub fn has_command_modifier(self) -> bool {
        self.contains(ModifierKey::Ctrl)
            || self.contains(ModifierKey::Alt)
            || self.contains(ModifierKey::Meta)
    }
}

impl fmt::Display for ModifierMask {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut first = true;
        for key in [
            ModifierKey::Ctrl,
            ModifierKey::Alt,
            ModifierKey::Shift,
            ModifierKey::Meta,
        ] {
            if self.contains(key) {
                if !first {
                    f.write_str("+")?;
                }
                f.write_str(key.label())?;
                first = false;
            }
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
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
    ArrowLeft,
    ArrowRight,
    ArrowUp,
    ArrowDown,
    Home,
    End,
    PageUp,
    PageDown,
    Minus,
    Equal,
    BracketLeft,
    BracketRight,
    Comma,
    Period,
    Slash,
    Semicolon,
    Quote,
    Backtick,
}

impl KeyCode {
    pub fn try_letter(ch: char) -> Result<Self, ChordSpecError> {
        let upper = ch.to_ascii_uppercase();
        if upper.is_ascii_uppercase() {
            Ok(Self::Letter(upper))
        } else {
            Err(ChordSpecError::InvalidKeyCode {
                detail: format!("字母键必须是 A-Z：{ch}"),
            })
        }
    }

    pub fn try_digit(d: u8) -> Result<Self, ChordSpecError> {
        if d <= 9 {
            Ok(Self::Digit(d))
        } else {
            Err(ChordSpecError::InvalidKeyCode {
                detail: format!("数字键必须在 0-9 之间：{d}"),
            })
        }
    }

    pub fn try_function(n: u8) -> Result<Self, ChordSpecError> {
        if (1..=24).contains(&n) {
            Ok(Self::Function(n))
        } else {
            Err(ChordSpecError::InvalidKeyCode {
                detail: format!("功能键必须在 F1-F24 之间：F{n}"),
            })
        }
    }

    pub fn normalize(self) -> Result<Self, ChordSpecError> {
        match self {
            Self::Letter(ch) => Self::try_letter(ch),
            Self::Digit(d) => Self::try_digit(d),
            Self::Function(n) => Self::try_function(n),
            other => Ok(other),
        }
    }
}

impl fmt::Display for KeyCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Letter(ch) => write!(f, "{ch}"),
            Self::Digit(d) => write!(f, "{d}"),
            Self::Function(n) => write!(f, "F{n}"),
            Self::Space => f.write_str("Space"),
            Self::Enter => f.write_str("Enter"),
            Self::Escape => f.write_str("Escape"),
            Self::Tab => f.write_str("Tab"),
            Self::Backspace => f.write_str("Backspace"),
            Self::Delete => f.write_str("Delete"),
            Self::ArrowLeft => f.write_str("ArrowLeft"),
            Self::ArrowRight => f.write_str("ArrowRight"),
            Self::ArrowUp => f.write_str("ArrowUp"),
            Self::ArrowDown => f.write_str("ArrowDown"),
            Self::Home => f.write_str("Home"),
            Self::End => f.write_str("End"),
            Self::PageUp => f.write_str("PageUp"),
            Self::PageDown => f.write_str("PageDown"),
            Self::Minus => f.write_str("Minus"),
            Self::Equal => f.write_str("Equal"),
            Self::BracketLeft => f.write_str("BracketLeft"),
            Self::BracketRight => f.write_str("BracketRight"),
            Self::Comma => f.write_str("Comma"),
            Self::Period => f.write_str("Period"),
            Self::Slash => f.write_str("Slash"),
            Self::Semicolon => f.write_str("Semicolon"),
            Self::Quote => f.write_str("Quote"),
            Self::Backtick => f.write_str("Backtick"),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct KeyStroke {
    modifiers: ModifierMask,
    key: KeyCode,
}

impl KeyStroke {
    pub fn new(modifiers: ModifierMask, key: KeyCode) -> Result<Self, ChordSpecError> {
        let normalized = key.normalize()?;
        Ok(Self {
            modifiers,
            key: normalized,
        })
    }

    pub fn modifiers(self) -> ModifierMask {
        self.modifiers
    }

    pub fn key(self) -> KeyCode {
        self.key
    }

    pub fn is_plain_text_candidate(self) -> bool {
        if self.modifiers.has_command_modifier() {
            return false;
        }
        matches!(
            self.key,
            KeyCode::Letter(_)
                | KeyCode::Digit(_)
                | KeyCode::Space
                | KeyCode::Backspace
                | KeyCode::Delete
                | KeyCode::Minus
                | KeyCode::Equal
                | KeyCode::BracketLeft
                | KeyCode::BracketRight
                | KeyCode::Comma
                | KeyCode::Period
                | KeyCode::Slash
                | KeyCode::Semicolon
                | KeyCode::Quote
                | KeyCode::Backtick
        )
    }
}

impl fmt::Display for KeyStroke {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.modifiers.is_empty() {
            write!(f, "{}", self.key)
        } else {
            write!(f, "{}+{}", self.modifiers, self.key)
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct KeyChord {
    strokes: Vec<KeyStroke>,
}

impl KeyChord {
    pub fn max_strokes() -> usize {
        4
    }

    pub fn single(stroke: KeyStroke) -> Self {
        Self {
            strokes: vec![stroke],
        }
    }

    pub fn from_strokes(strokes: Vec<KeyStroke>) -> Result<Self, ChordSpecError> {
        if strokes.is_empty() || strokes.len() > Self::max_strokes() {
            return Err(ChordSpecError::InvalidChordLength {
                length: strokes.len(),
                max: Self::max_strokes(),
            });
        }
        Ok(Self { strokes })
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

    pub fn is_strict_prefix_of(&self, other: &Self) -> bool {
        self.strokes.len() < other.strokes.len()
            && other.strokes.starts_with(self.strokes.as_slice())
    }

    pub fn canonical_id(&self) -> String {
        let mut out = String::new();
        for (idx, stroke) in self.strokes.iter().enumerate() {
            if idx > 0 {
                out.push(' ');
            }
            out.push_str(&stroke.to_string());
        }
        out
    }
}

impl fmt::Display for KeyChord {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.canonical_id())
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct ContextId(String);

impl ContextId {
    pub fn new(raw: &str) -> Result<Self, ChordSpecError> {
        let trimmed = raw.trim();
        if trimmed.is_empty() || trimmed.chars().any(char::is_whitespace) {
            return Err(ChordSpecError::EmptyIdentifier {
                field: "上下文标识",
            });
        }
        Ok(Self(trimmed.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for ContextId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum ScopeLayer {
    Global,
    Workspace,
    Panel,
    Editor,
    Modal,
    TextInput,
}

impl ScopeLayer {
    pub fn rank(self) -> u8 {
        match self {
            Self::Global => 0,
            Self::Workspace => 1,
            Self::Panel => 2,
            Self::Editor => 3,
            Self::Modal => 4,
            Self::TextInput => 5,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Global => "全局",
            Self::Workspace => "工作区",
            Self::Panel => "面板",
            Self::Editor => "编辑器",
            Self::Modal => "模态框",
            Self::TextInput => "文本输入",
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ContextNode {
    pub id: ContextId,
    pub label: String,
    pub parent: Option<ContextId>,
    pub layer: ScopeLayer,
    pub captures_plain_keys: bool,
}

impl ContextNode {
    pub fn new(
        id: ContextId,
        label: &str,
        parent: Option<ContextId>,
        layer: ScopeLayer,
        captures_plain_keys: bool,
    ) -> Result<Self, ChordSpecError> {
        let trimmed = label.trim();
        if trimmed.is_empty() {
            return Err(ChordSpecError::EmptyIdentifier {
                field: "上下文名称",
            });
        }
        Ok(Self {
            id,
            label: trimmed.to_owned(),
            parent,
            layer,
            captures_plain_keys,
        })
    }
}

#[derive(Clone, Debug, Default)]
pub struct ContextRegistry {
    nodes: BTreeMap<ContextId, ContextNode>,
}

impl ContextRegistry {
    pub fn new() -> Self {
        Self {
            nodes: BTreeMap::new(),
        }
    }

    pub fn register(&mut self, node: ContextNode) -> Result<(), ChordSpecError> {
        if self.nodes.contains_key(&node.id) {
            return Err(ChordSpecError::DuplicateContext {
                context_id: node.id.as_str().to_owned(),
            });
        }
        if let Some(parent_id) = &node.parent {
            if parent_id == &node.id {
                return Err(ChordSpecError::ContextCycle {
                    context_id: node.id.as_str().to_owned(),
                });
            }
            let Some(parent_node) = self.nodes.get(parent_id) else {
                return Err(ChordSpecError::MissingParentContext {
                    context_id: node.id.as_str().to_owned(),
                    parent_id: parent_id.as_str().to_owned(),
                });
            };
            if node.layer.rank() < parent_node.layer.rank() {
                return Err(ChordSpecError::InvalidLayerHierarchy {
                    child_id: node.id.as_str().to_owned(),
                    child_layer: node.layer,
                    parent_id: parent_id.as_str().to_owned(),
                    parent_layer: parent_node.layer,
                });
            }
        }
        self.nodes.insert(node.id.clone(), node);
        Ok(())
    }

    pub fn get(&self, id: &ContextId) -> Option<&ContextNode> {
        self.nodes.get(id)
    }

    pub fn contains(&self, id: &ContextId) -> bool {
        self.nodes.contains_key(id)
    }

    pub fn len(&self) -> usize {
        self.nodes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }

    pub fn ancestry_chain(&self, id: &ContextId) -> Result<Vec<ContextId>, ChordSpecError> {
        if !self.nodes.contains_key(id) {
            return Err(ChordSpecError::UnknownContext {
                context_id: id.as_str().to_owned(),
            });
        }
        let mut chain = Vec::new();
        let mut visited = BTreeSet::new();
        let mut cursor = Some(id.clone());
        while let Some(current) = cursor {
            if !visited.insert(current.clone()) {
                return Err(ChordSpecError::ContextCycle {
                    context_id: current.as_str().to_owned(),
                });
            }
            let Some(node) = self.nodes.get(&current) else {
                return Err(ChordSpecError::UnknownContext {
                    context_id: current.as_str().to_owned(),
                });
            };
            chain.push(current);
            cursor = node.parent.clone();
        }
        Ok(chain)
    }

    pub fn distance_to_ancestor(
        &self,
        child: &ContextId,
        ancestor: &ContextId,
    ) -> Result<Option<usize>, ChordSpecError> {
        let chain = self.ancestry_chain(child)?;
        Ok(chain.iter().position(|id| id == ancestor))
    }

    pub fn is_descendant_of(
        &self,
        child: &ContextId,
        ancestor: &ContextId,
    ) -> Result<bool, ChordSpecError> {
        Ok(matches!(
            self.distance_to_ancestor(child, ancestor)?,
            Some(d) if d > 0
        ))
    }

    pub fn shares_lineage(&self, a: &ContextId, b: &ContextId) -> Result<bool, ChordSpecError> {
        if a == b {
            return Ok(self.contains(a));
        }
        Ok(self.is_descendant_of(a, b)? || self.is_descendant_of(b, a)?)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum BindingSource {
    Default,
    Platform,
    Preset,
    Plugin,
    User,
}

impl BindingSource {
    pub fn rank(self) -> u8 {
        match self {
            Self::Default => 0,
            Self::Platform => 1,
            Self::Preset => 2,
            Self::Plugin => 3,
            Self::User => 4,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Default => "内置默认",
            Self::Platform => "平台适配",
            Self::Preset => "预设方案",
            Self::Plugin => "插件扩展",
            Self::User => "用户自定义",
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct CommandId(String);

impl CommandId {
    pub fn new(raw: &str) -> Result<Self, ChordSpecError> {
        let trimmed = raw.trim();
        if trimmed.is_empty() || trimmed.chars().any(char::is_whitespace) {
            return Err(ChordSpecError::EmptyIdentifier {
                field: "命令标识"
            });
        }
        Ok(Self(trimmed.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for CommandId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct KeybindingEntry {
    pub binding_id: String,
    pub command_id: CommandId,
    pub chord: KeyChord,
    pub context_id: ContextId,
    pub source: BindingSource,
    pub priority: i32,
    pub enabled: bool,
    pub when_tags: BTreeSet<String>,
}

impl KeybindingEntry {
    pub fn new(
        binding_id: &str,
        command_id: CommandId,
        chord: KeyChord,
        context_id: ContextId,
        source: BindingSource,
        priority: i32,
    ) -> Result<Self, ChordSpecError> {
        let trimmed = binding_id.trim();
        if trimmed.is_empty() || trimmed.chars().any(char::is_whitespace) {
            return Err(ChordSpecError::EmptyIdentifier {
                field: "绑定标识"
            });
        }
        Ok(Self {
            binding_id: trimmed.to_owned(),
            command_id,
            chord,
            context_id,
            source,
            priority,
            enabled: true,
            when_tags: BTreeSet::new(),
        })
    }

    pub fn with_when_tags(mut self, tags: impl IntoIterator<Item = String>) -> Self {
        for tag in tags {
            let trimmed = tag.trim();
            if !trimmed.is_empty() {
                self.when_tags.insert(trimmed.to_owned());
            }
        }
        self
    }

    pub fn with_enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    pub fn matches_tags(&self, active_tags: &BTreeSet<String>) -> bool {
        self.when_tags.iter().all(|tag| active_tags.contains(tag))
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum ConflictKind {
    ExactDuplicate,
    PrefixShadow,
    AncestorShadow,
    ConditionOverlap,
}

impl ConflictKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::ExactDuplicate => "精确重复冲突",
            Self::PrefixShadow => "和弦前缀遮蔽",
            Self::AncestorShadow => "子作用域覆盖",
            Self::ConditionOverlap => "条件标签重叠",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum ConflictSeverity {
    Info,
    Warning,
    Error,
}

impl ConflictSeverity {
    pub fn label(self) -> &'static str {
        match self {
            Self::Info => "提示",
            Self::Warning => "警告",
            Self::Error => "错误",
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ConflictRecord {
    pub kind: ConflictKind,
    pub severity: ConflictSeverity,
    pub context_a: ContextId,
    pub context_b: ContextId,
    pub binding_a: String,
    pub binding_b: String,
    pub chord_a: KeyChord,
    pub chord_b: KeyChord,
    pub reason: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ConflictSummary {
    pub total: usize,
    pub errors: usize,
    pub warnings: usize,
    pub infos: usize,
    pub by_kind: BTreeMap<ConflictKind, usize>,
}

impl ConflictSummary {
    pub fn from_records(records: &[ConflictRecord]) -> Self {
        let mut errors = 0;
        let mut warnings = 0;
        let mut infos = 0;
        let mut by_kind = BTreeMap::new();
        for record in records {
            match record.severity {
                ConflictSeverity::Error => errors += 1,
                ConflictSeverity::Warning => warnings += 1,
                ConflictSeverity::Info => infos += 1,
            }
            *by_kind.entry(record.kind).or_insert(0) += 1;
        }
        Self {
            total: records.len(),
            errors,
            warnings,
            infos,
            by_kind,
        }
    }

    pub fn has_blocking_conflicts(&self) -> bool {
        self.errors > 0
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PrefixPolicy {
    WaitForChord,
    PreferExactMatch,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ChordResolution {
    Matched {
        binding_id: String,
        command_id: CommandId,
        context_id: ContextId,
        source: BindingSource,
        priority: i32,
    },
    PendingPrefix {
        candidates: Vec<String>,
        matched_depth: usize,
    },
    Ambiguous {
        binding_ids: Vec<String>,
        command_ids: Vec<CommandId>,
    },
    Unmatched,
    BlockedByTextInput,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ChordSpecError {
    EmptyIdentifier {
        field: &'static str,
    },
    InvalidKeyCode {
        detail: String,
    },
    InvalidChordLength {
        length: usize,
        max: usize,
    },
    DuplicateContext {
        context_id: String,
    },
    MissingParentContext {
        context_id: String,
        parent_id: String,
    },
    ContextCycle {
        context_id: String,
    },
    InvalidLayerHierarchy {
        child_id: String,
        child_layer: ScopeLayer,
        parent_id: String,
        parent_layer: ScopeLayer,
    },
    UnknownContext {
        context_id: String,
    },
    DuplicateBinding {
        binding_id: String,
    },
    UnknownBinding {
        binding_id: String,
    },
    EmptySequence,
}

impl fmt::Display for ChordSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyIdentifier { field } => write!(f, "{field}不能为空或包含空白字符"),
            Self::InvalidKeyCode { detail } => write!(f, "无效按键编码：{detail}"),
            Self::InvalidChordLength { length, max } => {
                write!(f, "和弦长度无效：{length}，允许范围为 1..={max}")
            }
            Self::DuplicateContext { context_id } => write!(f, "重复注册的上下文：{context_id}"),
            Self::MissingParentContext {
                context_id,
                parent_id,
            } => write!(f, "上下文 {context_id} 的父级 {parent_id} 不存在"),
            Self::ContextCycle { context_id } => write!(f, "检测到上下文循环引用：{context_id}"),
            Self::InvalidLayerHierarchy {
                child_id,
                child_layer,
                parent_id,
                parent_layer,
            } => write!(
                f,
                "上下文层级倒置：子级 {child_id}（{}）不能低于父级 {parent_id}（{}）",
                child_layer.label(),
                parent_layer.label()
            ),
            Self::UnknownContext { context_id } => write!(f, "未注册的上下文：{context_id}"),
            Self::DuplicateBinding { binding_id } => write!(f, "重复的快捷键绑定：{binding_id}"),
            Self::UnknownBinding { binding_id } => write!(f, "未找到快捷键绑定：{binding_id}"),
            Self::EmptySequence => f.write_str("按键序列不能为空"),
        }
    }
}

impl std::error::Error for ChordSpecError {}

#[derive(Clone, Debug)]
pub struct KeybindingTable {
    contexts: ContextRegistry,
    entries: BTreeMap<String, KeybindingEntry>,
}

impl KeybindingTable {
    pub fn new(contexts: ContextRegistry) -> Self {
        Self {
            contexts,
            entries: BTreeMap::new(),
        }
    }

    pub fn contexts(&self) -> &ContextRegistry {
        &self.contexts
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn add_binding(&mut self, entry: KeybindingEntry) -> Result<(), ChordSpecError> {
        if !self.contexts.contains(&entry.context_id) {
            return Err(ChordSpecError::UnknownContext {
                context_id: entry.context_id.as_str().to_owned(),
            });
        }
        if self.entries.contains_key(&entry.binding_id) {
            return Err(ChordSpecError::DuplicateBinding {
                binding_id: entry.binding_id,
            });
        }
        self.entries.insert(entry.binding_id.clone(), entry);
        Ok(())
    }

    pub fn remove_binding(&mut self, binding_id: &str) -> bool {
        self.entries.remove(binding_id).is_some()
    }

    pub fn set_enabled(&mut self, binding_id: &str, enabled: bool) -> Result<(), ChordSpecError> {
        let Some(entry) = self.entries.get_mut(binding_id) else {
            return Err(ChordSpecError::UnknownBinding {
                binding_id: binding_id.to_owned(),
            });
        };
        entry.enabled = enabled;
        Ok(())
    }

    pub fn get_binding(&self, binding_id: &str) -> Option<&KeybindingEntry> {
        self.entries.get(binding_id)
    }

    pub fn effective_bindings_for_context(
        &self,
        context_id: &ContextId,
        active_tags: &BTreeSet<String>,
    ) -> Result<Vec<&KeybindingEntry>, ChordSpecError> {
        let chain = self.contexts.ancestry_chain(context_id)?;
        let mut distances = BTreeMap::new();
        for (idx, cid) in chain.into_iter().enumerate() {
            distances.insert(cid, idx);
        }
        let mut list: Vec<(usize, &KeybindingEntry)> = self
            .entries
            .values()
            .filter(|entry| entry.enabled && entry.matches_tags(active_tags))
            .filter_map(|entry| distances.get(&entry.context_id).map(|d| (*d, entry)))
            .collect();
        list.sort_by(|(da, a), (db, b)| {
            da.cmp(db)
                .then_with(|| b.source.rank().cmp(&a.source.rank()))
                .then_with(|| b.when_tags.len().cmp(&a.when_tags.len()))
                .then_with(|| b.priority.cmp(&a.priority))
                .then_with(|| a.binding_id.cmp(&b.binding_id))
        });
        Ok(list.into_iter().map(|(_, entry)| entry).collect())
    }

    pub fn resolve(
        &self,
        sequence: &[KeyStroke],
        context_id: &ContextId,
        active_tags: &BTreeSet<String>,
    ) -> Result<ChordResolution, ChordSpecError> {
        self.resolve_with_policy(
            sequence,
            context_id,
            active_tags,
            PrefixPolicy::WaitForChord,
        )
    }

    pub fn resolve_with_policy(
        &self,
        sequence: &[KeyStroke],
        context_id: &ContextId,
        active_tags: &BTreeSet<String>,
        policy: PrefixPolicy,
    ) -> Result<ChordResolution, ChordSpecError> {
        if sequence.is_empty() {
            return Err(ChordSpecError::EmptySequence);
        }
        let Some(node) = self.contexts.get(context_id) else {
            return Err(ChordSpecError::UnknownContext {
                context_id: context_id.as_str().to_owned(),
            });
        };
        if node.captures_plain_keys && sequence.len() == 1 && sequence[0].is_plain_text_candidate()
        {
            return Ok(ChordResolution::BlockedByTextInput);
        }
        let chain = self.contexts.ancestry_chain(context_id)?;
        let mut distances = BTreeMap::new();
        for (idx, cid) in chain.into_iter().enumerate() {
            distances.insert(cid, idx);
        }

        let mut exact_candidates: Vec<(usize, &KeybindingEntry)> = Vec::new();
        let mut prefix_candidates: Vec<&KeybindingEntry> = Vec::new();

        for entry in self.entries.values() {
            if !entry.enabled || !entry.matches_tags(active_tags) {
                continue;
            }
            let Some(&distance) = distances.get(&entry.context_id) else {
                continue;
            };
            let strokes = entry.chord.strokes();
            if strokes == sequence {
                exact_candidates.push((distance, entry));
            } else if strokes.len() > sequence.len() && strokes.starts_with(sequence) {
                prefix_candidates.push(entry);
            }
        }

        if !prefix_candidates.is_empty()
            && (exact_candidates.is_empty() || policy == PrefixPolicy::WaitForChord)
        {
            let mut ids: Vec<String> = prefix_candidates
                .into_iter()
                .map(|entry| entry.binding_id.clone())
                .collect();
            ids.sort();
            return Ok(ChordResolution::PendingPrefix {
                candidates: ids,
                matched_depth: sequence.len(),
            });
        }

        if exact_candidates.is_empty() {
            return Ok(ChordResolution::Unmatched);
        }

        exact_candidates.sort_by(|(da, a), (db, b)| {
            da.cmp(db)
                .then_with(|| b.source.rank().cmp(&a.source.rank()))
                .then_with(|| b.when_tags.len().cmp(&a.when_tags.len()))
                .then_with(|| b.priority.cmp(&a.priority))
                .then_with(|| a.binding_id.cmp(&b.binding_id))
        });

        let (best_dist, best_entry) = exact_candidates[0];
        let best_key = (
            best_dist,
            best_entry.source.rank(),
            best_entry.when_tags.len(),
            best_entry.priority,
        );

        let mut tied: Vec<&KeybindingEntry> = exact_candidates
            .into_iter()
            .filter(|(d, entry)| {
                (
                    *d,
                    entry.source.rank(),
                    entry.when_tags.len(),
                    entry.priority,
                ) == best_key
            })
            .map(|(_, entry)| entry)
            .collect();

        let distinct_commands: BTreeSet<CommandId> =
            tied.iter().map(|entry| entry.command_id.clone()).collect();

        if distinct_commands.len() > 1 {
            tied.sort_by(|a, b| a.binding_id.cmp(&b.binding_id));
            return Ok(ChordResolution::Ambiguous {
                binding_ids: tied
                    .into_iter()
                    .map(|entry| entry.binding_id.clone())
                    .collect(),
                command_ids: distinct_commands.into_iter().collect(),
            });
        }

        Ok(ChordResolution::Matched {
            binding_id: best_entry.binding_id.clone(),
            command_id: best_entry.command_id.clone(),
            context_id: best_entry.context_id.clone(),
            source: best_entry.source,
            priority: best_entry.priority,
        })
    }

    pub fn detect_conflicts(&self) -> Vec<ConflictRecord> {
        let mut records = Vec::new();
        let items: Vec<&KeybindingEntry> = self
            .entries
            .values()
            .filter(|entry| entry.enabled)
            .collect();
        for i in 0..items.len() {
            for j in (i + 1)..items.len() {
                if let Some(record) = self.compare_pair(items[i], items[j]) {
                    records.push(record);
                }
            }
        }
        records.sort_by(|a, b| {
            b.severity
                .cmp(&a.severity)
                .then_with(|| a.kind.cmp(&b.kind))
                .then_with(|| a.binding_a.cmp(&b.binding_a))
                .then_with(|| a.binding_b.cmp(&b.binding_b))
        });
        records
    }

    pub fn detect_conflicts_for_binding(
        &self,
        binding_id: &str,
    ) -> Result<Vec<ConflictRecord>, ChordSpecError> {
        let Some(target) = self.entries.get(binding_id) else {
            return Err(ChordSpecError::UnknownBinding {
                binding_id: binding_id.to_owned(),
            });
        };
        if !target.enabled {
            return Ok(Vec::new());
        }
        let mut records = Vec::new();
        for other in self.entries.values() {
            if !other.enabled || other.binding_id == target.binding_id {
                continue;
            }
            if let Some(record) = self.compare_pair(target, other) {
                records.push(record);
            }
        }
        records.sort_by(|a, b| {
            b.severity
                .cmp(&a.severity)
                .then_with(|| a.kind.cmp(&b.kind))
                .then_with(|| a.binding_a.cmp(&b.binding_a))
                .then_with(|| a.binding_b.cmp(&b.binding_b))
        });
        Ok(records)
    }

    fn compare_pair(&self, a: &KeybindingEntry, b: &KeybindingEntry) -> Option<ConflictRecord> {
        let lineage = matches!(
            self.contexts.shares_lineage(&a.context_id, &b.context_id),
            Ok(true)
        );
        if !lineage {
            return None;
        }
        let (first, second) = if a.binding_id <= b.binding_id {
            (a, b)
        } else {
            (b, a)
        };
        if first.chord.is_strict_prefix_of(&second.chord)
            || second.chord.is_strict_prefix_of(&first.chord)
        {
            return Some(ConflictRecord {
                kind: ConflictKind::PrefixShadow,
                severity: ConflictSeverity::Warning,
                context_a: first.context_id.clone(),
                context_b: second.context_id.clone(),
                binding_a: first.binding_id.clone(),
                binding_b: second.binding_id.clone(),
                chord_a: first.chord.clone(),
                chord_b: second.chord.clone(),
                reason: format!("和弦 {} 与 {} 存在前缀遮蔽关系", first.chord, second.chord),
            });
        }
        if first.chord != second.chord {
            return None;
        }
        if first.context_id != second.context_id {
            return Some(ConflictRecord {
                kind: ConflictKind::AncestorShadow,
                severity: ConflictSeverity::Info,
                context_a: first.context_id.clone(),
                context_b: second.context_id.clone(),
                binding_a: first.binding_id.clone(),
                binding_b: second.binding_id.clone(),
                chord_a: first.chord.clone(),
                chord_b: second.chord.clone(),
                reason: format!(
                    "作用域 {} 与 {} 上绑定了相同和弦 {}",
                    first.context_id, second.context_id, first.chord
                ),
            });
        }
        if first.when_tags == second.when_tags {
            let same_rank = first.source == second.source && first.priority == second.priority;
            let severity = if same_rank {
                ConflictSeverity::Error
            } else {
                ConflictSeverity::Warning
            };
            return Some(ConflictRecord {
                kind: ConflictKind::ExactDuplicate,
                severity,
                context_a: first.context_id.clone(),
                context_b: second.context_id.clone(),
                binding_a: first.binding_id.clone(),
                binding_b: second.binding_id.clone(),
                chord_a: first.chord.clone(),
                chord_b: second.chord.clone(),
                reason: format!(
                    "上下文 {} 中和弦 {} 存在重复绑定（{} 与 {}）",
                    first.context_id, first.chord, first.command_id, second.command_id
                ),
            });
        }
        if first.when_tags.is_subset(&second.when_tags)
            || second.when_tags.is_subset(&first.when_tags)
        {
            return Some(ConflictRecord {
                kind: ConflictKind::ConditionOverlap,
                severity: ConflictSeverity::Warning,
                context_a: first.context_id.clone(),
                context_b: second.context_id.clone(),
                binding_a: first.binding_id.clone(),
                binding_b: second.binding_id.clone(),
                chord_a: first.chord.clone(),
                chord_b: second.chord.clone(),
                reason: format!(
                    "上下文 {} 中和弦 {} 的条件标签存在包含重叠",
                    first.context_id, first.chord
                ),
            });
        }
        None
    }
}

#[derive(Clone, Debug)]
pub struct ChordMatcherState {
    buffer: Vec<KeyStroke>,
    last_timestamp_ms: Option<u64>,
    timeout_ms: u64,
}

impl ChordMatcherState {
    pub fn new(timeout_ms: u64) -> Self {
        Self {
            buffer: Vec::new(),
            last_timestamp_ms: None,
            timeout_ms,
        }
    }

    pub fn timeout_ms(&self) -> u64 {
        self.timeout_ms
    }

    pub fn buffer(&self) -> &[KeyStroke] {
        &self.buffer
    }

    pub fn reset(&mut self) {
        self.buffer.clear();
        self.last_timestamp_ms = None;
    }

    pub fn feed(
        &mut self,
        stroke: KeyStroke,
        timestamp_ms: u64,
        table: &KeybindingTable,
        context_id: &ContextId,
        active_tags: &BTreeSet<String>,
    ) -> Result<ChordResolution, ChordSpecError> {
        if let Some(last) = self.last_timestamp_ms
            && timestamp_ms.saturating_sub(last) > self.timeout_ms
        {
            self.buffer.clear();
        }
        if self.buffer.len() >= KeyChord::max_strokes() {
            self.buffer.clear();
        }
        self.buffer.push(stroke);
        self.last_timestamp_ms = Some(timestamp_ms);
        let resolution = table.resolve(&self.buffer, context_id, active_tags)?;
        if !matches!(resolution, ChordResolution::PendingPrefix { .. }) {
            self.buffer.clear();
            self.last_timestamp_ms = None;
        }
        Ok(resolution)
    }
}

#[cfg(test)]
mod tests;
