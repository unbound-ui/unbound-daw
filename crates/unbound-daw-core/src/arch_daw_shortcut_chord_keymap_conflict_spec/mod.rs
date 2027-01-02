use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum KeyModifier {
    Ctrl,
    Alt,
    Shift,
    Meta,
}

impl KeyModifier {
    pub fn canonical_label(self) -> &'static str {
        match self {
            Self::Ctrl => "Ctrl",
            Self::Alt => "Alt",
            Self::Shift => "Shift",
            Self::Meta => "Meta",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum KeyCode {
    Char(char),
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
    Minus,
    Equals,
    LeftBracket,
    RightBracket,
    Comma,
    Period,
    Slash,
    Semicolon,
    Quote,
    Backquote,
    Backslash,
}

impl KeyCode {
    pub fn normalized(self) -> Result<Self, KeymapSpecError> {
        match self {
            Self::Char(ch) => {
                if !ch.is_ascii_alphabetic() {
                    return Err(KeymapSpecError::InvalidKeyCharacter(ch));
                }
                Ok(Self::Char(ch.to_ascii_uppercase()))
            }
            Self::Digit(digit) => {
                if digit > 9 {
                    return Err(KeymapSpecError::InvalidDigitKey(digit));
                }
                Ok(Self::Digit(digit))
            }
            Self::Function(index) => {
                if index == 0 || index > 24 {
                    return Err(KeymapSpecError::InvalidFunctionKey(index));
                }
                Ok(Self::Function(index))
            }
            other => Ok(other),
        }
    }

    pub fn canonical_label(self) -> String {
        match self {
            Self::Char(ch) => ch.to_ascii_uppercase().to_string(),
            Self::Digit(digit) => digit.to_string(),
            Self::Function(index) => format!("F{index}"),
            Self::Space => "Space".to_string(),
            Self::Enter => "Enter".to_string(),
            Self::Escape => "Escape".to_string(),
            Self::Tab => "Tab".to_string(),
            Self::Backspace => "Backspace".to_string(),
            Self::Delete => "Delete".to_string(),
            Self::Insert => "Insert".to_string(),
            Self::Home => "Home".to_string(),
            Self::End => "End".to_string(),
            Self::PageUp => "PageUp".to_string(),
            Self::PageDown => "PageDown".to_string(),
            Self::ArrowUp => "ArrowUp".to_string(),
            Self::ArrowDown => "ArrowDown".to_string(),
            Self::ArrowLeft => "ArrowLeft".to_string(),
            Self::ArrowRight => "ArrowRight".to_string(),
            Self::Minus => "-".to_string(),
            Self::Equals => "=".to_string(),
            Self::LeftBracket => "[".to_string(),
            Self::RightBracket => "]".to_string(),
            Self::Comma => ",".to_string(),
            Self::Period => ".".to_string(),
            Self::Slash => "/".to_string(),
            Self::Semicolon => ";".to_string(),
            Self::Quote => "'".to_string(),
            Self::Backquote => "`".to_string(),
            Self::Backslash => "\\".to_string(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct KeyStroke {
    modifiers: BTreeSet<KeyModifier>,
    key: KeyCode,
}

impl KeyStroke {
    pub fn new(modifiers: BTreeSet<KeyModifier>, key: KeyCode) -> Result<Self, KeymapSpecError> {
        let normalized_key = key.normalized()?;
        Ok(Self {
            modifiers,
            key: normalized_key,
        })
    }

    pub fn single(key: KeyCode) -> Result<Self, KeymapSpecError> {
        Self::new(BTreeSet::new(), key)
    }

    pub fn modifiers(&self) -> &BTreeSet<KeyModifier> {
        &self.modifiers
    }

    pub fn key(&self) -> KeyCode {
        self.key
    }

    pub fn signature(&self) -> String {
        let mut parts: Vec<String> = self
            .modifiers
            .iter()
            .map(|modifier| modifier.canonical_label().to_string())
            .collect();
        parts.push(self.key.canonical_label());
        parts.join("+")
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct KeyChord {
    strokes: Vec<KeyStroke>,
}

impl KeyChord {
    pub fn new(strokes: Vec<KeyStroke>, max_steps: usize) -> Result<Self, KeymapSpecError> {
        if strokes.is_empty() {
            return Err(KeymapSpecError::EmptyChord);
        }
        if strokes.len() > max_steps {
            return Err(KeymapSpecError::ChordTooLong {
                max_steps,
                actual_steps: strokes.len(),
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
        self.strokes.len() < other.strokes.len() && other.strokes.starts_with(&self.strokes)
    }

    pub fn signature(&self) -> String {
        let parts: Vec<String> = self.strokes.iter().map(KeyStroke::signature).collect();
        parts.join(" -> ")
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ContextScope {
    Global,
    Arrangement,
    PianoRoll,
    AudioEditor,
    AutomationLane,
    Mixer,
    PluginRack,
    Browser,
    Transport,
    ModalDialog,
}

impl ContextScope {
    pub fn parent(self) -> Option<Self> {
        match self {
            Self::Global => None,
            Self::Arrangement => Some(Self::Global),
            Self::PianoRoll => Some(Self::Arrangement),
            Self::AudioEditor => Some(Self::Arrangement),
            Self::AutomationLane => Some(Self::Arrangement),
            Self::Mixer => Some(Self::Global),
            Self::PluginRack => Some(Self::Mixer),
            Self::Browser => Some(Self::Global),
            Self::Transport => Some(Self::Global),
            Self::ModalDialog => Some(Self::Global),
        }
    }

    pub fn ancestry(self) -> Vec<Self> {
        let mut chain = Vec::new();
        let mut current = Some(self);
        while let Some(scope) = current {
            chain.push(scope);
            current = scope.parent();
        }
        chain
    }

    pub fn depth(self) -> usize {
        self.ancestry().len().saturating_sub(1)
    }

    pub fn is_descendant_of(self, ancestor: Self) -> bool {
        if self == ancestor {
            return false;
        }
        self.ancestry().into_iter().any(|scope| scope == ancestor)
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Self::Global => "全局",
            Self::Arrangement => "编曲视图",
            Self::PianoRoll => "钢琴卷帘",
            Self::AudioEditor => "音频编辑器",
            Self::AutomationLane => "自动化包络轨",
            Self::Mixer => "调音台",
            Self::PluginRack => "插件机架",
            Self::Browser => "素材浏览器",
            Self::Transport => "走带控制",
            Self::ModalDialog => "模态对话框",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BindingSource {
    SystemDefault,
    PluginInjected,
    FactoryPreset,
    AccessibilityProfile,
    UserOverride,
}

impl BindingSource {
    pub fn precedence_rank(self) -> u8 {
        match self {
            Self::SystemDefault => 10,
            Self::PluginInjected => 20,
            Self::FactoryPreset => 30,
            Self::AccessibilityProfile => 40,
            Self::UserOverride => 50,
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Self::SystemDefault => "系统默认",
            Self::PluginInjected => "插件注入",
            Self::FactoryPreset => "出厂预设",
            Self::AccessibilityProfile => "无障碍配置",
            Self::UserOverride => "用户覆盖",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BindingRule {
    pub binding_id: String,
    pub command_id: String,
    pub chord: KeyChord,
    pub scope: ContextScope,
    pub source: BindingSource,
    pub priority_weight: u32,
    pub repeatable: bool,
    pub enabled: bool,
}

impl BindingRule {
    pub fn validate(&self, policy: &KeymapPolicy) -> Result<(), KeymapSpecError> {
        if self.binding_id.trim().is_empty() {
            return Err(KeymapSpecError::EmptyBindingId);
        }
        if self.command_id.trim().is_empty() {
            return Err(KeymapSpecError::EmptyCommandId);
        }
        if self.chord.is_empty() {
            return Err(KeymapSpecError::EmptyChord);
        }
        if self.chord.len() > policy.max_chord_steps {
            return Err(KeymapSpecError::ChordTooLong {
                max_steps: policy.max_chord_steps,
                actual_steps: self.chord.len(),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ConflictKind {
    ExactDuplicate,
    PrefixShadow,
    ScopeOverride,
    SystemReserved,
    DuplicateBindingId,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ConflictSeverity {
    Info,
    Warning,
    Error,
    Critical,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ConflictResolutionStrategy {
    PreferHigherSource,
    PreferSpecificScope,
    PreferLongerChord,
    RejectAmbiguous,
    ManualOverrideRequired,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConflictRecord {
    pub kind: ConflictKind,
    pub severity: ConflictSeverity,
    pub scope: ContextScope,
    pub primary_binding_id: String,
    pub conflicting_binding_id: Option<String>,
    pub chord_signature: String,
    pub detail: String,
    pub recommended_strategy: ConflictResolutionStrategy,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeymapPolicy {
    pub max_chord_steps: usize,
    pub chord_timeout_ms: u64,
    pub allow_scope_shadowing: bool,
    pub allow_prefix_timeout_disambiguation: bool,
    pub reject_reserved_chords: bool,
    pub conflict_strategy: ConflictResolutionStrategy,
}

impl KeymapPolicy {
    pub fn default_daw_policy() -> Self {
        Self {
            max_chord_steps: 4,
            chord_timeout_ms: 800,
            allow_scope_shadowing: true,
            allow_prefix_timeout_disambiguation: true,
            reject_reserved_chords: true,
            conflict_strategy: ConflictResolutionStrategy::PreferHigherSource,
        }
    }

    pub fn validate(&self) -> Result<(), KeymapSpecError> {
        if self.max_chord_steps == 0 || self.max_chord_steps > 8 {
            return Err(KeymapSpecError::InvalidMaxChordSteps {
                min_steps: 1,
                max_steps: 8,
                actual_steps: self.max_chord_steps,
            });
        }
        if self.chord_timeout_ms < 100 || self.chord_timeout_ms > 5_000 {
            return Err(KeymapSpecError::InvalidChordTimeout {
                min_ms: 100,
                max_ms: 5_000,
                actual_ms: self.chord_timeout_ms,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeymapSpecError {
    EmptyBindingId,
    EmptyCommandId,
    EmptyChord,
    ChordTooLong {
        max_steps: usize,
        actual_steps: usize,
    },
    InvalidKeyCharacter(char),
    InvalidDigitKey(u8),
    InvalidFunctionKey(u8),
    InvalidMaxChordSteps {
        min_steps: usize,
        max_steps: usize,
        actual_steps: usize,
    },
    InvalidChordTimeout {
        min_ms: u64,
        max_ms: u64,
        actual_ms: u64,
    },
    DuplicateBindingId(String),
    ReservedChordViolation {
        binding_id: String,
        chord_signature: String,
    },
    UnresolvedConflicts(usize),
    UnknownBindingId(String),
}

impl fmt::Display for KeymapSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyBindingId => write!(f, "快捷键绑定标识不能为空"),
            Self::EmptyCommandId => write!(f, "命令标识不能为空"),
            Self::EmptyChord => write!(f, "和弦快捷键序列不能为空"),
            Self::ChordTooLong {
                max_steps,
                actual_steps,
            } => write!(
                f,
                "和弦快捷键步数超出上限：最多允许 {max_steps} 步，实际为 {actual_steps} 步"
            ),
            Self::InvalidKeyCharacter(ch) => {
                write!(f, "不支持的字母按键字符：{ch}，仅允许 ASCII 字母")
            }
            Self::InvalidDigitKey(digit) => {
                write!(f, "不支持的数字键编号：{digit}，有效范围为 0 到 9")
            }
            Self::InvalidFunctionKey(index) => {
                write!(f, "不支持的功能键编号：F{index}，有效范围为 F1 到 F24")
            }
            Self::InvalidMaxChordSteps {
                min_steps,
                max_steps,
                actual_steps,
            } => write!(
                f,
                "和弦步数上限配置无效：允许范围为 {min_steps} 到 {max_steps}，实际为 {actual_steps}"
            ),
            Self::InvalidChordTimeout {
                min_ms,
                max_ms,
                actual_ms,
            } => write!(
                f,
                "和弦超时时间配置无效：允许范围为 {min_ms} 至 {max_ms} 毫秒，实际为 {actual_ms} 毫秒"
            ),
            Self::DuplicateBindingId(id) => {
                write!(f, "存在重复的快捷键绑定标识：{id}")
            }
            Self::ReservedChordViolation {
                binding_id,
                chord_signature,
            } => write!(
                f,
                "绑定 {binding_id} 使用了系统保留快捷键：{chord_signature}"
            ),
            Self::UnresolvedConflicts(count) => {
                write!(f, "存在 {count} 项未消解的严重快捷键冲突，无法编译映射表")
            }
            Self::UnknownBindingId(id) => {
                write!(f, "未找到指定的快捷键绑定标识：{id}")
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeymapAuditReport {
    pub total_bindings: usize,
    pub enabled_bindings: usize,
    pub disabled_bindings: usize,
    pub bindings_per_scope: BTreeMap<ContextScope, usize>,
    pub conflicts: Vec<ConflictRecord>,
    pub critical_count: usize,
    pub error_count: usize,
    pub warning_count: usize,
    pub info_count: usize,
    pub is_deployable: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeymapDiff {
    pub added_binding_ids: BTreeSet<String>,
    pub removed_binding_ids: BTreeSet<String>,
    pub changed_binding_ids: BTreeSet<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeymapRegistry {
    policy: KeymapPolicy,
    bindings: BTreeMap<String, BindingRule>,
    reserved_signatures: BTreeSet<String>,
}

impl KeymapRegistry {
    pub fn new(policy: KeymapPolicy) -> Result<Self, KeymapSpecError> {
        policy.validate()?;
        Ok(Self {
            policy,
            bindings: BTreeMap::new(),
            reserved_signatures: BTreeSet::new(),
        })
    }

    pub fn policy(&self) -> &KeymapPolicy {
        &self.policy
    }

    pub fn bindings(&self) -> &BTreeMap<String, BindingRule> {
        &self.bindings
    }

    pub fn reserve_chord(&mut self, chord: &KeyChord) {
        self.reserved_signatures.insert(chord.signature());
    }

    pub fn reserved_signatures(&self) -> &BTreeSet<String> {
        &self.reserved_signatures
    }

    pub fn register(&mut self, rule: BindingRule) -> Result<(), KeymapSpecError> {
        rule.validate(&self.policy)?;
        if self.bindings.contains_key(&rule.binding_id) {
            return Err(KeymapSpecError::DuplicateBindingId(rule.binding_id));
        }
        let signature = rule.chord.signature();
        if self.policy.reject_reserved_chords && self.reserved_signatures.contains(&signature) {
            return Err(KeymapSpecError::ReservedChordViolation {
                binding_id: rule.binding_id,
                chord_signature: signature,
            });
        }
        self.bindings.insert(rule.binding_id.clone(), rule);
        Ok(())
    }

    pub fn remove(&mut self, binding_id: &str) -> Result<BindingRule, KeymapSpecError> {
        self.bindings
            .remove(binding_id)
            .ok_or_else(|| KeymapSpecError::UnknownBindingId(binding_id.to_string()))
    }

    pub fn set_enabled(&mut self, binding_id: &str, enabled: bool) -> Result<(), KeymapSpecError> {
        let rule = self
            .bindings
            .get_mut(binding_id)
            .ok_or_else(|| KeymapSpecError::UnknownBindingId(binding_id.to_string()))?;
        rule.enabled = enabled;
        Ok(())
    }

    pub fn detect_conflicts(&self) -> Vec<ConflictRecord> {
        let mut conflicts = Vec::new();
        let active_rules: Vec<&BindingRule> =
            self.bindings.values().filter(|rule| rule.enabled).collect();

        for rule in &active_rules {
            let signature = rule.chord.signature();
            if self.reserved_signatures.contains(&signature) {
                conflicts.push(ConflictRecord {
                    kind: ConflictKind::SystemReserved,
                    severity: ConflictSeverity::Critical,
                    scope: rule.scope,
                    primary_binding_id: rule.binding_id.clone(),
                    conflicting_binding_id: None,
                    chord_signature: signature,
                    detail: format!(
                        "作用域「{}」中的绑定 {} 与系统保留快捷键冲突",
                        rule.scope.display_name(),
                        rule.binding_id
                    ),
                    recommended_strategy: ConflictResolutionStrategy::ManualOverrideRequired,
                });
            }
        }

        for i in 0..active_rules.len() {
            for j in (i + 1)..active_rules.len() {
                let first = active_rules[i];
                let second = active_rules[j];
                let first_sig = first.chord.signature();
                let second_sig = second.chord.signature();

                if first.scope == second.scope && first.chord == second.chord {
                    let severity = if self.policy.conflict_strategy
                        == ConflictResolutionStrategy::RejectAmbiguous
                    {
                        ConflictSeverity::Error
                    } else if first.source == second.source
                        && first.priority_weight == second.priority_weight
                    {
                        ConflictSeverity::Error
                    } else {
                        ConflictSeverity::Warning
                    };
                    let strategy = if first.source == second.source
                        && first.priority_weight == second.priority_weight
                    {
                        ConflictResolutionStrategy::ManualOverrideRequired
                    } else {
                        ConflictResolutionStrategy::PreferHigherSource
                    };
                    conflicts.push(ConflictRecord {
                        kind: ConflictKind::ExactDuplicate,
                        severity,
                        scope: first.scope,
                        primary_binding_id: first.binding_id.clone(),
                        conflicting_binding_id: Some(second.binding_id.clone()),
                        chord_signature: first_sig,
                        detail: format!(
                            "作用域「{}」内绑定 {} 与 {} 占用了完全相同的和弦快捷键",
                            first.scope.display_name(),
                            first.binding_id,
                            second.binding_id
                        ),
                        recommended_strategy: strategy,
                    });
                } else if first.scope == second.scope
                    && (first.chord.is_strict_prefix_of(&second.chord)
                        || second.chord.is_strict_prefix_of(&first.chord))
                {
                    let (shorter, longer) = if first.chord.len() < second.chord.len() {
                        (first, second)
                    } else {
                        (second, first)
                    };
                    let severity = if self.policy.allow_prefix_timeout_disambiguation {
                        ConflictSeverity::Warning
                    } else {
                        ConflictSeverity::Error
                    };
                    conflicts.push(ConflictRecord {
                        kind: ConflictKind::PrefixShadow,
                        severity,
                        scope: first.scope,
                        primary_binding_id: shorter.binding_id.clone(),
                        conflicting_binding_id: Some(longer.binding_id.clone()),
                        chord_signature: shorter.chord.signature(),
                        detail: format!(
                            "作用域「{}」内短和弦 {}（{}）是长和弦 {}（{}）的严格前缀",
                            first.scope.display_name(),
                            shorter.binding_id,
                            shorter.chord.signature(),
                            longer.binding_id,
                            longer.chord.signature()
                        ),
                        recommended_strategy: ConflictResolutionStrategy::PreferLongerChord,
                    });
                } else if first.chord == second.chord
                    && (first.scope.is_descendant_of(second.scope)
                        || second.scope.is_descendant_of(first.scope))
                {
                    let (descendant, ancestor) = if first.scope.is_descendant_of(second.scope) {
                        (first, second)
                    } else {
                        (second, first)
                    };
                    let severity = if self.policy.allow_scope_shadowing {
                        ConflictSeverity::Info
                    } else {
                        ConflictSeverity::Error
                    };
                    conflicts.push(ConflictRecord {
                        kind: ConflictKind::ScopeOverride,
                        severity,
                        scope: descendant.scope,
                        primary_binding_id: descendant.binding_id.clone(),
                        conflicting_binding_id: Some(ancestor.binding_id.clone()),
                        chord_signature: first_sig.clone(),
                        detail: format!(
                            "子作用域「{}」的绑定 {} 覆盖了父作用域「{}」的绑定 {}（{}）",
                            descendant.scope.display_name(),
                            descendant.binding_id,
                            ancestor.scope.display_name(),
                            ancestor.binding_id,
                            second_sig
                        ),
                        recommended_strategy: ConflictResolutionStrategy::PreferSpecificScope,
                    });
                }
            }
        }

        conflicts
    }

    pub fn audit(&self) -> KeymapAuditReport {
        let mut bindings_per_scope = BTreeMap::new();
        let mut enabled_bindings = 0usize;
        let mut disabled_bindings = 0usize;

        for rule in self.bindings.values() {
            if rule.enabled {
                enabled_bindings += 1;
            } else {
                disabled_bindings += 1;
            }
            let counter = bindings_per_scope.entry(rule.scope).or_insert(0usize);
            *counter += 1;
        }

        let conflicts = self.detect_conflicts();
        let mut critical_count = 0usize;
        let mut error_count = 0usize;
        let mut warning_count = 0usize;
        let mut info_count = 0usize;

        for record in &conflicts {
            match record.severity {
                ConflictSeverity::Critical => critical_count += 1,
                ConflictSeverity::Error => error_count += 1,
                ConflictSeverity::Warning => warning_count += 1,
                ConflictSeverity::Info => info_count += 1,
            }
        }

        KeymapAuditReport {
            total_bindings: self.bindings.len(),
            enabled_bindings,
            disabled_bindings,
            bindings_per_scope,
            conflicts,
            critical_count,
            error_count,
            warning_count,
            info_count,
            is_deployable: critical_count == 0 && error_count == 0,
        }
    }

    pub fn compile(&self) -> Result<ResolvedKeymap, KeymapSpecError> {
        let audit = self.audit();
        let blocking = audit.critical_count + audit.error_count;
        if blocking > 0 {
            return Err(KeymapSpecError::UnresolvedConflicts(blocking));
        }

        let mut scoped_exact: BTreeMap<ContextScope, BTreeMap<Vec<KeyStroke>, BindingRule>> =
            BTreeMap::new();
        let mut scoped_prefixes: BTreeMap<ContextScope, BTreeMap<Vec<KeyStroke>, usize>> =
            BTreeMap::new();

        for rule in self.bindings.values() {
            if !rule.enabled {
                continue;
            }
            let exact_map = scoped_exact.entry(rule.scope).or_default();
            let strokes = rule.chord.strokes().to_vec();
            let should_replace = match exact_map.get(&strokes) {
                None => true,
                Some(existing) => compare_rule_precedence(rule, existing).is_gt(),
            };
            if should_replace {
                exact_map.insert(strokes.clone(), rule.clone());
            }

            if strokes.len() > 1 {
                let prefix_map = scoped_prefixes.entry(rule.scope).or_default();
                for prefix_len in 1..strokes.len() {
                    let prefix = strokes[..prefix_len].to_vec();
                    let counter = prefix_map.entry(prefix).or_insert(0usize);
                    *counter += 1;
                }
            }
        }

        Ok(ResolvedKeymap {
            chord_timeout_ms: self.policy.chord_timeout_ms,
            allow_prefix_timeout_disambiguation: self.policy.allow_prefix_timeout_disambiguation,
            scoped_exact,
            scoped_prefixes,
        })
    }
}

fn compare_rule_precedence(candidate: &BindingRule, existing: &BindingRule) -> core::cmp::Ordering {
    candidate
        .source
        .precedence_rank()
        .cmp(&existing.source.precedence_rank())
        .then_with(|| candidate.priority_weight.cmp(&existing.priority_weight))
        .then_with(|| existing.binding_id.cmp(&candidate.binding_id))
}

pub fn diff_keymaps(base: &KeymapRegistry, target: &KeymapRegistry) -> KeymapDiff {
    let mut added_binding_ids = BTreeSet::new();
    let mut removed_binding_ids = BTreeSet::new();
    let mut changed_binding_ids = BTreeSet::new();

    for (id, rule) in target.bindings() {
        match base.bindings().get(id) {
            None => {
                added_binding_ids.insert(id.clone());
            }
            Some(base_rule) if base_rule != rule => {
                changed_binding_ids.insert(id.clone());
            }
            Some(_) => {}
        }
    }

    for id in base.bindings().keys() {
        if !target.bindings().contains_key(id) {
            removed_binding_ids.insert(id.clone());
        }
    }

    KeymapDiff {
        added_binding_ids,
        removed_binding_ids,
        changed_binding_ids,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedKeymap {
    chord_timeout_ms: u64,
    allow_prefix_timeout_disambiguation: bool,
    scoped_exact: BTreeMap<ContextScope, BTreeMap<Vec<KeyStroke>, BindingRule>>,
    scoped_prefixes: BTreeMap<ContextScope, BTreeMap<Vec<KeyStroke>, usize>>,
}

impl ResolvedKeymap {
    pub fn chord_timeout_ms(&self) -> u64 {
        self.chord_timeout_ms
    }

    pub fn lookup_exact(&self, scope: ContextScope, strokes: &[KeyStroke]) -> Option<&BindingRule> {
        for candidate_scope in scope.ancestry() {
            if let Some(map) = self.scoped_exact.get(&candidate_scope)
                && let Some(rule) = map.get(strokes)
            {
                return Some(rule);
            }
        }
        None
    }

    pub fn count_prefix_candidates(&self, scope: ContextScope, prefix: &[KeyStroke]) -> usize {
        let mut total = 0usize;
        for candidate_scope in scope.ancestry() {
            if let Some(map) = self.scoped_prefixes.get(&candidate_scope)
                && let Some(count) = map.get(prefix)
            {
                total += *count;
            }
        }
        total
    }

    pub fn allow_prefix_timeout_disambiguation(&self) -> bool {
        self.allow_prefix_timeout_disambiguation
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChordDispatchOutcome {
    Matched {
        binding_id: String,
        command_id: String,
        matched_scope: ContextScope,
        chord_signature: String,
    },
    PendingPrefix {
        entered: Vec<String>,
        candidate_count: usize,
        timeout_ms: u64,
    },
    TimedOutFallback {
        binding_id: String,
        command_id: String,
        matched_scope: ContextScope,
        chord_signature: String,
    },
    NoMatch,
    Cancelled,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChordDispatcher {
    pending_strokes: Vec<KeyStroke>,
    pending_scope: Option<ContextScope>,
}

impl Default for ChordDispatcher {
    fn default() -> Self {
        Self::new()
    }
}

impl ChordDispatcher {
    pub fn new() -> Self {
        Self {
            pending_strokes: Vec::new(),
            pending_scope: None,
        }
    }

    pub fn pending_len(&self) -> usize {
        self.pending_strokes.len()
    }

    pub fn reset(&mut self) {
        self.pending_strokes.clear();
        self.pending_scope = None;
    }

    pub fn flush_timeout(
        &mut self,
        keymap: &ResolvedKeymap,
        elapsed_ms: u64,
    ) -> ChordDispatchOutcome {
        if self.pending_strokes.is_empty() {
            return ChordDispatchOutcome::NoMatch;
        }
        if elapsed_ms < keymap.chord_timeout_ms() {
            let scope = self.pending_scope.unwrap_or(ContextScope::Global);
            let candidate_count = keymap.count_prefix_candidates(scope, &self.pending_strokes);
            let entered = self
                .pending_strokes
                .iter()
                .map(KeyStroke::signature)
                .collect();
            return ChordDispatchOutcome::PendingPrefix {
                entered,
                candidate_count,
                timeout_ms: keymap.chord_timeout_ms().saturating_sub(elapsed_ms),
            };
        }
        let scope = self.pending_scope.unwrap_or(ContextScope::Global);
        let outcome = if keymap.allow_prefix_timeout_disambiguation() {
            match keymap.lookup_exact(scope, &self.pending_strokes) {
                Some(rule) => ChordDispatchOutcome::TimedOutFallback {
                    binding_id: rule.binding_id.clone(),
                    command_id: rule.command_id.clone(),
                    matched_scope: rule.scope,
                    chord_signature: rule.chord.signature(),
                },
                None => ChordDispatchOutcome::NoMatch,
            }
        } else {
            ChordDispatchOutcome::NoMatch
        };
        self.reset();
        outcome
    }

    pub fn push_stroke(
        &mut self,
        keymap: &ResolvedKeymap,
        scope: ContextScope,
        stroke: KeyStroke,
    ) -> ChordDispatchOutcome {
        if stroke.modifiers().is_empty()
            && stroke.key() == KeyCode::Escape
            && !self.pending_strokes.is_empty()
        {
            self.reset();
            return ChordDispatchOutcome::Cancelled;
        }

        if let Some(active_scope) = self.pending_scope
            && active_scope != scope
        {
            self.reset();
        }

        self.pending_scope = Some(scope);
        self.pending_strokes.push(stroke);

        let exact = keymap.lookup_exact(scope, &self.pending_strokes);
        let prefix_count = keymap.count_prefix_candidates(scope, &self.pending_strokes);

        if prefix_count > 0 && (exact.is_none() || keymap.allow_prefix_timeout_disambiguation()) {
            let entered = self
                .pending_strokes
                .iter()
                .map(KeyStroke::signature)
                .collect();
            return ChordDispatchOutcome::PendingPrefix {
                entered,
                candidate_count: prefix_count,
                timeout_ms: keymap.chord_timeout_ms(),
            };
        }

        if let Some(rule) = exact {
            let outcome = ChordDispatchOutcome::Matched {
                binding_id: rule.binding_id.clone(),
                command_id: rule.command_id.clone(),
                matched_scope: rule.scope,
                chord_signature: rule.chord.signature(),
            };
            self.reset();
            return outcome;
        }

        self.reset();
        ChordDispatchOutcome::NoMatch
    }
}

#[cfg(test)]
mod tests;
