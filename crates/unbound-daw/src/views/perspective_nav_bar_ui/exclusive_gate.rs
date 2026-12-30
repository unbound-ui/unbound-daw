use unbound_daw_core::adaptive_layout_solver::{
    NAV_CHROME_PRIMITIVE_CEILING, OVERLAY_PRIMITIVE_CEILING, StudioSlotViewportBudget,
    WORKSPACE_TOTAL_PRIMITIVE_CEILING,
};
use unbound_daw_core::workspace_perspective::ActiveStudioSlotId;
use unbound_ui::widgets::Draw2dCommand;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExclusiveGateAudit {
    pub active_slot: ActiveStudioSlotId,
    pub nav_chrome_primitives: usize,
    pub overlay_primitives: usize,
    pub active_studio_primitives: usize,
    pub combined_primitives: usize,
    pub within_hard_ceiling: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExclusiveDrawerRenderGate {
    active_slot: ActiveStudioSlotId,
    budget: StudioSlotViewportBudget,
}

impl ExclusiveDrawerRenderGate {
    #[must_use]
    pub const fn new(active_slot: ActiveStudioSlotId, budget: StudioSlotViewportBudget) -> Self {
        Self {
            active_slot,
            budget,
        }
    }

    #[must_use]
    pub const fn active_slot(&self) -> ActiveStudioSlotId {
        self.active_slot
    }

    #[must_use]
    pub const fn budget(&self) -> StudioSlotViewportBudget {
        self.budget
    }

    #[must_use]
    pub const fn should_render_slot(&self, slot: ActiveStudioSlotId) -> bool {
        slot as u16 == self.active_slot as u16
    }

    #[must_use]
    pub fn render_slot_guarded<F>(
        &self,
        slot: ActiveStudioSlotId,
        render_fn: F,
    ) -> Vec<Draw2dCommand>
    where
        F: FnOnce(usize) -> Vec<Draw2dCommand>,
    {
        if !self.should_render_slot(slot) {
            return Vec::new();
        }
        let mut cmds = render_fn(self.budget.active_studio_budget);
        cmds.truncate(self.budget.active_studio_budget);
        cmds
    }

    #[must_use]
    pub const fn slot_primitive_contribution(
        &self,
        slot: ActiveStudioSlotId,
        requested: usize,
    ) -> usize {
        if !self.should_render_slot(slot) {
            return 0;
        }
        if requested <= self.budget.active_studio_budget {
            requested
        } else {
            self.budget.active_studio_budget
        }
    }

    #[must_use]
    pub const fn audit_frame_total(
        &self,
        nav_chrome_primitives: usize,
        overlay_primitives: usize,
        active_studio_primitives: usize,
    ) -> ExclusiveGateAudit {
        let clamped_studio = if active_studio_primitives <= self.budget.active_studio_budget {
            active_studio_primitives
        } else {
            self.budget.active_studio_budget
        };
        let combined_primitives = nav_chrome_primitives + overlay_primitives + clamped_studio;
        let within_hard_ceiling = nav_chrome_primitives <= NAV_CHROME_PRIMITIVE_CEILING
            && overlay_primitives <= OVERLAY_PRIMITIVE_CEILING
            && clamped_studio <= self.budget.active_studio_budget
            && combined_primitives <= WORKSPACE_TOTAL_PRIMITIVE_CEILING;

        ExclusiveGateAudit {
            active_slot: self.active_slot,
            nav_chrome_primitives,
            overlay_primitives,
            active_studio_primitives: clamped_studio,
            combined_primitives,
            within_hard_ceiling,
        }
    }
}
