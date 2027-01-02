use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const NARROW_WIDTH_PX: u32 = 56;
const STANDARD_WIDTH_PX: u32 = 84;
const WIDE_WIDTH_PX: u32 = 120;
const FOLDED_WIDTH_PX: u32 = 28;
const MAX_KEYWORD_LEN: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum StripKind {
    #[default]
    Audio,
    Instrument,
    Midi,
    AuxReturn,
    GroupBus,
    VcaMaster,
    Folder,
    MasterOut,
    ListenBus,
}

impl StripKind {
    pub fn display_name(&self) -> &'static str {
        match self {
            Self::Audio => "音频轨",
            Self::Instrument => "乐器轨",
            Self::Midi => "MIDI轨",
            Self::AuxReturn => "辅助返回",
            Self::GroupBus => "编组总线",
            Self::VcaMaster => "VCA主控",
            Self::Folder => "文件夹轨",
            Self::MasterOut => "主输出",
            Self::ListenBus => "监听总线",
        }
    }

    pub fn is_bus_or_vca(&self) -> bool {
        matches!(
            self,
            Self::AuxReturn | Self::GroupBus | Self::VcaMaster | Self::MasterOut | Self::ListenBus
        )
    }

    pub fn is_output_anchor(&self) -> bool {
        matches!(self, Self::MasterOut | Self::ListenBus)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum SpillZone {
    LeftPinned,
    #[default]
    MainScrollable,
    RightPinned,
}

impl SpillZone {
    pub fn display_name(&self) -> &'static str {
        match self {
            Self::LeftPinned => "左侧固定区",
            Self::MainScrollable => "主滚动区",
            Self::RightPinned => "右侧固定区",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum StripWidthMode {
    Folded,
    Narrow,
    #[default]
    Standard,
    Wide,
}

impl StripWidthMode {
    pub fn width_px(&self) -> u32 {
        match self {
            Self::Folded => FOLDED_WIDTH_PX,
            Self::Narrow => NARROW_WIDTH_PX,
            Self::Standard => STANDARD_WIDTH_PX,
            Self::Wide => WIDE_WIDTH_PX,
        }
    }

    pub fn compact_step(&self) -> Self {
        match self {
            Self::Wide => Self::Standard,
            Self::Standard => Self::Narrow,
            Self::Narrow => Self::Folded,
            Self::Folded => Self::Folded,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct StripStateFlags {
    pub is_muted: bool,
    pub is_soloed: bool,
    pub is_record_armed: bool,
    pub is_selected: bool,
    pub has_active_automation: bool,
    pub has_clip_warning: bool,
    pub is_frozen: bool,
    pub has_inserts: bool,
    pub has_sends: bool,
    pub is_pinned_by_user: bool,
}

impl StripStateFlags {
    pub fn is_active_signal(&self) -> bool {
        self.is_soloed
            || self.is_record_armed
            || self.has_active_automation
            || self.has_clip_warning
            || self.has_inserts
            || self.has_sends
    }

    pub fn is_muted_or_soloed(&self) -> bool {
        self.is_muted || self.is_soloed
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StripDescriptor {
    pub id: String,
    pub label: String,
    pub kind: StripKind,
    pub group_id: Option<String>,
    pub parent_vca_id: Option<String>,
    pub order_index: u32,
    pub preferred_zone: SpillZone,
    pub width_mode: StripWidthMode,
    pub flags: StripStateFlags,
}

impl StripDescriptor {
    pub fn new(id: impl Into<String>, label: impl Into<String>, kind: StripKind) -> Self {
        let preferred_zone = if kind.is_output_anchor() {
            SpillZone::RightPinned
        } else {
            SpillZone::MainScrollable
        };
        Self {
            id: id.into(),
            label: label.into(),
            kind,
            group_id: None,
            parent_vca_id: None,
            order_index: 0,
            preferred_zone,
            width_mode: StripWidthMode::Standard,
            flags: StripStateFlags::default(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum VisibilityPresetKind {
    #[default]
    All,
    SelectedOnly,
    ActiveSignal,
    AudioOnly,
    BusesAndVca,
    MutedOrSoloed,
    RecordArmed,
    AutomationActive,
    Custom,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct StripFilterCriteria {
    pub allowed_kinds: BTreeSet<StripKind>,
    pub required_groups: BTreeSet<String>,
    pub require_muted_or_soloed: bool,
    pub require_record_armed: bool,
    pub require_selected: bool,
    pub require_automation: bool,
    pub require_inserts_or_sends: bool,
    pub include_pinned_always: bool,
    pub explicit_show_ids: BTreeSet<String>,
    pub explicit_hide_ids: BTreeSet<String>,
    pub name_keyword: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VisibilityPreset {
    pub id: String,
    pub name: String,
    pub kind: VisibilityPresetKind,
    pub criteria: StripFilterCriteria,
    pub collapse_empty_groups: bool,
    pub prefer_compact_in_overflow: bool,
    pub built_in: bool,
}

impl VisibilityPreset {
    pub fn preset_all() -> Self {
        Self {
            id: "builtin.all".to_string(),
            name: "全部通道".to_string(),
            kind: VisibilityPresetKind::All,
            criteria: StripFilterCriteria {
                include_pinned_always: true,
                ..StripFilterCriteria::default()
            },
            collapse_empty_groups: false,
            prefer_compact_in_overflow: true,
            built_in: true,
        }
    }

    pub fn preset_active_mix() -> Self {
        Self {
            id: "builtin.active_mix".to_string(),
            name: "活跃混音通道".to_string(),
            kind: VisibilityPresetKind::ActiveSignal,
            criteria: StripFilterCriteria {
                require_inserts_or_sends: true,
                include_pinned_always: true,
                ..StripFilterCriteria::default()
            },
            collapse_empty_groups: true,
            prefer_compact_in_overflow: true,
            built_in: true,
        }
    }

    pub fn preset_recording() -> Self {
        Self {
            id: "builtin.recording".to_string(),
            name: "录音准备通道".to_string(),
            kind: VisibilityPresetKind::RecordArmed,
            criteria: StripFilterCriteria {
                require_record_armed: true,
                include_pinned_always: true,
                ..StripFilterCriteria::default()
            },
            collapse_empty_groups: true,
            prefer_compact_in_overflow: false,
            built_in: true,
        }
    }

    pub fn preset_buses_and_vca() -> Self {
        let mut allowed_kinds = BTreeSet::new();
        allowed_kinds.insert(StripKind::AuxReturn);
        allowed_kinds.insert(StripKind::GroupBus);
        allowed_kinds.insert(StripKind::VcaMaster);
        allowed_kinds.insert(StripKind::MasterOut);
        allowed_kinds.insert(StripKind::ListenBus);
        Self {
            id: "builtin.buses_vca".to_string(),
            name: "总线与VCA主控".to_string(),
            kind: VisibilityPresetKind::BusesAndVca,
            criteria: StripFilterCriteria {
                allowed_kinds,
                include_pinned_always: true,
                ..StripFilterCriteria::default()
            },
            collapse_empty_groups: true,
            prefer_compact_in_overflow: false,
            built_in: true,
        }
    }

    pub fn preset_selected_focus() -> Self {
        Self {
            id: "builtin.selected_focus".to_string(),
            name: "当前选中聚焦".to_string(),
            kind: VisibilityPresetKind::SelectedOnly,
            criteria: StripFilterCriteria {
                require_selected: true,
                include_pinned_always: true,
                ..StripFilterCriteria::default()
            },
            collapse_empty_groups: true,
            prefer_compact_in_overflow: false,
            built_in: true,
        }
    }

    pub fn preset_muted_or_soloed() -> Self {
        Self {
            id: "builtin.muted_or_soloed".to_string(),
            name: "静音或独奏通道".to_string(),
            kind: VisibilityPresetKind::MutedOrSoloed,
            criteria: StripFilterCriteria {
                require_muted_or_soloed: true,
                include_pinned_always: false,
                ..StripFilterCriteria::default()
            },
            collapse_empty_groups: true,
            prefer_compact_in_overflow: false,
            built_in: true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SpillPriorityPolicy {
    #[default]
    PreferPinnedThenSelected,
    PreferActiveThenPinned,
    PreserveOrder,
    CompactFirst,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ViewportBudget {
    pub total_width_px: u32,
    pub left_pin_max_px: u32,
    pub right_pin_max_px: u32,
    pub gap_px: u32,
    pub min_scrollable_px: u32,
    pub allow_auto_narrow: bool,
}

impl Default for ViewportBudget {
    fn default() -> Self {
        Self {
            total_width_px: 1280,
            left_pin_max_px: 260,
            right_pin_max_px: 260,
            gap_px: 4,
            min_scrollable_px: 320,
            allow_auto_narrow: true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpillReason {
    MainViewportOverflow,
    LeftPinBudgetExceeded,
    RightPinBudgetExceeded,
    CompactFallbackApplied,
    ManualOverflow,
}

impl SpillReason {
    pub fn display_name(&self) -> &'static str {
        match self {
            Self::MainViewportOverflow => "主视口宽度溢出",
            Self::LeftPinBudgetExceeded => "左侧固定区预算超限",
            Self::RightPinBudgetExceeded => "右侧固定区预算超限",
            Self::CompactFallbackApplied => "已启用紧凑折叠回退",
            Self::ManualOverflow => "手动标记为溢出",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpillSlot {
    pub strip_id: String,
    pub zone: SpillZone,
    pub effective_width_mode: StripWidthMode,
    pub width_px: u32,
    pub x_offset_px: u32,
    pub is_spilled: bool,
    pub spill_reason: Option<SpillReason>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpillPlan {
    pub preset_id: String,
    pub visible_slots: Vec<SpillSlot>,
    pub spilled_ids: Vec<String>,
    pub hidden_ids: Vec<String>,
    pub left_pinned_width_px: u32,
    pub main_used_width_px: u32,
    pub right_pinned_width_px: u32,
    pub total_visible_width_px: u32,
    pub overflow_count: usize,
    pub requires_horizontal_scroll: bool,
    pub auto_narrow_applied: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PresetDiff {
    pub newly_shown: BTreeSet<String>,
    pub newly_hidden: BTreeSet<String>,
    pub newly_spilled: BTreeSet<String>,
    pub recovered_from_spill: BTreeSet<String>,
    pub zone_changed: BTreeMap<String, (SpillZone, SpillZone)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MixerSpillError {
    EmptyIdentifier { field: &'static str },
    DuplicateStripId { strip_id: String },
    InvalidVcaReference { strip_id: String, vca_id: String },
    SelfVcaReference { strip_id: String },
    InvalidViewportBudget { detail: String },
    PresetNotFound { preset_id: String },
    DuplicatePresetId { preset_id: String },
    BuiltInPresetProtected { preset_id: String },
    InvalidFilterKeyword { keyword_len: usize },
    StripNotFound { strip_id: String },
}

impl fmt::Display for MixerSpillError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyIdentifier { field } => {
                write!(f, "字段“{field}”不能为空标识符")
            }
            Self::DuplicateStripId { strip_id } => {
                write!(f, "检测到重复的通道条标识符：{strip_id}")
            }
            Self::InvalidVcaReference { strip_id, vca_id } => {
                write!(f, "通道条“{strip_id}”引用了不存在的 VCA 主控“{vca_id}”")
            }
            Self::SelfVcaReference { strip_id } => {
                write!(f, "通道条“{strip_id}”不能将自身设为 VCA 主控")
            }
            Self::InvalidViewportBudget { detail } => {
                write!(f, "视口宽度预算配置无效：{detail}")
            }
            Self::PresetNotFound { preset_id } => {
                write!(f, "未找到可见性预设：{preset_id}")
            }
            Self::DuplicatePresetId { preset_id } => {
                write!(f, "可见性预设标识符已存在：{preset_id}")
            }
            Self::BuiltInPresetProtected { preset_id } => {
                write!(f, "内置可见性预设受保护，禁止删除：{preset_id}")
            }
            Self::InvalidFilterKeyword { keyword_len } => {
                write!(
                    f,
                    "过滤关键词长度超出上限：{keyword_len}（最大允许 {MAX_KEYWORD_LEN}）"
                )
            }
            Self::StripNotFound { strip_id } => {
                write!(f, "未找到指定通道条：{strip_id}")
            }
        }
    }
}

impl Error for MixerSpillError {}

#[derive(Debug, Clone)]
pub struct VisibilityPresetRegistry {
    presets: BTreeMap<String, VisibilityPreset>,
    active_preset_id: String,
}

impl Default for VisibilityPresetRegistry {
    fn default() -> Self {
        Self::with_builtins()
    }
}

impl VisibilityPresetRegistry {
    pub fn with_builtins() -> Self {
        let mut presets = BTreeMap::new();
        let builtins = [
            VisibilityPreset::preset_all(),
            VisibilityPreset::preset_active_mix(),
            VisibilityPreset::preset_recording(),
            VisibilityPreset::preset_buses_and_vca(),
            VisibilityPreset::preset_selected_focus(),
            VisibilityPreset::preset_muted_or_soloed(),
        ];
        for preset in builtins {
            presets.insert(preset.id.clone(), preset);
        }
        Self {
            presets,
            active_preset_id: "builtin.all".to_string(),
        }
    }

    pub fn active_preset_id(&self) -> &str {
        &self.active_preset_id
    }

    pub fn active_preset(&self) -> Result<&VisibilityPreset, MixerSpillError> {
        self.presets
            .get(&self.active_preset_id)
            .ok_or_else(|| MixerSpillError::PresetNotFound {
                preset_id: self.active_preset_id.clone(),
            })
    }

    pub fn set_active_preset(&mut self, preset_id: &str) -> Result<(), MixerSpillError> {
        if !self.presets.contains_key(preset_id) {
            return Err(MixerSpillError::PresetNotFound {
                preset_id: preset_id.to_string(),
            });
        }
        self.active_preset_id = preset_id.to_string();
        Ok(())
    }

    pub fn get(&self, preset_id: &str) -> Option<&VisibilityPreset> {
        self.presets.get(preset_id)
    }

    pub fn list(&self) -> Vec<&VisibilityPreset> {
        self.presets.values().collect()
    }

    pub fn register(&mut self, preset: VisibilityPreset) -> Result<(), MixerSpillError> {
        if preset.id.trim().is_empty() {
            return Err(MixerSpillError::EmptyIdentifier { field: "preset.id" });
        }
        if preset.name.trim().is_empty() {
            return Err(MixerSpillError::EmptyIdentifier {
                field: "preset.name",
            });
        }
        if self.presets.contains_key(&preset.id) {
            return Err(MixerSpillError::DuplicatePresetId {
                preset_id: preset.id,
            });
        }
        validate_filter_criteria(&preset.criteria)?;
        self.presets.insert(preset.id.clone(), preset);
        Ok(())
    }

    pub fn upsert_custom(&mut self, mut preset: VisibilityPreset) -> Result<(), MixerSpillError> {
        if preset.id.trim().is_empty() {
            return Err(MixerSpillError::EmptyIdentifier { field: "preset.id" });
        }
        if preset.name.trim().is_empty() {
            return Err(MixerSpillError::EmptyIdentifier {
                field: "preset.name",
            });
        }
        if let Some(existing) = self.presets.get(&preset.id)
            && existing.built_in
        {
            return Err(MixerSpillError::BuiltInPresetProtected {
                preset_id: preset.id,
            });
        }
        validate_filter_criteria(&preset.criteria)?;
        preset.built_in = false;
        self.presets.insert(preset.id.clone(), preset);
        Ok(())
    }

    pub fn remove(&mut self, preset_id: &str) -> Result<VisibilityPreset, MixerSpillError> {
        let existing =
            self.presets
                .get(preset_id)
                .ok_or_else(|| MixerSpillError::PresetNotFound {
                    preset_id: preset_id.to_string(),
                })?;
        if existing.built_in {
            return Err(MixerSpillError::BuiltInPresetProtected {
                preset_id: preset_id.to_string(),
            });
        }
        let removed =
            self.presets
                .remove(preset_id)
                .ok_or_else(|| MixerSpillError::PresetNotFound {
                    preset_id: preset_id.to_string(),
                })?;
        if self.active_preset_id == preset_id {
            self.active_preset_id = "builtin.all".to_string();
        }
        Ok(removed)
    }
}

pub fn validate_filter_criteria(criteria: &StripFilterCriteria) -> Result<(), MixerSpillError> {
    if let Some(keyword) = &criteria.name_keyword {
        let len = keyword.chars().count();
        if len > MAX_KEYWORD_LEN {
            return Err(MixerSpillError::InvalidFilterKeyword { keyword_len: len });
        }
    }
    Ok(())
}

pub fn validate_viewport_budget(budget: &ViewportBudget) -> Result<(), MixerSpillError> {
    if budget.total_width_px == 0 {
        return Err(MixerSpillError::InvalidViewportBudget {
            detail: "视口总宽度必须大于 0 像素".to_string(),
        });
    }
    if budget.min_scrollable_px > budget.total_width_px {
        return Err(MixerSpillError::InvalidViewportBudget {
            detail: "主滚动区最小宽度不能超过视口总宽度".to_string(),
        });
    }
    let pin_sum = budget
        .left_pin_max_px
        .saturating_add(budget.right_pin_max_px);
    if pin_sum.saturating_add(budget.min_scrollable_px) > budget.total_width_px {
        return Err(MixerSpillError::InvalidViewportBudget {
            detail: "左右固定区上限与主滚动区最小宽度之和超出视口总宽度".to_string(),
        });
    }
    Ok(())
}

pub fn validate_strips(strips: &[StripDescriptor]) -> Result<(), MixerSpillError> {
    let mut ids = BTreeSet::new();
    let mut vca_capable = BTreeSet::new();
    for strip in strips {
        if strip.id.trim().is_empty() {
            return Err(MixerSpillError::EmptyIdentifier { field: "strip.id" });
        }
        if strip.label.trim().is_empty() {
            return Err(MixerSpillError::EmptyIdentifier {
                field: "strip.label",
            });
        }
        if !ids.insert(strip.id.clone()) {
            return Err(MixerSpillError::DuplicateStripId {
                strip_id: strip.id.clone(),
            });
        }
        if strip.kind == StripKind::VcaMaster {
            vca_capable.insert(strip.id.clone());
        }
    }
    for strip in strips {
        if let Some(vca_id) = &strip.parent_vca_id {
            if vca_id == &strip.id {
                return Err(MixerSpillError::SelfVcaReference {
                    strip_id: strip.id.clone(),
                });
            }
            if !vca_capable.contains(vca_id) {
                return Err(MixerSpillError::InvalidVcaReference {
                    strip_id: strip.id.clone(),
                    vca_id: vca_id.clone(),
                });
            }
        }
    }
    Ok(())
}

pub fn evaluate_strip_visibility(strip: &StripDescriptor, criteria: &StripFilterCriteria) -> bool {
    if criteria.explicit_hide_ids.contains(&strip.id) {
        return false;
    }
    if criteria.explicit_show_ids.contains(&strip.id) {
        return true;
    }
    if criteria.include_pinned_always
        && (strip.flags.is_pinned_by_user || strip.kind.is_output_anchor())
    {
        return true;
    }
    if !criteria.allowed_kinds.is_empty() && !criteria.allowed_kinds.contains(&strip.kind) {
        return false;
    }
    if !criteria.required_groups.is_empty() {
        match &strip.group_id {
            Some(group_id) => {
                if !criteria.required_groups.contains(group_id) {
                    return false;
                }
            }
            None => return false,
        }
    }
    if criteria.require_muted_or_soloed && !strip.flags.is_muted_or_soloed() {
        return false;
    }
    if criteria.require_record_armed && !strip.flags.is_record_armed {
        return false;
    }
    if criteria.require_selected && !strip.flags.is_selected {
        return false;
    }
    if criteria.require_automation && !strip.flags.has_active_automation {
        return false;
    }
    if criteria.require_inserts_or_sends && !(strip.flags.has_inserts || strip.flags.has_sends) {
        return false;
    }
    if let Some(keyword) = &criteria.name_keyword {
        let needle = keyword.trim().to_lowercase();
        if !needle.is_empty() && !strip.label.to_lowercase().contains(&needle) {
            return false;
        }
    }
    true
}

fn slot_step_width(width_px: u32, current_count: usize, gap_px: u32) -> u32 {
    if current_count == 0 {
        width_px
    } else {
        width_px.saturating_add(gap_px)
    }
}

fn spill_priority_key(
    strip: &StripDescriptor,
    policy: SpillPriorityPolicy,
) -> (u8, u8, u32, String) {
    match policy {
        SpillPriorityPolicy::PreferPinnedThenSelected => {
            let p0 = if strip.flags.is_pinned_by_user || strip.kind.is_output_anchor() {
                0
            } else {
                1
            };
            let p1 = if strip.flags.is_selected { 0 } else { 1 };
            (p0, p1, strip.order_index, strip.id.clone())
        }
        SpillPriorityPolicy::PreferActiveThenPinned => {
            let p0 = if strip.flags.is_active_signal() { 0 } else { 1 };
            let p1 = if strip.flags.is_pinned_by_user { 0 } else { 1 };
            (p0, p1, strip.order_index, strip.id.clone())
        }
        SpillPriorityPolicy::PreserveOrder => (0, 0, strip.order_index, strip.id.clone()),
        SpillPriorityPolicy::CompactFirst => {
            let p0 = if strip.width_mode == StripWidthMode::Narrow
                || strip.width_mode == StripWidthMode::Folded
            {
                0
            } else {
                1
            };
            (p0, 0, strip.order_index, strip.id.clone())
        }
    }
}

pub fn resolve_spill_plan(
    strips: &[StripDescriptor],
    preset: &VisibilityPreset,
    budget: &ViewportBudget,
    policy: SpillPriorityPolicy,
) -> Result<SpillPlan, MixerSpillError> {
    validate_strips(strips)?;
    validate_viewport_budget(budget)?;
    validate_filter_criteria(&preset.criteria)?;

    let mut visible: Vec<&StripDescriptor> = Vec::new();
    let mut hidden_ids: Vec<String> = Vec::new();
    for strip in strips {
        if evaluate_strip_visibility(strip, &preset.criteria) {
            visible.push(strip);
        } else {
            hidden_ids.push(strip.id.clone());
        }
    }

    let mut left_candidates: Vec<&StripDescriptor> = Vec::new();
    let mut main_candidates: Vec<&StripDescriptor> = Vec::new();
    let mut right_candidates: Vec<&StripDescriptor> = Vec::new();

    for strip in visible {
        match strip.preferred_zone {
            SpillZone::LeftPinned => left_candidates.push(strip),
            SpillZone::MainScrollable => main_candidates.push(strip),
            SpillZone::RightPinned => right_candidates.push(strip),
        }
    }

    left_candidates.sort_by_key(|s| spill_priority_key(s, policy));
    main_candidates.sort_by_key(|s| (s.order_index, s.id.clone()));
    right_candidates.sort_by_key(|s| spill_priority_key(s, policy));

    let mut auto_narrow_applied = false;
    let mut spilled_ids: Vec<String> = Vec::new();
    let mut left_slots: Vec<SpillSlot> = Vec::new();
    let mut right_slots: Vec<SpillSlot> = Vec::new();
    let mut main_slots: Vec<SpillSlot> = Vec::new();

    let mut left_used = 0u32;
    let mut spilled_from_left: Vec<(&StripDescriptor, SpillReason)> = Vec::new();
    for strip in left_candidates {
        let mut mode = strip.width_mode;
        let mut width = mode.width_px();
        let mut needed = slot_step_width(width, left_slots.len(), budget.gap_px);
        if left_used.saturating_add(needed) > budget.left_pin_max_px
            && budget.allow_auto_narrow
            && preset.prefer_compact_in_overflow
        {
            mode = mode.compact_step();
            width = mode.width_px();
            needed = slot_step_width(width, left_slots.len(), budget.gap_px);
            auto_narrow_applied = true;
        }
        if left_used.saturating_add(needed) <= budget.left_pin_max_px {
            let offset = if left_slots.is_empty() {
                0
            } else {
                left_used.saturating_add(budget.gap_px)
            };
            left_used = left_used.saturating_add(needed);
            left_slots.push(SpillSlot {
                strip_id: strip.id.clone(),
                zone: SpillZone::LeftPinned,
                effective_width_mode: mode,
                width_px: width,
                x_offset_px: offset,
                is_spilled: false,
                spill_reason: None,
            });
        } else {
            spilled_from_left.push((strip, SpillReason::LeftPinBudgetExceeded));
        }
    }

    let mut right_used = 0u32;
    let mut spilled_from_right: Vec<(&StripDescriptor, SpillReason)> = Vec::new();
    for strip in right_candidates {
        let mut mode = strip.width_mode;
        let mut width = mode.width_px();
        let mut needed = slot_step_width(width, right_slots.len(), budget.gap_px);
        if right_used.saturating_add(needed) > budget.right_pin_max_px
            && budget.allow_auto_narrow
            && preset.prefer_compact_in_overflow
        {
            mode = mode.compact_step();
            width = mode.width_px();
            needed = slot_step_width(width, right_slots.len(), budget.gap_px);
            auto_narrow_applied = true;
        }
        if right_used.saturating_add(needed) <= budget.right_pin_max_px {
            let offset = if right_slots.is_empty() {
                0
            } else {
                right_used.saturating_add(budget.gap_px)
            };
            right_used = right_used.saturating_add(needed);
            right_slots.push(SpillSlot {
                strip_id: strip.id.clone(),
                zone: SpillZone::RightPinned,
                effective_width_mode: mode,
                width_px: width,
                x_offset_px: offset,
                is_spilled: false,
                spill_reason: None,
            });
        } else {
            spilled_from_right.push((strip, SpillReason::RightPinBudgetExceeded));
        }
    }

    let main_budget_px = budget
        .total_width_px
        .saturating_sub(left_used)
        .saturating_sub(right_used);

    let mut combined_main: Vec<(&StripDescriptor, Option<SpillReason>)> = Vec::new();
    for (strip, reason) in spilled_from_left {
        combined_main.push((strip, Some(reason)));
    }
    for strip in main_candidates {
        combined_main.push((strip, None));
    }
    for (strip, reason) in spilled_from_right {
        combined_main.push((strip, Some(reason)));
    }

    let raw_main_width: u32 = combined_main
        .iter()
        .enumerate()
        .map(|(idx, (s, _))| slot_step_width(s.width_mode.width_px(), idx, budget.gap_px))
        .fold(0u32, u32::saturating_add);

    let compact_main = raw_main_width > main_budget_px
        && budget.allow_auto_narrow
        && preset.prefer_compact_in_overflow;
    if compact_main {
        auto_narrow_applied = true;
    }

    let mut main_used = 0u32;
    let mut requires_horizontal_scroll = false;

    for (strip, pin_reason) in combined_main {
        let effective_mode = if compact_main {
            strip.width_mode.compact_step()
        } else {
            strip.width_mode
        };
        let width = effective_mode.width_px();
        let needed = slot_step_width(width, main_slots.len(), budget.gap_px);
        let offset = if main_slots.is_empty() {
            left_used
        } else {
            left_used
                .saturating_add(main_used)
                .saturating_add(budget.gap_px)
        };
        main_used = main_used.saturating_add(needed);

        let overflows_main = main_used > main_budget_px;
        if overflows_main {
            requires_horizontal_scroll = true;
        }
        let reason = if let Some(r) = pin_reason {
            Some(r)
        } else if overflows_main {
            Some(SpillReason::MainViewportOverflow)
        } else if compact_main && effective_mode != strip.width_mode {
            Some(SpillReason::CompactFallbackApplied)
        } else {
            None
        };
        let is_spilled = pin_reason.is_some() || overflows_main;
        if is_spilled {
            spilled_ids.push(strip.id.clone());
        }
        main_slots.push(SpillSlot {
            strip_id: strip.id.clone(),
            zone: SpillZone::MainScrollable,
            effective_width_mode: effective_mode,
            width_px: width,
            x_offset_px: offset,
            is_spilled,
            spill_reason: reason,
        });
    }

    let right_start = budget.total_width_px.saturating_sub(right_used);
    for slot in &mut right_slots {
        slot.x_offset_px = right_start.saturating_add(slot.x_offset_px);
    }

    let mut visible_slots =
        Vec::with_capacity(left_slots.len() + main_slots.len() + right_slots.len());
    visible_slots.extend(left_slots);
    visible_slots.extend(main_slots);
    visible_slots.extend(right_slots);

    let total_visible_width_px = left_used
        .saturating_add(main_used)
        .saturating_add(right_used);
    let overflow_count = spilled_ids.len();

    Ok(SpillPlan {
        preset_id: preset.id.clone(),
        visible_slots,
        spilled_ids,
        hidden_ids,
        left_pinned_width_px: left_used,
        main_used_width_px: main_used,
        right_pinned_width_px: right_used,
        total_visible_width_px,
        overflow_count,
        requires_horizontal_scroll,
        auto_narrow_applied,
    })
}

pub fn diff_spill_plans(before: &SpillPlan, after: &SpillPlan) -> PresetDiff {
    let mut before_vis: BTreeMap<&str, SpillZone> = BTreeMap::new();
    let mut before_spilled: BTreeSet<&str> = BTreeSet::new();
    for slot in &before.visible_slots {
        before_vis.insert(slot.strip_id.as_str(), slot.zone);
        if slot.is_spilled {
            before_spilled.insert(slot.strip_id.as_str());
        }
    }

    let mut after_vis: BTreeMap<&str, SpillZone> = BTreeMap::new();
    let mut after_spilled: BTreeSet<&str> = BTreeSet::new();
    for slot in &after.visible_slots {
        after_vis.insert(slot.strip_id.as_str(), slot.zone);
        if slot.is_spilled {
            after_spilled.insert(slot.strip_id.as_str());
        }
    }

    let mut newly_shown = BTreeSet::new();
    let mut newly_hidden = BTreeSet::new();
    let mut zone_changed = BTreeMap::new();

    for (&id, &zone) in &after_vis {
        if let Some(&old_zone) = before_vis.get(id) {
            if old_zone != zone {
                zone_changed.insert(id.to_string(), (old_zone, zone));
            }
        } else {
            newly_shown.insert(id.to_string());
        }
    }

    for &id in before_vis.keys() {
        if !after_vis.contains_key(id) {
            newly_hidden.insert(id.to_string());
        }
    }

    let newly_spilled: BTreeSet<String> = after_spilled
        .difference(&before_spilled)
        .map(|s| (*s).to_string())
        .collect();
    let recovered_from_spill: BTreeSet<String> = before_spilled
        .difference(&after_spilled)
        .map(|s| (*s).to_string())
        .collect();

    PresetDiff {
        newly_shown,
        newly_hidden,
        newly_spilled,
        recovered_from_spill,
        zone_changed,
    }
}

pub fn find_slot<'a>(
    plan: &'a SpillPlan,
    strip_id: &str,
) -> Result<&'a SpillSlot, MixerSpillError> {
    plan.visible_slots
        .iter()
        .find(|slot| slot.strip_id == strip_id)
        .ok_or_else(|| MixerSpillError::StripNotFound {
            strip_id: strip_id.to_string(),
        })
}

#[cfg(test)]
mod tests;
