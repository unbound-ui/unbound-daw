use std::collections::BTreeMap;

use super::guard::DegradationTier;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CanvasRole {
    Timeline,
    PianoRoll,
    Spectrum,
    Meters,
    Minimap,
}

impl CanvasRole {
    pub const ALL: [Self; 5] = [
        Self::Timeline,
        Self::PianoRoll,
        Self::Spectrum,
        Self::Meters,
        Self::Minimap,
    ];

    pub const fn default_weight(self) -> u32 {
        match self {
            Self::Timeline => 40,
            Self::PianoRoll => 30,
            Self::Spectrum => 12,
            Self::Meters => 10,
            Self::Minimap => 8,
        }
    }

    pub const fn display_name(self) -> &'static str {
        match self {
            Self::Timeline => "时间轴",
            Self::PianoRoll => "钢琴卷帘",
            Self::Spectrum => "频谱仪",
            Self::Meters => "电平表",
            Self::Minimap => "缩略图",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ProtectedElement {
    Playhead,
    SelectionBox,
    DragPreview,
    RulerMajorTicks,
}

impl ProtectedElement {
    pub const ALL: [Self; 4] = [
        Self::Playhead,
        Self::SelectionBox,
        Self::DragPreview,
        Self::RulerMajorTicks,
    ];

    pub const fn display_name(self) -> &'static str {
        match self {
            Self::Playhead => "播放头",
            Self::SelectionBox => "选区框",
            Self::DragPreview => "拖拽预览",
            Self::RulerMajorTicks => "标尺主刻度",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ProtectedQuota {
    pub playhead: u32,
    pub selection_box: u32,
    pub drag_preview: u32,
    pub ruler_major_ticks: u32,
}

impl ProtectedQuota {
    pub const fn standard_interactive() -> Self {
        Self {
            playhead: 16,
            selection_box: 48,
            drag_preview: 48,
            ruler_major_ticks: 64,
        }
    }

    pub const fn none() -> Self {
        Self {
            playhead: 0,
            selection_box: 0,
            drag_preview: 0,
            ruler_major_ticks: 0,
        }
    }

    pub const fn total(&self) -> u32 {
        self.playhead
            .saturating_add(self.selection_box)
            .saturating_add(self.drag_preview)
            .saturating_add(self.ruler_major_ticks)
    }

    pub const fn quota_for(&self, element: ProtectedElement) -> u32 {
        match element {
            ProtectedElement::Playhead => self.playhead,
            ProtectedElement::SelectionBox => self.selection_box,
            ProtectedElement::DragPreview => self.drag_preview,
            ProtectedElement::RulerMajorTicks => self.ruler_major_ticks,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CanvasDemand {
    pub role: CanvasRole,
    pub visible: bool,
    pub focused: bool,
    pub requested_primitives: u32,
    pub protected_elements: ProtectedQuota,
}

impl CanvasDemand {
    pub const fn new(
        role: CanvasRole,
        visible: bool,
        focused: bool,
        requested_primitives: u32,
        protected_elements: ProtectedQuota,
    ) -> Self {
        Self {
            role,
            visible,
            focused,
            requested_primitives,
            protected_elements,
        }
    }

    pub const fn effective_requested_content(&self) -> u32 {
        self.requested_primitives
            .saturating_sub(self.protected_elements.total())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CanvasAllocation {
    pub role: CanvasRole,
    pub total_quota: u32,
    pub protected_quota: ProtectedQuota,
    pub content_quota: u32,
    pub trimmed_primitives: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CanvasAllocationPlan {
    pub global_budget: u32,
    pub total_allocated: u32,
    pub total_protected: u32,
    pub total_content: u32,
    pub allocations: BTreeMap<CanvasRole, CanvasAllocation>,
}

impl CanvasAllocationPlan {
    pub fn allocation_for(&self, role: CanvasRole) -> Option<&CanvasAllocation> {
        self.allocations.get(&role)
    }

    pub fn protected_retention_ratio(&self, demands: &[CanvasDemand]) -> f32 {
        let mut required: u64 = 0;
        let mut granted: u64 = 0;
        for demand in demands {
            if !demand.visible {
                continue;
            }
            let req = u64::from(demand.protected_elements.total());
            required = required.saturating_add(req);
            if let Some(alloc) = self.allocations.get(&demand.role) {
                granted = granted.saturating_add(u64::from(alloc.protected_quota.total()).min(req));
            }
        }
        if required == 0 {
            1.0
        } else {
            (granted as f64 / required as f64) as f32
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CanvasBudgetAllocator {
    base_weights: BTreeMap<CanvasRole, u32>,
    focus_boost_multiplier: u32,
}

impl Default for CanvasBudgetAllocator {
    fn default() -> Self {
        Self::new()
    }
}

impl CanvasBudgetAllocator {
    pub fn new() -> Self {
        let mut base_weights = BTreeMap::new();
        for role in CanvasRole::ALL {
            base_weights.insert(role, role.default_weight());
        }
        Self {
            base_weights,
            focus_boost_multiplier: 2,
        }
    }

    pub fn with_weights(
        base_weights: BTreeMap<CanvasRole, u32>,
        focus_boost_multiplier: u32,
    ) -> Self {
        let mut normalized = BTreeMap::new();
        for role in CanvasRole::ALL {
            let weight = base_weights
                .get(&role)
                .copied()
                .unwrap_or_else(|| role.default_weight())
                .max(1);
            normalized.insert(role, weight);
        }
        Self {
            base_weights: normalized,
            focus_boost_multiplier: focus_boost_multiplier.max(1),
        }
    }

    pub fn effective_weight(&self, role: CanvasRole, focused: bool) -> u32 {
        let base = self
            .base_weights
            .get(&role)
            .copied()
            .unwrap_or_else(|| role.default_weight())
            .max(1);
        if focused {
            base.saturating_mul(self.focus_boost_multiplier)
        } else {
            base
        }
    }

    pub fn allocate(
        &self,
        global_budget: u32,
        tier: DegradationTier,
        demands: &[CanvasDemand],
    ) -> CanvasAllocationPlan {
        let mut deduped: BTreeMap<CanvasRole, CanvasDemand> = BTreeMap::new();
        for &demand in demands {
            deduped.insert(demand.role, demand);
        }

        let mut total_protected: u32 = 0;
        for demand in deduped.values() {
            if demand.visible {
                total_protected = total_protected.saturating_add(demand.protected_elements.total());
            }
        }

        let raw_content_pool = global_budget.saturating_sub(total_protected);
        let scaled_content_pool = tier.scale_content_budget(raw_content_pool);
        let content_pool = scaled_content_pool.min(raw_content_pool);

        let mut content_granted: BTreeMap<CanvasRole, u32> = BTreeMap::new();
        let mut remaining_demand: BTreeMap<CanvasRole, u32> = BTreeMap::new();
        for (&role, demand) in &deduped {
            if demand.visible {
                content_granted.insert(role, 0);
                remaining_demand.insert(role, demand.effective_requested_content());
            }
        }

        let mut remaining_pool = content_pool;
        for _ in 0..CanvasRole::ALL.len() {
            if remaining_pool == 0 {
                break;
            }
            let mut active_weight_sum: u64 = 0;
            for (&role, &need) in &remaining_demand {
                if need > 0 {
                    let focused = deduped.get(&role).is_some_and(|d| d.focused);
                    active_weight_sum = active_weight_sum
                        .saturating_add(u64::from(self.effective_weight(role, focused)));
                }
            }
            if active_weight_sum == 0 {
                break;
            }

            let mut distributed_this_round: u32 = 0;
            let snapshot_pool = remaining_pool;
            for (&role, need) in &mut remaining_demand {
                if *need == 0 || remaining_pool == 0 {
                    continue;
                }
                let focused = deduped.get(&role).is_some_and(|d| d.focused);
                let weight = u64::from(self.effective_weight(role, focused));
                let share =
                    ((u64::from(snapshot_pool).saturating_mul(weight)) / active_weight_sum) as u32;
                let grant = share.min(*need).min(remaining_pool);
                if grant > 0 {
                    if let Some(entry) = content_granted.get_mut(&role) {
                        *entry = entry.saturating_add(grant);
                    }
                    *need = need.saturating_sub(grant);
                    remaining_pool = remaining_pool.saturating_sub(grant);
                    distributed_this_round = distributed_this_round.saturating_add(grant);
                }
            }

            if distributed_this_round == 0 {
                for (&role, need) in &mut remaining_demand {
                    if *need > 0 && remaining_pool > 0 {
                        if let Some(entry) = content_granted.get_mut(&role) {
                            *entry = entry.saturating_add(1);
                        }
                        *need = need.saturating_sub(1);
                        remaining_pool = remaining_pool.saturating_sub(1);
                    }
                }
                break;
            }
        }

        let mut allocations = BTreeMap::new();
        let mut total_allocated: u32 = 0;
        let mut total_content: u32 = 0;

        for (&role, demand) in &deduped {
            if !demand.visible {
                allocations.insert(
                    role,
                    CanvasAllocation {
                        role,
                        total_quota: 0,
                        protected_quota: ProtectedQuota::none(),
                        content_quota: 0,
                        trimmed_primitives: 0,
                    },
                );
                continue;
            }
            let protected = demand.protected_elements;
            let content = content_granted.get(&role).copied().unwrap_or(0);
            let total = protected.total().saturating_add(content);
            let requested = demand.requested_primitives.max(protected.total());
            let trimmed = requested.saturating_sub(total);

            total_allocated = total_allocated.saturating_add(total);
            total_content = total_content.saturating_add(content);
            allocations.insert(
                role,
                CanvasAllocation {
                    role,
                    total_quota: total,
                    protected_quota: protected,
                    content_quota: content,
                    trimmed_primitives: trimmed,
                },
            );
        }

        CanvasAllocationPlan {
            global_budget,
            total_allocated,
            total_protected,
            total_content,
            allocations,
        }
    }
}
