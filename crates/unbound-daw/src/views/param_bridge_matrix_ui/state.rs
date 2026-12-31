use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::Draw2dColor;

use crate::views::studio_theme::palette::Rgba8;
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

pub const PARAM_BRIDGE_MATRIX_PRIMITIVE_BUDGET: usize = 950;
pub const MAX_VISIBLE_BRIDGE_ROWS: usize = 24;
pub const CURVE_PREVIEW_POINTS_LEN: usize = 17;

#[derive(Debug, Clone, PartialEq)]
pub struct BridgeMatrixRowModel {
    pub binding_id: u32,
    pub source_label_zh: String,
    pub target_label_zh: String,
    pub curve_label_zh: String,
    pub normalized_value: f32,
    pub physical_display: String,
    pub clamped: bool,
    pub conflict: bool,
    pub locked: bool,
    pub bypassed: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParamBridgeMatrixUiState {
    pub selected_binding: Option<u32>,
    pub show_conflicts_only: bool,
    pub curve_preview_points: [f32; CURVE_PREVIEW_POINTS_LEN],
    pub rows: Vec<BridgeMatrixRowModel>,
}

impl Default for ParamBridgeMatrixUiState {
    fn default() -> Self {
        Self {
            selected_binding: None,
            show_conflicts_only: false,
            curve_preview_points: sample_linear_curve(),
            rows: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParamBridgeMatrixAction {
    SelectBinding { binding_id: u32 },
    ToggleLock { binding_id: u32 },
    ToggleBypass { binding_id: u32 },
    ToggleConflictFilter,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BridgePointerPhase {
    Down,
    Move,
    Up,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ParamBridgeMatrixThemeColors {
    pub theme_id: DawThemeId,
    pub canvas_bg: Rgba8,
    pub panel_bg: Rgba8,
    pub card_bg: Rgba8,
    pub row_alt_bg: Rgba8,
    pub border_subtle: Rgba8,
    pub border_strong: Rgba8,
    pub control_border: Rgba8,
    pub text_primary: Rgba8,
    pub text_secondary: Rgba8,
    pub text_disabled: Rgba8,
    pub text_on_accent: Rgba8,
    pub accent_primary: Rgba8,
    pub accent_soft: Rgba8,
    pub selection_fill: Rgba8,
    pub selection_border: Rgba8,
    pub status_success: Rgba8,
    pub status_warning: Rgba8,
    pub status_warning_soft: Rgba8,
    pub status_error: Rgba8,
    pub curve_grid: Rgba8,
    pub curve_stroke: Rgba8,
}

impl ParamBridgeMatrixThemeColors {
    #[must_use]
    pub const fn from_tokens(tokens: &StudioThemeTokens) -> Self {
        Self {
            theme_id: tokens.id,
            canvas_bg: tokens.surface.canvas,
            panel_bg: tokens.surface.panel,
            card_bg: tokens.surface.card,
            row_alt_bg: tokens.surface.canvas,
            border_subtle: tokens.border.subtle,
            border_strong: tokens.border.strong,
            control_border: tokens.border.control_border,
            text_primary: tokens.text.primary,
            text_secondary: tokens.text.secondary,
            text_disabled: tokens.text.disabled,
            text_on_accent: tokens.text.on_accent,
            accent_primary: tokens.accent.primary,
            accent_soft: tokens.accent.soft,
            selection_fill: tokens.accent.selection_fill,
            selection_border: tokens.accent.selection_border,
            status_success: tokens.status.success,
            status_warning: tokens.status.warning,
            status_warning_soft: tokens.status.warning_soft,
            status_error: tokens.status.error,
            curve_grid: tokens.border.subtle,
            curve_stroke: tokens.accent.primary,
        }
    }

    #[must_use]
    pub const fn for_theme(theme_id: DawThemeId) -> Self {
        Self::from_tokens(StudioThemeTokens::for_theme(theme_id))
    }

    #[must_use]
    pub const fn draw2d(color: Rgba8) -> Draw2dColor {
        color.to_draw2d()
    }

    #[must_use]
    pub const fn none() -> Draw2dColor {
        Draw2dColor::Token(Token::NONE)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RowGeometry {
    pub binding_id: u32,
    pub row_rect: Rect,
    pub lock_btn_rect: Rect,
    pub bypass_btn_rect: Rect,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParamBridgeMatrixLayout {
    pub root_rect: Rect,
    pub header_rect: Rect,
    pub filter_btn_rect: Rect,
    pub curve_card_rect: Rect,
    pub curve_plot_rect: Rect,
    pub table_rect: Rect,
    pub table_header_rect: Rect,
    pub footer_rect: Rect,
    pub rows: Vec<RowGeometry>,
}

impl ParamBridgeMatrixLayout {
    #[must_use]
    pub fn compute(state: &ParamBridgeMatrixUiState, viewport: Vec2) -> Self {
        let w = if viewport.x.is_finite() {
            viewport.x.max(320.0)
        } else {
            960.0
        };
        let h = if viewport.y.is_finite() {
            viewport.y.max(240.0)
        } else {
            720.0
        };
        let pad = 12.0;
        let inner_w = (w - pad * 2.0).max(200.0);

        let root_rect = Rect::new(0.0, 0.0, w, h);
        let header_h = 44.0;
        let header_rect = Rect::new(pad, pad, inner_w, header_h);
        let filter_w = 112.0;
        let filter_h = 28.0;
        let filter_btn_rect = Rect::new(
            header_rect.origin.x + header_rect.size.x - filter_w - 8.0,
            header_rect.origin.y + (header_h - filter_h) * 0.5,
            filter_w,
            filter_h,
        );

        let curve_card_y = header_rect.origin.y + header_h + 8.0;
        let curve_card_h = 116.0;
        let curve_card_rect = Rect::new(pad, curve_card_y, inner_w, curve_card_h);
        let curve_plot_rect = Rect::new(
            curve_card_rect.origin.x + 12.0,
            curve_card_rect.origin.y + 28.0,
            (curve_card_rect.size.x - 24.0).max(120.0),
            (curve_card_h - 46.0).max(40.0),
        );

        let footer_h = 26.0;
        let footer_rect = Rect::new(
            pad,
            (h - pad - footer_h).max(curve_card_y + 140.0),
            inner_w,
            footer_h,
        );

        let table_y = curve_card_rect.origin.y + curve_card_h + 8.0;
        let table_h = (footer_rect.origin.y - table_y - 8.0).max(60.0);
        let table_rect = Rect::new(pad, table_y, inner_w, table_h);
        let table_header_h = 24.0;
        let table_header_rect = Rect::new(
            table_rect.origin.x,
            table_rect.origin.y,
            inner_w,
            table_header_h,
        );

        let visible = visible_rows(state);
        let count = visible.len().min(MAX_VISIBLE_BRIDGE_ROWS);
        let avail_rows_h = (table_h - table_header_h - 4.0).max(20.0);
        let row_h = if count > 0 {
            (avail_rows_h / count as f32).clamp(18.0, 28.0)
        } else {
            24.0
        };

        let mut rows = Vec::with_capacity(count);
        for (idx, row) in visible.iter().take(count).enumerate() {
            let ry = table_header_rect.origin.y + table_header_h + 2.0 + idx as f32 * row_h;
            let row_rect = Rect::new(
                table_rect.origin.x + 4.0,
                ry,
                (inner_w - 8.0).max(100.0),
                row_h - 2.0,
            );
            let btn_h = (row_rect.size.y - 4.0).max(12.0);
            let btn_w = 42.0;
            let bypass_x = row_rect.origin.x + row_rect.size.x - btn_w - 4.0;
            let lock_x = bypass_x - btn_w - 4.0;
            let by = row_rect.origin.y + (row_rect.size.y - btn_h) * 0.5;
            rows.push(RowGeometry {
                binding_id: row.binding_id,
                row_rect,
                lock_btn_rect: Rect::new(lock_x, by, btn_w, btn_h),
                bypass_btn_rect: Rect::new(bypass_x, by, btn_w, btn_h),
            });
        }

        Self {
            root_rect,
            header_rect,
            filter_btn_rect,
            curve_card_rect,
            curve_plot_rect,
            table_rect,
            table_header_rect,
            footer_rect,
            rows,
        }
    }
}

#[must_use]
pub fn visible_rows(state: &ParamBridgeMatrixUiState) -> Vec<&BridgeMatrixRowModel> {
    state
        .rows
        .iter()
        .filter(|row| !state.show_conflicts_only || row.conflict)
        .collect()
}

pub fn apply_bridge_matrix_action(
    state: &mut ParamBridgeMatrixUiState,
    action: ParamBridgeMatrixAction,
) -> bool {
    match action {
        ParamBridgeMatrixAction::SelectBinding { binding_id } => {
            if state.selected_binding == Some(binding_id) {
                return false;
            }
            if state.rows.iter().any(|row| row.binding_id == binding_id) {
                state.selected_binding = Some(binding_id);
                return true;
            }
            false
        }
        ParamBridgeMatrixAction::ToggleLock { binding_id } => {
            if let Some(row) = state.rows.iter_mut().find(|r| r.binding_id == binding_id) {
                row.locked = !row.locked;
                return true;
            }
            false
        }
        ParamBridgeMatrixAction::ToggleBypass { binding_id } => {
            if let Some(row) = state.rows.iter_mut().find(|r| r.binding_id == binding_id) {
                row.bypassed = !row.bypassed;
                return true;
            }
            false
        }
        ParamBridgeMatrixAction::ToggleConflictFilter => {
            state.show_conflicts_only = !state.show_conflicts_only;
            true
        }
    }
}

#[must_use]
pub fn clamp_curve_points(
    points: &[f32; CURVE_PREVIEW_POINTS_LEN],
) -> [f32; CURVE_PREVIEW_POINTS_LEN] {
    let mut out = [0.0; CURVE_PREVIEW_POINTS_LEN];
    for (idx, val) in points.iter().enumerate() {
        out[idx] = if val.is_finite() {
            val.clamp(0.0, 1.0)
        } else {
            0.0
        };
    }
    out
}

#[must_use]
pub fn sample_linear_curve() -> [f32; CURVE_PREVIEW_POINTS_LEN] {
    let mut out = [0.0; CURVE_PREVIEW_POINTS_LEN];
    let denom = (CURVE_PREVIEW_POINTS_LEN - 1) as f32;
    for (idx, slot) in out.iter_mut().enumerate() {
        *slot = (idx as f32 / denom).clamp(0.0, 1.0);
    }
    out
}

#[must_use]
pub fn sample_log_curve() -> [f32; CURVE_PREVIEW_POINTS_LEN] {
    let mut out = [0.0; CURVE_PREVIEW_POINTS_LEN];
    let denom = (CURVE_PREVIEW_POINTS_LEN - 1) as f32;
    for (idx, slot) in out.iter_mut().enumerate() {
        let x = idx as f32 / denom;
        *slot = (1.0 + x * 9.0).log10().clamp(0.0, 1.0);
    }
    out
}

#[must_use]
pub fn sample_exp_curve() -> [f32; CURVE_PREVIEW_POINTS_LEN] {
    let mut out = [0.0; CURVE_PREVIEW_POINTS_LEN];
    let denom = (CURVE_PREVIEW_POINTS_LEN - 1) as f32;
    for (idx, slot) in out.iter_mut().enumerate() {
        let x = idx as f32 / denom;
        *slot = (x * x).clamp(0.0, 1.0);
    }
    out
}

#[must_use]
pub fn sample_stepped_curve(levels: u16) -> [f32; CURVE_PREVIEW_POINTS_LEN] {
    let mut out = [0.0; CURVE_PREVIEW_POINTS_LEN];
    let steps = levels.max(2) as f32;
    let denom = (CURVE_PREVIEW_POINTS_LEN - 1) as f32;
    for (idx, slot) in out.iter_mut().enumerate() {
        let x = idx as f32 / denom;
        let q = (x * (steps - 1.0)).round() / (steps - 1.0);
        *slot = q.clamp(0.0, 1.0);
    }
    out
}

#[must_use]
pub fn is_curve_monotone_non_decreasing(points: &[f32; CURVE_PREVIEW_POINTS_LEN]) -> bool {
    points
        .windows(2)
        .all(|pair| pair[0].is_finite() && pair[1].is_finite() && pair[1] + 1e-6 >= pair[0])
}

#[must_use]
pub fn count_conflicts(state: &ParamBridgeMatrixUiState) -> usize {
    state.rows.iter().filter(|row| row.conflict).count()
}

#[must_use]
pub fn count_clamped(state: &ParamBridgeMatrixUiState) -> usize {
    state.rows.iter().filter(|row| row.clamped).count()
}

#[must_use]
pub fn hit_test_bridge_matrix(
    state: &ParamBridgeMatrixUiState,
    viewport: Vec2,
    pointer_pos: Vec2,
    phase: BridgePointerPhase,
) -> Option<ParamBridgeMatrixAction> {
    if phase != BridgePointerPhase::Down {
        return None;
    }
    let layout = ParamBridgeMatrixLayout::compute(state, viewport);
    let px = pointer_pos.x;
    let py = pointer_pos.y;

    if rect_contains(layout.filter_btn_rect, px, py) {
        return Some(ParamBridgeMatrixAction::ToggleConflictFilter);
    }

    for row in &layout.rows {
        if rect_contains(row.lock_btn_rect, px, py) {
            return Some(ParamBridgeMatrixAction::ToggleLock {
                binding_id: row.binding_id,
            });
        }
        if rect_contains(row.bypass_btn_rect, px, py) {
            return Some(ParamBridgeMatrixAction::ToggleBypass {
                binding_id: row.binding_id,
            });
        }
        if rect_contains(row.row_rect, px, py) {
            return Some(ParamBridgeMatrixAction::SelectBinding {
                binding_id: row.binding_id,
            });
        }
    }

    None
}

#[must_use]
pub fn rect_contains(rect: Rect, x: f32, y: f32) -> bool {
    x >= rect.origin.x
        && x <= rect.origin.x + rect.size.x
        && y >= rect.origin.y
        && y <= rect.origin.y + rect.size.y
}
