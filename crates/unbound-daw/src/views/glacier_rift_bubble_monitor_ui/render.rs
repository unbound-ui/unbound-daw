use std::f32::consts::TAU;

use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::studio_theme::{DawThemeId, StudioThemeTokens};

use super::copy::{
    COPY_AXIS_EAST, COPY_AXIS_NORTH, COPY_AXIS_SOUTH, COPY_AXIS_WEST, COPY_BAND_BENDING,
    COPY_BAND_STICK_SLIP, COPY_BAND_TENSILE, COPY_BUDGET_OK, COPY_DEFAULT_SITE,
    COPY_DEPTH_SCALE_TITLE, COPY_EMPTY_EVENTS, COPY_FOOTER_HINT, COPY_HYPOCENTER_TAG,
    COPY_METRIC_DEPTH, COPY_METRIC_FLUX, COPY_METRIC_MINNAERT, COPY_METRIC_MW, COPY_METRIC_RADIUS,
    COPY_METRIC_RMS, COPY_PANEL_BUBBLE_BAND, COPY_PANEL_CRYOSEISM_BAND, COPY_PANEL_STATIONS,
    COPY_PEAK_MARKER_PREFIX, COPY_STATUS_BUBBLE, COPY_STATUS_QUIET, COPY_STATUS_TRIGGERED,
    COPY_SUBTITLE, COPY_THEME_DARK, COPY_THEME_HIGH_CONTRAST, COPY_THEME_LIGHT,
    COPY_THEME_WARM_ANALOG, COPY_TITLE, format_depth_m, format_flux, format_minnaert_hz, format_mw,
    format_radius_mm, format_rms_s, format_station_count,
};
use super::state::{
    GlacierRiftMonitorViewModel, GlacierRiftRenderStats, MAX_BUBBLE_SPECTRUM_BINS,
    MAX_CRYOSEISM_SPECTRUM_BINS, MAX_DRAW2D_COMMANDS_W4, MAX_GLACIER_STATIONS_RENDERED,
};

#[inline]
fn none_color() -> Draw2dColor {
    Draw2dColor::Token(Token::NONE)
}

#[inline]
fn safe_f32(value: f32) -> f32 {
    if value.is_finite() { value } else { 0.0 }
}

#[inline]
fn safe_f64_as_f32(value: f64) -> f32 {
    if value.is_finite() { value as f32 } else { 0.0 }
}

#[inline]
fn theme_label_zh(theme: DawThemeId) -> &'static str {
    match theme {
        DawThemeId::Dark => COPY_THEME_DARK,
        DawThemeId::Light => COPY_THEME_LIGHT,
        DawThemeId::WarmAnalog => COPY_THEME_WARM_ANALOG,
        DawThemeId::HighContrast => COPY_THEME_HIGH_CONTRAST,
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct GlacierMonitorLayout {
    root: Rect,
    header: Rect,
    kpi_row: Rect,
    stations_card: Rect,
    cryoseism_card: Rect,
    bubble_card: Rect,
    footer: Rect,
}

impl GlacierMonitorLayout {
    fn compute(width_px: f32, height_px: f32) -> Self {
        let width = safe_f32(width_px).max(860.0);
        let height = safe_f32(height_px).max(580.0);
        let pad = 16.0_f32;
        let gap = 12.0_f32;
        let header_h = 58.0_f32;
        let kpi_h = 64.0_f32;
        let footer_h = 28.0_f32;

        let inner_w = (width - pad * 2.0).max(600.0);
        let root = Rect::new(0.0, 0.0, width, height);
        let header = Rect::new(pad, pad, inner_w, header_h);
        let kpi_row = Rect::new(pad, header.origin.y + header_h + gap, inner_w, kpi_h);
        let footer = Rect::new(pad, height - pad - footer_h, inner_w, footer_h);

        let body_y = kpi_row.origin.y + kpi_h + gap;
        let body_h = (footer.origin.y - gap - body_y).max(260.0);
        let left_w = ((inner_w - gap) * 0.46).round().max(260.0);
        let right_w = (inner_w - gap - left_w).max(280.0);
        let right_x = pad + left_w + gap;
        let half_h = ((body_h - gap) * 0.5).floor().max(120.0);
        let bottom_h = (body_h - gap - half_h).max(120.0);

        let stations_card = Rect::new(pad, body_y, left_w, body_h);
        let cryoseism_card = Rect::new(right_x, body_y, right_w, half_h);
        let bubble_card = Rect::new(right_x, body_y + half_h + gap, right_w, bottom_h);

        Self {
            root,
            header,
            kpi_row,
            stations_card,
            cryoseism_card,
            bubble_card,
            footer,
        }
    }
}

fn push_header(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    model: &GlacierRiftMonitorViewModel,
    tokens: &StudioThemeTokens,
    theme: DawThemeId,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [10.0; 4],
        fill: tokens.surface.card.to_draw2d(),
        stroke: tokens.border.subtle.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let (dot_color, primary_soft, primary_label) = if model.cryoseism_triggered {
        (
            tokens.status.error.to_draw2d(),
            tokens.status.error_soft.to_draw2d(),
            COPY_STATUS_TRIGGERED,
        )
    } else if model.bubble_burst_active {
        (
            tokens.status.warning.to_draw2d(),
            tokens.status.warning_soft.to_draw2d(),
            COPY_STATUS_BUBBLE,
        )
    } else {
        (
            tokens.status.success.to_draw2d(),
            tokens.status.success_soft.to_draw2d(),
            COPY_STATUS_QUIET,
        )
    };

    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(rect.origin.x + 20.0, rect.origin.y + rect.size.y * 0.5),
        radius: 5.5,
        fill: dot_color,
        stroke: none_color(),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 34.0, rect.origin.y + 8.0, 340.0, 20.0),
        COPY_TITLE,
        15.0,
        tokens.text.primary.to_draw2d(),
    ));

    let site_label = if model.site_name_zh.trim().is_empty() {
        COPY_DEFAULT_SITE
    } else {
        model.site_name_zh.as_str()
    };
    let subtitle_line = format!("{site_label} · {COPY_SUBTITLE}");
    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 34.0, rect.origin.y + 31.0, 390.0, 16.0),
        subtitle_line,
        10.5,
        tokens.text.secondary.to_draw2d(),
    ));

    let right_x = rect.origin.x + rect.size.x;
    let pill_h = 26.0_f32;
    let pill_y = rect.origin.y + (rect.size.y - pill_h) * 0.5;

    let theme_rect = Rect::new(right_x - 82.0, pill_y, 68.0, pill_h);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: theme_rect,
        radii: [6.0; 4],
        fill: tokens.surface.panel.to_draw2d(),
        stroke: tokens.border.subtle.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(theme_rect.origin.x + 12.0, pill_y + 5.0, 48.0, 16.0),
        theme_label_zh(theme),
        10.5,
        tokens.text.secondary.to_draw2d(),
    ));

    let station_rect = Rect::new(theme_rect.origin.x - 122.0, pill_y, 112.0, pill_h);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: station_rect,
        radii: [6.0; 4],
        fill: tokens.accent.soft.to_draw2d(),
        stroke: tokens.accent.selection_border.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(station_rect.origin.x + 10.0, pill_y + 5.0, 96.0, 16.0),
        format_station_count(
            model
                .active_station_count
                .min(MAX_GLACIER_STATIONS_RENDERED),
        ),
        10.5,
        tokens.accent.primary.to_draw2d(),
    ));

    let status_rect = Rect::new(station_rect.origin.x - 144.0, pill_y, 134.0, pill_h);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: status_rect,
        radii: [6.0; 4],
        fill: primary_soft,
        stroke: dot_color,
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(status_rect.origin.x + 10.0, pill_y + 5.0, 118.0, 16.0),
        primary_label,
        10.5,
        dot_color,
    ));

    if model.cryoseism_triggered && model.bubble_burst_active {
        let bubble_pill = Rect::new(status_rect.origin.x - 142.0, pill_y, 132.0, pill_h);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: bubble_pill,
            radii: [6.0; 4],
            fill: tokens.status.warning_soft.to_draw2d(),
            stroke: tokens.status.warning.to_draw2d(),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(bubble_pill.origin.x + 10.0, pill_y + 5.0, 116.0, 16.0),
            COPY_STATUS_BUBBLE,
            10.5,
            tokens.status.warning.to_draw2d(),
        ));
    }
}

fn push_kpi_row(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    model: &GlacierRiftMonitorViewModel,
    tokens: &StudioThemeTokens,
) {
    let gap = 10.0_f32;
    let card_w = (rect.size.x - gap * 5.0) / 6.0;

    let mw_color = if model.cryoseism_triggered || model.latest_mw >= 1.5 {
        tokens.status.error.to_draw2d()
    } else if model.latest_mw >= 0.5 {
        tokens.status.warning.to_draw2d()
    } else {
        tokens.lcd.primary_digits.to_draw2d()
    };
    let depth_color = tokens.accent.primary.to_draw2d();
    let rms_color = if model.latest_rms_s > 0.015 {
        tokens.status.warning.to_draw2d()
    } else {
        tokens.status.success.to_draw2d()
    };
    let minnaert_color = if model.bubble_burst_active {
        tokens.status.warning.to_draw2d()
    } else {
        tokens.lcd.primary_digits.to_draw2d()
    };
    let radius_color = tokens.accent.primary.to_draw2d();
    let flux_color = if model.melt_flux_kg_m2_s >= 0.25 {
        tokens.status.error.to_draw2d()
    } else if model.melt_flux_kg_m2_s >= 0.10 {
        tokens.status.warning.to_draw2d()
    } else {
        tokens.status.success.to_draw2d()
    };

    let items = [
        (COPY_METRIC_MW, format_mw(model.latest_mw), mw_color),
        (
            COPY_METRIC_DEPTH,
            format_depth_m(model.latest_depth_m),
            depth_color,
        ),
        (COPY_METRIC_RMS, format_rms_s(model.latest_rms_s), rms_color),
        (
            COPY_METRIC_MINNAERT,
            format_minnaert_hz(model.minnaert_peak_hz),
            minnaert_color,
        ),
        (
            COPY_METRIC_RADIUS,
            format_radius_mm(model.bubble_radius_mm),
            radius_color,
        ),
        (
            COPY_METRIC_FLUX,
            format_flux(model.melt_flux_kg_m2_s),
            flux_color,
        ),
    ];

    for (idx, (label, value, color)) in items.iter().enumerate() {
        let card = Rect::new(
            rect.origin.x + (card_w + gap) * idx as f32,
            rect.origin.y,
            card_w,
            rect.size.y,
        );
        cmds.push(Draw2dCommand::RoundedRect {
            rect: card,
            radii: [8.0; 4],
            fill: tokens.surface.card.to_draw2d(),
            stroke: tokens.border.subtle.to_draw2d(),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(
                card.origin.x + 1.0,
                card.origin.y + 10.0,
                3.0,
                card.size.y - 20.0,
            ),
            radii: [2.0; 4],
            fill: *color,
            stroke: none_color(),
            stroke_width: 0.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                card.origin.x + 12.0,
                card.origin.y + 9.0,
                card.size.x - 18.0,
                16.0,
            ),
            *label,
            10.0,
            tokens.text.secondary.to_draw2d(),
        ));
        cmds.push(Draw2dCommand::text(
            Rect::new(
                card.origin.x + 12.0,
                card.origin.y + 30.0,
                card.size.x - 18.0,
                24.0,
            ),
            value,
            15.5,
            *color,
        ));
    }
}

fn push_stations_panel(
    cmds: &mut Vec<Draw2dCommand>,
    card: Rect,
    model: &GlacierRiftMonitorViewModel,
    tokens: &StudioThemeTokens,
) -> usize {
    cmds.push(Draw2dCommand::RoundedRect {
        rect: card,
        radii: [10.0; 4],
        fill: tokens.surface.card.to_draw2d(),
        stroke: if model.cryoseism_triggered {
            tokens.status.error.to_draw2d()
        } else {
            tokens.border.subtle.to_draw2d()
        },
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(card.origin.x + 16.0, card.origin.y + 12.0, 220.0, 18.0),
        COPY_PANEL_STATIONS,
        13.0,
        tokens.text.primary.to_draw2d(),
    ));

    let depth_bar_w = 54.0_f32;
    let plot_x = card.origin.x + 16.0;
    let plot_y = card.origin.y + 40.0;
    let plot_w = (card.size.x - 44.0 - depth_bar_w).max(160.0);
    let plot_h = (card.size.y - 56.0).max(160.0);
    let plot_rect = Rect::new(plot_x, plot_y, plot_w, plot_h);

    cmds.push(Draw2dCommand::RoundedRect {
        rect: plot_rect,
        radii: [8.0; 4],
        fill: tokens.lcd.background.to_draw2d(),
        stroke: tokens.border.divider.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    if model.is_empty() {
        let box_w = (plot_w - 40.0).clamp(180.0, 280.0);
        let box_h = 36.0_f32;
        let empty_rect = Rect::new(
            plot_rect.origin.x + (plot_w - box_w) * 0.5,
            plot_rect.origin.y + (plot_h - box_h) * 0.5,
            box_w,
            box_h,
        );
        cmds.push(Draw2dCommand::RoundedRect {
            rect: empty_rect,
            radii: [6.0; 4],
            fill: tokens.surface.panel.to_draw2d(),
            stroke: tokens.border.subtle.to_draw2d(),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                empty_rect.origin.x + 14.0,
                empty_rect.origin.y + 10.0,
                empty_rect.size.x - 24.0,
                16.0,
            ),
            COPY_EMPTY_EVENTS,
            11.0,
            tokens.text.secondary.to_draw2d(),
        ));
        return 0;
    }

    let cx = plot_rect.origin.x + plot_w * 0.5;
    let cy = plot_rect.origin.y + plot_h * 0.5;
    let max_r = (plot_w.min(plot_h) * 0.42).max(48.0);

    for ring in 1..=3_usize {
        let r = max_r * (ring as f32 / 3.0);
        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(cx, cy),
            radius: r,
            fill: none_color(),
            stroke: tokens.timeline.grid_beat.with_alpha(130).to_draw2d(),
            stroke_width: 0.9,
            opacity: 1.0,
        });
    }

    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(cx - max_r, cy),
        end: Vec2::new(cx + max_r, cy),
        color: tokens.timeline.grid_bar.with_alpha(140).to_draw2d(),
        width: 0.9,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(cx, cy - max_r),
        end: Vec2::new(cx, cy + max_r),
        color: tokens.timeline.grid_bar.with_alpha(140).to_draw2d(),
        width: 0.9,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(cx - 8.0, cy - max_r - 16.0, 20.0, 14.0),
        COPY_AXIS_NORTH,
        9.5,
        tokens.text.secondary.to_draw2d(),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(cx - 8.0, cy + max_r + 3.0, 20.0, 14.0),
        COPY_AXIS_SOUTH,
        9.5,
        tokens.text.secondary.to_draw2d(),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(cx + max_r + 4.0, cy - 7.0, 20.0, 14.0),
        COPY_AXIS_EAST,
        9.5,
        tokens.text.secondary.to_draw2d(),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(cx - max_r - 18.0, cy - 7.0, 20.0, 14.0),
        COPY_AXIS_WEST,
        9.5,
        tokens.text.secondary.to_draw2d(),
    ));

    let station_count = model
        .active_station_count
        .min(MAX_GLACIER_STATIONS_RENDERED);
    for idx in 0..station_count {
        let ring_factor = if idx % 3 == 0 {
            0.88_f32
        } else if idx % 3 == 1 {
            0.62_f32
        } else {
            0.36_f32
        };
        let angle = (idx as f32 / station_count as f32) * TAU - 0.35;
        let sx = cx + angle.cos() * max_r * ring_factor;
        let sy = cy + angle.sin() * max_r * ring_factor;

        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(sx, sy),
            radius: 5.2,
            fill: tokens.accent.soft.to_draw2d(),
            stroke: tokens.accent.primary.to_draw2d(),
            stroke_width: 1.0,
            opacity: 0.9,
        });
        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(sx, sy),
            radius: 2.4,
            fill: tokens.accent.primary.to_draw2d(),
            stroke: none_color(),
            stroke_width: 0.0,
            opacity: 1.0,
        });
    }

    let mw_norm = ((safe_f64_as_f32(model.latest_mw) + 1.0) / 4.0).clamp(0.08, 0.95);
    let rms_norm = (safe_f64_as_f32(model.latest_rms_s) / 0.025).clamp(0.15, 1.0);
    let hx = cx + (mw_norm - 0.5) * max_r * 0.55;
    let hy = cy - (rms_norm - 0.5) * max_r * 0.45;
    let hypo_color = if model.cryoseism_triggered {
        tokens.status.error.to_draw2d()
    } else {
        tokens.status.warning.to_draw2d()
    };

    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(hx, hy),
        radius: 10.0 + rms_norm * 14.0,
        fill: if model.cryoseism_triggered {
            tokens.status.error_soft.to_draw2d()
        } else {
            tokens.status.warning_soft.to_draw2d()
        },
        stroke: hypo_color,
        stroke_width: 1.2,
        opacity: 0.85,
    });
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(hx - 8.0, hy),
        end: Vec2::new(hx + 8.0, hy),
        color: hypo_color,
        width: 1.5,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(hx, hy - 8.0),
        end: Vec2::new(hx, hy + 8.0),
        color: hypo_color,
        width: 1.5,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(hx, hy),
        radius: 3.5,
        fill: hypo_color,
        stroke: tokens.text.primary.to_draw2d(),
        stroke_width: 0.8,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(hx + 10.0, hy - 8.0, 68.0, 14.0),
        COPY_HYPOCENTER_TAG,
        9.5,
        hypo_color,
    ));

    let gauge_x = plot_rect.origin.x + plot_w + 12.0;
    cmds.push(Draw2dCommand::text(
        Rect::new(gauge_x - 2.0, plot_y, depth_bar_w + 6.0, 14.0),
        COPY_DEPTH_SCALE_TITLE,
        9.5,
        tokens.text.secondary.to_draw2d(),
    ));
    let track_rect = Rect::new(
        gauge_x + 14.0,
        plot_y + 20.0,
        14.0,
        (plot_h - 28.0).max(40.0),
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: track_rect,
        radii: [4.0; 4],
        fill: tokens.acoustic_meter.track_bg.to_draw2d(),
        stroke: tokens.border.subtle.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    let depth_frac = (safe_f64_as_f32(model.latest_depth_m) / 600.0).clamp(0.05, 1.0);
    let fill_h = track_rect.size.y * depth_frac;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(
            track_rect.origin.x + 2.0,
            track_rect.origin.y + 2.0,
            track_rect.size.x - 4.0,
            (fill_h - 4.0).max(4.0),
        ),
        radii: [3.0; 4],
        fill: hypo_color,
        stroke: none_color(),
        stroke_width: 0.0,
        opacity: 0.95,
    });

    station_count
}

fn push_cryoseism_band_panel(
    cmds: &mut Vec<Draw2dCommand>,
    card: Rect,
    model: &GlacierRiftMonitorViewModel,
    tokens: &StudioThemeTokens,
) -> usize {
    cmds.push(Draw2dCommand::RoundedRect {
        rect: card,
        radii: [10.0; 4],
        fill: tokens.surface.card.to_draw2d(),
        stroke: if model.cryoseism_triggered {
            tokens.status.error.to_draw2d()
        } else {
            tokens.border.subtle.to_draw2d()
        },
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(card.origin.x + 16.0, card.origin.y + 10.0, 260.0, 18.0),
        COPY_PANEL_CRYOSEISM_BAND,
        12.5,
        tokens.text.primary.to_draw2d(),
    ));

    let badge_text = if model.cryoseism_triggered {
        COPY_STATUS_TRIGGERED
    } else {
        COPY_STATUS_QUIET
    };
    let badge_color = if model.cryoseism_triggered {
        tokens.status.error.to_draw2d()
    } else {
        tokens.status.success.to_draw2d()
    };
    let badge_soft = if model.cryoseism_triggered {
        tokens.status.error_soft.to_draw2d()
    } else {
        tokens.status.success_soft.to_draw2d()
    };
    let badge_rect = Rect::new(
        card.origin.x + card.size.x - 134.0,
        card.origin.y + 8.0,
        120.0,
        22.0,
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: badge_rect,
        radii: [5.0; 4],
        fill: badge_soft,
        stroke: badge_color,
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            badge_rect.origin.x + 10.0,
            badge_rect.origin.y + 4.0,
            104.0,
            14.0,
        ),
        badge_text,
        9.5,
        badge_color,
    ));

    let plot = Rect::new(
        card.origin.x + 16.0,
        card.origin.y + 36.0,
        card.size.x - 32.0,
        (card.size.y - 60.0).max(56.0),
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: plot,
        radii: [6.0; 4],
        fill: tokens.lcd.background.to_draw2d(),
        stroke: tokens.border.divider.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    for step in 1..4_usize {
        let gy = plot.origin.y + plot.size.y * (step as f32 * 0.25);
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(plot.origin.x + 4.0, gy),
            end: Vec2::new(plot.origin.x + plot.size.x - 4.0, gy),
            color: tokens.timeline.grid_beat.with_alpha(110).to_draw2d(),
            width: 0.8,
            opacity: 1.0,
        });
    }

    let zone_y = plot.origin.y + plot.size.y + 5.0;
    let zone_w = plot.size.x / 3.0;
    for (idx, zone_label) in [COPY_BAND_STICK_SLIP, COPY_BAND_TENSILE, COPY_BAND_BENDING]
        .iter()
        .enumerate()
    {
        cmds.push(Draw2dCommand::text(
            Rect::new(
                plot.origin.x + zone_w * idx as f32 + 4.0,
                zone_y,
                zone_w - 8.0,
                14.0,
            ),
            *zone_label,
            9.5,
            tokens.text.secondary.to_draw2d(),
        ));
    }

    if model.is_empty() {
        return 0;
    }

    let inner_pad = 10.0_f32;
    let usable_w = (plot.size.x - inner_pad * 2.0).max(60.0);
    let slot_w = usable_w / MAX_CRYOSEISM_SPECTRUM_BINS as f32;
    let bar_w = (slot_w - 3.5).max(3.0);
    let max_bar_h = (plot.size.y - 12.0).max(16.0);

    let energy_scale = if model.cryoseism_triggered {
        0.92_f32
    } else {
        0.48_f32
    };
    let mw_boost = ((safe_f64_as_f32(model.latest_mw) + 1.0) * 0.14).clamp(0.0, 0.35);

    for idx in 0..MAX_CRYOSEISM_SPECTRUM_BINS {
        let t = idx as f32 / (MAX_CRYOSEISM_SPECTRUM_BINS - 1) as f32;
        let shape = (1.0 - t * 0.55) * 0.55 + ((idx as f32 * 0.65).sin().abs() * 0.45);
        let norm = (shape * energy_scale + mw_boost * (1.0 - t * 0.5)).clamp(0.06, 0.98);
        let bh = max_bar_h * norm;
        let bx = plot.origin.x + inner_pad + slot_w * idx as f32 + (slot_w - bar_w) * 0.5;
        let by = plot.origin.y + plot.size.y - bh - 4.0;
        let fill = if norm >= 0.78 {
            tokens.acoustic_meter.red.to_draw2d()
        } else if norm >= 0.56 {
            tokens.acoustic_meter.yellow.to_draw2d()
        } else {
            tokens.acoustic_meter.green.to_draw2d()
        };
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(bx, by, bar_w, bh),
            radii: [2.0; 4],
            fill,
            stroke: none_color(),
            stroke_width: 0.0,
            opacity: 0.95,
        });
        if norm >= 0.60 {
            cmds.push(Draw2dCommand::Rect {
                rect: Rect::new(bx, by - 2.0, bar_w, 2.0),
                fill: tokens.acoustic_meter.peak_hold.to_draw2d(),
                stroke: none_color(),
                stroke_width: 0.0,
                opacity: 1.0,
            });
        }
    }

    MAX_CRYOSEISM_SPECTRUM_BINS
}

fn push_bubble_band_panel(
    cmds: &mut Vec<Draw2dCommand>,
    card: Rect,
    model: &GlacierRiftMonitorViewModel,
    tokens: &StudioThemeTokens,
) -> usize {
    cmds.push(Draw2dCommand::RoundedRect {
        rect: card,
        radii: [10.0; 4],
        fill: tokens.surface.card.to_draw2d(),
        stroke: if model.bubble_burst_active {
            tokens.status.warning.to_draw2d()
        } else {
            tokens.border.subtle.to_draw2d()
        },
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(card.origin.x + 16.0, card.origin.y + 10.0, 280.0, 18.0),
        COPY_PANEL_BUBBLE_BAND,
        12.5,
        tokens.text.primary.to_draw2d(),
    ));

    let peak_pill_text = format!(
        "{COPY_PEAK_MARKER_PREFIX} {}",
        format_minnaert_hz(model.minnaert_peak_hz)
    );
    let pill_color = if model.bubble_burst_active {
        tokens.status.warning.to_draw2d()
    } else {
        tokens.accent.primary.to_draw2d()
    };
    let pill_soft = if model.bubble_burst_active {
        tokens.status.warning_soft.to_draw2d()
    } else {
        tokens.accent.soft.to_draw2d()
    };
    let peak_rect = Rect::new(
        card.origin.x + card.size.x - 156.0,
        card.origin.y + 8.0,
        142.0,
        22.0,
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: peak_rect,
        radii: [5.0; 4],
        fill: pill_soft,
        stroke: pill_color,
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            peak_rect.origin.x + 10.0,
            peak_rect.origin.y + 4.0,
            126.0,
            14.0,
        ),
        peak_pill_text,
        9.5,
        pill_color,
    ));

    let plot = Rect::new(
        card.origin.x + 16.0,
        card.origin.y + 36.0,
        card.size.x - 32.0,
        (card.size.y - 52.0).max(56.0),
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: plot,
        radii: [6.0; 4],
        fill: tokens.lcd.background.to_draw2d(),
        stroke: tokens.border.divider.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    for step in 1..4_usize {
        let gy = plot.origin.y + plot.size.y * (step as f32 * 0.25);
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(plot.origin.x + 4.0, gy),
            end: Vec2::new(plot.origin.x + plot.size.x - 4.0, gy),
            color: tokens.timeline.grid_beat.with_alpha(110).to_draw2d(),
            width: 0.8,
            opacity: 1.0,
        });
    }

    if model.is_empty() {
        return 0;
    }

    let inner_pad = 10.0_f32;
    let usable_w = (plot.size.x - inner_pad * 2.0).max(60.0);
    let slot_w = usable_w / MAX_BUBBLE_SPECTRUM_BINS as f32;
    let bar_w = (slot_w - 3.5).max(3.0);
    let max_bar_h = (plot.size.y - 12.0).max(16.0);

    let peak_hz = safe_f32(model.minnaert_peak_hz).clamp(500.0, 15_000.0);
    let peak_norm = ((peak_hz - 500.0) / (15_000.0 - 500.0)).clamp(0.0, 1.0);
    let flux_scale = (0.35 + safe_f64_as_f32(model.melt_flux_kg_m2_s) * 2.0).clamp(0.35, 0.95);
    let burst_boost = if model.bubble_burst_active { 0.18 } else { 0.0 };

    for idx in 0..MAX_BUBBLE_SPECTRUM_BINS {
        let t = idx as f32 / (MAX_BUBBLE_SPECTRUM_BINS - 1) as f32;
        let dist = (t - peak_norm).abs();
        let bell = (-dist * dist * 18.0).exp();
        let norm = (0.14 + bell * flux_scale + burst_boost * bell).clamp(0.06, 0.98);
        let bh = max_bar_h * norm;
        let bx = plot.origin.x + inner_pad + slot_w * idx as f32 + (slot_w - bar_w) * 0.5;
        let by = plot.origin.y + plot.size.y - bh - 4.0;
        let fill = if norm >= 0.78 {
            tokens.status.warning.to_draw2d()
        } else if norm >= 0.52 {
            tokens.accent.primary.to_draw2d()
        } else {
            tokens.acoustic_meter.green.to_draw2d()
        };
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(bx, by, bar_w, bh),
            radii: [2.0; 4],
            fill,
            stroke: none_color(),
            stroke_width: 0.0,
            opacity: 0.94,
        });
        if norm >= 0.62 {
            cmds.push(Draw2dCommand::Rect {
                rect: Rect::new(bx, by - 2.0, bar_w, 2.0),
                fill: tokens.acoustic_meter.peak_hold.to_draw2d(),
                stroke: none_color(),
                stroke_width: 0.0,
                opacity: 1.0,
            });
        }
    }

    let marker_x = plot.origin.x + inner_pad + peak_norm * usable_w;
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(marker_x, plot.origin.y + 4.0),
        end: Vec2::new(marker_x, plot.origin.y + plot.size.y - 4.0),
        color: tokens.status.warning.to_draw2d(),
        width: 1.4,
        opacity: 0.95,
    });

    MAX_BUBBLE_SPECTRUM_BINS
}

fn push_footer(cmds: &mut Vec<Draw2dCommand>, rect: Rect, tokens: &StudioThemeTokens) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [6.0; 4],
        fill: tokens.surface.panel.to_draw2d(),
        stroke: tokens.border.divider.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 12.0,
            rect.origin.y + 6.0,
            rect.size.x - 140.0,
            16.0,
        ),
        COPY_FOOTER_HINT,
        10.0,
        tokens.text.secondary.to_draw2d(),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + rect.size.x - 108.0,
            rect.origin.y + 6.0,
            96.0,
            16.0,
        ),
        COPY_BUDGET_OK,
        10.0,
        tokens.status.success.to_draw2d(),
    ));
}

#[must_use]
pub fn render_glacier_rift_monitor_with_stats(
    model: &GlacierRiftMonitorViewModel,
    width_px: f32,
    height_px: f32,
    theme: DawThemeId,
) -> (Vec<Draw2dCommand>, GlacierRiftRenderStats) {
    let tokens = StudioThemeTokens::for_theme(theme);
    let layout = GlacierMonitorLayout::compute(width_px, height_px);
    let mut commands = Vec::with_capacity(320);

    let bg_start = commands.len();
    commands.push(Draw2dCommand::Rect {
        rect: layout.root,
        fill: tokens.surface.canvas.to_draw2d(),
        stroke: none_color(),
        stroke_width: 0.0,
        opacity: 1.0,
    });
    let background_commands = commands.len() - bg_start;

    let header_start = commands.len();
    push_header(&mut commands, layout.header, model, tokens, theme);
    let header_commands = commands.len() - header_start;

    let kpi_start = commands.len();
    push_kpi_row(&mut commands, layout.kpi_row, model, tokens);
    let kpi_commands = commands.len() - kpi_start;

    let stations_start = commands.len();
    let stations_rendered = push_stations_panel(&mut commands, layout.stations_card, model, tokens);
    let stations_panel_commands = commands.len() - stations_start;

    let cryo_start = commands.len();
    let cryoseism_bars_rendered =
        push_cryoseism_band_panel(&mut commands, layout.cryoseism_card, model, tokens);
    let cryoseism_panel_commands = commands.len() - cryo_start;

    let bubble_start = commands.len();
    let bubble_bars_rendered =
        push_bubble_band_panel(&mut commands, layout.bubble_card, model, tokens);
    let bubble_panel_commands = commands.len() - bubble_start;

    let footer_start = commands.len();
    push_footer(&mut commands, layout.footer, tokens);
    let footer_commands = commands.len() - footer_start;

    let total_commands = commands.len();
    let stats = GlacierRiftRenderStats {
        background_commands,
        header_commands,
        kpi_commands,
        stations_panel_commands,
        cryoseism_panel_commands,
        bubble_panel_commands,
        footer_commands,
        total_commands,
        stations_rendered,
        cryoseism_bars_rendered,
        bubble_bars_rendered,
        within_budget: total_commands <= MAX_DRAW2D_COMMANDS_W4,
    };
    (commands, stats)
}

#[must_use]
pub fn render_glacier_rift_monitor_draw2d_with_theme(
    model: &GlacierRiftMonitorViewModel,
    width_px: f32,
    height_px: f32,
    theme: DawThemeId,
) -> Vec<Draw2dCommand> {
    render_glacier_rift_monitor_with_stats(model, width_px, height_px, theme).0
}

#[must_use]
pub fn render_glacier_rift_monitor_draw2d(
    model: &GlacierRiftMonitorViewModel,
    width_px: f32,
    height_px: f32,
) -> Vec<Draw2dCommand> {
    render_glacier_rift_monitor_draw2d_with_theme(model, width_px, height_px, DawThemeId::Dark)
}
