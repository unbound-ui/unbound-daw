use crate::views::studio_theme::{DawThemeId, StudioThemeTokens};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use super::copy::{
    COPY_CARDINAL_E, COPY_CARDINAL_N, COPY_CARDINAL_S, COPY_CARDINAL_W, COPY_FOOTER_BUDGET_OK,
    COPY_FOOTER_CELLS, COPY_FOOTER_SITE, COPY_FOOTER_TARGETS, COPY_LEGEND_HIGH, COPY_LEGEND_LOW,
    COPY_LEGEND_MID, COPY_RADAR_EMPTY, COPY_RADAR_EXCLUSION, COPY_RADAR_MONITOR, COPY_THEME_DARK,
    COPY_THEME_HC, COPY_THEME_LIGHT, COPY_THEME_WARM, COPY_UNIT_COUNT, COPY_UNIT_MS,
    COPY_UNIT_RATIO, FREQ_TICKS_ZH, TIME_TICKS_ZH, copy_value,
};
use super::state::{
    CETACEAN_PAM_VIEW_MAX_DRAW_COMMANDS, CetaceanPamDetectorViewState, MAX_FREQ_COLS,
    MAX_TARGET_BLIPS, MAX_TIME_ROWS, PamDetectorRenderStats, PamDetectorViewport, sanitize_finite,
    sanitize_unit,
};

struct PamThemeStyle {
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

fn resolve_theme_style(theme: DawThemeId) -> PamThemeStyle {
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
    PamThemeStyle {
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

fn heat_cell_color(value: f32, style: &PamThemeStyle) -> (Draw2dColor, f32) {
    let norm = sanitize_unit(value);
    let opacity =
        (style.cell_opacity_floor + norm * (1.0 - style.cell_opacity_floor)).clamp(0.0, 1.0);
    let color = if norm < 0.22 {
        style.secondary_soft
    } else if norm < 0.45 {
        style.accent_soft
    } else if norm < 0.68 {
        style.accent
    } else if norm < 0.85 {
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
    style: &PamThemeStyle,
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

fn render_header(
    cmds: &mut Vec<Draw2dCommand>,
    state: &CetaceanPamDetectorViewState,
    rect: Rect,
    style: &PamThemeStyle,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [8.0; 4],
        fill: style.panel_bg,
        stroke: style.border_subtle,
        stroke_width: style.stroke_base,
        opacity: 1.0,
    });
    cmds.push(
        Draw2dCommand::text(
            clamped_rect(rect.origin.x + 16.0, rect.origin.y + 12.0, 260.0, 28.0),
            String::from(copy_value("panel_title")),
            18.0,
            style.text_primary,
        )
        .with_weight(700),
    );
    let tab_y = rect.origin.y + 12.0;
    let tab_h = 30.0;
    push_pill(
        cmds,
        clamped_rect(rect.origin.x + 292.0, tab_y, 148.0, tab_h),
        String::from(copy_value("tab_spectrogram")),
        style.accent_soft,
        style.accent,
        style.text_primary,
        12.5,
        600,
        style.stroke_base,
    );
    push_pill(
        cmds,
        clamped_rect(rect.origin.x + 450.0, tab_y, 136.0, tab_h),
        String::from(copy_value("tab_radar")),
        style.card_bg,
        style.border_subtle,
        style.text_secondary,
        12.5,
        500,
        style.stroke_base,
    );

    let (badge_key, badge_fill, badge_stroke, badge_text) = if state.exclusion_alert_active {
        (
            "badge_shutdown",
            style.status_error_soft,
            style.status_error,
            style.status_error,
        )
    } else if state.click_count > 0 || !state.target_blips.is_empty() {
        (
            "badge_watch",
            style.status_warn_soft,
            style.status_warn,
            style.status_warn,
        )
    } else {
        (
            "badge_clear",
            style.status_ok_soft,
            style.status_ok,
            style.status_ok,
        )
    };
    let theme_w = 78.0;
    let badge_w = 136.0;
    let theme_x = (rect.origin.x + rect.size.x - theme_w - 14.0).max(rect.origin.x + 600.0);
    let badge_x = (theme_x - badge_w - 10.0).max(rect.origin.x + 590.0);
    push_pill(
        cmds,
        clamped_rect(badge_x, tab_y, badge_w, tab_h),
        String::from(copy_value(badge_key)),
        badge_fill,
        badge_stroke,
        badge_text,
        12.5,
        700,
        style.stroke_strong,
    );
    push_pill(
        cmds,
        clamped_rect(theme_x, tab_y, theme_w, tab_h),
        String::from(style.theme_label),
        style.card_bg,
        style.border_subtle,
        style.text_secondary,
        12.0,
        500,
        style.stroke_base,
    );
}

fn render_kpi_strip(
    cmds: &mut Vec<Draw2dCommand>,
    state: &CetaceanPamDetectorViewState,
    rect: Rect,
    style: &PamThemeStyle,
) {
    let gap = 12.0;
    let card_w = ((rect.size.x - gap * 2.0) / 3.0).max(0.0);
    let ici = sanitize_finite(state.estimated_ici_ms, 0.0).max(0.0);
    let moan_ratio = sanitize_finite(state.moan_energy_ratio, 0.0).max(0.0);

    let click_accent = if state.exclusion_alert_active {
        style.status_error
    } else if state.click_count > 0 {
        style.status_warn
    } else {
        style.accent
    };
    let moan_accent = if moan_ratio >= 3.0 {
        style.status_warn
    } else {
        style.status_ok
    };

    push_kpi_card(
        cmds,
        clamped_rect(rect.origin.x, rect.origin.y, card_w, rect.size.y),
        copy_value("metric_click_rate"),
        format!("{} {}", state.click_count, COPY_UNIT_COUNT),
        click_accent,
        style,
    );
    push_kpi_card(
        cmds,
        clamped_rect(
            rect.origin.x + card_w + gap,
            rect.origin.y,
            card_w,
            rect.size.y,
        ),
        copy_value("metric_ici"),
        format!("{ici:.1} {COPY_UNIT_MS}"),
        style.accent,
        style,
    );
    push_kpi_card(
        cmds,
        clamped_rect(
            rect.origin.x + (card_w + gap) * 2.0,
            rect.origin.y,
            card_w,
            rect.size.y,
        ),
        copy_value("metric_moan_ratio"),
        format!("{moan_ratio:.2} {COPY_UNIT_RATIO}"),
        moan_accent,
        style,
    );
}

fn render_radar_panel(
    cmds: &mut Vec<Draw2dCommand>,
    state: &CetaceanPamDetectorViewState,
    rect: Rect,
    style: &PamThemeStyle,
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
                rect.origin.x + 14.0,
                rect.origin.y + 10.0,
                (rect.size.x - 28.0).max(0.0),
                24.0,
            ),
            String::from(copy_value("tab_radar")),
            14.5,
            style.text_primary,
        )
        .with_weight(600),
    );

    let plot_rect = clamped_rect(
        rect.origin.x + 14.0,
        rect.origin.y + 40.0,
        (rect.size.x - 28.0).max(0.0),
        (rect.size.y - 56.0).max(0.0),
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: plot_rect,
        radii: [6.0; 4],
        fill: style.sunken_bg,
        stroke: style.border_subtle,
        stroke_width: style.stroke_base,
        opacity: 1.0,
    });

    let center = Vec2::new(
        plot_rect.origin.x + plot_rect.size.x * 0.5,
        plot_rect.origin.y + plot_rect.size.y * 0.5,
    );
    let max_radius = (plot_rect.size.x.min(plot_rect.size.y) * 0.5 - 30.0).max(24.0);
    let mid_radius = max_radius * 0.68;
    let excl_radius = max_radius * 0.42;

    cmds.push(Draw2dCommand::Circle {
        center,
        radius: max_radius,
        fill: style.none,
        stroke: style.accent,
        stroke_width: style.stroke_base,
        opacity: 0.85,
    });
    cmds.push(Draw2dCommand::Circle {
        center,
        radius: mid_radius,
        fill: style.none,
        stroke: style.divider,
        stroke_width: style.stroke_base,
        opacity: 0.8,
    });
    let (excl_fill, excl_stroke) = if state.exclusion_alert_active {
        (style.status_error_soft, style.status_error)
    } else {
        (style.status_warn_soft, style.status_warn)
    };
    cmds.push(Draw2dCommand::Circle {
        center,
        radius: excl_radius,
        fill: excl_fill,
        stroke: excl_stroke,
        stroke_width: style.stroke_strong,
        opacity: 0.9,
    });
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(center.x - max_radius, center.y),
        end: Vec2::new(center.x + max_radius, center.y),
        color: style.divider,
        width: style.stroke_base,
        opacity: 0.65,
    });
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(center.x, center.y - max_radius),
        end: Vec2::new(center.x, center.y + max_radius),
        color: style.divider,
        width: style.stroke_base,
        opacity: 0.65,
    });
    cmds.push(Draw2dCommand::Circle {
        center,
        radius: 5.0,
        fill: style.accent,
        stroke: style.text_primary,
        stroke_width: style.stroke_base,
        opacity: 1.0,
    });

    cmds.push(
        Draw2dCommand::text(
            clamped_rect(center.x - 14.0, center.y - max_radius - 22.0, 28.0, 18.0),
            String::from(COPY_CARDINAL_N),
            11.5,
            style.text_secondary,
        )
        .with_weight(600),
    );
    cmds.push(
        Draw2dCommand::text(
            clamped_rect(center.x - 14.0, center.y + max_radius + 4.0, 28.0, 18.0),
            String::from(COPY_CARDINAL_S),
            11.5,
            style.text_secondary,
        )
        .with_weight(600),
    );
    cmds.push(
        Draw2dCommand::text(
            clamped_rect(center.x + max_radius + 6.0, center.y - 9.0, 24.0, 18.0),
            String::from(COPY_CARDINAL_E),
            11.5,
            style.text_secondary,
        )
        .with_weight(600),
    );
    cmds.push(
        Draw2dCommand::text(
            clamped_rect(center.x - max_radius - 24.0, center.y - 9.0, 22.0, 18.0),
            String::from(COPY_CARDINAL_W),
            11.5,
            style.text_secondary,
        )
        .with_weight(600),
    );

    cmds.push(
        Draw2dCommand::text(
            clamped_rect(center.x + 8.0, center.y - excl_radius + 4.0, 84.0, 16.0),
            String::from(COPY_RADAR_EXCLUSION),
            11.0,
            excl_stroke,
        )
        .with_weight(600),
    );
    cmds.push(
        Draw2dCommand::text(
            clamped_rect(center.x + 8.0, center.y - max_radius + 6.0, 84.0, 16.0),
            String::from(COPY_RADAR_MONITOR),
            11.0,
            style.accent,
        )
        .with_weight(500),
    );

    let mut blips_rendered = 0usize;
    if state.target_blips.is_empty() {
        cmds.push(
            Draw2dCommand::text(
                clamped_rect(
                    plot_rect.origin.x + 12.0,
                    plot_rect.origin.y + plot_rect.size.y - 24.0,
                    (plot_rect.size.x - 24.0).max(0.0),
                    18.0,
                ),
                String::from(COPY_RADAR_EMPTY),
                11.5,
                style.text_secondary,
            )
            .with_weight(500),
        );
    } else {
        for blip in state.target_blips.iter().take(MAX_TARGET_BLIPS) {
            let bearing_deg = sanitize_finite(blip.bearing_deg, 0.0);
            let norm_range = sanitize_unit(blip.normalized_range);
            let angle_rad = (bearing_deg - 90.0).to_radians();
            let dist = norm_range * max_radius;
            let bx = center.x + dist * angle_rad.cos();
            let by = center.y + dist * angle_rad.sin();
            let (blip_fill, blip_radius) = if blip.inside_exclusion {
                (style.status_error, 6.5)
            } else {
                (style.accent, 5.0)
            };
            cmds.push(Draw2dCommand::Circle {
                center: Vec2::new(bx, by),
                radius: blip_radius,
                fill: blip_fill,
                stroke: style.text_primary,
                stroke_width: style.stroke_base,
                opacity: 1.0,
            });
            blips_rendered += 1;
        }
    }
    blips_rendered
}

fn render_waterfall_panel(
    cmds: &mut Vec<Draw2dCommand>,
    state: &CetaceanPamDetectorViewState,
    rect: Rect,
    style: &PamThemeStyle,
    max_commands: usize,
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
            clamped_rect(rect.origin.x + 14.0, rect.origin.y + 10.0, 220.0, 24.0),
            String::from(copy_value("tab_spectrogram")),
            14.5,
            style.text_primary,
        )
        .with_weight(600),
    );

    let legend_items = [
        (COPY_LEGEND_LOW, style.secondary_soft),
        (COPY_LEGEND_MID, style.accent),
        (COPY_LEGEND_HIGH, style.status_error),
    ];
    let mut lx = (rect.origin.x + rect.size.x - 270.0).max(rect.origin.x + 240.0);
    for (label, color) in legend_items {
        cmds.push(Draw2dCommand::Rect {
            rect: clamped_rect(lx, rect.origin.y + 15.0, 12.0, 12.0),
            fill: color,
            stroke: style.border_strong,
            stroke_width: 0.75,
            opacity: 1.0,
        });
        cmds.push(
            Draw2dCommand::text(
                clamped_rect(lx + 16.0, rect.origin.y + 12.0, 68.0, 18.0),
                String::from(label),
                11.0,
                style.text_secondary,
            )
            .with_weight(500),
        );
        lx += 88.0;
    }

    let left_margin = 62.0;
    let bottom_margin = 28.0;
    let plot_rect = clamped_rect(
        rect.origin.x + left_margin,
        rect.origin.y + 40.0,
        (rect.size.x - left_margin - 14.0).max(0.0),
        (rect.size.y - 40.0 - bottom_margin - 8.0).max(0.0),
    );
    cmds.push(Draw2dCommand::Rect {
        rect: plot_rect,
        fill: style.sunken_bg,
        stroke: style.border_subtle,
        stroke_width: style.stroke_base,
        opacity: 1.0,
    });

    for (idx, tick) in TIME_TICKS_ZH.iter().enumerate() {
        let ratio = idx as f32 / (TIME_TICKS_ZH.len().saturating_sub(1).max(1) as f32);
        let ty = plot_rect.origin.y + ratio * (plot_rect.size.y - 16.0).max(0.0);
        cmds.push(
            Draw2dCommand::text(
                clamped_rect(rect.origin.x + 8.0, ty, left_margin - 12.0, 16.0),
                String::from(*tick),
                10.5,
                style.text_secondary,
            )
            .with_weight(500),
        );
    }
    for (idx, tick) in FREQ_TICKS_ZH.iter().enumerate() {
        let ratio = idx as f32 / (FREQ_TICKS_ZH.len().saturating_sub(1).max(1) as f32);
        let tx = plot_rect.origin.x + ratio * (plot_rect.size.x - 64.0).max(0.0);
        cmds.push(
            Draw2dCommand::text(
                clamped_rect(tx, plot_rect.origin.y + plot_rect.size.y + 6.0, 68.0, 16.0),
                String::from(*tick),
                10.5,
                style.text_secondary,
            )
            .with_weight(500),
        );
    }

    if state.time_rows == 0 || state.freq_cols == 0 || state.normalized_cells.is_empty() {
        cmds.push(
            Draw2dCommand::text(
                clamped_rect(
                    plot_rect.origin.x + 24.0,
                    plot_rect.origin.y + plot_rect.size.y * 0.5 - 12.0,
                    (plot_rect.size.x - 48.0).max(0.0),
                    24.0,
                ),
                String::from(copy_value("empty_waterfall")),
                14.0,
                style.text_secondary,
            )
            .with_weight(600),
        );
        return 0;
    }

    let eff_rows = state.time_rows.min(MAX_TIME_ROWS);
    let eff_cols = state.freq_cols.min(MAX_FREQ_COLS);
    let cell_w = plot_rect.size.x / (eff_cols as f32);
    let cell_h = plot_rect.size.y / (eff_rows as f32);
    let mut cells_rendered = 0usize;

    for r in 0..eff_rows {
        let src_r = (r * state.time_rows) / eff_rows;
        for c in 0..eff_cols {
            if cmds.len() >= max_commands {
                return cells_rendered;
            }
            let src_c = (c * state.freq_cols) / eff_cols;
            let idx = src_r.saturating_mul(state.freq_cols).saturating_add(src_c);
            let val = state.normalized_cells.get(idx).copied().unwrap_or(0.0);
            let (fill, opacity) = heat_cell_color(val, style);
            cmds.push(Draw2dCommand::Rect {
                rect: clamped_rect(
                    plot_rect.origin.x + (c as f32) * cell_w + 0.5,
                    plot_rect.origin.y + (r as f32) * cell_h + 0.5,
                    (cell_w - 1.0).max(1.0),
                    (cell_h - 1.0).max(1.0),
                ),
                fill,
                stroke: style.none,
                stroke_width: 0.0,
                opacity,
            });
            cells_rendered += 1;
        }
    }
    cells_rendered
}

fn render_footer(
    cmds: &mut Vec<Draw2dCommand>,
    state: &CetaceanPamDetectorViewState,
    rect: Rect,
    cells_rendered: usize,
    blips_rendered: usize,
    style: &PamThemeStyle,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [6.0; 4],
        fill: style.panel_bg,
        stroke: style.border_subtle,
        stroke_width: style.stroke_base,
        opacity: 1.0,
    });
    let site_text = if state.survey_site_zh.trim().is_empty() {
        String::from(COPY_FOOTER_SITE)
    } else {
        format!("{}：{}", COPY_FOOTER_SITE, state.survey_site_zh)
    };
    cmds.push(
        Draw2dCommand::text(
            clamped_rect(rect.origin.x + 14.0, rect.origin.y + 7.0, 360.0, 20.0),
            site_text,
            11.5,
            style.text_secondary,
        )
        .with_weight(500),
    );
    cmds.push(
        Draw2dCommand::text(
            clamped_rect(rect.origin.x + 400.0, rect.origin.y + 7.0, 260.0, 20.0),
            format!(
                "{}：{}  |  {}：{}",
                COPY_FOOTER_CELLS, cells_rendered, COPY_FOOTER_TARGETS, blips_rendered
            ),
            11.5,
            style.text_secondary,
        )
        .with_weight(500),
    );
    cmds.push(
        Draw2dCommand::text(
            clamped_rect(
                (rect.origin.x + rect.size.x - 140.0).max(rect.origin.x + 680.0),
                rect.origin.y + 7.0,
                126.0,
                20.0,
            ),
            String::from(COPY_FOOTER_BUDGET_OK),
            11.5,
            style.status_ok,
        )
        .with_weight(600),
    );
}

pub fn render_cetacean_pam_detector_view(
    state: &CetaceanPamDetectorViewState,
    viewport: PamDetectorViewport,
    theme: DawThemeId,
) -> (Vec<Draw2dCommand>, PamDetectorRenderStats) {
    let style = resolve_theme_style(theme);
    let width = sanitize_finite(viewport.width, 1280.0).max(320.0);
    let height = sanitize_finite(viewport.height, 760.0).max(240.0);
    let pad = 16.0;
    let gap = 12.0;
    let inner_w = (width - pad * 2.0).max(0.0);

    let mut cmds = Vec::with_capacity(CETACEAN_PAM_VIEW_MAX_DRAW_COMMANDS);
    cmds.push(Draw2dCommand::Rect {
        rect: clamped_rect(0.0, 0.0, width, height),
        fill: style.canvas_bg,
        stroke: style.none,
        stroke_width: 0.0,
        opacity: 1.0,
    });

    let header_h = 54.0;
    let header_rect = clamped_rect(pad, pad, inner_w, header_h);
    render_header(&mut cmds, state, header_rect, &style);

    let kpi_y = pad + header_h + gap;
    let kpi_h = 68.0;
    let kpi_rect = clamped_rect(pad, kpi_y, inner_w, kpi_h);
    render_kpi_strip(&mut cmds, state, kpi_rect, &style);

    let footer_h = 34.0;
    let footer_y = (height - pad - footer_h).max(kpi_y + kpi_h + gap);
    let footer_rect = clamped_rect(pad, footer_y, inner_w, footer_h);

    let body_y = kpi_y + kpi_h + gap;
    let body_h = (footer_y - gap - body_y).max(120.0);
    let left_w = ((inner_w - gap) * 0.60).max(180.0);
    let right_w = (inner_w - gap - left_w).max(140.0);

    let radar_rect = clamped_rect(pad + left_w + gap, body_y, right_w, body_h);
    let blips_rendered = render_radar_panel(&mut cmds, state, radar_rect, &style);

    let waterfall_rect = clamped_rect(pad, body_y, left_w, body_h);
    let footer_reserve = 4usize;
    let max_before_footer = CETACEAN_PAM_VIEW_MAX_DRAW_COMMANDS.saturating_sub(footer_reserve);
    let cells_rendered =
        render_waterfall_panel(&mut cmds, state, waterfall_rect, &style, max_before_footer);

    render_footer(
        &mut cmds,
        state,
        footer_rect,
        cells_rendered,
        blips_rendered,
        &style,
    );

    let total_commands = cmds.len();
    let stats = PamDetectorRenderStats {
        total_commands,
        cells_rendered,
        within_budget: total_commands <= CETACEAN_PAM_VIEW_MAX_DRAW_COMMANDS,
    };
    (cmds, stats)
}
