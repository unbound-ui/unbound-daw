use std::f32::consts::{FRAC_PI_2, TAU};

use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::studio_theme::{DawThemeId, StudioThemeTokens};

use super::copy::{
    COPY_AXIS_BOTTOM, COPY_AXIS_LEFT, COPY_AXIS_RIGHT, COPY_AXIS_TOP, COPY_BADGE_STEADY,
    COPY_BADGE_SURGE, COPY_BAND_HIGH_NOISE, COPY_BAND_LOW_SURGE, COPY_BAND_MAIN_FLAME,
    COPY_BUDGET_OK, COPY_CORE_BRICK_LABEL, COPY_DEFAULT_KILN_NAME, COPY_EMPTY_TELEMETRY,
    COPY_FOOTER_HINT, COPY_METRIC_BRICK_RATIO, COPY_METRIC_BURNER_RMS, COPY_METRIC_SHELL_TEMP,
    COPY_METRIC_SPALL_RATE, COPY_PANEL_TITLE, COPY_STABILITY_BAR_LABEL, COPY_STAGE_EMERGENCY,
    COPY_STAGE_INTACT, COPY_STAGE_WARNING, COPY_STAGE_WATCH, COPY_SUBTITLE,
    COPY_SURGE_THRESHOLD_LABEL, COPY_TAB_BURNER_SPECTRUM, COPY_TAB_SHELL_MAP, COPY_THEME_DARK,
    COPY_THEME_HIGH_CONTRAST, COPY_THEME_LIGHT, COPY_THEME_WARM_ANALOG, COPY_UNWRAPPED_STRIP_TITLE,
    format_brick_ratio, format_burner_rms_db, format_shell_temp_c, format_spall_rate,
    format_zone_count,
};
use super::state::{
    KILN_MONITOR_MAX_DRAW_COMMANDS, KilnMonitorRenderStats, KilnMonitorTab, KilnMonitorViewport,
    KilnSpallCombustionViewState, MAX_SHELL_ZONES_RENDERED, MAX_SPECTRUM_BARS_RENDERED,
};

#[inline]
fn none_color() -> Draw2dColor {
    Draw2dColor::Token(Token::NONE)
}

#[inline]
fn safe_f32(value: f32) -> f32 {
    if value.is_finite() { value } else { 0.0 }
}

#[inline]
fn clamp_unit(value: f32) -> f32 {
    safe_f32(value).clamp(0.0, 1.0)
}

#[inline]
fn theme_label_zh(theme: DawThemeId) -> &'static str {
    match theme {
        DawThemeId::Dark => COPY_THEME_DARK,
        DawThemeId::Light => COPY_THEME_LIGHT,
        DawThemeId::WarmAnalog => COPY_THEME_WARM_ANALOG,
        DawThemeId::HighContrast => COPY_THEME_HIGH_CONTRAST,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SeverityLevel {
    Intact,
    Watch,
    Warning,
    Emergency,
}

fn infer_severity(state: &KilnSpallCombustionViewState) -> SeverityLevel {
    let label = state.severity_label_zh.trim();
    if label == COPY_STAGE_EMERGENCY {
        return SeverityLevel::Emergency;
    }
    if label == COPY_STAGE_WARNING {
        return SeverityLevel::Warning;
    }
    if label == COPY_STAGE_WATCH {
        return SeverityLevel::Watch;
    }
    if label == COPY_STAGE_INTACT {
        return SeverityLevel::Intact;
    }
    let temp = safe_f32(state.shell_peak_temp_c);
    let brick = clamp_unit(state.remaining_brick_ratio);
    let rate = safe_f32(state.impact_rate_per_rev);
    if temp >= 420.0 || (state.has_telemetry() && brick <= 0.35) || rate >= 8.0 {
        SeverityLevel::Emergency
    } else if temp >= 360.0 || (state.has_telemetry() && brick <= 0.55) || rate >= 4.0 {
        SeverityLevel::Warning
    } else if temp >= 300.0 || (state.has_telemetry() && brick <= 0.75) || rate >= 1.5 {
        SeverityLevel::Watch
    } else {
        SeverityLevel::Intact
    }
}

fn severity_palette(
    level: SeverityLevel,
    tokens: &StudioThemeTokens,
) -> (Draw2dColor, Draw2dColor, &'static str) {
    match level {
        SeverityLevel::Emergency => (
            tokens.status.error.to_draw2d(),
            tokens.status.error_soft.to_draw2d(),
            COPY_STAGE_EMERGENCY,
        ),
        SeverityLevel::Warning => (
            tokens.status.warning.to_draw2d(),
            tokens.status.warning_soft.to_draw2d(),
            COPY_STAGE_WARNING,
        ),
        SeverityLevel::Watch => (
            tokens.acoustic_meter.yellow.to_draw2d(),
            tokens.status.warning_soft.to_draw2d(),
            COPY_STAGE_WATCH,
        ),
        SeverityLevel::Intact => (
            tokens.status.success.to_draw2d(),
            tokens.status.success_soft.to_draw2d(),
            COPY_STAGE_INTACT,
        ),
    }
}

fn heat_color(norm: f32, tokens: &StudioThemeTokens) -> Draw2dColor {
    if norm >= 0.80 {
        tokens.status.error.to_draw2d()
    } else if norm >= 0.55 {
        tokens.status.warning.to_draw2d()
    } else if norm >= 0.30 {
        tokens.acoustic_meter.yellow.to_draw2d()
    } else {
        tokens.acoustic_meter.green.to_draw2d()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct KilnMonitorLayout {
    root: Rect,
    header: Rect,
    tab_bar: Rect,
    kpi_row: Rect,
    shell_card: Rect,
    spectrum_card: Rect,
    footer: Rect,
}

impl KilnMonitorLayout {
    fn compute(viewport: KilnMonitorViewport, active_tab: KilnMonitorTab) -> Self {
        let width = safe_f32(viewport.width).max(880.0);
        let height = safe_f32(viewport.height).max(600.0);
        let pad = 16.0_f32;
        let gap = 12.0_f32;
        let header_h = 58.0_f32;
        let tab_h = 38.0_f32;
        let kpi_h = 74.0_f32;
        let footer_h = 28.0_f32;

        let inner_w = (width - pad * 2.0).max(640.0);
        let root = Rect::new(0.0, 0.0, width, height);
        let header = Rect::new(pad, pad, inner_w, header_h);
        let tab_bar = Rect::new(pad, header.origin.y + header_h + gap, inner_w, tab_h);
        let kpi_row = Rect::new(pad, tab_bar.origin.y + tab_h + gap, inner_w, kpi_h);
        let footer = Rect::new(pad, height - pad - footer_h, inner_w, footer_h);

        let body_y = kpi_row.origin.y + kpi_h + gap;
        let body_h = (footer.origin.y - gap - body_y).max(260.0);
        let left_ratio = match active_tab {
            KilnMonitorTab::ShellCircumferentialMap => 0.52_f32,
            KilnMonitorTab::BurnerAcousticSpectrum => 0.44_f32,
        };
        let left_w = ((inner_w - gap) * left_ratio).round().max(280.0);
        let right_w = (inner_w - gap - left_w).max(280.0);
        let right_x = pad + left_w + gap;

        let shell_card = Rect::new(pad, body_y, left_w, body_h);
        let spectrum_card = Rect::new(right_x, body_y, right_w, body_h);

        Self {
            root,
            header,
            tab_bar,
            kpi_row,
            shell_card,
            spectrum_card,
            footer,
        }
    }
}

fn push_header(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    state: &KilnSpallCombustionViewState,
    tokens: &StudioThemeTokens,
    theme: DawThemeId,
) {
    let severity = infer_severity(state);
    let (sev_color, sev_soft, default_sev_label) = severity_palette(severity, tokens);
    let sev_text = if state.severity_label_zh.trim().is_empty() {
        default_sev_label
    } else {
        state.severity_label_zh.as_str()
    };

    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [10.0; 4],
        fill: tokens.surface.card.to_draw2d(),
        stroke: tokens.border.subtle.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(rect.origin.x + 20.0, rect.origin.y + rect.size.y * 0.5),
        radius: 5.5,
        fill: sev_color,
        stroke: none_color(),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 34.0, rect.origin.y + 8.0, 380.0, 20.0),
        COPY_PANEL_TITLE,
        15.0,
        tokens.text.primary.to_draw2d(),
    ));

    let kiln_name = if state.kiln_name_zh.trim().is_empty() {
        COPY_DEFAULT_KILN_NAME
    } else {
        state.kiln_name_zh.as_str()
    };
    let subtitle = format!("{kiln_name} · {COPY_SUBTITLE}");
    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 34.0, rect.origin.y + 31.0, 440.0, 16.0),
        subtitle,
        10.5,
        tokens.text.secondary.to_draw2d(),
    ));

    let right_x = rect.origin.x + rect.size.x;
    let pill_h = 26.0_f32;
    let pill_y = rect.origin.y + (rect.size.y - pill_h) * 0.5;

    let theme_rect = Rect::new(right_x - 82.0, pill_y, 68.0, pill_h);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: theme_rect,
        radii: [6.0; 4],
        fill: tokens.surface.panel.to_draw2d(),
        stroke: tokens.border.subtle.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(theme_rect.origin.x + 12.0, pill_y + 5.0, 48.0, 16.0),
        theme_label_zh(theme),
        10.5,
        tokens.text.secondary.to_draw2d(),
    ));

    let (surge_color, surge_soft, surge_text) = if state.burner_surge_active {
        (
            tokens.status.warning.to_draw2d(),
            tokens.status.warning_soft.to_draw2d(),
            COPY_BADGE_SURGE,
        )
    } else {
        (
            tokens.status.success.to_draw2d(),
            tokens.status.success_soft.to_draw2d(),
            COPY_BADGE_STEADY,
        )
    };
    let surge_rect = Rect::new(theme_rect.origin.x - 134.0, pill_y, 124.0, pill_h);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: surge_rect,
        radii: [6.0; 4],
        fill: surge_soft,
        stroke: surge_color,
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(surge_rect.origin.x + 10.0, pill_y + 5.0, 108.0, 16.0),
        surge_text,
        10.5,
        surge_color,
    ));

    let sev_rect = Rect::new(surge_rect.origin.x - 148.0, pill_y, 138.0, pill_h);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: sev_rect,
        radii: [6.0; 4],
        fill: sev_soft,
        stroke: sev_color,
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(sev_rect.origin.x + 10.0, pill_y + 5.0, 122.0, 16.0),
        sev_text,
        10.5,
        sev_color,
    ));
}

fn push_tab_bar(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    active_tab: KilnMonitorTab,
    tokens: &StudioThemeTokens,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [8.0; 4],
        fill: tokens.surface.panel.to_draw2d(),
        stroke: tokens.border.subtle.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let tabs = [
        (KilnMonitorTab::ShellCircumferentialMap, COPY_TAB_SHELL_MAP),
        (
            KilnMonitorTab::BurnerAcousticSpectrum,
            COPY_TAB_BURNER_SPECTRUM,
        ),
    ];
    let tab_w = 188.0_f32;
    let tab_h = rect.size.y - 8.0;
    let tab_y = rect.origin.y + 4.0;

    for (idx, (tab_id, label)) in tabs.iter().enumerate() {
        let is_active = *tab_id == active_tab;
        let tab_x = rect.origin.x + 6.0 + (tab_w + 8.0) * idx as f32;
        let tab_rect = Rect::new(tab_x, tab_y, tab_w, tab_h);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: tab_rect,
            radii: [6.0; 4],
            fill: if is_active {
                tokens.accent.soft.to_draw2d()
            } else {
                tokens.surface.card.to_draw2d()
            },
            stroke: if is_active {
                tokens.accent.selection_border.to_draw2d()
            } else {
                tokens.border.divider.to_draw2d()
            },
            stroke_width: 1.0,
            opacity: 1.0,
        });
        if is_active {
            cmds.push(Draw2dCommand::Rect {
                rect: Rect::new(
                    tab_rect.origin.x + 12.0,
                    tab_rect.origin.y + tab_rect.size.y - 2.5,
                    tab_rect.size.x - 24.0,
                    2.5,
                ),
                fill: tokens.accent.primary.to_draw2d(),
                stroke: none_color(),
                stroke_width: 0.0,
                opacity: 1.0,
            });
        }
        cmds.push(Draw2dCommand::text(
            Rect::new(tab_rect.origin.x + 14.0, tab_y + 7.0, tab_w - 24.0, 16.0),
            *label,
            11.0,
            if is_active {
                tokens.accent.primary.to_draw2d()
            } else {
                tokens.text.secondary.to_draw2d()
            },
        ));
    }

    let legend_items = [
        (COPY_STAGE_INTACT, tokens.status.success.to_draw2d()),
        (COPY_STAGE_WATCH, tokens.acoustic_meter.yellow.to_draw2d()),
        (COPY_STAGE_WARNING, tokens.status.warning.to_draw2d()),
        (COPY_STAGE_EMERGENCY, tokens.status.error.to_draw2d()),
    ];
    let mut cursor_x = rect.origin.x + rect.size.x - 12.0;
    let cy = rect.origin.y + rect.size.y * 0.5;
    for (label, color) in legend_items.iter().rev() {
        let item_w = 104.0_f32;
        cursor_x -= item_w;
        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(cursor_x + 6.0, cy),
            radius: 4.0,
            fill: *color,
            stroke: none_color(),
            stroke_width: 0.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(cursor_x + 14.0, cy - 7.0, item_w - 16.0, 14.0),
            *label,
            9.5,
            tokens.text.secondary.to_draw2d(),
        ));
    }
}

fn push_kpi_row(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    state: &KilnSpallCombustionViewState,
    tokens: &StudioThemeTokens,
) {
    let gap = 12.0_f32;
    let card_w = (rect.size.x - gap * 3.0) / 4.0;

    let spall_rate = safe_f32(state.impact_rate_per_rev).max(0.0);
    let brick_ratio = clamp_unit(state.remaining_brick_ratio);
    let shell_temp = safe_f32(state.shell_peak_temp_c).max(0.0);
    let burner_rms = safe_f32(state.burner_rms_db);

    let spall_color = if spall_rate >= 8.0 {
        tokens.status.error.to_draw2d()
    } else if spall_rate >= 4.0 {
        tokens.status.warning.to_draw2d()
    } else if spall_rate >= 1.5 {
        tokens.acoustic_meter.yellow.to_draw2d()
    } else {
        tokens.status.success.to_draw2d()
    };

    let brick_color = if !state.has_telemetry() {
        tokens.text.secondary.to_draw2d()
    } else if brick_ratio <= 0.35 {
        tokens.status.error.to_draw2d()
    } else if brick_ratio <= 0.55 {
        tokens.status.warning.to_draw2d()
    } else if brick_ratio <= 0.75 {
        tokens.acoustic_meter.yellow.to_draw2d()
    } else {
        tokens.status.success.to_draw2d()
    };

    let temp_color = if shell_temp >= 420.0 {
        tokens.status.error.to_draw2d()
    } else if shell_temp >= 360.0 {
        tokens.status.warning.to_draw2d()
    } else if shell_temp >= 300.0 {
        tokens.acoustic_meter.yellow.to_draw2d()
    } else {
        tokens.lcd.primary_digits.to_draw2d()
    };

    let burner_color = if state.burner_surge_active || burner_rms >= 92.0 {
        tokens.status.warning.to_draw2d()
    } else {
        tokens.accent.primary.to_draw2d()
    };

    let cards = [
        (
            COPY_METRIC_SPALL_RATE,
            format_spall_rate(spall_rate),
            spall_color,
            (spall_rate / 12.0).clamp(0.0, 1.0),
        ),
        (
            COPY_METRIC_BRICK_RATIO,
            format_brick_ratio(brick_ratio),
            brick_color,
            brick_ratio,
        ),
        (
            COPY_METRIC_SHELL_TEMP,
            format_shell_temp_c(shell_temp),
            temp_color,
            (shell_temp / 500.0).clamp(0.0, 1.0),
        ),
        (
            COPY_METRIC_BURNER_RMS,
            format_burner_rms_db(burner_rms),
            burner_color,
            ((burner_rms - 40.0) / 80.0).clamp(0.0, 1.0),
        ),
    ];

    for (idx, (label, value, color, frac)) in cards.iter().enumerate() {
        let card = Rect::new(
            rect.origin.x + (card_w + gap) * idx as f32,
            rect.origin.y,
            card_w,
            rect.size.y,
        );
        cmds.push(Draw2dCommand::RoundedRect {
            rect: card,
            radii: [8.0; 4],
            fill: tokens.surface.card.to_draw2d(),
            stroke: tokens.border.subtle.to_draw2d(),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(
                card.origin.x + 1.0,
                card.origin.y + 10.0,
                3.5,
                card.size.y - 20.0,
            ),
            radii: [2.0; 4],
            fill: *color,
            stroke: none_color(),
            stroke_width: 0.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                card.origin.x + 14.0,
                card.origin.y + 8.0,
                card.size.x - 24.0,
                16.0,
            ),
            *label,
            10.5,
            tokens.text.secondary.to_draw2d(),
        ));
        cmds.push(Draw2dCommand::text(
            Rect::new(
                card.origin.x + 14.0,
                card.origin.y + 27.0,
                card.size.x - 24.0,
                24.0,
            ),
            value,
            16.5,
            *color,
        ));

        let bar_rect = Rect::new(
            card.origin.x + 14.0,
            card.origin.y + card.size.y - 13.0,
            card.size.x - 28.0,
            5.0,
        );
        cmds.push(Draw2dCommand::RoundedRect {
            rect: bar_rect,
            radii: [2.5; 4],
            fill: tokens.acoustic_meter.track_bg.to_draw2d(),
            stroke: none_color(),
            stroke_width: 0.0,
            opacity: 1.0,
        });
        let fill_w = (bar_rect.size.x * *frac).max(0.0);
        if fill_w >= 2.0 {
            cmds.push(Draw2dCommand::RoundedRect {
                rect: Rect::new(
                    bar_rect.origin.x,
                    bar_rect.origin.y,
                    fill_w,
                    bar_rect.size.y,
                ),
                radii: [2.5; 4],
                fill: *color,
                stroke: none_color(),
                stroke_width: 0.0,
                opacity: 0.95,
            });
        }
    }
}

fn push_empty_notice(cmds: &mut Vec<Draw2dCommand>, plot: Rect, tokens: &StudioThemeTokens) {
    let box_w = (plot.size.x - 40.0).clamp(180.0, 300.0);
    let box_h = 38.0_f32;
    let empty_rect = Rect::new(
        plot.origin.x + (plot.size.x - box_w) * 0.5,
        plot.origin.y + (plot.size.y - box_h) * 0.5,
        box_w,
        box_h,
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: empty_rect,
        radii: [6.0; 4],
        fill: tokens.surface.panel.to_draw2d(),
        stroke: tokens.border.subtle.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            empty_rect.origin.x + 14.0,
            empty_rect.origin.y + 11.0,
            empty_rect.size.x - 24.0,
            16.0,
        ),
        COPY_EMPTY_TELEMETRY,
        11.0,
        tokens.text.secondary.to_draw2d(),
    ));
}

fn push_shell_map_panel(
    cmds: &mut Vec<Draw2dCommand>,
    card: Rect,
    state: &KilnSpallCombustionViewState,
    tokens: &StudioThemeTokens,
) -> usize {
    let is_focused = state.active_tab == KilnMonitorTab::ShellCircumferentialMap;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: card,
        radii: [10.0; 4],
        fill: tokens.surface.card.to_draw2d(),
        stroke: if is_focused {
            tokens.accent.selection_border.to_draw2d()
        } else {
            tokens.border.subtle.to_draw2d()
        },
        stroke_width: if is_focused { 1.4 } else { 1.0 },
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(card.origin.x + 16.0, card.origin.y + 12.0, 240.0, 18.0),
        COPY_TAB_SHELL_MAP,
        13.0,
        tokens.text.primary.to_draw2d(),
    ));

    let zone_count = state
        .shell_zone_heat_norm
        .len()
        .min(MAX_SHELL_ZONES_RENDERED);
    let badge_rect = Rect::new(
        card.origin.x + card.size.x - 134.0,
        card.origin.y + 9.0,
        118.0,
        22.0,
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: badge_rect,
        radii: [5.0; 4],
        fill: tokens.accent.soft.to_draw2d(),
        stroke: tokens.accent.selection_border.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            badge_rect.origin.x + 10.0,
            badge_rect.origin.y + 4.0,
            102.0,
            14.0,
        ),
        format_zone_count(zone_count),
        9.5,
        tokens.accent.primary.to_draw2d(),
    ));

    let strip_h = 66.0_f32;
    let plot_h = (card.size.y - 54.0 - strip_h - 10.0).max(140.0);
    let plot = Rect::new(
        card.origin.x + 16.0,
        card.origin.y + 40.0,
        card.size.x - 32.0,
        plot_h,
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: plot,
        radii: [8.0; 4],
        fill: tokens.lcd.background.to_draw2d(),
        stroke: tokens.border.divider.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    if zone_count == 0 {
        push_empty_notice(cmds, plot, tokens);
        return 0;
    }

    let cx = plot.origin.x + plot.size.x * 0.5;
    let cy = plot.origin.y + plot.size.y * 0.5;
    let outer_r = (plot.size.x.min(plot.size.y) * 0.40).max(52.0);
    let lining_r = outer_r * 0.78;
    let inner_r = outer_r * 0.46;

    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(cx, cy),
        radius: outer_r,
        fill: none_color(),
        stroke: tokens.border.strong.to_draw2d(),
        stroke_width: 1.6,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(cx, cy),
        radius: lining_r,
        fill: none_color(),
        stroke: tokens.timeline.grid_beat.with_alpha(150).to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(cx, cy),
        radius: inner_r,
        fill: tokens.surface.panel.to_draw2d(),
        stroke: tokens.border.subtle.to_draw2d(),
        stroke_width: 1.0,
        opacity: 0.92,
    });

    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(cx - outer_r - 6.0, cy),
        end: Vec2::new(cx + outer_r + 6.0, cy),
        color: tokens.timeline.grid_bar.with_alpha(120).to_draw2d(),
        width: 0.8,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(cx, cy - outer_r - 6.0),
        end: Vec2::new(cx, cy + outer_r + 6.0),
        color: tokens.timeline.grid_bar.with_alpha(120).to_draw2d(),
        width: 0.8,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(cx - 14.0, cy - outer_r - 22.0, 32.0, 14.0),
        COPY_AXIS_TOP,
        9.5,
        tokens.text.secondary.to_draw2d(),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(cx - 14.0, cy + outer_r + 8.0, 32.0, 14.0),
        COPY_AXIS_BOTTOM,
        9.5,
        tokens.text.secondary.to_draw2d(),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(cx - outer_r - 44.0, cy - 7.0, 38.0, 14.0),
        COPY_AXIS_LEFT,
        9.5,
        tokens.text.secondary.to_draw2d(),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(cx + outer_r + 10.0, cy - 7.0, 38.0, 14.0),
        COPY_AXIS_RIGHT,
        9.5,
        tokens.text.secondary.to_draw2d(),
    ));

    let strip_rect = Rect::new(
        card.origin.x + 16.0,
        plot.origin.y + plot.size.y + 10.0,
        card.size.x - 32.0,
        strip_h,
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: strip_rect,
        radii: [6.0; 4],
        fill: tokens.surface.panel.to_draw2d(),
        stroke: tokens.border.divider.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            strip_rect.origin.x + 10.0,
            strip_rect.origin.y + 6.0,
            160.0,
            14.0,
        ),
        COPY_UNWRAPPED_STRIP_TITLE,
        9.5,
        tokens.text.secondary.to_draw2d(),
    ));

    let strip_pad = 10.0_f32;
    let strip_usable_w = (strip_rect.size.x - strip_pad * 2.0).max(60.0);
    let cell_slot = strip_usable_w / zone_count as f32;
    let cell_w = (cell_slot - 2.0).max(2.0);
    let cell_max_h = (strip_rect.size.y - 28.0).max(12.0);

    for (idx, raw_heat) in state
        .shell_zone_heat_norm
        .iter()
        .take(zone_count)
        .enumerate()
    {
        let heat = clamp_unit(*raw_heat);
        let color = heat_color(heat, tokens);
        let angle = (idx as f32 / zone_count as f32) * TAU - FRAC_PI_2;
        let cos_a = angle.cos();
        let sin_a = angle.sin();

        let r_start = inner_r + 3.0;
        let r_end = inner_r + 4.0 + (outer_r - inner_r - 6.0) * (0.28 + heat * 0.72);
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(cx + cos_a * r_start, cy + sin_a * r_start),
            end: Vec2::new(cx + cos_a * r_end, cy + sin_a * r_end),
            color,
            width: if heat >= 0.75 { 3.2 } else { 2.0 },
            opacity: 0.92,
        });

        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(cx + cos_a * outer_r, cy + sin_a * outer_r),
            radius: if heat >= 0.75 { 4.2 } else { 2.8 },
            fill: color,
            stroke: none_color(),
            stroke_width: 0.0,
            opacity: 1.0,
        });

        let cell_h = (cell_max_h * (0.18 + heat * 0.82)).max(4.0);
        let cell_x =
            strip_rect.origin.x + strip_pad + cell_slot * idx as f32 + (cell_slot - cell_w) * 0.5;
        let cell_y = strip_rect.origin.y + strip_rect.size.y - cell_h - 6.0;
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(cell_x, cell_y, cell_w, cell_h),
            radii: [1.5; 4],
            fill: color,
            stroke: none_color(),
            stroke_width: 0.0,
            opacity: 0.94,
        });
    }

    cmds.push(Draw2dCommand::text(
        Rect::new(cx - 28.0, cy - 16.0, 60.0, 14.0),
        COPY_CORE_BRICK_LABEL,
        9.5,
        tokens.text.secondary.to_draw2d(),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(cx - 32.0, cy + 1.0, 68.0, 18.0),
        format_brick_ratio(state.remaining_brick_ratio),
        13.5,
        tokens.lcd.primary_digits.to_draw2d(),
    ));

    zone_count
}

fn push_burner_spectrum_panel(
    cmds: &mut Vec<Draw2dCommand>,
    card: Rect,
    state: &KilnSpallCombustionViewState,
    tokens: &StudioThemeTokens,
) -> usize {
    let is_focused = state.active_tab == KilnMonitorTab::BurnerAcousticSpectrum;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: card,
        radii: [10.0; 4],
        fill: tokens.surface.card.to_draw2d(),
        stroke: if state.burner_surge_active {
            tokens.status.warning.to_draw2d()
        } else if is_focused {
            tokens.accent.selection_border.to_draw2d()
        } else {
            tokens.border.subtle.to_draw2d()
        },
        stroke_width: if is_focused || state.burner_surge_active {
            1.4
        } else {
            1.0
        },
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(card.origin.x + 16.0, card.origin.y + 12.0, 220.0, 18.0),
        COPY_TAB_BURNER_SPECTRUM,
        13.0,
        tokens.text.primary.to_draw2d(),
    ));

    let (badge_color, badge_soft, badge_text) = if state.burner_surge_active {
        (
            tokens.status.warning.to_draw2d(),
            tokens.status.warning_soft.to_draw2d(),
            COPY_BADGE_SURGE,
        )
    } else {
        (
            tokens.status.success.to_draw2d(),
            tokens.status.success_soft.to_draw2d(),
            COPY_BADGE_STEADY,
        )
    };
    let badge_rect = Rect::new(
        card.origin.x + card.size.x - 136.0,
        card.origin.y + 9.0,
        120.0,
        22.0,
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: badge_rect,
        radii: [5.0; 4],
        fill: badge_soft,
        stroke: badge_color,
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            badge_rect.origin.x + 10.0,
            badge_rect.origin.y + 4.0,
            104.0,
            14.0,
        ),
        badge_text,
        9.5,
        badge_color,
    ));

    let summary_h = 66.0_f32;
    let plot_h = (card.size.y - 74.0 - summary_h).max(120.0);
    let plot = Rect::new(
        card.origin.x + 16.0,
        card.origin.y + 40.0,
        card.size.x - 32.0,
        plot_h,
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: plot,
        radii: [8.0; 4],
        fill: tokens.lcd.background.to_draw2d(),
        stroke: tokens.border.divider.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    for step in 1..4_usize {
        let gy = plot.origin.y + plot.size.y * (step as f32 * 0.25);
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(plot.origin.x + 6.0, gy),
            end: Vec2::new(plot.origin.x + plot.size.x - 6.0, gy),
            color: tokens.timeline.grid_beat.with_alpha(110).to_draw2d(),
            width: 0.8,
            opacity: 1.0,
        });
    }

    let threshold_y = plot.origin.y + plot.size.y * 0.28;
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(plot.origin.x + 6.0, threshold_y),
        end: Vec2::new(plot.origin.x + plot.size.x - 6.0, threshold_y),
        color: tokens.status.warning.to_draw2d(),
        width: 1.2,
        opacity: 0.85,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            plot.origin.x + plot.size.x - 94.0,
            threshold_y - 14.0,
            88.0,
            14.0,
        ),
        COPY_SURGE_THRESHOLD_LABEL,
        9.0,
        tokens.status.warning.to_draw2d(),
    ));

    let band_y = plot.origin.y + plot.size.y + 6.0;
    let band_w = plot.size.x / 3.0;
    for (idx, band_label) in [
        COPY_BAND_LOW_SURGE,
        COPY_BAND_MAIN_FLAME,
        COPY_BAND_HIGH_NOISE,
    ]
    .iter()
    .enumerate()
    {
        cmds.push(Draw2dCommand::text(
            Rect::new(
                plot.origin.x + band_w * idx as f32 + 4.0,
                band_y,
                band_w - 8.0,
                14.0,
            ),
            *band_label,
            9.5,
            tokens.text.secondary.to_draw2d(),
        ));
    }

    let summary_rect = Rect::new(
        card.origin.x + 16.0,
        band_y + 20.0,
        card.size.x - 32.0,
        summary_h,
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: summary_rect,
        radii: [6.0; 4],
        fill: tokens.surface.panel.to_draw2d(),
        stroke: tokens.border.divider.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            summary_rect.origin.x + 12.0,
            summary_rect.origin.y + 10.0,
            180.0,
            14.0,
        ),
        COPY_STABILITY_BAR_LABEL,
        10.0,
        tokens.text.secondary.to_draw2d(),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            summary_rect.origin.x + summary_rect.size.x - 108.0,
            summary_rect.origin.y + 10.0,
            96.0,
            14.0,
        ),
        format_burner_rms_db(state.burner_rms_db),
        10.5,
        badge_color,
    ));

    let stability_track = Rect::new(
        summary_rect.origin.x + 12.0,
        summary_rect.origin.y + 34.0,
        summary_rect.size.x - 24.0,
        12.0,
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: stability_track,
        radii: [4.0; 4],
        fill: tokens.acoustic_meter.track_bg.to_draw2d(),
        stroke: tokens.border.subtle.to_draw2d(),
        stroke_width: 0.8,
        opacity: 1.0,
    });

    let bars_count = state
        .spectrum_bins_norm
        .len()
        .min(MAX_SPECTRUM_BARS_RENDERED);
    if bars_count == 0 {
        push_empty_notice(cmds, plot, tokens);
        return 0;
    }

    let stability_frac = if state.burner_surge_active {
        0.34_f32
    } else {
        (1.0 - ((safe_f32(state.burner_rms_db) - 55.0) / 60.0).clamp(0.0, 0.75)).clamp(0.25, 0.96)
    };
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(
            stability_track.origin.x + 2.0,
            stability_track.origin.y + 2.0,
            ((stability_track.size.x - 4.0) * stability_frac).max(6.0),
            stability_track.size.y - 4.0,
        ),
        radii: [3.0; 4],
        fill: badge_color,
        stroke: none_color(),
        stroke_width: 0.0,
        opacity: 0.95,
    });

    let inner_pad = 10.0_f32;
    let usable_w = (plot.size.x - inner_pad * 2.0).max(60.0);
    let slot_w = usable_w / bars_count as f32;
    let bar_w = (slot_w - 2.5).max(2.5);
    let max_bar_h = (plot.size.y - 16.0).max(18.0);

    for (idx, raw_bin) in state.spectrum_bins_norm.iter().take(bars_count).enumerate() {
        let norm = clamp_unit(*raw_bin).max(0.04);
        let bh = max_bar_h * norm;
        let bx = plot.origin.x + inner_pad + slot_w * idx as f32 + (slot_w - bar_w) * 0.5;
        let by = plot.origin.y + plot.size.y - bh - 5.0;
        let fill = if norm >= 0.78 {
            tokens.acoustic_meter.red.to_draw2d()
        } else if norm >= 0.56 {
            tokens.acoustic_meter.yellow.to_draw2d()
        } else if norm >= 0.36 {
            tokens.accent.primary.to_draw2d()
        } else {
            tokens.acoustic_meter.green.to_draw2d()
        };

        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(bx, by, bar_w, bh),
            radii: [2.0; 4],
            fill,
            stroke: none_color(),
            stroke_width: 0.0,
            opacity: 0.94,
        });

        if norm >= 0.60 {
            cmds.push(Draw2dCommand::Rect {
                rect: Rect::new(bx, by - 2.5, bar_w, 2.0),
                fill: tokens.acoustic_meter.peak_hold.to_draw2d(),
                stroke: none_color(),
                stroke_width: 0.0,
                opacity: 1.0,
            });
        }
    }

    bars_count
}

fn push_footer(cmds: &mut Vec<Draw2dCommand>, rect: Rect, tokens: &StudioThemeTokens) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [6.0; 4],
        fill: tokens.surface.panel.to_draw2d(),
        stroke: tokens.border.divider.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 12.0,
            rect.origin.y + 6.0,
            rect.size.x - 140.0,
            16.0,
        ),
        COPY_FOOTER_HINT,
        10.0,
        tokens.text.secondary.to_draw2d(),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + rect.size.x - 108.0,
            rect.origin.y + 6.0,
            96.0,
            16.0,
        ),
        COPY_BUDGET_OK,
        10.0,
        tokens.status.success.to_draw2d(),
    ));
}

#[must_use]
pub fn render_kiln_spall_combustion_view(
    state: &KilnSpallCombustionViewState,
    viewport: KilnMonitorViewport,
    theme: DawThemeId,
) -> (Vec<Draw2dCommand>, KilnMonitorRenderStats) {
    let tokens = StudioThemeTokens::for_theme(theme);
    let layout = KilnMonitorLayout::compute(viewport, state.active_tab);
    let mut commands = Vec::with_capacity(384);

    commands.push(Draw2dCommand::Rect {
        rect: layout.root,
        fill: tokens.surface.canvas.to_draw2d(),
        stroke: none_color(),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    push_header(&mut commands, layout.header, state, tokens, theme);
    push_tab_bar(&mut commands, layout.tab_bar, state.active_tab, tokens);
    push_kpi_row(&mut commands, layout.kpi_row, state, tokens);

    let zones_rendered = push_shell_map_panel(&mut commands, layout.shell_card, state, tokens);
    let spectrum_bars_rendered =
        push_burner_spectrum_panel(&mut commands, layout.spectrum_card, state, tokens);

    push_footer(&mut commands, layout.footer, tokens);

    let total_commands = commands.len();
    let stats = KilnMonitorRenderStats {
        total_commands,
        zones_rendered,
        spectrum_bars_rendered,
        within_budget: total_commands <= KILN_MONITOR_MAX_DRAW_COMMANDS,
    };

    (commands, stats)
}
