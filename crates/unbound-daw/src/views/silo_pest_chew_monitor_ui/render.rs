use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::studio_theme::{DawThemeId, StudioThemeTokens};

use super::copy::{
    COPY_BADGE_LIGHT, COPY_BADGE_MODERATE, COPY_BADGE_PEST_FREE, COPY_BADGE_SEVERE,
    COPY_BAND_HIGH_FRACTURE, COPY_BAND_LOW_CRAWL, COPY_BAND_MID_CHEW, COPY_EMPTY_SILO_NAME,
    COPY_EMPTY_TELEMETRY, COPY_FOOTER_HINT, COPY_METRIC_DENSITY, COPY_METRIC_MOISTURE,
    COPY_METRIC_PULSE_RATE, COPY_METRIC_RADIUS, COPY_PANEL_TITLE, COPY_TAB_PROBE_GRID,
    COPY_TAB_SPECTRUM, theme_label_zh,
};
use super::state::{
    SiloPestMonitorTab, SiloPestMonitorViewState, SiloPestRenderStats, SiloPestViewport,
};

pub const SILO_PEST_MONITOR_MAX_DRAW_COMMANDS: usize = 1150;

const MAX_SPECTRUM_BARS: usize = 32;
const MAX_PROBES: usize = 32;
const PROBE_GRID_COLS: usize = 8;

fn none_color() -> Draw2dColor {
    Draw2dColor::Token(Token::NONE)
}

fn sanitize_non_negative(value: f32) -> f32 {
    if value.is_finite() {
        value.max(0.0)
    } else {
        0.0
    }
}

fn format_pulse_rate(value: f32) -> String {
    format!("{:.1} 次/分", sanitize_non_negative(value))
}

fn format_density(value: f32) -> String {
    format!("{:.1} 头/千克", sanitize_non_negative(value))
}

fn format_moisture(value: f32) -> String {
    format!("{:.1}%", sanitize_non_negative(value))
}

fn format_radius(value: f32) -> String {
    format!("{:.2} 米", sanitize_non_negative(value))
}

fn grade_visual_style(
    state: &SiloPestMonitorViewState,
    tokens: &StudioThemeTokens,
) -> (Draw2dColor, Draw2dColor, &'static str) {
    let trimmed = state.grade_label_zh.trim();
    if trimmed == COPY_BADGE_SEVERE || state.estimated_insects_per_kg >= 15.0 {
        (
            tokens.status.error.to_draw2d(),
            tokens.status.error_soft.to_draw2d(),
            COPY_BADGE_SEVERE,
        )
    } else if trimmed == COPY_BADGE_MODERATE || state.estimated_insects_per_kg >= 5.0 {
        (
            tokens.status.warning.to_draw2d(),
            tokens.status.warning_soft.to_draw2d(),
            COPY_BADGE_MODERATE,
        )
    } else if trimmed == COPY_BADGE_LIGHT || state.estimated_insects_per_kg >= 1.0 {
        (
            tokens.accent.primary.to_draw2d(),
            tokens.accent.soft.to_draw2d(),
            COPY_BADGE_LIGHT,
        )
    } else {
        (
            tokens.status.success.to_draw2d(),
            tokens.status.success_soft.to_draw2d(),
            COPY_BADGE_PEST_FREE,
        )
    }
}

struct SiloMonitorLayout {
    root: Rect,
    header: Rect,
    kpi_row: Rect,
    spectrum_card: Rect,
    probe_grid_card: Rect,
    footer: Rect,
}

impl SiloMonitorLayout {
    fn compute(viewport: SiloPestViewport) -> Self {
        let vp = viewport.sanitized();
        let pad = 16.0_f32;
        let gap = 12.0_f32;
        let content_w = (vp.width - pad * 2.0).max(608.0);
        let root = Rect::new(0.0, 0.0, vp.width, vp.height);

        let header_h = 56.0_f32;
        let kpi_h = 72.0_f32;
        let footer_h = 34.0_f32;

        let header = Rect::new(pad, pad, content_w, header_h);
        let kpi_row = Rect::new(pad, header.origin.y + header.size.y + gap, content_w, kpi_h);

        let body_top = kpi_row.origin.y + kpi_row.size.y + gap;
        let body_h = (vp.height - body_top - footer_h - pad - gap).max(240.0);
        let spectrum_h = (body_h * 0.44).max(120.0);
        let probe_h = (body_h - spectrum_h - gap).max(110.0);

        let spectrum_card = Rect::new(pad, body_top, content_w, spectrum_h);
        let probe_grid_card = Rect::new(pad, body_top + spectrum_h + gap, content_w, probe_h);
        let footer = Rect::new(pad, vp.height - pad - footer_h, content_w, footer_h);

        Self {
            root,
            header,
            kpi_row,
            spectrum_card,
            probe_grid_card,
            footer,
        }
    }
}

fn push_header(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    state: &SiloPestMonitorViewState,
    tokens: &StudioThemeTokens,
    theme: DawThemeId,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [10.0; 4],
        fill: tokens.surface.card.to_draw2d(),
        stroke: tokens.border.subtle.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let (grade_fill, grade_soft, grade_text) = grade_visual_style(state, tokens);

    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(rect.origin.x + 20.0, rect.origin.y + rect.size.y * 0.5),
        radius: 5.5,
        fill: grade_fill,
        stroke: none_color(),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 34.0, rect.origin.y + 9.0, 320.0, 20.0),
        COPY_PANEL_TITLE,
        15.0,
        tokens.text.primary.to_draw2d(),
    ));

    let subtitle = if state.silo_name_zh.trim().is_empty() {
        COPY_EMPTY_SILO_NAME
    } else {
        state.silo_name_zh.as_str()
    };
    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 34.0, rect.origin.y + 30.0, 320.0, 16.0),
        subtitle,
        10.5,
        tokens.text.secondary.to_draw2d(),
    ));

    let right_x = rect.origin.x + rect.size.x;
    let pill_h = 26.0_f32;
    let pill_y = rect.origin.y + (rect.size.y - pill_h) * 0.5;

    let theme_rect = Rect::new(right_x - 84.0, pill_y, 70.0, pill_h);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: theme_rect,
        radii: [6.0; 4],
        fill: tokens.surface.panel.to_draw2d(),
        stroke: tokens.border.subtle.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(theme_rect.origin.x + 12.0, pill_y + 5.0, 50.0, 16.0),
        theme_label_zh(theme),
        10.5,
        tokens.text.secondary.to_draw2d(),
    ));

    let badge_rect = Rect::new(theme_rect.origin.x - 116.0, pill_y, 106.0, pill_h);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: badge_rect,
        radii: [6.0; 4],
        fill: grade_soft,
        stroke: grade_fill,
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(badge_rect.origin.x + 12.0, pill_y + 5.0, 84.0, 16.0),
        grade_text,
        10.5,
        grade_fill,
    ));

    let tab2_rect = Rect::new(badge_rect.origin.x - 144.0, pill_y, 132.0, pill_h);
    let tab1_rect = Rect::new(tab2_rect.origin.x - 142.0, pill_y, 132.0, pill_h);
    let tabs = [
        (
            tab1_rect,
            COPY_TAB_SPECTRUM,
            state.active_tab == SiloPestMonitorTab::SpectrumDistribution,
        ),
        (
            tab2_rect,
            COPY_TAB_PROBE_GRID,
            state.active_tab == SiloPestMonitorTab::ProbeCoverageGrid,
        ),
    ];
    for (tab_rect, label, active) in tabs {
        cmds.push(Draw2dCommand::RoundedRect {
            rect: tab_rect,
            radii: [6.0; 4],
            fill: if active {
                tokens.accent.soft.to_draw2d()
            } else {
                tokens.surface.panel.to_draw2d()
            },
            stroke: if active {
                tokens.accent.selection_border.to_draw2d()
            } else {
                tokens.border.subtle.to_draw2d()
            },
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                tab_rect.origin.x + 12.0,
                pill_y + 5.0,
                tab_rect.size.x - 18.0,
                16.0,
            ),
            label,
            10.5,
            if active {
                tokens.accent.primary.to_draw2d()
            } else {
                tokens.text.secondary.to_draw2d()
            },
        ));
    }
}

fn push_kpi_row(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    state: &SiloPestMonitorViewState,
    tokens: &StudioThemeTokens,
) {
    let gap = 12.0_f32;
    let card_w = (rect.size.x - gap * 3.0) * 0.25;
    let pulse_color = if state.chew_pulse_rate_per_min >= 40.0 {
        tokens.status.error.to_draw2d()
    } else if state.chew_pulse_rate_per_min >= 15.0 {
        tokens.status.warning.to_draw2d()
    } else {
        tokens.lcd.primary_digits.to_draw2d()
    };
    let density_color = if state.estimated_insects_per_kg >= 15.0 {
        tokens.status.error.to_draw2d()
    } else if state.estimated_insects_per_kg >= 5.0 {
        tokens.status.warning.to_draw2d()
    } else {
        tokens.status.success.to_draw2d()
    };
    let moisture_color = if state.moisture_pct >= 14.5 {
        tokens.status.warning.to_draw2d()
    } else {
        tokens.accent.primary.to_draw2d()
    };
    let radius_color = if state.effective_radius_m < 1.5 && state.effective_radius_m > 0.0 {
        tokens.status.warning.to_draw2d()
    } else {
        tokens.lcd.primary_digits.to_draw2d()
    };

    let items = [
        (
            COPY_METRIC_PULSE_RATE,
            format_pulse_rate(state.chew_pulse_rate_per_min),
            pulse_color,
        ),
        (
            COPY_METRIC_DENSITY,
            format_density(state.estimated_insects_per_kg),
            density_color,
        ),
        (
            COPY_METRIC_MOISTURE,
            format_moisture(state.moisture_pct),
            moisture_color,
        ),
        (
            COPY_METRIC_RADIUS,
            format_radius(state.effective_radius_m),
            radius_color,
        ),
    ];

    for (idx, (label, value, color)) in items.iter().enumerate() {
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
        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(
                card.origin.x + 1.0,
                card.origin.y + 10.0,
                3.0,
                card.size.y - 20.0,
            ),
            fill: *color,
            stroke: none_color(),
            stroke_width: 0.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                card.origin.x + 14.0,
                card.origin.y + 10.0,
                card.size.x - 24.0,
                16.0,
            ),
            label,
            10.5,
            tokens.text.secondary.to_draw2d(),
        ));
        cmds.push(Draw2dCommand::text(
            Rect::new(
                card.origin.x + 14.0,
                card.origin.y + 30.0,
                card.size.x - 24.0,
                26.0,
            ),
            value,
            18.0,
            *color,
        ));
    }
}

fn push_spectrum_panel(
    cmds: &mut Vec<Draw2dCommand>,
    card: Rect,
    state: &SiloPestMonitorViewState,
    tokens: &StudioThemeTokens,
) -> usize {
    let active = state.active_tab == SiloPestMonitorTab::SpectrumDistribution;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: card,
        radii: [10.0; 4],
        fill: tokens.surface.card.to_draw2d(),
        stroke: if active {
            tokens.accent.selection_border.to_draw2d()
        } else {
            tokens.border.subtle.to_draw2d()
        },
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(card.origin.x + 16.0, card.origin.y + 10.0, 240.0, 18.0),
        COPY_TAB_SPECTRUM,
        13.0,
        tokens.text.primary.to_draw2d(),
    ));

    let plot = Rect::new(
        card.origin.x + 18.0,
        card.origin.y + 36.0,
        (card.size.x - 36.0).max(200.0),
        (card.size.y - 66.0).max(60.0),
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: plot,
        radii: [6.0; 4],
        fill: tokens.lcd.background.to_draw2d(),
        stroke: tokens.border.divider.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    for step in 1..4_usize {
        let frac = step as f32 * 0.25;
        let gy = plot.origin.y + plot.size.y * (1.0 - frac);
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(plot.origin.x, gy),
            end: Vec2::new(plot.origin.x + plot.size.x, gy),
            color: tokens.timeline.grid_beat.with_alpha(120).to_draw2d(),
            width: 0.8,
            opacity: 1.0,
        });
    }

    let warn_y = plot.origin.y + plot.size.y * 0.30;
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(plot.origin.x, warn_y),
        end: Vec2::new(plot.origin.x + plot.size.x, warn_y),
        color: tokens.status.warning.to_draw2d(),
        width: 1.0,
        opacity: 0.85,
    });

    let div_positions = [0.25_f32, 0.6875_f32];
    for pos in div_positions {
        let gx = plot.origin.x + plot.size.x * pos;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(gx, plot.origin.y),
            end: Vec2::new(gx, plot.origin.y + plot.size.y),
            color: tokens.timeline.grid_bar.with_alpha(110).to_draw2d(),
            width: 0.8,
            opacity: 1.0,
        });
    }

    let band_labels = [
        COPY_BAND_LOW_CRAWL,
        COPY_BAND_MID_CHEW,
        COPY_BAND_HIGH_FRACTURE,
    ];
    let band_centers = [0.125_f32, 0.46875_f32, 0.84375_f32];
    for (idx, center_frac) in band_centers.iter().enumerate() {
        let lx = plot.origin.x + plot.size.x * *center_frac - 36.0;
        cmds.push(Draw2dCommand::text(
            Rect::new(lx, plot.origin.y + plot.size.y + 6.0, 84.0, 16.0),
            band_labels[idx],
            10.0,
            tokens.text.secondary.to_draw2d(),
        ));
    }

    if state.spectrum_bins_norm.is_empty() {
        let empty_box = Rect::new(
            plot.origin.x + (plot.size.x - 280.0).max(0.0) * 0.5,
            plot.origin.y + (plot.size.y - 30.0).max(0.0) * 0.5,
            280.0,
            30.0,
        );
        cmds.push(Draw2dCommand::RoundedRect {
            rect: empty_box,
            radii: [6.0; 4],
            fill: tokens.surface.panel.to_draw2d(),
            stroke: tokens.border.subtle.to_draw2d(),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                empty_box.origin.x + 16.0,
                empty_box.origin.y + 7.0,
                248.0,
                16.0,
            ),
            COPY_EMPTY_TELEMETRY,
            11.0,
            tokens.text.secondary.to_draw2d(),
        ));
        return 0;
    }

    let bars_count = state.spectrum_bins_norm.len().min(MAX_SPECTRUM_BARS);
    let inner_pad = 8.0_f32;
    let inner_w = (plot.size.x - inner_pad * 2.0).max(32.0);
    let inner_h = (plot.size.y - inner_pad * 2.0).max(20.0);
    let slot_w = inner_w / bars_count as f32;
    let bar_w = (slot_w - 4.0).max(3.0);

    for (idx, raw_val) in state.spectrum_bins_norm.iter().take(bars_count).enumerate() {
        let norm = if raw_val.is_finite() {
            raw_val.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let bx = plot.origin.x + inner_pad + slot_w * idx as f32 + (slot_w - bar_w) * 0.5;
        let track_rect = Rect::new(bx, plot.origin.y + inner_pad, bar_w, inner_h);
        cmds.push(Draw2dCommand::Rect {
            rect: track_rect,
            fill: tokens.acoustic_meter.track_bg.to_draw2d(),
            stroke: none_color(),
            stroke_width: 0.0,
            opacity: 1.0,
        });

        let fill_h = (inner_h * norm).max(2.0);
        let fill_rect = Rect::new(
            bx,
            plot.origin.y + inner_pad + (inner_h - fill_h),
            bar_w,
            fill_h,
        );
        let bar_color = if norm >= 0.85 {
            tokens.acoustic_meter.clip.to_draw2d()
        } else if norm >= 0.65 {
            tokens.acoustic_meter.red.to_draw2d()
        } else if norm >= 0.40 {
            tokens.acoustic_meter.yellow.to_draw2d()
        } else {
            tokens.acoustic_meter.green.to_draw2d()
        };
        cmds.push(Draw2dCommand::Rect {
            rect: fill_rect,
            fill: bar_color,
            stroke: none_color(),
            stroke_width: 0.0,
            opacity: 1.0,
        });
    }

    bars_count
}

fn push_probe_grid_panel(
    cmds: &mut Vec<Draw2dCommand>,
    card: Rect,
    state: &SiloPestMonitorViewState,
    tokens: &StudioThemeTokens,
) -> usize {
    let active = state.active_tab == SiloPestMonitorTab::ProbeCoverageGrid;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: card,
        radii: [10.0; 4],
        fill: tokens.surface.card.to_draw2d(),
        stroke: if active {
            tokens.accent.selection_border.to_draw2d()
        } else {
            tokens.border.subtle.to_draw2d()
        },
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(card.origin.x + 16.0, card.origin.y + 10.0, 240.0, 18.0),
        COPY_TAB_PROBE_GRID,
        13.0,
        tokens.text.primary.to_draw2d(),
    ));

    let probes_slice = &state.probes[..state.probes.len().min(MAX_PROBES)];
    let alert_count = probes_slice
        .iter()
        .filter(|probe| probe.over_alert_threshold)
        .count();
    let summary = format!("探头 {} 路，告警 {} 路", probes_slice.len(), alert_count);
    cmds.push(Draw2dCommand::text(
        Rect::new(
            card.origin.x + card.size.x - 190.0,
            card.origin.y + 11.0,
            174.0,
            16.0,
        ),
        summary,
        10.5,
        if alert_count > 0 {
            tokens.status.error.to_draw2d()
        } else {
            tokens.text.secondary.to_draw2d()
        },
    ));

    let grid_area = Rect::new(
        card.origin.x + 16.0,
        card.origin.y + 36.0,
        (card.size.x - 32.0).max(200.0),
        (card.size.y - 48.0).max(60.0),
    );

    if probes_slice.is_empty() {
        let empty_box = Rect::new(
            grid_area.origin.x + (grid_area.size.x - 280.0).max(0.0) * 0.5,
            grid_area.origin.y + (grid_area.size.y - 30.0).max(0.0) * 0.5,
            280.0,
            30.0,
        );
        cmds.push(Draw2dCommand::RoundedRect {
            rect: empty_box,
            radii: [6.0; 4],
            fill: tokens.surface.panel.to_draw2d(),
            stroke: tokens.border.subtle.to_draw2d(),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                empty_box.origin.x + 16.0,
                empty_box.origin.y + 7.0,
                248.0,
                16.0,
            ),
            COPY_EMPTY_TELEMETRY,
            11.0,
            tokens.text.secondary.to_draw2d(),
        ));
        return 0;
    }

    let cols = PROBE_GRID_COLS;
    let rows = probes_slice.len().div_ceil(cols).max(1);
    let cell_gap = 8.0_f32;
    let cell_w =
        ((grid_area.size.x - cell_gap * (cols.saturating_sub(1) as f32)) / cols as f32).max(48.0);
    let cell_h =
        ((grid_area.size.y - cell_gap * (rows.saturating_sub(1) as f32)) / rows as f32).max(36.0);

    for (idx, probe) in probes_slice.iter().enumerate() {
        let col = idx % cols;
        let row = idx / cols;
        let cell = Rect::new(
            grid_area.origin.x + (cell_w + cell_gap) * col as f32,
            grid_area.origin.y + (cell_h + cell_gap) * row as f32,
            cell_w,
            cell_h,
        );

        let (dot_color, card_fill, card_stroke) = if probe.over_alert_threshold {
            (
                tokens.status.error.to_draw2d(),
                tokens.status.error_soft.to_draw2d(),
                tokens.status.error.to_draw2d(),
            )
        } else if probe.pulses_per_min >= 10.0 {
            (
                tokens.status.warning.to_draw2d(),
                tokens.status.warning_soft.to_draw2d(),
                tokens.status.warning.to_draw2d(),
            )
        } else {
            (
                tokens.status.success.to_draw2d(),
                tokens.surface.panel.to_draw2d(),
                tokens.border.subtle.to_draw2d(),
            )
        };

        cmds.push(Draw2dCommand::RoundedRect {
            rect: cell,
            radii: [6.0; 4],
            fill: card_fill,
            stroke: card_stroke,
            stroke_width: 1.0,
            opacity: 1.0,
        });

        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(cell.origin.x + 11.0, cell.origin.y + 13.0),
            radius: 3.5,
            fill: dot_color,
            stroke: none_color(),
            stroke_width: 0.0,
            opacity: 1.0,
        });

        let zone = if probe.zone_label_zh.trim().is_empty() {
            "粮堆区"
        } else {
            probe.zone_label_zh.as_str()
        };
        let header_line = format!("{}号 {}", probe.probe_id, zone);
        cmds.push(Draw2dCommand::text(
            Rect::new(
                cell.origin.x + 19.0,
                cell.origin.y + 6.0,
                (cell.size.x - 24.0).max(20.0),
                14.0,
            ),
            header_line,
            10.0,
            tokens.text.primary.to_draw2d(),
        ));

        let density_label = if probe.density_label_zh.trim().is_empty() {
            COPY_BADGE_PEST_FREE
        } else {
            probe.density_label_zh.as_str()
        };
        let metric_line = format!(
            "{:.0}次/分 · {}",
            sanitize_non_negative(probe.pulses_per_min),
            density_label
        );
        cmds.push(Draw2dCommand::text(
            Rect::new(
                cell.origin.x + 8.0,
                cell.origin.y + (cell.size.y * 0.52).max(20.0),
                (cell.size.x - 14.0).max(20.0),
                14.0,
            ),
            metric_line,
            9.5,
            if probe.over_alert_threshold {
                tokens.status.error.to_draw2d()
            } else {
                tokens.text.secondary.to_draw2d()
            },
        ));
    }

    probes_slice.len()
}

fn push_footer(cmds: &mut Vec<Draw2dCommand>, rect: Rect, tokens: &StudioThemeTokens) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [8.0; 4],
        fill: tokens.surface.panel.to_draw2d(),
        stroke: tokens.border.subtle.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 14.0, rect.origin.y + 9.0, 420.0, 16.0),
        COPY_FOOTER_HINT,
        10.0,
        tokens.text.secondary.to_draw2d(),
    ));
    let projected_total = cmds.len() + 1;
    let budget_text = format!(
        "图元预算 {}/{}",
        projected_total, SILO_PEST_MONITOR_MAX_DRAW_COMMANDS
    );
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + rect.size.x - 160.0,
            rect.origin.y + 9.0,
            146.0,
            16.0,
        ),
        budget_text,
        10.0,
        tokens.text.secondary.to_draw2d(),
    ));
}

pub fn render_silo_pest_monitor_view(
    state: &SiloPestMonitorViewState,
    viewport: SiloPestViewport,
    theme: DawThemeId,
) -> (Vec<Draw2dCommand>, SiloPestRenderStats) {
    let tokens = StudioThemeTokens::for_theme(theme);
    let layout = SiloMonitorLayout::compute(viewport);
    let mut cmds = Vec::with_capacity(280);

    cmds.push(Draw2dCommand::Rect {
        rect: layout.root,
        fill: tokens.surface.canvas.to_draw2d(),
        stroke: none_color(),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    push_header(&mut cmds, layout.header, state, &tokens, theme);
    push_kpi_row(&mut cmds, layout.kpi_row, state, &tokens);
    let spectrum_bars_rendered =
        push_spectrum_panel(&mut cmds, layout.spectrum_card, state, &tokens);
    let probes_rendered = push_probe_grid_panel(&mut cmds, layout.probe_grid_card, state, &tokens);
    push_footer(&mut cmds, layout.footer, &tokens);

    let total_commands = cmds.len();
    let stats = SiloPestRenderStats {
        total_commands,
        spectrum_bars_rendered,
        probes_rendered,
        within_budget: total_commands <= SILO_PEST_MONITOR_MAX_DRAW_COMMANDS,
    };
    (cmds, stats)
}
