use crate::views::studio_theme::{DawThemeId, StudioThemeTokens};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use super::copy::{
    COPY_AXIS_FREQ, COPY_AXIS_RPM, COPY_DYNAMIC_LABEL, COPY_GRID_LABEL, COPY_NO_ORDERS,
    COPY_PROGRAM_PREFIX, COPY_RANGE_HIGH, COPY_RANGE_LOW, COPY_RANGE_MID, COPY_THEME_DARK,
    COPY_THEME_HC, COPY_THEME_LIGHT, COPY_THEME_WARM, COPY_UNIT_COUNT, COPY_UNIT_DBFS,
    COPY_UNIT_HZ, COPY_UNIT_ORDER, COPY_UNIT_RPM, copy_value,
};
use super::state::{
    CAMPBELL_MAX_FREQ_HZ_DEFAULT, CAMPBELL_MAX_RPM_DEFAULT, CAMPBELL_MIN_RPM_DEFAULT,
    CampbellRenderStats, CampbellViewport, MAX_ORDER_CURSORS_RENDERED,
    NVH_CAMPBELL_MAX_DRAW_COMMANDS, NvhCampbellViewState, compute_downsample_dims,
    level_to_norm_bar, sample_campbell_cell, sanitize_metric,
};

struct CampbellThemeStyle {
    stroke_base: f32,
    stroke_strong: f32,
    cell_opacity_floor: f32,
    theme_label: &'static str,
    canvas_bg: Draw2dColor,
    panel_bg: Draw2dColor,
    card_bg: Draw2dColor,
    sunken_bg: Draw2dColor,
    border_subtle: Draw2dColor,
    border_strong: Draw2dColor,
    divider: Draw2dColor,
    text_primary: Draw2dColor,
    text_secondary: Draw2dColor,
    accent: Draw2dColor,
    accent_soft: Draw2dColor,
    on_accent: Draw2dColor,
    status_ok: Draw2dColor,
    status_ok_soft: Draw2dColor,
    status_warn: Draw2dColor,
    status_error: Draw2dColor,
    status_error_soft: Draw2dColor,
    none: Draw2dColor,
}

fn resolve_theme_style(theme: DawThemeId) -> CampbellThemeStyle {
    let tokens = StudioThemeTokens::for_theme(theme);
    let is_hc = tokens.id.is_high_contrast();
    let (stroke_base, stroke_strong, cell_opacity_floor, theme_label) = match tokens.id {
        DawThemeId::Dark => (1.0, 1.5, 0.34, COPY_THEME_DARK),
        DawThemeId::Light => (1.0, 1.5, 0.44, COPY_THEME_LIGHT),
        DawThemeId::WarmAnalog => (1.1, 1.6, 0.38, COPY_THEME_WARM),
        DawThemeId::HighContrast => (1.75, 2.4, 0.72, COPY_THEME_HC),
    };
    let canvas_bg = if is_hc {
        Draw2dColor::Token(Token::SURFACE_SUNKEN)
    } else {
        Draw2dColor::Token(Token::SURFACE)
    };
    let border_subtle = if is_hc {
        Draw2dColor::Token(Token::OUTLINE_STRONG)
    } else {
        Draw2dColor::Token(Token::CARD_BORDER)
    };
    let accent = if matches!(tokens.id, DawThemeId::WarmAnalog) {
        Draw2dColor::Token(Token::WARNING)
    } else {
        Draw2dColor::Token(Token::ACCENT)
    };
    CampbellThemeStyle {
        stroke_base,
        stroke_strong,
        cell_opacity_floor,
        theme_label,
        canvas_bg,
        panel_bg: Draw2dColor::Token(Token::HEADER_BG),
        card_bg: Draw2dColor::Token(Token::SURFACE_RAISED),
        sunken_bg: Draw2dColor::Token(Token::SURFACE_SUNKEN),
        border_subtle,
        border_strong: Draw2dColor::Token(Token::OUTLINE_STRONG),
        divider: Draw2dColor::Token(Token::DIVIDER),
        text_primary: Draw2dColor::Token(Token::TEXT_PRIMARY),
        text_secondary: Draw2dColor::Token(Token::TEXT_SECONDARY),
        accent,
        accent_soft: Draw2dColor::Token(Token::ACCENT_SOFT),
        on_accent: Draw2dColor::Token(Token::ON_PRIMARY),
        status_ok: Draw2dColor::Token(Token::SUCCESS),
        status_ok_soft: Draw2dColor::Token(Token::SUCCESS_SOFT),
        status_warn: Draw2dColor::Token(Token::WARNING),
        status_error: Draw2dColor::Token(Token::ERROR),
        status_error_soft: Draw2dColor::Token(Token::ERROR_SOFT),
        none: Draw2dColor::Token(Token::NONE),
    }
}

fn clamped_rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::new(x, y, w.max(0.0), h.max(0.0))
}

fn intensity_color_and_opacity(value: f32, style: &CampbellThemeStyle) -> (Draw2dColor, f32) {
    let v = value.clamp(0.0, 1.0);
    let opacity = (style.cell_opacity_floor + v * (1.0 - style.cell_opacity_floor)).clamp(0.0, 1.0);
    let color = if v < 0.20 {
        Draw2dColor::Token(Token::SURFACE_SUNKEN)
    } else if v < 0.42 {
        Draw2dColor::Token(Token::SECONDARY_SOFT)
    } else if v < 0.62 {
        Draw2dColor::Token(Token::ACCENT)
    } else if v < 0.78 {
        Draw2dColor::Token(Token::SUCCESS)
    } else if v < 0.90 {
        Draw2dColor::Token(Token::WARNING)
    } else {
        Draw2dColor::Token(Token::ERROR)
    };
    (color, opacity)
}

fn order_line_color(idx: usize, style: &CampbellThemeStyle) -> Draw2dColor {
    match idx % 4 {
        0 => style.status_error,
        1 => style.status_warn,
        2 => style.accent,
        _ => style.status_ok,
    }
}

fn push_metric_card(
    cmds: &mut Vec<Draw2dCommand>,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    label: &str,
    value_text: String,
    accent_color: Draw2dColor,
    style: &CampbellThemeStyle,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect: clamped_rect(x, y, w, h),
        radii: [5.0; 4],
        fill: style.card_bg,
        stroke: style.border_subtle,
        stroke_width: style.stroke_base,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Rect {
        rect: clamped_rect(x + 2.0, y + 8.0, 3.0, (h - 16.0).max(0.0)),
        fill: accent_color,
        stroke: style.none,
        stroke_width: 0.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        clamped_rect(x + 12.0, y + 7.0, (w - 18.0).max(0.0), 14.0),
        label,
        10.0,
        style.text_secondary,
    ));
    cmds.push(Draw2dCommand::text(
        clamped_rect(x + 12.0, y + 25.0, (w - 18.0).max(0.0), 18.0),
        value_text,
        12.5,
        style.text_primary,
    ));
}

pub fn render_nvh_campbell_waterfall_view(
    state: &NvhCampbellViewState,
    viewport: CampbellViewport,
    theme: DawThemeId,
) -> (Vec<Draw2dCommand>, CampbellRenderStats) {
    if !viewport.width.is_finite()
        || !viewport.height.is_finite()
        || viewport.width <= 0.0
        || viewport.height <= 0.0
    {
        return (
            Vec::new(),
            CampbellRenderStats {
                total_commands: 0,
                cells_rendered: 0,
                within_budget: true,
            },
        );
    }

    let style = resolve_theme_style(theme);
    let mut cmds = Vec::with_capacity(256);
    let pad = 14.0_f32;
    let vw = viewport.width;
    let vh = viewport.height;
    let inner_w = (vw - pad * 2.0).max(0.0);
    let has_waterfall =
        state.rpm_rows > 0 && state.freq_cols > 0 && !state.normalized_cells.is_empty();

    cmds.push(Draw2dCommand::Rect {
        rect: clamped_rect(0.0, 0.0, vw, vh),
        fill: style.canvas_bg,
        stroke: style.none,
        stroke_width: 0.0,
        opacity: 1.0,
    });

    let header_h = 54.0_f32;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: clamped_rect(pad, pad, inner_w, header_h),
        radii: [7.0; 4],
        fill: style.panel_bg,
        stroke: style.border_subtle,
        stroke_width: style.stroke_base,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        clamped_rect(pad + 14.0, pad + 8.0, (inner_w * 0.48).max(120.0), 20.0),
        copy_value("panel_title"),
        14.5,
        style.text_primary,
    ));
    let program_text = if state.vehicle_program.trim().is_empty() {
        String::from(COPY_PROGRAM_PREFIX)
    } else {
        format!("{}：{}", COPY_PROGRAM_PREFIX, state.vehicle_program.trim())
    };
    cmds.push(Draw2dCommand::text(
        clamped_rect(pad + 14.0, pad + 30.0, (inner_w * 0.48).max(120.0), 14.0),
        program_text,
        10.5,
        style.text_secondary,
    ));

    let badge_w = 104.0_f32;
    let theme_w = 58.0_f32;
    let right_edge = pad + inner_w - 12.0;
    let theme_x = right_edge - theme_w;
    let status_x = theme_x - 8.0 - badge_w;
    let (status_fill, status_stroke, status_label) = if state.whine_alert_active {
        (
            style.status_error_soft,
            style.status_error,
            copy_value("badge_whine_alert"),
        )
    } else {
        (
            style.status_ok_soft,
            style.status_ok,
            copy_value("badge_nominal"),
        )
    };
    cmds.push(Draw2dCommand::RoundedRect {
        rect: clamped_rect(status_x, pad + 14.0, badge_w, 26.0),
        radii: [5.0; 4],
        fill: status_fill,
        stroke: status_stroke,
        stroke_width: style.stroke_base,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        clamped_rect(status_x + 10.0, pad + 19.0, badge_w - 20.0, 16.0),
        status_label,
        10.5,
        status_stroke,
    ));
    cmds.push(Draw2dCommand::RoundedRect {
        rect: clamped_rect(theme_x, pad + 14.0, theme_w, 26.0),
        radii: [5.0; 4],
        fill: style.card_bg,
        stroke: style.border_subtle,
        stroke_width: style.stroke_base,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        clamped_rect(theme_x + 10.0, pad + 19.0, theme_w - 20.0, 16.0),
        style.theme_label,
        10.5,
        style.text_secondary,
    ));

    let tab_w = 112.0_f32;
    let tab2_x = status_x - 10.0 - tab_w;
    let tab1_x = tab2_x - 6.0 - tab_w;
    if tab1_x > pad + 260.0 {
        cmds.push(Draw2dCommand::RoundedRect {
            rect: clamped_rect(tab1_x, pad + 14.0, tab_w, 26.0),
            radii: [5.0; 4],
            fill: style.accent,
            stroke: style.none,
            stroke_width: 0.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            clamped_rect(tab1_x + 10.0, pad + 19.0, tab_w - 20.0, 16.0),
            copy_value("tab_campbell"),
            10.0,
            style.on_accent,
        ));
        cmds.push(Draw2dCommand::RoundedRect {
            rect: clamped_rect(tab2_x, pad + 14.0, tab_w, 26.0),
            radii: [5.0; 4],
            fill: style.card_bg,
            stroke: style.border_subtle,
            stroke_width: style.stroke_base,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            clamped_rect(tab2_x + 14.0, pad + 19.0, tab_w - 28.0, 16.0),
            copy_value("tab_orders"),
            10.0,
            style.text_secondary,
        ));
    }

    let kpi_y = pad + header_h + 10.0;
    let kpi_h = 52.0_f32;
    let kpi_gap = 10.0_f32;
    let kpi_w = ((inner_w - kpi_gap * 3.0) / 4.0).max(0.0);
    let rpm_val = sanitize_metric(state.current_rpm, 0.0).max(0.0);
    let peak_val = sanitize_metric(state.dominant_level_dbfs, -96.0);
    let dom_label = if state.dominant_order_label_zh.trim().is_empty() {
        String::from(COPY_NO_ORDERS)
    } else {
        state.dominant_order_label_zh.clone()
    };
    let cursors_to_draw = state.order_cursors.len().min(MAX_ORDER_CURSORS_RENDERED);

    push_metric_card(
        &mut cmds,
        pad,
        kpi_y,
        kpi_w,
        kpi_h,
        copy_value("metric_rpm"),
        format!("{rpm_val:.0} {COPY_UNIT_RPM}"),
        style.accent,
        &style,
    );
    push_metric_card(
        &mut cmds,
        pad + (kpi_w + kpi_gap),
        kpi_y,
        kpi_w,
        kpi_h,
        copy_value("metric_dominant_order"),
        dom_label,
        if state.whine_alert_active {
            style.status_error
        } else {
            style.status_warn
        },
        &style,
    );
    push_metric_card(
        &mut cmds,
        pad + (kpi_w + kpi_gap) * 2.0,
        kpi_y,
        kpi_w,
        kpi_h,
        copy_value("metric_peak_level"),
        format!("{peak_val:+.1} {COPY_UNIT_DBFS}"),
        if state.whine_alert_active {
            style.status_error
        } else {
            style.status_ok
        },
        &style,
    );
    push_metric_card(
        &mut cmds,
        pad + (kpi_w + kpi_gap) * 3.0,
        kpi_y,
        kpi_w,
        kpi_h,
        copy_value("label_resonance"),
        format!("{} {COPY_UNIT_COUNT}", state.order_cursors.len()),
        style.status_warn,
        &style,
    );

    let footer_h = 34.0_f32;
    let body_y = kpi_y + kpi_h + 10.0;
    let body_h = (vh - body_y - pad - footer_h - 10.0).max(160.0);
    let side_w = (inner_w * 0.27).clamp(240.0, 340.0);
    let scale_w = 14.0_f32;
    let plot_panel_w = (inner_w - side_w - scale_w - 20.0).max(180.0);

    cmds.push(Draw2dCommand::RoundedRect {
        rect: clamped_rect(pad, body_y, plot_panel_w, body_h),
        radii: [7.0; 4],
        fill: style.panel_bg,
        stroke: style.border_subtle,
        stroke_width: style.stroke_base,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        clamped_rect(pad + 14.0, body_y + 9.0, 200.0, 16.0),
        copy_value("tab_campbell"),
        11.5,
        style.text_primary,
    ));

    let axis_left = 54.0_f32;
    let axis_bottom = 30.0_f32;
    let grid_x = pad + axis_left;
    let grid_y = body_y + 30.0;
    let grid_w = (plot_panel_w - axis_left - 16.0).max(40.0);
    let grid_h = (body_h - 30.0 - axis_bottom).max(40.0);

    cmds.push(Draw2dCommand::Rect {
        rect: clamped_rect(grid_x, grid_y, grid_w, grid_h),
        fill: style.sunken_bg,
        stroke: style.border_strong,
        stroke_width: style.stroke_base,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        clamped_rect(pad + 6.0, grid_y, axis_left - 10.0, 12.0),
        format!("{:.0}", CAMPBELL_MAX_RPM_DEFAULT),
        9.0,
        style.text_secondary,
    ));
    cmds.push(Draw2dCommand::text(
        clamped_rect(
            pad + 6.0,
            grid_y + grid_h * 0.5 - 6.0,
            axis_left - 10.0,
            12.0,
        ),
        format!(
            "{:.0}",
            (CAMPBELL_MIN_RPM_DEFAULT + CAMPBELL_MAX_RPM_DEFAULT) * 0.5
        ),
        9.0,
        style.text_secondary,
    ));
    cmds.push(Draw2dCommand::text(
        clamped_rect(pad + 6.0, grid_y + grid_h - 12.0, axis_left - 10.0, 12.0),
        format!("{:.0}", CAMPBELL_MIN_RPM_DEFAULT),
        9.0,
        style.text_secondary,
    ));
    cmds.push(Draw2dCommand::text(
        clamped_rect(grid_x, grid_y + grid_h + 6.0, 80.0, 12.0),
        format!("0 {COPY_UNIT_HZ}"),
        9.0,
        style.text_secondary,
    ));
    cmds.push(Draw2dCommand::text(
        clamped_rect(
            grid_x + grid_w * 0.5 - 48.0,
            grid_y + grid_h + 6.0,
            110.0,
            12.0,
        ),
        COPY_AXIS_FREQ,
        9.5,
        style.text_secondary,
    ));
    cmds.push(Draw2dCommand::text(
        clamped_rect(grid_x + grid_w - 76.0, grid_y + grid_h + 6.0, 76.0, 12.0),
        format!("{:.0} {COPY_UNIT_HZ}", CAMPBELL_MAX_FREQ_HZ_DEFAULT),
        9.0,
        style.text_secondary,
    ));
    cmds.push(Draw2dCommand::text(
        clamped_rect(pad + 190.0, body_y + 9.0, 130.0, 14.0),
        COPY_AXIS_RPM,
        9.5,
        style.text_secondary,
    ));

    let side_overhead = 18 + cursors_to_draw * 5;
    let overlay_overhead = 10 + cursors_to_draw * 2;
    let reserved = cmds.len() + side_overhead + overlay_overhead;
    let max_cells = NVH_CAMPBELL_MAX_DRAW_COMMANDS.saturating_sub(reserved);

    let mut cells_rendered = 0_usize;
    if has_waterfall {
        let (rows, cols) = compute_downsample_dims(
            state.rpm_rows,
            state.freq_cols,
            state.normalized_cells.len(),
            max_cells,
        );
        if rows > 0 && cols > 0 {
            let cell_w = grid_w / (cols as f32);
            let cell_h = grid_h / (rows as f32);
            for r in 0..rows {
                let y = grid_y + ((rows - 1 - r) as f32) * cell_h;
                for c in 0..cols {
                    let x = grid_x + (c as f32) * cell_w;
                    let energy = sample_campbell_cell(state, r, c, rows, cols);
                    let (fill, opacity) = intensity_color_and_opacity(energy, &style);
                    cmds.push(Draw2dCommand::Rect {
                        rect: clamped_rect(x, y, cell_w, cell_h),
                        fill,
                        stroke: style.none,
                        stroke_width: 0.0,
                        opacity,
                    });
                    cells_rendered += 1;
                }
            }
        }
    } else {
        cmds.push(Draw2dCommand::text(
            clamped_rect(
                grid_x + 20.0,
                grid_y + grid_h * 0.5 - 10.0,
                (grid_w - 40.0).max(0.0),
                20.0,
            ),
            copy_value("empty_waterfall"),
            13.0,
            style.text_secondary,
        ));
    }

    if has_waterfall {
        let rpm_span = (CAMPBELL_MAX_RPM_DEFAULT - CAMPBELL_MIN_RPM_DEFAULT).max(1.0);
        let clamped_rpm = rpm_val.clamp(CAMPBELL_MIN_RPM_DEFAULT, CAMPBELL_MAX_RPM_DEFAULT);
        let rpm_norm = (clamped_rpm - CAMPBELL_MIN_RPM_DEFAULT) / rpm_span;
        let cursor_y = grid_y + grid_h * (1.0 - rpm_norm);
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(grid_x, cursor_y),
            end: Vec2::new(grid_x + grid_w, cursor_y),
            color: style.text_primary,
            width: style.stroke_base,
            opacity: 0.72,
        });

        for (idx, cursor) in state.order_cursors.iter().take(cursors_to_draw).enumerate() {
            let ratio = sanitize_metric(cursor.order_ratio, 0.0);
            if ratio <= 0.0 {
                continue;
            }
            let f_start = CAMPBELL_MIN_RPM_DEFAULT * ratio / 60.0;
            let f_end = CAMPBELL_MAX_RPM_DEFAULT * ratio / 60.0;
            let x0 = grid_x + (f_start / CAMPBELL_MAX_FREQ_HZ_DEFAULT).clamp(0.0, 1.0) * grid_w;
            let y0 = grid_y + grid_h;
            let (x1, y1) = if f_end <= CAMPBELL_MAX_FREQ_HZ_DEFAULT {
                (
                    grid_x + (f_end / CAMPBELL_MAX_FREQ_HZ_DEFAULT) * grid_w,
                    grid_y,
                )
            } else {
                let rpm_clip = (CAMPBELL_MAX_FREQ_HZ_DEFAULT * 60.0 / ratio)
                    .clamp(CAMPBELL_MIN_RPM_DEFAULT, CAMPBELL_MAX_RPM_DEFAULT);
                let clip_norm = (rpm_clip - CAMPBELL_MIN_RPM_DEFAULT) / rpm_span;
                (grid_x + grid_w, grid_y + grid_h * (1.0 - clip_norm))
            };
            let color = order_line_color(idx, &style);
            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(x0, y0),
                end: Vec2::new(x1, y1),
                color,
                width: style.stroke_strong,
                opacity: 0.92,
            });
            let f_curr = clamped_rpm * ratio / 60.0;
            if f_curr >= 0.0 && f_curr <= CAMPBELL_MAX_FREQ_HZ_DEFAULT {
                let cx = grid_x + (f_curr / CAMPBELL_MAX_FREQ_HZ_DEFAULT) * grid_w;
                cmds.push(Draw2dCommand::Circle {
                    center: Vec2::new(cx, cursor_y),
                    radius: 4.5,
                    fill: color,
                    stroke: style.text_primary,
                    stroke_width: style.stroke_base,
                    opacity: 1.0,
                });
            }
        }
    }

    let scale_x = pad + plot_panel_w + 10.0;
    let legend_steps = 6_usize;
    let step_h = body_h / (legend_steps as f32);
    for i in 0..legend_steps {
        let level = 1.0 - ((i as f32) + 0.5) / (legend_steps as f32);
        let (fill, opacity) = intensity_color_and_opacity(level, &style);
        cmds.push(Draw2dCommand::Rect {
            rect: clamped_rect(scale_x, body_y + (i as f32) * step_h, scale_w, step_h + 0.5),
            fill,
            stroke: style.none,
            stroke_width: 0.0,
            opacity,
        });
    }
    cmds.push(Draw2dCommand::Rect {
        rect: clamped_rect(scale_x, body_y, scale_w, body_h),
        fill: style.none,
        stroke: style.border_subtle,
        stroke_width: style.stroke_base,
        opacity: 1.0,
    });

    let side_x = scale_x + scale_w + 10.0;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: clamped_rect(side_x, body_y, side_w, body_h),
        radii: [7.0; 4],
        fill: style.panel_bg,
        stroke: style.border_subtle,
        stroke_width: style.stroke_base,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        clamped_rect(side_x + 12.0, body_y + 10.0, (side_w - 24.0).max(0.0), 16.0),
        copy_value("tab_orders"),
        11.5,
        style.text_primary,
    ));
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(side_x + 10.0, body_y + 32.0),
        end: Vec2::new(side_x + side_w - 10.0, body_y + 32.0),
        color: style.divider,
        width: style.stroke_base,
        opacity: 1.0,
    });

    if cursors_to_draw == 0 {
        cmds.push(Draw2dCommand::text(
            clamped_rect(side_x + 12.0, body_y + 44.0, (side_w - 24.0).max(0.0), 16.0),
            COPY_NO_ORDERS,
            10.5,
            style.text_secondary,
        ));
    } else {
        let row_h = 54.0_f32;
        for (idx, cursor) in state.order_cursors.iter().take(cursors_to_draw).enumerate() {
            let ry = body_y + 42.0 + (idx as f32) * (row_h + 8.0);
            if ry + row_h > body_y + body_h - 10.0 {
                break;
            }
            let ratio = sanitize_metric(cursor.order_ratio, 0.0);
            let lvl = sanitize_metric(cursor.level_dbfs, -96.0);
            let bar_norm = level_to_norm_bar(lvl);
            let line_color = order_line_color(idx, &style);
            cmds.push(Draw2dCommand::RoundedRect {
                rect: clamped_rect(side_x + 10.0, ry, (side_w - 20.0).max(0.0), row_h),
                radii: [5.0; 4],
                fill: style.card_bg,
                stroke: style.border_subtle,
                stroke_width: style.stroke_base,
                opacity: 1.0,
            });
            cmds.push(Draw2dCommand::text(
                clamped_rect(side_x + 18.0, ry + 7.0, (side_w - 36.0).max(0.0), 14.0),
                cursor.label_zh.as_str(),
                10.5,
                style.text_primary,
            ));
            cmds.push(Draw2dCommand::text(
                clamped_rect(side_x + 18.0, ry + 23.0, (side_w - 36.0).max(0.0), 13.0),
                format!("{ratio:.1} {COPY_UNIT_ORDER} · {lvl:+.1} {COPY_UNIT_DBFS}"),
                9.5,
                style.text_secondary,
            ));
            let bar_w = (side_w - 36.0).max(0.0);
            cmds.push(Draw2dCommand::Rect {
                rect: clamped_rect(side_x + 18.0, ry + 41.0, bar_w, 5.0),
                fill: style.sunken_bg,
                stroke: style.none,
                stroke_width: 0.0,
                opacity: 1.0,
            });
            cmds.push(Draw2dCommand::Rect {
                rect: clamped_rect(side_x + 18.0, ry + 41.0, bar_w * bar_norm, 5.0),
                fill: line_color,
                stroke: style.none,
                stroke_width: 0.0,
                opacity: 1.0,
            });
        }
    }

    let footer_y = body_y + body_h + 10.0;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: clamped_rect(pad, footer_y, inner_w, footer_h),
        radii: [5.0; 4],
        fill: style.accent_soft,
        stroke: style.border_subtle,
        stroke_width: style.stroke_base,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        clamped_rect(pad + 14.0, footer_y + 9.0, (inner_w - 28.0).max(0.0), 16.0),
        format!(
            "{COPY_DYNAMIC_LABEL}：{COPY_RANGE_LOW} / {COPY_RANGE_MID} / {COPY_RANGE_HIGH}  ·  {COPY_GRID_LABEL}：{}×{}  ·  {}：{}",
            state.rpm_rows,
            state.freq_cols,
            copy_value("label_resonance"),
            state.order_cursors.len()
        ),
        10.0,
        style.text_primary,
    ));

    let within_budget = cmds.len() <= NVH_CAMPBELL_MAX_DRAW_COMMANDS;
    cmds.truncate(NVH_CAMPBELL_MAX_DRAW_COMMANDS);
    let stats = CampbellRenderStats {
        total_commands: cmds.len(),
        cells_rendered,
        within_budget,
    };
    (cmds, stats)
}
