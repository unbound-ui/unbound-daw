use crate::views::studio_theme::{DawThemeId, StudioThemeTokens};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use super::copy::{
    COPY_BALCONY, COPY_DECAY_AXIS_DB, COPY_DECAY_AXIS_TIME, COPY_EMPTY_MODES, COPY_FIT_T20,
    COPY_FIT_T30, COPY_FOOTER_BAND, COPY_FOOTER_BUDGET_OK, COPY_FOOTER_MODES, COPY_FOOTER_POINTS,
    COPY_LEGEND_INR_BAD, COPY_LEGEND_LONG, COPY_LEGEND_MID, COPY_LEGEND_SHORT, COPY_MODE_AXIAL,
    COPY_MODE_AXIS_FREQ, COPY_MODE_CLUSTER, COPY_MODE_OTHER, COPY_OCTAVE_LABEL, COPY_PARTERRE,
    COPY_SOURCE, COPY_STAGE, COPY_THEME_DARK, COPY_THEME_HC, COPY_THEME_LIGHT, COPY_THEME_WARM,
    COPY_UNIT_DB, COPY_UNIT_HZ, COPY_UNIT_PERCENT, COPY_UNIT_SEC, OCTAVE_BAND_LABELS_ZH,
    copy_value,
};
use super::state::{
    DecayMapTab, DecayMapViewport, EDC_BIN_COUNT, HALL_RIR_DECAY_MAP_MAX_DRAW_COMMANDS,
    HallRirDecayMapViewState, MAX_RENDER_MODES, MAX_RENDER_POINTS, RenderStats, sanitize_edc_db,
    sanitize_finite, sanitize_unit,
};

struct HallThemeStyle {
    stroke_base: f32,
    stroke_strong: f32,
    marker_opacity_floor: f32,
    theme_label: &'static str,
    canvas_bg: Draw2dColor,
    panel_bg: Draw2dColor,
    card_bg: Draw2dColor,
    sunken_bg: Draw2dColor,
    border_subtle: Draw2dColor,
    border_strong: Draw2dColor,
    divider: Draw2dColor,
    text_primary: Draw2dColor,
    text_secondary: Draw2dColor,
    accent: Draw2dColor,
    accent_soft: Draw2dColor,
    on_accent: Draw2dColor,
    status_ok: Draw2dColor,
    status_ok_soft: Draw2dColor,
    status_warn: Draw2dColor,
    status_warn_soft: Draw2dColor,
    status_error: Draw2dColor,
    status_error_soft: Draw2dColor,
    secondary_soft: Draw2dColor,
    none: Draw2dColor,
}

fn resolve_theme_style(theme: DawThemeId) -> HallThemeStyle {
    let tokens = StudioThemeTokens::for_theme(theme);
    let is_hc = tokens.id.is_high_contrast();
    let (stroke_base, stroke_strong, marker_opacity_floor, theme_label) = match tokens.id {
        DawThemeId::Dark => (1.0, 1.8, 0.72, COPY_THEME_DARK),
        DawThemeId::Light => (1.0, 1.8, 0.80, COPY_THEME_LIGHT),
        DawThemeId::WarmAnalog => (1.1, 1.9, 0.76, COPY_THEME_WARM),
        DawThemeId::HighContrast => (1.75, 2.6, 0.92, COPY_THEME_HC),
    };
    let canvas_bg = if is_hc {
        Draw2dColor::Token(Token::SURFACE_SUNKEN)
    } else {
        Draw2dColor::Token(Token::SURFACE)
    };
    let border_subtle = if is_hc {
        Draw2dColor::Token(Token::OUTLINE_STRONG)
    } else {
        Draw2dColor::Token(Token::CARD_BORDER)
    };
    let accent = if matches!(tokens.id, DawThemeId::WarmAnalog) {
        Draw2dColor::Token(Token::WARNING)
    } else {
        Draw2dColor::Token(Token::ACCENT)
    };
    HallThemeStyle {
        stroke_base,
        stroke_strong,
        marker_opacity_floor,
        theme_label,
        canvas_bg,
        panel_bg: Draw2dColor::Token(Token::HEADER_BG),
        card_bg: Draw2dColor::Token(Token::SURFACE_RAISED),
        sunken_bg: Draw2dColor::Token(Token::SURFACE_SUNKEN),
        border_subtle,
        border_strong: Draw2dColor::Token(Token::OUTLINE_STRONG),
        divider: Draw2dColor::Token(Token::DIVIDER),
        text_primary: Draw2dColor::Token(Token::TEXT_PRIMARY),
        text_secondary: Draw2dColor::Token(Token::TEXT_SECONDARY),
        accent,
        accent_soft: Draw2dColor::Token(Token::ACCENT_SOFT),
        on_accent: Draw2dColor::Token(Token::ON_PRIMARY),
        status_ok: Draw2dColor::Token(Token::SUCCESS),
        status_ok_soft: Draw2dColor::Token(Token::SUCCESS_SOFT),
        status_warn: Draw2dColor::Token(Token::WARNING),
        status_warn_soft: Draw2dColor::Token(Token::WARNING_SOFT),
        status_error: Draw2dColor::Token(Token::ERROR),
        status_error_soft: Draw2dColor::Token(Token::ERROR_SOFT),
        secondary_soft: Draw2dColor::Token(Token::SECONDARY_SOFT),
        none: Draw2dColor::Token(Token::NONE),
    }
}

fn clamped_rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::new(x, y, w.max(0.0), h.max(0.0))
}

fn t30_heat_color(t30_s: f32, style: &HallThemeStyle) -> (Draw2dColor, f32) {
    let norm = ((sanitize_finite(t30_s, 1.8) - 1.2) / 1.4).clamp(0.0, 1.0);
    let opacity =
        (style.marker_opacity_floor + norm * (1.0 - style.marker_opacity_floor)).clamp(0.0, 1.0);
    let color = if norm < 0.25 {
        style.secondary_soft
    } else if norm < 0.50 {
        style.accent
    } else if norm < 0.72 {
        style.status_ok
    } else if norm < 0.88 {
        style.status_warn
    } else {
        style.status_error
    };
    (color, opacity)
}

fn push_card(cmds: &mut Vec<Draw2dCommand>, rect: Rect, active: bool, style: &HallThemeStyle) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [7.0; 4],
        fill: style.card_bg,
        stroke: if active {
            style.accent
        } else {
            style.border_subtle
        },
        stroke_width: if active {
            style.stroke_strong
        } else {
            style.stroke_base
        },
        opacity: 1.0,
    });
}

fn push_kpi_card(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    label: &str,
    value_text: String,
    accent_color: Draw2dColor,
    style: &HallThemeStyle,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [6.0; 4],
        fill: style.card_bg,
        stroke: style.border_subtle,
        stroke_width: style.stroke_base,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::RoundedRect {
        rect: clamped_rect(
            rect.origin.x + 2.0,
            rect.origin.y + 8.0,
            3.5,
            (rect.height() - 16.0).max(0.0),
        ),
        radii: [1.5; 4],
        fill: accent_color,
        stroke: style.none,
        stroke_width: 0.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        clamped_rect(
            rect.origin.x + 12.0,
            rect.origin.y + 7.0,
            (rect.width() - 18.0).max(0.0),
            15.0,
        ),
        label,
        10.5,
        style.text_secondary,
    ));
    cmds.push(Draw2dCommand::text(
        clamped_rect(
            rect.origin.x + 12.0,
            rect.origin.y + 24.0,
            (rect.width() - 18.0).max(0.0),
            22.0,
        ),
        value_text,
        14.0,
        style.text_primary,
    ));
}

fn push_header(
    cmds: &mut Vec<Draw2dCommand>,
    state: &HallRirDecayMapViewState,
    width: f32,
    pad: f32,
    style: &HallThemeStyle,
) {
    cmds.push(Draw2dCommand::Rect {
        rect: clamped_rect(0.0, 0.0, width, 58.0),
        fill: style.panel_bg,
        stroke: style.none,
        stroke_width: 0.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(0.0, 58.0),
        end: Vec2::new(width, 58.0),
        color: style.divider,
        width: style.stroke_base,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::RoundedRect {
        rect: clamped_rect(pad, 13.0, 5.0, 32.0),
        radii: [2.5; 4],
        fill: style.accent,
        stroke: style.none,
        stroke_width: 0.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        clamped_rect(pad + 13.0, 10.0, 390.0, 21.0),
        copy_value("title"),
        15.5,
        style.text_primary,
    ));
    cmds.push(Draw2dCommand::text(
        clamped_rect(pad + 13.0, 32.0, 390.0, 16.0),
        state.hall_title.clone(),
        10.5,
        style.text_secondary,
    ));

    let tabs = [
        (DecayMapTab::SeatHeatmap, copy_value("tab_floorplan")),
        (DecayMapTab::OctaveDecayCurve, copy_value("tab_decay")),
        (DecayMapTab::RoomModalSpectrum, copy_value("tab_modes")),
    ];
    let tab_w = 122.0;
    let tab_gap = 8.0;
    let tabs_total_w = tab_w * 3.0 + tab_gap * 2.0;
    let tabs_x = (width - pad - tabs_total_w - 220.0).max(pad + 390.0);
    for (idx, (tab, label)) in tabs.iter().enumerate() {
        let tx = tabs_x + idx as f32 * (tab_w + tab_gap);
        let is_active = state.active_tab == *tab;
        cmds.push(Draw2dCommand::RoundedRect {
            rect: clamped_rect(tx, 15.0, tab_w, 28.0),
            radii: [5.0; 4],
            fill: if is_active {
                style.accent
            } else {
                style.card_bg
            },
            stroke: if is_active {
                style.accent
            } else {
                style.border_subtle
            },
            stroke_width: style.stroke_base,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            clamped_rect(tx + 10.0, 21.0, tab_w - 20.0, 16.0),
            *label,
            10.5,
            if is_active {
                style.on_accent
            } else {
                style.text_secondary
            },
        ));
    }

    let badge_w = 136.0;
    let badge_x = (width - pad - badge_w).max(tabs_x + tabs_total_w + 8.0);
    let (bonello_fill, bonello_stroke, bonello_text_color, bonello_label) =
        if state.bonello_monotonic {
            (
                style.status_ok_soft,
                style.status_ok,
                style.status_ok,
                copy_value("bonello_pass"),
            )
        } else {
            (
                style.status_warn_soft,
                style.status_warn,
                style.status_warn,
                copy_value("bonello_warn"),
            )
        };
    cmds.push(Draw2dCommand::RoundedRect {
        rect: clamped_rect(badge_x, 15.0, badge_w, 28.0),
        radii: [5.0; 4],
        fill: bonello_fill,
        stroke: bonello_stroke,
        stroke_width: style.stroke_base,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        clamped_rect(badge_x + 10.0, 21.0, badge_w - 20.0, 16.0),
        bonello_label,
        10.0,
        bonello_text_color,
    ));

    let theme_w = 62.0;
    let theme_x = (badge_x - theme_w - 8.0).max(tabs_x + tabs_total_w + 4.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: clamped_rect(theme_x, 15.0, theme_w, 28.0),
        radii: [5.0; 4],
        fill: style.sunken_bg,
        stroke: style.border_subtle,
        stroke_width: style.stroke_base,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        clamped_rect(theme_x + 10.0, 21.0, theme_w - 16.0, 16.0),
        style.theme_label,
        10.0,
        style.text_secondary,
    ));
}

fn push_kpi_strip(
    cmds: &mut Vec<Draw2dCommand>,
    state: &HallRirDecayMapViewState,
    x: f32,
    y: f32,
    total_w: f32,
    style: &HallThemeStyle,
) {
    let gap = 10.0;
    let card_w = ((total_w - gap * 4.0) / 5.0).max(110.0);
    let card_h = 54.0;
    let t30 = sanitize_finite(state.mid_t30_s, 0.0);
    let edt = sanitize_finite(state.mid_edt_s, 0.0);
    let c80 = sanitize_finite(state.mid_c80_db, 0.0);
    let d50 = sanitize_unit(state.mid_d50_ratio) * 100.0;
    let sti = sanitize_unit(state.mean_sti);
    let cards = [
        (
            copy_value("metric_rt60"),
            format!("{t30:.2} {COPY_UNIT_SEC}"),
            style.accent,
        ),
        (
            copy_value("metric_edt"),
            format!("{edt:.2} {COPY_UNIT_SEC}"),
            style.status_ok,
        ),
        (
            copy_value("metric_c80"),
            format!("{c80:+.1} {COPY_UNIT_DB}"),
            style.status_warn,
        ),
        (
            copy_value("metric_d50"),
            format!("{d50:.1} {COPY_UNIT_PERCENT}"),
            style.accent,
        ),
        (
            copy_value("metric_sti"),
            format!("{sti:.2}"),
            if sti >= 0.60 {
                style.status_ok
            } else {
                style.status_warn
            },
        ),
    ];
    for (idx, (label, val, col)) in cards.iter().enumerate() {
        let cx = x + idx as f32 * (card_w + gap);
        push_kpi_card(
            cmds,
            clamped_rect(cx, y, card_w, card_h),
            label,
            val.clone(),
            *col,
            style,
        );
    }
}

fn push_octave_strip(
    cmds: &mut Vec<Draw2dCommand>,
    state: &HallRirDecayMapViewState,
    x: f32,
    y: f32,
    total_w: f32,
    style: &HallThemeStyle,
) {
    let h = 34.0;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: clamped_rect(x, y, total_w, h),
        radii: [6.0; 4],
        fill: style.sunken_bg,
        stroke: style.border_subtle,
        stroke_width: style.stroke_base,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        clamped_rect(x + 12.0, y + 9.0, 86.0, 16.0),
        COPY_OCTAVE_LABEL,
        10.5,
        style.text_secondary,
    ));
    let selected = state
        .selected_band_index
        .min(OCTAVE_BAND_LABELS_ZH.len() - 1);
    let pill_w = 88.0;
    let pill_gap = 8.0;
    let start_x = x + 100.0;
    for (idx, label) in OCTAVE_BAND_LABELS_ZH.iter().enumerate() {
        let px = start_x + idx as f32 * (pill_w + pill_gap);
        let active = idx == selected;
        cmds.push(Draw2dCommand::RoundedRect {
            rect: clamped_rect(px, y + 5.0, pill_w, 24.0),
            radii: [4.0; 4],
            fill: if active {
                style.accent_soft
            } else {
                style.card_bg
            },
            stroke: if active {
                style.accent
            } else {
                style.border_subtle
            },
            stroke_width: style.stroke_base,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            clamped_rect(px + 12.0, y + 9.0, pill_w - 20.0, 15.0),
            *label,
            10.0,
            if active {
                style.accent
            } else {
                style.text_secondary
            },
        ));
    }
    let cutoff_hz = sanitize_finite(state.schroeder_freq_hz, 0.0).max(0.0);
    let badge_w = 210.0;
    let bx = (x + total_w - badge_w - 8.0).max(start_x + 6.0 * (pill_w + pill_gap) + 8.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: clamped_rect(bx, y + 5.0, badge_w, 24.0),
        radii: [4.0; 4],
        fill: style.card_bg,
        stroke: style.border_subtle,
        stroke_width: style.stroke_base,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        clamped_rect(bx + 10.0, y + 9.0, badge_w - 18.0, 15.0),
        format!(
            "{} {cutoff_hz:.1} {COPY_UNIT_HZ}",
            copy_value("schroeder_cutoff")
        ),
        10.0,
        style.text_primary,
    ));
}

fn push_floorplan_panel(
    cmds: &mut Vec<Draw2dCommand>,
    state: &HallRirDecayMapViewState,
    rect: Rect,
    style: &HallThemeStyle,
) -> usize {
    push_card(
        cmds,
        rect,
        state.active_tab == DecayMapTab::SeatHeatmap,
        style,
    );
    cmds.push(Draw2dCommand::text(
        clamped_rect(rect.origin.x + 14.0, rect.origin.y + 11.0, 220.0, 18.0),
        copy_value("tab_floorplan"),
        12.5,
        style.text_primary,
    ));
    cmds.push(Draw2dCommand::text(
        clamped_rect(
            rect.origin.x + rect.width() - 140.0,
            rect.origin.y + 13.0,
            126.0,
            15.0,
        ),
        format!(
            "{} {} 处",
            COPY_FOOTER_POINTS,
            state.points.len().min(MAX_RENDER_POINTS)
        ),
        9.5,
        style.text_secondary,
    ));

    let map_x = rect.origin.x + 16.0;
    let map_y = rect.origin.y + 38.0;
    let map_w = (rect.width() - 32.0).max(80.0);
    let map_h = (rect.height() - 76.0).max(80.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: clamped_rect(map_x, map_y, map_w, map_h),
        radii: [6.0; 4],
        fill: style.sunken_bg,
        stroke: style.border_subtle,
        stroke_width: style.stroke_base,
        opacity: 1.0,
    });

    let stage_h = (map_h * 0.14).max(34.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: clamped_rect(map_x + 18.0, map_y + 12.0, map_w - 36.0, stage_h),
        radii: [5.0; 4],
        fill: style.card_bg,
        stroke: style.border_strong,
        stroke_width: style.stroke_base,
        opacity: 0.9,
    });
    cmds.push(Draw2dCommand::text(
        clamped_rect(map_x + 28.0, map_y + 20.0, 120.0, 15.0),
        COPY_STAGE,
        10.0,
        style.text_secondary,
    ));
    let src_x = map_x + map_w * 0.5;
    let src_y = map_y + 12.0 + stage_h * 0.52;
    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(src_x, src_y),
        radius: 7.0,
        fill: style.accent,
        stroke: style.on_accent,
        stroke_width: 1.4,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        clamped_rect(src_x + 12.0, src_y - 7.0, 80.0, 14.0),
        COPY_SOURCE,
        9.5,
        style.accent,
    ));

    let seat_y = map_y + stage_h + 22.0;
    let seat_h = (map_h - stage_h - 34.0).max(40.0);
    for row in 1..4 {
        let gy = seat_y + seat_h * (row as f32 / 4.0);
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(map_x + 18.0, gy),
            end: Vec2::new(map_x + map_w - 18.0, gy),
            color: style.divider,
            width: 0.9,
            opacity: 0.55,
        });
    }
    for col in 1..4 {
        let gx = map_x + 18.0 + (map_w - 36.0) * (col as f32 / 4.0);
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(gx, seat_y),
            end: Vec2::new(gx, seat_y + seat_h),
            color: style.divider,
            width: 0.9,
            opacity: 0.45,
        });
    }
    cmds.push(Draw2dCommand::text(
        clamped_rect(map_x + 22.0, seat_y + 6.0, 80.0, 14.0),
        COPY_PARTERRE,
        9.0,
        style.text_secondary,
    ));
    cmds.push(Draw2dCommand::text(
        clamped_rect(map_x + 22.0, seat_y + seat_h * 0.72, 80.0, 14.0),
        COPY_BALCONY,
        9.0,
        style.text_secondary,
    ));

    let mut rendered = 0usize;
    if state.points.is_empty() {
        cmds.push(Draw2dCommand::RoundedRect {
            rect: clamped_rect(
                map_x + map_w * 0.14,
                seat_y + seat_h * 0.36,
                map_w * 0.72,
                40.0,
            ),
            radii: [6.0; 4],
            fill: style.card_bg,
            stroke: style.border_strong,
            stroke_width: style.stroke_base,
            opacity: 0.96,
        });
        cmds.push(Draw2dCommand::text(
            clamped_rect(
                map_x + map_w * 0.18,
                seat_y + seat_h * 0.36 + 12.0,
                map_w * 0.64,
                16.0,
            ),
            copy_value("empty_points"),
            11.0,
            style.text_secondary,
        ));
    } else {
        for point in state.points.iter().take(MAX_RENDER_POINTS) {
            if cmds.len() + 3 > HALL_RIR_DECAY_MAP_MAX_DRAW_COMMANDS - 80 {
                break;
            }
            let nx = sanitize_unit(point.norm_x);
            let ny = sanitize_unit(point.norm_y);
            let px = map_x + 24.0 + nx * (map_w - 48.0);
            let py = seat_y + 16.0 + ny * (seat_h - 32.0);
            let (fill, opacity) = t30_heat_color(point.mid_t30_s, style);
            let radius = (6.0 + sanitize_unit(point.sti_score) * 3.5).clamp(5.5, 9.5);
            if point.inr_valid {
                cmds.push(Draw2dCommand::Circle {
                    center: Vec2::new(px, py),
                    radius,
                    fill,
                    stroke: style.border_strong,
                    stroke_width: 0.9,
                    opacity,
                });
            } else {
                cmds.push(Draw2dCommand::Circle {
                    center: Vec2::new(px, py),
                    radius: radius + 1.5,
                    fill: style.status_error_soft,
                    stroke: style.status_error,
                    stroke_width: 1.8,
                    opacity: 0.95,
                });
            }
            rendered += 1;
        }
    }

    let leg_y = rect.origin.y + rect.height() - 26.0;
    let legend = [
        (style.secondary_soft, COPY_LEGEND_SHORT),
        (style.accent, COPY_LEGEND_MID),
        (style.status_warn, COPY_LEGEND_LONG),
        (style.status_error, COPY_LEGEND_INR_BAD),
    ];
    for (idx, (col, text)) in legend.iter().enumerate() {
        let lx = map_x + idx as f32 * 96.0;
        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(lx + 5.0, leg_y + 6.0),
            radius: 4.5,
            fill: *col,
            stroke: style.none,
            stroke_width: 0.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            clamped_rect(lx + 14.0, leg_y, 76.0, 14.0),
            *text,
            9.5,
            style.text_secondary,
        ));
    }
    rendered
}

fn push_decay_curve_panel(
    cmds: &mut Vec<Draw2dCommand>,
    state: &HallRirDecayMapViewState,
    rect: Rect,
    style: &HallThemeStyle,
) {
    push_card(
        cmds,
        rect,
        state.active_tab == DecayMapTab::OctaveDecayCurve,
        style,
    );
    cmds.push(Draw2dCommand::text(
        clamped_rect(rect.origin.x + 14.0, rect.origin.y + 11.0, 240.0, 18.0),
        copy_value("tab_decay"),
        12.5,
        style.text_primary,
    ));
    let band_idx = state
        .selected_band_index
        .min(OCTAVE_BAND_LABELS_ZH.len() - 1);
    cmds.push(Draw2dCommand::text(
        clamped_rect(
            rect.origin.x + rect.width() - 110.0,
            rect.origin.y + 13.0,
            96.0,
            15.0,
        ),
        OCTAVE_BAND_LABELS_ZH[band_idx],
        10.0,
        style.accent,
    ));

    let plot_x = rect.origin.x + 52.0;
    let plot_y = rect.origin.y + 38.0;
    let plot_w = (rect.width() - 70.0).max(80.0);
    let plot_h = (rect.height() - 76.0).max(60.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: clamped_rect(plot_x, plot_y, plot_w, plot_h),
        radii: [5.0; 4],
        fill: style.sunken_bg,
        stroke: style.border_subtle,
        stroke_width: style.stroke_base,
        opacity: 1.0,
    });

    let y_for_db = |db: f32| -> f32 {
        let clamped = db.clamp(-60.0, 0.0);
        plot_y + ((-clamped) / 60.0) * plot_h
    };
    let y_m5 = y_for_db(-5.0);
    let y_m25 = y_for_db(-25.0);
    let y_m35 = y_for_db(-35.0);
    cmds.push(Draw2dCommand::Rect {
        rect: clamped_rect(plot_x + 1.0, y_m5, plot_w - 2.0, (y_m25 - y_m5).max(1.0)),
        fill: style.accent,
        stroke: style.none,
        stroke_width: 0.0,
        opacity: 0.12,
    });
    cmds.push(Draw2dCommand::Rect {
        rect: clamped_rect(plot_x + 1.0, y_m25, plot_w - 2.0, (y_m35 - y_m25).max(1.0)),
        fill: style.status_ok,
        stroke: style.none,
        stroke_width: 0.0,
        opacity: 0.12,
    });

    for step in [0.0_f32, -20.0, -40.0, -60.0] {
        let gy = y_for_db(step);
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(plot_x, gy),
            end: Vec2::new(plot_x + plot_w, gy),
            color: style.divider,
            width: 0.9,
            opacity: 0.6,
        });
        cmds.push(Draw2dCommand::text(
            clamped_rect(rect.origin.x + 10.0, gy - 7.0, 36.0, 14.0),
            format!("{step:.0}"),
            9.5,
            style.text_secondary,
        ));
    }

    let mut pts = Vec::with_capacity(EDC_BIN_COUNT);
    for (idx, raw_db) in state.edc_curve_db.iter().enumerate() {
        let db = sanitize_edc_db(*raw_db).clamp(-60.0, 0.0);
        let px = plot_x + (idx as f32 / (EDC_BIN_COUNT - 1) as f32) * plot_w;
        let py = y_for_db(db);
        pts.push(Vec2::new(px, py));
    }
    cmds.push(Draw2dCommand::Polyline {
        points: pts,
        color: style.accent,
        width: style.stroke_strong + 0.4,
        closed: false,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        clamped_rect(plot_x + 8.0, y_m5 + 4.0, 120.0, 14.0),
        COPY_FIT_T20,
        9.0,
        style.accent,
    ));
    cmds.push(Draw2dCommand::text(
        clamped_rect(plot_x + 8.0, y_m25 + 4.0, 120.0, 14.0),
        COPY_FIT_T30,
        9.0,
        style.status_ok,
    ));
    cmds.push(Draw2dCommand::text(
        clamped_rect(plot_x, rect.origin.y + rect.height() - 24.0, 180.0, 14.0),
        COPY_DECAY_AXIS_DB,
        9.5,
        style.text_secondary,
    ));
    cmds.push(Draw2dCommand::text(
        clamped_rect(
            plot_x + plot_w - 110.0,
            rect.origin.y + rect.height() - 24.0,
            110.0,
            14.0,
        ),
        COPY_DECAY_AXIS_TIME,
        9.5,
        style.text_secondary,
    ));
}

fn push_modal_panel(
    cmds: &mut Vec<Draw2dCommand>,
    state: &HallRirDecayMapViewState,
    rect: Rect,
    style: &HallThemeStyle,
) -> usize {
    push_card(
        cmds,
        rect,
        state.active_tab == DecayMapTab::RoomModalSpectrum,
        style,
    );
    cmds.push(Draw2dCommand::text(
        clamped_rect(rect.origin.x + 14.0, rect.origin.y + 11.0, 220.0, 18.0),
        copy_value("tab_modes"),
        12.5,
        style.text_primary,
    ));

    let plot_x = rect.origin.x + 18.0;
    let plot_y = rect.origin.y + 38.0;
    let plot_w = (rect.width() - 36.0).max(80.0);
    let plot_h = (rect.height() - 74.0).max(52.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: clamped_rect(plot_x, plot_y, plot_w, plot_h),
        radii: [5.0; 4],
        fill: style.sunken_bg,
        stroke: style.border_subtle,
        stroke_width: style.stroke_base,
        opacity: 1.0,
    });

    let max_freq = state
        .modes
        .iter()
        .take(MAX_RENDER_MODES)
        .map(|m| sanitize_finite(m.freq_hz, 0.0))
        .fold(
            sanitize_finite(state.schroeder_freq_hz, 120.0).max(120.0) * 1.25,
            f32::max,
        )
        .max(100.0);

    let mut rendered = 0usize;
    if state.modes.is_empty() {
        cmds.push(Draw2dCommand::text(
            clamped_rect(plot_x + 24.0, plot_y + plot_h * 0.44, plot_w - 48.0, 16.0),
            COPY_EMPTY_MODES,
            10.5,
            style.text_secondary,
        ));
    } else {
        for mode in state.modes.iter().take(MAX_RENDER_MODES) {
            if cmds.len() + 2 > HALL_RIR_DECAY_MAP_MAX_DRAW_COMMANDS - 16 {
                break;
            }
            let ratio = (sanitize_finite(mode.freq_hz, 0.0) / max_freq).clamp(0.0, 1.0);
            let bx = plot_x + 8.0 + ratio * (plot_w - 16.0);
            let bar_h = if mode.is_axial {
                plot_h * 0.80
            } else {
                plot_h * 0.50
            };
            let bar_w = if mode.is_axial { 5.0 } else { 3.5 };
            let bar_color = if mode.is_clustered {
                style.status_warn
            } else if mode.is_axial {
                style.accent
            } else {
                style.status_ok
            };
            cmds.push(Draw2dCommand::Rect {
                rect: clamped_rect(bx - bar_w * 0.5, plot_y + plot_h - bar_h, bar_w, bar_h),
                fill: bar_color,
                stroke: style.none,
                stroke_width: 0.0,
                opacity: if mode.is_clustered { 0.98 } else { 0.86 },
            });
            rendered += 1;
        }
    }

    let sch_ratio = (sanitize_finite(state.schroeder_freq_hz, 0.0) / max_freq).clamp(0.0, 1.0);
    let sx = plot_x + 8.0 + sch_ratio * (plot_w - 16.0);
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(sx, plot_y + 2.0),
        end: Vec2::new(sx, plot_y + plot_h - 2.0),
        color: style.status_error,
        width: style.stroke_strong,
        opacity: 0.95,
    });
    cmds.push(Draw2dCommand::text(
        clamped_rect(
            (sx - 54.0).clamp(plot_x + 4.0, plot_x + plot_w - 110.0),
            plot_y + 4.0,
            110.0,
            14.0,
        ),
        copy_value("schroeder_cutoff"),
        9.0,
        style.status_error,
    ));

    let leg_y = rect.origin.y + rect.height() - 24.0;
    let legend = [
        (style.accent, COPY_MODE_AXIAL),
        (style.status_ok, COPY_MODE_OTHER),
        (style.status_warn, COPY_MODE_CLUSTER),
    ];
    for (idx, (col, text)) in legend.iter().enumerate() {
        let lx = plot_x + idx as f32 * 86.0;
        cmds.push(Draw2dCommand::Rect {
            rect: clamped_rect(lx, leg_y + 2.0, 8.0, 8.0),
            fill: *col,
            stroke: style.none,
            stroke_width: 0.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            clamped_rect(lx + 12.0, leg_y, 70.0, 14.0),
            *text,
            9.5,
            style.text_secondary,
        ));
    }
    cmds.push(Draw2dCommand::text(
        clamped_rect(plot_x + plot_w - 150.0, leg_y, 150.0, 14.0),
        COPY_MODE_AXIS_FREQ,
        9.5,
        style.text_secondary,
    ));
    rendered
}

fn push_footer(
    cmds: &mut Vec<Draw2dCommand>,
    state: &HallRirDecayMapViewState,
    width: f32,
    height: f32,
    pad: f32,
    points_rendered: usize,
    modes_rendered: usize,
    style: &HallThemeStyle,
) {
    let fh = 28.0;
    let fy = (height - fh).max(0.0);
    cmds.push(Draw2dCommand::Rect {
        rect: clamped_rect(0.0, fy, width, fh),
        fill: style.panel_bg,
        stroke: style.none,
        stroke_width: 0.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(0.0, fy),
        end: Vec2::new(width, fy),
        color: style.divider,
        width: style.stroke_base,
        opacity: 1.0,
    });
    let band_idx = state
        .selected_band_index
        .min(OCTAVE_BAND_LABELS_ZH.len() - 1);
    let summary = format!(
        "{COPY_FOOTER_POINTS} {points_rendered} · {COPY_FOOTER_MODES} {modes_rendered} · {COPY_FOOTER_BAND} {}",
        OCTAVE_BAND_LABELS_ZH[band_idx]
    );
    cmds.push(Draw2dCommand::text(
        clamped_rect(pad, fy + 6.0, (width - 200.0).max(120.0), 16.0),
        summary,
        10.0,
        style.text_secondary,
    ));
    cmds.push(Draw2dCommand::text(
        clamped_rect(width - pad - 140.0, fy + 6.0, 140.0, 16.0),
        COPY_FOOTER_BUDGET_OK,
        10.0,
        style.status_ok,
    ));
}

pub fn render_hall_rir_decay_map_view(
    state: &HallRirDecayMapViewState,
    viewport: DecayMapViewport,
    theme: DawThemeId,
) -> (Vec<Draw2dCommand>, RenderStats) {
    let width = sanitize_finite(viewport.width, 1280.0).max(640.0);
    let height = sanitize_finite(viewport.height, 760.0).max(480.0);
    let style = resolve_theme_style(theme);
    let pad = 16.0;
    let content_w = (width - pad * 2.0).max(240.0);
    let mut cmds = Vec::with_capacity(384);

    cmds.push(Draw2dCommand::Rect {
        rect: clamped_rect(0.0, 0.0, width, height),
        fill: style.canvas_bg,
        stroke: style.none,
        stroke_width: 0.0,
        opacity: 1.0,
    });

    push_header(&mut cmds, state, width, pad, &style);
    push_kpi_strip(&mut cmds, state, pad, 70.0, content_w, &style);
    push_octave_strip(&mut cmds, state, pad, 134.0, content_w, &style);

    let body_y = 180.0;
    let body_h = (height - body_y - 40.0).max(220.0);
    let col_gap = 14.0;
    let left_w = (content_w * 0.45).max(260.0);
    let right_x = pad + left_w + col_gap;
    let right_w = (content_w - left_w - col_gap).max(260.0);
    let decay_h = (body_h * 0.54).max(120.0);
    let modal_y = body_y + decay_h + 12.0;
    let modal_h = (body_h - decay_h - 12.0).max(96.0);

    let points_rendered = push_floorplan_panel(
        &mut cmds,
        state,
        clamped_rect(pad, body_y, left_w, body_h),
        &style,
    );
    push_decay_curve_panel(
        &mut cmds,
        state,
        clamped_rect(right_x, body_y, right_w, decay_h),
        &style,
    );
    let modes_rendered = push_modal_panel(
        &mut cmds,
        state,
        clamped_rect(right_x, modal_y, right_w, modal_h),
        &style,
    );
    push_footer(
        &mut cmds,
        state,
        width,
        height,
        pad,
        points_rendered,
        modes_rendered,
        &style,
    );

    let stats = RenderStats {
        total_commands: cmds.len(),
        points_rendered,
        modes_rendered,
        within_budget: cmds.len() <= HALL_RIR_DECAY_MAP_MAX_DRAW_COMMANDS,
    };
    (cmds, stats)
}
