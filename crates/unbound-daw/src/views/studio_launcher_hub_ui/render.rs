use unbound_app::ViewBuilder;
use unbound_app::prelude::{Dim, RawNodeDesc, Role};
use unbound_daw_core::studio_registry::StudioCategory;
use unbound_daw_core::window_layout_model::WindowLayoutPresetKind;
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use super::state::StudioLauncherHubState;
use super::{
    COPY_HUB_ACC_ROOT_ZH, COPY_HUB_ALL_CATEGORIES_ZH, COPY_HUB_EMPTY_RESULT_ZH,
    COPY_HUB_LAUNCH_HINT_ZH, COPY_HUB_PINNED_TAG_ZH, COPY_HUB_PRESET_BAR_ZH,
    COPY_HUB_SEARCH_PLACEHOLDER_ZH, COPY_HUB_TITLE_ZH,
};

pub const LAUNCHER_HUB_HARD_CEILING_PRIMITIVES: usize = 2400;
const MAX_VISIBLE_CARDS: usize = 36;

const fn hub_key(name: &str) -> u64 {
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

pub const KEY_STUDIO_LAUNCHER_HUB_ROOT: u64 = hub_key("daw_studio_launcher_hub_root");
pub const KEY_STUDIO_LAUNCHER_HUB_CANVAS: u64 = hub_key("daw_studio_launcher_hub_canvas");

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LauncherHubLayout {
    pub viewport_size: Vec2,
    pub header_rect: Rect,
    pub filter_rect: Rect,
    pub grid_rect: Rect,
    pub footer_rect: Rect,
    pub columns: usize,
    pub rows_visible: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LauncherHubRenderStats {
    pub total_primitives: usize,
    pub matched_studios: usize,
    pub rendered_cards: usize,
    pub columns: usize,
}

fn bounded_rect(x: f32, y: f32, w: f32, h: f32, bounds: Rect) -> Rect {
    let cx = x.clamp(bounds.origin.x, bounds.origin.x + bounds.size.x);
    let cy = y.clamp(bounds.origin.y, bounds.origin.y + bounds.size.y);
    let max_w = (bounds.origin.x + bounds.size.x - cx).max(0.0);
    let max_h = (bounds.origin.y + bounds.size.y - cy).max(0.0);
    Rect::new(cx, cy, w.clamp(0.0, max_w), h.clamp(0.0, max_h))
}

#[must_use]
pub fn compute_launcher_hub_layout(viewport_size: Vec2) -> LauncherHubLayout {
    let w = if viewport_size.x.is_finite() {
        viewport_size.x.clamp(320.0, 3840.0)
    } else {
        1280.0
    };
    let h = if viewport_size.y.is_finite() {
        viewport_size.y.clamp(240.0, 2160.0)
    } else {
        720.0
    };
    let root = Rect::new(0.0, 0.0, w, h);
    let pad = 12.0_f32.min(w * 0.04).min(h * 0.04);
    let gap = 8.0_f32;
    let inner_w = (w - pad * 2.0).max(0.0);

    let header_h = 48.0_f32.min(h * 0.16);
    let filter_h = (if w < 1500.0 { 68.0_f32 } else { 40.0_f32 }).min(h * 0.18);
    let footer_h = 30.0_f32.min(h * 0.12);

    let header_rect = bounded_rect(pad, pad, inner_w, header_h, root);
    let filter_y = header_rect.origin.y + header_rect.size.y + gap;
    let filter_rect = bounded_rect(pad, filter_y, inner_w, filter_h, root);
    let footer_y = (h - pad - footer_h).max(filter_rect.origin.y + filter_rect.size.y);
    let footer_rect = bounded_rect(pad, footer_y, inner_w, footer_h, root);

    let grid_y = (filter_rect.origin.y + filter_rect.size.y + gap).min(footer_rect.origin.y);
    let grid_h = (footer_rect.origin.y - grid_y - gap).max(0.0);
    let grid_rect = bounded_rect(pad, grid_y, inner_w, grid_h, root);

    let columns = if w >= 3200.0 {
        6
    } else if w >= 2400.0 {
        5
    } else if w >= 1800.0 {
        4
    } else if w >= 1200.0 {
        3
    } else {
        2
    };
    let card_h = 92.0_f32;
    let rows_visible = ((grid_rect.size.y + gap) / (card_h + gap)).floor().max(1.0) as usize;

    LauncherHubLayout {
        viewport_size: Vec2::new(w, h),
        header_rect,
        filter_rect,
        grid_rect,
        footer_rect,
        columns,
        rows_visible,
    }
}

#[must_use]
pub fn build_studio_launcher_hub_commands_with_stats(
    state: &StudioLauncherHubState,
    viewport_size: Vec2,
) -> (Vec<Draw2dCommand>, LauncherHubRenderStats) {
    let layout = compute_launcher_hub_layout(viewport_size);
    let root = Rect::new(0.0, 0.0, layout.viewport_size.x, layout.viewport_size.y);
    let mut cmds = Vec::with_capacity(256);

    cmds.push(Draw2dCommand::RoundedRect {
        rect: root,
        radii: [0.0; 4],
        fill: Draw2dColor::Token(Token::SURFACE_SUNKEN),
        stroke: Draw2dColor::Token(Token::OUTLINE),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.header_rect,
        radii: [8.0; 4],
        fill: Draw2dColor::Token(Token::SURFACE_RAISED),
        stroke: Draw2dColor::Token(Token::CARD_BORDER),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        bounded_rect(
            layout.header_rect.origin.x + 12.0,
            layout.header_rect.origin.y + 12.0,
            200.0,
            22.0,
            layout.header_rect,
        ),
        COPY_HUB_TITLE_ZH,
        16.0,
        Draw2dColor::Token(Token::TEXT_PRIMARY),
    ));

    let search_box = bounded_rect(
        layout.header_rect.origin.x + 220.0,
        layout.header_rect.origin.y + 8.0,
        (layout.header_rect.size.x * 0.34).clamp(160.0, 420.0),
        32.0,
        layout.header_rect,
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: search_box,
        radii: [6.0; 4],
        fill: Draw2dColor::Token(Token::SURFACE),
        stroke: Draw2dColor::Token(Token::OUTLINE),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    let search_display = if state.search_text.trim().is_empty() {
        COPY_HUB_SEARCH_PLACEHOLDER_ZH
    } else {
        state.search_text.as_str()
    };
    cmds.push(Draw2dCommand::text(
        bounded_rect(
            search_box.origin.x + 10.0,
            search_box.origin.y + 7.0,
            (search_box.size.x - 20.0).max(0.0),
            18.0,
            search_box,
        ),
        search_display,
        12.0,
        Draw2dColor::Token(if state.search_text.trim().is_empty() {
            Token::TEXT_SECONDARY
        } else {
            Token::TEXT_PRIMARY
        }),
    ));

    let preset_start_x = search_box.origin.x + search_box.size.x + 14.0;
    let preset_avail_w =
        (layout.header_rect.origin.x + layout.header_rect.size.x - preset_start_x - 10.0).max(0.0);
    if preset_avail_w >= 140.0 {
        let preset_summary = format!(
            "{}：{} · 主题 {}",
            COPY_HUB_PRESET_BAR_ZH,
            state.active_preset.display_name_zh(),
            state.theme_id.display_name()
        );
        cmds.push(Draw2dCommand::text(
            bounded_rect(
                preset_start_x,
                layout.header_rect.origin.y + 15.0,
                preset_avail_w,
                18.0,
                layout.header_rect,
            ),
            preset_summary,
            12.0,
            Draw2dColor::Token(Token::ACCENT),
        ));
    }

    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.filter_rect,
        radii: [8.0; 4],
        fill: Draw2dColor::Token(Token::SURFACE),
        stroke: Draw2dColor::Token(Token::DIVIDER),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let mut pill_x = layout.filter_rect.origin.x + 8.0;
    let mut pill_y = layout.filter_rect.origin.y + 6.0;
    let pill_h = 26.0_f32;
    let pill_gap = 6.0_f32;
    let filter_right = layout.filter_rect.origin.x + layout.filter_rect.size.x - 8.0;
    let filter_bottom = layout.filter_rect.origin.y + layout.filter_rect.size.y - 4.0;

    let mut categories: Vec<(Option<StudioCategory>, &'static str)> =
        Vec::with_capacity(StudioCategory::ALL.len() + 1);
    categories.push((None, COPY_HUB_ALL_CATEGORIES_ZH));
    for cat in StudioCategory::ALL {
        categories.push((Some(cat), cat.display_name_zh()));
    }

    for (cat_opt, label) in categories {
        let pill_w = ((label.chars().count() as f32) * 13.0 + 22.0).clamp(64.0, 148.0);
        if pill_x + pill_w > filter_right {
            pill_x = layout.filter_rect.origin.x + 8.0;
            pill_y += pill_h + 4.0;
        }
        if pill_y + pill_h > filter_bottom {
            break;
        }
        let active = state.active_category == cat_opt;
        let pill_rect = bounded_rect(pill_x, pill_y, pill_w, pill_h, layout.filter_rect);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: pill_rect,
            radii: [13.0; 4],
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
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            bounded_rect(
                pill_rect.origin.x + 8.0,
                pill_rect.origin.y + 5.0,
                (pill_rect.size.x - 16.0).max(0.0),
                16.0,
                pill_rect,
            ),
            label,
            11.0,
            Draw2dColor::Token(if active {
                Token::ACCENT
            } else {
                Token::TEXT_PRIMARY
            }),
        ));
        pill_x += pill_w + pill_gap;
    }

    let matched = state.filtered_studios();
    let matched_count = matched.len();
    let max_cards = (layout.columns * layout.rows_visible).min(MAX_VISIBLE_CARDS);
    let start_idx = state
        .page_index
        .saturating_mul(max_cards)
        .min(matched_count);
    let visible_slice = &matched[start_idx..(start_idx + max_cards).min(matched_count)];

    if visible_slice.is_empty() {
        cmds.push(Draw2dCommand::text(
            bounded_rect(
                layout.grid_rect.origin.x + 16.0,
                layout.grid_rect.origin.y + 20.0,
                (layout.grid_rect.size.x - 32.0).max(0.0),
                22.0,
                layout.grid_rect,
            ),
            COPY_HUB_EMPTY_RESULT_ZH,
            13.0,
            Draw2dColor::Token(Token::TEXT_SECONDARY),
        ));
    } else {
        let gap = 8.0_f32;
        let cols_f = layout.columns.max(1) as f32;
        let card_w = ((layout.grid_rect.size.x - gap * (cols_f - 1.0)) / cols_f).max(0.0);
        let card_h = 88.0_f32.min(layout.grid_rect.size.y);

        for (idx, meta) in visible_slice.iter().enumerate() {
            let col = idx % layout.columns;
            let row = idx / layout.columns;
            let cx = layout.grid_rect.origin.x + (col as f32) * (card_w + gap);
            let cy = layout.grid_rect.origin.y + (row as f32) * (card_h + gap);
            if cy + card_h > layout.grid_rect.origin.y + layout.grid_rect.size.y + 0.5 {
                break;
            }
            let card_rect = bounded_rect(cx, cy, card_w, card_h, layout.grid_rect);
            let selected = state.selected_studio_id.as_deref() == Some(meta.id.as_str());
            let pinned = state.pinned_studio_ids.contains(meta.id.as_str());

            cmds.push(Draw2dCommand::RoundedRect {
                rect: card_rect,
                radii: [8.0; 4],
                fill: Draw2dColor::Token(if selected {
                    Token::ACCENT_SOFT
                } else {
                    Token::SURFACE_RAISED
                }),
                stroke: Draw2dColor::Token(if selected {
                    Token::ACCENT
                } else {
                    Token::CARD_BORDER
                }),
                stroke_width: if selected { 1.5 } else { 1.0 },
                opacity: 1.0,
            });

            let title_text = if pinned {
                format!("{} · {}", meta.display_name_zh, COPY_HUB_PINNED_TAG_ZH)
            } else {
                meta.display_name_zh.clone()
            };
            cmds.push(Draw2dCommand::text(
                bounded_rect(
                    card_rect.origin.x + 10.0,
                    card_rect.origin.y + 8.0,
                    (card_rect.size.x - 20.0).max(0.0),
                    20.0,
                    card_rect,
                ),
                title_text,
                13.0,
                Draw2dColor::Token(Token::TEXT_PRIMARY),
            ));

            cmds.push(Draw2dCommand::text(
                bounded_rect(
                    card_rect.origin.x + 10.0,
                    card_rect.origin.y + 32.0,
                    (card_rect.size.x - 20.0).max(0.0),
                    18.0,
                    card_rect,
                ),
                meta.subtitle_zh.clone(),
                11.0,
                Draw2dColor::Token(Token::TEXT_SECONDARY),
            ));

            let meta_line = format!(
                "{} · 最小视口 {}×{}",
                meta.category.display_name_zh(),
                meta.viewport.min_width_px,
                meta.viewport.min_height_px
            );
            cmds.push(Draw2dCommand::text(
                bounded_rect(
                    card_rect.origin.x + 10.0,
                    card_rect.origin.y + 58.0,
                    (card_rect.size.x - 20.0).max(0.0),
                    16.0,
                    card_rect,
                ),
                meta_line,
                10.0,
                Draw2dColor::Token(Token::ACCENT),
            ));
        }
    }

    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.footer_rect,
        radii: [6.0; 4],
        fill: Draw2dColor::Token(Token::SURFACE_RAISED),
        stroke: Draw2dColor::Token(Token::DIVIDER),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    let preset_count = WindowLayoutPresetKind::ALL.len();
    let footer_text = format!(
        "{} · {} · 共 {} 套多屏预设",
        state.status_notice_zh, COPY_HUB_LAUNCH_HINT_ZH, preset_count
    );
    cmds.push(Draw2dCommand::text(
        bounded_rect(
            layout.footer_rect.origin.x + 10.0,
            layout.footer_rect.origin.y + 6.0,
            (layout.footer_rect.size.x - 20.0).max(0.0),
            18.0,
            layout.footer_rect,
        ),
        footer_text,
        11.0,
        Draw2dColor::Token(Token::TEXT_SECONDARY),
    ));

    cmds.truncate(LAUNCHER_HUB_HARD_CEILING_PRIMITIVES);
    let rendered_cards = visible_slice.len();
    let stats = LauncherHubRenderStats {
        total_primitives: cmds.len(),
        matched_studios: matched_count,
        rendered_cards,
        columns: layout.columns,
    };
    (cmds, stats)
}

pub fn build_studio_launcher_hub_view(
    state: &StudioLauncherHubState,
    viewport_size: Vec2,
    view: &mut ViewBuilder<'_>,
) -> LauncherHubRenderStats {
    let (cmds, stats) = build_studio_launcher_hub_commands_with_stats(state, viewport_size);
    let layout = compute_launcher_hub_layout(viewport_size);

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(layout.viewport_size.x))
        .height(Dim::px(layout.viewport_size.y))
        .fill(Token::SURFACE_SUNKEN.raw());

    view.container(KEY_STUDIO_LAUNCHER_HUB_ROOT, root_desc, |root| {
        root.canvas_draw_list(
            KEY_STUDIO_LAUNCHER_HUB_CANVAS,
            Some(layout.viewport_size),
            cmds,
        );
        root.declare_semantic(
            KEY_STUDIO_LAUNCHER_HUB_CANVAS,
            Role::Region,
            COPY_HUB_ACC_ROOT_ZH,
        );
    });
    view.declare_semantic(
        KEY_STUDIO_LAUNCHER_HUB_ROOT,
        Role::Region,
        COPY_HUB_ACC_ROOT_ZH,
    );
    stats
}
