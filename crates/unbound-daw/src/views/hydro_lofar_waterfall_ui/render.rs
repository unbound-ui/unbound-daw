use crate::views::studio_theme::{DawThemeId, StudioThemeTokens};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use super::copy::{
    COPY_ARRAY_PREFIX, COPY_AXIS_FREQ, COPY_AXIS_TIME, COPY_CHANNEL_IDLE, COPY_CHANNEL_ONLINE,
    COPY_NO_TONALS, COPY_RANGE_HIGH, COPY_RANGE_LOW, COPY_RANGE_MID, COPY_THEME_DARK,
    COPY_THEME_HC, COPY_THEME_LIGHT, COPY_THEME_WARM, COPY_UNIT_DB, COPY_UNIT_DBFS,
    COPY_UNIT_EVENT, COPY_UNIT_HZ, COPY_UNIT_MS, copy_value,
};
use super::state::{
    HYDRO_LOFAR_MAX_DRAW_COMMANDS, HydroLofarViewState, LofarRenderStats,
    MAX_TONAL_MARKERS_RENDERED, WaterfallViewport, compute_downsample_dims, sample_waterfall_cell,
    sanitize_metric,
};

struct LofarThemeStyle {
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
    none: Draw2dColor,
}

fn resolve_theme_style(theme: DawThemeId) -> LofarThemeStyle {
    let tokens = StudioThemeTokens::for_theme(theme);
    let is_hc = tokens.id.is_high_contrast();
    let (stroke_base, stroke_strong, cell_opacity_floor, theme_label) = match tokens.id {
        DawThemeId::Dark => (1.0, 1.5, 0.35, COPY_THEME_DARK),
        DawThemeId::Light => (1.0, 1.5, 0.45, COPY_THEME_LIGHT),
        DawThemeId::WarmAnalog => (1.1, 1.6, 0.40, COPY_THEME_WARM),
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
    LofarThemeStyle {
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
        none: Draw2dColor::Token(Token::NONE),
    }
}

fn clamped_rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::new(x, y, w.max(0.0), h.max(0.0))
}

fn intensity_color_and_opacity(value: f32, style: &LofarThemeStyle) -> (Draw2dColor, f32) {
    let v = value.clamp(0.0, 1.0);
    let opacity = (style.cell_opacity_floor + v * (1.0 - style.cell_opacity_floor)).clamp(0.0, 1.0);
    let color = if v < 0.22 {
        Draw2dColor::Token(Token::SURFACE_SUNKEN)
    } else if v < 0.45 {
        Draw2dColor::Token(Token::SECONDARY_SOFT)
    } else if v < 0.65 {
        Draw2dColor::Token(Token::ACCENT)
    } else if v < 0.82 {
        Draw2dColor::Token(Token::SUCCESS)
    } else if v < 0.92 {
        Draw2dColor::Token(Token::WARNING)
    } else {
        Draw2dColor::Token(Token::ERROR)
    };
    (color, opacity)
}

fn push_metric_card(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    label: &str,
    value_text: String,
    accent_color: Draw2dColor,
    style: &LofarThemeStyle,
) {
    let x = rect.origin.x;
    let y = rect.origin.y;
    let w = rect.size.x.max(0.0);
    let h = rect.size.y.max(0.0);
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
        clamped_rect(x + 12.0, y + 7.0, (w - 18.0).max(0.0), 14.0),
        label,
        10.0,
        style.text_secondary,
    ));
    cmds.push(Draw2dCommand::text(
        clamped_rect(x + 12.0, y + 23.0, (w - 18.0).max(0.0), 18.0),
        value_text,
        12.5,
        style.text_primary,
    ));
}

pub fn render_hydro_lofar_waterfall_view(
    state: &HydroLofarViewState,
    viewport: WaterfallViewport,
    theme: DawThemeId,
) -> (Vec<Draw2dCommand>, LofarRenderStats) {
    if !viewport.width.is_finite()
        || !viewport.height.is_finite()
        || viewport.width <= 0.0
        || viewport.height <= 0.0
    {
        return (
            Vec::new(),
            LofarRenderStats {
                total_commands: 0,
                cells_rendered: 0,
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
    let has_waterfall =
        state.bin_count > 0 && state.row_count > 0 && !state.normalized_cells.is_empty();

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
        clamped_rect(pad + 12.0, pad + 8.0, (inner_w * 0.56).max(0.0), 18.0),
        copy_value("panel_title"),
        14.0,
        style.text_primary,
    ));
    let array_subtitle = format!("{}：{}", COPY_ARRAY_PREFIX, state.array_name);
    cmds.push(Draw2dCommand::text(
        clamped_rect(pad + 12.0, pad + 26.0, (inner_w * 0.56).max(0.0), 14.0),
        array_subtitle,
        10.5,
        style.text_secondary,
    ));

    let badge_w = 104.0_f32.min((inner_w * 0.25).max(0.0));
    let badge_x = (pad + inner_w - badge_w - 10.0).max(pad + 12.0);
    let status_fill = if has_waterfall {
        style.status_ok_soft
    } else {
        style.sunken_bg
    };
    let status_fg = if has_waterfall {
        style.status_ok
    } else {
        style.text_secondary
    };
    let status_label = if has_waterfall {
        COPY_CHANNEL_ONLINE
    } else {
        COPY_CHANNEL_IDLE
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
        format!("{status_label} · {}", style.theme_label),
        10.0,
        status_fg,
    ));

    let tab_y = pad + header_h + 8.0;
    let tab_h = 26.0_f32;
    let tab_w = 112.0_f32;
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
        copy_value("tab_waterfall"),
        11.0,
        style.on_accent,
    ));
    cmds.push(Draw2dCommand::RoundedRect {
        rect: clamped_rect(pad + tab_w + 8.0, tab_y, tab_w + 18.0, tab_h),
        radii: [5.0; 4],
        fill: style.card_bg,
        stroke: style.border_subtle,
        stroke_width: style.stroke_base,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        clamped_rect(pad + tab_w + 18.0, tab_y + 5.0, tab_w - 2.0, 16.0),
        copy_value("tab_tonals"),
        11.0,
        style.text_secondary,
    ));

    let kpi_y = tab_y + tab_h + 8.0;
    let kpi_h = 46.0_f32;
    let kpi_gap = 8.0_f32;
    let kpi_w = ((inner_w - kpi_gap * 3.0) / 4.0).max(0.0);
    let rms = sanitize_metric(state.beam_rms_dbfs, -96.0);
    let snr = sanitize_metric(state.snr_estimate_db, 0.0);
    let ssp = sanitize_metric(state.sound_speed_m_s, 1500.0);

    push_metric_card(
        &mut cmds,
        clamped_rect(pad, kpi_y, kpi_w, kpi_h),
        copy_value("metric_spl"),
        format!("{rms:.1} {COPY_UNIT_DBFS}"),
        style.accent,
        &style,
    );
    push_metric_card(
        &mut cmds,
        clamped_rect(pad + (kpi_w + kpi_gap), kpi_y, kpi_w, kpi_h),
        copy_value("metric_snr"),
        format!("{snr:+.1} {COPY_UNIT_DB}"),
        style.status_ok,
        &style,
    );
    push_metric_card(
        &mut cmds,
        clamped_rect(pad + (kpi_w + kpi_gap) * 2.0, kpi_y, kpi_w, kpi_h),
        copy_value("metric_sound_speed"),
        format!("{ssp:.1} {COPY_UNIT_MS}"),
        style.accent,
        &style,
    );
    let event_color = if state.transient_events > 0 {
        style.status_warn
    } else {
        style.status_ok
    };
    push_metric_card(
        &mut cmds,
        clamped_rect(pad + (kpi_w + kpi_gap) * 3.0, kpi_y, kpi_w, kpi_h),
        copy_value("metric_transients"),
        format!("{} {COPY_UNIT_EVENT}", state.transient_events),
        event_color,
        &style,
    );

    let body_y = kpi_y + kpi_h + 10.0;
    let footer_h = 34.0_f32;
    let body_h = (vh - body_y - footer_h - pad - 8.0).max(80.0);
    let scale_w = 54.0_f32;
    let right_panel_w = 186.0_f32.min((inner_w * 0.28).max(120.0));
    let wf_panel_w = (inner_w - scale_w - right_panel_w - 16.0).max(120.0);

    cmds.push(Draw2dCommand::RoundedRect {
        rect: clamped_rect(pad, body_y, wf_panel_w, body_h),
        radii: [6.0; 4],
        fill: style.sunken_bg,
        stroke: style.border_subtle,
        stroke_width: style.stroke_base,
        opacity: 1.0,
    });

    let plot_x = pad + 10.0;
    let plot_y = body_y + 24.0;
    let plot_w = (wf_panel_w - 20.0).max(0.0);
    let plot_h = (body_h - 44.0).max(0.0);

    cmds.push(Draw2dCommand::text(
        clamped_rect(plot_x, body_y + 5.0, (plot_w * 0.5).max(0.0), 14.0),
        COPY_AXIS_TIME,
        10.0,
        style.text_secondary,
    ));
    cmds.push(Draw2dCommand::text(
        clamped_rect(plot_x, body_y + body_h - 17.0, plot_w, 13.0),
        COPY_AXIS_FREQ,
        9.5,
        style.text_secondary,
    ));

    let reserved_for_rest = 120_usize;
    let max_cell_budget = HYDRO_LOFAR_MAX_DRAW_COMMANDS
        .saturating_sub(cmds.len())
        .saturating_sub(reserved_for_rest);
    let mut cells_rendered = 0_usize;

    if !has_waterfall {
        cmds.push(Draw2dCommand::RoundedRect {
            rect: clamped_rect(plot_x, plot_y, plot_w, plot_h),
            radii: [4.0; 4],
            fill: style.panel_bg,
            stroke: style.divider,
            stroke_width: style.stroke_base,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            clamped_rect(
                plot_x + 16.0,
                plot_y + (plot_h * 0.5 - 10.0).max(0.0),
                (plot_w - 32.0).max(0.0),
                20.0,
            ),
            copy_value("empty_waterfall"),
            12.5,
            style.text_secondary,
        ));
    } else {
        let (cols, rows) = compute_downsample_dims(
            state.bin_count,
            state.row_count,
            state.normalized_cells.len(),
            max_cell_budget,
        );
        if cols > 0 && rows > 0 {
            let cell_w = plot_w / (cols as f32);
            let cell_h = plot_h / (rows as f32);
            for r in 0..rows {
                let cy = plot_y + (r as f32) * cell_h;
                for c in 0..cols {
                    let cx = plot_x + (c as f32) * cell_w;
                    let energy = sample_waterfall_cell(state, r, c, rows, cols);
                    let (fill, opacity) = intensity_color_and_opacity(energy, &style);
                    cmds.push(Draw2dCommand::Rect {
                        rect: clamped_rect(
                            cx,
                            cy,
                            (cell_w - 0.5).max(0.5),
                            (cell_h - 0.5).max(0.5),
                        ),
                        fill,
                        stroke: style.none,
                        stroke_width: 0.0,
                        opacity,
                    });
                    cells_rendered += 1;
                }
            }
        }
    }

    let markers_to_draw = state.tonal_markers.len().min(MAX_TONAL_MARKERS_RENDERED);
    let max_freq = state
        .tonal_markers
        .iter()
        .take(markers_to_draw)
        .map(|m| sanitize_metric(m.frequency_hz, 0.0))
        .fold(1000.0_f32, f32::max)
        .max(1.0);

    for marker in state.tonal_markers.iter().take(markers_to_draw) {
        let freq = sanitize_metric(marker.frequency_hz, 0.0).clamp(0.0, max_freq);
        let ratio = (freq / max_freq).clamp(0.0, 1.0);
        let mx = plot_x + ratio * plot_w;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(mx, plot_y),
            end: Vec2::new(mx, plot_y + plot_h),
            color: style.accent,
            width: style.stroke_strong,
            opacity: 0.9,
        });
        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(mx, plot_y + 8.0),
            radius: 3.5,
            fill: style.accent,
            stroke: style.on_accent,
            stroke_width: 0.75,
            opacity: 1.0,
        });
    }

    let scale_x = pad + wf_panel_w + 8.0;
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
        COPY_RANGE_HIGH,
        9.0,
        style.text_secondary,
    ));
    let bar_steps = 12_usize;
    let bar_y = body_y + 22.0;
    let bar_h = (body_h - 42.0).max(12.0);
    let step_h = bar_h / (bar_steps as f32);
    for idx in 0..bar_steps {
        let norm = 1.0 - (idx as f32) / ((bar_steps - 1).max(1) as f32);
        let (fill, opacity) = intensity_color_and_opacity(norm, &style);
        cmds.push(Draw2dCommand::Rect {
            rect: clamped_rect(
                scale_x + 12.0,
                bar_y + (idx as f32) * step_h,
                scale_w - 24.0,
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
        COPY_RANGE_LOW,
        9.0,
        style.text_secondary,
    ));

    let side_x = scale_x + scale_w + 8.0;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: clamped_rect(side_x, body_y, right_panel_w, body_h),
        radii: [6.0; 4],
        fill: style.panel_bg,
        stroke: style.border_subtle,
        stroke_width: style.stroke_base,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        clamped_rect(
            side_x + 10.0,
            body_y + 8.0,
            (right_panel_w - 20.0).max(0.0),
            16.0,
        ),
        copy_value("label_freq_cursor"),
        11.0,
        style.text_primary,
    ));
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(side_x + 8.0, body_y + 28.0),
        end: Vec2::new(side_x + right_panel_w - 8.0, body_y + 28.0),
        color: style.divider,
        width: style.stroke_base,
        opacity: 1.0,
    });

    if markers_to_draw == 0 {
        cmds.push(Draw2dCommand::text(
            clamped_rect(
                side_x + 10.0,
                body_y + 40.0,
                (right_panel_w - 20.0).max(0.0),
                16.0,
            ),
            COPY_NO_TONALS,
            10.5,
            style.text_secondary,
        ));
    } else {
        let row_h = 34.0_f32;
        for (idx, marker) in state.tonal_markers.iter().take(markers_to_draw).enumerate() {
            let ry = body_y + 34.0 + (idx as f32) * (row_h + 4.0);
            if ry + row_h > body_y + body_h - 6.0 {
                break;
            }
            let freq = sanitize_metric(marker.frequency_hz, 0.0);
            let amp = sanitize_metric(marker.amplitude_db, 0.0);
            cmds.push(Draw2dCommand::RoundedRect {
                rect: clamped_rect(side_x + 8.0, ry, (right_panel_w - 16.0).max(0.0), row_h),
                radii: [4.0; 4],
                fill: style.card_bg,
                stroke: style.border_subtle,
                stroke_width: style.stroke_base,
                opacity: 1.0,
            });
            cmds.push(Draw2dCommand::text(
                clamped_rect(
                    side_x + 14.0,
                    ry + 4.0,
                    (right_panel_w - 28.0).max(0.0),
                    13.0,
                ),
                marker.label_zh.as_str(),
                10.0,
                style.text_primary,
            ));
            cmds.push(Draw2dCommand::text(
                clamped_rect(
                    side_x + 14.0,
                    ry + 18.0,
                    (right_panel_w - 28.0).max(0.0),
                    12.0,
                ),
                format!("{freq:.1} {COPY_UNIT_HZ} · {amp:+.1} {COPY_UNIT_DB}"),
                9.5,
                style.text_secondary,
            ));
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
            "{}：{} / {} / {}  ·  {}：{}×{}",
            copy_value("label_dynamic_range"),
            COPY_RANGE_LOW,
            COPY_RANGE_MID,
            COPY_RANGE_HIGH,
            copy_value("tab_waterfall"),
            state.bin_count,
            state.row_count
        ),
        10.0,
        style.text_primary,
    ));

    let within_budget = cmds.len() <= HYDRO_LOFAR_MAX_DRAW_COMMANDS;
    cmds.truncate(HYDRO_LOFAR_MAX_DRAW_COMMANDS);
    let stats = LofarRenderStats {
        total_commands: cmds.len(),
        cells_rendered,
        within_budget,
    };
    (cmds, stats)
}
