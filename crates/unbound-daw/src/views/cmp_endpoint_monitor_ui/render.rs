use std::f32::consts::{FRAC_PI_2, TAU};

use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::studio_theme::{DawThemeId, StudioThemeTokens};

use super::copy::{
    COPY_BADGE_SCRATCH_ALERT, COPY_BADGE_SCRATCH_CLEAR, COPY_BAND_BARRIER_MID,
    COPY_BAND_FRICTION_LOW, COPY_BAND_SCRATCH_HIGH, COPY_BAND_STICK_SLIP, COPY_BUDGET_OK,
    COPY_DEFAULT_CHAMBER_NAME, COPY_EMPTY_TELEMETRY, COPY_ENDPOINT_THRESHOLD_LABEL,
    COPY_FOOTER_HINT, COPY_LAYER_BARRIER_TAN, COPY_LAYER_COPPER_BULK, COPY_LAYER_ILD,
    COPY_LAYER_STI_OXIDE, COPY_LAYER_TUNGSTEN_PLUG, COPY_LEGEND_OVERPOLISH, COPY_LEGEND_SCRATCH,
    COPY_LEGEND_STEADY, COPY_LEGEND_TRANSITION, COPY_METRIC_ENDPOINT_CONFIDENCE,
    COPY_METRIC_HF_LF_RATIO, COPY_METRIC_OVERPOLISH_COUNTDOWN, COPY_METRIC_SCRATCH_RISK,
    COPY_OVERPOLISH_BAR_LABEL, COPY_PAD_WEAR_SUMMARY_LABEL, COPY_PANEL_TITLE,
    COPY_SCRATCH_THRESHOLD_LABEL, COPY_STATE_ABORTED, COPY_STATE_ENDPOINT_REACHED,
    COPY_STATE_OVERPOLISH_WINDOW, COPY_STATE_RAMP_UP, COPY_STATE_STEADY_POLISH,
    COPY_STATE_TRANSITION_APPROACHING, COPY_SUBTITLE, COPY_TAB_ENDPOINT_TRAJECTORY,
    COPY_TAB_SCRATCH_SPECTRUM, COPY_THEME_DARK, COPY_THEME_HIGH_CONTRAST, COPY_THEME_LIGHT,
    COPY_THEME_WARM_ANALOG, COPY_TREND_STRIP_TITLE, COPY_WAFER_CENTER_LABEL, format_confidence_pct,
    format_hf_lf_ratio, format_overpolish_countdown_ms, format_pad_wear_pct,
    format_scratch_burst_count, format_scratch_risk, format_zone_count,
};
use super::state::{
    CMP_MONITOR_MAX_DRAW_COMMANDS, CmpEndpointDisplayState, CmpEndpointMonitorViewState,
    CmpLayerDisplayKind, CmpMonitorRenderStats, CmpMonitorTab, CmpMonitorViewport,
    MAX_ENDPOINT_TREND_POINTS_RENDERED, MAX_SPECTRUM_BARS_RENDERED, MAX_WAFER_ZONES_RENDERED,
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
fn clamp_unit(value: f32) -> f32 {
    safe_f32(value).clamp(0.0, 1.0)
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
fn layer_label_zh(layer: CmpLayerDisplayKind) -> &'static str {
    match layer {
        CmpLayerDisplayKind::CopperBulk => COPY_LAYER_COPPER_BULK,
        CmpLayerDisplayKind::BarrierTaN => COPY_LAYER_BARRIER_TAN,
        CmpLayerDisplayKind::ShallowTrenchOxide => COPY_LAYER_STI_OXIDE,
        CmpLayerDisplayKind::InterLayerDielectric => COPY_LAYER_ILD,
        CmpLayerDisplayKind::TungstenPlug => COPY_LAYER_TUNGSTEN_PLUG,
    }
}

fn endpoint_state_palette(
    state: CmpEndpointDisplayState,
    tokens: &StudioThemeTokens,
) -> (Draw2dColor, Draw2dColor, &'static str) {
    match state {
        CmpEndpointDisplayState::Aborted => (
            tokens.status.error.to_draw2d(),
            tokens.status.error_soft.to_draw2d(),
            COPY_STATE_ABORTED,
        ),
        CmpEndpointDisplayState::OverpolishWindow => (
            tokens.status.warning.to_draw2d(),
            tokens.status.warning_soft.to_draw2d(),
            COPY_STATE_OVERPOLISH_WINDOW,
        ),
        CmpEndpointDisplayState::EndpointReached => (
            tokens.accent.primary.to_draw2d(),
            tokens.accent.soft.to_draw2d(),
            COPY_STATE_ENDPOINT_REACHED,
        ),
        CmpEndpointDisplayState::TransitionApproaching => (
            tokens.acoustic_meter.yellow.to_draw2d(),
            tokens.status.warning_soft.to_draw2d(),
            COPY_STATE_TRANSITION_APPROACHING,
        ),
        CmpEndpointDisplayState::SteadyPolish => (
            tokens.status.success.to_draw2d(),
            tokens.status.success_soft.to_draw2d(),
            COPY_STATE_STEADY_POLISH,
        ),
        CmpEndpointDisplayState::RampUp => (
            tokens.text.secondary.to_draw2d(),
            tokens.surface.panel.to_draw2d(),
            COPY_STATE_RAMP_UP,
        ),
    }
}

fn friction_heat_color(norm: f32, tokens: &StudioThemeTokens) -> Draw2dColor {
    if norm >= 0.80 {
        tokens.status.error.to_draw2d()
    } else if norm >= 0.58 {
        tokens.status.warning.to_draw2d()
    } else if norm >= 0.34 {
        tokens.acoustic_meter.yellow.to_draw2d()
    } else {
        tokens.acoustic_meter.green.to_draw2d()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct CmpMonitorLayout {
    root: Rect,
    header: Rect,
    tab_bar: Rect,
    kpi_row: Rect,
    endpoint_card: Rect,
    spectrum_card: Rect,
    footer: Rect,
}

impl CmpMonitorLayout {
    fn compute(viewport: CmpMonitorViewport, active_tab: CmpMonitorTab) -> Self {
        let width = safe_f32(viewport.width).max(880.0);
        let height = safe_f32(viewport.height).max(600.0);
        let pad = 16.0_f32;
        let gap = 12.0_f32;
        let header_h = 58.0_f32;
        let tab_h = 38.0_f32;
        let kpi_h = 74.0_f32;
        let footer_h = 28.0_f32;

        let inner_w = (width - pad * 2.0).max(640.0);
        let root = Rect::new(0.0, 0.0, width, height);
        let header = Rect::new(pad, pad, inner_w, header_h);
        let tab_bar = Rect::new(pad, header.origin.y + header_h + gap, inner_w, tab_h);
        let kpi_row = Rect::new(pad, tab_bar.origin.y + tab_h + gap, inner_w, kpi_h);
        let footer = Rect::new(pad, height - pad - footer_h, inner_w, footer_h);

        let body_y = kpi_row.origin.y + kpi_h + gap;
        let body_h = (footer.origin.y - gap - body_y).max(260.0);
        let left_ratio = match active_tab {
            CmpMonitorTab::EndpointTrajectory => 0.52_f32,
            CmpMonitorTab::ScratchSpectrum => 0.44_f32,
        };
        let left_w = ((inner_w - gap) * left_ratio).round().max(280.0);
        let right_w = (inner_w - gap - left_w).max(280.0);
        let right_x = pad + left_w + gap;

        let endpoint_card = Rect::new(pad, body_y, left_w, body_h);
        let spectrum_card = Rect::new(right_x, body_y, right_w, body_h);

        Self {
            root,
            header,
            tab_bar,
            kpi_row,
            endpoint_card,
            spectrum_card,
            footer,
        }
    }
}

fn push_header(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    state: &CmpEndpointMonitorViewState,
    tokens: &StudioThemeTokens,
    theme: DawThemeId,
) {
    let (ep_color, ep_soft, ep_label) = endpoint_state_palette(state.endpoint_state, tokens);

    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [10.0; 4],
        fill: tokens.surface.card.to_draw2d(),
        stroke: tokens.border.subtle.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(rect.origin.x + 20.0, rect.origin.y + rect.size.y * 0.5),
        radius: 5.5,
        fill: ep_color,
        stroke: none_color(),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 34.0, rect.origin.y + 8.0, 380.0, 20.0),
        COPY_PANEL_TITLE,
        15.0,
        tokens.text.primary.to_draw2d(),
    ));

    let chamber_name = if state.tool_chamber_name_zh.trim().is_empty() {
        COPY_DEFAULT_CHAMBER_NAME
    } else {
        state.tool_chamber_name_zh.as_str()
    };
    let layer_name = layer_label_zh(state.layer_kind);
    let subtitle = format!("{chamber_name} · {layer_name} · {COPY_SUBTITLE}");
    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 34.0, rect.origin.y + 31.0, 480.0, 16.0),
        subtitle,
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

    let (scratch_color, scratch_soft, scratch_text) = if state.scratch_alert_active {
        (
            tokens.status.error.to_draw2d(),
            tokens.status.error_soft.to_draw2d(),
            COPY_BADGE_SCRATCH_ALERT,
        )
    } else {
        (
            tokens.status.success.to_draw2d(),
            tokens.status.success_soft.to_draw2d(),
            COPY_BADGE_SCRATCH_CLEAR,
        )
    };
    let scratch_rect = Rect::new(theme_rect.origin.x - 144.0, pill_y, 134.0, pill_h);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: scratch_rect,
        radii: [6.0; 4],
        fill: scratch_soft,
        stroke: scratch_color,
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(scratch_rect.origin.x + 10.0, pill_y + 5.0, 118.0, 16.0),
        scratch_text,
        10.5,
        scratch_color,
    ));

    let ep_rect = Rect::new(scratch_rect.origin.x - 134.0, pill_y, 124.0, pill_h);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: ep_rect,
        radii: [6.0; 4],
        fill: ep_soft,
        stroke: ep_color,
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(ep_rect.origin.x + 10.0, pill_y + 5.0, 108.0, 16.0),
        ep_label,
        10.5,
        ep_color,
    ));
}

fn push_tab_bar(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    active_tab: CmpMonitorTab,
    tokens: &StudioThemeTokens,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [8.0; 4],
        fill: tokens.surface.panel.to_draw2d(),
        stroke: tokens.border.subtle.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let tabs = [
        (
            CmpMonitorTab::EndpointTrajectory,
            COPY_TAB_ENDPOINT_TRAJECTORY,
        ),
        (CmpMonitorTab::ScratchSpectrum, COPY_TAB_SCRATCH_SPECTRUM),
    ];
    let tab_w = 188.0_f32;
    let tab_h = rect.size.y - 8.0;
    let tab_y = rect.origin.y + 4.0;

    for (idx, (tab_id, label)) in tabs.iter().enumerate() {
        let is_active = *tab_id == active_tab;
        let tab_x = rect.origin.x + 6.0 + (tab_w + 8.0) * idx as f32;
        let tab_rect = Rect::new(tab_x, tab_y, tab_w, tab_h);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: tab_rect,
            radii: [6.0; 4],
            fill: if is_active {
                tokens.accent.soft.to_draw2d()
            } else {
                tokens.surface.card.to_draw2d()
            },
            stroke: if is_active {
                tokens.accent.selection_border.to_draw2d()
            } else {
                tokens.border.divider.to_draw2d()
            },
            stroke_width: 1.0,
            opacity: 1.0,
        });
        if is_active {
            cmds.push(Draw2dCommand::Rect {
                rect: Rect::new(
                    tab_rect.origin.x + 12.0,
                    tab_rect.origin.y + tab_rect.size.y - 2.5,
                    tab_rect.size.x - 24.0,
                    2.5,
                ),
                fill: tokens.accent.primary.to_draw2d(),
                stroke: none_color(),
                stroke_width: 0.0,
                opacity: 1.0,
            });
        }
        cmds.push(Draw2dCommand::text(
            Rect::new(tab_rect.origin.x + 14.0, tab_y + 7.0, tab_w - 24.0, 16.0),
            *label,
            11.0,
            if is_active {
                tokens.accent.primary.to_draw2d()
            } else {
                tokens.text.secondary.to_draw2d()
            },
        ));
    }

    let legend_items = [
        (COPY_LEGEND_STEADY, tokens.status.success.to_draw2d()),
        (
            COPY_LEGEND_TRANSITION,
            tokens.acoustic_meter.yellow.to_draw2d(),
        ),
        (COPY_LEGEND_OVERPOLISH, tokens.status.warning.to_draw2d()),
        (COPY_LEGEND_SCRATCH, tokens.status.error.to_draw2d()),
    ];
    let mut cursor_x = rect.origin.x + rect.size.x - 12.0;
    let cy = rect.origin.y + rect.size.y * 0.5;
    for (label, color) in legend_items.iter().rev() {
        let item_w = 96.0_f32;
        cursor_x -= item_w;
        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(cursor_x + 6.0, cy),
            radius: 4.0,
            fill: *color,
            stroke: none_color(),
            stroke_width: 0.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(cursor_x + 14.0, cy - 7.0, item_w - 16.0, 14.0),
            *label,
            9.5,
            tokens.text.secondary.to_draw2d(),
        ));
    }
}

fn push_kpi_row(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    state: &CmpEndpointMonitorViewState,
    tokens: &StudioThemeTokens,
) {
    let gap = 12.0_f32;
    let card_w = (rect.size.x - gap * 3.0) / 4.0;

    let confidence = safe_f32(state.endpoint_confidence_pct).clamp(0.0, 100.0);
    let remaining_ms = state.overpolish_remaining_ms();
    let overpolish_frac = if state.overpolish_limit_ms > 0 {
        (state.overpolish_elapsed_ms as f32 / state.overpolish_limit_ms as f32).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let ratio = safe_f32(state.hf_lf_band_ratio).max(0.0);
    let scratch_risk = safe_f32(state.scratch_risk_score).clamp(0.0, 100.0);

    let conf_color = if confidence >= 85.0 {
        tokens.accent.primary.to_draw2d()
    } else if confidence >= 55.0 {
        tokens.acoustic_meter.yellow.to_draw2d()
    } else {
        tokens.status.success.to_draw2d()
    };

    let overpolish_color = if overpolish_frac >= 0.90 {
        tokens.status.error.to_draw2d()
    } else if overpolish_frac >= 0.60 {
        tokens.status.warning.to_draw2d()
    } else {
        tokens.lcd.primary_digits.to_draw2d()
    };

    let ratio_color = if ratio >= 3.2 {
        tokens.status.warning.to_draw2d()
    } else if ratio >= 1.8 {
        tokens.acoustic_meter.yellow.to_draw2d()
    } else {
        tokens.status.success.to_draw2d()
    };

    let scratch_color = if state.scratch_alert_active || scratch_risk >= 70.0 {
        tokens.status.error.to_draw2d()
    } else if scratch_risk >= 40.0 {
        tokens.status.warning.to_draw2d()
    } else {
        tokens.status.success.to_draw2d()
    };

    let cards = [
        (
            COPY_METRIC_ENDPOINT_CONFIDENCE,
            format_confidence_pct(confidence),
            conf_color,
            confidence / 100.0,
        ),
        (
            COPY_METRIC_OVERPOLISH_COUNTDOWN,
            format_overpolish_countdown_ms(remaining_ms),
            overpolish_color,
            overpolish_frac,
        ),
        (
            COPY_METRIC_HF_LF_RATIO,
            format_hf_lf_ratio(ratio),
            ratio_color,
            (ratio / 5.0).clamp(0.0, 1.0),
        ),
        (
            COPY_METRIC_SCRATCH_RISK,
            format_scratch_risk(scratch_risk),
            scratch_color,
            scratch_risk / 100.0,
        ),
    ];

    for (idx, (label, value, color, frac)) in cards.iter().enumerate() {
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
                3.5,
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
                card.origin.y + 8.0,
                card.size.x - 24.0,
                16.0,
            ),
            *label,
            10.5,
            tokens.text.secondary.to_draw2d(),
        ));
        cmds.push(Draw2dCommand::text(
            Rect::new(
                card.origin.x + 14.0,
                card.origin.y + 27.0,
                card.size.x - 24.0,
                24.0,
            ),
            value,
            16.5,
            *color,
        ));

        let bar_rect = Rect::new(
            card.origin.x + 14.0,
            card.origin.y + card.size.y - 13.0,
            card.size.x - 28.0,
            5.0,
        );
        cmds.push(Draw2dCommand::RoundedRect {
            rect: bar_rect,
            radii: [2.5; 4],
            fill: tokens.acoustic_meter.track_bg.to_draw2d(),
            stroke: none_color(),
            stroke_width: 0.0,
            opacity: 1.0,
        });
        let fill_w = (bar_rect.size.x * *frac).max(0.0);
        if fill_w >= 2.0 {
            cmds.push(Draw2dCommand::RoundedRect {
                rect: Rect::new(
                    bar_rect.origin.x,
                    bar_rect.origin.y,
                    fill_w,
                    bar_rect.size.y,
                ),
                radii: [2.5; 4],
                fill: *color,
                stroke: none_color(),
                stroke_width: 0.0,
                opacity: 0.95,
            });
        }
    }
}

fn push_empty_notice(cmds: &mut Vec<Draw2dCommand>, plot: Rect, tokens: &StudioThemeTokens) {
    let box_w = (plot.size.x - 40.0).clamp(200.0, 320.0);
    let box_h = 38.0_f32;
    let empty_rect = Rect::new(
        plot.origin.x + (plot.size.x - box_w) * 0.5,
        plot.origin.y + (plot.size.y - box_h) * 0.5,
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
            empty_rect.origin.y + 11.0,
            empty_rect.size.x - 24.0,
            16.0,
        ),
        COPY_EMPTY_TELEMETRY,
        11.0,
        tokens.text.secondary.to_draw2d(),
    ));
}

fn push_endpoint_and_wafer_panel(
    cmds: &mut Vec<Draw2dCommand>,
    card: Rect,
    state: &CmpEndpointMonitorViewState,
    tokens: &StudioThemeTokens,
) -> (usize, usize) {
    let is_focused = state.active_tab == CmpMonitorTab::EndpointTrajectory;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: card,
        radii: [10.0; 4],
        fill: tokens.surface.card.to_draw2d(),
        stroke: if is_focused {
            tokens.accent.selection_border.to_draw2d()
        } else {
            tokens.border.subtle.to_draw2d()
        },
        stroke_width: if is_focused { 1.4 } else { 1.0 },
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(card.origin.x + 16.0, card.origin.y + 12.0, 240.0, 18.0),
        COPY_TAB_ENDPOINT_TRAJECTORY,
        13.0,
        tokens.text.primary.to_draw2d(),
    ));

    let zones_count = state
        .wafer_zone_friction_norm
        .len()
        .min(MAX_WAFER_ZONES_RENDERED);
    let badge_rect = Rect::new(
        card.origin.x + card.size.x - 134.0,
        card.origin.y + 9.0,
        118.0,
        22.0,
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: badge_rect,
        radii: [5.0; 4],
        fill: tokens.accent.soft.to_draw2d(),
        stroke: tokens.accent.selection_border.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            badge_rect.origin.x + 10.0,
            badge_rect.origin.y + 4.0,
            102.0,
            14.0,
        ),
        format_zone_count(zones_count),
        9.5,
        tokens.accent.primary.to_draw2d(),
    ));

    let trend_h = 132.0_f32;
    let wafer_h = (card.size.y - 54.0 - trend_h - 10.0).max(120.0);
    let wafer_plot = Rect::new(
        card.origin.x + 16.0,
        card.origin.y + 40.0,
        card.size.x - 32.0,
        wafer_h,
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: wafer_plot,
        radii: [8.0; 4],
        fill: tokens.lcd.background.to_draw2d(),
        stroke: tokens.border.divider.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let trend_rect = Rect::new(
        card.origin.x + 16.0,
        wafer_plot.origin.y + wafer_plot.size.y + 10.0,
        card.size.x - 32.0,
        trend_h,
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: trend_rect,
        radii: [8.0; 4],
        fill: tokens.surface.panel.to_draw2d(),
        stroke: tokens.border.divider.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    if zones_count == 0 && state.ae_rms_trend_norm.is_empty() {
        push_empty_notice(cmds, wafer_plot, tokens);
        return (0, 0);
    }

    if zones_count > 0 {
        let cx = wafer_plot.origin.x + wafer_plot.size.x * 0.5;
        let cy = wafer_plot.origin.y + wafer_plot.size.y * 0.5;
        let outer_r = (wafer_plot.size.x.min(wafer_plot.size.y) * 0.42).max(46.0);
        let mid_r = outer_r * 0.72;
        let inner_r = outer_r * 0.44;

        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(cx, cy),
            radius: outer_r,
            fill: none_color(),
            stroke: tokens.border.strong.to_draw2d(),
            stroke_width: 1.6,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(cx, cy),
            radius: mid_r,
            fill: none_color(),
            stroke: tokens.timeline.grid_beat.with_alpha(150).to_draw2d(),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(cx, cy),
            radius: inner_r,
            fill: tokens.surface.panel.to_draw2d(),
            stroke: tokens.border.subtle.to_draw2d(),
            stroke_width: 1.0,
            opacity: 0.94,
        });

        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(cx - outer_r - 6.0, cy),
            end: Vec2::new(cx + outer_r + 6.0, cy),
            color: tokens.timeline.grid_bar.with_alpha(120).to_draw2d(),
            width: 0.8,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(cx, cy - outer_r - 6.0),
            end: Vec2::new(cx, cy + outer_r + 6.0),
            color: tokens.timeline.grid_bar.with_alpha(120).to_draw2d(),
            width: 0.8,
            opacity: 1.0,
        });

        for (idx, raw_heat) in state
            .wafer_zone_friction_norm
            .iter()
            .take(zones_count)
            .enumerate()
        {
            let heat = clamp_unit(*raw_heat);
            let color = friction_heat_color(heat, tokens);
            let angle = (idx as f32 / zones_count as f32) * TAU - FRAC_PI_2;
            let cos_a = angle.cos();
            let sin_a = angle.sin();
            let r_start = inner_r + 3.0;
            let r_end = inner_r + 4.0 + (outer_r - inner_r - 6.0) * (0.28 + heat * 0.72);
            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(cx + cos_a * r_start, cy + sin_a * r_start),
                end: Vec2::new(cx + cos_a * r_end, cy + sin_a * r_end),
                color,
                width: if heat >= 0.75 { 3.0 } else { 2.0 },
                opacity: 0.92,
            });
            cmds.push(Draw2dCommand::Circle {
                center: Vec2::new(cx + cos_a * outer_r, cy + sin_a * outer_r),
                radius: if heat >= 0.75 { 4.2 } else { 2.8 },
                fill: color,
                stroke: none_color(),
                stroke_width: 0.0,
                opacity: 1.0,
            });
        }

        cmds.push(Draw2dCommand::text(
            Rect::new(cx - 34.0, cy - 16.0, 72.0, 14.0),
            COPY_WAFER_CENTER_LABEL,
            9.5,
            tokens.text.secondary.to_draw2d(),
        ));
        cmds.push(Draw2dCommand::text(
            Rect::new(cx - 32.0, cy + 1.0, 68.0, 18.0),
            format_pad_wear_pct(state.pad_wear_index),
            13.0,
            tokens.lcd.primary_digits.to_draw2d(),
        ));
    } else {
        push_empty_notice(cmds, wafer_plot, tokens);
    }

    cmds.push(Draw2dCommand::text(
        Rect::new(
            trend_rect.origin.x + 12.0,
            trend_rect.origin.y + 8.0,
            260.0,
            14.0,
        ),
        COPY_TREND_STRIP_TITLE,
        10.0,
        tokens.text.secondary.to_draw2d(),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            trend_rect.origin.x + trend_rect.size.x - 108.0,
            trend_rect.origin.y + 8.0,
            96.0,
            14.0,
        ),
        COPY_ENDPOINT_THRESHOLD_LABEL,
        9.0,
        tokens.accent.primary.to_draw2d(),
    ));

    let chart_rect = Rect::new(
        trend_rect.origin.x + 12.0,
        trend_rect.origin.y + 26.0,
        trend_rect.size.x - 24.0,
        66.0,
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: chart_rect,
        radii: [5.0; 4],
        fill: tokens.lcd.background.to_draw2d(),
        stroke: tokens.border.subtle.to_draw2d(),
        stroke_width: 0.8,
        opacity: 1.0,
    });

    let thresh_y = chart_rect.origin.y + chart_rect.size.y * 0.34;
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(chart_rect.origin.x + 4.0, thresh_y),
        end: Vec2::new(chart_rect.origin.x + chart_rect.size.x - 4.0, thresh_y),
        color: tokens.accent.primary.to_draw2d(),
        width: 1.1,
        opacity: 0.85,
    });

    let trend_count = state
        .ae_rms_trend_norm
        .len()
        .min(MAX_ENDPOINT_TREND_POINTS_RENDERED);
    if trend_count > 0 {
        let usable_w = (chart_rect.size.x - 16.0).max(40.0);
        let denom = trend_count.saturating_sub(1).max(1) as f32;
        let mut prev_pt: Option<Vec2> = None;
        for (idx, raw_val) in state.ae_rms_trend_norm.iter().take(trend_count).enumerate() {
            let norm = clamp_unit(*raw_val);
            let px = chart_rect.origin.x + 8.0 + (idx as f32 / denom) * usable_w;
            let py =
                chart_rect.origin.y + chart_rect.size.y - 6.0 - norm * (chart_rect.size.y - 12.0);
            let pt = Vec2::new(px, py);
            if let Some(prev) = prev_pt {
                cmds.push(Draw2dCommand::Line {
                    start: prev,
                    end: pt,
                    color: tokens.accent.primary.to_draw2d(),
                    width: 1.8,
                    opacity: 0.95,
                });
            }
            if idx % 3 == 0 || norm >= 0.72 {
                cmds.push(Draw2dCommand::Circle {
                    center: pt,
                    radius: if norm >= 0.72 { 3.0 } else { 2.0 },
                    fill: friction_heat_color(norm, tokens),
                    stroke: none_color(),
                    stroke_width: 0.0,
                    opacity: 1.0,
                });
            }
            prev_pt = Some(pt);
        }
    }

    cmds.push(Draw2dCommand::text(
        Rect::new(
            trend_rect.origin.x + 12.0,
            trend_rect.origin.y + 98.0,
            140.0,
            14.0,
        ),
        COPY_OVERPOLISH_BAR_LABEL,
        9.5,
        tokens.text.secondary.to_draw2d(),
    ));
    let overpolish_track = Rect::new(
        trend_rect.origin.x + 12.0,
        trend_rect.origin.y + 114.0,
        trend_rect.size.x - 24.0,
        8.0,
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: overpolish_track,
        radii: [4.0; 4],
        fill: tokens.acoustic_meter.track_bg.to_draw2d(),
        stroke: none_color(),
        stroke_width: 0.0,
        opacity: 1.0,
    });
    let overpolish_frac = if state.overpolish_limit_ms > 0 {
        (state.overpolish_elapsed_ms as f32 / state.overpolish_limit_ms as f32).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let fill_w = (overpolish_track.size.x * overpolish_frac).max(0.0);
    if fill_w >= 2.0 {
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(
                overpolish_track.origin.x,
                overpolish_track.origin.y,
                fill_w,
                overpolish_track.size.y,
            ),
            radii: [4.0; 4],
            fill: if overpolish_frac >= 0.85 {
                tokens.status.warning.to_draw2d()
            } else {
                tokens.accent.primary.to_draw2d()
            },
            stroke: none_color(),
            stroke_width: 0.0,
            opacity: 0.95,
        });
    }

    (trend_count, zones_count)
}

fn push_scratch_spectrum_panel(
    cmds: &mut Vec<Draw2dCommand>,
    card: Rect,
    state: &CmpEndpointMonitorViewState,
    tokens: &StudioThemeTokens,
) -> usize {
    let is_focused = state.active_tab == CmpMonitorTab::ScratchSpectrum;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: card,
        radii: [10.0; 4],
        fill: tokens.surface.card.to_draw2d(),
        stroke: if state.scratch_alert_active {
            tokens.status.error.to_draw2d()
        } else if is_focused {
            tokens.accent.selection_border.to_draw2d()
        } else {
            tokens.border.subtle.to_draw2d()
        },
        stroke_width: if is_focused || state.scratch_alert_active {
            1.4
        } else {
            1.0
        },
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(card.origin.x + 16.0, card.origin.y + 12.0, 220.0, 18.0),
        COPY_TAB_SCRATCH_SPECTRUM,
        13.0,
        tokens.text.primary.to_draw2d(),
    ));

    let (badge_color, badge_soft) = if state.scratch_alert_active {
        (
            tokens.status.error.to_draw2d(),
            tokens.status.error_soft.to_draw2d(),
        )
    } else {
        (
            tokens.status.success.to_draw2d(),
            tokens.status.success_soft.to_draw2d(),
        )
    };
    let badge_rect = Rect::new(
        card.origin.x + card.size.x - 136.0,
        card.origin.y + 9.0,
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
        format_scratch_burst_count(state.scratch_burst_count),
        9.5,
        badge_color,
    ));

    let summary_h = 66.0_f32;
    let plot_h = (card.size.y - 74.0 - summary_h).max(120.0);
    let plot = Rect::new(
        card.origin.x + 16.0,
        card.origin.y + 40.0,
        card.size.x - 32.0,
        plot_h,
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: plot,
        radii: [8.0; 4],
        fill: tokens.lcd.background.to_draw2d(),
        stroke: tokens.border.divider.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    for step in 1..4_usize {
        let gy = plot.origin.y + plot.size.y * (step as f32 * 0.25);
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(plot.origin.x + 6.0, gy),
            end: Vec2::new(plot.origin.x + plot.size.x - 6.0, gy),
            color: tokens.timeline.grid_beat.with_alpha(110).to_draw2d(),
            width: 0.8,
            opacity: 1.0,
        });
    }

    let threshold_y = plot.origin.y + plot.size.y * 0.26;
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(plot.origin.x + 6.0, threshold_y),
        end: Vec2::new(plot.origin.x + plot.size.x - 6.0, threshold_y),
        color: tokens.status.error.to_draw2d(),
        width: 1.2,
        opacity: 0.85,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            plot.origin.x + plot.size.x - 104.0,
            threshold_y - 14.0,
            98.0,
            14.0,
        ),
        COPY_SCRATCH_THRESHOLD_LABEL,
        9.0,
        tokens.status.error.to_draw2d(),
    ));

    let band_y = plot.origin.y + plot.size.y + 6.0;
    let band_w = plot.size.x / 4.0;
    for (idx, band_label) in [
        COPY_BAND_FRICTION_LOW,
        COPY_BAND_STICK_SLIP,
        COPY_BAND_BARRIER_MID,
        COPY_BAND_SCRATCH_HIGH,
    ]
    .iter()
    .enumerate()
    {
        cmds.push(Draw2dCommand::text(
            Rect::new(
                plot.origin.x + band_w * idx as f32 + 4.0,
                band_y,
                band_w - 8.0,
                14.0,
            ),
            *band_label,
            9.5,
            tokens.text.secondary.to_draw2d(),
        ));
    }

    let summary_rect = Rect::new(
        card.origin.x + 16.0,
        band_y + 20.0,
        card.size.x - 32.0,
        summary_h,
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: summary_rect,
        radii: [6.0; 4],
        fill: tokens.surface.panel.to_draw2d(),
        stroke: tokens.border.divider.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            summary_rect.origin.x + 12.0,
            summary_rect.origin.y + 10.0,
            210.0,
            14.0,
        ),
        COPY_PAD_WEAR_SUMMARY_LABEL,
        10.0,
        tokens.text.secondary.to_draw2d(),
    ));
    let pad_wear = clamp_unit(state.pad_wear_index);
    let pad_wear_color = if pad_wear >= 0.80 {
        tokens.status.error.to_draw2d()
    } else if pad_wear >= 0.55 {
        tokens.status.warning.to_draw2d()
    } else {
        tokens.status.success.to_draw2d()
    };
    cmds.push(Draw2dCommand::text(
        Rect::new(
            summary_rect.origin.x + summary_rect.size.x - 84.0,
            summary_rect.origin.y + 10.0,
            72.0,
            14.0,
        ),
        format_pad_wear_pct(pad_wear),
        10.5,
        pad_wear_color,
    ));

    let wear_track = Rect::new(
        summary_rect.origin.x + 12.0,
        summary_rect.origin.y + 34.0,
        summary_rect.size.x - 24.0,
        12.0,
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: wear_track,
        radii: [4.0; 4],
        fill: tokens.acoustic_meter.track_bg.to_draw2d(),
        stroke: tokens.border.subtle.to_draw2d(),
        stroke_width: 0.8,
        opacity: 1.0,
    });

    let bars_count = state
        .spectrum_bins_norm
        .len()
        .min(MAX_SPECTRUM_BARS_RENDERED);
    if bars_count == 0 {
        push_empty_notice(cmds, plot, tokens);
        return 0;
    }

    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(
            wear_track.origin.x + 2.0,
            wear_track.origin.y + 2.0,
            ((wear_track.size.x - 4.0) * pad_wear).max(6.0),
            wear_track.size.y - 4.0,
        ),
        radii: [3.0; 4],
        fill: pad_wear_color,
        stroke: none_color(),
        stroke_width: 0.0,
        opacity: 0.95,
    });

    let inner_pad = 10.0_f32;
    let usable_w = (plot.size.x - inner_pad * 2.0).max(60.0);
    let slot_w = usable_w / bars_count as f32;
    let bar_w = (slot_w - 2.5).max(2.5);
    let max_bar_h = (plot.size.y - 16.0).max(18.0);

    for (idx, raw_bin) in state.spectrum_bins_norm.iter().take(bars_count).enumerate() {
        let norm = clamp_unit(*raw_bin).max(0.04);
        let bh = max_bar_h * norm;
        let bx = plot.origin.x + inner_pad + slot_w * idx as f32 + (slot_w - bar_w) * 0.5;
        let by = plot.origin.y + plot.size.y - bh - 5.0;
        let fill = if norm >= 0.78 {
            tokens.acoustic_meter.red.to_draw2d()
        } else if norm >= 0.56 {
            tokens.acoustic_meter.yellow.to_draw2d()
        } else if norm >= 0.36 {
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

        if norm >= 0.60 {
            cmds.push(Draw2dCommand::Rect {
                rect: Rect::new(bx, by - 2.5, bar_w, 2.0),
                fill: tokens.acoustic_meter.peak_hold.to_draw2d(),
                stroke: none_color(),
                stroke_width: 0.0,
                opacity: 1.0,
            });
        }
    }

    bars_count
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
pub fn render_cmp_endpoint_monitor_view(
    state: &CmpEndpointMonitorViewState,
    viewport: CmpMonitorViewport,
    theme: DawThemeId,
) -> (Vec<Draw2dCommand>, CmpMonitorRenderStats) {
    let tokens = StudioThemeTokens::for_theme(theme);
    let layout = CmpMonitorLayout::compute(viewport, state.active_tab);
    let mut commands = Vec::with_capacity(384);

    commands.push(Draw2dCommand::Rect {
        rect: layout.root,
        fill: tokens.surface.canvas.to_draw2d(),
        stroke: none_color(),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    push_header(&mut commands, layout.header, state, tokens, theme);
    push_tab_bar(&mut commands, layout.tab_bar, state.active_tab, tokens);
    push_kpi_row(&mut commands, layout.kpi_row, state, tokens);

    let (trend_points_rendered, wafer_zones_rendered) =
        push_endpoint_and_wafer_panel(&mut commands, layout.endpoint_card, state, tokens);
    let spectrum_bars_rendered =
        push_scratch_spectrum_panel(&mut commands, layout.spectrum_card, state, tokens);

    push_footer(&mut commands, layout.footer, tokens);

    let total_commands = commands.len();
    let stats = CmpMonitorRenderStats {
        total_commands,
        trend_points_rendered,
        wafer_zones_rendered,
        spectrum_bars_rendered,
        within_budget: total_commands <= CMP_MONITOR_MAX_DRAW_COMMANDS,
    };

    (commands, stats)
}
