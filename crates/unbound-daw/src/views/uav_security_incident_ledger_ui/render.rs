use crate::views::studio_theme::{DawThemeId, StudioThemeTokens};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use super::copy::{
    COPY_ACTION_COUNTERMEASURE, COPY_ACTION_CROSSCHECK, COPY_ACTION_EXPORT_CSV,
    COPY_ADVICE_COUNTERMEASURE, COPY_ADVICE_REVIEW, COPY_ADVICE_ROUTINE, COPY_ADVICE_TRACK,
    COPY_COL_ADVICE, COPY_COL_AZIMUTH, COPY_COL_ID, COPY_COL_PROFILE, COPY_COL_RANGE,
    COPY_COL_SECTOR, COPY_COL_SLA, COPY_COL_THREAT, COPY_DEFAULT_POLICY, COPY_DEFAULT_SHIFT,
    COPY_EMPTY_CHECKSUM, COPY_EMPTY_ROWS, COPY_FILTER_ALERT, COPY_FILTER_ALL, COPY_FILTER_CRITICAL,
    COPY_FILTER_REVIEW, COPY_KPI_ALERT, COPY_KPI_CRITICAL, COPY_KPI_REVIEW, COPY_KPI_TOTAL,
    COPY_LABEL_CHECKSUM, COPY_NO_SELECTION, COPY_PANEL_TITLE, COPY_SECTION_LEDGER,
    COPY_SELECTED_PREFIX, COPY_SUMMARY_PREFIX, COPY_UNIT_COUNT, COPY_UNIT_METER, COPY_UNIT_SEC,
};
use super::state::{
    UAV_INCIDENT_LEDGER_MAX_DRAW_COMMANDS, UAV_INCIDENT_LEDGER_MAX_VISIBLE_ROWS, UavLedgerFilter,
    UavLedgerRenderStats, UavLedgerRowVm, UavLedgerViewport, UavSecurityIncidentLedgerViewState,
};

const OUTER_PAD: f32 = 16.0;
const SECTION_GAP: f32 = 12.0;
const TOP_BAR_H: f32 = 50.0;
const OVERVIEW_H: f32 = 114.0;
const FOOTER_H: f32 = 96.0;
const HEADER_ROW_H: f32 = 28.0;
const DATA_ROW_H: f32 = 30.0;
const MAX_COMMANDS_PER_ROW: usize = 12;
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

fn filter_label(filter: UavLedgerFilter) -> &'static str {
    match filter {
        UavLedgerFilter::AllIncidents => COPY_FILTER_ALL,
        UavLedgerFilter::ReviewAndAbove => COPY_FILTER_REVIEW,
        UavLedgerFilter::AlertAndAbove => COPY_FILTER_ALERT,
        UavLedgerFilter::CriticalOnly => COPY_FILTER_CRITICAL,
    }
}

fn threat_colors(row: &UavLedgerRowVm, tokens: &StudioThemeTokens) -> (Draw2dColor, Draw2dColor) {
    match row.effective_rank() {
        0 => (
            tokens.status.success.to_draw2d(),
            tokens.status.success_soft.to_draw2d(),
        ),
        1 => (
            tokens.accent.primary.to_draw2d(),
            tokens.accent.soft.to_draw2d(),
        ),
        2 => (
            tokens.status.warning.to_draw2d(),
            tokens.status.warning_soft.to_draw2d(),
        ),
        _ => (
            tokens.status.error.to_draw2d(),
            tokens.status.error_soft.to_draw2d(),
        ),
    }
}

fn disposition_advice(row: &UavLedgerRowVm) -> &'static str {
    match row.effective_rank() {
        0 => COPY_ADVICE_ROUTINE,
        1 => COPY_ADVICE_REVIEW,
        2 => COPY_ADVICE_TRACK,
        _ => COPY_ADVICE_COUNTERMEASURE,
    }
}

fn render_top_bar(
    cmds: &mut Vec<Draw2dCommand>,
    state: &UavSecurityIncidentLedgerViewState,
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

    let (_, review_count, alert_count, critical_count) = state.tier_counts();
    let indicator_color = if critical_count > 0 {
        tokens.status.error.to_draw2d()
    } else if alert_count > 0 {
        tokens.status.warning.to_draw2d()
    } else if review_count > 0 {
        tokens.accent.primary.to_draw2d()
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
        clamped_rect(x + 36.0, y + 13.0, (w * 0.44).max(120.0), 24.0),
        COPY_PANEL_TITLE,
        15.5,
        tokens.text.primary.to_draw2d(),
    ));

    let policy_w = (w * 0.22).clamp(130.0, 250.0);
    let policy_x = x + w - policy_w - 14.0;
    let badge_y = y + 11.0;
    push_card(
        cmds,
        clamped_rect(policy_x, badge_y, policy_w, 28.0),
        6.0,
        tokens.accent.soft.to_draw2d(),
        tokens.accent.selection_border.to_draw2d(),
        1.0,
    );
    let policy_label = if state.policy_label_zh.trim().is_empty() {
        COPY_DEFAULT_POLICY
    } else {
        state.policy_label_zh.as_str()
    };
    cmds.push(Draw2dCommand::text(
        clamped_rect(
            policy_x + 10.0,
            badge_y + 6.0,
            (policy_w - 20.0).max(0.0),
            18.0,
        ),
        policy_label,
        11.5,
        tokens.text.primary.to_draw2d(),
    ));

    let shift_w = (w * 0.20).clamp(120.0, 220.0);
    let shift_x = policy_x - shift_w - 10.0;
    push_card(
        cmds,
        clamped_rect(shift_x, badge_y, shift_w, 28.0),
        6.0,
        tokens.surface.overlay.to_draw2d(),
        tokens.border.subtle.to_draw2d(),
        1.0,
    );
    let shift_code = if state.duty_shift_code.trim().is_empty() {
        COPY_DEFAULT_SHIFT
    } else {
        state.duty_shift_code.as_str()
    };
    cmds.push(Draw2dCommand::text(
        clamped_rect(
            shift_x + 10.0,
            badge_y + 6.0,
            (shift_w - 20.0).max(0.0),
            18.0,
        ),
        shift_code,
        11.5,
        tokens.text.secondary.to_draw2d(),
    ));
}

fn render_overview_and_filters(
    cmds: &mut Vec<Draw2dCommand>,
    state: &UavSecurityIncidentLedgerViewState,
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

    let inner_x = x + 14.0;
    let inner_w = (w - 28.0).max(0.0);
    let gap = 10.0;
    let kpi_w = ((inner_w - gap * 3.0) / 4.0).max(0.0);
    let kpi_y = y + 12.0;
    let kpi_h = 50.0;
    let total = state.total_count();
    let (routine_count, review_count, alert_count, critical_count) = state.tier_counts();

    let cards: [(&str, usize, Draw2dColor, Draw2dColor); 4] = [
        (
            COPY_KPI_TOTAL,
            total,
            tokens.text.primary.to_draw2d(),
            tokens.surface.overlay.to_draw2d(),
        ),
        (
            COPY_KPI_REVIEW,
            review_count,
            tokens.accent.primary.to_draw2d(),
            tokens.accent.soft.to_draw2d(),
        ),
        (
            COPY_KPI_ALERT,
            alert_count,
            tokens.status.warning.to_draw2d(),
            tokens.status.warning_soft.to_draw2d(),
        ),
        (
            COPY_KPI_CRITICAL,
            critical_count,
            tokens.status.error.to_draw2d(),
            tokens.status.error_soft.to_draw2d(),
        ),
    ];

    for (idx, &(label, count, fg, bg)) in cards.iter().enumerate() {
        let cx = inner_x + idx as f32 * (kpi_w + gap);
        let stroke = if idx == 0 {
            tokens.border.subtle.to_draw2d()
        } else {
            fg
        };
        push_card(
            cmds,
            clamped_rect(cx, kpi_y, kpi_w, kpi_h),
            6.0,
            bg,
            stroke,
            1.0,
        );
        cmds.push(Draw2dCommand::text(
            clamped_rect(cx + 12.0, kpi_y + 7.0, (kpi_w - 24.0).max(0.0), 16.0),
            label,
            11.0,
            tokens.text.secondary.to_draw2d(),
        ));
        let count_text = format!("{count} {COPY_UNIT_COUNT}");
        cmds.push(Draw2dCommand::text(
            clamped_rect(cx + 12.0, kpi_y + 25.0, (kpi_w - 24.0).max(0.0), 18.0),
            count_text,
            14.0,
            fg,
        ));
    }

    let filter_y = y + 73.0;
    let filter_h = 28.0;
    let pills_total_w = (inner_w * 0.52).clamp(320.0, 560.0);
    let pill_gap = 8.0;
    let pill_w = ((pills_total_w - pill_gap * 3.0) / 4.0).max(60.0);

    for (idx, &filter_item) in UavLedgerFilter::ALL.iter().enumerate() {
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
            let segments: [(usize, Draw2dColor); 4] = [
                (routine_count, tokens.status.success.to_draw2d()),
                (review_count, tokens.accent.primary.to_draw2d()),
                (alert_count, tokens.status.warning.to_draw2d()),
                (critical_count, tokens.status.error.to_draw2d()),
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
    state: &UavSecurityIncidentLedgerViewState,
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
        "{}：{} {COPY_UNIT_COUNT}",
        filter_label(state.filter),
        filtered.len()
    );
    cmds.push(Draw2dCommand::text(
        clamped_rect(x + w - 234.0, y + 11.0, 220.0, 18.0),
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

    let col_offsets: [f32; 8] = [0.00, 0.07, 0.22, 0.39, 0.49, 0.59, 0.69, 0.83];
    let col_widths: [f32; 8] = [0.06, 0.14, 0.16, 0.09, 0.09, 0.09, 0.13, 0.16];
    let headers: [&str; 8] = [
        COPY_COL_ID,
        COPY_COL_SECTOR,
        COPY_COL_PROFILE,
        COPY_COL_AZIMUTH,
        COPY_COL_RANGE,
        COPY_COL_SLA,
        COPY_COL_THREAT,
        COPY_COL_ADVICE,
    ];

    for idx in 0..8 {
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
    let row_cap = max_rows_by_height.min(UAV_INCIDENT_LEDGER_MAX_VISIBLE_ROWS);
    let mut rows_rendered = 0usize;

    for (idx, row) in filtered.iter().take(row_cap).enumerate() {
        let budget_limit =
            UAV_INCIDENT_LEDGER_MAX_DRAW_COMMANDS.saturating_sub(RESERVED_FOOTER_COMMANDS);
        if cmds.len().saturating_add(MAX_COMMANDS_PER_ROW) > budget_limit {
            break;
        }
        let selected = state.selected_incident_id == Some(row.incident_id);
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
    row: &UavLedgerRowVm,
    tokens: &StudioThemeTokens,
    idx: usize,
    selected: bool,
    inner_x: f32,
    ry: f32,
    inner_w: f32,
    col_offsets: &[f32; 8],
    col_widths: &[f32; 8],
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

    let (threat_fg, threat_bg) = threat_colors(row, tokens);

    let threat_x = inner_x + inner_w * col_offsets[6] + 4.0;
    let threat_w = (inner_w * col_widths[6] - 12.0).max(40.0);
    push_card(
        cmds,
        clamped_rect(threat_x, ry + 4.0, threat_w, DATA_ROW_H - 10.0),
        5.0,
        threat_bg,
        threat_fg,
        1.0,
    );

    let id_str = format!("#{:04}", row.incident_id);
    let az_str = format!("{:+.1}°", row.azimuth_deg);
    let range_str = format!("{:.0} {COPY_UNIT_METER}", row.estimated_range_m);
    let sla_str = format!("{} {COPY_UNIT_SEC}", row.response_sla_seconds);
    let advice_str = disposition_advice(row);

    let values: [(&str, Draw2dColor); 8] = [
        (id_str.as_str(), tokens.text.secondary.to_draw2d()),
        (
            row.sector_label_zh.as_str(),
            tokens.text.primary.to_draw2d(),
        ),
        (
            row.profile_label_zh.as_str(),
            tokens.text.primary.to_draw2d(),
        ),
        (az_str.as_str(), tokens.text.secondary.to_draw2d()),
        (range_str.as_str(), tokens.text.primary.to_draw2d()),
        (sla_str.as_str(), threat_fg),
        (row.threat_label_zh.as_str(), threat_fg),
        (advice_str, tokens.text.secondary.to_draw2d()),
    ];

    for (col_idx, &(val, color)) in values.iter().enumerate() {
        let pad_x = if col_idx == 6 { 10.0 } else { 6.0 };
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
    state: &UavSecurityIncidentLedgerViewState,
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

    let sel_text = match state.selected_incident_id {
        Some(id) => format!("{COPY_SELECTED_PREFIX} #{id:04}"),
        None => COPY_NO_SELECTION.to_string(),
    };
    let summary_line = format!(
        "{COPY_SUMMARY_PREFIX}：共 {} {COPY_UNIT_COUNT} · {sel_text}",
        state.total_count()
    );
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
    let (_, _, _, critical_count) = state.tier_counts();
    let total = state.total_count();
    let safe_ratio = if total > 0 {
        ((total.saturating_sub(critical_count)) as f32 / total as f32).clamp(0.05, 1.0)
    } else {
        0.0
    };
    if safe_ratio > 0.0 {
        let bar_color = if state.has_critical() {
            tokens.status.warning.to_draw2d()
        } else {
            tokens.status.success.to_draw2d()
        };
        push_card(
            cmds,
            clamped_rect(lcd_x + 12.0, track_y, track_w * safe_ratio, 4.0),
            2.0,
            bar_color,
            none_color(),
            0.0,
        );
    }

    let btns_x = lcd_x + lcd_w + 16.0;
    let btns_w = (x + w - 14.0 - btns_x).max(0.0);
    let btn_gap = 10.0;
    let btn_w = ((btns_w - btn_gap * 2.0) / 3.0).max(0.0);
    let btn_y = y + 29.0;
    let btn_h = 38.0;

    let actions: [(&str, Draw2dColor, Draw2dColor, Draw2dColor); 3] = [
        (
            COPY_ACTION_CROSSCHECK,
            tokens.status.warning_soft.to_draw2d(),
            tokens.status.warning.to_draw2d(),
            tokens.status.warning.to_draw2d(),
        ),
        (
            COPY_ACTION_COUNTERMEASURE,
            tokens.status.error_soft.to_draw2d(),
            tokens.status.error.to_draw2d(),
            tokens.status.error.to_draw2d(),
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
pub fn render_uav_security_incident_ledger_view(
    state: &UavSecurityIncidentLedgerViewState,
    viewport: UavLedgerViewport,
    theme: DawThemeId,
) -> (Vec<Draw2dCommand>, UavLedgerRenderStats) {
    if !viewport.is_valid() {
        return (Vec::new(), UavLedgerRenderStats::empty());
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
    let stats = UavLedgerRenderStats {
        total_commands,
        rows_rendered,
        within_budget: total_commands <= UAV_INCIDENT_LEDGER_MAX_DRAW_COMMANDS,
    };
    (cmds, stats)
}
