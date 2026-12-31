use std::f32::consts::PI;

use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::studio_theme::{DawThemeId, StudioThemeTokens};

use super::copy::{
    COPY_ANGLE_180, COPY_ANGLE_NEG_90, COPY_ANGLE_POS_90, COPY_ANGLE_ZERO, COPY_BADGE_PRECURSOR,
    COPY_BADGE_STABLE, COPY_BADGE_TRIP_LOCK, COPY_BAND_HUMMING, COPY_BAND_RUMBLE,
    COPY_BAND_SCREECH, COPY_BUDGET_OK, COPY_EMPTY_TELEMETRY, COPY_EMPTY_UNIT, COPY_FOOTER_HINT,
    COPY_METRIC_BROADBAND_RMS, COPY_METRIC_GROWTH_RATE, COPY_METRIC_PHASE_LAG,
    COPY_METRIC_RAYLEIGH_INDEX, COPY_MODE_OK, COPY_MODE_WARN, COPY_MODES_SECTION, COPY_PANEL_TITLE,
    COPY_TAB_MODAL_SPECTRUM, COPY_TAB_RAYLEIGH_POLAR, COPY_THEME_DARK, COPY_THEME_HIGH_CONTRAST,
    COPY_THEME_LIGHT, COPY_THEME_WARM_ANALOG, COPY_ZONE_DAMPING, COPY_ZONE_DRIVING, format_deg,
    format_growth_rate, format_hz, format_kpa, format_signed_index,
};
use super::state::{
    COMBUSTOR_MODAL_MAX_DRAW_COMMANDS, CombustorModalLcoViewState, CombustorModalRenderStats,
    CombustorModalTab, CombustorModalViewport, MAX_SPECTRUM_BINS_RENDERED,
    MAX_TRACKED_MODES_RENDERED,
};

#[inline]
fn none_color() -> Draw2dColor {
    Draw2dColor::Token(Token::NONE)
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

#[inline]
fn safe_f32(value: f32) -> f32 {
    if value.is_finite() { value } else { 0.0 }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct ModalViewLayout {
    root: Rect,
    header: Rect,
    kpi_row: Rect,
    spectrum_card: Rect,
    polar_card: Rect,
    modes_card: Rect,
    footer: Rect,
}

impl ModalViewLayout {
    fn compute(viewport: CombustorModalViewport) -> Self {
        let width = safe_f32(viewport.width).max(760.0);
        let height = safe_f32(viewport.height).max(520.0);
        let pad = 16.0_f32;
        let gap = 12.0_f32;
        let header_h = 54.0_f32;
        let kpi_h = 66.0_f32;
        let modes_h = 168.0_f32;
        let footer_h = 28.0_f32;

        let inner_w = (width - pad * 2.0).max(480.0);
        let root = Rect::new(0.0, 0.0, width, height);
        let header = Rect::new(pad, pad, inner_w, header_h);
        let kpi_row = Rect::new(pad, header.origin.y + header_h + gap, inner_w, kpi_h);
        let footer = Rect::new(pad, height - pad - footer_h, inner_w, footer_h);
        let modes_card = Rect::new(pad, footer.origin.y - gap - modes_h, inner_w, modes_h);

        let body_y = kpi_row.origin.y + kpi_h + gap;
        let body_h = (modes_card.origin.y - gap - body_y).max(180.0);
        let spec_w = ((inner_w - gap) * 0.60).round();
        let polar_w = (inner_w - gap - spec_w).max(240.0);
        let spectrum_card = Rect::new(pad, body_y, spec_w, body_h);
        let polar_card = Rect::new(pad + spec_w + gap, body_y, polar_w, body_h);

        Self {
            root,
            header,
            kpi_row,
            spectrum_card,
            polar_card,
            modes_card,
            footer,
        }
    }
}

fn push_header(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    state: &CombustorModalLcoViewState,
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

    let (status_fill, status_soft, badge_text) = if state.trip_alert_active {
        (
            tokens.status.error.to_draw2d(),
            tokens.status.error_soft.to_draw2d(),
            COPY_BADGE_TRIP_LOCK,
        )
    } else if state.precursor_alert_active {
        (
            tokens.status.warning.to_draw2d(),
            tokens.status.warning_soft.to_draw2d(),
            COPY_BADGE_PRECURSOR,
        )
    } else {
        (
            tokens.status.success.to_draw2d(),
            tokens.status.success_soft.to_draw2d(),
            COPY_BADGE_STABLE,
        )
    };

    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(rect.origin.x + 20.0, rect.origin.y + rect.size.y * 0.5),
        radius: 5.5,
        fill: status_fill,
        stroke: none_color(),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 34.0, rect.origin.y + 9.0, 320.0, 20.0),
        COPY_PANEL_TITLE,
        15.0,
        tokens.text.primary.to_draw2d(),
    ));

    let subtitle = if state.unit_name_zh.trim().is_empty() {
        COPY_EMPTY_UNIT
    } else {
        state.unit_name_zh.as_str()
    };
    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 34.0, rect.origin.y + 30.0, 320.0, 16.0),
        subtitle,
        10.5,
        tokens.text.secondary.to_draw2d(),
    ));

    let right_x = rect.origin.x + rect.size.x;
    let pill_h = 26.0_f32;
    let pill_y = rect.origin.y + (rect.size.y - pill_h) * 0.5;

    let theme_rect = Rect::new(right_x - 84.0, pill_y, 70.0, pill_h);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: theme_rect,
        radii: [6.0; 4],
        fill: tokens.surface.panel.to_draw2d(),
        stroke: tokens.border.subtle.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(theme_rect.origin.x + 12.0, pill_y + 5.0, 50.0, 16.0),
        theme_label_zh(theme),
        10.5,
        tokens.text.secondary.to_draw2d(),
    ));

    let badge_rect = Rect::new(theme_rect.origin.x - 144.0, pill_y, 134.0, pill_h);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: badge_rect,
        radii: [6.0; 4],
        fill: status_soft,
        stroke: status_fill,
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(badge_rect.origin.x + 12.0, pill_y + 5.0, 114.0, 16.0),
        badge_text,
        10.5,
        status_fill,
    ));

    let tab2_rect = Rect::new(badge_rect.origin.x - 144.0, pill_y, 132.0, pill_h);
    let tab1_rect = Rect::new(tab2_rect.origin.x - 134.0, pill_y, 126.0, pill_h);
    let tabs = [
        (
            tab1_rect,
            COPY_TAB_MODAL_SPECTRUM,
            state.active_tab == CombustorModalTab::ModalSpectrum,
        ),
        (
            tab2_rect,
            COPY_TAB_RAYLEIGH_POLAR,
            state.active_tab == CombustorModalTab::RayleighPolar,
        ),
    ];
    for (tab_rect, label, active) in tabs {
        cmds.push(Draw2dCommand::RoundedRect {
            rect: tab_rect,
            radii: [6.0; 4],
            fill: if active {
                tokens.accent.soft.to_draw2d()
            } else {
                tokens.surface.panel.to_draw2d()
            },
            stroke: if active {
                tokens.accent.selection_border.to_draw2d()
            } else {
                tokens.border.subtle.to_draw2d()
            },
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                tab_rect.origin.x + 12.0,
                pill_y + 5.0,
                tab_rect.size.x - 18.0,
                16.0,
            ),
            label,
            10.5,
            if active {
                tokens.accent.primary.to_draw2d()
            } else {
                tokens.text.secondary.to_draw2d()
            },
        ));
    }
}

fn push_kpi_row(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    state: &CombustorModalLcoViewState,
    tokens: &StudioThemeTokens,
) {
    let gap = 12.0_f32;
    let card_w = (rect.size.x - gap * 3.0) * 0.25;
    let pressure_color = if state.trip_alert_active {
        tokens.status.error.to_draw2d()
    } else if state.precursor_alert_active {
        tokens.status.warning.to_draw2d()
    } else {
        tokens.lcd.primary_digits.to_draw2d()
    };
    let rayleigh_color = if state.global_rayleigh_index > 0.35 {
        tokens.status.error.to_draw2d()
    } else if state.global_rayleigh_index > 0.0 {
        tokens.status.warning.to_draw2d()
    } else {
        tokens.status.success.to_draw2d()
    };
    let phase_color = if state.dominant_phase_lag_deg.abs() < 90.0 {
        tokens.status.warning.to_draw2d()
    } else {
        tokens.status.success.to_draw2d()
    };
    let growth_color = if state.lco_growth_rate_per_s >= 1.5 {
        tokens.status.error.to_draw2d()
    } else if state.lco_growth_rate_per_s > 0.2 {
        tokens.status.warning.to_draw2d()
    } else {
        tokens.accent.primary.to_draw2d()
    };

    let items = [
        (
            COPY_METRIC_BROADBAND_RMS,
            format_kpa(state.broadband_pressure_kpa_rms),
            pressure_color,
        ),
        (
            COPY_METRIC_RAYLEIGH_INDEX,
            format_signed_index(state.global_rayleigh_index),
            rayleigh_color,
        ),
        (
            COPY_METRIC_PHASE_LAG,
            format_deg(state.dominant_phase_lag_deg),
            phase_color,
        ),
        (
            COPY_METRIC_GROWTH_RATE,
            format_growth_rate(state.lco_growth_rate_per_s),
            growth_color,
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
                card.origin.x + 14.0,
                card.origin.y + 10.0,
                card.size.x - 24.0,
                16.0,
            ),
            label,
            10.5,
            tokens.text.secondary.to_draw2d(),
        ));
        cmds.push(Draw2dCommand::text(
            Rect::new(
                card.origin.x + 14.0,
                card.origin.y + 30.0,
                card.size.x - 24.0,
                26.0,
            ),
            value,
            18.0,
            *color,
        ));
    }
}

fn push_spectrum_panel(
    cmds: &mut Vec<Draw2dCommand>,
    card: Rect,
    state: &CombustorModalLcoViewState,
    tokens: &StudioThemeTokens,
) -> usize {
    let active = state.active_tab == CombustorModalTab::ModalSpectrum;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: card,
        radii: [10.0; 4],
        fill: tokens.surface.card.to_draw2d(),
        stroke: if active {
            tokens.accent.selection_border.to_draw2d()
        } else {
            tokens.border.subtle.to_draw2d()
        },
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(card.origin.x + 16.0, card.origin.y + 12.0, 240.0, 18.0),
        COPY_TAB_MODAL_SPECTRUM,
        13.0,
        tokens.text.primary.to_draw2d(),
    ));

    let band_labels = [COPY_BAND_RUMBLE, COPY_BAND_HUMMING, COPY_BAND_SCREECH];
    let plot = Rect::new(
        card.origin.x + 20.0,
        card.origin.y + 42.0,
        (card.size.x - 40.0).max(160.0),
        (card.size.y - 76.0).max(90.0),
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
        let frac = step as f32 * 0.25;
        let gy = plot.origin.y + plot.size.y * (1.0 - frac);
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(plot.origin.x, gy),
            end: Vec2::new(plot.origin.x + plot.size.x, gy),
            color: tokens.timeline.grid_beat.with_alpha(120).to_draw2d(),
            width: 0.8,
            opacity: 1.0,
        });
    }

    let warn_y = plot.origin.y + plot.size.y * 0.28;
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(plot.origin.x, warn_y),
        end: Vec2::new(plot.origin.x + plot.size.x, warn_y),
        color: tokens.status.warning.to_draw2d(),
        width: 1.0,
        opacity: 0.85,
    });

    let div_positions = [0.25_f32, 0.625_f32];
    for pos in div_positions {
        let gx = plot.origin.x + plot.size.x * pos;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(gx, plot.origin.y),
            end: Vec2::new(gx, plot.origin.y + plot.size.y),
            color: tokens.timeline.grid_bar.with_alpha(110).to_draw2d(),
            width: 0.8,
            opacity: 1.0,
        });
    }

    let band_centers = [0.125_f32, 0.4375_f32, 0.8125_f32];
    for (idx, center_frac) in band_centers.iter().enumerate() {
        let lx = plot.origin.x + plot.size.x * *center_frac - 28.0;
        cmds.push(Draw2dCommand::text(
            Rect::new(lx, plot.origin.y + plot.size.y + 8.0, 68.0, 16.0),
            band_labels[idx],
            10.0,
            tokens.text.secondary.to_draw2d(),
        ));
    }

    if state.spectrum_bins_norm.is_empty() {
        let empty_box = Rect::new(
            plot.origin.x + (plot.size.x - 320.0).max(0.0) * 0.5,
            plot.origin.y + plot.size.y * 0.5 - 16.0,
            320.0_f32.min(plot.size.x - 16.0),
            32.0,
        );
        cmds.push(Draw2dCommand::RoundedRect {
            rect: empty_box,
            radii: [6.0; 4],
            fill: tokens.surface.overlay.to_draw2d(),
            stroke: tokens.border.subtle.to_draw2d(),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                empty_box.origin.x + 16.0,
                empty_box.origin.y + 8.0,
                empty_box.size.x - 24.0,
                16.0,
            ),
            COPY_EMPTY_TELEMETRY,
            11.0,
            tokens.text.secondary.to_draw2d(),
        ));
        return 0;
    }

    let bar_count = state
        .spectrum_bins_norm
        .len()
        .min(MAX_SPECTRUM_BINS_RENDERED);
    let inner_pad = 10.0_f32;
    let usable_w = (plot.size.x - inner_pad * 2.0).max(64.0);
    let slot_w = usable_w / bar_count as f32;
    let bar_w = (slot_w - 4.0).max(3.0);
    let max_bar_h = (plot.size.y - 16.0).max(20.0);

    for idx in 0..bar_count {
        let norm = safe_f32(state.spectrum_bins_norm[idx]).clamp(0.02, 1.0);
        let bh = max_bar_h * norm;
        let bx = plot.origin.x + inner_pad + slot_w * idx as f32 + (slot_w - bar_w) * 0.5;
        let by = plot.origin.y + plot.size.y - bh - 4.0;
        let fill = if norm >= 0.78 {
            tokens.acoustic_meter.red.to_draw2d()
        } else if norm >= 0.55 {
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
        if norm >= 0.55 {
            cmds.push(Draw2dCommand::Rect {
                rect: Rect::new(bx, by - 2.0, bar_w, 2.0),
                fill: tokens.acoustic_meter.peak_hold.to_draw2d(),
                stroke: none_color(),
                stroke_width: 0.0,
                opacity: 1.0,
            });
        }
    }

    bar_count
}

fn push_polar_panel(
    cmds: &mut Vec<Draw2dCommand>,
    card: Rect,
    state: &CombustorModalLcoViewState,
    tokens: &StudioThemeTokens,
) {
    let active = state.active_tab == CombustorModalTab::RayleighPolar;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: card,
        radii: [10.0; 4],
        fill: tokens.surface.card.to_draw2d(),
        stroke: if active {
            tokens.accent.selection_border.to_draw2d()
        } else {
            tokens.border.subtle.to_draw2d()
        },
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(card.origin.x + 16.0, card.origin.y + 12.0, 220.0, 18.0),
        COPY_TAB_RAYLEIGH_POLAR,
        13.0,
        tokens.text.primary.to_draw2d(),
    ));

    let cx = card.origin.x + card.size.x * 0.5;
    let cy = card.origin.y + 42.0 + (card.size.y - 84.0) * 0.5;
    let max_r = ((card.size.x - 86.0).min(card.size.y - 108.0) * 0.5).max(48.0);

    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(cx, cy),
        radius: max_r,
        fill: tokens.lcd.background.to_draw2d(),
        stroke: tokens.border.strong.to_draw2d(),
        stroke_width: 1.2,
        opacity: 1.0,
    });
    for ring_idx in 1..4_usize {
        let frac = ring_idx as f32 * 0.25;
        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(cx, cy),
            radius: max_r * frac,
            fill: none_color(),
            stroke: tokens.timeline.grid_beat.with_alpha(140).to_draw2d(),
            stroke_width: 0.8,
            opacity: 1.0,
        });
    }

    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(cx, cy - max_r),
        end: Vec2::new(cx, cy + max_r),
        color: tokens.status.warning.to_draw2d(),
        width: 1.4,
        opacity: 0.9,
    });
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(cx - max_r, cy),
        end: Vec2::new(cx + max_r, cy),
        color: tokens.timeline.grid_bar.with_alpha(150).to_draw2d(),
        width: 0.9,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(cx + max_r + 6.0, cy - 8.0, 44.0, 16.0),
        COPY_ANGLE_ZERO,
        9.5,
        tokens.text.secondary.to_draw2d(),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(cx - max_r - 58.0, cy - 8.0, 56.0, 16.0),
        COPY_ANGLE_180,
        9.5,
        tokens.text.secondary.to_draw2d(),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(cx - 26.0, cy - max_r - 18.0, 62.0, 16.0),
        COPY_ANGLE_POS_90,
        9.5,
        tokens.text.secondary.to_draw2d(),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(cx - 26.0, cy + max_r + 4.0, 62.0, 16.0),
        COPY_ANGLE_NEG_90,
        9.5,
        tokens.text.secondary.to_draw2d(),
    ));

    let modes_to_plot = state.tracked_modes.len().min(MAX_TRACKED_MODES_RENDERED);
    for mode in state.tracked_modes.iter().take(modes_to_plot) {
        let angle_rad = safe_f32(mode.phase_lag_deg).clamp(-180.0, 180.0) * (PI / 180.0);
        let mag = safe_f32(mode.rayleigh_index).abs().clamp(0.12, 0.96);
        let px = cx + angle_rad.cos() * max_r * mag;
        let py = cy - angle_rad.sin() * max_r * mag;
        let dot_color = if mode.over_warn_limit {
            tokens.status.error.to_draw2d()
        } else if mode.rayleigh_index > 0.0 {
            tokens.status.warning.to_draw2d()
        } else {
            tokens.status.success.to_draw2d()
        };
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(cx, cy),
            end: Vec2::new(px, py),
            color: dot_color,
            width: 1.5,
            opacity: 0.75,
        });
        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(px, py),
            radius: if mode.over_warn_limit { 6.0 } else { 4.5 },
            fill: dot_color,
            stroke: tokens.text.primary.to_draw2d(),
            stroke_width: 0.9,
            opacity: 1.0,
        });
    }

    if !state.is_empty() {
        let global_rad = safe_f32(state.dominant_phase_lag_deg).clamp(-180.0, 180.0) * (PI / 180.0);
        let global_mag = safe_f32(state.global_rayleigh_index).abs().clamp(0.1, 0.98);
        let gx = cx + global_rad.cos() * max_r * global_mag;
        let gy = cy - global_rad.sin() * max_r * global_mag;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(cx, cy),
            end: Vec2::new(gx, gy),
            color: tokens.accent.primary.to_draw2d(),
            width: 2.2,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(gx, gy),
            radius: 7.0,
            fill: tokens.accent.primary.to_draw2d(),
            stroke: tokens.text.primary.to_draw2d(),
            stroke_width: 1.2,
            opacity: 1.0,
        });
    }

    let legend_y = card.origin.y + card.size.y - 26.0;
    let damp_rect = Rect::new(card.origin.x + 18.0, legend_y, 124.0, 18.0);
    let drive_rect = Rect::new(card.origin.x + card.size.x - 142.0, legend_y, 124.0, 18.0);
    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(damp_rect.origin.x + 6.0, legend_y + 8.0),
        radius: 4.0,
        fill: tokens.status.success.to_draw2d(),
        stroke: none_color(),
        stroke_width: 0.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(damp_rect.origin.x + 16.0, legend_y + 1.0, 108.0, 16.0),
        COPY_ZONE_DAMPING,
        10.0,
        tokens.text.secondary.to_draw2d(),
    ));
    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(drive_rect.origin.x + 6.0, legend_y + 8.0),
        radius: 4.0,
        fill: tokens.status.error.to_draw2d(),
        stroke: none_color(),
        stroke_width: 0.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(drive_rect.origin.x + 16.0, legend_y + 1.0, 108.0, 16.0),
        COPY_ZONE_DRIVING,
        10.0,
        tokens.text.secondary.to_draw2d(),
    ));
}

fn push_modes_panel(
    cmds: &mut Vec<Draw2dCommand>,
    card: Rect,
    state: &CombustorModalLcoViewState,
    tokens: &StudioThemeTokens,
) -> usize {
    cmds.push(Draw2dCommand::RoundedRect {
        rect: card,
        radii: [10.0; 4],
        fill: tokens.surface.card.to_draw2d(),
        stroke: tokens.border.subtle.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(card.origin.x + 16.0, card.origin.y + 10.0, 260.0, 18.0),
        COPY_MODES_SECTION,
        12.5,
        tokens.text.primary.to_draw2d(),
    ));

    if state.tracked_modes.is_empty() {
        cmds.push(Draw2dCommand::text(
            Rect::new(
                card.origin.x + 16.0,
                card.origin.y + 68.0,
                card.size.x - 32.0,
                20.0,
            ),
            COPY_EMPTY_TELEMETRY,
            11.5,
            tokens.text.secondary.to_draw2d(),
        ));
        return 0;
    }

    let rendered = state.tracked_modes.len().min(MAX_TRACKED_MODES_RENDERED);
    let cols = 4_usize;
    let gap = 10.0_f32;
    let inner_x = card.origin.x + 16.0;
    let inner_y = card.origin.y + 34.0;
    let cell_w = (card.size.x - 32.0 - gap * (cols as f32 - 1.0)) / cols as f32;
    let cell_h = (card.size.y - 46.0 - gap) * 0.5;

    for (idx, mode) in state.tracked_modes.iter().take(rendered).enumerate() {
        let col = idx % cols;
        let row = idx / cols;
        let box_rect = Rect::new(
            inner_x + (cell_w + gap) * col as f32,
            inner_y + (cell_h + gap) * row as f32,
            cell_w,
            cell_h,
        );
        let accent = if mode.over_warn_limit {
            tokens.status.error.to_draw2d()
        } else if mode.rayleigh_index > 0.0 {
            tokens.status.warning.to_draw2d()
        } else {
            tokens.status.success.to_draw2d()
        };
        let badge_text = if mode.over_warn_limit {
            COPY_MODE_WARN
        } else {
            COPY_MODE_OK
        };
        cmds.push(Draw2dCommand::RoundedRect {
            rect: box_rect,
            radii: [6.0; 4],
            fill: tokens.surface.panel.to_draw2d(),
            stroke: if mode.over_warn_limit {
                accent
            } else {
                tokens.border.divider.to_draw2d()
            },
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                box_rect.origin.x + 10.0,
                box_rect.origin.y + 7.0,
                cell_w - 78.0,
                16.0,
            ),
            &mode.label_zh,
            10.5,
            tokens.text.primary.to_draw2d(),
        ));
        cmds.push(Draw2dCommand::text(
            Rect::new(
                box_rect.origin.x + cell_w - 64.0,
                box_rect.origin.y + 7.0,
                56.0,
                16.0,
            ),
            badge_text,
            9.5,
            accent,
        ));
        let detail = format!(
            "{}  {}  {}",
            format_hz(mode.eigenfrequency_hz),
            format_kpa(mode.pressure_kpa_rms),
            format_signed_index(mode.rayleigh_index)
        );
        cmds.push(Draw2dCommand::text(
            Rect::new(
                box_rect.origin.x + 10.0,
                box_rect.origin.y + 25.0,
                cell_w - 20.0,
                14.0,
            ),
            &detail,
            9.5,
            tokens.text.secondary.to_draw2d(),
        ));
        let bar_bg = Rect::new(
            box_rect.origin.x + 10.0,
            box_rect.origin.y + cell_h - 12.0,
            cell_w - 20.0,
            5.0,
        );
        let fill_frac = (safe_f32(mode.pressure_kpa_rms) / 12.0).clamp(0.05, 1.0);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: bar_bg,
            radii: [2.0; 4],
            fill: tokens.acoustic_meter.track_bg.to_draw2d(),
            stroke: none_color(),
            stroke_width: 0.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(
                bar_bg.origin.x,
                bar_bg.origin.y,
                bar_bg.size.x * fill_frac,
                bar_bg.size.y,
            ),
            radii: [2.0; 4],
            fill: accent,
            stroke: none_color(),
            stroke_width: 0.0,
            opacity: 1.0,
        });
    }

    rendered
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
            rect.size.x - 160.0,
            16.0,
        ),
        COPY_FOOTER_HINT,
        10.0,
        tokens.text.secondary.to_draw2d(),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + rect.size.x - 110.0,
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
pub fn render_combustor_modal_lco_view(
    state: &CombustorModalLcoViewState,
    viewport: CombustorModalViewport,
    theme: DawThemeId,
) -> (Vec<Draw2dCommand>, CombustorModalRenderStats) {
    let tokens = StudioThemeTokens::for_theme(theme);
    let layout = ModalViewLayout::compute(viewport);
    let mut commands = Vec::with_capacity(320);

    commands.push(Draw2dCommand::Rect {
        rect: layout.root,
        fill: tokens.surface.canvas.to_draw2d(),
        stroke: none_color(),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    push_header(&mut commands, layout.header, state, tokens, theme);
    push_kpi_row(&mut commands, layout.kpi_row, state, tokens);
    let spectrum_bars_rendered =
        push_spectrum_panel(&mut commands, layout.spectrum_card, state, tokens);
    push_polar_panel(&mut commands, layout.polar_card, state, tokens);
    let modes_rendered = push_modes_panel(&mut commands, layout.modes_card, state, tokens);
    push_footer(&mut commands, layout.footer, tokens);

    let total_commands = commands.len();
    let stats = CombustorModalRenderStats {
        total_commands,
        spectrum_bars_rendered,
        modes_rendered,
        within_budget: total_commands <= COMBUSTOR_MODAL_MAX_DRAW_COMMANDS,
    };
    (commands, stats)
}
