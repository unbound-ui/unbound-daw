use unbound_daw_core::adaptive_layout_solver::{SolvedWorkspaceGrid, snap_hidpi_px};
use unbound_daw_core::workspace_perspective::{
    DefaultPerspectiveRegistry, DrawerDomainId, PerspectiveRegistryPort,
};
use unbound_ui::math::Rect;
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use super::state::PerspectiveNavBarState;
use super::{COPY_NAV_DOMAIN_LABEL_ZH, COPY_NAV_EXCLUSIVE_ACTIVE_ZH, COPY_NAV_OVERFLOW_PREFIX_ZH};

#[derive(Debug, Clone, PartialEq)]
pub struct DrawerRailMetrics {
    pub rail_rect: Rect,
    pub domain_rects: Vec<Rect>,
    pub studio_rects: Vec<Rect>,
    pub overflow_button_rect: Option<Rect>,
    pub visible_studio_count: usize,
    pub overflow_studio_count: usize,
}

fn bounded_rect(x: f32, y: f32, w: f32, h: f32, bounds: Rect) -> Rect {
    let cx = x.clamp(bounds.origin.x, bounds.origin.x + bounds.size.x);
    let cy = y.clamp(bounds.origin.y, bounds.origin.y + bounds.size.y);
    let max_w = (bounds.origin.x + bounds.size.x - cx).max(0.0);
    let max_h = (bounds.origin.y + bounds.size.y - cy).max(0.0);
    Rect::new(cx, cy, w.clamp(0.0, max_w), h.clamp(0.0, max_h))
}

#[must_use]
pub fn build_drawer_rail_commands(
    state: &PerspectiveNavBarState,
    grid: &SolvedWorkspaceGrid,
) -> (Vec<Draw2dCommand>, DrawerRailMetrics) {
    let drawer = Rect::new(
        grid.bottom_drawer_rect.x,
        grid.bottom_drawer_rect.y,
        grid.bottom_drawer_rect.width,
        grid.bottom_drawer_rect.height,
    );
    if !grid.bottom_drawer_visible || drawer.size.x <= 0.0 || drawer.size.y <= 0.0 {
        return (
            Vec::new(),
            DrawerRailMetrics {
                rail_rect: Rect::new(0.0, 0.0, 0.0, 0.0),
                domain_rects: Vec::new(),
                studio_rects: Vec::new(),
                overflow_button_rect: None,
                visible_studio_count: 0,
                overflow_studio_count: 0,
            },
        );
    }

    let reg = DefaultPerspectiveRegistry;
    let scale = grid.scale_factor;
    let mut cmds = Vec::with_capacity(96);

    cmds.push(Draw2dCommand::RoundedRect {
        rect: drawer,
        radii: [0.0; 4],
        fill: Draw2dColor::Token(Token::SURFACE),
        stroke: Draw2dColor::Token(Token::DIVIDER),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let pad = snap_hidpi_px(10.0, scale);
    let gap = snap_hidpi_px(6.0, scale);
    let two_row = drawer.size.x < 1440.0;
    let rail_h = snap_hidpi_px(
        if two_row { 72.0_f32 } else { 38.0_f32 }.min(drawer.size.y),
        scale,
    );
    let rail_rect = bounded_rect(
        drawer.origin.x,
        drawer.origin.y,
        drawer.size.x,
        rail_h,
        drawer,
    );

    cmds.push(Draw2dCommand::RoundedRect {
        rect: rail_rect,
        radii: [0.0; 4],
        fill: Draw2dColor::Token(Token::HEADER_BG),
        stroke: Draw2dColor::Token(Token::DIVIDER),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let row_h = snap_hidpi_px(26.0, scale);
    let domain_y = snap_hidpi_px(rail_rect.origin.y + 6.0, scale);
    let mut cursor_x = snap_hidpi_px(rail_rect.origin.x + pad, scale);

    let domain_label_rect = bounded_rect(cursor_x, domain_y + 4.0, 48.0, 18.0, rail_rect);
    cmds.push(Draw2dCommand::text(
        domain_label_rect,
        COPY_NAV_DOMAIN_LABEL_ZH,
        11.0,
        Draw2dColor::Token(Token::TEXT_SECONDARY),
    ));
    cursor_x = snap_hidpi_px(cursor_x + 54.0, scale);

    let domain_w = snap_hidpi_px(54.0, scale);
    let mut domain_rects = Vec::with_capacity(DrawerDomainId::ALL.len());
    for domain in DrawerDomainId::ALL {
        if cursor_x + domain_w > rail_rect.origin.x + rail_rect.size.x - pad {
            break;
        }
        let rect = bounded_rect(cursor_x, domain_y, domain_w, row_h, rail_rect);
        let active = state.perspective.active_domain == domain;
        cmds.push(Draw2dCommand::RoundedRect {
            rect,
            radii: [5.0; 4],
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
        cmds.push(Draw2dCommand::text(
            bounded_rect(
                rect.origin.x + 8.0,
                rect.origin.y + 5.0,
                (rect.size.x - 16.0).max(0.0),
                16.0,
                rect,
            ),
            domain.short_label_zh(),
            11.0,
            Draw2dColor::Token(if active {
                Token::TEXT_PRIMARY
            } else {
                Token::TEXT_SECONDARY
            }),
        ));
        domain_rects.push(rect);
        cursor_x = snap_hidpi_px(cursor_x + domain_w + gap, scale);
    }

    let studio_y = if two_row {
        snap_hidpi_px(domain_y + row_h + 6.0, scale)
    } else {
        domain_y
    };
    let mut studio_x = if two_row {
        snap_hidpi_px(rail_rect.origin.x + pad, scale)
    } else {
        snap_hidpi_px(cursor_x + 12.0, scale)
    };

    let studios = reg.domain_studios(state.perspective.active_domain);
    let overflow_reserve_w = snap_hidpi_px(124.0, scale);
    let studio_w = snap_hidpi_px(96.0, scale);
    let right_limit = rail_rect.origin.x + rail_rect.size.x - pad;

    let mut studio_rects = Vec::new();
    let mut rendered_count = 0usize;

    for (idx, &slot) in studios.iter().enumerate() {
        let remaining_after = studios.len().saturating_sub(idx + 1);
        let needed_right = if remaining_after > 0 {
            studio_x + studio_w + gap + overflow_reserve_w
        } else {
            studio_x + studio_w
        };
        if needed_right > right_limit && rendered_count > 0 {
            break;
        }
        if studio_x + studio_w > right_limit {
            break;
        }
        let rect = bounded_rect(studio_x, studio_y, studio_w, row_h, rail_rect);
        let active = state.perspective.active_slot == slot;
        let desc = reg.studio_descriptor(slot);
        cmds.push(Draw2dCommand::RoundedRect {
            rect,
            radii: [5.0; 4],
            fill: Draw2dColor::Token(if active {
                Token::ACCENT_SOFT
            } else {
                Token::SURFACE
            }),
            stroke: Draw2dColor::Token(if active {
                Token::ACCENT
            } else {
                Token::OUTLINE
            }),
            stroke_width: if active { 1.5 } else { 1.0 },
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            bounded_rect(
                rect.origin.x + 8.0,
                rect.origin.y + 5.0,
                (rect.size.x - 16.0).max(0.0),
                16.0,
                rect,
            ),
            desc.short_label_zh,
            11.0,
            Draw2dColor::Token(if active {
                Token::TEXT_PRIMARY
            } else {
                Token::TEXT_SECONDARY
            }),
        ));
        studio_rects.push(rect);
        rendered_count += 1;
        studio_x = snap_hidpi_px(studio_x + studio_w + gap, scale);
    }

    let overflow_count = studios.len().saturating_sub(rendered_count);
    let overflow_button_rect = if overflow_count > 0 && studio_x + 76.0 <= right_limit {
        let ov_w = (right_limit - studio_x).min(overflow_reserve_w);
        let rect = bounded_rect(studio_x, studio_y, ov_w, row_h, rail_rect);
        cmds.push(Draw2dCommand::RoundedRect {
            rect,
            radii: [5.0; 4],
            fill: Draw2dColor::Token(if state.overflow_menu_open {
                Token::ACCENT_SOFT
            } else {
                Token::SURFACE_RAISED
            }),
            stroke: Draw2dColor::Token(Token::OUTLINE),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            bounded_rect(
                rect.origin.x + 8.0,
                rect.origin.y + 5.0,
                (rect.size.x - 16.0).max(0.0),
                16.0,
                rect,
            ),
            format!("{COPY_NAV_OVERFLOW_PREFIX_ZH} (+{overflow_count})"),
            11.0,
            Draw2dColor::Token(Token::TEXT_PRIMARY),
        ));
        Some(rect)
    } else {
        None
    };

    let body_y = snap_hidpi_px(rail_rect.origin.y + rail_rect.size.y + 8.0, scale);
    let body_h = (drawer.origin.y + drawer.size.y - body_y - 8.0).max(0.0);
    if body_h >= 24.0 {
        let body_rect = bounded_rect(
            drawer.origin.x + pad,
            body_y,
            (drawer.size.x - pad * 2.0).max(0.0),
            body_h,
            drawer,
        );
        let active_desc = reg.studio_descriptor(state.perspective.active_slot);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: body_rect,
            radii: [6.0; 4],
            fill: Draw2dColor::Token(Token::SURFACE_RAISED),
            stroke: Draw2dColor::Token(Token::CARD_BORDER),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        let summary = format!(
            "{COPY_NAV_EXCLUSIVE_ACTIVE_ZH}：{} · 所属域：{} · 布局模式：{}",
            active_desc.title_zh,
            state.perspective.active_domain.display_name_zh(),
            grid.studio_mode.display_name_zh()
        );
        cmds.push(Draw2dCommand::text(
            bounded_rect(
                body_rect.origin.x + 12.0,
                body_rect.origin.y + 10.0,
                (body_rect.size.x - 24.0).max(0.0),
                20.0,
                body_rect,
            ),
            summary,
            12.0,
            Draw2dColor::Token(Token::TEXT_PRIMARY),
        ));
    }

    (
        cmds,
        DrawerRailMetrics {
            rail_rect,
            domain_rects,
            studio_rects,
            overflow_button_rect,
            visible_studio_count: rendered_count,
            overflow_studio_count: overflow_count,
        },
    )
}
