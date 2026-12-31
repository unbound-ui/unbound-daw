use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::playlist_version_lanes_ui::copy::{
    COPY_FOOTER_HINT, COPY_PIN_ACTION, COPY_UNPIN_ACTION, UI_COPY_CATALOG, format_diff_counts_zh,
    format_track_meta_zh,
};
use crate::views::playlist_version_lanes_ui::state::{
    MAX_VERSION_LANES_PRIMITIVES, VersionLanesAction, VersionLanesRect, VersionLanesRenderStats,
    VersionLanesViewState,
};
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

const OUTER_PAD: f32 = 10.0;
const HEADER_HEIGHT: f32 = 42.0;
const FOOTER_HEIGHT: f32 = 24.0;
const ROW_HEIGHT: f32 = 44.0;
const ROW_GAP: f32 = 6.0;
const CLONE_BTN_WIDTH: f32 = 76.0;
const ACTION_BTN_HEIGHT: f32 = 22.0;
const PIN_BTN_WIDTH: f32 = 58.0;
const SWITCH_BTN_WIDTH: f32 = 44.0;
const PROMOTE_BTN_WIDTH: f32 = 66.0;
const ACTION_BTN_GAP: f32 = 4.0;
const BADGE_HEIGHT: f32 = 16.0;
const BADGE_ACTIVE_WIDTH: f32 = 36.0;
const BADGE_PINNED_WIDTH: f32 = 48.0;
const DIFF_BAR_HEIGHT: f32 = 6.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VersionLanesThemeColors {
    pub theme_id: DawThemeId,
    pub panel_bg: Draw2dColor,
    pub card_bg: Draw2dColor,
    pub row_active_bg: Draw2dColor,
    pub row_selected_bg: Draw2dColor,
    pub border_subtle: Draw2dColor,
    pub border_strong: Draw2dColor,
    pub divider: Draw2dColor,
    pub text_primary: Draw2dColor,
    pub text_secondary: Draw2dColor,
    pub text_on_accent: Draw2dColor,
    pub accent_primary: Draw2dColor,
    pub accent_soft: Draw2dColor,
    pub selection_border: Draw2dColor,
    pub diff_track_bg: Draw2dColor,
    pub diff_added: Draw2dColor,
    pub diff_removed: Draw2dColor,
    pub diff_modified: Draw2dColor,
    pub badge_active_bg: Draw2dColor,
    pub badge_pinned_bg: Draw2dColor,
    pub transparent: Draw2dColor,
}

impl VersionLanesThemeColors {
    #[must_use]
    pub const fn for_theme(theme_id: DawThemeId) -> Self {
        let tokens = StudioThemeTokens::for_theme(theme_id);
        Self {
            theme_id: tokens.id,
            panel_bg: tokens.surface.panel.to_draw2d(),
            card_bg: tokens.surface.card.to_draw2d(),
            row_active_bg: tokens.accent.soft.to_draw2d(),
            row_selected_bg: tokens.accent.selection_fill.to_draw2d(),
            border_subtle: tokens.border.subtle.to_draw2d(),
            border_strong: tokens.border.strong.to_draw2d(),
            divider: tokens.border.divider.to_draw2d(),
            text_primary: tokens.text.primary.to_draw2d(),
            text_secondary: tokens.text.secondary.to_draw2d(),
            text_on_accent: tokens.text.on_accent.to_draw2d(),
            accent_primary: tokens.accent.primary.to_draw2d(),
            accent_soft: tokens.accent.soft.to_draw2d(),
            selection_border: tokens.accent.selection_border.to_draw2d(),
            diff_track_bg: tokens.acoustic_meter.track_bg.to_draw2d(),
            diff_added: tokens.status.success.to_draw2d(),
            diff_removed: tokens.status.error.to_draw2d(),
            diff_modified: tokens.status.warning.to_draw2d(),
            badge_active_bg: tokens.accent.primary.to_draw2d(),
            badge_pinned_bg: tokens.status.warning_soft.to_draw2d(),
            transparent: Draw2dColor::Token(Token::NONE),
        }
    }

    #[must_use]
    pub const fn for_theme_index(index: usize) -> Self {
        let theme_id = match DawThemeId::from_index(index) {
            Some(id) => id,
            None => DawThemeId::Dark,
        };
        Self::for_theme(theme_id)
    }
}

#[derive(Debug, Clone, PartialEq)]
struct RowHitRects {
    version_id: u64,
    row: VersionLanesRect,
    pin_button: VersionLanesRect,
    switch_button: VersionLanesRect,
    promote_button: VersionLanesRect,
}

#[derive(Debug, Clone, PartialEq)]
struct LayoutGeometry {
    panel: VersionLanesRect,
    clone_button: VersionLanesRect,
    empty_box: Option<VersionLanesRect>,
    rows: Vec<RowHitRects>,
}

fn sanitize_bounds(bounds: &VersionLanesRect) -> VersionLanesRect {
    let x = if bounds.x.is_finite() { bounds.x } else { 0.0 };
    let y = if bounds.y.is_finite() { bounds.y } else { 0.0 };
    let width = if bounds.width.is_finite() {
        bounds.width.max(0.0)
    } else {
        0.0
    };
    let height = if bounds.height.is_finite() {
        bounds.height.max(0.0)
    } else {
        0.0
    };
    VersionLanesRect::new(x, y, width, height)
}

fn to_draw_rect(rect: &VersionLanesRect) -> Rect {
    Rect::new(rect.x, rect.y, rect.width.max(0.0), rect.height.max(0.0))
}

fn compute_geometry(bounds: VersionLanesRect, state: &VersionLanesViewState) -> LayoutGeometry {
    let panel = sanitize_bounds(&bounds);
    let inner_w = (panel.width - OUTER_PAD * 2.0).max(0.0);
    let clone_w = CLONE_BTN_WIDTH.min(inner_w);
    let clone_x = panel.x + OUTER_PAD + (inner_w - clone_w).max(0.0);
    let clone_y = panel.y + 10.0;
    let clone_button = VersionLanesRect::new(clone_x, clone_y, clone_w, ACTION_BTN_HEIGHT);

    let visible = state.visible_rows();
    let list_top = panel.y + OUTER_PAD + HEADER_HEIGHT;
    let available_h = (panel.height - OUTER_PAD * 2.0 - HEADER_HEIGHT - FOOTER_HEIGHT).max(0.0);

    if visible.is_empty() {
        let empty_h = available_h.min(72.0);
        let empty_box = Some(VersionLanesRect::new(
            panel.x + OUTER_PAD,
            list_top,
            inner_w,
            empty_h,
        ));
        return LayoutGeometry {
            panel,
            clone_button,
            empty_box,
            rows: Vec::new(),
        };
    }

    let mut rows = Vec::with_capacity(visible.len());
    let total_btn_w = PIN_BTN_WIDTH + SWITCH_BTN_WIDTH + PROMOTE_BTN_WIDTH + ACTION_BTN_GAP * 2.0;
    for (idx, row) in visible.iter().enumerate() {
        let y = list_top + idx as f32 * (ROW_HEIGHT + ROW_GAP);
        let row_rect = VersionLanesRect::new(panel.x + OUTER_PAD, y, inner_w, ROW_HEIGHT);
        let btn_y = y + (ROW_HEIGHT - ACTION_BTN_HEIGHT) * 0.5;
        let show_full_btns = inner_w >= total_btn_w + 16.0;

        let (pin_w, switch_w, promote_w) = if show_full_btns {
            (PIN_BTN_WIDTH, SWITCH_BTN_WIDTH, PROMOTE_BTN_WIDTH)
        } else {
            let scaled = (inner_w - ACTION_BTN_GAP * 2.0).max(0.0) / 3.0;
            (scaled, scaled, scaled)
        };

        let promote_x = row_rect.x + row_rect.width - 6.0 - promote_w;
        let switch_x = promote_x - ACTION_BTN_GAP - switch_w;
        let pin_x = switch_x - ACTION_BTN_GAP - pin_w;

        rows.push(RowHitRects {
            version_id: row.version_id,
            row: row_rect,
            pin_button: VersionLanesRect::new(pin_x.max(panel.x + OUTER_PAD), btn_y, pin_w, ACTION_BTN_HEIGHT),
            switch_button: VersionLanesRect::new(switch_x.max(panel.x + OUTER_PAD), btn_y, switch_w, ACTION_BTN_HEIGHT),
            promote_button: VersionLanesRect::new(promote_x.max(panel.x + OUTER_PAD), btn_y, promote_w, ACTION_BTN_HEIGHT),
        });
    }

    LayoutGeometry {
        panel,
        clone_button,
        empty_box: None,
        rows,
    }
}

#[must_use]
pub fn build_version_lanes_layout(
    bounds: VersionLanesRect,
    state: &VersionLanesViewState,
) -> (Vec<VersionLanesRect>, VersionLanesRenderStats) {
    let geometry = compute_geometry(bounds.clone(), state);
    let (cmds, stats) = build_version_lanes_draw_commands(bounds, state);
    let mut rects = Vec::with_capacity(2 + geometry.rows.len() * 4);
    rects.push(geometry.panel);
    rects.push(geometry.clone_button);
    if let Some(empty_box) = geometry.empty_box {
        rects.push(empty_box);
    }
    for row in geometry.rows {
        rects.push(row.row);
        rects.push(row.pin_button);
        rects.push(row.switch_button);
        rects.push(row.promote_button);
    }
    let final_stats = VersionLanesRenderStats {
        primitive_count: cmds.len().min(MAX_VERSION_LANES_PRIMITIVES),
        visible_row_count: stats.visible_row_count,
        badge_count: stats.badge_count,
    };
    (rects, final_stats)
}

#[must_use]
pub fn build_version_lanes_draw_commands(
    bounds: VersionLanesRect,
    state: &VersionLanesViewState,
) -> (Vec<Draw2dCommand>, VersionLanesRenderStats) {
    let geometry = compute_geometry(bounds, state);
    let colors = VersionLanesThemeColors::for_theme_index(state.active_theme_index);
    let visible = state.visible_rows();
    let mut cmds = Vec::with_capacity(256);
    let mut badge_count = 0usize;

    cmds.push(Draw2dCommand::RoundedRect {
        rect: to_draw_rect(&geometry.panel),
        radii: [8.0; 4],
        fill: colors.panel_bg,
        stroke: colors.border_strong,
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let title_w = (geometry.panel.width - OUTER_PAD * 2.0 - geometry.clone_button.width - 8.0)
        .max(0.0);
    cmds.push(Draw2dCommand::text(
        Rect::new(
            geometry.panel.x + OUTER_PAD,
            geometry.panel.y + 8.0,
            title_w,
            18.0,
        ),
        UI_COPY_CATALOG.panel_title,
        13.5,
        colors.text_primary,
    ));

    let meta_text = format_track_meta_zh(&state.track_name, state.rows.len());
    cmds.push(Draw2dCommand::text(
        Rect::new(
            geometry.panel.x + OUTER_PAD,
            geometry.panel.y + 26.0,
            title_w,
            14.0,
        ),
        meta_text,
        10.5,
        colors.text_secondary,
    ));

    cmds.push(Draw2dCommand::RoundedRect {
        rect: to_draw_rect(&geometry.clone_button),
        radii: [5.0; 4],
        fill: colors.accent_primary,
        stroke: colors.transparent,
        stroke_width: 0.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            geometry.clone_button.x + 6.0,
            geometry.clone_button.y + 4.0,
            (geometry.clone_button.width - 12.0).max(0.0),
            14.0,
        ),
        UI_COPY_CATALOG.clone_button,
        10.5,
        colors.text_on_accent,
    ));

    let header_line_y = geometry.panel.y + OUTER_PAD + HEADER_HEIGHT - 6.0;
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(geometry.panel.x + OUTER_PAD, header_line_y),
        end: Vec2::new(
            geometry.panel.x + geometry.panel.width - OUTER_PAD,
            header_line_y,
        ),
        color: colors.divider,
        width: 1.0,
        opacity: 1.0,
    });

    if let Some(empty_box) = &geometry.empty_box {
        cmds.push(Draw2dCommand::RoundedRect {
            rect: to_draw_rect(empty_box),
            radii: [6.0; 4],
            fill: colors.card_bg,
            stroke: colors.border_subtle,
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                empty_box.x + 12.0,
                empty_box.y + (empty_box.height - 16.0).max(0.0) * 0.5,
                (empty_box.width - 24.0).max(0.0),
                16.0,
            ),
            UI_COPY_CATALOG.empty_hint,
            11.0,
            colors.text_secondary,
        ));
    } else {
        for (row, hit) in visible.iter().zip(geometry.rows.iter()) {
            let is_selected = state.selected_version_id == Some(row.version_id);
            let row_fill = if row.is_active {
                colors.row_active_bg
            } else if is_selected {
                colors.row_selected_bg
            } else {
                colors.card_bg
            };
            let row_stroke = if is_selected {
                colors.selection_border
            } else if row.is_active {
                colors.accent_primary
            } else {
                colors.border_subtle
            };

            cmds.push(Draw2dCommand::RoundedRect {
                rect: to_draw_rect(&hit.row),
                radii: [6.0; 4],
                fill: row_fill,
                stroke: row_stroke,
                stroke_width: 1.0,
                opacity: 1.0,
            });

            cmds.push(Draw2dCommand::RoundedRect {
                rect: Rect::new(hit.row.x + 2.0, hit.row.y + 4.0, 3.0, (hit.row.height - 8.0).max(0.0)),
                radii: [1.5; 4],
                fill: if row.is_active {
                    colors.accent_primary
                } else {
                    colors.transparent
                },
                stroke: colors.transparent,
                stroke_width: 0.0,
                opacity: 1.0,
            });

            let left_x = hit.row.x + 12.0;
            let content_right = (hit.pin_button.x - 8.0).max(left_x);
            let content_w = (content_right - left_x).max(0.0);

            cmds.push(Draw2dCommand::text(
                Rect::new(left_x, hit.row.y + 5.0, (content_w * 0.58).max(0.0), 16.0),
                row.display_name.as_str(),
                11.5,
                colors.text_primary,
            ));

            let mut badge_x = left_x + (content_w * 0.60).max(0.0);
            if row.is_active && badge_x + BADGE_ACTIVE_WIDTH <= content_right {
                cmds.push(Draw2dCommand::RoundedRect {
                    rect: Rect::new(badge_x, hit.row.y + 5.0, BADGE_ACTIVE_WIDTH, BADGE_HEIGHT),
                    radii: [4.0; 4],
                    fill: colors.badge_active_bg,
                    stroke: colors.transparent,
                    stroke_width: 0.0,
                    opacity: 1.0,
                });
                cmds.push(Draw2dCommand::text(
                    Rect::new(badge_x + 4.0, hit.row.y + 6.0, BADGE_ACTIVE_WIDTH - 8.0, 14.0),
                    UI_COPY_CATALOG.active_badge,
                    9.5,
                    colors.text_on_accent,
                ));
                badge_x += BADGE_ACTIVE_WIDTH + 4.0;
                badge_count += 1;
            } else if row.is_active {
                badge_count += 1;
            }

            if row.is_pinned && badge_x + BADGE_PINNED_WIDTH <= content_right {
                cmds.push(Draw2dCommand::RoundedRect {
                    rect: Rect::new(badge_x, hit.row.y + 5.0, BADGE_PINNED_WIDTH, BADGE_HEIGHT),
                    radii: [4.0; 4],
                    fill: colors.badge_pinned_bg,
                    stroke: colors.border_subtle,
                    stroke_width: 1.0,
                    opacity: 1.0,
                });
                cmds.push(Draw2dCommand::text(
                    Rect::new(badge_x + 4.0, hit.row.y + 6.0, BADGE_PINNED_WIDTH - 8.0, 14.0),
                    UI_COPY_CATALOG.pinned_badge,
                    9.5,
                    colors.text_primary,
                ));
                badge_count += 1;
            } else if row.is_pinned {
                badge_count += 1;
            }

            let diff_bar_w = (content_w * 0.42).max(0.0);
            let diff_bar_y = hit.row.y + 28.0;
            cmds.push(Draw2dCommand::RoundedRect {
                rect: Rect::new(left_x, diff_bar_y, diff_bar_w, DIFF_BAR_HEIGHT),
                radii: [3.0; 4],
                fill: colors.diff_track_bg,
                stroke: colors.transparent,
                stroke_width: 0.0,
                opacity: 1.0,
            });

            let total_diff = row.total_diff_count();
            if total_diff > 0 && diff_bar_w > 0.0 {
                let mut seg_x = left_x;
                let total_f = total_diff as f32;
                let segments = [
                    (row.added_count, colors.diff_added),
                    (row.removed_count, colors.diff_removed),
                    (row.modified_count, colors.diff_modified),
                ];
                for (count, seg_color) in segments {
                    if count == 0 {
                        continue;
                    }
                    let seg_w = (diff_bar_w * (count as f32 / total_f)).max(2.0);
                    let clamped_w = seg_w.min((left_x + diff_bar_w - seg_x).max(0.0));
                    if clamped_w <= 0.0 {
                        continue;
                    }
                    cmds.push(Draw2dCommand::RoundedRect {
                        rect: Rect::new(seg_x, diff_bar_y, clamped_w, DIFF_BAR_HEIGHT),
                        radii: [2.0; 4],
                        fill: seg_color,
                        stroke: colors.transparent,
                        stroke_width: 0.0,
                        opacity: 1.0,
                    });
                    seg_x += clamped_w;
                }
            }

            let diff_label = format_diff_counts_zh(
                row.added_count,
                row.removed_count,
                row.modified_count,
            );
            let diff_text_x = left_x + diff_bar_w + 8.0;
            let diff_text_w = (content_right - diff_text_x).max(0.0);
            cmds.push(Draw2dCommand::text(
                Rect::new(diff_text_x, hit.row.y + 24.0, diff_text_w, 14.0),
                diff_label,
                9.5,
                colors.text_secondary,
            ));

            let pin_label = if row.is_pinned {
                COPY_UNPIN_ACTION
            } else {
                COPY_PIN_ACTION
            };
            cmds.push(Draw2dCommand::RoundedRect {
                rect: to_draw_rect(&hit.pin_button),
                radii: [4.0; 4],
                fill: if row.is_pinned {
                    colors.badge_pinned_bg
                } else {
                    colors.panel_bg
                },
                stroke: colors.border_subtle,
                stroke_width: 1.0,
                opacity: 1.0,
            });
            cmds.push(Draw2dCommand::text(
                Rect::new(
                    hit.pin_button.x + 4.0,
                    hit.pin_button.y + 4.0,
                    (hit.pin_button.width - 8.0).max(0.0),
                    14.0,
                ),
                pin_label,
                9.5,
                colors.text_primary,
            ));

            cmds.push(Draw2dCommand::RoundedRect {
                rect: to_draw_rect(&hit.switch_button),
                radii: [4.0; 4],
                fill: if row.is_active {
                    colors.accent_soft
                } else {
                    colors.panel_bg
                },
                stroke: if row.is_active {
                    colors.accent_primary
                } else {
                    colors.border_subtle
                },
                stroke_width: 1.0,
                opacity: 1.0,
            });
            cmds.push(Draw2dCommand::text(
                Rect::new(
                    hit.switch_button.x + 4.0,
                    hit.switch_button.y + 4.0,
                    (hit.switch_button.width - 8.0).max(0.0),
                    14.0,
                ),
                UI_COPY_CATALOG.switch_button,
                9.5,
                colors.text_primary,
            ));

            cmds.push(Draw2dCommand::RoundedRect {
                rect: to_draw_rect(&hit.promote_button),
                radii: [4.0; 4],
                fill: colors.accent_primary,
                stroke: colors.transparent,
                stroke_width: 0.0,
                opacity: 1.0,
            });
            cmds.push(Draw2dCommand::text(
                Rect::new(
                    hit.promote_button.x + 4.0,
                    hit.promote_button.y + 4.0,
                    (hit.promote_button.width - 8.0).max(0.0),
                    14.0,
                ),
                UI_COPY_CATALOG.promote_button,
                9.5,
                colors.text_on_accent,
            ));
        }
    }

    let footer_y = (geometry.panel.y + geometry.panel.height - FOOTER_HEIGHT).max(geometry.panel.y);
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(geometry.panel.x + OUTER_PAD, footer_y),
        end: Vec2::new(geometry.panel.x + geometry.panel.width - OUTER_PAD, footer_y),
        color: colors.divider,
        width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            geometry.panel.x + OUTER_PAD,
            footer_y + 5.0,
            (geometry.panel.width - OUTER_PAD * 2.0).max(0.0),
            14.0,
        ),
        COPY_FOOTER_HINT,
        9.5,
        colors.text_secondary,
    ));

    let stats = VersionLanesRenderStats {
        primitive_count: cmds.len(),
        visible_row_count: visible.len(),
        badge_count,
    };
    (cmds, stats)
}

#[must_use]
pub fn handle_version_lanes_click(
    bounds: VersionLanesRect,
    state: &VersionLanesViewState,
    click_x: f32,
    click_y: f32,
) -> Option<VersionLanesAction> {
    let geometry = compute_geometry(bounds, state);
    if !geometry.panel.contains(click_x, click_y) {
        return None;
    }
    if geometry.clone_button.contains(click_x, click_y) {
        return Some(VersionLanesAction::CloneSelected);
    }
    for hit in &geometry.rows {
        if hit.promote_button.contains(click_x, click_y) {
            return Some(VersionLanesAction::PromoteWindow(hit.version_id));
        }
        if hit.switch_button.contains(click_x, click_y) {
            return Some(VersionLanesAction::SwitchActive(hit.version_id));
        }
        if hit.pin_button.contains(click_x, click_y) {
            return Some(VersionLanesAction::TogglePin(hit.version_id));
        }
        if hit.row.contains(click_x, click_y) {
            return Some(VersionLanesAction::SelectRow(hit.version_id));
        }
    }
    None
}
