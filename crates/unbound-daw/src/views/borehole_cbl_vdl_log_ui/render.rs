use crate::views::studio_theme::{DawThemeId, StudioThemeTokens};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use super::copy::{
    COPY_EMPTY_CURVE, COPY_EMPTY_STC, COPY_FOOTER_BUDGET_OK, COPY_FOOTER_STATIONS, COPY_FOOTER_VDL,
    COPY_FOOTER_WELL, COPY_LEGEND_BOND_IDX, COPY_LEGEND_CBL_AMP, COPY_LEGEND_DT_P,
    COPY_LEGEND_DT_S, COPY_LEGEND_STRONG, COPY_LEGEND_THRESHOLD, COPY_LEGEND_WEAK, COPY_THEME_DARK,
    COPY_THEME_HC, COPY_THEME_LIGHT, COPY_THEME_WARM, COPY_TRACK_CBL_TITLE, COPY_TRACK_STC_TITLE,
    COPY_TRACK_VDL_TITLE, COPY_UNIT_DB, COPY_UNIT_METER, COPY_UNIT_MV, COPY_UNIT_SLOWNESS,
    SLOWNESS_TICKS_ZH, TIME_WINDOW_TICKS_ZH, copy_value,
};
use super::state::{
    BOREHOLE_LOG_MAX_DRAW_COMMANDS, BoreholeCblVdlLogViewState, BoreholeLogRenderStats,
    BoreholeLogTab, BoreholeLogViewport, MAX_DEPTH_SAMPLES, MAX_STC_BINS, MAX_VDL_COLS,
    MAX_VDL_ROWS, sanitize_finite, sanitize_unit,
};

struct BoreholeThemeStyle {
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
    status_ok: Draw2dColor,
    status_ok_soft: Draw2dColor,
    status_warn: Draw2dColor,
    status_warn_soft: Draw2dColor,
    status_error: Draw2dColor,
    status_error_soft: Draw2dColor,
    secondary_soft: Draw2dColor,
    none: Draw2dColor,
}

fn resolve_theme_style(theme: DawThemeId) -> BoreholeThemeStyle {
    let tokens = StudioThemeTokens::for_theme(theme);
    let is_hc = tokens.id.is_high_contrast();
    let (stroke_base, stroke_strong, cell_opacity_floor, theme_label) = match tokens.id {
        DawThemeId::Dark => (1.0, 1.8, 0.22, COPY_THEME_DARK),
        DawThemeId::Light => (1.0, 1.8, 0.28, COPY_THEME_LIGHT),
        DawThemeId::WarmAnalog => (1.1, 1.9, 0.25, COPY_THEME_WARM),
        DawThemeId::HighContrast => (1.75, 2.6, 0.42, COPY_THEME_HC),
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
    BoreholeThemeStyle {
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
        status_ok: Draw2dColor::Token(Token::SUCCESS),
        status_ok_soft: Draw2dColor::Token(Token::SUCCESS_SOFT),
        status_warn: Draw2dColor::Token(Token::WARNING),
        status_warn_soft: Draw2dColor::Token(Token::WARNING_SOFT),
        status_error: Draw2dColor::Token(Token::ERROR),
        status_error_soft: Draw2dColor::Token(Token::ERROR_SOFT),
        secondary_soft: Draw2dColor::Token(Token::SECONDARY_SOFT),
        none: Draw2dColor::Token(Token::NONE),
    }
}

fn clamped_rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::new(x, y, w.max(0.0), h.max(0.0))
}

fn vdl_cell_color(value: f32, style: &BoreholeThemeStyle) -> (Draw2dColor, f32) {
    let norm = sanitize_unit(value);
    let opacity =
        (style.cell_opacity_floor + norm * (1.0 - style.cell_opacity_floor)).clamp(0.0, 1.0);
    let color = if norm < 0.20 {
        style.secondary_soft
    } else if norm < 0.42 {
        style.accent_soft
    } else if norm < 0.65 {
        style.accent
    } else if norm < 0.84 {
        style.status_warn
    } else {
        style.status_error
    };
    (color, opacity)
}

fn stc_bar_color(value: f32, style: &BoreholeThemeStyle) -> Draw2dColor {
    let norm = sanitize_unit(value);
    if norm >= 0.78 {
        style.status_error
    } else if norm >= 0.56 {
        style.status_warn
    } else if norm >= 0.34 {
        style.accent
    } else {
        style.accent_soft
    }
}

#[allow(clippy::too_many_arguments)]
fn push_pill(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    text: String,
    fill: Draw2dColor,
    stroke: Draw2dColor,
    text_color: Draw2dColor,
    font_size: f32,
    weight: u16,
    stroke_width: f32,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [6.0; 4],
        fill,
        stroke,
        stroke_width,
        opacity: 1.0,
    });
    cmds.push(
        Draw2dCommand::text(
            clamped_rect(
                rect.origin.x + 8.0,
                rect.origin.y + 2.0,
                (rect.size.x - 16.0).max(0.0),
                (rect.size.y - 4.0).max(0.0),
            ),
            text,
            font_size,
            text_color,
        )
        .with_weight(weight),
    );
}

fn push_kpi_card(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    label: &str,
    value_text: String,
    accent_color: Draw2dColor,
    style: &BoreholeThemeStyle,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [6.0; 4],
        fill: style.card_bg,
        stroke: style.border_subtle,
        stroke_width: style.stroke_base,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::RoundedRect {
        rect: clamped_rect(
            rect.origin.x + 2.0,
            rect.origin.y + 10.0,
            4.0,
            (rect.size.y - 20.0).max(0.0),
        ),
        radii: [2.0; 4],
        fill: accent_color,
        stroke: style.none,
        stroke_width: 0.0,
        opacity: 1.0,
    });
    cmds.push(
        Draw2dCommand::text(
            clamped_rect(
                rect.origin.x + 14.0,
                rect.origin.y + 8.0,
                (rect.size.x - 20.0).max(0.0),
                18.0,
            ),
            String::from(label),
            11.5,
            style.text_secondary,
        )
        .with_weight(500),
    );
    cmds.push(
        Draw2dCommand::text(
            clamped_rect(
                rect.origin.x + 14.0,
                rect.origin.y + 28.0,
                (rect.size.x - 20.0).max(0.0),
                26.0,
            ),
            value_text,
            17.5,
            style.text_primary,
        )
        .with_weight(700),
    );
}

fn push_header(
    cmds: &mut Vec<Draw2dCommand>,
    w: f32,
    state: &BoreholeCblVdlLogViewState,
    style: &BoreholeThemeStyle,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect: clamped_rect(16.0, 12.0, (w - 32.0).max(0.0), 56.0),
        radii: [8.0; 4],
        fill: style.panel_bg,
        stroke: style.border_subtle,
        stroke_width: style.stroke_base,
        opacity: 1.0,
    });
    cmds.push(
        Draw2dCommand::text(
            clamped_rect(32.0, 20.0, 380.0, 26.0),
            String::from(copy_value("panel_title")),
            18.0,
            style.text_primary,
        )
        .with_weight(700),
    );
    let subtitle = if state.well_name_zh.trim().is_empty() {
        String::from(COPY_FOOTER_WELL)
    } else {
        format!("{COPY_FOOTER_WELL}：{}", state.well_name_zh)
    };
    cmds.push(
        Draw2dCommand::text(
            clamped_rect(32.0, 44.0, 400.0, 18.0),
            subtitle,
            11.5,
            style.text_secondary,
        )
        .with_weight(400),
    );

    let tab1_active = state.active_tab == BoreholeLogTab::CblVdlImaging;
    let tab2_active = state.active_tab == BoreholeLogTab::StcSlownessMap;
    push_pill(
        cmds,
        clamped_rect((w - 570.0).max(420.0), 23.0, 152.0, 34.0),
        String::from(copy_value("tab_cbl_vdl")),
        if tab1_active {
            style.accent_soft
        } else {
            style.sunken_bg
        },
        if tab1_active {
            style.accent
        } else {
            style.border_subtle
        },
        if tab1_active {
            style.text_primary
        } else {
            style.text_secondary
        },
        12.0,
        if tab1_active { 700 } else { 500 },
        style.stroke_base,
    );
    push_pill(
        cmds,
        clamped_rect((w - 408.0).max(582.0), 23.0, 152.0, 34.0),
        String::from(copy_value("tab_stc_slowness")),
        if tab2_active {
            style.accent_soft
        } else {
            style.sunken_bg
        },
        if tab2_active {
            style.accent
        } else {
            style.border_subtle
        },
        if tab2_active {
            style.text_primary
        } else {
            style.text_secondary
        },
        12.0,
        if tab2_active { 700 } else { 500 },
        style.stroke_base,
    );

    let (badge_text, badge_fill, badge_stroke, badge_fg) = if state.mud_frame_locked {
        (
            copy_value("badge_mwd_locked"),
            style.status_ok_soft,
            style.status_ok,
            style.status_ok,
        )
    } else {
        (
            copy_value("badge_mwd_searching"),
            style.status_warn_soft,
            style.status_warn,
            style.status_warn,
        )
    };
    push_pill(
        cmds,
        clamped_rect((w - 246.0).max(744.0), 23.0, 154.0, 34.0),
        String::from(badge_text),
        badge_fill,
        badge_stroke,
        badge_fg,
        11.5,
        600,
        style.stroke_base,
    );
    push_pill(
        cmds,
        clamped_rect((w - 82.0).max(908.0), 23.0, 56.0, 34.0),
        String::from(style.theme_label),
        style.card_bg,
        style.border_strong,
        style.text_secondary,
        11.0,
        600,
        style.stroke_base,
    );
}

fn push_kpi_strip(
    cmds: &mut Vec<Draw2dCommand>,
    w: f32,
    state: &BoreholeCblVdlLogViewState,
    style: &BoreholeThemeStyle,
) {
    let strip_w = (w - 32.0).max(0.0);
    let gap = 10.0;
    let card_w = ((strip_w - gap * 5.0) / 6.0).max(90.0);
    let bond = sanitize_unit(state.current_bond_index);
    let bond_color = if bond >= 0.8 {
        style.status_ok
    } else if bond >= 0.5 {
        style.status_warn
    } else {
        style.status_error
    };
    let snr = sanitize_finite(state.mud_pulse_snr_db, 0.0);
    let snr_color = if snr >= 12.0 {
        style.status_ok
    } else if snr >= 6.0 {
        style.status_warn
    } else {
        style.status_error
    };

    let items = [
        (
            copy_value("metric_depth"),
            format!(
                "{:.1} {COPY_UNIT_METER}",
                sanitize_finite(state.current_depth_m, 0.0)
            ),
            style.accent,
        ),
        (
            copy_value("metric_dt_p"),
            format!(
                "{:.1} {COPY_UNIT_SLOWNESS}",
                sanitize_finite(state.dt_compressional_us_m, 0.0)
            ),
            style.accent,
        ),
        (
            copy_value("metric_dt_s"),
            format!(
                "{:.1} {COPY_UNIT_SLOWNESS}",
                sanitize_finite(state.dt_shear_us_m, 0.0)
            ),
            style.status_warn,
        ),
        (
            copy_value("metric_bond_index"),
            format!("{:.2}", bond),
            bond_color,
        ),
        (
            copy_value("metric_cbl_amp"),
            format!(
                "{:.1} {COPY_UNIT_MV}",
                sanitize_finite(state.current_cbl_mv, 0.0)
            ),
            style.status_warn,
        ),
        (
            copy_value("metric_mud_snr"),
            format!("{:.1} {COPY_UNIT_DB}", snr),
            snr_color,
        ),
    ];

    for (idx, (label, value, color)) in items.into_iter().enumerate() {
        let x = 16.0 + idx as f32 * (card_w + gap);
        push_kpi_card(
            cmds,
            clamped_rect(x, 78.0, card_w, 60.0),
            label,
            value,
            color,
            style,
        );
    }
}

fn push_depth_curve_track(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    state: &BoreholeCblVdlLogViewState,
    style: &BoreholeThemeStyle,
) -> usize {
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [8.0; 4],
        fill: style.card_bg,
        stroke: style.border_subtle,
        stroke_width: style.stroke_base,
        opacity: 1.0,
    });
    cmds.push(
        Draw2dCommand::text(
            clamped_rect(
                rect.origin.x + 12.0,
                rect.origin.y + 10.0,
                (rect.size.x - 24.0).max(0.0),
                20.0,
            ),
            String::from(COPY_TRACK_CBL_TITLE),
            13.0,
            style.text_primary,
        )
        .with_weight(700),
    );

    let legend_y = rect.origin.y + 34.0;
    let legend_items = [
        (COPY_LEGEND_CBL_AMP, style.status_warn),
        (COPY_LEGEND_BOND_IDX, style.status_ok),
        (COPY_LEGEND_THRESHOLD, style.status_error),
    ];
    let mut lx = rect.origin.x + 12.0;
    for (label, color) in legend_items {
        cmds.push(Draw2dCommand::Rect {
            rect: clamped_rect(lx, legend_y + 3.0, 10.0, 10.0),
            fill: color,
            stroke: style.none,
            stroke_width: 0.0,
            opacity: 1.0,
        });
        cmds.push(
            Draw2dCommand::text(
                clamped_rect(lx + 14.0, legend_y, 70.0, 16.0),
                String::from(label),
                10.5,
                style.text_secondary,
            )
            .with_weight(500),
        );
        lx += 82.0;
    }

    let left_margin = 54.0;
    let plot_rect = clamped_rect(
        rect.origin.x + left_margin,
        rect.origin.y + 58.0,
        (rect.size.x - left_margin - 12.0).max(0.0),
        (rect.size.y - 84.0).max(0.0),
    );
    cmds.push(Draw2dCommand::Rect {
        rect: plot_rect,
        fill: style.sunken_bg,
        stroke: style.border_subtle,
        stroke_width: style.stroke_base,
        opacity: 1.0,
    });

    let sample_count = state.depth_samples.len().min(MAX_DEPTH_SAMPLES);
    if sample_count == 0 {
        cmds.push(
            Draw2dCommand::text(
                clamped_rect(
                    plot_rect.origin.x + 16.0,
                    plot_rect.origin.y + plot_rect.size.y * 0.45,
                    (plot_rect.size.x - 32.0).max(0.0),
                    24.0,
                ),
                String::from(COPY_EMPTY_CURVE),
                12.5,
                style.text_secondary,
            )
            .with_weight(600),
        );
        return 0;
    }

    let mut min_depth = sanitize_finite(state.depth_samples[0].depth_m, 0.0);
    let mut max_depth = min_depth;
    for s in state.depth_samples.iter().take(sample_count) {
        let d = sanitize_finite(s.depth_m, min_depth);
        if d < min_depth {
            min_depth = d;
        }
        if d > max_depth {
            max_depth = d;
        }
    }
    let depth_span = (max_depth - min_depth).max(1.0);

    for step in 0..5 {
        let frac = step as f32 / 4.0;
        let gy = plot_rect.origin.y + frac * plot_rect.size.y;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(plot_rect.origin.x, gy),
            end: Vec2::new(plot_rect.origin.x + plot_rect.size.x, gy),
            color: style.divider,
            width: 0.8,
            opacity: 0.65,
        });
        let tick_depth = min_depth + frac * depth_span;
        cmds.push(
            Draw2dCommand::text(
                clamped_rect(
                    rect.origin.x + 4.0,
                    (gy - 7.0).max(plot_rect.origin.y - 4.0),
                    left_margin - 8.0,
                    16.0,
                ),
                format!("{:.0}", tick_depth),
                10.0,
                style.text_secondary,
            )
            .with_weight(400),
        );
    }

    let thresh_x = plot_rect.origin.x + 0.8 * plot_rect.size.x;
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(thresh_x, plot_rect.origin.y),
        end: Vec2::new(thresh_x, plot_rect.origin.y + plot_rect.size.y),
        color: style.status_error,
        width: 1.2,
        opacity: 0.85,
    });

    let mut cbl_pts = Vec::with_capacity(sample_count);
    let mut bi_pts = Vec::with_capacity(sample_count);
    for (idx, sample) in state.depth_samples.iter().take(sample_count).enumerate() {
        let y_norm = if sample_count > 1 {
            (sanitize_finite(sample.depth_m, min_depth) - min_depth) / depth_span
        } else {
            idx as f32
        };
        let py = plot_rect.origin.y + y_norm.clamp(0.0, 1.0) * plot_rect.size.y;
        let cbl_x =
            plot_rect.origin.x + sanitize_unit(sample.cbl_amplitude_norm) * plot_rect.size.x;
        let bi_x = plot_rect.origin.x + sanitize_unit(sample.bond_index) * plot_rect.size.x;
        cbl_pts.push(Vec2::new(cbl_x, py));
        bi_pts.push(Vec2::new(bi_x, py));
    }

    cmds.push(Draw2dCommand::Polyline {
        points: cbl_pts,
        color: style.status_warn,
        width: style.stroke_strong,
        closed: false,
        opacity: 0.95,
    });
    cmds.push(Draw2dCommand::Polyline {
        points: bi_pts,
        color: style.status_ok,
        width: style.stroke_strong,
        closed: false,
        opacity: 0.95,
    });

    let cursor_norm = ((sanitize_finite(state.current_depth_m, min_depth) - min_depth)
        / depth_span)
        .clamp(0.0, 1.0);
    let cursor_y = plot_rect.origin.y + cursor_norm * plot_rect.size.y;
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(plot_rect.origin.x, cursor_y),
        end: Vec2::new(plot_rect.origin.x + plot_rect.size.x, cursor_y),
        color: style.accent,
        width: 1.4,
        opacity: 0.9,
    });

    cmds.push(
        Draw2dCommand::text(
            clamped_rect(
                plot_rect.origin.x,
                plot_rect.origin.y + plot_rect.size.y + 6.0,
                60.0,
                16.0,
            ),
            String::from("0.0"),
            10.0,
            style.text_secondary,
        )
        .with_weight(400),
    );
    cmds.push(
        Draw2dCommand::text(
            clamped_rect(
                plot_rect.origin.x + plot_rect.size.x - 32.0,
                plot_rect.origin.y + plot_rect.size.y + 6.0,
                32.0,
                16.0,
            ),
            String::from("1.0"),
            10.0,
            style.text_secondary,
        )
        .with_weight(400),
    );

    sample_count
}

fn push_vdl_imaging_track(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    state: &BoreholeCblVdlLogViewState,
    style: &BoreholeThemeStyle,
) -> usize {
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [8.0; 4],
        fill: style.card_bg,
        stroke: style.border_subtle,
        stroke_width: style.stroke_base,
        opacity: 1.0,
    });
    let track_title = match state.active_tab {
        BoreholeLogTab::CblVdlImaging => COPY_TRACK_VDL_TITLE,
        BoreholeLogTab::StcSlownessMap => copy_value("tab_stc_slowness"),
    };
    cmds.push(
        Draw2dCommand::text(
            clamped_rect(rect.origin.x + 12.0, rect.origin.y + 10.0, 260.0, 20.0),
            String::from(track_title),
            13.0,
            style.text_primary,
        )
        .with_weight(700),
    );

    let legend_items = [
        (COPY_LEGEND_WEAK, style.secondary_soft),
        (copy_value("label_casing_wave"), style.accent),
        (copy_value("label_formation_wave"), style.status_error),
    ];
    let mut lx = (rect.origin.x + rect.size.x - 270.0).max(rect.origin.x + 180.0);
    for (label, color) in legend_items {
        cmds.push(Draw2dCommand::Rect {
            rect: clamped_rect(lx, rect.origin.y + 14.0, 10.0, 10.0),
            fill: color,
            stroke: style.border_strong,
            stroke_width: 0.6,
            opacity: 1.0,
        });
        cmds.push(
            Draw2dCommand::text(
                clamped_rect(lx + 14.0, rect.origin.y + 11.0, 76.0, 16.0),
                String::from(label),
                10.5,
                style.text_secondary,
            )
            .with_weight(500),
        );
        lx += 90.0;
    }

    let plot_rect = clamped_rect(
        rect.origin.x + 12.0,
        rect.origin.y + 58.0,
        (rect.size.x - 24.0).max(0.0),
        (rect.size.y - 84.0).max(0.0),
    );
    cmds.push(Draw2dCommand::Rect {
        rect: plot_rect,
        fill: style.sunken_bg,
        stroke: style.border_subtle,
        stroke_width: style.stroke_base,
        opacity: 1.0,
    });

    let rows = state.vdl_rows.min(MAX_VDL_ROWS);
    let cols = state.vdl_cols.min(MAX_VDL_COLS);
    if rows == 0 || cols == 0 || state.vdl_normalized_cells.is_empty() {
        cmds.push(
            Draw2dCommand::text(
                clamped_rect(
                    plot_rect.origin.x + 24.0,
                    plot_rect.origin.y + plot_rect.size.y * 0.44,
                    (plot_rect.size.x - 48.0).max(0.0),
                    28.0,
                ),
                String::from(copy_value("empty_well_log")),
                14.5,
                style.text_secondary,
            )
            .with_weight(600),
        );
        return 0;
    }

    cmds.push(
        Draw2dCommand::text(
            clamped_rect(rect.origin.x + 14.0, rect.origin.y + 34.0, 120.0, 16.0),
            String::from(copy_value("label_casing_wave")),
            10.5,
            style.accent,
        )
        .with_weight(600),
    );
    cmds.push(
        Draw2dCommand::text(
            clamped_rect(
                rect.origin.x + rect.size.x * 0.56,
                rect.origin.y + 34.0,
                140.0,
                16.0,
            ),
            String::from(copy_value("label_formation_wave")),
            10.5,
            style.status_warn,
        )
        .with_weight(600),
    );

    let cell_w = plot_rect.size.x / cols as f32;
    let cell_h = plot_rect.size.y / rows as f32;
    let mut rendered = 0usize;
    for r in 0..rows {
        for c in 0..cols {
            let idx = r * state.vdl_cols + c;
            let raw_val = state.vdl_normalized_cells.get(idx).copied().unwrap_or(0.0);
            let (fill, opacity) = vdl_cell_color(raw_val, style);
            cmds.push(Draw2dCommand::Rect {
                rect: clamped_rect(
                    plot_rect.origin.x + c as f32 * cell_w + 0.5,
                    plot_rect.origin.y + r as f32 * cell_h + 0.5,
                    (cell_w - 1.0).max(0.5),
                    (cell_h - 1.0).max(0.5),
                ),
                fill,
                stroke: style.none,
                stroke_width: 0.0,
                opacity,
            });
            rendered += 1;
        }
    }

    let casing_x = plot_rect.origin.x + plot_rect.size.x * 0.24;
    let formation_x = plot_rect.origin.x + plot_rect.size.x * 0.62;
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(casing_x, plot_rect.origin.y),
        end: Vec2::new(casing_x, plot_rect.origin.y + plot_rect.size.y),
        color: style.border_strong,
        width: 1.0,
        opacity: 0.7,
    });
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(formation_x, plot_rect.origin.y),
        end: Vec2::new(formation_x, plot_rect.origin.y + plot_rect.size.y),
        color: style.status_warn,
        width: 1.0,
        opacity: 0.75,
    });

    for (idx, tick) in TIME_WINDOW_TICKS_ZH.iter().enumerate() {
        let frac = (idx + 1) as f32 / (TIME_WINDOW_TICKS_ZH.len() as f32);
        let tx = plot_rect.origin.x + frac * (plot_rect.size.x - 36.0).max(0.0);
        cmds.push(
            Draw2dCommand::text(
                clamped_rect(tx, plot_rect.origin.y + plot_rect.size.y + 6.0, 36.0, 16.0),
                String::from(*tick),
                10.0,
                style.text_secondary,
            )
            .with_weight(400),
        );
    }

    cmds.push(
        Draw2dCommand::text(
            clamped_rect(
                plot_rect.origin.x,
                plot_rect.origin.y + plot_rect.size.y + 6.0,
                60.0,
                16.0,
            ),
            String::from(COPY_LEGEND_STRONG),
            10.0,
            style.text_secondary,
        )
        .with_weight(400),
    );

    rendered
}

fn push_stc_coherence_track(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    state: &BoreholeCblVdlLogViewState,
    style: &BoreholeThemeStyle,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [8.0; 4],
        fill: style.card_bg,
        stroke: style.border_subtle,
        stroke_width: style.stroke_base,
        opacity: 1.0,
    });
    cmds.push(
        Draw2dCommand::text(
            clamped_rect(
                rect.origin.x + 12.0,
                rect.origin.y + 10.0,
                (rect.size.x - 24.0).max(0.0),
                20.0,
            ),
            String::from(COPY_TRACK_STC_TITLE),
            13.0,
            style.text_primary,
        )
        .with_weight(700),
    );

    let legend_y = rect.origin.y + 34.0;
    let legend_items = [
        (COPY_LEGEND_DT_P, style.accent),
        (COPY_LEGEND_DT_S, style.status_error),
    ];
    let mut lx = rect.origin.x + 12.0;
    for (label, color) in legend_items {
        cmds.push(Draw2dCommand::Rect {
            rect: clamped_rect(lx, legend_y + 3.0, 10.0, 10.0),
            fill: color,
            stroke: style.none,
            stroke_width: 0.0,
            opacity: 1.0,
        });
        cmds.push(
            Draw2dCommand::text(
                clamped_rect(lx + 14.0, legend_y, 76.0, 16.0),
                String::from(label),
                10.5,
                style.text_secondary,
            )
            .with_weight(500),
        );
        lx += 92.0;
    }

    let plot_rect = clamped_rect(
        rect.origin.x + 14.0,
        rect.origin.y + 58.0,
        (rect.size.x - 28.0).max(0.0),
        (rect.size.y - 84.0).max(0.0),
    );
    cmds.push(Draw2dCommand::Rect {
        rect: plot_rect,
        fill: style.sunken_bg,
        stroke: style.border_subtle,
        stroke_width: style.stroke_base,
        opacity: 1.0,
    });

    let bin_count = state.stc_semblance_norm.len().min(MAX_STC_BINS);
    if bin_count == 0 {
        cmds.push(
            Draw2dCommand::text(
                clamped_rect(
                    plot_rect.origin.x + 16.0,
                    plot_rect.origin.y + plot_rect.size.y * 0.45,
                    (plot_rect.size.x - 32.0).max(0.0),
                    24.0,
                ),
                String::from(COPY_EMPTY_STC),
                12.5,
                style.text_secondary,
            )
            .with_weight(600),
        );
        return;
    }

    for step in 1..4 {
        let gy = plot_rect.origin.y + (step as f32 / 4.0) * plot_rect.size.y;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(plot_rect.origin.x, gy),
            end: Vec2::new(plot_rect.origin.x + plot_rect.size.x, gy),
            color: style.divider,
            width: 0.75,
            opacity: 0.55,
        });
    }

    let bar_w = plot_rect.size.x / bin_count as f32;
    let mut env_pts = Vec::with_capacity(bin_count);
    for (idx, val) in state.stc_semblance_norm.iter().take(bin_count).enumerate() {
        let norm = sanitize_unit(*val);
        let bh = norm * (plot_rect.size.y - 12.0).max(0.0);
        let bx = plot_rect.origin.x + idx as f32 * bar_w;
        let by = plot_rect.origin.y + plot_rect.size.y - bh;
        cmds.push(Draw2dCommand::Rect {
            rect: clamped_rect(bx + 0.5, by, (bar_w - 1.5).max(1.0), bh),
            fill: stc_bar_color(norm, style),
            stroke: style.none,
            stroke_width: 0.0,
            opacity: 0.85,
        });
        env_pts.push(Vec2::new(bx + bar_w * 0.5, by));
    }

    cmds.push(Draw2dCommand::Polyline {
        points: env_pts,
        color: style.text_primary,
        width: 1.4,
        closed: false,
        opacity: 0.9,
    });

    let dt_p_norm =
        ((sanitize_finite(state.dt_compressional_us_m, 250.0) - 150.0) / 390.0).clamp(0.0, 1.0);
    let dt_s_norm = ((sanitize_finite(state.dt_shear_us_m, 433.0) - 150.0) / 390.0).clamp(0.0, 1.0);
    let px = plot_rect.origin.x + dt_p_norm * plot_rect.size.x;
    let sx = plot_rect.origin.x + dt_s_norm * plot_rect.size.x;

    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(px, plot_rect.origin.y),
        end: Vec2::new(px, plot_rect.origin.y + plot_rect.size.y),
        color: style.accent,
        width: 1.6,
        opacity: 0.95,
    });
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(sx, plot_rect.origin.y),
        end: Vec2::new(sx, plot_rect.origin.y + plot_rect.size.y),
        color: style.status_error,
        width: 1.6,
        opacity: 0.95,
    });

    for (idx, tick) in SLOWNESS_TICKS_ZH.iter().enumerate() {
        let frac = idx as f32 / (SLOWNESS_TICKS_ZH.len().saturating_sub(1).max(1) as f32);
        let tx = plot_rect.origin.x + frac * (plot_rect.size.x - 28.0).max(0.0);
        cmds.push(
            Draw2dCommand::text(
                clamped_rect(tx, plot_rect.origin.y + plot_rect.size.y + 6.0, 32.0, 16.0),
                String::from(*tick),
                10.0,
                style.text_secondary,
            )
            .with_weight(400),
        );
    }
}

fn push_footer(
    cmds: &mut Vec<Draw2dCommand>,
    w: f32,
    h: f32,
    cells_rendered: usize,
    depth_points_rendered: usize,
    style: &BoreholeThemeStyle,
) {
    let fy = (h - 40.0).max(0.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: clamped_rect(16.0, fy, (w - 32.0).max(0.0), 28.0),
        radii: [6.0; 4],
        fill: style.panel_bg,
        stroke: style.border_subtle,
        stroke_width: style.stroke_base,
        opacity: 1.0,
    });
    let summary = format!(
        "{COPY_FOOTER_VDL}：{cells_rendered}    {COPY_FOOTER_STATIONS}：{depth_points_rendered}"
    );
    cmds.push(
        Draw2dCommand::text(
            clamped_rect(28.0, fy + 6.0, 420.0, 16.0),
            summary,
            11.0,
            style.text_secondary,
        )
        .with_weight(500),
    );
    cmds.push(
        Draw2dCommand::text(
            clamped_rect((w - 150.0).max(460.0), fy + 6.0, 124.0, 16.0),
            String::from(COPY_FOOTER_BUDGET_OK),
            11.0,
            style.status_ok,
        )
        .with_weight(600),
    );
}

pub fn render_borehole_cbl_vdl_log_view(
    state: &BoreholeCblVdlLogViewState,
    viewport: BoreholeLogViewport,
    theme: DawThemeId,
) -> (Vec<Draw2dCommand>, BoreholeLogRenderStats) {
    let style = resolve_theme_style(theme);
    let w = sanitize_finite(viewport.width, 1280.0).max(320.0);
    let h = sanitize_finite(viewport.height, 760.0).max(240.0);

    let mut commands = Vec::with_capacity(BOREHOLE_LOG_MAX_DRAW_COMMANDS);
    commands.push(Draw2dCommand::Rect {
        rect: clamped_rect(0.0, 0.0, w, h),
        fill: style.canvas_bg,
        stroke: style.none,
        stroke_width: 0.0,
        opacity: 1.0,
    });

    push_header(&mut commands, w, state, &style);
    push_kpi_strip(&mut commands, w, state, &style);

    let body_y = 150.0;
    let body_h = (h - body_y - 50.0).max(160.0);
    let gap = 12.0;
    let total_w = (w - 32.0 - gap * 2.0).max(300.0);
    let cbl_w = (total_w * 0.27).max(180.0);
    let vdl_w = (total_w * 0.43).max(240.0);
    let stc_w = (total_w - cbl_w - vdl_w).max(180.0);

    let cbl_rect = clamped_rect(16.0, body_y, cbl_w, body_h);
    let vdl_rect = clamped_rect(16.0 + cbl_w + gap, body_y, vdl_w, body_h);
    let stc_rect = clamped_rect(16.0 + cbl_w + gap + vdl_w + gap, body_y, stc_w, body_h);

    let depth_points_rendered = push_depth_curve_track(&mut commands, cbl_rect, state, &style);
    let cells_rendered = push_vdl_imaging_track(&mut commands, vdl_rect, state, &style);
    push_stc_coherence_track(&mut commands, stc_rect, state, &style);
    push_footer(
        &mut commands,
        w,
        h,
        cells_rendered,
        depth_points_rendered,
        &style,
    );

    if commands.len() > BOREHOLE_LOG_MAX_DRAW_COMMANDS {
        commands.truncate(BOREHOLE_LOG_MAX_DRAW_COMMANDS);
    }

    let stats = BoreholeLogRenderStats {
        total_commands: commands.len(),
        cells_rendered,
        depth_points_rendered,
        within_budget: commands.len() <= BOREHOLE_LOG_MAX_DRAW_COMMANDS,
    };
    (commands, stats)
}
