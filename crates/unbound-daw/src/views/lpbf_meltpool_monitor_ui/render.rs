use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::studio_theme::{DawThemeId, StudioThemeTokens};

use super::copy_catalog::{
    COPY_BAND_LABELS, COPY_BUDGET_COMPLIANT, COPY_FOOTER_NOTE, COPY_LEGEND_HIGH, COPY_LEGEND_LOW,
    COPY_LEGEND_MID, COPY_PAUSE_ACTIVE_HINT, COPY_RECOATER_LANE_LABEL, COPY_RESET_ACTIVE_HINT,
    COPY_SECTION_DUAL_METERS, COPY_SECTION_SCAN_HEATMAP, COPY_SPATTER_DENSITY_LABEL,
    COPY_THEME_DARK, COPY_THEME_HIGH_CONTRAST, COPY_THEME_LIGHT, COPY_THEME_WARM_ANALOG,
    COPY_THRESHOLD_LABEL, UI_COPY_CATALOG, format_layer_index, format_percent, format_ratio_value,
    format_spatter_rate,
};
use super::state::{
    LPBF_BAND_COUNT, LPBF_MONITOR_MAX_DRAW2D_OPS, LpbfMeltPoolRegimeView, LpbfMonitorRenderOutput,
    LpbfMonitorViewState, LpbfRecoaterSeverityView, MAX_SCAN_TRACKS_HEATMAP, StudioThemeKind,
    ViewportRect,
};

const METER_SEGMENTS: usize = 20;
const HEATMAP_COLS: usize = 8;
const HEATMAP_ROWS: usize = 4;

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
fn theme_label(theme: DawThemeId) -> &'static str {
    match theme {
        DawThemeId::Dark => COPY_THEME_DARK,
        DawThemeId::Light => COPY_THEME_LIGHT,
        DawThemeId::WarmAnalog => COPY_THEME_WARM_ANALOG,
        DawThemeId::HighContrast => COPY_THEME_HIGH_CONTRAST,
    }
}

fn regime_visual(
    regime: LpbfMeltPoolRegimeView,
    tokens: &StudioThemeTokens,
) -> (Draw2dColor, Draw2dColor, &'static str) {
    match regime {
        LpbfMeltPoolRegimeView::ConductionNominal => (
            tokens.status.success.to_draw2d(),
            tokens.status.success_soft.to_draw2d(),
            UI_COPY_CATALOG.regime_conduction,
        ),
        LpbfMeltPoolRegimeView::TransitionOptimal => (
            tokens.accent.primary.to_draw2d(),
            tokens.accent.soft.to_draw2d(),
            UI_COPY_CATALOG.regime_transition,
        ),
        LpbfMeltPoolRegimeView::KeyholePorosityRisk => (
            tokens.status.error.to_draw2d(),
            tokens.status.error_soft.to_draw2d(),
            UI_COPY_CATALOG.regime_keyhole_risk,
        ),
        LpbfMeltPoolRegimeView::LackOfFusionRisk => (
            tokens.status.warning.to_draw2d(),
            tokens.status.warning_soft.to_draw2d(),
            UI_COPY_CATALOG.regime_lof_risk,
        ),
        LpbfMeltPoolRegimeView::BallingInstability => (
            tokens.acoustic_meter.red.to_draw2d(),
            tokens.status.error_soft.to_draw2d(),
            UI_COPY_CATALOG.regime_balling,
        ),
    }
}

fn recoater_visual(
    severity: LpbfRecoaterSeverityView,
    tokens: &StudioThemeTokens,
) -> (Draw2dColor, Draw2dColor, &'static str, f32) {
    match severity {
        LpbfRecoaterSeverityView::Clear => (
            tokens.status.success.to_draw2d(),
            tokens.status.success_soft.to_draw2d(),
            UI_COPY_CATALOG.recoater_clear,
            0.16,
        ),
        LpbfRecoaterSeverityView::PowderShortageDrag => (
            tokens.acoustic_meter.yellow.to_draw2d(),
            tokens.status.warning_soft.to_draw2d(),
            UI_COPY_CATALOG.recoater_shortage,
            0.44,
        ),
        LpbfRecoaterSeverityView::MinorPartWarpBrush => (
            tokens.status.warning.to_draw2d(),
            tokens.status.warning_soft.to_draw2d(),
            UI_COPY_CATALOG.recoater_warp_brush,
            0.70,
        ),
        LpbfRecoaterSeverityView::SevereBladeCollision => (
            tokens.status.error.to_draw2d(),
            tokens.status.error_soft.to_draw2d(),
            UI_COPY_CATALOG.recoater_collision,
            0.96,
        ),
    }
}

fn heat_token_color(norm: f32, tokens: &StudioThemeTokens) -> Draw2dColor {
    if norm >= 0.80 {
        tokens.status.error.to_draw2d()
    } else if norm >= 0.58 {
        tokens.status.warning.to_draw2d()
    } else if norm >= 0.38 {
        tokens.acoustic_meter.yellow.to_draw2d()
    } else {
        tokens.acoustic_meter.green.to_draw2d()
    }
}

struct MonitorLayout {
    root: Rect,
    header: Rect,
    kpi_row: Rect,
    status_card: Rect,
    spatter_card: Rect,
    meters_card: Rect,
    bands_card: Rect,
    footer: Rect,
}

impl MonitorLayout {
    fn compute(viewport: ViewportRect) -> Self {
        let ox = safe_f32(viewport.x);
        let oy = safe_f32(viewport.y);
        let vw = safe_f32(viewport.width).max(640.0);
        let vh = safe_f32(viewport.height).max(420.0);

        let pad = (vw * 0.015).clamp(12.0, 22.0);
        let gap = (vw * 0.011).clamp(8.0, 14.0);
        let inner_w = (vw - pad * 2.0).max(200.0);

        let header_h = (vh * 0.088).clamp(52.0, 68.0);
        let kpi_h = (vh * 0.125).clamp(72.0, 96.0);
        let footer_h = (vh * 0.048).clamp(28.0, 38.0);

        let header_y = oy + pad;
        let kpi_y = header_y + header_h + gap;
        let body_y = kpi_y + kpi_h + gap;
        let footer_y = oy + vh - pad - footer_h;
        let body_h = (footer_y - body_y - gap).max(160.0);

        let left_w = ((inner_w - gap) * 0.57).max(160.0);
        let right_w = (inner_w - gap - left_w).max(140.0);
        let left_x = ox + pad;
        let right_x = left_x + left_w + gap;

        let status_h = ((body_h - gap) * 0.56).max(90.0);
        let spatter_h = (body_h - gap - status_h).max(62.0);

        let meters_h = ((body_h - gap) * 0.36).max(68.0);
        let bands_h = (body_h - gap - meters_h).max(84.0);

        Self {
            root: Rect::new(ox, oy, vw, vh),
            header: Rect::new(left_x, header_y, inner_w, header_h),
            kpi_row: Rect::new(left_x, kpi_y, inner_w, kpi_h),
            status_card: Rect::new(left_x, body_y, left_w, status_h),
            spatter_card: Rect::new(left_x, body_y + status_h + gap, left_w, spatter_h),
            meters_card: Rect::new(right_x, body_y, right_w, meters_h),
            bands_card: Rect::new(right_x, body_y + meters_h + gap, right_w, bands_h),
            footer: Rect::new(left_x, footer_y, inner_w, footer_h),
        }
    }
}

fn push_card(cmds: &mut Vec<Draw2dCommand>, rect: Rect, tokens: &StudioThemeTokens) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [10.0; 4],
        fill: tokens.surface.card.to_draw2d(),
        stroke: tokens.border.subtle.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });
}

fn push_header(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    state: &LpbfMonitorViewState,
    tokens: &StudioThemeTokens,
    theme: DawThemeId,
) {
    let (sev_color, sev_soft, sev_label) = regime_visual(state.regime, tokens);
    push_card(cmds, rect, tokens);

    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(rect.origin.x + 22.0, rect.origin.y + rect.size.y * 0.5),
        radius: 6.0,
        fill: sev_color,
        stroke: none_color(),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 38.0, rect.origin.y + 8.0, 420.0, 22.0),
        UI_COPY_CATALOG.panel_title,
        16.0,
        tokens.text.primary.to_draw2d(),
    ));

    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 38.0, rect.origin.y + 32.0, 460.0, 18.0),
        UI_COPY_CATALOG.panel_subtitle,
        11.5,
        tokens.text.secondary.to_draw2d(),
    ));

    let badge_h = 26.0;
    let badge_y = rect.origin.y + (rect.size.y - badge_h) * 0.5;
    let theme_w = 72.0;
    let theme_x = rect.origin.x + rect.size.x - 16.0 - theme_w;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(theme_x, badge_y, theme_w, badge_h),
        radii: [6.0; 4],
        fill: tokens.surface.panel.to_draw2d(),
        stroke: tokens.border.strong.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(theme_x + 8.0, badge_y + 5.0, theme_w - 16.0, 16.0),
        theme_label(theme),
        11.0,
        tokens.text.secondary.to_draw2d(),
    ));

    let layer_w = 104.0;
    let layer_x = theme_x - 10.0 - layer_w;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(layer_x, badge_y, layer_w, badge_h),
        radii: [6.0; 4],
        fill: tokens.lcd.background.to_draw2d(),
        stroke: tokens.border.subtle.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(layer_x + 10.0, badge_y + 5.0, layer_w - 20.0, 16.0),
        format_layer_index(state.current_layer_index),
        11.5,
        tokens.lcd.primary_digits.to_draw2d(),
    ));

    let regime_w = 128.0;
    let regime_x = layer_x - 10.0 - regime_w;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(regime_x, badge_y, regime_w, badge_h),
        radii: [6.0; 4],
        fill: sev_soft,
        stroke: sev_color,
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(regime_x + 12.0, badge_y + 5.0, regime_w - 24.0, 16.0),
        sev_label,
        11.5,
        sev_color,
    ));
}

fn push_kpi_card(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    label: &str,
    value: String,
    fill_norm: f32,
    accent: Draw2dColor,
    tokens: &StudioThemeTokens,
) {
    push_card(cmds, rect, tokens);
    cmds.push(Draw2dCommand::Rect {
        rect: Rect::new(rect.origin.x + 12.0, rect.origin.y + 10.0, 3.0, 16.0),
        fill: accent,
        stroke: none_color(),
        stroke_width: 0.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 22.0,
            rect.origin.y + 9.0,
            rect.size.x - 32.0,
            18.0,
        ),
        label,
        11.5,
        tokens.text.secondary.to_draw2d(),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 14.0,
            rect.origin.y + 30.0,
            rect.size.x - 28.0,
            28.0,
        ),
        value,
        20.0,
        tokens.text.primary.to_draw2d(),
    ));

    let bar_x = rect.origin.x + 14.0;
    let bar_y = rect.origin.y + rect.size.y - 16.0;
    let bar_w = (rect.size.x - 28.0).max(40.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(bar_x, bar_y, bar_w, 6.0),
        radii: [3.0; 4],
        fill: tokens.acoustic_meter.track_bg.to_draw2d(),
        stroke: none_color(),
        stroke_width: 0.0,
        opacity: 1.0,
    });
    let fill_w = (bar_w * clamp_unit(fill_norm)).max(4.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(bar_x, bar_y, fill_w, 6.0),
        radii: [3.0; 4],
        fill: accent,
        stroke: none_color(),
        stroke_width: 0.0,
        opacity: 1.0,
    });
}

fn push_kpi_row(
    cmds: &mut Vec<Draw2dCommand>,
    row: Rect,
    state: &LpbfMonitorViewState,
    tokens: &StudioThemeTokens,
) {
    let gap = 12.0;
    let card_w = ((row.size.x - gap * 3.0) * 0.25).max(80.0);
    let ratio = safe_f32(state.keyhole_band_ratio);
    let ratio_color = if ratio >= 0.75 {
        tokens.status.error.to_draw2d()
    } else if ratio >= 0.55 {
        tokens.status.warning.to_draw2d()
    } else {
        tokens.status.success.to_draw2d()
    };
    let spatter = safe_f32(state.spatter_burst_rate_hz);
    let spatter_norm = (spatter / 40.0).clamp(0.0, 1.0);
    let spatter_color = if spatter >= 20.0 {
        tokens.status.warning.to_draw2d()
    } else {
        tokens.accent.primary.to_draw2d()
    };
    let prob = clamp_unit(state.porosity_probability);
    let prob_color = if prob >= 0.30 {
        tokens.status.error.to_draw2d()
    } else if prob >= 0.15 {
        tokens.acoustic_meter.yellow.to_draw2d()
    } else {
        tokens.status.success.to_draw2d()
    };
    let layer_norm = ((state.current_layer_index % 500) as f32 / 500.0).clamp(0.08, 1.0);

    let r0 = Rect::new(row.origin.x, row.origin.y, card_w, row.size.y);
    let r1 = Rect::new(
        row.origin.x + (card_w + gap),
        row.origin.y,
        card_w,
        row.size.y,
    );
    let r2 = Rect::new(
        row.origin.x + (card_w + gap) * 2.0,
        row.origin.y,
        card_w,
        row.size.y,
    );
    let r3 = Rect::new(
        row.origin.x + (card_w + gap) * 3.0,
        row.origin.y,
        card_w,
        row.size.y,
    );

    push_kpi_card(
        cmds,
        r0,
        UI_COPY_CATALOG.label_keyhole_ratio,
        format_ratio_value(ratio),
        clamp_unit(ratio / 1.2),
        ratio_color,
        tokens,
    );
    push_kpi_card(
        cmds,
        r1,
        UI_COPY_CATALOG.label_spatter_rate,
        format_spatter_rate(spatter),
        spatter_norm,
        spatter_color,
        tokens,
    );
    push_kpi_card(
        cmds,
        r2,
        UI_COPY_CATALOG.label_porosity_prob,
        format_percent(prob),
        prob,
        prob_color,
        tokens,
    );
    push_kpi_card(
        cmds,
        r3,
        UI_COPY_CATALOG.label_current_layer,
        format_layer_index(state.current_layer_index),
        layer_norm,
        tokens.accent.primary.to_draw2d(),
        tokens,
    );
}

fn push_status_and_heatmap_card(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    state: &LpbfMonitorViewState,
    tokens: &StudioThemeTokens,
) -> usize {
    push_card(cmds, rect, tokens);

    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 16.0,
            rect.origin.y + 12.0,
            rect.size.x - 32.0,
            20.0,
        ),
        UI_COPY_CATALOG.section_meltpool_status,
        13.5,
        tokens.text.primary.to_draw2d(),
    ));

    let regimes = [
        (
            LpbfMeltPoolRegimeView::ConductionNominal,
            UI_COPY_CATALOG.regime_conduction,
        ),
        (
            LpbfMeltPoolRegimeView::TransitionOptimal,
            UI_COPY_CATALOG.regime_transition,
        ),
        (
            LpbfMeltPoolRegimeView::KeyholePorosityRisk,
            UI_COPY_CATALOG.regime_keyhole_risk,
        ),
        (
            LpbfMeltPoolRegimeView::LackOfFusionRisk,
            UI_COPY_CATALOG.regime_lof_risk,
        ),
        (
            LpbfMeltPoolRegimeView::BallingInstability,
            UI_COPY_CATALOG.regime_balling,
        ),
    ];

    let pill_gap = 8.0;
    let pill_area_w = (rect.size.x - 32.0).max(160.0);
    let pill_w = ((pill_area_w - pill_gap * 4.0) / 5.0).max(40.0);
    let pill_y = rect.origin.y + 40.0;
    let pill_h = 30.0;

    for (idx, (kind, label)) in regimes.iter().enumerate() {
        let active = *kind == state.regime;
        let (active_fg, active_bg, _) = regime_visual(*kind, tokens);
        let px = rect.origin.x + 16.0 + idx as f32 * (pill_w + pill_gap);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(px, pill_y, pill_w, pill_h),
            radii: [6.0; 4],
            fill: if active {
                active_bg
            } else {
                tokens.surface.panel.to_draw2d()
            },
            stroke: if active {
                active_fg
            } else {
                tokens.border.subtle.to_draw2d()
            },
            stroke_width: if active { 1.4 } else { 1.0 },
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(px + 8.0, pill_y + 7.0, (pill_w - 16.0).max(20.0), 16.0),
            *label,
            10.5,
            if active {
                active_fg
            } else {
                tokens.text.secondary.to_draw2d()
            },
        ));
    }

    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(rect.origin.x + 16.0, pill_y + pill_h + 12.0),
        end: Vec2::new(rect.origin.x + rect.size.x - 16.0, pill_y + pill_h + 12.0),
        color: tokens.border.divider.to_draw2d(),
        width: 1.0,
        opacity: 1.0,
    });

    let map_title_y = pill_y + pill_h + 20.0;
    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 16.0, map_title_y, 260.0, 18.0),
        COPY_SECTION_SCAN_HEATMAP,
        12.0,
        tokens.text.primary.to_draw2d(),
    ));

    let legend_x = rect.origin.x + rect.size.x - 216.0;
    let legend_items = [
        (tokens.acoustic_meter.green.to_draw2d(), COPY_LEGEND_LOW),
        (tokens.acoustic_meter.yellow.to_draw2d(), COPY_LEGEND_MID),
        (tokens.status.error.to_draw2d(), COPY_LEGEND_HIGH),
    ];
    for (idx, (dot_color, text)) in legend_items.iter().enumerate() {
        let lx = legend_x + idx as f32 * 68.0;
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(lx, map_title_y + 4.0, 10.0, 10.0),
            radii: [2.0; 4],
            fill: *dot_color,
            stroke: none_color(),
            stroke_width: 0.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(lx + 14.0, map_title_y + 1.0, 52.0, 16.0),
            *text,
            9.5,
            tokens.text.secondary.to_draw2d(),
        ));
    }

    let grid_x = rect.origin.x + 16.0;
    let grid_y = map_title_y + 26.0;
    let grid_w = (rect.size.x - 32.0).max(160.0);
    let grid_h = (rect.origin.y + rect.size.y - grid_y - 16.0).max(72.0);
    let cell_gap = 6.0;
    let cell_w =
        ((grid_w - cell_gap * (HEATMAP_COLS as f32 - 1.0)) / HEATMAP_COLS as f32).max(12.0);
    let cell_h =
        ((grid_h - cell_gap * (HEATMAP_ROWS as f32 - 1.0)) / HEATMAP_ROWS as f32).max(12.0);

    let mut rendered = 0usize;
    for idx in 0..MAX_SCAN_TRACKS_HEATMAP {
        let col = idx % HEATMAP_COLS;
        let row = idx / HEATMAP_COLS;
        let val = clamp_unit(state.scan_track_heat_norm[idx]);
        let cx = grid_x + col as f32 * (cell_w + cell_gap);
        let cy = grid_y + row as f32 * (cell_h + cell_gap);
        let fill = heat_token_color(val, tokens);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(cx, cy, cell_w, cell_h),
            radii: [5.0; 4],
            fill,
            stroke: if val >= 0.80 {
                tokens.accent.selection_border.to_draw2d()
            } else {
                none_color()
            },
            stroke_width: if val >= 0.80 { 1.2 } else { 0.0 },
            opacity: 0.35 + val * 0.65,
        });
        rendered += 1;
    }

    rendered
}

fn push_spatter_recoater_card(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    state: &LpbfMonitorViewState,
    tokens: &StudioThemeTokens,
) {
    push_card(cmds, rect, tokens);
    let (rec_fg, rec_bg, rec_label, severity_fill) =
        recoater_visual(state.recoater_severity, tokens);

    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 16.0, rect.origin.y + 12.0, 260.0, 20.0),
        UI_COPY_CATALOG.section_spatter_recoater,
        13.5,
        tokens.text.primary.to_draw2d(),
    ));

    let badge_w = 128.0;
    let badge_x = rect.origin.x + rect.size.x - 16.0 - badge_w;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(badge_x, rect.origin.y + 10.0, badge_w, 24.0),
        radii: [6.0; 4],
        fill: rec_bg,
        stroke: rec_fg,
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(badge_x + 10.0, rect.origin.y + 14.0, badge_w - 20.0, 16.0),
        rec_label,
        11.0,
        rec_fg,
    ));

    let lane_y = rect.origin.y + 42.0;
    let lane_w = (rect.size.x - 32.0).max(160.0);
    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 16.0, lane_y, 200.0, 16.0),
        COPY_RECOATER_LANE_LABEL,
        10.5,
        tokens.text.secondary.to_draw2d(),
    ));
    let track_y = lane_y + 20.0;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(rect.origin.x + 16.0, track_y, lane_w, 12.0),
        radii: [6.0; 4],
        fill: tokens.acoustic_meter.track_bg.to_draw2d(),
        stroke: tokens.border.subtle.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(
            rect.origin.x + 16.0,
            track_y,
            (lane_w * severity_fill).max(10.0),
            12.0,
        ),
        radii: [6.0; 4],
        fill: rec_fg,
        stroke: none_color(),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    let spark_label_y = track_y + 20.0;
    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 16.0, spark_label_y, 220.0, 16.0),
        COPY_SPATTER_DENSITY_LABEL,
        10.5,
        tokens.text.secondary.to_draw2d(),
    ));

    let btn_row_h = 34.0;
    let btn_y = rect.origin.y + rect.size.y - 12.0 - btn_row_h;
    let spark_y = spark_label_y + 18.0;
    let spark_h = (btn_y - spark_y - 12.0).max(20.0);
    let spark_count = 24usize;
    let spark_gap = 4.0;
    let spark_bar_w =
        ((lane_w - spark_gap * (spark_count as f32 - 1.0)) / spark_count as f32).max(4.0);
    let spatter_boost = (safe_f32(state.spatter_burst_rate_hz) / 40.0).clamp(0.15, 1.0);

    for idx in 0..spark_count {
        let src = state.scan_track_heat_norm[idx % MAX_SCAN_TRACKS_HEATMAP];
        let val = clamp_unit(src * 0.65 + spatter_boost * 0.35);
        let bh = (spark_h * val).max(3.0);
        let bx = rect.origin.x + 16.0 + idx as f32 * (spark_bar_w + spark_gap);
        let by = spark_y + (spark_h - bh);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(bx, by, spark_bar_w, bh),
            radii: [2.0; 4],
            fill: heat_token_color(val, tokens),
            stroke: none_color(),
            stroke_width: 0.0,
            opacity: 0.9,
        });
    }

    let btn_gap = 12.0;
    let btn_w = ((lane_w - btn_gap) * 0.5).max(100.0);
    let pause_bg = if state.pause_button_active {
        tokens.status.error_soft.to_draw2d()
    } else {
        tokens.surface.panel.to_draw2d()
    };
    let pause_stroke = if state.pause_button_active {
        tokens.status.error.to_draw2d()
    } else {
        tokens.border.strong.to_draw2d()
    };
    let pause_text = if state.pause_button_active {
        COPY_PAUSE_ACTIVE_HINT
    } else {
        UI_COPY_CATALOG.action_pause_build
    };
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(rect.origin.x + 16.0, btn_y, btn_w, btn_row_h),
        radii: [7.0; 4],
        fill: pause_bg,
        stroke: pause_stroke,
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 30.0,
            btn_y + 9.0,
            (btn_w - 28.0).max(40.0),
            16.0,
        ),
        pause_text,
        11.5,
        if state.pause_button_active {
            tokens.status.error.to_draw2d()
        } else {
            tokens.text.primary.to_draw2d()
        },
    ));

    let reset_x = rect.origin.x + 16.0 + btn_w + btn_gap;
    let reset_bg = if state.reset_peak_active {
        tokens.accent.soft.to_draw2d()
    } else {
        tokens.surface.panel.to_draw2d()
    };
    let reset_stroke = if state.reset_peak_active {
        tokens.accent.primary.to_draw2d()
    } else {
        tokens.border.strong.to_draw2d()
    };
    let reset_text = if state.reset_peak_active {
        COPY_RESET_ACTIVE_HINT
    } else {
        UI_COPY_CATALOG.action_reset_peak
    };
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(reset_x, btn_y, btn_w, btn_row_h),
        radii: [7.0; 4],
        fill: reset_bg,
        stroke: reset_stroke,
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(reset_x + 14.0, btn_y + 9.0, (btn_w - 28.0).max(40.0), 16.0),
        reset_text,
        11.5,
        if state.reset_peak_active {
            tokens.accent.primary.to_draw2d()
        } else {
            tokens.text.primary.to_draw2d()
        },
    ));
}

fn push_segmented_meter(
    cmds: &mut Vec<Draw2dCommand>,
    x: f32,
    y: f32,
    width: f32,
    label: &str,
    level_norm: f32,
    tokens: &StudioThemeTokens,
) {
    let level = clamp_unit(level_norm);
    cmds.push(Draw2dCommand::text(
        Rect::new(x, y, width - 64.0, 16.0),
        label,
        11.5,
        tokens.text.secondary.to_draw2d(),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(x + width - 56.0, y, 56.0, 16.0),
        format_percent(level),
        11.5,
        tokens.lcd.primary_digits.to_draw2d(),
    ));

    let seg_y = y + 22.0;
    let seg_h = 16.0;
    let seg_gap = 3.0;
    let seg_w =
        ((width - seg_gap * (METER_SEGMENTS as f32 - 1.0)) / METER_SEGMENTS as f32).max(4.0);
    let active_count = (level * METER_SEGMENTS as f32).round() as usize;

    for idx in 0..METER_SEGMENTS {
        let sx = x + idx as f32 * (seg_w + seg_gap);
        let lit = idx < active_count;
        let fill = if !lit {
            tokens.acoustic_meter.track_bg.to_draw2d()
        } else if idx >= 16 {
            tokens.acoustic_meter.red.to_draw2d()
        } else if idx >= 12 {
            tokens.acoustic_meter.yellow.to_draw2d()
        } else {
            tokens.acoustic_meter.green.to_draw2d()
        };
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(sx, seg_y, seg_w, seg_h),
            radii: [3.0; 4],
            fill,
            stroke: none_color(),
            stroke_width: 0.0,
            opacity: 1.0,
        });
    }
}

fn push_dual_meters_card(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    state: &LpbfMonitorViewState,
    tokens: &StudioThemeTokens,
) {
    push_card(cmds, rect, tokens);
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 16.0,
            rect.origin.y + 12.0,
            rect.size.x - 32.0,
            20.0,
        ),
        COPY_SECTION_DUAL_METERS,
        13.5,
        tokens.text.primary.to_draw2d(),
    ));

    let meter_w = (rect.size.x - 32.0).max(120.0);
    let avail = (rect.size.y - 48.0).max(80.0);
    let step = (avail * 0.5).max(44.0);
    push_segmented_meter(
        cmds,
        rect.origin.x + 16.0,
        rect.origin.y + 42.0,
        meter_w,
        UI_COPY_CATALOG.label_airborne_band,
        state.airborne_ultrasound_level_norm,
        tokens,
    );
    push_segmented_meter(
        cmds,
        rect.origin.x + 16.0,
        rect.origin.y + 42.0 + step,
        meter_w,
        UI_COPY_CATALOG.label_substrate_band,
        state.substrate_ae_level_norm,
        tokens,
    );
}

fn push_four_bands_card(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    state: &LpbfMonitorViewState,
    tokens: &StudioThemeTokens,
) -> usize {
    push_card(cmds, rect, tokens);
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 16.0,
            rect.origin.y + 12.0,
            rect.size.x - 32.0,
            20.0,
        ),
        UI_COPY_CATALOG.section_dual_channel_bands,
        13.5,
        tokens.text.primary.to_draw2d(),
    ));

    let plot_x = rect.origin.x + 20.0;
    let plot_y = rect.origin.y + 44.0;
    let plot_w = (rect.size.x - 40.0).max(120.0);
    let plot_h = (rect.size.y - 84.0).max(70.0);

    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(plot_x, plot_y, plot_w, plot_h),
        radii: [8.0; 4],
        fill: tokens.surface.panel.to_draw2d(),
        stroke: tokens.border.subtle.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    for step in 1..4 {
        let gy = plot_y + plot_h * (step as f32 * 0.25);
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(plot_x + 8.0, gy),
            end: Vec2::new(plot_x + plot_w - 8.0, gy),
            color: tokens.timeline.grid_beat.with_alpha(90).to_draw2d(),
            width: 0.8,
            opacity: 1.0,
        });
    }

    let threshold_y = plot_y + plot_h * (1.0 - 0.72);
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(plot_x + 8.0, threshold_y),
        end: Vec2::new(plot_x + plot_w - 8.0, threshold_y),
        color: tokens.status.error.with_alpha(180).to_draw2d(),
        width: 1.2,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(plot_x + 12.0, threshold_y - 16.0, 120.0, 14.0),
        COPY_THRESHOLD_LABEL,
        9.5,
        tokens.status.error.to_draw2d(),
    ));

    let bar_gap = 22.0;
    let pad_x = 24.0;
    let usable_w = (plot_w - pad_x * 2.0).max(80.0);
    let bar_w =
        ((usable_w - bar_gap * (LPBF_BAND_COUNT as f32 - 1.0)) / LPBF_BAND_COUNT as f32).max(16.0);

    let mut bands_rendered = 0usize;
    for idx in 0..LPBF_BAND_COUNT {
        let val = clamp_unit(state.band_energies_norm[idx]);
        let peak = clamp_unit(state.peak_hold_band_norm[idx]).max(val);
        let bx = plot_x + pad_x + idx as f32 * (bar_w + bar_gap);
        let inner_h = (plot_h - 18.0).max(20.0);
        let bh = (inner_h * val).max(4.0);
        let by = plot_y + plot_h - 8.0 - bh;

        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(bx, plot_y + 10.0, bar_w, inner_h),
            radii: [5.0; 4],
            fill: tokens.acoustic_meter.track_bg.to_draw2d(),
            stroke: none_color(),
            stroke_width: 0.0,
            opacity: 1.0,
        });

        let bar_color = if idx == 3 && val >= 0.72 {
            tokens.status.error.to_draw2d()
        } else if val >= 0.60 {
            tokens.status.warning.to_draw2d()
        } else if idx == 2 {
            tokens.accent.primary.to_draw2d()
        } else {
            tokens.acoustic_meter.green.to_draw2d()
        };

        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(bx, by, bar_w, bh),
            radii: [5.0; 4],
            fill: bar_color,
            stroke: none_color(),
            stroke_width: 0.0,
            opacity: 1.0,
        });

        let peak_y = plot_y + plot_h - 8.0 - inner_h * peak;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(bx - 2.0, peak_y),
            end: Vec2::new(bx + bar_w + 2.0, peak_y),
            color: tokens.acoustic_meter.peak_hold.to_draw2d(),
            width: 2.0,
            opacity: 1.0,
        });

        cmds.push(Draw2dCommand::text(
            Rect::new(bx - 4.0, plot_y + plot_h + 8.0, bar_w + 8.0, 16.0),
            COPY_BAND_LABELS[idx],
            10.5,
            tokens.text.secondary.to_draw2d(),
        ));

        bands_rendered += 1;
    }

    bands_rendered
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
        Rect::new(
            rect.origin.x + 14.0,
            rect.origin.y + (rect.size.y - 16.0) * 0.5,
            rect.size.x - 160.0,
            16.0,
        ),
        COPY_FOOTER_NOTE,
        10.5,
        tokens.text.secondary.to_draw2d(),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + rect.size.x - 118.0,
            rect.origin.y + (rect.size.y - 16.0) * 0.5,
            104.0,
            16.0,
        ),
        COPY_BUDGET_COMPLIANT,
        10.5,
        tokens.status.success.to_draw2d(),
    ));
}

#[must_use]
pub fn render_lpbf_meltpool_monitor_view(
    state: &LpbfMonitorViewState,
    viewport: ViewportRect,
    theme: StudioThemeKind,
) -> LpbfMonitorRenderOutput {
    let tokens = StudioThemeTokens::for_theme(theme);
    let layout = MonitorLayout::compute(viewport);
    let mut commands = Vec::with_capacity(320);

    commands.push(Draw2dCommand::Rect {
        rect: layout.root,
        fill: tokens.surface.canvas.to_draw2d(),
        stroke: none_color(),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    push_header(&mut commands, layout.header, state, tokens, theme);
    push_kpi_row(&mut commands, layout.kpi_row, state, tokens);
    let tracks_rendered =
        push_status_and_heatmap_card(&mut commands, layout.status_card, state, tokens);
    push_spatter_recoater_card(&mut commands, layout.spatter_card, state, tokens);
    push_dual_meters_card(&mut commands, layout.meters_card, state, tokens);
    let bands_rendered = push_four_bands_card(&mut commands, layout.bands_card, state, tokens);
    push_footer(&mut commands, layout.footer, tokens);

    let op_count = commands.len();
    LpbfMonitorRenderOutput {
        commands,
        op_count,
        within_budget: op_count <= LPBF_MONITOR_MAX_DRAW2D_OPS,
        tracks_rendered,
        bands_rendered,
    }
}
