use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::coalseam_rockburst_monitor_ui::copy::copy_text;
use crate::views::coalseam_rockburst_monitor_ui::state::{
    CoalseamMonitorRenderStats, CoalseamMonitorTab, CoalseamMonitorViewport,
    CoalseamRockburstMonitorViewState,
};
use crate::views::studio_theme::{DawThemeId, StudioThemeTokens};

pub const COALSEAM_W4_MAX_DRAW2D_OPS: usize = 1150;

const MAX_RENDERED_SPECTRUM_BARS: usize = 64;
const OUTER_PAD: f32 = 16.0;
const SECTION_GAP: f32 = 12.0;
const HEADER_HEIGHT: f32 = 64.0;
const KPI_ROW_HEIGHT: f32 = 84.0;
const FOOTER_HEIGHT: f32 = 30.0;

fn token_color(token: Token) -> Draw2dColor {
    Draw2dColor::Token(token)
}

fn no_color() -> Draw2dColor {
    Draw2dColor::Token(Token::NONE)
}

fn sanitize_finite(value: f32, fallback: f32) -> f32 {
    if value.is_finite() { value } else { fallback }
}

fn theme_badge_label(theme: DawThemeId) -> &'static str {
    match theme {
        DawThemeId::Dark => "深色",
        DawThemeId::Light => "浅色",
        DawThemeId::WarmAnalog => "暖模拟",
        DawThemeId::HighContrast => "高对比",
    }
}

fn hazard_level_index(label_zh: &str) -> usize {
    if label_zh == copy_text("grade_strong") {
        3
    } else if label_zh == copy_text("grade_moderate") {
        2
    } else if label_zh == copy_text("grade_weak") {
        1
    } else {
        0
    }
}

fn hazard_accent_token(level: usize) -> Token {
    match level {
        3 => Token::ERROR,
        2 => Token::WARNING,
        1 => Token::ACCENT,
        _ => Token::SUCCESS,
    }
}

fn push_cmd(commands: &mut Vec<Draw2dCommand>, cmd: Draw2dCommand) {
    if commands.len() < COALSEAM_W4_MAX_DRAW2D_OPS {
        commands.push(cmd);
    }
}

fn push_card(
    commands: &mut Vec<Draw2dCommand>,
    rect: Rect,
    fill: Token,
    border: Token,
    stroke_width: f32,
    radius: f32,
) {
    push_cmd(
        commands,
        Draw2dCommand::RoundedRect {
            rect,
            radii: [radius; 4],
            fill: token_color(fill),
            stroke: token_color(border),
            stroke_width,
            opacity: 1.0,
        },
    );
}

fn push_label(
    commands: &mut Vec<Draw2dCommand>,
    rect: Rect,
    text: impl Into<String>,
    size: f32,
    color_token: Token,
) {
    push_cmd(
        commands,
        Draw2dCommand::text(rect, text, size, token_color(color_token)),
    );
}

fn downsample_spectrum_bins(bins: &[f32]) -> Vec<f32> {
    if bins.is_empty() {
        return Vec::new();
    }
    if bins.len() <= MAX_RENDERED_SPECTRUM_BARS {
        return bins
            .iter()
            .map(|&v| sanitize_finite(v, 0.0).clamp(0.0, 1.0))
            .collect();
    }
    let count = MAX_RENDERED_SPECTRUM_BARS;
    let last_src = bins.len().saturating_sub(1);
    let mut out = Vec::with_capacity(count);
    for idx in 0..count {
        let start = (idx * bins.len()) / count;
        let end = (((idx + 1) * bins.len()) / count)
            .max(start + 1)
            .min(last_src + 1);
        let mut peak = 0.0_f32;
        for &raw in &bins[start..end] {
            let clean = sanitize_finite(raw, 0.0).clamp(0.0, 1.0);
            if clean > peak {
                peak = clean;
            }
        }
        out.push(peak);
    }
    out
}

fn compute_band_means(bins: &[f32]) -> [f32; 3] {
    if bins.is_empty() {
        return [0.0, 0.0, 0.0];
    }
    let len = bins.len();
    let split_a = (len / 3).max(1);
    let split_b = ((len * 2) / 3).max(split_a).min(len);
    let ranges = [(0, split_a), (split_a, split_b), (split_b, len)];
    let mut out = [0.0_f32; 3];
    for (slot, &(s, e)) in ranges.iter().enumerate() {
        if e > s {
            let mut sum = 0.0_f32;
            for &v in &bins[s..e] {
                sum += sanitize_finite(v, 0.0).clamp(0.0, 1.0);
            }
            out[slot] = (sum / (e - s) as f32).clamp(0.0, 1.0);
        }
    }
    out
}

fn render_header(
    commands: &mut Vec<Draw2dCommand>,
    rect: Rect,
    state: &CoalseamRockburstMonitorViewState,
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

    let level = hazard_level_index(&state.hazard_label_zh);
    let accent_bar_token = if state.burst_triggered {
        Token::ERROR
    } else {
        hazard_accent_token(level)
    };
    push_cmd(
        commands,
        Draw2dCommand::RoundedRect {
            rect: Rect::new(
                rect.origin.x + 12.0,
                rect.origin.y + 12.0,
                4.0,
                (rect.height() - 24.0).max(8.0),
            ),
            radii: [2.0; 4],
            fill: token_color(accent_bar_token),
            stroke: no_color(),
            stroke_width: 0.0,
            opacity: 1.0,
        },
    );

    push_label(
        commands,
        Rect::new(rect.origin.x + 26.0, rect.origin.y + 10.0, 380.0, 22.0),
        copy_text("panel_title"),
        16.0,
        Token::TEXT_PRIMARY,
    );

    let workface_display = if state.workface_code.trim().is_empty() {
        "未命名工作面"
    } else {
        state.workface_code.as_str()
    };
    let hazard_display = if state.hazard_label_zh.trim().is_empty() {
        copy_text("grade_none")
    } else {
        state.hazard_label_zh.as_str()
    };
    let subtitle = format!(
        "工作面 {} · 频谱通道 {} · {}",
        workface_display,
        state.spectrum_bins_norm.len(),
        hazard_display
    );
    push_label(
        commands,
        Rect::new(rect.origin.x + 26.0, rect.origin.y + 36.0, 420.0, 18.0),
        subtitle,
        11.5,
        Token::TEXT_SECONDARY,
    );

    let theme_w = 68.0;
    let status_w = 148.0;
    let tab_w = 142.0;
    let gap = 8.0;
    let right_x = rect.origin.x + rect.width() - 14.0;

    let theme_rect = Rect::new(right_x - theme_w, rect.origin.y + 17.0, theme_w, 30.0);
    push_card(
        commands,
        theme_rect,
        Token::SURFACE_RAISED,
        border_token,
        border_width,
        6.0,
    );
    push_label(
        commands,
        Rect::new(
            theme_rect.origin.x + 12.0,
            theme_rect.origin.y + 7.0,
            theme_w - 20.0,
            16.0,
        ),
        theme_badge_label(theme),
        11.5,
        Token::TEXT_SECONDARY,
    );

    let status_rect = Rect::new(
        theme_rect.origin.x - gap - status_w,
        rect.origin.y + 17.0,
        status_w,
        30.0,
    );
    let (badge_fill, badge_stroke, badge_text_token, badge_text) = if state.burst_triggered {
        (
            Token::ERROR_SOFT,
            Token::ERROR,
            Token::ERROR,
            copy_text("badge_triggered"),
        )
    } else {
        (
            Token::SUCCESS_SOFT,
            Token::SUCCESS,
            Token::SUCCESS,
            copy_text("badge_nominal"),
        )
    };
    push_card(commands, status_rect, badge_fill, badge_stroke, 1.2, 6.0);
    push_cmd(
        commands,
        Draw2dCommand::Circle {
            center: Vec2::new(status_rect.origin.x + 14.0, status_rect.origin.y + 15.0),
            radius: 4.0,
            fill: token_color(badge_stroke),
            stroke: no_color(),
            stroke_width: 0.0,
            opacity: 1.0,
        },
    );
    push_label(
        commands,
        Rect::new(
            status_rect.origin.x + 24.0,
            status_rect.origin.y + 7.0,
            status_w - 30.0,
            16.0,
        ),
        badge_text,
        11.5,
        badge_text_token,
    );

    let tab_trend_rect = Rect::new(
        status_rect.origin.x - gap - tab_w,
        rect.origin.y + 17.0,
        tab_w,
        30.0,
    );
    let tab_spec_rect = Rect::new(
        tab_trend_rect.origin.x - gap - tab_w,
        rect.origin.y + 17.0,
        tab_w,
        30.0,
    );

    let tabs = [
        (
            tab_spec_rect,
            CoalseamMonitorTab::FractureSpectrum,
            copy_text("tab_spectrum"),
        ),
        (
            tab_trend_rect,
            CoalseamMonitorTab::EnergyTrend,
            copy_text("tab_energy_trend"),
        ),
    ];
    for (tab_rect, tab_kind, label) in tabs {
        let active = state.active_tab == tab_kind;
        let fill = if active {
            Token::ACCENT
        } else {
            Token::SURFACE_RAISED
        };
        let border = if active { Token::ACCENT } else { border_token };
        let text_tok = if active {
            Token::ON_PRIMARY
        } else {
            Token::TEXT_SECONDARY
        };
        push_card(commands, tab_rect, fill, border, border_width, 6.0);
        push_label(
            commands,
            Rect::new(
                tab_rect.origin.x + 12.0,
                tab_rect.origin.y + 7.0,
                tab_w - 20.0,
                16.0,
            ),
            label,
            11.5,
            text_tok,
        );
    }
}

fn render_kpi_row(
    commands: &mut Vec<Draw2dCommand>,
    rect: Rect,
    state: &CoalseamRockburstMonitorViewState,
    border_token: Token,
    border_width: f32,
) {
    let card_gap = 12.0;
    let card_w = ((rect.width() - card_gap * 3.0) / 4.0).max(80.0);

    let b_val = sanitize_finite(state.b_value, 0.0).max(0.0);
    let ei_val = sanitize_finite(state.energy_index, 0.0).max(0.0);
    let rate_val = sanitize_finite(state.event_rate_per_hour, 0.0).max(0.0);
    let stalta_val = sanitize_finite(state.sta_lta_ratio, 0.0).max(0.0);

    let b_token = if b_val > 0.0 && b_val < 0.65 {
        Token::ERROR
    } else if b_val > 0.0 && b_val < 0.85 {
        Token::WARNING
    } else {
        Token::SUCCESS
    };
    let ei_token = if ei_val >= 3.0 {
        Token::ERROR
    } else if ei_val >= 1.8 {
        Token::WARNING
    } else {
        Token::ACCENT
    };
    let rate_token = if rate_val >= 25.0 {
        Token::ERROR
    } else if rate_val >= 12.0 {
        Token::WARNING
    } else {
        Token::ACCENT
    };
    let stalta_token = if stalta_val >= 3.5 {
        Token::ERROR
    } else if stalta_val >= 2.2 {
        Token::WARNING
    } else {
        Token::SUCCESS
    };

    let items = [
        (
            copy_text("metric_b_value"),
            format!("{:.2}", b_val),
            (b_val / 1.5).clamp(0.0, 1.0),
            b_token,
            "低值示应力集中",
        ),
        (
            copy_text("metric_energy_index"),
            format!("{:.2}", ei_val),
            (ei_val / 4.0).clamp(0.0, 1.0),
            ei_token,
            "煤岩弹性能释放比",
        ),
        (
            copy_text("metric_event_rate"),
            format!("{:.1} 次/时", rate_val),
            (rate_val / 40.0).clamp(0.0, 1.0),
            rate_token,
            "近一小时微震计数",
        ),
        (
            copy_text("metric_sta_lta"),
            format!("{:.2}", stalta_val),
            (stalta_val / 6.0).clamp(0.0, 1.0),
            stalta_token,
            "破裂突增触发门限",
        ),
    ];

    for (idx, (title, value_text, ratio, accent_tok, note)) in items.iter().enumerate() {
        let x = rect.origin.x + idx as f32 * (card_w + card_gap);
        let card_rect = Rect::new(x, rect.origin.y, card_w, rect.height());
        push_card(
            commands,
            card_rect,
            Token::SURFACE_RAISED,
            border_token,
            border_width,
            8.0,
        );

        push_cmd(
            commands,
            Draw2dCommand::Rect {
                rect: Rect::new(x + 14.0, rect.origin.y + 10.0, 28.0, 3.0),
                fill: token_color(*accent_tok),
                stroke: no_color(),
                stroke_width: 0.0,
                opacity: 0.95,
            },
        );

        push_label(
            commands,
            Rect::new(x + 14.0, rect.origin.y + 18.0, card_w - 28.0, 16.0),
            *title,
            11.5,
            Token::TEXT_SECONDARY,
        );

        push_label(
            commands,
            Rect::new(x + 14.0, rect.origin.y + 36.0, card_w - 28.0, 22.0),
            value_text.clone(),
            18.0,
            Token::TEXT_PRIMARY,
        );

        let bar_y = rect.origin.y + rect.height() - 18.0;
        let bar_w = (card_w - 28.0).max(24.0);
        push_cmd(
            commands,
            Draw2dCommand::RoundedRect {
                rect: Rect::new(x + 14.0, bar_y, bar_w, 5.0),
                radii: [2.5; 4],
                fill: token_color(Token::SURFACE_SUNKEN),
                stroke: no_color(),
                stroke_width: 0.0,
                opacity: 1.0,
            },
        );
        let fill_w = (bar_w * *ratio).max(4.0).min(bar_w);
        push_cmd(
            commands,
            Draw2dCommand::RoundedRect {
                rect: Rect::new(x + 14.0, bar_y, fill_w, 5.0),
                radii: [2.5; 4],
                fill: token_color(*accent_tok),
                stroke: no_color(),
                stroke_width: 0.0,
                opacity: 1.0,
            },
        );

        push_label(
            commands,
            Rect::new(x + card_w - 118.0, rect.origin.y + 18.0, 106.0, 15.0),
            *note,
            10.0,
            Token::TEXT_SECONDARY,
        );
    }
}

fn render_main_chart_panel(
    commands: &mut Vec<Draw2dCommand>,
    rect: Rect,
    state: &CoalseamRockburstMonitorViewState,
    bins: &[f32],
    border_token: Token,
    border_width: f32,
) -> usize {
    push_card(
        commands,
        rect,
        Token::SURFACE_RAISED,
        border_token,
        border_width,
        10.0,
    );

    let panel_title = match state.active_tab {
        CoalseamMonitorTab::FractureSpectrum => copy_text("tab_spectrum"),
        CoalseamMonitorTab::EnergyTrend => copy_text("tab_energy_trend"),
    };
    push_label(
        commands,
        Rect::new(rect.origin.x + 16.0, rect.origin.y + 12.0, 260.0, 20.0),
        panel_title,
        14.0,
        Token::TEXT_PRIMARY,
    );

    let subtitle = match state.active_tab {
        CoalseamMonitorTab::FractureSpectrum => "低频顶板来压 · 中频煤岩主破裂 · 高频声发射前兆",
        CoalseamMonitorTab::EnergyTrend => "归一化能量释放包络与冲击前兆警戒线",
    };
    push_label(
        commands,
        Rect::new(rect.origin.x + 16.0, rect.origin.y + 34.0, 380.0, 16.0),
        subtitle,
        11.0,
        Token::TEXT_SECONDARY,
    );

    let plot_x = rect.origin.x + 48.0;
    let plot_y = rect.origin.y + 62.0;
    let plot_w = (rect.width() - 68.0).max(60.0);
    let plot_h = (rect.height() - 104.0).max(60.0);
    let plot_rect = Rect::new(plot_x, plot_y, plot_w, plot_h);

    push_card(
        commands,
        plot_rect,
        Token::SURFACE_SUNKEN,
        border_token,
        1.0,
        6.0,
    );

    let grid_levels = [0.25_f32, 0.50_f32, 0.75_f32, 1.0_f32];
    for &lvl in &grid_levels {
        let y = plot_y + plot_h * (1.0 - lvl);
        push_cmd(
            commands,
            Draw2dCommand::Line {
                start: Vec2::new(plot_x + 4.0, y),
                end: Vec2::new(plot_x + plot_w - 4.0, y),
                color: token_color(Token::DIVIDER),
                width: 1.0,
                opacity: 0.7,
            },
        );
        push_label(
            commands,
            Rect::new(rect.origin.x + 8.0, y - 7.0, 36.0, 14.0),
            format!("{:.0}%", lvl * 100.0),
            10.0,
            Token::TEXT_SECONDARY,
        );
    }

    let warn_y = plot_y + plot_h * (1.0 - 0.75);
    push_cmd(
        commands,
        Draw2dCommand::Line {
            start: Vec2::new(plot_x + 4.0, warn_y),
            end: Vec2::new(plot_x + plot_w - 4.0, warn_y),
            color: token_color(Token::WARNING),
            width: 1.4,
            opacity: 0.85,
        },
    );
    push_label(
        commands,
        Rect::new(plot_x + plot_w - 92.0, warn_y - 16.0, 88.0, 14.0),
        "冲击前兆警戒线",
        10.0,
        Token::WARNING,
    );

    if bins.is_empty() {
        let empty_box = Rect::new(
            plot_x + (plot_w - 300.0).max(12.0) * 0.5,
            plot_y + (plot_h - 44.0).max(12.0) * 0.5,
            300.0_f32.min(plot_w - 16.0).max(60.0),
            44.0,
        );
        push_card(
            commands,
            empty_box,
            Token::SURFACE_RAISED,
            border_token,
            border_width,
            8.0,
        );
        push_label(
            commands,
            Rect::new(
                empty_box.origin.x + 16.0,
                empty_box.origin.y + 13.0,
                empty_box.width() - 24.0,
                18.0,
            ),
            copy_text("empty_telemetry"),
            12.5,
            Token::TEXT_SECONDARY,
        );
        return 0;
    }

    let mut rendered_count = 0usize;
    match state.active_tab {
        CoalseamMonitorTab::FractureSpectrum => {
            let n = bins.len();
            let slot_w = (plot_w - 16.0) / n as f32;
            let bar_w = (slot_w * 0.72).max(2.0);
            let mut peak_idx = 0usize;
            let mut peak_val = 0.0_f32;
            for (idx, &val) in bins.iter().enumerate() {
                if val > peak_val {
                    peak_val = val;
                    peak_idx = idx;
                }
                let bar_h = (val * (plot_h - 14.0)).max(2.0);
                let x = plot_x + 8.0 + idx as f32 * slot_w + (slot_w - bar_w) * 0.5;
                let y = plot_y + plot_h - bar_h - 4.0;
                let bar_tok = if val >= 0.78 {
                    Token::ERROR
                } else if val >= 0.52 {
                    Token::WARNING
                } else {
                    Token::ACCENT
                };
                push_cmd(
                    commands,
                    Draw2dCommand::RoundedRect {
                        rect: Rect::new(x, y, bar_w, bar_h),
                        radii: [2.0, 2.0, 0.0, 0.0],
                        fill: token_color(bar_tok),
                        stroke: no_color(),
                        stroke_width: 0.0,
                        opacity: 0.92,
                    },
                );
                rendered_count += 1;
            }
            let peak_x = plot_x + 8.0 + (peak_idx as f32 + 0.5) * slot_w;
            let peak_y = plot_y + plot_h - (peak_val * (plot_h - 14.0)).max(2.0) - 8.0;
            push_cmd(
                commands,
                Draw2dCommand::Circle {
                    center: Vec2::new(peak_x, peak_y.max(plot_y + 8.0)),
                    radius: 4.5,
                    fill: token_color(Token::ERROR),
                    stroke: token_color(Token::ON_PRIMARY),
                    stroke_width: 1.2,
                    opacity: 1.0,
                },
            );
        }
        CoalseamMonitorTab::EnergyTrend => {
            let n = bins.len();
            let mut points = Vec::with_capacity(n);
            let mut peak_pt = Vec2::new(plot_x + 8.0, plot_y + plot_h - 8.0);
            let mut peak_val = -1.0_f32;
            for (idx, &val) in bins.iter().enumerate() {
                let t = if n > 1 {
                    idx as f32 / (n - 1) as f32
                } else {
                    0.5
                };
                let x = plot_x + 10.0 + t * (plot_w - 20.0);
                let y = plot_y + plot_h - 8.0 - val * (plot_h - 18.0);
                let pt = Vec2::new(x, y);
                if val > peak_val {
                    peak_val = val;
                    peak_pt = pt;
                }
                points.push(pt);
                rendered_count += 1;
            }
            if points.len() >= 2 {
                push_cmd(
                    commands,
                    Draw2dCommand::Polyline {
                        points,
                        color: token_color(Token::ACCENT),
                        width: 2.4,
                        closed: false,
                        opacity: 1.0,
                    },
                );
            }
            push_cmd(
                commands,
                Draw2dCommand::Circle {
                    center: peak_pt,
                    radius: 5.0,
                    fill: token_color(Token::WARNING),
                    stroke: token_color(Token::ON_PRIMARY),
                    stroke_width: 1.4,
                    opacity: 1.0,
                },
            );
        }
    }

    let axis_y = plot_y + plot_h + 10.0;
    let third = plot_w / 3.0;
    push_label(
        commands,
        Rect::new(plot_x, axis_y, third, 16.0),
        "低频顶板来压区",
        10.5,
        Token::TEXT_SECONDARY,
    );
    push_label(
        commands,
        Rect::new(plot_x + third, axis_y, third, 16.0),
        "中频煤岩主破裂区",
        10.5,
        Token::TEXT_SECONDARY,
    );
    push_label(
        commands,
        Rect::new(plot_x + third * 2.0, axis_y, third, 16.0),
        "高频声发射前兆区",
        10.5,
        Token::TEXT_SECONDARY,
    );

    rendered_count
}

fn render_side_column(
    commands: &mut Vec<Draw2dCommand>,
    rect: Rect,
    state: &CoalseamRockburstMonitorViewState,
    bins: &[f32],
    border_token: Token,
    border_width: f32,
) {
    let top_h = ((rect.height() - SECTION_GAP) * 0.52).max(120.0);
    let top_rect = Rect::new(rect.origin.x, rect.origin.y, rect.width(), top_h);
    let bottom_rect = Rect::new(
        rect.origin.x,
        rect.origin.y + top_h + SECTION_GAP,
        rect.width(),
        (rect.height() - top_h - SECTION_GAP).max(100.0),
    );

    push_card(
        commands,
        top_rect,
        Token::SURFACE_RAISED,
        border_token,
        border_width,
        10.0,
    );
    push_label(
        commands,
        Rect::new(
            top_rect.origin.x + 14.0,
            top_rect.origin.y + 12.0,
            top_rect.width() - 28.0,
            20.0,
        ),
        "冲击地压危险分级研判",
        13.5,
        Token::TEXT_PRIMARY,
    );

    let active_level = hazard_level_index(&state.hazard_label_zh);
    let grades = [
        (0usize, copy_text("grade_none"), Token::SUCCESS),
        (1usize, copy_text("grade_weak"), Token::ACCENT),
        (2usize, copy_text("grade_moderate"), Token::WARNING),
        (3usize, copy_text("grade_strong"), Token::ERROR),
    ];
    let row_start_y = top_rect.origin.y + 44.0;
    let row_h = ((top_rect.height() - 60.0) / 4.0).clamp(26.0, 44.0);
    for (idx, &(lvl, label, tok)) in grades.iter().enumerate() {
        let ry = row_start_y + idx as f32 * row_h;
        let is_active = lvl == active_level;
        let pill_rect = Rect::new(
            top_rect.origin.x + 14.0,
            ry,
            (top_rect.width() - 28.0).max(60.0),
            (row_h - 6.0).max(20.0),
        );
        let fill = if is_active {
            Token::SURFACE_SUNKEN
        } else {
            Token::SURFACE
        };
        let border = if is_active { tok } else { border_token };
        push_card(
            commands,
            pill_rect,
            fill,
            border,
            if is_active { 1.6 } else { 1.0 },
            6.0,
        );
        push_cmd(
            commands,
            Draw2dCommand::Circle {
                center: Vec2::new(
                    pill_rect.origin.x + 14.0,
                    pill_rect.origin.y + pill_rect.height() * 0.5,
                ),
                radius: if is_active { 5.0 } else { 3.5 },
                fill: token_color(tok),
                stroke: no_color(),
                stroke_width: 0.0,
                opacity: if is_active { 1.0 } else { 0.45 },
            },
        );
        push_label(
            commands,
            Rect::new(
                pill_rect.origin.x + 28.0,
                pill_rect.origin.y + (pill_rect.height() - 16.0) * 0.5,
                pill_rect.width() - 90.0,
                16.0,
            ),
            label,
            12.0,
            if is_active {
                Token::TEXT_PRIMARY
            } else {
                Token::TEXT_SECONDARY
            },
        );
        if is_active {
            push_label(
                commands,
                Rect::new(
                    pill_rect.origin.x + pill_rect.width() - 62.0,
                    pill_rect.origin.y + (pill_rect.height() - 14.0) * 0.5,
                    52.0,
                    14.0,
                ),
                "当前等级",
                10.5,
                tok,
            );
        }
    }

    push_card(
        commands,
        bottom_rect,
        Token::SURFACE_RAISED,
        border_token,
        border_width,
        10.0,
    );
    push_label(
        commands,
        Rect::new(
            bottom_rect.origin.x + 14.0,
            bottom_rect.origin.y + 12.0,
            bottom_rect.width() - 28.0,
            20.0,
        ),
        "三频带微震能量分布",
        13.5,
        Token::TEXT_PRIMARY,
    );

    let means = compute_band_means(bins);
    let band_rows = [
        ("低频顶板来压", means[0], Token::ACCENT),
        ("中频煤岩主破裂", means[1], Token::WARNING),
        ("高频声发射前兆", means[2], Token::ERROR),
    ];
    let band_start_y = bottom_rect.origin.y + 44.0;
    let band_step = ((bottom_rect.height() - 56.0) / 3.0).clamp(32.0, 56.0);
    let track_w = (bottom_rect.width() - 28.0).max(40.0);

    for (idx, &(name, ratio, tok)) in band_rows.iter().enumerate() {
        let by = band_start_y + idx as f32 * band_step;
        push_label(
            commands,
            Rect::new(bottom_rect.origin.x + 14.0, by, track_w - 60.0, 16.0),
            name,
            11.5,
            Token::TEXT_SECONDARY,
        );
        push_label(
            commands,
            Rect::new(
                bottom_rect.origin.x + bottom_rect.width() - 62.0,
                by,
                48.0,
                16.0,
            ),
            format!("{:.0}%", ratio * 100.0),
            11.5,
            Token::TEXT_PRIMARY,
        );
        push_cmd(
            commands,
            Draw2dCommand::RoundedRect {
                rect: Rect::new(bottom_rect.origin.x + 14.0, by + 20.0, track_w, 8.0),
                radii: [4.0; 4],
                fill: token_color(Token::SURFACE_SUNKEN),
                stroke: no_color(),
                stroke_width: 0.0,
                opacity: 1.0,
            },
        );
        let fill_w = (track_w * ratio).max(4.0).min(track_w);
        push_cmd(
            commands,
            Draw2dCommand::RoundedRect {
                rect: Rect::new(bottom_rect.origin.x + 14.0, by + 20.0, fill_w, 8.0),
                radii: [4.0; 4],
                fill: token_color(tok),
                stroke: no_color(),
                stroke_width: 0.0,
                opacity: 0.92,
            },
        );
    }
}

fn render_footer(
    commands: &mut Vec<Draw2dCommand>,
    rect: Rect,
    state: &CoalseamRockburstMonitorViewState,
    bars_rendered: usize,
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
        "井下微震监测渲染通道 {} · 触发状态 {}",
        bars_rendered,
        if state.burst_triggered {
            copy_text("badge_triggered")
        } else {
            copy_text("badge_nominal")
        }
    );
    push_label(
        commands,
        Rect::new(rect.origin.x + 12.0, rect.origin.y + 7.0, 480.0, 16.0),
        left_text,
        11.0,
        Token::TEXT_SECONDARY,
    );
    push_label(
        commands,
        Rect::new(
            rect.origin.x + rect.width() - 220.0,
            rect.origin.y + 7.0,
            208.0,
            16.0,
        ),
        format!("绘制图元上限 {}", COALSEAM_W4_MAX_DRAW2D_OPS),
        11.0,
        Token::TEXT_SECONDARY,
    );
}

pub fn render_coalseam_rockburst_monitor_view(
    state: &CoalseamRockburstMonitorViewState,
    viewport: CoalseamMonitorViewport,
    theme: DawThemeId,
) -> (Vec<Draw2dCommand>, CoalseamMonitorRenderStats) {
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
    let height = sanitize_finite(viewport.height, 760.0).max(480.0);

    let mut commands = Vec::with_capacity(256);

    push_cmd(
        &mut commands,
        Draw2dCommand::Rect {
            rect: Rect::new(0.0, 0.0, width, height),
            fill: token_color(Token::SURFACE),
            stroke: no_color(),
            stroke_width: 0.0,
            opacity: 1.0,
        },
    );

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
    render_kpi_row(&mut commands, kpi_rect, state, border_token, border_width);

    let body_y = kpi_rect.origin.y + kpi_rect.height() + SECTION_GAP;
    let footer_y = height - OUTER_PAD - FOOTER_HEIGHT;
    let body_h = (footer_y - SECTION_GAP - body_y).max(200.0);

    let left_w = ((content_w - SECTION_GAP) * 0.66).max(320.0);
    let right_w = (content_w - SECTION_GAP - left_w).max(200.0);

    let sampled_bins = downsample_spectrum_bins(&state.spectrum_bins_norm);
    let left_rect = Rect::new(OUTER_PAD, body_y, left_w, body_h);
    let bars_rendered = render_main_chart_panel(
        &mut commands,
        left_rect,
        state,
        &sampled_bins,
        border_token,
        border_width,
    );

    let right_rect = Rect::new(OUTER_PAD + left_w + SECTION_GAP, body_y, right_w, body_h);
    render_side_column(
        &mut commands,
        right_rect,
        state,
        &sampled_bins,
        border_token,
        border_width,
    );

    let footer_rect = Rect::new(OUTER_PAD, footer_y, content_w, FOOTER_HEIGHT);
    render_footer(
        &mut commands,
        footer_rect,
        state,
        bars_rendered,
        border_token,
        border_width,
    );

    let total_commands = commands.len();
    let stats = CoalseamMonitorRenderStats {
        total_commands,
        bars_rendered,
        within_budget: total_commands <= COALSEAM_W4_MAX_DRAW2D_OPS,
    };

    (commands, stats)
}
