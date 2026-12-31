use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::cryo_glacier_spectrometer_ui::copy::copy_text;
use crate::views::cryo_glacier_spectrometer_ui::state::{
    CryoEventMarkerVm, CryoGlacierSpectrometerViewState, CryoSpectrometerRenderStats,
    CryoSpectrometerTab, CryoSpectrometerViewport, CryoStratumBarVm,
};
use crate::views::studio_theme::{DawThemeId, StudioThemeTokens};

pub const CRYO_SPECTROMETER_MAX_DRAW_COMMANDS: usize = 1150;

const MAX_TIME_COLS: usize = 32;
const MAX_FREQ_ROWS: usize = 24;
const MAX_EVENT_MARKERS: usize = 16;
const MAX_STRATA_BARS: usize = 16;

const OUTER_PAD: f32 = 16.0;
const SECTION_GAP: f32 = 12.0;
const HEADER_HEIGHT: f32 = 66.0;
const KPI_ROW_HEIGHT: f32 = 82.0;
const FOOTER_HEIGHT: f32 = 30.0;
const MAX_WAVE_SPEED_M_S: f32 = 4200.0;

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

fn cell_token(intensity: f32) -> (Token, f32) {
    let v = sanitize_finite(intensity, 0.0).clamp(0.0, 1.0);
    if v >= 0.85 {
        (Token::ERROR, 0.92)
    } else if v >= 0.68 {
        (Token::WARNING, 0.88)
    } else if v >= 0.48 {
        (Token::ACCENT, 0.84)
    } else if v >= 0.28 {
        (Token::SUCCESS, 0.72)
    } else if v >= 0.12 {
        (Token::SECONDARY_SOFT, 0.78)
    } else {
        (Token::SURFACE_RAISED, 0.55)
    }
}

fn marker_token(intensity: f32) -> Token {
    let v = sanitize_finite(intensity, 0.0).clamp(0.0, 1.0);
    if v >= 0.75 {
        Token::ERROR
    } else if v >= 0.45 {
        Token::WARNING
    } else {
        Token::ACCENT
    }
}

fn stratum_token(speed_m_s: f32) -> Token {
    let s = sanitize_finite(speed_m_s, 0.0);
    if s >= 3400.0 {
        Token::ACCENT
    } else if s >= 2400.0 {
        Token::SUCCESS
    } else if s >= 1600.0 {
        Token::WARNING
    } else {
        Token::ERROR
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
    state: &CryoGlacierSpectrometerViewState,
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

    commands.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(
            rect.origin.x + 12.0,
            rect.origin.y + 12.0,
            4.0,
            rect.height() - 24.0,
        ),
        radii: [2.0; 4],
        fill: token_color(Token::ACCENT),
        stroke: no_color(),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    commands.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 26.0, rect.origin.y + 10.0, 460.0, 24.0),
        copy_text("panel_title"),
        16.0,
        token_color(Token::TEXT_PRIMARY),
    ));

    let subtitle = format!(
        "{}：{}    {}：{}",
        copy_text("label_sector"),
        state.glacier_name_zh,
        copy_text("label_station"),
        state.active_station_zh
    );
    commands.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 26.0, rect.origin.y + 38.0, 560.0, 18.0),
        subtitle,
        12.0,
        token_color(Token::TEXT_SECONDARY),
    ));

    let tab_w = 136.0;
    let tab_h = 30.0;
    let tab_y = rect.origin.y + (rect.height() - tab_h) * 0.5;
    let tab2_x = rect.origin.x + rect.width() - tab_w - 14.0;
    let tab1_x = tab2_x - tab_w - 8.0;

    let wf_active = state.active_tab == CryoSpectrometerTab::TimeFrequencyWaterfall;
    push_card(
        commands,
        Rect::new(tab1_x, tab_y, tab_w, tab_h),
        if wf_active {
            Token::ACCENT
        } else {
            Token::SURFACE_RAISED
        },
        if wf_active {
            Token::ACCENT
        } else {
            border_token
        },
        1.0,
        6.0,
    );
    commands.push(Draw2dCommand::text(
        Rect::new(tab1_x + 12.0, tab_y + 7.0, tab_w - 24.0, 16.0),
        copy_text("tab_spectrogram"),
        12.0,
        token_color(if wf_active {
            Token::ON_PRIMARY
        } else {
            Token::TEXT_SECONDARY
        }),
    ));

    let vp_active = state.active_tab == CryoSpectrometerTab::StratumVelocityProfile;
    push_card(
        commands,
        Rect::new(tab2_x, tab_y, tab_w, tab_h),
        if vp_active {
            Token::ACCENT
        } else {
            Token::SURFACE_RAISED
        },
        if vp_active {
            Token::ACCENT
        } else {
            border_token
        },
        1.0,
        6.0,
    );
    commands.push(Draw2dCommand::text(
        Rect::new(tab2_x + 12.0, tab_y + 7.0, tab_w - 24.0, 16.0),
        copy_text("tab_velocity_profile"),
        12.0,
        token_color(if vp_active {
            Token::ON_PRIMARY
        } else {
            Token::TEXT_SECONDARY
        }),
    ));

    let badge_w = 136.0;
    let badge_x = tab1_x - badge_w - 12.0;
    let (badge_fill, badge_stroke, badge_label) = if state.calving_active {
        (Token::ERROR_SOFT, Token::ERROR, copy_text("badge_calving"))
    } else if state.tremor_active {
        (
            Token::WARNING_SOFT,
            Token::WARNING,
            copy_text("badge_tremor"),
        )
    } else if state.icequake_active {
        (
            Token::ACCENT_SOFT,
            Token::ACCENT,
            copy_text("badge_icequake"),
        )
    } else {
        (
            Token::SUCCESS_SOFT,
            Token::SUCCESS,
            copy_text("badge_nominal"),
        )
    };

    push_card(
        commands,
        Rect::new(badge_x, tab_y, badge_w, tab_h),
        badge_fill,
        badge_stroke,
        1.0,
        15.0,
    );
    commands.push(Draw2dCommand::Circle {
        center: Vec2::new(badge_x + 14.0, tab_y + tab_h * 0.5),
        radius: 4.0,
        fill: token_color(badge_stroke),
        stroke: no_color(),
        stroke_width: 0.0,
        opacity: 1.0,
    });
    commands.push(Draw2dCommand::text(
        Rect::new(badge_x + 24.0, tab_y + 7.0, badge_w - 30.0, 16.0),
        badge_label,
        11.0,
        token_color(badge_stroke),
    ));

    let theme_w = 64.0;
    let theme_x = badge_x - theme_w - 8.0;
    if theme_x > rect.origin.x + 580.0 {
        push_card(
            commands,
            Rect::new(theme_x, tab_y, theme_w, tab_h),
            Token::SURFACE_RAISED,
            border_token,
            1.0,
            6.0,
        );
        commands.push(Draw2dCommand::text(
            Rect::new(theme_x + 10.0, tab_y + 7.0, theme_w - 20.0, 16.0),
            theme_badge_label(theme),
            11.0,
            token_color(Token::TEXT_SECONDARY),
        ));
    }
}

fn render_kpi_row(
    commands: &mut Vec<Draw2dCommand>,
    rect: Rect,
    state: &CryoGlacierSpectrometerViewState,
    border_token: Token,
    border_width: f32,
) {
    let sta_lta = sanitize_finite(state.sta_lta_ratio, 0.0).max(0.0);
    let centroid = sanitize_finite(state.spectral_centroid_hz, 0.0).max(0.0);
    let flatness = sanitize_finite(state.spectral_flatness, 0.0).clamp(0.0, 1.0);
    let temp_c = sanitize_finite(state.active_layer_temp_c, 0.0);

    let items: [(&str, String, f32, Token); 4] = [
        (
            copy_text("metric_sta_lta"),
            format!("{sta_lta:.2}"),
            (sta_lta / 8.0).clamp(0.0, 1.0),
            if sta_lta >= 3.5 {
                Token::ERROR
            } else if sta_lta >= 2.2 {
                Token::WARNING
            } else {
                Token::ACCENT
            },
        ),
        (
            copy_text("metric_centroid"),
            format!("{centroid:.1} {}", copy_text("unit_hz")),
            (centroid / 400.0).clamp(0.0, 1.0),
            Token::ACCENT,
        ),
        (
            copy_text("metric_flatness"),
            format!("{flatness:.3}"),
            flatness,
            if flatness <= 0.35 {
                Token::WARNING
            } else {
                Token::SUCCESS
            },
        ),
        (
            copy_text("metric_ice_temp"),
            format!("{temp_c:.1} {}", copy_text("unit_celsius")),
            ((temp_c + 40.0) / 50.0).clamp(0.0, 1.0),
            if temp_c >= -1.0 {
                Token::ERROR
            } else if temp_c >= -5.0 {
                Token::WARNING
            } else {
                Token::SUCCESS
            },
        ),
    ];

    let gap = 12.0;
    let card_w = (rect.width() - gap * 3.0).max(0.0) / 4.0;
    for (idx, (label, val_str, norm, accent)) in items.iter().enumerate() {
        let x = rect.origin.x + idx as f32 * (card_w + gap);
        let card = Rect::new(x, rect.origin.y, card_w, rect.height());
        push_card(
            commands,
            card,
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
            opacity: 0.92,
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
            19.0,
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

fn render_waterfall_panel(
    commands: &mut Vec<Draw2dCommand>,
    rect: Rect,
    state: &CryoGlacierSpectrometerViewState,
    border_token: Token,
    border_width: f32,
) -> (usize, usize) {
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
        copy_text("tab_spectrogram"),
        14.0,
        token_color(Token::TEXT_PRIMARY),
    ));

    let legend_x = rect.origin.x + rect.width() - 250.0;
    let legend_y = rect.origin.y + 13.0;
    commands.push(Draw2dCommand::text(
        Rect::new(legend_x, legend_y - 1.0, 32.0, 14.0),
        copy_text("legend_low"),
        10.0,
        token_color(Token::TEXT_SECONDARY),
    ));
    let swatches: [Token; 6] = [
        Token::SURFACE_SUNKEN,
        Token::SECONDARY_SOFT,
        Token::SUCCESS,
        Token::ACCENT,
        Token::WARNING,
        Token::ERROR,
    ];
    for (idx, sw) in swatches.iter().enumerate() {
        commands.push(Draw2dCommand::Rect {
            rect: Rect::new(legend_x + 32.0 + idx as f32 * 22.0, legend_y, 18.0, 10.0),
            fill: token_color(*sw),
            stroke: no_color(),
            stroke_width: 0.0,
            opacity: 0.92,
        });
    }
    commands.push(Draw2dCommand::text(
        Rect::new(legend_x + 168.0, legend_y - 1.0, 32.0, 14.0),
        copy_text("legend_high"),
        10.0,
        token_color(Token::TEXT_SECONDARY),
    ));

    let plot_x = rect.origin.x + 56.0;
    let plot_y = rect.origin.y + 42.0;
    let plot_w = (rect.width() - 74.0).max(24.0);
    let plot_h = (rect.height() - 80.0).max(24.0);
    let plot_rect = Rect::new(plot_x, plot_y, plot_w, plot_h);

    push_card(
        commands,
        plot_rect,
        Token::SURFACE_SUNKEN,
        Token::DIVIDER,
        1.0,
        6.0,
    );

    if state.time_cols == 0 || state.freq_rows == 0 || state.normalized_cells.is_empty() {
        commands.push(Draw2dCommand::text(
            Rect::new(plot_x + 24.0, plot_y + plot_h * 0.45, plot_w - 48.0, 26.0),
            copy_text("empty_spectrogram"),
            15.0,
            token_color(Token::TEXT_SECONDARY),
        ));
        return (0, 0);
    }

    let freq_labels = ["400", "200", "80", "20", "1"];
    for (idx, lbl) in freq_labels.iter().enumerate() {
        let fy = plot_y + (idx as f32 / (freq_labels.len() - 1) as f32) * (plot_h - 14.0);
        commands.push(Draw2dCommand::text(
            Rect::new(rect.origin.x + 12.0, fy, 40.0, 14.0),
            *lbl,
            10.0,
            token_color(Token::TEXT_SECONDARY),
        ));
    }

    let cols = state.time_cols.min(MAX_TIME_COLS);
    let rows = state.freq_rows.min(MAX_FREQ_ROWS);
    let cell_w = plot_w / cols as f32;
    let cell_h = plot_h / rows as f32;
    let pad = 0.8_f32;
    let mut cells_rendered = 0usize;

    for row in 0..rows {
        let src_row = (row * state.freq_rows) / rows;
        let display_row = rows - 1 - row;
        let y = plot_y + display_row as f32 * cell_h + pad;
        for col in 0..cols {
            let src_col = (col * state.time_cols) / cols;
            let src_idx = src_row * state.time_cols + src_col;
            let val = state.normalized_cells.get(src_idx).copied().unwrap_or(0.0);
            let (fill_tok, opacity) = cell_token(val);
            let x = plot_x + col as f32 * cell_w + pad;
            commands.push(Draw2dCommand::Rect {
                rect: Rect::new(
                    x,
                    y,
                    (cell_w - pad * 2.0).max(1.0),
                    (cell_h - pad * 2.0).max(1.0),
                ),
                fill: token_color(fill_tok),
                stroke: no_color(),
                stroke_width: 0.0,
                opacity,
            });
            cells_rendered += 1;
        }
    }

    let markers_rendered = render_event_markers(commands, plot_rect, &state.event_markers);

    commands.push(Draw2dCommand::text(
        Rect::new(plot_x, plot_y + plot_h + 10.0, 160.0, 16.0),
        copy_text("axis_time"),
        11.0,
        token_color(Token::TEXT_SECONDARY),
    ));
    commands.push(Draw2dCommand::text(
        Rect::new(plot_x + plot_w - 140.0, plot_y + plot_h + 10.0, 140.0, 16.0),
        format!("{}：{markers_rendered}", copy_text("section_events")),
        11.0,
        token_color(Token::TEXT_SECONDARY),
    ));

    (cells_rendered, markers_rendered)
}

fn render_event_markers(
    commands: &mut Vec<Draw2dCommand>,
    plot_rect: Rect,
    markers: &[CryoEventMarkerVm],
) -> usize {
    let mut rendered = 0usize;
    for marker in markers.iter().take(MAX_EVENT_MARKERS) {
        let nx = sanitize_finite(marker.normalized_x, 0.0).clamp(0.0, 1.0);
        let x = plot_rect.origin.x + nx * plot_rect.width();
        let tok = marker_token(marker.intensity_norm);
        commands.push(Draw2dCommand::Line {
            start: Vec2::new(x, plot_rect.origin.y),
            end: Vec2::new(x, plot_rect.origin.y + plot_rect.height()),
            color: token_color(tok),
            width: 1.5,
            opacity: 0.85,
        });
        commands.push(Draw2dCommand::Circle {
            center: Vec2::new(x, plot_rect.origin.y + 8.0),
            radius: 4.5,
            fill: token_color(tok),
            stroke: token_color(Token::SURFACE_SUNKEN),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        if rendered < 6 {
            commands.push(Draw2dCommand::text(
                Rect::new(
                    (x - 32.0).clamp(
                        plot_rect.origin.x,
                        plot_rect.origin.x + plot_rect.width() - 72.0,
                    ),
                    plot_rect.origin.y + 16.0,
                    72.0,
                    14.0,
                ),
                marker.category_label_zh.clone(),
                10.0,
                token_color(Token::TEXT_PRIMARY),
            ));
        }
        rendered += 1;
    }
    rendered
}

fn render_strata_panel(
    commands: &mut Vec<Draw2dCommand>,
    rect: Rect,
    strata: &[CryoStratumBarVm],
    border_token: Token,
    border_width: f32,
    expanded: bool,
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
        Rect::new(rect.origin.x + 14.0, rect.origin.y + 10.0, 260.0, 20.0),
        copy_text("section_strata"),
        14.0,
        token_color(Token::TEXT_PRIMARY),
    ));

    if strata.is_empty() {
        commands.push(Draw2dCommand::text(
            Rect::new(
                rect.origin.x + 14.0,
                rect.origin.y + 56.0,
                rect.width() - 28.0,
                22.0,
            ),
            copy_text("empty_strata"),
            12.0,
            token_color(Token::TEXT_SECONDARY),
        ));
        return;
    }

    let list_x = rect.origin.x + 14.0;
    let list_y = rect.origin.y + 42.0;
    let list_w = (rect.width() - 28.0).max(40.0);
    let list_h = (rect.height() - 56.0).max(40.0);
    let count = strata.len().min(MAX_STRATA_BARS);
    let row_h = (list_h / count as f32).clamp(20.0, if expanded { 44.0 } else { 32.0 });

    for (idx, stratum) in strata.iter().take(MAX_STRATA_BARS).enumerate() {
        let y = list_y + idx as f32 * row_h;
        if y + row_h > rect.origin.y + rect.height() - 8.0 {
            break;
        }
        let speed = sanitize_finite(stratum.p_wave_speed_m_s, 0.0).max(0.0);
        let speed_ratio = (speed / MAX_WAVE_SPEED_M_S).clamp(0.04, 1.0);
        let fill_tok = stratum_token(speed);
        let bar_x = if expanded {
            list_x + 210.0
        } else {
            list_x + 112.0
        };
        let bar_max_w = (list_x + list_w - bar_x - 86.0).max(24.0);
        let bar_h = (row_h - 10.0).max(6.0);

        commands.push(Draw2dCommand::text(
            Rect::new(list_x, y + 3.0, if expanded { 200.0 } else { 104.0 }, 16.0),
            stratum.label_zh.clone(),
            11.0,
            token_color(Token::TEXT_PRIMARY),
        ));
        commands.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(bar_x, y + 4.0, bar_max_w, bar_h),
            radii: [3.0; 4],
            fill: token_color(Token::SURFACE_SUNKEN),
            stroke: no_color(),
            stroke_width: 0.0,
            opacity: 1.0,
        });
        commands.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(bar_x, y + 4.0, (bar_max_w * speed_ratio).max(4.0), bar_h),
            radii: [3.0; 4],
            fill: token_color(fill_tok),
            stroke: no_color(),
            stroke_width: 0.0,
            opacity: 0.9,
        });
        commands.push(Draw2dCommand::text(
            Rect::new(bar_x + bar_max_w + 8.0, y + 3.0, 78.0, 16.0),
            format!("{speed:.0} {}", copy_text("unit_speed")),
            10.0,
            token_color(Token::TEXT_SECONDARY),
        ));
    }
}

fn render_footer(
    commands: &mut Vec<Draw2dCommand>,
    rect: Rect,
    state: &CryoGlacierSpectrometerViewState,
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
    let summary = format!(
        "{}：{}×{}    {}：{}    {}：{}",
        copy_text("axis_freq"),
        state.time_cols.min(MAX_TIME_COLS),
        state.freq_rows.min(MAX_FREQ_ROWS),
        copy_text("section_events"),
        state.event_markers.len().min(MAX_EVENT_MARKERS),
        copy_text("section_strata"),
        state.strata_bars.len().min(MAX_STRATA_BARS)
    );
    commands.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 12.0,
            rect.origin.y + 7.0,
            rect.width() - 24.0,
            16.0,
        ),
        summary,
        11.0,
        token_color(Token::TEXT_SECONDARY),
    ));
}

pub fn render_cryo_glacier_spectrometer_view(
    state: &CryoGlacierSpectrometerViewState,
    viewport: CryoSpectrometerViewport,
    theme: DawThemeId,
) -> (Vec<Draw2dCommand>, CryoSpectrometerRenderStats) {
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

    let width = sanitize_finite(viewport.width, 1280.0).max(640.0);
    let height = sanitize_finite(viewport.height, 760.0).max(420.0);
    let mut commands = Vec::with_capacity(CRYO_SPECTROMETER_MAX_DRAW_COMMANDS);

    commands.push(Draw2dCommand::Rect {
        rect: Rect::new(0.0, 0.0, width, height),
        fill: token_color(Token::SURFACE),
        stroke: no_color(),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    let inner_w = (width - OUTER_PAD * 2.0).max(320.0);
    let header_rect = Rect::new(OUTER_PAD, OUTER_PAD, inner_w, HEADER_HEIGHT);
    render_header(
        &mut commands,
        header_rect,
        state,
        theme,
        border_token,
        border_width,
    );

    let kpi_y = header_rect.origin.y + header_rect.height() + SECTION_GAP;
    let kpi_rect = Rect::new(OUTER_PAD, kpi_y, inner_w, KPI_ROW_HEIGHT);
    render_kpi_row(&mut commands, kpi_rect, state, border_token, border_width);

    let body_y = kpi_rect.origin.y + kpi_rect.height() + SECTION_GAP;
    let footer_y = height - OUTER_PAD - FOOTER_HEIGHT;
    let body_h = (footer_y - SECTION_GAP - body_y).max(160.0);

    let (cells_rendered, markers_rendered) = match state.active_tab {
        CryoSpectrometerTab::TimeFrequencyWaterfall => {
            let side_w = (inner_w * 0.28).clamp(240.0, 340.0);
            let main_w = (inner_w - side_w - SECTION_GAP).max(320.0);
            let wf_rect = Rect::new(OUTER_PAD, body_y, main_w, body_h);
            let strata_rect = Rect::new(OUTER_PAD + main_w + SECTION_GAP, body_y, side_w, body_h);
            let counts =
                render_waterfall_panel(&mut commands, wf_rect, state, border_token, border_width);
            render_strata_panel(
                &mut commands,
                strata_rect,
                &state.strata_bars,
                border_token,
                border_width,
                false,
            );
            counts
        }
        CryoSpectrometerTab::StratumVelocityProfile => {
            let strata_rect = Rect::new(OUTER_PAD, body_y, inner_w, body_h);
            render_strata_panel(
                &mut commands,
                strata_rect,
                &state.strata_bars,
                border_token,
                border_width,
                true,
            );
            (0, 0)
        }
    };

    let footer_rect = Rect::new(OUTER_PAD, footer_y, inner_w, FOOTER_HEIGHT);
    render_footer(
        &mut commands,
        footer_rect,
        state,
        border_token,
        border_width,
    );

    if commands.len() > CRYO_SPECTROMETER_MAX_DRAW_COMMANDS {
        commands.truncate(CRYO_SPECTROMETER_MAX_DRAW_COMMANDS);
    }

    let stats = CryoSpectrometerRenderStats {
        total_commands: commands.len(),
        cells_rendered,
        markers_rendered,
        within_budget: commands.len() <= CRYO_SPECTROMETER_MAX_DRAW_COMMANDS,
    };
    (commands, stats)
}
