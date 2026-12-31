use crate::views::studio_theme::{DawThemeId, StudioThemeTokens};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use super::copy::{
    COPY_ACTION_NEXT_SITE, COPY_ACTION_RESET, COPY_ACTIVE_EVENTS_LABEL, COPY_ANTHROPHONY_RANGE,
    COPY_BAND_ANTHROPHONY, COPY_BAND_BIOPHONY, COPY_BAND_SECTION_TITLE, COPY_BIOPHONY_RANGE,
    COPY_DEFAULT_SITE, COPY_DROPPED_EVENTS_LABEL, COPY_EMPTY_TIMELINE, COPY_FOOTER_HINT,
    COPY_HEALTH_LABEL, COPY_METRIC_ACI, COPY_METRIC_ADI, COPY_METRIC_BI, COPY_METRIC_ENTROPY,
    COPY_METRIC_NDSI, COPY_MODE_BAND_BALANCE, COPY_MODE_OVERVIEW, COPY_MODE_TIMELINE,
    COPY_NDSI_SCALE_TITLE, COPY_RANGE_ACI, COPY_RANGE_ADI, COPY_RANGE_BI, COPY_RANGE_ENTROPY,
    COPY_RANGE_NDSI, COPY_SITE_PREFIX, COPY_STATUS_HEALTHY, COPY_STATUS_HIGH, COPY_STATUS_MODERATE,
    COPY_STATUS_PRISTINE, COPY_SUBTITLE, COPY_TIMELINE_SECTION_TITLE, COPY_TITLE,
};
use super::state::{
    BIOACOUSTIC_SOUNDSCAPE_MAX_DRAW_COMMANDS, BioacousticSoundscapeViewState,
    MAX_VISIBLE_TIMELINE_MARKERS, SoundscapeHealthBand, SoundscapePanelMode, SoundscapeRenderStats,
    SoundscapeViewport, classify_health_band,
};

const OUTER_PAD: f32 = 16.0;
const TOP_BAR_H: f32 = 64.0;
const MODE_BAR_H: f32 = 40.0;
const KPI_ROW_H: f32 = 112.0;
const FOOTER_H: f32 = 58.0;
const GAP: f32 = 12.0;
const DB_MIN: f32 = -90.0;
const DB_MAX: f32 = 0.0;

fn clamped_rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::new(x, y, w.max(0.0), h.max(0.0))
}

fn none_color() -> Draw2dColor {
    Draw2dColor::Token(Token::NONE)
}

fn normalize(value: f32, min: f32, max: f32) -> f32 {
    if !value.is_finite() || max <= min {
        return 0.0;
    }
    ((value - min) / (max - min)).clamp(0.0, 1.0)
}

fn push_card(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    radius: f32,
    fill: Draw2dColor,
    stroke: Draw2dColor,
    stroke_width: f32,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [radius; 4],
        fill,
        stroke,
        stroke_width,
        opacity: 1.0,
    });
}

fn push_line(
    cmds: &mut Vec<Draw2dCommand>,
    start: Vec2,
    end: Vec2,
    color: Draw2dColor,
    width: f32,
) {
    cmds.push(Draw2dCommand::Line {
        start,
        end,
        color,
        width,
        opacity: 1.0,
    });
}

fn health_meta(
    band: SoundscapeHealthBand,
    tokens: &StudioThemeTokens,
) -> (&'static str, Draw2dColor, Draw2dColor) {
    match band {
        SoundscapeHealthBand::Pristine => (
            COPY_STATUS_PRISTINE,
            tokens.status.success.to_draw2d(),
            tokens.status.success_soft.to_draw2d(),
        ),
        SoundscapeHealthBand::Healthy => (
            COPY_STATUS_HEALTHY,
            tokens.accent.primary.to_draw2d(),
            tokens.accent.soft.to_draw2d(),
        ),
        SoundscapeHealthBand::ModerateDisturbance => (
            COPY_STATUS_MODERATE,
            tokens.status.warning.to_draw2d(),
            tokens.status.warning_soft.to_draw2d(),
        ),
        SoundscapeHealthBand::HighDisturbance => (
            COPY_STATUS_HIGH,
            tokens.status.error.to_draw2d(),
            tokens.status.error_soft.to_draw2d(),
        ),
    }
}

fn render_top_bar(
    cmds: &mut Vec<Draw2dCommand>,
    state: &BioacousticSoundscapeViewState,
    tokens: &StudioThemeTokens,
    band: SoundscapeHealthBand,
    x: f32,
    y: f32,
    w: f32,
) {
    push_card(
        cmds,
        clamped_rect(x, y, w, TOP_BAR_H),
        8.0,
        tokens.surface.card.to_draw2d(),
        tokens.border.subtle.to_draw2d(),
        1.0,
    );

    let (status_label, status_color, status_soft) = health_meta(band, tokens);
    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(x + 22.0, y + TOP_BAR_H * 0.5),
        radius: 6.0,
        fill: status_color,
        stroke: none_color(),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        clamped_rect(x + 38.0, y + 12.0, (w * 0.45).max(160.0), 22.0),
        COPY_TITLE,
        16.0,
        tokens.text.primary.to_draw2d(),
    ));

    cmds.push(Draw2dCommand::text(
        clamped_rect(x + 38.0, y + 36.0, (w * 0.48).max(180.0), 18.0),
        COPY_SUBTITLE,
        12.0,
        tokens.text.secondary.to_draw2d(),
    ));

    let badge_w = 132.0;
    let badge_h = 30.0;
    let badge_x = x + w - badge_w - 14.0;
    let badge_y = y + (TOP_BAR_H - badge_h) * 0.5;
    push_card(
        cmds,
        clamped_rect(badge_x, badge_y, badge_w, badge_h),
        6.0,
        status_soft,
        status_color,
        1.0,
    );
    cmds.push(Draw2dCommand::text(
        clamped_rect(badge_x + 10.0, badge_y + 7.0, badge_w - 20.0, 18.0),
        status_label,
        12.0,
        status_color,
    ));

    let site_w = 240.0;
    let site_x = badge_x - site_w - 10.0;
    push_card(
        cmds,
        clamped_rect(site_x, badge_y, site_w, badge_h),
        6.0,
        tokens.lcd.background.to_draw2d(),
        tokens.lcd.border.to_draw2d(),
        1.0,
    );
    let site_text = match state.selected_site_id.as_deref() {
        Some(site_id) if !site_id.trim().is_empty() => format!("{COPY_SITE_PREFIX}: {site_id}"),
        _ => COPY_DEFAULT_SITE.to_string(),
    };
    cmds.push(Draw2dCommand::text(
        clamped_rect(site_x + 10.0, badge_y + 7.0, site_w - 20.0, 18.0),
        &site_text,
        12.0,
        tokens.lcd.primary_digits.to_draw2d(),
    ));
}

fn render_mode_bar(
    cmds: &mut Vec<Draw2dCommand>,
    state: &BioacousticSoundscapeViewState,
    tokens: &StudioThemeTokens,
    x: f32,
    y: f32,
    w: f32,
) {
    push_card(
        cmds,
        clamped_rect(x, y, w, MODE_BAR_H),
        8.0,
        tokens.surface.panel.to_draw2d(),
        tokens.border.subtle.to_draw2d(),
        1.0,
    );

    let tabs = [
        (SoundscapePanelMode::Overview, COPY_MODE_OVERVIEW),
        (SoundscapePanelMode::Timeline, COPY_MODE_TIMELINE),
        (SoundscapePanelMode::BandBalance, COPY_MODE_BAND_BALANCE),
    ];
    let mut tx = x + 8.0;
    for (mode, label) in tabs {
        let active = state.mode == mode;
        let tw = 136.0;
        let fill = if active {
            tokens.accent.selection_fill.to_draw2d()
        } else {
            none_color()
        };
        let stroke = if active {
            tokens.accent.selection_border.to_draw2d()
        } else {
            none_color()
        };
        let text_color = if active {
            tokens.text.primary.to_draw2d()
        } else {
            tokens.text.secondary.to_draw2d()
        };
        push_card(
            cmds,
            clamped_rect(tx, y + 6.0, tw, MODE_BAR_H - 12.0),
            6.0,
            fill,
            stroke,
            1.0,
        );
        cmds.push(Draw2dCommand::text(
            clamped_rect(tx + 12.0, y + 12.0, tw - 24.0, 18.0),
            label,
            12.0,
            text_color,
        ));
        tx += tw + 8.0;
    }

    let action_w = 112.0;
    let reset_x = x + w - action_w - 8.0;
    push_card(
        cmds,
        clamped_rect(reset_x, y + 6.0, action_w, MODE_BAR_H - 12.0),
        6.0,
        tokens.surface.card.to_draw2d(),
        tokens.border.control_border.to_draw2d(),
        1.0,
    );
    cmds.push(Draw2dCommand::text(
        clamped_rect(reset_x + 12.0, y + 12.0, action_w - 24.0, 18.0),
        COPY_ACTION_RESET,
        12.0,
        tokens.text.primary.to_draw2d(),
    ));

    let next_w = 118.0;
    let next_x = reset_x - next_w - 8.0;
    push_card(
        cmds,
        clamped_rect(next_x, y + 6.0, next_w, MODE_BAR_H - 12.0),
        6.0,
        tokens.surface.card.to_draw2d(),
        tokens.border.control_border.to_draw2d(),
        1.0,
    );
    cmds.push(Draw2dCommand::text(
        clamped_rect(next_x + 12.0, y + 12.0, next_w - 24.0, 18.0),
        COPY_ACTION_NEXT_SITE,
        12.0,
        tokens.text.primary.to_draw2d(),
    ));
}

struct KpiSpec<'a> {
    label: &'a str,
    value_text: String,
    range_hint: &'a str,
    ratio: f32,
    bar_color: Draw2dColor,
}

fn render_kpi_row(
    cmds: &mut Vec<Draw2dCommand>,
    state: &BioacousticSoundscapeViewState,
    tokens: &StudioThemeTokens,
    x: f32,
    y: f32,
    w: f32,
) {
    let cards = [
        KpiSpec {
            label: COPY_METRIC_ACI,
            value_text: format!("{:.1}", state.aci_value),
            range_hint: COPY_RANGE_ACI,
            ratio: normalize(state.aci_value, 0.0, 1000.0),
            bar_color: tokens.tracks[0].fill_draw2d(),
        },
        KpiSpec {
            label: COPY_METRIC_ADI,
            value_text: format!("{:.2}", state.adi_shannon),
            range_hint: COPY_RANGE_ADI,
            ratio: normalize(state.adi_shannon, 0.0, 3.0),
            bar_color: tokens.status.success.to_draw2d(),
        },
        KpiSpec {
            label: COPY_METRIC_NDSI,
            value_text: format!("{:+.2}", state.ndsi_value),
            range_hint: COPY_RANGE_NDSI,
            ratio: normalize(state.ndsi_value, -1.0, 1.0),
            bar_color: tokens.accent.primary.to_draw2d(),
        },
        KpiSpec {
            label: COPY_METRIC_BI,
            value_text: format!("{:.1}", state.biophony_index),
            range_hint: COPY_RANGE_BI,
            ratio: normalize(state.biophony_index, 0.0, 50.0),
            bar_color: tokens.status.warning.to_draw2d(),
        },
        KpiSpec {
            label: COPY_METRIC_ENTROPY,
            value_text: format!("{:.2}", state.spectral_entropy_norm),
            range_hint: COPY_RANGE_ENTROPY,
            ratio: normalize(state.spectral_entropy_norm, 0.0, 1.0),
            bar_color: tokens.tracks[2].fill_draw2d(),
        },
    ];

    let count = cards.len() as f32;
    let card_w = (w - GAP * (count - 1.0)) / count;
    for (idx, spec) in cards.iter().enumerate() {
        let cx = x + idx as f32 * (card_w + GAP);
        push_card(
            cmds,
            clamped_rect(cx, y, card_w, KPI_ROW_H),
            8.0,
            tokens.surface.card.to_draw2d(),
            tokens.border.subtle.to_draw2d(),
            1.0,
        );
        cmds.push(Draw2dCommand::text(
            clamped_rect(cx + 12.0, y + 12.0, card_w - 24.0, 18.0),
            spec.label,
            12.0,
            tokens.text.secondary.to_draw2d(),
        ));
        cmds.push(Draw2dCommand::text(
            clamped_rect(cx + 12.0, y + 36.0, card_w - 24.0, 30.0),
            &spec.value_text,
            24.0,
            tokens.lcd.primary_digits.to_draw2d(),
        ));
        cmds.push(Draw2dCommand::text(
            clamped_rect(cx + 12.0, y + 68.0, card_w - 24.0, 16.0),
            spec.range_hint,
            11.0,
            tokens.text.disabled.to_draw2d(),
        ));
        let bar_x = cx + 12.0;
        let bar_y = y + 90.0;
        let bar_w = (card_w - 24.0).max(20.0);
        push_card(
            cmds,
            clamped_rect(bar_x, bar_y, bar_w, 8.0),
            4.0,
            tokens.acoustic_meter.track_bg.to_draw2d(),
            none_color(),
            0.0,
        );
        push_card(
            cmds,
            clamped_rect(bar_x, bar_y, (bar_w * spec.ratio).max(4.0), 8.0),
            4.0,
            spec.bar_color,
            none_color(),
            0.0,
        );
    }
}

fn render_band_panel(
    cmds: &mut Vec<Draw2dCommand>,
    state: &BioacousticSoundscapeViewState,
    tokens: &StudioThemeTokens,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
) {
    push_card(
        cmds,
        clamped_rect(x, y, w, h),
        8.0,
        tokens.surface.card.to_draw2d(),
        tokens.border.subtle.to_draw2d(),
        1.0,
    );
    cmds.push(Draw2dCommand::text(
        clamped_rect(x + 16.0, y + 14.0, w - 32.0, 22.0),
        COPY_BAND_SECTION_TITLE,
        14.0,
        tokens.text.primary.to_draw2d(),
    ));
    push_line(
        cmds,
        Vec2::new(x + 16.0, y + 42.0),
        Vec2::new(x + w - 16.0, y + 42.0),
        tokens.border.divider.to_draw2d(),
        1.0,
    );

    let inner_x = x + 16.0;
    let inner_w = (w - 32.0).max(40.0);
    let bio_ratio = normalize(state.biophony_dbfs, DB_MIN, DB_MAX);
    let anthro_ratio = normalize(state.anthrophony_dbfs, DB_MIN, DB_MAX);

    let bands = [
        (
            COPY_BAND_BIOPHONY,
            COPY_BIOPHONY_RANGE,
            format!("{:.1} dBFS", state.biophony_dbfs),
            bio_ratio,
            tokens.status.success.to_draw2d(),
            y + 62.0,
        ),
        (
            COPY_BAND_ANTHROPHONY,
            COPY_ANTHROPHONY_RANGE,
            format!("{:.1} dBFS", state.anthrophony_dbfs),
            anthro_ratio,
            tokens.status.warning.to_draw2d(),
            y + 150.0,
        ),
    ];

    for (label, range_text, db_text, ratio, fill_color, by) in bands {
        cmds.push(Draw2dCommand::text(
            clamped_rect(inner_x, by, inner_w * 0.55, 20.0),
            label,
            13.0,
            tokens.text.primary.to_draw2d(),
        ));
        cmds.push(Draw2dCommand::text(
            clamped_rect(inner_x + inner_w * 0.55, by, inner_w * 0.45, 20.0),
            &db_text,
            13.0,
            tokens.lcd.primary_digits.to_draw2d(),
        ));
        cmds.push(Draw2dCommand::text(
            clamped_rect(inner_x, by + 20.0, inner_w, 16.0),
            range_text,
            11.0,
            tokens.text.secondary.to_draw2d(),
        ));
        push_card(
            cmds,
            clamped_rect(inner_x, by + 42.0, inner_w, 22.0),
            6.0,
            tokens.acoustic_meter.track_bg.to_draw2d(),
            tokens.border.subtle.to_draw2d(),
            1.0,
        );
        push_card(
            cmds,
            clamped_rect(
                inner_x + 2.0,
                by + 44.0,
                ((inner_w - 4.0) * ratio).max(4.0),
                18.0,
            ),
            4.0,
            fill_color,
            none_color(),
            0.0,
        );
    }

    let scale_y = y + 252.0;
    cmds.push(Draw2dCommand::text(
        clamped_rect(inner_x, scale_y, inner_w, 18.0),
        COPY_NDSI_SCALE_TITLE,
        13.0,
        tokens.text.primary.to_draw2d(),
    ));
    let gauge_y = scale_y + 28.0;
    push_card(
        cmds,
        clamped_rect(inner_x, gauge_y, inner_w, 18.0),
        9.0,
        tokens.acoustic_meter.track_bg.to_draw2d(),
        tokens.border.subtle.to_draw2d(),
        1.0,
    );
    let mid_x = inner_x + inner_w * 0.5;
    push_line(
        cmds,
        Vec2::new(mid_x, gauge_y - 4.0),
        Vec2::new(mid_x, gauge_y + 22.0),
        tokens.border.strong.to_draw2d(),
        1.5,
    );
    let ndsi_ratio = normalize(state.ndsi_value, -1.0, 1.0);
    let marker_x = inner_x + inner_w * ndsi_ratio;
    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(marker_x, gauge_y + 9.0),
        radius: 8.0,
        fill: tokens.accent.primary.to_draw2d(),
        stroke: tokens.text.on_accent.to_draw2d(),
        stroke_width: 1.5,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        clamped_rect(inner_x, gauge_y + 26.0, 60.0, 16.0),
        "-1.0",
        11.0,
        tokens.acoustic_meter.scale_text.to_draw2d(),
    ));
    cmds.push(Draw2dCommand::text(
        clamped_rect(mid_x - 16.0, gauge_y + 26.0, 40.0, 16.0),
        "0.0",
        11.0,
        tokens.acoustic_meter.scale_text.to_draw2d(),
    ));
    cmds.push(Draw2dCommand::text(
        clamped_rect(inner_x + inner_w - 40.0, gauge_y + 26.0, 40.0, 16.0),
        "+1.0",
        11.0,
        tokens.acoustic_meter.scale_text.to_draw2d(),
    ));
}

fn render_timeline_panel(
    cmds: &mut Vec<Draw2dCommand>,
    state: &BioacousticSoundscapeViewState,
    tokens: &StudioThemeTokens,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
) -> usize {
    push_card(
        cmds,
        clamped_rect(x, y, w, h),
        8.0,
        tokens.surface.card.to_draw2d(),
        tokens.border.subtle.to_draw2d(),
        1.0,
    );
    cmds.push(Draw2dCommand::text(
        clamped_rect(x + 16.0, y + 14.0, w * 0.55, 22.0),
        COPY_TIMELINE_SECTION_TITLE,
        14.0,
        tokens.text.primary.to_draw2d(),
    ));
    let count_text = format!("{COPY_ACTIVE_EVENTS_LABEL}: {}", state.active_event_count);
    cmds.push(Draw2dCommand::text(
        clamped_rect(x + w - 180.0, y + 15.0, 164.0, 18.0),
        &count_text,
        12.0,
        tokens.lcd.primary_digits.to_draw2d(),
    ));
    push_line(
        cmds,
        Vec2::new(x + 16.0, y + 42.0),
        Vec2::new(x + w - 16.0, y + 42.0),
        tokens.border.divider.to_draw2d(),
        1.0,
    );

    let plot_x = x + 16.0;
    let plot_y = y + 58.0;
    let plot_w = (w - 32.0).max(80.0);
    let plot_h = (h - 82.0).max(80.0);
    push_card(
        cmds,
        clamped_rect(plot_x, plot_y, plot_w, plot_h),
        6.0,
        tokens.surface.canvas.to_draw2d(),
        tokens.border.subtle.to_draw2d(),
        1.0,
    );

    for step in 1..6 {
        let gy = plot_y + plot_h * (step as f32 / 6.0);
        push_line(
            cmds,
            Vec2::new(plot_x + 1.0, gy),
            Vec2::new(plot_x + plot_w - 1.0, gy),
            tokens.timeline.grid_beat.to_draw2d(),
            1.0,
        );
    }
    for step in 1..8 {
        let gx = plot_x + plot_w * (step as f32 / 8.0);
        push_line(
            cmds,
            Vec2::new(gx, plot_y + 1.0),
            Vec2::new(gx, plot_y + plot_h - 1.0),
            tokens.timeline.grid_subdivision.to_draw2d(),
            1.0,
        );
    }

    if state.active_event_count == 0 {
        cmds.push(Draw2dCommand::text(
            clamped_rect(
                plot_x + 24.0,
                plot_y + plot_h * 0.5 - 10.0,
                plot_w - 48.0,
                22.0,
            ),
            COPY_EMPTY_TIMELINE,
            13.0,
            tokens.text.secondary.to_draw2d(),
        ));
        return 0;
    }

    let markers = (state.active_event_count as usize).min(MAX_VISIBLE_TIMELINE_MARKERS);
    for idx in 0..markers {
        if cmds.len() + 24 >= BIOACOUSTIC_SOUNDSCAPE_MAX_DRAW_COMMANDS {
            return idx;
        }
        let frac = (idx as f32 + 0.5) / markers as f32;
        let mx = plot_x + 16.0 + frac * (plot_w - 32.0);
        let lane = (idx % 4) as f32;
        let my = plot_y + 32.0 + lane * ((plot_h - 64.0) / 3.0);
        let bar_h = 20.0 + ((idx * 7) % 28) as f32;
        let bar_color = tokens.track_swatch(idx).fill_draw2d();
        push_card(
            cmds,
            clamped_rect(mx - 4.0, my - bar_h * 0.5, 8.0, bar_h),
            4.0,
            bar_color,
            none_color(),
            0.0,
        );
    }
    markers
}

fn render_footer(
    cmds: &mut Vec<Draw2dCommand>,
    state: &BioacousticSoundscapeViewState,
    tokens: &StudioThemeTokens,
    band: SoundscapeHealthBand,
    x: f32,
    y: f32,
    w: f32,
) {
    push_card(
        cmds,
        clamped_rect(x, y, w, FOOTER_H),
        8.0,
        tokens.surface.panel.to_draw2d(),
        tokens.border.subtle.to_draw2d(),
        1.0,
    );

    let (status_label, status_color, _) = health_meta(band, tokens);
    let summary = format!(
        "{COPY_HEALTH_LABEL}: {status_label}   |   {COPY_ACTIVE_EVENTS_LABEL}: {}   |   {COPY_DROPPED_EVENTS_LABEL}: {}",
        state.active_event_count, state.dropped_event_count
    );
    cmds.push(Draw2dCommand::text(
        clamped_rect(x + 16.0, y + 10.0, w - 32.0, 20.0),
        &summary,
        12.0,
        status_color,
    ));
    cmds.push(Draw2dCommand::text(
        clamped_rect(x + 16.0, y + 32.0, w - 32.0, 16.0),
        COPY_FOOTER_HINT,
        11.0,
        tokens.text.secondary.to_draw2d(),
    ));
}

#[must_use]
pub fn render_bioacoustic_soundscape_view(
    state: &BioacousticSoundscapeViewState,
    viewport: SoundscapeViewport,
    theme: DawThemeId,
) -> (Vec<Draw2dCommand>, SoundscapeRenderStats) {
    if !viewport.is_valid() {
        return (Vec::new(), SoundscapeRenderStats::empty());
    }

    let tokens = StudioThemeTokens::for_theme(theme);
    let band = classify_health_band(
        state.ndsi_value,
        state.adi_shannon,
        state.spectral_entropy_norm,
    );
    let mut cmds = Vec::with_capacity(192);

    push_card(
        &mut cmds,
        clamped_rect(0.0, 0.0, viewport.width, viewport.height),
        0.0,
        tokens.surface.canvas.to_draw2d(),
        none_color(),
        0.0,
    );

    let content_x = OUTER_PAD;
    let content_w = (viewport.width - OUTER_PAD * 2.0).max(320.0);
    let mut cursor_y = OUTER_PAD;

    render_top_bar(
        &mut cmds, state, tokens, band, content_x, cursor_y, content_w,
    );
    cursor_y += TOP_BAR_H + GAP;

    render_mode_bar(&mut cmds, state, tokens, content_x, cursor_y, content_w);
    cursor_y += MODE_BAR_H + GAP;

    render_kpi_row(&mut cmds, state, tokens, content_x, cursor_y, content_w);
    cursor_y += KPI_ROW_H + GAP;

    let body_h = (viewport.height - cursor_y - FOOTER_H - GAP - OUTER_PAD).max(200.0);
    let markers_rendered = match state.mode {
        SoundscapePanelMode::Overview => {
            let left_w = (content_w * 0.38).clamp(280.0, 480.0);
            let right_w = (content_w - left_w - GAP).max(220.0);
            render_band_panel(
                &mut cmds, state, tokens, content_x, cursor_y, left_w, body_h,
            );
            render_timeline_panel(
                &mut cmds,
                state,
                tokens,
                content_x + left_w + GAP,
                cursor_y,
                right_w,
                body_h,
            )
        }
        SoundscapePanelMode::Timeline => render_timeline_panel(
            &mut cmds, state, tokens, content_x, cursor_y, content_w, body_h,
        ),
        SoundscapePanelMode::BandBalance => {
            render_band_panel(
                &mut cmds, state, tokens, content_x, cursor_y, content_w, body_h,
            );
            0
        }
    };

    cursor_y += body_h + GAP;
    render_footer(
        &mut cmds, state, tokens, band, content_x, cursor_y, content_w,
    );

    let total_commands = cmds.len();
    let within_budget = total_commands <= BIOACOUSTIC_SOUNDSCAPE_MAX_DRAW_COMMANDS;
    (
        cmds,
        SoundscapeRenderStats {
            total_commands,
            markers_rendered,
            within_budget,
        },
    )
}
