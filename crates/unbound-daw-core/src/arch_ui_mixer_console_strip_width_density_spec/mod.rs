use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum StripDensityTier {
    Compact,
    Standard,
    Wide,
    Master,
}

impl StripDensityTier {
    pub fn min_width_px(self) -> u32 {
        match self {
            StripDensityTier::Compact => 44,
            StripDensityTier::Standard => 68,
            StripDensityTier::Wide => 100,
            StripDensityTier::Master => 112,
        }
    }

    pub fn default_width_px(self) -> u32 {
        match self {
            StripDensityTier::Compact => 56,
            StripDensityTier::Standard => 84,
            StripDensityTier::Wide => 120,
            StripDensityTier::Master => 140,
        }
    }

    pub fn max_width_px(self) -> u32 {
        match self {
            StripDensityTier::Compact => 64,
            StripDensityTier::Standard => 96,
            StripDensityTier::Wide => 148,
            StripDensityTier::Master => 180,
        }
    }

    pub fn meter_columns(self) -> u8 {
        match self {
            StripDensityTier::Compact => 1,
            StripDensityTier::Standard => 2,
            StripDensityTier::Wide => 2,
            StripDensityTier::Master => 4,
        }
    }

    pub fn max_label_chars(self) -> usize {
        match self {
            StripDensityTier::Compact => 6,
            StripDensityTier::Standard => 12,
            StripDensityTier::Wide => 18,
            StripDensityTier::Master => 22,
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            StripDensityTier::Compact => "紧凑",
            StripDensityTier::Standard => "标准",
            StripDensityTier::Wide => "宽幅",
            StripDensityTier::Master => "主总线",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ChannelStripRole {
    Audio,
    Midi,
    Instrument,
    AuxBus,
    Vca,
    Master,
}

impl ChannelStripRole {
    pub fn is_master(self) -> bool {
        matches!(self, ChannelStripRole::Master)
    }

    pub fn priority_weight(self) -> u8 {
        match self {
            ChannelStripRole::Master => 100,
            ChannelStripRole::AuxBus => 70,
            ChannelStripRole::Vca => 65,
            ChannelStripRole::Instrument => 60,
            ChannelStripRole::Audio => 55,
            ChannelStripRole::Midi => 50,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum StripSectionKind {
    HeaderBadge,
    InputRouting,
    InsertSlots,
    SendKnobs,
    PanControl,
    MeterBridge,
    FaderWell,
    MuteSoloArm,
    OutputRouting,
    TrackLabel,
    DbReadout,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StripDensityError {
    InvalidViewportWidth(u32),
    InvalidDpiScale(u32),
    InvalidStripId(String),
    DuplicateStripId(String),
    MasterWidthExceedsViewport {
        master_width: u32,
        viewport_width: u32,
    },
    EmptyChannelList,
    InvalidGapWidth(u32),
    WidthBudgetOverflow,
    StripNotFound(String),
    InvalidHysteresisMargin(u32),
    InvalidCollapseThreshold {
        threshold_px: u32,
        max_allowed_px: u32,
    },
    InvalidScrollViewport(u32),
}

impl fmt::Display for StripDensityError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            StripDensityError::InvalidViewportWidth(w) => {
                write!(f, "视口宽度非法，必须位于 120 至 16384 像素之间: {w}")
            }
            StripDensityError::InvalidDpiScale(scale) => {
                write!(f, "缩放比例非法，必须位于 50% 至 400% 之间: {scale}%")
            }
            StripDensityError::InvalidStripId(id) => {
                write!(f, "通道条标识非法，不能为空或包含空白字符: {id}")
            }
            StripDensityError::DuplicateStripId(id) => {
                write!(f, "通道条标识重复: {id}")
            }
            StripDensityError::MasterWidthExceedsViewport {
                master_width,
                viewport_width,
            } => {
                write!(
                    f,
                    "主总线预留宽度 {master_width}px 超出视口可用宽度 {viewport_width}px"
                )
            }
            StripDensityError::EmptyChannelList => write!(f, "通道条列表不能为空"),
            StripDensityError::InvalidGapWidth(gap) => {
                write!(f, "通道条间距非法，不能超过 32 像素: {gap}")
            }
            StripDensityError::WidthBudgetOverflow => write!(f, "通道条宽度计算发生整数溢出"),
            StripDensityError::StripNotFound(id) => write!(f, "未找到指定的通道条: {id}"),
            StripDensityError::InvalidHysteresisMargin(margin) => {
                write!(f, "密度切换滞回边距非法，不能超过 40 像素: {margin}")
            }
            StripDensityError::InvalidCollapseThreshold {
                threshold_px,
                max_allowed_px,
            } => {
                write!(
                    f,
                    "自动折叠阈值 {threshold_px}px 超出允许上限 {max_allowed_px}px"
                )
            }
            StripDensityError::InvalidScrollViewport(w) => {
                write!(f, "滚动视窗宽度非法，必须大于 0 像素: {w}")
            }
        }
    }
}

impl Error for StripDensityError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DensitySpecConfig {
    pub viewport_width_px: u32,
    pub dpi_scale_percent: u32,
    pub min_gap_px: u32,
    pub pinned_master_width_px: u32,
    pub auto_collapse_threshold_px: u32,
    pub user_preferred_tier: Option<StripDensityTier>,
    pub hysteresis_margin_px: u32,
    pub allow_horizontal_scroll: bool,
}

impl Default for DensitySpecConfig {
    fn default() -> Self {
        Self {
            viewport_width_px: 1280,
            dpi_scale_percent: 100,
            min_gap_px: 4,
            pinned_master_width_px: 140,
            auto_collapse_threshold_px: 40,
            user_preferred_tier: None,
            hysteresis_margin_px: 6,
            allow_horizontal_scroll: true,
        }
    }
}

impl DensitySpecConfig {
    pub fn validate(&self) -> Result<(), StripDensityError> {
        if self.viewport_width_px < 120 || self.viewport_width_px > 16384 {
            return Err(StripDensityError::InvalidViewportWidth(
                self.viewport_width_px,
            ));
        }
        if self.dpi_scale_percent < 50 || self.dpi_scale_percent > 400 {
            return Err(StripDensityError::InvalidDpiScale(self.dpi_scale_percent));
        }
        if self.min_gap_px > 32 {
            return Err(StripDensityError::InvalidGapWidth(self.min_gap_px));
        }
        if self.hysteresis_margin_px > 40 {
            return Err(StripDensityError::InvalidHysteresisMargin(
                self.hysteresis_margin_px,
            ));
        }
        if self.auto_collapse_threshold_px > StripDensityTier::Standard.min_width_px() {
            return Err(StripDensityError::InvalidCollapseThreshold {
                threshold_px: self.auto_collapse_threshold_px,
                max_allowed_px: StripDensityTier::Standard.min_width_px(),
            });
        }
        if self.pinned_master_width_px >= self.viewport_width_px {
            return Err(StripDensityError::MasterWidthExceedsViewport {
                master_width: self.pinned_master_width_px,
                viewport_width: self.viewport_width_px,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChannelStripDescriptor {
    pub strip_id: String,
    pub role: ChannelStripRole,
    pub order_index: usize,
    pub locked_tier: Option<StripDensityTier>,
    pub collapsed: bool,
    pub active_insert_count: u8,
    pub active_send_count: u8,
    pub pinned: bool,
    pub label_text: String,
}

impl ChannelStripDescriptor {
    pub fn new(
        strip_id: impl Into<String>,
        role: ChannelStripRole,
        order_index: usize,
        label_text: impl Into<String>,
    ) -> Self {
        Self {
            strip_id: strip_id.into(),
            role,
            order_index,
            locked_tier: None,
            collapsed: false,
            active_insert_count: 0,
            active_send_count: 0,
            pinned: role.is_master(),
            label_text: label_text.into(),
        }
    }

    pub fn validate(&self) -> Result<(), StripDensityError> {
        if self.strip_id.is_empty() || self.strip_id.chars().any(char::is_whitespace) {
            return Err(StripDensityError::InvalidStripId(self.strip_id.clone()));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StripAllocation {
    pub strip_id: String,
    pub role: ChannelStripRole,
    pub resolved_tier: StripDensityTier,
    pub logical_width_px: u32,
    pub physical_width_px: u32,
    pub x_offset_px: u32,
    pub visible_sections: BTreeSet<StripSectionKind>,
    pub show_numeric_readout: bool,
    pub meter_columns: u8,
    pub truncate_label_chars: usize,
    pub clipped_by_viewport: bool,
    pub pinned: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConsoleStripLayoutPlan {
    pub active_tier: StripDensityTier,
    pub effective_viewport_px: u32,
    pub total_content_width_px: u32,
    pub master_reserved_px: u32,
    pub scrollable_overflow_px: u32,
    pub visible_strip_count: usize,
    pub collapsed_strip_count: usize,
    pub requires_horizontal_scroll: bool,
    pub allocations: Vec<StripAllocation>,
    pub tier_distribution: BTreeMap<StripDensityTier, usize>,
    pub section_visibility_summary: BTreeMap<StripSectionKind, usize>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DensityTransitionRecord {
    pub revision: u64,
    pub from_tier: Option<StripDensityTier>,
    pub to_tier: StripDensityTier,
    pub viewport_width_px: u32,
    pub per_strip_budget_px: u32,
}

pub fn logical_to_physical_px(
    logical_px: u32,
    dpi_scale_percent: u32,
) -> Result<u32, StripDensityError> {
    if dpi_scale_percent < 50 || dpi_scale_percent > 400 {
        return Err(StripDensityError::InvalidDpiScale(dpi_scale_percent));
    }
    let scaled = u64::from(logical_px)
        .checked_mul(u64::from(dpi_scale_percent))
        .and_then(|v| v.checked_add(50))
        .ok_or(StripDensityError::WidthBudgetOverflow)?;
    let rounded = scaled / 100;
    u32::try_from(rounded).map_err(|_| StripDensityError::WidthBudgetOverflow)
}

pub fn resolve_tier_with_hysteresis(
    per_strip_budget_px: u32,
    previous_tier: Option<StripDensityTier>,
    margin_px: u32,
) -> StripDensityTier {
    let standard_min = StripDensityTier::Standard.min_width_px();
    let wide_min = StripDensityTier::Wide.min_width_px();

    match previous_tier {
        Some(StripDensityTier::Compact) => {
            if per_strip_budget_px >= wide_min.saturating_add(margin_px) {
                StripDensityTier::Wide
            } else if per_strip_budget_px >= standard_min.saturating_add(margin_px) {
                StripDensityTier::Standard
            } else {
                StripDensityTier::Compact
            }
        }
        Some(StripDensityTier::Standard) => {
            if per_strip_budget_px >= wide_min.saturating_add(margin_px) {
                StripDensityTier::Wide
            } else if per_strip_budget_px < standard_min.saturating_sub(margin_px) {
                StripDensityTier::Compact
            } else {
                StripDensityTier::Standard
            }
        }
        Some(StripDensityTier::Wide) | Some(StripDensityTier::Master) => {
            if per_strip_budget_px < standard_min.saturating_sub(margin_px) {
                StripDensityTier::Compact
            } else if per_strip_budget_px < wide_min.saturating_sub(margin_px) {
                StripDensityTier::Standard
            } else {
                StripDensityTier::Wide
            }
        }
        None => {
            if per_strip_budget_px >= wide_min {
                StripDensityTier::Wide
            } else if per_strip_budget_px >= standard_min {
                StripDensityTier::Standard
            } else {
                StripDensityTier::Compact
            }
        }
    }
}

pub fn resolve_sections_for_tier(
    tier: StripDensityTier,
    role: ChannelStripRole,
    width_px: u32,
    has_inserts: bool,
    has_sends: bool,
) -> BTreeSet<StripSectionKind> {
    let mut sections = BTreeSet::new();
    sections.insert(StripSectionKind::HeaderBadge);
    sections.insert(StripSectionKind::MeterBridge);
    sections.insert(StripSectionKind::FaderWell);
    sections.insert(StripSectionKind::MuteSoloArm);
    sections.insert(StripSectionKind::TrackLabel);

    match tier {
        StripDensityTier::Compact => {
            if width_px >= 56 && role != ChannelStripRole::Vca {
                sections.insert(StripSectionKind::PanControl);
            }
        }
        StripDensityTier::Standard => {
            if role != ChannelStripRole::Vca {
                sections.insert(StripSectionKind::PanControl);
            }
            if has_inserts && width_px >= 76 {
                sections.insert(StripSectionKind::InsertSlots);
            }
            if has_sends && width_px >= 84 {
                sections.insert(StripSectionKind::SendKnobs);
            }
            if width_px >= 80 {
                sections.insert(StripSectionKind::DbReadout);
            }
        }
        StripDensityTier::Wide => {
            sections.insert(StripSectionKind::InputRouting);
            sections.insert(StripSectionKind::OutputRouting);
            sections.insert(StripSectionKind::DbReadout);
            if role != ChannelStripRole::Vca {
                sections.insert(StripSectionKind::PanControl);
            }
            if has_inserts || role.is_master() {
                sections.insert(StripSectionKind::InsertSlots);
            }
            if has_sends || role == ChannelStripRole::AuxBus {
                sections.insert(StripSectionKind::SendKnobs);
            }
        }
        StripDensityTier::Master => {
            sections.insert(StripSectionKind::InputRouting);
            sections.insert(StripSectionKind::InsertSlots);
            sections.insert(StripSectionKind::PanControl);
            sections.insert(StripSectionKind::OutputRouting);
            sections.insert(StripSectionKind::DbReadout);
            if has_sends {
                sections.insert(StripSectionKind::SendKnobs);
            }
        }
    }

    sections
}

pub fn estimate_max_visible_strips(
    viewport_width_px: u32,
    tier: StripDensityTier,
    gap_px: u32,
    master_reserved_px: u32,
) -> Result<usize, StripDensityError> {
    if viewport_width_px < 120 || viewport_width_px > 16384 {
        return Err(StripDensityError::InvalidViewportWidth(viewport_width_px));
    }
    if gap_px > 32 {
        return Err(StripDensityError::InvalidGapWidth(gap_px));
    }
    if master_reserved_px >= viewport_width_px {
        return Err(StripDensityError::MasterWidthExceedsViewport {
            master_width: master_reserved_px,
            viewport_width: viewport_width_px,
        });
    }
    let available = viewport_width_px.saturating_sub(master_reserved_px);
    let unit = tier
        .min_width_px()
        .checked_add(gap_px)
        .ok_or(StripDensityError::WidthBudgetOverflow)?;
    if unit == 0 {
        return Err(StripDensityError::WidthBudgetOverflow);
    }
    let numerator = available
        .checked_add(gap_px)
        .ok_or(StripDensityError::WidthBudgetOverflow)?;
    Ok((numerator / unit) as usize)
}

pub fn plan_layout(
    config: &DensitySpecConfig,
    strips: &[ChannelStripDescriptor],
    previous_tier: Option<StripDensityTier>,
) -> Result<ConsoleStripLayoutPlan, StripDensityError> {
    config.validate()?;
    if strips.is_empty() {
        return Err(StripDensityError::EmptyChannelList);
    }

    let mut seen_ids = BTreeSet::new();
    let mut sorted = Vec::with_capacity(strips.len());
    let mut has_master = false;
    for strip in strips {
        strip.validate()?;
        if !seen_ids.insert(strip.strip_id.as_str()) {
            return Err(StripDensityError::DuplicateStripId(strip.strip_id.clone()));
        }
        if strip.role.is_master() {
            has_master = true;
        }
        sorted.push(strip);
    }
    sorted.sort_by(|a, b| {
        a.role
            .is_master()
            .cmp(&b.role.is_master())
            .then_with(|| a.order_index.cmp(&b.order_index))
            .then_with(|| a.strip_id.cmp(&b.strip_id))
    });

    let master_reserved_px = if has_master {
        config.pinned_master_width_px
    } else {
        0
    };
    let effective_viewport_px = config.viewport_width_px.saturating_sub(master_reserved_px);

    let non_master_active_count = sorted
        .iter()
        .filter(|s| !s.role.is_master() && !s.collapsed)
        .count();

    let total_gaps = if non_master_active_count > 1 {
        u32::try_from(non_master_active_count - 1)
            .ok()
            .and_then(|n| n.checked_mul(config.min_gap_px))
            .ok_or(StripDensityError::WidthBudgetOverflow)?
    } else {
        0
    };

    let per_strip_budget = if non_master_active_count == 0 {
        StripDensityTier::Standard.default_width_px()
    } else {
        let usable = effective_viewport_px.saturating_sub(total_gaps);
        let denom = u32::try_from(non_master_active_count)
            .map_err(|_| StripDensityError::WidthBudgetOverflow)?;
        usable / denom
    };

    let active_tier = match config.user_preferred_tier {
        Some(tier) => {
            if tier == StripDensityTier::Master {
                StripDensityTier::Wide
            } else {
                tier
            }
        }
        None => resolve_tier_with_hysteresis(
            per_strip_budget,
            previous_tier,
            config.hysteresis_margin_px,
        ),
    };

    let mut allocations = Vec::with_capacity(sorted.len());
    let mut tier_distribution: BTreeMap<StripDensityTier, usize> = BTreeMap::new();
    let mut section_visibility_summary: BTreeMap<StripSectionKind, usize> = BTreeMap::new();
    let mut cursor_x = 0u32;
    let mut collapsed_strip_count = 0usize;
    let mut visible_strip_count = 0usize;

    for (idx, strip) in sorted.iter().enumerate() {
        let resolved_tier = if strip.role.is_master() {
            StripDensityTier::Master
        } else {
            match strip.locked_tier {
                Some(StripDensityTier::Master) => StripDensityTier::Wide,
                Some(locked) => locked,
                None => active_tier,
            }
        };

        let logical_width_px = if strip.collapsed && !strip.role.is_master() {
            collapsed_strip_count += 1;
            24
        } else if strip.role.is_master() {
            config.pinned_master_width_px.clamp(
                StripDensityTier::Master.min_width_px(),
                StripDensityTier::Master.max_width_px(),
            )
        } else if strip.locked_tier.is_some() {
            resolved_tier.default_width_px()
        } else if config.user_preferred_tier.is_some() {
            resolved_tier.default_width_px()
        } else {
            per_strip_budget.clamp(resolved_tier.min_width_px(), resolved_tier.max_width_px())
        };

        let physical_width_px = logical_to_physical_px(logical_width_px, config.dpi_scale_percent)?;
        let visible_sections = if strip.collapsed && !strip.role.is_master() {
            let mut mini = BTreeSet::new();
            mini.insert(StripSectionKind::HeaderBadge);
            mini.insert(StripSectionKind::TrackLabel);
            mini
        } else {
            resolve_sections_for_tier(
                resolved_tier,
                strip.role,
                logical_width_px,
                strip.active_insert_count > 0,
                strip.active_send_count > 0,
            )
        };

        for section in &visible_sections {
            *section_visibility_summary.entry(*section).or_insert(0) += 1;
        }
        *tier_distribution.entry(resolved_tier).or_insert(0) += 1;

        let x_offset_px = cursor_x;
        let end_x = cursor_x
            .checked_add(logical_width_px)
            .ok_or(StripDensityError::WidthBudgetOverflow)?;
        let clipped_by_viewport = !strip.role.is_master() && end_x > effective_viewport_px;
        if !clipped_by_viewport {
            visible_strip_count += 1;
        }

        let show_numeric_readout = visible_sections.contains(&StripSectionKind::DbReadout);
        let truncate_label_chars = if strip.collapsed && !strip.role.is_master() {
            3
        } else {
            resolved_tier.max_label_chars()
        };

        allocations.push(StripAllocation {
            strip_id: strip.strip_id.clone(),
            role: strip.role,
            resolved_tier,
            logical_width_px,
            physical_width_px,
            x_offset_px,
            visible_sections,
            show_numeric_readout,
            meter_columns: if strip.collapsed && !strip.role.is_master() {
                0
            } else {
                resolved_tier.meter_columns()
            },
            truncate_label_chars,
            clipped_by_viewport,
            pinned: strip.pinned || strip.role.is_master(),
        });

        cursor_x = end_x;
        if idx + 1 < sorted.len() {
            cursor_x = cursor_x
                .checked_add(config.min_gap_px)
                .ok_or(StripDensityError::WidthBudgetOverflow)?;
        }
    }

    let total_content_width_px = cursor_x;
    let scrollable_overflow_px = total_content_width_px.saturating_sub(config.viewport_width_px);
    let requires_horizontal_scroll = config.allow_horizontal_scroll && scrollable_overflow_px > 0;

    Ok(ConsoleStripLayoutPlan {
        active_tier,
        effective_viewport_px,
        total_content_width_px,
        master_reserved_px,
        scrollable_overflow_px,
        visible_strip_count,
        collapsed_strip_count,
        requires_horizontal_scroll,
        allocations,
        tier_distribution,
        section_visibility_summary,
    })
}

pub fn compute_scroll_viewport_slice(
    plan: &ConsoleStripLayoutPlan,
    scroll_x_px: u32,
    viewport_width_px: u32,
) -> Result<Vec<String>, StripDensityError> {
    if viewport_width_px == 0 {
        return Err(StripDensityError::InvalidScrollViewport(viewport_width_px));
    }
    let window_end = scroll_x_px
        .checked_add(viewport_width_px)
        .ok_or(StripDensityError::WidthBudgetOverflow)?;
    let mut result = Vec::new();
    for item in &plan.allocations {
        let item_end = item.x_offset_px.saturating_add(item.logical_width_px);
        let intersects = item_end > scroll_x_px && item.x_offset_px < window_end;
        if item.pinned || intersects {
            result.push(item.strip_id.clone());
        }
    }
    Ok(result)
}

#[derive(Debug, Clone)]
pub struct StripDensitySession {
    config: DensitySpecConfig,
    strips: BTreeMap<String, ChannelStripDescriptor>,
    last_tier: Option<StripDensityTier>,
    revision: u64,
    history: Vec<DensityTransitionRecord>,
}

impl StripDensitySession {
    pub fn new(config: DensitySpecConfig) -> Result<Self, StripDensityError> {
        config.validate()?;
        Ok(Self {
            config,
            strips: BTreeMap::new(),
            last_tier: None,
            revision: 0,
            history: Vec::new(),
        })
    }

    pub fn config(&self) -> &DensitySpecConfig {
        &self.config
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn last_tier(&self) -> Option<StripDensityTier> {
        self.last_tier
    }

    pub fn transition_history(&self) -> &[DensityTransitionRecord] {
        &self.history
    }

    pub fn register_strip(
        &mut self,
        strip: ChannelStripDescriptor,
    ) -> Result<(), StripDensityError> {
        strip.validate()?;
        if self.strips.contains_key(&strip.strip_id) {
            return Err(StripDensityError::DuplicateStripId(strip.strip_id));
        }
        self.strips.insert(strip.strip_id.clone(), strip);
        Ok(())
    }

    pub fn remove_strip(
        &mut self,
        strip_id: &str,
    ) -> Result<ChannelStripDescriptor, StripDensityError> {
        self.strips
            .remove(strip_id)
            .ok_or_else(|| StripDensityError::StripNotFound(strip_id.to_string()))
    }

    pub fn set_strip_locked_tier(
        &mut self,
        strip_id: &str,
        tier: Option<StripDensityTier>,
    ) -> Result<(), StripDensityError> {
        let entry = self
            .strips
            .get_mut(strip_id)
            .ok_or_else(|| StripDensityError::StripNotFound(strip_id.to_string()))?;
        entry.locked_tier = tier;
        Ok(())
    }

    pub fn set_strip_collapsed(
        &mut self,
        strip_id: &str,
        collapsed: bool,
    ) -> Result<(), StripDensityError> {
        let entry = self
            .strips
            .get_mut(strip_id)
            .ok_or_else(|| StripDensityError::StripNotFound(strip_id.to_string()))?;
        entry.collapsed = collapsed;
        Ok(())
    }

    pub fn set_strip_pinned(
        &mut self,
        strip_id: &str,
        pinned: bool,
    ) -> Result<(), StripDensityError> {
        let entry = self
            .strips
            .get_mut(strip_id)
            .ok_or_else(|| StripDensityError::StripNotFound(strip_id.to_string()))?;
        entry.pinned = pinned || entry.role.is_master();
        Ok(())
    }

    pub fn resize_viewport(
        &mut self,
        width_px: u32,
    ) -> Result<ConsoleStripLayoutPlan, StripDensityError> {
        let mut next = self.config.clone();
        next.viewport_width_px = width_px;
        next.validate()?;
        self.config = next;
        self.recompute()
    }

    pub fn recompute(&mut self) -> Result<ConsoleStripLayoutPlan, StripDensityError> {
        let list: Vec<ChannelStripDescriptor> = self.strips.values().cloned().collect();
        let plan = plan_layout(&self.config, &list, self.last_tier)?;
        self.revision = self.revision.saturating_add(1);
        if self.last_tier != Some(plan.active_tier) {
            let active_count = list
                .iter()
                .filter(|s| !s.role.is_master() && !s.collapsed)
                .count();
            let per_strip_budget_px = if active_count == 0 {
                StripDensityTier::Standard.default_width_px()
            } else {
                plan.effective_viewport_px / (active_count as u32)
            };
            self.history.push(DensityTransitionRecord {
                revision: self.revision,
                from_tier: self.last_tier,
                to_tier: plan.active_tier,
                viewport_width_px: self.config.viewport_width_px,
                per_strip_budget_px,
            });
            self.last_tier = Some(plan.active_tier);
        }
        Ok(plan)
    }

    pub fn snapshot_fingerprint(
        &self,
    ) -> BTreeMap<String, (ChannelStripRole, bool, bool, Option<StripDensityTier>)> {
        let mut out = BTreeMap::new();
        for (id, strip) in &self.strips {
            out.insert(
                id.clone(),
                (strip.role, strip.collapsed, strip.pinned, strip.locked_tier),
            );
        }
        out
    }
}

#[cfg(test)]
mod tests;
