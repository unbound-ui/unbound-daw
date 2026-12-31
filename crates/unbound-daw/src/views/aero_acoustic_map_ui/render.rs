use crate::views::studio_theme::{DawThemeId, StudioThemeTokens};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use super::copy::{
    COPY_AXIS_SPANWISE, COPY_AXIS_STREAMWISE, COPY_CAMPAIGN_PREFIX, COPY_EMPTY_HOTSPOTS,
    COPY_FLOW_DIRECTION, COPY_FOOTER_BUDGET, COPY_FOOTER_CELLS, COPY_FOOTER_GRID,
    COPY_HOTSPOT_COUNT_PREFIX, COPY_HOTSPOT_POS_PREFIX, COPY_NO_HOTSPOT, COPY_SCALE_FLOOR,
    COPY_SCALE_MID, COPY_SCALE_PEAK, COPY_STATUS_TONAL_CALM, COPY_THEME_DARK, COPY_THEME_HC,
    COPY_THEME_LIGHT, COPY_THEME_WARM, COPY_UNIT_DB, COPY_UNIT_MACH, copy_value,
};
use super::state::{
    AERO_ACOUSTIC_MAP_MAX_DRAW_COMMANDS, AeroAcousticMapViewState, AeroHotspotVm,
    AeroMapRenderStats, AeroMapViewport, compute_grid_downsample_dims, ranked_hotspots,
    sample_downsampled_cell, sanitize_metric, sanitize_unit,
};

struct AeroThemeStyle {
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

fn resolve_theme_style(theme: DawThemeId) -> AeroThemeStyle {
    let tokens = StudioThemeTokens::for_theme(theme);
    let is_hc = tokens.id.is_high_contrast();
    let (stroke_base, stroke_strong, cell_opacity_floor, theme_label) = match tokens.id {
        DawThemeId::Dark => (1.0, 1.75, 0.30, COPY_THEME_DARK),
        DawThemeId::Light => (1.0, 1.75, 0.42, COPY_THEME_LIGHT),
        DawThemeId::WarmAnalog => (1.1, 1.85, 0.36, COPY_THEME_WARM),
        DawThemeId::HighContrast => (1.75, 2.5, 0.72, COPY_THEME_HC),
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
    AeroThemeStyle {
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

fn intensity_color_and_opacity(value: f32, style: &AeroThemeStyle) -> (Draw2dColor, f32) {
    let v = sanitize_unit(value);
    let opacity = (style.cell_opacity_floor + v * (1.0 - style.cell_opacity_floor)).clamp(0.0, 1.0);
    let color = if v < 0.18 {
        Draw2dColor::Token(Token::SURFACE_SUNKEN)
    } else if v < 0.36 {
        Draw2dColor::Token(Token::SECONDARY_SOFT)
    } else if v < 0.56 {
        Draw2dColor::Token(Token::ACCENT)
    } else if v < 0.74 {
        Draw2dColor::Token(Token::SUCCESS)
    } else if v < 0.88 {
        Draw2dColor::Token(Token::WARNING)
    } else {
        Draw2dColor::Token(Token::ERROR)
    };
    (color, opacity)
}

fn hotspot_badge_color(rank: usize, style: &AeroThemeStyle) -> Draw2dColor {
    match rank {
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
    style: &AeroThemeStyle,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect: clamped_rect(x, y, w, h),
        radii: [6.0; 4],
        fill: style.card_bg,
        stroke: style.border_subtle,
        stroke_width: style.stroke_base,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::RoundedRect {
        rect: clamped_rect(x + 3.0, y + 8.0, 3.0, (h - 16.0).max(0.0)),
        radii: [1.5; 4],
        fill: accent_color,
        stroke: style.none,
        stroke_width: 0.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        clamped_rect(x + 14.0, y + 8.0, (w - 20.0).max(0.0), 14.0),
        label,
        11.0,
        style.text_secondary,
    ));
    cmds.push(Draw2dCommand::text(
        clamped_rect(x + 14.0, y + 26.0, (w - 20.0).max(0.0), 22.0),
        value_text,
        14.0,
        style.text_primary,
    ));
}

fn push_header(
    cmds: &mut Vec<Draw2dCommand>,
    state: &AeroAcousticMapViewState,
    pad: f32,
    inner_w: f32,
    header_h: f32,
    style: &AeroThemeStyle,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect: clamped_rect(pad, pad, inner_w, header_h),
        radii: [8.0; 4],
        fill: style.panel_bg,
        stroke: style.border_subtle,
        stroke_width: style.stroke_base,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        clamped_rect(pad + 14.0, pad + 8.0, (inner_w * 0.42).max(120.0), 20.0),
        copy_value("panel_title"),
        15.0,
        style.text_primary,
    ));
    let campaign_line = format!("{COPY_CAMPAIGN_PREFIX}：{}", state.campaign_name_zh);
    cmds.push(Draw2dCommand::text(
        clamped_rect(pad + 14.0, pad + 30.0, (inner_w * 0.48).max(140.0), 16.0),
        campaign_line,
        11.0,
        style.text_secondary,
    ));

    let tab_w = 104.0_f32;
    let tab_h = 26.0_f32;
    let tab_y = pad + (header_h - tab_h) * 0.5;
    let tab1_x = (pad + inner_w * 0.52).max(pad + 320.0);
    let tab2_x = tab1_x + tab_w + 8.0;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: clamped_rect(tab1_x, tab_y, tab_w, tab_h),
        radii: [5.0; 4],
        fill: style.accent,
        stroke: style.none,
        stroke_width: 0.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        clamped_rect(tab1_x + 10.0, tab_y + 5.0, tab_w - 20.0, 16.0),
        copy_value("tab_source_map"),
        11.5,
        style.on_accent,
    ));
    cmds.push(Draw2dCommand::RoundedRect {
        rect: clamped_rect(tab2_x, tab_y, tab_w + 14.0, tab_h),
        radii: [5.0; 4],
        fill: style.card_bg,
        stroke: style.border_subtle,
        stroke_width: style.stroke_base,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        clamped_rect(tab2_x + 10.0, tab_y + 5.0, tab_w - 6.0, 16.0),
        copy_value("tab_hotspots"),
        11.5,
        style.text_primary,
    ));

    let theme_pill_w = 64.0_f32;
    let theme_pill_x = pad + inner_w - theme_pill_w - 12.0;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: clamped_rect(theme_pill_x, tab_y, theme_pill_w, tab_h),
        radii: [5.0; 4],
        fill: style.card_bg,
        stroke: style.border_subtle,
        stroke_width: style.stroke_base,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        clamped_rect(theme_pill_x + 10.0, tab_y + 5.0, theme_pill_w - 16.0, 16.0),
        style.theme_label,
        11.0,
        style.text_secondary,
    ));

    let badge_w = 112.0_f32;
    let badge_x = theme_pill_x - badge_w - 10.0;
    let (badge_fill, badge_stroke, badge_text_color, badge_label) = if state.tonal_alert_active {
        (
            style.status_error_soft,
            style.status_error,
            style.status_error,
            copy_value("badge_tonal_alert"),
        )
    } else {
        (
            style.status_ok_soft,
            style.status_ok,
            style.status_ok,
            COPY_STATUS_TONAL_CALM,
        )
    };
    cmds.push(Draw2dCommand::RoundedRect {
        rect: clamped_rect(badge_x, tab_y, badge_w, tab_h),
        radii: [5.0; 4],
        fill: badge_fill,
        stroke: badge_stroke,
        stroke_width: style.stroke_base,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        clamped_rect(badge_x + 10.0, tab_y + 5.0, badge_w - 16.0, 16.0),
        badge_label,
        11.0,
        badge_text_color,
    ));
}

fn push_kpi_strip(
    cmds: &mut Vec<Draw2dCommand>,
    state: &AeroAcousticMapViewState,
    top_hotspot: Option<&AeroHotspotVm>,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    style: &AeroThemeStyle,
) {
    let gap = 10.0_f32;
    let card_w = ((w - gap * 3.0) / 4.0).max(60.0);
    let mach_val = sanitize_metric(state.mach_number, 0.0, 0.85);
    let oaspl_val = sanitize_metric(state.oaspl_db, 0.0, 200.0);
    let peak_text = match top_hotspot {
        Some(hs) => format!(
            "{} ({:.2}, {:.2})",
            hs.label_zh,
            sanitize_unit(hs.norm_x),
            sanitize_unit(hs.norm_y)
        ),
        None => String::from(COPY_NO_HOTSPOT),
    };
    let (diag_text, diag_accent) = if state.diagonal_removal_enabled {
        (copy_value("status_enabled"), style.status_ok)
    } else {
        (copy_value("status_bypassed"), style.status_warn)
    };

    push_metric_card(
        cmds,
        x,
        y,
        card_w,
        h,
        copy_value("metric_mach"),
        format!("{COPY_UNIT_MACH} {mach_val:.2}"),
        style.accent,
        style,
    );
    push_metric_card(
        cmds,
        x + card_w + gap,
        y,
        card_w,
        h,
        copy_value("metric_oaspl"),
        format!("{oaspl_val:.1} {COPY_UNIT_DB}"),
        if state.tonal_alert_active {
            style.status_error
        } else {
            style.status_warn
        },
        style,
    );
    push_metric_card(
        cmds,
        x + (card_w + gap) * 2.0,
        y,
        card_w,
        h,
        copy_value("metric_peak_source"),
        peak_text,
        style.status_error,
        style,
    );
    push_metric_card(
        cmds,
        x + (card_w + gap) * 3.0,
        y,
        card_w,
        h,
        copy_value("metric_diag_removal"),
        String::from(diag_text),
        diag_accent,
        style,
    );
}

fn push_color_scale_bar(
    cmds: &mut Vec<Draw2dCommand>,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    dynamic_range_db: f32,
    style: &AeroThemeStyle,
) {
    let dr = sanitize_metric(dynamic_range_db, 1.0, 120.0);
    cmds.push(Draw2dCommand::text(
        clamped_rect(x, y, w, 15.0),
        copy_value("label_dynamic_range"),
        10.5,
        style.text_secondary,
    ));
    cmds.push(Draw2dCommand::text(
        clamped_rect(x, y + 16.0, w, 15.0),
        format!("{dr:.1} {COPY_UNIT_DB}"),
        11.0,
        style.text_primary,
    ));
    let bar_x = x + 4.0;
    let bar_y = y + 36.0;
    let bar_w = 18.0_f32;
    let bar_h = (h - 52.0).max(40.0);
    let steps: usize = 12;
    let step_h = bar_h / (steps as f32);
    for idx in 0..steps {
        let level = 1.0 - (idx as f32) / ((steps - 1) as f32);
        let (fill, opacity) = intensity_color_and_opacity(level, style);
        cmds.push(Draw2dCommand::Rect {
            rect: clamped_rect(bar_x, bar_y + (idx as f32) * step_h, bar_w, step_h + 0.5),
            fill,
            stroke: style.none,
            stroke_width: 0.0,
            opacity,
        });
    }
    cmds.push(Draw2dCommand::Rect {
        rect: clamped_rect(bar_x, bar_y, bar_w, bar_h),
        fill: style.none,
        stroke: style.border_subtle,
        stroke_width: style.stroke_base,
        opacity: 1.0,
    });
    let label_x = bar_x + bar_w + 6.0;
    let label_w = (w - bar_w - 10.0).max(32.0);
    cmds.push(Draw2dCommand::text(
        clamped_rect(label_x, bar_y - 2.0, label_w, 14.0),
        format!("{COPY_SCALE_PEAK} 0"),
        10.0,
        style.text_primary,
    ));
    cmds.push(Draw2dCommand::text(
        clamped_rect(label_x, bar_y + bar_h * 0.5 - 7.0, label_w, 14.0),
        format!("{COPY_SCALE_MID} -{:.0}", dr * 0.5),
        10.0,
        style.text_secondary,
    ));
    cmds.push(Draw2dCommand::text(
        clamped_rect(label_x, bar_y + bar_h - 14.0, label_w, 14.0),
        format!("{COPY_SCALE_FLOOR} -{dr:.0}"),
        10.0,
        style.text_secondary,
    ));
}

fn push_source_map_panel(
    cmds: &mut Vec<Draw2dCommand>,
    state: &AeroAcousticMapViewState,
    ranked: &[&AeroHotspotVm],
    rect: Rect,
    style: &AeroThemeStyle,
) -> usize {
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [8.0; 4],
        fill: style.panel_bg,
        stroke: style.border_subtle,
        stroke_width: style.stroke_base,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        clamped_rect(rect.origin.x + 14.0, rect.origin.y + 10.0, 180.0, 18.0),
        copy_value("tab_source_map"),
        13.0,
        style.text_primary,
    ));
    cmds.push(Draw2dCommand::text(
        clamped_rect(
            rect.origin.x + rect.size.x - 150.0,
            rect.origin.y + 10.0,
            136.0,
            16.0,
        ),
        format!("{COPY_FLOW_DIRECTION} →"),
        11.0,
        style.accent,
    ));

    let scale_w = 88.0_f32;
    let plot_x = rect.origin.x + 36.0;
    let plot_y = rect.origin.y + 36.0;
    let plot_w = (rect.size.x - scale_w - 58.0).max(80.0);
    let plot_h = (rect.size.y - 68.0).max(80.0);

    cmds.push(Draw2dCommand::Rect {
        rect: clamped_rect(plot_x, plot_y, plot_w, plot_h),
        fill: style.sunken_bg,
        stroke: style.border_strong,
        stroke_width: style.stroke_base,
        opacity: 1.0,
    });

    let has_map = state.grid_cols > 0 && state.grid_rows > 0 && !state.normalized_cells.is_empty();
    let mut cells_rendered: usize = 0;

    if has_map {
        let (draw_cols, draw_rows) = compute_grid_downsample_dims(state.grid_cols, state.grid_rows);
        let cell_w = plot_w / (draw_cols as f32);
        let cell_h = plot_h / (draw_rows as f32);
        for r in 0..draw_rows {
            let cy = plot_y + (r as f32) * cell_h;
            for c in 0..draw_cols {
                let cx = plot_x + (c as f32) * cell_w;
                let intensity = sample_downsampled_cell(state, draw_cols, draw_rows, c, r);
                let (fill, opacity) = intensity_color_and_opacity(intensity, style);
                cmds.push(Draw2dCommand::Rect {
                    rect: clamped_rect(cx, cy, cell_w + 0.5, cell_h + 0.5),
                    fill,
                    stroke: style.none,
                    stroke_width: 0.0,
                    opacity,
                });
                cells_rendered += 1;
            }
        }
    } else {
        let box_w = (plot_w * 0.62).clamp(180.0, 360.0);
        let box_h = 56.0_f32;
        let bx = plot_x + (plot_w - box_w) * 0.5;
        let by = plot_y + (plot_h - box_h) * 0.5;
        cmds.push(Draw2dCommand::RoundedRect {
            rect: clamped_rect(bx, by, box_w, box_h),
            radii: [6.0; 4],
            fill: style.card_bg,
            stroke: style.border_subtle,
            stroke_width: style.stroke_base,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            clamped_rect(bx + 16.0, by + 18.0, box_w - 32.0, 20.0),
            copy_value("empty_map"),
            12.5,
            style.text_secondary,
        ));
    }

    for step in 1..4_usize {
        let frac = (step as f32) / 4.0;
        let gx = plot_x + frac * plot_w;
        let gy = plot_y + frac * plot_h;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(gx, plot_y),
            end: Vec2::new(gx, plot_y + plot_h),
            color: style.divider,
            width: 0.75,
            opacity: 0.45,
        });
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(plot_x, gy),
            end: Vec2::new(plot_x + plot_w, gy),
            color: style.divider,
            width: 0.75,
            opacity: 0.45,
        });
    }

    if has_map {
        for (rank, hs) in ranked.iter().enumerate() {
            let hx = plot_x + sanitize_unit(hs.norm_x) * plot_w;
            let hy = plot_y + (1.0 - sanitize_unit(hs.norm_y)) * plot_h;
            let badge_color = hotspot_badge_color(rank, style);
            cmds.push(Draw2dCommand::Circle {
                center: Vec2::new(hx, hy),
                radius: 9.0,
                fill: style.none,
                stroke: badge_color,
                stroke_width: style.stroke_strong,
                opacity: 0.95,
            });
            cmds.push(Draw2dCommand::Line {
                start: Vec2::new((hx - 14.0).max(plot_x), hy),
                end: Vec2::new((hx + 14.0).min(plot_x + plot_w), hy),
                color: badge_color,
                width: style.stroke_base,
                opacity: 0.9,
            });
            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(hx, (hy - 14.0).max(plot_y)),
                end: Vec2::new(hx, (hy + 14.0).min(plot_y + plot_h)),
                color: badge_color,
                width: style.stroke_base,
                opacity: 0.9,
            });
            let tag_w = 132.0_f32;
            let tag_h = 20.0_f32;
            let tag_x = if hx + 12.0 + tag_w <= plot_x + plot_w {
                hx + 12.0
            } else {
                (hx - tag_w - 12.0).max(plot_x + 4.0)
            };
            let tag_y =
                (hy - 10.0).clamp(plot_y + 4.0, (plot_y + plot_h - tag_h - 4.0).max(plot_y));
            cmds.push(Draw2dCommand::RoundedRect {
                rect: clamped_rect(tag_x, tag_y, tag_w, tag_h),
                radii: [4.0; 4],
                fill: style.card_bg,
                stroke: badge_color,
                stroke_width: style.stroke_base,
                opacity: 0.92,
            });
            let lvl = sanitize_metric(hs.level_db, 0.0, 200.0);
            cmds.push(Draw2dCommand::text(
                clamped_rect(tag_x + 6.0, tag_y + 3.0, tag_w - 10.0, 14.0),
                format!("{} {lvl:.1}{COPY_UNIT_DB}", hs.label_zh),
                10.0,
                style.text_primary,
            ));
        }
    }

    cmds.push(Draw2dCommand::text(
        clamped_rect(plot_x, plot_y + plot_h + 8.0, 200.0, 16.0),
        COPY_AXIS_STREAMWISE,
        10.5,
        style.text_secondary,
    ));
    cmds.push(Draw2dCommand::text(
        clamped_rect(rect.origin.x + 8.0, rect.origin.y + 36.0, 24.0, 16.0),
        "1.0",
        9.5,
        style.text_secondary,
    ));
    cmds.push(Draw2dCommand::text(
        clamped_rect(rect.origin.x + 8.0, plot_y + plot_h - 14.0, 24.0, 14.0),
        "0.0",
        9.5,
        style.text_secondary,
    ));
    cmds.push(Draw2dCommand::text(
        clamped_rect(plot_x + plot_w - 130.0, plot_y + plot_h + 8.0, 130.0, 16.0),
        COPY_AXIS_SPANWISE,
        10.5,
        style.text_secondary,
    ));

    push_color_scale_bar(
        cmds,
        plot_x + plot_w + 12.0,
        plot_y,
        scale_w,
        plot_h,
        state.dynamic_range_db,
        style,
    );

    cells_rendered
}

fn push_hotspots_sidebar(
    cmds: &mut Vec<Draw2dCommand>,
    state: &AeroAcousticMapViewState,
    ranked: &[&AeroHotspotVm],
    rect: Rect,
    style: &AeroThemeStyle,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [8.0; 4],
        fill: style.panel_bg,
        stroke: style.border_subtle,
        stroke_width: style.stroke_base,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        clamped_rect(
            rect.origin.x + 14.0,
            rect.origin.y + 10.0,
            (rect.size.x - 110.0).max(80.0),
            18.0,
        ),
        copy_value("tab_hotspots"),
        13.0,
        style.text_primary,
    ));
    cmds.push(Draw2dCommand::text(
        clamped_rect(
            rect.origin.x + rect.size.x - 96.0,
            rect.origin.y + 11.0,
            84.0,
            16.0,
        ),
        format!("{COPY_HOTSPOT_COUNT_PREFIX} {}", ranked.len()),
        11.0,
        style.text_secondary,
    ));
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(rect.origin.x + 12.0, rect.origin.y + 34.0),
        end: Vec2::new(rect.origin.x + rect.size.x - 12.0, rect.origin.y + 34.0),
        color: style.divider,
        width: style.stroke_base,
        opacity: 0.7,
    });

    if ranked.is_empty() {
        cmds.push(Draw2dCommand::RoundedRect {
            rect: clamped_rect(
                rect.origin.x + 14.0,
                rect.origin.y + 48.0,
                (rect.size.x - 28.0).max(40.0),
                48.0,
            ),
            radii: [6.0; 4],
            fill: style.card_bg,
            stroke: style.border_subtle,
            stroke_width: style.stroke_base,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            clamped_rect(
                rect.origin.x + 24.0,
                rect.origin.y + 64.0,
                (rect.size.x - 48.0).max(40.0),
                18.0,
            ),
            COPY_EMPTY_HOTSPOTS,
            11.5,
            style.text_secondary,
        ));
        return;
    }

    let max_db = sanitize_metric(state.oaspl_db, 40.0, 200.0);
    let dr = sanitize_metric(state.dynamic_range_db, 6.0, 120.0);
    let row_h = 66.0_f32;
    let row_gap = 8.0_f32;
    let start_y = rect.origin.y + 44.0;
    let row_w = (rect.size.x - 24.0).max(60.0);

    for (idx, hs) in ranked.iter().enumerate() {
        let ry = start_y + (idx as f32) * (row_h + row_gap);
        if ry + row_h > rect.origin.y + rect.size.y - 8.0 {
            break;
        }
        let color = hotspot_badge_color(idx, style);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: clamped_rect(rect.origin.x + 12.0, ry, row_w, row_h),
            radii: [6.0; 4],
            fill: style.card_bg,
            stroke: style.border_subtle,
            stroke_width: style.stroke_base,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(rect.origin.x + 26.0, ry + 18.0),
            radius: 5.0,
            fill: color,
            stroke: style.none,
            stroke_width: 0.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            clamped_rect(
                rect.origin.x + 38.0,
                ry + 10.0,
                (row_w - 110.0).max(60.0),
                16.0,
            ),
            hs.label_zh.as_str(),
            12.0,
            style.text_primary,
        ));
        let lvl = sanitize_metric(hs.level_db, 0.0, 200.0);
        cmds.push(Draw2dCommand::text(
            clamped_rect(rect.origin.x + row_w - 68.0, ry + 10.0, 72.0, 16.0),
            format!("{lvl:.1} {COPY_UNIT_DB}"),
            11.5,
            color,
        ));
        let pos_text = format!(
            "{COPY_HOTSPOT_POS_PREFIX} ({:.2}, {:.2})",
            sanitize_unit(hs.norm_x),
            sanitize_unit(hs.norm_y)
        );
        cmds.push(Draw2dCommand::text(
            clamped_rect(
                rect.origin.x + 22.0,
                ry + 30.0,
                (row_w - 32.0).max(60.0),
                14.0,
            ),
            pos_text,
            10.5,
            style.text_secondary,
        ));

        let bar_x = rect.origin.x + 22.0;
        let bar_y = ry + 48.0;
        let bar_w = (row_w - 34.0).max(20.0);
        let fill_ratio = ((lvl - (max_db - dr)) / dr).clamp(0.08, 1.0);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: clamped_rect(bar_x, bar_y, bar_w, 8.0),
            radii: [4.0; 4],
            fill: style.sunken_bg,
            stroke: style.none,
            stroke_width: 0.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::RoundedRect {
            rect: clamped_rect(bar_x, bar_y, bar_w * fill_ratio, 8.0),
            radii: [4.0; 4],
            fill: color,
            stroke: style.none,
            stroke_width: 0.0,
            opacity: 0.92,
        });
    }
}

fn push_footer(
    cmds: &mut Vec<Draw2dCommand>,
    state: &AeroAcousticMapViewState,
    cells_rendered: usize,
    pad: f32,
    footer_y: f32,
    inner_w: f32,
    footer_h: f32,
    style: &AeroThemeStyle,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect: clamped_rect(pad, footer_y, inner_w, footer_h),
        radii: [6.0; 4],
        fill: style.panel_bg,
        stroke: style.border_subtle,
        stroke_width: style.stroke_base,
        opacity: 1.0,
    });
    let left_text = format!(
        "{COPY_FOOTER_GRID}：{}×{}    {COPY_FOOTER_CELLS}：{cells_rendered}",
        state.grid_cols, state.grid_rows
    );
    cmds.push(Draw2dCommand::text(
        clamped_rect(
            pad + 14.0,
            footer_y + 8.0,
            (inner_w * 0.55).max(160.0),
            16.0,
        ),
        left_text,
        11.0,
        style.text_secondary,
    ));
    let projected_total = cmds.len() + 1;
    let right_text =
        format!("{COPY_FOOTER_BUDGET}：{projected_total}/{AERO_ACOUSTIC_MAP_MAX_DRAW_COMMANDS}");
    cmds.push(Draw2dCommand::text(
        clamped_rect(pad + inner_w - 190.0, footer_y + 8.0, 176.0, 16.0),
        right_text,
        11.0,
        style.accent_soft,
    ));
}

pub fn render_aero_acoustic_map_view(
    state: &AeroAcousticMapViewState,
    viewport: AeroMapViewport,
    theme: DawThemeId,
) -> (Vec<Draw2dCommand>, AeroMapRenderStats) {
    let style = resolve_theme_style(theme);
    if !viewport.width.is_finite()
        || !viewport.height.is_finite()
        || viewport.width <= 0.0
        || viewport.height <= 0.0
    {
        let stats = AeroMapRenderStats {
            total_commands: 0,
            cells_rendered: 0,
            within_budget: true,
        };
        return (Vec::new(), stats);
    }

    let mut cmds = Vec::with_capacity(AERO_ACOUSTIC_MAP_MAX_DRAW_COMMANDS);
    cmds.push(Draw2dCommand::Rect {
        rect: clamped_rect(0.0, 0.0, viewport.width, viewport.height),
        fill: style.canvas_bg,
        stroke: style.none,
        stroke_width: 0.0,
        opacity: 1.0,
    });

    let pad = 14.0_f32;
    let gap = 10.0_f32;
    let inner_w = (viewport.width - pad * 2.0).max(200.0);
    let header_h = 54.0_f32;
    let kpi_h = 58.0_f32;
    let footer_h = 32.0_f32;

    push_header(&mut cmds, state, pad, inner_w, header_h, &style);

    let ranked = ranked_hotspots(&state.hotspots);
    let top_hotspot = ranked.first().copied();
    let kpi_y = pad + header_h + gap;
    push_kpi_strip(
        &mut cmds,
        state,
        top_hotspot,
        pad,
        kpi_y,
        inner_w,
        kpi_h,
        &style,
    );

    let body_y = kpi_y + kpi_h + gap;
    let footer_y = (viewport.height - pad - footer_h).max(body_y + 120.0);
    let body_h = (footer_y - body_y - gap).max(120.0);
    let left_w = ((inner_w - gap) * 0.68).max(180.0);
    let right_w = (inner_w - left_w - gap).max(140.0);

    let map_rect = clamped_rect(pad, body_y, left_w, body_h);
    let side_rect = clamped_rect(pad + left_w + gap, body_y, right_w, body_h);

    let cells_rendered = push_source_map_panel(&mut cmds, state, &ranked, map_rect, &style);
    push_hotspots_sidebar(&mut cmds, state, &ranked, side_rect, &style);
    push_footer(
        &mut cmds,
        state,
        cells_rendered,
        pad,
        footer_y,
        inner_w,
        footer_h,
        &style,
    );

    let total_commands = cmds.len();
    let stats = AeroMapRenderStats {
        total_commands,
        cells_rendered,
        within_budget: total_commands <= AERO_ACOUSTIC_MAP_MAX_DRAW_COMMANDS,
    };
    (cmds, stats)
}
