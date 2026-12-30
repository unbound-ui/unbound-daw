use unbound_ui::math::Rect;
use unbound_ui::widgets::Draw2dCommand;

use crate::views::pack_manager::copy::{
    COPY_BTN_CANCEL, COPY_BTN_CONFIRM_UNINSTALL, COPY_BTN_CONFLICT_POLICY, COPY_BTN_INSTALL,
    COPY_BTN_INSTALLED, COPY_BTN_ROLLBACK, COPY_BTN_UNINSTALL, COPY_EMPTY_LIST,
    COPY_LICENSE_WHITEBOX, COPY_PANEL_SUBTITLE, COPY_PANEL_TITLE, category_label,
    conflict_choice_label, trust_badge_label,
};
use crate::views::pack_manager::state::{
    MAX_VISIBLE_PACK_ROWS, PackCategoryFilter, PackConflictChoice, PackManagerViewState,
    PackTrustBadge,
};
use crate::views::pack_manager::theme_bridge::PackManagerColors;
use crate::views::studio_theme::palette::Rgba8;

fn badge_color(badge: PackTrustBadge, colors: &PackManagerColors) -> Rgba8 {
    match badge {
        PackTrustBadge::Official => colors.status_success,
        PackTrustBadge::TrustedPublisher => colors.accent_primary,
        PackTrustBadge::Blocked => colors.status_error,
    }
}

pub fn push_header_commands(
    state: &PackManagerViewState,
    rect: Rect,
    colors: &PackManagerColors,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start = cmds.len();
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [8.0; 4],
        fill: PackManagerColors::draw2d(colors.panel_bg),
        stroke: PackManagerColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 14.0, rect.origin.y + 8.0, 260.0, 20.0),
        COPY_PANEL_TITLE,
        15.0,
        PackManagerColors::draw2d(colors.text_primary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 14.0,
            rect.origin.y + 30.0,
            (rect.size.x - 220.0).max(200.0),
            16.0,
        ),
        COPY_PANEL_SUBTITLE,
        10.0,
        PackManagerColors::draw2d(colors.text_secondary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + rect.size.x - 240.0,
            rect.origin.y + 18.0,
            226.0,
            18.0,
        ),
        state.status_message,
        10.0,
        PackManagerColors::draw2d(colors.accent_primary),
    ));
    cmds.len() - start
}

pub fn push_filter_commands(
    state: &PackManagerViewState,
    rect: Rect,
    colors: &PackManagerColors,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start = cmds.len();
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [8.0; 4],
        fill: PackManagerColors::draw2d(colors.panel_bg),
        stroke: PackManagerColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let pill_w = 96.0;
    let pill_h = 26.0;
    let gap = 8.0;
    let mut x = rect.origin.x + 10.0;
    let y = rect.origin.y + 7.0;

    for cat in PackCategoryFilter::ALL {
        let active = state.category == cat;
        let fill = if active {
            colors.selection_fill
        } else {
            colors.card_bg
        };
        let stroke = if active {
            colors.selection_border
        } else {
            colors.control_border
        };
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(x, y, pill_w, pill_h),
            radii: [6.0; 4],
            fill: PackManagerColors::draw2d(fill),
            stroke: PackManagerColors::draw2d(stroke),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(x + 8.0, y + 5.0, pill_w - 16.0, 16.0),
            category_label(cat),
            11.0,
            PackManagerColors::draw2d(colors.text_primary),
        ));
        x += pill_w + gap;
    }

    cmds.len() - start
}

pub fn push_list_commands(
    state: &PackManagerViewState,
    rect: Rect,
    colors: &PackManagerColors,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start = cmds.len();
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [8.0; 4],
        fill: PackManagerColors::draw2d(colors.panel_bg),
        stroke: PackManagerColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let filtered = state.filtered_indices();
    if filtered.is_empty() {
        cmds.push(Draw2dCommand::text(
            Rect::new(
                rect.origin.x + 16.0,
                rect.origin.y + 24.0,
                rect.size.x - 32.0,
                20.0,
            ),
            COPY_EMPTY_LIST,
            12.0,
            PackManagerColors::draw2d(colors.text_secondary),
        ));
        return cmds.len() - start;
    }

    let max_rows = state.visible_rows.clamp(1, MAX_VISIBLE_PACK_ROWS);
    let start_row = state.scroll_offset.min(filtered.len().saturating_sub(1));
    let end_row = (start_row + max_rows).min(filtered.len());
    let row_h = ((rect.size.y - 16.0) / (max_rows as f32)).clamp(38.0, 62.0);

    for (vis_idx, &item_idx) in filtered[start_row..end_row].iter().enumerate() {
        let Some(item) = state.items.get(item_idx) else {
            continue;
        };
        let row_y = rect.origin.y + 8.0 + (vis_idx as f32) * row_h;
        let is_selected = start_row + vis_idx == state.selected_index;
        let row_rect = Rect::new(rect.origin.x + 8.0, row_y, rect.size.x - 16.0, row_h - 6.0);
        let fill = if is_selected {
            colors.selection_fill
        } else {
            colors.card_bg
        };
        let stroke = if is_selected {
            colors.selection_border
        } else {
            colors.border_subtle
        };

        cmds.push(Draw2dCommand::RoundedRect {
            rect: row_rect,
            radii: [6.0; 4],
            fill: PackManagerColors::draw2d(fill),
            stroke: PackManagerColors::draw2d(stroke),
            stroke_width: 1.0,
            opacity: 1.0,
        });

        cmds.push(Draw2dCommand::text(
            Rect::new(
                row_rect.origin.x + 10.0,
                row_rect.origin.y + 5.0,
                row_rect.size.x * 0.58,
                18.0,
            ),
            item.display_name_zh.clone(),
            12.0,
            PackManagerColors::draw2d(colors.text_primary),
        ));

        let meta = format!("{} · {}", item.publisher_zh, item.version_label);
        cmds.push(Draw2dCommand::text(
            Rect::new(
                row_rect.origin.x + 10.0,
                row_rect.origin.y + 24.0,
                row_rect.size.x * 0.58,
                14.0,
            ),
            meta,
            10.0,
            PackManagerColors::draw2d(colors.text_secondary),
        ));

        let b_color = badge_color(item.trust_badge, colors);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(
                row_rect.origin.x + row_rect.size.x - 126.0,
                row_rect.origin.y + 8.0,
                116.0,
                22.0,
            ),
            radii: [5.0; 4],
            fill: PackManagerColors::draw2d(colors.overlay_bg),
            stroke: PackManagerColors::draw2d(b_color),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                row_rect.origin.x + row_rect.size.x - 120.0,
                row_rect.origin.y + 11.0,
                106.0,
                16.0,
            ),
            trust_badge_label(item.trust_badge),
            10.0,
            PackManagerColors::draw2d(b_color),
        ));
    }

    cmds.len() - start
}

pub fn push_detail_commands(
    state: &PackManagerViewState,
    rect: Rect,
    colors: &PackManagerColors,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start = cmds.len();
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [8.0; 4],
        fill: PackManagerColors::draw2d(colors.panel_bg),
        stroke: PackManagerColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let Some(item) = state.selected_item() else {
        return cmds.len() - start;
    };

    let x = rect.origin.x + 14.0;
    let w = (rect.size.x - 28.0).max(120.0);

    cmds.push(Draw2dCommand::text(
        Rect::new(x, rect.origin.y + 12.0, w, 22.0),
        item.display_name_zh.clone(),
        14.0,
        PackManagerColors::draw2d(colors.text_primary),
    ));

    cmds.push(Draw2dCommand::text(
        Rect::new(x, rect.origin.y + 38.0, w, 16.0),
        format!("{} · 版本 {}", item.publisher_zh, item.version_label),
        11.0,
        PackManagerColors::draw2d(colors.text_secondary),
    ));

    cmds.push(Draw2dCommand::text(
        Rect::new(x, rect.origin.y + 58.0, w, 16.0),
        COPY_LICENSE_WHITEBOX,
        10.0,
        PackManagerColors::draw2d(colors.status_success),
    ));

    let primary_label = if item.installed {
        COPY_BTN_INSTALLED
    } else {
        COPY_BTN_INSTALL
    };
    let primary_btn = Rect::new(x, rect.origin.y + 88.0, w, 30.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: primary_btn,
        radii: [6.0; 4],
        fill: PackManagerColors::draw2d(colors.accent_primary),
        stroke: PackManagerColors::draw2d(colors.accent_primary),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(x + 10.0, rect.origin.y + 95.0, w - 20.0, 16.0),
        primary_label,
        12.0,
        PackManagerColors::draw2d(colors.text_on_accent),
    ));

    let rollback_btn = Rect::new(x, rect.origin.y + 126.0, w, 28.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: rollback_btn,
        radii: [6.0; 4],
        fill: PackManagerColors::draw2d(colors.card_bg),
        stroke: PackManagerColors::draw2d(colors.control_border),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(x + 10.0, rect.origin.y + 132.0, w - 20.0, 16.0),
        COPY_BTN_ROLLBACK,
        11.0,
        PackManagerColors::draw2d(colors.text_primary),
    ));

    let conflict_btn = Rect::new(x, rect.origin.y + 162.0, w, 28.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: conflict_btn,
        radii: [6.0; 4],
        fill: PackManagerColors::draw2d(colors.card_bg),
        stroke: PackManagerColors::draw2d(colors.control_border),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(x + 10.0, rect.origin.y + 168.0, w - 20.0, 16.0),
        format!(
            "{}：{}",
            COPY_BTN_CONFLICT_POLICY,
            conflict_choice_label(state.conflict_choice)
        ),
        11.0,
        PackManagerColors::draw2d(colors.text_primary),
    ));

    let mut next_y = rect.origin.y + 198.0;
    if state.conflict_drawer_open {
        for choice in PackConflictChoice::ALL {
            let active = state.conflict_choice == choice;
            cmds.push(Draw2dCommand::RoundedRect {
                rect: Rect::new(x, next_y, w, 24.0),
                radii: [5.0; 4],
                fill: PackManagerColors::draw2d(if active {
                    colors.selection_fill
                } else {
                    colors.overlay_bg
                }),
                stroke: PackManagerColors::draw2d(if active {
                    colors.selection_border
                } else {
                    colors.border_subtle
                }),
                stroke_width: 1.0,
                opacity: 1.0,
            });
            cmds.push(Draw2dCommand::text(
                Rect::new(x + 10.0, next_y + 4.0, w - 20.0, 16.0),
                conflict_choice_label(choice),
                10.0,
                PackManagerColors::draw2d(colors.text_primary),
            ));
            next_y += 28.0;
        }
    }

    if state.uninstall_confirm_open {
        let half = (w - 8.0) * 0.5;
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(x, next_y, half, 28.0),
            radii: [6.0; 4],
            fill: PackManagerColors::draw2d(colors.status_error),
            stroke: PackManagerColors::draw2d(colors.status_error),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(x + 8.0, next_y + 6.0, half - 16.0, 16.0),
            COPY_BTN_CONFIRM_UNINSTALL,
            11.0,
            PackManagerColors::draw2d(colors.text_on_accent),
        ));
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(x + half + 8.0, next_y, half, 28.0),
            radii: [6.0; 4],
            fill: PackManagerColors::draw2d(colors.card_bg),
            stroke: PackManagerColors::draw2d(colors.control_border),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(x + half + 16.0, next_y + 6.0, half - 16.0, 16.0),
            COPY_BTN_CANCEL,
            11.0,
            PackManagerColors::draw2d(colors.text_primary),
        ));
    } else if item.installed {
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(x, next_y, w, 28.0),
            radii: [6.0; 4],
            fill: PackManagerColors::draw2d(colors.card_bg),
            stroke: PackManagerColors::draw2d(colors.status_error),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(x + 10.0, next_y + 6.0, w - 20.0, 16.0),
            COPY_BTN_UNINSTALL,
            11.0,
            PackManagerColors::draw2d(colors.status_error),
        ));
    }

    cmds.len() - start
}
