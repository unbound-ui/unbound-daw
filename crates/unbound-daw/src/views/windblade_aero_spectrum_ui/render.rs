use crate::views::studio_theme::{DawThemeId, StudioThemeTokens};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use super::copy::{
    BAND_TICKS_ZH, COPY_AXIS_BAND, COPY_AXIS_LWA, COPY_AXIS_WIND, COPY_BAND_EROSION,
    COPY_BAND_ICING, COPY_BAND_TIP_VORTEX, COPY_FOOTER_BANDS, COPY_FOOTER_BUDGET_OK,
    COPY_FOOTER_BUDGET_OVER, COPY_FOOTER_CELLS, COPY_FOOTER_TURBINE, COPY_LEGEND_CURVE,
    COPY_LEGEND_LIMIT, COPY_LEGEND_MODULATION, COPY_PARAM_AIR_DENSITY, COPY_PARAM_GROUND_PLATE,
    COPY_PARAM_HUB_HEIGHT, COPY_PARAM_ROTOR_DIAMETER, COPY_PARAM_SLANT_DIST, COPY_THEME_DARK,
    COPY_THEME_HC, COPY_THEME_LIGHT, COPY_THEME_WARM, COPY_UNIT_DB, COPY_UNIT_DENSITY,
    COPY_UNIT_METER, COPY_UNIT_MS, WIND_TICKS_ZH, copy_value,
};
use super::state::{
    MAX_HEATMAP_COLS, MAX_HEATMAP_ROWS, MAX_MODULATION_POINTS, MAX_THIRD_OCTAVE_BANDS,
    MAX_WIND_BINS, TonalityStatusVm, W4_MAX_DRAW2D_COMMANDS, WindbladeAeroRenderStats,
    WindbladeAeroSpectrumViewState, WindbladeViewport, sanitize_finite, sanitize_unit,
};

struct WindbladeThemeStyle {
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

pub fn build_transparent_fill() -> Draw2dColor {
    Draw2dColor::Token(Token::NONE)
}

fn resolve_theme_style(theme: DawThemeId) -> WindbladeThemeStyle {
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
    WindbladeThemeStyle {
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
        none: build_transparent_fill(),
    }
}

fn clamped_rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::new(x, y, w.max(0.0), h.max(0.0))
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
    style: &WindbladeThemeStyle,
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
            19.0,
            style.text_primary,
        )
        .with_weight(700),
    );
}

fn tonality_badge(
    status: TonalityStatusVm,
    style: &WindbladeThemeStyle,
) -> (&'static str, Draw2dColor, Draw2dColor, Draw2dColor) {
    match status {
        TonalityStatusVm::BelowAudibility => (
            copy_value("verdict_below"),
            style.status_ok_soft,
            style.status_ok,
            style.status_ok,
        ),
        TonalityStatusVm::Marginal => (
            copy_value("verdict_marginal"),
            style.status_warn_soft,
            style.status_warn,
            style.status_warn,
        ),
        TonalityStatusVm::AudiblePenaltyRequired => (
            copy_value("verdict_penalty"),
            style.status_error_soft,
            style.status_error,
            style.status_error,
        ),
    }
}

fn heat_cell_color(value: f32, style: &WindbladeThemeStyle) -> (Draw2dColor, f32) {
    let norm = sanitize_unit(value);
    let opacity =
        (style.cell_opacity_floor + norm * (1.0 - style.cell_opacity_floor)).clamp(0.0, 1.0);
    let color = if norm < 0.24 {
        style.secondary_soft
    } else if norm < 0.48 {
        style.accent_soft
    } else if norm < 0.68 {
        style.accent
    } else if norm < 0.84 {
        style.status_warn
    } else {
        style.status_error
    };
    (color, opacity)
}

fn push_header(
    cmds: &mut Vec<Draw2dCommand>,
    state: &WindbladeAeroSpectrumViewState,
    w: f32,
    style: &WindbladeThemeStyle,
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
            clamped_rect(20.0, 14.0, 360.0, 28.0),
            String::from(copy_value("title_spectrum")),
            18.0,
            style.text_primary,
        )
        .with_weight(700),
    );
    push_pill(
        cmds,
        clamped_rect(384.0, 14.0, 168.0, 28.0),
        state.turbine_label_zh.clone(),
        style.card_bg,
        style.border_subtle,
        style.text_secondary,
        12.0,
        500,
        style.stroke_base,
    );

    let (badge_text, badge_fill, badge_stroke, badge_fg) =
        tonality_badge(state.tonality_status, style);
    let badge_w = 160.0;
    let theme_w = 72.0;
    let action_w = 128.0;
    let right_margin = 20.0;
    let gap = 10.0;
    let action_x = (w - right_margin - action_w).max(560.0);
    let theme_x = (action_x - gap - theme_w).max(500.0);
    let badge_x = (theme_x - gap - badge_w).max(420.0);

    push_pill(
        cmds,
        clamped_rect(badge_x, 14.0, badge_w, 28.0),
        String::from(badge_text),
        badge_fill,
        badge_stroke,
        badge_fg,
        12.0,
        600,
        style.stroke_base,
    );
    push_pill(
        cmds,
        clamped_rect(theme_x, 14.0, theme_w, 28.0),
        String::from(style.theme_label),
        style.accent_soft,
        style.accent,
        style.text_primary,
        12.0,
        600,
        style.stroke_base,
    );
    push_pill(
        cmds,
        clamped_rect(action_x, 14.0, action_w, 28.0),
        String::from(copy_value("action_verify_sum")),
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
    state: &WindbladeAeroSpectrumViewState,
    w: f32,
    style: &WindbladeThemeStyle,
) {
    let margin = 20.0;
    let gap = 12.0;
    let usable = (w - margin * 2.0 - gap * 3.0).max(0.0);
    let card_w = usable / 4.0;
    let y = 68.0;
    let h = 68.0;

    let lwa = sanitize_finite(state.apparent_sound_power_lwa_db, 0.0);
    let tonal = sanitize_finite(state.tonal_audibility_db, 0.0);
    let bpf = sanitize_finite(state.bpf_modulation_depth_db, 0.0);
    let tonal_accent = match state.tonality_status {
        TonalityStatusVm::BelowAudibility => style.status_ok,
        TonalityStatusVm::Marginal => style.status_warn,
        TonalityStatusVm::AudiblePenaltyRequired => style.status_error,
    };
    let bpf_accent = if bpf >= 6.0 {
        style.status_warn
    } else {
        style.accent
    };

    push_kpi_card(
        cmds,
        clamped_rect(margin, y, card_w, h),
        copy_value("metric_lwa"),
        format!("{lwa:.1} {COPY_UNIT_DB}"),
        style.accent,
        style,
    );
    push_kpi_card(
        cmds,
        clamped_rect(margin + card_w + gap, y, card_w, h),
        copy_value("metric_tonal"),
        format!("{tonal:.1} {COPY_UNIT_DB}"),
        tonal_accent,
        style,
    );
    push_kpi_card(
        cmds,
        clamped_rect(margin + (card_w + gap) * 2.0, y, card_w, h),
        copy_value("metric_bpf_mod"),
        format!("{bpf:.1} {COPY_UNIT_DB}"),
        bpf_accent,
        style,
    );
    push_kpi_card(
        cmds,
        clamped_rect(margin + (card_w + gap) * 3.0, y, card_w, h),
        copy_value("metric_wind_bin"),
        format!("{} {COPY_UNIT_MS}", state.active_wind_bin_ms),
        style.status_ok,
        style,
    );
}

fn push_third_octave_panel(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    state: &WindbladeAeroSpectrumViewState,
    style: &WindbladeThemeStyle,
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
            clamped_rect(rect.origin.x + 16.0, rect.origin.y + 10.0, 280.0, 22.0),
            String::from(copy_value("section_spectrum")),
            14.0,
            style.text_primary,
        )
        .with_weight(600),
    );
    cmds.push(
        Draw2dCommand::text(
            clamped_rect(
                rect.origin.x + rect.size.x - 160.0,
                rect.origin.y + 12.0,
                144.0,
                18.0,
            ),
            String::from(COPY_AXIS_LWA),
            11.0,
            style.text_secondary,
        )
        .with_weight(500),
    );

    let plot_x = rect.origin.x + 48.0;
    let plot_y = rect.origin.y + 40.0;
    let plot_w = (rect.size.x - 68.0).max(0.0);
    let plot_h = (rect.size.y - 78.0).max(0.0);

    cmds.push(Draw2dCommand::Rect {
        rect: clamped_rect(plot_x, plot_y, plot_w, plot_h),
        fill: style.sunken_bg,
        stroke: style.divider,
        stroke_width: style.stroke_base,
        opacity: 1.0,
    });

    if state.third_octave_bands.is_empty() {
        cmds.push(
            Draw2dCommand::text(
                clamped_rect(plot_x, plot_y + plot_h * 0.44, plot_w, 28.0),
                String::from(copy_value("empty_spectrum")),
                14.0,
                style.text_secondary,
            )
            .with_weight(500),
        );
        return 0;
    }

    let db_min = 60.0_f32;
    let db_max = 115.0_f32;
    for step in 0..5 {
        let ratio = step as f32 / 4.0;
        let gy = plot_y + ratio * plot_h;
        let db_val = db_max - ratio * (db_max - db_min);
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(plot_x, gy),
            end: Vec2::new(plot_x + plot_w, gy),
            color: style.divider,
            width: 0.8,
            opacity: 0.65,
        });
        cmds.push(
            Draw2dCommand::text(
                clamped_rect(rect.origin.x + 8.0, gy - 8.0, 36.0, 16.0),
                format!("{db_val:.0}"),
                10.0,
                style.text_secondary,
            )
            .with_weight(500),
        );
    }

    let count = state.third_octave_bands.len().min(MAX_THIRD_OCTAVE_BANDS);
    let slot_w = plot_w / count.max(1) as f32;
    let bar_w = (slot_w - 4.0).max(2.0);
    for (idx, band) in state.third_octave_bands.iter().take(count).enumerate() {
        let val = sanitize_finite(band.lwa_db, db_min);
        let peak = sanitize_finite(band.peak_lwa_db, val);
        let norm = ((val - db_min) / (db_max - db_min)).clamp(0.0, 1.0);
        let peak_norm = ((peak - db_min) / (db_max - db_min)).clamp(0.0, 1.0);
        let bar_h = norm * plot_h;
        let bx = plot_x + idx as f32 * slot_w + 2.0;
        let by = plot_y + plot_h - bar_h;
        let fill = if band.center_hz >= 2500.0 && band.center_hz <= 6300.0 {
            style.status_error
        } else if band.center_hz >= 1200.0 && band.center_hz < 2500.0 {
            style.status_warn
        } else if band.center_hz >= 630.0 && band.center_hz < 1200.0 {
            style.accent
        } else {
            style.status_ok
        };
        cmds.push(Draw2dCommand::RoundedRect {
            rect: clamped_rect(bx, by, bar_w, bar_h),
            radii: [2.0; 4],
            fill,
            stroke: style.none,
            stroke_width: 0.0,
            opacity: 0.9,
        });
        let py = plot_y + plot_h - peak_norm * plot_h;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(bx, py),
            end: Vec2::new(bx + bar_w, py),
            color: style.text_primary,
            width: style.stroke_base,
            opacity: 0.85,
        });
    }

    for (idx, tick) in BAND_TICKS_ZH.iter().enumerate() {
        let tx = plot_x + (idx as f32 / (BAND_TICKS_ZH.len() - 1) as f32) * (plot_w - 56.0);
        cmds.push(
            Draw2dCommand::text(
                clamped_rect(tx, plot_y + plot_h + 6.0, 64.0, 16.0),
                String::from(*tick),
                10.0,
                style.text_secondary,
            )
            .with_weight(500),
        );
    }

    cmds.push(
        Draw2dCommand::text(
            clamped_rect(plot_x, rect.origin.y + rect.size.y - 18.0, 220.0, 14.0),
            String::from(COPY_AXIS_BAND),
            10.0,
            style.text_secondary,
        )
        .with_weight(500),
    );
    count
}

fn push_wind_curve_panel(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    state: &WindbladeAeroSpectrumViewState,
    style: &WindbladeThemeStyle,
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
            clamped_rect(rect.origin.x + 16.0, rect.origin.y + 10.0, 260.0, 22.0),
            String::from(copy_value("section_power_curve")),
            14.0,
            style.text_primary,
        )
        .with_weight(600),
    );

    let plot_x = rect.origin.x + 44.0;
    let plot_y = rect.origin.y + 40.0;
    let plot_w = (rect.size.x - 62.0).max(0.0);
    let plot_h = (rect.size.y - 78.0).max(0.0);

    cmds.push(Draw2dCommand::Rect {
        rect: clamped_rect(plot_x, plot_y, plot_w, plot_h),
        fill: style.sunken_bg,
        stroke: style.divider,
        stroke_width: style.stroke_base,
        opacity: 1.0,
    });

    if state.wind_bin_curve.is_empty() {
        cmds.push(
            Draw2dCommand::text(
                clamped_rect(plot_x, plot_y + plot_h * 0.44, plot_w, 28.0),
                String::from(copy_value("empty_curve")),
                13.0,
                style.text_secondary,
            )
            .with_weight(500),
        );
        return 0;
    }

    let db_min = 90.0_f32;
    let db_max = 112.0_f32;
    for step in 0..5 {
        let ratio = step as f32 / 4.0;
        let gy = plot_y + ratio * plot_h;
        let db_val = db_max - ratio * (db_max - db_min);
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(plot_x, gy),
            end: Vec2::new(plot_x + plot_w, gy),
            color: style.divider,
            width: 0.8,
            opacity: 0.65,
        });
        cmds.push(
            Draw2dCommand::text(
                clamped_rect(rect.origin.x + 6.0, gy - 8.0, 34.0, 16.0),
                format!("{db_val:.0}"),
                10.0,
                style.text_secondary,
            )
            .with_weight(500),
        );
    }

    let count = state.wind_bin_curve.len().min(MAX_WIND_BINS);
    let mut curve_points = Vec::with_capacity(count);
    let mut limit_points = Vec::with_capacity(count);
    let denom = (count.saturating_sub(1)).max(1) as f32;

    for (idx, point) in state.wind_bin_curve.iter().take(count).enumerate() {
        let px = plot_x + (idx as f32 / denom) * plot_w;
        let val = sanitize_finite(point.lwa_db, db_min);
        let lim = sanitize_finite(point.reference_limit_db, db_max);
        let norm = ((val - db_min) / (db_max - db_min)).clamp(0.0, 1.0);
        let lim_norm = ((lim - db_min) / (db_max - db_min)).clamp(0.0, 1.0);
        let py = plot_y + (1.0 - norm) * plot_h;
        let ly = plot_y + (1.0 - lim_norm) * plot_h;
        curve_points.push(Vec2::new(px, py));
        limit_points.push(Vec2::new(px, ly));
    }

    if limit_points.len() >= 2 {
        cmds.push(Draw2dCommand::Polyline {
            points: limit_points,
            color: style.status_warn,
            width: style.stroke_base,
            closed: false,
            opacity: 0.85,
        });
    }
    if curve_points.len() >= 2 {
        cmds.push(Draw2dCommand::Polyline {
            points: curve_points.clone(),
            color: style.accent,
            width: style.stroke_strong,
            closed: false,
            opacity: 1.0,
        });
    }
    for (idx, pt) in curve_points.iter().enumerate() {
        let is_active = state
            .wind_bin_curve
            .get(idx)
            .is_some_and(|p| p.wind_speed_ms == state.active_wind_bin_ms);
        cmds.push(Draw2dCommand::Circle {
            center: *pt,
            radius: if is_active { 5.5 } else { 3.5 },
            fill: if is_active {
                style.status_error
            } else {
                style.accent
            },
            stroke: style.text_primary,
            stroke_width: 1.0,
            opacity: 1.0,
        });
    }

    for (idx, tick) in WIND_TICKS_ZH.iter().enumerate() {
        let tx = plot_x + (idx as f32 / (WIND_TICKS_ZH.len() - 1) as f32) * (plot_w - 36.0);
        cmds.push(
            Draw2dCommand::text(
                clamped_rect(tx, plot_y + plot_h + 6.0, 44.0, 16.0),
                String::from(*tick),
                10.0,
                style.text_secondary,
            )
            .with_weight(500),
        );
    }

    cmds.push(
        Draw2dCommand::text(
            clamped_rect(plot_x, rect.origin.y + rect.size.y - 18.0, 150.0, 14.0),
            String::from(COPY_AXIS_WIND),
            10.0,
            style.text_secondary,
        )
        .with_weight(500),
    );
    cmds.push(
        Draw2dCommand::text(
            clamped_rect(
                rect.origin.x + rect.size.x - 196.0,
                rect.origin.y + rect.size.y - 18.0,
                92.0,
                14.0,
            ),
            String::from(COPY_LEGEND_CURVE),
            10.0,
            style.accent,
        )
        .with_weight(600),
    );
    cmds.push(
        Draw2dCommand::text(
            clamped_rect(
                rect.origin.x + rect.size.x - 98.0,
                rect.origin.y + rect.size.y - 18.0,
                84.0,
                14.0,
            ),
            String::from(COPY_LEGEND_LIMIT),
            10.0,
            style.status_warn,
        )
        .with_weight(600),
    );
    count
}

fn push_heatmap_and_modulation_panel(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    state: &WindbladeAeroSpectrumViewState,
    style: &WindbladeThemeStyle,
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
            clamped_rect(rect.origin.x + 16.0, rect.origin.y + 10.0, 280.0, 22.0),
            String::from(copy_value("section_tip_vortex")),
            14.0,
            style.text_primary,
        )
        .with_weight(600),
    );
    cmds.push(
        Draw2dCommand::text(
            clamped_rect(
                rect.origin.x + rect.size.x - 120.0,
                rect.origin.y + 12.0,
                104.0,
                18.0,
            ),
            String::from(COPY_LEGEND_MODULATION),
            11.0,
            style.accent,
        )
        .with_weight(600),
    );

    let plot_x = rect.origin.x + 16.0;
    let plot_y = rect.origin.y + 38.0;
    let plot_w = (rect.size.x - 32.0).max(0.0);
    let plot_h = (rect.size.y - 54.0).max(0.0);

    cmds.push(Draw2dCommand::Rect {
        rect: clamped_rect(plot_x, plot_y, plot_w, plot_h),
        fill: style.sunken_bg,
        stroke: style.divider,
        stroke_width: style.stroke_base,
        opacity: 1.0,
    });

    let cols = state.heatmap_cols.min(MAX_HEATMAP_COLS);
    let rows = state.heatmap_rows.min(MAX_HEATMAP_ROWS);
    if cols == 0 || rows == 0 || state.heatmap_cells.is_empty() {
        cmds.push(
            Draw2dCommand::text(
                clamped_rect(plot_x, plot_y + plot_h * 0.44, plot_w, 28.0),
                String::from(copy_value("empty_heatmap")),
                13.0,
                style.text_secondary,
            )
            .with_weight(500),
        );
        return 0;
    }

    let cell_w = plot_w / cols as f32;
    let cell_h = plot_h / rows as f32;
    let mut cells_rendered = 0usize;
    for r in 0..rows {
        for c in 0..cols {
            let idx = r * state.heatmap_cols + c;
            if let Some(&val) = state.heatmap_cells.get(idx) {
                let (color, opacity) = heat_cell_color(val, style);
                cmds.push(Draw2dCommand::Rect {
                    rect: clamped_rect(
                        plot_x + c as f32 * cell_w + 0.5,
                        plot_y + (rows - 1 - r) as f32 * cell_h + 0.5,
                        (cell_w - 1.0).max(1.0),
                        (cell_h - 1.0).max(1.0),
                    ),
                    fill: color,
                    stroke: style.none,
                    stroke_width: 0.0,
                    opacity,
                });
                cells_rendered += 1;
            }
        }
    }

    let env_count = state
        .modulation_envelope_norm
        .len()
        .min(MAX_MODULATION_POINTS);
    if env_count >= 2 {
        let mut points = Vec::with_capacity(env_count);
        let denom = (env_count - 1).max(1) as f32;
        for (i, &v) in state
            .modulation_envelope_norm
            .iter()
            .take(env_count)
            .enumerate()
        {
            let x = plot_x + (i as f32 / denom) * plot_w;
            let y = plot_y + (1.0 - sanitize_unit(v)) * (plot_h - 12.0) + 6.0;
            points.push(Vec2::new(x, y));
        }
        cmds.push(Draw2dCommand::Polyline {
            points,
            color: style.text_primary,
            width: style.stroke_strong,
            closed: false,
            opacity: 0.92,
        });
    }
    cells_rendered
}

fn push_meter_row(
    cmds: &mut Vec<Draw2dCommand>,
    x: f32,
    y: f32,
    w: f32,
    label: &str,
    ratio: f32,
    color: Draw2dColor,
    style: &WindbladeThemeStyle,
) {
    let norm = sanitize_unit(ratio);
    cmds.push(
        Draw2dCommand::text(
            clamped_rect(x, y, 128.0, 18.0),
            String::from(label),
            12.0,
            style.text_secondary,
        )
        .with_weight(500),
    );
    let track_x = x + 132.0;
    let track_w = (w - 196.0).max(0.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: clamped_rect(track_x, y + 4.0, track_w, 10.0),
        radii: [4.0; 4],
        fill: style.sunken_bg,
        stroke: style.divider,
        stroke_width: 0.8,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::RoundedRect {
        rect: clamped_rect(track_x, y + 4.0, track_w * norm, 10.0),
        radii: [4.0; 4],
        fill: color,
        stroke: style.none,
        stroke_width: 0.0,
        opacity: 1.0,
    });
    cmds.push(
        Draw2dCommand::text(
            clamped_rect(track_x + track_w + 8.0, y, 56.0, 18.0),
            format!("{:.0}%", norm * 100.0),
            12.0,
            style.text_primary,
        )
        .with_weight(600),
    );
}

fn push_site_summary_panel(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    state: &WindbladeAeroSpectrumViewState,
    style: &WindbladeThemeStyle,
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
            clamped_rect(rect.origin.x + 16.0, rect.origin.y + 10.0, 240.0, 22.0),
            String::from(copy_value("section_bands")),
            14.0,
            style.text_primary,
        )
        .with_weight(600),
    );

    let inner_x = rect.origin.x + 16.0;
    let inner_w = (rect.size.x - 32.0).max(0.0);
    push_meter_row(
        cmds,
        inner_x,
        rect.origin.y + 42.0,
        inner_w,
        COPY_BAND_TIP_VORTEX,
        state.tip_vortex_index,
        style.accent,
        style,
    );
    push_meter_row(
        cmds,
        inner_x,
        rect.origin.y + 68.0,
        inner_w,
        COPY_BAND_EROSION,
        state.erosion_index,
        style.status_error,
        style,
    );
    push_meter_row(
        cmds,
        inner_x,
        rect.origin.y + 94.0,
        inner_w,
        COPY_BAND_ICING,
        state.icing_index,
        style.status_warn,
        style,
    );

    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(inner_x, rect.origin.y + 124.0),
        end: Vec2::new(inner_x + inner_w, rect.origin.y + 124.0),
        color: style.divider,
        width: style.stroke_base,
        opacity: 0.85,
    });

    let rows = [
        (
            COPY_PARAM_HUB_HEIGHT,
            format!(
                "{:.1} {COPY_UNIT_METER}",
                sanitize_finite(state.hub_height_m, 0.0)
            ),
        ),
        (
            COPY_PARAM_ROTOR_DIAMETER,
            format!(
                "{:.1} {COPY_UNIT_METER}",
                sanitize_finite(state.rotor_diameter_m, 0.0)
            ),
        ),
        (
            COPY_PARAM_SLANT_DIST,
            format!(
                "{:.1} {COPY_UNIT_METER}",
                sanitize_finite(state.slant_distance_m, 0.0)
            ),
        ),
        (
            COPY_PARAM_GROUND_PLATE,
            format!(
                "{:.1} {COPY_UNIT_DB}",
                sanitize_finite(state.ground_plate_correction_db, 0.0)
            ),
        ),
        (
            COPY_PARAM_AIR_DENSITY,
            format!(
                "{:.3} {COPY_UNIT_DENSITY}",
                sanitize_finite(state.air_density_kg_m3, 1.225)
            ),
        ),
    ];
    for (idx, (label, value)) in rows.iter().enumerate() {
        let col = idx % 2;
        let row = idx / 2;
        let cx = inner_x + col as f32 * (inner_w * 0.5);
        let cy = rect.origin.y + 134.0 + row as f32 * 26.0;
        cmds.push(
            Draw2dCommand::text(
                clamped_rect(cx, cy, 84.0, 20.0),
                String::from(*label),
                11.0,
                style.text_secondary,
            )
            .with_weight(500),
        );
        cmds.push(
            Draw2dCommand::text(
                clamped_rect(cx + 80.0, cy, 130.0, 20.0),
                value.clone(),
                11.0,
                style.text_primary,
            )
            .with_weight(600),
        );
    }

    let (status_key, status_fill, status_stroke, status_fg) = if state.icing_index >= 0.55 {
        (
            "badge_icing_hint",
            style.status_warn_soft,
            style.status_warn,
            style.status_warn,
        )
    } else if state.erosion_index >= 0.50 {
        (
            "badge_erosion_hint",
            style.status_error_soft,
            style.status_error,
            style.status_error,
        )
    } else {
        (
            "badge_normal",
            style.status_ok_soft,
            style.status_ok,
            style.status_ok,
        )
    };
    push_pill(
        cmds,
        clamped_rect(inner_x, rect.origin.y + rect.size.y - 36.0, inner_w, 26.0),
        String::from(copy_value(status_key)),
        status_fill,
        status_stroke,
        status_fg,
        12.0,
        600,
        style.stroke_base,
    );
}

fn push_footer(
    cmds: &mut Vec<Draw2dCommand>,
    state: &WindbladeAeroSpectrumViewState,
    w: f32,
    h: f32,
    bands: usize,
    cells: usize,
    within_budget: bool,
    style: &WindbladeThemeStyle,
) {
    let fy = (h - 32.0).max(0.0);
    cmds.push(Draw2dCommand::Rect {
        rect: clamped_rect(0.0, fy, w, 32.0),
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
    cmds.push(
        Draw2dCommand::text(
            clamped_rect(20.0, fy + 6.0, 320.0, 20.0),
            format!("{COPY_FOOTER_TURBINE}：{}", state.site_label_zh),
            11.0,
            style.text_secondary,
        )
        .with_weight(500),
    );
    cmds.push(
        Draw2dCommand::text(
            clamped_rect(360.0, fy + 6.0, 140.0, 20.0),
            format!("{COPY_FOOTER_BANDS}：{bands}"),
            11.0,
            style.text_secondary,
        )
        .with_weight(500),
    );
    cmds.push(
        Draw2dCommand::text(
            clamped_rect(510.0, fy + 6.0, 140.0, 20.0),
            format!("{COPY_FOOTER_CELLS}：{cells}"),
            11.0,
            style.text_secondary,
        )
        .with_weight(500),
    );
    let budget_text = if within_budget {
        COPY_FOOTER_BUDGET_OK
    } else {
        COPY_FOOTER_BUDGET_OVER
    };
    let budget_color = if within_budget {
        style.status_ok
    } else {
        style.status_error
    };
    cmds.push(
        Draw2dCommand::text(
            clamped_rect((w - 150.0).max(660.0), fy + 6.0, 130.0, 20.0),
            String::from(budget_text),
            11.0,
            budget_color,
        )
        .with_weight(600),
    );
}

pub fn render_windblade_aero_spectrum_view(
    state: &WindbladeAeroSpectrumViewState,
    viewport: WindbladeViewport,
    theme: DawThemeId,
) -> (Vec<Draw2dCommand>, WindbladeAeroRenderStats) {
    let w = sanitize_finite(viewport.width, 1280.0).max(960.0);
    let h = sanitize_finite(viewport.height, 760.0).max(640.0);
    let style = resolve_theme_style(theme);
    let mut cmds = Vec::with_capacity(W4_MAX_DRAW2D_COMMANDS);

    cmds.push(Draw2dCommand::Rect {
        rect: clamped_rect(0.0, 0.0, w, h),
        fill: style.canvas_bg,
        stroke: style.none,
        stroke_width: 0.0,
        opacity: 1.0,
    });

    push_header(&mut cmds, state, w, &style);
    push_kpi_strip(&mut cmds, state, w, &style);

    let margin = 20.0;
    let gap = 16.0;
    let content_top = 148.0;
    let content_bottom = (h - 44.0).max(content_top + 200.0);
    let content_h = content_bottom - content_top;
    let left_w = ((w - margin * 2.0 - gap) * 0.62).max(400.0);
    let right_w = (w - margin * 2.0 - gap - left_w).max(280.0);
    let top_h = (content_h * 0.56).max(160.0);
    let bottom_h = (content_h - gap - top_h).max(140.0);

    let bands_rendered = push_third_octave_panel(
        &mut cmds,
        clamped_rect(margin, content_top, left_w, top_h),
        state,
        &style,
    );
    let wind_bins_rendered = push_wind_curve_panel(
        &mut cmds,
        clamped_rect(margin + left_w + gap, content_top, right_w, top_h),
        state,
        &style,
    );
    let heatmap_cells_rendered = push_heatmap_and_modulation_panel(
        &mut cmds,
        clamped_rect(margin, content_top + top_h + gap, left_w, bottom_h),
        state,
        &style,
    );
    push_site_summary_panel(
        &mut cmds,
        clamped_rect(
            margin + left_w + gap,
            content_top + top_h + gap,
            right_w,
            bottom_h,
        ),
        state,
        &style,
    );

    let projected_total = cmds.len() + 7;
    let within_budget = projected_total <= W4_MAX_DRAW2D_COMMANDS;
    push_footer(
        &mut cmds,
        state,
        w,
        h,
        bands_rendered,
        heatmap_cells_rendered,
        within_budget,
        &style,
    );

    let total_commands = cmds.len();
    let stats = WindbladeAeroRenderStats {
        total_commands,
        bands_rendered,
        wind_bins_rendered,
        heatmap_cells_rendered,
        within_budget: total_commands <= W4_MAX_DRAW2D_COMMANDS,
    };
    (cmds, stats)
}
