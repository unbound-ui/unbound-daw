use std::f32::consts::PI;

use crate::views::studio_theme::{DawThemeId, StudioThemeTokens};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use super::copy::{
    COPY_ACTION_NEXT, COPY_ACTION_RESET, COPY_ARRAY_APERTURE_DEFAULT, COPY_CARDINAL_E,
    COPY_CARDINAL_N, COPY_CARDINAL_S, COPY_CARDINAL_W, COPY_DETECTOR_STATE, COPY_DROPPED_PREFIX,
    COPY_EMPTY_HINT, COPY_ENERGY_PANEL_TITLE, COPY_HEALTH_PANEL_TITLE, COPY_MODE_ENERGY,
    COPY_MODE_HEALTH, COPY_MODE_RADAR, COPY_ONLINE_PREFIX, COPY_RADAR_CENTER_TITLE,
    COPY_RING_INNER, COPY_RING_MID, COPY_RING_OUTER, COPY_SIDE_PANEL_TITLE, COPY_STATION_PREFIX,
    COPY_STATUS_TITLE, COPY_THEME_DARK, COPY_THEME_HC, COPY_THEME_LIGHT, COPY_THEME_WARM,
    COPY_THRESHOLD_LABEL, COPY_UNIT_COUNT, COPY_UNIT_DEG, COPY_UNIT_METER, COPY_UNIT_NONE,
    COPY_UNIT_PERCENT, COPY_UNIT_RATIO, COPY_UNIT_SLOWNESS, COPY_UNIT_VELOCITY, copy_value,
};
use super::state::{
    ArrayMonitorPanelMode, ArrayMonitorRenderStats, ArrayMonitorViewport,
    INFRASOUND_ARRAY_MAX_DRAW_COMMANDS, InfrasoundArrayMonitorViewState, MAX_ELEMENT_TILES,
    STALTA_TRIGGER_THRESHOLD, apparent_velocity_km_s, normalize_azimuth_deg, sanitize_finite,
    sanitize_unit,
};

struct MonitorThemeStyle {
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
    on_accent: Draw2dColor,
    status_ok: Draw2dColor,
    status_ok_soft: Draw2dColor,
    status_warn: Draw2dColor,
    status_warn_soft: Draw2dColor,
    status_err: Draw2dColor,
    status_err_soft: Draw2dColor,
    none: Draw2dColor,
}

fn resolve_theme_style(theme: DawThemeId) -> MonitorThemeStyle {
    let tokens = StudioThemeTokens::for_theme(theme);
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
    MonitorThemeStyle {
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
        on_accent: Draw2dColor::Token(Token::ON_PRIMARY),
        status_ok: Draw2dColor::Token(Token::SUCCESS),
        status_ok_soft: Draw2dColor::Token(Token::SUCCESS_SOFT),
        status_warn: Draw2dColor::Token(Token::WARNING),
        status_warn_soft: Draw2dColor::Token(Token::WARNING_SOFT),
        status_err: Draw2dColor::Token(Token::ERROR),
        status_err_soft: Draw2dColor::Token(Token::ERROR_SOFT),
        none: Draw2dColor::Token(Token::NONE),
    }
}

fn clamped_rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::new(x, y, w.max(0.0), h.max(0.0))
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
    style: &MonitorThemeStyle,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect: clamped_rect(x, y, w, h),
        radii: [5.0; 4],
        fill: style.card_bg,
        stroke: style.border_subtle,
        stroke_width: style.stroke_base,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::RoundedRect {
        rect: clamped_rect(x + 2.0, y + 7.0, 3.0, (h - 14.0).max(0.0)),
        radii: [1.5; 4],
        fill: accent_color,
        stroke: style.none,
        stroke_width: 0.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        clamped_rect(x + 11.0, y + 7.0, (w - 16.0).max(0.0), 14.0),
        label,
        10.0,
        style.text_secondary,
    ));
    cmds.push(Draw2dCommand::text(
        clamped_rect(x + 11.0, y + 24.0, (w - 16.0).max(0.0), 18.0),
        value_text,
        12.5,
        style.text_primary,
    ));
}

fn push_mode_tab(
    cmds: &mut Vec<Draw2dCommand>,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    label: &str,
    active: bool,
    style: &MonitorThemeStyle,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect: clamped_rect(x, y, w, h),
        radii: [5.0; 4],
        fill: if active { style.accent } else { style.card_bg },
        stroke: if active {
            style.border_strong
        } else {
            style.border_subtle
        },
        stroke_width: style.stroke_base,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        clamped_rect(x + 12.0, y + 6.0, (w - 24.0).max(0.0), 16.0),
        label,
        11.0,
        if active {
            style.on_accent
        } else {
            style.text_secondary
        },
    ));
}

fn render_polar_radar(
    cmds: &mut Vec<Draw2dCommand>,
    state: &InfrasoundArrayMonitorViewState,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    style: &MonitorThemeStyle,
) {
    cmds.push(Draw2dCommand::text(
        clamped_rect(x + 14.0, y + 10.0, (w - 28.0).max(0.0), 16.0),
        COPY_RADAR_CENTER_TITLE,
        11.5,
        style.text_primary,
    ));
    let cx = x + w * 0.5;
    let cy = y + h * 0.53;
    let radius = ((w.min(h) * 0.5) - 46.0).max(32.0);
    let ring_labels = [COPY_RING_INNER, COPY_RING_MID, COPY_RING_OUTER];
    for (idx, frac) in [0.33_f32, 0.66_f32, 1.0_f32].iter().enumerate() {
        let rr = radius * *frac;
        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(cx, cy),
            radius: rr,
            fill: style.none,
            stroke: if idx == 2 {
                style.border_strong
            } else {
                style.divider
            },
            stroke_width: style.stroke_base,
            opacity: if idx == 2 { 0.95 } else { 0.75 },
        });
        cmds.push(Draw2dCommand::text(
            clamped_rect(cx + 4.0, cy - rr + 2.0, 32.0, 12.0),
            ring_labels[idx],
            9.0,
            style.text_secondary,
        ));
    }

    for step in 0..6_usize {
        let ang = (step as f32) * (PI / 6.0);
        let dx = ang.cos() * radius;
        let dy = ang.sin() * radius;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(cx - dx, cy - dy),
            end: Vec2::new(cx + dx, cy + dy),
            color: style.divider,
            width: style.stroke_base,
            opacity: 0.55,
        });
    }

    cmds.push(Draw2dCommand::text(
        clamped_rect(cx - 10.0, cy - radius - 20.0, 20.0, 16.0),
        COPY_CARDINAL_N,
        11.0,
        style.text_primary,
    ));
    cmds.push(Draw2dCommand::text(
        clamped_rect(cx - 10.0, cy + radius + 6.0, 20.0, 16.0),
        COPY_CARDINAL_S,
        11.0,
        style.text_secondary,
    ));
    cmds.push(Draw2dCommand::text(
        clamped_rect(cx + radius + 8.0, cy - 8.0, 20.0, 16.0),
        COPY_CARDINAL_E,
        11.0,
        style.text_secondary,
    ));
    cmds.push(Draw2dCommand::text(
        clamped_rect(cx - radius - 24.0, cy - 8.0, 20.0, 16.0),
        COPY_CARDINAL_W,
        11.0,
        style.text_secondary,
    ));

    let az_deg = normalize_azimuth_deg(state.azimuth_deg);
    let slowness = sanitize_finite(state.slowness_s_per_km, 0.0).clamp(0.0, 0.6);
    let norm_r = (slowness / 0.6).clamp(0.08, 0.98) * radius;
    let rad = (az_deg - 90.0) * (PI / 180.0);
    let tx = cx + rad.cos() * norm_r;
    let ty = cy + rad.sin() * norm_r;
    let coh = sanitize_unit(state.coherence_score);
    let beacon_color = if state.in_trigger {
        style.status_err
    } else if coh >= 0.7 {
        style.status_ok
    } else {
        style.status_warn
    };

    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(tx, ty),
        radius: 16.0 + coh * 12.0,
        fill: if state.in_trigger {
            style.status_err_soft
        } else {
            style.accent_soft
        },
        stroke: beacon_color,
        stroke_width: style.stroke_base,
        opacity: 0.7,
    });
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(cx, cy),
        end: Vec2::new(tx, ty),
        color: beacon_color,
        width: style.stroke_strong,
        opacity: 0.95,
    });
    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(tx, ty),
        radius: 6.5,
        fill: beacon_color,
        stroke: style.on_accent,
        stroke_width: 1.2,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(cx, cy),
        radius: 3.5,
        fill: style.text_primary,
        stroke: style.none,
        stroke_width: 0.0,
        opacity: 1.0,
    });
}

fn render_waveform_energy(
    cmds: &mut Vec<Draw2dCommand>,
    state: &InfrasoundArrayMonitorViewState,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    style: &MonitorThemeStyle,
) {
    cmds.push(Draw2dCommand::text(
        clamped_rect(x + 14.0, y + 10.0, (w - 28.0).max(0.0), 16.0),
        COPY_ENERGY_PANEL_TITLE,
        11.5,
        style.text_primary,
    ));
    let plot_x = x + 18.0;
    let plot_y = y + 38.0;
    let plot_w = (w - 36.0).max(40.0);
    let plot_h = (h - 68.0).max(40.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: clamped_rect(plot_x, plot_y, plot_w, plot_h),
        radii: [4.0; 4],
        fill: style.panel_bg,
        stroke: style.divider,
        stroke_width: style.stroke_base,
        opacity: 1.0,
    });

    let max_ratio = 8.0_f32;
    let thresh_y = plot_y + plot_h * (1.0 - (STALTA_TRIGGER_THRESHOLD / max_ratio).clamp(0.0, 1.0));
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(plot_x, thresh_y),
        end: Vec2::new(plot_x + plot_w, thresh_y),
        color: style.status_err,
        width: style.stroke_strong,
        opacity: 0.85,
    });
    cmds.push(Draw2dCommand::text(
        clamped_rect(plot_x + 8.0, (thresh_y - 16.0).max(plot_y), 120.0, 14.0),
        format!(
            "{} {STALTA_TRIGGER_THRESHOLD:.1} {COPY_UNIT_RATIO}",
            COPY_THRESHOLD_LABEL
        ),
        9.5,
        style.status_err,
    ));

    let current_ratio = sanitize_finite(state.stalta_ratio, 1.0).clamp(0.0, max_ratio);
    let bar_count = 36_usize;
    let bar_gap = 3.0_f32;
    let bar_w =
        ((plot_w - 16.0 - bar_gap * ((bar_count - 1) as f32)) / (bar_count as f32)).max(2.0);
    for idx in 0..bar_count {
        let frac = (idx as f32) / ((bar_count - 1) as f32);
        let wave = ((frac * PI * 3.0).sin().abs() * 0.45) + 0.55;
        let peak = if idx > bar_count - 10 { 1.0 } else { 0.42 };
        let val = (current_ratio * wave * peak).clamp(0.15, max_ratio);
        let bh = (val / max_ratio) * (plot_h - 14.0);
        let bx = plot_x + 8.0 + (idx as f32) * (bar_w + bar_gap);
        let by = plot_y + plot_h - 6.0 - bh;
        let fill = if val >= STALTA_TRIGGER_THRESHOLD {
            style.status_err
        } else if val >= STALTA_TRIGGER_THRESHOLD * 0.7 {
            style.status_warn
        } else {
            style.accent
        };
        cmds.push(Draw2dCommand::RoundedRect {
            rect: clamped_rect(bx, by, bar_w, bh),
            radii: [2.0; 4],
            fill,
            stroke: style.none,
            stroke_width: 0.0,
            opacity: 0.9,
        });
    }
}

fn render_element_health(
    cmds: &mut Vec<Draw2dCommand>,
    state: &InfrasoundArrayMonitorViewState,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    style: &MonitorThemeStyle,
) {
    cmds.push(Draw2dCommand::text(
        clamped_rect(x + 14.0, y + 10.0, (w - 28.0).max(0.0), 16.0),
        COPY_HEALTH_PANEL_TITLE,
        11.5,
        style.text_primary,
    ));
    let total = (state.total_count as usize).clamp(1, MAX_ELEMENT_TILES);
    let online = (state.online_count as usize).min(total);
    let cols = 4_usize;
    let rows = total.div_ceil(cols);
    let gap = 10.0_f32;
    let grid_x = x + 16.0;
    let grid_y = y + 38.0;
    let grid_w = (w - 32.0).max(40.0);
    let grid_h = (h - 56.0).max(40.0);
    let tile_w = ((grid_w - gap * ((cols - 1) as f32)) / (cols as f32)).max(24.0);
    let tile_h = ((grid_h - gap * ((rows.max(1) - 1) as f32)) / (rows.max(1) as f32)).max(36.0);

    for idx in 0..total {
        let r = idx / cols;
        let c = idx % cols;
        let tx = grid_x + (c as f32) * (tile_w + gap);
        let ty = grid_y + (r as f32) * (tile_h + gap);
        let (label, fg, bg) = if idx < online {
            (
                copy_value("status_online"),
                style.status_ok,
                style.status_ok_soft,
            )
        } else if idx == online && online < total {
            (
                copy_value("status_wind_noise"),
                style.status_warn,
                style.status_warn_soft,
            )
        } else if idx == online + 1 && online + 1 < total {
            (
                copy_value("status_cal_expired"),
                style.status_warn,
                style.card_bg,
            )
        } else {
            (
                copy_value("status_offline"),
                style.status_err,
                style.status_err_soft,
            )
        };

        cmds.push(Draw2dCommand::RoundedRect {
            rect: clamped_rect(tx, ty, tile_w, tile_h),
            radii: [5.0; 4],
            fill: bg,
            stroke: fg,
            stroke_width: style.stroke_base,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(tx + 14.0, ty + 16.0),
            radius: 4.5,
            fill: fg,
            stroke: style.none,
            stroke_width: 0.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            clamped_rect(tx + 24.0, ty + 10.0, (tile_w - 30.0).max(0.0), 14.0),
            format!("阵元 {:02}", idx + 1),
            10.5,
            style.text_primary,
        ));
        cmds.push(Draw2dCommand::text(
            clamped_rect(tx + 12.0, ty + 30.0, (tile_w - 20.0).max(0.0), 14.0),
            label,
            10.0,
            fg,
        ));
    }
}

pub fn render_infrasound_array_monitor_view(
    state: &InfrasoundArrayMonitorViewState,
    viewport: ArrayMonitorViewport,
    theme: DawThemeId,
) -> (Vec<Draw2dCommand>, ArrayMonitorRenderStats) {
    if !viewport.width.is_finite()
        || !viewport.height.is_finite()
        || viewport.width <= 0.0
        || viewport.height <= 0.0
    {
        return (
            Vec::new(),
            ArrayMonitorRenderStats {
                total_commands: 0,
                within_budget: true,
            },
        );
    }

    let style = resolve_theme_style(theme);
    let mut cmds = Vec::with_capacity(192);
    let pad = 12.0_f32;
    let vw = viewport.width;
    let vh = viewport.height;
    let inner_w = (vw - pad * 2.0).max(0.0);

    cmds.push(Draw2dCommand::RoundedRect {
        rect: clamped_rect(0.0, 0.0, vw, vh),
        radii: [8.0; 4],
        fill: style.canvas_bg,
        stroke: style.border_subtle,
        stroke_width: style.stroke_base,
        opacity: 1.0,
    });

    let header_h = 52.0_f32;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: clamped_rect(pad, pad, inner_w, header_h),
        radii: [6.0; 4],
        fill: style.panel_bg,
        stroke: style.border_subtle,
        stroke_width: style.stroke_base,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        clamped_rect(pad + 14.0, pad + 8.0, (inner_w * 0.56).max(0.0), 20.0),
        copy_value("title"),
        15.0,
        style.text_primary,
    ));
    cmds.push(Draw2dCommand::text(
        clamped_rect(pad + 14.0, pad + 30.0, (inner_w * 0.56).max(0.0), 14.0),
        copy_value("subtitle"),
        10.5,
        style.text_secondary,
    ));

    let badge_w = 176.0_f32.min((inner_w * 0.34).max(80.0));
    let badge_x = (pad + inner_w - badge_w - 12.0).max(pad + 14.0);
    let trigger_fill = if state.in_trigger {
        style.status_err_soft
    } else {
        style.status_ok_soft
    };
    let trigger_fg = if state.in_trigger {
        style.status_err
    } else {
        style.status_ok
    };
    let trigger_label = if state.in_trigger {
        copy_value("trigger_active")
    } else {
        copy_value("trigger_idle")
    };
    cmds.push(Draw2dCommand::RoundedRect {
        rect: clamped_rect(badge_x, pad + 13.0, badge_w, 26.0),
        radii: [13.0; 4],
        fill: trigger_fill,
        stroke: trigger_fg,
        stroke_width: style.stroke_base,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(badge_x + 14.0, pad + 26.0),
        radius: 4.0,
        fill: trigger_fg,
        stroke: style.none,
        stroke_width: 0.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        clamped_rect(badge_x + 24.0, pad + 19.0, (badge_w - 30.0).max(0.0), 14.0),
        format!("{trigger_label} · {}", style.theme_label),
        10.5,
        trigger_fg,
    ));

    let tab_y = pad + header_h + 8.0;
    let tab_h = 28.0_f32;
    let tab_w = 104.0_f32;
    push_mode_tab(
        &mut cmds,
        pad,
        tab_y,
        tab_w,
        tab_h,
        COPY_MODE_RADAR,
        state.mode == ArrayMonitorPanelMode::PolarRadar,
        &style,
    );
    push_mode_tab(
        &mut cmds,
        pad + tab_w + 8.0,
        tab_y,
        tab_w,
        tab_h,
        COPY_MODE_ENERGY,
        state.mode == ArrayMonitorPanelMode::WaveformEnergy,
        &style,
    );
    push_mode_tab(
        &mut cmds,
        pad + (tab_w + 8.0) * 2.0,
        tab_y,
        tab_w,
        tab_h,
        COPY_MODE_HEALTH,
        state.mode == ArrayMonitorPanelMode::ElementHealth,
        &style,
    );

    let btn_w = 96.0_f32;
    let btn_next_x = (pad + inner_w - btn_w).max(pad + tab_w * 3.0 + 32.0);
    let btn_reset_x = (btn_next_x - btn_w - 8.0).max(pad + tab_w * 3.0 + 24.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: clamped_rect(btn_reset_x, tab_y, btn_w, tab_h),
        radii: [5.0; 4],
        fill: style.card_bg,
        stroke: style.border_subtle,
        stroke_width: style.stroke_base,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        clamped_rect(btn_reset_x + 12.0, tab_y + 6.0, btn_w - 20.0, 16.0),
        COPY_ACTION_RESET,
        10.5,
        style.text_primary,
    ));
    cmds.push(Draw2dCommand::RoundedRect {
        rect: clamped_rect(btn_next_x, tab_y, btn_w, tab_h),
        radii: [5.0; 4],
        fill: style.card_bg,
        stroke: style.border_subtle,
        stroke_width: style.stroke_base,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        clamped_rect(btn_next_x + 16.0, tab_y + 6.0, btn_w - 24.0, 16.0),
        COPY_ACTION_NEXT,
        10.5,
        style.text_primary,
    ));

    let kpi_y = tab_y + tab_h + 8.0;
    let kpi_h = 50.0_f32;
    let kpi_gap = 8.0_f32;
    let kpi_w = ((inner_w - kpi_gap * 5.0) / 6.0).max(0.0);
    let stalta = sanitize_finite(state.stalta_ratio, 0.0);
    let coh_pct = (sanitize_unit(state.coherence_score) * 100.0).clamp(0.0, 100.0);
    let az_deg = normalize_azimuth_deg(state.azimuth_deg);
    let slowness = sanitize_finite(state.slowness_s_per_km, 0.0).max(0.0);
    let velocity_text = match apparent_velocity_km_s(slowness) {
        Some(v) => format!("{v:.2} {COPY_UNIT_VELOCITY}"),
        None => String::from(COPY_UNIT_NONE),
    };
    let stalta_accent = if stalta >= STALTA_TRIGGER_THRESHOLD {
        style.status_err
    } else if stalta >= STALTA_TRIGGER_THRESHOLD * 0.7 {
        style.status_warn
    } else {
        style.accent
    };

    push_metric_card(
        &mut cmds,
        pad,
        kpi_y,
        kpi_w,
        kpi_h,
        copy_value("metric_stalta"),
        format!("{stalta:.2} {COPY_UNIT_RATIO}"),
        stalta_accent,
        &style,
    );
    push_metric_card(
        &mut cmds,
        pad + (kpi_w + kpi_gap),
        kpi_y,
        kpi_w,
        kpi_h,
        copy_value("metric_coherence"),
        format!("{coh_pct:.0}{COPY_UNIT_PERCENT}"),
        style.status_ok,
        &style,
    );
    push_metric_card(
        &mut cmds,
        pad + (kpi_w + kpi_gap) * 2.0,
        kpi_y,
        kpi_w,
        kpi_h,
        copy_value("metric_azimuth"),
        format!("{az_deg:.1} {COPY_UNIT_DEG}"),
        style.accent,
        &style,
    );
    push_metric_card(
        &mut cmds,
        pad + (kpi_w + kpi_gap) * 3.0,
        kpi_y,
        kpi_w,
        kpi_h,
        copy_value("metric_slowness"),
        format!("{slowness:.3} {COPY_UNIT_SLOWNESS}"),
        style.accent,
        &style,
    );
    push_metric_card(
        &mut cmds,
        pad + (kpi_w + kpi_gap) * 4.0,
        kpi_y,
        kpi_w,
        kpi_h,
        copy_value("metric_velocity"),
        velocity_text,
        style.status_ok,
        &style,
    );
    push_metric_card(
        &mut cmds,
        pad + (kpi_w + kpi_gap) * 5.0,
        kpi_y,
        kpi_w,
        kpi_h,
        copy_value("metric_aperture"),
        format!("{COPY_ARRAY_APERTURE_DEFAULT} {COPY_UNIT_METER}"),
        style.accent,
        &style,
    );

    let body_y = kpi_y + kpi_h + 10.0;
    let footer_h = 34.0_f32;
    let body_h = (vh - body_y - footer_h - pad - 8.0).max(100.0);
    let side_w = 276.0_f32.min((inner_w * 0.28).max(160.0));
    let main_w = (inner_w - side_w - 10.0).max(160.0);

    cmds.push(Draw2dCommand::RoundedRect {
        rect: clamped_rect(pad, body_y, main_w, body_h),
        radii: [6.0; 4],
        fill: style.sunken_bg,
        stroke: style.border_subtle,
        stroke_width: style.stroke_base,
        opacity: 1.0,
    });

    if state.selected_station_id.is_none() {
        cmds.push(Draw2dCommand::RoundedRect {
            rect: clamped_rect(
                pad + 20.0,
                body_y + 20.0,
                (main_w - 40.0).max(0.0),
                (body_h - 40.0).max(0.0),
            ),
            radii: [6.0; 4],
            fill: style.panel_bg,
            stroke: style.divider,
            stroke_width: style.stroke_base,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            clamped_rect(
                pad + 32.0,
                body_y + body_h * 0.5 - 16.0,
                (main_w - 64.0).max(0.0),
                20.0,
            ),
            copy_value("empty_station"),
            14.0,
            style.text_primary,
        ));
        cmds.push(Draw2dCommand::text(
            clamped_rect(
                pad + 32.0,
                body_y + body_h * 0.5 + 10.0,
                (main_w - 64.0).max(0.0),
                16.0,
            ),
            COPY_EMPTY_HINT,
            11.0,
            style.text_secondary,
        ));
    } else {
        match state.mode {
            ArrayMonitorPanelMode::PolarRadar => {
                render_polar_radar(&mut cmds, state, pad, body_y, main_w, body_h, &style);
            }
            ArrayMonitorPanelMode::WaveformEnergy => {
                render_waveform_energy(&mut cmds, state, pad, body_y, main_w, body_h, &style);
            }
            ArrayMonitorPanelMode::ElementHealth => {
                render_element_health(&mut cmds, state, pad, body_y, main_w, body_h, &style);
            }
        }
    }

    let side_x = pad + main_w + 10.0;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: clamped_rect(side_x, body_y, side_w, body_h),
        radii: [6.0; 4],
        fill: style.panel_bg,
        stroke: style.border_subtle,
        stroke_width: style.stroke_base,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        clamped_rect(side_x + 12.0, body_y + 10.0, (side_w - 24.0).max(0.0), 16.0),
        COPY_SIDE_PANEL_TITLE,
        11.5,
        style.text_primary,
    ));
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(side_x + 10.0, body_y + 30.0),
        end: Vec2::new(side_x + side_w - 10.0, body_y + 30.0),
        color: style.divider,
        width: style.stroke_base,
        opacity: 1.0,
    });

    let station_display = match state.selected_station_id.as_deref() {
        Some(id) => id,
        None => copy_value("empty_station"),
    };
    cmds.push(Draw2dCommand::text(
        clamped_rect(side_x + 12.0, body_y + 42.0, (side_w - 24.0).max(0.0), 14.0),
        format!("{COPY_STATION_PREFIX}：{station_display}"),
        10.5,
        style.text_primary,
    ));
    cmds.push(Draw2dCommand::text(
        clamped_rect(side_x + 12.0, body_y + 66.0, (side_w - 24.0).max(0.0), 14.0),
        format!("{COPY_DETECTOR_STATE}：{trigger_label}"),
        10.5,
        trigger_fg,
    ));
    cmds.push(Draw2dCommand::text(
        clamped_rect(side_x + 12.0, body_y + 90.0, (side_w - 24.0).max(0.0), 14.0),
        format!(
            "{COPY_ONLINE_PREFIX}：{} / {}",
            state.online_count, state.total_count
        ),
        10.5,
        style.text_primary,
    ));
    cmds.push(Draw2dCommand::text(
        clamped_rect(
            side_x + 12.0,
            body_y + 114.0,
            (side_w - 24.0).max(0.0),
            14.0,
        ),
        format!(
            "{COPY_DROPPED_PREFIX}：{} {COPY_UNIT_COUNT}",
            state.dropped_trigger_count
        ),
        10.5,
        if state.dropped_trigger_count > 0 {
            style.status_warn
        } else {
            style.text_secondary
        },
    ));

    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(side_x + 10.0, body_y + 144.0),
        end: Vec2::new(side_x + side_w - 10.0, body_y + 144.0),
        color: style.divider,
        width: style.stroke_base,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        clamped_rect(
            side_x + 12.0,
            body_y + 154.0,
            (side_w - 24.0).max(0.0),
            14.0,
        ),
        COPY_STATUS_TITLE,
        10.5,
        style.text_primary,
    ));

    let online_f = state.online_count as usize;
    let total_f = (state.total_count as usize).max(1);
    let remaining = total_f.saturating_sub(online_f);
    let wind_n = usize::from(remaining >= 1);
    let cal_n = usize::from(remaining >= 2);
    let off_n = remaining.saturating_sub(wind_n + cal_n);
    let status_rows = [
        (copy_value("status_online"), online_f, style.status_ok),
        (copy_value("status_wind_noise"), wind_n, style.status_warn),
        (copy_value("status_cal_expired"), cal_n, style.status_warn),
        (copy_value("status_offline"), off_n, style.status_err),
    ];
    for (idx, (label, count, color)) in status_rows.iter().enumerate() {
        let ry = body_y + 180.0 + (idx as f32) * 38.0;
        if ry + 32.0 > body_y + body_h - 8.0 {
            break;
        }
        cmds.push(Draw2dCommand::text(
            clamped_rect(side_x + 12.0, ry, (side_w - 64.0).max(0.0), 14.0),
            *label,
            10.0,
            style.text_secondary,
        ));
        cmds.push(Draw2dCommand::text(
            clamped_rect(side_x + side_w - 48.0, ry, 36.0, 14.0),
            format!("{count}"),
            10.0,
            *color,
        ));
        let bar_bg_w = (side_w - 24.0).max(20.0);
        let fill_w = bar_bg_w * ((*count as f32) / (total_f as f32)).clamp(0.0, 1.0);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: clamped_rect(side_x + 12.0, ry + 17.0, bar_bg_w, 7.0),
            radii: [3.5; 4],
            fill: style.sunken_bg,
            stroke: style.none,
            stroke_width: 0.0,
            opacity: 1.0,
        });
        if fill_w > 0.5 {
            cmds.push(Draw2dCommand::RoundedRect {
                rect: clamped_rect(side_x + 12.0, ry + 17.0, fill_w, 7.0),
                radii: [3.5; 4],
                fill: *color,
                stroke: style.none,
                stroke_width: 0.0,
                opacity: 1.0,
            });
        }
    }

    let footer_y = body_y + body_h + 8.0;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: clamped_rect(pad, footer_y, inner_w, footer_h),
        radii: [5.0; 4],
        fill: style.accent_soft,
        stroke: style.border_subtle,
        stroke_width: style.stroke_base,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        clamped_rect(pad + 12.0, footer_y + 9.0, (inner_w - 24.0).max(0.0), 16.0),
        format!(
            "{}：{station_display}  ·  {}：{} / {}  ·  {}：{stalta:.2} {COPY_UNIT_RATIO}  ·  {}：{az_deg:.1} {COPY_UNIT_DEG}",
            COPY_STATION_PREFIX,
            COPY_ONLINE_PREFIX,
            state.online_count,
            state.total_count,
            copy_value("metric_stalta"),
            copy_value("metric_azimuth"),
        ),
        10.0,
        style.text_primary,
    ));

    let within_budget = cmds.len() <= INFRASOUND_ARRAY_MAX_DRAW_COMMANDS;
    cmds.truncate(INFRASOUND_ARRAY_MAX_DRAW_COMMANDS);
    let stats = ArrayMonitorRenderStats {
        total_commands: cmds.len(),
        within_budget,
    };
    (cmds, stats)
}
