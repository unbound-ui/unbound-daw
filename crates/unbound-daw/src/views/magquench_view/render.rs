use std::f32::consts::TAU;

use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::magquench_view::copy::copy_text;
use crate::views::magquench_view::state::{
    MagquenchMonitorRenderStats, MagquenchMonitorTab, MagquenchMonitorViewState,
    MagquenchMonitorViewport,
};
use crate::views::studio_theme::{DawThemeId, StudioThemeTokens};

pub const MAGQUENCH_VIEW_MAX_DRAW_COMMANDS: usize = 1150;

const MAX_SECTORS: usize = 32;
const MAX_SPECTRUM_BARS: usize = 64;
const OUTER_PAD: f32 = 16.0;
const SECTION_GAP: f32 = 12.0;
const HEADER_HEIGHT: f32 = 72.0;
const KPI_ROW_HEIGHT: f32 = 88.0;
const FOOTER_HEIGHT: f32 = 32.0;
const MIN_WIDTH_PX: f32 = 640.0;
const MIN_HEIGHT_PX: f32 = 420.0;
const NOMINAL_CURRENT_REF_A: f32 = 18000.0;
const BOILING_THRESHOLD_NORM: f32 = 0.72;

fn token_color(token: Token) -> Draw2dColor {
    Draw2dColor::Token(token)
}

fn no_color() -> Draw2dColor {
    Draw2dColor::Token(Token::NONE)
}

fn sanitize_finite(value: f32, fallback: f32) -> f32 {
    if value.is_finite() { value } else { fallback }
}

fn theme_label(theme: DawThemeId) -> &'static str {
    match theme {
        DawThemeId::Dark => "深色",
        DawThemeId::Light => "浅色",
        DawThemeId::WarmAnalog => "暖模拟",
        DawThemeId::HighContrast => "高对比",
    }
}

fn level_token(level: f32) -> Token {
    let clamped = sanitize_finite(level, 0.0).clamp(0.0, 1.0);
    if clamped >= 0.82 {
        Token::ERROR
    } else if clamped >= 0.58 {
        Token::WARNING
    } else if clamped >= 0.30 {
        Token::ACCENT
    } else {
        Token::SUCCESS
    }
}

fn risk_badge_info(state: &MagquenchMonitorViewState) -> (&str, Token) {
    let felicity = sanitize_finite(state.felicity_ratio, 1.0);
    let boiling = sanitize_finite(state.boiling_floor_db, -90.0);
    let custom = state.risk_label_zh.trim();
    if state.boiling_onset_active || felicity < 0.75 || boiling >= -28.0 {
        let label = if custom.is_empty() {
            copy_text("risk_dump")
        } else {
            custom
        };
        (label, Token::ERROR)
    } else if felicity < 0.88 || boiling >= -42.0 || state.burst_count_block >= 12 {
        let label = if custom.is_empty() {
            copy_text("risk_warning")
        } else {
            custom
        };
        (label, Token::WARNING)
    } else if felicity < 0.96 || state.burst_count_block > 0 {
        let label = if custom.is_empty() {
            copy_text("risk_watch")
        } else {
            custom
        };
        (label, Token::ACCENT)
    } else {
        let label = if custom.is_empty() {
            copy_text("risk_nominal")
        } else {
            custom
        };
        (label, Token::SUCCESS)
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
    commands.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [radius; 4],
        fill: token_color(fill),
        stroke: token_color(border),
        stroke_width,
        opacity: 1.0,
    });
}

fn push_line(
    commands: &mut Vec<Draw2dCommand>,
    start: Vec2,
    end: Vec2,
    color: Token,
    width: f32,
    opacity: f32,
) {
    commands.push(Draw2dCommand::Line {
        start,
        end,
        color: token_color(color),
        width,
        opacity,
    });
}

fn render_header(
    commands: &mut Vec<Draw2dCommand>,
    rect: Rect,
    state: &MagquenchMonitorViewState,
    theme: DawThemeId,
    border_token: Token,
    border_width: f32,
) {
    push_card(
        commands,
        rect,
        Token::SURFACE_RAISED,
        border_token,
        border_width,
        10.0,
    );

    commands.push(Draw2dCommand::RoundedRect {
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
    });

    commands.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 26.0, rect.origin.y + 10.0, 420.0, 24.0),
        copy_text("panel_title"),
        16.0,
        token_color(Token::TEXT_PRIMARY),
    ));

    let magnet_name = if state.magnet_name_zh.trim().is_empty() {
        "未命名超导磁体"
    } else {
        state.magnet_name_zh.trim()
    };
    let subtitle = format!("装置：{}    主题：{}", magnet_name, theme_label(theme));
    commands.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 26.0, rect.origin.y + 38.0, 440.0, 20.0),
        subtitle,
        12.0,
        token_color(Token::TEXT_SECONDARY),
    ));

    let tab_w = 152.0;
    let tab_h = 30.0;
    let tab_gap = 8.0;
    let pill_w = 128.0;
    let pill_h = 28.0;
    let right_edge = rect.origin.x + rect.width() - 14.0;

    let (risk_text, risk_token) = risk_badge_info(state);
    let risk_rect = Rect::new(
        right_edge - pill_w,
        rect.origin.y + (rect.height() - pill_h) * 0.5,
        pill_w,
        pill_h,
    );
    commands.push(Draw2dCommand::RoundedRect {
        rect: risk_rect,
        radii: [14.0; 4],
        fill: token_color(risk_token),
        stroke: no_color(),
        stroke_width: 0.0,
        opacity: 1.0,
    });
    commands.push(Draw2dCommand::text(
        Rect::new(
            risk_rect.origin.x + 12.0,
            risk_rect.origin.y + 6.0,
            pill_w - 24.0,
            16.0,
        ),
        risk_text,
        12.0,
        token_color(Token::ON_PRIMARY),
    ));

    let boiling_token = if state.boiling_onset_active {
        Token::ERROR
    } else {
        Token::SUCCESS
    };
    let boiling_text = if state.boiling_onset_active {
        copy_text("badge_boiling")
    } else {
        copy_text("badge_quiet")
    };
    let boiling_rect = Rect::new(
        risk_rect.origin.x - pill_w - 8.0,
        risk_rect.origin.y,
        pill_w,
        pill_h,
    );
    commands.push(Draw2dCommand::RoundedRect {
        rect: boiling_rect,
        radii: [14.0; 4],
        fill: token_color(Token::SURFACE_SUNKEN),
        stroke: token_color(boiling_token),
        stroke_width: border_width.max(1.2),
        opacity: 1.0,
    });
    commands.push(Draw2dCommand::text(
        Rect::new(
            boiling_rect.origin.x + 12.0,
            boiling_rect.origin.y + 6.0,
            pill_w - 24.0,
            16.0,
        ),
        boiling_text,
        12.0,
        token_color(boiling_token),
    ));

    let tab2_rect = Rect::new(
        boiling_rect.origin.x - tab_w - 14.0,
        rect.origin.y + (rect.height() - tab_h) * 0.5,
        tab_w,
        tab_h,
    );
    let tab1_rect = Rect::new(
        tab2_rect.origin.x - tab_w - tab_gap,
        tab2_rect.origin.y,
        tab_w,
        tab_h,
    );

    let tab1_active = state.active_tab == MagquenchMonitorTab::SectorEventMap;
    let tab2_active = state.active_tab == MagquenchMonitorTab::AcousticEmissionSpectrum;

    for (tab_rect, label_key, is_active) in [
        (tab1_rect, "tab_sector_map", tab1_active),
        (tab2_rect, "tab_ae_spectrum", tab2_active),
    ] {
        let (fill, stroke, text_col) = if is_active {
            (Token::ACCENT, Token::ACCENT, Token::ON_PRIMARY)
        } else {
            (Token::SURFACE_SUNKEN, border_token, Token::TEXT_SECONDARY)
        };
        commands.push(Draw2dCommand::RoundedRect {
            rect: tab_rect,
            radii: [6.0; 4],
            fill: token_color(fill),
            stroke: token_color(stroke),
            stroke_width: border_width,
            opacity: 1.0,
        });
        commands.push(Draw2dCommand::text(
            Rect::new(
                tab_rect.origin.x + 10.0,
                tab_rect.origin.y + 7.0,
                tab_rect.width() - 20.0,
                16.0,
            ),
            copy_text(label_key),
            12.0,
            token_color(text_col),
        ));
    }
}

fn render_kpi_card(
    commands: &mut Vec<Draw2dCommand>,
    rect: Rect,
    title: &str,
    value_text: String,
    accent_token: Token,
    ratio: f32,
    border: (Token, f32),
) {
    let (border_token, border_width) = border;
    push_card(
        commands,
        rect,
        Token::SURFACE_RAISED,
        border_token,
        border_width,
        8.0,
    );

    commands.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 14.0,
            rect.origin.y + 10.0,
            (rect.width() - 28.0).max(40.0),
            18.0,
        ),
        title,
        12.0,
        token_color(Token::TEXT_SECONDARY),
    ));

    commands.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 14.0,
            rect.origin.y + 32.0,
            (rect.width() - 28.0).max(40.0),
            26.0,
        ),
        value_text,
        20.0,
        token_color(accent_token),
    ));

    let bar_x = rect.origin.x + 14.0;
    let bar_y = rect.origin.y + rect.height() - 16.0;
    let bar_w = (rect.width() - 28.0).max(24.0);
    commands.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(bar_x, bar_y, bar_w, 6.0),
        radii: [3.0; 4],
        fill: token_color(Token::SURFACE_SUNKEN),
        stroke: no_color(),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    let clamped_ratio = sanitize_finite(ratio, 0.0).clamp(0.0, 1.0);
    let fill_w = (bar_w * clamped_ratio).max(4.0);
    commands.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(bar_x, bar_y, fill_w, 6.0),
        radii: [3.0; 4],
        fill: token_color(accent_token),
        stroke: no_color(),
        stroke_width: 0.0,
        opacity: 1.0,
    });
}

fn render_kpi_row(
    commands: &mut Vec<Draw2dCommand>,
    rect: Rect,
    state: &MagquenchMonitorViewState,
    border_token: Token,
    border_width: f32,
) {
    let gap = 12.0;
    let card_w = ((rect.width() - gap * 3.0) / 4.0).max(120.0);

    let felicity = sanitize_finite(state.felicity_ratio, 1.0).clamp(0.0, 2.0);
    let felicity_token = if felicity < 0.75 {
        Token::ERROR
    } else if felicity < 0.88 {
        Token::WARNING
    } else if felicity < 0.96 {
        Token::ACCENT
    } else {
        Token::SUCCESS
    };
    render_kpi_card(
        commands,
        Rect::new(rect.origin.x, rect.origin.y, card_w, rect.height()),
        copy_text("metric_felicity"),
        format!("{:.3}", felicity),
        felicity_token,
        (felicity / 1.2).clamp(0.0, 1.0),
        (border_token, border_width),
    );

    let current_a = sanitize_finite(state.current_a, 0.0).max(0.0);
    let current_ratio = (current_a / NOMINAL_CURRENT_REF_A).clamp(0.0, 1.0);
    let current_token = if current_ratio >= 0.92 {
        Token::WARNING
    } else {
        Token::ACCENT
    };
    render_kpi_card(
        commands,
        Rect::new(
            rect.origin.x + card_w + gap,
            rect.origin.y,
            card_w,
            rect.height(),
        ),
        copy_text("metric_current"),
        format!("{:.1} 安", current_a),
        current_token,
        current_ratio,
        (border_token, border_width),
    );

    let boiling_db = sanitize_finite(state.boiling_floor_db, -90.0).clamp(-120.0, 0.0);
    let boiling_ratio = ((boiling_db + 90.0) / 80.0).clamp(0.0, 1.0);
    let boiling_token = if state.boiling_onset_active || boiling_db >= -28.0 {
        Token::ERROR
    } else if boiling_db >= -42.0 {
        Token::WARNING
    } else {
        Token::SUCCESS
    };
    render_kpi_card(
        commands,
        Rect::new(
            rect.origin.x + (card_w + gap) * 2.0,
            rect.origin.y,
            card_w,
            rect.height(),
        ),
        copy_text("metric_boiling_floor"),
        format!("{:.1} 分贝", boiling_db),
        boiling_token,
        boiling_ratio,
        (border_token, border_width),
    );

    let bursts = state.burst_count_block;
    let burst_ratio = (bursts as f32 / 32.0).clamp(0.0, 1.0);
    let burst_token = if bursts >= 20 {
        Token::ERROR
    } else if bursts >= 8 {
        Token::WARNING
    } else if bursts > 0 {
        Token::ACCENT
    } else {
        Token::SUCCESS
    };
    render_kpi_card(
        commands,
        Rect::new(
            rect.origin.x + (card_w + gap) * 3.0,
            rect.origin.y,
            card_w,
            rect.height(),
        ),
        copy_text("metric_burst_count"),
        format!("{} 次", bursts),
        burst_token,
        burst_ratio,
        (border_token, border_width),
    );
}

fn render_sector_hotspot_panel(
    commands: &mut Vec<Draw2dCommand>,
    rect: Rect,
    state: &MagquenchMonitorViewState,
    border_token: Token,
    border_width: f32,
) -> usize {
    let highlight_border = if state.active_tab == MagquenchMonitorTab::SectorEventMap {
        Token::ACCENT
    } else {
        border_token
    };
    push_card(
        commands,
        rect,
        Token::SURFACE_RAISED,
        highlight_border,
        border_width,
        10.0,
    );

    commands.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 16.0, rect.origin.y + 12.0, 260.0, 22.0),
        copy_text("tab_sector_map"),
        14.0,
        token_color(Token::TEXT_PRIMARY),
    ));

    let sector_count = state.sector_heat_norm.len().min(MAX_SECTORS);
    commands.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + rect.width() - 160.0,
            rect.origin.y + 14.0,
            144.0,
            18.0,
        ),
        format!("活跃扇区：{} 路", sector_count),
        11.0,
        token_color(Token::TEXT_SECONDARY),
    ));

    let plot_x = rect.origin.x + 16.0;
    let plot_y = rect.origin.y + 42.0;
    let plot_w = (rect.width() - 32.0).max(160.0);
    let plot_h = (rect.height() - 110.0).max(140.0);

    commands.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(plot_x, plot_y, plot_w, plot_h),
        radii: [8.0; 4],
        fill: token_color(Token::SURFACE_SUNKEN),
        stroke: token_color(Token::DIVIDER),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let cx = plot_x + plot_w * 0.5;
    let cy = plot_y + plot_h * 0.5;
    let outer_r = (plot_w.min(plot_h) * 0.40).max(40.0);
    let inner_r = outer_r * 0.56;
    let mid_r = (outer_r + inner_r) * 0.5;

    for ring_r in [outer_r, mid_r, inner_r] {
        commands.push(Draw2dCommand::Circle {
            center: Vec2::new(cx, cy),
            radius: ring_r,
            fill: no_color(),
            stroke: token_color(Token::DIVIDER),
            stroke_width: 1.0,
            opacity: 0.9,
        });
    }

    push_line(
        commands,
        Vec2::new(cx - outer_r - 10.0, cy),
        Vec2::new(cx + outer_r + 10.0, cy),
        Token::DIVIDER,
        1.0,
        0.55,
    );
    push_line(
        commands,
        Vec2::new(cx, cy - outer_r - 10.0),
        Vec2::new(cx, cy + outer_r + 10.0),
        Token::DIVIDER,
        1.0,
        0.55,
    );

    if sector_count == 0 {
        commands.push(Draw2dCommand::text(
            Rect::new(cx - 120.0, cy - 10.0, 240.0, 20.0),
            copy_text("empty_telemetry"),
            13.0,
            token_color(Token::TEXT_SECONDARY),
        ));
    } else {
        for (idx, &raw_heat) in state.sector_heat_norm.iter().take(sector_count).enumerate() {
            let heat = sanitize_finite(raw_heat, 0.0).clamp(0.0, 1.0);
            let angle = (idx as f32 / sector_count as f32) * TAU - std::f32::consts::FRAC_PI_2;
            let cos_a = angle.cos();
            let sin_a = angle.sin();
            let start = Vec2::new(cx + cos_a * inner_r, cy + sin_a * inner_r);
            let radial_len = inner_r + (outer_r - inner_r) * (0.25 + 0.75 * heat);
            let end = Vec2::new(cx + cos_a * radial_len, cy + sin_a * radial_len);
            let col = level_token(heat);

            push_line(commands, start, end, col, 3.0, 0.9);
            commands.push(Draw2dCommand::Circle {
                center: end,
                radius: 4.0 + heat * 4.5,
                fill: token_color(col),
                stroke: token_color(Token::SURFACE_SUNKEN),
                stroke_width: 1.0,
                opacity: 1.0,
            });
        }
    }

    let strip_y = plot_y + plot_h + 12.0;
    let strip_h = 42.0;
    commands.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(plot_x, strip_y, plot_w, strip_h),
        radii: [6.0; 4],
        fill: token_color(Token::SURFACE_SUNKEN),
        stroke: token_color(Token::DIVIDER),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    if sector_count > 0 {
        let cell_gap = 2.0;
        let inner_strip_w = (plot_w - 16.0).max(32.0);
        let cell_w = ((inner_strip_w - cell_gap * (sector_count.saturating_sub(1) as f32))
            / sector_count as f32)
            .max(3.0);
        for (idx, &raw_heat) in state.sector_heat_norm.iter().take(sector_count).enumerate() {
            let heat = sanitize_finite(raw_heat, 0.0).clamp(0.0, 1.0);
            let bar_h = (heat * 26.0).max(3.0);
            let x = plot_x + 8.0 + idx as f32 * (cell_w + cell_gap);
            let y = strip_y + strip_h - 8.0 - bar_h;
            commands.push(Draw2dCommand::RoundedRect {
                rect: Rect::new(x, y, cell_w, bar_h),
                radii: [2.0; 4],
                fill: token_color(level_token(heat)),
                stroke: no_color(),
                stroke_width: 0.0,
                opacity: 1.0,
            });
        }
    }

    sector_count
}

fn render_spectrum_panel(
    commands: &mut Vec<Draw2dCommand>,
    rect: Rect,
    state: &MagquenchMonitorViewState,
    border_token: Token,
    border_width: f32,
) -> usize {
    let highlight_border = if state.active_tab == MagquenchMonitorTab::AcousticEmissionSpectrum {
        Token::ACCENT
    } else {
        border_token
    };
    push_card(
        commands,
        rect,
        Token::SURFACE_RAISED,
        highlight_border,
        border_width,
        10.0,
    );

    commands.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 16.0, rect.origin.y + 12.0, 260.0, 22.0),
        copy_text("tab_ae_spectrum"),
        14.0,
        token_color(Token::TEXT_PRIMARY),
    ));

    let bar_count = state.spectrum_bins_norm.len().min(MAX_SPECTRUM_BARS);
    commands.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + rect.width() - 180.0,
            rect.origin.y + 14.0,
            164.0,
            18.0,
        ),
        format!("谱段切片：{} 段", bar_count),
        11.0,
        token_color(Token::TEXT_SECONDARY),
    ));

    let plot_x = rect.origin.x + 16.0;
    let plot_y = rect.origin.y + 42.0;
    let plot_w = (rect.width() - 32.0).max(160.0);
    let plot_h = (rect.height() - 88.0).max(140.0);

    commands.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(plot_x, plot_y, plot_w, plot_h),
        radii: [8.0; 4],
        fill: token_color(Token::SURFACE_SUNKEN),
        stroke: token_color(Token::DIVIDER),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    for step in 1..4 {
        let gy = plot_y + plot_h * (step as f32 / 4.0);
        push_line(
            commands,
            Vec2::new(plot_x + 8.0, gy),
            Vec2::new(plot_x + plot_w - 8.0, gy),
            Token::DIVIDER,
            1.0,
            0.55,
        );
    }

    let thresh_y = plot_y + plot_h * (1.0 - BOILING_THRESHOLD_NORM);
    push_line(
        commands,
        Vec2::new(plot_x + 8.0, thresh_y),
        Vec2::new(plot_x + plot_w - 8.0, thresh_y),
        Token::WARNING,
        1.5,
        0.9,
    );

    if bar_count == 0 {
        commands.push(Draw2dCommand::text(
            Rect::new(
                plot_x + (plot_w - 240.0).max(0.0) * 0.5,
                plot_y + plot_h * 0.5 - 10.0,
                240.0,
                20.0,
            ),
            copy_text("empty_telemetry"),
            13.0,
            token_color(Token::TEXT_SECONDARY),
        ));
    } else {
        let gap = 2.0;
        let usable_w = (plot_w - 20.0).max(40.0);
        let bar_w =
            ((usable_w - gap * (bar_count.saturating_sub(1) as f32)) / bar_count as f32).max(2.0);
        let max_bar_h = (plot_h - 20.0).max(24.0);

        for (idx, &raw_level) in state.spectrum_bins_norm.iter().take(bar_count).enumerate() {
            let level = sanitize_finite(raw_level, 0.0).clamp(0.0, 1.0);
            let h = (level * max_bar_h).max(3.0);
            let x = plot_x + 10.0 + idx as f32 * (bar_w + gap);
            let y = plot_y + plot_h - 10.0 - h;
            commands.push(Draw2dCommand::RoundedRect {
                rect: Rect::new(x, y, bar_w, h),
                radii: [2.0; 4],
                fill: token_color(level_token(level)),
                stroke: no_color(),
                stroke_width: 0.0,
                opacity: 1.0,
            });
        }
    }

    let axis_y = plot_y + plot_h + 10.0;
    commands.push(Draw2dCommand::text(
        Rect::new(plot_x, axis_y, plot_w, 18.0),
        "低频液氦沸腾监测区（0.5–8 千赫）          高频粘滑与环氧微裂声发射区（20–300 千赫）",
        11.0,
        token_color(Token::TEXT_SECONDARY),
    ));

    bar_count
}

fn render_footer(
    commands: &mut Vec<Draw2dCommand>,
    rect: Rect,
    sectors_rendered: usize,
    spectrum_bars_rendered: usize,
    border_token: Token,
    border_width: f32,
) {
    push_card(
        commands,
        rect,
        Token::SURFACE_RAISED,
        border_token,
        border_width,
        8.0,
    );

    let planned_total = commands.len() + 1;
    let footer_text = format!(
        "扇区渲染：{} 路    谱段柱体：{} 段    图元预算：{} / {}",
        sectors_rendered, spectrum_bars_rendered, planned_total, MAGQUENCH_VIEW_MAX_DRAW_COMMANDS
    );
    commands.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 14.0,
            rect.origin.y + 8.0,
            (rect.width() - 28.0).max(160.0),
            16.0,
        ),
        footer_text,
        11.0,
        token_color(Token::TEXT_SECONDARY),
    ));
}

pub fn render_magquench_monitor_view(
    state: &MagquenchMonitorViewState,
    viewport: MagquenchMonitorViewport,
    theme: DawThemeId,
) -> (Vec<Draw2dCommand>, MagquenchMonitorRenderStats) {
    let tokens = StudioThemeTokens::for_theme(theme);
    let border_token = if tokens.id.is_high_contrast() {
        Token::OUTLINE_STRONG
    } else {
        Token::CARD_BORDER
    };
    let border_width = if tokens.id.is_high_contrast() {
        2.0
    } else {
        1.0
    };

    let safe_w = sanitize_finite(viewport.width, 1280.0).max(MIN_WIDTH_PX);
    let safe_h = sanitize_finite(viewport.height, 760.0).max(MIN_HEIGHT_PX);
    let inner_w = (safe_w - OUTER_PAD * 2.0).max(120.0);

    let mut commands = Vec::with_capacity(256);
    commands.push(Draw2dCommand::Rect {
        rect: Rect::new(0.0, 0.0, safe_w, safe_h),
        fill: token_color(Token::SURFACE),
        stroke: no_color(),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    let header_rect = Rect::new(OUTER_PAD, OUTER_PAD, inner_w, HEADER_HEIGHT);
    render_header(
        &mut commands,
        header_rect,
        state,
        theme,
        border_token,
        border_width,
    );

    let kpi_y = OUTER_PAD + HEADER_HEIGHT + SECTION_GAP;
    let kpi_rect = Rect::new(OUTER_PAD, kpi_y, inner_w, KPI_ROW_HEIGHT);
    render_kpi_row(&mut commands, kpi_rect, state, border_token, border_width);

    let main_y = kpi_y + KPI_ROW_HEIGHT + SECTION_GAP;
    let footer_y = safe_h - OUTER_PAD - FOOTER_HEIGHT;
    let main_h = (footer_y - SECTION_GAP - main_y).max(220.0);

    let left_w = ((inner_w - SECTION_GAP) * 0.44).max(220.0);
    let right_w = (inner_w - SECTION_GAP - left_w).max(220.0);

    let sectors_rendered = render_sector_hotspot_panel(
        &mut commands,
        Rect::new(OUTER_PAD, main_y, left_w, main_h),
        state,
        border_token,
        border_width,
    );
    let spectrum_bars_rendered = render_spectrum_panel(
        &mut commands,
        Rect::new(OUTER_PAD + left_w + SECTION_GAP, main_y, right_w, main_h),
        state,
        border_token,
        border_width,
    );

    render_footer(
        &mut commands,
        Rect::new(OUTER_PAD, footer_y, inner_w, FOOTER_HEIGHT),
        sectors_rendered,
        spectrum_bars_rendered,
        border_token,
        border_width,
    );

    if commands.len() > MAGQUENCH_VIEW_MAX_DRAW_COMMANDS {
        commands.truncate(MAGQUENCH_VIEW_MAX_DRAW_COMMANDS);
    }

    let total_commands = commands.len();
    let stats = MagquenchMonitorRenderStats {
        total_commands,
        sectors_rendered,
        spectrum_bars_rendered,
        within_budget: total_commands <= MAGQUENCH_VIEW_MAX_DRAW_COMMANDS,
    };

    (commands, stats)
}
