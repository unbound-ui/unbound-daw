use serde::{Deserialize, Serialize};

use crate::workspace_perspective::{
    ActiveStudioSlotId, DefaultPerspectiveRegistry, PerspectiveRegistryPort,
};

use super::tier::ViewportTier;

pub const WORKSPACE_TOTAL_PRIMITIVE_CEILING: usize = 2400;
pub const NAV_CHROME_PRIMITIVE_CEILING: usize = 420;
pub const OVERLAY_PRIMITIVE_CEILING: usize = 380;
pub const ACTIVE_STUDIO_PRIMITIVE_CEILING: usize = 1600;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct StudioSlotViewportBudget {
    pub tier: ViewportTier,
    pub active_slot: ActiveStudioSlotId,
    pub nav_chrome_budget: usize,
    pub overlay_budget: usize,
    pub active_studio_budget: usize,
    pub total_budget: usize,
}

impl StudioSlotViewportBudget {
    #[must_use]
    pub const fn slot_budget(&self, slot: ActiveStudioSlotId) -> usize {
        if slot as u16 == self.active_slot as u16 {
            self.active_studio_budget
        } else {
            0
        }
    }

    #[must_use]
    pub const fn is_within_hard_ceiling(&self) -> bool {
        self.nav_chrome_budget <= NAV_CHROME_PRIMITIVE_CEILING
            && self.overlay_budget <= OVERLAY_PRIMITIVE_CEILING
            && self.active_studio_budget <= ACTIVE_STUDIO_PRIMITIVE_CEILING
            && self.nav_chrome_budget + self.overlay_budget + self.active_studio_budget
                <= WORKSPACE_TOTAL_PRIMITIVE_CEILING
            && self.total_budget <= WORKSPACE_TOTAL_PRIMITIVE_CEILING
    }
}

#[must_use]
pub fn allocate_slot_viewport_budget(
    tier: ViewportTier,
    active_slot: ActiveStudioSlotId,
) -> StudioSlotViewportBudget {
    let reg = DefaultPerspectiveRegistry;
    let desc = reg.studio_descriptor(active_slot);

    let nav_chrome_budget = match tier {
        ViewportTier::CompactNarrow => 320,
        ViewportTier::StandardDesktop => 380,
        ViewportTier::UltrawideOr4k => NAV_CHROME_PRIMITIVE_CEILING,
    };

    let overlay_budget = match tier {
        ViewportTier::CompactNarrow => 320,
        ViewportTier::StandardDesktop => 360,
        ViewportTier::UltrawideOr4k => OVERLAY_PRIMITIVE_CEILING,
    };

    let tier_cap = match tier {
        ViewportTier::CompactNarrow => 1280,
        ViewportTier::StandardDesktop => 1480,
        ViewportTier::UltrawideOr4k => ACTIVE_STUDIO_PRIMITIVE_CEILING,
    };

    let remaining = WORKSPACE_TOTAL_PRIMITIVE_CEILING
        .saturating_sub(nav_chrome_budget)
        .saturating_sub(overlay_budget);
    let active_studio_budget = desc
        .suggested_budget_primitives
        .min(tier_cap)
        .min(ACTIVE_STUDIO_PRIMITIVE_CEILING)
        .min(remaining);

    let total_budget = nav_chrome_budget + overlay_budget + active_studio_budget;

    StudioSlotViewportBudget {
        tier,
        active_slot,
        nav_chrome_budget,
        overlay_budget,
        active_studio_budget,
        total_budget,
    }
}
