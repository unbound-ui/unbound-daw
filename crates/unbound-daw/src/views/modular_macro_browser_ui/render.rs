use unbound_app::ViewBuilder;
use unbound_app::prelude::{Dim, RawNodeDesc, Role};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::modular_macro_browser_ui::copy::{
    COPY_ACC_CANVAS, COPY_ACC_ROOT, COPY_BADGE_FEEDBACK_LOOP, COPY_BTN_ADD_MODULE,
    COPY_BTN_CLEAR_SEARCH, COPY_BTN_LOCATE, COPY_BTN_MUTE, COPY_BTN_REVERIFY, COPY_BTN_UNMUTE,
    COPY_EMPTY_MODULES, COPY_LABEL_CURVE_MODE, COPY_LABEL_RANGE_BOUNDS, COPY_LABEL_SELECTED_MACRO,
    COPY_MACRO_UNBOUND, COPY_PANEL_TITLE, COPY_SEARCH_PLACEHOLDER, COPY_SECTION_BROWSER,
    COPY_SECTION_BROWSER_HINT, COPY_SECTION_DIFF, COPY_SECTION_DIFF_HINT, COPY_SECTION_MACROS,
    COPY_SECTION_MACROS_HINT, COPY_SECTION_ROUTING, COPY_SECTION_ROUTING_HINT, category_label,
    curve_mode_label, diff_kind_label, diff_scope_label, format_checksum_readout,
    format_diff_counts, format_diff_header, format_macro_slot_title, format_match_count,
    format_module_meta, format_percent, format_range_span, format_route_summary,
    format_signed_depth, integrity_status_desc, integrity_status_label, signal_domain_label,
};
use crate::views::modular_macro_browser_ui::state::{
    BROWSER_PANEL_MAX_PRIMITIVES, DIFF_PANEL_MAX_PRIMITIVES, Draw2dContext, Draw2dRect,
    HEADER_BAR_MAX_PRIMITIVES, MACRO_COUNT, MACRO_PANEL_MAX_PRIMITIVES, MAX_VISIBLE_DIFF_ENTRIES,
    MAX_VISIBLE_MODULES, MAX_VISIBLE_ROUTES, MODULAR_MACRO_BROWSER_MAX_PRIMITIVES, MacroCurveMode,
    ModularMacroBrowserAction, ModularMacroBrowserLayoutMetrics, ModularMacroBrowserRenderStats,
    ModularMacroBrowserState, ModuleCategory, ROUTING_PANEL_MAX_PRIMITIVES, compute_fnv1a_64,
};
use crate::views::modular_macro_browser_ui::theme_bridge::ModularMacroBrowserColors;
use crate::views::studio_theme::palette::Rgba8;
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

pub const KEY_MODULAR_MACRO_BROWSER_ROOT: u64 =
    compute_fnv1a_64(b"daw_modular_macro_browser_ui_root");
pub const KEY_MODULAR_MACRO_BROWSER_CANVAS: u64 =
    compute_fnv1a_64(b"daw_modular_macro_browser_ui_canvas");

fn rect_contains(rect: Rect, point: Vec2) -> bool {
    point.x >= rect.origin.x
        && point.x <= rect.origin.x + rect.size.x
        && point.y >= rect.origin.y
        && point.y <= rect.origin.y + rect.size.y
}

fn push_pill(
    cmds: &mut Draw2dContext,
    rect: Rect,
    label: &str,
    fill: Rgba8,
    stroke: Rgba8,
    text_color: Rgba8,
    font_size: f32,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [5.0; 4],
        fill: ModularMacroBrowserColors::draw2d(fill),
        stroke: ModularMacroBrowserColors::draw2d(stroke),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 6.0,
            rect.origin.y + ((rect.size.y - font_size) * 0.42).max(2.0),
            (rect.size.x - 10.0).max(12.0),
            font_size + 5.0,
        ),
        label,
        font_size,
        ModularMacroBrowserColors::draw2d(text_color),
    ));
}

fn push_header_bar(
    state: &ModularMacroBrowserState,
    rect: Rect,
    colors: &ModularMacroBrowserColors,
    cmds: &mut Draw2dContext,
) -> usize {
    let start_len = cmds.len();
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [8.0; 4],
        fill: ModularMacroBrowserColors::draw2d(colors.panel_bg),
        stroke: ModularMacroBrowserColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 14.0, rect.origin.y + 8.0, 320.0, 20.0),
        COPY_PANEL_TITLE,
        14.0,
        ModularMacroBrowserColors::draw2d(colors.text_primary),
    ));
    let subtitle = format!("{}  ·  {}", state.preset_name, state.last_status_note);
    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 14.0, rect.origin.y + 30.0, 440.0, 18.0),
        subtitle,
        11.0,
        ModularMacroBrowserColors::draw2d(colors.text_secondary),
    ));

    let right_edge = rect.origin.x + rect.size.x - 12.0;
    let lcd_w = 224.0;
    let lcd_rect = Rect::new(right_edge - lcd_w, rect.origin.y + 10.0, lcd_w, 34.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: lcd_rect,
        radii: [6.0; 4],
        fill: ModularMacroBrowserColors::draw2d(colors.lcd_bg),
        stroke: ModularMacroBrowserColors::draw2d(colors.lcd_border),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            lcd_rect.origin.x + 10.0,
            lcd_rect.origin.y + 10.0,
            lcd_w - 20.0,
            18.0,
        ),
        format_checksum_readout(state.diff_summary.computed_checksum),
        11.5,
        ModularMacroBrowserColors::draw2d(colors.lcd_digits),
    ));

    let status_accent = colors.integrity_accent(state.diff_summary.integrity);
    let badge_w = 104.0;
    let badge_rect = Rect::new(
        lcd_rect.origin.x - badge_w - 10.0,
        rect.origin.y + 13.0,
        badge_w,
        28.0,
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: badge_rect,
        radii: [6.0; 4],
        fill: ModularMacroBrowserColors::draw2d(colors.card_bg),
        stroke: ModularMacroBrowserColors::draw2d(status_accent),
        stroke_width: 1.5,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(badge_rect.origin.x + 14.0, badge_rect.origin.y + 14.0),
        radius: 4.5,
        fill: ModularMacroBrowserColors::draw2d(status_accent),
        stroke: ModularMacroBrowserColors::draw2d(status_accent),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            badge_rect.origin.x + 24.0,
            badge_rect.origin.y + 7.0,
            badge_w - 28.0,
            18.0,
        ),
        integrity_status_label(state.diff_summary.integrity),
        11.5,
        ModularMacroBrowserColors::draw2d(colors.text_primary),
    ));

    let used = cmds.len().saturating_sub(start_len);
    debug_assert!(used <= HEADER_BAR_MAX_PRIMITIVES);
    used
}

fn push_module_browser_panel(
    state: &ModularMacroBrowserState,
    layout: &ModularMacroBrowserLayoutMetrics,
    colors: &ModularMacroBrowserColors,
    cmds: &mut Draw2dContext,
) -> usize {
    let start_len = cmds.len();
    let rect = layout.browser_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [8.0; 4],
        fill: ModularMacroBrowserColors::draw2d(colors.panel_bg),
        stroke: ModularMacroBrowserColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 12.0, rect.origin.y + 9.0, 140.0, 18.0),
        COPY_SECTION_BROWSER,
        12.5,
        ModularMacroBrowserColors::draw2d(colors.text_primary),
    ));
    let filtered = state.filtered_catalog();
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + rect.size.x - 108.0,
            rect.origin.y + 10.0,
            96.0,
            16.0,
        ),
        format_match_count(filtered.len(), state.catalog.len()),
        10.5,
        ModularMacroBrowserColors::draw2d(colors.text_secondary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 12.0,
            rect.origin.y + 25.0,
            rect.size.x - 24.0,
            15.0,
        ),
        COPY_SECTION_BROWSER_HINT,
        10.0,
        ModularMacroBrowserColors::draw2d(colors.text_secondary),
    ));

    for (idx, category) in ModuleCategory::ALL_TABS.iter().enumerate() {
        let tab_rect = layout.category_tab_rects[idx];
        let active = state.active_category == *category;
        let accent = colors.category_accent(*category);
        if active {
            push_pill(
                cmds,
                tab_rect,
                category_label(*category),
                colors.accent_primary,
                colors.accent_primary,
                colors.text_on_accent,
                10.5,
            );
        } else {
            push_pill(
                cmds,
                tab_rect,
                category_label(*category),
                colors.card_bg,
                accent,
                colors.text_primary,
                10.5,
            );
        }
    }

    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.search_bar_rect,
        radii: [6.0; 4],
        fill: ModularMacroBrowserColors::draw2d(colors.card_bg),
        stroke: ModularMacroBrowserColors::draw2d(colors.control_border),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    let (search_text, search_color) = if state.search_query.trim().is_empty() {
        (COPY_SEARCH_PLACEHOLDER, colors.text_secondary)
    } else {
        (state.search_query.as_str(), colors.text_primary)
    };
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.search_bar_rect.origin.x + 8.0,
            layout.search_bar_rect.origin.y + 7.0,
            (layout.search_bar_rect.size.x - 62.0).max(60.0),
            16.0,
        ),
        search_text,
        10.5,
        ModularMacroBrowserColors::draw2d(search_color),
    ));
    push_pill(
        cmds,
        layout.search_clear_rect,
        COPY_BTN_CLEAR_SEARCH,
        colors.overlay_bg,
        colors.border_subtle,
        colors.text_primary,
        10.0,
    );

    if filtered.is_empty() {
        let empty_rect = layout.module_row_rect(0);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: empty_rect,
            radii: [6.0; 4],
            fill: ModularMacroBrowserColors::draw2d(colors.card_bg),
            stroke: ModularMacroBrowserColors::draw2d(colors.border_subtle),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                empty_rect.origin.x + 12.0,
                empty_rect.origin.y + 28.0,
                empty_rect.size.x - 24.0,
                18.0,
            ),
            COPY_EMPTY_MODULES,
            11.0,
            ModularMacroBrowserColors::draw2d(colors.text_secondary),
        ));
    } else {
        for (row_idx, item) in filtered.iter().take(MAX_VISIBLE_MODULES).enumerate() {
            let row = layout.module_row_rect(row_idx);
            if row.origin.y + row.size.y > rect.origin.y + rect.size.y - 6.0 {
                break;
            }
            let cat_accent = colors.category_accent(item.category);
            let is_pending = state.pending_add_module_id.as_deref() == Some(item.id.as_str());
            cmds.push(Draw2dCommand::RoundedRect {
                rect: row,
                radii: [6.0; 4],
                fill: ModularMacroBrowserColors::draw2d(colors.card_bg),
                stroke: ModularMacroBrowserColors::draw2d(if is_pending {
                    colors.selection_border
                } else {
                    colors.border_subtle
                }),
                stroke_width: if is_pending { 1.5 } else { 1.0 },
                opacity: 1.0,
            });
            cmds.push(Draw2dCommand::RoundedRect {
                rect: Rect::new(
                    row.origin.x + 3.0,
                    row.origin.y + 6.0,
                    4.0,
                    row.size.y - 12.0,
                ),
                radii: [2.0; 4],
                fill: ModularMacroBrowserColors::draw2d(cat_accent),
                stroke: ModularMacroBrowserColors::draw2d(cat_accent),
                stroke_width: 0.5,
                opacity: 1.0,
            });
            cmds.push(Draw2dCommand::text(
                Rect::new(
                    row.origin.x + 13.0,
                    row.origin.y + 7.0,
                    row.size.x - 92.0,
                    18.0,
                ),
                item.name.as_str(),
                12.0,
                ModularMacroBrowserColors::draw2d(colors.text_primary),
            ));
            cmds.push(Draw2dCommand::text(
                Rect::new(
                    row.origin.x + row.size.x - 78.0,
                    row.origin.y + 8.0,
                    70.0,
                    16.0,
                ),
                category_label(item.category),
                10.0,
                ModularMacroBrowserColors::draw2d(cat_accent),
            ));
            cmds.push(Draw2dCommand::text(
                Rect::new(
                    row.origin.x + 13.0,
                    row.origin.y + 28.0,
                    row.size.x - 24.0,
                    16.0,
                ),
                item.summary.as_str(),
                10.2,
                ModularMacroBrowserColors::draw2d(colors.text_secondary),
            ));
            cmds.push(Draw2dCommand::text(
                Rect::new(
                    row.origin.x + 13.0,
                    row.origin.y + 52.0,
                    row.size.x - 96.0,
                    16.0,
                ),
                format_module_meta(item.width_hp, item.input_ports, item.output_ports),
                10.0,
                ModularMacroBrowserColors::draw2d(colors.text_secondary),
            ));
            let add_btn = layout.module_add_button_rect(row_idx);
            push_pill(
                cmds,
                add_btn,
                COPY_BTN_ADD_MODULE,
                colors.accent_primary,
                colors.accent_primary,
                colors.text_on_accent,
                10.0,
            );
        }
    }

    let used = cmds.len().saturating_sub(start_len);
    debug_assert!(used <= BROWSER_PANEL_MAX_PRIMITIVES);
    used
}

fn push_macro_mapper_panel(
    state: &ModularMacroBrowserState,
    layout: &ModularMacroBrowserLayoutMetrics,
    colors: &ModularMacroBrowserColors,
    cmds: &mut Draw2dContext,
) -> usize {
    let start_len = cmds.len();
    let rect = layout.macro_panel_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [8.0; 4],
        fill: ModularMacroBrowserColors::draw2d(colors.panel_bg),
        stroke: ModularMacroBrowserColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 12.0, rect.origin.y + 9.0, 260.0, 18.0),
        COPY_SECTION_MACROS,
        12.5,
        ModularMacroBrowserColors::draw2d(colors.text_primary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 12.0,
            rect.origin.y + 25.0,
            rect.size.x - 24.0,
            15.0,
        ),
        COPY_SECTION_MACROS_HINT,
        10.0,
        ModularMacroBrowserColors::draw2d(colors.text_secondary),
    ));

    for idx in 0..MACRO_COUNT {
        let slot = &state.macros[idx];
        let card = layout.macro_card_rects[idx];
        let selected = state.selected_macro == idx;
        let slot_accent = colors.macro_accent(idx);

        cmds.push(Draw2dCommand::RoundedRect {
            rect: card,
            radii: [7.0; 4],
            fill: ModularMacroBrowserColors::draw2d(if selected {
                colors.overlay_bg
            } else {
                colors.card_bg
            }),
            stroke: ModularMacroBrowserColors::draw2d(if selected {
                colors.focus_ring
            } else {
                colors.border_subtle
            }),
            stroke_width: if selected { 1.8 } else { 1.0 },
            opacity: 1.0,
        });

        cmds.push(Draw2dCommand::text(
            Rect::new(
                card.origin.x + 8.0,
                card.origin.y + 7.0,
                (card.size.x - 56.0).max(50.0),
                16.0,
            ),
            format_macro_slot_title(slot.slot_index, &slot.label),
            11.0,
            ModularMacroBrowserColors::draw2d(colors.text_primary),
        ));

        let curve_rect = layout.macro_curve_badge_rects[idx];
        push_pill(
            cmds,
            curve_rect,
            curve_mode_label(slot.curve),
            colors.panel_bg,
            slot_accent,
            colors.text_primary,
            9.5,
        );

        let knob_radius = (card.size.y * 0.19).clamp(15.0, 22.0);
        let knob_center = Vec2::new(
            card.origin.x + 8.0 + knob_radius + 4.0,
            card.origin.y + 49.0,
        );
        cmds.push(Draw2dCommand::Circle {
            center: knob_center,
            radius: knob_radius,
            fill: ModularMacroBrowserColors::draw2d(colors.panel_bg),
            stroke: ModularMacroBrowserColors::draw2d(slot_accent),
            stroke_width: 2.0,
            opacity: 1.0,
        });

        let norm = if slot.value_norm.is_finite() {
            slot.value_norm.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let angle = -2.356_194_5 + norm * 4.712_389;
        let pointer_end = Vec2::new(
            knob_center.x + angle.cos() * (knob_radius - 3.5),
            knob_center.y + angle.sin() * (knob_radius - 3.5),
        );
        cmds.push(Draw2dCommand::Line {
            start: knob_center,
            end: pointer_end,
            color: ModularMacroBrowserColors::draw2d(colors.text_primary),
            width: 2.2,
            opacity: 1.0,
        });

        let info_x = knob_center.x + knob_radius + 10.0;
        let info_w = (card.origin.x + card.size.x - info_x - 8.0).max(48.0);
        cmds.push(Draw2dCommand::text(
            Rect::new(info_x, card.origin.y + 30.0, info_w, 18.0),
            format_percent(slot.value_norm),
            12.5,
            ModularMacroBrowserColors::draw2d(colors.text_primary),
        ));
        let binding_text = slot
            .target_display()
            .unwrap_or_else(|| String::from(COPY_MACRO_UNBOUND));
        cmds.push(Draw2dCommand::text(
            Rect::new(info_x, card.origin.y + 49.0, info_w, 16.0),
            binding_text,
            9.8,
            ModularMacroBrowserColors::draw2d(colors.text_secondary),
        ));

        let bar_x = card.origin.x + 8.0;
        let bar_w = (card.size.x - 16.0).max(40.0);
        let bar_y = card.origin.y + card.size.y - 26.0;
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(bar_x, bar_y, bar_w, 7.0),
            radii: [3.5; 4],
            fill: ModularMacroBrowserColors::draw2d(colors.meter_track),
            stroke: ModularMacroBrowserColors::draw2d(colors.border_subtle),
            stroke_width: 0.8,
            opacity: 1.0,
        });

        let lo = if slot.min_norm.is_finite() {
            slot.min_norm.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let hi = if slot.max_norm.is_finite() {
            slot.max_norm.clamp(lo, 1.0)
        } else {
            1.0
        };
        let span_x = bar_x + bar_w * lo;
        let span_w = (bar_w * (hi - lo)).max(4.0);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(span_x, bar_y, span_w, 7.0),
            radii: [3.5; 4],
            fill: ModularMacroBrowserColors::draw2d(slot_accent),
            stroke: ModularMacroBrowserColors::draw2d(slot_accent),
            stroke_width: 0.5,
            opacity: 1.0,
        });

        let marker_x = bar_x + bar_w * slot.mapped_output();
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(marker_x, bar_y - 2.0),
            end: Vec2::new(marker_x, bar_y + 9.0),
            color: ModularMacroBrowserColors::draw2d(colors.text_primary),
            width: 2.0,
            opacity: 1.0,
        });

        cmds.push(Draw2dCommand::text(
            Rect::new(bar_x, bar_y + 9.0, bar_w, 14.0),
            format_range_span(slot.min_norm, slot.max_norm),
            9.2,
            ModularMacroBrowserColors::draw2d(colors.text_secondary),
        ));
    }

    let sel = &state.macros[state.selected_macro.min(MACRO_COUNT - 1)];
    let footer_y = rect.origin.y + rect.size.y - 28.0;
    let footer_text = format!(
        "{}：{}  ·  {}：{}  ·  {}：{}",
        COPY_LABEL_SELECTED_MACRO,
        format_macro_slot_title(sel.slot_index, &sel.label),
        COPY_LABEL_RANGE_BOUNDS,
        format_range_span(sel.min_norm, sel.max_norm),
        COPY_LABEL_CURVE_MODE,
        curve_mode_label(sel.curve),
    );
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 12.0,
            footer_y + 5.0,
            rect.size.x - 180.0,
            16.0,
        ),
        footer_text,
        10.5,
        ModularMacroBrowserColors::draw2d(colors.text_primary),
    ));

    let pill_w = 46.0;
    let pill_gap = 6.0;
    let start_x = rect.origin.x + rect.size.x - 12.0 - (pill_w * 3.0 + pill_gap * 2.0);
    for (idx, curve) in MacroCurveMode::ALL.iter().enumerate() {
        let p_rect = Rect::new(
            start_x + idx as f32 * (pill_w + pill_gap),
            footer_y + 2.0,
            pill_w,
            20.0,
        );
        let active = sel.curve == *curve;
        push_pill(
            cmds,
            p_rect,
            curve_mode_label(*curve),
            if active {
                colors.accent_primary
            } else {
                colors.card_bg
            },
            if active {
                colors.accent_primary
            } else {
                colors.control_border
            },
            if active {
                colors.text_on_accent
            } else {
                colors.text_primary
            },
            9.5,
        );
    }

    let used = cmds.len().saturating_sub(start_len);
    debug_assert!(used <= MACRO_PANEL_MAX_PRIMITIVES);
    used
}

fn push_routing_table_panel(
    state: &ModularMacroBrowserState,
    layout: &ModularMacroBrowserLayoutMetrics,
    colors: &ModularMacroBrowserColors,
    cmds: &mut Draw2dContext,
) -> usize {
    let start_len = cmds.len();
    let rect = layout.routing_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [8.0; 4],
        fill: ModularMacroBrowserColors::draw2d(colors.panel_bg),
        stroke: ModularMacroBrowserColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 12.0, rect.origin.y + 9.0, 210.0, 18.0),
        COPY_SECTION_ROUTING,
        12.5,
        ModularMacroBrowserColors::draw2d(colors.text_primary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + rect.size.x - 196.0,
            rect.origin.y + 10.0,
            184.0,
            16.0,
        ),
        format_route_summary(state.active_route_count(), state.feedback_route_count()),
        10.2,
        ModularMacroBrowserColors::draw2d(colors.text_secondary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 12.0,
            rect.origin.y + 25.0,
            rect.size.x - 24.0,
            15.0,
        ),
        COPY_SECTION_ROUTING_HINT,
        10.0,
        ModularMacroBrowserColors::draw2d(colors.text_secondary),
    ));

    for (row_idx, route) in state.routes.iter().take(MAX_VISIBLE_ROUTES).enumerate() {
        let row = layout.route_row_rect(row_idx);
        if row.origin.y + row.size.y > rect.origin.y + rect.size.y - 6.0 {
            break;
        }
        let highlighted = state.highlighted_route_id.as_deref() == Some(route.route_id.as_str());
        let domain_accent = colors.signal_domain_accent(route.domain);

        cmds.push(Draw2dCommand::RoundedRect {
            rect: row,
            radii: [6.0; 4],
            fill: ModularMacroBrowserColors::draw2d(if highlighted {
                colors.overlay_bg
            } else {
                colors.card_bg
            }),
            stroke: ModularMacroBrowserColors::draw2d(if highlighted {
                colors.selection_border
            } else {
                colors.border_subtle
            }),
            stroke_width: if highlighted { 1.5 } else { 1.0 },
            opacity: 1.0,
        });

        let route_title = format!(
            "{}·{} → {}·{}",
            route.source_module, route.source_port, route.target_module, route.target_port
        );
        cmds.push(Draw2dCommand::text(
            Rect::new(
                row.origin.x + 10.0,
                row.origin.y + 6.0,
                (row.size.x - 118.0).max(80.0),
                16.0,
            ),
            route_title,
            10.8,
            ModularMacroBrowserColors::draw2d(if route.muted {
                colors.text_disabled
            } else {
                colors.text_primary
            }),
        ));

        let domain_pill = Rect::new(row.origin.x + 10.0, row.origin.y + 24.0, 62.0, 17.0);
        push_pill(
            cmds,
            domain_pill,
            signal_domain_label(route.domain),
            colors.panel_bg,
            domain_accent,
            colors.text_primary,
            9.2,
        );

        let depth_x = domain_pill.origin.x + domain_pill.size.x + 8.0;
        cmds.push(Draw2dCommand::text(
            Rect::new(depth_x, row.origin.y + 26.0, 48.0, 15.0),
            format_signed_depth(route.depth),
            10.0,
            ModularMacroBrowserColors::draw2d(colors.text_secondary),
        ));

        if route.has_feedback_delay {
            let fb_rect = Rect::new(depth_x + 48.0, row.origin.y + 24.0, 86.0, 17.0);
            push_pill(
                cmds,
                fb_rect,
                COPY_BADGE_FEEDBACK_LOOP,
                colors.panel_bg,
                colors.status_warning,
                colors.status_warning,
                9.2,
            );
        }

        let locate_rect = layout.route_locate_button_rect(row_idx);
        push_pill(
            cmds,
            locate_rect,
            COPY_BTN_LOCATE,
            colors.panel_bg,
            colors.control_border,
            colors.text_primary,
            9.8,
        );

        let mute_rect = layout.route_mute_button_rect(row_idx);
        push_pill(
            cmds,
            mute_rect,
            if route.muted {
                COPY_BTN_UNMUTE
            } else {
                COPY_BTN_MUTE
            },
            if route.muted {
                colors.status_warning
            } else {
                colors.panel_bg
            },
            if route.muted {
                colors.status_warning
            } else {
                colors.control_border
            },
            if route.muted {
                colors.text_on_accent
            } else {
                colors.text_primary
            },
            9.8,
        );
    }

    let used = cmds.len().saturating_sub(start_len);
    debug_assert!(used <= ROUTING_PANEL_MAX_PRIMITIVES);
    used
}

fn push_diff_integrity_panel(
    state: &ModularMacroBrowserState,
    layout: &ModularMacroBrowserLayoutMetrics,
    colors: &ModularMacroBrowserColors,
    cmds: &mut Draw2dContext,
) -> usize {
    let start_len = cmds.len();
    let rect = layout.diff_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [8.0; 4],
        fill: ModularMacroBrowserColors::draw2d(colors.panel_bg),
        stroke: ModularMacroBrowserColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 12.0, rect.origin.y + 9.0, 210.0, 18.0),
        COPY_SECTION_DIFF,
        12.5,
        ModularMacroBrowserColors::draw2d(colors.text_primary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 12.0,
            rect.origin.y + 25.0,
            rect.size.x - 24.0,
            15.0,
        ),
        COPY_SECTION_DIFF_HINT,
        10.0,
        ModularMacroBrowserColors::draw2d(colors.text_secondary),
    ));

    let status_accent = colors.integrity_accent(state.diff_summary.integrity);
    let integrity_card = Rect::new(
        rect.origin.x + 10.0,
        rect.origin.y + 42.0,
        (rect.size.x - 20.0).max(120.0),
        52.0,
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: integrity_card,
        radii: [6.0; 4],
        fill: ModularMacroBrowserColors::draw2d(colors.card_bg),
        stroke: ModularMacroBrowserColors::draw2d(status_accent),
        stroke_width: 1.4,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(
            integrity_card.origin.x + 14.0,
            integrity_card.origin.y + 16.0,
        ),
        radius: 4.5,
        fill: ModularMacroBrowserColors::draw2d(status_accent),
        stroke: ModularMacroBrowserColors::draw2d(status_accent),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            integrity_card.origin.x + 24.0,
            integrity_card.origin.y + 9.0,
            integrity_card.size.x - 110.0,
            16.0,
        ),
        integrity_status_label(state.diff_summary.integrity),
        11.5,
        ModularMacroBrowserColors::draw2d(colors.text_primary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            integrity_card.origin.x + 10.0,
            integrity_card.origin.y + 30.0,
            integrity_card.size.x - 20.0,
            15.0,
        ),
        integrity_status_desc(state.diff_summary.integrity),
        9.8,
        ModularMacroBrowserColors::draw2d(colors.text_secondary),
    ));
    push_pill(
        cmds,
        layout.reverify_btn_rect,
        COPY_BTN_REVERIFY,
        colors.overlay_bg,
        colors.control_border,
        colors.text_primary,
        9.8,
    );

    let (m_cnt, c_cnt, mac_cnt) = state.diff_summary.scope_counts();
    let header_y = integrity_card.origin.y + integrity_card.size.y + 8.0;
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 12.0,
            header_y,
            (rect.size.x - 24.0).max(100.0),
            16.0,
        ),
        format!(
            "{}  ·  {}",
            format_diff_header(
                &state.diff_summary.base_version_name,
                &state.diff_summary.current_version_name
            ),
            format_diff_counts(m_cnt, c_cnt, mac_cnt)
        ),
        10.2,
        ModularMacroBrowserColors::draw2d(colors.text_primary),
    ));

    let list_start_y = header_y + 20.0;
    let row_h = 34.0;
    let row_gap = 5.0;
    for (idx, entry) in state
        .diff_summary
        .entries
        .iter()
        .take(MAX_VISIBLE_DIFF_ENTRIES)
        .enumerate()
    {
        let row = Rect::new(
            rect.origin.x + 10.0,
            list_start_y + idx as f32 * (row_h + row_gap),
            (rect.size.x - 20.0).max(120.0),
            row_h,
        );
        if row.origin.y + row.size.y > rect.origin.y + rect.size.y - 6.0 {
            break;
        }
        let kind_accent = colors.diff_kind_accent(entry.kind);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: row,
            radii: [5.0; 4],
            fill: ModularMacroBrowserColors::draw2d(colors.card_bg),
            stroke: ModularMacroBrowserColors::draw2d(colors.border_subtle),
            stroke_width: 0.9,
            opacity: 1.0,
        });
        let badge_text = format!(
            "{}·{}",
            diff_kind_label(entry.kind),
            diff_scope_label(entry.scope)
        );
        push_pill(
            cmds,
            Rect::new(row.origin.x + 6.0, row.origin.y + 7.0, 74.0, 20.0),
            &badge_text,
            colors.panel_bg,
            kind_accent,
            colors.text_primary,
            9.2,
        );
        cmds.push(Draw2dCommand::text(
            Rect::new(
                row.origin.x + 86.0,
                row.origin.y + 10.0,
                (row.size.x - 94.0).max(40.0),
                16.0,
            ),
            entry.summary.as_str(),
            10.2,
            ModularMacroBrowserColors::draw2d(colors.text_primary),
        ));
    }

    let used = cmds.len().saturating_sub(start_len);
    debug_assert!(used <= DIFF_PANEL_MAX_PRIMITIVES);
    used
}

pub struct ModularMacroBrowserView;

impl ModularMacroBrowserView {
    #[must_use]
    pub fn render_with_stats(
        ctx: &mut Draw2dContext,
        rect: Draw2dRect,
        theme: &StudioThemeTokens,
        state: &ModularMacroBrowserState,
    ) -> ModularMacroBrowserRenderStats {
        let start_len = ctx.len();
        let layout = ModularMacroBrowserLayoutMetrics::compute(rect);
        let colors = ModularMacroBrowserColors::from_tokens(theme);

        ctx.push(Draw2dCommand::RoundedRect {
            rect: layout.root_rect,
            radii: [10.0; 4],
            fill: ModularMacroBrowserColors::draw2d(colors.canvas_bg),
            stroke: ModularMacroBrowserColors::draw2d(colors.border_subtle),
            stroke_width: 1.0,
            opacity: 1.0,
        });

        let header_primitives = push_header_bar(state, layout.header_rect, &colors, ctx);
        let browser_primitives = push_module_browser_panel(state, &layout, &colors, ctx);
        let macro_primitives = push_macro_mapper_panel(state, &layout, &colors, ctx);
        let routing_primitives = push_routing_table_panel(state, &layout, &colors, ctx);
        let diff_primitives = push_diff_integrity_panel(state, &layout, &colors, ctx);

        let total_primitives = ctx.len().saturating_sub(start_len);
        debug_assert!(total_primitives <= MODULAR_MACRO_BROWSER_MAX_PRIMITIVES);

        ModularMacroBrowserRenderStats {
            header_primitives,
            browser_primitives,
            macro_primitives,
            routing_primitives,
            diff_primitives,
            total_primitives,
        }
    }
}

#[must_use]
pub fn hit_test_action(
    state: &ModularMacroBrowserState,
    rect: Draw2dRect,
    point: Vec2,
) -> Option<ModularMacroBrowserAction> {
    let layout = ModularMacroBrowserLayoutMetrics::compute(rect);

    for (idx, category) in ModuleCategory::ALL_TABS.iter().enumerate() {
        if rect_contains(layout.category_tab_rects[idx], point) {
            return Some(ModularMacroBrowserAction::SelectCategory(*category));
        }
    }

    if rect_contains(layout.search_clear_rect, point) {
        return Some(ModularMacroBrowserAction::ClearSearchQuery);
    }

    let filtered = state.filtered_catalog();
    for (row_idx, item) in filtered.iter().take(MAX_VISIBLE_MODULES).enumerate() {
        if rect_contains(layout.module_add_button_rect(row_idx), point) {
            return Some(ModularMacroBrowserAction::AddModuleToRack {
                module_id: item.id.clone(),
            });
        }
    }

    for idx in 0..MACRO_COUNT {
        if rect_contains(layout.macro_curve_badge_rects[idx], point) {
            return Some(ModularMacroBrowserAction::CycleMacroCurve(idx));
        }
        if rect_contains(layout.macro_card_rects[idx], point) {
            return Some(ModularMacroBrowserAction::SelectMacroSlot(idx));
        }
    }

    for (row_idx, route) in state.routes.iter().take(MAX_VISIBLE_ROUTES).enumerate() {
        if rect_contains(layout.route_locate_button_rect(row_idx), point) {
            return Some(ModularMacroBrowserAction::LocateRoute {
                route_id: route.route_id.clone(),
            });
        }
        if rect_contains(layout.route_mute_button_rect(row_idx), point) {
            return Some(ModularMacroBrowserAction::ToggleRouteMute {
                route_id: route.route_id.clone(),
            });
        }
    }

    if rect_contains(layout.reverify_btn_rect, point) {
        return Some(ModularMacroBrowserAction::ReverifyChecksum);
    }

    None
}

#[must_use]
pub fn build_modular_macro_browser_commands(
    state: &ModularMacroBrowserState,
    viewport_size: Vec2,
    theme_id: DawThemeId,
) -> Vec<Draw2dCommand> {
    let rect = Rect::new(
        0.0,
        0.0,
        viewport_size.x.max(640.0),
        viewport_size.y.max(480.0),
    );
    let theme = StudioThemeTokens::for_theme(theme_id);
    let mut cmds = Vec::with_capacity(512);
    let _ = ModularMacroBrowserView::render_with_stats(&mut cmds, rect, theme, state);
    cmds
}

pub fn build_modular_macro_browser_view(
    state: &ModularMacroBrowserState,
    viewport_size: Vec2,
    view: &mut ViewBuilder<'_>,
) -> usize {
    let rect = Rect::new(
        0.0,
        0.0,
        viewport_size.x.max(640.0),
        viewport_size.y.max(480.0),
    );
    let theme = StudioThemeTokens::for_theme(state.theme_id);
    let colors = ModularMacroBrowserColors::from_tokens(theme);
    let mut cmds = Vec::with_capacity(512);
    let stats = ModularMacroBrowserView::render_with_stats(&mut cmds, rect, theme, state);

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(rect.size.x))
        .height(Dim::px(rect.size.y))
        .fill_rgba(colors.canvas_bg.to_rgba_array());

    view.container(KEY_MODULAR_MACRO_BROWSER_ROOT, root_desc, |root| {
        root.canvas_draw_list(
            KEY_MODULAR_MACRO_BROWSER_CANVAS,
            Some(Vec2::new(rect.size.x, rect.size.y)),
            cmds,
        );
        root.declare_semantic(KEY_MODULAR_MACRO_BROWSER_ROOT, Role::Group, COPY_ACC_ROOT);
        root.declare_semantic(
            KEY_MODULAR_MACRO_BROWSER_CANVAS,
            Role::Group,
            COPY_ACC_CANVAS,
        );
    });

    stats.total_primitives
}
