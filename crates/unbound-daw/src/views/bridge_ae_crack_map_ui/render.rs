use crate::views::studio_theme::{DawThemeId, StudioThemeTokens};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use super::copy::{
    AF_TICKS_ZH, B_TICKS_ZH, COPY_AXIS_AF, COPY_AXIS_B_TIME, COPY_AXIS_B_VAL, COPY_AXIS_RA,
    COPY_BAND_HIGH, COPY_BAND_WATCH, COPY_BOUNDARY_LABEL, COPY_CABLE_LEFT_ANCHOR,
    COPY_CABLE_RIGHT_ANCHOR, COPY_FOOTER_BUDGET_OK, COPY_FOOTER_MEMBER, COPY_FOOTER_POINTS,
    COPY_KPI_B_VALUE, COPY_KPI_SHEAR, COPY_KPI_TENSILE, COPY_KPI_WIRE_BREAK, COPY_RISK_HIGH,
    COPY_RISK_STABLE, COPY_RISK_WATCH, COPY_THEME_DARK, COPY_THEME_HC, COPY_THEME_LIGHT,
    COPY_THEME_WARM, COPY_UNIT_COUNT, COPY_UNIT_PERCENT, RA_TICKS_ZH, SPAN_TICKS_ZH, copy_value,
};
use super::state::{
    BRIDGE_AE_CRACK_MAP_MAX_DRAW_CMDS, CrackFailureModeVm, CrackMapDetailData, CrackMapRenderStats,
    CrackMapViewState, CrackMapViewport, MAX_B_VALUE_POINTS, MAX_CABLE_PINS, MAX_RA_AF_POINTS,
    MAX_SENSOR_MARKERS, build_default_detail_from_state, sanitize_b_value, sanitize_finite_f32,
    sanitize_ratio_f64, sanitize_unit_f32,
};

struct CrackMapThemeStyle {
    stroke_base: f32,
    stroke_strong: f32,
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

fn resolve_theme_style(tokens: &StudioThemeTokens) -> CrackMapThemeStyle {
    let is_hc = tokens.id.is_high_contrast();
    let (stroke_base, stroke_strong, theme_label) = match tokens.id {
        DawThemeId::Dark => (1.0, 1.8, COPY_THEME_DARK),
        DawThemeId::Light => (1.0, 1.8, COPY_THEME_LIGHT),
        DawThemeId::WarmAnalog => (1.1, 1.9, COPY_THEME_WARM),
        DawThemeId::HighContrast => (1.75, 2.6, COPY_THEME_HC),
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
    CrackMapThemeStyle {
        stroke_base,
        stroke_strong,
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

fn risk_badge_style(
    b_value: f64,
    style: &CrackMapThemeStyle,
) -> (&'static str, Draw2dColor, Draw2dColor) {
    if b_value < 1.2 {
        (COPY_RISK_HIGH, style.status_error, style.status_error_soft)
    } else if b_value < 1.8 {
        (COPY_RISK_WATCH, style.status_warn, style.status_warn_soft)
    } else {
        (COPY_RISK_STABLE, style.status_ok, style.status_ok_soft)
    }
}

fn push_pill(
    out: &mut Vec<Draw2dCommand>,
    rect: Rect,
    text: &str,
    fill: Draw2dColor,
    stroke: Draw2dColor,
    stroke_width: f32,
    text_color: Draw2dColor,
    font_size: f32,
) {
    if out.len() + 2 > BRIDGE_AE_CRACK_MAP_MAX_DRAW_CMDS {
        return;
    }
    let radius = (rect.size.y * 0.5).max(4.0);
    out.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [radius; 4],
        fill,
        stroke,
        stroke_width,
        opacity: 1.0,
    });
    out.push(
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
        .with_weight(600),
    );
}

fn push_kpi_card(
    out: &mut Vec<Draw2dCommand>,
    rect: Rect,
    label: &str,
    value: &str,
    unit: &str,
    stripe_color: Draw2dColor,
    style: &CrackMapThemeStyle,
) {
    if out.len() + 5 > BRIDGE_AE_CRACK_MAP_MAX_DRAW_CMDS {
        return;
    }
    out.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [8.0; 4],
        fill: style.card_bg,
        stroke: style.border_subtle,
        stroke_width: style.stroke_base,
        opacity: 1.0,
    });
    out.push(Draw2dCommand::RoundedRect {
        rect: clamped_rect(
            rect.origin.x + 6.0,
            rect.origin.y + 10.0,
            4.0,
            rect.size.y - 20.0,
        ),
        radii: [2.0; 4],
        fill: stripe_color,
        stroke: style.none,
        stroke_width: 0.0,
        opacity: 1.0,
    });
    out.push(
        Draw2dCommand::text(
            clamped_rect(
                rect.origin.x + 18.0,
                rect.origin.y + 10.0,
                rect.size.x - 28.0,
                18.0,
            ),
            label,
            12.0,
            style.text_secondary,
        )
        .with_weight(500),
    );
    out.push(
        Draw2dCommand::text(
            clamped_rect(
                rect.origin.x + 18.0,
                rect.origin.y + 30.0,
                rect.size.x - 70.0,
                32.0,
            ),
            value,
            24.0,
            style.text_primary,
        )
        .with_weight(700),
    );
    out.push(
        Draw2dCommand::text(
            clamped_rect(
                rect.origin.x + rect.size.x - 56.0,
                rect.origin.y + 38.0,
                44.0,
                20.0,
            ),
            unit,
            12.0,
            style.text_secondary,
        )
        .with_weight(500),
    );
}

fn push_ra_af_panel(
    out: &mut Vec<Draw2dCommand>,
    panel: Rect,
    detail: &CrackMapDetailData,
    style: &CrackMapThemeStyle,
    max_points: usize,
) -> usize {
    out.push(Draw2dCommand::RoundedRect {
        rect: panel,
        radii: [10.0; 4],
        fill: style.card_bg,
        stroke: style.border_subtle,
        stroke_width: style.stroke_base,
        opacity: 1.0,
    });
    out.push(
        Draw2dCommand::text(
            clamped_rect(panel.origin.x + 16.0, panel.origin.y + 10.0, 280.0, 22.0),
            copy_value("ra_af_card"),
            15.0,
            style.text_primary,
        )
        .with_weight(600),
    );
    out.push(
        Draw2dCommand::text(
            clamped_rect(
                panel.origin.x + panel.size.x - 160.0,
                panel.origin.y + 12.0,
                144.0,
                18.0,
            ),
            COPY_BOUNDARY_LABEL,
            11.0,
            style.text_secondary,
        )
        .with_weight(500),
    );

    let plot = clamped_rect(
        panel.origin.x + 58.0,
        panel.origin.y + 42.0,
        (panel.size.x - 80.0).max(80.0),
        (panel.size.y - 84.0).max(80.0),
    );
    out.push(Draw2dCommand::RoundedRect {
        rect: plot,
        radii: [6.0; 4],
        fill: style.sunken_bg,
        stroke: style.border_subtle,
        stroke_width: style.stroke_base,
        opacity: 1.0,
    });

    for idx in 0..5usize {
        let frac = idx as f32 / 4.0;
        let gx = plot.origin.x + plot.size.x * frac;
        let gy = plot.origin.y + plot.size.y * (1.0 - frac);
        if idx > 0 && idx < 4 {
            out.push(Draw2dCommand::Line {
                start: Vec2::new(gx, plot.origin.y),
                end: Vec2::new(gx, plot.origin.y + plot.size.y),
                color: style.divider,
                width: style.stroke_base,
                opacity: 0.7,
            });
            out.push(Draw2dCommand::Line {
                start: Vec2::new(plot.origin.x, gy),
                end: Vec2::new(plot.origin.x + plot.size.x, gy),
                color: style.divider,
                width: style.stroke_base,
                opacity: 0.7,
            });
        }
        out.push(
            Draw2dCommand::text(
                clamped_rect(gx - 12.0, plot.origin.y + plot.size.y + 4.0, 24.0, 16.0),
                RA_TICKS_ZH[idx],
                10.0,
                style.text_secondary,
            )
            .with_weight(400),
        );
        out.push(
            Draw2dCommand::text(
                clamped_rect(panel.origin.x + 12.0, gy - 8.0, 38.0, 16.0),
                AF_TICKS_ZH[idx],
                10.0,
                style.text_secondary,
            )
            .with_weight(400),
        );
    }

    out.push(
        Draw2dCommand::text(
            clamped_rect(
                plot.origin.x + plot.size.x * 0.5 - 64.0,
                panel.origin.y + panel.size.y - 22.0,
                128.0,
                18.0,
            ),
            COPY_AXIS_RA,
            11.0,
            style.text_secondary,
        )
        .with_weight(500),
    );
    out.push(
        Draw2dCommand::text(
            clamped_rect(panel.origin.x + 14.0, panel.origin.y + 28.0, 128.0, 14.0),
            COPY_AXIS_AF,
            10.0,
            style.text_secondary,
        )
        .with_weight(500),
    );

    let x_max = 8.0_f32;
    let y_max = 800.0_f32;
    let b_start = Vec2::new(
        plot.origin.x,
        plot.origin.y + plot.size.y * (1.0 - 50.0 / y_max),
    );
    let b_end = Vec2::new(
        plot.origin.x + plot.size.x * (7.5 / x_max),
        plot.origin.y + plot.size.y * (1.0 - 800.0 / y_max),
    );
    out.push(Draw2dCommand::Line {
        start: b_start,
        end: b_end,
        color: style.border_strong,
        width: style.stroke_strong,
        opacity: 0.9,
    });

    let upper_start = Vec2::new(
        plot.origin.x,
        plot.origin.y + plot.size.y * (1.0 - 110.0 / y_max),
    );
    let upper_end = Vec2::new(
        plot.origin.x + plot.size.x * (6.9 / x_max),
        plot.origin.y + plot.size.y * (1.0 - 800.0 / y_max),
    );
    out.push(Draw2dCommand::Line {
        start: upper_start,
        end: upper_end,
        color: style.divider,
        width: style.stroke_base,
        opacity: 0.85,
    });

    let lower_start = Vec2::new(
        plot.origin.x + plot.size.x * (0.2 / x_max),
        plot.origin.y + plot.size.y * (1.0 - 10.0 / y_max),
    );
    let lower_end = Vec2::new(
        plot.origin.x + plot.size.x,
        plot.origin.y + plot.size.y * (1.0 - 790.0 / y_max),
    );
    out.push(Draw2dCommand::Line {
        start: lower_start,
        end: lower_end,
        color: style.divider,
        width: style.stroke_base,
        opacity: 0.85,
    });

    if detail.ra_af_points.is_empty() {
        out.push(
            Draw2dCommand::text(
                clamped_rect(
                    plot.origin.x + plot.size.x * 0.5 - 90.0,
                    plot.origin.y + plot.size.y * 0.5 - 12.0,
                    180.0,
                    24.0,
                ),
                copy_value("empty_hint"),
                14.0,
                style.text_secondary,
            )
            .with_weight(500),
        );
        return 0;
    }

    let limit = detail.ra_af_points.len().min(max_points);
    let mut rendered = 0usize;
    for pt in detail.ra_af_points.iter().take(limit) {
        if out.len() + 1 > BRIDGE_AE_CRACK_MAP_MAX_DRAW_CMDS {
            break;
        }
        let nx = (sanitize_finite_f32(pt.ra_ms_per_v, 0.0) / x_max).clamp(0.02, 0.98);
        let ny = (sanitize_finite_f32(pt.af_khz, 0.0) / y_max).clamp(0.02, 0.98);
        let cx = plot.origin.x + nx * plot.size.x;
        let cy = plot.origin.y + (1.0 - ny) * plot.size.y;
        let (fill, stroke, radius, opacity) = if pt.is_wire_break {
            (style.status_error, style.text_primary, 5.2, 0.96)
        } else {
            match pt.mode {
                CrackFailureModeVm::Tensile => (style.accent, style.none, 3.6, 0.86),
                CrackFailureModeVm::Mixed => (style.status_warn, style.none, 3.6, 0.84),
                CrackFailureModeVm::Shear => (style.status_error, style.none, 3.8, 0.88),
            }
        };
        out.push(Draw2dCommand::Circle {
            center: Vec2::new(cx, cy),
            radius,
            fill,
            stroke,
            stroke_width: if pt.is_wire_break {
                style.stroke_base
            } else {
                0.0
            },
            opacity,
        });
        rendered += 1;
    }
    rendered
}

fn push_b_value_panel(
    out: &mut Vec<Draw2dCommand>,
    panel: Rect,
    detail: &CrackMapDetailData,
    style: &CrackMapThemeStyle,
) -> usize {
    out.push(Draw2dCommand::RoundedRect {
        rect: panel,
        radii: [10.0; 4],
        fill: style.card_bg,
        stroke: style.border_subtle,
        stroke_width: style.stroke_base,
        opacity: 1.0,
    });
    out.push(
        Draw2dCommand::text(
            clamped_rect(panel.origin.x + 16.0, panel.origin.y + 10.0, 260.0, 22.0),
            copy_value("b_value_card"),
            15.0,
            style.text_primary,
        )
        .with_weight(600),
    );
    let plot = clamped_rect(
        panel.origin.x + 52.0,
        panel.origin.y + 42.0,
        (panel.size.x - 74.0).max(80.0),
        (panel.size.y - 84.0).max(80.0),
    );
    out.push(Draw2dCommand::RoundedRect {
        rect: plot,
        radii: [6.0; 4],
        fill: style.sunken_bg,
        stroke: style.border_subtle,
        stroke_width: style.stroke_base,
        opacity: 1.0,
    });

    let b_min = 0.6_f32;
    let b_max = 2.4_f32;
    let y_of = |b: f32| -> f32 {
        let norm = ((b - b_min) / (b_max - b_min)).clamp(0.0, 1.0);
        plot.origin.y + (1.0 - norm) * plot.size.y
    };

    let y_12 = y_of(1.2);
    let y_18 = y_of(1.8);
    out.push(Draw2dCommand::Rect {
        rect: clamped_rect(
            plot.origin.x + 1.0,
            y_12,
            plot.size.x - 2.0,
            (plot.origin.y + plot.size.y - y_12 - 1.0).max(0.0),
        ),
        fill: style.status_error_soft,
        stroke: style.none,
        stroke_width: 0.0,
        opacity: 0.55,
    });
    out.push(Draw2dCommand::Rect {
        rect: clamped_rect(
            plot.origin.x + 1.0,
            y_18,
            plot.size.x - 2.0,
            (y_12 - y_18).max(0.0),
        ),
        fill: style.status_warn_soft,
        stroke: style.none,
        stroke_width: 0.0,
        opacity: 0.45,
    });

    out.push(Draw2dCommand::Line {
        start: Vec2::new(plot.origin.x, y_12),
        end: Vec2::new(plot.origin.x + plot.size.x, y_12),
        color: style.status_error,
        width: style.stroke_base,
        opacity: 0.9,
    });
    out.push(Draw2dCommand::Line {
        start: Vec2::new(plot.origin.x, y_18),
        end: Vec2::new(plot.origin.x + plot.size.x, y_18),
        color: style.status_warn,
        width: style.stroke_base,
        opacity: 0.9,
    });
    out.push(
        Draw2dCommand::text(
            clamped_rect(plot.origin.x + 8.0, y_12 - 16.0, 110.0, 14.0),
            COPY_BAND_HIGH,
            10.0,
            style.status_error,
        )
        .with_weight(500),
    );
    out.push(
        Draw2dCommand::text(
            clamped_rect(plot.origin.x + 8.0, y_18 - 16.0, 110.0, 14.0),
            COPY_BAND_WATCH,
            10.0,
            style.status_warn,
        )
        .with_weight(500),
    );

    let tick_vals = [0.6_f32, 1.2, 1.8, 2.4];
    for idx in 0..4usize {
        let ty = y_of(tick_vals[idx]);
        out.push(
            Draw2dCommand::text(
                clamped_rect(panel.origin.x + 12.0, ty - 8.0, 32.0, 16.0),
                B_TICKS_ZH[idx],
                10.0,
                style.text_secondary,
            )
            .with_weight(400),
        );
    }

    out.push(
        Draw2dCommand::text(
            clamped_rect(
                plot.origin.x + plot.size.x * 0.5 - 32.0,
                panel.origin.y + panel.size.y - 22.0,
                64.0,
                18.0,
            ),
            COPY_AXIS_B_TIME,
            11.0,
            style.text_secondary,
        )
        .with_weight(500),
    );
    out.push(
        Draw2dCommand::text(
            clamped_rect(panel.origin.x + 12.0, panel.origin.y + 28.0, 80.0, 14.0),
            COPY_AXIS_B_VAL,
            10.0,
            style.text_secondary,
        )
        .with_weight(500),
    );

    if detail.b_value_trend.is_empty() {
        out.push(
            Draw2dCommand::text(
                clamped_rect(
                    plot.origin.x + plot.size.x * 0.5 - 90.0,
                    plot.origin.y + plot.size.y * 0.5 - 12.0,
                    180.0,
                    24.0,
                ),
                copy_value("empty_hint"),
                14.0,
                style.text_secondary,
            )
            .with_weight(500),
        );
        return 0;
    }

    let limit = detail.b_value_trend.len().min(MAX_B_VALUE_POINTS);
    let mut poly_pts = Vec::with_capacity(limit);
    for pt in detail.b_value_trend.iter().take(limit) {
        let px = plot.origin.x + sanitize_unit_f32(pt.norm_x) * plot.size.x;
        let py = y_of(sanitize_finite_f32(pt.b_value, 1.5));
        poly_pts.push(Vec2::new(px, py));
    }
    if poly_pts.len() >= 2 && out.len() + 1 <= BRIDGE_AE_CRACK_MAP_MAX_DRAW_CMDS {
        out.push(Draw2dCommand::Polyline {
            points: poly_pts.clone(),
            color: style.accent,
            width: style.stroke_strong,
            closed: false,
            opacity: 1.0,
        });
    }
    let mut rendered = 0usize;
    for pt in &poly_pts {
        if out.len() + 1 > BRIDGE_AE_CRACK_MAP_MAX_DRAW_CMDS {
            break;
        }
        out.push(Draw2dCommand::Circle {
            center: *pt,
            radius: 3.4,
            fill: style.accent,
            stroke: style.card_bg,
            stroke_width: 1.0,
            opacity: 1.0,
        });
        rendered += 1;
    }
    rendered
}

fn push_tdoa_cable_panel(
    out: &mut Vec<Draw2dCommand>,
    panel: Rect,
    detail: &CrackMapDetailData,
    style: &CrackMapThemeStyle,
) -> usize {
    out.push(Draw2dCommand::RoundedRect {
        rect: panel,
        radii: [10.0; 4],
        fill: style.card_bg,
        stroke: style.border_subtle,
        stroke_width: style.stroke_base,
        opacity: 1.0,
    });
    out.push(
        Draw2dCommand::text(
            clamped_rect(panel.origin.x + 16.0, panel.origin.y + 10.0, 260.0, 22.0),
            copy_value("tdoa_card"),
            15.0,
            style.text_primary,
        )
        .with_weight(600),
    );
    out.push(
        Draw2dCommand::text(
            clamped_rect(
                panel.origin.x + 16.0,
                panel.origin.y + panel.size.y - 26.0,
                80.0,
                16.0,
            ),
            COPY_CABLE_LEFT_ANCHOR,
            11.0,
            style.text_secondary,
        )
        .with_weight(500),
    );
    out.push(
        Draw2dCommand::text(
            clamped_rect(
                panel.origin.x + panel.size.x - 96.0,
                panel.origin.y + panel.size.y - 26.0,
                80.0,
                16.0,
            ),
            COPY_CABLE_RIGHT_ANCHOR,
            11.0,
            style.text_secondary,
        )
        .with_weight(500),
    );

    let track_x = panel.origin.x + 48.0;
    let track_w = (panel.size.x - 96.0).max(120.0);
    let track_y = panel.origin.y + panel.size.y * 0.56;

    out.push(Draw2dCommand::RoundedRect {
        rect: clamped_rect(track_x - 10.0, track_y - 16.0, 12.0, 32.0),
        radii: [3.0; 4],
        fill: style.secondary_soft,
        stroke: style.border_strong,
        stroke_width: style.stroke_base,
        opacity: 1.0,
    });
    out.push(Draw2dCommand::RoundedRect {
        rect: clamped_rect(track_x + track_w - 2.0, track_y - 16.0, 12.0, 32.0),
        radii: [3.0; 4],
        fill: style.secondary_soft,
        stroke: style.border_strong,
        stroke_width: style.stroke_base,
        opacity: 1.0,
    });
    out.push(Draw2dCommand::RoundedRect {
        rect: clamped_rect(track_x, track_y - 5.0, track_w, 10.0),
        radii: [5.0; 4],
        fill: style.sunken_bg,
        stroke: style.border_strong,
        stroke_width: style.stroke_base,
        opacity: 1.0,
    });

    for idx in 0..5usize {
        let frac = idx as f32 / 4.0;
        let sx = track_x + frac * track_w;
        out.push(Draw2dCommand::Line {
            start: Vec2::new(sx, track_y + 10.0),
            end: Vec2::new(sx, track_y + 18.0),
            color: style.divider,
            width: style.stroke_base,
            opacity: 0.9,
        });
        out.push(
            Draw2dCommand::text(
                clamped_rect(sx - 20.0, track_y + 22.0, 48.0, 16.0),
                SPAN_TICKS_ZH[idx],
                10.0,
                style.text_secondary,
            )
            .with_weight(400),
        );
    }

    for pos_norm in detail.sensor_positions_norm.iter().take(MAX_SENSOR_MARKERS) {
        if out.len() + 1 > BRIDGE_AE_CRACK_MAP_MAX_DRAW_CMDS {
            break;
        }
        let sx = track_x + sanitize_unit_f32(*pos_norm) * track_w;
        out.push(Draw2dCommand::Circle {
            center: Vec2::new(sx, track_y),
            radius: 4.5,
            fill: style.accent_soft,
            stroke: style.accent,
            stroke_width: 1.5,
            opacity: 1.0,
        });
    }

    if detail.cable_pins.is_empty() {
        out.push(
            Draw2dCommand::text(
                clamped_rect(track_x + track_w * 0.5 - 90.0, track_y - 36.0, 180.0, 20.0),
                copy_value("empty_hint"),
                12.0,
                style.text_secondary,
            )
            .with_weight(500),
        );
        return 0;
    }

    let mut rendered = 0usize;
    for pin in detail.cable_pins.iter().take(MAX_CABLE_PINS) {
        if out.len() + 2 > BRIDGE_AE_CRACK_MAP_MAX_DRAW_CMDS {
            break;
        }
        let px = track_x + sanitize_unit_f32(pin.norm_pos) * track_w;
        let stem_h = 16.0 + sanitize_unit_f32(pin.energy_norm) * 34.0;
        let color = if pin.is_wire_break {
            style.status_error
        } else {
            style.status_warn
        };
        out.push(Draw2dCommand::Line {
            start: Vec2::new(px, track_y - 6.0),
            end: Vec2::new(px, track_y - stem_h),
            color,
            width: if pin.is_wire_break {
                style.stroke_strong
            } else {
                style.stroke_base
            },
            opacity: 0.92,
        });
        out.push(Draw2dCommand::Circle {
            center: Vec2::new(px, track_y - stem_h),
            radius: if pin.is_wire_break { 5.0 } else { 3.5 },
            fill: color,
            stroke: if pin.is_wire_break {
                style.text_primary
            } else {
                style.none
            },
            stroke_width: if pin.is_wire_break { 1.0 } else { 0.0 },
            opacity: 1.0,
        });
        rendered += 1;
    }
    rendered
}

pub fn render_bridge_ae_crack_map_with_data(
    state: &CrackMapViewState,
    tokens: &StudioThemeTokens,
    viewport: CrackMapViewport,
    detail: &CrackMapDetailData,
    out: &mut Vec<Draw2dCommand>,
) -> CrackMapRenderStats {
    let start_len = out.len();
    let style = resolve_theme_style(tokens);
    let w = sanitize_finite_f32(viewport.width, 1280.0).max(640.0);
    let h = sanitize_finite_f32(viewport.height, 760.0).max(480.0);

    out.push(Draw2dCommand::Rect {
        rect: clamped_rect(0.0, 0.0, w, h),
        fill: style.canvas_bg,
        stroke: style.none,
        stroke_width: 0.0,
        opacity: 1.0,
    });

    let pad = 16.0_f32;
    let header_h = 64.0_f32;
    let header_rect = clamped_rect(pad, pad, w - pad * 2.0, header_h);
    out.push(Draw2dCommand::RoundedRect {
        rect: header_rect,
        radii: [10.0; 4],
        fill: style.panel_bg,
        stroke: style.border_subtle,
        stroke_width: style.stroke_base,
        opacity: 1.0,
    });
    out.push(
        Draw2dCommand::text(
            clamped_rect(
                header_rect.origin.x + 18.0,
                header_rect.origin.y + 10.0,
                420.0,
                26.0,
            ),
            copy_value("title"),
            19.0,
            style.text_primary,
        )
        .with_weight(700),
    );
    out.push(
        Draw2dCommand::text(
            clamped_rect(
                header_rect.origin.x + 18.0,
                header_rect.origin.y + 38.0,
                520.0,
                18.0,
            ),
            copy_value("subtitle"),
            12.0,
            style.text_secondary,
        )
        .with_weight(400),
    );

    let b_val = sanitize_b_value(state.b_value);
    let (risk_text, risk_fg, risk_bg) = risk_badge_style(b_val, &style);
    push_pill(
        out,
        clamped_rect(
            header_rect.origin.x + header_rect.size.x - 108.0,
            header_rect.origin.y + 18.0,
            92.0,
            28.0,
        ),
        risk_text,
        risk_bg,
        risk_fg,
        style.stroke_base,
        risk_fg,
        12.0,
    );
    push_pill(
        out,
        clamped_rect(
            header_rect.origin.x + header_rect.size.x - 208.0,
            header_rect.origin.y + 18.0,
            90.0,
            28.0,
        ),
        style.theme_label,
        style.secondary_soft,
        style.border_subtle,
        style.stroke_base,
        style.text_primary,
        12.0,
    );
    if !state.selected_member.is_empty() {
        push_pill(
            out,
            clamped_rect(
                header_rect.origin.x + header_rect.size.x - 360.0,
                header_rect.origin.y + 18.0,
                142.0,
                28.0,
            ),
            &state.selected_member,
            style.accent_soft,
            style.accent,
            style.stroke_base,
            style.accent,
            12.0,
        );
    }

    let kpi_y = header_rect.origin.y + header_h + 12.0;
    let kpi_h = 72.0_f32;
    let gap = 12.0_f32;
    let kpi_w = ((w - pad * 2.0 - gap * 3.0) / 4.0).max(120.0);
    let tensile_pct = format!("{:.1}", sanitize_ratio_f64(state.tensile_ratio) * 100.0);
    let shear_pct = format!("{:.1}", sanitize_ratio_f64(state.shear_ratio) * 100.0);
    let b_str = format!("{b_val:.2}");
    let break_str = format!("{}", state.wire_break_count);

    push_kpi_card(
        out,
        clamped_rect(pad, kpi_y, kpi_w, kpi_h),
        COPY_KPI_B_VALUE,
        &b_str,
        "",
        risk_fg,
        &style,
    );
    push_kpi_card(
        out,
        clamped_rect(pad + (kpi_w + gap), kpi_y, kpi_w, kpi_h),
        COPY_KPI_TENSILE,
        &tensile_pct,
        COPY_UNIT_PERCENT,
        style.accent,
        &style,
    );
    push_kpi_card(
        out,
        clamped_rect(pad + (kpi_w + gap) * 2.0, kpi_y, kpi_w, kpi_h),
        COPY_KPI_SHEAR,
        &shear_pct,
        COPY_UNIT_PERCENT,
        style.status_warn,
        &style,
    );
    push_kpi_card(
        out,
        clamped_rect(pad + (kpi_w + gap) * 3.0, kpi_y, kpi_w, kpi_h),
        COPY_KPI_WIRE_BREAK,
        &break_str,
        COPY_UNIT_COUNT,
        style.status_error,
        &style,
    );

    let footer_h = 36.0_f32;
    let content_y = kpi_y + kpi_h + 12.0;
    let avail_h = (h - content_y - footer_h - pad - 12.0).max(260.0);
    let tdoa_h = 160.0_f32.min(avail_h * 0.34);
    let top_h = (avail_h - tdoa_h - 12.0).max(160.0);

    let left_w = ((w - pad * 2.0 - gap) * 0.56).max(320.0);
    let right_w = (w - pad * 2.0 - gap - left_w).max(240.0);

    let ra_af_panel = clamped_rect(pad, content_y, left_w, top_h);
    let b_panel = clamped_rect(pad + left_w + gap, content_y, right_w, top_h);
    let tdoa_panel = clamped_rect(pad, content_y + top_h + 12.0, w - pad * 2.0, tdoa_h);

    let reserved_for_others = 180usize;
    let ra_af_budget = BRIDGE_AE_CRACK_MAP_MAX_DRAW_CMDS
        .saturating_sub(out.len() + reserved_for_others)
        .min(MAX_RA_AF_POINTS);

    let points_rendered = push_ra_af_panel(out, ra_af_panel, detail, &style, ra_af_budget);
    let trend_points_rendered = push_b_value_panel(out, b_panel, detail, &style);
    let cable_pins_rendered = push_tdoa_cable_panel(out, tdoa_panel, detail, &style);

    let footer_y = h - pad - footer_h;
    let footer_rect = clamped_rect(pad, footer_y, w - pad * 2.0, footer_h);
    out.push(Draw2dCommand::RoundedRect {
        rect: footer_rect,
        radii: [8.0; 4],
        fill: style.panel_bg,
        stroke: style.border_subtle,
        stroke_width: style.stroke_base,
        opacity: 1.0,
    });

    let member_text = format!(
        "{}：{}  |  {}：{}",
        COPY_FOOTER_MEMBER, state.selected_member, COPY_FOOTER_POINTS, state.point_count
    );
    out.push(
        Draw2dCommand::text(
            clamped_rect(
                footer_rect.origin.x + 16.0,
                footer_rect.origin.y + 8.0,
                420.0,
                20.0,
            ),
            member_text,
            12.0,
            style.text_secondary,
        )
        .with_weight(500),
    );

    let legend_items = [
        (copy_value("mode_tensile"), style.accent),
        (copy_value("mode_mixed"), style.status_warn),
        (copy_value("mode_shear"), style.status_error),
        (copy_value("wire_break"), style.status_error),
    ];
    let mut lx = footer_rect.origin.x + footer_rect.size.x - 500.0;
    for (idx, (label, dot_color)) in legend_items.iter().enumerate() {
        if out.len() + 2 > BRIDGE_AE_CRACK_MAP_MAX_DRAW_CMDS {
            break;
        }
        out.push(Draw2dCommand::Circle {
            center: Vec2::new(lx + 6.0, footer_rect.origin.y + footer_h * 0.5),
            radius: if idx == 3 { 4.8 } else { 4.0 },
            fill: *dot_color,
            stroke: if idx == 3 {
                style.text_primary
            } else {
                style.none
            },
            stroke_width: if idx == 3 { 1.0 } else { 0.0 },
            opacity: 1.0,
        });
        out.push(
            Draw2dCommand::text(
                clamped_rect(lx + 16.0, footer_rect.origin.y + 8.0, 82.0, 20.0),
                *label,
                11.0,
                style.text_secondary,
            )
            .with_weight(500),
        );
        lx += 96.0;
    }

    if out.len() + 1 <= BRIDGE_AE_CRACK_MAP_MAX_DRAW_CMDS {
        out.push(
            Draw2dCommand::text(
                clamped_rect(
                    footer_rect.origin.x + footer_rect.size.x - 104.0,
                    footer_rect.origin.y + 8.0,
                    90.0,
                    20.0,
                ),
                COPY_FOOTER_BUDGET_OK,
                11.0,
                style.status_ok,
            )
            .with_weight(600),
        );
    }

    let total_commands = out.len().saturating_sub(start_len);
    let within_budget = total_commands <= BRIDGE_AE_CRACK_MAP_MAX_DRAW_CMDS;
    debug_assert!(within_budget);
    CrackMapRenderStats {
        total_commands,
        points_rendered,
        trend_points_rendered,
        cable_pins_rendered,
        within_budget,
    }
}

pub fn render_bridge_ae_crack_map(
    state: &CrackMapViewState,
    tokens: &StudioThemeTokens,
    out: &mut Vec<Draw2dCommand>,
) {
    let transparent = Draw2dColor::Token(Token::NONE);
    let _ = transparent;
    let detail = build_default_detail_from_state(state);
    let _ = render_bridge_ae_crack_map_with_data(
        state,
        tokens,
        CrackMapViewport::default(),
        &detail,
        out,
    );
    debug_assert!(out.len() <= BRIDGE_AE_CRACK_MAP_MAX_DRAW_CMDS);
}
