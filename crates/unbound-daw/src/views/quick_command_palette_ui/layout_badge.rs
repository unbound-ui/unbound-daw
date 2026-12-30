use unbound_daw_core::adaptive_layout_solver::{
    SolvedWorkspaceGrid, StudioSlotViewportBudget, WORKSPACE_TOTAL_PRIMITIVE_CEILING, snap_hidpi_px,
};
use unbound_ui::math::Rect;
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use super::state::QuickCommandPaletteState;
use super::{COPY_BADGE_RESET_LAYOUT_ZH, COPY_BADGE_TITLE_ZH, COPY_BADGE_TOGGLE_SIDEBAR_ZH};

#[derive(Debug, Clone, PartialEq)]
pub struct LayoutBadgeMetrics {
    pub badge_rect: Rect,
    pub toggle_sidebar_rect: Rect,
    pub reset_layout_rect: Rect,
}

fn bounded_rect(x: f32, y: f32, w: f32, h: f32, bounds: Rect) -> Rect {
    let cx = x.clamp(bounds.origin.x, bounds.origin.x + bounds.size.x);
    let cy = y.clamp(bounds.origin.y, bounds.origin.y + bounds.size.y);
    let max_w = (bounds.origin.x + bounds.size.x - cx).max(0.0);
    let max_h = (bounds.origin.y + bounds.size.y - cy).max(0.0);
    Rect::new(cx, cy, w.clamp(0.0, max_w), h.clamp(0.0, max_h))
}

#[must_use]
pub fn build_layout_badge_commands(
    state: &QuickCommandPaletteState,
    grid: &SolvedWorkspaceGrid,
    budget: &StudioSlotViewportBudget,
) -> (Vec<Draw2dCommand>, LayoutBadgeMetrics) {
    let vp = Rect::new(
        0.0,
        0.0,
        grid.viewport_rect.width,
        grid.viewport_rect.height,
    );
    let scale = grid.scale_factor;
    let badge_w = snap_hidpi_px(286.0_f32.min((vp.size.x - 24.0).max(160.0)), scale);
    let badge_h = snap_hidpi_px(96.0_f32.min((vp.size.y - 24.0).max(72.0)), scale);
    let badge_x = snap_hidpi_px((vp.size.x - badge_w - 14.0).max(0.0), scale);
    let anchor_y = if grid.bottom_drawer_visible {
        (grid.bottom_drawer_rect.y - badge_h - 12.0).max(grid.top_bar_rect.height + 10.0)
    } else {
        (vp.size.y - badge_h - 14.0).max(grid.top_bar_rect.height + 10.0)
    };
    let badge_y = snap_hidpi_px(anchor_y, scale);
    let badge_rect = bounded_rect(badge_x, badge_y, badge_w, badge_h, vp);

    let mut cmds = Vec::with_capacity(20);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: badge_rect,
        radii: [8.0; 4],
        fill: Draw2dColor::Token(Token::SURFACE_RAISED),
        stroke: Draw2dColor::Token(Token::CARD_BORDER),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let pad = snap_hidpi_px(10.0, scale);
    let inner_w = (badge_rect.size.x - pad * 2.0).max(0.0);

    let header_text = format!(
        "{COPY_BADGE_TITLE_ZH} · {} · {}",
        grid.tier.display_name_zh(),
        grid.studio_mode.display_name_zh()
    );
    cmds.push(Draw2dCommand::text(
        bounded_rect(
            badge_rect.origin.x + pad,
            badge_rect.origin.y + 8.0,
            inner_w,
            18.0,
            badge_rect,
        ),
        header_text,
        11.0,
        Draw2dColor::Token(Token::TEXT_PRIMARY),
    ));

    let budget_text = format!(
        "渲染预算 {}/{} · 缩放 {:.2}× · 主题 {}",
        budget.total_budget,
        WORKSPACE_TOTAL_PRIMITIVE_CEILING,
        grid.scale_factor,
        state.theme_id.display_name()
    );
    cmds.push(Draw2dCommand::text(
        bounded_rect(
            badge_rect.origin.x + pad,
            badge_rect.origin.y + 30.0,
            inner_w,
            18.0,
            badge_rect,
        ),
        budget_text,
        11.0,
        Draw2dColor::Token(Token::TEXT_SECONDARY),
    ));

    let btn_y = snap_hidpi_px(badge_rect.origin.y + badge_rect.size.y - 32.0, scale);
    let btn_h = snap_hidpi_px(24.0, scale);
    let btn_w = snap_hidpi_px(((inner_w - 8.0) * 0.5).max(60.0), scale);

    let toggle_sidebar_rect =
        bounded_rect(badge_rect.origin.x + pad, btn_y, btn_w, btn_h, badge_rect);
    let reset_layout_rect = bounded_rect(
        snap_hidpi_px(badge_rect.origin.x + pad + btn_w + 8.0, scale),
        btn_y,
        btn_w,
        btn_h,
        badge_rect,
    );

    cmds.push(Draw2dCommand::RoundedRect {
        rect: toggle_sidebar_rect,
        radii: [5.0; 4],
        fill: Draw2dColor::Token(Token::SURFACE),
        stroke: Draw2dColor::Token(Token::OUTLINE),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        bounded_rect(
            toggle_sidebar_rect.origin.x + 8.0,
            toggle_sidebar_rect.origin.y + 4.0,
            (toggle_sidebar_rect.size.x - 16.0).max(0.0),
            16.0,
            toggle_sidebar_rect,
        ),
        COPY_BADGE_TOGGLE_SIDEBAR_ZH,
        11.0,
        Draw2dColor::Token(Token::TEXT_PRIMARY),
    ));

    cmds.push(Draw2dCommand::RoundedRect {
        rect: reset_layout_rect,
        radii: [5.0; 4],
        fill: Draw2dColor::Token(Token::ACCENT_SOFT),
        stroke: Draw2dColor::Token(Token::ACCENT),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        bounded_rect(
            reset_layout_rect.origin.x + 8.0,
            reset_layout_rect.origin.y + 4.0,
            (reset_layout_rect.size.x - 16.0).max(0.0),
            16.0,
            reset_layout_rect,
        ),
        COPY_BADGE_RESET_LAYOUT_ZH,
        11.0,
        Draw2dColor::Token(Token::TEXT_PRIMARY),
    ));

    (
        cmds,
        LayoutBadgeMetrics {
            badge_rect,
            toggle_sidebar_rect,
            reset_layout_rect,
        },
    )
}
