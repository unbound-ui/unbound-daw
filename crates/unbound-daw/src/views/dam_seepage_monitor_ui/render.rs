use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::dam_seepage_monitor_ui::copy::copy_text;
use crate::views::dam_seepage_monitor_ui::state::DamSeepageMonitorViewState;
use crate::views::studio_theme::{DawThemeId, StudioThemeTokens};

pub const DAM_MONITOR_MAX_DRAW_COMMANDS: usize = 1150;

const MAX_SPECTRUM_BARS: usize = 64;
const OUTER_PAD: f32 = 16.0;
const SECTION_GAP: f32 = 12.0;
const HEADER_HEIGHT: f32 = 66.0;
const KPI_ROW_HEIGHT: f32 = 82.0;
const FOOTER_HEIGHT: f32 = 30.0;
const MIN_WIDTH_PX: f32 = 640.0;
const MIN_HEIGHT_PX: f32 = 420.0;
const RESERVOIR_REF_MAX_M: f32 = 220.0;
const SEEPAGE_FLOW_REF_MAX_L_S: f32 = 120.0;
const B_VALUE_REF_MAX: f32 = 2.0;
const ALERT_THRESHOLD_NORM: f32 = 0.72;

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

fn spectrum_bar_token(level: f32) -> Token {
    let clamped = sanitize_finite(level, 0.0).clamp(0.0, 1.0);
    if clamped >= 0.85 {
        Token::ERROR
    } else if clamped >= 0.65 {
        Token::WARNING
    } else if clamped >= 0.35 {
        Token::ACCENT
    } else {
        Token::SUCCESS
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

fn dominant_crack_label(state: &DamSeepageMonitorViewState) -> (&'static str, Token) {
    let shear = sanitize_finite(state.shear_crack_ratio, 0.0).clamp(0.0, 1.0);
    if state.piping_active {
        (copy_text("crack_piping"), Token::ERROR)
    } else if shear >= 0.60 {
        (copy_text("crack_shear"), Token::ERROR)
    } else if shear >= 0.35 {
        (copy_text("crack_mixed"), Token::WARNING)
    } else {
        (copy_text("crack_tensile"), Token::SUCCESS)
    }
}

fn status_badge_info(state: &DamSeepageMonitorViewState) -> (&'static str, Token) {
    if state.piping_active {
        (copy_text("status_piping"), Token::ERROR)
    } else if state.ae_triggered {
        (copy_text("status_ae_trigger"), Token::WARNING)
    } else {
        (copy_text("status_normal"), Token::SUCCESS)
    }
}

fn render_header(
    commands: &mut Vec<Draw2dCommand>,
    rect: Rect,
    state: &DamSeepageMonitorViewState,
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

    let subtitle = format!(
        "{}：{}    {}：{}",
        copy_text("label_dam_name"),
        state.dam_name_zh,
        copy_text("label_theme"),
        theme_label(theme)
    );
    commands.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 26.0, rect.origin.y + 38.0, 460.0, 18.0),
        subtitle,
        12.0,
        token_color(Token::TEXT_SECONDARY),
    ));

    let tab_w = 138.0;
    let tab_h = 30.0;
    let tab_y = rect.origin.y + (rect.height() - tab_h) * 0.5;
    let tab2_x = rect.origin.x + rect.width() - tab_w - 14.0;
    let tab1_x = tab2_x - tab_w - 8.0;

    let seepage_active = !state.ae_triggered || state.piping_active;
    push_card(
        commands,
        Rect::new(tab1_x, tab_y, tab_w, tab_h),
        if seepage_active {
            Token::ACCENT
        } else {
            Token::SURFACE_SUNKEN
        },
        if seepage_active {
            Token::ACCENT
        } else {
            border_token
        },
        border_width,
        6.0,
    );
    commands.push(Draw2dCommand::text(
        Rect::new(tab1_x + 10.0, tab_y + 7.0, tab_w - 20.0, 16.0),
        copy_text("tab_seepage"),
        12.0,
        token_color(if seepage_active {
            Token::ON_PRIMARY
        } else {
            Token::TEXT_SECONDARY
        }),
    ));

    let ae_active = state.ae_triggered && !state.piping_active;
    push_card(
        commands,
        Rect::new(tab2_x, tab_y, tab_w, tab_h),
        if ae_active {
            Token::ACCENT
        } else {
            Token::SURFACE_SUNKEN
        },
        if ae_active {
            Token::ACCENT
        } else {
            border_token
        },
        border_width,
        6.0,
    );
    commands.push(Draw2dCommand::text(
        Rect::new(tab2_x + 10.0, tab_y + 7.0, tab_w - 20.0, 16.0),
        copy_text("tab_ae_bvalue"),
        12.0,
        token_color(if ae_active {
            Token::ON_PRIMARY
        } else {
            Token::TEXT_SECONDARY
        }),
    ));

    let (badge_label, badge_accent) = status_badge_info(state);
    let badge_w = 148.0;
    let badge_x = tab1_x - badge_w - 12.0;
    push_card(
        commands,
        Rect::new(badge_x, tab_y, badge_w, tab_h),
        Token::SURFACE_SUNKEN,
        badge_accent,
        border_width,
        14.0,
    );
    commands.push(Draw2dCommand::Circle {
        center: Vec2::new(badge_x + 14.0, tab_y + tab_h * 0.5),
        radius: 4.5,
        fill: token_color(badge_accent),
        stroke: no_color(),
        stroke_width: 0.0,
        opacity: 1.0,
    });
    commands.push(Draw2dCommand::text(
        Rect::new(badge_x + 26.0, tab_y + 7.0, badge_w - 34.0, 16.0),
        badge_label,
        11.0,
        token_color(badge_accent),
    ));
}

fn render_kpi_row(
    commands: &mut Vec<Draw2dCommand>,
    rect: Rect,
    state: &DamSeepageMonitorViewState,
    border_token: Token,
    border_width: f32,
) {
    let reservoir = sanitize_finite(state.reservoir_level_m, 0.0).max(0.0);
    let flow = sanitize_finite(state.seepage_flow_l_s, 0.0).max(0.0);
    let b_val = sanitize_finite(state.current_b_value, 0.0).max(0.0);
    let shear_ratio = sanitize_finite(state.shear_crack_ratio, 0.0).clamp(0.0, 1.0);

    let flow_accent = if flow >= 60.0 || state.piping_active {
        Token::ERROR
    } else if flow >= 25.0 {
        Token::WARNING
    } else {
        Token::SUCCESS
    };
    let b_accent = if b_val > 0.0 && b_val < 0.85 {
        Token::ERROR
    } else if b_val > 0.0 && b_val < 1.15 {
        Token::WARNING
    } else {
        Token::ACCENT
    };
    let shear_accent = if shear_ratio >= 0.60 {
        Token::ERROR
    } else if shear_ratio >= 0.35 {
        Token::WARNING
    } else {
        Token::SUCCESS
    };

    let items: [(&str, String, f32, Token); 4] = [
        (
            copy_text("metric_reservoir"),
            format!("{:.1} {}", reservoir, copy_text("unit_meter")),
            (reservoir / RESERVOIR_REF_MAX_M).clamp(0.0, 1.0),
            Token::ACCENT,
        ),
        (
            copy_text("metric_seepage_flow"),
            format!("{:.2} {}", flow, copy_text("unit_flow")),
            (flow / SEEPAGE_FLOW_REF_MAX_L_S).clamp(0.0, 1.0),
            flow_accent,
        ),
        (
            copy_text("metric_b_value"),
            format!("{:.3}", b_val),
            (b_val / B_VALUE_REF_MAX).clamp(0.0, 1.0),
            b_accent,
        ),
        (
            copy_text("metric_shear_ratio"),
            format!("{:.1}%", shear_ratio * 100.0),
            shear_ratio,
            shear_accent,
        ),
    ];

    let gap = SECTION_GAP;
    let card_w = ((rect.width() - gap * 3.0) / 4.0).max(80.0);
    for (idx, (label, val_str, norm, accent)) in items.iter().enumerate() {
        let x = rect.origin.x + idx as f32 * (card_w + gap);
        push_card(
            commands,
            Rect::new(x, rect.origin.y, card_w, rect.height()),
            Token::SURFACE_RAISED,
            border_token,
            border_width,
            8.0,
        );
        commands.push(Draw2dCommand::Rect {
            rect: Rect::new(x + 12.0, rect.origin.y + 10.0, 28.0, 3.0),
            fill: token_color(*accent),
            stroke: no_color(),
            stroke_width: 0.0,
            opacity: 0.95,
        });
        commands.push(Draw2dCommand::text(
            Rect::new(x + 12.0, rect.origin.y + 18.0, card_w - 24.0, 16.0),
            *label,
            11.0,
            token_color(Token::TEXT_SECONDARY),
        ));
        commands.push(Draw2dCommand::text(
            Rect::new(x + 12.0, rect.origin.y + 38.0, card_w - 24.0, 24.0),
            val_str.clone(),
            18.0,
            token_color(Token::TEXT_PRIMARY),
        ));
        let bar_w = (card_w - 24.0).max(0.0);
        let bar_y = rect.origin.y + rect.height() - 12.0;
        commands.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(x + 12.0, bar_y, bar_w, 4.0),
            radii: [2.0; 4],
            fill: token_color(Token::SURFACE_SUNKEN),
            stroke: no_color(),
            stroke_width: 0.0,
            opacity: 1.0,
        });
        commands.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(x + 12.0, bar_y, (bar_w * *norm).max(2.0), 4.0),
            radii: [2.0; 4],
            fill: token_color(*accent),
            stroke: no_color(),
            stroke_width: 0.0,
            opacity: 0.95,
        });
    }
}

fn render_spectrum_panel(
    commands: &mut Vec<Draw2dCommand>,
    rect: Rect,
    state: &DamSeepageMonitorViewState,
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

    commands.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 14.0, rect.origin.y + 10.0, 280.0, 20.0),
        copy_text("section_spectrum"),
        14.0,
        token_color(Token::TEXT_PRIMARY),
    ));

    let legend_items: [(&str, Token); 4] = [
        (copy_text("legend_low"), Token::SUCCESS),
        (copy_text("legend_mid"), Token::ACCENT),
        (copy_text("legend_warn"), Token::WARNING),
        (copy_text("legend_peak"), Token::ERROR),
    ];
    let mut lx = rect.origin.x + rect.width() - 252.0;
    let ly = rect.origin.y + 14.0;
    for (lbl, tok) in legend_items {
        commands.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(lx, ly, 10.0, 10.0),
            radii: [2.0; 4],
            fill: token_color(tok),
            stroke: no_color(),
            stroke_width: 0.0,
            opacity: 0.95,
        });
        commands.push(Draw2dCommand::text(
            Rect::new(lx + 14.0, ly - 2.0, 38.0, 14.0),
            lbl,
            10.0,
            token_color(Token::TEXT_SECONDARY),
        ));
        lx += 58.0;
    }

    let plot_x = rect.origin.x + 18.0;
    let plot_y = rect.origin.y + 42.0;
    let plot_w = (rect.width() - 36.0).max(80.0);
    let plot_h = (rect.height() - 80.0).max(80.0);

    commands.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(plot_x, plot_y, plot_w, plot_h),
        radii: [6.0; 4],
        fill: token_color(Token::SURFACE_SUNKEN),
        stroke: token_color(border_token),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    for step in 1..4 {
        let ratio = step as f32 / 4.0;
        let gy = plot_y + plot_h * ratio;
        push_line(
            commands,
            Vec2::new(plot_x + 1.0, gy),
            Vec2::new(plot_x + plot_w - 1.0, gy),
            Token::DIVIDER,
            1.0,
            0.45,
        );
    }

    let threshold_y = plot_y + plot_h * (1.0 - ALERT_THRESHOLD_NORM);
    push_line(
        commands,
        Vec2::new(plot_x + 2.0, threshold_y),
        Vec2::new(plot_x + plot_w - 2.0, threshold_y),
        Token::WARNING,
        1.5,
        0.85,
    );
    commands.push(Draw2dCommand::text(
        Rect::new(plot_x + plot_w - 92.0, threshold_y - 16.0, 84.0, 14.0),
        copy_text("legend_threshold"),
        10.0,
        token_color(Token::WARNING),
    ));

    if state.spectrum_bins_norm.is_empty() {
        let msg_w = 320.0_f32.min(plot_w - 24.0).max(120.0);
        let msg_x = plot_x + (plot_w - msg_w) * 0.5;
        let msg_y = plot_y + plot_h * 0.5 - 12.0;
        commands.push(Draw2dCommand::text(
            Rect::new(msg_x, msg_y, msg_w, 24.0),
            copy_text("empty_telemetry"),
            13.0,
            token_color(Token::TEXT_SECONDARY),
        ));
    } else {
        let count = state.spectrum_bins_norm.len().min(MAX_SPECTRUM_BARS);
        let inner_pad = 10.0;
        let usable_w = (plot_w - inner_pad * 2.0).max(20.0);
        let slot_w = usable_w / count as f32;
        let gap = if count >= 32 { 2.0 } else { 4.0 };
        let bar_w = (slot_w - gap).max(2.0);
        let max_bar_h = (plot_h - 14.0).max(10.0);
        for idx in 0..count {
            let sample = state.spectrum_bins_norm[idx];
            let norm = sanitize_finite(sample, 0.0).clamp(0.02, 1.0);
            let bar_h = norm * max_bar_h;
            let bx = plot_x + inner_pad + idx as f32 * slot_w;
            let by = plot_y + plot_h - 6.0 - bar_h;
            let bar_tok = spectrum_bar_token(norm);
            commands.push(Draw2dCommand::RoundedRect {
                rect: Rect::new(bx, by, bar_w, bar_h),
                radii: [2.0; 4],
                fill: token_color(bar_tok),
                stroke: no_color(),
                stroke_width: 0.0,
                opacity: 0.90,
            });
            if norm >= ALERT_THRESHOLD_NORM {
                commands.push(Draw2dCommand::Rect {
                    rect: Rect::new(bx, by, bar_w, 2.5),
                    fill: token_color(Token::ERROR),
                    stroke: no_color(),
                    stroke_width: 0.0,
                    opacity: 1.0,
                });
            }
        }
    }

    commands.push(Draw2dCommand::text(
        Rect::new(plot_x, plot_y + plot_h + 10.0, 220.0, 16.0),
        copy_text("axis_freq_band"),
        11.0,
        token_color(Token::TEXT_SECONDARY),
    ));
    commands.push(Draw2dCommand::text(
        Rect::new(plot_x + plot_w - 140.0, plot_y + plot_h + 10.0, 140.0, 16.0),
        copy_text("axis_energy"),
        11.0,
        token_color(Token::TEXT_SECONDARY),
    ));
}

fn render_topology_and_bvalue_panel(
    commands: &mut Vec<Draw2dCommand>,
    rect: Rect,
    state: &DamSeepageMonitorViewState,
    border_token: Token,
    border_width: f32,
) {
    let top_h = (rect.height() * 0.56).max(120.0);
    let bottom_h = (rect.height() - top_h - SECTION_GAP).max(100.0);

    let topo_rect = Rect::new(rect.origin.x, rect.origin.y, rect.width(), top_h);
    push_card(
        commands,
        topo_rect,
        Token::SURFACE_RAISED,
        border_token,
        border_width,
        10.0,
    );
    commands.push(Draw2dCommand::text(
        Rect::new(
            topo_rect.origin.x + 14.0,
            topo_rect.origin.y + 10.0,
            260.0,
            20.0,
        ),
        copy_text("section_topology"),
        13.0,
        token_color(Token::TEXT_PRIMARY),
    ));

    let schematic_x = topo_rect.origin.x + 16.0;
    let schematic_y = topo_rect.origin.y + 38.0;
    let schematic_w = (topo_rect.width() - 32.0).max(80.0);
    let schematic_h = (topo_rect.height() - 52.0).max(60.0);

    commands.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(schematic_x, schematic_y, schematic_w, schematic_h),
        radii: [6.0; 4],
        fill: token_color(Token::SURFACE_SUNKEN),
        stroke: token_color(border_token),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let zones: [(&str, f32, f32, Token); 5] = [
        (
            copy_text("zone_gravity_core"),
            0.22,
            0.30,
            if state.ae_triggered {
                Token::WARNING
            } else {
                Token::ACCENT
            },
        ),
        (
            copy_text("zone_arch_abutment"),
            0.72,
            0.24,
            if state.ae_triggered {
                Token::ERROR
            } else {
                Token::SUCCESS
            },
        ),
        (copy_text("zone_spillway_apron"), 0.52, 0.52, Token::ACCENT),
        (
            copy_text("zone_cutoff_wall"),
            0.24,
            0.72,
            if state.piping_active {
                Token::ERROR
            } else {
                Token::SUCCESS
            },
        ),
        (
            copy_text("zone_drainage_gallery"),
            0.74,
            0.72,
            if state.piping_active {
                Token::WARNING
            } else {
                Token::SUCCESS
            },
        ),
    ];

    push_line(
        commands,
        Vec2::new(
            schematic_x + schematic_w * 0.12,
            schematic_y + schematic_h * 0.50,
        ),
        Vec2::new(
            schematic_x + schematic_w * 0.88,
            schematic_y + schematic_h * 0.50,
        ),
        Token::DIVIDER,
        1.5,
        0.55,
    );
    for (zone_label, nx, ny, z_tok) in zones {
        let cx = schematic_x + schematic_w * nx;
        let cy = schematic_y + schematic_h * ny;
        commands.push(Draw2dCommand::Circle {
            center: Vec2::new(cx, cy),
            radius: 10.0,
            fill: token_color(Token::SURFACE_RAISED),
            stroke: token_color(z_tok),
            stroke_width: 2.0,
            opacity: 1.0,
        });
        commands.push(Draw2dCommand::Circle {
            center: Vec2::new(cx, cy),
            radius: 4.5,
            fill: token_color(z_tok),
            stroke: no_color(),
            stroke_width: 0.0,
            opacity: 1.0,
        });
        commands.push(Draw2dCommand::text(
            Rect::new((cx - 46.0).max(schematic_x + 4.0), cy + 12.0, 96.0, 14.0),
            zone_label,
            10.0,
            token_color(Token::TEXT_SECONDARY),
        ));
    }

    let bval_rect = Rect::new(
        rect.origin.x,
        topo_rect.origin.y + top_h + SECTION_GAP,
        rect.width(),
        bottom_h,
    );
    push_card(
        commands,
        bval_rect,
        Token::SURFACE_RAISED,
        border_token,
        border_width,
        10.0,
    );
    commands.push(Draw2dCommand::text(
        Rect::new(
            bval_rect.origin.x + 14.0,
            bval_rect.origin.y + 10.0,
            240.0,
            20.0,
        ),
        copy_text("section_bvalue"),
        13.0,
        token_color(Token::TEXT_PRIMARY),
    ));

    let (crack_lbl, crack_tok) = dominant_crack_label(state);
    commands.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(
            bval_rect.origin.x + bval_rect.width() - 122.0,
            bval_rect.origin.y + 8.0,
            108.0,
            22.0,
        ),
        radii: [11.0; 4],
        fill: token_color(Token::SURFACE_SUNKEN),
        stroke: token_color(crack_tok),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    commands.push(Draw2dCommand::text(
        Rect::new(
            bval_rect.origin.x + bval_rect.width() - 112.0,
            bval_rect.origin.y + 12.0,
            90.0,
            14.0,
        ),
        crack_lbl,
        10.0,
        token_color(crack_tok),
    ));

    let chart_x = bval_rect.origin.x + 16.0;
    let chart_y = bval_rect.origin.y + 38.0;
    let chart_w = (bval_rect.width() - 32.0).max(80.0);
    let chart_h = (bval_rect.height() - 62.0).max(40.0);
    commands.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(chart_x, chart_y, chart_w, chart_h),
        radii: [6.0; 4],
        fill: token_color(Token::SURFACE_SUNKEN),
        stroke: token_color(border_token),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let b_cur = sanitize_finite(state.current_b_value, 1.0).clamp(0.2, 2.0);
    let mut points = Vec::with_capacity(8);
    let offsets: [f32; 8] = [0.22, 0.18, 0.14, 0.10, 0.06, 0.03, 0.01, 0.0];
    for (idx, off) in offsets.iter().enumerate() {
        let px = chart_x + 12.0 + (chart_w - 24.0) * (idx as f32 / 7.0);
        let sample_b = (b_cur + *off).clamp(0.2, 2.0);
        let norm_y = ((sample_b - 0.2) / 1.8).clamp(0.0, 1.0);
        let py = chart_y + chart_h - 10.0 - norm_y * (chart_h - 20.0);
        points.push(Vec2::new(px, py));
    }
    let last_pt = points[points.len() - 1];
    commands.push(Draw2dCommand::Polyline {
        points,
        color: token_color(crack_tok),
        width: 2.0,
        closed: false,
        opacity: 0.95,
    });
    commands.push(Draw2dCommand::Circle {
        center: last_pt,
        radius: 4.5,
        fill: token_color(crack_tok),
        stroke: no_color(),
        stroke_width: 0.0,
        opacity: 1.0,
    });
    commands.push(Draw2dCommand::text(
        Rect::new(chart_x, chart_y + chart_h + 6.0, 120.0, 14.0),
        copy_text("axis_epoch"),
        10.0,
        token_color(Token::TEXT_SECONDARY),
    ));
}

fn render_footer(
    commands: &mut Vec<Draw2dCommand>,
    rect: Rect,
    state: &DamSeepageMonitorViewState,
    border_token: Token,
    border_width: f32,
) {
    push_card(
        commands,
        rect,
        Token::SURFACE_RAISED,
        border_token,
        border_width,
        6.0,
    );
    let ae_text = if state.ae_triggered {
        copy_text("state_alert_on")
    } else {
        copy_text("state_alert_off")
    };
    let pipe_text = if state.piping_active {
        copy_text("state_alert_on")
    } else {
        copy_text("state_alert_off")
    };
    let summary = format!(
        "{}：{}    {}：{}    {}：{} / {}",
        copy_text("status_ae_trigger"),
        ae_text,
        copy_text("status_piping"),
        pipe_text,
        copy_text("label_budget"),
        commands.len() + 1,
        DAM_MONITOR_MAX_DRAW_COMMANDS
    );
    commands.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 12.0,
            rect.origin.y + 7.0,
            (rect.width() - 24.0).max(120.0),
            16.0,
        ),
        summary,
        11.0,
        token_color(Token::TEXT_SECONDARY),
    ));
}

pub fn render_dam_seepage_monitor_view(
    state: &DamSeepageMonitorViewState,
    width_px: f32,
    height_px: f32,
    theme: DawThemeId,
) -> (Vec<Draw2dCommand>, usize) {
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

    let safe_w = sanitize_finite(width_px, 1280.0).max(MIN_WIDTH_PX);
    let safe_h = sanitize_finite(height_px, 760.0).max(MIN_HEIGHT_PX);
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

    let left_w = ((inner_w - SECTION_GAP) * 0.60).max(220.0);
    let right_w = (inner_w - SECTION_GAP - left_w).max(200.0);

    render_spectrum_panel(
        &mut commands,
        Rect::new(OUTER_PAD, main_y, left_w, main_h),
        state,
        border_token,
        border_width,
    );
    render_topology_and_bvalue_panel(
        &mut commands,
        Rect::new(OUTER_PAD + left_w + SECTION_GAP, main_y, right_w, main_h),
        state,
        border_token,
        border_width,
    );

    render_footer(
        &mut commands,
        Rect::new(OUTER_PAD, footer_y, inner_w, FOOTER_HEIGHT),
        state,
        border_token,
        border_width,
    );

    if commands.len() > DAM_MONITOR_MAX_DRAW_COMMANDS {
        commands.truncate(DAM_MONITOR_MAX_DRAW_COMMANDS);
    }

    let count = commands.len();
    (commands, count)
}
