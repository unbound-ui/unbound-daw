use unbound_app::ViewBuilder;
use unbound_app::prelude::{Dim, RawNodeDesc, Role};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::studio_theme::palette::Rgba8;
use crate::views::studio_theme::ssot::StudioThemeTokens;
use crate::views::tuning_wheel_ui::layout::TuningWheelLayout;
use crate::views::tuning_wheel_ui::model::{
    COPY_ACC_CANVAS, COPY_ACC_ROOT, COPY_CHART_TITLE, COPY_CHART_UNIT, COPY_EMPTY_DEGREES,
    COPY_HEADER_SUBTITLE, COPY_HEADER_TITLE, COPY_HINT_FOOTER, COPY_LEGEND_ACTIVE,
    COPY_LEGEND_NEGATIVE, COPY_LEGEND_POSITIVE, COPY_LEGEND_PULL, COPY_TOGGLE_GHOST_TICKS,
    COPY_TOGGLE_PULL_OVERLAY, KEY_TUNING_WHEEL_CANVAS, KEY_TUNING_WHEEL_ROOT,
    TWELVE_TET_NOTE_NAMES, TuningWheelViewState,
};

fn draw_color(c: Rgba8) -> Draw2dColor {
    c.to_draw2d()
}

fn draw_color_alpha(c: Rgba8, alpha: u8) -> Draw2dColor {
    c.with_alpha(alpha).to_draw2d()
}

fn purity_color(tokens: &StudioThemeTokens, purity_score: f32) -> Rgba8 {
    if purity_score >= 0.80 {
        tokens.status.success
    } else if purity_score >= 0.55 {
        tokens.status.warning
    } else {
        tokens.status.error
    }
}

fn format_signed_cents(cents: f64) -> String {
    if cents.abs() < 0.05 {
        "0.0¢".to_string()
    } else {
        format!("{:+.1}¢", cents)
    }
}

fn render_header(
    state: &TuningWheelViewState,
    tokens: &StudioThemeTokens,
    layout: &TuningWheelLayout,
    cmds: &mut Vec<Draw2dCommand>,
) {
    let hdr = layout.header_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: hdr,
        radii: [8.0; 4],
        fill: draw_color(tokens.surface.card),
        stroke: draw_color(tokens.border.subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(hdr.origin.x + 14.0, hdr.origin.y + 8.0, 220.0, 22.0),
        COPY_HEADER_TITLE,
        15.0,
        draw_color(tokens.text.primary),
    ));
    let sub_w = (layout.toggle_ghost_rect.origin.x - hdr.origin.x - 24.0).max(160.0);
    cmds.push(Draw2dCommand::text(
        Rect::new(hdr.origin.x + 14.0, hdr.origin.y + 30.0, sub_w, 18.0),
        COPY_HEADER_SUBTITLE,
        11.0,
        draw_color(tokens.text.secondary),
    ));

    let badge_w = 186.0_f32;
    let badge_x = layout.toggle_ghost_rect.origin.x - badge_w - 12.0;
    if badge_x > hdr.origin.x + 240.0 {
        let badge_rect = Rect::new(badge_x, hdr.origin.y + 11.0, badge_w, 34.0);
        let p_color = purity_color(tokens, state.mean_purity_score);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: badge_rect,
            radii: [6.0; 4],
            fill: draw_color(tokens.lcd.background),
            stroke: draw_color(tokens.lcd.border),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        let score_pct = (state.mean_purity_score.clamp(0.0, 1.0) * 100.0).round() as u32;
        let top_line = format!("纯度 {}% · {}", score_pct, state.purity_label_zh());
        let bot_line = format!(
            "拍频 {:.1} Hz · A4 {:.0} Hz",
            state.max_beat_freq_hz.max(0.0),
            state.reference_a4_hz
        );
        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(badge_rect.origin.x + 12.0, badge_rect.origin.y + 11.0),
            radius: 3.5,
            fill: draw_color(p_color),
            stroke: draw_color(tokens.lcd.background),
            stroke_width: 0.5,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                badge_rect.origin.x + 22.0,
                badge_rect.origin.y + 3.0,
                badge_w - 28.0,
                15.0,
            ),
            top_line,
            10.5,
            draw_color(tokens.lcd.primary_digits),
        ));
        cmds.push(Draw2dCommand::text(
            Rect::new(
                badge_rect.origin.x + 10.0,
                badge_rect.origin.y + 18.0,
                badge_w - 16.0,
                14.0,
            ),
            bot_line,
            10.0,
            draw_color(tokens.lcd.secondary_label),
        ));
    }

    render_toggle_button(
        layout.toggle_ghost_rect,
        COPY_TOGGLE_GHOST_TICKS,
        state.show_12tet_ghost_ticks,
        tokens,
        cmds,
    );
    render_toggle_button(
        layout.toggle_pull_rect,
        COPY_TOGGLE_PULL_OVERLAY,
        state.show_adaptive_pull_overlay,
        tokens,
        cmds,
    );
}

fn render_toggle_button(
    rect: Rect,
    label: &str,
    enabled: bool,
    tokens: &StudioThemeTokens,
    cmds: &mut Vec<Draw2dCommand>,
) {
    let fill = if enabled {
        tokens.accent.selection_fill
    } else {
        tokens.surface.panel
    };
    let stroke = if enabled {
        tokens.accent.selection_border
    } else {
        tokens.border.control_border
    };
    let text_color = if enabled {
        tokens.text.primary
    } else {
        tokens.text.secondary
    };
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [5.0; 4],
        fill: draw_color(fill),
        stroke: draw_color(stroke),
        stroke_width: if enabled { 1.4 } else { 1.0 },
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 8.0,
            rect.origin.y + 5.5,
            rect.width() - 16.0,
            16.0,
        ),
        label,
        11.0,
        draw_color(text_color),
    ));
}

fn render_wheel_panel(
    state: &TuningWheelViewState,
    tokens: &StudioThemeTokens,
    layout: &TuningWheelLayout,
    cmds: &mut Vec<Draw2dCommand>,
) {
    let card = layout.wheel_card_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: card,
        radii: [8.0; 4],
        fill: draw_color(tokens.surface.card),
        stroke: draw_color(tokens.border.subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            card.origin.x + 14.0,
            card.origin.y + 10.0,
            card.width() - 28.0,
            20.0,
        ),
        format!("{}（{} 音级）", state.scale_name_zh, state.degrees.len()),
        13.0,
        draw_color(tokens.text.primary),
    ));

    let period = state.sanitized_period_cents();
    let center = layout.wheel_center;
    cmds.push(Draw2dCommand::Circle {
        center,
        radius: layout.wheel_outer_radius,
        fill: draw_color(tokens.surface.panel),
        stroke: draw_color(tokens.border.strong),
        stroke_width: 1.25,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Circle {
        center,
        radius: layout.wheel_degree_radius,
        fill: draw_color(tokens.surface.panel),
        stroke: draw_color(tokens.border.divider),
        stroke_width: 1.0,
        opacity: 0.9,
    });
    cmds.push(Draw2dCommand::Circle {
        center,
        radius: layout.wheel_inner_radius,
        fill: draw_color(tokens.lcd.background),
        stroke: draw_color(tokens.lcd.border),
        stroke_width: 1.2,
        opacity: 1.0,
    });

    if state.show_12tet_ghost_ticks {
        let tick_inner = layout.wheel_outer_radius - 10.0;
        let label_radius = layout.wheel_outer_radius + 14.0;
        for (step, note_name) in TWELVE_TET_NOTE_NAMES.iter().enumerate() {
            let cents = step as f64 * 100.0;
            let p_in = layout.point_on_ring(cents, 1200.0, tick_inner);
            let p_out = layout.point_on_ring(cents, 1200.0, layout.wheel_outer_radius);
            cmds.push(Draw2dCommand::Line {
                start: p_in,
                end: p_out,
                color: draw_color(tokens.border.strong),
                width: if step % 3 == 0 { 1.6 } else { 1.0 },
                opacity: 0.9,
            });
            let p_lbl = layout.point_on_ring(cents, 1200.0, label_radius);
            cmds.push(Draw2dCommand::text(
                Rect::new(p_lbl.x - 10.0, p_lbl.y - 6.5, 22.0, 14.0),
                *note_name,
                9.5,
                draw_color(tokens.text.secondary),
            ));
        }
    }

    for link in &state.chord_links {
        let (Some(from_node), Some(to_node)) = (
            state.degree_by_index(link.from_degree),
            state.degree_by_index(link.to_degree),
        ) else {
            continue;
        };
        let p_from = layout.chord_anchor_position(from_node.cents_in_period, period);
        let p_to = layout.chord_anchor_position(to_node.cents_in_period, period);
        let link_color = purity_color(tokens, link.purity_score);
        cmds.push(Draw2dCommand::Line {
            start: p_from,
            end: p_to,
            color: draw_color_alpha(link_color, 210),
            width: if link.purity_score >= 0.80 { 2.0 } else { 1.5 },
            opacity: 0.92,
        });
    }

    let degree_count = state.degrees.len();
    let label_stride = if degree_count > 16 { 3 } else { 1 };
    let base_node_r = if degree_count > 20 { 5.2 } else { 7.5 };

    for (idx, node) in state.degrees.iter().enumerate() {
        let node_pos = layout.degree_node_position(node.cents_in_period, period);
        let anchor_pos = layout.chord_anchor_position(node.cents_in_period, period);
        let is_selected = state.selected_degree == Some(node.degree_index);
        let is_hovered = state.hovered_degree == Some(node.degree_index);

        if node.is_active || is_selected || is_hovered {
            cmds.push(Draw2dCommand::Line {
                start: anchor_pos,
                end: node_pos,
                color: draw_color(if node.is_active {
                    tokens.accent.primary
                } else {
                    tokens.border.focus_ring
                }),
                width: if node.is_active { 1.6 } else { 1.1 },
                opacity: 0.85,
            });
        }

        let fill = if node.is_root {
            tokens.status.success
        } else if node.is_active {
            tokens.accent.primary
        } else if is_selected || is_hovered {
            tokens.accent.hover
        } else {
            tokens.surface.overlay
        };
        let stroke = if is_selected || is_hovered {
            tokens.border.focus_ring
        } else if node.is_active || node.is_root {
            tokens.text.primary
        } else {
            tokens.border.control_border
        };
        let node_r = if is_selected || is_hovered {
            base_node_r + 2.2
        } else if node.is_active || node.is_root {
            base_node_r + 1.2
        } else {
            base_node_r
        };

        cmds.push(Draw2dCommand::Circle {
            center: node_pos,
            radius: node_r,
            fill: draw_color(fill),
            stroke: draw_color(stroke),
            stroke_width: if is_selected || is_hovered { 1.8 } else { 1.0 },
            opacity: 1.0,
        });

        if state.show_adaptive_pull_overlay && node.adaptive_pull_cents.abs() > 0.05 {
            let pulled_cents = node.cents_in_period + f64::from(node.adaptive_pull_cents) * 2.0;
            let pulled_pos = layout.point_on_ring(pulled_cents, period, layout.wheel_degree_radius);
            cmds.push(Draw2dCommand::Circle {
                center: pulled_pos,
                radius: 2.6,
                fill: draw_color(tokens.status.warning),
                stroke: draw_color(tokens.surface.panel),
                stroke_width: 0.6,
                opacity: 0.95,
            });
        }

        let show_label = idx % label_stride == 0 || node.is_active || is_selected || is_hovered;
        if show_label && degree_count <= 36 {
            let lbl_r = layout.wheel_degree_radius - if degree_count > 20 { 16.0 } else { 20.0 };
            let lbl_pos = layout.point_on_ring(node.cents_in_period, period, lbl_r);
            cmds.push(Draw2dCommand::text(
                Rect::new(lbl_pos.x - 16.0, lbl_pos.y - 6.0, 32.0, 12.0),
                node.label_zh.as_str(),
                if degree_count > 20 { 8.5 } else { 9.5 },
                draw_color(if node.is_active || is_selected || is_hovered {
                    tokens.text.primary
                } else {
                    tokens.text.secondary
                }),
            ));
        }
    }

    let center_title = format!("{} 音", degree_count);
    let center_sub = format!("{:.0} 音分", period);
    cmds.push(Draw2dCommand::text(
        Rect::new(center.x - 36.0, center.y - 12.0, 72.0, 16.0),
        center_title,
        13.0,
        draw_color(tokens.lcd.primary_digits),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(center.x - 36.0, center.y + 4.0, 72.0, 14.0),
        center_sub,
        10.0,
        draw_color(tokens.lcd.secondary_label),
    ));

    let legend_y = card.origin.y + card.height() - 22.0;
    cmds.push(Draw2dCommand::text(
        Rect::new(card.origin.x + 14.0, legend_y, card.width() - 28.0, 16.0),
        format!(
            "圆点：{} / {}   折线：纯度指示（绿/黄/红）",
            COPY_LEGEND_ACTIVE, COPY_LEGEND_PULL
        ),
        10.0,
        draw_color(tokens.text.secondary),
    ));
}

fn render_deviation_chart(
    state: &TuningWheelViewState,
    tokens: &StudioThemeTokens,
    layout: &TuningWheelLayout,
    cmds: &mut Vec<Draw2dCommand>,
) {
    let card = layout.chart_card_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: card,
        radii: [8.0; 4],
        fill: draw_color(tokens.surface.card),
        stroke: draw_color(tokens.border.subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(card.origin.x + 14.0, card.origin.y + 10.0, 200.0, 20.0),
        COPY_CHART_TITLE,
        13.0,
        draw_color(tokens.text.primary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            card.origin.x + 14.0,
            card.origin.y + 30.0,
            card.width() - 28.0,
            16.0,
        ),
        format!(
            "{} · {} / {}",
            COPY_CHART_UNIT, COPY_LEGEND_NEGATIVE, COPY_LEGEND_POSITIVE
        ),
        10.0,
        draw_color(tokens.text.secondary),
    ));

    if state.degrees.is_empty() {
        cmds.push(Draw2dCommand::text(
            Rect::new(
                layout.chart_plot_rect.origin.x,
                layout.chart_plot_rect.origin.y + 24.0,
                layout.chart_plot_rect.width(),
                20.0,
            ),
            COPY_EMPTY_DEGREES,
            12.0,
            draw_color(tokens.text.secondary),
        ));
        return;
    }

    let max_abs = state.max_abs_deviation_cents();
    let plot = layout.chart_plot_rect;
    let half_max = max_abs * 0.5;
    let guide_vals = [-max_abs, -half_max, 0.0, half_max, max_abs];
    for gval in guide_vals {
        let gx = layout.bar_value_x(gval, max_abs);
        let is_zero = gval.abs() < 0.01;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(gx, plot.origin.y),
            end: Vec2::new(gx, plot.origin.y + plot.height()),
            color: draw_color(if is_zero {
                tokens.border.strong
            } else {
                tokens.border.divider
            }),
            width: if is_zero { 1.5 } else { 0.8 },
            opacity: if is_zero { 0.95 } else { 0.7 },
        });
    }

    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.bar_value_x(-max_abs, max_abs) - 10.0,
            plot.origin.y - 16.0,
            40.0,
            14.0,
        ),
        format!("-{:.0}¢", max_abs),
        9.0,
        draw_color(tokens.text.secondary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(layout.zero_axis_x - 10.0, plot.origin.y - 16.0, 24.0, 14.0),
        "0¢",
        9.0,
        draw_color(tokens.text.primary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.bar_value_x(max_abs, max_abs) - 24.0,
            plot.origin.y - 16.0,
            40.0,
            14.0,
        ),
        format!("+{:.0}¢", max_abs),
        9.0,
        draw_color(tokens.text.secondary),
    ));

    let count = state.degrees.len();
    let font_size = if count > 24 { 9.0 } else { 10.5 };
    for (idx, node) in state.degrees.iter().enumerate() {
        let row = layout.bar_row_rect(idx, count);
        let is_selected = state.selected_degree == Some(node.degree_index);
        let is_hovered = state.hovered_degree == Some(node.degree_index);

        if is_selected || is_hovered || node.is_active {
            cmds.push(Draw2dCommand::RoundedRect {
                rect: Rect::new(
                    row.origin.x,
                    row.origin.y + 0.5,
                    row.width(),
                    (row.height() - 1.0).max(2.0),
                ),
                radii: [3.0; 4],
                fill: draw_color_alpha(
                    if is_selected {
                        tokens.accent.selection_fill
                    } else {
                        tokens.surface.overlay
                    },
                    if is_selected { 210 } else { 150 },
                ),
                stroke: draw_color_alpha(
                    if is_selected {
                        tokens.accent.selection_border
                    } else {
                        tokens.border.subtle
                    },
                    180,
                ),
                stroke_width: 0.75,
                opacity: 1.0,
            });
        }

        let text_y = row.origin.y + (row.height() - font_size - 2.0) * 0.5;
        cmds.push(Draw2dCommand::text(
            Rect::new(
                row.origin.x + 2.0,
                text_y,
                layout.chart_label_width,
                font_size + 4.0,
            ),
            node.label_zh.as_str(),
            font_size,
            draw_color(if node.is_active || is_selected {
                tokens.text.primary
            } else {
                tokens.text.secondary
            }),
        ));

        let bar_end_x = layout.bar_value_x(node.deviation_12tet_cents, max_abs);
        let bar_x = layout.zero_axis_x.min(bar_end_x);
        let bar_w = (bar_end_x - layout.zero_axis_x).abs().max(2.0);
        let bar_h = (row.height() * 0.54).clamp(4.0, 14.0);
        let bar_y = row.origin.y + (row.height() - bar_h) * 0.5;
        let bar_color = if node.deviation_12tet_cents.abs() < 0.05 {
            tokens.status.success
        } else if node.deviation_12tet_cents > 0.0 {
            tokens.accent.primary
        } else {
            tokens.status.collab_diff
        };
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(bar_x, bar_y, bar_w, bar_h),
            radii: [2.0; 4],
            fill: draw_color(bar_color),
            stroke: draw_color_alpha(tokens.border.subtle, 90),
            stroke_width: 0.5,
            opacity: 0.95,
        });

        if state.show_adaptive_pull_overlay && node.adaptive_pull_cents.abs() > 0.05 {
            let pulled_total = node.deviation_12tet_cents + f64::from(node.adaptive_pull_cents);
            let pull_x = layout.bar_value_x(pulled_total, max_abs);
            let mid_y = row.origin.y + row.height() * 0.5;
            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(bar_end_x, mid_y),
                end: Vec2::new(pull_x, mid_y),
                color: draw_color(tokens.status.warning),
                width: 1.5,
                opacity: 1.0,
            });
            cmds.push(Draw2dCommand::Circle {
                center: Vec2::new(pull_x, mid_y),
                radius: (bar_h * 0.42).clamp(2.4, 4.2),
                fill: draw_color(tokens.status.warning),
                stroke: draw_color(tokens.surface.card),
                stroke_width: 0.75,
                opacity: 1.0,
            });
        }

        let val_x = layout.chart_bar_area_x + layout.chart_bar_area_w + 4.0;
        let displayed = if state.show_adaptive_pull_overlay && node.adaptive_pull_cents.abs() > 0.05
        {
            format_signed_cents(node.deviation_12tet_cents + f64::from(node.adaptive_pull_cents))
        } else {
            format_signed_cents(node.deviation_12tet_cents)
        };
        cmds.push(Draw2dCommand::text(
            Rect::new(val_x, text_y, layout.chart_value_width, font_size + 4.0),
            displayed,
            font_size,
            draw_color(if is_selected || node.is_active {
                tokens.text.primary
            } else {
                tokens.text.secondary
            }),
        ));
    }
}

fn render_footer(
    tokens: &StudioThemeTokens,
    layout: &TuningWheelLayout,
    cmds: &mut Vec<Draw2dCommand>,
) {
    let ftr = layout.footer_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: ftr,
        radii: [6.0; 4],
        fill: draw_color(tokens.surface.panel),
        stroke: draw_color(tokens.border.divider),
        stroke_width: 0.8,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            ftr.origin.x + 12.0,
            ftr.origin.y + 6.5,
            ftr.width() - 24.0,
            16.0,
        ),
        COPY_HINT_FOOTER,
        10.5,
        draw_color(tokens.text.secondary),
    ));
}

pub fn render_tuning_wheel_canvas(
    state: &TuningWheelViewState,
    tokens: &StudioThemeTokens,
    width: f32,
    height: f32,
) -> Vec<Draw2dCommand> {
    let layout = TuningWheelLayout::compute(width, height);
    let mut cmds = Vec::with_capacity(280);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.outer_rect,
        radii: [0.0; 4],
        fill: draw_color(tokens.surface.canvas),
        stroke: draw_color(tokens.surface.canvas),
        stroke_width: 0.0,
        opacity: 1.0,
    });
    render_header(state, tokens, &layout, &mut cmds);
    render_wheel_panel(state, tokens, &layout, &mut cmds);
    render_deviation_chart(state, tokens, &layout, &mut cmds);
    render_footer(tokens, &layout, &mut cmds);
    cmds
}

pub fn build_tuning_wheel_view(
    state: &TuningWheelViewState,
    tokens: &StudioThemeTokens,
    width: f32,
    height: f32,
    view: &mut ViewBuilder<'_>,
) {
    let layout = TuningWheelLayout::compute(width, height);
    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(layout.width))
        .height(Dim::px(layout.height))
        .fill_rgba(tokens.surface.canvas.to_rgba_array());

    view.container(KEY_TUNING_WHEEL_ROOT, root_desc, |root| {
        let cmds = render_tuning_wheel_canvas(state, tokens, layout.width, layout.height);
        root.canvas_draw_list(
            KEY_TUNING_WHEEL_CANVAS,
            Some(Vec2::new(layout.width, layout.height)),
            cmds,
        );
        root.declare_semantic(KEY_TUNING_WHEEL_CANVAS, Role::Group, COPY_ACC_CANVAS);
    });
    view.declare_semantic(KEY_TUNING_WHEEL_ROOT, Role::Group, COPY_ACC_ROOT);
}

pub fn tuning_wheel_contrast_pairs(
    tokens: &StudioThemeTokens,
) -> Vec<(&'static str, Rgba8, Rgba8, bool)> {
    vec![
        (
            "header_title_on_card",
            tokens.text.primary,
            tokens.surface.card,
            true,
        ),
        (
            "header_subtitle_on_card",
            tokens.text.secondary,
            tokens.surface.card,
            true,
        ),
        (
            "lcd_primary_on_lcd_bg",
            tokens.lcd.primary_digits,
            tokens.lcd.background,
            true,
        ),
        (
            "lcd_secondary_on_lcd_bg",
            tokens.lcd.secondary_label,
            tokens.lcd.background,
            true,
        ),
        (
            "toggle_on_text",
            tokens.text.primary,
            tokens.accent.selection_fill,
            true,
        ),
        (
            "toggle_off_text",
            tokens.text.secondary,
            tokens.surface.panel,
            true,
        ),
        (
            "wheel_outer_border",
            tokens.border.strong,
            tokens.surface.panel,
            false,
        ),
        (
            "chart_zero_axis",
            tokens.border.strong,
            tokens.surface.card,
            false,
        ),
        (
            "footer_hint_on_panel",
            tokens.text.secondary,
            tokens.surface.panel,
            true,
        ),
    ]
}
