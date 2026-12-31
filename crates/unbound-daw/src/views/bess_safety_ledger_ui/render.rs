use crate::views::studio_theme::{DawThemeId, StudioThemeTokens};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use super::copy::{
    COPY_ACTION_HINT_OK, COPY_ACTION_HINT_SUPPRESSION, COPY_CHECKSUM_EMPTY, COPY_CHECKSUM_READY,
    COPY_COMBINED_LIMIT, COPY_DIST_COOLING, COPY_DIST_ISOLATE, COPY_DIST_NORMAL,
    COPY_DIST_SUPPRESSION, COPY_FOOTER_BUDGET_OK, COPY_FOOTER_BUDGET_OVER, COPY_FOOTER_RENDERED,
    COPY_KPI_CHECKSUM, COPY_KPI_ISOLATE, COPY_KPI_SUPPRESSION, COPY_KPI_TOTAL, COPY_SECTION_ACTION,
    COPY_SECTION_AUDIT, COPY_SECTION_DIST, COPY_SECTION_LEDGER, COPY_SELECTED_NONE,
    COPY_SELECTED_PREFIX, COPY_STATION_EMPTY, COPY_STATION_PREFIX, COPY_THEME_DARK, COPY_THEME_HC,
    COPY_THEME_LIGHT, COPY_THEME_WARM, COPY_UNIT_COUNT, copy_value,
};
use super::state::{
    BESS_COMBINED_HARD_CAP, BESS_COMBINED_MAX_DRAW_COMMANDS, BESS_LEDGER_MAX_DRAW_COMMANDS,
    BessLedgerFilter, BessSafetyLedgerRenderStats, BessSafetyLedgerRowVm,
    BessSafetyLedgerViewState, BessSafetyLedgerViewport, BessSeverityTone, MAX_RENDER_ROWS,
    classify_row_tone, count_severity_tones, format_timestamp_ms, row_matches_filter,
    sanitize_dimension,
};

const ROW_COMMAND_RESERVE: usize = 10;
const SIDEBAR_AND_FOOTER_RESERVE: usize = 64;

struct BessThemeStyle {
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

fn resolve_theme_style(theme: DawThemeId) -> BessThemeStyle {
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
    BessThemeStyle {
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

fn tone_colors(
    tone: BessSeverityTone,
    style: &BessThemeStyle,
) -> (Draw2dColor, Draw2dColor, Draw2dColor) {
    match tone {
        BessSeverityTone::Normal => (style.status_ok_soft, style.status_ok, style.status_ok),
        BessSeverityTone::Cooling => (style.accent_soft, style.accent, style.accent),
        BessSeverityTone::Isolate => (style.status_warn_soft, style.status_warn, style.status_warn),
        BessSeverityTone::Suppression => (
            style.status_error_soft,
            style.status_error,
            style.status_error,
        ),
    }
}

fn push_card(cmds: &mut Vec<Draw2dCommand>, rect: Rect, style: &BessThemeStyle) {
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
    style: &BessThemeStyle,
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
    state: &BessSafetyLedgerViewState,
    width: f32,
    pad: f32,
    style: &BessThemeStyle,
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
    let station_display = if state.station_label_zh.trim().is_empty() {
        COPY_STATION_EMPTY
    } else {
        state.station_label_zh.trim()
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

    let pill_w = 114.0;
    let pill_gap = 6.0;
    let filter_start_x = (theme_x - 12.0 - (pill_w * 4.0 + pill_gap * 3.0)).max(pad + 340.0);
    let filters = [
        (BessLedgerFilter::AllEvents, copy_value("filter_all")),
        (
            BessLedgerFilter::CoolingAndAbove,
            copy_value("filter_cooling"),
        ),
        (
            BessLedgerFilter::IsolateAndAbove,
            copy_value("filter_isolate"),
        ),
        (
            BessLedgerFilter::SuppressionOnly,
            copy_value("filter_suppression"),
        ),
    ];
    for (idx, (filter_kind, label)) in filters.iter().enumerate() {
        let px = filter_start_x + (idx as f32) * (pill_w + pill_gap);
        push_filter_pill(
            cmds,
            clamped_rect(px, 15.0, pill_w, 28.0),
            label,
            state.filter == *filter_kind,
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
    soft_color: Draw2dColor,
    style: &BessThemeStyle,
) {
    push_card(cmds, rect, style);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: clamped_rect(
            rect.origin.x + 10.0,
            rect.origin.y + 12.0,
            4.0,
            rect.height() - 24.0,
        ),
        radii: [2.0; 4],
        fill: accent_color,
        stroke: style.none,
        stroke_width: 0.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::RoundedRect {
        rect: clamped_rect(
            rect.origin.x + rect.width() - 34.0,
            rect.origin.y + 12.0,
            22.0,
            22.0,
        ),
        radii: [11.0; 4],
        fill: soft_color,
        stroke: accent_color,
        stroke_width: style.stroke_base,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        clamped_rect(
            rect.origin.x + 22.0,
            rect.origin.y + 11.0,
            rect.width() - 62.0,
            16.0,
        ),
        label,
        10.5,
        style.text_secondary,
    ));
    cmds.push(Draw2dCommand::text(
        clamped_rect(
            rect.origin.x + 22.0,
            rect.origin.y + 34.0,
            rect.width() - 34.0,
            24.0,
        ),
        value_text,
        17.0,
        accent_color,
    ));
}

fn push_kpi_row(
    cmds: &mut Vec<Draw2dCommand>,
    state: &BessSafetyLedgerViewState,
    tones: [usize; 4],
    width: f32,
    pad: f32,
    y: f32,
    style: &BessThemeStyle,
) {
    let gap = 12.0;
    let card_w = ((width - pad * 2.0 - gap * 3.0) / 4.0).max(120.0);
    let card_h = 72.0;

    let total_count = state.rows.len();
    let suppression_count = tones[3];
    let isolate_and_above = tones[2].saturating_add(tones[3]);
    let has_checksum = !state.checksum_hex.trim().is_empty();

    push_kpi_card(
        cmds,
        clamped_rect(pad, y, card_w, card_h),
        COPY_KPI_TOTAL,
        format!("{total_count} {COPY_UNIT_COUNT}"),
        style.accent,
        style.accent_soft,
        style,
    );
    push_kpi_card(
        cmds,
        clamped_rect(pad + (card_w + gap), y, card_w, card_h),
        COPY_KPI_SUPPRESSION,
        format!("{suppression_count} {COPY_UNIT_COUNT}"),
        if suppression_count > 0 {
            style.status_error
        } else {
            style.status_ok
        },
        if suppression_count > 0 {
            style.status_error_soft
        } else {
            style.status_ok_soft
        },
        style,
    );
    push_kpi_card(
        cmds,
        clamped_rect(pad + (card_w + gap) * 2.0, y, card_w, card_h),
        COPY_KPI_ISOLATE,
        format!("{isolate_and_above} {COPY_UNIT_COUNT}"),
        if isolate_and_above > 0 {
            style.status_warn
        } else {
            style.status_ok
        },
        if isolate_and_above > 0 {
            style.status_warn_soft
        } else {
            style.status_ok_soft
        },
        style,
    );
    push_kpi_card(
        cmds,
        clamped_rect(pad + (card_w + gap) * 3.0, y, card_w, card_h),
        COPY_KPI_CHECKSUM,
        String::from(if has_checksum {
            COPY_CHECKSUM_READY
        } else {
            COPY_CHECKSUM_EMPTY
        }),
        if has_checksum {
            style.status_ok
        } else {
            style.status_warn
        },
        if has_checksum {
            style.status_ok_soft
        } else {
            style.status_warn_soft
        },
        style,
    );
}

fn push_ledger_table(
    cmds: &mut Vec<Draw2dCommand>,
    filtered_rows: &[&BessSafetyLedgerRowVm],
    selected_event_id: Option<u64>,
    rect: Rect,
    style: &BessThemeStyle,
) -> usize {
    push_card(cmds, rect, style);

    cmds.push(Draw2dCommand::text(
        clamped_rect(rect.origin.x + 14.0, rect.origin.y + 12.0, 320.0, 20.0),
        COPY_SECTION_LEDGER,
        13.0,
        style.text_primary,
    ));
    let count_badge_w = 104.0;
    let count_badge_x = rect.origin.x + rect.width() - count_badge_w - 14.0;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: clamped_rect(count_badge_x, rect.origin.y + 9.0, count_badge_w, 22.0),
        radii: [5.0; 4],
        fill: style.sunken_bg,
        stroke: style.border_subtle,
        stroke_width: style.stroke_base,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        clamped_rect(
            count_badge_x + 8.0,
            rect.origin.y + 13.0,
            count_badge_w - 16.0,
            14.0,
        ),
        format!("{} {COPY_UNIT_COUNT}", filtered_rows.len()),
        10.0,
        style.text_secondary,
    ));

    let header_y = rect.origin.y + 40.0;
    let header_h = 28.0;
    cmds.push(Draw2dCommand::Rect {
        rect: clamped_rect(
            rect.origin.x + 1.0,
            header_y,
            (rect.width() - 2.0).max(0.0),
            header_h,
        ),
        fill: style.sunken_bg,
        stroke: style.none,
        stroke_width: 0.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(rect.origin.x + 1.0, header_y + header_h),
        end: Vec2::new(rect.origin.x + rect.width() - 1.0, header_y + header_h),
        color: style.divider,
        width: style.stroke_base,
        opacity: 1.0,
    });

    let inner_x = rect.origin.x + 14.0;
    let inner_w = (rect.width() - 28.0).max(200.0);
    let col_offsets = [0.0, 0.14, 0.39, 0.56, 0.79];
    let col_widths = [0.13, 0.24, 0.16, 0.22, 0.20];
    let col_keys = [
        "col_time",
        "col_rack",
        "col_temp",
        "col_action",
        "col_status",
    ];
    for idx in 0..5 {
        cmds.push(Draw2dCommand::text(
            clamped_rect(
                inner_x + inner_w * col_offsets[idx],
                header_y + 7.0,
                inner_w * col_widths[idx],
                15.0,
            ),
            copy_value(col_keys[idx]),
            10.5,
            style.text_secondary,
        ));
    }

    let body_top = header_y + header_h + 6.0;
    let body_bottom = rect.origin.y + rect.height() - 10.0;
    let avail_h = (body_bottom - body_top).max(0.0);

    if filtered_rows.is_empty() {
        let empty_w = (rect.width() - 64.0).max(160.0);
        let empty_h = 64.0;
        let empty_x = rect.origin.x + (rect.width() - empty_w) * 0.5;
        let empty_y = body_top + ((avail_h - empty_h) * 0.4).max(12.0);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: clamped_rect(empty_x, empty_y, empty_w, empty_h),
            radii: [7.0; 4],
            fill: style.sunken_bg,
            stroke: style.border_subtle,
            stroke_width: style.stroke_base,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            clamped_rect(
                empty_x + 20.0,
                empty_y + 23.0,
                (empty_w - 40.0).max(0.0),
                18.0,
            ),
            copy_value("empty_rows"),
            12.0,
            style.text_secondary,
        ));
        return 0;
    }

    let row_h = 30.0;
    let max_by_height = (avail_h / row_h).floor().max(1.0) as usize;
    let max_rows = filtered_rows.len().min(MAX_RENDER_ROWS).min(max_by_height);
    let mut rendered = 0usize;

    for (idx, row) in filtered_rows.iter().take(max_rows).enumerate() {
        if cmds.len() + ROW_COMMAND_RESERVE + SIDEBAR_AND_FOOTER_RESERVE
            > BESS_LEDGER_MAX_DRAW_COMMANDS
        {
            break;
        }
        let ry = body_top + (idx as f32) * row_h;
        let is_selected = selected_event_id == Some(row.event_id);
        let tone = classify_row_tone(row);
        let (soft_bg, tone_stroke, tone_text) = tone_colors(tone, style);

        let row_fill = if is_selected {
            style.accent_soft
        } else if idx % 2 == 1 {
            style.sunken_bg
        } else {
            style.none
        };
        let row_stroke = if is_selected {
            style.accent
        } else {
            style.none
        };
        cmds.push(Draw2dCommand::RoundedRect {
            rect: clamped_rect(
                rect.origin.x + 8.0,
                ry + 1.0,
                (rect.width() - 16.0).max(0.0),
                row_h - 3.0,
            ),
            radii: [4.0; 4],
            fill: row_fill,
            stroke: row_stroke,
            stroke_width: if is_selected { style.stroke_base } else { 0.0 },
            opacity: 1.0,
        });

        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(inner_x + 4.0, ry + row_h * 0.5),
            radius: 3.5,
            fill: tone_stroke,
            stroke: style.none,
            stroke_width: 0.0,
            opacity: 1.0,
        });

        cmds.push(Draw2dCommand::text(
            clamped_rect(
                inner_x + 14.0,
                ry + 7.0,
                inner_w * col_widths[0] - 14.0,
                15.0,
            ),
            format_timestamp_ms(row.timestamp_ms),
            10.5,
            style.text_secondary,
        ));
        cmds.push(Draw2dCommand::text(
            clamped_rect(
                inner_x + inner_w * col_offsets[1],
                ry + 7.0,
                inner_w * col_widths[1],
                15.0,
            ),
            row.rack_label_zh.as_str(),
            10.5,
            style.text_primary,
        ));
        cmds.push(Draw2dCommand::text(
            clamped_rect(
                inner_x + inner_w * col_offsets[2],
                ry + 7.0,
                inner_w * col_widths[2],
                15.0,
            ),
            row.peak_temp_label_zh.as_str(),
            10.5,
            style.text_primary,
        ));

        let badge_x = inner_x + inner_w * col_offsets[3];
        let badge_w = (inner_w * col_widths[3] - 10.0).max(76.0);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: clamped_rect(badge_x, ry + 4.0, badge_w, 21.0),
            radii: [5.0; 4],
            fill: soft_bg,
            stroke: tone_stroke,
            stroke_width: style.stroke_base,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            clamped_rect(badge_x + 7.0, ry + 7.0, (badge_w - 14.0).max(0.0), 15.0),
            row.action_label_zh.as_str(),
            10.0,
            tone_text,
        ));

        cmds.push(Draw2dCommand::text(
            clamped_rect(
                inner_x + inner_w * col_offsets[4],
                ry + 7.0,
                inner_w * col_widths[4],
                15.0,
            ),
            row.status_label_zh.as_str(),
            10.5,
            if is_selected {
                style.accent
            } else {
                style.text_secondary
            },
        ));
        rendered = rendered.saturating_add(1);
    }
    rendered
}

fn push_distribution_card(
    cmds: &mut Vec<Draw2dCommand>,
    tones: [usize; 4],
    total: usize,
    rect: Rect,
    style: &BessThemeStyle,
) {
    push_card(cmds, rect, style);
    cmds.push(Draw2dCommand::text(
        clamped_rect(
            rect.origin.x + 14.0,
            rect.origin.y + 12.0,
            rect.width() - 28.0,
            18.0,
        ),
        COPY_SECTION_DIST,
        12.5,
        style.text_primary,
    ));

    let items = [
        (COPY_DIST_NORMAL, tones[0], style.status_ok),
        (COPY_DIST_COOLING, tones[1], style.accent),
        (COPY_DIST_ISOLATE, tones[2], style.status_warn),
        (COPY_DIST_SUPPRESSION, tones[3], style.status_error),
    ];
    let denom = total.max(1) as f32;
    let bar_x = rect.origin.x + 14.0;
    let bar_w = (rect.width() - 28.0).max(60.0);

    for (idx, (label, count, color)) in items.iter().enumerate() {
        let row_y = rect.origin.y + 40.0 + (idx as f32) * 32.0;
        cmds.push(Draw2dCommand::text(
            clamped_rect(bar_x, row_y, bar_w * 0.65, 14.0),
            *label,
            10.5,
            style.text_secondary,
        ));
        cmds.push(Draw2dCommand::text(
            clamped_rect(bar_x + bar_w * 0.72, row_y, bar_w * 0.28, 14.0),
            format!("{count} {COPY_UNIT_COUNT}"),
            10.5,
            style.text_primary,
        ));
        cmds.push(Draw2dCommand::RoundedRect {
            rect: clamped_rect(bar_x, row_y + 17.0, bar_w, 7.0),
            radii: [3.5; 4],
            fill: style.sunken_bg,
            stroke: style.none,
            stroke_width: 0.0,
            opacity: 1.0,
        });
        let ratio = ((*count as f32) / denom).clamp(0.0, 1.0);
        let fill_w = (bar_w * ratio).max(if *count > 0 { 6.0 } else { 0.0 });
        cmds.push(Draw2dCommand::RoundedRect {
            rect: clamped_rect(bar_x, row_y + 17.0, fill_w, 7.0),
            radii: [3.5; 4],
            fill: *color,
            stroke: style.none,
            stroke_width: 0.0,
            opacity: 1.0,
        });
    }
}

fn push_action_card(
    cmds: &mut Vec<Draw2dCommand>,
    state: &BessSafetyLedgerViewState,
    has_suppression: bool,
    rect: Rect,
    style: &BessThemeStyle,
) {
    push_card(cmds, rect, style);
    cmds.push(Draw2dCommand::text(
        clamped_rect(
            rect.origin.x + 14.0,
            rect.origin.y + 12.0,
            rect.width() - 28.0,
            18.0,
        ),
        COPY_SECTION_ACTION,
        12.5,
        style.text_primary,
    ));

    let selected_label = match state.selected_event_id {
        Some(id) => format!("{COPY_SELECTED_PREFIX}：#{id}"),
        None => String::from(COPY_SELECTED_NONE),
    };
    cmds.push(Draw2dCommand::text(
        clamped_rect(
            rect.origin.x + 14.0,
            rect.origin.y + 38.0,
            rect.width() - 28.0,
            16.0,
        ),
        selected_label,
        10.5,
        style.accent,
    ));

    let hint = if has_suppression {
        COPY_ACTION_HINT_SUPPRESSION
    } else {
        COPY_ACTION_HINT_OK
    };
    cmds.push(Draw2dCommand::text(
        clamped_rect(
            rect.origin.x + 14.0,
            rect.origin.y + 60.0,
            rect.width() - 28.0,
            28.0,
        ),
        hint,
        10.0,
        if has_suppression {
            style.status_warn
        } else {
            style.text_secondary
        },
    ));

    let btn_x = rect.origin.x + 14.0;
    let btn_w = (rect.width() - 28.0).max(80.0);
    let buttons = [
        (
            copy_value("action_confirm"),
            style.status_error_soft,
            style.status_error,
            style.status_error,
        ),
        (
            copy_value("action_close"),
            style.status_ok_soft,
            style.status_ok,
            style.status_ok,
        ),
        (
            copy_value("action_export"),
            style.accent_soft,
            style.accent,
            style.accent,
        ),
    ];
    for (idx, (label, fill, stroke, text_color)) in buttons.iter().enumerate() {
        let by = rect.origin.y + 96.0 + (idx as f32) * 34.0;
        cmds.push(Draw2dCommand::RoundedRect {
            rect: clamped_rect(btn_x, by, btn_w, 26.0),
            radii: [6.0; 4],
            fill: *fill,
            stroke: *stroke,
            stroke_width: style.stroke_base,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            clamped_rect(btn_x + 12.0, by + 5.0, (btn_w - 24.0).max(0.0), 16.0),
            *label,
            10.5,
            *text_color,
        ));
    }
}

fn push_audit_card(
    cmds: &mut Vec<Draw2dCommand>,
    state: &BessSafetyLedgerViewState,
    rect: Rect,
    style: &BessThemeStyle,
) {
    push_card(cmds, rect, style);
    cmds.push(Draw2dCommand::text(
        clamped_rect(
            rect.origin.x + 14.0,
            rect.origin.y + 12.0,
            rect.width() - 28.0,
            18.0,
        ),
        COPY_SECTION_AUDIT,
        12.5,
        style.text_primary,
    ));
    cmds.push(Draw2dCommand::text(
        clamped_rect(
            rect.origin.x + 14.0,
            rect.origin.y + 38.0,
            rect.width() - 28.0,
            15.0,
        ),
        copy_value("label_checksum"),
        10.0,
        style.text_secondary,
    ));
    let checksum_display = if state.checksum_hex.trim().is_empty() {
        String::from(COPY_CHECKSUM_EMPTY)
    } else {
        state.checksum_hex.trim().chars().take(28).collect()
    };
    cmds.push(Draw2dCommand::RoundedRect {
        rect: clamped_rect(
            rect.origin.x + 14.0,
            rect.origin.y + 56.0,
            rect.width() - 28.0,
            26.0,
        ),
        radii: [5.0; 4],
        fill: style.sunken_bg,
        stroke: style.border_subtle,
        stroke_width: style.stroke_base,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        clamped_rect(
            rect.origin.x + 22.0,
            rect.origin.y + 62.0,
            rect.width() - 44.0,
            15.0,
        ),
        checksum_display,
        10.0,
        style.text_primary,
    ));
    cmds.push(Draw2dCommand::text(
        clamped_rect(
            rect.origin.x + 14.0,
            rect.origin.y + 92.0,
            rect.width() - 28.0,
            15.0,
        ),
        format!(
            "{COPY_COMBINED_LIMIT}：{BESS_COMBINED_MAX_DRAW_COMMANDS} / {BESS_COMBINED_HARD_CAP}"
        ),
        10.0,
        style.text_secondary,
    ));
}

fn push_footer(
    cmds: &mut Vec<Draw2dCommand>,
    width: f32,
    height: f32,
    pad: f32,
    rows_rendered: usize,
    filtered_total: usize,
    style: &BessThemeStyle,
) {
    let footer_h = 34.0;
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
    cmds.push(Draw2dCommand::text(
        clamped_rect(pad, footer_y + 9.0, 320.0, 16.0),
        format!("{COPY_FOOTER_RENDERED}：{rows_rendered} / {filtered_total} {COPY_UNIT_COUNT}"),
        10.5,
        style.text_secondary,
    ));
    let projected_total = cmds.len().saturating_add(1);
    let within = projected_total <= BESS_LEDGER_MAX_DRAW_COMMANDS;
    let budget_label = if within {
        COPY_FOOTER_BUDGET_OK
    } else {
        COPY_FOOTER_BUDGET_OVER
    };
    cmds.push(Draw2dCommand::text(
        clamped_rect(
            (width - pad - 240.0).max(pad + 320.0),
            footer_y + 9.0,
            240.0,
            16.0,
        ),
        format!("{budget_label}（{projected_total} / {BESS_LEDGER_MAX_DRAW_COMMANDS}）"),
        10.5,
        if within {
            style.status_ok
        } else {
            style.status_error
        },
    ));
}

pub fn render_bess_safety_ledger_view(
    state: &BessSafetyLedgerViewState,
    viewport: BessSafetyLedgerViewport,
    theme: DawThemeId,
) -> (Vec<Draw2dCommand>, BessSafetyLedgerRenderStats) {
    let width = sanitize_dimension(viewport.width, 1280.0);
    let height = sanitize_dimension(viewport.height, 760.0);
    let pad = 16.0;
    let style = resolve_theme_style(theme);

    let mut cmds = Vec::with_capacity(256);
    cmds.push(Draw2dCommand::Rect {
        rect: clamped_rect(0.0, 0.0, width, height),
        fill: style.canvas_bg,
        stroke: style.none,
        stroke_width: 0.0,
        opacity: 1.0,
    });

    let tones = count_severity_tones(&state.rows);
    let filtered_rows: Vec<&BessSafetyLedgerRowVm> = state
        .rows
        .iter()
        .filter(|row| row_matches_filter(row, state.filter))
        .collect();

    push_header(&mut cmds, state, width, pad, &style);
    push_kpi_row(&mut cmds, state, tones, width, pad, 70.0, &style);

    let body_y = 154.0;
    let footer_h = 34.0;
    let body_h = (height - body_y - footer_h - 12.0).max(160.0);
    let sidebar_w = (width * 0.27).clamp(260.0, 340.0);
    let main_w = (width - pad * 2.0 - sidebar_w - 12.0).max(320.0);

    let rows_rendered = push_ledger_table(
        &mut cmds,
        &filtered_rows,
        state.selected_event_id,
        clamped_rect(pad, body_y, main_w, body_h),
        &style,
    );

    let side_x = pad + main_w + 12.0;
    let dist_h = 176.0;
    let action_h = 204.0;
    let audit_y = body_y + dist_h + 12.0 + action_h + 12.0;
    let audit_h = (body_y + body_h - audit_y).max(120.0);

    push_distribution_card(
        &mut cmds,
        tones,
        state.rows.len(),
        clamped_rect(side_x, body_y, sidebar_w, dist_h),
        &style,
    );
    push_action_card(
        &mut cmds,
        state,
        tones[3] > 0,
        clamped_rect(side_x, body_y + dist_h + 12.0, sidebar_w, action_h),
        &style,
    );
    push_audit_card(
        &mut cmds,
        state,
        clamped_rect(side_x, audit_y, sidebar_w, audit_h),
        &style,
    );

    push_footer(
        &mut cmds,
        width,
        height,
        pad,
        rows_rendered,
        filtered_rows.len(),
        &style,
    );

    let total_commands = cmds.len();
    let stats = BessSafetyLedgerRenderStats {
        total_commands,
        rows_rendered,
        within_budget: total_commands <= BESS_LEDGER_MAX_DRAW_COMMANDS,
    };
    (cmds, stats)
}
