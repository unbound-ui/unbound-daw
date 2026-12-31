use crate::views::studio_theme::{DawThemeId, StudioThemeTokens};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use super::copy::{
    COPY_AXIS_AMP, COPY_AXIS_ANGLE, COPY_AXIS_DEPTH, COPY_AXIS_TIME, COPY_FOOTER_GRID,
    COPY_FOOTER_SAMPLES, COPY_GATE_A_SHORT, COPY_GATE_B_SHORT, COPY_GATE_IDLE, COPY_GATE_TRIGGERED,
    COPY_MATERIAL_PREFIX, COPY_PARAM_BAR_PREFIX, COPY_PLAN_PREFIX, COPY_SCALE_HIGH, COPY_SCALE_LOW,
    COPY_THEME_DARK, COPY_THEME_HC, COPY_THEME_LIGHT, COPY_THEME_WARM, COPY_UNIT_DEG, COPY_UNIT_MM,
    COPY_UNIT_PERCENT, COPY_UNIT_US, copy_value,
};
use super::state::{
    GateOverlayVm, MAX_ASCAN_POLYLINE_POINTS, PautScanRenderStats, PautScanViewport,
    ULTRASONIC_PAUT_SCAN_MAX_DRAW_COMMANDS, UltrasonicPautScanViewState,
    compute_sector_downsample_dims, sample_ascan_bucket, sample_sector_cell, sanitize_metric,
    sanitize_unit_value,
};

struct PautThemeStyle {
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
    on_accent: Draw2dColor,
    status_ok: Draw2dColor,
    status_ok_soft: Draw2dColor,
    status_warn: Draw2dColor,
    status_error: Draw2dColor,
    status_error_soft: Draw2dColor,
    none: Draw2dColor,
}

fn resolve_theme_style(theme: DawThemeId) -> PautThemeStyle {
    let tokens = StudioThemeTokens::for_theme(theme);
    let is_hc = tokens.id.is_high_contrast();
    let (stroke_base, stroke_strong, cell_opacity_floor, theme_label) = match tokens.id {
        DawThemeId::Dark => (1.0, 1.75, 0.34, COPY_THEME_DARK),
        DawThemeId::Light => (1.0, 1.75, 0.44, COPY_THEME_LIGHT),
        DawThemeId::WarmAnalog => (1.1, 1.85, 0.38, COPY_THEME_WARM),
        DawThemeId::HighContrast => (1.75, 2.5, 0.72, COPY_THEME_HC),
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
    PautThemeStyle {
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
        on_accent: Draw2dColor::Token(Token::ON_PRIMARY),
        status_ok: Draw2dColor::Token(Token::SUCCESS),
        status_ok_soft: Draw2dColor::Token(Token::SUCCESS_SOFT),
        status_warn: Draw2dColor::Token(Token::WARNING),
        status_error: Draw2dColor::Token(Token::ERROR),
        status_error_soft: Draw2dColor::Token(Token::ERROR_SOFT),
        none: Draw2dColor::Token(Token::NONE),
    }
}

fn clamped_rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::new(x, y, w.max(0.0), h.max(0.0))
}

fn intensity_color_and_opacity(value: f32, style: &PautThemeStyle) -> (Draw2dColor, f32) {
    let v = value.clamp(0.0, 1.0);
    let opacity = (style.cell_opacity_floor + v * (1.0 - style.cell_opacity_floor)).clamp(0.0, 1.0);
    let color = if v < 0.20 {
        Draw2dColor::Token(Token::SURFACE_SUNKEN)
    } else if v < 0.42 {
        Draw2dColor::Token(Token::SECONDARY_SOFT)
    } else if v < 0.62 {
        Draw2dColor::Token(Token::ACCENT)
    } else if v < 0.78 {
        Draw2dColor::Token(Token::SUCCESS)
    } else if v < 0.90 {
        Draw2dColor::Token(Token::WARNING)
    } else {
        Draw2dColor::Token(Token::ERROR)
    };
    (color, opacity)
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
    style: &PautThemeStyle,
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
        rect: clamped_rect(x + 2.0, y + 6.0, 3.0, (h - 12.0).max(0.0)),
        radii: [1.5; 4],
        fill: accent_color,
        stroke: style.none,
        stroke_width: 0.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        clamped_rect(x + 12.0, y + 6.0, (w - 18.0).max(0.0), 14.0),
        label,
        10.0,
        style.text_secondary,
    ));
    cmds.push(Draw2dCommand::text(
        clamped_rect(x + 12.0, y + 22.0, (w - 18.0).max(0.0), 18.0),
        value_text,
        12.5,
        style.text_primary,
    ));
}

fn push_gate_overlay(
    cmds: &mut Vec<Draw2dCommand>,
    plot_x: f32,
    plot_y: f32,
    plot_w: f32,
    plot_h: f32,
    gate: GateOverlayVm,
    gate_label: &str,
    color: Draw2dColor,
    style: &PautThemeStyle,
) {
    let start_r = sanitize_unit_value(gate.start_ratio);
    let end_r = sanitize_unit_value(gate.end_ratio).max((start_r + 0.02).min(1.0));
    let thresh_r = sanitize_unit_value(gate.threshold_ratio);
    let gx0 = plot_x + start_r * plot_w;
    let gx1 = plot_x + end_r * plot_w;
    let gw = (gx1 - gx0).max(2.0);
    let gy = plot_y + (1.0 - thresh_r) * plot_h;
    cmds.push(Draw2dCommand::Rect {
        rect: clamped_rect(gx0, gy, gw, (plot_y + plot_h - gy).max(1.0)),
        fill: color,
        stroke: style.none,
        stroke_width: 0.0,
        opacity: 0.16,
    });
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(gx0, gy),
        end: Vec2::new(gx1, gy),
        color,
        width: style.stroke_strong,
        opacity: 0.95,
    });
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(gx0, (gy - 5.0).max(plot_y)),
        end: Vec2::new(gx0, (gy + 5.0).min(plot_y + plot_h)),
        color,
        width: style.stroke_base,
        opacity: 0.95,
    });
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(gx1, (gy - 5.0).max(plot_y)),
        end: Vec2::new(gx1, (gy + 5.0).min(plot_y + plot_h)),
        color,
        width: style.stroke_base,
        opacity: 0.95,
    });
    let state_tag = if gate.triggered {
        COPY_GATE_TRIGGERED
    } else {
        COPY_GATE_IDLE
    };
    cmds.push(Draw2dCommand::text(
        clamped_rect(
            gx0 + 3.0,
            (gy - 15.0).max(plot_y + 2.0),
            (gw + 48.0).min(plot_w),
            13.0,
        ),
        format!("{gate_label}·{state_tag}"),
        9.5,
        color,
    ));
}

pub fn render_ultrasonic_paut_scan_view(
    state: &UltrasonicPautScanViewState,
    viewport: PautScanViewport,
    theme: DawThemeId,
) -> (Vec<Draw2dCommand>, PautScanRenderStats) {
    if !viewport.width.is_finite()
        || !viewport.height.is_finite()
        || viewport.width <= 0.0
        || viewport.height <= 0.0
    {
        return (
            Vec::new(),
            PautScanRenderStats {
                total_commands: 0,
                sector_cells_rendered: 0,
                within_budget: true,
            },
        );
    }

    let style = resolve_theme_style(theme);
    let mut cmds = Vec::with_capacity(256);
    let pad = 12.0_f32;
    let vw = viewport.width;
    let vh = viewport.height;
    let inner_w = (vw - pad * 2.0).max(0.0);
    let has_sector = state.sector_beam_count > 0
        && state.sector_depth_bins > 0
        && !state.sector_cells.is_empty();
    let has_ascan = !state.ascan_samples.is_empty();

    cmds.push(Draw2dCommand::RoundedRect {
        rect: clamped_rect(0.0, 0.0, vw, vh),
        radii: [8.0; 4],
        fill: style.canvas_bg,
        stroke: style.border_subtle,
        stroke_width: style.stroke_base,
        opacity: 1.0,
    });

    let header_h = 46.0_f32;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: clamped_rect(pad, pad, inner_w, header_h),
        radii: [6.0; 4],
        fill: style.panel_bg,
        stroke: style.border_subtle,
        stroke_width: style.stroke_base,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        clamped_rect(pad + 12.0, pad + 7.0, (inner_w * 0.60).max(0.0), 18.0),
        copy_value("panel_title"),
        14.0,
        style.text_primary,
    ));
    let subtitle = format!(
        "{COPY_PLAN_PREFIX}：{}  ·  {COPY_MATERIAL_PREFIX}：{}",
        state.plan_name_zh, state.material_name_zh
    );
    cmds.push(Draw2dCommand::text(
        clamped_rect(pad + 12.0, pad + 26.0, (inner_w * 0.62).max(0.0), 14.0),
        subtitle,
        10.5,
        style.text_secondary,
    ));

    let badge_w = 152.0_f32.min((inner_w * 0.28).max(0.0));
    let badge_x = (pad + inner_w - badge_w - 10.0).max(pad + 12.0);
    let (status_fill, status_fg, status_text) = if state.coupling_lost {
        (
            style.status_error_soft,
            style.status_error,
            copy_value("status_decoupled"),
        )
    } else {
        (
            style.status_ok_soft,
            style.status_ok,
            copy_value("status_coupled"),
        )
    };
    cmds.push(Draw2dCommand::RoundedRect {
        rect: clamped_rect(badge_x, pad + 11.0, badge_w, 24.0),
        radii: [12.0; 4],
        fill: status_fill,
        stroke: status_fg,
        stroke_width: style.stroke_base,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(badge_x + 12.0, pad + 23.0),
        radius: 3.5,
        fill: status_fg,
        stroke: style.none,
        stroke_width: 0.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        clamped_rect(badge_x + 22.0, pad + 16.0, (badge_w - 28.0).max(0.0), 14.0),
        format!("{status_text} · {}", style.theme_label),
        10.0,
        status_fg,
    ));

    let thickness = sanitize_metric(state.thickness_mm, 25.0).max(0.0);
    let angle = sanitize_metric(state.active_angle_deg, 55.0).clamp(0.0, 89.0);
    let gate_a_peak = sanitize_metric(state.gate_a_peak_percent, 0.0).clamp(0.0, 200.0);
    let gate_b_peak = sanitize_metric(state.gate_b_peak_percent, 0.0).clamp(0.0, 200.0);
    let gate_a_tof = sanitize_metric(state.gate_a_tof_us, 0.0).max(0.0);

    let tab_y = pad + header_h + 8.0;
    let tab_h = 26.0_f32;
    let tab_w = 116.0_f32;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: clamped_rect(pad, tab_y, tab_w, tab_h),
        radii: [5.0; 4],
        fill: style.accent,
        stroke: style.border_strong,
        stroke_width: style.stroke_base,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        clamped_rect(pad + 10.0, tab_y + 5.0, tab_w - 20.0, 16.0),
        copy_value("tab_sscan"),
        11.0,
        style.on_accent,
    ));
    cmds.push(Draw2dCommand::RoundedRect {
        rect: clamped_rect(pad + tab_w + 8.0, tab_y, tab_w, tab_h),
        radii: [5.0; 4],
        fill: style.card_bg,
        stroke: style.border_subtle,
        stroke_width: style.stroke_base,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        clamped_rect(pad + tab_w + 18.0, tab_y + 5.0, tab_w - 20.0, 16.0),
        copy_value("tab_ascan"),
        11.0,
        style.text_secondary,
    ));

    let param_x = pad + tab_w * 2.0 + 16.0;
    let param_w = (pad + inner_w - param_x).max(0.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: clamped_rect(param_x, tab_y, param_w, tab_h),
        radii: [5.0; 4],
        fill: style.card_bg,
        stroke: style.border_subtle,
        stroke_width: style.stroke_base,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        clamped_rect(param_x + 10.0, tab_y + 6.0, (param_w - 20.0).max(0.0), 14.0),
        format!(
            "{COPY_PARAM_BAR_PREFIX}：{} {thickness:.1} {COPY_UNIT_MM}  ·  {} {angle:.1} {COPY_UNIT_DEG}",
            copy_value("metric_thickness"),
            copy_value("metric_angle"),
        ),
        10.0,
        style.text_secondary,
    ));

    let kpi_y = tab_y + tab_h + 8.0;
    let kpi_h = 46.0_f32;
    let kpi_gap = 8.0_f32;
    let kpi_w = ((inner_w - kpi_gap * 4.0) / 5.0).max(0.0);
    let gate_a_color = if state.gate_a_overlay.triggered {
        style.status_error
    } else {
        style.accent
    };
    let gate_b_color = if state.coupling_lost {
        style.status_error
    } else if state.gate_b_overlay.triggered {
        style.status_ok
    } else {
        style.status_warn
    };

    push_metric_card(
        &mut cmds,
        pad,
        kpi_y,
        kpi_w,
        kpi_h,
        copy_value("metric_gate_a"),
        format!("{gate_a_peak:.1} {COPY_UNIT_PERCENT}"),
        gate_a_color,
        &style,
    );
    push_metric_card(
        &mut cmds,
        pad + (kpi_w + kpi_gap),
        kpi_y,
        kpi_w,
        kpi_h,
        copy_value("metric_gate_b"),
        format!("{gate_b_peak:.1} {COPY_UNIT_PERCENT}"),
        gate_b_color,
        &style,
    );
    push_metric_card(
        &mut cmds,
        pad + (kpi_w + kpi_gap) * 2.0,
        kpi_y,
        kpi_w,
        kpi_h,
        copy_value("metric_tof"),
        format!("{gate_a_tof:.2} {COPY_UNIT_US}"),
        style.accent,
        &style,
    );
    push_metric_card(
        &mut cmds,
        pad + (kpi_w + kpi_gap) * 3.0,
        kpi_y,
        kpi_w,
        kpi_h,
        copy_value("metric_angle"),
        format!("{angle:.1} {COPY_UNIT_DEG}"),
        style.accent,
        &style,
    );
    push_metric_card(
        &mut cmds,
        pad + (kpi_w + kpi_gap) * 4.0,
        kpi_y,
        kpi_w,
        kpi_h,
        copy_value("metric_thickness"),
        format!("{thickness:.1} {COPY_UNIT_MM}"),
        style.status_ok,
        &style,
    );

    let body_y = kpi_y + kpi_h + 10.0;
    let footer_h = 34.0_f32;
    let body_h = (vh - body_y - footer_h - pad - 8.0).max(100.0);
    let scale_w = 50.0_f32;
    let sscan_panel_w = ((inner_w - scale_w - 16.0) * 0.54).max(140.0);
    let ascan_panel_w = (inner_w - sscan_panel_w - scale_w - 16.0).max(140.0);

    cmds.push(Draw2dCommand::RoundedRect {
        rect: clamped_rect(pad, body_y, sscan_panel_w, body_h),
        radii: [6.0; 4],
        fill: style.sunken_bg,
        stroke: style.border_subtle,
        stroke_width: style.stroke_base,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        clamped_rect(
            pad + 10.0,
            body_y + 6.0,
            (sscan_panel_w - 20.0).max(0.0),
            14.0,
        ),
        format!("{} · {COPY_AXIS_DEPTH}", copy_value("tab_sscan")),
        10.5,
        style.text_primary,
    ));
    cmds.push(Draw2dCommand::text(
        clamped_rect(
            pad + 10.0,
            body_y + body_h - 17.0,
            (sscan_panel_w - 20.0).max(0.0),
            13.0,
        ),
        COPY_AXIS_ANGLE,
        9.5,
        style.text_secondary,
    ));

    let s_plot_x = pad + 12.0;
    let s_plot_y = body_y + 26.0;
    let s_plot_w = (sscan_panel_w - 24.0).max(0.0);
    let s_plot_h = (body_h - 48.0).max(0.0);

    let reserved_for_rest = 80_usize;
    let max_sector_budget = ULTRASONIC_PAUT_SCAN_MAX_DRAW_COMMANDS
        .saturating_sub(cmds.len())
        .saturating_sub(reserved_for_rest);
    let mut sector_cells_rendered = 0_usize;

    if !has_sector {
        cmds.push(Draw2dCommand::RoundedRect {
            rect: clamped_rect(s_plot_x, s_plot_y, s_plot_w, s_plot_h),
            radii: [4.0; 4],
            fill: style.panel_bg,
            stroke: style.divider,
            stroke_width: style.stroke_base,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            clamped_rect(
                s_plot_x + 16.0,
                s_plot_y + (s_plot_h * 0.5 - 10.0).max(0.0),
                (s_plot_w - 32.0).max(0.0),
                20.0,
            ),
            copy_value("empty_scan"),
            12.5,
            style.text_secondary,
        ));
    } else {
        let (beams, depths) = compute_sector_downsample_dims(
            state.sector_beam_count,
            state.sector_depth_bins,
            state.sector_cells.len(),
            max_sector_budget,
        );
        let origin_x = s_plot_x + s_plot_w * 0.14;
        let origin_y = s_plot_y + 8.0;
        let max_radius = (s_plot_h - 16.0).min((s_plot_w * 0.84) / 0.88).max(24.0);
        let min_radius = max_radius * 0.14;
        let angle_start_rad = 18.0_f32.to_radians();
        let angle_end_rad = 64.0_f32.to_radians();

        if beams > 0 && depths > 0 {
            let radial_step = (max_radius - min_radius) / (depths as f32);
            let angle_span = angle_end_rad - angle_start_rad;
            for d in 0..depths {
                let r_mid = min_radius + ((d as f32) + 0.5) * radial_step;
                let arc_w = ((r_mid * angle_span) / (beams as f32)).max(2.0);
                let cell_h = (radial_step * 0.96).max(2.0);
                for b in 0..beams {
                    let frac = ((b as f32) + 0.5) / (beams as f32);
                    let theta = angle_start_rad + frac * angle_span;
                    let cx = origin_x + r_mid * theta.sin();
                    let cy = origin_y + r_mid * theta.cos();
                    let amp = sample_sector_cell(state, b, d, beams, depths);
                    let (fill, opacity) = intensity_color_and_opacity(amp, &style);
                    cmds.push(Draw2dCommand::Rect {
                        rect: clamped_rect(cx - arc_w * 0.5, cy - cell_h * 0.5, arc_w, cell_h),
                        fill,
                        stroke: style.none,
                        stroke_width: 0.0,
                        opacity,
                    });
                    sector_cells_rendered += 1;
                }
            }
        }

        let left_end = Vec2::new(
            origin_x + max_radius * angle_start_rad.sin(),
            origin_y + max_radius * angle_start_rad.cos(),
        );
        let right_end = Vec2::new(
            origin_x + max_radius * angle_end_rad.sin(),
            origin_y + max_radius * angle_end_rad.cos(),
        );
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(origin_x, origin_y),
            end: left_end,
            color: style.border_strong,
            width: style.stroke_base,
            opacity: 0.85,
        });
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(origin_x, origin_y),
            end: right_end,
            color: style.border_strong,
            width: style.stroke_base,
            opacity: 0.85,
        });
        let active_frac = ((angle - 40.0) / 30.0).clamp(0.0, 1.0);
        let active_rad = angle_start_rad + active_frac * (angle_end_rad - angle_start_rad);
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(origin_x, origin_y),
            end: Vec2::new(
                origin_x + max_radius * active_rad.sin(),
                origin_y + max_radius * active_rad.cos(),
            ),
            color: style.status_warn,
            width: style.stroke_strong,
            opacity: 0.95,
        });
        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(origin_x, origin_y),
            radius: 4.0,
            fill: style.accent,
            stroke: style.on_accent,
            stroke_width: 1.0,
            opacity: 1.0,
        });
    }

    let scale_x = pad + sscan_panel_w + 8.0;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: clamped_rect(scale_x, body_y, scale_w, body_h),
        radii: [6.0; 4],
        fill: style.panel_bg,
        stroke: style.border_subtle,
        stroke_width: style.stroke_base,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        clamped_rect(scale_x + 4.0, body_y + 5.0, scale_w - 8.0, 13.0),
        COPY_SCALE_HIGH,
        9.0,
        style.text_secondary,
    ));
    let bar_steps = 10_usize;
    let bar_y = body_y + 22.0;
    let bar_h = (body_h - 42.0).max(12.0);
    let step_h = bar_h / (bar_steps as f32);
    for idx in 0..bar_steps {
        let norm = 1.0 - (idx as f32) / ((bar_steps - 1).max(1) as f32);
        let (fill, opacity) = intensity_color_and_opacity(norm, &style);
        cmds.push(Draw2dCommand::Rect {
            rect: clamped_rect(
                scale_x + 11.0,
                bar_y + (idx as f32) * step_h,
                scale_w - 22.0,
                (step_h - 1.0).max(1.0),
            ),
            fill,
            stroke: style.none,
            stroke_width: 0.0,
            opacity,
        });
    }
    cmds.push(Draw2dCommand::text(
        clamped_rect(scale_x + 4.0, body_y + body_h - 16.0, scale_w - 8.0, 13.0),
        COPY_SCALE_LOW,
        9.0,
        style.text_secondary,
    ));

    let ascan_x = scale_x + scale_w + 8.0;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: clamped_rect(ascan_x, body_y, ascan_panel_w, body_h),
        radii: [6.0; 4],
        fill: style.sunken_bg,
        stroke: style.border_subtle,
        stroke_width: style.stroke_base,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        clamped_rect(
            ascan_x + 10.0,
            body_y + 6.0,
            (ascan_panel_w * 0.55).max(0.0),
            14.0,
        ),
        format!("{} · {COPY_AXIS_AMP}", copy_value("tab_ascan")),
        10.5,
        style.text_primary,
    ));
    cmds.push(Draw2dCommand::text(
        clamped_rect(
            ascan_x + ascan_panel_w * 0.58,
            body_y + 6.0,
            (ascan_panel_w * 0.40).max(0.0),
            14.0,
        ),
        copy_value("label_dac_curve"),
        9.5,
        style.status_warn,
    ));
    cmds.push(Draw2dCommand::text(
        clamped_rect(
            ascan_x + 10.0,
            body_y + body_h - 17.0,
            (ascan_panel_w - 20.0).max(0.0),
            13.0,
        ),
        COPY_AXIS_TIME,
        9.5,
        style.text_secondary,
    ));

    let a_plot_x = ascan_x + 12.0;
    let a_plot_y = body_y + 26.0;
    let a_plot_w = (ascan_panel_w - 24.0).max(0.0);
    let a_plot_h = (body_h - 48.0).max(0.0);

    for step in 1..4_usize {
        let frac = (step as f32) / 4.0;
        let gy = a_plot_y + frac * a_plot_h;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(a_plot_x, gy),
            end: Vec2::new(a_plot_x + a_plot_w, gy),
            color: style.divider,
            width: style.stroke_base,
            opacity: 0.55,
        });
        let gx = a_plot_x + frac * a_plot_w;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(gx, a_plot_y),
            end: Vec2::new(gx, a_plot_y + a_plot_h),
            color: style.divider,
            width: style.stroke_base,
            opacity: 0.55,
        });
    }

    let dac_points_count = 16_usize;
    let mut dac_points = Vec::with_capacity(dac_points_count);
    for idx in 0..dac_points_count {
        let t = (idx as f32) / ((dac_points_count - 1) as f32);
        let dac_amp = (0.86 * (-1.15 * t).exp()).clamp(0.18, 0.92);
        dac_points.push(Vec2::new(
            a_plot_x + t * a_plot_w,
            a_plot_y + (1.0 - dac_amp) * a_plot_h,
        ));
    }
    cmds.push(Draw2dCommand::Polyline {
        points: dac_points,
        color: style.status_warn,
        width: style.stroke_base + 0.5,
        closed: false,
        opacity: 0.9,
    });

    push_gate_overlay(
        &mut cmds,
        a_plot_x,
        a_plot_y,
        a_plot_w,
        a_plot_h,
        state.gate_a_overlay,
        COPY_GATE_A_SHORT,
        gate_a_color,
        &style,
    );
    push_gate_overlay(
        &mut cmds,
        a_plot_x,
        a_plot_y,
        a_plot_w,
        a_plot_h,
        state.gate_b_overlay,
        COPY_GATE_B_SHORT,
        gate_b_color,
        &style,
    );

    if !has_ascan {
        cmds.push(Draw2dCommand::text(
            clamped_rect(
                a_plot_x + 12.0,
                a_plot_y + (a_plot_h * 0.5 - 10.0).max(0.0),
                (a_plot_w - 24.0).max(0.0),
                18.0,
            ),
            copy_value("empty_scan"),
            11.5,
            style.text_secondary,
        ));
    } else {
        let point_count = state
            .ascan_samples
            .len()
            .min(MAX_ASCAN_POLYLINE_POINTS)
            .max(2);
        let mut wave_points = Vec::with_capacity(point_count);
        for idx in 0..point_count {
            let t = (idx as f32) / ((point_count - 1).max(1) as f32);
            let amp = sample_ascan_bucket(&state.ascan_samples, idx, point_count);
            wave_points.push(Vec2::new(
                a_plot_x + t * a_plot_w,
                a_plot_y + (1.0 - amp) * a_plot_h,
            ));
        }
        cmds.push(Draw2dCommand::Polyline {
            points: wave_points,
            color: style.accent,
            width: style.stroke_strong,
            closed: false,
            opacity: 1.0,
        });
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
            "{COPY_FOOTER_GRID}：{}×{}  ·  {COPY_FOOTER_SAMPLES}：{}  ·  {}：{status_text}",
            state.sector_beam_count,
            state.sector_depth_bins,
            state.ascan_samples.len(),
            copy_value("label_dac_curve"),
        ),
        10.0,
        style.text_primary,
    ));

    let within_budget = cmds.len() <= ULTRASONIC_PAUT_SCAN_MAX_DRAW_COMMANDS;
    cmds.truncate(ULTRASONIC_PAUT_SCAN_MAX_DRAW_COMMANDS);
    let stats = PautScanRenderStats {
        total_commands: cmds.len(),
        sector_cells_rendered,
        within_budget,
    };
    (cmds, stats)
}
