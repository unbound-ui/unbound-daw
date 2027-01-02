use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, PartialEq)]
pub enum CompactRackError {
    EmptyIdentifier {
        field: &'static str,
    },
    InvalidDimension {
        field: &'static str,
        value: f64,
    },
    InvalidScaleFactor(f64),
    InvalidHeightBounds {
        min: f64,
        max: f64,
    },
    DuplicateSectionId(String),
    DuplicateSlotId(String),
    DuplicateProfileId(String),
    UnknownSection(String),
    UnknownSlot(String),
    UnknownProfile(String),
    EmptyLayout,
    SlotOverflow {
        section_id: String,
        count: usize,
        max: usize,
    },
    CollapseLocked {
        section_id: String,
    },
    ViewportTooSmall {
        available: f64,
        required: f64,
    },
}

impl fmt::Display for CompactRackError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyIdentifier { field } => {
                write!(f, "字段“{}”不能为空标识", field)
            }
            Self::InvalidDimension { field, value } => {
                write!(f, "尺寸字段“{}”非法：{}（必须为有限非负数）", field, value)
            }
            Self::InvalidScaleFactor(scale) => {
                write!(f, "缩放倍率非法：{}（必须为有限正数）", scale)
            }
            Self::InvalidHeightBounds { min, max } => {
                write!(f, "分区高度边界非法：最小值 {} 大于最大值 {}", min, max)
            }
            Self::DuplicateSectionId(id) => {
                write!(f, "存在重复的机架分区标识：{}", id)
            }
            Self::DuplicateSlotId(id) => {
                write!(f, "存在重复的槽位标识：{}", id)
            }
            Self::DuplicateProfileId(id) => {
                write!(f, "存在重复的布局配置标识：{}", id)
            }
            Self::UnknownSection(id) => {
                write!(f, "未找到指定的机架分区：{}", id)
            }
            Self::UnknownSlot(id) => {
                write!(f, "未找到指定的槽位：{}", id)
            }
            Self::UnknownProfile(id) => {
                write!(f, "未找到指定的布局配置：{}", id)
            }
            Self::EmptyLayout => {
                write!(f, "机架布局至少需要包含一个分区")
            }
            Self::SlotOverflow {
                section_id,
                count,
                max,
            } => {
                write!(
                    f,
                    "分区“{}”槽位数量超出上限：当前 {}，最大允许 {}",
                    section_id, count, max
                )
            }
            Self::CollapseLocked { section_id } => {
                write!(f, "分区“{}”已锁定展开，不允许折叠", section_id)
            }
            Self::ViewportTooSmall {
                available,
                required,
            } => {
                write!(
                    f,
                    "视口可用高度不足：当前 {} 像素，最小需要 {} 像素",
                    available, required
                )
            }
        }
    }
}

impl Error for CompactRackError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RackDensityTier {
    UltraCompact,
    Compact,
    Standard,
}

impl RackDensityTier {
    pub fn min_strip_width(self) -> f64 {
        match self {
            Self::UltraCompact => 56.0,
            Self::Compact => 76.0,
            Self::Standard => 104.0,
        }
    }

    pub fn default_header_height(self) -> f64 {
        match self {
            Self::UltraCompact => 16.0,
            Self::Compact => 20.0,
            Self::Standard => 24.0,
        }
    }

    pub fn default_slot_height(self) -> f64 {
        match self {
            Self::UltraCompact => 16.0,
            Self::Compact => 20.0,
            Self::Standard => 24.0,
        }
    }

    pub fn default_gap(self) -> f64 {
        match self {
            Self::UltraCompact => 2.0,
            Self::Compact => 3.0,
            Self::Standard => 4.0,
        }
    }

    pub fn scale_multiplier(self) -> f64 {
        match self {
            Self::UltraCompact => 0.8,
            Self::Compact => 1.0,
            Self::Standard => 1.2,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SectionKind {
    InputTrim,
    InsertChain,
    EqPreview,
    SendRack,
    Dynamics,
    PanAndMute,
    FaderAndMeter,
    RoutingFooter,
    Custom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CollapseState {
    Expanded,
    Collapsed,
    MinimizedHeaderOnly,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SectionPinMode {
    Unpinned,
    PinnedTop,
    PinnedBottom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum OverflowPolicy {
    ScrollVertical,
    FoldLowPriority,
    TruncateWithBadge,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CollapsePreset {
    AllExpanded,
    CompactPerformance,
    MixingFocus,
    HeaderOverview,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RackSectionSpec {
    pub id: String,
    pub title: String,
    pub kind: SectionKind,
    pub priority: u8,
    pub collapsible: bool,
    pub pin_mode: SectionPinMode,
    pub min_height_px: f64,
    pub default_height_px: f64,
    pub max_height_px: f64,
    pub header_height_px: f64,
    pub max_slots: usize,
    pub slot_height_px: f64,
    pub slot_gap_px: f64,
    pub default_collapse: CollapseState,
}

impl RackSectionSpec {
    pub fn validate(&self) -> Result<(), CompactRackError> {
        ensure_non_empty("section.id", &self.id)?;
        ensure_non_empty("section.title", &self.title)?;
        ensure_non_negative("section.min_height_px", self.min_height_px)?;
        ensure_non_negative("section.default_height_px", self.default_height_px)?;
        ensure_non_negative("section.max_height_px", self.max_height_px)?;
        ensure_non_negative("section.header_height_px", self.header_height_px)?;
        ensure_non_negative("section.slot_height_px", self.slot_height_px)?;
        ensure_non_negative("section.slot_gap_px", self.slot_gap_px)?;
        if self.min_height_px > self.max_height_px {
            return Err(CompactRackError::InvalidHeightBounds {
                min: self.min_height_px,
                max: self.max_height_px,
            });
        }
        Ok(())
    }

    pub fn effective_collapse(&self, requested: Option<CollapseState>) -> CollapseState {
        let state = requested.unwrap_or(self.default_collapse);
        if !self.collapsible {
            CollapseState::Expanded
        } else {
            state
        }
    }

    pub fn body_height_for_slots(&self, slot_count: usize, scale: f64) -> f64 {
        let clamped_slots = slot_count.min(self.max_slots);
        let raw = if clamped_slots > 0 {
            let slots_h = (clamped_slots as f64) * self.slot_height_px;
            let gaps_h = ((clamped_slots.saturating_sub(1)) as f64) * self.slot_gap_px;
            (slots_h + gaps_h).max(self.min_height_px)
        } else {
            self.default_height_px
        };
        let bounded = raw.clamp(self.min_height_px, self.max_height_px);
        bounded * scale
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RackSlotSpec {
    pub id: String,
    pub label: String,
    pub bypassed: bool,
    pub active: bool,
    pub pinned: bool,
    pub preferred_height_px: Option<f64>,
}

impl RackSlotSpec {
    pub fn validate(&self) -> Result<(), CompactRackError> {
        ensure_non_empty("slot.id", &self.id)?;
        ensure_non_empty("slot.label", &self.label)?;
        if let Some(h) = self.preferred_height_px {
            ensure_non_negative("slot.preferred_height_px", h)?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RackSectionState {
    pub collapse: CollapseState,
    pub slots: Vec<RackSlotSpec>,
    pub scroll_offset_px: f64,
}

impl Default for RackSectionState {
    fn default() -> Self {
        Self {
            collapse: CollapseState::Expanded,
            slots: Vec::new(),
            scroll_offset_px: 0.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RackStripProfile {
    pub profile_id: String,
    pub name: String,
    pub density: RackDensityTier,
    pub strip_width_px: f64,
    pub outer_padding_px: f64,
    pub section_gap_px: f64,
    pub overflow_policy: OverflowPolicy,
    pub auto_fold_threshold_px: f64,
    pub sections: BTreeMap<String, RackSectionSpec>,
    pub section_order: Vec<String>,
}

impl RackStripProfile {
    pub fn new(
        profile_id: impl Into<String>,
        name: impl Into<String>,
        density: RackDensityTier,
    ) -> Self {
        Self {
            profile_id: profile_id.into(),
            name: name.into(),
            density,
            strip_width_px: density.min_strip_width(),
            outer_padding_px: density.default_gap(),
            section_gap_px: density.default_gap(),
            overflow_policy: OverflowPolicy::FoldLowPriority,
            auto_fold_threshold_px: 420.0,
            sections: BTreeMap::new(),
            section_order: Vec::new(),
        }
    }

    pub fn add_section(&mut self, spec: RackSectionSpec) -> Result<(), CompactRackError> {
        spec.validate()?;
        if self.sections.contains_key(&spec.id) {
            return Err(CompactRackError::DuplicateSectionId(spec.id));
        }
        let id = spec.id.clone();
        self.sections.insert(id.clone(), spec);
        self.section_order.push(id);
        Ok(())
    }

    pub fn validate(&self) -> Result<(), CompactRackError> {
        ensure_non_empty("profile.profile_id", &self.profile_id)?;
        ensure_non_empty("profile.name", &self.name)?;
        ensure_non_negative("profile.strip_width_px", self.strip_width_px)?;
        ensure_non_negative("profile.outer_padding_px", self.outer_padding_px)?;
        ensure_non_negative("profile.section_gap_px", self.section_gap_px)?;
        ensure_non_negative(
            "profile.auto_fold_threshold_px",
            self.auto_fold_threshold_px,
        )?;
        if self.sections.is_empty() || self.section_order.is_empty() {
            return Err(CompactRackError::EmptyLayout);
        }
        let mut seen = BTreeSet::new();
        for id in &self.section_order {
            if !self.sections.contains_key(id) {
                return Err(CompactRackError::UnknownSection(id.clone()));
            }
            if !seen.insert(id.clone()) {
                return Err(CompactRackError::DuplicateSectionId(id.clone()));
            }
        }
        for spec in self.sections.values() {
            spec.validate()?;
        }
        Ok(())
    }

    pub fn ordered_sections(&self) -> Vec<&RackSectionSpec> {
        let mut top = Vec::new();
        let mut middle = Vec::new();
        let mut bottom = Vec::new();
        for id in &self.section_order {
            if let Some(spec) = self.sections.get(id) {
                match spec.pin_mode {
                    SectionPinMode::PinnedTop => top.push(spec),
                    SectionPinMode::Unpinned => middle.push(spec),
                    SectionPinMode::PinnedBottom => bottom.push(spec),
                }
            }
        }
        top.extend(middle);
        top.extend(bottom);
        top
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CompactRackLayoutRequest {
    pub strip_id: String,
    pub profile_id: String,
    pub viewport_height_px: f64,
    pub viewport_width_px: Option<f64>,
    pub dpi_scale: f64,
    pub states: BTreeMap<String, RackSectionState>,
}

impl CompactRackLayoutRequest {
    pub fn validate(&self) -> Result<(), CompactRackError> {
        ensure_non_empty("request.strip_id", &self.strip_id)?;
        ensure_non_empty("request.profile_id", &self.profile_id)?;
        ensure_non_negative("request.viewport_height_px", self.viewport_height_px)?;
        if let Some(w) = self.viewport_width_px {
            ensure_non_negative("request.viewport_width_px", w)?;
        }
        if !self.dpi_scale.is_finite() || self.dpi_scale <= 0.0 {
            return Err(CompactRackError::InvalidScaleFactor(self.dpi_scale));
        }
        for state in self.states.values() {
            ensure_non_negative("state.scroll_offset_px", state.scroll_offset_px)?;
            let mut slot_ids = BTreeSet::new();
            for slot in &state.slots {
                slot.validate()?;
                if !slot_ids.insert(slot.id.clone()) {
                    return Err(CompactRackError::DuplicateSlotId(slot.id.clone()));
                }
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LayoutRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl LayoutRect {
    pub fn right(self) -> f64 {
        self.x + self.width
    }

    pub fn bottom(self) -> f64 {
        self.y + self.height
    }

    pub fn contains_point(self, px: f64, py: f64) -> bool {
        px >= self.x && px <= self.right() && py >= self.y && py <= self.bottom()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ComputedSlotLayout {
    pub slot_id: String,
    pub label: String,
    pub rect: LayoutRect,
    pub visible: bool,
    pub bypassed: bool,
    pub active: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ComputedSectionLayout {
    pub section_id: String,
    pub title: String,
    pub kind: SectionKind,
    pub collapse: CollapseState,
    pub pin_mode: SectionPinMode,
    pub auto_folded: bool,
    pub header_rect: LayoutRect,
    pub body_rect: Option<LayoutRect>,
    pub total_rect: LayoutRect,
    pub slots: Vec<ComputedSlotLayout>,
    pub hidden_slot_count: usize,
    pub content_height_px: f64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HitTarget {
    SectionHeader(String),
    Slot { section_id: String, slot_id: String },
    SectionBody(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CollapseSummary {
    pub total_sections: usize,
    pub expanded_count: usize,
    pub collapsed_count: usize,
    pub minimized_count: usize,
    pub auto_folded_count: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CompactRackLayoutResult {
    pub strip_id: String,
    pub profile_id: String,
    pub density: RackDensityTier,
    pub strip_width_px: f64,
    pub content_total_height_px: f64,
    pub viewport_height_px: f64,
    pub overflow_px: f64,
    pub scroll_enabled: bool,
    pub auto_folded_sections: BTreeSet<String>,
    pub hidden_sections: BTreeSet<String>,
    pub sections: Vec<ComputedSectionLayout>,
    pub slot_index: BTreeMap<String, (String, usize)>,
}

impl CompactRackLayoutResult {
    pub fn find_section(&self, section_id: &str) -> Option<&ComputedSectionLayout> {
        self.sections.iter().find(|s| s.section_id == section_id)
    }

    pub fn find_slot(&self, slot_id: &str) -> Option<&ComputedSlotLayout> {
        let (section_id, idx) = self.slot_index.get(slot_id)?;
        let section = self.find_section(section_id)?;
        section.slots.get(*idx)
    }

    pub fn hit_test(&self, px: f64, py: f64) -> Option<HitTarget> {
        for section in &self.sections {
            if section.header_rect.contains_point(px, py) {
                return Some(HitTarget::SectionHeader(section.section_id.clone()));
            }
            if let Some(body) = section.body_rect
                && body.contains_point(px, py)
            {
                for slot in &section.slots {
                    if slot.visible && slot.rect.contains_point(px, py) {
                        return Some(HitTarget::Slot {
                            section_id: section.section_id.clone(),
                            slot_id: slot.slot_id.clone(),
                        });
                    }
                }
                return Some(HitTarget::SectionBody(section.section_id.clone()));
            }
        }
        None
    }

    pub fn collapse_summary(&self) -> CollapseSummary {
        let mut expanded_count = 0;
        let mut collapsed_count = 0;
        let mut minimized_count = 0;
        let mut auto_folded_count = 0;
        for section in &self.sections {
            match section.collapse {
                CollapseState::Expanded => expanded_count += 1,
                CollapseState::Collapsed => collapsed_count += 1,
                CollapseState::MinimizedHeaderOnly => minimized_count += 1,
            }
            if section.auto_folded {
                auto_folded_count += 1;
            }
        }
        CollapseSummary {
            total_sections: self.sections.len(),
            expanded_count,
            collapsed_count,
            minimized_count,
            auto_folded_count,
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct CompactRackRegistry {
    profiles: BTreeMap<String, RackStripProfile>,
}

impl CompactRackRegistry {
    pub fn new() -> Self {
        Self {
            profiles: BTreeMap::new(),
        }
    }

    pub fn with_defaults() -> Result<Self, CompactRackError> {
        let mut registry = Self::new();
        registry.register_profile(default_compact_mixer_profile()?)?;
        registry.register_profile(default_ultra_compact_profile()?)?;
        Ok(registry)
    }

    pub fn register_profile(&mut self, profile: RackStripProfile) -> Result<(), CompactRackError> {
        profile.validate()?;
        if self.profiles.contains_key(&profile.profile_id) {
            return Err(CompactRackError::DuplicateProfileId(profile.profile_id));
        }
        self.profiles.insert(profile.profile_id.clone(), profile);
        Ok(())
    }

    pub fn get_profile(&self, profile_id: &str) -> Result<&RackStripProfile, CompactRackError> {
        self.profiles
            .get(profile_id)
            .ok_or_else(|| CompactRackError::UnknownProfile(profile_id.to_string()))
    }

    pub fn list_profile_ids(&self) -> Vec<String> {
        self.profiles.keys().cloned().collect()
    }

    pub fn remove_profile(
        &mut self,
        profile_id: &str,
    ) -> Result<RackStripProfile, CompactRackError> {
        self.profiles
            .remove(profile_id)
            .ok_or_else(|| CompactRackError::UnknownProfile(profile_id.to_string()))
    }

    pub fn toggle_section_collapse(
        &self,
        profile_id: &str,
        section_id: &str,
        states: &mut BTreeMap<String, RackSectionState>,
    ) -> Result<CollapseState, CompactRackError> {
        let profile = self.get_profile(profile_id)?;
        let spec = profile
            .sections
            .get(section_id)
            .ok_or_else(|| CompactRackError::UnknownSection(section_id.to_string()))?;
        if !spec.collapsible {
            return Err(CompactRackError::CollapseLocked {
                section_id: section_id.to_string(),
            });
        }
        let entry = states
            .entry(section_id.to_string())
            .or_insert_with(|| RackSectionState {
                collapse: spec.default_collapse,
                slots: Vec::new(),
                scroll_offset_px: 0.0,
            });
        let next = match entry.collapse {
            CollapseState::Expanded => CollapseState::Collapsed,
            CollapseState::Collapsed | CollapseState::MinimizedHeaderOnly => {
                CollapseState::Expanded
            }
        };
        entry.collapse = next;
        Ok(next)
    }

    pub fn apply_collapse_preset(
        &self,
        profile_id: &str,
        preset: CollapsePreset,
        states: &mut BTreeMap<String, RackSectionState>,
    ) -> Result<(), CompactRackError> {
        let profile = self.get_profile(profile_id)?;
        for spec in profile.sections.values() {
            let target = if !spec.collapsible {
                CollapseState::Expanded
            } else {
                match preset {
                    CollapsePreset::AllExpanded => CollapseState::Expanded,
                    CollapsePreset::HeaderOverview => CollapseState::MinimizedHeaderOnly,
                    CollapsePreset::CompactPerformance => match spec.kind {
                        SectionKind::FaderAndMeter
                        | SectionKind::PanAndMute
                        | SectionKind::RoutingFooter => CollapseState::Expanded,
                        _ => CollapseState::Collapsed,
                    },
                    CollapsePreset::MixingFocus => match spec.kind {
                        SectionKind::InsertChain
                        | SectionKind::SendRack
                        | SectionKind::PanAndMute
                        | SectionKind::FaderAndMeter => CollapseState::Expanded,
                        _ => CollapseState::Collapsed,
                    },
                }
            };
            let entry = states
                .entry(spec.id.clone())
                .or_insert_with(|| RackSectionState {
                    collapse: spec.default_collapse,
                    slots: Vec::new(),
                    scroll_offset_px: 0.0,
                });
            entry.collapse = target;
        }
        Ok(())
    }

    pub fn compute_layout(
        &self,
        req: &CompactRackLayoutRequest,
    ) -> Result<CompactRackLayoutResult, CompactRackError> {
        req.validate()?;
        let profile = self.get_profile(&req.profile_id)?;
        for sec_id in req.states.keys() {
            if !profile.sections.contains_key(sec_id) {
                return Err(CompactRackError::UnknownSection(sec_id.clone()));
            }
        }
        let ordered = profile.ordered_sections();
        let scale = req.dpi_scale;
        let pad = profile.outer_padding_px * scale;
        let gap = profile.section_gap_px * scale;
        let strip_width = req
            .viewport_width_px
            .map(|w| w.max(profile.strip_width_px * scale))
            .unwrap_or(profile.strip_width_px * scale);
        let inner_width = (strip_width - pad * 2.0).max(0.0);

        let mut effective_collapses = BTreeMap::new();
        for spec in &ordered {
            let state_opt = req.states.get(&spec.id);
            if let Some(st) = state_opt
                && st.slots.len() > spec.max_slots
                && spec.max_slots > 0
                && profile.overflow_policy != OverflowPolicy::TruncateWithBadge
            {
                return Err(CompactRackError::SlotOverflow {
                    section_id: spec.id.clone(),
                    count: st.slots.len(),
                    max: spec.max_slots,
                });
            }
            let collapse = spec.effective_collapse(state_opt.map(|s| s.collapse));
            effective_collapses.insert(spec.id.clone(), collapse);
        }

        let mut min_required_height = pad * 2.0;
        for (idx, spec) in ordered.iter().enumerate() {
            min_required_height += spec.header_height_px * scale;
            if idx + 1 < ordered.len() {
                min_required_height += gap;
            }
        }
        if req.viewport_height_px + 1e-6 < min_required_height {
            return Err(CompactRackError::ViewportTooSmall {
                available: req.viewport_height_px,
                required: min_required_height,
            });
        }

        let mut auto_folded_sections = BTreeSet::new();
        let mut total_needed =
            estimate_total_height(&ordered, &req.states, &effective_collapses, pad, gap, scale);
        if profile.overflow_policy == OverflowPolicy::FoldLowPriority
            && (total_needed > req.viewport_height_px
                || req.viewport_height_px <= profile.auto_fold_threshold_px * scale)
        {
            let mut candidates: Vec<&RackSectionSpec> = ordered
                .iter()
                .copied()
                .filter(|spec| {
                    spec.collapsible
                        && effective_collapses.get(&spec.id) == Some(&CollapseState::Expanded)
                })
                .collect();
            candidates.sort_by(|a, b| b.priority.cmp(&a.priority).then_with(|| a.id.cmp(&b.id)));
            for spec in candidates {
                if total_needed <= req.viewport_height_px {
                    break;
                }
                effective_collapses.insert(spec.id.clone(), CollapseState::Collapsed);
                auto_folded_sections.insert(spec.id.clone());
                total_needed = estimate_total_height(
                    &ordered,
                    &req.states,
                    &effective_collapses,
                    pad,
                    gap,
                    scale,
                );
            }
        }

        let mut cursor_y = pad;
        let mut sections = Vec::with_capacity(ordered.len());
        let mut hidden_sections = BTreeSet::new();
        let mut slot_index = BTreeMap::new();

        for (idx, spec) in ordered.iter().enumerate() {
            let collapse = effective_collapses
                .get(&spec.id)
                .copied()
                .unwrap_or(spec.default_collapse);
            let auto_folded = auto_folded_sections.contains(&spec.id);
            let header_h = spec.header_height_px * scale;
            let header_rect = LayoutRect {
                x: pad,
                y: cursor_y,
                width: inner_width,
                height: header_h,
            };

            let state_opt = req.states.get(&spec.id);
            let empty_slots: &[RackSlotSpec] = &[];
            let raw_slots = state_opt.map(|s| s.slots.as_slice()).unwrap_or(empty_slots);

            let (body_rect, computed_slots, hidden_slot_count, total_h, content_h) = match collapse
            {
                CollapseState::Expanded => {
                    let body_h = spec.body_height_for_slots(raw_slots.len(), scale);
                    let body_y = cursor_y + header_h;
                    let rect = LayoutRect {
                        x: pad,
                        y: body_y,
                        width: inner_width,
                        height: body_h,
                    };
                    let mut slot_y = body_y;
                    let mut computed = Vec::with_capacity(raw_slots.len());
                    let mut hidden = 0usize;
                    let max_visible = if spec.max_slots > 0 {
                        spec.max_slots
                    } else {
                        raw_slots.len()
                    };
                    let mut content_acc = 0.0;
                    for (slot_i, slot) in raw_slots.iter().enumerate() {
                        let h = slot.preferred_height_px.unwrap_or(spec.slot_height_px) * scale;
                        let visible = slot_i < max_visible;
                        if visible {
                            let s_rect = LayoutRect {
                                x: pad,
                                y: slot_y,
                                width: inner_width,
                                height: h,
                            };
                            slot_y += h + spec.slot_gap_px * scale;
                            content_acc += h;
                            if slot_i + 1 < max_visible && slot_i + 1 < raw_slots.len() {
                                content_acc += spec.slot_gap_px * scale;
                            }
                            slot_index.insert(slot.id.clone(), (spec.id.clone(), slot_i));
                            computed.push(ComputedSlotLayout {
                                slot_id: slot.id.clone(),
                                label: slot.label.clone(),
                                rect: s_rect,
                                visible: true,
                                bypassed: slot.bypassed,
                                active: slot.active,
                            });
                        } else {
                            hidden += 1;
                            slot_index.insert(slot.id.clone(), (spec.id.clone(), slot_i));
                            computed.push(ComputedSlotLayout {
                                slot_id: slot.id.clone(),
                                label: slot.label.clone(),
                                rect: LayoutRect {
                                    x: pad,
                                    y: body_y + body_h,
                                    width: inner_width,
                                    height: 0.0,
                                },
                                visible: false,
                                bypassed: slot.bypassed,
                                active: slot.active,
                            });
                        }
                    }
                    (Some(rect), computed, hidden, header_h + body_h, content_acc)
                }
                CollapseState::Collapsed | CollapseState::MinimizedHeaderOnly => {
                    hidden_sections.insert(spec.id.clone());
                    (None, Vec::new(), raw_slots.len(), header_h, 0.0)
                }
            };

            let total_rect = LayoutRect {
                x: pad,
                y: cursor_y,
                width: inner_width,
                height: total_h,
            };

            sections.push(ComputedSectionLayout {
                section_id: spec.id.clone(),
                title: spec.title.clone(),
                kind: spec.kind,
                collapse,
                pin_mode: spec.pin_mode,
                auto_folded,
                header_rect,
                body_rect,
                total_rect,
                slots: computed_slots,
                hidden_slot_count,
                content_height_px: content_h,
            });

            cursor_y += total_h;
            if idx + 1 < ordered.len() {
                cursor_y += gap;
            }
        }

        let content_total_height_px = cursor_y + pad;
        let overflow_px = (content_total_height_px - req.viewport_height_px).max(0.0);
        let scroll_enabled = overflow_px > 0.0;

        Ok(CompactRackLayoutResult {
            strip_id: req.strip_id.clone(),
            profile_id: profile.profile_id.clone(),
            density: profile.density,
            strip_width_px: strip_width,
            content_total_height_px,
            viewport_height_px: req.viewport_height_px,
            overflow_px,
            scroll_enabled,
            auto_folded_sections,
            hidden_sections,
            sections,
            slot_index,
        })
    }
}

pub fn default_compact_mixer_profile() -> Result<RackStripProfile, CompactRackError> {
    let mut profile = RackStripProfile::new(
        "compact-default",
        "紧凑混音机架默认视图",
        RackDensityTier::Compact,
    );
    profile.strip_width_px = 80.0;
    profile.outer_padding_px = 4.0;
    profile.section_gap_px = 3.0;
    profile.overflow_policy = OverflowPolicy::FoldLowPriority;
    profile.auto_fold_threshold_px = 380.0;

    let specs = vec![
        RackSectionSpec {
            id: "input_trim".to_string(),
            title: "输入增益".to_string(),
            kind: SectionKind::InputTrim,
            priority: 40,
            collapsible: true,
            pin_mode: SectionPinMode::PinnedTop,
            min_height_px: 28.0,
            default_height_px: 36.0,
            max_height_px: 48.0,
            header_height_px: 18.0,
            max_slots: 2,
            slot_height_px: 18.0,
            slot_gap_px: 2.0,
            default_collapse: CollapseState::Expanded,
        },
        RackSectionSpec {
            id: "inserts".to_string(),
            title: "插入效果".to_string(),
            kind: SectionKind::InsertChain,
            priority: 20,
            collapsible: true,
            pin_mode: SectionPinMode::Unpinned,
            min_height_px: 44.0,
            default_height_px: 88.0,
            max_height_px: 180.0,
            header_height_px: 20.0,
            max_slots: 8,
            slot_height_px: 20.0,
            slot_gap_px: 2.0,
            default_collapse: CollapseState::Expanded,
        },
        RackSectionSpec {
            id: "eq_preview".to_string(),
            title: "均衡缩略".to_string(),
            kind: SectionKind::EqPreview,
            priority: 60,
            collapsible: true,
            pin_mode: SectionPinMode::Unpinned,
            min_height_px: 36.0,
            default_height_px: 48.0,
            max_height_px: 64.0,
            header_height_px: 18.0,
            max_slots: 1,
            slot_height_px: 40.0,
            slot_gap_px: 2.0,
            default_collapse: CollapseState::Expanded,
        },
        RackSectionSpec {
            id: "sends".to_string(),
            title: "发送总线".to_string(),
            kind: SectionKind::SendRack,
            priority: 30,
            collapsible: true,
            pin_mode: SectionPinMode::Unpinned,
            min_height_px: 36.0,
            default_height_px: 64.0,
            max_height_px: 140.0,
            header_height_px: 20.0,
            max_slots: 6,
            slot_height_px: 18.0,
            slot_gap_px: 2.0,
            default_collapse: CollapseState::Expanded,
        },
        RackSectionSpec {
            id: "dynamics".to_string(),
            title: "动态处理".to_string(),
            kind: SectionKind::Dynamics,
            priority: 50,
            collapsible: true,
            pin_mode: SectionPinMode::Unpinned,
            min_height_px: 32.0,
            default_height_px: 44.0,
            max_height_px: 72.0,
            header_height_px: 18.0,
            max_slots: 2,
            slot_height_px: 20.0,
            slot_gap_px: 2.0,
            default_collapse: CollapseState::Collapsed,
        },
        RackSectionSpec {
            id: "pan_mute".to_string(),
            title: "声像与静音".to_string(),
            kind: SectionKind::PanAndMute,
            priority: 10,
            collapsible: false,
            pin_mode: SectionPinMode::Unpinned,
            min_height_px: 32.0,
            default_height_px: 36.0,
            max_height_px: 44.0,
            header_height_px: 18.0,
            max_slots: 2,
            slot_height_px: 16.0,
            slot_gap_px: 2.0,
            default_collapse: CollapseState::Expanded,
        },
        RackSectionSpec {
            id: "fader_meter".to_string(),
            title: "推子与电平".to_string(),
            kind: SectionKind::FaderAndMeter,
            priority: 5,
            collapsible: false,
            pin_mode: SectionPinMode::PinnedBottom,
            min_height_px: 96.0,
            default_height_px: 120.0,
            max_height_px: 180.0,
            header_height_px: 20.0,
            max_slots: 2,
            slot_height_px: 48.0,
            slot_gap_px: 2.0,
            default_collapse: CollapseState::Expanded,
        },
        RackSectionSpec {
            id: "routing_footer".to_string(),
            title: "路由出口".to_string(),
            kind: SectionKind::RoutingFooter,
            priority: 15,
            collapsible: false,
            pin_mode: SectionPinMode::PinnedBottom,
            min_height_px: 24.0,
            default_height_px: 28.0,
            max_height_px: 36.0,
            header_height_px: 16.0,
            max_slots: 1,
            slot_height_px: 24.0,
            slot_gap_px: 0.0,
            default_collapse: CollapseState::Expanded,
        },
    ];

    for spec in specs {
        profile.add_section(spec)?;
    }
    Ok(profile)
}

pub fn default_ultra_compact_profile() -> Result<RackStripProfile, CompactRackError> {
    let mut profile = RackStripProfile::new(
        "ultra-compact",
        "超紧凑混音机架视图",
        RackDensityTier::UltraCompact,
    );
    profile.strip_width_px = 56.0;
    profile.outer_padding_px = 2.0;
    profile.section_gap_px = 2.0;
    profile.overflow_policy = OverflowPolicy::FoldLowPriority;
    profile.auto_fold_threshold_px = 320.0;

    let specs = vec![
        RackSectionSpec {
            id: "inserts".to_string(),
            title: "插入".to_string(),
            kind: SectionKind::InsertChain,
            priority: 30,
            collapsible: true,
            pin_mode: SectionPinMode::Unpinned,
            min_height_px: 28.0,
            default_height_px: 48.0,
            max_height_px: 96.0,
            header_height_px: 16.0,
            max_slots: 6,
            slot_height_px: 16.0,
            slot_gap_px: 2.0,
            default_collapse: CollapseState::Expanded,
        },
        RackSectionSpec {
            id: "sends".to_string(),
            title: "发送".to_string(),
            kind: SectionKind::SendRack,
            priority: 40,
            collapsible: true,
            pin_mode: SectionPinMode::Unpinned,
            min_height_px: 24.0,
            default_height_px: 40.0,
            max_height_px: 80.0,
            header_height_px: 16.0,
            max_slots: 4,
            slot_height_px: 16.0,
            slot_gap_px: 2.0,
            default_collapse: CollapseState::Collapsed,
        },
        RackSectionSpec {
            id: "fader_meter".to_string(),
            title: "推子".to_string(),
            kind: SectionKind::FaderAndMeter,
            priority: 5,
            collapsible: false,
            pin_mode: SectionPinMode::PinnedBottom,
            min_height_px: 72.0,
            default_height_px: 96.0,
            max_height_px: 140.0,
            header_height_px: 16.0,
            max_slots: 1,
            slot_height_px: 72.0,
            slot_gap_px: 0.0,
            default_collapse: CollapseState::Expanded,
        },
    ];

    for spec in specs {
        profile.add_section(spec)?;
    }
    Ok(profile)
}

fn estimate_total_height(
    ordered: &[&RackSectionSpec],
    states: &BTreeMap<String, RackSectionState>,
    collapses: &BTreeMap<String, CollapseState>,
    pad: f64,
    gap: f64,
    scale: f64,
) -> f64 {
    let mut total = pad * 2.0;
    for (idx, spec) in ordered.iter().enumerate() {
        total += spec.header_height_px * scale;
        let collapse = collapses
            .get(&spec.id)
            .copied()
            .unwrap_or(spec.default_collapse);
        if collapse == CollapseState::Expanded {
            let slot_count = states.get(&spec.id).map(|s| s.slots.len()).unwrap_or(0);
            total += spec.body_height_for_slots(slot_count, scale);
        }
        if idx + 1 < ordered.len() {
            total += gap;
        }
    }
    total
}

fn ensure_non_empty(field: &'static str, value: &str) -> Result<(), CompactRackError> {
    if value.trim().is_empty() {
        Err(CompactRackError::EmptyIdentifier { field })
    } else {
        Ok(())
    }
}

fn ensure_non_negative(field: &'static str, value: f64) -> Result<(), CompactRackError> {
    if !value.is_finite() || value < 0.0 {
        Err(CompactRackError::InvalidDimension { field, value })
    } else {
        Ok(())
    }
}

#[cfg(test)]
mod tests;
