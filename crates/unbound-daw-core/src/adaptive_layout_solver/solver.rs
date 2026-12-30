use serde::{Deserialize, Serialize};

use crate::workspace_perspective::{ActiveStudioSlotId, CommercialPerspectiveId};

use super::budget::{StudioSlotViewportBudget, allocate_slot_viewport_budget};
use super::tier::{StudioLayoutMode, ViewportTier, classify_viewport_tier, sanitize_scale_factor};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct LayoutRect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl LayoutRect {
    #[must_use]
    pub const fn new(x: f32, y: f32, width: f32, height: f32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    #[must_use]
    pub const fn zero() -> Self {
        Self {
            x: 0.0,
            y: 0.0,
            width: 0.0,
            height: 0.0,
        }
    }

    #[must_use]
    pub fn right(self) -> f32 {
        self.x + self.width
    }

    #[must_use]
    pub fn bottom(self) -> f32 {
        self.y + self.height
    }

    #[must_use]
    pub fn is_empty(self) -> bool {
        self.width <= 0.0 || self.height <= 0.0
    }

    #[must_use]
    pub fn is_finite_non_negative(self) -> bool {
        self.x.is_finite()
            && self.y.is_finite()
            && self.width.is_finite()
            && self.height.is_finite()
            && self.x >= 0.0
            && self.y >= 0.0
            && self.width >= 0.0
            && self.height >= 0.0
    }

    #[must_use]
    pub fn within(self, bounds: Self) -> bool {
        if self.is_empty() {
            return self.is_finite_non_negative();
        }
        const EPS: f32 = 1e-3;
        self.is_finite_non_negative()
            && self.x >= bounds.x - EPS
            && self.y >= bounds.y - EPS
            && self.right() <= bounds.right() + EPS
            && self.bottom() <= bounds.bottom() + EPS
    }

    #[must_use]
    pub fn overlaps(self, other: Self) -> bool {
        if self.is_empty() || other.is_empty() {
            return false;
        }
        const EPS: f32 = 1e-3;
        self.x < other.right() - EPS
            && self.right() > other.x + EPS
            && self.y < other.bottom() - EPS
            && self.bottom() > other.y + EPS
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AdaptiveViewportInput {
    pub width_px: f32,
    pub height_px: f32,
    pub scale_factor: f32,
    pub perspective: CommercialPerspectiveId,
    pub active_slot: ActiveStudioSlotId,
    pub bottom_drawer_expanded: bool,
    pub requested_left_open: bool,
    pub requested_right_open: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SolvedWorkspaceGrid {
    pub tier: ViewportTier,
    pub studio_mode: StudioLayoutMode,
    pub scale_factor: f32,
    pub viewport_rect: LayoutRect,
    pub top_bar_rect: LayoutRect,
    pub left_sidebar_rect: LayoutRect,
    pub main_canvas_rect: LayoutRect,
    pub right_sidebar_rect: LayoutRect,
    pub bottom_drawer_rect: LayoutRect,
    pub left_sidebar_visible: bool,
    pub right_sidebar_visible: bool,
    pub bottom_drawer_visible: bool,
    pub overflow_collapsed: bool,
}

impl SolvedWorkspaceGrid {
    #[must_use]
    pub fn panels(&self) -> [LayoutRect; 5] {
        [
            self.top_bar_rect,
            self.left_sidebar_rect,
            self.main_canvas_rect,
            self.right_sidebar_rect,
            self.bottom_drawer_rect,
        ]
    }

    #[must_use]
    pub fn has_overlap(&self) -> bool {
        let rects = self.panels();
        for i in 0..rects.len() {
            for j in (i + 1)..rects.len() {
                if rects[i].overlaps(rects[j]) {
                    return true;
                }
            }
        }
        false
    }

    #[must_use]
    pub fn all_within_viewport(&self) -> bool {
        self.panels()
            .iter()
            .all(|rect| rect.within(self.viewport_rect))
    }

    #[must_use]
    pub fn all_finite(&self) -> bool {
        self.scale_factor.is_finite()
            && self.viewport_rect.is_finite_non_negative()
            && self
                .panels()
                .iter()
                .all(|rect| rect.is_finite_non_negative())
    }
}

pub trait AdaptiveLayoutSolverPort {
    fn classify_tier(&self, width_px: f32, scale_factor: f32) -> ViewportTier;
    fn solve_grid(&self, input: AdaptiveViewportInput) -> SolvedWorkspaceGrid;
    fn allocate_draw2d_budget(
        &self,
        tier: ViewportTier,
        active_slot: ActiveStudioSlotId,
    ) -> StudioSlotViewportBudget;
}

#[must_use]
pub fn snap_hidpi_px(value: f32, scale_factor: f32) -> f32 {
    let safe_val = if value.is_finite() { value } else { 0.0 };
    let scale = sanitize_scale_factor(scale_factor);
    (safe_val * scale).round() / scale
}

fn sanitize_dimension(value: f32, fallback: f32, min_v: f32, max_v: f32) -> f32 {
    if value.is_finite() && value > 0.0 {
        value.clamp(min_v, max_v)
    } else {
        fallback
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct CommercialAdaptiveLayoutSolver;

impl AdaptiveLayoutSolverPort for CommercialAdaptiveLayoutSolver {
    fn classify_tier(&self, width_px: f32, scale_factor: f32) -> ViewportTier {
        classify_viewport_tier(width_px, scale_factor)
    }

    fn solve_grid(&self, input: AdaptiveViewportInput) -> SolvedWorkspaceGrid {
        let scale = sanitize_scale_factor(input.scale_factor);
        let width = snap_hidpi_px(
            sanitize_dimension(input.width_px, 1280.0, 320.0, 7680.0),
            scale,
        );
        let height = snap_hidpi_px(
            sanitize_dimension(input.height_px, 720.0, 240.0, 4320.0),
            scale,
        );
        let viewport_rect = LayoutRect::new(0.0, 0.0, width, height);
        let tier = self.classify_tier(width, scale);
        let studio_mode = tier.default_studio_mode();

        let top_bar_h = snap_hidpi_px(
            match tier {
                ViewportTier::CompactNarrow => 40.0_f32,
                ViewportTier::StandardDesktop => 44.0_f32,
                ViewportTier::UltrawideOr4k => 48.0_f32,
            }
            .min(height * 0.16),
            scale,
        );
        let top_bar_rect = LayoutRect::new(0.0, 0.0, width, top_bar_h);

        let body_y = top_bar_h;
        let body_h = snap_hidpi_px((height - body_y).max(0.0), scale);

        let bottom_drawer_h = if input.bottom_drawer_expanded && body_h >= 120.0 {
            let ratio = match tier {
                ViewportTier::CompactNarrow => 0.36_f32,
                ViewportTier::StandardDesktop => 0.34_f32,
                ViewportTier::UltrawideOr4k => 0.32_f32,
            };
            snap_hidpi_px(
                (body_h * ratio).clamp(110.0_f32.min(body_h * 0.48), body_h * 0.50),
                scale,
            )
        } else {
            0.0
        };
        let bottom_drawer_visible = bottom_drawer_h > 0.0;
        let middle_h = snap_hidpi_px((body_h - bottom_drawer_h).max(0.0), scale);
        let bottom_y = snap_hidpi_px((body_y + middle_h).min(height), scale);
        let clamped_bottom_h = snap_hidpi_px((height - bottom_y).max(0.0), scale);
        let bottom_drawer_rect = if bottom_drawer_visible {
            LayoutRect::new(0.0, bottom_y, width, clamped_bottom_h)
        } else {
            LayoutRect::zero()
        };

        let (allow_left, allow_right, left_target, right_target) = match tier {
            ViewportTier::CompactNarrow => (false, false, 0.0_f32, 0.0_f32),
            ViewportTier::StandardDesktop => {
                let left_w = if input.requested_left_open {
                    240.0_f32
                } else {
                    0.0
                };
                let right_w = if input.requested_right_open {
                    224.0_f32
                } else {
                    0.0
                };
                (
                    input.requested_left_open,
                    input.requested_right_open,
                    left_w,
                    right_w,
                )
            }
            ViewportTier::UltrawideOr4k => {
                let left_w = if input.requested_left_open {
                    320.0_f32
                } else {
                    0.0
                };
                let right_w = if input.requested_right_open {
                    300.0_f32
                } else {
                    0.0
                };
                (
                    input.requested_left_open,
                    input.requested_right_open,
                    left_w,
                    right_w,
                )
            }
        };

        let min_main_w = match tier {
            ViewportTier::CompactNarrow => width,
            ViewportTier::StandardDesktop => 640.0_f32.min(width),
            ViewportTier::UltrawideOr4k => 1200.0_f32.min(width),
        };

        let mut left_w = if allow_left {
            snap_hidpi_px(left_target.min((width - min_main_w).max(0.0)), scale)
        } else {
            0.0
        };
        let remaining_for_right = (width - min_main_w - left_w).max(0.0);
        let mut right_w = if allow_right && remaining_for_right >= 160.0 {
            snap_hidpi_px(right_target.min(remaining_for_right), scale)
        } else {
            0.0
        };

        if left_w + right_w > width {
            left_w = 0.0;
            right_w = 0.0;
        }

        let left_sidebar_visible = left_w > 0.0 && middle_h > 0.0;
        let right_sidebar_visible = right_w > 0.0 && middle_h > 0.0;

        let left_sidebar_rect = if left_sidebar_visible {
            LayoutRect::new(0.0, body_y, left_w, middle_h)
        } else {
            LayoutRect::zero()
        };

        let right_x = snap_hidpi_px((width - right_w).max(left_w), scale);
        let clamped_right_w = snap_hidpi_px((width - right_x).max(0.0), scale);
        let right_sidebar_rect = if right_sidebar_visible && clamped_right_w > 0.0 {
            LayoutRect::new(right_x, body_y, clamped_right_w, middle_h)
        } else {
            LayoutRect::zero()
        };

        let main_x = if left_sidebar_visible { left_w } else { 0.0 };
        let main_end_x = if right_sidebar_visible && clamped_right_w > 0.0 {
            right_x
        } else {
            width
        };
        let main_w = snap_hidpi_px((main_end_x - main_x).max(0.0), scale);
        let main_canvas_rect = LayoutRect::new(main_x, body_y, main_w, middle_h);

        let overflow_collapsed = matches!(tier, ViewportTier::CompactNarrow)
            || matches!(input.perspective, CommercialPerspectiveId::LivePerformance)
                && width < 1440.0;

        SolvedWorkspaceGrid {
            tier,
            studio_mode,
            scale_factor: scale,
            viewport_rect,
            top_bar_rect,
            left_sidebar_rect,
            main_canvas_rect,
            right_sidebar_rect,
            bottom_drawer_rect,
            left_sidebar_visible,
            right_sidebar_visible,
            bottom_drawer_visible,
            overflow_collapsed,
        }
    }

    fn allocate_draw2d_budget(
        &self,
        tier: ViewportTier,
        active_slot: ActiveStudioSlotId,
    ) -> StudioSlotViewportBudget {
        allocate_slot_viewport_budget(tier, active_slot)
    }
}
