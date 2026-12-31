use crate::views::studio_theme::{DawThemeId, StudioThemeTokens};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use super::copy::{
    COPY_EAST, COPY_FOOTER_BINS, COPY_FOOTER_BUDGET_OK, COPY_FOOTER_BUDGET_OVER,
    COPY_FOOTER_COMMANDS, COPY_FOOTER_TARGETS, COPY_LEGEND_CRITICAL, COPY_LEGEND_HARMONIC,
    COPY_LEGEND_TRACKED, COPY_NORTH_SHORT, COPY_SECTOR_TITLE, COPY_SOUTH, COPY_SPECTRUM_TITLE,
    COPY_THEME_DARK, COPY_THEME_HC, COPY_THEME_LIGHT, COPY_THEME_WARM, COPY_UNIT_DB, COPY_UNIT_DEG,
    COPY_UNIT_HZ, COPY_UNIT_METER, COPY_UNIT_ORDER, COPY_WEST, copy_value,
};
use super::state::{
    MAX_RADAR_TARGETS, MAX_SPECTRUM_BINS, UAV_RADAR_MAX_DRAW_COMMANDS,
    UavHarmonicDoaRadarViewState, UavRadarRenderStats, UavRadarTab, UavRadarViewport,
    sanitize_azimuth_deg, sanitize_finite, sanitize_unit,
};

struct RadarThemeStyle {
    stroke_base: f32,
    stroke_strong: f32,
    sweep_opacity: f32,
    bar_opacity_floor: f32,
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
    none: Draw2dColor,
}

fn resolve_theme_style(theme: DawThemeId) -> RadarThemeStyle {
    let tokens = StudioThemeTokens::for_theme(theme);
    let is_hc = tokens.id.is_high_contrast();
    let (stroke_base, stroke_strong, sweep_opacity, bar_opacity_floor, theme_label) =
        match tokens.id {
            DawThemeId::Dark => (1.0, 1.8, 0.20, 0.26, COPY_THEME_DARK),
            DawThemeId::Light => (1.0, 1.8, 0.16, 0.30, COPY_THEME_LIGHT),
            DawThemeId::WarmAnalog => (1.1, 1.9, 0.18, 0.28, COPY_THEME_WARM),
            DawThemeId::HighContrast => (1.75, 2.6, 0.32, 0.48, COPY_THEME_HC),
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
    RadarThemeStyle {
        stroke_base,
        stroke_strong,
        sweep_opacity,
        bar_opacity_floor,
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
        none: Draw2dColor::Token(Token::NONE),
    }
}

fn clamped_rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::new(x, y, w.max(0.0), h.max(0.0))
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
    style: &RadarThemeStyle,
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
            16.5,
            style.text_primary,
        )
        .with_weight(650),
    );
}

fn spectrum_bar_color(norm: f32, style: &RadarThemeStyle) -> (Draw2dColor, f32) {
    let opacity =
        (style.bar_opacity_floor + norm * (1.0 - style.bar_opacity_floor)).clamp(0.0, 1.0);
    let color = if norm >= 0.80 {
        style.status_error
    } else if norm >= 0.56 {
        style.status_warn
    } else if norm >= 0.30 {
        style.accent
    } else {
        style.accent_soft
    };
    (color, opacity)
}

fn azimuth_to_point(center: Vec2, radius: f32, azimuth_deg: f32) -> Vec2 {
    let rad = (azimuth_deg - 90.0).to_radians();
    Vec2::new(center.x + radius * rad.cos(), center.y + radius * rad.sin())
}

fn render_header(
    cmds: &mut Vec<Draw2dCommand>,
    width: f32,
    state: &UavHarmonicDoaRadarViewState,
    style: &RadarThemeStyle,
) {
    let header_rect = clamped_rect(12.0, 12.0, (width - 24.0).max(0.0), 52.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: header_rect,
        radii: [8.0; 4],
        fill: style.panel_bg,
        stroke: style.border_subtle,
        stroke_width: style.stroke_base,
        opacity: 1.0,
    });
    cmds.push(
        Draw2dCommand::text(
            clamped_rect(26.0, 18.0, 340.0, 24.0),
            String::from(copy_value("panel_title")),
            18.0,
            style.text_primary,
        )
        .with_weight(700),
    );
    cmds.push(
        Draw2dCommand::text(
            clamped_rect(26.0, 41.0, 340.0, 18.0),
            state.zone_name_zh.clone(),
            12.0,
            style.text_secondary,
        )
        .with_weight(500),
    );

    let (badge_key, badge_fill, badge_stroke, badge_fg) = if state.alert_active {
        (
            "badge_alert",
            style.status_error_soft,
            style.status_error,
            style.status_error,
        )
    } else {
        (
            "badge_clear",
            style.status_ok_soft,
            style.status_ok,
            style.status_ok,
        )
    };
    let badge_w = 176.0;
    let theme_w = 96.0;
    let right_edge = (width - 24.0).max(380.0);
    push_pill(
        cmds,
        clamped_rect(right_edge - theme_w, 24.0, theme_w, 28.0),
        String::from(style.theme_label),
        style.card_bg,
        style.border_subtle,
        style.text_secondary,
        11.5,
        500,
        style.stroke_base,
    );
    push_pill(
        cmds,
        clamped_rect(right_edge - theme_w - 10.0 - badge_w, 24.0, badge_w, 28.0),
        String::from(copy_value(badge_key)),
        badge_fill,
        badge_stroke,
        badge_fg,
        12.0,
        650,
        style.stroke_base,
    );
}

fn render_tabs_and_kpis(
    cmds: &mut Vec<Draw2dCommand>,
    width: f32,
    state: &UavHarmonicDoaRadarViewState,
    style: &RadarThemeStyle,
) {
    let tab_y = 72.0;
    let tab_w = 180.0;
    let tab_h = 32.0;
    let polar_active = matches!(state.active_tab, UavRadarTab::PolarDoaRadar);
    push_pill(
        cmds,
        clamped_rect(12.0, tab_y, tab_w, tab_h),
        String::from(copy_value("tab_doa_radar")),
        if polar_active {
            style.accent_soft
        } else {
            style.card_bg
        },
        if polar_active {
            style.accent
        } else {
            style.border_subtle
        },
        if polar_active {
            style.accent
        } else {
            style.text_secondary
        },
        12.5,
        if polar_active { 650 } else { 500 },
        if polar_active {
            style.stroke_strong
        } else {
            style.stroke_base
        },
    );
    let comb_active = !polar_active;
    push_pill(
        cmds,
        clamped_rect(12.0 + tab_w + 10.0, tab_y, tab_w, tab_h),
        String::from(copy_value("tab_bpf_comb")),
        if comb_active {
            style.accent_soft
        } else {
            style.card_bg
        },
        if comb_active {
            style.accent
        } else {
            style.border_subtle
        },
        if comb_active {
            style.accent
        } else {
            style.text_secondary
        },
        12.5,
        if comb_active { 650 } else { 500 },
        if comb_active {
            style.stroke_strong
        } else {
            style.stroke_base
        },
    );

    let kpi_y = 114.0;
    let kpi_h = 62.0;
    let gap = 10.0;
    let total_w = (width - 24.0).max(320.0);
    let card_w = ((total_w - gap * 4.0) / 5.0).max(60.0);
    let bpf = sanitize_finite(state.detected_bpf_hz, 0.0).max(0.0);
    let snr = sanitize_finite(state.comb_snr_db, 0.0);
    let az = sanitize_azimuth_deg(state.azimuth_deg);
    let range_m = sanitize_finite(state.estimated_range_m, 0.0).max(0.0);

    let items = [
        (
            copy_value("metric_bpf"),
            format!("{bpf:.1} {COPY_UNIT_HZ}"),
            style.accent,
        ),
        (
            copy_value("metric_comb_snr"),
            format!("{snr:.1} {COPY_UNIT_DB}"),
            if snr >= 10.0 {
                style.status_error
            } else {
                style.status_ok
            },
        ),
        (
            copy_value("metric_azimuth"),
            format!("{az:.1} {COPY_UNIT_DEG}"),
            style.status_warn,
        ),
        (
            copy_value("metric_range"),
            format!("{range_m:.1} {COPY_UNIT_METER}"),
            if state.alert_active {
                style.status_error
            } else {
                style.accent
            },
        ),
        (
            copy_value("metric_harmonics"),
            format!("{} {COPY_UNIT_ORDER}", state.matched_harmonics),
            style.status_ok,
        ),
    ];

    for (idx, (label, val_text, accent_color)) in items.into_iter().enumerate() {
        let cx = 12.0 + idx as f32 * (card_w + gap);
        push_kpi_card(
            cmds,
            clamped_rect(cx, kpi_y, card_w, kpi_h),
            label,
            val_text,
            accent_color,
            style,
        );
    }
}

fn render_polar_radar_panel(
    cmds: &mut Vec<Draw2dCommand>,
    panel_rect: Rect,
    state: &UavHarmonicDoaRadarViewState,
    style: &RadarThemeStyle,
    detailed: bool,
) -> usize {
    cmds.push(Draw2dCommand::RoundedRect {
        rect: panel_rect,
        radii: [8.0; 4],
        fill: style.card_bg,
        stroke: style.border_subtle,
        stroke_width: style.stroke_base,
        opacity: 1.0,
    });
    cmds.push(
        Draw2dCommand::text(
            clamped_rect(
                panel_rect.origin.x + 14.0,
                panel_rect.origin.y + 10.0,
                (panel_rect.size.x - 160.0).max(80.0),
                20.0,
            ),
            String::from(COPY_SECTOR_TITLE),
            13.5,
            style.text_primary,
        )
        .with_weight(650),
    );
    cmds.push(
        Draw2dCommand::text(
            clamped_rect(
                panel_rect.origin.x + panel_rect.size.x - 110.0,
                panel_rect.origin.y + 12.0,
                96.0,
                18.0,
            ),
            String::from(copy_value("label_north")),
            11.0,
            style.text_secondary,
        )
        .with_weight(500),
    );

    let cx = panel_rect.origin.x + panel_rect.size.x * 0.5;
    let cy = panel_rect.origin.y + 44.0 + (panel_rect.size.y - 78.0).max(40.0) * 0.5;
    let center = Vec2::new(cx, cy);
    let max_radius = ((panel_rect.size.x.min(panel_rect.size.y - 76.0)) * 0.42).max(28.0);

    let ring_count = if detailed { 4 } else { 3 };
    for ring_idx in 1..=ring_count {
        let r = max_radius * (ring_idx as f32 / ring_count as f32);
        cmds.push(Draw2dCommand::Circle {
            center,
            radius: r,
            fill: if ring_idx == ring_count {
                style.sunken_bg
            } else {
                style.none
            },
            stroke: if ring_idx == ring_count {
                style.border_strong
            } else {
                style.divider
            },
            stroke_width: if ring_idx == ring_count {
                style.stroke_strong
            } else {
                style.stroke_base
            },
            opacity: if ring_idx == ring_count { 1.0 } else { 0.72 },
        });
    }

    let spoke_step = if detailed { 30.0_f32 } else { 45.0_f32 };
    let mut deg = 0.0_f32;
    while deg < 360.0 {
        let edge = azimuth_to_point(center, max_radius, deg);
        cmds.push(Draw2dCommand::Line {
            start: center,
            end: edge,
            color: style.divider,
            width: 0.9,
            opacity: 0.60,
        });
        deg += spoke_step;
    }

    let cardinal = [
        (0.0_f32, COPY_NORTH_SHORT),
        (90.0_f32, COPY_EAST),
        (180.0_f32, COPY_SOUTH),
        (270.0_f32, COPY_WEST),
    ];
    for (angle, label) in cardinal {
        let pt = azimuth_to_point(center, max_radius + 14.0, angle);
        cmds.push(
            Draw2dCommand::text(
                clamped_rect(pt.x - 16.0, pt.y - 8.0, 32.0, 16.0),
                String::from(label),
                10.5,
                style.text_secondary,
            )
            .with_weight(600),
        );
    }

    let primary_az = sanitize_azimuth_deg(state.azimuth_deg);
    let sweep_half = 12.0_f32;
    let mut cone_pts = Vec::with_capacity(7);
    cone_pts.push(center);
    for step in 0..=4 {
        let frac = step as f32 / 4.0;
        let a = primary_az - sweep_half + frac * (sweep_half * 2.0);
        cone_pts.push(azimuth_to_point(center, max_radius, a));
    }
    cone_pts.push(center);
    let sweep_color = if state.alert_active {
        style.status_error
    } else {
        style.accent
    };
    cmds.push(Draw2dCommand::Polyline {
        points: cone_pts,
        color: sweep_color,
        width: style.stroke_base,
        closed: true,
        opacity: style.sweep_opacity,
    });
    let vector_end = azimuth_to_point(center, max_radius * 0.96, primary_az);
    cmds.push(Draw2dCommand::Line {
        start: center,
        end: vector_end,
        color: sweep_color,
        width: style.stroke_strong,
        opacity: 0.92,
    });
    cmds.push(Draw2dCommand::Circle {
        center,
        radius: 4.0,
        fill: style.accent,
        stroke: style.border_strong,
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let target_count = state.targets.len().min(MAX_RADAR_TARGETS);
    if target_count == 0 && state.spectrum_bins_norm.is_empty() {
        cmds.push(
            Draw2dCommand::text(
                clamped_rect(center.x - 130.0, center.y - 12.0, 260.0, 24.0),
                String::from(copy_value("empty_radar")),
                13.0,
                style.text_secondary,
            )
            .with_weight(600),
        );
    }
    for target in state.targets.iter().take(target_count) {
        let az = sanitize_azimuth_deg(target.azimuth_deg);
        let r_norm = sanitize_unit(target.normalized_range);
        let pt = azimuth_to_point(center, max_radius * r_norm.max(0.08), az);
        let dot_color = if target.critical {
            style.status_error
        } else {
            style.status_warn
        };
        if target.critical {
            cmds.push(Draw2dCommand::Circle {
                center: pt,
                radius: if detailed { 10.0 } else { 7.5 },
                fill: style.status_error_soft,
                stroke: style.status_error,
                stroke_width: style.stroke_base,
                opacity: 0.78,
            });
        }
        cmds.push(Draw2dCommand::Circle {
            center: pt,
            radius: if detailed { 5.0 } else { 4.0 },
            fill: dot_color,
            stroke: style.text_primary,
            stroke_width: 0.9,
            opacity: 1.0,
        });
        if detailed {
            cmds.push(
                Draw2dCommand::text(
                    clamped_rect(pt.x + 8.0, pt.y - 8.0, 92.0, 16.0),
                    target.label_zh.clone(),
                    10.0,
                    style.text_primary,
                )
                .with_weight(500),
            );
        }
    }

    let legend_y = panel_rect.origin.y + panel_rect.size.y - 24.0;
    push_pill(
        cmds,
        clamped_rect(panel_rect.origin.x + 14.0, legend_y, 96.0, 18.0),
        String::from(COPY_LEGEND_CRITICAL),
        style.status_error_soft,
        style.status_error,
        style.status_error,
        9.5,
        500,
        0.8,
    );
    push_pill(
        cmds,
        clamped_rect(panel_rect.origin.x + 118.0, legend_y, 96.0, 18.0),
        String::from(COPY_LEGEND_TRACKED),
        style.status_warn_soft,
        style.status_warn,
        style.status_warn,
        9.5,
        500,
        0.8,
    );

    target_count
}

fn render_comb_spectrum_panel(
    cmds: &mut Vec<Draw2dCommand>,
    panel_rect: Rect,
    state: &UavHarmonicDoaRadarViewState,
    style: &RadarThemeStyle,
    detailed: bool,
) -> usize {
    cmds.push(Draw2dCommand::RoundedRect {
        rect: panel_rect,
        radii: [8.0; 4],
        fill: style.card_bg,
        stroke: style.border_subtle,
        stroke_width: style.stroke_base,
        opacity: 1.0,
    });
    cmds.push(
        Draw2dCommand::text(
            clamped_rect(
                panel_rect.origin.x + 14.0,
                panel_rect.origin.y + 10.0,
                (panel_rect.size.x - 130.0).max(80.0),
                20.0,
            ),
            String::from(COPY_SPECTRUM_TITLE),
            13.5,
            style.text_primary,
        )
        .with_weight(650),
    );
    push_pill(
        cmds,
        clamped_rect(
            panel_rect.origin.x + panel_rect.size.x - 110.0,
            panel_rect.origin.y + 10.0,
            96.0,
            20.0,
        ),
        String::from(COPY_LEGEND_HARMONIC),
        style.status_error_soft,
        style.status_error,
        style.status_error,
        9.5,
        500,
        0.8,
    );

    let plot_rect = clamped_rect(
        panel_rect.origin.x + 16.0,
        panel_rect.origin.y + 40.0,
        (panel_rect.size.x - 32.0).max(40.0),
        (panel_rect.size.y - 72.0).max(40.0),
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: plot_rect,
        radii: [6.0; 4],
        fill: style.sunken_bg,
        stroke: style.border_subtle,
        stroke_width: style.stroke_base,
        opacity: 1.0,
    });

    for step in 1..4 {
        let gy = plot_rect.origin.y + plot_rect.size.y * (step as f32 / 4.0);
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(plot_rect.origin.x, gy),
            end: Vec2::new(plot_rect.origin.x + plot_rect.size.x, gy),
            color: style.divider,
            width: 0.8,
            opacity: 0.65,
        });
    }

    let thresh_y = plot_rect.origin.y + plot_rect.size.y * 0.25;
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(plot_rect.origin.x, thresh_y),
        end: Vec2::new(plot_rect.origin.x + plot_rect.size.x, thresh_y),
        color: style.status_error,
        width: 1.2,
        opacity: 0.85,
    });

    let bin_count = state.spectrum_bins_norm.len().min(MAX_SPECTRUM_BINS);
    if bin_count == 0 {
        cmds.push(
            Draw2dCommand::text(
                clamped_rect(
                    plot_rect.origin.x + (plot_rect.size.x - 240.0).max(0.0) * 0.5,
                    plot_rect.origin.y + (plot_rect.size.y - 24.0).max(0.0) * 0.5,
                    240.0,
                    24.0,
                ),
                String::from(copy_value("empty_radar")),
                12.5,
                style.text_secondary,
            )
            .with_weight(600),
        );
        return 0;
    }

    let inner_x = plot_rect.origin.x + 6.0;
    let inner_w = (plot_rect.size.x - 12.0).max(16.0);
    let slot_w = inner_w / bin_count as f32;
    let bar_w = (slot_w * 0.72).max(2.0);
    let max_bar_h = (plot_rect.size.y - 12.0).max(16.0);
    let base_y = plot_rect.origin.y + plot_rect.size.y - 6.0;
    let mut env_pts = Vec::with_capacity(bin_count);

    for (idx, raw) in state.spectrum_bins_norm.iter().take(bin_count).enumerate() {
        let norm = sanitize_unit(*raw);
        let bh = (norm * max_bar_h).max(2.0);
        let bx = inner_x + idx as f32 * slot_w + (slot_w - bar_w) * 0.5;
        let by = base_y - bh;
        let (color, opacity) = spectrum_bar_color(norm, style);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: clamped_rect(bx, by, bar_w, bh),
            radii: [2.0; 4],
            fill: color,
            stroke: style.none,
            stroke_width: 0.0,
            opacity,
        });
        env_pts.push(Vec2::new(bx + bar_w * 0.5, by));
    }

    if detailed && env_pts.len() >= 2 {
        cmds.push(Draw2dCommand::Polyline {
            points: env_pts,
            color: style.text_primary,
            width: style.stroke_base,
            closed: false,
            opacity: 0.78,
        });
    }

    let harmonic_markers = usize::from(state.matched_harmonics).min(8);
    for h_idx in 0..harmonic_markers {
        let frac = (h_idx + 1) as f32 / (harmonic_markers + 1) as f32;
        let mx = inner_x + frac * inner_w;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(mx, plot_rect.origin.y + 4.0),
            end: Vec2::new(mx, base_y),
            color: style.status_warn,
            width: 0.9,
            opacity: 0.55,
        });
    }

    bin_count
}

fn render_footer(
    cmds: &mut Vec<Draw2dCommand>,
    width: f32,
    height: f32,
    targets_rendered: usize,
    bins_rendered: usize,
    total_commands: usize,
    style: &RadarThemeStyle,
) {
    let footer_y = (height - 40.0).max(200.0);
    let footer_rect = clamped_rect(12.0, footer_y, (width - 24.0).max(0.0), 28.0);
    let within = total_commands <= UAV_RADAR_MAX_DRAW_COMMANDS;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: footer_rect,
        radii: [6.0; 4],
        fill: style.panel_bg,
        stroke: style.border_subtle,
        stroke_width: style.stroke_base,
        opacity: 1.0,
    });
    let summary = format!(
        "{COPY_FOOTER_TARGETS}: {targets_rendered}  {COPY_FOOTER_BINS}: {bins_rendered}  {COPY_FOOTER_COMMANDS}: {total_commands}/{UAV_RADAR_MAX_DRAW_COMMANDS}"
    );
    cmds.push(
        Draw2dCommand::text(
            clamped_rect(24.0, footer_y + 5.0, (width - 180.0).max(80.0), 18.0),
            summary,
            11.0,
            style.text_secondary,
        )
        .with_weight(500),
    );
    push_pill(
        cmds,
        clamped_rect((width - 140.0).max(24.0), footer_y + 4.0, 116.0, 20.0),
        String::from(if within {
            COPY_FOOTER_BUDGET_OK
        } else {
            COPY_FOOTER_BUDGET_OVER
        }),
        if within {
            style.status_ok_soft
        } else {
            style.status_error_soft
        },
        if within {
            style.status_ok
        } else {
            style.status_error
        },
        if within {
            style.status_ok
        } else {
            style.status_error
        },
        10.0,
        600,
        0.8,
    );
}

pub fn render_uav_harmonic_doa_radar_view(
    state: &UavHarmonicDoaRadarViewState,
    viewport: UavRadarViewport,
    theme: DawThemeId,
) -> (Vec<Draw2dCommand>, UavRadarRenderStats) {
    let style = resolve_theme_style(theme);
    let width = sanitize_finite(viewport.width, 1280.0).max(640.0);
    let height = sanitize_finite(viewport.height, 760.0).max(480.0);
    let mut cmds = Vec::with_capacity(280);

    cmds.push(Draw2dCommand::Rect {
        rect: clamped_rect(0.0, 0.0, width, height),
        fill: style.canvas_bg,
        stroke: style.none,
        stroke_width: 0.0,
        opacity: 1.0,
    });

    render_header(&mut cmds, width, state, &style);
    render_tabs_and_kpis(&mut cmds, width, state, &style);

    let body_y = 186.0;
    let body_h = (height - body_y - 52.0).max(240.0);
    let total_w = (width - 24.0).max(320.0);
    let gap = 12.0;

    let (targets_rendered, bins_rendered) = match state.active_tab {
        UavRadarTab::PolarDoaRadar => {
            let left_w = ((total_w - gap) * 0.56).max(220.0);
            let right_w = (total_w - gap - left_w).max(160.0);
            let left_rect = clamped_rect(12.0, body_y, left_w, body_h);
            let right_rect = clamped_rect(12.0 + left_w + gap, body_y, right_w, body_h);
            let t_cnt = render_polar_radar_panel(&mut cmds, left_rect, state, &style, true);
            let b_cnt = render_comb_spectrum_panel(&mut cmds, right_rect, state, &style, false);
            (t_cnt, b_cnt)
        }
        UavRadarTab::HarmonicCombSpectrum => {
            let left_w = ((total_w - gap) * 0.60).max(240.0);
            let right_w = (total_w - gap - left_w).max(160.0);
            let left_rect = clamped_rect(12.0, body_y, left_w, body_h);
            let right_rect = clamped_rect(12.0 + left_w + gap, body_y, right_w, body_h);
            let b_cnt = render_comb_spectrum_panel(&mut cmds, left_rect, state, &style, true);
            let t_cnt = render_polar_radar_panel(&mut cmds, right_rect, state, &style, false);
            (t_cnt, b_cnt)
        }
    };

    let estimated_total = cmds.len() + 4;
    render_footer(
        &mut cmds,
        width,
        height,
        targets_rendered,
        bins_rendered,
        estimated_total,
        &style,
    );

    let total_commands = cmds.len();
    let stats = UavRadarRenderStats {
        total_commands,
        targets_rendered,
        bins_rendered,
        within_budget: total_commands <= UAV_RADAR_MAX_DRAW_COMMANDS,
    };
    (cmds, stats)
}
