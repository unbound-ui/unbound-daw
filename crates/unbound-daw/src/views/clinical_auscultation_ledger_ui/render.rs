use crate::views::studio_theme::{DawThemeId, StudioThemeTokens};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use super::copy::{
    COPY_ACTION_EXPORT_CSV, COPY_ACTION_RECAPTURE, COPY_ACTION_VERIFY, COPY_ARCHIVE_SUMMARY_PREFIX,
    COPY_COL_CRACKLE, COPY_COL_ID, COPY_COL_MURMUR, COPY_COL_REVIEW, COPY_COL_SEVERITY,
    COPY_COL_SITE, COPY_COL_WHEEZE, COPY_DEFAULT_CASE_ID, COPY_EMPTY_CHECKSUM, COPY_EMPTY_ROWS,
    COPY_FILTER_ABNORMAL, COPY_FILTER_ALL, COPY_FILTER_NORMAL, COPY_KPI_NORMAL, COPY_KPI_PRIORITY,
    COPY_KPI_REVIEW, COPY_KPI_TOTAL, COPY_LABEL_CHECKSUM, COPY_NO_SELECTION, COPY_PANEL_TITLE,
    COPY_REVIEW_ARCHIVED, COPY_REVIEW_PENDING, COPY_SECTION_LEDGER, COPY_SELECTED_PREFIX,
    COPY_SEVERITY_REVIEW_KW, COPY_UNIT_ITEM, COPY_UNIT_PER_BREATH,
};
use super::state::{
    CLINICAL_LEDGER_MAX_DRAW_COMMANDS, CLINICAL_LEDGER_MAX_VISIBLE_ROWS,
    ClinicalAuscultationLedgerViewState, ClinicalLedgerFilter, ClinicalLedgerRenderStats,
    ClinicalLedgerRowVm, ClinicalLedgerViewport,
};

const OUTER_PAD: f32 = 16.0;
const SECTION_GAP: f32 = 12.0;
const TOP_BAR_H: f32 = 50.0;
const OVERVIEW_H: f32 = 114.0;
const FOOTER_H: f32 = 96.0;
const HEADER_ROW_H: f32 = 28.0;
const DATA_ROW_H: f32 = 30.0;
const MAX_COMMANDS_PER_ROW: usize = 11;
const RESERVED_FOOTER_COMMANDS: usize = 24;

fn clamped_rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::new(x, y, w.max(0.0), h.max(0.0))
}

fn none_color() -> Draw2dColor {
    Draw2dColor::Token(Token::NONE)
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

fn push_divider(cmds: &mut Vec<Draw2dCommand>, x0: f32, x1: f32, y: f32, color: Draw2dColor) {
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(x0, y),
        end: Vec2::new(x1, y),
        color,
        width: 1.0,
        opacity: 1.0,
    });
}

fn filter_label(filter: ClinicalLedgerFilter) -> &'static str {
    match filter {
        ClinicalLedgerFilter::AllSites => COPY_FILTER_ALL,
        ClinicalLedgerFilter::NormalOnly => COPY_FILTER_NORMAL,
        ClinicalLedgerFilter::AbnormalOnly => COPY_FILTER_ABNORMAL,
    }
}

fn severity_colors(
    row: &ClinicalLedgerRowVm,
    tokens: &StudioThemeTokens,
) -> (Draw2dColor, Draw2dColor) {
    if row.is_priority() {
        (
            tokens.status.error.to_draw2d(),
            tokens.status.error_soft.to_draw2d(),
        )
    } else if row.is_borderline()
        || row.needs_review
        || row.severity_label_zh.contains(COPY_SEVERITY_REVIEW_KW)
    {
        (
            tokens.status.warning.to_draw2d(),
            tokens.status.warning_soft.to_draw2d(),
        )
    } else {
        (
            tokens.status.success.to_draw2d(),
            tokens.status.success_soft.to_draw2d(),
        )
    }
}

fn render_top_bar(
    cmds: &mut Vec<Draw2dCommand>,
    state: &ClinicalAuscultationLedgerViewState,
    tokens: &StudioThemeTokens,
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

    let (_, _, review_count, priority_count) = state.summary_counts();
    let indicator_color = if priority_count > 0 {
        tokens.status.error.to_draw2d()
    } else if review_count > 0 {
        tokens.status.warning.to_draw2d()
    } else {
        tokens.status.success.to_draw2d()
    };

    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(x + 20.0, y + TOP_BAR_H * 0.5),
        radius: 5.5,
        fill: indicator_color,
        stroke: none_color(),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        clamped_rect(x + 36.0, y + 13.0, (w * 0.48).max(140.0), 24.0),
        COPY_PANEL_TITLE,
        15.5,
        tokens.text.primary.to_draw2d(),
    ));

    let badge_y = y + 11.0;
    let case_w = (w * 0.24).clamp(150.0, 260.0);
    let case_x = x + w - case_w - 14.0;
    push_card(
        cmds,
        clamped_rect(case_x, badge_y, case_w, 28.0),
        6.0,
        tokens.accent.soft.to_draw2d(),
        tokens.accent.selection_border.to_draw2d(),
        1.0,
    );
    let case_label = if state.archive_case_id.trim().is_empty() {
        COPY_DEFAULT_CASE_ID
    } else {
        state.archive_case_id.as_str()
    };
    cmds.push(Draw2dCommand::text(
        clamped_rect(case_x + 10.0, badge_y + 6.0, (case_w - 20.0).max(0.0), 18.0),
        case_label,
        11.5,
        tokens.text.primary.to_draw2d(),
    ));

    let mode_w = (w * 0.16).clamp(112.0, 180.0);
    let mode_x = case_x - mode_w - 10.0;
    push_card(
        cmds,
        clamped_rect(mode_x, badge_y, mode_w, 28.0),
        6.0,
        tokens.surface.overlay.to_draw2d(),
        tokens.border.subtle.to_draw2d(),
        1.0,
    );
    cmds.push(Draw2dCommand::text(
        clamped_rect(mode_x + 10.0, badge_y + 6.0, (mode_w - 20.0).max(0.0), 18.0),
        filter_label(state.filter),
        11.5,
        tokens.text.secondary.to_draw2d(),
    ));
}

fn render_overview_and_filters(
    cmds: &mut Vec<Draw2dCommand>,
    state: &ClinicalAuscultationLedgerViewState,
    tokens: &StudioThemeTokens,
    x: f32,
    y: f32,
    w: f32,
) {
    push_card(
        cmds,
        clamped_rect(x, y, w, OVERVIEW_H),
        8.0,
        tokens.surface.card.to_draw2d(),
        tokens.border.subtle.to_draw2d(),
        1.0,
    );

    let (total, normal_count, review_count, priority_count) = state.summary_counts();
    let non_priority_review = review_count.saturating_sub(priority_count);

    let inner_x = x + 14.0;
    let inner_w = (w - 28.0).max(0.0);
    let gap = 10.0;
    let kpi_w = ((inner_w - gap * 3.0) / 4.0).max(0.0);
    let kpi_y = y + 12.0;
    let kpi_h = 50.0;

    let cards: [(&str, usize, Draw2dColor, Draw2dColor); 4] = [
        (
            COPY_KPI_TOTAL,
            total,
            tokens.accent.primary.to_draw2d(),
            tokens.accent.soft.to_draw2d(),
        ),
        (
            COPY_KPI_NORMAL,
            normal_count,
            tokens.status.success.to_draw2d(),
            tokens.status.success_soft.to_draw2d(),
        ),
        (
            COPY_KPI_REVIEW,
            review_count,
            tokens.status.warning.to_draw2d(),
            tokens.status.warning_soft.to_draw2d(),
        ),
        (
            COPY_KPI_PRIORITY,
            priority_count,
            tokens.status.error.to_draw2d(),
            tokens.status.error_soft.to_draw2d(),
        ),
    ];

    for (idx, &(label, count, fg, bg)) in cards.iter().enumerate() {
        let cx = inner_x + idx as f32 * (kpi_w + gap);
        push_card(
            cmds,
            clamped_rect(cx, kpi_y, kpi_w, kpi_h),
            6.0,
            bg,
            fg,
            1.0,
        );
        cmds.push(Draw2dCommand::text(
            clamped_rect(cx + 12.0, kpi_y + 7.0, (kpi_w - 24.0).max(0.0), 16.0),
            label,
            11.0,
            tokens.text.secondary.to_draw2d(),
        ));
        let count_text = format!("{count} {COPY_UNIT_ITEM}");
        cmds.push(Draw2dCommand::text(
            clamped_rect(cx + 12.0, kpi_y + 25.0, (kpi_w - 24.0).max(0.0), 18.0),
            count_text,
            14.0,
            fg,
        ));
    }

    let filter_y = y + 73.0;
    let filter_h = 28.0;
    let pills_total_w = (inner_w * 0.36).clamp(240.0, 390.0);
    let pill_gap = 8.0;
    let pill_w = ((pills_total_w - pill_gap * 2.0) / 3.0).max(68.0);

    for (idx, &filter_item) in ClinicalLedgerFilter::ALL.iter().enumerate() {
        let px = inner_x + idx as f32 * (pill_w + pill_gap);
        let active = state.filter == filter_item;
        let (fill, stroke, text_color) = if active {
            (
                tokens.accent.primary.to_draw2d(),
                tokens.accent.hover.to_draw2d(),
                tokens.text.on_accent.to_draw2d(),
            )
        } else {
            (
                tokens.surface.overlay.to_draw2d(),
                tokens.border.subtle.to_draw2d(),
                tokens.text.secondary.to_draw2d(),
            )
        };
        push_card(
            cmds,
            clamped_rect(px, filter_y, pill_w, filter_h),
            6.0,
            fill,
            stroke,
            1.0,
        );
        cmds.push(Draw2dCommand::text(
            clamped_rect(px + 8.0, filter_y + 6.0, (pill_w - 16.0).max(0.0), 16.0),
            filter_label(filter_item),
            11.0,
            text_color,
        ));
    }

    let bar_x = inner_x + pills_total_w + 18.0;
    let bar_w = (inner_x + inner_w - bar_x).max(0.0);
    let bar_y = filter_y + 9.0;
    let bar_h = 10.0;
    if bar_w > 20.0 {
        push_card(
            cmds,
            clamped_rect(bar_x, bar_y, bar_w, bar_h),
            5.0,
            tokens.surface.overlay.to_draw2d(),
            tokens.border.subtle.to_draw2d(),
            1.0,
        );
        if total > 0 {
            let mut cursor = bar_x;
            let denom = total as f32;
            let segments: [(usize, Draw2dColor); 3] = [
                (normal_count, tokens.status.success.to_draw2d()),
                (non_priority_review, tokens.status.warning.to_draw2d()),
                (priority_count, tokens.status.error.to_draw2d()),
            ];
            for &(count, seg_color) in &segments {
                if count == 0 {
                    continue;
                }
                let seg_w = (bar_w * (count as f32 / denom)).max(3.0);
                let remaining = (bar_x + bar_w - cursor).max(0.0);
                let clamped_w = seg_w.min(remaining);
                if clamped_w <= 0.0 {
                    break;
                }
                push_card(
                    cmds,
                    clamped_rect(cursor, bar_y, clamped_w, bar_h),
                    3.0,
                    seg_color,
                    none_color(),
                    0.0,
                );
                cursor += clamped_w;
            }
        }
    }
}

fn render_ledger_section(
    cmds: &mut Vec<Draw2dCommand>,
    state: &ClinicalAuscultationLedgerViewState,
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

    let filtered = state.filtered_rows();
    cmds.push(Draw2dCommand::text(
        clamped_rect(x + 14.0, y + 10.0, (w * 0.50).max(120.0), 20.0),
        COPY_SECTION_LEDGER,
        13.0,
        tokens.text.primary.to_draw2d(),
    ));

    let count_badge = format!(
        "{}：{} {COPY_UNIT_ITEM}",
        filter_label(state.filter),
        filtered.len()
    );
    cmds.push(Draw2dCommand::text(
        clamped_rect(x + w - 224.0, y + 11.0, 210.0, 18.0),
        count_badge,
        11.0,
        tokens.text.secondary.to_draw2d(),
    ));

    let inner_x = x + 14.0;
    let inner_w = (w - 28.0).max(0.0);
    let hdr_y = y + 36.0;
    push_card(
        cmds,
        clamped_rect(inner_x, hdr_y, inner_w, HEADER_ROW_H),
        4.0,
        tokens.surface.overlay.to_draw2d(),
        none_color(),
        0.0,
    );

    let col_offsets: [f32; 7] = [0.00, 0.08, 0.30, 0.43, 0.56, 0.69, 0.85];
    let col_widths: [f32; 7] = [0.07, 0.21, 0.12, 0.12, 0.12, 0.15, 0.14];
    let headers: [&str; 7] = [
        COPY_COL_ID,
        COPY_COL_SITE,
        COPY_COL_MURMUR,
        COPY_COL_WHEEZE,
        COPY_COL_CRACKLE,
        COPY_COL_SEVERITY,
        COPY_COL_REVIEW,
    ];

    for idx in 0..7 {
        let cx = inner_x + inner_w * col_offsets[idx] + 6.0;
        let cw = (inner_w * col_widths[idx] - 8.0).max(0.0);
        cmds.push(Draw2dCommand::text(
            clamped_rect(cx, hdr_y + 6.0, cw, 16.0),
            headers[idx],
            11.0,
            tokens.text.secondary.to_draw2d(),
        ));
    }

    let body_y = hdr_y + HEADER_ROW_H + 5.0;
    let body_h = (y + h - 10.0 - body_y).max(0.0);

    if filtered.is_empty() {
        let empty_h = body_h.clamp(56.0, 108.0);
        push_card(
            cmds,
            clamped_rect(inner_x, body_y + 8.0, inner_w, empty_h),
            6.0,
            tokens.surface.panel.to_draw2d(),
            tokens.border.subtle.to_draw2d(),
            1.0,
        );
        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(inner_x + 24.0, body_y + 8.0 + empty_h * 0.5),
            radius: 4.5,
            fill: tokens.status.success.to_draw2d(),
            stroke: none_color(),
            stroke_width: 0.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            clamped_rect(
                inner_x + 38.0,
                body_y + 8.0 + empty_h * 0.5 - 9.0,
                (inner_w - 50.0).max(0.0),
                20.0,
            ),
            COPY_EMPTY_ROWS,
            12.5,
            tokens.text.secondary.to_draw2d(),
        ));
        return 0;
    }

    let max_rows_by_height = (body_h / DATA_ROW_H).floor().max(0.0) as usize;
    let row_cap = max_rows_by_height.min(CLINICAL_LEDGER_MAX_VISIBLE_ROWS);
    let mut rows_rendered = 0usize;

    for (idx, row) in filtered.iter().take(row_cap).enumerate() {
        let budget_limit =
            CLINICAL_LEDGER_MAX_DRAW_COMMANDS.saturating_sub(RESERVED_FOOTER_COMMANDS);
        if cmds.len().saturating_add(MAX_COMMANDS_PER_ROW) > budget_limit {
            break;
        }
        let selected = state.selected_observation_id == Some(row.observation_id);
        render_ledger_row(
            cmds,
            row,
            tokens,
            idx,
            selected,
            inner_x,
            body_y + idx as f32 * DATA_ROW_H,
            inner_w,
            &col_offsets,
            &col_widths,
        );
        rows_rendered = rows_rendered.saturating_add(1);
    }

    rows_rendered
}

#[allow(clippy::too_many_arguments)]
fn render_ledger_row(
    cmds: &mut Vec<Draw2dCommand>,
    row: &ClinicalLedgerRowVm,
    tokens: &StudioThemeTokens,
    idx: usize,
    selected: bool,
    inner_x: f32,
    ry: f32,
    inner_w: f32,
    col_offsets: &[f32; 7],
    col_widths: &[f32; 7],
) {
    let (row_bg, row_stroke, row_stroke_w) = if selected {
        (
            tokens.accent.soft.to_draw2d(),
            tokens.accent.selection_border.to_draw2d(),
            1.0,
        )
    } else if idx % 2 == 0 {
        (tokens.surface.panel.to_draw2d(), none_color(), 0.0)
    } else {
        (tokens.surface.overlay.to_draw2d(), none_color(), 0.0)
    };

    push_card(
        cmds,
        clamped_rect(inner_x, ry, inner_w, DATA_ROW_H - 2.0),
        4.0,
        row_bg,
        row_stroke,
        row_stroke_w,
    );

    let (sev_fg, sev_bg) = severity_colors(row, tokens);

    let sev_x = inner_x + inner_w * col_offsets[5] + 4.0;
    let sev_w = (inner_w * col_widths[5] - 12.0).max(48.0);
    push_card(
        cmds,
        clamped_rect(sev_x, ry + 4.0, sev_w, DATA_ROW_H - 10.0),
        5.0,
        sev_bg,
        sev_fg,
        1.0,
    );

    let id_str = format!("#{:04}", row.observation_id);
    let murmur_str = format!("{:.3}", row.murmur_ratio);
    let wheeze_str = format!("{:.1}%", row.wheeze_duty_pct);
    let crackle_str = format!("{:.1} {COPY_UNIT_PER_BREATH}", row.crackle_count);
    let review_str = if row.needs_review {
        COPY_REVIEW_PENDING
    } else {
        COPY_REVIEW_ARCHIVED
    };

    let murmur_color = if row.murmur_ratio >= 0.25 {
        tokens.status.error.to_draw2d()
    } else if row.murmur_ratio >= 0.15 {
        tokens.status.warning.to_draw2d()
    } else {
        tokens.text.secondary.to_draw2d()
    };

    let wheeze_color = if row.wheeze_duty_pct >= 15.0 {
        tokens.status.warning.to_draw2d()
    } else {
        tokens.text.secondary.to_draw2d()
    };

    let crackle_color = if row.crackle_count >= 2.0 {
        tokens.status.warning.to_draw2d()
    } else {
        tokens.text.secondary.to_draw2d()
    };

    let values: [(&str, Draw2dColor); 7] = [
        (id_str.as_str(), tokens.text.secondary.to_draw2d()),
        (row.site_label_zh.as_str(), tokens.text.primary.to_draw2d()),
        (murmur_str.as_str(), murmur_color),
        (wheeze_str.as_str(), wheeze_color),
        (crackle_str.as_str(), crackle_color),
        (row.severity_label_zh.as_str(), sev_fg),
        (
            review_str,
            if row.needs_review {
                tokens.status.warning.to_draw2d()
            } else {
                tokens.text.secondary.to_draw2d()
            },
        ),
    ];

    for (col_idx, &(val, color)) in values.iter().enumerate() {
        let pad_x = if col_idx == 5 { 10.0 } else { 6.0 };
        let cx = inner_x + inner_w * col_offsets[col_idx] + pad_x;
        let cw = (inner_w * col_widths[col_idx] - pad_x - 4.0).max(0.0);
        cmds.push(Draw2dCommand::text(
            clamped_rect(cx, ry + 6.0, cw, 16.0),
            val,
            11.0,
            color,
        ));
    }

    push_divider(
        cmds,
        inner_x,
        inner_x + inner_w,
        ry + DATA_ROW_H - 1.0,
        tokens.border.divider.to_draw2d(),
    );
}

fn render_footer(
    cmds: &mut Vec<Draw2dCommand>,
    state: &ClinicalAuscultationLedgerViewState,
    tokens: &StudioThemeTokens,
    x: f32,
    y: f32,
    w: f32,
) {
    push_card(
        cmds,
        clamped_rect(x, y, w, FOOTER_H),
        8.0,
        tokens.surface.card.to_draw2d(),
        tokens.border.subtle.to_draw2d(),
        1.0,
    );

    let (total, normal_count, _, _) = state.summary_counts();

    let lcd_w = (w * 0.48).max(200.0);
    let lcd_x = x + 14.0;
    let lcd_y = y + 14.0;
    let lcd_h = FOOTER_H - 28.0;
    push_card(
        cmds,
        clamped_rect(lcd_x, lcd_y, lcd_w, lcd_h),
        6.0,
        tokens.lcd.background.to_draw2d(),
        tokens.lcd.border.to_draw2d(),
        1.0,
    );

    let checksum_display = if state.checksum_hex.trim().is_empty() {
        COPY_EMPTY_CHECKSUM
    } else {
        state.checksum_hex.as_str()
    };
    let checksum_line = format!("{COPY_LABEL_CHECKSUM}：{checksum_display}");
    cmds.push(Draw2dCommand::text(
        clamped_rect(lcd_x + 12.0, lcd_y + 9.0, (lcd_w - 24.0).max(0.0), 18.0),
        checksum_line,
        12.0,
        tokens.lcd.primary_digits.to_draw2d(),
    ));

    let sel_text = match state.selected_observation_id {
        Some(id) => format!("{COPY_SELECTED_PREFIX} #{id:04}"),
        None => COPY_NO_SELECTION.to_string(),
    };
    let summary_line =
        format!("{COPY_ARCHIVE_SUMMARY_PREFIX}：共 {total} {COPY_UNIT_ITEM} · {sel_text}");
    cmds.push(Draw2dCommand::text(
        clamped_rect(lcd_x + 12.0, lcd_y + 30.0, (lcd_w - 24.0).max(0.0), 16.0),
        summary_line,
        10.5,
        tokens.lcd.secondary_label.to_draw2d(),
    ));

    let track_w = (lcd_w - 24.0).max(0.0);
    let track_y = lcd_y + 52.0;
    push_card(
        cmds,
        clamped_rect(lcd_x + 12.0, track_y, track_w, 4.0),
        2.0,
        tokens.surface.overlay.to_draw2d(),
        none_color(),
        0.0,
    );
    let normal_ratio = if total > 0 {
        (normal_count as f32 / total as f32).clamp(0.0, 1.0)
    } else {
        0.0
    };
    if normal_ratio > 0.0 {
        push_card(
            cmds,
            clamped_rect(lcd_x + 12.0, track_y, track_w * normal_ratio, 4.0),
            2.0,
            tokens.status.success.to_draw2d(),
            none_color(),
            0.0,
        );
    }

    let btns_x = lcd_x + lcd_w + 16.0;
    let btns_w = (x + w - 14.0 - btns_x).max(0.0);
    let btn_gap = 12.0;
    let btn_w = ((btns_w - btn_gap * 2.0) / 3.0).max(0.0);
    let btn_y = y + 29.0;
    let btn_h = 38.0;

    let actions: [(&str, Draw2dColor, Draw2dColor, Draw2dColor); 3] = [
        (
            COPY_ACTION_VERIFY,
            tokens.status.success_soft.to_draw2d(),
            tokens.status.success.to_draw2d(),
            tokens.status.success.to_draw2d(),
        ),
        (
            COPY_ACTION_RECAPTURE,
            tokens.status.warning_soft.to_draw2d(),
            tokens.status.warning.to_draw2d(),
            tokens.status.warning.to_draw2d(),
        ),
        (
            COPY_ACTION_EXPORT_CSV,
            tokens.accent.primary.to_draw2d(),
            tokens.accent.hover.to_draw2d(),
            tokens.text.on_accent.to_draw2d(),
        ),
    ];

    for (idx, &(label, fill, stroke, fg)) in actions.iter().enumerate() {
        let bx = btns_x + idx as f32 * (btn_w + btn_gap);
        push_card(
            cmds,
            clamped_rect(bx, btn_y, btn_w, btn_h),
            6.0,
            fill,
            stroke,
            1.0,
        );
        cmds.push(Draw2dCommand::text(
            clamped_rect(bx + 12.0, btn_y + 10.0, (btn_w - 24.0).max(0.0), 18.0),
            label,
            12.0,
            fg,
        ));
    }
}

#[must_use]
pub fn render_clinical_auscultation_ledger_view(
    state: &ClinicalAuscultationLedgerViewState,
    viewport: ClinicalLedgerViewport,
    theme: DawThemeId,
) -> (Vec<Draw2dCommand>, ClinicalLedgerRenderStats) {
    if !viewport.is_valid() {
        return (Vec::new(), ClinicalLedgerRenderStats::empty());
    }

    let tokens = StudioThemeTokens::for_theme(theme);
    let mut cmds = Vec::with_capacity(256);

    push_card(
        &mut cmds,
        clamped_rect(0.0, 0.0, viewport.width, viewport.height),
        10.0,
        tokens.surface.panel.to_draw2d(),
        tokens.border.subtle.to_draw2d(),
        1.0,
    );

    let content_x = OUTER_PAD;
    let content_w = (viewport.width - OUTER_PAD * 2.0).max(0.0);
    let top_y = OUTER_PAD;

    render_top_bar(&mut cmds, state, tokens, content_x, top_y, content_w);

    let overview_y = top_y + TOP_BAR_H + SECTION_GAP;
    render_overview_and_filters(&mut cmds, state, tokens, content_x, overview_y, content_w);

    let footer_y =
        (viewport.height - OUTER_PAD - FOOTER_H).max(overview_y + OVERVIEW_H + SECTION_GAP);
    let ledger_y = overview_y + OVERVIEW_H + SECTION_GAP;
    let ledger_h = (footer_y - SECTION_GAP - ledger_y).max(96.0);

    let rows_rendered = render_ledger_section(
        &mut cmds, state, tokens, content_x, ledger_y, content_w, ledger_h,
    );

    render_footer(&mut cmds, state, tokens, content_x, footer_y, content_w);

    let total_commands = cmds.len();
    let stats = ClinicalLedgerRenderStats {
        total_commands,
        rows_rendered,
        within_budget: total_commands <= CLINICAL_LEDGER_MAX_DRAW_COMMANDS,
    };
    (cmds, stats)
}
