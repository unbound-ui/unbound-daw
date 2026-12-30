use unbound_daw_core::adaptive_layout_solver::{
    AdaptiveLayoutSolverPort, AdaptiveViewportInput, CommercialAdaptiveLayoutSolver,
    SolvedWorkspaceGrid, StudioSlotViewportBudget,
};
use unbound_daw_core::command_palette_index::{
    CommandPaletteQueryPort, CommercialCommandPaletteIndex, PaletteActionTarget, PaletteHit,
};
use unbound_daw_core::workspace_perspective::{ActiveStudioSlotId, CommercialPerspectiveId};

use crate::views::studio_theme::ssot::DawThemeId;

pub const MAX_PALETTE_VISIBLE_RESULTS: usize = 8;

#[derive(Debug, Clone, PartialEq)]
pub enum QuickCommandPaletteAction {
    Open,
    Dismiss,
    ToggleOpen,
    SetQuery(String),
    MoveNext,
    MovePrev,
    ConfirmSelection,
    ToggleSidebarPreset,
    ResetDefaultLayout,
    SetTheme(DawThemeId),
    ResizeViewport {
        width: f32,
        height: f32,
        scale_factor: f32,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum QuickCommandPaletteEvent {
    Dispatched {
        action_id: String,
        target: PaletteActionTarget,
    },
    Dismissed,
    SidebarPolicyToggled {
        left_open: bool,
        right_open: bool,
    },
    LayoutResetRequested,
}

#[derive(Debug, Clone)]
pub struct QuickCommandPaletteState {
    pub index: CommercialCommandPaletteIndex,
    pub is_open: bool,
    pub query: String,
    pub selected_index: usize,
    pub hits: Vec<PaletteHit>,
    pub viewport_width: f32,
    pub viewport_height: f32,
    pub scale_factor: f32,
    pub left_sidebar_open: bool,
    pub right_sidebar_open: bool,
    pub bottom_drawer_expanded: bool,
    pub active_perspective: CommercialPerspectiveId,
    pub active_slot: ActiveStudioSlotId,
    pub theme_id: DawThemeId,
    events: Vec<QuickCommandPaletteEvent>,
}

impl Default for QuickCommandPaletteState {
    fn default() -> Self {
        Self::for_theme(DawThemeId::Dark)
    }
}

impl QuickCommandPaletteState {
    #[must_use]
    pub fn for_theme(theme_id: DawThemeId) -> Self {
        let index = CommercialCommandPaletteIndex::with_default_catalog();
        let hits = index.search("", MAX_PALETTE_VISIBLE_RESULTS);
        Self {
            index,
            is_open: true,
            query: String::new(),
            selected_index: 0,
            hits,
            viewport_width: 1680.0,
            viewport_height: 760.0,
            scale_factor: 1.0,
            left_sidebar_open: true,
            right_sidebar_open: true,
            bottom_drawer_expanded: true,
            active_perspective: CommercialPerspectiveId::Arrangement,
            active_slot: ActiveStudioSlotId::PianoRoll,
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
            perspective: self.active_perspective,
            active_slot: self.active_slot,
            bottom_drawer_expanded: self.bottom_drawer_expanded,
            requested_left_open: self.left_sidebar_open,
            requested_right_open: self.right_sidebar_open,
        })
    }

    #[must_use]
    pub fn viewport_budget(&self) -> StudioSlotViewportBudget {
        let solver = CommercialAdaptiveLayoutSolver;
        let tier = solver.classify_tier(self.viewport_width, self.scale_factor);
        solver.allocate_draw2d_budget(tier, self.active_slot)
    }

    fn refresh_hits(&mut self) {
        self.hits = self.index.search(&self.query, MAX_PALETTE_VISIBLE_RESULTS);
        if self.hits.is_empty() {
            self.selected_index = 0;
        } else if self.selected_index >= self.hits.len() {
            self.selected_index = self.hits.len() - 1;
        }
    }

    pub fn apply_action(&mut self, action: QuickCommandPaletteAction) -> bool {
        match action {
            QuickCommandPaletteAction::Open => {
                self.is_open = true;
                self.refresh_hits();
                true
            }
            QuickCommandPaletteAction::Dismiss => {
                if !self.is_open {
                    return false;
                }
                self.is_open = false;
                self.events.push(QuickCommandPaletteEvent::Dismissed);
                true
            }
            QuickCommandPaletteAction::ToggleOpen => {
                self.is_open = !self.is_open;
                if self.is_open {
                    self.refresh_hits();
                } else {
                    self.events.push(QuickCommandPaletteEvent::Dismissed);
                }
                true
            }
            QuickCommandPaletteAction::SetQuery(q) => {
                self.query = q;
                self.selected_index = 0;
                self.refresh_hits();
                true
            }
            QuickCommandPaletteAction::MoveNext => {
                if self.hits.is_empty() {
                    self.selected_index = 0;
                    return false;
                }
                self.selected_index = (self.selected_index + 1) % self.hits.len();
                true
            }
            QuickCommandPaletteAction::MovePrev => {
                if self.hits.is_empty() {
                    self.selected_index = 0;
                    return false;
                }
                self.selected_index = if self.selected_index == 0 {
                    self.hits.len() - 1
                } else {
                    self.selected_index - 1
                };
                true
            }
            QuickCommandPaletteAction::ConfirmSelection => {
                let Some(hit) = self.hits.get(self.selected_index).cloned() else {
                    return false;
                };
                self.index.record_recent(&hit.action_id);
                match &hit.target {
                    PaletteActionTarget::SwitchPerspective(p) => {
                        self.active_perspective = *p;
                        self.active_slot = p.default_slot();
                    }
                    PaletteActionTarget::OpenStudioSlot(slot) => {
                        self.active_slot = *slot;
                    }
                    PaletteActionTarget::TogglePane(_)
                    | PaletteActionTarget::InvokeBuiltinCommand(_) => {}
                }
                self.is_open = false;
                self.events.push(QuickCommandPaletteEvent::Dispatched {
                    action_id: hit.action_id,
                    target: hit.target,
                });
                true
            }
            QuickCommandPaletteAction::ToggleSidebarPreset => {
                let next = !(self.left_sidebar_open && self.right_sidebar_open);
                self.left_sidebar_open = next;
                self.right_sidebar_open = next;
                self.events
                    .push(QuickCommandPaletteEvent::SidebarPolicyToggled {
                        left_open: self.left_sidebar_open,
                        right_open: self.right_sidebar_open,
                    });
                true
            }
            QuickCommandPaletteAction::ResetDefaultLayout => {
                self.left_sidebar_open = true;
                self.right_sidebar_open = true;
                self.bottom_drawer_expanded = true;
                self.events
                    .push(QuickCommandPaletteEvent::LayoutResetRequested);
                true
            }
            QuickCommandPaletteAction::SetTheme(theme_id) => {
                self.theme_id = theme_id;
                true
            }
            QuickCommandPaletteAction::ResizeViewport {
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

    pub fn drain_events(&mut self) -> Vec<QuickCommandPaletteEvent> {
        std::mem::take(&mut self.events)
    }
}
