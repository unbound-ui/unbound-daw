use unbound_app::ViewBuilder;
use unbound_app::prelude::{Dim, RawNodeDesc, Role};
use unbound_daw_core::studio_registry::StudioRegistry;
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use super::layout::compute_dock_host_geometry;
use super::{
    COPY_HOST_ACC_ROOT_ZH, COPY_HOST_BYPASS_ACTIVE_ZH, COPY_HOST_BYPASS_BYPASSED_ZH,
    COPY_HOST_EMPTY_PANE_ZH, COPY_HOST_FLOATING_TAG_ZH, COPY_HOST_LOUDNESS_OFF_ZH,
    COPY_HOST_LOUDNESS_ON_ZH, COPY_HOST_SLOT_A_ZH, COPY_HOST_SLOT_B_ZH, COPY_HOST_TITLE_ZH,
    DockHostSlotChoice, StudioDockHostState,
};

pub const DOCK_HOST_HARD_CEILING_PRIMITIVES: usize = 2400;

const fn host_key(name: &str) -> u64 {
    let bytes = name.as_bytes();
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut i = 0;
    while i < bytes.len() {
        hash ^= bytes[i] as u64;
        hash = hash.wrapping_mul(0x0100_0000_01b3);
        i += 1;
    }
    hash
}

pub const KEY_STUDIO_DOCK_HOST_ROOT: u64 = host_key("daw_studio_dock_host_root");
pub const KEY_STUDIO_DOCK_HOST_CANVAS: u64 = host_key("daw_studio_dock_host_canvas");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DockHostRenderStats {
    pub total_primitives: usize,
    pub pane_count: usize,
    pub floating_count: usize,
}

fn bounded_rect(x: f32, y: f32, w: f32, h: f32, bounds: Rect) -> Rect {
    let cx = x.clamp(bounds.origin.x, bounds.origin.x + bounds.size.x);
    let cy = y.clamp(bounds.origin.y, bounds.origin.y + bounds.size.y);
    let max_w = (bounds.origin.x + bounds.size.x - cx).max(0.0);
    let max_h = (bounds.origin.y + bounds.size.y - cy).max(0.0);
    Rect::new(cx, cy, w.clamp(0.0, max_w), h.clamp(0.0, max_h))
}

#[must_use]
pub fn build_studio_dock_host_commands_with_stats(
    state: &StudioDockHostState,
    registry: &StudioRegistry,
    viewport_size: Vec2,
) -> (Vec<Draw2dCommand>, DockHostRenderStats) {
    let geom = compute_dock_host_geometry(&state.layout, state.active_monitor, viewport_size);
    let root_bounds = Rect::new(0.0, 0.0, geom.viewport_size.x, geom.viewport_size.y);
    let mut cmds = Vec::with_capacity(64);

    cmds.push(Draw2dCommand::RoundedRect {
        rect: root_bounds,
        radii: [0.0; 4],
        fill: Draw2dColor::Token(Token::SURFACE_SUNKEN),
        stroke: Draw2dColor::Token(Token::OUTLINE),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::RoundedRect {
        rect: geom.header_rect,
        radii: [8.0; 4],
        fill: Draw2dColor::Token(Token::SURFACE_RAISED),
        stroke: Draw2dColor::Token(Token::CARD_BORDER),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let active_studio_name = state
        .active_studio_meta(registry)
        .map_or(COPY_HOST_TITLE_ZH, |m| m.display_name_zh.as_str());
    cmds.push(Draw2dCommand::text(
        bounded_rect(
            geom.header_rect.origin.x + 12.0,
            geom.header_rect.origin.y + 10.0,
            (geom.header_rect.size.x * 0.36).max(120.0),
            22.0,
            geom.header_rect,
        ),
        active_studio_name,
        15.0,
        Draw2dColor::Token(Token::TEXT_PRIMARY),
    ));

    let bypass_label = if state.bypassed {
        COPY_HOST_BYPASS_BYPASSED_ZH
    } else {
        COPY_HOST_BYPASS_ACTIVE_ZH
    };
    let loudness_label = if state.loudness_match_enabled {
        COPY_HOST_LOUDNESS_ON_ZH
    } else {
        COPY_HOST_LOUDNESS_OFF_ZH
    };
    let slot_label = match state.active_slot {
        DockHostSlotChoice::A => COPY_HOST_SLOT_A_ZH,
        DockHostSlotChoice::B => COPY_HOST_SLOT_B_ZH,
    };
    let theme_label = state.theme_id.display_name();
    let meta_summary =
        format!("{bypass_label} · {loudness_label} · {slot_label} · 主题 {theme_label}");
    cmds.push(Draw2dCommand::text(
        bounded_rect(
            geom.header_rect.origin.x + geom.header_rect.size.x * 0.42,
            geom.header_rect.origin.y + 12.0,
            geom.header_rect.size.x * 0.56,
            18.0,
            geom.header_rect,
        ),
        meta_summary,
        12.0,
        Draw2dColor::Token(Token::ACCENT),
    ));

    for pane in &geom.panes {
        cmds.push(Draw2dCommand::RoundedRect {
            rect: pane.rect,
            radii: [8.0; 4],
            fill: Draw2dColor::Token(Token::SURFACE),
            stroke: Draw2dColor::Token(Token::CARD_BORDER),
            stroke_width: 1.0,
            opacity: 1.0,
        });

        let bar_h = (if pane.wrapped_toolbar_rows > 1 {
            48.0_f32
        } else {
            32.0_f32
        })
        .min(pane.rect.size.y);
        let tab_bar = bounded_rect(
            pane.rect.origin.x,
            pane.rect.origin.y,
            pane.rect.size.x,
            bar_h,
            pane.rect,
        );
        cmds.push(Draw2dCommand::RoundedRect {
            rect: tab_bar,
            radii: [8.0, 8.0, 0.0, 0.0],
            fill: Draw2dColor::Token(Token::HEADER_BG),
            stroke: Draw2dColor::Token(Token::DIVIDER),
            stroke_width: 1.0,
            opacity: 1.0,
        });

        let pane_title = pane
            .active_studio_id
            .as_deref()
            .and_then(|id| registry.get(id))
            .map(|m| {
                format!(
                    "{} · {}（标签 {}）",
                    m.display_name_zh,
                    m.category.display_name_zh(),
                    pane.tab_count
                )
            })
            .unwrap_or_else(|| COPY_HOST_EMPTY_PANE_ZH.to_owned());
        cmds.push(Draw2dCommand::text(
            bounded_rect(
                tab_bar.origin.x + 10.0,
                tab_bar.origin.y + 7.0,
                (tab_bar.size.x - 20.0).max(0.0),
                18.0,
                tab_bar,
            ),
            pane_title,
            12.0,
            Draw2dColor::Token(Token::TEXT_PRIMARY),
        ));

        if let Some(meta) = pane
            .active_studio_id
            .as_deref()
            .and_then(|id| registry.get(id))
        {
            let detail = format!(
                "{} · 最小视口 {}×{}",
                meta.subtitle_zh, meta.viewport.min_width_px, meta.viewport.min_height_px
            );
            cmds.push(Draw2dCommand::text(
                bounded_rect(
                    pane.rect.origin.x + 12.0,
                    pane.rect.origin.y + bar_h + 12.0,
                    (pane.rect.size.x - 24.0).max(0.0),
                    20.0,
                    pane.rect,
                ),
                detail,
                12.0,
                Draw2dColor::Token(Token::TEXT_SECONDARY),
            ));
        }
    }

    for float_win in &geom.floating_previews {
        cmds.push(Draw2dCommand::RoundedRect {
            rect: float_win.rect,
            radii: [10.0; 4],
            fill: Draw2dColor::Token(Token::SURFACE_RAISED),
            stroke: Draw2dColor::Token(Token::ACCENT),
            stroke_width: 1.5,
            opacity: 1.0,
        });
        let studio_name = registry
            .get(&float_win.studio_id)
            .map_or(float_win.studio_id.as_str(), |m| m.display_name_zh.as_str());
        let state_tag = if float_win.minimized {
            "已最小化"
        } else {
            COPY_HOST_FLOATING_TAG_ZH
        };
        cmds.push(Draw2dCommand::text(
            bounded_rect(
                float_win.rect.origin.x + 10.0,
                float_win.rect.origin.y + 8.0,
                (float_win.rect.size.x - 20.0).max(0.0),
                18.0,
                float_win.rect,
            ),
            format!("{state_tag} · {studio_name}"),
            12.0,
            Draw2dColor::Token(Token::TEXT_PRIMARY),
        ));
    }

    cmds.push(Draw2dCommand::RoundedRect {
        rect: geom.status_rect,
        radii: [6.0; 4],
        fill: Draw2dColor::Token(Token::SURFACE_RAISED),
        stroke: Draw2dColor::Token(Token::DIVIDER),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    let status_text = format!(
        "预设 {} · {} · 停靠窗格 {} · 浮动窗口 {} · 视口 {}×{}",
        state.layout.active_preset.display_name_zh(),
        geom.breakpoint.display_name_zh(),
        geom.panes.len(),
        geom.floating_previews.len(),
        geom.viewport_size.x.round() as u32,
        geom.viewport_size.y.round() as u32,
    );
    cmds.push(Draw2dCommand::text(
        bounded_rect(
            geom.status_rect.origin.x + 10.0,
            geom.status_rect.origin.y + 5.0,
            (geom.status_rect.size.x - 20.0).max(0.0),
            18.0,
            geom.status_rect,
        ),
        status_text,
        11.0,
        Draw2dColor::Token(Token::TEXT_SECONDARY),
    ));

    cmds.truncate(DOCK_HOST_HARD_CEILING_PRIMITIVES);
    let stats = DockHostRenderStats {
        total_primitives: cmds.len(),
        pane_count: geom.panes.len(),
        floating_count: geom.floating_previews.len(),
    };
    (cmds, stats)
}

pub fn build_studio_dock_host_view(
    state: &StudioDockHostState,
    registry: &StudioRegistry,
    viewport_size: Vec2,
    view: &mut ViewBuilder<'_>,
) -> DockHostRenderStats {
    let (cmds, stats) = build_studio_dock_host_commands_with_stats(state, registry, viewport_size);
    let geom = compute_dock_host_geometry(&state.layout, state.active_monitor, viewport_size);

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(geom.viewport_size.x))
        .height(Dim::px(geom.viewport_size.y))
        .fill(Token::SURFACE_SUNKEN.raw());

    view.container(KEY_STUDIO_DOCK_HOST_ROOT, root_desc, |root| {
        root.canvas_draw_list(KEY_STUDIO_DOCK_HOST_CANVAS, Some(geom.viewport_size), cmds);
        root.declare_semantic(
            KEY_STUDIO_DOCK_HOST_CANVAS,
            Role::Region,
            COPY_HOST_ACC_ROOT_ZH,
        );
    });
    view.declare_semantic(
        KEY_STUDIO_DOCK_HOST_ROOT,
        Role::Region,
        COPY_HOST_ACC_ROOT_ZH,
    );
    stats
}
