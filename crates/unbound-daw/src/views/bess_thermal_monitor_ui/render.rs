use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::studio_theme::{DawThemeId, StudioThemeTokens};

use super::copy::{
    format_boiling_ratio, format_highest_risk_rack, format_kurtosis_caption, format_lead_time_sec,
    format_rack_cell_id, format_rack_count, format_risk_score_pct, format_thermal_summary,
    format_valve_pop_count, format_vent_crest, COPY_BADGE_STEADY, COPY_BADGE_VALVE_OPEN,
    COPY_BAND_BOILING_HIGH, COPY_BAND_SEPARATOR_MID, COPY_BAND_SWELLING_LOW, COPY_BAND_VALVE_WIDE,
    COPY_BOILING_THRESHOLD_LABEL, COPY_BUDGET_OK, COPY_CHEM_LFP_PRISMATIC,
    COPY_CHEM_NCM_CYLINDRICAL, COPY_CHEM_NCM_POUCH, COPY_CHEM_SODIUM_ION,
    COPY_DEFAULT_STATION_NAME, COPY_EMPTY_TELEMETRY, COPY_FOOTER_HINT, COPY_LEGEND_BOILING,
    COPY_LEGEND_NOMINAL, COPY_LEGEND_SWELLING, COPY_LEGEND_VENTING, COPY_METRIC_BOILING_RATIO,
    COPY_METRIC_LEAD_TIME, COPY_METRIC_RISK_SCORE, COPY_METRIC_VENT_CREST, COPY_PANEL_TITLE,
    COPY_RACK_MATRIX_SUBTITLE, COPY_SPECTRUM_SUBTITLE, COPY_STAGE_BOILING, COPY_STAGE_NOMINAL,
    COPY_STAGE_PROPAGATING, COPY_STAGE_SWELLING, COPY_STAGE_TIMELINE_TITLE, COPY_STAGE_VENTING,
    COPY_SUBTITLE, COPY_TAB_BOILING_SPECTRUM, COPY_TAB_RACK_MAP, COPY_THEME_DARK,
    COPY_THEME_HIGH_CONTRAST, COPY_THEME_LIGHT, COPY_THEME_WARM_ANALOG, COPY_THERMAL_SUMMARY_TITLE,
    COPY_TREND_STRIP_TITLE, COPY_VENT_THRESHOLD_LABEL,
};
use super::state::{
    BessCellChemistryDisplay, BessMonitorRenderStats, BessMonitorTab, BessMonitorViewport,
    BessThermalMonitorViewState, BessThermalStageDisplay, BESS_MONITOR_MAX_DRAW_COMMANDS,
    MAX_AE_TREND_POINTS_RENDERED, MAX_RACK_MATRIX_CELLS_RENDERED, MAX_SPECTRUM_BARS_RENDERED,
};

#[inline]
fn none_color() -> Draw2dColor {
    Draw2dColor::Token(Token::NONE)
}

#[inline]
fn safe_f32(value: f32) -> f32 {
    if value.is_finite() {
        value
    } else {
        0.0
    }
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

#[inline]
fn chemistry_label_zh(chemistry: BessCellChemistryDisplay) -> &'static str {
    match chemistry {
        BessCellChemistryDisplay::LfpPrismatic => COPY_CHEM_LFP_PRISMATIC,
        BessCellChemistryDisplay::NcmPouch => COPY_CHEM_NCM_POUCH,
        BessCellChemistryDisplay::NcmCylindrical => COPY_CHEM_NCM_CYLINDRICAL,
        BessCellChemistryDisplay::SodiumIon => COPY_CHEM_SODIUM_ION,
    }
}

fn stage_palette(
    stage: BessThermalStageDisplay,
    tokens: &StudioThemeTokens,
) -> (Draw2dColor, Draw2dColor, &'static str) {
    match stage {
        BessThermalStageDisplay::PropagatingRunawayCritical => (
            tokens.status.error.to_draw2d(),
            tokens.status.error_soft.to_draw2d(),
            COPY_STAGE_PROPAGATING,
        ),
        BessThermalStageDisplay::SafetyValveVentingAlarm => (
            tokens.status.error.to_draw2d(),
            tokens.status.error_soft.to_draw2d(),
            COPY_STAGE_VENTING,
        ),
        BessThermalStageDisplay::ElectrolyteBoilingWarning => (
            tokens.status.warning.to_draw2d(),
            tokens.status.warning_soft.to_draw2d(),
            COPY_STAGE_BOILING,
        ),
        BessThermalStageDisplay::SwellingStrainPrecursor => (
            tokens.acoustic_meter.yellow.to_draw2d(),
            tokens.status.warning_soft.to_draw2d(),
            COPY_STAGE_SWELLING,
        ),
        BessThermalStageDisplay::NominalIdle => (
            tokens.status.success.to_draw2d(),
            tokens.status.success_soft.to_draw2d(),
            COPY_STAGE_NOMINAL,
        ),
    }
}

fn risk_heat_colors(norm: f32, tokens: &StudioThemeTokens) -> (Draw2dColor, Draw2dColor) {
    if norm >= 0.80 {
        (
            tokens.status.error.to_draw2d(),
            tokens.status.error_soft.to_draw2d(),
        )
    } else if norm >= 0.58 {
        (
            tokens.status.warning.to_draw2d(),
            tokens.status.warning_soft.to_draw2d(),
        )
    } else if norm >= 0.34 {
        (
            tokens.acoustic_meter.yellow.to_draw2d(),
            tokens.status.warning_soft.to_draw2d(),
        )
    } else {
        (
            tokens.acoustic_meter.green.to_draw2d(),
            tokens.status.success_soft.to_draw2d(),
        )
    }
}

fn stage_step_index(stage: BessThermalStageDisplay) -> usize {
    match stage {
        BessThermalStageDisplay::NominalIdle => 0,
        BessThermalStageDisplay::SwellingStrainPrecursor => 1,
        BessThermalStageDisplay::ElectrolyteBoilingWarning => 2,
        BessThermalStageDisplay::SafetyValveVentingAlarm => 3,
        BessThermalStageDisplay::PropagatingRunawayCritical => 4,
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct BessMonitorLayout {
    root: Rect,
    header: Rect,
    tab_bar: Rect,
    kpi_row: Rect,
    rack_card: Rect,
    spectrum_card: Rect,
    footer: Rect,
}

impl BessMonitorLayout {
    fn compute(viewport: BessMonitorViewport, active_tab: BessMonitorTab) -> Self {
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
            BessMonitorTab::RackRiskMatrix => 0.54_f32,
            BessMonitorTab::BoilingVentSpectrum => 0.44_f32,
        };
        let left_w = ((inner_w - gap) * left_ratio).round().max(300.0);
        let right_w = (inner_w - gap - left_w).max(300.0);
        let right_x = pad + left_w + gap;

        let rack_card = Rect::new(pad, body_y, left_w, body_h);
        let spectrum_card = Rect::new(right_x, body_y, right_w, body_h);

        Self {
            root,
            header,
            tab_bar,
            kpi_row,
            rack_card,
            spectrum_card,
            footer,
        }
    }
}

fn push_header(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    state: &BessThermalMonitorViewState,
    tokens: &StudioThemeTokens,
    theme: DawThemeId,
) {
    let (stage_color, stage_soft, stage_label) = stage_palette(state.stage, tokens);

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
        fill: stage_color,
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

    let station_name = if state.station_name_zh.trim().is_empty() {
        COPY_DEFAULT_STATION_NAME
    } else {
        state.station_name_zh.as_str()
    };
    let chem_name = chemistry_label_zh(state.chemistry);
    let subtitle = format!("{station_name} · {chem_name} · {COPY_SUBTITLE}");
    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 34.0, rect.origin.y + 31.0, 560.0, 16.0),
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

    let (valve_color, valve_soft, valve_text) = if state.valve_vent_detected {
        (
            tokens.status.error.to_draw2d(),
            tokens.status.error_soft.to_draw2d(),
            COPY_BADGE_VALVE_OPEN,
        )
    } else {
        (
            tokens.status.success.to_draw2d(),
            tokens.status.success_soft.to_draw2d(),
            COPY_BADGE_STEADY,
        )
    };
    let valve_rect = Rect::new(theme_rect.origin.x - 166.0, pill_y, 156.0, pill_h);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: valve_rect,
        radii: [6.0; 4],
        fill: valve_soft,
        stroke: valve_color,
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(valve_rect.origin.x + 10.0, pill_y + 5.0, 138.0, 16.0),
        valve_text,
        10.5,
        valve_color,
    ));

    let stage_rect = Rect::new(valve_rect.origin.x - 134.0, pill_y, 124.0, pill_h);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: stage_rect,
        radii: [6.0; 4],
        fill: stage_soft,
        stroke: stage_color,
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(stage_rect.origin.x + 10.0, pill_y + 5.0, 108.0, 16.0),
        stage_label,
        10.5,
        stage_color,
    ));
}

fn push_tab_bar(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    state: &BessThermalMonitorViewState,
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
        (BessMonitorTab::RackRiskMatrix, COPY_TAB_RACK_MAP),
        (
            BessMonitorTab::BoilingVentSpectrum,
            COPY_TAB_BOILING_SPECTRUM,
        ),
    ];
    let tab_w = 176.0_f32;
    let tab_h = rect.size.y - 8.0;
    let tab_y = rect.origin.y + 4.0;

    for (idx, (tab_id, label)) in tabs.iter().enumerate() {
        let is_active = *tab_id == state.active_tab;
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
            Rect::new(tab_rect.origin.x + 14.0, tab_y + 6.0, tab_w - 24.0, 16.0),
            *label,
            11.0,
            if is_active {
                tokens.text.primary.to_draw2d()
            } else {
                tokens.text.secondary.to_draw2d()
            },
        ));
    }

    let legends = [
        (tokens.acoustic_meter.green.to_draw2d(), COPY_LEGEND_NOMINAL),
        (
            tokens.acoustic_meter.yellow.to_draw2d(),
            COPY_LEGEND_SWELLING,
        ),
        (tokens.status.warning.to_draw2d(), COPY_LEGEND_BOILING),
        (tokens.status.error.to_draw2d(), COPY_LEGEND_VENTING),
    ];
    let mut cursor_x = rect.origin.x + 382.0;
    let center_y = rect.origin.y + rect.size.y * 0.5;
    for (dot_color, label) in legends {
        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(cursor_x + 5.0, center_y),
            radius: 4.0,
            fill: dot_color,
            stroke: none_color(),
            stroke_width: 0.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(cursor_x + 14.0, center_y - 7.5, 64.0, 15.0),
            label,
            10.0,
            tokens.text.secondary.to_draw2d(),
        ));
        cursor_x += 82.0;
    }

    let right_x = rect.origin.x + rect.size.x;
    let pop_rect = Rect::new(right_x - 118.0, tab_y + 2.0, 110.0, tab_h - 4.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: pop_rect,
        radii: [5.0; 4],
        fill: if state.valve_pop_burst_count > 0 {
            tokens.status.error_soft.to_draw2d()
        } else {
            tokens.surface.card.to_draw2d()
        },
        stroke: if state.valve_pop_burst_count > 0 {
            tokens.status.error.to_draw2d()
        } else {
            tokens.border.divider.to_draw2d()
        },
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(pop_rect.origin.x + 8.0, pop_rect.origin.y + 4.0, 96.0, 15.0),
        format_valve_pop_count(state.valve_pop_burst_count),
        10.0,
        if state.valve_pop_burst_count > 0 {
            tokens.status.error.to_draw2d()
        } else {
            tokens.text.secondary.to_draw2d()
        },
    ));

    let rack_count_rect = Rect::new(pop_rect.origin.x - 108.0, tab_y + 2.0, 100.0, tab_h - 4.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: rack_count_rect,
        radii: [5.0; 4],
        fill: tokens.surface.card.to_draw2d(),
        stroke: tokens.border.divider.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rack_count_rect.origin.x + 8.0,
            rack_count_rect.origin.y + 4.0,
            88.0,
            15.0,
        ),
        format_rack_count(state.rack_cells.len().min(MAX_RACK_MATRIX_CELLS_RENDERED)),
        10.0,
        tokens.text.secondary.to_draw2d(),
    ));
}

fn push_kpi_row(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    state: &BessThermalMonitorViewState,
    tokens: &StudioThemeTokens,
) {
    let gap = 12.0_f32;
    let card_w = ((rect.size.x - gap * 3.0) * 0.25).max(150.0);

    let risk_norm = clamp_unit(safe_f32(state.risk_score_pct) / 100.0);
    let (risk_color, _) = risk_heat_colors(risk_norm, tokens);

    let boil_thresh = safe_f32(state.boiling_ratio_threshold).max(0.5);
    let boil_norm = clamp_unit(safe_f32(state.boiling_hf_ratio) / (boil_thresh * 1.5));
    let boil_color = if safe_f32(state.boiling_hf_ratio) >= boil_thresh {
        tokens.status.warning.to_draw2d()
    } else {
        tokens.accent.primary.to_draw2d()
    };

    let crest_thresh = safe_f32(state.venting_crest_threshold).max(1.0);
    let crest_norm = clamp_unit(safe_f32(state.venting_crest_factor) / (crest_thresh * 1.5));
    let crest_color = if safe_f32(state.venting_crest_factor) >= crest_thresh {
        tokens.status.error.to_draw2d()
    } else {
        tokens.status.success.to_draw2d()
    };

    let lead_norm = clamp_unit(state.estimated_lead_time_sec as f32 / 600.0);
    let lead_color = if state.estimated_lead_time_sec <= 120 && state.has_telemetry() {
        tokens.status.error.to_draw2d()
    } else if state.estimated_lead_time_sec <= 240 && state.has_telemetry() {
        tokens.status.warning.to_draw2d()
    } else {
        tokens.accent.primary.to_draw2d()
    };

    let items = [
        (
            COPY_METRIC_RISK_SCORE,
            format_risk_score_pct(state.risk_score_pct),
            stage_palette(state.stage, tokens).2.to_owned(),
            risk_norm,
            risk_color,
        ),
        (
            COPY_METRIC_BOILING_RATIO,
            format_boiling_ratio(state.boiling_hf_ratio),
            format!("{COPY_BOILING_THRESHOLD_LABEL} {:.2} 倍", boil_thresh),
            boil_norm,
            boil_color,
        ),
        (
            COPY_METRIC_VENT_CREST,
            format_vent_crest(state.venting_crest_factor),
            format_kurtosis_caption(state.kurtosis),
            crest_norm,
            crest_color,
        ),
        (
            COPY_METRIC_LEAD_TIME,
            format_lead_time_sec(state.estimated_lead_time_sec),
            format_highest_risk_rack(state.highest_risk_rack_id),
            lead_norm,
            lead_color,
        ),
    ];

    for (idx, (label, value, caption, ratio, bar_color)) in items.iter().enumerate() {
        let x = rect.origin.x + (card_w + gap) * idx as f32;
        let card = Rect::new(x, rect.origin.y, card_w, rect.size.y);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: card,
            radii: [8.0; 4],
            fill: tokens.surface.card.to_draw2d(),
            stroke: tokens.border.subtle.to_draw2d(),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(x + 12.0, card.origin.y + 8.0, card_w - 24.0, 14.0),
            *label,
            10.5,
            tokens.text.secondary.to_draw2d(),
        ));
        cmds.push(Draw2dCommand::text(
            Rect::new(x + 12.0, card.origin.y + 25.0, card_w * 0.52, 22.0),
            value.clone(),
            17.0,
            *bar_color,
        ));
        cmds.push(Draw2dCommand::text(
            Rect::new(x + card_w * 0.54, card.origin.y + 31.0, card_w * 0.42, 14.0),
            caption.clone(),
            9.5,
            tokens.text.secondary.to_draw2d(),
        ));
        let bar_bg = Rect::new(
            x + 12.0,
            card.origin.y + card.size.y - 14.0,
            card_w - 24.0,
            6.0,
        );
        cmds.push(Draw2dCommand::RoundedRect {
            rect: bar_bg,
            radii: [3.0; 4],
            fill: tokens.surface.panel.to_draw2d(),
            stroke: none_color(),
            stroke_width: 0.0,
            opacity: 1.0,
        });
        let fill_w = (bar_bg.size.x * *ratio).max(3.0).min(bar_bg.size.x);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(bar_bg.origin.x, bar_bg.origin.y, fill_w, bar_bg.size.y),
            radii: [3.0; 4],
            fill: *bar_color,
            stroke: none_color(),
            stroke_width: 0.0,
            opacity: 1.0,
        });
    }
}

fn push_empty_card_notice(cmds: &mut Vec<Draw2dCommand>, rect: Rect, tokens: &StudioThemeTokens) {
    let box_w = (rect.size.x - 48.0).min(360.0).max(200.0);
    let box_h = 64.0_f32;
    let box_x = rect.origin.x + (rect.size.x - box_w) * 0.5;
    let box_y = rect.origin.y + (rect.size.y - box_h) * 0.5;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(box_x, box_y, box_w, box_h),
        radii: [8.0; 4],
        fill: tokens.surface.panel.to_draw2d(),
        stroke: tokens.border.divider.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(box_x + 18.0, box_y + 22.0, box_w - 36.0, 20.0),
        COPY_EMPTY_TELEMETRY,
        12.0,
        tokens.text.secondary.to_draw2d(),
    ));
}

fn push_rack_matrix_card(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    state: &BessThermalMonitorViewState,
    tokens: &StudioThemeTokens,
) -> (usize, usize) {
    let border_color = if state.active_tab == BessMonitorTab::RackRiskMatrix {
        tokens.accent.selection_border.to_draw2d()
    } else {
        tokens.border.subtle.to_draw2d()
    };
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [10.0; 4],
        fill: tokens.surface.card.to_draw2d(),
        stroke: border_color,
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 14.0, rect.origin.y + 10.0, 240.0, 18.0),
        COPY_TAB_RACK_MAP,
        13.0,
        tokens.text.primary.to_draw2d(),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 14.0,
            rect.origin.y + 28.0,
            rect.size.x - 28.0,
            14.0,
        ),
        COPY_RACK_MATRIX_SUBTITLE,
        10.0,
        tokens.text.secondary.to_draw2d(),
    ));

    if !state.has_telemetry() {
        push_empty_card_notice(cmds, rect, tokens);
        return (0, 0);
    }

    let pad = 14.0_f32;
    let matrix_y = rect.origin.y + 48.0;
    let matrix_h = (rect.size.y * 0.50).max(150.0);
    let matrix_rect = Rect::new(
        rect.origin.x + pad,
        matrix_y,
        rect.size.x - pad * 2.0,
        matrix_h,
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: matrix_rect,
        radii: [8.0; 4],
        fill: tokens.surface.panel.to_draw2d(),
        stroke: tokens.border.divider.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let rack_count = state.rack_cells.len().min(MAX_RACK_MATRIX_CELLS_RENDERED);
    let cols: usize = 8;
    let rows: usize = 4;
    let inner_pad = 8.0_f32;
    let cell_gap = 6.0_f32;
    let cell_w = ((matrix_rect.size.x - inner_pad * 2.0 - cell_gap * (cols - 1) as f32)
        / cols as f32)
        .max(24.0);
    let cell_h = ((matrix_rect.size.y - inner_pad * 2.0 - cell_gap * (rows - 1) as f32)
        / rows as f32)
        .max(24.0);

    for (idx, cell) in state.rack_cells.iter().take(rack_count).enumerate() {
        let col = idx % cols;
        let row = idx / cols;
        let cx = matrix_rect.origin.x + inner_pad + (cell_w + cell_gap) * col as f32;
        let cy = matrix_rect.origin.y + inner_pad + (cell_h + cell_gap) * row as f32;
        let cell_rect = Rect::new(cx, cy, cell_w, cell_h);
        let norm = clamp_unit(cell.risk_norm);
        let (fg, bg) = risk_heat_colors(norm, tokens);
        let is_hotspot =
            cell.rack_id == state.highest_risk_rack_id && state.highest_risk_rack_id > 0;
        cmds.push(Draw2dCommand::RoundedRect {
            rect: cell_rect,
            radii: [5.0; 4],
            fill: bg,
            stroke: if is_hotspot {
                tokens.accent.selection_border.to_draw2d()
            } else {
                fg
            },
            stroke_width: if is_hotspot { 2.0 } else { 1.0 },
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(cx + 5.0, cy + 4.0, cell_w - 8.0, 12.0),
            format_rack_cell_id(cell.rack_id),
            9.0,
            tokens.text.primary.to_draw2d(),
        ));
        cmds.push(Draw2dCommand::text(
            Rect::new(cx + 5.0, cy + 18.0, cell_w - 8.0, 13.0),
            format!("{:.0}%", norm * 100.0),
            10.0,
            fg,
        ));
    }

    let trend_title_y = matrix_y + matrix_h + 10.0;
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + pad,
            trend_title_y,
            rect.size.x - pad * 2.0,
            15.0,
        ),
        COPY_TREND_STRIP_TITLE,
        11.0,
        tokens.text.secondary.to_draw2d(),
    ));

    let chart_y = trend_title_y + 18.0;
    let chart_h = (rect.origin.y + rect.size.y - pad - chart_y).max(70.0);
    let chart_rect = Rect::new(
        rect.origin.x + pad,
        chart_y,
        rect.size.x - pad * 2.0,
        chart_h,
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: chart_rect,
        radii: [8.0; 4],
        fill: tokens.surface.panel.to_draw2d(),
        stroke: tokens.border.divider.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    for grid_step in 1..4_usize {
        let gy = chart_rect.origin.y + chart_rect.size.y * (grid_step as f32 / 4.0);
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(chart_rect.origin.x + 6.0, gy),
            end: Vec2::new(chart_rect.origin.x + chart_rect.size.x - 6.0, gy),
            color: tokens.timeline.grid_bar.with_alpha(96).to_draw2d(),
            width: 0.8,
            opacity: 1.0,
        });
    }

    let thresh_y = chart_rect.origin.y + chart_rect.size.y * 0.32;
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(chart_rect.origin.x + 6.0, thresh_y),
        end: Vec2::new(chart_rect.origin.x + chart_rect.size.x - 6.0, thresh_y),
        color: tokens.status.warning.to_draw2d(),
        width: 1.2,
        opacity: 0.88,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(chart_rect.origin.x + 10.0, thresh_y - 14.0, 120.0, 13.0),
        COPY_BOILING_THRESHOLD_LABEL,
        9.5,
        tokens.status.warning.to_draw2d(),
    ));

    let trend_count = state
        .ae_rms_trend_norm
        .len()
        .min(MAX_AE_TREND_POINTS_RENDERED);
    if trend_count >= 2 {
        let plot_x = chart_rect.origin.x + 10.0;
        let plot_w = (chart_rect.size.x - 20.0).max(20.0);
        let plot_top = chart_rect.origin.y + 10.0;
        let plot_h = (chart_rect.size.y - 20.0).max(20.0);
        let step_x = plot_w / (trend_count - 1) as f32;

        let mut prev_pt: Option<Vec2> = None;
        for (idx, raw_val) in state.ae_rms_trend_norm.iter().take(trend_count).enumerate() {
            let norm = clamp_unit(*raw_val);
            let pt = Vec2::new(
                plot_x + step_x * idx as f32,
                plot_top + plot_h * (1.0 - norm),
            );
            let (seg_color, _) = risk_heat_colors(norm, tokens);
            if let Some(prev) = prev_pt {
                cmds.push(Draw2dCommand::Line {
                    start: prev,
                    end: pt,
                    color: seg_color,
                    width: 2.0,
                    opacity: 0.95,
                });
            }
            if idx % 4 == 0 || idx + 1 == trend_count {
                cmds.push(Draw2dCommand::Circle {
                    center: pt,
                    radius: 2.6,
                    fill: seg_color,
                    stroke: none_color(),
                    stroke_width: 0.0,
                    opacity: 1.0,
                });
            }
            prev_pt = Some(pt);
        }
    }

    (rack_count, trend_count)
}

fn push_spectrum_and_stage_card(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    state: &BessThermalMonitorViewState,
    tokens: &StudioThemeTokens,
) -> usize {
    let border_color = if state.active_tab == BessMonitorTab::BoilingVentSpectrum {
        tokens.accent.selection_border.to_draw2d()
    } else {
        tokens.border.subtle.to_draw2d()
    };
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [10.0; 4],
        fill: tokens.surface.card.to_draw2d(),
        stroke: border_color,
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 14.0, rect.origin.y + 10.0, 260.0, 18.0),
        COPY_TAB_BOILING_SPECTRUM,
        13.0,
        tokens.text.primary.to_draw2d(),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 14.0,
            rect.origin.y + 28.0,
            rect.size.x - 28.0,
            14.0,
        ),
        COPY_SPECTRUM_SUBTITLE,
        10.0,
        tokens.text.secondary.to_draw2d(),
    ));

    if !state.has_telemetry() {
        push_empty_card_notice(cmds, rect, tokens);
        return 0;
    }

    let pad = 14.0_f32;
    let spec_y = rect.origin.y + 48.0;
    let spec_h = (rect.size.y * 0.50).max(150.0);
    let spec_rect = Rect::new(rect.origin.x + pad, spec_y, rect.size.x - pad * 2.0, spec_h);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: spec_rect,
        radii: [8.0; 4],
        fill: tokens.surface.panel.to_draw2d(),
        stroke: tokens.border.divider.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    for grid_step in 1..4_usize {
        let gy = spec_rect.origin.y + (spec_rect.size.y - 24.0) * (grid_step as f32 / 4.0);
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(spec_rect.origin.x + 6.0, gy),
            end: Vec2::new(spec_rect.origin.x + spec_rect.size.x - 6.0, gy),
            color: tokens.timeline.grid_bar.with_alpha(96).to_draw2d(),
            width: 0.8,
            opacity: 1.0,
        });
    }

    let vent_line_y = spec_rect.origin.y + (spec_rect.size.y - 24.0) * 0.25;
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(spec_rect.origin.x + 6.0, vent_line_y),
        end: Vec2::new(spec_rect.origin.x + spec_rect.size.x - 6.0, vent_line_y),
        color: tokens.status.error.to_draw2d(),
        width: 1.2,
        opacity: 0.85,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(spec_rect.origin.x + 10.0, vent_line_y - 14.0, 140.0, 13.0),
        COPY_VENT_THRESHOLD_LABEL,
        9.5,
        tokens.status.error.to_draw2d(),
    ));

    let bar_count = state
        .spectrum_bins_norm
        .len()
        .min(MAX_SPECTRUM_BARS_RENDERED);
    if bar_count > 0 {
        let plot_x = spec_rect.origin.x + 10.0;
        let plot_w = (spec_rect.size.x - 20.0).max(20.0);
        let plot_bottom = spec_rect.origin.y + spec_rect.size.y - 24.0;
        let plot_h = (spec_rect.size.y - 36.0).max(30.0);
        let slot_w = plot_w / bar_count as f32;
        let bar_w = (slot_w - 2.0).max(2.0);

        for (idx, raw_val) in state.spectrum_bins_norm.iter().take(bar_count).enumerate() {
            let norm = clamp_unit(*raw_val);
            let h = (plot_h * norm).max(3.0);
            let x = plot_x + slot_w * idx as f32 + 1.0;
            let y = plot_bottom - h;
            let (bar_color, _) = risk_heat_colors(norm, tokens);
            cmds.push(Draw2dCommand::RoundedRect {
                rect: Rect::new(x, y, bar_w, h),
                radii: [2.0, 2.0, 0.0, 0.0],
                fill: bar_color,
                stroke: none_color(),
                stroke_width: 0.0,
                opacity: 0.92,
            });
        }
    }

    let band_labels = [
        COPY_BAND_SWELLING_LOW,
        COPY_BAND_SEPARATOR_MID,
        COPY_BAND_BOILING_HIGH,
        COPY_BAND_VALVE_WIDE,
    ];
    let band_w = (spec_rect.size.x - 16.0) * 0.25;
    for (idx, label) in band_labels.iter().enumerate() {
        cmds.push(Draw2dCommand::text(
            Rect::new(
                spec_rect.origin.x + 8.0 + band_w * idx as f32,
                spec_rect.origin.y + spec_rect.size.y - 18.0,
                band_w - 4.0,
                13.0,
            ),
            *label,
            9.0,
            tokens.text.secondary.to_draw2d(),
        ));
    }

    let stage_title_y = spec_y + spec_h + 10.0;
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + pad,
            stage_title_y,
            rect.size.x - pad * 2.0,
            15.0,
        ),
        COPY_STAGE_TIMELINE_TITLE,
        11.0,
        tokens.text.secondary.to_draw2d(),
    ));

    let stages = [
        (
            BessThermalStageDisplay::SwellingStrainPrecursor,
            COPY_STAGE_SWELLING,
        ),
        (
            BessThermalStageDisplay::ElectrolyteBoilingWarning,
            COPY_STAGE_BOILING,
        ),
        (
            BessThermalStageDisplay::SafetyValveVentingAlarm,
            COPY_STAGE_VENTING,
        ),
        (
            BessThermalStageDisplay::PropagatingRunawayCritical,
            COPY_STAGE_PROPAGATING,
        ),
    ];
    let active_idx = stage_step_index(state.stage);
    let step_gap = 8.0_f32;
    let step_w = ((rect.size.x - pad * 2.0 - step_gap * 3.0) * 0.25).max(60.0);
    let step_y = stage_title_y + 18.0;
    let step_h = 46.0_f32;

    for (idx, (step_stage, label)) in stages.iter().enumerate() {
        let sx = rect.origin.x + pad + (step_w + step_gap) * idx as f32;
        let step_rect = Rect::new(sx, step_y, step_w, step_h);
        let reached = active_idx >= idx + 1;
        let is_current = active_idx == idx + 1;
        let (fg, bg, _) = stage_palette(*step_stage, tokens);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: step_rect,
            radii: [6.0; 4],
            fill: if reached {
                bg
            } else {
                tokens.surface.panel.to_draw2d()
            },
            stroke: if is_current {
                fg
            } else {
                tokens.border.divider.to_draw2d()
            },
            stroke_width: if is_current { 1.6 } else { 1.0 },
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(sx + 12.0, step_y + 15.0),
            radius: 3.5,
            fill: if reached {
                fg
            } else {
                tokens.text.secondary.to_draw2d()
            },
            stroke: none_color(),
            stroke_width: 0.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(sx + 20.0, step_y + 8.0, step_w - 24.0, 14.0),
            format!("阶段 {}", idx + 1),
            9.0,
            tokens.text.secondary.to_draw2d(),
        ));
        cmds.push(Draw2dCommand::text(
            Rect::new(sx + 8.0, step_y + 24.0, step_w - 14.0, 15.0),
            *label,
            10.0,
            if reached {
                fg
            } else {
                tokens.text.secondary.to_draw2d()
            },
        ));
    }

    let summary_y = step_y + step_h + 10.0;
    let summary_h = (rect.origin.y + rect.size.y - pad - summary_y).max(36.0);
    let summary_rect = Rect::new(
        rect.origin.x + pad,
        summary_y,
        rect.size.x - pad * 2.0,
        summary_h,
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: summary_rect,
        radii: [7.0; 4],
        fill: tokens.surface.panel.to_draw2d(),
        stroke: tokens.border.divider.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            summary_rect.origin.x + 12.0,
            summary_rect.origin.y + 6.0,
            220.0,
            14.0,
        ),
        COPY_THERMAL_SUMMARY_TITLE,
        9.5,
        tokens.text.secondary.to_draw2d(),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            summary_rect.origin.x + 12.0,
            summary_rect.origin.y + 21.0,
            summary_rect.size.x - 24.0,
            15.0,
        ),
        format_thermal_summary(
            state.highest_risk_rack_id,
            state.peak_temp_c,
            state.temp_rise_c_per_min,
        ),
        10.5,
        tokens.text.primary.to_draw2d(),
    ));

    bar_count
}

fn push_footer(cmds: &mut Vec<Draw2dCommand>, rect: Rect, tokens: &StudioThemeTokens) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [6.0; 4],
        fill: tokens.surface.panel.to_draw2d(),
        stroke: tokens.border.subtle.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 12.0,
            rect.origin.y + 6.0,
            rect.size.x - 140.0,
            15.0,
        ),
        COPY_FOOTER_HINT,
        10.0,
        tokens.text.secondary.to_draw2d(),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + rect.size.x - 98.0,
            rect.origin.y + 6.0,
            88.0,
            15.0,
        ),
        COPY_BUDGET_OK,
        10.0,
        tokens.status.success.to_draw2d(),
    ));
}

#[must_use]
pub fn render_bess_thermal_monitor_view(
    state: &BessThermalMonitorViewState,
    viewport: BessMonitorViewport,
    theme: DawThemeId,
) -> (Vec<Draw2dCommand>, BessMonitorRenderStats) {
    let tokens = StudioThemeTokens::for_theme(theme);
    let layout = BessMonitorLayout::compute(viewport, state.active_tab);
    let mut cmds = Vec::with_capacity(512);

    cmds.push(Draw2dCommand::Rect {
        rect: layout.root,
        fill: tokens.surface.canvas.to_draw2d(),
        stroke: none_color(),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    push_header(&mut cmds, layout.header, state, &tokens, theme);
    push_tab_bar(&mut cmds, layout.tab_bar, state, &tokens);
    push_kpi_row(&mut cmds, layout.kpi_row, state, &tokens);

    let (rack_cells_rendered, trend_points_rendered) =
        push_rack_matrix_card(&mut cmds, layout.rack_card, state, &tokens);
    let spectrum_bars_rendered =
        push_spectrum_and_stage_card(&mut cmds, layout.spectrum_card, state, &tokens);

    push_footer(&mut cmds, layout.footer, &tokens);

    let total_commands = cmds.len();
    let stats = BessMonitorRenderStats {
        total_commands,
        rack_cells_rendered,
        trend_points_rendered,
        spectrum_bars_rendered,
        within_budget: total_commands <= BESS_MONITOR_MAX_DRAW_COMMANDS,
    };
    (cmds, stats)
}
