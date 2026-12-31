use crate::views::studio_theme::{DawThemeId, StudioThemeTokens};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use super::copy::{
    COPY_CHECKSUM_DESC_ERR, COPY_CHECKSUM_DESC_OK, COPY_COMBINED_LIMIT_LABEL,
    COPY_FOOTER_BUDGET_OK, COPY_FOOTER_BUDGET_OVER, COPY_FOOTER_RENDERED, COPY_KPI_CHECKSUM,
    COPY_KPI_EMERGENCY, COPY_KPI_TOTAL_RECORDS, COPY_KPI_UNCLOSED, COPY_SECTION_CHECKSUM,
    COPY_SECTION_LEDGER, COPY_SECTION_RISK_DIST, COPY_SECTION_SIGNOFF, COPY_SIGNOFF_CLEAR,
    COPY_SIGNOFF_HINT_ALERT, COPY_SIGNOFF_HINT_OK, COPY_SIGNOFF_PENDING, COPY_STATION_EMPTY,
    COPY_STATION_PREFIX, COPY_THEME_DARK, COPY_THEME_HC, COPY_THEME_LIGHT, COPY_THEME_WARM,
    COPY_UNIT_COUNT, copy_value,
};
use super::state::{
    DAM_LEDGER_MAX_DRAW_COMMANDS, DAMSEEP_COMBINED_MAX_DRAW_COMMANDS, DamAlertFilter, DamRowTone,
    DamSafetyLedgerViewState, MAX_RENDER_ROWS, classify_level_tone, count_tones,
    infer_active_filter, sanitize_dimension,
};

struct DamThemeStyle {
    stroke_base: f32,
    stroke_strong: f32,
    theme_label: &'static str,
    canvas_bg: Draw2dColor,
    panel_bg: Draw2dColor,
    card_bg: Draw2dColor,
    sunken_bg: Draw2dColor,
    border_subtle: Draw2dColor,
    divider: Draw2dColor,
    text_primary: Draw2dColor,
    text_secondary: Draw2dColor,
    accent: Draw2dColor,
    accent_soft: Draw2dColor,
    status_ok: Draw2dColor,
    status_ok_soft: Draw2dColor,
    status_warn: Draw2dColor,
    status_warn_soft: Draw2dColor,
    status_error: Draw2dColor,
    status_error_soft: Draw2dColor,
    none: Draw2dColor,
}

fn resolve_theme_style(theme: DawThemeId) -> DamThemeStyle {
    let tokens = StudioThemeTokens::for_theme(theme);
    let is_hc = tokens.id.is_high_contrast();
    let (stroke_base, stroke_strong, theme_label) = match tokens.id {
        DawThemeId::Dark => (1.0, 1.8, COPY_THEME_DARK),
        DawThemeId::Light => (1.0, 1.8, COPY_THEME_LIGHT),
        DawThemeId::WarmAnalog => (1.1, 1.9, COPY_THEME_WARM),
        DawThemeId::HighContrast => (1.75, 2.6, COPY_THEME_HC),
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
    DamThemeStyle {
        stroke_base,
        stroke_strong,
        theme_label,
        canvas_bg,
        panel_bg: Draw2dColor::Token(Token::HEADER_BG),
        card_bg: Draw2dColor::Token(Token::SURFACE_RAISED),
        sunken_bg: Draw2dColor::Token(Token::SURFACE_SUNKEN),
        border_subtle,
        divider: Draw2dColor::Token(Token::DIVIDER),
        text_primary: Draw2dColor::Token(Token::TEXT_PRIMARY),
        text_secondary: Draw2dColor::Token(Token::TEXT_SECONDARY),
        accent,
        accent_soft: Draw2dColor::Token(Token::ACCENT_SOFT),
        status_ok: Draw2dColor::Token(Token::SUCCESS),
        status_ok_soft: Draw2dColor::Token(Token::SUCCESS_SOFT),
        status_warn: Draw2dColor::Token(Token::WARNING),
        status_warn_soft: Draw2dColor::Token(Token::WARNING_SOFT),
        status_error: Draw2dColor::Token(Token::ERROR),
        status_error_soft: Draw2dColor::Token(Token::ERROR_SOFT),
        none: Draw2dColor::Token(Token::NONE),
    }
}

fn clamped_rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::new(x, y, w.max(0.0), h.max(0.0))
}

fn tone_colors(tone: DamRowTone, style: &DamThemeStyle) -> (Draw2dColor, Draw2dColor, Draw2dColor) {
    match tone {
        DamRowTone::Normal => (style.status_ok_soft, style.status_ok, style.status_ok),
        DamRowTone::Watch => (style.accent_soft, style.accent, style.accent),
        DamRowTone::Alert => (style.status_warn_soft, style.status_warn, style.status_warn),
        DamRowTone::Emergency => (
            style.status_error_soft,
            style.status_error,
            style.status_error,
        ),
    }
}

fn push_card(cmds: &mut Vec<Draw2dCommand>, rect: Rect, style: &DamThemeStyle) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [7.0; 4],
        fill: style.card_bg,
        stroke: style.border_subtle,
        stroke_width: style.stroke_base,
        opacity: 1.0,
    });
}

fn push_filter_pill(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    label: &str,
    active: bool,
    style: &DamThemeStyle,
) {
    let (fill, stroke, text_color) = if active {
        (style.accent_soft, style.accent, style.accent)
    } else {
        (style.sunken_bg, style.border_subtle, style.text_secondary)
    };
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [6.0; 4],
        fill,
        stroke,
        stroke_width: if active {
            style.stroke_strong
        } else {
            style.stroke_base
        },
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        clamped_rect(
            rect.origin.x + 8.0,
            rect.origin.y + 6.0,
            (rect.width() - 16.0).max(0.0),
            16.0,
        ),
        label,
        10.5,
        text_color,
    ));
}

fn push_header(
    cmds: &mut Vec<Draw2dCommand>,
    state: &DamSafetyLedgerViewState,
    active_filter: DamAlertFilter,
    width: f32,
    pad: f32,
    style: &DamThemeStyle,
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
        clamped_rect(pad + 13.0, 10.0, 360.0, 21.0),
        copy_value("panel_title"),
        15.5,
        style.text_primary,
    ));
    let station_display = if state.station_code_zh.trim().is_empty() {
        COPY_STATION_EMPTY
    } else {
        state.station_code_zh.trim()
    };
    cmds.push(Draw2dCommand::text(
        clamped_rect(pad + 13.0, 33.0, 360.0, 16.0),
        format!("{COPY_STATION_PREFIX}：{station_display}"),
        10.5,
        style.text_secondary,
    ));

    let theme_pill_w = 68.0;
    let theme_x = (width - pad - theme_pill_w).max(pad + 420.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: clamped_rect(theme_x, 15.0, theme_pill_w, 28.0),
        radii: [6.0; 4],
        fill: style.card_bg,
        stroke: style.border_subtle,
        stroke_width: style.stroke_base,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        clamped_rect(theme_x + 10.0, 21.0, theme_pill_w - 20.0, 16.0),
        style.theme_label,
        10.5,
        style.text_secondary,
    ));

    let pill_w = 104.0;
    let pill_gap = 6.0;
    let filter_start_x = (theme_x - 12.0 - (pill_w * 4.0 + pill_gap * 3.0)).max(pad + 340.0);
    let filters = [
        (DamAlertFilter::AllRecords, copy_value("filter_all")),
        (DamAlertFilter::WatchAndAbove, copy_value("filter_watch")),
        (DamAlertFilter::AlertAndAbove, copy_value("filter_alert")),
        (
            DamAlertFilter::EmergencyOnly,
            copy_value("filter_emergency"),
        ),
    ];
    for (idx, (filter_kind, label)) in filters.iter().enumerate() {
        let px = filter_start_x + (idx as f32) * (pill_w + pill_gap);
        push_filter_pill(
            cmds,
            clamped_rect(px, 15.0, pill_w, 28.0),
            label,
            active_filter == *filter_kind,
            style,
        );
    }
}

fn push_kpi_card(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    label: &str,
    value_text: String,
    accent_color: Draw2dColor,
    style: &DamThemeStyle,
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
            rect.origin.y + 25.0,
            (rect.width() - 18.0).max(0.0),
            22.0,
        ),
        value_text,
        13.5,
        style.text_primary,
    ));
}

fn push_kpi_strip(
    cmds: &mut Vec<Draw2dCommand>,
    state: &DamSafetyLedgerViewState,
    tone_counts: [usize; 4],
    rect: Rect,
    style: &DamThemeStyle,
) {
    let gap = 10.0;
    let card_w = ((rect.width() - gap * 3.0) / 4.0).max(0.0);
    let elevated = tone_counts[2].saturating_add(tone_counts[3]);
    let unclosed_color = if state.unclosed_alerts == 0 {
        style.status_ok
    } else if state.unclosed_alerts >= 3 {
        style.status_error
    } else {
        style.status_warn
    };
    let elevated_color = if tone_counts[3] > 0 {
        style.status_error
    } else if tone_counts[2] > 0 {
        style.status_warn
    } else {
        style.status_ok
    };
    let (checksum_label, checksum_color) = if state.checksum_valid {
        (copy_value("checksum_ok"), style.status_ok)
    } else {
        (copy_value("checksum_err"), style.status_error)
    };
    let items = [
        (
            COPY_KPI_TOTAL_RECORDS,
            format!("{} {COPY_UNIT_COUNT}", state.total_records),
            style.accent,
        ),
        (
            COPY_KPI_UNCLOSED,
            format!("{} {COPY_UNIT_COUNT}", state.unclosed_alerts),
            unclosed_color,
        ),
        (
            COPY_KPI_EMERGENCY,
            format!("{elevated} {COPY_UNIT_COUNT}"),
            elevated_color,
        ),
        (
            COPY_KPI_CHECKSUM,
            String::from(checksum_label),
            checksum_color,
        ),
    ];
    for (idx, (label, value_text, accent)) in items.into_iter().enumerate() {
        let cx = rect.origin.x + (idx as f32) * (card_w + gap);
        push_kpi_card(
            cmds,
            clamped_rect(cx, rect.origin.y, card_w, rect.height()),
            label,
            value_text,
            accent,
            style,
        );
    }
}

fn push_ledger_table(
    cmds: &mut Vec<Draw2dCommand>,
    state: &DamSafetyLedgerViewState,
    rect: Rect,
    style: &DamThemeStyle,
) -> usize {
    push_card(cmds, rect, style);
    let pad = 14.0;
    let inner_w = (rect.width() - pad * 2.0).max(0.0);
    cmds.push(Draw2dCommand::text(
        clamped_rect(rect.origin.x + pad, rect.origin.y + 10.0, inner_w, 18.0),
        COPY_SECTION_LEDGER,
        12.5,
        style.text_primary,
    ));

    let header_y = rect.origin.y + 34.0;
    let header_h = 26.0;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: clamped_rect(rect.origin.x + pad, header_y, inner_w, header_h),
        radii: [4.0; 4],
        fill: style.sunken_bg,
        stroke: style.none,
        stroke_width: 0.0,
        opacity: 1.0,
    });

    let col_zone = rect.origin.x + pad + 8.0;
    let col_flow = rect.origin.x + pad + inner_w * 0.28;
    let col_bval = rect.origin.x + pad + inner_w * 0.45;
    let col_level = rect.origin.x + pad + inner_w * 0.62;
    let col_status = rect.origin.x + pad + inner_w * 0.80;

    let headers = [
        (col_zone, inner_w * 0.26, copy_value("col_zone")),
        (col_flow, inner_w * 0.16, copy_value("col_flow")),
        (col_bval, inner_w * 0.16, copy_value("col_bvalue")),
        (col_level, inner_w * 0.17, copy_value("col_level")),
        (col_status, inner_w * 0.19, copy_value("col_status")),
    ];
    for (hx, hw, label) in headers {
        cmds.push(Draw2dCommand::text(
            clamped_rect(hx, header_y + 6.0, hw, 15.0),
            label,
            10.5,
            style.text_secondary,
        ));
    }

    let body_top = header_y + header_h + 6.0;
    let body_h = (rect.origin.y + rect.height() - pad - body_top).max(0.0);

    if state.visible_rows.is_empty() {
        let empty_h = 84.0_f32.min(body_h);
        let empty_y = body_top + ((body_h - empty_h) * 0.5).max(0.0);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: clamped_rect(rect.origin.x + pad + 20.0, empty_y, inner_w - 40.0, empty_h),
            radii: [6.0; 4],
            fill: style.sunken_bg,
            stroke: style.border_subtle,
            stroke_width: style.stroke_base,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            clamped_rect(
                rect.origin.x + pad + 32.0,
                empty_y + (empty_h - 18.0) * 0.5,
                (inner_w - 64.0).max(0.0),
                18.0,
            ),
            copy_value("empty_rows"),
            12.0,
            style.text_secondary,
        ));
        return 0;
    }

    let render_count = state.visible_rows.len().min(MAX_RENDER_ROWS);
    let row_h = (body_h / (render_count as f32)).clamp(14.0, 32.0);
    let text_size = if row_h < 18.0 { 9.5 } else { 11.0 };
    let text_offset_y = ((row_h - text_size) * 0.42).max(1.0);

    for (idx, row) in state.visible_rows.iter().take(render_count).enumerate() {
        let ry = body_top + (idx as f32) * row_h;
        let tone = classify_level_tone(&row.3);
        let (pill_bg, pill_stroke, pill_text) = tone_colors(tone, style);

        if idx % 2 == 1 {
            cmds.push(Draw2dCommand::Rect {
                rect: clamped_rect(rect.origin.x + pad, ry, inner_w, row_h),
                fill: style.sunken_bg,
                stroke: style.none,
                stroke_width: 0.0,
                opacity: 0.55,
            });
        } else {
            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(rect.origin.x + pad, ry + row_h),
                end: Vec2::new(rect.origin.x + pad + inner_w, ry + row_h),
                color: style.divider,
                width: 0.75,
                opacity: 0.65,
            });
        }

        cmds.push(Draw2dCommand::text(
            clamped_rect(col_zone, ry + text_offset_y, inner_w * 0.26, row_h),
            row.0.clone(),
            text_size,
            style.text_primary,
        ));
        cmds.push(Draw2dCommand::text(
            clamped_rect(col_flow, ry + text_offset_y, inner_w * 0.16, row_h),
            row.1.clone(),
            text_size,
            style.text_primary,
        ));
        cmds.push(Draw2dCommand::text(
            clamped_rect(col_bval, ry + text_offset_y, inner_w * 0.16, row_h),
            row.2.clone(),
            text_size,
            style.text_secondary,
        ));

        let pill_h = (row_h - 4.0).clamp(11.0, 20.0);
        let pill_y = ry + ((row_h - pill_h) * 0.5).max(0.0);
        let pill_w = (inner_w * 0.16 - 4.0).max(48.0);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: clamped_rect(col_level, pill_y, pill_w, pill_h),
            radii: [4.0; 4],
            fill: pill_bg,
            stroke: pill_stroke,
            stroke_width: 0.85,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            clamped_rect(
                col_level + 6.0,
                pill_y + ((pill_h - text_size) * 0.35).max(0.5),
                pill_w - 10.0,
                pill_h,
            ),
            row.3.clone(),
            (text_size - 0.5).max(8.5),
            pill_text,
        ));
        cmds.push(Draw2dCommand::text(
            clamped_rect(col_status, ry + text_offset_y, inner_w * 0.19, row_h),
            row.4.clone(),
            text_size,
            style.text_secondary,
        ));
    }

    render_count
}

fn push_inspector_column(
    cmds: &mut Vec<Draw2dCommand>,
    state: &DamSafetyLedgerViewState,
    tone_counts: [usize; 4],
    rect: Rect,
    style: &DamThemeStyle,
) {
    let gap = 10.0;
    let pad = 14.0;
    let inner_w = (rect.width() - pad * 2.0).max(0.0);

    let dist_h = 194.0;
    let signoff_h = 136.0;
    let checksum_h = (rect.height() - dist_h - signoff_h - gap * 2.0).max(110.0);

    let dist_rect = clamped_rect(rect.origin.x, rect.origin.y, rect.width(), dist_h);
    push_card(cmds, dist_rect, style);
    cmds.push(Draw2dCommand::text(
        clamped_rect(
            dist_rect.origin.x + pad,
            dist_rect.origin.y + 10.0,
            inner_w,
            18.0,
        ),
        COPY_SECTION_RISK_DIST,
        12.0,
        style.text_primary,
    ));

    let total_visible = state.visible_rows.len().max(1) as f32;
    let level_specs = [
        (copy_value("level_normal"), tone_counts[0], style.status_ok),
        (copy_value("level_watch"), tone_counts[1], style.accent),
        (copy_value("level_alert"), tone_counts[2], style.status_warn),
        (
            copy_value("level_emergency"),
            tone_counts[3],
            style.status_error,
        ),
    ];
    for (idx, (label, count, color)) in level_specs.into_iter().enumerate() {
        let ry = dist_rect.origin.y + 40.0 + (idx as f32) * 35.0;
        cmds.push(Draw2dCommand::text(
            clamped_rect(dist_rect.origin.x + pad, ry, inner_w * 0.62, 14.0),
            label,
            10.5,
            style.text_secondary,
        ));
        cmds.push(Draw2dCommand::text(
            clamped_rect(
                dist_rect.origin.x + pad + inner_w * 0.65,
                ry,
                inner_w * 0.35,
                14.0,
            ),
            format!("{count} {COPY_UNIT_COUNT}"),
            10.5,
            style.text_primary,
        ));
        let bar_y = ry + 17.0;
        cmds.push(Draw2dCommand::RoundedRect {
            rect: clamped_rect(dist_rect.origin.x + pad, bar_y, inner_w, 7.0),
            radii: [3.5; 4],
            fill: style.sunken_bg,
            stroke: style.border_subtle,
            stroke_width: 0.75,
            opacity: 1.0,
        });
        let ratio = if state.visible_rows.is_empty() {
            0.0
        } else {
            (count as f32 / total_visible).clamp(0.0, 1.0)
        };
        let fill_w = (inner_w * ratio).max(0.0);
        if fill_w > 0.5 {
            cmds.push(Draw2dCommand::RoundedRect {
                rect: clamped_rect(dist_rect.origin.x + pad, bar_y, fill_w, 7.0),
                radii: [3.5; 4],
                fill: color,
                stroke: style.none,
                stroke_width: 0.0,
                opacity: 1.0,
            });
        }
    }

    let signoff_y = dist_rect.origin.y + dist_h + gap;
    let signoff_rect = clamped_rect(rect.origin.x, signoff_y, rect.width(), signoff_h);
    push_card(cmds, signoff_rect, style);
    cmds.push(Draw2dCommand::text(
        clamped_rect(
            signoff_rect.origin.x + pad,
            signoff_rect.origin.y + 10.0,
            inner_w,
            18.0,
        ),
        COPY_SECTION_SIGNOFF,
        12.0,
        style.text_primary,
    ));

    let has_pending = state.unclosed_alerts > 0;
    let (badge_bg, badge_stroke, badge_fg, badge_text, hint_text) = if has_pending {
        (
            style.status_warn_soft,
            style.status_warn,
            style.status_warn,
            COPY_SIGNOFF_PENDING,
            COPY_SIGNOFF_HINT_ALERT,
        )
    } else {
        (
            style.status_ok_soft,
            style.status_ok,
            style.status_ok,
            COPY_SIGNOFF_CLEAR,
            COPY_SIGNOFF_HINT_OK,
        )
    };
    cmds.push(Draw2dCommand::RoundedRect {
        rect: clamped_rect(
            signoff_rect.origin.x + pad,
            signoff_rect.origin.y + 38.0,
            inner_w,
            34.0,
        ),
        radii: [6.0; 4],
        fill: badge_bg,
        stroke: badge_stroke,
        stroke_width: style.stroke_base,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        clamped_rect(
            signoff_rect.origin.x + pad + 10.0,
            signoff_rect.origin.y + 47.0,
            (inner_w - 20.0).max(0.0),
            16.0,
        ),
        badge_text,
        11.0,
        badge_fg,
    ));
    cmds.push(Draw2dCommand::text(
        clamped_rect(
            signoff_rect.origin.x + pad,
            signoff_rect.origin.y + 84.0,
            inner_w,
            34.0,
        ),
        hint_text,
        10.0,
        style.text_secondary,
    ));

    let checksum_y = signoff_y + signoff_h + gap;
    let checksum_rect = clamped_rect(rect.origin.x, checksum_y, rect.width(), checksum_h);
    push_card(cmds, checksum_rect, style);
    cmds.push(Draw2dCommand::text(
        clamped_rect(
            checksum_rect.origin.x + pad,
            checksum_rect.origin.y + 10.0,
            inner_w,
            18.0,
        ),
        COPY_SECTION_CHECKSUM,
        12.0,
        style.text_primary,
    ));
    let (cs_bg, cs_stroke, cs_fg, cs_label, cs_desc) = if state.checksum_valid {
        (
            style.status_ok_soft,
            style.status_ok,
            style.status_ok,
            copy_value("checksum_ok"),
            COPY_CHECKSUM_DESC_OK,
        )
    } else {
        (
            style.status_error_soft,
            style.status_error,
            style.status_error,
            copy_value("checksum_err"),
            COPY_CHECKSUM_DESC_ERR,
        )
    };
    cmds.push(Draw2dCommand::RoundedRect {
        rect: clamped_rect(
            checksum_rect.origin.x + pad,
            checksum_rect.origin.y + 38.0,
            inner_w,
            30.0,
        ),
        radii: [6.0; 4],
        fill: cs_bg,
        stroke: cs_stroke,
        stroke_width: style.stroke_base,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        clamped_rect(
            checksum_rect.origin.x + pad + 10.0,
            checksum_rect.origin.y + 45.0,
            (inner_w - 20.0).max(0.0),
            16.0,
        ),
        cs_label,
        11.0,
        cs_fg,
    ));
    cmds.push(Draw2dCommand::text(
        clamped_rect(
            checksum_rect.origin.x + pad,
            checksum_rect.origin.y + 78.0,
            inner_w,
            18.0,
        ),
        cs_desc,
        10.0,
        style.text_secondary,
    ));
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(checksum_rect.origin.x + pad, checksum_rect.origin.y + 102.0),
        end: Vec2::new(
            checksum_rect.origin.x + pad + inner_w,
            checksum_rect.origin.y + 102.0,
        ),
        color: style.divider,
        width: style.stroke_base,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        clamped_rect(
            checksum_rect.origin.x + pad,
            checksum_rect.origin.y + 110.0,
            inner_w,
            16.0,
        ),
        format!("{COPY_COMBINED_LIMIT_LABEL}：{DAMSEEP_COMBINED_MAX_DRAW_COMMANDS}"),
        10.0,
        style.text_secondary,
    ));
}

fn push_footer(
    cmds: &mut Vec<Draw2dCommand>,
    state: &DamSafetyLedgerViewState,
    rows_rendered: usize,
    total_commands_estimate: usize,
    width: f32,
    height: f32,
    pad: f32,
    style: &DamThemeStyle,
) {
    let footer_h = 40.0;
    let footer_y = (height - footer_h).max(0.0);
    cmds.push(Draw2dCommand::Rect {
        rect: clamped_rect(0.0, footer_y, width, footer_h),
        fill: style.panel_bg,
        stroke: style.none,
        stroke_width: 0.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(0.0, footer_y),
        end: Vec2::new(width, footer_y),
        color: style.divider,
        width: style.stroke_base,
        opacity: 1.0,
    });
    let (cs_text, cs_color) = if state.checksum_valid {
        (copy_value("checksum_ok"), style.status_ok)
    } else {
        (copy_value("checksum_err"), style.status_error)
    };
    cmds.push(Draw2dCommand::text(
        clamped_rect(pad, footer_y + 12.0, width * 0.28, 16.0),
        cs_text,
        10.5,
        cs_color,
    ));
    cmds.push(Draw2dCommand::text(
        clamped_rect(width * 0.34, footer_y + 12.0, width * 0.36, 16.0),
        format!(
            "{COPY_FOOTER_RENDERED}：{rows_rendered} / {}",
            state.visible_rows.len()
        ),
        10.5,
        style.text_secondary,
    ));
    let within_budget = total_commands_estimate <= DAM_LEDGER_MAX_DRAW_COMMANDS;
    let (budget_text, budget_color) = if within_budget {
        (COPY_FOOTER_BUDGET_OK, style.status_ok)
    } else {
        (COPY_FOOTER_BUDGET_OVER, style.status_error)
    };
    cmds.push(Draw2dCommand::text(
        clamped_rect(
            (width - pad - 160.0).max(width * 0.72),
            footer_y + 12.0,
            160.0,
            16.0,
        ),
        budget_text,
        10.5,
        budget_color,
    ));
}

pub fn render_dam_safety_ledger_view(
    state: &DamSafetyLedgerViewState,
    width_px: f32,
    height_px: f32,
    theme: DawThemeId,
) -> (Vec<Draw2dCommand>, usize) {
    let style = resolve_theme_style(theme);
    let width = sanitize_dimension(width_px, 1280.0);
    let height = sanitize_dimension(height_px, 760.0);
    let pad = 16.0;
    let tone_counts = count_tones(&state.visible_rows);
    let active_filter = infer_active_filter(&state.visible_rows);

    let mut cmds = Vec::with_capacity(420);
    cmds.push(Draw2dCommand::Rect {
        rect: clamped_rect(0.0, 0.0, width, height),
        fill: style.canvas_bg,
        stroke: style.none,
        stroke_width: 0.0,
        opacity: 1.0,
    });

    push_header(&mut cmds, state, active_filter, width, pad, &style);

    let kpi_rect = clamped_rect(pad, 70.0, (width - pad * 2.0).max(0.0), 56.0);
    push_kpi_strip(&mut cmds, state, tone_counts, kpi_rect, &style);

    let content_top = 138.0;
    let content_h = (height - content_top - 52.0).max(200.0);
    let content_w = (width - pad * 2.0).max(0.0);
    let col_gap = 12.0;
    let left_w = ((content_w - col_gap) * 0.68).max(0.0);
    let right_w = (content_w - col_gap - left_w).max(0.0);

    let table_rect = clamped_rect(pad, content_top, left_w, content_h);
    let rows_rendered = push_ledger_table(&mut cmds, state, table_rect, &style);

    let inspector_rect = clamped_rect(pad + left_w + col_gap, content_top, right_w, content_h);
    push_inspector_column(&mut cmds, state, tone_counts, inspector_rect, &style);

    let projected_total = cmds.len().saturating_add(5);
    push_footer(
        &mut cmds,
        state,
        rows_rendered,
        projected_total,
        width,
        height,
        pad,
        &style,
    );

    let total_commands = cmds.len();
    (cmds, total_commands)
}
