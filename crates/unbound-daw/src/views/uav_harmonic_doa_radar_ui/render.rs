use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::studio_theme::{DawThemeId, StudioThemeTokens};
use crate::views::uav_harmonic_doa_radar_ui::copy::copy_text;
use crate::views::uav_harmonic_doa_radar_ui::state::{
    UavHarmonicDoaRadarViewState, UavRadarRenderStats, UavRadarTab, UavRadarTargetVm,
    UavRadarViewport,
};

pub const UAV_RADAR_MAX_DRAW_COMMANDS: usize = 1150;

const MAX_RENDERED_TARGETS: usize = 16;
const MAX_RENDERED_BINS: usize = 48;
const OUTER_PAD: f32 = 16.0;
const SECTION_GAP: f32 = 12.0;
const HEADER_HEIGHT: f32 = 66.0;
const TAB_HEIGHT: f32 = 34.0;
const KPI_ROW_HEIGHT: f32 = 82.0;
const FOOTER_HEIGHT: f32 = 30.0;
const HARMONIC_MAX_MARKERS: u8 = 8;
const RING_COUNT: usize = 4;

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
    state: &UavHarmonicDoaRadarViewState,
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
        8.0,
    );

    let bar_rect = Rect::new(
        rect.origin.x + 12.0,
        rect.origin.y + 14.0,
        4.0,
        rect.height() - 28.0,
    );
    commands.push(Draw2dCommand::RoundedRect {
        rect: bar_rect,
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

    let zone_label = if state.zone_name_zh.trim().is_empty() {
        "未命名防区"
    } else {
        state.zone_name_zh.as_str()
    };
    let subtitle = format!(
        "防区：{zone_label}  ·  在轨目标 {} 处  ·  频点 {} 阶",
        state.targets.len().min(MAX_RENDERED_TARGETS),
        state.spectrum_bins_norm.len().min(MAX_RENDERED_BINS)
    );
    commands.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 26.0, rect.origin.y + 38.0, 480.0, 18.0),
        subtitle,
        11.5,
        token_color(Token::TEXT_SECONDARY),
    ));

    let theme_w = 72.0;
    let badge_w = 186.0;
    let badge_h = 30.0;
    let badge_y = rect.origin.y + (rect.height() - badge_h) * 0.5;
    let badge_x = rect.origin.x + rect.width() - badge_w - 14.0;
    let theme_x = badge_x - theme_w - 10.0;

    let theme_rect = Rect::new(theme_x, badge_y, theme_w, badge_h);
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

    let (badge_fill, badge_stroke, badge_key) = if state.alert_active {
        (Token::ERROR_SOFT, Token::ERROR, "badge_alert")
    } else {
        (Token::SUCCESS_SOFT, Token::SUCCESS, "badge_clear")
    };
    let badge_rect = Rect::new(badge_x, badge_y, badge_w, badge_h);
    push_card(
        commands,
        badge_rect,
        badge_fill,
        badge_stroke,
        border_width.max(1.2),
        15.0,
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
            badge_w - 30.0,
            16.0,
        ),
        copy_text(badge_key),
        11.5,
        token_color(badge_stroke),
    ));
}

fn render_tabs(
    commands: &mut Vec<Draw2dCommand>,
    rect: Rect,
    active_tab: UavRadarTab,
    border_token: Token,
    border_width: f32,
) {
    let tab_w = 176.0;
    let gap = 8.0;
    let tabs = [
        (UavRadarTab::PolarDoaRadar, "tab_doa_radar"),
        (UavRadarTab::HarmonicCombSpectrum, "tab_bpf_comb"),
    ];
    for (idx, (tab, key)) in tabs.into_iter().enumerate() {
        let is_active = tab == active_tab;
        let x = rect.origin.x + idx as f32 * (tab_w + gap);
        let tab_rect = Rect::new(x, rect.origin.y, tab_w, rect.height());
        let (fill, stroke, text_tok) = if is_active {
            (Token::ACCENT_SOFT, Token::ACCENT, Token::TEXT_PRIMARY)
        } else {
            (Token::SURFACE, border_token, Token::TEXT_SECONDARY)
        };
        push_card(commands, tab_rect, fill, stroke, border_width, 6.0);
        if is_active {
            commands.push(Draw2dCommand::Rect {
                rect: Rect::new(
                    tab_rect.origin.x + 12.0,
                    tab_rect.origin.y + tab_rect.height() - 3.0,
                    tab_rect.width() - 24.0,
                    2.5,
                ),
                fill: token_color(Token::ACCENT),
                stroke: no_color(),
                stroke_width: 0.0,
                opacity: 1.0,
            });
        }
        commands.push(Draw2dCommand::text(
            Rect::new(
                tab_rect.origin.x + 14.0,
                tab_rect.origin.y + 8.0,
                tab_rect.width() - 24.0,
                16.0,
            ),
            copy_text(key),
            12.0,
            token_color(text_tok),
        ));
    }
}

fn render_kpi_row(
    commands: &mut Vec<Draw2dCommand>,
    rect: Rect,
    state: &UavHarmonicDoaRadarViewState,
    border_token: Token,
    border_width: f32,
) {
    let bpf = sanitize_finite(state.detected_bpf_hz, 0.0).max(0.0);
    let snr = sanitize_finite(state.comb_snr_db, 0.0);
    let azimuth = sanitize_finite(state.azimuth_deg, 0.0).clamp(-180.0, 180.0);
    let range_m = sanitize_finite(state.estimated_range_m, 0.0).max(0.0);

    let cards = [
        ("metric_bpf", format!("{bpf:.1} 赫兹"), Token::ACCENT),
        (
            "metric_comb_snr",
            format!("{snr:.1} 分贝"),
            if state.alert_active {
                Token::ERROR
            } else {
                Token::SUCCESS
            },
        ),
        (
            "metric_azimuth",
            format!("{azimuth:+.1} 度"),
            Token::WARNING,
        ),
        ("metric_range", format!("{range_m:.0} 米"), Token::ACCENT),
        (
            "metric_harmonics",
            format!("{} 阶", state.matched_harmonics),
            Token::SUCCESS,
        ),
    ];

    let count = cards.len();
    let gap = 10.0;
    let total_gap = gap * (count.saturating_sub(1) as f32);
    let card_w = ((rect.width() - total_gap) / count as f32).max(120.0);

    for (idx, (key, value, accent_tok)) in cards.into_iter().enumerate() {
        let x = rect.origin.x + idx as f32 * (card_w + gap);
        let card_rect = Rect::new(x, rect.origin.y, card_w, rect.height());
        push_card(
            commands,
            card_rect,
            Token::SURFACE,
            border_token,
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
            Rect::new(x + 12.0, rect.origin.y + 20.0, card_w - 24.0, 16.0),
            copy_text(key),
            11.0,
            token_color(Token::TEXT_SECONDARY),
        ));
        commands.push(Draw2dCommand::text(
            Rect::new(x + 12.0, rect.origin.y + 42.0, card_w - 24.0, 26.0),
            value,
            19.0,
            token_color(Token::TEXT_PRIMARY),
        ));
    }
}

fn azimuth_to_unit_dir(azimuth_deg: f32) -> (f32, f32) {
    let rad = (azimuth_deg - 90.0).to_radians();
    (rad.cos(), rad.sin())
}

fn render_polar_radar_panel(
    commands: &mut Vec<Draw2dCommand>,
    rect: Rect,
    state: &UavHarmonicDoaRadarViewState,
    targets: &[UavRadarTargetVm],
    emphasized: bool,
    border_token: Token,
    border_width: f32,
) {
    let card_border = if emphasized {
        Token::ACCENT
    } else {
        border_token
    };
    push_card(
        commands,
        rect,
        Token::SURFACE,
        card_border,
        if emphasized {
            border_width.max(1.4)
        } else {
            border_width
        },
        8.0,
    );

    commands.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 16.0, rect.origin.y + 12.0, 260.0, 20.0),
        copy_text("tab_doa_radar"),
        13.5,
        token_color(Token::TEXT_PRIMARY),
    ));

    let inner_top = rect.origin.y + 40.0;
    let inner_h = (rect.height() - 56.0).max(160.0);
    let inner_w = (rect.width() - 32.0).max(160.0);
    let radius = (inner_w.min(inner_h) * 0.44).max(60.0);
    let cx = rect.origin.x + rect.width() * 0.5;
    let cy = inner_top + inner_h * 0.5;
    let center = Vec2::new(cx, cy);

    commands.push(Draw2dCommand::Circle {
        center,
        radius,
        fill: token_color(Token::SURFACE_SUNKEN),
        stroke: token_color(Token::OUTLINE_STRONG),
        stroke_width: 1.4,
        opacity: 1.0,
    });

    for ring_idx in 1..RING_COUNT {
        let r = radius * (ring_idx as f32 / RING_COUNT as f32);
        commands.push(Draw2dCommand::Circle {
            center,
            radius: r,
            fill: no_color(),
            stroke: token_color(Token::DIVIDER),
            stroke_width: 1.0,
            opacity: 0.75,
        });
    }

    for spoke in 0..4 {
        let angle_deg = spoke as f32 * 45.0;
        let (dx, dy) = azimuth_to_unit_dir(angle_deg);
        commands.push(Draw2dCommand::Line {
            start: Vec2::new(cx - dx * radius, cy - dy * radius),
            end: Vec2::new(cx + dx * radius, cy + dy * radius),
            color: token_color(Token::DIVIDER),
            width: if spoke == 0 || spoke == 2 { 1.2 } else { 0.9 },
            opacity: 0.7,
        });
    }

    commands.push(Draw2dCommand::text(
        Rect::new(cx - 28.0, cy - radius - 22.0, 64.0, 16.0),
        copy_text("label_north"),
        11.0,
        token_color(Token::ACCENT),
    ));

    let ring_labels = [
        (cx + 6.0, cy - radius * 0.25 - 12.0, "一圈"),
        (cx + 6.0, cy - radius * 0.50 - 12.0, "二圈"),
        (cx + 6.0, cy - radius * 0.75 - 12.0, "三圈"),
    ];
    for (lx, ly, txt) in ring_labels {
        commands.push(Draw2dCommand::text(
            Rect::new(lx, ly, 42.0, 14.0),
            txt,
            9.5,
            token_color(Token::TEXT_SECONDARY),
        ));
    }

    let bearing = sanitize_finite(state.azimuth_deg, 0.0);
    let sector_half = 14.0_f32;
    let (left_dx, left_dy) = azimuth_to_unit_dir(bearing - sector_half);
    let (right_dx, right_dy) = azimuth_to_unit_dir(bearing + sector_half);
    let (mid_dx, mid_dy) = azimuth_to_unit_dir(bearing);

    let sector_color = if state.alert_active {
        Token::ERROR
    } else {
        Token::ACCENT
    };

    commands.push(Draw2dCommand::Polyline {
        points: vec![
            center,
            Vec2::new(cx + left_dx * radius, cy + left_dy * radius),
            Vec2::new(cx + mid_dx * radius, cy + mid_dy * radius),
            Vec2::new(cx + right_dx * radius, cy + right_dy * radius),
            center,
        ],
        color: token_color(sector_color),
        width: 1.5,
        closed: true,
        opacity: 0.55,
    });

    commands.push(Draw2dCommand::Line {
        start: center,
        end: Vec2::new(cx + mid_dx * radius, cy + mid_dy * radius),
        color: token_color(sector_color),
        width: 2.0,
        opacity: 0.9,
    });

    commands.push(Draw2dCommand::Circle {
        center,
        radius: 4.5,
        fill: token_color(Token::ACCENT),
        stroke: token_color(Token::ON_PRIMARY),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let is_empty = targets.is_empty() && state.spectrum_bins_norm.is_empty();
    if is_empty {
        let empty_rect = Rect::new(cx - 135.0, cy - 22.0, 270.0, 44.0);
        push_card(
            commands,
            empty_rect,
            Token::SURFACE_RAISED,
            border_token,
            border_width,
            8.0,
        );
        commands.push(Draw2dCommand::text(
            Rect::new(
                empty_rect.origin.x + 18.0,
                empty_rect.origin.y + 13.0,
                empty_rect.width() - 28.0,
                18.0,
            ),
            copy_text("empty_radar"),
            12.0,
            token_color(Token::TEXT_SECONDARY),
        ));
        return;
    }

    for target in targets {
        let az = sanitize_finite(target.azimuth_deg, 0.0);
        let nr = sanitize_finite(target.normalized_range, 0.5).clamp(0.08, 0.95);
        let (dx, dy) = azimuth_to_unit_dir(az);
        let tx = cx + dx * radius * nr;
        let ty = cy + dy * radius * nr;
        let t_pos = Vec2::new(tx, ty);
        let dot_color = if target.critical {
            Token::ERROR
        } else {
            Token::WARNING
        };

        commands.push(Draw2dCommand::Circle {
            center: t_pos,
            radius: if target.critical { 9.5 } else { 7.0 },
            fill: token_color(if target.critical {
                Token::ERROR_SOFT
            } else {
                Token::WARNING_SOFT
            }),
            stroke: token_color(dot_color),
            stroke_width: 1.4,
            opacity: 0.92,
        });
        commands.push(Draw2dCommand::Circle {
            center: t_pos,
            radius: 3.2,
            fill: token_color(dot_color),
            stroke: no_color(),
            stroke_width: 0.0,
            opacity: 1.0,
        });
        let label = format!("#{}", target.target_id);
        commands.push(Draw2dCommand::text(
            Rect::new(tx + 9.0, ty - 7.0, 48.0, 14.0),
            label,
            10.0,
            token_color(Token::TEXT_PRIMARY),
        ));
    }
}

fn render_comb_spectrum_panel(
    commands: &mut Vec<Draw2dCommand>,
    rect: Rect,
    state: &UavHarmonicDoaRadarViewState,
    bins: &[f32],
    emphasized: bool,
    border_token: Token,
    border_width: f32,
) {
    let card_border = if emphasized {
        Token::ACCENT
    } else {
        border_token
    };
    push_card(
        commands,
        rect,
        Token::SURFACE,
        card_border,
        if emphasized {
            border_width.max(1.4)
        } else {
            border_width
        },
        8.0,
    );

    commands.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 16.0, rect.origin.y + 12.0, 260.0, 20.0),
        copy_text("tab_bpf_comb"),
        13.5,
        token_color(Token::TEXT_PRIMARY),
    ));

    let plot_x = rect.origin.x + 44.0;
    let plot_y = rect.origin.y + 46.0;
    let plot_w = (rect.width() - 62.0).max(160.0);
    let plot_h = (rect.height() - 90.0).max(120.0);

    commands.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(plot_x, plot_y, plot_w, plot_h),
        radii: [6.0; 4],
        fill: token_color(Token::SURFACE_SUNKEN),
        stroke: token_color(Token::DIVIDER),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    for step in 1..4 {
        let ratio = step as f32 / 4.0;
        let gy = plot_y + plot_h * (1.0 - ratio);
        commands.push(Draw2dCommand::Line {
            start: Vec2::new(plot_x, gy),
            end: Vec2::new(plot_x + plot_w, gy),
            color: token_color(Token::DIVIDER),
            width: 1.0,
            opacity: 0.55,
        });
        commands.push(Draw2dCommand::text(
            Rect::new(rect.origin.x + 10.0, gy - 7.0, 30.0, 14.0),
            format!("{:.0}", ratio * 100.0),
            9.5,
            token_color(Token::TEXT_SECONDARY),
        ));
    }

    let threshold_y = plot_y + plot_h * 0.42;
    commands.push(Draw2dCommand::Line {
        start: Vec2::new(plot_x, threshold_y),
        end: Vec2::new(plot_x + plot_w, threshold_y),
        color: token_color(Token::WARNING),
        width: 1.3,
        opacity: 0.85,
    });

    if bins.is_empty() {
        commands.push(Draw2dCommand::text(
            Rect::new(
                plot_x + 24.0,
                plot_y + plot_h * 0.5 - 9.0,
                plot_w - 48.0,
                18.0,
            ),
            copy_text("empty_radar"),
            12.0,
            token_color(Token::TEXT_SECONDARY),
        ));
        return;
    }

    let count = bins.len();
    let slot_w = plot_w / count as f32;
    let bar_w = (slot_w * 0.68).max(2.0);
    let harmonic_count = state.matched_harmonics.min(HARMONIC_MAX_MARKERS);

    for (idx, &raw_val) in bins.iter().enumerate() {
        let val = sanitize_finite(raw_val, 0.0).clamp(0.02, 1.0);
        let bar_h = val * (plot_h - 10.0);
        let bx = plot_x + idx as f32 * slot_w + (slot_w - bar_w) * 0.5;
        let by = plot_y + plot_h - bar_h;
        let is_peak = val >= 0.58;
        let fill_tok = if is_peak && state.alert_active {
            Token::ERROR
        } else if is_peak {
            Token::ACCENT
        } else {
            Token::SECONDARY_SOFT
        };
        let stroke_tok = if is_peak {
            Token::ON_PRIMARY
        } else {
            Token::DIVIDER
        };

        commands.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(bx, by, bar_w, bar_h),
            radii: [2.0; 4],
            fill: token_color(fill_tok),
            stroke: token_color(stroke_tok),
            stroke_width: 0.5,
            opacity: if is_peak { 1.0 } else { 0.78 },
        });
    }

    for h_idx in 1..=harmonic_count {
        let frac = h_idx as f32 / (f32::from(harmonic_count) + 1.0);
        let hx = plot_x + plot_w * frac;
        commands.push(Draw2dCommand::Line {
            start: Vec2::new(hx, plot_y + plot_h + 4.0),
            end: Vec2::new(hx, plot_y + plot_h + 12.0),
            color: token_color(Token::ACCENT),
            width: 1.6,
            opacity: 0.9,
        });
        commands.push(Draw2dCommand::text(
            Rect::new(hx - 10.0, plot_y + plot_h + 14.0, 24.0, 14.0),
            format!("{h_idx}"),
            9.5,
            token_color(Token::TEXT_SECONDARY),
        ));
    }
}

fn render_footer(
    commands: &mut Vec<Draw2dCommand>,
    rect: Rect,
    targets_rendered: usize,
    bins_rendered: usize,
    current_cmds: usize,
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
    let left_text = format!("雷达目标 {targets_rendered} 处  ·  梳状频点 {bins_rendered} 阶");
    commands.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 12.0, rect.origin.y + 7.0, 320.0, 16.0),
        left_text,
        11.0,
        token_color(Token::TEXT_SECONDARY),
    ));
    let right_text = format!("图元计数 {current_cmds} / {UAV_RADAR_MAX_DRAW_COMMANDS}");
    commands.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + rect.width() - 210.0,
            rect.origin.y + 7.0,
            198.0,
            16.0,
        ),
        right_text,
        11.0,
        token_color(Token::TEXT_SECONDARY),
    ));
}

pub fn render_uav_harmonic_doa_radar_view(
    state: &UavHarmonicDoaRadarViewState,
    viewport: UavRadarViewport,
    theme: DawThemeId,
) -> (Vec<Draw2dCommand>, UavRadarRenderStats) {
    let tokens = StudioThemeTokens::for_theme(theme);
    let border_token = if tokens.id.is_high_contrast() {
        Token::OUTLINE_STRONG
    } else {
        Token::CARD_BORDER
    };
    let border_width = if tokens.id.is_high_contrast() {
        1.6
    } else {
        1.0
    };

    let width = sanitize_finite(viewport.width, 1280.0).max(760.0);
    let height = sanitize_finite(viewport.height, 760.0).max(560.0);

    let mut commands = Vec::with_capacity(320);

    commands.push(Draw2dCommand::Rect {
        rect: Rect::new(0.0, 0.0, width, height),
        fill: token_color(Token::SURFACE_SUNKEN),
        stroke: no_color(),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    let content_w = (width - OUTER_PAD * 2.0).max(720.0);
    let header_rect = Rect::new(OUTER_PAD, OUTER_PAD, content_w, HEADER_HEIGHT);
    render_header(
        &mut commands,
        header_rect,
        state,
        tokens.id,
        border_token,
        border_width,
    );

    let tabs_y = header_rect.origin.y + header_rect.height() + SECTION_GAP;
    let tabs_rect = Rect::new(OUTER_PAD, tabs_y, content_w, TAB_HEIGHT);
    render_tabs(
        &mut commands,
        tabs_rect,
        state.active_tab,
        border_token,
        border_width,
    );

    let kpi_y = tabs_rect.origin.y + tabs_rect.height() + SECTION_GAP;
    let kpi_rect = Rect::new(OUTER_PAD, kpi_y, content_w, KPI_ROW_HEIGHT);
    render_kpi_row(&mut commands, kpi_rect, state, border_token, border_width);

    let main_y = kpi_rect.origin.y + kpi_rect.height() + SECTION_GAP;
    let footer_y = height - OUTER_PAD - FOOTER_HEIGHT;
    let main_h = (footer_y - SECTION_GAP - main_y).max(260.0);

    let target_limit = state.targets.len().min(MAX_RENDERED_TARGETS);
    let rendered_targets = &state.targets[..target_limit];
    let bin_limit = state.spectrum_bins_norm.len().min(MAX_RENDERED_BINS);
    let rendered_bins = &state.spectrum_bins_norm[..bin_limit];

    let left_w = ((content_w - SECTION_GAP) * 0.54).max(340.0);
    let right_w = (content_w - SECTION_GAP - left_w).max(280.0);
    let left_rect = Rect::new(OUTER_PAD, main_y, left_w, main_h);
    let right_rect = Rect::new(OUTER_PAD + left_w + SECTION_GAP, main_y, right_w, main_h);

    match state.active_tab {
        UavRadarTab::PolarDoaRadar => {
            render_polar_radar_panel(
                &mut commands,
                left_rect,
                state,
                rendered_targets,
                true,
                border_token,
                border_width,
            );
            render_comb_spectrum_panel(
                &mut commands,
                right_rect,
                state,
                rendered_bins,
                false,
                border_token,
                border_width,
            );
        }
        UavRadarTab::HarmonicCombSpectrum => {
            render_comb_spectrum_panel(
                &mut commands,
                left_rect,
                state,
                rendered_bins,
                true,
                border_token,
                border_width,
            );
            render_polar_radar_panel(
                &mut commands,
                right_rect,
                state,
                rendered_targets,
                false,
                border_token,
                border_width,
            );
        }
    }

    let footer_rect = Rect::new(OUTER_PAD, footer_y, content_w, FOOTER_HEIGHT);
    let current_cmds = commands.len();
    render_footer(
        &mut commands,
        footer_rect,
        rendered_targets.len(),
        rendered_bins.len(),
        current_cmds,
        border_token,
        border_width,
    );

    if commands.len() > UAV_RADAR_MAX_DRAW_COMMANDS {
        commands.truncate(UAV_RADAR_MAX_DRAW_COMMANDS);
    }

    let total_commands = commands.len();
    let stats = UavRadarRenderStats {
        total_commands,
        targets_rendered: rendered_targets.len(),
        bins_rendered: rendered_bins.len(),
        within_budget: total_commands <= UAV_RADAR_MAX_DRAW_COMMANDS,
    };

    (commands, stats)
}
