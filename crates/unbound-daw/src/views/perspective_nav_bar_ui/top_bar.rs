use unbound_daw_core::adaptive_layout_solver::{SolvedWorkspaceGrid, snap_hidpi_px};
use unbound_daw_core::workspace_perspective::CommercialPerspectiveId;
use unbound_ui::math::Rect;
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use super::state::PerspectiveNavBarState;
use super::{COPY_NAV_COLLAPSED_ZH, COPY_NAV_QUICK_CMD_ZH, COPY_NAV_TITLE_ZH};

#[derive(Debug, Clone, PartialEq)]
pub struct TopBarMetrics {
    pub bar_rect: Rect,
    pub capsule_rects: Vec<Rect>,
    pub command_button_rect: Rect,
    pub collapsed_badge_visible: bool,
}

fn bounded_rect(x: f32, y: f32, w: f32, h: f32, bounds: Rect) -> Rect {
    let cx = x.clamp(bounds.origin.x, bounds.origin.x + bounds.size.x);
    let cy = y.clamp(bounds.origin.y, bounds.origin.y + bounds.size.y);
    let max_w = (bounds.origin.x + bounds.size.x - cx).max(0.0);
    let max_h = (bounds.origin.y + bounds.size.y - cy).max(0.0);
    Rect::new(cx, cy, w.clamp(0.0, max_w), h.clamp(0.0, max_h))
}

#[must_use]
pub fn build_top_bar_commands(
    state: &PerspectiveNavBarState,
    grid: &SolvedWorkspaceGrid,
) -> (Vec<Draw2dCommand>, TopBarMetrics) {
    let scale = grid.scale_factor;
    let bar = Rect::new(
        grid.top_bar_rect.x,
        grid.top_bar_rect.y,
        grid.top_bar_rect.width,
        grid.top_bar_rect.height,
    );
    let mut cmds = Vec::with_capacity(48);

    cmds.push(Draw2dCommand::RoundedRect {
        rect: bar,
        radii: [0.0; 4],
        fill: Draw2dColor::Token(Token::HEADER_BG),
        stroke: Draw2dColor::Token(Token::DIVIDER),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let pad_x = snap_hidpi_px(12.0, scale);
    let cap_h = snap_hidpi_px((bar.size.y - 12.0).max(20.0), scale);
    let cap_y = snap_hidpi_px(bar.origin.y + (bar.size.y - cap_h) * 0.5, scale);
    let gap = snap_hidpi_px(6.0, scale);

    let title_w = if bar.size.x >= 1200.0 { 96.0 } else { 76.0 };
    let title_rect = bounded_rect(bar.origin.x + pad_x, cap_y + 4.0, title_w, cap_h - 6.0, bar);
    cmds.push(Draw2dCommand::text(
        title_rect,
        COPY_NAV_TITLE_ZH,
        13.0,
        Draw2dColor::Token(Token::TEXT_PRIMARY),
    ));

    let cmd_btn_w = snap_hidpi_px(if bar.size.x >= 1200.0 { 164.0 } else { 126.0 }, scale);
    let cmd_btn_x = snap_hidpi_px(
        (bar.origin.x + bar.size.x - pad_x - cmd_btn_w).max(0.0),
        scale,
    );
    let command_button_rect = bounded_rect(cmd_btn_x, cap_y, cmd_btn_w, cap_h, bar);

    let collapsed_badge_visible = grid.overflow_collapsed && bar.size.x >= 680.0;
    let collapsed_w = if collapsed_badge_visible { 86.0 } else { 0.0 };
    let right_reserved_x = if collapsed_badge_visible {
        snap_hidpi_px(
            (command_button_rect.origin.x - gap - collapsed_w).max(0.0),
            scale,
        )
    } else {
        command_button_rect.origin.x
    };

    let mut cursor_x = snap_hidpi_px(title_rect.origin.x + title_rect.size.x + gap * 1.5, scale);
    let avail_for_caps = (right_reserved_x - cursor_x - gap).max(0.0);
    let cap_count = CommercialPerspectiveId::ALL.len() as f32;
    let max_each = ((avail_for_caps - gap * (cap_count - 1.0)) / cap_count).max(52.0);
    let cap_w = snap_hidpi_px(max_each.min(118.0), scale);

    let mut capsule_rects = Vec::with_capacity(CommercialPerspectiveId::ALL.len());
    for perspective in CommercialPerspectiveId::ALL {
        if cursor_x + cap_w > right_reserved_x - 2.0 {
            break;
        }
        let rect = bounded_rect(cursor_x, cap_y, cap_w, cap_h, bar);
        let active = state.perspective.active_perspective == perspective;
        cmds.push(Draw2dCommand::RoundedRect {
            rect,
            radii: [6.0; 4],
            fill: Draw2dColor::Token(if active {
                Token::ACCENT_SOFT
            } else {
                Token::SURFACE_RAISED
            }),
            stroke: Draw2dColor::Token(if active {
                Token::ACCENT
            } else {
                Token::CARD_BORDER
            }),
            stroke_width: if active { 1.5 } else { 1.0 },
            opacity: 1.0,
        });
        let label = if cap_w >= 92.0 {
            format!(
                "{} {}",
                perspective.short_label_zh(),
                perspective.shortcut_hint()
            )
        } else {
            perspective.short_label_zh().to_owned()
        };
        cmds.push(Draw2dCommand::text(
            bounded_rect(
                rect.origin.x + 8.0,
                rect.origin.y + 5.0,
                (rect.size.x - 16.0).max(0.0),
                (rect.size.y - 8.0).max(0.0),
                rect,
            ),
            label,
            12.0,
            Draw2dColor::Token(if active {
                Token::TEXT_PRIMARY
            } else {
                Token::TEXT_SECONDARY
            }),
        ));
        capsule_rects.push(rect);
        cursor_x = snap_hidpi_px(cursor_x + cap_w + gap, scale);
    }

    if collapsed_badge_visible {
        let badge_rect = bounded_rect(right_reserved_x, cap_y, collapsed_w, cap_h, bar);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: badge_rect,
            radii: [6.0; 4],
            fill: Draw2dColor::Token(Token::SURFACE),
            stroke: Draw2dColor::Token(Token::OUTLINE),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            bounded_rect(
                badge_rect.origin.x + 8.0,
                badge_rect.origin.y + 5.0,
                (badge_rect.size.x - 16.0).max(0.0),
                (badge_rect.size.y - 8.0).max(0.0),
                badge_rect,
            ),
            COPY_NAV_COLLAPSED_ZH,
            11.0,
            Draw2dColor::Token(Token::TEXT_SECONDARY),
        ));
    }

    cmds.push(Draw2dCommand::RoundedRect {
        rect: command_button_rect,
        radii: [6.0; 4],
        fill: Draw2dColor::Token(Token::SURFACE),
        stroke: Draw2dColor::Token(Token::OUTLINE),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    let cmd_label = format!("{COPY_NAV_QUICK_CMD_ZH} Ctrl+K");
    cmds.push(Draw2dCommand::text(
        bounded_rect(
            command_button_rect.origin.x + 10.0,
            command_button_rect.origin.y + 5.0,
            (command_button_rect.size.x - 20.0).max(0.0),
            (command_button_rect.size.y - 8.0).max(0.0),
            command_button_rect,
        ),
        cmd_label,
        12.0,
        Draw2dColor::Token(Token::TEXT_PRIMARY),
    ));

    (
        cmds,
        TopBarMetrics {
            bar_rect: bar,
            capsule_rects,
            command_button_rect,
            collapsed_badge_visible,
        },
    )
}
