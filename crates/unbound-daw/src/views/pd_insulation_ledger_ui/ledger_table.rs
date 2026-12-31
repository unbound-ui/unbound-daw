use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::{AlignX, Draw2dCommand};

use crate::views::pd_insulation_ledger_ui::copy::{
    COPY_COL_ACTION, COPY_COL_BAY, COPY_COL_DEFECT, COPY_COL_DUE, COPY_COL_EQUIPMENT, COPY_COL_ID,
    COPY_COL_PEAK, COPY_COL_SEVERITY, COPY_COL_TREND, COPY_EMPTY_LIST, COPY_UNIT_DAY, COPY_UNIT_PC,
    COPY_UNIT_PC_DAY,
};
use crate::views::pd_insulation_ledger_ui::state::{
    LEDGER_VISIBLE_ROWS, PdLedgerViewState, sanitize_metric, sanitize_trend, visible_rows,
};
use crate::views::pd_insulation_ledger_ui::{LedgerThemeStyle, push_text};

#[derive(Debug, Clone, Copy)]
pub(crate) struct LedgerTableRects {
    pub(crate) area: Rect,
}

const COL_FRACTIONS: [f32; 9] = [0.06, 0.14, 0.15, 0.08, 0.13, 0.12, 0.11, 0.13, 0.08];

const COL_HEADERS: [&str; 9] = [
    COPY_COL_ID,
    COPY_COL_EQUIPMENT,
    COPY_COL_BAY,
    COPY_COL_SEVERITY,
    COPY_COL_DEFECT,
    COPY_COL_PEAK,
    COPY_COL_TREND,
    COPY_COL_ACTION,
    COPY_COL_DUE,
];

const COL_ALIGNS: [AlignX; 9] = [
    AlignX::Left,
    AlignX::Left,
    AlignX::Left,
    AlignX::Center,
    AlignX::Left,
    AlignX::Right,
    AlignX::Right,
    AlignX::Left,
    AlignX::Right,
];

pub(crate) fn draw_ledger_table(
    cmds: &mut Vec<Draw2dCommand>,
    state: &PdLedgerViewState,
    style: &LedgerThemeStyle,
    rects: &LedgerTableRects,
) {
    let area = rects.area;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: area,
        radii: [8.0; 4],
        fill: style.panel_bg,
        stroke: style.border_subtle,
        stroke_width: style.stroke_base,
        opacity: 1.0,
    });

    let header_h = 38.0;
    let header_rect = Rect::new(area.origin.x, area.origin.y, area.size.x, header_h);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: header_rect,
        radii: [8.0, 8.0, 0.0, 0.0],
        fill: style.header_bg,
        stroke: style.none,
        stroke_width: 0.0,
        opacity: 1.0,
    });

    let inner_x = area.origin.x + 12.0;
    let inner_w = (area.size.x - 36.0).max(180.0);

    let mut col_x = [0.0_f32; 9];
    let mut col_w = [0.0_f32; 9];
    let mut cursor = inner_x;
    for i in 0..9 {
        col_x[i] = cursor;
        col_w[i] = inner_w * COL_FRACTIONS[i];
        cursor += col_w[i];
    }

    for i in 0..9 {
        push_text(
            cmds,
            Rect::new(
                col_x[i] + 4.0,
                area.origin.y,
                (col_w[i] - 8.0).max(16.0),
                header_h,
            ),
            String::from(COL_HEADERS[i]),
            12.0,
            style.text_secondary,
            600,
            COL_ALIGNS[i],
        );
    }

    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(area.origin.x, area.origin.y + header_h),
        end: Vec2::new(area.origin.x + area.size.x, area.origin.y + header_h),
        color: style.divider,
        width: style.stroke_base,
        opacity: 1.0,
    });

    let (rows, offset, total) = visible_rows(state);
    if rows.is_empty() {
        push_text(
            cmds,
            Rect::new(
                area.origin.x,
                area.origin.y + header_h,
                area.size.x,
                area.size.y - header_h,
            ),
            String::from(COPY_EMPTY_LIST),
            14.0,
            style.text_secondary,
            500,
            AlignX::Center,
        );
        return;
    }

    let body_h = (area.size.y - header_h - 8.0).max(80.0);
    let row_h = (body_h / (LEDGER_VISIBLE_ROWS as f32)).clamp(32.0, 50.0);

    for (idx, row) in rows.iter().enumerate() {
        let ry = area.origin.y + header_h + 4.0 + (idx as f32) * row_h;
        let is_selected = state.selected_entry_id == Some(row.entry_id);
        let row_rect = Rect::new(area.origin.x + 4.0, ry, area.size.x - 20.0, row_h - 2.0);

        let bg = if is_selected {
            style.selection
        } else if idx % 2 == 1 {
            style.card_bg
        } else {
            style.panel_bg
        };

        cmds.push(Draw2dCommand::RoundedRect {
            rect: row_rect,
            radii: [4.0; 4],
            fill: bg,
            stroke: if is_selected {
                style.primary
            } else {
                style.none
            },
            stroke_width: if is_selected {
                style.stroke_strong
            } else {
                0.0
            },
            opacity: 1.0,
        });

        if is_selected {
            cmds.push(Draw2dCommand::RoundedRect {
                rect: Rect::new(
                    row_rect.origin.x + 2.0,
                    row_rect.origin.y + 6.0,
                    4.0,
                    row_rect.size.y - 12.0,
                ),
                radii: [2.0; 4],
                fill: style.primary,
                stroke: style.none,
                stroke_width: 0.0,
                opacity: 1.0,
            });
        }

        let (badge_fill, badge_text_color) = match row.severity_rank {
            3 => (style.error, style.text_on_primary),
            2 => (style.warning_soft, style.warning),
            1 => (style.primary_soft, style.primary),
            _ => (style.success_soft, style.success),
        };

        let peak = sanitize_metric(row.peak_charge_pc);
        let trend = sanitize_trend(row.trend_pc_per_day);
        let trend_text = if trend >= 0.0 {
            format!("+{trend:.1} {COPY_UNIT_PC_DAY}")
        } else {
            format!("{trend:.1} {COPY_UNIT_PC_DAY}")
        };
        let trend_color = if trend > 20.0 {
            style.error
        } else if trend > 5.0 {
            style.warning
        } else {
            style.text_primary
        };

        push_text(
            cmds,
            Rect::new(col_x[0] + 4.0, ry, (col_w[0] - 8.0).max(16.0), row_h - 2.0),
            format!("{}", row.entry_id),
            12.0,
            style.text_secondary,
            500,
            AlignX::Left,
        );
        push_text(
            cmds,
            Rect::new(col_x[1] + 4.0, ry, (col_w[1] - 8.0).max(16.0), row_h - 2.0),
            row.equipment_label_zh.clone(),
            13.0,
            style.text_primary,
            600,
            AlignX::Left,
        );
        push_text(
            cmds,
            Rect::new(col_x[2] + 4.0, ry, (col_w[2] - 8.0).max(16.0), row_h - 2.0),
            row.bay_code_zh.clone(),
            12.0,
            style.text_secondary,
            400,
            AlignX::Left,
        );

        let badge_w = (col_w[3] - 18.0).clamp(44.0, 68.0);
        let badge_rect = Rect::new(
            col_x[3] + (col_w[3] - badge_w) * 0.5,
            ry + (row_h - 24.0) * 0.5,
            badge_w,
            22.0,
        );
        cmds.push(Draw2dCommand::RoundedRect {
            rect: badge_rect,
            radii: [11.0; 4],
            fill: badge_fill,
            stroke: if style.is_hc {
                style.border_strong
            } else {
                style.none
            },
            stroke_width: if style.is_hc { style.stroke_base } else { 0.0 },
            opacity: 1.0,
        });
        push_text(
            cmds,
            badge_rect,
            row.severity_label_zh.clone(),
            11.0,
            badge_text_color,
            600,
            AlignX::Center,
        );

        push_text(
            cmds,
            Rect::new(col_x[4] + 4.0, ry, (col_w[4] - 8.0).max(16.0), row_h - 2.0),
            row.defect_label_zh.clone(),
            12.0,
            style.text_primary,
            400,
            AlignX::Left,
        );
        push_text(
            cmds,
            Rect::new(col_x[5] + 4.0, ry, (col_w[5] - 8.0).max(16.0), row_h - 2.0),
            format!("{peak:.1} {COPY_UNIT_PC}"),
            12.0,
            style.text_primary,
            600,
            AlignX::Right,
        );
        push_text(
            cmds,
            Rect::new(col_x[6] + 4.0, ry, (col_w[6] - 8.0).max(16.0), row_h - 2.0),
            trend_text,
            12.0,
            trend_color,
            500,
            AlignX::Right,
        );
        push_text(
            cmds,
            Rect::new(col_x[7] + 4.0, ry, (col_w[7] - 8.0).max(16.0), row_h - 2.0),
            row.action_label_zh.clone(),
            12.0,
            style.text_primary,
            500,
            AlignX::Left,
        );
        push_text(
            cmds,
            Rect::new(col_x[8] + 4.0, ry, (col_w[8] - 8.0).max(16.0), row_h - 2.0),
            format!("{} {COPY_UNIT_DAY}", row.due_within_days),
            12.0,
            if row.due_within_days <= 3 {
                style.error
            } else {
                style.text_secondary
            },
            600,
            AlignX::Right,
        );

        if idx + 1 < rows.len() {
            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(inner_x, ry + row_h - 1.0),
                end: Vec2::new(inner_x + inner_w, ry + row_h - 1.0),
                color: style.divider,
                width: 0.75,
                opacity: 1.0,
            });
        }
    }

    if total > LEDGER_VISIBLE_ROWS {
        let track_x = area.origin.x + area.size.x - 11.0;
        let track_y = area.origin.y + header_h + 6.0;
        let track_h = (area.size.y - header_h - 12.0).max(24.0);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(track_x, track_y, 5.0, track_h),
            radii: [2.5; 4],
            fill: style.card_bg,
            stroke: style.none,
            stroke_width: 0.0,
            opacity: 1.0,
        });
        let ratio_h = ((LEDGER_VISIBLE_ROWS as f32) / (total as f32)).clamp(0.15, 1.0);
        let thumb_h = track_h * ratio_h;
        let max_off = total.saturating_sub(LEDGER_VISIBLE_ROWS).max(1) as f32;
        let thumb_y = track_y + (track_h - thumb_h) * ((offset as f32) / max_off).clamp(0.0, 1.0);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(track_x, thumb_y, 5.0, thumb_h),
            radii: [2.5; 4],
            fill: style.border_strong,
            stroke: style.none,
            stroke_width: 0.0,
            opacity: 1.0,
        });
    }
}
