use unbound_daw_core::adaptive_layout_solver::{
    AdaptiveLayoutSolverPort, AdaptiveViewportInput, CommercialAdaptiveLayoutSolver,
    SolvedWorkspaceGrid, StudioSlotViewportBudget,
};
use unbound_daw_core::workspace_perspective::{
    ActiveStudioSlotId, CommercialPerspectiveId, DefaultPerspectiveRegistry, DrawerDomainId,
    WorkspacePerspectiveState,
};

use crate::views::studio_theme::ssot::DawThemeId;

#[derive(Debug, Clone, PartialEq)]
pub enum PerspectiveNavBarAction {
    SwitchPerspective(CommercialPerspectiveId),
    SelectDomain(DrawerDomainId),
    ActivateSlot(ActiveStudioSlotId),
    ToggleOverflowDrawer,
    ToggleBottomDrawer,
    TriggerQuickPalette,
    SetTheme(DawThemeId),
    ResizeViewport {
        width: f32,
        height: f32,
        scale_factor: f32,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PerspectiveNavBarEvent {
    PerspectiveChanged(CommercialPerspectiveId),
    SlotActivated(ActiveStudioSlotId),
    QuickPaletteRequested,
    OverflowToggled(bool),
}

#[derive(Debug, Clone)]
pub struct PerspectiveNavBarState {
    pub perspective: WorkspacePerspectiveState,
    pub viewport_width: f32,
    pub viewport_height: f32,
    pub scale_factor: f32,
    pub overflow_menu_open: bool,
    pub theme_id: DawThemeId,
    events: Vec<PerspectiveNavBarEvent>,
}

impl Default for PerspectiveNavBarState {
    fn default() -> Self {
        Self::for_theme(DawThemeId::Dark)
    }
}

impl PerspectiveNavBarState {
    #[must_use]
    pub fn for_theme(theme_id: DawThemeId) -> Self {
        Self {
            perspective: WorkspacePerspectiveState::default(),
            viewport_width: 1680.0,
            viewport_height: 760.0,
            scale_factor: 1.0,
            overflow_menu_open: false,
            theme_id,
            events: Vec::new(),
        }
    }

    #[must_use]
    pub fn with_viewport(mut self, width: f32, height: f32, scale_factor: f32) -> Self {
        self.viewport_width = width;
        self.viewport_height = height;
        self.scale_factor = scale_factor;
        self
    }

    #[must_use]
    pub fn solved_grid(&self) -> SolvedWorkspaceGrid {
        let solver = CommercialAdaptiveLayoutSolver;
        solver.solve_grid(AdaptiveViewportInput {
            width_px: self.viewport_width,
            height_px: self.viewport_height,
            scale_factor: self.scale_factor,
            perspective: self.perspective.active_perspective,
            active_slot: self.perspective.active_slot,
            bottom_drawer_expanded: self.perspective.bottom_drawer_expanded,
            requested_left_open: self.perspective.left_sidebar_open,
            requested_right_open: self.perspective.right_sidebar_open,
        })
    }

    #[must_use]
    pub fn viewport_budget(&self) -> StudioSlotViewportBudget {
        let solver = CommercialAdaptiveLayoutSolver;
        let tier = solver.classify_tier(self.viewport_width, self.scale_factor);
        solver.allocate_draw2d_budget(tier, self.perspective.active_slot)
    }

    pub fn apply_action(&mut self, action: PerspectiveNavBarAction) -> bool {
        let reg = DefaultPerspectiveRegistry;
        match action {
            PerspectiveNavBarAction::SwitchPerspective(p) => {
                self.perspective.switch_perspective(p, &reg);
                self.overflow_menu_open = false;
                self.events
                    .push(PerspectiveNavBarEvent::PerspectiveChanged(p));
                self.events.push(PerspectiveNavBarEvent::SlotActivated(
                    self.perspective.active_slot,
                ));
                true
            }
            PerspectiveNavBarAction::SelectDomain(domain) => {
                self.perspective.select_domain(domain, &reg);
                self.overflow_menu_open = false;
                self.events.push(PerspectiveNavBarEvent::SlotActivated(
                    self.perspective.active_slot,
                ));
                true
            }
            PerspectiveNavBarAction::ActivateSlot(slot) => {
                self.perspective.activate_slot(slot, &reg);
                self.overflow_menu_open = false;
                self.events
                    .push(PerspectiveNavBarEvent::SlotActivated(slot));
                true
            }
            PerspectiveNavBarAction::ToggleOverflowDrawer => {
                self.overflow_menu_open = !self.overflow_menu_open;
                self.events.push(PerspectiveNavBarEvent::OverflowToggled(
                    self.overflow_menu_open,
                ));
                true
            }
            PerspectiveNavBarAction::ToggleBottomDrawer => {
                self.perspective.bottom_drawer_expanded = !self.perspective.bottom_drawer_expanded;
                true
            }
            PerspectiveNavBarAction::TriggerQuickPalette => {
                self.events
                    .push(PerspectiveNavBarEvent::QuickPaletteRequested);
                true
            }
            PerspectiveNavBarAction::SetTheme(theme_id) => {
                self.theme_id = theme_id;
                true
            }
            PerspectiveNavBarAction::ResizeViewport {
                width,
                height,
                scale_factor,
            } => {
                self.viewport_width = width;
                self.viewport_height = height;
                self.scale_factor = scale_factor;
                true
            }
        }
    }

    pub fn drain_events(&mut self) -> Vec<PerspectiveNavBarEvent> {
        std::mem::take(&mut self.events)
    }
}
