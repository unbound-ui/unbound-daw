use crate::views::studio_theme::{DawThemeId, StudioThemeTokens};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use super::copy::{
    COPY_ERR_BUDGET_EXCEEDED, COPY_ERR_INVALID_THEME, COPY_FOOTER_BUDGET_OK,
    COPY_FOOTER_BUDGET_OVER, COPY_FOOTER_RANGE, COPY_FOOTER_VESSEL, COPY_HARMONIC_BPF1,
    COPY_HARMONIC_BPF2, COPY_HARMONIC_SR, COPY_LLOYD_LEGEND, COPY_LLOYD_OFF, COPY_THEME_DARK,
    COPY_THEME_HC, COPY_THEME_LIGHT, COPY_THEME_WARM, COPY_THRESHOLD_LEGEND, COPY_UNIT_DB,
    COPY_UNIT_HZ, COPY_UNIT_METER, DEMON_FREQ_TICKS_ZH, ISO_FREQ_TICKS_ZH, copy_value,
};
use super::state::{
    ISO17208_THIRD_OCTAVE_BANDS, MAX_DEMON_BINS, MAX_THRUSTER_CHANNELS,
    RovCavitationEnvelopeViewState, RovCavitationRenderStats, RovCavitationStageVm,
    RovCavitationTelemetryFrame, RovCavitationViewport, RovThrusterChannelVm, W4_MAX_DRAW2D_OPS,
    sanitize_finite, sanitize_unit,
};

struct RovThemeStyle {
    stroke_base: f32,
    stroke_strong: f32,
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
    secondary_soft: Draw2dColor,
    none: Draw2dColor,
}

struct PillSpec {
    rect: Rect,
    text: String,
    fill: Draw2dColor,
    stroke: Draw2dColor,
    text_color: Draw2dColor,
    font_size: f32,
    weight: u16,
    stroke_width: f32,
}

fn theme_from_index(index: u8) -> Result<DawThemeId, String> {
    match index {
        0 => Ok(DawThemeId::Dark),
        1 => Ok(DawThemeId::Light),
        2 => Ok(DawThemeId::WarmAnalog),
        3 => Ok(DawThemeId::HighContrast),
        _ => Err(String::from(COPY_ERR_INVALID_THEME)),
    }
}

fn resolve_theme_style(theme: DawThemeId) -> RovThemeStyle {
    let tokens = StudioThemeTokens::for_theme(theme);
    let is_hc = tokens.id.is_high_contrast();
    let (stroke_base, stroke_strong, bar_opacity_floor, theme_label) = match tokens.id {
        DawThemeId::Dark => (1.0, 1.8, 0.30, COPY_THEME_DARK),
        DawThemeId::Light => (1.0, 1.8, 0.34, COPY_THEME_LIGHT),
        DawThemeId::WarmAnalog => (1.1, 1.9, 0.32, COPY_THEME_WARM),
        DawThemeId::HighContrast => (1.75, 2.6, 0.50, COPY_THEME_HC),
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
    RovThemeStyle {
        stroke_base,
        stroke_strong,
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
        secondary_soft: Draw2dColor::Token(Token::SECONDARY_SOFT),
        none: Draw2dColor::Token(Token::NONE),
    }
}

fn clamped_rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::new(x, y, w.max(0.0), h.max(0.0))
}

fn stage_colors(stage: RovCavitationStageVm, style: &RovThemeStyle) -> (Draw2dColor, Draw2dColor) {
    match stage {
        RovCavitationStageVm::Silent => (style.status_ok, style.status_ok_soft),
        RovCavitationStageVm::Incipient => (style.accent, style.accent_soft),
        RovCavitationStageVm::Developed => (style.status_warn, style.status_warn_soft),
        RovCavitationStageVm::SuperCavitation => (style.status_error, style.status_error_soft),
    }
}

fn push_pill(cmds: &mut Vec<Draw2dCommand>, spec: PillSpec) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect: spec.rect,
        radii: [6.0; 4],
        fill: spec.fill,
        stroke: spec.stroke,
        stroke_width: spec.stroke_width,
        opacity: 1.0,
    });
    cmds.push(
        Draw2dCommand::text(
            clamped_rect(
                spec.rect.origin.x + 8.0,
                spec.rect.origin.y + 2.0,
                (spec.rect.size.x - 16.0).max(0.0),
                (spec.rect.size.y - 4.0).max(0.0),
            ),
            spec.text,
            spec.font_size,
            spec.text_color,
        )
        .with_weight(spec.weight),
    );
}

fn push_kpi_card(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    label: &str,
    value_text: String,
    accent_color: Draw2dColor,
    style: &RovThemeStyle,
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
            rect.origin.y + 8.0,
            4.0,
            (rect.size.y - 16.0).max(0.0),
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
                rect.origin.y + 6.0,
                (rect.size.x - 20.0).max(0.0),
                18.0,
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
                rect.origin.x + 14.0,
                rect.origin.y + 26.0,
                (rect.size.x - 20.0).max(0.0),
                26.0,
            ),
            value_text,
            18.0,
            style.text_primary,
        )
        .with_weight(700),
    );
}

fn select_active_thruster<'a>(
    state: &RovCavitationEnvelopeViewState,
    frame: &'a RovCavitationTelemetryFrame,
) -> Option<&'a RovThrusterChannelVm> {
    if !frame.has_telemetry || frame.thrusters.is_empty() {
        return None;
    }
    frame
        .thrusters
        .iter()
        .find(|ch| ch.thruster_id == state.selected_thruster_id)
        .or_else(|| frame.thrusters.first())
}

fn worst_stage(frame: &RovCavitationTelemetryFrame) -> RovCavitationStageVm {
    frame
        .thrusters
        .iter()
        .map(|ch| ch.stage)
        .max()
        .unwrap_or(RovCavitationStageVm::Silent)
}

fn render_header(
    cmds: &mut Vec<Draw2dCommand>,
    frame: &RovCavitationTelemetryFrame,
    rect: Rect,
    style: &RovThemeStyle,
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
            clamped_rect(rect.origin.x + 16.0, rect.origin.y + 8.0, 380.0, 24.0),
            String::from(copy_value("title")),
            18.0,
            style.text_primary,
        )
        .with_weight(700),
    );
    cmds.push(
        Draw2dCommand::text(
            clamped_rect(rect.origin.x + 16.0, rect.origin.y + 32.0, 420.0, 18.0),
            String::from(copy_value("subtitle")),
            12.0,
            style.text_secondary,
        )
        .with_weight(400),
    );

    let stage = if frame.has_telemetry {
        worst_stage(frame)
    } else {
        RovCavitationStageVm::Silent
    };
    let (stage_fg, stage_bg) = stage_colors(stage, style);
    let badge_w = 132.0;
    let theme_w = 88.0;
    let right_edge = rect.origin.x + rect.size.x - 16.0;

    push_pill(
        cmds,
        PillSpec {
            rect: clamped_rect(right_edge - theme_w, rect.origin.y + 13.0, theme_w, 28.0),
            text: String::from(style.theme_label),
            fill: style.sunken_bg,
            stroke: style.border_subtle,
            text_color: style.text_secondary,
            font_size: 12.0,
            weight: 600,
            stroke_width: style.stroke_base,
        },
    );
    push_pill(
        cmds,
        PillSpec {
            rect: clamped_rect(
                right_edge - theme_w - 10.0 - badge_w,
                rect.origin.y + 13.0,
                badge_w,
                28.0,
            ),
            text: String::from(stage.label_zh()),
            fill: stage_bg,
            stroke: stage_fg,
            text_color: stage_fg,
            font_size: 12.0,
            weight: 700,
            stroke_width: style.stroke_strong,
        },
    );
}

fn render_kpi_strip(
    cmds: &mut Vec<Draw2dCommand>,
    state: &RovCavitationEnvelopeViewState,
    frame: &RovCavitationTelemetryFrame,
    rect: Rect,
    style: &RovThemeStyle,
) {
    let active = select_active_thruster(state, frame);
    let gap = 10.0;
    let card_w = ((rect.size.x - gap * 4.0) / 5.0).max(0.0);

    let bpf_text = match active {
        Some(ch) => format!("{:.1} {}", sanitize_finite(ch.bpf_hz, 0.0), COPY_UNIT_HZ),
        None => String::from("--"),
    };
    let sr_text = match active {
        Some(ch) => format!(
            "{:.1} {}",
            sanitize_finite(ch.shaft_rate_hz, 0.0),
            COPY_UNIT_HZ
        ),
        None => String::from("--"),
    };
    let depth_text = if frame.has_telemetry {
        format!(
            "{:.0} {}",
            sanitize_finite(frame.depth_m, 0.0),
            COPY_UNIT_METER
        )
    } else {
        String::from("--")
    };
    let sl_text = if frame.has_telemetry {
        format!(
            "{:.1} {}",
            sanitize_finite(frame.broadband_sl_db, 0.0),
            COPY_UNIT_DB
        )
    } else {
        String::from("--")
    };
    let lloyd_text = if !frame.has_telemetry {
        String::from("--")
    } else if state.show_lloyd_correction {
        format!(
            "{:+.1} {}",
            sanitize_finite(frame.lloyd_mirror_corr_db, 0.0),
            COPY_UNIT_DB
        )
    } else {
        String::from(COPY_LLOYD_OFF)
    };

    let stage_accent = match active {
        Some(ch) => stage_colors(ch.stage, style).0,
        None => style.accent,
    };

    let items = [
        ("metric_bpf", bpf_text, stage_accent),
        ("metric_sr", sr_text, style.accent),
        ("metric_depth", depth_text, style.status_ok),
        ("metric_sl", sl_text, style.status_warn),
        ("metric_lloyd", lloyd_text, style.accent),
    ];

    for (idx, (key, value_text, accent_color)) in items.into_iter().enumerate() {
        let card_x = rect.origin.x + (idx as f32) * (card_w + gap);
        push_kpi_card(
            cmds,
            clamped_rect(card_x, rect.origin.y, card_w, rect.size.y),
            copy_value(key),
            value_text,
            accent_color,
            style,
        );
    }
}

fn render_sigma_panel(
    cmds: &mut Vec<Draw2dCommand>,
    state: &RovCavitationEnvelopeViewState,
    frame: &RovCavitationTelemetryFrame,
    rect: Rect,
    style: &RovThemeStyle,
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
            clamped_rect(rect.origin.x + 14.0, rect.origin.y + 10.0, 220.0, 22.0),
            String::from(copy_value("panel_sigma")),
            14.0,
            style.text_primary,
        )
        .with_weight(700),
    );
    if state.show_inception_threshold {
        cmds.push(
            Draw2dCommand::text(
                clamped_rect(
                    rect.origin.x + rect.size.x - 104.0,
                    rect.origin.y + 12.0,
                    92.0,
                    18.0,
                ),
                String::from(COPY_THRESHOLD_LEGEND),
                11.0,
                style.status_warn,
            )
            .with_weight(600),
        );
    }

    if !frame.has_telemetry || frame.thrusters.is_empty() {
        cmds.push(
            Draw2dCommand::text(
                clamped_rect(
                    rect.origin.x + 20.0,
                    rect.origin.y + rect.size.y * 0.48,
                    (rect.size.x - 40.0).max(0.0),
                    24.0,
                ),
                String::from(copy_value("empty_state")),
                13.0,
                style.text_secondary,
            )
            .with_weight(500),
        );
        return 0;
    }

    let count = frame.thrusters.len().min(MAX_THRUSTER_CHANNELS);
    let inner_y = rect.origin.y + 40.0;
    let inner_h = (rect.size.y - 52.0).max(1.0);
    let row_h = (inner_h / (MAX_THRUSTER_CHANNELS as f32)).max(28.0);
    let bar_x = rect.origin.x + 92.0;
    let bar_w = (rect.size.x - 188.0).max(40.0);

    for (idx, ch) in frame.thrusters.iter().take(count).enumerate() {
        let y = inner_y + (idx as f32) * row_h;
        let selected = ch.thruster_id == state.selected_thruster_id;
        let (fg, bg) = stage_colors(ch.stage, style);

        cmds.push(Draw2dCommand::RoundedRect {
            rect: clamped_rect(
                rect.origin.x + 10.0,
                y + 2.0,
                (rect.size.x - 20.0).max(0.0),
                (row_h - 6.0).max(0.0),
            ),
            radii: [5.0; 4],
            fill: if selected { bg } else { style.sunken_bg },
            stroke: if selected { fg } else { style.border_subtle },
            stroke_width: if selected {
                style.stroke_strong
            } else {
                style.stroke_base
            },
            opacity: 1.0,
        });

        cmds.push(
            Draw2dCommand::text(
                clamped_rect(rect.origin.x + 18.0, y + 8.0, 72.0, 18.0),
                ch.mount_label_zh.clone(),
                12.0,
                style.text_primary,
            )
            .with_weight(600),
        );

        let track_y = y + (row_h - 14.0) * 0.5;
        cmds.push(Draw2dCommand::RoundedRect {
            rect: clamped_rect(bar_x, track_y, bar_w, 12.0),
            radii: [4.0; 4],
            fill: style.secondary_soft,
            stroke: style.none,
            stroke_width: 0.0,
            opacity: 1.0,
        });

        let sigma_norm = (sanitize_finite(ch.cavitation_number, 0.0) / 3.0).clamp(0.0, 1.0);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: clamped_rect(bar_x, track_y, bar_w * sigma_norm, 12.0),
            radii: [4.0; 4],
            fill: fg,
            stroke: style.none,
            stroke_width: 0.0,
            opacity: 1.0,
        });

        if state.show_inception_threshold {
            let thr_norm =
                (sanitize_finite(ch.inception_sigma_threshold, 1.5) / 3.0).clamp(0.0, 1.0);
            let thr_x = bar_x + bar_w * thr_norm;
            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(thr_x, track_y - 3.0),
                end: Vec2::new(thr_x, track_y + 15.0),
                color: style.status_warn,
                width: style.stroke_strong,
                opacity: 1.0,
            });
        }

        cmds.push(
            Draw2dCommand::text(
                clamped_rect(bar_x + bar_w + 8.0, y + 8.0, 78.0, 18.0),
                format!(
                    "{:.2} {}",
                    sanitize_finite(ch.cavitation_number, 0.0),
                    ch.stage.label_zh()
                ),
                11.0,
                fg,
            )
            .with_weight(600),
        );
    }

    count
}

fn render_demon_panel(
    cmds: &mut Vec<Draw2dCommand>,
    frame: &RovCavitationTelemetryFrame,
    rect: Rect,
    style: &RovThemeStyle,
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
            clamped_rect(rect.origin.x + 14.0, rect.origin.y + 10.0, 260.0, 22.0),
            String::from(copy_value("panel_envelope")),
            14.0,
            style.text_primary,
        )
        .with_weight(700),
    );

    let plot = clamped_rect(
        rect.origin.x + 16.0,
        rect.origin.y + 38.0,
        (rect.size.x - 32.0).max(0.0),
        (rect.size.y - 64.0).max(0.0),
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: plot,
        radii: [6.0; 4],
        fill: style.sunken_bg,
        stroke: style.border_subtle,
        stroke_width: style.stroke_base,
        opacity: 1.0,
    });

    if !frame.has_telemetry || frame.demon_bins.is_empty() {
        cmds.push(
            Draw2dCommand::text(
                clamped_rect(
                    plot.origin.x + 20.0,
                    plot.origin.y + plot.size.y * 0.45,
                    (plot.size.x - 40.0).max(0.0),
                    24.0,
                ),
                String::from(copy_value("empty_state")),
                13.0,
                style.text_secondary,
            )
            .with_weight(500),
        );
        return 0;
    }

    for idx in 1..4 {
        let y = plot.origin.y + plot.size.y * (idx as f32 / 4.0);
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(plot.origin.x + 2.0, y),
            end: Vec2::new(plot.origin.x + plot.size.x - 2.0, y),
            color: style.divider,
            width: style.stroke_base,
            opacity: 0.65,
        });
    }

    let bin_count = frame.demon_bins.len().min(MAX_DEMON_BINS);
    let step_w = plot.size.x / (bin_count as f32);
    let bar_w = (step_w - 1.5).max(1.0);
    let mut envelope_pts = Vec::with_capacity(bin_count);

    for (idx, raw) in frame.demon_bins.iter().take(bin_count).enumerate() {
        let norm = sanitize_unit(*raw);
        let x = plot.origin.x + (idx as f32) * step_w + 0.75;
        let h = plot.size.y * norm;
        let y = plot.origin.y + plot.size.y - h;
        let fill = if norm >= 0.78 {
            style.status_error
        } else if norm >= 0.52 {
            style.status_warn
        } else {
            style.accent
        };
        let opacity =
            (style.bar_opacity_floor + norm * (1.0 - style.bar_opacity_floor)).clamp(0.0, 1.0);
        cmds.push(Draw2dCommand::Rect {
            rect: clamped_rect(x, y, bar_w, h),
            fill,
            stroke: style.none,
            stroke_width: 0.0,
            opacity,
        });
        envelope_pts.push(Vec2::new(x + bar_w * 0.5, y));
    }

    if envelope_pts.len() >= 2 {
        cmds.push(Draw2dCommand::Polyline {
            points: envelope_pts,
            color: style.text_primary,
            width: style.stroke_base,
            closed: false,
            opacity: 0.85,
        });
    }

    let markers = [
        (0.16_f32, COPY_HARMONIC_SR, style.status_ok),
        (0.48_f32, COPY_HARMONIC_BPF1, style.status_error),
        (0.80_f32, COPY_HARMONIC_BPF2, style.status_warn),
    ];
    for (pos, label, color) in markers {
        let mx = plot.origin.x + plot.size.x * pos;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(mx, plot.origin.y + 4.0),
            end: Vec2::new(mx, plot.origin.y + plot.size.y - 2.0),
            color,
            width: style.stroke_base,
            opacity: 0.8,
        });
        cmds.push(
            Draw2dCommand::text(
                clamped_rect(mx + 4.0, plot.origin.y + 4.0, 64.0, 16.0),
                String::from(label),
                10.0,
                color,
            )
            .with_weight(600),
        );
    }

    for (idx, tick) in DEMON_FREQ_TICKS_ZH.iter().enumerate() {
        let tx = plot.origin.x + plot.size.x * (idx as f32 / 3.2);
        cmds.push(
            Draw2dCommand::text(
                clamped_rect(tx, plot.origin.y + plot.size.y + 4.0, 84.0, 16.0),
                String::from(*tick),
                10.0,
                style.text_secondary,
            )
            .with_weight(400),
        );
    }

    bin_count
}

fn render_iso17208_panel(
    cmds: &mut Vec<Draw2dCommand>,
    state: &RovCavitationEnvelopeViewState,
    frame: &RovCavitationTelemetryFrame,
    rect: Rect,
    style: &RovThemeStyle,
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
            clamped_rect(rect.origin.x + 14.0, rect.origin.y + 10.0, 260.0, 22.0),
            String::from(copy_value("panel_iso17208")),
            14.0,
            style.text_primary,
        )
        .with_weight(700),
    );
    if state.show_lloyd_correction {
        cmds.push(
            Draw2dCommand::text(
                clamped_rect(
                    rect.origin.x + rect.size.x - 116.0,
                    rect.origin.y + 12.0,
                    104.0,
                    18.0,
                ),
                String::from(COPY_LLOYD_LEGEND),
                11.0,
                style.accent,
            )
            .with_weight(600),
        );
    }

    let plot = clamped_rect(
        rect.origin.x + 16.0,
        rect.origin.y + 38.0,
        (rect.size.x - 32.0).max(0.0),
        (rect.size.y - 64.0).max(0.0),
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: plot,
        radii: [6.0; 4],
        fill: style.sunken_bg,
        stroke: style.border_subtle,
        stroke_width: style.stroke_base,
        opacity: 1.0,
    });

    if !frame.has_telemetry {
        cmds.push(
            Draw2dCommand::text(
                clamped_rect(
                    plot.origin.x + 20.0,
                    plot.origin.y + plot.size.y * 0.45,
                    (plot.size.x - 40.0).max(0.0),
                    24.0,
                ),
                String::from(copy_value("empty_state")),
                13.0,
                style.text_secondary,
            )
            .with_weight(500),
        );
        return 0;
    }

    for idx in 1..4 {
        let y = plot.origin.y + plot.size.y * (idx as f32 / 4.0);
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(plot.origin.x + 2.0, y),
            end: Vec2::new(plot.origin.x + plot.size.x - 2.0, y),
            color: style.divider,
            width: style.stroke_base,
            opacity: 0.65,
        });
    }

    let step_w = plot.size.x / (ISO17208_THIRD_OCTAVE_BANDS as f32);
    let bar_w = (step_w - 4.0).max(2.0);
    let lloyd_corr = sanitize_finite(frame.lloyd_mirror_corr_db, 0.0);
    let mut lloyd_pts = Vec::with_capacity(ISO17208_THIRD_OCTAVE_BANDS);

    for (idx, raw_db) in frame.third_octave_sl_db.iter().enumerate() {
        let sl_db = sanitize_finite(*raw_db, 90.0);
        let norm = ((sl_db - 90.0) / 90.0).clamp(0.0, 1.0);
        let x = plot.origin.x + (idx as f32) * step_w + 2.0;
        let h = plot.size.y * norm;
        let y = plot.origin.y + plot.size.y - h;
        let fill = if sl_db >= 150.0 {
            style.status_error
        } else if sl_db >= 135.0 {
            style.status_warn
        } else {
            style.accent
        };
        cmds.push(Draw2dCommand::RoundedRect {
            rect: clamped_rect(x, y, bar_w, h),
            radii: [3.0, 3.0, 0.0, 0.0],
            fill,
            stroke: style.none,
            stroke_width: 0.0,
            opacity: 0.92,
        });
        let corr_db = sl_db - lloyd_corr;
        let corr_norm = ((corr_db - 90.0) / 90.0).clamp(0.0, 1.0);
        let corr_y = plot.origin.y + plot.size.y * (1.0 - corr_norm);
        lloyd_pts.push(Vec2::new(x + bar_w * 0.5, corr_y));
    }

    if state.show_lloyd_correction && lloyd_pts.len() >= 2 {
        cmds.push(Draw2dCommand::Polyline {
            points: lloyd_pts,
            color: style.border_strong,
            width: style.stroke_strong,
            closed: false,
            opacity: 0.95,
        });
    }

    for (idx, tick) in ISO_FREQ_TICKS_ZH.iter().enumerate() {
        let tx = plot.origin.x + plot.size.x * (idx as f32 / 3.2);
        cmds.push(
            Draw2dCommand::text(
                clamped_rect(tx, plot.origin.y + plot.size.y + 4.0, 84.0, 16.0),
                String::from(*tick),
                10.0,
                style.text_secondary,
            )
            .with_weight(400),
        );
    }

    ISO17208_THIRD_OCTAVE_BANDS
}

fn render_footer(
    cmds: &mut Vec<Draw2dCommand>,
    frame: &RovCavitationTelemetryFrame,
    rect: Rect,
    within_budget: bool,
    style: &RovThemeStyle,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [6.0; 4],
        fill: style.panel_bg,
        stroke: style.border_subtle,
        stroke_width: style.stroke_base,
        opacity: 1.0,
    });
    let vessel_info = format!("{}：{}", COPY_FOOTER_VESSEL, frame.vessel_tag);
    cmds.push(
        Draw2dCommand::text(
            clamped_rect(rect.origin.x + 14.0, rect.origin.y + 8.0, 280.0, 18.0),
            vessel_info,
            12.0,
            style.text_secondary,
        )
        .with_weight(500),
    );
    let range_info = format!(
        "{}：{:.1} {}",
        COPY_FOOTER_RANGE,
        sanitize_finite(frame.range_m, 0.0),
        COPY_UNIT_METER
    );
    cmds.push(
        Draw2dCommand::text(
            clamped_rect(rect.origin.x + 310.0, rect.origin.y + 8.0, 220.0, 18.0),
            range_info,
            12.0,
            style.text_secondary,
        )
        .with_weight(500),
    );
    let (status_text, status_fg, status_bg) = if within_budget {
        (COPY_FOOTER_BUDGET_OK, style.status_ok, style.status_ok_soft)
    } else {
        (
            COPY_FOOTER_BUDGET_OVER,
            style.status_error,
            style.status_error_soft,
        )
    };
    push_pill(
        cmds,
        PillSpec {
            rect: clamped_rect(
                rect.origin.x + rect.size.x - 134.0,
                rect.origin.y + 4.0,
                122.0,
                26.0,
            ),
            text: String::from(status_text),
            fill: status_bg,
            stroke: status_fg,
            text_color: status_fg,
            font_size: 11.0,
            weight: 600,
            stroke_width: style.stroke_base,
        },
    );
}

pub fn build_rov_cavitation_envelope_commands(
    state: &RovCavitationEnvelopeViewState,
    frame: &RovCavitationTelemetryFrame,
    viewport: RovCavitationViewport,
    theme: DawThemeId,
) -> (Vec<Draw2dCommand>, RovCavitationRenderStats) {
    let width = sanitize_finite(viewport.width, 0.0).max(0.0);
    let height = sanitize_finite(viewport.height, 0.0).max(0.0);
    if width <= 1.0 || height <= 1.0 {
        return (
            Vec::new(),
            RovCavitationRenderStats {
                total_commands: 0,
                thrusters_rendered: 0,
                demon_bins_rendered: 0,
                iso_bands_rendered: 0,
                within_budget: true,
            },
        );
    }

    let style = resolve_theme_style(theme);
    let mut cmds = Vec::with_capacity(256);

    cmds.push(Draw2dCommand::Rect {
        rect: clamped_rect(0.0, 0.0, width, height),
        fill: style.canvas_bg,
        stroke: style.none,
        stroke_width: 0.0,
        opacity: 1.0,
    });

    let pad = 16.0;
    let inner_w = (width - pad * 2.0).max(0.0);
    let header_rect = clamped_rect(pad, pad, inner_w, 56.0);
    render_header(&mut cmds, frame, header_rect, &style);

    let kpi_rect = clamped_rect(pad, pad + 66.0, inner_w, 58.0);
    render_kpi_strip(&mut cmds, state, frame, kpi_rect, &style);

    let footer_h = 34.0;
    let body_top = pad + 134.0;
    let body_h = (height - body_top - footer_h - pad - 10.0).max(160.0);
    let left_w = (inner_w * 0.36).max(240.0).min(inner_w);
    let right_x = pad + left_w + 12.0;
    let right_w = (inner_w - left_w - 12.0).max(0.0);
    let half_h = ((body_h - 12.0) * 0.5).max(80.0);

    let sigma_rect = clamped_rect(pad, body_top, left_w, body_h);
    let thrusters_rendered = render_sigma_panel(&mut cmds, state, frame, sigma_rect, &style);

    let demon_rect = clamped_rect(right_x, body_top, right_w, half_h);
    let demon_bins_rendered = render_demon_panel(&mut cmds, frame, demon_rect, &style);

    let iso_rect = clamped_rect(right_x, body_top + half_h + 12.0, right_w, half_h);
    let iso_bands_rendered = render_iso17208_panel(&mut cmds, state, frame, iso_rect, &style);

    let footer_rect = clamped_rect(pad, height - footer_h - pad, inner_w, footer_h);
    let projected_total = cmds.len() + 5;
    let within_budget = projected_total <= W4_MAX_DRAW2D_OPS;
    render_footer(&mut cmds, frame, footer_rect, within_budget, &style);

    let total_commands = cmds.len();
    let stats = RovCavitationRenderStats {
        total_commands,
        thrusters_rendered,
        demon_bins_rendered,
        iso_bands_rendered,
        within_budget: total_commands <= W4_MAX_DRAW2D_OPS,
    };
    (cmds, stats)
}

pub fn render_rov_cavitation_envelope_ui(
    state: &RovCavitationEnvelopeViewState,
    draw_op_budget: usize,
) -> Result<usize, String> {
    let theme = theme_from_index(state.selected_theme_index)?;
    let frame = if state.selected_thruster_id == 0 {
        RovCavitationTelemetryFrame::empty("深海一号作业潜器")
    } else {
        RovCavitationTelemetryFrame::full_load_fixture(state.selected_thruster_id == 1)
    };
    let (_cmds, stats) = build_rov_cavitation_envelope_commands(
        state,
        &frame,
        RovCavitationViewport::standard(),
        theme,
    );
    let effective_budget = draw_op_budget.min(W4_MAX_DRAW2D_OPS);
    if stats.total_commands > effective_budget {
        return Err(String::from(COPY_ERR_BUDGET_EXCEEDED));
    }
    Ok(stats.total_commands)
}
