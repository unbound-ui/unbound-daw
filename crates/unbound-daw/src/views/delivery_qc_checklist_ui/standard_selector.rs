use unbound_ui::math::Rect;
use unbound_ui::widgets::Draw2dCommand;

use crate::views::delivery_qc_checklist_ui::copy::{
    COPY_BADGE_ACTIVE, COPY_GRADE_FAIL, COPY_GRADE_PASS, COPY_GRADE_WARN, COPY_PANEL_SUBTITLE,
    COPY_PANEL_TITLE, COPY_SECTION_STANDARDS, COPY_SECTION_STANDARDS_HINT, compliance_grade_label,
    format_target_pair, standard_display_name,
};
use crate::views::delivery_qc_checklist_ui::state::{
    ComplianceGrade, DeliveryQcChecklistState, HEADER_BAR_MAX_PRIMITIVES, LoudnessStandardId,
    STANDARD_SELECTOR_MAX_PRIMITIVES,
};
use crate::views::delivery_qc_checklist_ui::theme_bridge::DeliveryQcColors;
use crate::views::studio_theme::palette::Rgba8;

pub fn grade_color(grade: ComplianceGrade, colors: &DeliveryQcColors) -> Rgba8 {
    match grade {
        ComplianceGrade::Pass => colors.status_success,
        ComplianceGrade::Warning => colors.status_warning,
        ComplianceGrade::Fail => colors.status_error,
    }
}

pub fn push_header_bar_commands(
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
        Rect::new(rect.origin.x + 14.0, rect.origin.y + 8.0, 260.0, 22.0),
        COPY_PANEL_TITLE,
        15.0,
        DeliveryQcColors::draw2d(colors.text_primary),
    ));

    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 14.0,
            rect.origin.y + 32.0,
            (rect.size.x * 0.56).max(300.0),
            16.0,
        ),
        COPY_PANEL_SUBTITLE,
        10.0,
        DeliveryQcColors::draw2d(colors.text_secondary),
    ));

    let badges = [
        (
            format!("{} {}", COPY_GRADE_PASS, state.pass_count()),
            colors.status_success,
        ),
        (
            format!("{} {}", COPY_GRADE_WARN, state.warning_count()),
            colors.status_warning,
        ),
        (
            format!("{} {}", COPY_GRADE_FAIL, state.fail_count()),
            colors.status_error,
        ),
    ];

    let badge_w = 72.0;
    let badge_h = 26.0;
    let badge_gap = 8.0;
    let mut bx = rect.origin.x + rect.size.x - 14.0 - (badge_w * 3.0 + badge_gap * 2.0);
    let by = rect.origin.y + 15.0;

    for (label, color) in badges {
        let badge_rect = Rect::new(bx, by, badge_w, badge_h);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: badge_rect,
            radii: [5.0; 4],
            fill: DeliveryQcColors::draw2d(colors.card_bg),
            stroke: DeliveryQcColors::draw2d(color),
            stroke_width: 1.2,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(bx + 10.0, by + 5.0, badge_w - 20.0, 16.0),
            &label,
            10.5,
            DeliveryQcColors::draw2d(colors.text_primary),
        ));
        bx += badge_w + badge_gap;
    }

    let count = cmds.len().saturating_sub(start_len);
    debug_assert!(count <= HEADER_BAR_MAX_PRIMITIVES);
    count
}

pub fn push_standard_selector_commands(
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
        Rect::new(rect.origin.x + 14.0, rect.origin.y + 8.0, 180.0, 18.0),
        COPY_SECTION_STANDARDS,
        12.0,
        DeliveryQcColors::draw2d(colors.text_primary),
    ));

    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 190.0,
            rect.origin.y + 9.0,
            (rect.size.x - 206.0).max(200.0),
            16.0,
        ),
        COPY_SECTION_STANDARDS_HINT,
        10.0,
        DeliveryQcColors::draw2d(colors.text_secondary),
    ));

    let pad_x = 12.0;
    let gap_x = 8.0;
    let gap_y = 6.0;
    let grid_y = rect.origin.y + 30.0;
    let grid_h = (rect.size.y - 38.0).max(96.0);
    let cols = 3usize;
    let rows = 3usize;
    let card_w = ((rect.size.x - pad_x * 2.0 - gap_x * (cols - 1) as f32) / cols as f32).max(160.0);
    let card_h = ((grid_h - gap_y * (rows - 1) as f32) / rows as f32).max(28.0);

    for (idx, std_id) in LoudnessStandardId::ALL.iter().copied().enumerate() {
        let col = idx % cols;
        let row = idx / cols;
        let cx = rect.origin.x + pad_x + col as f32 * (card_w + gap_x);
        let cy = grid_y + row as f32 * (card_h + gap_y);
        let card_rect = Rect::new(cx, cy, card_w, card_h);
        let selected = state.selected_standard == std_id;
        let penalty = state.penalties[idx];
        let status_color = grade_color(penalty.grade, colors);

        cmds.push(Draw2dCommand::RoundedRect {
            rect: card_rect,
            radii: [5.0; 4],
            fill: DeliveryQcColors::draw2d(if selected {
                colors.overlay_bg
            } else {
                colors.card_bg
            }),
            stroke: DeliveryQcColors::draw2d(if selected {
                colors.selection_border
            } else {
                colors.border_subtle
            }),
            stroke_width: if selected { 1.8 } else { 1.0 },
            opacity: 1.0,
        });

        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(cx + 1.0, cy + 1.0, 4.0, card_h - 2.0),
            radii: [3.0, 0.0, 0.0, 3.0],
            fill: DeliveryQcColors::draw2d(if selected {
                colors.accent_primary
            } else {
                status_color
            }),
            stroke: DeliveryQcColors::draw2d(status_color),
            stroke_width: 0.0,
            opacity: 1.0,
        });

        cmds.push(Draw2dCommand::text(
            Rect::new(cx + 10.0, cy + 4.0, card_w - 86.0, 15.0),
            standard_display_name(std_id),
            10.5,
            DeliveryQcColors::draw2d(colors.text_primary),
        ));

        let target_text = format_target_pair(
            penalty.target_lufs,
            penalty.ceiling_dbtp,
            std_id.uses_lkfs(),
        );
        cmds.push(Draw2dCommand::text(
            Rect::new(cx + 10.0, cy + card_h - 16.0, card_w - 86.0, 13.0),
            &target_text,
            9.0,
            DeliveryQcColors::draw2d(colors.text_secondary),
        ));

        let tag_label = if selected {
            COPY_BADGE_ACTIVE
        } else {
            compliance_grade_label(penalty.grade)
        };
        let tag_w = 58.0;
        let tag_h = 18.0;
        let tag_x = cx + card_w - tag_w - 8.0;
        let tag_y = cy + (card_h - tag_h) * 0.5;
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(tag_x, tag_y, tag_w, tag_h),
            radii: [4.0; 4],
            fill: DeliveryQcColors::draw2d(if selected {
                colors.accent_primary
            } else {
                colors.panel_bg
            }),
            stroke: DeliveryQcColors::draw2d(if selected {
                colors.accent_primary
            } else {
                status_color
            }),
            stroke_width: 0.9,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(tag_x + 7.0, tag_y + 2.5, tag_w - 14.0, 13.0),
            tag_label,
            9.0,
            DeliveryQcColors::draw2d(if selected {
                colors.text_on_accent
            } else {
                colors.text_primary
            }),
        ));
    }

    let count = cmds.len().saturating_sub(start_len);
    debug_assert!(count <= STANDARD_SELECTOR_MAX_PRIMITIVES);
    count
}
