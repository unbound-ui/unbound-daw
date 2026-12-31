use unbound_app::prelude::{BadgeDesc, Dim, RawNodeDesc, Role, TextStyle};
use unbound_app::{Edges, ViewBuilder};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::collab_review_timeline_ui::copy::{
    COPY_ACC_DETAIL, COPY_ACC_PEERS, COPY_ACC_ROOT, COPY_ACC_TIMELINE, COPY_BTN_JUMP_TIMECODE,
    COPY_BTN_MARK_APPROVED, COPY_BTN_MARK_CHANGES, COPY_BTN_MARK_OPEN, COPY_BTN_MARK_RESOLVED,
    COPY_DETAIL_EMPTY, COPY_DETAIL_SECTION_TITLE, COPY_FILTER_ALL, COPY_FILTER_APPROVED,
    COPY_FILTER_CHANGES, COPY_FILTER_OPEN, COPY_FILTER_RESOLVED, COPY_FOLLOW_BADGE,
    COPY_FOLLOW_OFF, COPY_FOLLOW_ON, COPY_FOOTER_HINT, COPY_PANEL_SUBTITLE, COPY_PANEL_TITLE,
    COPY_PEER_IDLE, COPY_PEER_PLAYING, COPY_PEERS_SECTION_TITLE, COPY_TIMELINE_EMPTY,
    COPY_TIMELINE_SECTION_TITLE, format_follow_target, format_reply_count, format_summary_counts,
    status_label_zh,
};
use crate::views::collab_review_timeline_ui::layout::{CollabTimelineLayout, compute_layout};
use crate::views::collab_review_timeline_ui::state::{
    CollabTimelineRenderStats, CollabTimelineUiSnapshot, MAX_VISIBLE_PEERS, MAX_VISIBLE_PINS,
    STATUS_APPROVED, STATUS_CHANGES_REQUESTED, STATUS_OPEN, STATUS_RESOLVED, ThreadFilterTab,
};
use crate::views::studio_theme::palette::Rgba8;
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CollabTimelineColors {
    pub theme_id: DawThemeId,
    pub canvas_bg: Rgba8,
    pub panel_bg: Rgba8,
    pub card_bg: Rgba8,
    pub border_subtle: Rgba8,
    pub border_strong: Rgba8,
    pub text_primary: Rgba8,
    pub text_secondary: Rgba8,
    pub text_on_accent: Rgba8,
    pub accent_primary: Rgba8,
    pub accent_soft: Rgba8,
    pub status_success: Rgba8,
    pub status_success_soft: Rgba8,
    pub status_warning: Rgba8,
    pub status_warning_soft: Rgba8,
    pub status_error: Rgba8,
    pub status_error_soft: Rgba8,
    pub lcd_bg: Rgba8,
    pub lcd_digits: Rgba8,
}

impl CollabTimelineColors {
    #[must_use]
    pub const fn for_theme(theme_id: DawThemeId) -> Self {
        let tokens = StudioThemeTokens::for_theme(theme_id);
        Self {
            theme_id,
            canvas_bg: tokens.surface.canvas,
            panel_bg: tokens.surface.panel,
            card_bg: tokens.surface.card,
            border_subtle: tokens.border.subtle,
            border_strong: tokens.border.strong,
            text_primary: tokens.text.primary,
            text_secondary: tokens.text.secondary,
            text_on_accent: tokens.text.on_accent,
            accent_primary: tokens.accent.primary,
            accent_soft: tokens.accent.soft,
            status_success: tokens.status.success,
            status_success_soft: tokens.status.success_soft,
            status_warning: tokens.status.warning,
            status_warning_soft: tokens.status.warning_soft,
            status_error: tokens.status.error,
            status_error_soft: tokens.status.error_soft,
            lcd_bg: tokens.lcd.background,
            lcd_digits: tokens.lcd.primary_digits,
        }
    }

    #[must_use]
    pub const fn draw2d(color: Rgba8) -> Draw2dColor {
        color.to_draw2d()
    }
}

const fn ui_hash(name: &str) -> u64 {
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

const KEY_ROOT: u64 = ui_hash("daw_collab_review_timeline_root");
const KEY_HEADER: u64 = ui_hash("daw_collab_review_timeline_header");
const KEY_CANVAS: u64 = ui_hash("daw_collab_review_timeline_canvas");
const KEY_FOOTER: u64 = ui_hash("daw_collab_review_timeline_footer");

const fn filter_tab_label(tab: ThreadFilterTab) -> &'static str {
    match tab {
        ThreadFilterTab::All => COPY_FILTER_ALL,
        ThreadFilterTab::OpenOnly => COPY_FILTER_OPEN,
        ThreadFilterTab::ChangesRequested => COPY_FILTER_CHANGES,
        ThreadFilterTab::Approved => COPY_FILTER_APPROVED,
        ThreadFilterTab::Resolved => COPY_FILTER_RESOLVED,
    }
}

const fn status_button_label(status_code: u8) -> &'static str {
    match status_code {
        STATUS_OPEN => COPY_BTN_MARK_OPEN,
        STATUS_CHANGES_REQUESTED => COPY_BTN_MARK_CHANGES,
        STATUS_APPROVED => COPY_BTN_MARK_APPROVED,
        STATUS_RESOLVED => COPY_BTN_MARK_RESOLVED,
        _ => COPY_BTN_MARK_RESOLVED,
    }
}

const fn status_palette(colors: &CollabTimelineColors, status_code: u8) -> (Rgba8, Rgba8) {
    match status_code {
        STATUS_OPEN => (colors.status_warning_soft, colors.status_warning),
        STATUS_CHANGES_REQUESTED => (colors.status_error_soft, colors.status_error),
        STATUS_APPROVED => (colors.status_success_soft, colors.status_success),
        STATUS_RESOLVED => (colors.accent_soft, colors.accent_primary),
        _ => (colors.panel_bg, colors.border_subtle),
    }
}

fn push_toolbar_and_peers(
    cmds: &mut Vec<Draw2dCommand>,
    state: &CollabTimelineUiSnapshot,
    layout: &CollabTimelineLayout,
    colors: &CollabTimelineColors,
) -> usize {
    let start = cmds.len();
    for tab_rect in &layout.filter_tabs {
        let active = state.active_filter == tab_rect.tab;
        cmds.push(Draw2dCommand::RoundedRect {
            rect: tab_rect.rect,
            radii: [5.0; 4],
            fill: CollabTimelineColors::draw2d(if active {
                colors.accent_primary
            } else {
                colors.card_bg
            }),
            stroke: CollabTimelineColors::draw2d(if active {
                colors.accent_primary
            } else {
                colors.border_subtle
            }),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                tab_rect.rect.origin.x + 6.0,
                tab_rect.rect.origin.y + 6.0,
                tab_rect.rect.size.width - 12.0,
                16.0,
            ),
            filter_tab_label(tab_rect.tab),
            10.5,
            CollabTimelineColors::draw2d(if active {
                colors.text_on_accent
            } else {
                colors.text_secondary
            }),
        ));
    }

    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.follow_toggle_rect,
        radii: [5.0; 4],
        fill: CollabTimelineColors::draw2d(if state.follow_enabled {
            colors.accent_soft
        } else {
            colors.card_bg
        }),
        stroke: CollabTimelineColors::draw2d(if state.follow_enabled {
            colors.accent_primary
        } else {
            colors.border_strong
        }),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.follow_toggle_rect.origin.x + 8.0,
            layout.follow_toggle_rect.origin.y + 6.0,
            layout.follow_toggle_rect.size.width - 16.0,
            16.0,
        ),
        if state.follow_enabled {
            COPY_FOLLOW_ON
        } else {
            COPY_FOLLOW_OFF
        },
        10.5,
        CollabTimelineColors::draw2d(colors.text_primary),
    ));

    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.peer_strip_rect,
        radii: [8.0; 4],
        fill: CollabTimelineColors::draw2d(colors.card_bg),
        stroke: CollabTimelineColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.peer_strip_rect.origin.x + 10.0,
            layout.peer_strip_rect.origin.y + 4.0,
            120.0,
            14.0,
        ),
        COPY_PEERS_SECTION_TITLE,
        10.5,
        CollabTimelineColors::draw2d(colors.text_secondary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.peer_strip_rect.origin.x + 132.0,
            layout.peer_strip_rect.origin.y + 4.0,
            240.0,
            14.0,
        ),
        format_follow_target(state.followed_peer_name.as_deref()),
        10.0,
        CollabTimelineColors::draw2d(colors.accent_primary),
    ));

    for (peer, chip_rect) in state
        .peers
        .iter()
        .take(MAX_VISIBLE_PEERS)
        .zip(layout.peer_chips.iter())
    {
        let fill = if peer.is_followed {
            colors.accent_soft
        } else {
            colors.panel_bg
        };
        let stroke = if peer.is_followed {
            colors.accent_primary
        } else {
            colors.border_subtle
        };
        cmds.push(Draw2dCommand::RoundedRect {
            rect: chip_rect.rect,
            radii: [6.0; 4],
            fill: CollabTimelineColors::draw2d(fill),
            stroke: CollabTimelineColors::draw2d(stroke),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(
                chip_rect.rect.origin.x + 6.0,
                chip_rect.rect.origin.y + 13.0,
                8.0,
                8.0,
            ),
            radii: [4.0; 4],
            fill: CollabTimelineColors::draw2d(if peer.is_playing {
                colors.status_success
            } else {
                colors.border_strong
            }),
            stroke: CollabTimelineColors::draw2d(colors.border_subtle),
            stroke_width: 0.5,
            opacity: 1.0,
        });
        let play_state = if peer.is_playing {
            COPY_PEER_PLAYING
        } else {
            COPY_PEER_IDLE
        };
        let line1 = if peer.is_followed {
            format!("{} · {}", peer.display_name, COPY_FOLLOW_BADGE)
        } else {
            peer.display_name.clone()
        };
        cmds.push(Draw2dCommand::text(
            Rect::new(
                chip_rect.rect.origin.x + 18.0,
                chip_rect.rect.origin.y + 3.0,
                (chip_rect.rect.size.width - 22.0).max(24.0),
                14.0,
            ),
            line1,
            9.5,
            CollabTimelineColors::draw2d(colors.text_primary),
        ));
        cmds.push(Draw2dCommand::text(
            Rect::new(
                chip_rect.rect.origin.x + 18.0,
                chip_rect.rect.origin.y + 17.0,
                (chip_rect.rect.size.width - 22.0).max(24.0),
                13.0,
            ),
            format!("{} · {}", peer.role_label_zh, play_state),
            8.5,
            CollabTimelineColors::draw2d(colors.text_secondary),
        ));
    }

    cmds.len().saturating_sub(start)
}

fn push_timeline_area(
    cmds: &mut Vec<Draw2dCommand>,
    state: &CollabTimelineUiSnapshot,
    layout: &CollabTimelineLayout,
    colors: &CollabTimelineColors,
) -> usize {
    let start = cmds.len();
    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.timeline_rect,
        radii: [8.0; 4],
        fill: CollabTimelineColors::draw2d(colors.card_bg),
        stroke: CollabTimelineColors::draw2d(colors.border_strong),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.timeline_rect.origin.x + 12.0,
            layout.timeline_rect.origin.y + 6.0,
            160.0,
            16.0,
        ),
        COPY_TIMELINE_SECTION_TITLE,
        11.0,
        CollabTimelineColors::draw2d(colors.text_primary),
    ));
    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.ruler_rect,
        radii: [4.0; 4],
        fill: CollabTimelineColors::draw2d(colors.lcd_bg),
        stroke: CollabTimelineColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    for tick_idx in 0..=8u32 {
        let ratio = (tick_idx as f32) / 8.0;
        let tx = layout.ruler_rect.origin.x + ratio * layout.ruler_rect.size.width;
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(tx, layout.ruler_rect.origin.y + 14.0, 1.0, 12.0),
            radii: [0.0; 4],
            fill: CollabTimelineColors::draw2d(colors.border_strong),
            stroke: CollabTimelineColors::draw2d(colors.border_strong),
            stroke_width: 0.5,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(tx + 2.0, layout.ruler_rect.origin.y + 2.0, 42.0, 12.0),
            format!("0{tick_idx}:00"),
            8.5,
            CollabTimelineColors::draw2d(colors.lcd_digits),
        ));
    }

    let filtered: Vec<_> = state
        .pins
        .iter()
        .filter(|pin| state.active_filter.matches_status(pin.status_code))
        .take(MAX_VISIBLE_PINS)
        .collect();

    if filtered.is_empty() {
        cmds.push(Draw2dCommand::text(
            Rect::new(
                layout.timeline_rect.origin.x + 24.0,
                layout.ruler_rect.origin.y + layout.ruler_rect.size.height + 28.0,
                320.0,
                18.0,
            ),
            COPY_TIMELINE_EMPTY,
            11.0,
            CollabTimelineColors::draw2d(colors.text_secondary),
        ));
    } else {
        for (pin, pin_rect) in filtered.iter().zip(layout.pin_rects.iter()) {
            let (fill, stroke) = status_palette(colors, pin.status_code);
            let active_stroke = if pin.selected {
                colors.accent_primary
            } else {
                stroke
            };
            cmds.push(Draw2dCommand::RoundedRect {
                rect: Rect::new(
                    pin_rect.anchor_x,
                    layout.ruler_rect.origin.y + layout.ruler_rect.size.height,
                    1.5,
                    (pin_rect.rect.origin.y
                        - (layout.ruler_rect.origin.y + layout.ruler_rect.size.height))
                        .max(4.0),
                ),
                radii: [0.0; 4],
                fill: CollabTimelineColors::draw2d(active_stroke),
                stroke: CollabTimelineColors::draw2d(active_stroke),
                stroke_width: 0.5,
                opacity: 1.0,
            });
            cmds.push(Draw2dCommand::RoundedRect {
                rect: pin_rect.rect,
                radii: [6.0; 4],
                fill: CollabTimelineColors::draw2d(fill),
                stroke: CollabTimelineColors::draw2d(active_stroke),
                stroke_width: if pin.selected { 2.0 } else { 1.0 },
                opacity: 1.0,
            });
            cmds.push(Draw2dCommand::text(
                Rect::new(
                    pin_rect.rect.origin.x + 4.0,
                    pin_rect.rect.origin.y + 3.0,
                    pin_rect.rect.size.width - 8.0,
                    11.0,
                ),
                pin.timecode_label.clone(),
                8.5,
                CollabTimelineColors::draw2d(colors.text_primary),
            ));
            cmds.push(Draw2dCommand::text(
                Rect::new(
                    pin_rect.rect.origin.x + 4.0,
                    pin_rect.rect.origin.y + 14.0,
                    pin_rect.rect.size.width - 8.0,
                    10.0,
                ),
                format!("{} · {}", pin.reply_count, status_label_zh(pin.status_code)),
                8.0,
                CollabTimelineColors::draw2d(colors.text_secondary),
            ));
        }
    }

    cmds.len().saturating_sub(start)
}

fn push_detail_card(
    cmds: &mut Vec<Draw2dCommand>,
    state: &CollabTimelineUiSnapshot,
    layout: &CollabTimelineLayout,
    colors: &CollabTimelineColors,
) -> usize {
    let start = cmds.len();
    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.detail_rect,
        radii: [8.0; 4],
        fill: CollabTimelineColors::draw2d(colors.card_bg),
        stroke: CollabTimelineColors::draw2d(colors.border_strong),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.detail_rect.origin.x + 12.0,
            layout.detail_rect.origin.y + 8.0,
            140.0,
            16.0,
        ),
        COPY_DETAIL_SECTION_TITLE,
        11.0,
        CollabTimelineColors::draw2d(colors.text_primary),
    ));

    let selected = state
        .selected_thread_id
        .as_deref()
        .and_then(|id| state.pins.iter().find(|p| p.thread_id == id));

    if let Some(pin) = selected {
        let (badge_fill, badge_stroke) = status_palette(colors, pin.status_code);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(
                layout.detail_rect.origin.x + 150.0,
                layout.detail_rect.origin.y + 7.0,
                72.0,
                20.0,
            ),
            radii: [4.0; 4],
            fill: CollabTimelineColors::draw2d(badge_fill),
            stroke: CollabTimelineColors::draw2d(badge_stroke),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                layout.detail_rect.origin.x + 158.0,
                layout.detail_rect.origin.y + 10.0,
                56.0,
                14.0,
            ),
            status_label_zh(pin.status_code),
            9.5,
            CollabTimelineColors::draw2d(colors.text_primary),
        ));
        cmds.push(Draw2dCommand::text(
            Rect::new(
                layout.detail_rect.origin.x + 12.0,
                layout.detail_rect.origin.y + 34.0,
                (layout.detail_rect.size.width - 24.0).max(160.0),
                20.0,
            ),
            format!(
                "{} · {} · {}",
                pin.timecode_label,
                pin.title,
                format_reply_count(pin.reply_count)
            ),
            11.0,
            CollabTimelineColors::draw2d(colors.text_primary),
        ));
        if let Some(jump_rect) = layout.jump_button_rect {
            cmds.push(Draw2dCommand::RoundedRect {
                rect: jump_rect,
                radii: [5.0; 4],
                fill: CollabTimelineColors::draw2d(colors.accent_primary),
                stroke: CollabTimelineColors::draw2d(colors.accent_primary),
                stroke_width: 1.0,
                opacity: 1.0,
            });
            cmds.push(Draw2dCommand::text(
                Rect::new(
                    jump_rect.origin.x + 10.0,
                    jump_rect.origin.y + 6.0,
                    jump_rect.size.width - 20.0,
                    14.0,
                ),
                COPY_BTN_JUMP_TIMECODE,
                10.0,
                CollabTimelineColors::draw2d(colors.text_on_accent),
            ));
        }
        for btn in &layout.status_buttons {
            let is_current = pin.status_code == btn.status_code;
            let (bf, bs) = if is_current {
                status_palette(colors, btn.status_code)
            } else {
                (colors.panel_bg, colors.border_subtle)
            };
            cmds.push(Draw2dCommand::RoundedRect {
                rect: btn.rect,
                radii: [5.0; 4],
                fill: CollabTimelineColors::draw2d(bf),
                stroke: CollabTimelineColors::draw2d(bs),
                stroke_width: 1.0,
                opacity: 1.0,
            });
            cmds.push(Draw2dCommand::text(
                Rect::new(
                    btn.rect.origin.x + 8.0,
                    btn.rect.origin.y + 6.0,
                    btn.rect.size.width - 16.0,
                    14.0,
                ),
                status_button_label(btn.status_code),
                9.5,
                CollabTimelineColors::draw2d(colors.text_primary),
            ));
        }
    } else {
        cmds.push(Draw2dCommand::text(
            Rect::new(
                layout.detail_rect.origin.x + 12.0,
                layout.detail_rect.origin.y + 42.0,
                (layout.detail_rect.size.width - 24.0).max(160.0),
                18.0,
            ),
            COPY_DETAIL_EMPTY,
            10.5,
            CollabTimelineColors::draw2d(colors.text_secondary),
        ));
    }

    cmds.len().saturating_sub(start)
}

#[must_use]
pub fn build_collab_timeline_commands(
    state: &CollabTimelineUiSnapshot,
    theme_id: DawThemeId,
    width_px: f32,
    height_px: f32,
) -> (Vec<Draw2dCommand>, CollabTimelineRenderStats) {
    let layout = compute_layout(state, width_px, height_px);
    let colors = CollabTimelineColors::for_theme(theme_id);
    let mut cmds = Vec::with_capacity(240);

    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(0.0, 0.0, layout.width, layout.height),
        radii: [0.0; 4],
        fill: CollabTimelineColors::draw2d(colors.canvas_bg),
        stroke: CollabTimelineColors::draw2d(colors.canvas_bg),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    let peer_strip_primitives = push_toolbar_and_peers(&mut cmds, state, &layout, &colors);
    let timeline_primitives = push_timeline_area(&mut cmds, state, &layout, &colors);
    let detail_card_primitives = push_detail_card(&mut cmds, state, &layout, &colors);

    let stats = CollabTimelineRenderStats {
        total_primitives: cmds.len(),
        peer_strip_primitives,
        timeline_primitives,
        detail_card_primitives,
    };
    (cmds, stats)
}

#[must_use]
pub fn count_collab_timeline_primitives(
    state: &CollabTimelineUiSnapshot,
    theme_id: DawThemeId,
    width_px: f32,
    height_px: f32,
) -> CollabTimelineRenderStats {
    build_collab_timeline_commands(state, theme_id, width_px, height_px).1
}

pub fn build_collab_timeline_view(
    state: &CollabTimelineUiSnapshot,
    theme_id: DawThemeId,
    width_px: f32,
    height_px: f32,
    view: &mut ViewBuilder<'_>,
) -> CollabTimelineRenderStats {
    let w = width_px.max(640.0);
    let h = height_px.max(420.0);
    let inner_w = (w - 20.0).max(620.0);
    let canvas_h = (h - 92.0).max(320.0);
    let colors = CollabTimelineColors::for_theme(theme_id);
    let (cmds, stats) = build_collab_timeline_commands(state, theme_id, inner_w, canvas_h);

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(w))
        .height(Dim::px(h))
        .fill_rgba(colors.panel_bg.to_rgba_array())
        .padding(Edges::ltrb(10.0, 8.0, 10.0, 8.0))
        .gap(8.0);

    view.container(KEY_ROOT, root_desc, |root| {
        let header_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .fill_rgba(colors.card_bg.to_rgba_array())
            .padding(Edges::ltrb(10.0, 6.0, 10.0, 6.0))
            .gap(10.0);
        root.container(KEY_HEADER, header_desc, |header| {
            header.text(
                ui_hash("daw_collab_review_timeline_title"),
                COPY_PANEL_TITLE,
                TextStyle::sized(14.5),
            );
            header.text(
                ui_hash("daw_collab_review_timeline_subtitle"),
                COPY_PANEL_SUBTITLE,
                TextStyle::sized(10.5),
            );
            header.badge(
                ui_hash("daw_collab_review_timeline_summary_badge"),
                BadgeDesc::label(format_summary_counts(
                    state.open_count,
                    state.changes_requested_count,
                    state.approved_count,
                )),
            );
        });

        root.canvas_draw_list(KEY_CANVAS, Some(Vec2::new(inner_w, canvas_h)), cmds);
        root.declare_semantic(KEY_CANVAS, Role::Group, COPY_ACC_TIMELINE);
        root.declare_semantic(
            ui_hash("daw_collab_review_peers_acc"),
            Role::Group,
            COPY_ACC_PEERS,
        );
        root.declare_semantic(
            ui_hash("daw_collab_review_detail_acc"),
            Role::Group,
            COPY_ACC_DETAIL,
        );

        let footer_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .fill_rgba(colors.card_bg.to_rgba_array())
            .padding(Edges::ltrb(10.0, 5.0, 10.0, 5.0))
            .gap(10.0);
        root.container(KEY_FOOTER, footer_desc, |footer| {
            footer.text(
                ui_hash("daw_collab_review_timeline_footer_hint"),
                COPY_FOOTER_HINT,
                TextStyle::sized(10.0),
            );
            footer.badge(
                ui_hash("daw_collab_review_timeline_theme_badge"),
                BadgeDesc::label(theme_id.display_name()),
            );
        });

        root.declare_semantic(KEY_ROOT, Role::Group, COPY_ACC_ROOT);
    });

    stats
}
