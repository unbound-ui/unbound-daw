use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::rail_wheel_passby_ui::copy::copy_text;
use crate::views::rail_wheel_passby_ui::state::{
    CorrugationBandBarVm, PassbyImpactBarVm, PassbyRenderStats, PassbySeverityTier,
    PassbyUiFrameBudget, PassbyUiViewport, RailWheelPassbyViewState,
};
use crate::views::studio_theme::{DawThemeId, StudioThemeTokens};

pub const W4_MAX_DRAW2D_OPS: usize = 1150;

const MAX_RENDERED_DOPPLER_POINTS: usize = 128;
const MAX_RENDERED_IMPACT_BARS: usize = 32;
const MAX_RENDERED_CORRUGATION_BANDS: usize = 32;

const OUTER_PAD: f32 = 16.0;
const SECTION_GAP: f32 = 12.0;
const HEADER_HEIGHT: f32 = 64.0;
const KPI_ROW_HEIGHT: f32 = 76.0;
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

fn severity_token(severity: PassbySeverityTier) -> Token {
    match severity {
        PassbySeverityTier::Normal => Token::SUCCESS,
        PassbySeverityTier::Watch => Token::ACCENT,
        PassbySeverityTier::Warning => Token::WARNING,
        PassbySeverityTier::Critical => Token::ERROR,
    }
}

fn downsample_doppler(ratios: &[f32]) -> Vec<f32> {
    if ratios.is_empty() {
        return Vec::new();
    }
    if ratios.len() <= MAX_RENDERED_DOPPLER_POINTS {
        return ratios
            .iter()
            .map(|&v| sanitize_finite(v, 1.0).clamp(0.5, 1.5))
            .collect();
    }
    let count = MAX_RENDERED_DOPPLER_POINTS;
    let last_src = ratios.len().saturating_sub(1);
    let mut out = Vec::with_capacity(count);
    for idx in 0..count {
        let src_idx = (idx * last_src) / (count - 1);
        let raw = ratios.get(src_idx).copied().unwrap_or(1.0);
        out.push(sanitize_finite(raw, 1.0).clamp(0.5, 1.5));
    }
    out
}

fn push_bg_cmd(
    commands: &mut Vec<Draw2dCommand>,
    budget: &mut PassbyUiFrameBudget,
    cmd: Draw2dCommand,
) {
    commands.push(cmd);
    budget.background_ops = budget.background_ops.saturating_add(1);
}

fn push_doppler_cmd(
    commands: &mut Vec<Draw2dCommand>,
    budget: &mut PassbyUiFrameBudget,
    cmd: Draw2dCommand,
) {
    commands.push(cmd);
    budget.doppler_curve_ops = budget.doppler_curve_ops.saturating_add(1);
}

fn push_impact_cmd(
    commands: &mut Vec<Draw2dCommand>,
    budget: &mut PassbyUiFrameBudget,
    cmd: Draw2dCommand,
) {
    commands.push(cmd);
    budget.impact_bar_ops = budget.impact_bar_ops.saturating_add(1);
}

fn push_corrugation_cmd(
    commands: &mut Vec<Draw2dCommand>,
    budget: &mut PassbyUiFrameBudget,
    cmd: Draw2dCommand,
) {
    commands.push(cmd);
    budget.corrugation_spectrum_ops = budget.corrugation_spectrum_ops.saturating_add(1);
}

fn push_label_cmd(
    commands: &mut Vec<Draw2dCommand>,
    budget: &mut PassbyUiFrameBudget,
    rect: Rect,
    text: impl Into<String>,
    size: f32,
    color_token: Token,
) {
    commands.push(Draw2dCommand::text(
        rect,
        text,
        size,
        token_color(color_token),
    ));
    budget.label_ops = budget.label_ops.saturating_add(1);
}

fn push_card(
    commands: &mut Vec<Draw2dCommand>,
    budget: &mut PassbyUiFrameBudget,
    rect: Rect,
    fill: Token,
    border: Token,
    stroke_width: f32,
    radius: f32,
) {
    push_bg_cmd(
        commands,
        budget,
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

fn render_header(
    commands: &mut Vec<Draw2dCommand>,
    budget: &mut PassbyUiFrameBudget,
    rect: Rect,
    state: &RailWheelPassbyViewState,
    theme: DawThemeId,
    border_token: Token,
    border_width: f32,
) {
    push_card(
        commands,
        budget,
        rect,
        Token::HEADER_BG,
        border_token,
        border_width,
        10.0,
    );

    push_bg_cmd(
        commands,
        budget,
        Draw2dCommand::RoundedRect {
            rect: Rect::new(
                rect.origin.x + 12.0,
                rect.origin.y + 12.0,
                4.0,
                (rect.height() - 24.0).max(8.0),
            ),
            radii: [2.0; 4],
            fill: token_color(Token::ACCENT),
            stroke: no_color(),
            stroke_width: 0.0,
            opacity: 1.0,
        },
    );

    push_label_cmd(
        commands,
        budget,
        Rect::new(rect.origin.x + 26.0, rect.origin.y + 10.0, 360.0, 22.0),
        copy_text("panel_title"),
        16.0,
        Token::TEXT_PRIMARY,
    );

    let subtitle = format!(
        "{} · 冲击轴数 {} · 波磨频段 {}",
        state.station_name_zh,
        state.impact_bars.len(),
        state.corrugation_bands.len()
    );
    push_label_cmd(
        commands,
        budget,
        Rect::new(rect.origin.x + 26.0, rect.origin.y + 36.0, 420.0, 18.0),
        subtitle,
        11.5,
        Token::TEXT_SECONDARY,
    );

    let theme_w = 72.0;
    let status_w = 132.0;
    let gap = 8.0;
    let right_x = rect.origin.x + rect.width() - 14.0;

    let theme_rect = Rect::new(right_x - theme_w, rect.origin.y + 17.0, theme_w, 30.0);
    push_card(
        commands,
        budget,
        theme_rect,
        Token::SURFACE_RAISED,
        border_token,
        border_width,
        6.0,
    );
    push_label_cmd(
        commands,
        budget,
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
    let (badge_fill, badge_stroke, badge_text_token, badge_text) = if state.alert_active {
        (
            Token::ERROR_SOFT,
            Token::ERROR,
            Token::ERROR,
            "存在告警超限",
        )
    } else {
        (
            Token::SUCCESS_SOFT,
            Token::SUCCESS,
            Token::SUCCESS,
            copy_text("status_normal"),
        )
    };
    push_card(
        commands,
        budget,
        status_rect,
        badge_fill,
        badge_stroke,
        border_width,
        6.0,
    );
    push_bg_cmd(
        commands,
        budget,
        Draw2dCommand::Circle {
            center: Vec2::new(status_rect.origin.x + 14.0, status_rect.origin.y + 15.0),
            radius: 4.0,
            fill: token_color(badge_stroke),
            stroke: no_color(),
            stroke_width: 0.0,
            opacity: 1.0,
        },
    );
    push_label_cmd(
        commands,
        budget,
        Rect::new(
            status_rect.origin.x + 24.0,
            status_rect.origin.y + 7.0,
            status_w - 28.0,
            16.0,
        ),
        badge_text,
        11.5,
        badge_text_token,
    );
}

fn render_kpi_row(
    commands: &mut Vec<Draw2dCommand>,
    budget: &mut PassbyUiFrameBudget,
    rect: Rect,
    state: &RailWheelPassbyViewState,
    border_token: Token,
    border_width: f32,
) {
    let speed = sanitize_finite(state.train_speed_kmh, 0.0).max(0.0);
    let peak_db = sanitize_finite(state.peak_sound_pressure_db, 0.0).max(0.0);
    let crest = sanitize_finite(state.crest_factor, 0.0).max(0.0);
    let exceed_count = state
        .corrugation_bands
        .iter()
        .filter(|b| b.exceeds_limit)
        .count();

    let cards = [
        (
            copy_text("speed_label"),
            format!("{:.1} 公里/时", speed),
            Token::ACCENT,
        ),
        (
            copy_text("peak_label"),
            format!("{:.1} 分贝", peak_db),
            if peak_db >= 104.0 {
                Token::ERROR
            } else {
                Token::WARNING
            },
        ),
        (
            copy_text("crest_label"),
            format!("{:.2} 倍", crest),
            if crest >= 8.5 {
                Token::ERROR
            } else {
                Token::ACCENT
            },
        ),
        (
            "波磨超限频段",
            format!("{} 段", exceed_count),
            if exceed_count >= 2 {
                Token::ERROR
            } else {
                Token::SUCCESS
            },
        ),
    ];

    let gap = 10.0;
    let card_w = ((rect.width() - gap * 3.0) / 4.0).max(80.0);

    for (idx, (label, value, accent_tok)) in cards.iter().enumerate() {
        let x = rect.origin.x + (idx as f32) * (card_w + gap);
        let card_rect = Rect::new(x, rect.origin.y, card_w, rect.height());
        push_card(
            commands,
            budget,
            card_rect,
            Token::SURFACE_RAISED,
            border_token,
            border_width,
            8.0,
        );
        push_bg_cmd(
            commands,
            budget,
            Draw2dCommand::Rect {
                rect: Rect::new(x + 12.0, rect.origin.y + 10.0, 26.0, 3.0),
                fill: token_color(*accent_tok),
                stroke: no_color(),
                stroke_width: 0.0,
                opacity: 0.9,
            },
        );
        push_label_cmd(
            commands,
            budget,
            Rect::new(x + 12.0, rect.origin.y + 18.0, card_w - 24.0, 16.0),
            *label,
            11.0,
            Token::TEXT_SECONDARY,
        );
        push_label_cmd(
            commands,
            budget,
            Rect::new(x + 12.0, rect.origin.y + 40.0, card_w - 24.0, 24.0),
            value.clone(),
            17.0,
            Token::TEXT_PRIMARY,
        );
    }
}

fn render_doppler_panel(
    commands: &mut Vec<Draw2dCommand>,
    budget: &mut PassbyUiFrameBudget,
    rect: Rect,
    ratios: &[f32],
    border_token: Token,
    border_width: f32,
) -> usize {
    push_card(
        commands,
        budget,
        rect,
        Token::SURFACE_RAISED,
        border_token,
        border_width,
        10.0,
    );

    push_label_cmd(
        commands,
        budget,
        Rect::new(rect.origin.x + 14.0, rect.origin.y + 10.0, 240.0, 20.0),
        copy_text("doppler_track"),
        13.5,
        Token::TEXT_PRIMARY,
    );

    let plot_x = rect.origin.x + 54.0;
    let plot_y = rect.origin.y + 38.0;
    let plot_w = (rect.width() - 72.0).max(40.0);
    let plot_h = (rect.height() - 62.0).max(32.0);

    push_doppler_cmd(
        commands,
        budget,
        Draw2dCommand::RoundedRect {
            rect: Rect::new(plot_x, plot_y, plot_w, plot_h),
            radii: [6.0; 4],
            fill: token_color(Token::SURFACE_SUNKEN),
            stroke: token_color(Token::DIVIDER),
            stroke_width: 1.0,
            opacity: 1.0,
        },
    );

    let grid_ticks = [(1.5_f32, "1.50"), (1.0_f32, "1.00"), (0.5_f32, "0.50")];
    for (val, label) in grid_ticks {
        let norm = (val - 0.5) / 1.0;
        let y = plot_y + plot_h * (1.0 - norm);
        push_doppler_cmd(
            commands,
            budget,
            Draw2dCommand::Line {
                start: Vec2::new(plot_x, y),
                end: Vec2::new(plot_x + plot_w, y),
                color: token_color(if (val - 1.0).abs() < 0.01 {
                    Token::OUTLINE_STRONG
                } else {
                    Token::DIVIDER
                }),
                width: 1.0,
                opacity: 0.55,
            },
        );
        push_label_cmd(
            commands,
            budget,
            Rect::new(rect.origin.x + 12.0, y - 7.0, 38.0, 14.0),
            label,
            10.0,
            Token::TEXT_SECONDARY,
        );
    }

    let sampled = downsample_doppler(ratios);
    if sampled.len() >= 2 {
        let mut points = Vec::with_capacity(sampled.len());
        let denom = (sampled.len() - 1) as f32;
        let mut max_idx = 0usize;
        let mut max_val = sampled[0];
        for (idx, &ratio) in sampled.iter().enumerate() {
            if ratio > max_val {
                max_val = ratio;
                max_idx = idx;
            }
            let x = plot_x + (idx as f32 / denom) * plot_w;
            let norm = ((ratio - 0.5) / 1.0).clamp(0.0, 1.0);
            let y = plot_y + plot_h * (1.0 - norm);
            points.push(Vec2::new(x, y));
        }

        let peak_pt = points[max_idx];
        push_doppler_cmd(
            commands,
            budget,
            Draw2dCommand::Polyline {
                points,
                color: token_color(Token::ACCENT),
                width: 2.2,
                closed: false,
                opacity: 1.0,
            },
        );
        push_doppler_cmd(
            commands,
            budget,
            Draw2dCommand::Circle {
                center: peak_pt,
                radius: 4.5,
                fill: token_color(Token::WARNING),
                stroke: token_color(Token::ON_PRIMARY),
                stroke_width: 1.2,
                opacity: 1.0,
            },
        );
        push_label_cmd(
            commands,
            budget,
            Rect::new(
                rect.origin.x + rect.width() - 180.0,
                rect.origin.y + 11.0,
                164.0,
                16.0,
            ),
            format!("峰值频比 {:.3}", max_val),
            11.0,
            Token::TEXT_SECONDARY,
        );
    }

    sampled.len()
}

fn render_impact_panel(
    commands: &mut Vec<Draw2dCommand>,
    budget: &mut PassbyUiFrameBudget,
    rect: Rect,
    impacts: &[PassbyImpactBarVm],
    border_token: Token,
    border_width: f32,
) -> usize {
    push_card(
        commands,
        budget,
        rect,
        Token::SURFACE_RAISED,
        border_token,
        border_width,
        10.0,
    );

    push_label_cmd(
        commands,
        budget,
        Rect::new(rect.origin.x + 14.0, rect.origin.y + 10.0, 220.0, 20.0),
        copy_text("impact_series"),
        13.5,
        Token::TEXT_PRIMARY,
    );

    let plot_x = rect.origin.x + 48.0;
    let plot_y = rect.origin.y + 38.0;
    let plot_w = (rect.width() - 64.0).max(40.0);
    let plot_h = (rect.height() - 68.0).max(32.0);

    push_impact_cmd(
        commands,
        budget,
        Draw2dCommand::RoundedRect {
            rect: Rect::new(plot_x, plot_y, plot_w, plot_h),
            radii: [6.0; 4],
            fill: token_color(Token::SURFACE_SUNKEN),
            stroke: token_color(Token::DIVIDER),
            stroke_width: 1.0,
            opacity: 1.0,
        },
    );

    let min_db = 60.0_f32;
    let max_db = 130.0_f32;
    let warn_norm = ((104.0 - min_db) / (max_db - min_db)).clamp(0.0, 1.0);
    let warn_y = plot_y + plot_h * (1.0 - warn_norm);
    push_impact_cmd(
        commands,
        budget,
        Draw2dCommand::Line {
            start: Vec2::new(plot_x, warn_y),
            end: Vec2::new(plot_x + plot_w, warn_y),
            color: token_color(Token::WARNING),
            width: 1.2,
            opacity: 0.75,
        },
    );
    push_label_cmd(
        commands,
        budget,
        Rect::new(rect.origin.x + 8.0, warn_y - 7.0, 38.0, 14.0),
        "104",
        10.0,
        Token::WARNING,
    );

    let count = impacts.len().min(MAX_RENDERED_IMPACT_BARS);
    if count > 0 {
        let slot_w = plot_w / (count as f32);
        let bar_w = (slot_w * 0.68).clamp(4.0, 26.0);
        let label_step = if count > 16 { 4 } else { 2 };

        for (idx, item) in impacts.iter().take(count).enumerate() {
            let db_val = sanitize_finite(item.peak_impact_db_re_20upa, min_db);
            let norm = ((db_val - min_db) / (max_db - min_db)).clamp(0.04, 1.0);
            let bar_h = plot_h * norm;
            let bar_x = plot_x + (idx as f32) * slot_w + (slot_w - bar_w) * 0.5;
            let bar_y = plot_y + plot_h - bar_h;
            let fill_tok = severity_token(item.severity);

            push_impact_cmd(
                commands,
                budget,
                Draw2dCommand::RoundedRect {
                    rect: Rect::new(bar_x, bar_y, bar_w, bar_h),
                    radii: [3.0, 3.0, 0.0, 0.0],
                    fill: token_color(fill_tok),
                    stroke: no_color(),
                    stroke_width: 0.0,
                    opacity: 0.92,
                },
            );

            if idx % label_step == 0 {
                push_label_cmd(
                    commands,
                    budget,
                    Rect::new(bar_x - 6.0, plot_y + plot_h + 6.0, 32.0, 14.0),
                    format!("{}轴", item.axle_index),
                    9.5,
                    Token::TEXT_SECONDARY,
                );
            }
        }
    }

    count
}

fn render_corrugation_panel(
    commands: &mut Vec<Draw2dCommand>,
    budget: &mut PassbyUiFrameBudget,
    rect: Rect,
    bands: &[CorrugationBandBarVm],
    border_token: Token,
    border_width: f32,
) -> usize {
    push_card(
        commands,
        budget,
        rect,
        Token::SURFACE_RAISED,
        border_token,
        border_width,
        10.0,
    );

    push_label_cmd(
        commands,
        budget,
        Rect::new(rect.origin.x + 14.0, rect.origin.y + 10.0, 220.0, 20.0),
        copy_text("corrugation_spec"),
        13.5,
        Token::TEXT_PRIMARY,
    );

    let plot_x = rect.origin.x + 48.0;
    let plot_y = rect.origin.y + 38.0;
    let plot_w = (rect.width() - 64.0).max(40.0);
    let plot_h = (rect.height() - 68.0).max(32.0);

    push_corrugation_cmd(
        commands,
        budget,
        Draw2dCommand::RoundedRect {
            rect: Rect::new(plot_x, plot_y, plot_w, plot_h),
            radii: [6.0; 4],
            fill: token_color(Token::SURFACE_SUNKEN),
            stroke: token_color(Token::DIVIDER),
            stroke_width: 1.0,
            opacity: 1.0,
        },
    );

    let min_db = -20.0_f32;
    let max_db = 30.0_f32;
    let count = bands.len().min(MAX_RENDERED_CORRUGATION_BANDS);

    if count > 0 {
        let slot_w = plot_w / (count as f32);
        let bar_w = (slot_w * 0.66).clamp(4.0, 22.0);
        let mut limit_points = Vec::with_capacity(count);
        let label_step = if count > 16 { 6 } else { 3 };

        for (idx, band) in bands.iter().take(count).enumerate() {
            let level = sanitize_finite(band.roughness_level_db_re_1um, min_db);
            let limit = sanitize_finite(band.en15610_limit_db_re_1um, 0.0);
            let norm = ((level - min_db) / (max_db - min_db)).clamp(0.04, 1.0);
            let limit_norm = ((limit - min_db) / (max_db - min_db)).clamp(0.02, 1.0);

            let bar_h = plot_h * norm;
            let bar_x = plot_x + (idx as f32) * slot_w + (slot_w - bar_w) * 0.5;
            let bar_y = plot_y + plot_h - bar_h;

            let fill_tok = if band.exceeds_limit || level > limit {
                Token::ERROR
            } else {
                Token::ACCENT
            };

            push_corrugation_cmd(
                commands,
                budget,
                Draw2dCommand::RoundedRect {
                    rect: Rect::new(bar_x, bar_y, bar_w, bar_h),
                    radii: [3.0, 3.0, 0.0, 0.0],
                    fill: token_color(fill_tok),
                    stroke: no_color(),
                    stroke_width: 0.0,
                    opacity: 0.9,
                },
            );

            let center_x = bar_x + bar_w * 0.5;
            let limit_y = plot_y + plot_h * (1.0 - limit_norm);
            limit_points.push(Vec2::new(center_x, limit_y));

            if idx % label_step == 0 {
                let wl = sanitize_finite(band.wavelength_mm, 0.0).max(0.0);
                push_label_cmd(
                    commands,
                    budget,
                    Rect::new(bar_x - 8.0, plot_y + plot_h + 6.0, 42.0, 14.0),
                    format!("{:.0}毫米", wl),
                    9.5,
                    Token::TEXT_SECONDARY,
                );
            }
        }

        if limit_points.len() >= 2 {
            push_corrugation_cmd(
                commands,
                budget,
                Draw2dCommand::Polyline {
                    points: limit_points,
                    color: token_color(Token::WARNING),
                    width: 2.0,
                    closed: false,
                    opacity: 0.95,
                },
            );
        }
    }

    count
}

fn render_empty_body(
    commands: &mut Vec<Draw2dCommand>,
    budget: &mut PassbyUiFrameBudget,
    rect: Rect,
    border_token: Token,
    border_width: f32,
) {
    push_card(
        commands,
        budget,
        rect,
        Token::SURFACE_RAISED,
        border_token,
        border_width,
        10.0,
    );
    push_label_cmd(
        commands,
        budget,
        Rect::new(
            rect.origin.x + 24.0,
            rect.origin.y + rect.height() * 0.44,
            (rect.width() - 48.0).max(120.0),
            24.0,
        ),
        "当前暂无列车通过监测数据，请等待轨旁传感采集触发",
        14.0,
        Token::TEXT_SECONDARY,
    );
}

fn render_footer(
    commands: &mut Vec<Draw2dCommand>,
    budget: &mut PassbyUiFrameBudget,
    rect: Rect,
    doppler_count: usize,
    impact_count: usize,
    band_count: usize,
    border_token: Token,
    border_width: f32,
) {
    push_card(
        commands,
        budget,
        rect,
        Token::SURFACE_RAISED,
        border_token,
        border_width,
        6.0,
    );
    let summary = format!(
        "已渲染多普勒采样点 {} · 车轮冲击条 {} · 波磨波长频段 {}",
        doppler_count, impact_count, band_count
    );
    push_label_cmd(
        commands,
        budget,
        Rect::new(
            rect.origin.x + 12.0,
            rect.origin.y + 7.0,
            (rect.width() - 24.0).max(120.0),
            16.0,
        ),
        summary,
        11.0,
        Token::TEXT_SECONDARY,
    );
}

pub fn render_rail_wheel_passby_view(
    state: &RailWheelPassbyViewState,
    viewport: PassbyUiViewport,
    theme: DawThemeId,
) -> (Vec<Draw2dCommand>, PassbyRenderStats) {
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

    let width = sanitize_finite(viewport.width, 1280.0).max(360.0);
    let height = sanitize_finite(viewport.height, 760.0).max(320.0);

    let mut commands = Vec::with_capacity(256);
    let mut budget = PassbyUiFrameBudget::default();

    push_bg_cmd(
        &mut commands,
        &mut budget,
        Draw2dCommand::Rect {
            rect: Rect::new(0.0, 0.0, width, height),
            fill: token_color(Token::SURFACE),
            stroke: no_color(),
            stroke_width: 0.0,
            opacity: 1.0,
        },
    );

    let content_x = OUTER_PAD;
    let content_w = (width - OUTER_PAD * 2.0).max(200.0);

    let header_rect = Rect::new(content_x, OUTER_PAD, content_w, HEADER_HEIGHT);
    render_header(
        &mut commands,
        &mut budget,
        header_rect,
        state,
        theme,
        border_token,
        border_width,
    );

    let kpi_y = header_rect.origin.y + header_rect.height() + SECTION_GAP;
    let kpi_rect = Rect::new(content_x, kpi_y, content_w, KPI_ROW_HEIGHT);
    render_kpi_row(
        &mut commands,
        &mut budget,
        kpi_rect,
        state,
        border_token,
        border_width,
    );

    let body_y = kpi_rect.origin.y + kpi_rect.height() + SECTION_GAP;
    let footer_y = (height - OUTER_PAD - FOOTER_HEIGHT).max(body_y + 120.0);
    let body_h = (footer_y - body_y - SECTION_GAP).max(120.0);

    let (doppler_rendered, impacts_rendered, bands_rendered) = if state.is_empty() {
        render_empty_body(
            &mut commands,
            &mut budget,
            Rect::new(content_x, body_y, content_w, body_h),
            border_token,
            border_width,
        );
        (0, 0, 0)
    } else {
        let top_h = (body_h * 0.44).max(110.0);
        let bottom_y = body_y + top_h + SECTION_GAP;
        let bottom_h = (body_h - top_h - SECTION_GAP).max(110.0);
        let half_w = ((content_w - SECTION_GAP) * 0.5).max(120.0);

        let doppler_rect = Rect::new(content_x, body_y, content_w, top_h);
        let impact_rect = Rect::new(content_x, bottom_y, half_w, bottom_h);
        let corr_rect = Rect::new(content_x + half_w + SECTION_GAP, bottom_y, half_w, bottom_h);

        let d_cnt = render_doppler_panel(
            &mut commands,
            &mut budget,
            doppler_rect,
            &state.doppler_track_ratios,
            border_token,
            border_width,
        );
        let i_cnt = render_impact_panel(
            &mut commands,
            &mut budget,
            impact_rect,
            &state.impact_bars,
            border_token,
            border_width,
        );
        let c_cnt = render_corrugation_panel(
            &mut commands,
            &mut budget,
            corr_rect,
            &state.corrugation_bands,
            border_token,
            border_width,
        );
        (d_cnt, i_cnt, c_cnt)
    };

    let footer_rect = Rect::new(content_x, footer_y, content_w, FOOTER_HEIGHT);
    render_footer(
        &mut commands,
        &mut budget,
        footer_rect,
        doppler_rendered,
        impacts_rendered,
        bands_rendered,
        border_token,
        border_width,
    );

    let total_commands = commands.len();
    let within_budget = budget.within_budget() && total_commands <= W4_MAX_DRAW2D_OPS;

    let stats = PassbyRenderStats {
        budget,
        total_commands,
        doppler_points_rendered: doppler_rendered,
        impact_bars_rendered: impacts_rendered,
        corrugation_bands_rendered: bands_rendered,
        within_budget,
    };

    (commands, stats)
}
