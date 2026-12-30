use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::delivery_qc_checklist_ui::copy::{
    COPY_COL_GAIN_ADVICE, COPY_COL_PENALTY_BAR, COPY_COL_PLATFORM, COPY_COL_STATUS,
    COPY_COL_TARGET, COPY_SECTION_PENALTY, COPY_SECTION_PENALTY_HINT, compliance_grade_label,
    format_signed_db, format_target_pair, standard_display_name,
};
use crate::views::delivery_qc_checklist_ui::standard_selector::grade_color;
use crate::views::delivery_qc_checklist_ui::state::{
    DeliveryQcChecklistState, PENALTY_CHART_MAX_PRIMITIVES, STANDARD_COUNT,
};
use crate::views::delivery_qc_checklist_ui::theme_bridge::DeliveryQcColors;

pub fn push_penalty_chart_commands(
    state: &DeliveryQcChecklistState,
    rect: Rect,
    colors: &DeliveryQcColors,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start_len = cmds.len();

    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [8.0; 4],
        fill: DeliveryQcColors::draw2d(colors.panel_bg),
        stroke: DeliveryQcColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 14.0, rect.origin.y + 8.0, 210.0, 18.0),
        COPY_SECTION_PENALTY,
        12.0,
        DeliveryQcColors::draw2d(colors.text_primary),
    ));

    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 220.0,
            rect.origin.y + 9.0,
            (rect.size.x - 236.0).max(200.0),
            16.0,
        ),
        COPY_SECTION_PENALTY_HINT,
        10.0,
        DeliveryQcColors::draw2d(colors.text_secondary),
    ));

    let pad_x = 14.0;
    let inner_x = rect.origin.x + pad_x;
    let inner_w = (rect.size.x - pad_x * 2.0).max(480.0);

    let col_platform_w = 142.0;
    let col_target_w = 144.0;
    let col_gain_w = 88.0;
    let col_status_w = 72.0;
    let col_bar_w =
        (inner_w - col_platform_w - col_target_w - col_gain_w - col_status_w - 24.0).max(120.0);

    let col_platform_x = inner_x;
    let col_target_x = col_platform_x + col_platform_w + 6.0;
    let col_bar_x = col_target_x + col_target_w + 6.0;
    let col_gain_x = col_bar_x + col_bar_w + 6.0;
    let col_status_x = col_gain_x + col_gain_w + 6.0;

    let header_y = rect.origin.y + 30.0;
    cmds.push(Draw2dCommand::text(
        Rect::new(col_platform_x + 6.0, header_y, col_platform_w, 14.0),
        COPY_COL_PLATFORM,
        9.5,
        DeliveryQcColors::draw2d(colors.text_secondary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(col_target_x, header_y, col_target_w, 14.0),
        COPY_COL_TARGET,
        9.5,
        DeliveryQcColors::draw2d(colors.text_secondary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(col_bar_x, header_y, col_bar_w, 14.0),
        COPY_COL_PENALTY_BAR,
        9.5,
        DeliveryQcColors::draw2d(colors.text_secondary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(col_gain_x, header_y, col_gain_w, 14.0),
        COPY_COL_GAIN_ADVICE,
        9.5,
        DeliveryQcColors::draw2d(colors.text_secondary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(col_status_x, header_y, col_status_w, 14.0),
        COPY_COL_STATUS,
        9.5,
        DeliveryQcColors::draw2d(colors.text_secondary),
    ));

    let list_y = rect.origin.y + 48.0;
    let list_h = (rect.size.y - 56.0).max(162.0);
    let row_gap = 3.0;
    let row_h =
        ((list_h - row_gap * (STANDARD_COUNT - 1) as f32) / STANDARD_COUNT as f32).max(18.0);
    let zero_x = col_bar_x + col_bar_w * 0.5;
    let max_abs_db = 16.0f32;

    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(zero_x, list_y - 2.0),
        end: Vec2::new(zero_x, list_y + list_h),
        color: DeliveryQcColors::draw2d(colors.divider),
        width: 1.0,
        opacity: 1.0,
    });

    for (idx, penalty) in state.penalties.iter().enumerate() {
        let ry = list_y + idx as f32 * (row_h + row_gap);
        let selected = state.selected_standard == penalty.standard;
        let status_color = grade_color(penalty.grade, colors);

        let row_fill = if selected {
            colors.selection_fill
        } else if idx % 2 == 0 {
            colors.card_bg
        } else {
            colors.panel_bg
        };

        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(inner_x, ry, inner_w, row_h),
            radii: [4.0; 4],
            fill: DeliveryQcColors::draw2d(row_fill),
            stroke: DeliveryQcColors::draw2d(if selected {
                colors.selection_border
            } else {
                colors.border_subtle
            }),
            stroke_width: if selected { 1.3 } else { 0.5 },
            opacity: 1.0,
        });

        let text_y = ry + (row_h - 14.0) * 0.5;
        cmds.push(Draw2dCommand::text(
            Rect::new(col_platform_x + 6.0, text_y, col_platform_w - 8.0, 14.0),
            standard_display_name(penalty.standard),
            10.0,
            DeliveryQcColors::draw2d(colors.text_primary),
        ));

        let target_text = format_target_pair(
            penalty.target_lufs,
            penalty.ceiling_dbtp,
            penalty.standard.uses_lkfs(),
        );
        cmds.push(Draw2dCommand::text(
            Rect::new(col_target_x, text_y, col_target_w, 14.0),
            &target_text,
            9.5,
            DeliveryQcColors::draw2d(colors.text_secondary),
        ));

        let bar_h = (row_h * 0.44).clamp(7.0, 12.0);
        let bar_y = ry + (row_h - bar_h) * 0.5;
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(col_bar_x, bar_y, col_bar_w, bar_h),
            radii: [3.0; 4],
            fill: DeliveryQcColors::draw2d(colors.meter_track),
            stroke: DeliveryQcColors::draw2d(colors.control_border),
            stroke_width: 0.6,
            opacity: 1.0,
        });

        let norm = (penalty.penalty_db / max_abs_db).clamp(-1.0, 1.0);
        let half_w = col_bar_w * 0.5 - 2.0;
        if norm.abs() > 0.01 {
            let (bx, bw) = if norm < 0.0 {
                let w = (-norm * half_w).max(3.0);
                (zero_x - w, w)
            } else {
                let w = (norm * half_w).max(3.0);
                (zero_x, w)
            };
            cmds.push(Draw2dCommand::RoundedRect {
                rect: Rect::new(bx, bar_y + 1.0, bw, (bar_h - 2.0).max(4.0)),
                radii: [2.0; 4],
                fill: DeliveryQcColors::draw2d(if selected {
                    colors.accent_primary
                } else {
                    status_color
                }),
                stroke: DeliveryQcColors::draw2d(status_color),
                stroke_width: 0.0,
                opacity: 1.0,
            });
        }

        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(zero_x, bar_y - 1.0),
            end: Vec2::new(zero_x, bar_y + bar_h + 1.0),
            color: DeliveryQcColors::draw2d(colors.text_secondary),
            width: 1.0,
            opacity: 1.0,
        });

        let gain_text = format_signed_db(penalty.recommended_gain_db);
        cmds.push(Draw2dCommand::text(
            Rect::new(col_gain_x, text_y, col_gain_w, 14.0),
            &gain_text,
            10.0,
            DeliveryQcColors::draw2d(if selected {
                colors.lcd_digits
            } else {
                colors.text_primary
            }),
        ));

        let badge_h = (row_h - 6.0).clamp(14.0, 20.0);
        let badge_y = ry + (row_h - badge_h) * 0.5;
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(col_status_x, badge_y, col_status_w - 6.0, badge_h),
            radii: [4.0; 4],
            fill: DeliveryQcColors::draw2d(colors.panel_bg),
            stroke: DeliveryQcColors::draw2d(status_color),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                col_status_x + 8.0,
                badge_y + (badge_h - 13.0) * 0.5,
                col_status_w - 20.0,
                13.0,
            ),
            compliance_grade_label(penalty.grade),
            9.5,
            DeliveryQcColors::draw2d(status_color),
        ));
    }

    let count = cmds.len().saturating_sub(start_len);
    debug_assert!(count <= PENALTY_CHART_MAX_PRIMITIVES);
    count
}
