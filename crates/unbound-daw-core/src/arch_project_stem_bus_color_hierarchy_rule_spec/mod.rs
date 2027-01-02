use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const DEFAULT_MAX_DEPTH: u8 = 12;
const DEFAULT_DEPTH_TINT_STEP_PERCENT: u8 = 6;
const DEFAULT_MIN_CONTRAST_RATIO: f64 = 4.5;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RgbColor {
    pub red: u8,
    pub green: u8,
    pub blue: u8,
}

impl RgbColor {
    pub fn new(red: u8, green: u8, blue: u8) -> Self {
        Self { red, green, blue }
    }

    pub fn parse_hex(input: &str) -> Result<Self, ColorHierarchyError> {
        let trimmed = input.trim();
        let hex = trimmed.strip_prefix('#').unwrap_or(trimmed);
        if hex.len() != 6 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(ColorHierarchyError::InvalidHexColor(trimmed.to_string()));
        }
        let red = u8::from_str_radix(&hex[0..2], 16)
            .map_err(|_| ColorHierarchyError::InvalidHexColor(trimmed.to_string()))?;
        let green = u8::from_str_radix(&hex[2..4], 16)
            .map_err(|_| ColorHierarchyError::InvalidHexColor(trimmed.to_string()))?;
        let blue = u8::from_str_radix(&hex[4..6], 16)
            .map_err(|_| ColorHierarchyError::InvalidHexColor(trimmed.to_string()))?;
        Ok(Self { red, green, blue })
    }

    pub fn to_hex_string(self) -> String {
        format!("#{:02X}{:02X}{:02X}", self.red, self.green, self.blue)
    }

    pub fn relative_luminance(self) -> f64 {
        let r = srgb_channel_to_linear(self.red);
        let g = srgb_channel_to_linear(self.green);
        let b = srgb_channel_to_linear(self.blue);
        0.2126 * r + 0.7152 * g + 0.0722 * b
    }

    pub fn contrast_ratio(self, other: Self) -> f64 {
        let l1 = self.relative_luminance();
        let l2 = other.relative_luminance();
        let (lighter, darker) = if l1 >= l2 { (l1, l2) } else { (l2, l1) };
        (lighter + 0.05) / (darker + 0.05)
    }

    pub fn pick_readable_foreground(self) -> Self {
        let black = Self::new(0, 0, 0);
        let white = Self::new(255, 255, 255);
        if self.contrast_ratio(white) >= self.contrast_ratio(black) {
            white
        } else {
            black
        }
    }

    pub fn blend_with(self, other: Self, ratio: f64) -> Self {
        let clamped = ratio.clamp(0.0, 1.0);
        let inv = 1.0 - clamped;
        let r = (f64::from(self.red) * inv + f64::from(other.red) * clamped).round() as u8;
        let g = (f64::from(self.green) * inv + f64::from(other.green) * clamped).round() as u8;
        let b = (f64::from(self.blue) * inv + f64::from(other.blue) * clamped).round() as u8;
        Self::new(r, g, b)
    }

    pub fn adjust_brightness(self, delta_percent: i16) -> Self {
        let factor = (1.0 + f64::from(delta_percent) / 100.0).max(0.0);
        let r = (f64::from(self.red) * factor).round().clamp(0.0, 255.0) as u8;
        let g = (f64::from(self.green) * factor).round().clamp(0.0, 255.0) as u8;
        let b = (f64::from(self.blue) * factor).round().clamp(0.0, 255.0) as u8;
        Self::new(r, g, b)
    }

    pub fn with_hierarchy_depth_tint(self, depth: u8, step_percent: u8) -> Self {
        if depth == 0 || step_percent == 0 {
            return self;
        }
        let ratio = (f64::from(depth) * f64::from(step_percent) / 100.0).clamp(0.0, 0.45);
        let target = if self.relative_luminance() >= 0.45 {
            Self::new(20, 24, 30)
        } else {
            Self::new(238, 242, 246)
        };
        self.blend_with(target, ratio)
    }
}

fn srgb_channel_to_linear(channel: u8) -> f64 {
    let normalized = f64::from(channel) / 255.0;
    if normalized <= 0.04045 {
        normalized / 12.92
    } else {
        ((normalized + 0.055) / 1.055).powf(2.4)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BusNodeKind {
    MasterBus,
    StemGroupBus,
    SubBus,
    AuxReturnBus,
    FolderTrack,
    Track,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ColorSourceKind {
    ExplicitOverride,
    AutoLabelRule,
    InheritedFromParent,
    InheritedFromCategoryDefault,
    FallbackMasterDefault,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum StemCategory {
    Drums,
    Percussion,
    Bass,
    Guitar,
    Keys,
    Synth,
    Vocals,
    BackingVocals,
    Strings,
    Brass,
    Woodwinds,
    Fx,
    Ambience,
    Dialog,
    Custom,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ColorInheritancePolicy {
    StrictInherit,
    InheritWithDepthTint,
    PreferAutoLabelRule,
    LockExplicitOnly,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BusColorNode {
    pub id: String,
    pub label: String,
    pub parent_id: Option<String>,
    pub kind: BusNodeKind,
    pub category: Option<StemCategory>,
    pub explicit_color: Option<RgbColor>,
    pub policy: ColorInheritancePolicy,
    pub tags: BTreeSet<String>,
    pub locked: bool,
}

impl BusColorNode {
    pub fn new(id: impl Into<String>, label: impl Into<String>, kind: BusNodeKind) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            parent_id: None,
            kind,
            category: None,
            explicit_color: None,
            policy: ColorInheritancePolicy::InheritWithDepthTint,
            tags: BTreeSet::new(),
            locked: false,
        }
    }

    pub fn with_parent(mut self, parent_id: impl Into<String>) -> Self {
        self.parent_id = Some(parent_id.into());
        self
    }

    pub fn with_category(mut self, category: StemCategory) -> Self {
        self.category = Some(category);
        self
    }

    pub fn with_explicit_color(mut self, color: RgbColor) -> Self {
        self.explicit_color = Some(color);
        self
    }

    pub fn with_policy(mut self, policy: ColorInheritancePolicy) -> Self {
        self.policy = policy;
        self
    }

    pub fn with_tag(mut self, tag: impl Into<String>) -> Self {
        self.tags.insert(tag.into());
        self
    }

    pub fn with_locked(mut self, locked: bool) -> Self {
        self.locked = locked;
        self
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LabelMatchMode {
    ExactIgnoreCase,
    ContainsIgnoreCase,
    PrefixIgnoreCase,
    SuffixIgnoreCase,
    ExactTag,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AutoLabelColorRule {
    pub rule_id: String,
    pub priority: u32,
    pub match_mode: LabelMatchMode,
    pub pattern: String,
    pub target_category: Option<StemCategory>,
    pub assigned_color: RgbColor,
    pub enabled: bool,
    pub applies_to_kinds: BTreeSet<BusNodeKind>,
}

impl AutoLabelColorRule {
    pub fn new(
        rule_id: impl Into<String>,
        priority: u32,
        match_mode: LabelMatchMode,
        pattern: impl Into<String>,
        assigned_color: RgbColor,
    ) -> Self {
        Self {
            rule_id: rule_id.into(),
            priority,
            match_mode,
            pattern: pattern.into(),
            target_category: None,
            assigned_color,
            enabled: true,
            applies_to_kinds: BTreeSet::new(),
        }
    }

    pub fn with_category(mut self, category: StemCategory) -> Self {
        self.target_category = Some(category);
        self
    }

    pub fn with_enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    pub fn with_kind(mut self, kind: BusNodeKind) -> Self {
        self.applies_to_kinds.insert(kind);
        self
    }

    pub fn validate(&self) -> Result<(), ColorHierarchyError> {
        if self.rule_id.trim().is_empty() {
            return Err(ColorHierarchyError::InvalidRule {
                rule_id: self.rule_id.clone(),
                reason: "规则编号不能为空".to_string(),
            });
        }
        if self.pattern.trim().is_empty() {
            return Err(ColorHierarchyError::InvalidRule {
                rule_id: self.rule_id.clone(),
                reason: "匹配模式不能为空".to_string(),
            });
        }
        Ok(())
    }

    pub fn matches(&self, node: &BusColorNode) -> bool {
        if !self.enabled {
            return false;
        }
        if !self.applies_to_kinds.is_empty() && !self.applies_to_kinds.contains(&node.kind) {
            return false;
        }
        let pat_trimmed = self.pattern.trim();
        if pat_trimmed.is_empty() {
            return false;
        }
        match self.match_mode {
            LabelMatchMode::ExactIgnoreCase => {
                node.label.trim().to_lowercase() == pat_trimmed.to_lowercase()
            }
            LabelMatchMode::ContainsIgnoreCase => node
                .label
                .to_lowercase()
                .contains(&pat_trimmed.to_lowercase()),
            LabelMatchMode::PrefixIgnoreCase => node
                .label
                .trim_start()
                .to_lowercase()
                .starts_with(&pat_trimmed.to_lowercase()),
            LabelMatchMode::SuffixIgnoreCase => node
                .label
                .trim_end()
                .to_lowercase()
                .ends_with(&pat_trimmed.to_lowercase()),
            LabelMatchMode::ExactTag => {
                let target = pat_trimmed.to_lowercase();
                node.tags.iter().any(|t| t.trim().to_lowercase() == target)
            }
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AutoLabelRuleSet {
    rules: BTreeMap<String, AutoLabelColorRule>,
}

impl AutoLabelRuleSet {
    pub fn new() -> Self {
        Self {
            rules: BTreeMap::new(),
        }
    }

    pub fn upsert_rule(&mut self, rule: AutoLabelColorRule) -> Result<(), ColorHierarchyError> {
        rule.validate()?;
        self.rules.insert(rule.rule_id.clone(), rule);
        Ok(())
    }

    pub fn remove_rule(&mut self, rule_id: &str) -> Option<AutoLabelColorRule> {
        self.rules.remove(rule_id)
    }

    pub fn set_rule_enabled(
        &mut self,
        rule_id: &str,
        enabled: bool,
    ) -> Result<(), ColorHierarchyError> {
        let rule = self
            .rules
            .get_mut(rule_id)
            .ok_or_else(|| ColorHierarchyError::InvalidRule {
                rule_id: rule_id.to_string(),
                reason: "未找到指定自动配色规则".to_string(),
            })?;
        rule.enabled = enabled;
        Ok(())
    }

    pub fn len(&self) -> usize {
        self.rules.len()
    }

    pub fn is_empty(&self) -> bool {
        self.rules.is_empty()
    }

    pub fn rules(&self) -> &BTreeMap<String, AutoLabelColorRule> {
        &self.rules
    }

    pub fn match_node(&self, node: &BusColorNode) -> Option<&AutoLabelColorRule> {
        let mut best: Option<&AutoLabelColorRule> = None;
        for candidate in self.rules.values() {
            if !candidate.matches(node) {
                continue;
            }
            match best {
                None => best = Some(candidate),
                Some(current) => {
                    if candidate.priority > current.priority
                        || (candidate.priority == current.priority
                            && candidate.rule_id < current.rule_id)
                    {
                        best = Some(candidate);
                    }
                }
            }
        }
        best
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct HierarchyConfig {
    pub max_depth: u8,
    pub depth_tint_step_percent: u8,
    pub min_contrast_ratio: f64,
    pub fallback_color: RgbColor,
    pub category_defaults: BTreeMap<StemCategory, RgbColor>,
}

impl Default for HierarchyConfig {
    fn default() -> Self {
        Self {
            max_depth: DEFAULT_MAX_DEPTH,
            depth_tint_step_percent: DEFAULT_DEPTH_TINT_STEP_PERCENT,
            min_contrast_ratio: DEFAULT_MIN_CONTRAST_RATIO,
            fallback_color: RgbColor::new(92, 107, 122),
            category_defaults: build_standard_category_defaults(),
        }
    }
}

impl HierarchyConfig {
    pub fn validate(&self) -> Result<(), ColorHierarchyError> {
        if self.max_depth == 0 {
            return Err(ColorHierarchyError::InvalidConfig(
                "最大层级深度必须大于零".to_string(),
            ));
        }
        if self.depth_tint_step_percent > 25 {
            return Err(ColorHierarchyError::InvalidConfig(
                "层级色调偏移步长不能超过百分之二十五".to_string(),
            ));
        }
        if !(1.0..=21.0).contains(&self.min_contrast_ratio) {
            return Err(ColorHierarchyError::InvalidConfig(
                "最小对比度阈值必须在一点零至二十一点零之间".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ResolvedNodeColor {
    pub node_id: String,
    pub effective_color: RgbColor,
    pub foreground_color: RgbColor,
    pub contrast_ratio: f64,
    pub source: ColorSourceKind,
    pub source_node_id: Option<String>,
    pub matched_rule_id: Option<String>,
    pub effective_category: Option<StemCategory>,
    pub depth: u8,
    pub chain: Vec<String>,
    pub contrast_compliant: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct HierarchyResolutionReport {
    pub resolved: BTreeMap<String, ResolvedNodeColor>,
    pub source_counts: BTreeMap<ColorSourceKind, usize>,
    pub low_contrast_nodes: Vec<String>,
    pub max_observed_depth: u8,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ColorHierarchyError {
    EmptyNodeId,
    DuplicateNodeId(String),
    MissingParent {
        node_id: String,
        parent_id: String,
    },
    CycleDetected(Vec<String>),
    MaxDepthExceeded {
        node_id: String,
        depth: u8,
        max_depth: u8,
    },
    InvalidHexColor(String),
    InvalidRule {
        rule_id: String,
        reason: String,
    },
    InvalidConfig(String),
    NodeNotFound(String),
    LockedNodeOverride(String),
}

impl fmt::Display for ColorHierarchyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyNodeId => write!(f, "总线节点编号不能为空"),
            Self::DuplicateNodeId(id) => write!(f, "存在重复的总线节点编号：{id}"),
            Self::MissingParent { node_id, parent_id } => {
                write!(f, "节点 {node_id} 引用的父总线 {parent_id} 不存在")
            }
            Self::CycleDetected(cycle) => {
                write!(f, "检测到总线配色继承环路：{}", cycle.join(" -> "))
            }
            Self::MaxDepthExceeded {
                node_id,
                depth,
                max_depth,
            } => write!(f, "节点 {node_id} 的层级深度 {depth} 超过上限 {max_depth}"),
            Self::InvalidHexColor(raw) => write!(f, "无效的十六进制颜色值：{raw}"),
            Self::InvalidRule { rule_id, reason } => {
                write!(f, "自动配色规则 {rule_id} 无效：{reason}")
            }
            Self::InvalidConfig(reason) => write!(f, "配色层级配置无效：{reason}"),
            Self::NodeNotFound(id) => write!(f, "未找到指定的总线节点：{id}"),
            Self::LockedNodeOverride(id) => {
                write!(f, "节点 {id} 已锁定配色，禁止直接覆盖")
            }
        }
    }
}

impl Error for ColorHierarchyError {}

#[derive(Clone, Debug)]
pub struct StemBusColorHierarchyEngine {
    config: HierarchyConfig,
    nodes: BTreeMap<String, BusColorNode>,
    rule_set: AutoLabelRuleSet,
}

impl StemBusColorHierarchyEngine {
    pub fn new(config: HierarchyConfig) -> Result<Self, ColorHierarchyError> {
        config.validate()?;
        Ok(Self {
            config,
            nodes: BTreeMap::new(),
            rule_set: AutoLabelRuleSet::new(),
        })
    }

    pub fn with_default_spec() -> Self {
        Self {
            config: HierarchyConfig::default(),
            nodes: BTreeMap::new(),
            rule_set: build_standard_daw_rule_set(),
        }
    }

    pub fn config(&self) -> &HierarchyConfig {
        &self.config
    }

    pub fn rule_set(&self) -> &AutoLabelRuleSet {
        &self.rule_set
    }

    pub fn nodes(&self) -> &BTreeMap<String, BusColorNode> {
        &self.nodes
    }

    pub fn register_node(&mut self, node: BusColorNode) -> Result<(), ColorHierarchyError> {
        if node.id.trim().is_empty() {
            return Err(ColorHierarchyError::EmptyNodeId);
        }
        if self.nodes.contains_key(&node.id) {
            return Err(ColorHierarchyError::DuplicateNodeId(node.id));
        }
        self.nodes.insert(node.id.clone(), node);
        Ok(())
    }

    pub fn remove_node(&mut self, node_id: &str) -> Result<BusColorNode, ColorHierarchyError> {
        self.nodes
            .remove(node_id)
            .ok_or_else(|| ColorHierarchyError::NodeNotFound(node_id.to_string()))
    }

    pub fn update_node_explicit_color(
        &mut self,
        node_id: &str,
        color: Option<RgbColor>,
    ) -> Result<(), ColorHierarchyError> {
        let node = self
            .nodes
            .get_mut(node_id)
            .ok_or_else(|| ColorHierarchyError::NodeNotFound(node_id.to_string()))?;
        if node.locked {
            return Err(ColorHierarchyError::LockedNodeOverride(node_id.to_string()));
        }
        node.explicit_color = color;
        Ok(())
    }

    pub fn set_node_locked(
        &mut self,
        node_id: &str,
        locked: bool,
    ) -> Result<(), ColorHierarchyError> {
        let node = self
            .nodes
            .get_mut(node_id)
            .ok_or_else(|| ColorHierarchyError::NodeNotFound(node_id.to_string()))?;
        node.locked = locked;
        Ok(())
    }

    pub fn upsert_rule(&mut self, rule: AutoLabelColorRule) -> Result<(), ColorHierarchyError> {
        self.rule_set.upsert_rule(rule)
    }

    pub fn remove_rule(&mut self, rule_id: &str) -> Option<AutoLabelColorRule> {
        self.rule_set.remove_rule(rule_id)
    }

    pub fn set_rule_enabled(
        &mut self,
        rule_id: &str,
        enabled: bool,
    ) -> Result<(), ColorHierarchyError> {
        self.rule_set.set_rule_enabled(rule_id, enabled)
    }

    pub fn validate_graph(&self) -> Result<(), ColorHierarchyError> {
        for node in self.nodes.values() {
            if let Some(parent_id) = &node.parent_id
                && !self.nodes.contains_key(parent_id)
            {
                return Err(ColorHierarchyError::MissingParent {
                    node_id: node.id.clone(),
                    parent_id: parent_id.clone(),
                });
            }
        }
        for node_id in self.nodes.keys() {
            let _ = self.build_chain(node_id)?;
        }
        Ok(())
    }

    fn build_chain(&self, node_id: &str) -> Result<Vec<String>, ColorHierarchyError> {
        if !self.nodes.contains_key(node_id) {
            return Err(ColorHierarchyError::NodeNotFound(node_id.to_string()));
        }
        let mut chain_rev = Vec::new();
        let mut visited = BTreeMap::new();
        let mut current_id = node_id.to_string();
        loop {
            if let Some(start_idx) = visited.get(&current_id).copied() {
                let mut cycle: Vec<String> = chain_rev[start_idx..].to_vec();
                cycle.reverse();
                cycle.insert(0, current_id);
                return Err(ColorHierarchyError::CycleDetected(cycle));
            }
            visited.insert(current_id.clone(), chain_rev.len());
            chain_rev.push(current_id.clone());
            let depth = (chain_rev.len() - 1) as u8;
            if depth > self.config.max_depth {
                return Err(ColorHierarchyError::MaxDepthExceeded {
                    node_id: node_id.to_string(),
                    depth,
                    max_depth: self.config.max_depth,
                });
            }
            let current = match self.nodes.get(&current_id) {
                Some(node) => node,
                None => {
                    return Err(ColorHierarchyError::MissingParent {
                        node_id: node_id.to_string(),
                        parent_id: current_id,
                    });
                }
            };
            match &current.parent_id {
                Some(parent_id) => current_id = parent_id.clone(),
                None => break,
            }
        }
        chain_rev.reverse();
        Ok(chain_rev)
    }

    pub fn resolve_all(&self) -> Result<HierarchyResolutionReport, ColorHierarchyError> {
        self.validate_graph()?;
        let mut resolved = BTreeMap::new();
        let mut source_counts = BTreeMap::new();
        let mut low_contrast_nodes = Vec::new();
        let mut max_observed_depth = 0u8;

        for node_id in self.nodes.keys() {
            let item = self.resolve_node_with_cache(node_id, &mut resolved)?;
            *source_counts.entry(item.source).or_insert(0) += 1;
            if !item.contrast_compliant {
                low_contrast_nodes.push(item.node_id.clone());
            }
            if item.depth > max_observed_depth {
                max_observed_depth = item.depth;
            }
        }

        Ok(HierarchyResolutionReport {
            resolved,
            source_counts,
            low_contrast_nodes,
            max_observed_depth,
        })
    }

    pub fn resolve_node(&self, node_id: &str) -> Result<ResolvedNodeColor, ColorHierarchyError> {
        self.validate_graph()?;
        let mut cache = BTreeMap::new();
        self.resolve_node_with_cache(node_id, &mut cache)
    }

    fn resolve_node_with_cache(
        &self,
        node_id: &str,
        cache: &mut BTreeMap<String, ResolvedNodeColor>,
    ) -> Result<ResolvedNodeColor, ColorHierarchyError> {
        if let Some(existing) = cache.get(node_id) {
            return Ok(existing.clone());
        }
        let chain = self.build_chain(node_id)?;
        let depth = (chain.len().saturating_sub(1)) as u8;
        let node = self
            .nodes
            .get(node_id)
            .ok_or_else(|| ColorHierarchyError::NodeNotFound(node_id.to_string()))?;

        let parent_resolved = if let Some(parent_id) = &node.parent_id {
            Some(self.resolve_node_with_cache(parent_id, cache)?)
        } else {
            None
        };

        let matched_rule = self.rule_set.match_node(node);
        let effective_category = node
            .category
            .or_else(|| matched_rule.and_then(|rule| rule.target_category))
            .or_else(|| parent_resolved.as_ref().and_then(|p| p.effective_category));

        let (effective_color, source, source_node_id, matched_rule_id) =
            if let Some(explicit) = node.explicit_color {
                (
                    explicit,
                    ColorSourceKind::ExplicitOverride,
                    Some(node.id.clone()),
                    None,
                )
            } else {
                match node.policy {
                    ColorInheritancePolicy::PreferAutoLabelRule => {
                        if let Some(rule) = matched_rule {
                            (
                                rule.assigned_color,
                                ColorSourceKind::AutoLabelRule,
                                None,
                                Some(rule.rule_id.clone()),
                            )
                        } else if let Some(parent) = &parent_resolved {
                            (
                                parent.effective_color,
                                ColorSourceKind::InheritedFromParent,
                                parent
                                    .source_node_id
                                    .clone()
                                    .or_else(|| Some(parent.node_id.clone())),
                                parent.matched_rule_id.clone(),
                            )
                        } else {
                            self.resolve_category_or_fallback(effective_category)
                        }
                    }
                    ColorInheritancePolicy::StrictInherit => {
                        if let Some(parent) = &parent_resolved {
                            (
                                parent.effective_color,
                                ColorSourceKind::InheritedFromParent,
                                parent
                                    .source_node_id
                                    .clone()
                                    .or_else(|| Some(parent.node_id.clone())),
                                parent.matched_rule_id.clone(),
                            )
                        } else if let Some(rule) = matched_rule {
                            (
                                rule.assigned_color,
                                ColorSourceKind::AutoLabelRule,
                                None,
                                Some(rule.rule_id.clone()),
                            )
                        } else {
                            self.resolve_category_or_fallback(effective_category)
                        }
                    }
                    ColorInheritancePolicy::InheritWithDepthTint => {
                        if let Some(parent) = &parent_resolved {
                            let tinted = parent
                                .effective_color
                                .with_hierarchy_depth_tint(1, self.config.depth_tint_step_percent);
                            (
                                tinted,
                                ColorSourceKind::InheritedFromParent,
                                parent
                                    .source_node_id
                                    .clone()
                                    .or_else(|| Some(parent.node_id.clone())),
                                parent.matched_rule_id.clone(),
                            )
                        } else if let Some(rule) = matched_rule {
                            (
                                rule.assigned_color,
                                ColorSourceKind::AutoLabelRule,
                                None,
                                Some(rule.rule_id.clone()),
                            )
                        } else {
                            self.resolve_category_or_fallback(effective_category)
                        }
                    }
                    ColorInheritancePolicy::LockExplicitOnly => {
                        if let Some(parent) = &parent_resolved {
                            (
                                parent.effective_color,
                                ColorSourceKind::InheritedFromParent,
                                parent
                                    .source_node_id
                                    .clone()
                                    .or_else(|| Some(parent.node_id.clone())),
                                None,
                            )
                        } else {
                            self.resolve_category_or_fallback(effective_category)
                        }
                    }
                }
            };

        let foreground_color = effective_color.pick_readable_foreground();
        let contrast_ratio = effective_color.contrast_ratio(foreground_color);
        let contrast_compliant = contrast_ratio >= self.config.min_contrast_ratio;

        let result = ResolvedNodeColor {
            node_id: node.id.clone(),
            effective_color,
            foreground_color,
            contrast_ratio,
            source,
            source_node_id,
            matched_rule_id,
            effective_category,
            depth,
            chain,
            contrast_compliant,
        };
        cache.insert(result.node_id.clone(), result.clone());
        Ok(result)
    }

    fn resolve_category_or_fallback(
        &self,
        category: Option<StemCategory>,
    ) -> (RgbColor, ColorSourceKind, Option<String>, Option<String>) {
        if let Some(cat) = category
            && let Some(color) = self.config.category_defaults.get(&cat).copied()
        {
            return (
                color,
                ColorSourceKind::InheritedFromCategoryDefault,
                None,
                None,
            );
        }
        (
            self.config.fallback_color,
            ColorSourceKind::FallbackMasterDefault,
            None,
            None,
        )
    }

    pub fn preview_auto_label_matches(&self) -> BTreeMap<String, Option<String>> {
        let mut out = BTreeMap::new();
        for (id, node) in &self.nodes {
            let matched = self.rule_set.match_node(node).map(|r| r.rule_id.clone());
            out.insert(id.clone(), matched);
        }
        out
    }

    pub fn audit_contrast_failures(&self) -> Result<Vec<String>, ColorHierarchyError> {
        Ok(self.resolve_all()?.low_contrast_nodes)
    }

    pub fn descendant_ids(&self, root_id: &str) -> Result<Vec<String>, ColorHierarchyError> {
        self.validate_graph()?;
        if !self.nodes.contains_key(root_id) {
            return Err(ColorHierarchyError::NodeNotFound(root_id.to_string()));
        }
        let mut children_map: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for node in self.nodes.values() {
            if let Some(parent_id) = &node.parent_id {
                children_map
                    .entry(parent_id.clone())
                    .or_default()
                    .push(node.id.clone());
            }
        }
        let mut result = Vec::new();
        let mut queue = Vec::new();
        if let Some(children) = children_map.get(root_id) {
            queue.extend(children.iter().cloned());
        }
        while let Some(id) = queue.pop() {
            result.push(id.clone());
            if let Some(children) = children_map.get(&id) {
                queue.extend(children.iter().cloned());
            }
        }
        result.sort();
        Ok(result)
    }

    pub fn propagate_override_to_descendants(
        &mut self,
        root_id: &str,
        color: RgbColor,
        skip_locked: bool,
    ) -> Result<Vec<String>, ColorHierarchyError> {
        let descendants = self.descendant_ids(root_id)?;
        let mut updated = Vec::new();
        if let Some(root) = self.nodes.get_mut(root_id) {
            if !root.locked || !skip_locked {
                root.explicit_color = Some(color);
                updated.push(root_id.to_string());
            } else {
                return Err(ColorHierarchyError::LockedNodeOverride(root_id.to_string()));
            }
        }
        for id in descendants {
            if let Some(node) = self.nodes.get_mut(&id) {
                if node.locked && skip_locked {
                    continue;
                }
                node.explicit_color = Some(color);
                updated.push(id);
            }
        }
        Ok(updated)
    }

    pub fn clear_explicit_colors_for_subtree(
        &mut self,
        root_id: &str,
        skip_locked: bool,
    ) -> Result<Vec<String>, ColorHierarchyError> {
        let descendants = self.descendant_ids(root_id)?;
        let mut cleared = Vec::new();
        if let Some(root) = self.nodes.get_mut(root_id)
            && !(root.locked && skip_locked)
            && root.explicit_color.is_some()
        {
            root.explicit_color = None;
            cleared.push(root_id.to_string());
        }
        for id in descendants {
            if let Some(node) = self.nodes.get_mut(&id) {
                if node.locked && skip_locked {
                    continue;
                }
                if node.explicit_color.is_some() {
                    node.explicit_color = None;
                    cleared.push(id);
                }
            }
        }
        Ok(cleared)
    }
}

pub fn build_standard_category_defaults() -> BTreeMap<StemCategory, RgbColor> {
    let mut map = BTreeMap::new();
    map.insert(StemCategory::Drums, RgbColor::new(214, 69, 65));
    map.insert(StemCategory::Percussion, RgbColor::new(230, 126, 34));
    map.insert(StemCategory::Bass, RgbColor::new(142, 68, 173));
    map.insert(StemCategory::Guitar, RgbColor::new(41, 128, 185));
    map.insert(StemCategory::Keys, RgbColor::new(22, 160, 133));
    map.insert(StemCategory::Synth, RgbColor::new(52, 152, 219));
    map.insert(StemCategory::Vocals, RgbColor::new(233, 30, 99));
    map.insert(StemCategory::BackingVocals, RgbColor::new(240, 98, 146));
    map.insert(StemCategory::Strings, RgbColor::new(241, 196, 15));
    map.insert(StemCategory::Brass, RgbColor::new(243, 156, 18));
    map.insert(StemCategory::Woodwinds, RgbColor::new(46, 204, 113));
    map.insert(StemCategory::Fx, RgbColor::new(0, 188, 212));
    map.insert(StemCategory::Ambience, RgbColor::new(96, 125, 139));
    map.insert(StemCategory::Dialog, RgbColor::new(121, 85, 72));
    map.insert(StemCategory::Custom, RgbColor::new(117, 117, 117));
    map
}

pub fn build_standard_daw_rule_set() -> AutoLabelRuleSet {
    let mut set = AutoLabelRuleSet::new();
    let presets = [
        (
            "rule_drum_kick_en",
            120,
            LabelMatchMode::ContainsIgnoreCase,
            "kick",
            StemCategory::Drums,
            RgbColor::new(214, 69, 65),
        ),
        (
            "rule_drum_zh",
            120,
            LabelMatchMode::ContainsIgnoreCase,
            "鼓",
            StemCategory::Drums,
            RgbColor::new(214, 69, 65),
        ),
        (
            "rule_perc_en",
            110,
            LabelMatchMode::ContainsIgnoreCase,
            "perc",
            StemCategory::Percussion,
            RgbColor::new(230, 126, 34),
        ),
        (
            "rule_bass_en",
            120,
            LabelMatchMode::ContainsIgnoreCase,
            "bass",
            StemCategory::Bass,
            RgbColor::new(142, 68, 173),
        ),
        (
            "rule_bass_zh",
            120,
            LabelMatchMode::ContainsIgnoreCase,
            "贝斯",
            StemCategory::Bass,
            RgbColor::new(142, 68, 173),
        ),
        (
            "rule_vocal_en",
            115,
            LabelMatchMode::ContainsIgnoreCase,
            "vocal",
            StemCategory::Vocals,
            RgbColor::new(233, 30, 99),
        ),
        (
            "rule_vocal_zh",
            115,
            LabelMatchMode::ContainsIgnoreCase,
            "人声",
            StemCategory::Vocals,
            RgbColor::new(233, 30, 99),
        ),
        (
            "rule_vocal_lead_zh",
            125,
            LabelMatchMode::ContainsIgnoreCase,
            "主唱",
            StemCategory::Vocals,
            RgbColor::new(216, 27, 96),
        ),
        (
            "rule_synth_en",
            100,
            LabelMatchMode::ContainsIgnoreCase,
            "synth",
            StemCategory::Synth,
            RgbColor::new(52, 152, 219),
        ),
        (
            "rule_fx_prefix",
            105,
            LabelMatchMode::PrefixIgnoreCase,
            "fx",
            StemCategory::Fx,
            RgbColor::new(0, 188, 212),
        ),
    ];
    for (rule_id, priority, mode, pattern, category, color) in presets {
        let rule = AutoLabelColorRule::new(rule_id, priority, mode, pattern, color)
            .with_category(category);
        let _ = set.upsert_rule(rule);
    }
    set
}

#[cfg(test)]
mod tests;
