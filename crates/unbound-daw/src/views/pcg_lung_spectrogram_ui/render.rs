use crate::views::studio_theme::{DawThemeId, StudioThemeTokens};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use super::copy::{
    COPY_AXIS_ENVELOPE, COPY_AXIS_FREQ, COPY_AXIS_TIME, COPY_EMPTY_ENVELOPE, COPY_FOOTER_BUDGET_OK,
    COPY_FOOTER_CELLS, COPY_FOOTER_MARKERS, COPY_FOOTER_SITE, COPY_LEGEND_CRACKLE,
    COPY_LEGEND_HIGH, COPY_LEGEND_LOW, COPY_LEGEND_MID, COPY_LEGEND_WHEEZE,
    COPY_METRIC_CRACKLE_COUNT, COPY_THEME_DARK, COPY_THEME_HC, COPY_THEME_LIGHT, COPY_THEME_WARM,
    COPY_UNIT_BPM, COPY_UNIT_COUNT, COPY_UNIT_PERCENT, FREQ_TICKS_ZH, TIME_TICKS_ZH, copy_value,
};
use super::state::{
    MAX_ENVELOPE_SAMPLES, MAX_FREQ_ROWS, MAX_HEART_MARKERS, MAX_TIME_COLS,
    PCG_LUNG_MAX_DRAW_COMMANDS, PcgLungRenderStats, PcgLungSpectrogramViewState, PcgLungViewport,
    sanitize_finite, sanitize_unit,
};

struct CardiopulmThemeStyle {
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

fn resolve_theme_style(theme: DawThemeId) -> CardiopulmThemeStyle {
    let tokens = StudioThemeTokens::for_theme(theme);
    let is_hc = tokens.id.is_high_contrast();
    let (stroke_base, stroke_strong, cell_opacity_floor, theme_label) = match tokens.id {
        DawThemeId::Dark => (1.0, 1.8, 0.24, COPY_THEME_DARK),
        DawThemeId::Light => (1.0, 1.8, 0.28, COPY_THEME_LIGHT),
        DawThemeId::WarmAnalog => (1.1, 1.9, 0.26, COPY_THEME_WARM),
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
    CardiopulmThemeStyle {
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

fn heat_cell_color(value: f32, style: &CardiopulmThemeStyle) -> (Draw2dColor, f32) {
    let norm = sanitize_unit(value);
    let opacity =
        (style.cell_opacity_floor + norm * (1.0 - style.cell_opacity_floor)).clamp(0.0, 1.0);
    let color = if norm < 0.22 {
        style.secondary_soft
    } else if norm < 0.45 {
        style.accent_soft
    } else if norm < 0.65 {
        style.accent
    } else if norm < 0.82 {
        style.status_warn
    } else {
        style.status_error
    };
    (color, opacity)
}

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
                rect.origin.y,
                (rect.size.x - 16.0).max(0.0),
                rect.size.y,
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
    style: &CardiopulmThemeStyle,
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
                rect.origin.x + 16.0,
                rect.origin.y + 8.0,
                (rect.size.x - 24.0).max(0.0),
                20.0,
            ),
            String::from(label),
            12.0,
            style.text_secondary,
        )
        .with_weight(500),
    );
    cmds.push(
        Draw2dCommand::text(
            clamped_rect(
                rect.origin.x + 16.0,
                rect.origin.y + 30.0,
                (rect.size.x - 24.0).max(0.0),
                28.0,
            ),
            value_text,
            20.0,
            style.text_primary,
        )
        .with_weight(700),
    );
}

fn push_header(
    cmds: &mut Vec<Draw2dCommand>,
    state: &PcgLungSpectrogramViewState,
    w: f32,
    style: &CardiopulmThemeStyle,
) {
    cmds.push(Draw2dCommand::Rect {
        rect: clamped_rect(0.0, 0.0, w, 56.0),
        fill: style.panel_bg,
        stroke: style.none,
        stroke_width: 0.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(0.0, 56.0),
        end: Vec2::new(w, 56.0),
        color: style.divider,
        width: style.stroke_base,
        opacity: 1.0,
    });
    cmds.push(
        Draw2dCommand::text(
            clamped_rect(20.0, 12.0, 360.0, 32.0),
            String::from(copy_value("panel_title")),
            18.0,
            style.text_primary,
        )
        .with_weight(700),
    );
    let (alert_text, alert_fill, alert_stroke, alert_text_color) = if state.wheeze_active {
        (
            copy_value("badge_wheeze_alert"),
            style.status_error_soft,
            style.status_error,
            style.status_error,
        )
    } else if state.crackle_count > 0 {
        (
            copy_value("badge_crackle_alert"),
            style.status_warn_soft,
            style.status_warn,
            style.status_warn,
        )
    } else {
        (
            copy_value("badge_nominal"),
            style.status_ok_soft,
            style.status_ok,
            style.status_ok,
        )
    };
    push_pill(
        cmds,
        clamped_rect((w - 500.0).max(380.0), 14.0, 156.0, 28.0),
        String::from(alert_text),
        alert_fill,
        alert_stroke,
        alert_text_color,
        12.0,
        600,
        style.stroke_base,
    );
    push_pill(
        cmds,
        clamped_rect((w - 332.0).max(544.0), 14.0, 136.0, 28.0),
        state.filter_mode_label_zh.clone(),
        style.accent_soft,
        style.accent,
        style.text_primary,
        12.0,
        500,
        style.stroke_base,
    );
    push_pill(
        cmds,
        clamped_rect((w - 184.0).max(688.0), 14.0, 88.0, 28.0),
        state.active_site_label_zh.chars().take(6).collect(),
        style.card_bg,
        style.border_subtle,
        style.text_secondary,
        12.0,
        500,
        style.stroke_base,
    );
    push_pill(
        cmds,
        clamped_rect((w - 86.0).max(782.0), 14.0, 66.0, 28.0),
        String::from(style.theme_label),
        style.card_bg,
        style.border_strong,
        style.text_primary,
        12.0,
        600,
        style.stroke_base,
    );
}

fn push_kpi_strip(
    cmds: &mut Vec<Draw2dCommand>,
    state: &PcgLungSpectrogramViewState,
    w: f32,
    style: &CardiopulmThemeStyle,
) {
    let gap = 12.0;
    let margin = 20.0;
    let card_w = ((w - margin * 2.0 - gap * 3.0) / 4.0).max(120.0);
    let y = 68.0;
    let h = 68.0;
    let bpm = sanitize_finite(state.heart_rate_bpm, 0.0).max(0.0);
    let murmur = sanitize_finite(state.murmur_energy_ratio, 0.0).max(0.0);
    let sqi = sanitize_unit(state.signal_quality_index) * 100.0;

    push_kpi_card(
        cmds,
        clamped_rect(margin, y, card_w, h),
        copy_value("metric_heart_rate"),
        format!("{bpm:.1} {COPY_UNIT_BPM}"),
        style.accent,
        style,
    );
    let murmur_color = if murmur >= 0.25 {
        style.status_error
    } else if murmur >= 0.12 {
        style.status_warn
    } else {
        style.status_ok
    };
    push_kpi_card(
        cmds,
        clamped_rect(margin + (card_w + gap), y, card_w, h),
        copy_value("metric_murmur_ratio"),
        format!("{murmur:.3}"),
        murmur_color,
        style,
    );
    let sqi_color = if sqi >= 80.0 {
        style.status_ok
    } else if sqi >= 60.0 {
        style.status_warn
    } else {
        style.status_error
    };
    push_kpi_card(
        cmds,
        clamped_rect(margin + (card_w + gap) * 2.0, y, card_w, h),
        copy_value("metric_signal_quality"),
        format!("{sqi:.1} {COPY_UNIT_PERCENT}"),
        sqi_color,
        style,
    );
    let crackle_color = if state.crackle_count > 0 {
        style.status_warn
    } else {
        style.status_ok
    };
    push_kpi_card(
        cmds,
        clamped_rect(margin + (card_w + gap) * 3.0, y, card_w, h),
        COPY_METRIC_CRACKLE_COUNT,
        format!("{} {COPY_UNIT_COUNT}", state.crackle_count),
        crackle_color,
        style,
    );
}

fn push_spectrogram_panel(
    cmds: &mut Vec<Draw2dCommand>,
    state: &PcgLungSpectrogramViewState,
    rect: Rect,
    style: &CardiopulmThemeStyle,
) -> usize {
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [8.0; 4],
        fill: style.card_bg,
        stroke: style.border_subtle,
        stroke_width: style.stroke_base,
        opacity: 1.0,
    });
    push_pill(
        cmds,
        clamped_rect(rect.origin.x + 14.0, rect.origin.y + 10.0, 132.0, 26.0),
        String::from(copy_value("tab_lung_spectrogram")),
        style.accent_soft,
        style.accent,
        style.text_primary,
        12.0,
        600,
        style.stroke_base,
    );
    push_pill(
        cmds,
        clamped_rect(rect.origin.x + 154.0, rect.origin.y + 10.0, 120.0, 26.0),
        String::from(copy_value("tab_pcg_envelope")),
        style.sunken_bg,
        style.border_subtle,
        style.text_secondary,
        12.0,
        500,
        style.stroke_base,
    );
    let legend_x = rect.origin.x + rect.size.x - 360.0;
    let legend_items = [
        (COPY_LEGEND_LOW, style.secondary_soft),
        (COPY_LEGEND_MID, style.accent),
        (COPY_LEGEND_HIGH, style.status_error),
        (COPY_LEGEND_WHEEZE, style.status_warn),
        (COPY_LEGEND_CRACKLE, style.status_ok),
    ];
    for (idx, (label, swatch)) in legend_items.iter().enumerate() {
        let lx = legend_x + idx as f32 * 70.0;
        cmds.push(Draw2dCommand::RoundedRect {
            rect: clamped_rect(lx, rect.origin.y + 18.0, 10.0, 10.0),
            radii: [2.0; 4],
            fill: *swatch,
            stroke: style.none,
            stroke_width: 0.0,
            opacity: 1.0,
        });
        cmds.push(
            Draw2dCommand::text(
                clamped_rect(lx + 14.0, rect.origin.y + 13.0, 56.0, 20.0),
                String::from(*label),
                11.0,
                style.text_secondary,
            )
            .with_weight(400),
        );
    }

    let plot_x = rect.origin.x + 92.0;
    let plot_y = rect.origin.y + 46.0;
    let plot_w = (rect.size.x - 112.0).max(80.0);
    let plot_h = (rect.size.y - 78.0).max(60.0);
    let plot_rect = clamped_rect(plot_x, plot_y, plot_w, plot_h);

    cmds.push(Draw2dCommand::Rect {
        rect: plot_rect,
        fill: style.sunken_bg,
        stroke: style.border_subtle,
        stroke_width: style.stroke_base,
        opacity: 1.0,
    });

    for (idx, tick) in FREQ_TICKS_ZH.iter().enumerate() {
        let frac = idx as f32 / (FREQ_TICKS_ZH.len() - 1) as f32;
        let ty = plot_y + frac * plot_h;
        cmds.push(
            Draw2dCommand::text(
                clamped_rect(rect.origin.x + 12.0, ty - 9.0, 74.0, 18.0),
                String::from(*tick),
                11.0,
                style.text_secondary,
            )
            .with_weight(400),
        );
    }

    for (idx, tick) in TIME_TICKS_ZH.iter().enumerate() {
        let frac = idx as f32 / (TIME_TICKS_ZH.len() - 1) as f32;
        let tx = plot_x + frac * (plot_w - 42.0);
        cmds.push(
            Draw2dCommand::text(
                clamped_rect(tx, plot_y + plot_h + 6.0, 48.0, 18.0),
                String::from(*tick),
                11.0,
                style.text_secondary,
            )
            .with_weight(400),
        );
    }
    cmds.push(
        Draw2dCommand::text(
            clamped_rect(
                plot_x + plot_w * 0.5 - 60.0,
                plot_y + plot_h + 10.0,
                120.0,
                18.0,
            ),
            String::from(COPY_AXIS_TIME),
            11.0,
            style.text_secondary,
        )
        .with_weight(500),
    );
    cmds.push(
        Draw2dCommand::text(
            clamped_rect(rect.origin.x + 12.0, plot_y + plot_h + 6.0, 80.0, 18.0),
            String::from(COPY_AXIS_FREQ),
            10.0,
            style.text_secondary,
        )
        .with_weight(500),
    );

    let cols = state.time_cols.min(MAX_TIME_COLS);
    let rows = state.freq_rows.min(MAX_FREQ_ROWS);
    if cols == 0 || rows == 0 || state.normalized_cells.is_empty() {
        cmds.push(
            Draw2dCommand::text(
                clamped_rect(
                    plot_x + 24.0,
                    plot_y + plot_h * 0.5 - 14.0,
                    plot_w - 48.0,
                    28.0,
                ),
                String::from(copy_value("empty_spectrogram")),
                14.0,
                style.text_secondary,
            )
            .with_weight(600),
        );
        return 0;
    }

    let cell_w = plot_w / cols as f32;
    let cell_h = plot_h / rows as f32;
    let mut rendered = 0usize;
    let cell_cap = (MAX_TIME_COLS * MAX_FREQ_ROWS).min(state.normalized_cells.len());
    for r in 0..rows {
        for c in 0..cols {
            let idx = r * state.time_cols + c;
            if idx >= state.normalized_cells.len() || rendered >= cell_cap {
                continue;
            }
            let (fill, opacity) = heat_cell_color(state.normalized_cells[idx], style);
            let draw_y = plot_y + (rows - 1 - r) as f32 * cell_h;
            cmds.push(Draw2dCommand::Rect {
                rect: clamped_rect(
                    plot_x + c as f32 * cell_w + 0.5,
                    draw_y + 0.5,
                    (cell_w - 1.0).max(1.0),
                    (cell_h - 1.0).max(1.0),
                ),
                fill,
                stroke: style.none,
                stroke_width: 0.0,
                opacity,
            });
            rendered += 1;
        }
    }

    if state.wheeze_active {
        let band_y = plot_y + plot_h * 0.34;
        let band_h = plot_h * 0.16;
        cmds.push(Draw2dCommand::Rect {
            rect: clamped_rect(plot_x, band_y, plot_w, band_h),
            fill: style.none,
            stroke: style.status_warn,
            stroke_width: style.stroke_strong,
            opacity: 0.9,
        });
    }

    rendered
}

fn push_pcg_envelope_panel(
    cmds: &mut Vec<Draw2dCommand>,
    state: &PcgLungSpectrogramViewState,
    rect: Rect,
    style: &CardiopulmThemeStyle,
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
            clamped_rect(rect.origin.x + 16.0, rect.origin.y + 10.0, 160.0, 22.0),
            String::from(copy_value("tab_pcg_envelope")),
            13.0,
            style.text_primary,
        )
        .with_weight(700),
    );
    cmds.push(
        Draw2dCommand::text(
            clamped_rect(rect.origin.x + 178.0, rect.origin.y + 12.0, 140.0, 18.0),
            String::from(COPY_AXIS_ENVELOPE),
            11.0,
            style.text_secondary,
        )
        .with_weight(400),
    );

    let s1_lx = rect.origin.x + rect.size.x - 196.0;
    let s2_lx = rect.origin.x + rect.size.x - 98.0;
    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(s1_lx, rect.origin.y + 21.0),
        radius: 5.0,
        fill: style.accent,
        stroke: style.none,
        stroke_width: 0.0,
        opacity: 1.0,
    });
    cmds.push(
        Draw2dCommand::text(
            clamped_rect(s1_lx + 10.0, rect.origin.y + 12.0, 74.0, 18.0),
            String::from(copy_value("label_s1_marker")),
            11.0,
            style.text_secondary,
        )
        .with_weight(500),
    );
    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(s2_lx, rect.origin.y + 21.0),
        radius: 5.0,
        fill: style.status_warn,
        stroke: style.none,
        stroke_width: 0.0,
        opacity: 1.0,
    });
    cmds.push(
        Draw2dCommand::text(
            clamped_rect(s2_lx + 10.0, rect.origin.y + 12.0, 74.0, 18.0),
            String::from(copy_value("label_s2_marker")),
            11.0,
            style.text_secondary,
        )
        .with_weight(500),
    );

    let plot_x = rect.origin.x + 92.0;
    let plot_y = rect.origin.y + 38.0;
    let plot_w = (rect.size.x - 112.0).max(80.0);
    let plot_h = (rect.size.y - 54.0).max(40.0);

    cmds.push(Draw2dCommand::Rect {
        rect: clamped_rect(plot_x, plot_y, plot_w, plot_h),
        fill: style.sunken_bg,
        stroke: style.border_subtle,
        stroke_width: style.stroke_base,
        opacity: 1.0,
    });

    for idx in 1..4 {
        let gy = plot_y + plot_h * (idx as f32 / 4.0);
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(plot_x, gy),
            end: Vec2::new(plot_x + plot_w, gy),
            color: style.divider,
            width: 0.8,
            opacity: 0.65,
        });
    }

    if state.cardiac_envelope_norm.is_empty() {
        cmds.push(
            Draw2dCommand::text(
                clamped_rect(
                    plot_x + 24.0,
                    plot_y + plot_h * 0.5 - 12.0,
                    plot_w - 48.0,
                    24.0,
                ),
                String::from(COPY_EMPTY_ENVELOPE),
                13.0,
                style.text_secondary,
            )
            .with_weight(500),
        );
    } else {
        let sample_count = state.cardiac_envelope_norm.len().min(MAX_ENVELOPE_SAMPLES);
        let mut points = Vec::with_capacity(sample_count);
        for idx in 0..sample_count {
            let x_frac = if sample_count > 1 {
                idx as f32 / (sample_count - 1) as f32
            } else {
                0.0
            };
            let amp = sanitize_unit(state.cardiac_envelope_norm[idx]);
            let px = plot_x + x_frac * plot_w;
            let py = plot_y + plot_h - amp * (plot_h - 12.0) - 6.0;
            points.push(Vec2::new(px, py));
        }
        cmds.push(Draw2dCommand::Polyline {
            points,
            color: style.accent,
            width: style.stroke_strong,
            closed: false,
            opacity: 1.0,
        });
    }

    let marker_count = state.heart_markers.len().min(MAX_HEART_MARKERS);
    for marker in state.heart_markers.iter().take(marker_count) {
        let mx = plot_x + sanitize_unit(marker.normalized_x) * plot_w;
        let amp = sanitize_unit(marker.amplitude_norm);
        let my = plot_y + plot_h - amp * (plot_h - 12.0) - 6.0;
        let m_color = if marker.is_first_heart_sound {
            style.accent
        } else {
            style.status_warn
        };
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(mx, plot_y),
            end: Vec2::new(mx, plot_y + plot_h),
            color: m_color,
            width: style.stroke_base,
            opacity: 0.72,
        });
        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(mx, my),
            radius: if marker.is_first_heart_sound {
                5.0
            } else {
                4.0
            },
            fill: m_color,
            stroke: style.card_bg,
            stroke_width: 1.2,
            opacity: 1.0,
        });
    }
    marker_count
}

fn push_footer(
    cmds: &mut Vec<Draw2dCommand>,
    state: &PcgLungSpectrogramViewState,
    w: f32,
    h: f32,
    cells_rendered: usize,
    markers_rendered: usize,
    style: &CardiopulmThemeStyle,
) {
    let fy = (h - 42.0).max(0.0);
    cmds.push(Draw2dCommand::Rect {
        rect: clamped_rect(0.0, fy, w, 42.0),
        fill: style.panel_bg,
        stroke: style.none,
        stroke_width: 0.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(0.0, fy),
        end: Vec2::new(w, fy),
        color: style.divider,
        width: style.stroke_base,
        opacity: 1.0,
    });
    let summary = format!(
        "{COPY_FOOTER_SITE}：{}  |  {COPY_FOOTER_CELLS}：{cells_rendered}  |  {COPY_FOOTER_MARKERS}：{markers_rendered}",
        state.active_site_label_zh
    );
    cmds.push(
        Draw2dCommand::text(
            clamped_rect(20.0, fy + 10.0, (w - 220.0).max(160.0), 22.0),
            summary,
            12.0,
            style.text_secondary,
        )
        .with_weight(400),
    );
    push_pill(
        cmds,
        clamped_rect((w - 156.0).max(200.0), fy + 8.0, 136.0, 26.0),
        String::from(COPY_FOOTER_BUDGET_OK),
        style.status_ok_soft,
        style.status_ok,
        style.status_ok,
        11.0,
        600,
        style.stroke_base,
    );
}

pub fn render_pcg_lung_spectrogram_view(
    state: &PcgLungSpectrogramViewState,
    viewport: PcgLungViewport,
    theme: DawThemeId,
) -> (Vec<Draw2dCommand>, PcgLungRenderStats) {
    let style = resolve_theme_style(theme);
    let w = sanitize_finite(viewport.width, 1280.0).max(320.0);
    let h = sanitize_finite(viewport.height, 760.0).max(240.0);
    let mut cmds = Vec::with_capacity(PCG_LUNG_MAX_DRAW_COMMANDS);

    cmds.push(Draw2dCommand::Rect {
        rect: clamped_rect(0.0, 0.0, w, h),
        fill: style.canvas_bg,
        stroke: style.none,
        stroke_width: 0.0,
        opacity: 1.0,
    });

    push_header(&mut cmds, state, w, &style);
    push_kpi_strip(&mut cmds, state, w, &style);

    let spec_h = ((h - 208.0) * 0.62).max(120.0);
    let env_y = 148.0 + spec_h + 12.0;
    let env_h = (h - env_y - 54.0).max(96.0);

    let cells_rendered = push_spectrogram_panel(
        &mut cmds,
        state,
        clamped_rect(20.0, 148.0, w - 40.0, spec_h),
        &style,
    );
    let markers_rendered = push_pcg_envelope_panel(
        &mut cmds,
        state,
        clamped_rect(20.0, env_y, w - 40.0, env_h),
        &style,
    );
    push_footer(
        &mut cmds,
        state,
        w,
        h,
        cells_rendered,
        markers_rendered,
        &style,
    );

    let total_commands = cmds.len();
    let stats = PcgLungRenderStats {
        total_commands,
        cells_rendered,
        within_budget: total_commands <= PCG_LUNG_MAX_DRAW_COMMANDS,
    };
    (cmds, stats)
}
