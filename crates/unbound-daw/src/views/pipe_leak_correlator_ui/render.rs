use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::pipe_leak_correlator_ui::copy::copy_text;
use crate::views::pipe_leak_correlator_ui::state::{
    PipeCorrelatorRenderStats, PipeCorrelatorTab, PipeCorrelatorViewport,
    PipeLeakCorrelatorViewState, PipeSegmentBarVm,
};
use crate::views::studio_theme::{DawThemeId, StudioThemeTokens};

pub const PIPE_CORRELATOR_MAX_DRAW_COMMANDS: usize = 1150;

const MAX_RENDERED_CURVE_POINTS: usize = 128;
const MAX_RENDERED_SEGMENTS: usize = 16;
const OUTER_PAD: f32 = 16.0;
const SECTION_GAP: f32 = 12.0;
const HEADER_HEIGHT: f32 = 66.0;
const KPI_ROW_HEIGHT: f32 = 82.0;
const FOOTER_HEIGHT: f32 = 30.0;

fn token_color(token: Token) -> Draw2dColor {
    Draw2dColor::Token(token)
}

fn no_color() -> Draw2dColor {
    Draw2dColor::Token(Token::NONE)
}

fn theme_badge_label(theme: DawThemeId) -> &'static str {
    match theme {
        DawThemeId::Dark => "深色",
        DawThemeId::Light => "浅色",
        DawThemeId::WarmAnalog => "暖模拟",
        DawThemeId::HighContrast => "高对比",
    }
}

fn sanitize_finite(value: f32, fallback: f32) -> f32 {
    if value.is_finite() { value } else { fallback }
}

fn downsample_curve(curve: &[f32], peak_bin: usize) -> (Vec<f32>, usize) {
    if curve.is_empty() {
        return (Vec::new(), 0);
    }
    if curve.len() <= MAX_RENDERED_CURVE_POINTS {
        let clamped_peak = peak_bin.min(curve.len().saturating_sub(1));
        let cleaned = curve
            .iter()
            .map(|&v| sanitize_finite(v, 0.0).clamp(0.0, 1.0))
            .collect();
        return (cleaned, clamped_peak);
    }
    let count = MAX_RENDERED_CURVE_POINTS;
    let last_src = curve.len().saturating_sub(1);
    let clamped_peak = peak_bin.min(last_src);
    let mapped_peak = (clamped_peak * (count - 1)) / last_src.max(1);
    let mut out = Vec::with_capacity(count);
    for idx in 0..count {
        let src_idx = if idx == mapped_peak {
            clamped_peak
        } else {
            (idx * last_src) / (count - 1)
        };
        let v = curve.get(src_idx).copied().unwrap_or(0.0);
        out.push(sanitize_finite(v, 0.0).clamp(0.0, 1.0));
    }
    (out, mapped_peak)
}

fn push_card(
    commands: &mut Vec<Draw2dCommand>,
    rect: Rect,
    fill: Token,
    border: Token,
    stroke_width: f32,
    radius: f32,
) {
    commands.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [radius; 4],
        fill: token_color(fill),
        stroke: token_color(border),
        stroke_width,
        opacity: 1.0,
    });
}

fn render_header(
    commands: &mut Vec<Draw2dCommand>,
    rect: Rect,
    state: &PipeLeakCorrelatorViewState,
    theme: DawThemeId,
    border_token: Token,
    border_width: f32,
) {
    push_card(
        commands,
        rect,
        Token::HEADER_BG,
        border_token,
        border_width,
        10.0,
    );

    let accent_bar = Rect::new(
        rect.origin.x + 12.0,
        rect.origin.y + 12.0,
        4.0,
        rect.height() - 24.0,
    );
    commands.push(Draw2dCommand::RoundedRect {
        rect: accent_bar,
        radii: [2.0; 4],
        fill: token_color(Token::ACCENT),
        stroke: no_color(),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    commands.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 26.0, rect.origin.y + 10.0, 440.0, 24.0),
        copy_text("panel_title"),
        16.0,
        token_color(Token::TEXT_PRIMARY),
    ));

    let span_m = sanitize_finite(state.span_length_m, 0.0).max(0.0);
    let subtitle = format!(
        "{} · 测段总长 {:.0} 米 · 管段数 {}",
        state.corridor_name_zh,
        span_m,
        state.segments.len()
    );
    commands.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 26.0, rect.origin.y + 38.0, 440.0, 18.0),
        subtitle,
        11.5,
        token_color(Token::TEXT_SECONDARY),
    ));

    let theme_w = 72.0;
    let badge_w = 176.0;
    let tab_w = 148.0;
    let gap = 8.0;
    let right_x = rect.origin.x + rect.width() - 14.0;

    let theme_rect = Rect::new(right_x - theme_w, rect.origin.y + 18.0, theme_w, 30.0);
    push_card(
        commands,
        theme_rect,
        Token::SURFACE_RAISED,
        border_token,
        border_width,
        6.0,
    );
    commands.push(Draw2dCommand::text(
        Rect::new(
            theme_rect.origin.x + 12.0,
            theme_rect.origin.y + 7.0,
            theme_w - 20.0,
            16.0,
        ),
        theme_badge_label(theme),
        11.5,
        token_color(Token::TEXT_SECONDARY),
    ));

    let badge_rect = Rect::new(
        theme_rect.origin.x - gap - badge_w,
        rect.origin.y + 18.0,
        badge_w,
        30.0,
    );
    let (badge_fill, badge_stroke, badge_text_token, badge_key) = if state.leak_alert_active {
        (
            Token::ERROR_SOFT,
            Token::ERROR,
            Token::ERROR,
            "badge_leak_alert",
        )
    } else {
        (
            Token::SUCCESS_SOFT,
            Token::SUCCESS,
            Token::SUCCESS,
            "badge_nominal",
        )
    };
    push_card(
        commands,
        badge_rect,
        badge_fill,
        badge_stroke,
        border_width,
        6.0,
    );
    commands.push(Draw2dCommand::Circle {
        center: Vec2::new(badge_rect.origin.x + 14.0, badge_rect.origin.y + 15.0),
        radius: 4.0,
        fill: token_color(badge_stroke),
        stroke: no_color(),
        stroke_width: 0.0,
        opacity: 1.0,
    });
    commands.push(Draw2dCommand::text(
        Rect::new(
            badge_rect.origin.x + 24.0,
            badge_rect.origin.y + 7.0,
            badge_w - 28.0,
            16.0,
        ),
        copy_text(badge_key),
        11.5,
        token_color(badge_text_token),
    ));

    let tab2_rect = Rect::new(
        badge_rect.origin.x - gap * 1.5 - tab_w,
        rect.origin.y + 18.0,
        tab_w,
        30.0,
    );
    let tab1_rect = Rect::new(
        tab2_rect.origin.x - gap - tab_w,
        rect.origin.y + 18.0,
        tab_w,
        30.0,
    );

    let tabs = [
        (
            tab1_rect,
            PipeCorrelatorTab::CorrelationCurve,
            "tab_correlation",
        ),
        (
            tab2_rect,
            PipeCorrelatorTab::PipelineSegmentMap,
            "tab_pipeline_map",
        ),
    ];

    for (tab_rect, tab_id, key) in tabs {
        let active = state.active_tab == tab_id;
        let (fill, stroke, text_tok) = if active {
            (Token::ACCENT, Token::ACCENT, Token::ON_PRIMARY)
        } else {
            (Token::SURFACE_RAISED, border_token, Token::TEXT_SECONDARY)
        };
        push_card(commands, tab_rect, fill, stroke, border_width, 6.0);
        commands.push(Draw2dCommand::text(
            Rect::new(
                tab_rect.origin.x + 14.0,
                tab_rect.origin.y + 7.0,
                tab_rect.width() - 20.0,
                16.0,
            ),
            copy_text(key),
            12.0,
            token_color(text_tok),
        ));
    }
}

fn render_kpi_strip(
    commands: &mut Vec<Draw2dCommand>,
    rect: Rect,
    state: &PipeLeakCorrelatorViewState,
    border_token: Token,
    border_width: f32,
) {
    let gap = 10.0;
    let card_count = 6usize;
    let card_w = (rect.width() - gap * (card_count as f32 - 1.0)) / card_count as f32;

    let tdoa = sanitize_finite(state.measured_tdoa_ms, 0.0);
    let speed = sanitize_finite(state.effective_wave_speed_m_s, 0.0).max(0.0);
    let dist = sanitize_finite(state.leak_distance_m, 0.0).max(0.0);
    let uncert = sanitize_finite(state.uncertainty_half_width_m, 0.0).max(0.0);
    let coh = sanitize_finite(state.peak_coherence, 0.0).clamp(0.0, 1.0);
    let psr = sanitize_finite(state.peak_to_sidelobe_db, 0.0).max(0.0);

    let items: [(&str, String, Token, Option<f32>); 6] = [
        (
            "metric_tdoa",
            format!("{:+.3} ms", tdoa),
            Token::ACCENT,
            None,
        ),
        (
            "metric_wave_speed",
            format!("{:.1} m/s", speed),
            Token::TEXT_PRIMARY,
            None,
        ),
        (
            "metric_leak_distance",
            format!("{:.1} m", dist),
            if state.leak_alert_active {
                Token::ERROR
            } else {
                Token::ACCENT
            },
            None,
        ),
        (
            "metric_uncertainty",
            format!("±{:.2} m", uncert),
            Token::WARNING,
            None,
        ),
        (
            "metric_coherence",
            format!("{:.3}", coh),
            if coh >= 0.7 {
                Token::SUCCESS
            } else {
                Token::WARNING
            },
            Some(coh),
        ),
        (
            "metric_psr",
            format!("{:.1} dB", psr),
            if psr >= 8.0 {
                Token::SUCCESS
            } else {
                Token::WARNING
            },
            Some((psr / 24.0).clamp(0.0, 1.0)),
        ),
    ];

    for (idx, (key, value_text, accent_tok, bar_ratio)) in items.into_iter().enumerate() {
        let x = rect.origin.x + idx as f32 * (card_w + gap);
        let card_rect = Rect::new(x, rect.origin.y, card_w, rect.height());
        let card_border = if idx == 2 && state.leak_alert_active {
            Token::ERROR
        } else {
            border_token
        };
        push_card(
            commands,
            card_rect,
            Token::SURFACE,
            card_border,
            border_width,
            8.0,
        );

        commands.push(Draw2dCommand::Rect {
            rect: Rect::new(x + 12.0, rect.origin.y + 10.0, 26.0, 3.0),
            fill: token_color(accent_tok),
            stroke: no_color(),
            stroke_width: 0.0,
            opacity: 0.9,
        });

        commands.push(Draw2dCommand::text(
            Rect::new(x + 12.0, rect.origin.y + 18.0, card_w - 24.0, 16.0),
            copy_text(key),
            11.0,
            token_color(Token::TEXT_SECONDARY),
        ));

        commands.push(Draw2dCommand::text(
            Rect::new(x + 12.0, rect.origin.y + 39.0, card_w - 24.0, 24.0),
            value_text,
            18.0,
            token_color(accent_tok),
        ));

        if let Some(ratio) = bar_ratio {
            let track_y = rect.origin.y + rect.height() - 12.0;
            let track_w = card_w - 24.0;
            commands.push(Draw2dCommand::RoundedRect {
                rect: Rect::new(x + 12.0, track_y, track_w, 4.0),
                radii: [2.0; 4],
                fill: token_color(Token::SURFACE_SUNKEN),
                stroke: no_color(),
                stroke_width: 0.0,
                opacity: 1.0,
            });
            let fill_w = (track_w * ratio).max(4.0);
            commands.push(Draw2dCommand::RoundedRect {
                rect: Rect::new(x + 12.0, track_y, fill_w, 4.0),
                radii: [2.0; 4],
                fill: token_color(accent_tok),
                stroke: no_color(),
                stroke_width: 0.0,
                opacity: 1.0,
            });
        }
    }
}

fn render_empty_state(
    commands: &mut Vec<Draw2dCommand>,
    rect: Rect,
    border_token: Token,
    border_width: f32,
) {
    push_card(
        commands,
        rect,
        Token::SURFACE,
        border_token,
        border_width,
        10.0,
    );

    let cx = rect.origin.x + rect.width() * 0.5;
    let cy = rect.origin.y + rect.height() * 0.44;

    commands.push(Draw2dCommand::Circle {
        center: Vec2::new(cx, cy),
        radius: 34.0,
        fill: token_color(Token::SURFACE_RAISED),
        stroke: token_color(border_token),
        stroke_width: border_width,
        opacity: 1.0,
    });
    commands.push(Draw2dCommand::Circle {
        center: Vec2::new(cx, cy),
        radius: 16.0,
        fill: no_color(),
        stroke: token_color(Token::ACCENT),
        stroke_width: 2.0,
        opacity: 0.75,
    });
    commands.push(Draw2dCommand::Circle {
        center: Vec2::new(cx, cy),
        radius: 4.5,
        fill: token_color(Token::ACCENT),
        stroke: no_color(),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    commands.push(Draw2dCommand::text(
        Rect::new(cx - 210.0, cy + 50.0, 420.0, 24.0),
        copy_text("empty_correlator"),
        15.0,
        token_color(Token::TEXT_PRIMARY),
    ));
}

fn render_correlation_panel(
    commands: &mut Vec<Draw2dCommand>,
    rect: Rect,
    state: &PipeLeakCorrelatorViewState,
    curve: &[f32],
    peak_idx: usize,
    is_focused: bool,
    border_token: Token,
    border_width: f32,
) {
    let panel_border = if is_focused {
        Token::ACCENT
    } else {
        border_token
    };
    push_card(
        commands,
        rect,
        Token::SURFACE,
        panel_border,
        border_width,
        10.0,
    );

    if is_focused {
        commands.push(Draw2dCommand::Rect {
            rect: Rect::new(rect.origin.x + 14.0, rect.origin.y + 1.0, 96.0, 3.0),
            fill: token_color(Token::ACCENT),
            stroke: no_color(),
            stroke_width: 0.0,
            opacity: 1.0,
        });
    }

    commands.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 16.0, rect.origin.y + 12.0, 260.0, 20.0),
        copy_text("tab_correlation"),
        13.5,
        token_color(Token::TEXT_PRIMARY),
    ));

    let peak_val = curve.get(peak_idx).copied().unwrap_or(0.0);
    let summary = format!(
        "峰值索引 #{} · 归一化幅度 {:.3} · 相干 {:.3} · 旁瓣比 {:.1} dB",
        state.peak_bin_index,
        peak_val,
        sanitize_finite(state.peak_coherence, 0.0).clamp(0.0, 1.0),
        sanitize_finite(state.peak_to_sidelobe_db, 0.0).max(0.0),
    );
    commands.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + rect.width() - 440.0,
            rect.origin.y + 14.0,
            424.0,
            18.0,
        ),
        summary,
        11.0,
        token_color(Token::TEXT_SECONDARY),
    ));

    let plot_x = rect.origin.x + 54.0;
    let plot_y = rect.origin.y + 42.0;
    let plot_w = (rect.width() - 72.0).max(120.0);
    let plot_h = (rect.height() - 68.0).max(60.0);
    let plot_rect = Rect::new(plot_x, plot_y, plot_w, plot_h);

    commands.push(Draw2dCommand::RoundedRect {
        rect: plot_rect,
        radii: [6.0; 4],
        fill: token_color(Token::SURFACE_SUNKEN),
        stroke: token_color(Token::DIVIDER),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    for step in 0..=4usize {
        let frac = step as f32 / 4.0;
        let y = plot_y + plot_h * frac;
        let val = 1.0 - frac;
        commands.push(Draw2dCommand::Line {
            start: Vec2::new(plot_x, y),
            end: Vec2::new(plot_x + plot_w, y),
            color: token_color(Token::DIVIDER),
            width: 1.0,
            opacity: 0.45,
        });
        commands.push(Draw2dCommand::text(
            Rect::new(rect.origin.x + 12.0, y - 7.0, 36.0, 14.0),
            format!("{:.2}", val),
            10.0,
            token_color(Token::TEXT_SECONDARY),
        ));
    }

    for step in 1..4usize {
        let frac = step as f32 / 4.0;
        let x = plot_x + plot_w * frac;
        commands.push(Draw2dCommand::Line {
            start: Vec2::new(x, plot_y),
            end: Vec2::new(x, plot_y + plot_h),
            color: token_color(Token::DIVIDER),
            width: if step == 2 { 1.2 } else { 1.0 },
            opacity: if step == 2 { 0.65 } else { 0.35 },
        });
    }

    let threshold_y = plot_y + plot_h * 0.45;
    commands.push(Draw2dCommand::Line {
        start: Vec2::new(plot_x, threshold_y),
        end: Vec2::new(plot_x + plot_w, threshold_y),
        color: token_color(Token::WARNING),
        width: 1.2,
        opacity: 0.7,
    });

    if curve.is_empty() {
        commands.push(Draw2dCommand::text(
            Rect::new(
                plot_x + plot_w * 0.5 - 160.0,
                plot_y + plot_h * 0.5 - 10.0,
                320.0,
                20.0,
            ),
            copy_text("empty_correlator"),
            12.0,
            token_color(Token::TEXT_SECONDARY),
        ));
        return;
    }

    let denom = (curve.len().saturating_sub(1)).max(1) as f32;
    let mut points = Vec::with_capacity(curve.len());
    for (idx, &val) in curve.iter().enumerate() {
        let x = plot_x + (idx as f32 / denom) * plot_w;
        let y = plot_y + plot_h - val * (plot_h - 10.0) - 5.0;
        points.push(Vec2::new(x, y));
    }

    if points.len() >= 2 {
        commands.push(Draw2dCommand::Polyline {
            points: points.clone(),
            color: token_color(Token::ACCENT),
            width: 2.2,
            closed: false,
            opacity: 1.0,
        });
    }

    let peak_pt = points
        .get(peak_idx)
        .copied()
        .unwrap_or(Vec2::new(plot_x + plot_w * 0.5, plot_y + plot_h * 0.5));
    let peak_tok = if state.leak_alert_active {
        Token::ERROR
    } else {
        Token::SUCCESS
    };
    let peak_soft = if state.leak_alert_active {
        Token::ERROR_SOFT
    } else {
        Token::SUCCESS_SOFT
    };

    commands.push(Draw2dCommand::Line {
        start: Vec2::new(peak_pt.x, plot_y + 2.0),
        end: Vec2::new(peak_pt.x, plot_y + plot_h - 2.0),
        color: token_color(peak_tok),
        width: 1.5,
        opacity: 0.85,
    });
    commands.push(Draw2dCommand::Circle {
        center: peak_pt,
        radius: 10.0,
        fill: token_color(peak_soft),
        stroke: token_color(peak_tok),
        stroke_width: 1.5,
        opacity: 0.85,
    });
    commands.push(Draw2dCommand::Circle {
        center: peak_pt,
        radius: 4.0,
        fill: token_color(peak_tok),
        stroke: no_color(),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    let tag_w = 156.0;
    let tag_x = (peak_pt.x + 12.0).min(plot_x + plot_w - tag_w - 6.0);
    let tag_y = (peak_pt.y - 14.0).clamp(plot_y + 6.0, plot_y + plot_h - 28.0);
    push_card(
        commands,
        Rect::new(tag_x, tag_y, tag_w, 22.0),
        peak_soft,
        peak_tok,
        1.0,
        5.0,
    );
    commands.push(Draw2dCommand::text(
        Rect::new(tag_x + 8.0, tag_y + 4.0, tag_w - 14.0, 14.0),
        format!(
            "峰 {:+.2} ms · {:.2}",
            sanitize_finite(state.measured_tdoa_ms, 0.0),
            peak_val
        ),
        10.5,
        token_color(peak_tok),
    ));

    let axis_y = plot_y + plot_h + 6.0;
    commands.push(Draw2dCommand::text(
        Rect::new(plot_x, axis_y, 120.0, 14.0),
        "负时延 (-τ)",
        10.0,
        token_color(Token::TEXT_SECONDARY),
    ));
    commands.push(Draw2dCommand::text(
        Rect::new(plot_x + plot_w * 0.5 - 32.0, axis_y, 64.0, 14.0),
        "零时延",
        10.0,
        token_color(Token::TEXT_SECONDARY),
    ));
    commands.push(Draw2dCommand::text(
        Rect::new(plot_x + plot_w - 86.0, axis_y, 86.0, 14.0),
        "正时延 (+τ)",
        10.0,
        token_color(Token::TEXT_SECONDARY),
    ));
}

fn segment_fill_token(index: usize) -> Token {
    match index % 4 {
        0 => Token::ACCENT_SOFT,
        1 => Token::SECONDARY_SOFT,
        2 => Token::SURFACE_RAISED,
        _ => Token::SUCCESS_SOFT,
    }
}

fn render_pipeline_map_panel(
    commands: &mut Vec<Draw2dCommand>,
    rect: Rect,
    state: &PipeLeakCorrelatorViewState,
    segments: &[PipeSegmentBarVm],
    is_focused: bool,
    border_token: Token,
    border_width: f32,
) {
    let panel_border = if is_focused {
        Token::ACCENT
    } else {
        border_token
    };
    push_card(
        commands,
        rect,
        Token::SURFACE,
        panel_border,
        border_width,
        10.0,
    );

    if is_focused {
        commands.push(Draw2dCommand::Rect {
            rect: Rect::new(rect.origin.x + 14.0, rect.origin.y + 1.0, 96.0, 3.0),
            fill: token_color(Token::ACCENT),
            stroke: no_color(),
            stroke_width: 0.0,
            opacity: 1.0,
        });
    }

    commands.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 16.0, rect.origin.y + 12.0, 260.0, 20.0),
        copy_text("tab_pipeline_map"),
        13.5,
        token_color(Token::TEXT_PRIMARY),
    ));

    let span_m = sanitize_finite(state.span_length_m, 1.0).max(1.0);
    let leak_m = sanitize_finite(state.leak_distance_m, 0.0).clamp(0.0, span_m);
    let uncert_m = sanitize_finite(state.uncertainty_half_width_m, 0.0).max(0.0);
    let ci_lo = (leak_m - uncert_m).max(0.0);
    let ci_hi = (leak_m + uncert_m).min(span_m);

    let map_summary = format!(
        "定位 {:.1} m · 置信区间 [{:.1}, {:.1}] m · 有效波速 {:.1} m/s",
        leak_m,
        ci_lo,
        ci_hi,
        sanitize_finite(state.effective_wave_speed_m_s, 0.0).max(0.0)
    );
    commands.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + rect.width() - 450.0,
            rect.origin.y + 14.0,
            434.0,
            18.0,
        ),
        map_summary,
        11.0,
        token_color(Token::TEXT_SECONDARY),
    ));

    let track_x = rect.origin.x + 28.0;
    let track_w = (rect.width() - 56.0).max(160.0);
    let sensor_y = rect.origin.y + 40.0;

    commands.push(Draw2dCommand::Circle {
        center: Vec2::new(track_x + 6.0, sensor_y + 7.0),
        radius: 5.0,
        fill: token_color(Token::ACCENT),
        stroke: no_color(),
        stroke_width: 0.0,
        opacity: 1.0,
    });
    commands.push(Draw2dCommand::text(
        Rect::new(track_x + 16.0, sensor_y, 140.0, 16.0),
        format!("{} (0 m)", copy_text("label_upstream")),
        11.0,
        token_color(Token::TEXT_PRIMARY),
    ));

    commands.push(Draw2dCommand::Circle {
        center: Vec2::new(track_x + track_w - 6.0, sensor_y + 7.0),
        radius: 5.0,
        fill: token_color(Token::ACCENT),
        stroke: no_color(),
        stroke_width: 0.0,
        opacity: 1.0,
    });
    commands.push(Draw2dCommand::text(
        Rect::new(track_x + track_w - 156.0, sensor_y, 142.0, 16.0),
        format!("{} ({:.0} m)", copy_text("label_downstream"), span_m),
        11.0,
        token_color(Token::TEXT_PRIMARY),
    ));

    let pipe_y = rect.origin.y + 64.0;
    let pipe_h = ((rect.height() - 126.0).max(40.0)).min(76.0);
    commands.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(track_x, pipe_y, track_w, pipe_h),
        radii: [8.0; 4],
        fill: token_color(Token::SURFACE_SUNKEN),
        stroke: token_color(border_token),
        stroke_width: border_width,
        opacity: 1.0,
    });

    if !segments.is_empty() {
        let ratio_sum: f32 = segments
            .iter()
            .map(|seg| sanitize_finite(seg.length_ratio, 0.0).max(0.01))
            .sum();
        let norm_sum = ratio_sum.max(0.01);
        let mut cursor_x = track_x + 2.0;
        let inner_w = (track_w - 4.0).max(10.0);
        let inner_h = (pipe_h - 4.0).max(16.0);

        for (idx, seg) in segments.iter().enumerate() {
            let ratio = sanitize_finite(seg.length_ratio, 0.0).max(0.01) / norm_sum;
            let seg_w = if idx + 1 == segments.len() {
                (track_x + track_w - 2.0 - cursor_x).max(4.0)
            } else {
                (inner_w * ratio).max(4.0)
            };
            commands.push(Draw2dCommand::RoundedRect {
                rect: Rect::new(cursor_x, pipe_y + 2.0, seg_w, inner_h),
                radii: [4.0; 4],
                fill: token_color(segment_fill_token(idx)),
                stroke: token_color(Token::DIVIDER),
                stroke_width: 1.0,
                opacity: 1.0,
            });
            if seg_w >= 86.0 {
                commands.push(Draw2dCommand::text(
                    Rect::new(cursor_x + 6.0, pipe_y + 8.0, seg_w - 10.0, 16.0),
                    seg.label_zh.as_str(),
                    10.5,
                    token_color(Token::TEXT_PRIMARY),
                ));
                if inner_h >= 40.0 {
                    commands.push(Draw2dCommand::text(
                        Rect::new(cursor_x + 6.0, pipe_y + 26.0, seg_w - 10.0, 14.0),
                        format!(
                            "{} · {:.0} m/s",
                            seg.material_label_zh,
                            sanitize_finite(seg.effective_speed_m_s, 0.0).max(0.0)
                        ),
                        9.5,
                        token_color(Token::TEXT_SECONDARY),
                    ));
                }
            } else if seg_w >= 34.0 {
                commands.push(Draw2dCommand::text(
                    Rect::new(cursor_x + 4.0, pipe_y + 12.0, seg_w - 6.0, 14.0),
                    format!("#{}", seg.segment_id),
                    9.5,
                    token_color(Token::TEXT_PRIMARY),
                ));
            }
            cursor_x += seg_w;
        }
    }

    let leak_ratio = (leak_m / span_m).clamp(0.0, 1.0);
    let lo_ratio = (ci_lo / span_m).clamp(0.0, 1.0);
    let hi_ratio = (ci_hi / span_m).clamp(0.0, 1.0);

    let leak_x = track_x + track_w * leak_ratio;
    let lo_x = track_x + track_w * lo_ratio;
    let hi_x = track_x + track_w * hi_ratio;

    let marker_tok = if state.leak_alert_active {
        Token::ERROR
    } else {
        Token::WARNING
    };
    let marker_soft = if state.leak_alert_active {
        Token::ERROR_SOFT
    } else {
        Token::WARNING_SOFT
    };

    let ci_band_w = (hi_x - lo_x).max(6.0);
    commands.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(lo_x, pipe_y + 2.0, ci_band_w, pipe_h - 4.0),
        radii: [3.0; 4],
        fill: token_color(marker_soft),
        stroke: token_color(marker_tok),
        stroke_width: 1.2,
        opacity: 0.65,
    });

    commands.push(Draw2dCommand::Line {
        start: Vec2::new(leak_x, pipe_y - 6.0),
        end: Vec2::new(leak_x, pipe_y + pipe_h + 26.0),
        color: token_color(marker_tok),
        width: 2.2,
        opacity: 1.0,
    });
    commands.push(Draw2dCommand::Circle {
        center: Vec2::new(leak_x, pipe_y + pipe_h * 0.5),
        radius: 7.0,
        fill: token_color(marker_tok),
        stroke: token_color(Token::ON_PRIMARY),
        stroke_width: 1.5,
        opacity: 1.0,
    });

    let ruler_y = pipe_y + pipe_h + 24.0;
    commands.push(Draw2dCommand::Line {
        start: Vec2::new(track_x, ruler_y),
        end: Vec2::new(track_x + track_w, ruler_y),
        color: token_color(Token::DIVIDER),
        width: 1.2,
        opacity: 0.8,
    });

    for step in 0..=4usize {
        let frac = step as f32 / 4.0;
        let x = track_x + track_w * frac;
        let meters = span_m * frac;
        commands.push(Draw2dCommand::Line {
            start: Vec2::new(x, ruler_y - 4.0),
            end: Vec2::new(x, ruler_y + 4.0),
            color: token_color(Token::TEXT_SECONDARY),
            width: 1.0,
            opacity: 0.7,
        });
        let label_x = if step == 4 {
            x - 48.0
        } else if step == 0 {
            x
        } else {
            x - 22.0
        };
        commands.push(Draw2dCommand::text(
            Rect::new(label_x, ruler_y + 7.0, 56.0, 14.0),
            format!("{:.0} m", meters),
            10.0,
            token_color(Token::TEXT_SECONDARY),
        ));
    }

    commands.push(Draw2dCommand::Line {
        start: Vec2::new(lo_x, ruler_y - 7.0),
        end: Vec2::new(lo_x, ruler_y + 7.0),
        color: token_color(marker_tok),
        width: 1.8,
        opacity: 1.0,
    });
    commands.push(Draw2dCommand::Line {
        start: Vec2::new(hi_x, ruler_y - 7.0),
        end: Vec2::new(hi_x, ruler_y + 7.0),
        color: token_color(marker_tok),
        width: 1.8,
        opacity: 1.0,
    });
    commands.push(Draw2dCommand::Line {
        start: Vec2::new(lo_x, ruler_y),
        end: Vec2::new(hi_x, ruler_y),
        color: token_color(marker_tok),
        width: 3.0,
        opacity: 0.9,
    });
}

fn render_footer(
    commands: &mut Vec<Draw2dCommand>,
    rect: Rect,
    state: &PipeLeakCorrelatorViewState,
    curve_count: usize,
    segment_count: usize,
    border_token: Token,
    border_width: f32,
) {
    push_card(
        commands,
        rect,
        Token::HEADER_BG,
        border_token,
        border_width,
        6.0,
    );

    let left_text = format!(
        "管廊：{} · 采样点 {} · 渲染管段 {}",
        state.corridor_name_zh, curve_count, segment_count
    );
    commands.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 14.0, rect.origin.y + 7.0, 520.0, 16.0),
        left_text,
        11.0,
        token_color(Token::TEXT_SECONDARY),
    ));

    let status_text = if state.leak_alert_active {
        copy_text("badge_leak_alert")
    } else {
        copy_text("badge_nominal")
    };
    commands.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + rect.width() - 220.0,
            rect.origin.y + 7.0,
            206.0,
            16.0,
        ),
        status_text,
        11.0,
        token_color(if state.leak_alert_active {
            Token::ERROR
        } else {
            Token::SUCCESS
        }),
    ));
}

pub fn render_pipe_leak_correlator_view(
    state: &PipeLeakCorrelatorViewState,
    viewport: PipeCorrelatorViewport,
    theme: DawThemeId,
) -> (Vec<Draw2dCommand>, PipeCorrelatorRenderStats) {
    let tokens = StudioThemeTokens::for_theme(theme);
    let border_token = if tokens.id.is_high_contrast() {
        Token::OUTLINE_STRONG
    } else {
        Token::CARD_BORDER
    };
    let border_width = if tokens.id.is_high_contrast() {
        1.5
    } else {
        1.0
    };

    let width = sanitize_finite(viewport.width, 1280.0).max(640.0);
    let height = sanitize_finite(viewport.height, 760.0).max(460.0);

    let mut commands = Vec::with_capacity(256);

    commands.push(Draw2dCommand::Rect {
        rect: Rect::new(0.0, 0.0, width, height),
        fill: token_color(Token::SURFACE_SUNKEN),
        stroke: no_color(),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    let content_w = width - OUTER_PAD * 2.0;
    let header_rect = Rect::new(OUTER_PAD, OUTER_PAD, content_w, HEADER_HEIGHT);
    render_header(
        &mut commands,
        header_rect,
        state,
        tokens.id,
        border_token,
        border_width,
    );

    let kpi_y = header_rect.origin.y + header_rect.height() + SECTION_GAP;
    let kpi_rect = Rect::new(OUTER_PAD, kpi_y, content_w, KPI_ROW_HEIGHT);
    render_kpi_strip(&mut commands, kpi_rect, state, border_token, border_width);

    let main_y = kpi_rect.origin.y + kpi_rect.height() + SECTION_GAP;
    let footer_y = height - OUTER_PAD - FOOTER_HEIGHT;
    let main_h = (footer_y - SECTION_GAP - main_y).max(160.0);
    let main_rect = Rect::new(OUTER_PAD, main_y, content_w, main_h);

    let (curve_points, mapped_peak) =
        downsample_curve(&state.correlation_curve_norm, state.peak_bin_index);
    let seg_limit = state.segments.len().min(MAX_RENDERED_SEGMENTS);
    let rendered_segments = &state.segments[..seg_limit];

    if curve_points.is_empty() && rendered_segments.is_empty() {
        render_empty_state(&mut commands, main_rect, border_token, border_width);
    } else {
        let top_h = ((main_h - SECTION_GAP) * 0.56).max(110.0);
        let bottom_h = (main_h - SECTION_GAP - top_h).max(110.0);
        let top_rect = Rect::new(OUTER_PAD, main_y, content_w, top_h);
        let bottom_rect = Rect::new(OUTER_PAD, main_y + top_h + SECTION_GAP, content_w, bottom_h);

        match state.active_tab {
            PipeCorrelatorTab::CorrelationCurve => {
                render_correlation_panel(
                    &mut commands,
                    top_rect,
                    state,
                    &curve_points,
                    mapped_peak,
                    true,
                    border_token,
                    border_width,
                );
                render_pipeline_map_panel(
                    &mut commands,
                    bottom_rect,
                    state,
                    rendered_segments,
                    false,
                    border_token,
                    border_width,
                );
            }
            PipeCorrelatorTab::PipelineSegmentMap => {
                render_pipeline_map_panel(
                    &mut commands,
                    top_rect,
                    state,
                    rendered_segments,
                    true,
                    border_token,
                    border_width,
                );
                render_correlation_panel(
                    &mut commands,
                    bottom_rect,
                    state,
                    &curve_points,
                    mapped_peak,
                    false,
                    border_token,
                    border_width,
                );
            }
        }
    }

    let footer_rect = Rect::new(OUTER_PAD, footer_y, content_w, FOOTER_HEIGHT);
    render_footer(
        &mut commands,
        footer_rect,
        state,
        curve_points.len(),
        rendered_segments.len(),
        border_token,
        border_width,
    );

    if commands.len() > PIPE_CORRELATOR_MAX_DRAW_COMMANDS {
        commands.truncate(PIPE_CORRELATOR_MAX_DRAW_COMMANDS);
    }

    let total_commands = commands.len();
    let stats = PipeCorrelatorRenderStats {
        total_commands,
        curve_points_rendered: curve_points.len(),
        segments_rendered: rendered_segments.len(),
        within_budget: total_commands <= PIPE_CORRELATOR_MAX_DRAW_COMMANDS,
    };

    (commands, stats)
}
