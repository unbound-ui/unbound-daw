use crate::views::studio_theme::{DawThemeId, StudioThemeTokens};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{AlignX, AlignY, Draw2dColor, Draw2dCommand};

use super::copy::{
    COPY_BADGE_COMPLIANT, COPY_BADGE_EXCEEDED, COPY_CHECK_DONE, COPY_CHECK_WARN,
    COPY_CHECKSUM_UNSET, COPY_COL_ACTION, COPY_COL_ID, COPY_COL_STATUS, COPY_FOOTER_BUDGET_OK,
    COPY_FOOTER_RENDERED, COPY_KPI_MAX_LEVEL, COPY_KPI_MIN_RANGE, COPY_KPI_SHUTDOWN,
    COPY_KPI_TOTAL, COPY_METRIC_RANGE_LIMIT, COPY_METRIC_SEL_LIMIT, COPY_METRIC_SPL_LIMIT,
    COPY_PERMIT_PREFIX, COPY_PERMIT_UNSET, COPY_REVIEW_EMPTY, COPY_REVIEW_INTEGRITY,
    COPY_REVIEW_PREWATCH, COPY_REVIEW_THRESHOLD, COPY_SECTION_REVIEW, COPY_SECTION_TABLE,
    COPY_SECTION_THRESHOLD, COPY_STATUS_ALERT, COPY_STATUS_CLEAR, COPY_THEME_DARK, COPY_THEME_HC,
    COPY_THEME_LIGHT, COPY_THEME_WARM, COPY_UNIT_COUNT, COPY_UNIT_DB, COPY_UNIT_METER, copy_value,
};
use super::state::{
    MAX_RENDER_ROWS, MITIGATION_LEDGER_MAX_DRAW_COMMANDS, MarineMitigationLedgerViewState,
    MitigationLedgerFilter, MitigationLedgerRenderStats, MitigationLedgerRowVm,
    MitigationLedgerViewport, REF_EXCLUSION_RADIUS_METERS, REF_SEL_CUM_LIMIT_DB,
    REF_SPL_PK_LIMIT_DB, row_matches_filter, sanitize_dimension, sanitize_non_negative,
    sanitize_ratio,
};

struct LedgerThemeStyle {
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
    on_accent: Draw2dColor,
    status_ok: Draw2dColor,
    status_ok_soft: Draw2dColor,
    status_warn: Draw2dColor,
    status_warn_soft: Draw2dColor,
    status_error: Draw2dColor,
    status_error_soft: Draw2dColor,
    none: Draw2dColor,
}

struct BadgeColors {
    fill: Draw2dColor,
    stroke: Draw2dColor,
    text: Draw2dColor,
}

fn resolve_theme_style(theme: DawThemeId) -> LedgerThemeStyle {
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
    LedgerThemeStyle {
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
        on_accent: Draw2dColor::Token(Token::ON_PRIMARY),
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

fn push_rounded_box(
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

fn push_text(
    cmds: &mut Vec<Draw2dCommand>,
    bounds: Rect,
    text: String,
    font_size: f32,
    color: Draw2dColor,
    weight: u16,
    align_x: AlignX,
) {
    cmds.push(Draw2dCommand::Text {
        bounds,
        text,
        font_size,
        color,
        weight,
        align_x,
        align_y: AlignY::Middle,
        elide: None,
        family: None,
        opacity: 1.0,
    });
}

fn push_line(
    cmds: &mut Vec<Draw2dCommand>,
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
    color: Draw2dColor,
    width: f32,
) {
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(x0, y0),
        end: Vec2::new(x1, y1),
        color,
        width,
        opacity: 1.0,
    });
}

fn push_badge(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    text: String,
    colors: BadgeColors,
    stroke_width: f32,
    font_size: f32,
) {
    push_rounded_box(cmds, rect, 5.0, colors.fill, colors.stroke, stroke_width);
    push_text(
        cmds,
        rect,
        text,
        font_size,
        colors.text,
        600,
        AlignX::Center,
    );
}

struct SummaryMetrics {
    total_count: usize,
    exceeded_count: usize,
    max_sel_db: f32,
    max_spl_db: f32,
    min_range_m: f32,
    has_rows: bool,
}

fn compute_summary_metrics(rows: &[MitigationLedgerRowVm]) -> SummaryMetrics {
    let mut exceeded_count = 0usize;
    let mut max_sel_db = 0.0_f32;
    let mut max_spl_db = 0.0_f32;
    let mut min_range_m = f32::INFINITY;
    for row in rows {
        if row.exceeded {
            exceeded_count = exceeded_count.saturating_add(1);
        }
        let sel = sanitize_non_negative(row.measured_sel_cum_db);
        let spl = sanitize_non_negative(row.measured_spl_pk_db);
        let range = sanitize_non_negative(row.estimated_range_meters);
        if sel > max_sel_db {
            max_sel_db = sel;
        }
        if spl > max_spl_db {
            max_spl_db = spl;
        }
        if range < min_range_m {
            min_range_m = range;
        }
    }
    SummaryMetrics {
        total_count: rows.len(),
        exceeded_count,
        max_sel_db,
        max_spl_db,
        min_range_m: if min_range_m.is_finite() {
            min_range_m
        } else {
            0.0
        },
        has_rows: !rows.is_empty(),
    }
}

fn render_header(
    cmds: &mut Vec<Draw2dCommand>,
    state: &MarineMitigationLedgerViewState,
    metrics: &SummaryMetrics,
    area: Rect,
    style: &LedgerThemeStyle,
) {
    push_rounded_box(
        cmds,
        area,
        8.0,
        style.panel_bg,
        style.border_subtle,
        style.stroke_base,
    );
    push_rounded_box(
        cmds,
        clamped_rect(
            area.origin.x + 12.0,
            area.origin.y + 12.0,
            4.0,
            area.size.y - 24.0,
        ),
        2.0,
        style.accent,
        style.none,
        0.0,
    );
    push_text(
        cmds,
        clamped_rect(area.origin.x + 26.0, area.origin.y + 8.0, 360.0, 24.0),
        String::from(copy_value("panel_title")),
        17.0,
        style.text_primary,
        700,
        AlignX::Left,
    );
    let permit_display = if state.permit_code.trim().is_empty() {
        COPY_PERMIT_UNSET
    } else {
        state.permit_code.trim()
    };
    push_text(
        cmds,
        clamped_rect(area.origin.x + 26.0, area.origin.y + 32.0, 420.0, 18.0),
        format!("{COPY_PERMIT_PREFIX}：{permit_display}"),
        12.0,
        style.text_secondary,
        500,
        AlignX::Left,
    );
    let right_x = area.origin.x + area.size.x;
    let theme_rect = clamped_rect(right_x - 86.0, area.origin.y + 14.0, 72.0, 28.0);
    push_badge(
        cmds,
        theme_rect,
        String::from(style.theme_label),
        BadgeColors {
            fill: style.sunken_bg,
            stroke: style.border_subtle,
            text: style.text_secondary,
        },
        style.stroke_base,
        12.0,
    );
    let (status_colors, status_label) = if metrics.exceeded_count > 0 {
        (
            BadgeColors {
                fill: style.status_error_soft,
                stroke: style.status_error,
                text: style.status_error,
            },
            COPY_STATUS_ALERT,
        )
    } else {
        (
            BadgeColors {
                fill: style.status_ok_soft,
                stroke: style.status_ok,
                text: style.status_ok,
            },
            COPY_STATUS_CLEAR,
        )
    };
    let status_rect = clamped_rect(right_x - 224.0, area.origin.y + 14.0, 128.0, 28.0);
    push_badge(
        cmds,
        status_rect,
        String::from(status_label),
        status_colors,
        style.stroke_base,
        12.0,
    );
}

fn render_kpi_strip(
    cmds: &mut Vec<Draw2dCommand>,
    metrics: &SummaryMetrics,
    filtered_count: usize,
    area: Rect,
    style: &LedgerThemeStyle,
) {
    let gap = 12.0;
    let card_w = ((area.size.x - gap * 3.0) / 4.0).max(80.0);
    let card_h = area.size.y;
    let shutdown_color = if metrics.exceeded_count > 0 {
        style.status_error
    } else {
        style.status_ok
    };
    let range_color = if metrics.has_rows && metrics.min_range_m <= REF_EXCLUSION_RADIUS_METERS {
        style.status_error
    } else {
        style.accent
    };
    let cards = [
        (
            COPY_KPI_TOTAL,
            format!("{} {COPY_UNIT_COUNT}", metrics.total_count),
            format!("当前筛选 {filtered_count} {COPY_UNIT_COUNT}"),
            style.accent,
        ),
        (
            COPY_KPI_SHUTDOWN,
            format!("{} {COPY_UNIT_COUNT}", metrics.exceeded_count),
            format!(
                "合规 {} {COPY_UNIT_COUNT}",
                metrics.total_count.saturating_sub(metrics.exceeded_count)
            ),
            shutdown_color,
        ),
        (
            COPY_KPI_MAX_LEVEL,
            format!("{:.1} {COPY_UNIT_DB}", metrics.max_sel_db),
            format!("峰值 {:.1} {COPY_UNIT_DB}", metrics.max_spl_db),
            style.status_warn,
        ),
        (
            COPY_KPI_MIN_RANGE,
            if metrics.has_rows {
                format!("{:.0} {COPY_UNIT_METER}", metrics.min_range_m)
            } else {
                String::from("—")
            },
            format!(
                "禁区线 {:.0} {COPY_UNIT_METER}",
                REF_EXCLUSION_RADIUS_METERS
            ),
            range_color,
        ),
    ];
    for (idx, (label, primary, sub, accent_color)) in cards.into_iter().enumerate() {
        let x = area.origin.x + idx as f32 * (card_w + gap);
        let rect = clamped_rect(x, area.origin.y, card_w, card_h);
        push_rounded_box(
            cmds,
            rect,
            7.0,
            style.card_bg,
            style.border_subtle,
            style.stroke_base,
        );
        push_rounded_box(
            cmds,
            clamped_rect(x + 12.0, area.origin.y + 10.0, 3.5, card_h - 20.0),
            2.0,
            accent_color,
            style.none,
            0.0,
        );
        push_text(
            cmds,
            clamped_rect(x + 24.0, area.origin.y + 6.0, card_w - 34.0, 18.0),
            String::from(label),
            11.5,
            style.text_secondary,
            500,
            AlignX::Left,
        );
        push_text(
            cmds,
            clamped_rect(x + 24.0, area.origin.y + 24.0, card_w - 34.0, 22.0),
            primary,
            17.0,
            style.text_primary,
            700,
            AlignX::Left,
        );
        push_text(
            cmds,
            clamped_rect(x + 24.0, area.origin.y + 46.0, card_w - 34.0, 16.0),
            sub,
            11.0,
            accent_color,
            500,
            AlignX::Left,
        );
    }
}

fn render_control_bar(
    cmds: &mut Vec<Draw2dCommand>,
    filter: MitigationLedgerFilter,
    area: Rect,
    style: &LedgerThemeStyle,
) {
    push_rounded_box(
        cmds,
        area,
        7.0,
        style.panel_bg,
        style.border_subtle,
        style.stroke_base,
    );
    let filters = [
        (MitigationLedgerFilter::All, copy_value("filter_all")),
        (
            MitigationLedgerFilter::ShutdownOnly,
            copy_value("filter_shutdown"),
        ),
        (
            MitigationLedgerFilter::CompliantOnly,
            copy_value("filter_compliant"),
        ),
    ];
    let pill_w = 96.0;
    let pill_h = 28.0;
    let pill_y = area.origin.y + (area.size.y - pill_h) * 0.5;
    for (idx, (kind, label)) in filters.into_iter().enumerate() {
        let active = kind == filter;
        let x = area.origin.x + 12.0 + idx as f32 * (pill_w + 8.0);
        let rect = clamped_rect(x, pill_y, pill_w, pill_h);
        let (colors, stroke_w) = if active {
            (
                BadgeColors {
                    fill: style.accent_soft,
                    stroke: style.accent,
                    text: style.text_primary,
                },
                style.stroke_strong,
            )
        } else {
            (
                BadgeColors {
                    fill: style.sunken_bg,
                    stroke: style.border_subtle,
                    text: style.text_secondary,
                },
                style.stroke_base,
            )
        };
        push_badge(cmds, rect, String::from(label), colors, stroke_w, 12.0);
    }
    let actions = [
        (
            copy_value("action_shutdown"),
            BadgeColors {
                fill: style.status_error_soft,
                stroke: style.status_error,
                text: style.status_error,
            },
        ),
        (
            copy_value("action_resume"),
            BadgeColors {
                fill: style.status_ok_soft,
                stroke: style.status_ok,
                text: style.status_ok,
            },
        ),
        (
            copy_value("action_export"),
            BadgeColors {
                fill: style.accent,
                stroke: style.accent,
                text: style.on_accent,
            },
        ),
    ];
    let btn_w = 112.0;
    let btn_gap = 8.0;
    let total_btn_w = btn_w * 3.0 + btn_gap * 2.0;
    let start_x = area.origin.x + area.size.x - total_btn_w - 12.0;
    for (idx, (label, colors)) in actions.into_iter().enumerate() {
        let x = start_x + idx as f32 * (btn_w + btn_gap);
        let rect = clamped_rect(x, pill_y, btn_w, pill_h);
        push_badge(
            cmds,
            rect,
            String::from(label),
            colors,
            style.stroke_base,
            12.0,
        );
    }
}

fn render_ledger_table(
    cmds: &mut Vec<Draw2dCommand>,
    filtered_rows: &[&MitigationLedgerRowVm],
    selected_event_id: Option<u64>,
    area: Rect,
    style: &LedgerThemeStyle,
    max_remaining_commands: usize,
) -> usize {
    push_rounded_box(
        cmds,
        area,
        8.0,
        style.card_bg,
        style.border_subtle,
        style.stroke_base,
    );
    push_text(
        cmds,
        clamped_rect(
            area.origin.x + 14.0,
            area.origin.y + 8.0,
            area.size.x - 28.0,
            22.0,
        ),
        String::from(COPY_SECTION_TABLE),
        14.0,
        style.text_primary,
        700,
        AlignX::Left,
    );
    let header_y = area.origin.y + 34.0;
    let header_h = 26.0;
    let inner_x = area.origin.x + 12.0;
    let inner_w = (area.size.x - 24.0).max(120.0);
    push_rounded_box(
        cmds,
        clamped_rect(inner_x, header_y, inner_w, header_h),
        4.0,
        style.panel_bg,
        style.border_subtle,
        style.stroke_base,
    );
    let col_fracs = [0.08_f32, 0.20, 0.12, 0.14, 0.14, 0.18, 0.14];
    let col_headers = [
        COPY_COL_ID,
        copy_value("col_species"),
        copy_value("col_range"),
        copy_value("col_sel"),
        copy_value("col_spl"),
        COPY_COL_ACTION,
        COPY_COL_STATUS,
    ];
    let mut col_x = [0.0_f32; 7];
    let mut col_w = [0.0_f32; 7];
    let mut cursor = inner_x;
    for idx in 0..7 {
        let w = inner_w * col_fracs[idx];
        col_x[idx] = cursor;
        col_w[idx] = w;
        cursor += w;
        let align = if idx == 1 || idx == 5 {
            AlignX::Left
        } else if idx == 6 {
            AlignX::Center
        } else {
            AlignX::Right
        };
        push_text(
            cmds,
            clamped_rect(col_x[idx] + 6.0, header_y, (w - 12.0).max(8.0), header_h),
            String::from(col_headers[idx]),
            11.5,
            style.text_secondary,
            600,
            align,
        );
    }

    let body_y = header_y + header_h + 6.0;
    let body_h = (area.origin.y + area.size.y - body_y - 10.0).max(40.0);
    if filtered_rows.is_empty() {
        let empty_box = clamped_rect(
            inner_x + 24.0,
            body_y + body_h * 0.28,
            (inner_w - 48.0).max(120.0),
            92.0,
        );
        push_rounded_box(
            cmds,
            empty_box,
            8.0,
            style.sunken_bg,
            style.border_subtle,
            style.stroke_base,
        );
        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(
                empty_box.origin.x + empty_box.size.x * 0.5,
                empty_box.origin.y + 28.0,
            ),
            radius: 11.0,
            fill: style.accent_soft,
            stroke: style.accent,
            stroke_width: style.stroke_base,
            opacity: 1.0,
        });
        push_text(
            cmds,
            clamped_rect(
                empty_box.origin.x + 12.0,
                empty_box.origin.y + 46.0,
                empty_box.size.x - 24.0,
                32.0,
            ),
            String::from(copy_value("empty_rows")),
            14.0,
            style.text_secondary,
            600,
            AlignX::Center,
        );
        return 0;
    }

    let cmds_per_row = 9usize;
    let budget_rows = max_remaining_commands / cmds_per_row;
    let render_count = filtered_rows.len().min(MAX_RENDER_ROWS).min(budget_rows);
    if render_count == 0 {
        return 0;
    }
    let row_h = (body_h / render_count as f32).clamp(11.5, 28.0);
    let font_size = if row_h >= 20.0 { 11.5 } else { 9.5 };
    for (idx, row) in filtered_rows.iter().take(render_count).enumerate() {
        let y = body_y + idx as f32 * row_h;
        let selected = selected_event_id == Some(row.event_id);
        let row_fill = if selected {
            style.accent_soft
        } else if idx % 2 == 0 {
            style.sunken_bg
        } else {
            style.card_bg
        };
        let row_stroke = if selected { style.accent } else { style.none };
        let row_stroke_w = if selected { style.stroke_base } else { 0.0 };
        cmds.push(Draw2dCommand::Rect {
            rect: clamped_rect(inner_x, y, inner_w, (row_h - 1.0).max(4.0)),
            fill: row_fill,
            stroke: row_stroke,
            stroke_width: row_stroke_w,
            opacity: 1.0,
        });
        let range = sanitize_non_negative(row.estimated_range_meters);
        let sel = sanitize_non_negative(row.measured_sel_cum_db);
        let spl = sanitize_non_negative(row.measured_spl_pk_db);
        push_text(
            cmds,
            clamped_rect(col_x[0] + 4.0, y, (col_w[0] - 8.0).max(8.0), row_h),
            format!("#{:03}", row.event_id),
            font_size,
            style.text_secondary,
            500,
            AlignX::Right,
        );
        push_text(
            cmds,
            clamped_rect(col_x[1] + 6.0, y, (col_w[1] - 10.0).max(8.0), row_h),
            row.species_label_zh.clone(),
            font_size,
            style.text_primary,
            600,
            AlignX::Left,
        );
        push_text(
            cmds,
            clamped_rect(col_x[2] + 4.0, y, (col_w[2] - 8.0).max(8.0), row_h),
            format!("{range:.0}{COPY_UNIT_METER}"),
            font_size,
            if range <= REF_EXCLUSION_RADIUS_METERS {
                style.status_error
            } else {
                style.text_primary
            },
            500,
            AlignX::Right,
        );
        push_text(
            cmds,
            clamped_rect(col_x[3] + 4.0, y, (col_w[3] - 8.0).max(8.0), row_h),
            format!("{sel:.1}{COPY_UNIT_DB}"),
            font_size,
            if sel >= REF_SEL_CUM_LIMIT_DB {
                style.status_error
            } else {
                style.text_primary
            },
            500,
            AlignX::Right,
        );
        push_text(
            cmds,
            clamped_rect(col_x[4] + 4.0, y, (col_w[4] - 8.0).max(8.0), row_h),
            format!("{spl:.1}{COPY_UNIT_DB}"),
            font_size,
            if spl >= REF_SPL_PK_LIMIT_DB {
                style.status_error
            } else {
                style.text_primary
            },
            500,
            AlignX::Right,
        );
        push_text(
            cmds,
            clamped_rect(col_x[5] + 6.0, y, (col_w[5] - 10.0).max(8.0), row_h),
            row.action_label_zh.clone(),
            font_size,
            style.text_secondary,
            500,
            AlignX::Left,
        );
        let (badge_colors, badge_label) = if row.exceeded {
            (
                BadgeColors {
                    fill: style.status_error_soft,
                    stroke: style.status_error,
                    text: style.status_error,
                },
                COPY_BADGE_EXCEEDED,
            )
        } else {
            (
                BadgeColors {
                    fill: style.status_ok_soft,
                    stroke: style.status_ok,
                    text: style.status_ok,
                },
                COPY_BADGE_COMPLIANT,
            )
        };
        let badge_h = (row_h - 4.0).max(8.0);
        let badge_rect = clamped_rect(
            col_x[6] + 6.0,
            y + (row_h - badge_h) * 0.5,
            (col_w[6] - 12.0).max(24.0),
            badge_h,
        );
        push_badge(
            cmds,
            badge_rect,
            String::from(badge_label),
            badge_colors,
            style.stroke_base,
            (font_size - 1.0).max(8.5),
        );
    }
    render_count
}

fn render_threshold_meter_card(
    cmds: &mut Vec<Draw2dCommand>,
    focus_row: Option<&MitigationLedgerRowVm>,
    area: Rect,
    style: &LedgerThemeStyle,
) {
    push_rounded_box(
        cmds,
        area,
        8.0,
        style.card_bg,
        style.border_subtle,
        style.stroke_base,
    );
    push_text(
        cmds,
        clamped_rect(
            area.origin.x + 14.0,
            area.origin.y + 8.0,
            area.size.x - 28.0,
            22.0,
        ),
        String::from(COPY_SECTION_THRESHOLD),
        14.0,
        style.text_primary,
        700,
        AlignX::Left,
    );
    let (sel_val, spl_val, range_val) = match focus_row {
        Some(row) => (
            sanitize_non_negative(row.measured_sel_cum_db),
            sanitize_non_negative(row.measured_spl_pk_db),
            sanitize_non_negative(row.estimated_range_meters),
        ),
        None => (0.0, 0.0, 0.0),
    };
    let bars = [
        (
            COPY_METRIC_SEL_LIMIT,
            format!("{sel_val:.1} / {REF_SEL_CUM_LIMIT_DB:.0} {COPY_UNIT_DB}"),
            sanitize_ratio(sel_val / 230.0),
            sanitize_ratio(REF_SEL_CUM_LIMIT_DB / 230.0),
            sel_val >= REF_SEL_CUM_LIMIT_DB,
        ),
        (
            COPY_METRIC_SPL_LIMIT,
            format!("{spl_val:.1} / {REF_SPL_PK_LIMIT_DB:.0} {COPY_UNIT_DB}"),
            sanitize_ratio(spl_val / 250.0),
            sanitize_ratio(REF_SPL_PK_LIMIT_DB / 250.0),
            spl_val >= REF_SPL_PK_LIMIT_DB,
        ),
        (
            COPY_METRIC_RANGE_LIMIT,
            format!("{range_val:.0} / {REF_EXCLUSION_RADIUS_METERS:.0} {COPY_UNIT_METER}"),
            sanitize_ratio(range_val / 1500.0),
            sanitize_ratio(REF_EXCLUSION_RADIUS_METERS / 1500.0),
            focus_row.is_some() && range_val <= REF_EXCLUSION_RADIUS_METERS,
        ),
    ];
    let track_x = area.origin.x + 14.0;
    let track_w = (area.size.x - 28.0).max(80.0);
    for (idx, (label, value_text, fill_ratio, threshold_ratio, alert)) in
        bars.into_iter().enumerate()
    {
        let block_y = area.origin.y + 40.0 + idx as f32 * 58.0;
        push_text(
            cmds,
            clamped_rect(track_x, block_y, track_w * 0.56, 18.0),
            String::from(label),
            11.5,
            style.text_secondary,
            500,
            AlignX::Left,
        );
        push_text(
            cmds,
            clamped_rect(track_x + track_w * 0.56, block_y, track_w * 0.44, 18.0),
            value_text,
            11.5,
            if alert {
                style.status_error
            } else {
                style.text_primary
            },
            600,
            AlignX::Right,
        );
        let bar_y = block_y + 24.0;
        let bar_h = 14.0;
        push_rounded_box(
            cmds,
            clamped_rect(track_x, bar_y, track_w, bar_h),
            4.0,
            style.sunken_bg,
            style.border_subtle,
            style.stroke_base,
        );
        let fill_color = if alert {
            style.status_error
        } else {
            style.status_ok
        };
        push_rounded_box(
            cmds,
            clamped_rect(track_x, bar_y, (track_w * fill_ratio).max(2.0), bar_h),
            4.0,
            fill_color,
            style.none,
            0.0,
        );
        let marker_x = track_x + track_w * threshold_ratio;
        push_line(
            cmds,
            marker_x,
            bar_y - 3.0,
            marker_x,
            bar_y + bar_h + 3.0,
            style.status_warn,
            style.stroke_strong,
        );
    }
}

fn render_review_detail_card(
    cmds: &mut Vec<Draw2dCommand>,
    focus_row: Option<&MitigationLedgerRowVm>,
    checksum_present: bool,
    area: Rect,
    style: &LedgerThemeStyle,
) {
    push_rounded_box(
        cmds,
        area,
        8.0,
        style.card_bg,
        style.border_subtle,
        style.stroke_base,
    );
    push_text(
        cmds,
        clamped_rect(
            area.origin.x + 14.0,
            area.origin.y + 8.0,
            area.size.x - 28.0,
            22.0,
        ),
        String::from(COPY_SECTION_REVIEW),
        14.0,
        style.text_primary,
        700,
        AlignX::Left,
    );
    let inner_x = area.origin.x + 14.0;
    let inner_w = (area.size.x - 28.0).max(80.0);
    let summary_rect = clamped_rect(inner_x, area.origin.y + 36.0, inner_w, 66.0);
    push_rounded_box(
        cmds,
        summary_rect,
        6.0,
        style.sunken_bg,
        style.border_subtle,
        style.stroke_base,
    );
    match focus_row {
        Some(row) => {
            push_text(
                cmds,
                clamped_rect(
                    inner_x + 10.0,
                    summary_rect.origin.y + 6.0,
                    inner_w - 20.0,
                    20.0,
                ),
                format!("#{:03}  {}", row.event_id, row.species_label_zh),
                13.0,
                style.text_primary,
                700,
                AlignX::Left,
            );
            push_text(
                cmds,
                clamped_rect(
                    inner_x + 10.0,
                    summary_rect.origin.y + 28.0,
                    inner_w - 20.0,
                    16.0,
                ),
                format!("当前处置：{}", row.action_label_zh),
                11.5,
                style.text_secondary,
                500,
                AlignX::Left,
            );
            push_text(
                cmds,
                clamped_rect(
                    inner_x + 10.0,
                    summary_rect.origin.y + 46.0,
                    inner_w - 20.0,
                    16.0,
                ),
                format!(
                    "距离 {:.0}{COPY_UNIT_METER}  暴露 {:.1}{COPY_UNIT_DB}",
                    sanitize_non_negative(row.estimated_range_meters),
                    sanitize_non_negative(row.measured_sel_cum_db),
                ),
                11.0,
                if row.exceeded {
                    style.status_error
                } else {
                    style.status_ok
                },
                600,
                AlignX::Left,
            );
        }
        None => {
            push_text(
                cmds,
                summary_rect,
                String::from(COPY_REVIEW_EMPTY),
                12.5,
                style.text_secondary,
                500,
                AlignX::Center,
            );
        }
    }
    let checklist = [
        (COPY_REVIEW_PREWATCH, focus_row.is_some()),
        (
            COPY_REVIEW_THRESHOLD,
            focus_row.is_some_and(|row| !row.exceeded),
        ),
        (COPY_REVIEW_INTEGRITY, checksum_present),
    ];
    for (idx, (label, ok)) in checklist.into_iter().enumerate() {
        let y = area.origin.y + 114.0 + idx as f32 * 34.0;
        push_line(
            cmds,
            inner_x,
            y - 4.0,
            inner_x + inner_w,
            y - 4.0,
            style.divider,
            1.0,
        );
        push_text(
            cmds,
            clamped_rect(inner_x, y, inner_w - 78.0, 24.0),
            String::from(label),
            12.0,
            style.text_primary,
            500,
            AlignX::Left,
        );
        let (colors, badge_text) = if ok {
            (
                BadgeColors {
                    fill: style.status_ok_soft,
                    stroke: style.status_ok,
                    text: style.status_ok,
                },
                COPY_CHECK_DONE,
            )
        } else {
            (
                BadgeColors {
                    fill: style.status_warn_soft,
                    stroke: style.status_warn,
                    text: style.status_warn,
                },
                COPY_CHECK_WARN,
            )
        };
        push_badge(
            cmds,
            clamped_rect(inner_x + inner_w - 72.0, y + 1.0, 72.0, 22.0),
            String::from(badge_text),
            colors,
            style.stroke_base,
            11.0,
        );
    }
}

fn render_footer(
    cmds: &mut Vec<Draw2dCommand>,
    checksum_hex: &str,
    rows_rendered: usize,
    filtered_total: usize,
    area: Rect,
    style: &LedgerThemeStyle,
) {
    push_rounded_box(
        cmds,
        area,
        7.0,
        style.panel_bg,
        style.border_subtle,
        style.stroke_base,
    );
    let checksum_display = if checksum_hex.trim().is_empty() {
        COPY_CHECKSUM_UNSET
    } else {
        checksum_hex.trim()
    };
    push_text(
        cmds,
        clamped_rect(area.origin.x + 14.0, area.origin.y + 8.0, 420.0, 24.0),
        format!("{}：{checksum_display}", copy_value("label_checksum")),
        12.0,
        style.text_secondary,
        500,
        AlignX::Left,
    );
    push_text(
        cmds,
        clamped_rect(
            area.origin.x + area.size.x * 0.45,
            area.origin.y + 8.0,
            240.0,
            24.0,
        ),
        format!("{COPY_FOOTER_RENDERED}：{rows_rendered} / {filtered_total} {COPY_UNIT_COUNT}"),
        12.0,
        style.text_secondary,
        500,
        AlignX::Center,
    );
    let budget_rect = clamped_rect(
        area.origin.x + area.size.x - 122.0,
        area.origin.y + 8.0,
        108.0,
        24.0,
    );
    push_badge(
        cmds,
        budget_rect,
        String::from(COPY_FOOTER_BUDGET_OK),
        BadgeColors {
            fill: style.status_ok_soft,
            stroke: style.status_ok,
            text: style.status_ok,
        },
        style.stroke_base,
        11.0,
    );
}

pub fn render_marine_mitigation_ledger_view(
    state: &MarineMitigationLedgerViewState,
    viewport: MitigationLedgerViewport,
    theme: DawThemeId,
) -> (Vec<Draw2dCommand>, MitigationLedgerRenderStats) {
    let style = resolve_theme_style(theme);
    let width = sanitize_dimension(viewport.width, 1280.0);
    let height = sanitize_dimension(viewport.height, 760.0);
    let pad = 16.0;
    let gap = 12.0;
    let content_w = (width - pad * 2.0).max(320.0);

    let filtered_rows: Vec<&MitigationLedgerRowVm> = state
        .rows
        .iter()
        .filter(|row| row_matches_filter(row, state.filter))
        .collect();
    let metrics = compute_summary_metrics(&state.rows);
    let focus_row = state
        .selected_event_id
        .and_then(|id| filtered_rows.iter().copied().find(|row| row.event_id == id))
        .or_else(|| filtered_rows.first().copied());

    let mut cmds = Vec::with_capacity(512);
    cmds.push(Draw2dCommand::Rect {
        rect: clamped_rect(0.0, 0.0, width, height),
        fill: style.canvas_bg,
        stroke: style.none,
        stroke_width: 0.0,
        opacity: 1.0,
    });

    let header_area = clamped_rect(pad, pad, content_w, 56.0);
    render_header(&mut cmds, state, &metrics, header_area, &style);

    let kpi_area = clamped_rect(
        pad,
        header_area.origin.y + header_area.size.y + gap,
        content_w,
        68.0,
    );
    render_kpi_strip(&mut cmds, &metrics, filtered_rows.len(), kpi_area, &style);

    let control_area = clamped_rect(
        pad,
        kpi_area.origin.y + kpi_area.size.y + gap,
        content_w,
        44.0,
    );
    render_control_bar(&mut cmds, state.filter, control_area, &style);

    let footer_h = 40.0;
    let footer_y =
        (height - pad - footer_h).max(control_area.origin.y + control_area.size.y + 120.0);
    let main_y = control_area.origin.y + control_area.size.y + gap;
    let main_h = (footer_y - main_y - gap).max(160.0);

    let right_w = (content_w * 0.30).clamp(280.0, 390.0);
    let left_w = (content_w - right_w - gap).max(320.0);
    let left_area = clamped_rect(pad, main_y, left_w, main_h);
    let right_x = pad + left_w + gap;
    let top_right_h = ((main_h - gap) * 0.49).max(160.0);
    let bottom_right_h = (main_h - gap - top_right_h).max(140.0);
    let top_right_area = clamped_rect(right_x, main_y, right_w, top_right_h);
    let bottom_right_area =
        clamped_rect(right_x, main_y + top_right_h + gap, right_w, bottom_right_h);

    let reserve_after_table = 64usize;
    let remaining_for_table = MITIGATION_LEDGER_MAX_DRAW_COMMANDS
        .saturating_sub(cmds.len())
        .saturating_sub(reserve_after_table);
    let rows_rendered = render_ledger_table(
        &mut cmds,
        &filtered_rows,
        state.selected_event_id,
        left_area,
        &style,
        remaining_for_table,
    );

    render_threshold_meter_card(&mut cmds, focus_row, top_right_area, &style);
    render_review_detail_card(
        &mut cmds,
        focus_row,
        !state.checksum_hex.trim().is_empty(),
        bottom_right_area,
        &style,
    );

    let footer_area = clamped_rect(pad, footer_y, content_w, footer_h);
    render_footer(
        &mut cmds,
        &state.checksum_hex,
        rows_rendered,
        filtered_rows.len(),
        footer_area,
        &style,
    );

    let total_commands = cmds.len();
    let stats = MitigationLedgerRenderStats {
        total_commands,
        rows_rendered,
        within_budget: total_commands <= MITIGATION_LEDGER_MAX_DRAW_COMMANDS,
    };
    (cmds, stats)
}
