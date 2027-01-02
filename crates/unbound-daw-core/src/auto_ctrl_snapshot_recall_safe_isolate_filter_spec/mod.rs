use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FilterSpecError {
    EmptyChannelId,
    InvalidChannelId(String),
    EmptySnapshotId,
    EmptyGroupTag,
    EmptyParameterName,
    InvalidFloatValue {
        field: String,
    },
    InvalidEpsilon {
        value_bits: u64,
    },
    InvalidThreshold {
        field: String,
    },
    ChannelNotFound {
        channel_id: String,
    },
    SnapshotMismatch {
        expected: String,
        actual: String,
    },
    InvalidSlotIndex {
        domain: ParameterDomain,
        slot: u8,
        max_slot: u8,
    },
    ValueTypeMismatch {
        address: String,
        expected: String,
        actual: String,
    },
    AuditRejected {
        reason: String,
    },
    DuplicateChannel {
        channel_id: String,
    },
    MaxRulesExceeded {
        limit: usize,
    },
}

impl fmt::Display for FilterSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyChannelId => write!(f, "通道标识不能为空"),
            Self::InvalidChannelId(id) => write!(f, "通道标识包含非法控制字符或空白：{id}"),
            Self::EmptySnapshotId => write!(f, "快照标识不能为空"),
            Self::EmptyGroupTag => write!(f, "编组标签不能为空"),
            Self::EmptyParameterName => write!(f, "参数名称不能为空"),
            Self::InvalidFloatValue { field } => write!(f, "字段 {field} 包含非有限浮点数值"),
            Self::InvalidEpsilon { value_bits } => {
                write!(f, "比较容差无效（位表示：0x{value_bits:016x}）")
            }
            Self::InvalidThreshold { field } => write!(f, "阈值字段 {field} 必须为非负有限值"),
            Self::ChannelNotFound { channel_id } => write!(f, "未找到通道：{channel_id}"),
            Self::SnapshotMismatch { expected, actual } => {
                write!(f, "快照标识不匹配：期望 {expected}，实际 {actual}")
            }
            Self::InvalidSlotIndex {
                domain,
                slot,
                max_slot,
            } => {
                write!(
                    f,
                    "参数域 {} 的槽位索引 {slot} 超出上限 {max_slot}",
                    domain.label_zh()
                )
            }
            Self::ValueTypeMismatch {
                address,
                expected,
                actual,
            } => {
                write!(
                    f,
                    "参数 {address} 值类型不匹配：期望 {expected}，实际 {actual}"
                )
            }
            Self::AuditRejected { reason } => write!(f, "作用域审计拒绝执行：{reason}"),
            Self::DuplicateChannel { channel_id } => write!(f, "通道标识重复：{channel_id}"),
            Self::MaxRulesExceeded { limit } => write!(f, "规则数量超出上限：{limit}"),
        }
    }
}

impl std::error::Error for FilterSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ParameterDomain {
    Fader,
    Pan,
    Mute,
    Send,
    Plugin,
}

impl ParameterDomain {
    pub fn all() -> [ParameterDomain; 5] {
        [Self::Fader, Self::Pan, Self::Mute, Self::Send, Self::Plugin]
    }

    pub fn bit(self) -> u8 {
        match self {
            Self::Fader => 1 << 0,
            Self::Pan => 1 << 1,
            Self::Mute => 1 << 2,
            Self::Send => 1 << 3,
            Self::Plugin => 1 << 4,
        }
    }

    pub fn full_mask() -> u8 {
        Self::Fader.bit()
            | Self::Pan.bit()
            | Self::Mute.bit()
            | Self::Send.bit()
            | Self::Plugin.bit()
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Fader => "推子",
            Self::Pan => "声像",
            Self::Mute => "静音",
            Self::Send => "发送",
            Self::Plugin => "插件",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        match code {
            "fader" | "Fader" => Some(Self::Fader),
            "pan" | "Pan" => Some(Self::Pan),
            "mute" | "Mute" => Some(Self::Mute),
            "send" | "Send" => Some(Self::Send),
            "plugin" | "Plugin" => Some(Self::Plugin),
            _ => None,
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            Self::Fader => "fader",
            Self::Pan => "pan",
            Self::Mute => "mute",
            Self::Send => "send",
            Self::Plugin => "plugin",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ChannelKind {
    Audio,
    Instrument,
    Bus,
    Aux,
    Vca,
    Master,
}

impl ChannelKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Audio => "音频轨",
            Self::Instrument => "乐器轨",
            Self::Bus => "编组总线",
            Self::Aux => "辅助返回",
            Self::Vca => "VCA 控制轨",
            Self::Master => "主输出总线",
        }
    }

    pub fn is_master(self) -> bool {
        matches!(self, Self::Master)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub enum IsolationRule {
    #[default]
    Inherit,
    Safe,
    Recallable,
}

impl IsolationRule {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Inherit => "继承",
            Self::Safe => "隔离保护",
            Self::Recallable => "允许召回",
        }
    }

    pub fn is_explicit(self) -> bool {
        !matches!(self, Self::Inherit)
    }

    pub fn is_safe(self) -> bool {
        matches!(self, Self::Safe)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MergePolicy {
    LocalOverridesGlobal,
    SafeAlwaysWins,
}

impl MergePolicy {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::LocalOverridesGlobal => "局部优先覆盖全局",
            Self::SafeAlwaysWins => "安全隔离始终优先",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ResolutionSource {
    SystemDefault,
    GlobalDomain,
    ChannelKindRule,
    GroupTagRule,
    ChannelLock,
    ChannelDomain,
    ChannelSlot,
    SnapshotGlobalDomain,
    SnapshotChannelLock,
    SnapshotChannelDomain,
    SnapshotChannelSlot,
}

impl ResolutionSource {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::SystemDefault => "系统默认",
            Self::GlobalDomain => "全局参数域",
            Self::ChannelKindRule => "通道类型规则",
            Self::GroupTagRule => "编组标签规则",
            Self::ChannelLock => "通道级锁",
            Self::ChannelDomain => "通道参数域",
            Self::ChannelSlot => "通道槽位级",
            Self::SnapshotGlobalDomain => "快照全局覆盖",
            Self::SnapshotChannelLock => "快照通道锁",
            Self::SnapshotChannelDomain => "快照通道参数域",
            Self::SnapshotChannelSlot => "快照通道槽位级",
        }
    }

    pub fn priority_rank(self) -> u8 {
        match self {
            Self::SystemDefault => 0,
            Self::GlobalDomain => 1,
            Self::ChannelKindRule => 2,
            Self::GroupTagRule => 3,
            Self::ChannelLock => 4,
            Self::ChannelDomain => 5,
            Self::ChannelSlot => 6,
            Self::SnapshotGlobalDomain => 7,
            Self::SnapshotChannelLock => 8,
            Self::SnapshotChannelDomain => 9,
            Self::SnapshotChannelSlot => 10,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EffectiveDecision {
    pub blocked: bool,
    pub rule: IsolationRule,
    pub source: ResolutionSource,
    pub conflict_detected: bool,
    pub origin_tag: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RecallSafeMask {
    bits: u8,
    isolated_send_slots: BTreeSet<u8>,
    isolated_plugin_slots: BTreeSet<u8>,
}

impl RecallSafeMask {
    pub fn empty() -> Self {
        Self {
            bits: 0,
            isolated_send_slots: BTreeSet::new(),
            isolated_plugin_slots: BTreeSet::new(),
        }
    }

    pub fn all_domains() -> Self {
        Self {
            bits: ParameterDomain::full_mask(),
            isolated_send_slots: BTreeSet::new(),
            isolated_plugin_slots: BTreeSet::new(),
        }
    }

    pub fn from_bits(raw_bits: u8) -> Self {
        Self {
            bits: raw_bits & ParameterDomain::full_mask(),
            isolated_send_slots: BTreeSet::new(),
            isolated_plugin_slots: BTreeSet::new(),
        }
    }

    pub fn bits(&self) -> u8 {
        self.bits
    }

    pub fn set_domain(&mut self, domain: ParameterDomain, isolated: bool) {
        if isolated {
            self.bits |= domain.bit();
        } else {
            self.bits &= !domain.bit();
        }
    }

    pub fn is_domain_isolated(&self, domain: ParameterDomain) -> bool {
        (self.bits & domain.bit()) != 0
    }

    pub fn isolate_send_slot(&mut self, slot: u8, max_slot: u8) -> Result<(), FilterSpecError> {
        validate_slot(ParameterDomain::Send, slot, max_slot)?;
        self.isolated_send_slots.insert(slot);
        Ok(())
    }

    pub fn release_send_slot(&mut self, slot: u8) {
        self.isolated_send_slots.remove(&slot);
    }

    pub fn isolate_plugin_slot(&mut self, slot: u8, max_slot: u8) -> Result<(), FilterSpecError> {
        validate_slot(ParameterDomain::Plugin, slot, max_slot)?;
        self.isolated_plugin_slots.insert(slot);
        Ok(())
    }

    pub fn release_plugin_slot(&mut self, slot: u8) {
        self.isolated_plugin_slots.remove(&slot);
    }

    pub fn isolated_send_slots(&self) -> &BTreeSet<u8> {
        &self.isolated_send_slots
    }

    pub fn isolated_plugin_slots(&self) -> &BTreeSet<u8> {
        &self.isolated_plugin_slots
    }

    pub fn is_target_isolated(&self, domain: ParameterDomain, slot: Option<u8>) -> bool {
        if self.is_domain_isolated(domain) {
            return true;
        }
        match (domain, slot) {
            (ParameterDomain::Send, Some(index)) => self.isolated_send_slots.contains(&index),
            (ParameterDomain::Plugin, Some(index)) => self.isolated_plugin_slots.contains(&index),
            _ => false,
        }
    }

    pub fn union(&self, other: &Self) -> Self {
        let mut send_slots = self.isolated_send_slots.clone();
        for slot in &other.isolated_send_slots {
            send_slots.insert(*slot);
        }
        let mut plugin_slots = self.isolated_plugin_slots.clone();
        for slot in &other.isolated_plugin_slots {
            plugin_slots.insert(*slot);
        }
        Self {
            bits: (self.bits | other.bits) & ParameterDomain::full_mask(),
            isolated_send_slots: send_slots,
            isolated_plugin_slots: plugin_slots,
        }
    }

    pub fn intersect(&self, other: &Self) -> Self {
        let send_slots: BTreeSet<u8> = self
            .isolated_send_slots
            .intersection(&other.isolated_send_slots)
            .copied()
            .collect();
        let plugin_slots: BTreeSet<u8> = self
            .isolated_plugin_slots
            .intersection(&other.isolated_plugin_slots)
            .copied()
            .collect();
        Self {
            bits: (self.bits & other.bits) & ParameterDomain::full_mask(),
            isolated_send_slots: send_slots,
            isolated_plugin_slots: plugin_slots,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DomainRuleSet {
    channel_lock: IsolationRule,
    domains: BTreeMap<ParameterDomain, IsolationRule>,
    send_slots: BTreeMap<u8, IsolationRule>,
    plugin_slots: BTreeMap<u8, IsolationRule>,
    note: String,
}

impl DomainRuleSet {
    pub fn new() -> Self {
        Self {
            channel_lock: IsolationRule::Inherit,
            domains: BTreeMap::new(),
            send_slots: BTreeMap::new(),
            plugin_slots: BTreeMap::new(),
            note: String::new(),
        }
    }

    pub fn with_channel_lock(mut self, rule: IsolationRule) -> Self {
        self.channel_lock = rule;
        self
    }

    pub fn set_channel_lock(&mut self, rule: IsolationRule) {
        self.channel_lock = rule;
    }

    pub fn channel_lock(&self) -> IsolationRule {
        self.channel_lock
    }

    pub fn set_domain_rule(&mut self, domain: ParameterDomain, rule: IsolationRule) {
        if rule == IsolationRule::Inherit {
            self.domains.remove(&domain);
        } else {
            self.domains.insert(domain, rule);
        }
    }

    pub fn domain_rule(&self, domain: ParameterDomain) -> IsolationRule {
        match self.domains.get(&domain) {
            Some(rule) => *rule,
            None => IsolationRule::Inherit,
        }
    }

    pub fn domains(&self) -> &BTreeMap<ParameterDomain, IsolationRule> {
        &self.domains
    }

    pub fn set_send_slot_rule(
        &mut self,
        slot: u8,
        rule: IsolationRule,
        max_slot: u8,
    ) -> Result<(), FilterSpecError> {
        validate_slot(ParameterDomain::Send, slot, max_slot)?;
        if rule == IsolationRule::Inherit {
            self.send_slots.remove(&slot);
        } else {
            self.send_slots.insert(slot, rule);
        }
        Ok(())
    }

    pub fn send_slot_rule(&self, slot: u8) -> IsolationRule {
        match self.send_slots.get(&slot) {
            Some(rule) => *rule,
            None => IsolationRule::Inherit,
        }
    }

    pub fn set_plugin_slot_rule(
        &mut self,
        slot: u8,
        rule: IsolationRule,
        max_slot: u8,
    ) -> Result<(), FilterSpecError> {
        validate_slot(ParameterDomain::Plugin, slot, max_slot)?;
        if rule == IsolationRule::Inherit {
            self.plugin_slots.remove(&slot);
        } else {
            self.plugin_slots.insert(slot, rule);
        }
        Ok(())
    }

    pub fn plugin_slot_rule(&self, slot: u8) -> IsolationRule {
        match self.plugin_slots.get(&slot) {
            Some(rule) => *rule,
            None => IsolationRule::Inherit,
        }
    }

    pub fn send_slots(&self) -> &BTreeMap<u8, IsolationRule> {
        &self.send_slots
    }

    pub fn plugin_slots(&self) -> &BTreeMap<u8, IsolationRule> {
        &self.plugin_slots
    }

    pub fn set_note(&mut self, note: impl Into<String>) {
        self.note = note.into();
    }

    pub fn note(&self) -> &str {
        &self.note
    }

    pub fn apply_safe_mask(&mut self, mask: &RecallSafeMask) {
        for domain in ParameterDomain::all() {
            if mask.is_domain_isolated(domain) {
                self.domains.insert(domain, IsolationRule::Safe);
            }
        }
        for slot in mask.isolated_send_slots() {
            self.send_slots.insert(*slot, IsolationRule::Safe);
        }
        for slot in mask.isolated_plugin_slots() {
            self.plugin_slots.insert(*slot, IsolationRule::Safe);
        }
    }

    pub fn is_empty(&self) -> bool {
        self.channel_lock == IsolationRule::Inherit
            && self.domains.is_empty()
            && self.send_slots.is_empty()
            && self.plugin_slots.is_empty()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SnapshotFilterOverride {
    global_domains: BTreeMap<ParameterDomain, IsolationRule>,
    channel_overrides: BTreeMap<String, DomainRuleSet>,
}

impl SnapshotFilterOverride {
    pub fn new() -> Self {
        Self {
            global_domains: BTreeMap::new(),
            channel_overrides: BTreeMap::new(),
        }
    }

    pub fn set_global_domain(&mut self, domain: ParameterDomain, rule: IsolationRule) {
        if rule == IsolationRule::Inherit {
            self.global_domains.remove(&domain);
        } else {
            self.global_domains.insert(domain, rule);
        }
    }

    pub fn global_domain(&self, domain: ParameterDomain) -> IsolationRule {
        match self.global_domains.get(&domain) {
            Some(rule) => *rule,
            None => IsolationRule::Inherit,
        }
    }

    pub fn set_channel_override(
        &mut self,
        channel_id: &str,
        rules: DomainRuleSet,
    ) -> Result<(), FilterSpecError> {
        validate_channel_id(channel_id)?;
        if rules.is_empty() {
            self.channel_overrides.remove(channel_id);
        } else {
            self.channel_overrides.insert(channel_id.to_owned(), rules);
        }
        Ok(())
    }

    pub fn channel_override(&self, channel_id: &str) -> Option<&DomainRuleSet> {
        self.channel_overrides.get(channel_id)
    }

    pub fn channel_overrides(&self) -> &BTreeMap<String, DomainRuleSet> {
        &self.channel_overrides
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MatrixConfig {
    pub max_send_slots: u8,
    pub max_plugin_slots: u8,
    pub max_rules_per_layer: usize,
    pub merge_policy: MergePolicy,
    pub default_master_safe: bool,
}

impl Default for MatrixConfig {
    fn default() -> Self {
        Self {
            max_send_slots: 16,
            max_plugin_slots: 32,
            max_rules_per_layer: 1024,
            merge_policy: MergePolicy::LocalOverridesGlobal,
            default_master_safe: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FilterMatrix {
    config: MatrixConfig,
    global_domains: BTreeMap<ParameterDomain, IsolationRule>,
    kind_rules: BTreeMap<ChannelKind, DomainRuleSet>,
    group_rules: BTreeMap<String, DomainRuleSet>,
    channel_overrides: BTreeMap<String, DomainRuleSet>,
    snapshot_overrides: BTreeMap<String, SnapshotFilterOverride>,
}

impl FilterMatrix {
    pub fn new(config: MatrixConfig) -> Self {
        let mut matrix = Self {
            config,
            global_domains: BTreeMap::new(),
            kind_rules: BTreeMap::new(),
            group_rules: BTreeMap::new(),
            channel_overrides: BTreeMap::new(),
            snapshot_overrides: BTreeMap::new(),
        };
        if matrix.config.default_master_safe {
            let mut master_rules = DomainRuleSet::new().with_channel_lock(IsolationRule::Safe);
            master_rules.set_note("默认保护主输出总线");
            matrix.kind_rules.insert(ChannelKind::Master, master_rules);
        }
        matrix
    }

    pub fn config(&self) -> &MatrixConfig {
        &self.config
    }

    pub fn set_merge_policy(&mut self, policy: MergePolicy) {
        self.config.merge_policy = policy;
    }

    pub fn set_global_domain(&mut self, domain: ParameterDomain, rule: IsolationRule) {
        if rule == IsolationRule::Inherit {
            self.global_domains.remove(&domain);
        } else {
            self.global_domains.insert(domain, rule);
        }
    }

    pub fn apply_global_safe_mask(&mut self, mask: &RecallSafeMask) {
        for domain in ParameterDomain::all() {
            let rule = if mask.is_domain_isolated(domain) {
                IsolationRule::Safe
            } else {
                IsolationRule::Recallable
            };
            self.global_domains.insert(domain, rule);
        }
    }

    pub fn set_kind_rules(
        &mut self,
        kind: ChannelKind,
        rules: DomainRuleSet,
    ) -> Result<(), FilterSpecError> {
        if rules.is_empty() {
            self.kind_rules.remove(&kind);
            return Ok(());
        }
        if !self.kind_rules.contains_key(&kind)
            && self.kind_rules.len() >= self.config.max_rules_per_layer
        {
            return Err(FilterSpecError::MaxRulesExceeded {
                limit: self.config.max_rules_per_layer,
            });
        }
        self.kind_rules.insert(kind, rules);
        Ok(())
    }

    pub fn set_group_rules(
        &mut self,
        tag: &str,
        rules: DomainRuleSet,
    ) -> Result<(), FilterSpecError> {
        validate_group_tag(tag)?;
        if rules.is_empty() {
            self.group_rules.remove(tag);
            return Ok(());
        }
        if !self.group_rules.contains_key(tag)
            && self.group_rules.len() >= self.config.max_rules_per_layer
        {
            return Err(FilterSpecError::MaxRulesExceeded {
                limit: self.config.max_rules_per_layer,
            });
        }
        self.group_rules.insert(tag.to_owned(), rules);
        Ok(())
    }

    pub fn set_channel_override(
        &mut self,
        channel_id: &str,
        rules: DomainRuleSet,
    ) -> Result<(), FilterSpecError> {
        validate_channel_id(channel_id)?;
        if rules.is_empty() {
            self.channel_overrides.remove(channel_id);
            return Ok(());
        }
        if !self.channel_overrides.contains_key(channel_id)
            && self.channel_overrides.len() >= self.config.max_rules_per_layer
        {
            return Err(FilterSpecError::MaxRulesExceeded {
                limit: self.config.max_rules_per_layer,
            });
        }
        self.channel_overrides.insert(channel_id.to_owned(), rules);
        Ok(())
    }

    pub fn set_snapshot_override(
        &mut self,
        snapshot_id: &str,
        override_set: SnapshotFilterOverride,
    ) -> Result<(), FilterSpecError> {
        validate_snapshot_id(snapshot_id)?;
        if !self.snapshot_overrides.contains_key(snapshot_id)
            && self.snapshot_overrides.len() >= self.config.max_rules_per_layer
        {
            return Err(FilterSpecError::MaxRulesExceeded {
                limit: self.config.max_rules_per_layer,
            });
        }
        self.snapshot_overrides
            .insert(snapshot_id.to_owned(), override_set);
        Ok(())
    }

    pub fn channel_overrides(&self) -> &BTreeMap<String, DomainRuleSet> {
        &self.channel_overrides
    }

    pub fn group_rules(&self) -> &BTreeMap<String, DomainRuleSet> {
        &self.group_rules
    }

    pub fn kind_rules(&self) -> &BTreeMap<ChannelKind, DomainRuleSet> {
        &self.kind_rules
    }

    pub fn global_domains(&self) -> &BTreeMap<ParameterDomain, IsolationRule> {
        &self.global_domains
    }

    pub fn resolve(
        &self,
        channel: &ChannelDescriptor,
        snapshot_id: Option<&str>,
        domain: ParameterDomain,
        slot: Option<u8>,
    ) -> EffectiveDecision {
        let mut decision = EffectiveDecision {
            blocked: false,
            rule: IsolationRule::Recallable,
            source: ResolutionSource::SystemDefault,
            conflict_detected: false,
            origin_tag: None,
        };

        if let Some(rule) = self.global_domains.get(&domain) {
            apply_rule_layer(
                &mut decision,
                *rule,
                ResolutionSource::GlobalDomain,
                None,
                self.config.merge_policy,
            );
        }

        if let Some(kind_set) = self.kind_rules.get(&channel.kind) {
            apply_domain_rule_set(
                &mut decision,
                kind_set,
                domain,
                slot,
                ResolutionSource::ChannelKindRule,
                ResolutionSource::ChannelKindRule,
                ResolutionSource::ChannelKindRule,
                Some(channel.kind.label_zh()),
                self.config.merge_policy,
            );
        }

        for tag in &channel.group_tags {
            if let Some(group_set) = self.group_rules.get(tag) {
                apply_domain_rule_set(
                    &mut decision,
                    group_set,
                    domain,
                    slot,
                    ResolutionSource::GroupTagRule,
                    ResolutionSource::GroupTagRule,
                    ResolutionSource::GroupTagRule,
                    Some(tag.as_str()),
                    self.config.merge_policy,
                );
            }
        }

        if let Some(ch_set) = self.channel_overrides.get(&channel.channel_id) {
            apply_domain_rule_set(
                &mut decision,
                ch_set,
                domain,
                slot,
                ResolutionSource::ChannelLock,
                ResolutionSource::ChannelDomain,
                ResolutionSource::ChannelSlot,
                Some(channel.channel_id.as_str()),
                self.config.merge_policy,
            );
        }

        if let Some(snap_id) = snapshot_id
            && let Some(snap_ov) = self.snapshot_overrides.get(snap_id)
        {
            let global_rule = snap_ov.global_domain(domain);
            if global_rule.is_explicit() {
                apply_rule_layer(
                    &mut decision,
                    global_rule,
                    ResolutionSource::SnapshotGlobalDomain,
                    Some(snap_id),
                    self.config.merge_policy,
                );
            }
            if let Some(ch_set) = snap_ov.channel_override(&channel.channel_id) {
                apply_domain_rule_set(
                    &mut decision,
                    ch_set,
                    domain,
                    slot,
                    ResolutionSource::SnapshotChannelLock,
                    ResolutionSource::SnapshotChannelDomain,
                    ResolutionSource::SnapshotChannelSlot,
                    Some(snap_id),
                    self.config.merge_policy,
                );
            }
        }

        decision
    }

    pub fn effective_mask(
        &self,
        channel: &ChannelDescriptor,
        snapshot_id: Option<&str>,
    ) -> RecallSafeMask {
        let mut mask = RecallSafeMask::empty();
        for domain in ParameterDomain::all() {
            let decision = self.resolve(channel, snapshot_id, domain, None);
            mask.set_domain(domain, decision.blocked);
        }
        for slot in 0..self.config.max_send_slots {
            let decision = self.resolve(channel, snapshot_id, ParameterDomain::Send, Some(slot));
            if decision.blocked && !mask.is_domain_isolated(ParameterDomain::Send) {
                mask.isolated_send_slots.insert(slot);
            }
        }
        for slot in 0..self.config.max_plugin_slots {
            let decision = self.resolve(channel, snapshot_id, ParameterDomain::Plugin, Some(slot));
            if decision.blocked && !mask.is_domain_isolated(ParameterDomain::Plugin) {
                mask.isolated_plugin_slots.insert(slot);
            }
        }
        mask
    }
}

#[allow(clippy::too_many_arguments)]
fn apply_domain_rule_set(
    decision: &mut EffectiveDecision,
    rules: &DomainRuleSet,
    domain: ParameterDomain,
    slot: Option<u8>,
    lock_source: ResolutionSource,
    domain_source: ResolutionSource,
    slot_source: ResolutionSource,
    origin_tag: Option<&str>,
    policy: MergePolicy,
) {
    if rules.channel_lock().is_explicit() {
        apply_rule_layer(
            decision,
            rules.channel_lock(),
            lock_source,
            origin_tag,
            policy,
        );
    }
    let dom_rule = rules.domain_rule(domain);
    if dom_rule.is_explicit() {
        apply_rule_layer(decision, dom_rule, domain_source, origin_tag, policy);
    }
    if let Some(index) = slot {
        let slot_rule = match domain {
            ParameterDomain::Send => rules.send_slot_rule(index),
            ParameterDomain::Plugin => rules.plugin_slot_rule(index),
            _ => IsolationRule::Inherit,
        };
        if slot_rule.is_explicit() {
            apply_rule_layer(decision, slot_rule, slot_source, origin_tag, policy);
        }
    }
}

fn apply_rule_layer(
    decision: &mut EffectiveDecision,
    incoming: IsolationRule,
    source: ResolutionSource,
    origin_tag: Option<&str>,
    policy: MergePolicy,
) {
    if !incoming.is_explicit() {
        return;
    }
    if decision.source != ResolutionSource::SystemDefault && decision.rule != incoming {
        decision.conflict_detected = true;
    }
    match policy {
        MergePolicy::LocalOverridesGlobal => {
            decision.rule = incoming;
            decision.blocked = incoming.is_safe();
            decision.source = source;
            decision.origin_tag = origin_tag.map(str::to_owned);
        }
        MergePolicy::SafeAlwaysWins => {
            if incoming.is_safe() || !decision.blocked {
                decision.rule = incoming;
                decision.blocked = incoming.is_safe();
                decision.source = source;
                decision.origin_tag = origin_tag.map(str::to_owned);
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChannelDescriptor {
    pub channel_id: String,
    pub name: String,
    pub kind: ChannelKind,
    pub group_tags: BTreeSet<String>,
}

impl ChannelDescriptor {
    pub fn new(
        channel_id: impl Into<String>,
        name: impl Into<String>,
        kind: ChannelKind,
    ) -> Result<Self, FilterSpecError> {
        let id = channel_id.into();
        validate_channel_id(&id)?;
        Ok(Self {
            channel_id: id,
            name: name.into(),
            kind,
            group_tags: BTreeSet::new(),
        })
    }

    pub fn add_group_tag(&mut self, tag: impl Into<String>) -> Result<(), FilterSpecError> {
        let tag_str = tag.into();
        validate_group_tag(&tag_str)?;
        self.group_tags.insert(tag_str);
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ParameterAddress {
    pub channel_id: String,
    pub domain: ParameterDomain,
    pub slot_index: Option<u8>,
    pub param_name: String,
}

impl ParameterAddress {
    pub fn new(
        channel_id: impl Into<String>,
        domain: ParameterDomain,
        slot_index: Option<u8>,
        param_name: impl Into<String>,
    ) -> Result<Self, FilterSpecError> {
        let cid = channel_id.into();
        let pname = param_name.into();
        validate_channel_id(&cid)?;
        if pname.trim().is_empty() {
            return Err(FilterSpecError::EmptyParameterName);
        }
        Ok(Self {
            channel_id: cid,
            domain,
            slot_index,
            param_name: pname,
        })
    }

    pub fn display_key(&self) -> String {
        match self.slot_index {
            Some(slot) => format!(
                "{}::{}.slot{}.{}",
                self.channel_id,
                self.domain.code(),
                slot,
                self.param_name
            ),
            None => format!(
                "{}::{}.{}",
                self.channel_id,
                self.domain.code(),
                self.param_name
            ),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum ParameterValue {
    Float(f64),
    Bool(bool),
    Int(i64),
    Text(String),
}

impl ParameterValue {
    pub fn validate(&self, field: &str) -> Result<(), FilterSpecError> {
        if let Self::Float(v) = self
            && !v.is_finite()
        {
            return Err(FilterSpecError::InvalidFloatValue {
                field: field.to_owned(),
            });
        }
        Ok(())
    }

    pub fn type_name(&self) -> &'static str {
        match self {
            Self::Float(_) => "float",
            Self::Bool(_) => "bool",
            Self::Int(_) => "int",
            Self::Text(_) => "text",
        }
    }

    pub fn same_kind(&self, other: &Self) -> bool {
        matches!(
            (self, other),
            (Self::Float(_), Self::Float(_))
                | (Self::Bool(_), Self::Bool(_))
                | (Self::Int(_), Self::Int(_))
                | (Self::Text(_), Self::Text(_))
        )
    }

    pub fn approx_eq(&self, other: &Self, epsilon: f64) -> bool {
        match (self, other) {
            (Self::Float(a), Self::Float(b)) => (a - b).abs() <= epsilon,
            (Self::Bool(a), Self::Bool(b)) => a == b,
            (Self::Int(a), Self::Int(b)) => a == b,
            (Self::Text(a), Self::Text(b)) => a == b,
            _ => false,
        }
    }

    pub fn numeric_delta(&self, other: &Self) -> Option<f64> {
        match (self, other) {
            (Self::Float(cur), Self::Float(tgt)) => Some(tgt - cur),
            (Self::Int(cur), Self::Int(tgt)) => Some((*tgt as f64) - (*cur as f64)),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MixerSnapshot {
    snapshot_id: String,
    label: String,
    channels: BTreeMap<String, ChannelDescriptor>,
    values: BTreeMap<ParameterAddress, ParameterValue>,
}

impl MixerSnapshot {
    pub fn new(
        snapshot_id: impl Into<String>,
        label: impl Into<String>,
    ) -> Result<Self, FilterSpecError> {
        let id = snapshot_id.into();
        validate_snapshot_id(&id)?;
        Ok(Self {
            snapshot_id: id,
            label: label.into(),
            channels: BTreeMap::new(),
            values: BTreeMap::new(),
        })
    }

    pub fn snapshot_id(&self) -> &str {
        &self.snapshot_id
    }

    pub fn label(&self) -> &str {
        &self.label
    }

    pub fn channels(&self) -> &BTreeMap<String, ChannelDescriptor> {
        &self.channels
    }

    pub fn values(&self) -> &BTreeMap<ParameterAddress, ParameterValue> {
        &self.values
    }

    pub fn register_channel(&mut self, channel: ChannelDescriptor) -> Result<(), FilterSpecError> {
        if self.channels.contains_key(&channel.channel_id) {
            return Err(FilterSpecError::DuplicateChannel {
                channel_id: channel.channel_id,
            });
        }
        self.channels.insert(channel.channel_id.clone(), channel);
        Ok(())
    }

    pub fn set_parameter(
        &mut self,
        address: ParameterAddress,
        value: ParameterValue,
        config: &MatrixConfig,
    ) -> Result<(), FilterSpecError> {
        if !self.channels.contains_key(&address.channel_id) {
            return Err(FilterSpecError::ChannelNotFound {
                channel_id: address.channel_id,
            });
        }
        if let Some(slot) = address.slot_index {
            match address.domain {
                ParameterDomain::Send => {
                    validate_slot(ParameterDomain::Send, slot, config.max_send_slots)?;
                }
                ParameterDomain::Plugin => {
                    validate_slot(ParameterDomain::Plugin, slot, config.max_plugin_slots)?;
                }
                _ => {
                    return Err(FilterSpecError::InvalidSlotIndex {
                        domain: address.domain,
                        slot,
                        max_slot: 0,
                    });
                }
            }
        }
        value.validate(&address.display_key())?;
        self.values.insert(address, value);
        Ok(())
    }

    pub fn get_parameter(&self, address: &ParameterAddress) -> Option<&ParameterValue> {
        self.values.get(address)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ScopeSelector {
    pub channel_ids: BTreeSet<String>,
    pub channel_kinds: BTreeSet<ChannelKind>,
    pub group_tags: BTreeSet<String>,
    pub domains: BTreeSet<ParameterDomain>,
}

impl ScopeSelector {
    pub fn all() -> Self {
        Self::default()
    }

    pub fn matches_channel(&self, channel: &ChannelDescriptor) -> bool {
        if !self.channel_ids.is_empty() && !self.channel_ids.contains(&channel.channel_id) {
            return false;
        }
        if !self.channel_kinds.is_empty() && !self.channel_kinds.contains(&channel.kind) {
            return false;
        }
        if !self.group_tags.is_empty() && self.group_tags.is_disjoint(&channel.group_tags) {
            return false;
        }
        true
    }

    pub fn matches_domain(&self, domain: ParameterDomain) -> bool {
        self.domains.is_empty() || self.domains.contains(&domain)
    }

    pub fn is_unrestricted(&self) -> bool {
        self.channel_ids.is_empty()
            && self.channel_kinds.is_empty()
            && self.group_tags.is_empty()
            && self.domains.is_empty()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DiffAction {
    Apply,
    BlockedBySafe,
    Unchanged,
    OutOfScope,
    MissingInCurrent,
    ExtraInCurrent,
}

impl DiffAction {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Apply => "待应用",
            Self::BlockedBySafe => "安全隔离跳过",
            Self::Unchanged => "无变化",
            Self::OutOfScope => "超出作用域",
            Self::MissingInCurrent => "当前缺失",
            Self::ExtraInCurrent => "仅当前存在",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParameterDiffEntry {
    pub address: ParameterAddress,
    pub current_value: Option<ParameterValue>,
    pub target_value: Option<ParameterValue>,
    pub delta: Option<f64>,
    pub action: DiffAction,
    pub decision: EffectiveDecision,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DomainDiffSummary {
    pub total: usize,
    pub apply_count: usize,
    pub blocked_count: usize,
    pub unchanged_count: usize,
    pub out_of_scope_count: usize,
    pub missing_count: usize,
    pub extra_count: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DryRunPreview {
    pub snapshot_id: String,
    pub total_inspected: usize,
    pub will_apply_count: usize,
    pub blocked_count: usize,
    pub unchanged_count: usize,
    pub out_of_scope_count: usize,
    pub missing_count: usize,
    pub extra_count: usize,
    pub entries: Vec<ParameterDiffEntry>,
    pub affected_channels: BTreeSet<String>,
    pub blocked_channels: BTreeSet<String>,
    pub by_domain: BTreeMap<ParameterDomain, DomainDiffSummary>,
    pub fingerprint: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PreviewOptions {
    pub epsilon: f64,
    pub include_extra_current: bool,
    pub scope: ScopeSelector,
    pub large_delta_threshold: f64,
}

impl Default for PreviewOptions {
    fn default() -> Self {
        Self {
            epsilon: 1e-6,
            include_extra_current: true,
            scope: ScopeSelector::all(),
            large_delta_threshold: 12.0,
        }
    }
}

impl PreviewOptions {
    pub fn validate(&self) -> Result<(), FilterSpecError> {
        if !self.epsilon.is_finite() || self.epsilon < 0.0 {
            return Err(FilterSpecError::InvalidEpsilon {
                value_bits: self.epsilon.to_bits(),
            });
        }
        if !self.large_delta_threshold.is_finite() || self.large_delta_threshold < 0.0 {
            return Err(FilterSpecError::InvalidThreshold {
                field: "large_delta_threshold".to_owned(),
            });
        }
        Ok(())
    }
}

pub fn preview_recall_diff(
    matrix: &FilterMatrix,
    current: &MixerSnapshot,
    target: &MixerSnapshot,
    options: &PreviewOptions,
) -> Result<DryRunPreview, FilterSpecError> {
    options.validate()?;
    let mut entries = Vec::new();
    let mut by_domain: BTreeMap<ParameterDomain, DomainDiffSummary> = BTreeMap::new();
    let mut affected_channels = BTreeSet::new();
    let mut blocked_channels = BTreeSet::new();

    let mut will_apply_count = 0usize;
    let mut blocked_count = 0usize;
    let mut unchanged_count = 0usize;
    let mut out_of_scope_count = 0usize;
    let mut missing_count = 0usize;
    let mut extra_count = 0usize;

    let mut all_addresses: BTreeSet<ParameterAddress> = target.values().keys().cloned().collect();
    if options.include_extra_current {
        for addr in current.values().keys() {
            all_addresses.insert(addr.clone());
        }
    }

    for addr in all_addresses {
        let cur_val = current.get_parameter(&addr);
        let tgt_val = target.get_parameter(&addr);
        let channel = match target.channels().get(&addr.channel_id) {
            Some(ch) => ch,
            None => match current.channels().get(&addr.channel_id) {
                Some(ch) => ch,
                None => {
                    return Err(FilterSpecError::ChannelNotFound {
                        channel_id: addr.channel_id,
                    });
                }
            },
        };

        let decision = matrix.resolve(
            channel,
            Some(target.snapshot_id()),
            addr.domain,
            addr.slot_index,
        );
        let in_scope =
            options.scope.matches_channel(channel) && options.scope.matches_domain(addr.domain);

        let (action, delta) = match (cur_val, tgt_val) {
            (Some(c), Some(t)) => {
                if !c.same_kind(t) {
                    return Err(FilterSpecError::ValueTypeMismatch {
                        address: addr.display_key(),
                        expected: c.type_name().to_owned(),
                        actual: t.type_name().to_owned(),
                    });
                }
                let d = c.numeric_delta(t);
                if !in_scope {
                    (DiffAction::OutOfScope, d)
                } else if c.approx_eq(t, options.epsilon) {
                    (DiffAction::Unchanged, d)
                } else if decision.blocked {
                    (DiffAction::BlockedBySafe, d)
                } else {
                    (DiffAction::Apply, d)
                }
            }
            (None, Some(_)) => {
                if !in_scope {
                    (DiffAction::OutOfScope, None)
                } else if decision.blocked {
                    (DiffAction::BlockedBySafe, None)
                } else {
                    (DiffAction::MissingInCurrent, None)
                }
            }
            (Some(_), None) => {
                if !in_scope {
                    (DiffAction::OutOfScope, None)
                } else {
                    (DiffAction::ExtraInCurrent, None)
                }
            }
            (None, None) => continue,
        };

        let summary = by_domain.entry(addr.domain).or_default();
        summary.total += 1;
        match action {
            DiffAction::Apply => {
                will_apply_count += 1;
                summary.apply_count += 1;
                affected_channels.insert(addr.channel_id.clone());
            }
            DiffAction::BlockedBySafe => {
                blocked_count += 1;
                summary.blocked_count += 1;
                blocked_channels.insert(addr.channel_id.clone());
            }
            DiffAction::Unchanged => {
                unchanged_count += 1;
                summary.unchanged_count += 1;
            }
            DiffAction::OutOfScope => {
                out_of_scope_count += 1;
                summary.out_of_scope_count += 1;
            }
            DiffAction::MissingInCurrent => {
                missing_count += 1;
                summary.missing_count += 1;
            }
            DiffAction::ExtraInCurrent => {
                extra_count += 1;
                summary.extra_count += 1;
            }
        }

        entries.push(ParameterDiffEntry {
            address: addr,
            current_value: cur_val.cloned(),
            target_value: tgt_val.cloned(),
            delta,
            action,
            decision,
        });
    }

    let fingerprint = compute_preview_fingerprint(target.snapshot_id(), &entries);
    let total_inspected = entries.len();

    Ok(DryRunPreview {
        snapshot_id: target.snapshot_id().to_owned(),
        total_inspected,
        will_apply_count,
        blocked_count,
        unchanged_count,
        out_of_scope_count,
        missing_count,
        extra_count,
        entries,
        affected_channels,
        blocked_channels,
        by_domain,
        fingerprint,
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApplyResult {
    pub snapshot_id: String,
    pub applied_count: usize,
    pub skipped_safe_count: usize,
    pub skipped_out_of_scope_count: usize,
    pub unchanged_count: usize,
    pub applied_addresses: Vec<String>,
    pub preview_fingerprint: u64,
}

pub fn apply_recall_with_filter(
    matrix: &FilterMatrix,
    current: &mut MixerSnapshot,
    target: &MixerSnapshot,
    options: &PreviewOptions,
) -> Result<ApplyResult, FilterSpecError> {
    let preview = preview_recall_diff(matrix, current, target, options)?;
    let mut applied_addresses = Vec::new();
    let mut applied_count = 0usize;

    for entry in &preview.entries {
        if entry.action == DiffAction::Apply
            && let Some(new_val) = &entry.target_value
        {
            current.set_parameter(entry.address.clone(), new_val.clone(), matrix.config())?;
            applied_addresses.push(entry.address.display_key());
            applied_count += 1;
        }
    }

    Ok(ApplyResult {
        snapshot_id: preview.snapshot_id,
        applied_count,
        skipped_safe_count: preview.blocked_count,
        skipped_out_of_scope_count: preview.out_of_scope_count,
        unchanged_count: preview.unchanged_count,
        applied_addresses,
        preview_fingerprint: preview.fingerprint,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AuditSeverity {
    Info,
    Warning,
    Critical,
}

impl AuditSeverity {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Info => "提示",
            Self::Warning => "警告",
            Self::Critical => "严重",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AuditCode {
    MasterUnprotected,
    UnreferencedChannelRule,
    UnreferencedGroupRule,
    SafeConflictDetected,
    FullyIsolatedChannel,
    EmptyEffectiveScope,
    LargeParameterDelta,
    PartialSlotIsolation,
}

impl AuditCode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::MasterUnprotected => "主输出总线未受保护",
            Self::UnreferencedChannelRule => "存在未匹配的通道规则",
            Self::UnreferencedGroupRule => "存在未匹配的编组规则",
            Self::SafeConflictDetected => "存在全局与局部隔离规则冲突",
            Self::FullyIsolatedChannel => "通道所有参数域均被隔离",
            Self::EmptyEffectiveScope => "有效作用通道集合为空",
            Self::LargeParameterDelta => "存在大幅度参数跳变",
            Self::PartialSlotIsolation => "仅部分槽位处于隔离状态",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditFinding {
    pub severity: AuditSeverity,
    pub code: AuditCode,
    pub channel_id: Option<String>,
    pub domain: Option<ParameterDomain>,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChannelAuditSummary {
    pub channel_id: String,
    pub kind: ChannelKind,
    pub in_scope: bool,
    pub isolated_domains: BTreeSet<ParameterDomain>,
    pub recallable_domains: BTreeSet<ParameterDomain>,
    pub isolated_send_slots: BTreeSet<u8>,
    pub isolated_plugin_slots: BTreeSet<u8>,
    pub has_conflict: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScopeAuditReport {
    pub snapshot_id: String,
    pub total_channels: usize,
    pub in_scope_channels: usize,
    pub warning_count: usize,
    pub critical_count: usize,
    pub is_clean: bool,
    pub channel_coverage: BTreeMap<String, ChannelAuditSummary>,
    pub findings: Vec<AuditFinding>,
    pub audit_fingerprint: u64,
}

pub fn audit_recall_scope(
    matrix: &FilterMatrix,
    current: &MixerSnapshot,
    target: &MixerSnapshot,
    options: &PreviewOptions,
) -> Result<ScopeAuditReport, FilterSpecError> {
    let preview = preview_recall_diff(matrix, current, target, options)?;
    let mut findings = Vec::new();
    let mut channel_coverage = BTreeMap::new();
    let mut seen_groups = BTreeSet::new();
    let mut in_scope_channels = 0usize;

    let mut all_channels: BTreeMap<String, &ChannelDescriptor> = BTreeMap::new();
    for (id, ch) in current.channels() {
        all_channels.insert(id.clone(), ch);
    }
    for (id, ch) in target.channels() {
        all_channels.entry(id.clone()).or_insert(ch);
    }

    for (channel_id, ch) in &all_channels {
        for tag in &ch.group_tags {
            seen_groups.insert(tag.clone());
        }
        let in_scope = options.scope.matches_channel(ch);
        if in_scope {
            in_scope_channels += 1;
        }
        let mask = matrix.effective_mask(ch, Some(target.snapshot_id()));
        let mut isolated_domains = BTreeSet::new();
        let mut recallable_domains = BTreeSet::new();
        let mut has_conflict = false;

        for domain in ParameterDomain::all() {
            let decision = matrix.resolve(ch, Some(target.snapshot_id()), domain, None);
            if decision.conflict_detected {
                has_conflict = true;
                findings.push(AuditFinding {
                    severity: AuditSeverity::Info,
                    code: AuditCode::SafeConflictDetected,
                    channel_id: Some(channel_id.clone()),
                    domain: Some(domain),
                    message: format!(
                        "通道 {channel_id} 的 {} 参数域存在规则层级冲突，最终采用{}",
                        domain.label_zh(),
                        decision.source.label_zh()
                    ),
                });
            }
            if decision.blocked {
                isolated_domains.insert(domain);
            } else {
                recallable_domains.insert(domain);
            }
        }

        if ch.kind.is_master() && in_scope && !recallable_domains.is_empty() {
            findings.push(AuditFinding {
                severity: AuditSeverity::Critical,
                code: AuditCode::MasterUnprotected,
                channel_id: Some(channel_id.clone()),
                domain: None,
                message: format!(
                    "主输出总线 {channel_id} 存在未隔离参数域，可能影响整体响度与电平安全"
                ),
            });
        }

        if in_scope && recallable_domains.is_empty() {
            findings.push(AuditFinding {
                severity: AuditSeverity::Warning,
                code: AuditCode::FullyIsolatedChannel,
                channel_id: Some(channel_id.clone()),
                domain: None,
                message: format!(
                    "通道 {channel_id} 的所有参数域均处于安全隔离状态，将不会发生召回"
                ),
            });
        }

        if !mask.isolated_send_slots().is_empty() && !mask.is_domain_isolated(ParameterDomain::Send)
        {
            findings.push(AuditFinding {
                severity: AuditSeverity::Info,
                code: AuditCode::PartialSlotIsolation,
                channel_id: Some(channel_id.clone()),
                domain: Some(ParameterDomain::Send),
                message: format!(
                    "通道 {channel_id} 存在部分发送槽位隔离（共 {} 个槽位）",
                    mask.isolated_send_slots().len()
                ),
            });
        }

        if !mask.isolated_plugin_slots().is_empty()
            && !mask.is_domain_isolated(ParameterDomain::Plugin)
        {
            findings.push(AuditFinding {
                severity: AuditSeverity::Info,
                code: AuditCode::PartialSlotIsolation,
                channel_id: Some(channel_id.clone()),
                domain: Some(ParameterDomain::Plugin),
                message: format!(
                    "通道 {channel_id} 存在部分插件槽位隔离（共 {} 个槽位）",
                    mask.isolated_plugin_slots().len()
                ),
            });
        }

        channel_coverage.insert(
            channel_id.clone(),
            ChannelAuditSummary {
                channel_id: channel_id.clone(),
                kind: ch.kind,
                in_scope,
                isolated_domains,
                recallable_domains,
                isolated_send_slots: mask.isolated_send_slots().clone(),
                isolated_plugin_slots: mask.isolated_plugin_slots().clone(),
                has_conflict,
            },
        );
    }

    if in_scope_channels == 0 {
        findings.push(AuditFinding {
            severity: AuditSeverity::Warning,
            code: AuditCode::EmptyEffectiveScope,
            channel_id: None,
            domain: None,
            message: "当前作用域未匹配任何通道，召回操作不会生效".to_owned(),
        });
    }

    for channel_id in matrix.channel_overrides().keys() {
        if !all_channels.contains_key(channel_id) {
            findings.push(AuditFinding {
                severity: AuditSeverity::Warning,
                code: AuditCode::UnreferencedChannelRule,
                channel_id: Some(channel_id.clone()),
                domain: None,
                message: format!("过滤矩阵中通道 {channel_id} 的局部规则未匹配当前或目标快照"),
            });
        }
    }

    for tag in matrix.group_rules().keys() {
        if !seen_groups.contains(tag) {
            findings.push(AuditFinding {
                severity: AuditSeverity::Warning,
                code: AuditCode::UnreferencedGroupRule,
                channel_id: None,
                domain: None,
                message: format!("过滤矩阵中编组标签 {tag} 未匹配任何通道"),
            });
        }
    }

    for entry in &preview.entries {
        if entry.action == DiffAction::Apply
            && let Some(delta) = entry.delta
            && delta.abs() >= options.large_delta_threshold
        {
            findings.push(AuditFinding {
                severity: AuditSeverity::Warning,
                code: AuditCode::LargeParameterDelta,
                channel_id: Some(entry.address.channel_id.clone()),
                domain: Some(entry.address.domain),
                message: format!(
                    "参数 {} 预计发生较大幅度变化（差值 {delta:.2}）",
                    entry.address.display_key()
                ),
            });
        }
    }

    let warning_count = findings
        .iter()
        .filter(|f| f.severity == AuditSeverity::Warning)
        .count();
    let critical_count = findings
        .iter()
        .filter(|f| f.severity == AuditSeverity::Critical)
        .count();
    let is_clean = warning_count == 0 && critical_count == 0;
    let audit_fingerprint = compute_audit_fingerprint(target.snapshot_id(), &findings);

    Ok(ScopeAuditReport {
        snapshot_id: target.snapshot_id().to_owned(),
        total_channels: all_channels.len(),
        in_scope_channels,
        warning_count,
        critical_count,
        is_clean,
        channel_coverage,
        findings,
        audit_fingerprint,
    })
}

pub fn apply_if_audit_passes(
    matrix: &FilterMatrix,
    current: &mut MixerSnapshot,
    target: &MixerSnapshot,
    options: &PreviewOptions,
) -> Result<(ApplyResult, ScopeAuditReport), FilterSpecError> {
    let report = audit_recall_scope(matrix, current, target, options)?;
    if report.critical_count > 0 {
        return Err(FilterSpecError::AuditRejected {
            reason: format!("存在 {} 项严重风险告警", report.critical_count),
        });
    }
    let result = apply_recall_with_filter(matrix, current, target, options)?;
    Ok((result, report))
}

fn validate_channel_id(id: &str) -> Result<(), FilterSpecError> {
    if id.is_empty() {
        return Err(FilterSpecError::EmptyChannelId);
    }
    if id.trim() != id || id.chars().any(char::is_control) {
        return Err(FilterSpecError::InvalidChannelId(id.to_owned()));
    }
    Ok(())
}

fn validate_snapshot_id(id: &str) -> Result<(), FilterSpecError> {
    if id.trim().is_empty() || id.chars().any(char::is_control) {
        return Err(FilterSpecError::EmptySnapshotId);
    }
    Ok(())
}

fn validate_group_tag(tag: &str) -> Result<(), FilterSpecError> {
    if tag.trim().is_empty() || tag.chars().any(char::is_control) {
        return Err(FilterSpecError::EmptyGroupTag);
    }
    Ok(())
}

fn validate_slot(domain: ParameterDomain, slot: u8, max_slot: u8) -> Result<(), FilterSpecError> {
    if slot >= max_slot {
        return Err(FilterSpecError::InvalidSlotIndex {
            domain,
            slot,
            max_slot,
        });
    }
    Ok(())
}

fn fnv1a_update(hash: &mut u64, bytes: &[u8]) {
    let prime = 0x0000_0100_0000_01b3u64;
    for byte in bytes {
        *hash ^= u64::from(*byte);
        *hash = hash.wrapping_mul(prime);
    }
}

fn compute_preview_fingerprint(snapshot_id: &str, entries: &[ParameterDiffEntry]) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    fnv1a_update(&mut hash, snapshot_id.as_bytes());
    for entry in entries {
        fnv1a_update(&mut hash, entry.address.display_key().as_bytes());
        fnv1a_update(&mut hash, &[entry.action as u8]);
        fnv1a_update(&mut hash, &[u8::from(entry.decision.blocked)]);
        fnv1a_update(&mut hash, &[entry.decision.source.priority_rank()]);
        if let Some(val) = &entry.target_value {
            match val {
                ParameterValue::Float(v) => fnv1a_update(&mut hash, &v.to_bits().to_le_bytes()),
                ParameterValue::Bool(b) => fnv1a_update(&mut hash, &[u8::from(*b)]),
                ParameterValue::Int(i) => fnv1a_update(&mut hash, &i.to_le_bytes()),
                ParameterValue::Text(s) => fnv1a_update(&mut hash, s.as_bytes()),
            }
        }
    }
    hash
}

fn compute_audit_fingerprint(snapshot_id: &str, findings: &[AuditFinding]) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    fnv1a_update(&mut hash, snapshot_id.as_bytes());
    for finding in findings {
        fnv1a_update(&mut hash, &[finding.severity as u8]);
        fnv1a_update(&mut hash, &[finding.code as u8]);
        if let Some(cid) = &finding.channel_id {
            fnv1a_update(&mut hash, cid.as_bytes());
        }
        if let Some(domain) = finding.domain {
            fnv1a_update(&mut hash, &[domain.bit()]);
        }
        fnv1a_update(&mut hash, finding.message.as_bytes());
    }
    hash
}

#[cfg(test)]
mod tests;
