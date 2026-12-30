use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::project_diff_merge_ui::copy::{
    COPY_BADGE_ACTIVE_BRANCH, COPY_BRANCH_SECTION_TITLE, COPY_BTN_CREATE_BRANCH,
    COPY_BTN_CREATE_SNAPSHOT, COPY_BTN_ROLLBACK,
};
use crate::views::project_diff_merge_ui::state::{MAX_VISIBLE_BRANCHES, ProjectDiffMergeUiState};
use crate::views::project_diff_merge_ui::theme_bridge::ProjectDiffMergeColors;

#[must_use]
pub fn build_branch_tree_commands(
    state: &ProjectDiffMergeUiState,
    width: f32,
    height: f32,
) -> Vec<Draw2dCommand> {
    let w = width.max(240.0);
    let h = height.max(260.0);
    let colors = ProjectDiffMergeColors::for_theme(state.theme_id);
    let mut cmds = Vec::with_capacity(160);

    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(0.0, 0.0, w, h),
        radii: [8.0; 4],
        fill: ProjectDiffMergeColors::draw2d(colors.card_bg),
        stroke: ProjectDiffMergeColors::draw2d(colors.border_strong),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(12.0, 10.0, w - 24.0, 18.0),
        COPY_BRANCH_SECTION_TITLE,
        13.0,
        ProjectDiffMergeColors::draw2d(colors.text_primary),
    ));

    let btn_w = ((w - 32.0) * 0.5).max(80.0);
    let snap_btn = Rect::new(12.0, 34.0, btn_w, 24.0);
    let branch_btn = Rect::new(18.0 + btn_w, 34.0, btn_w, 24.0);

    cmds.push(Draw2dCommand::RoundedRect {
        rect: snap_btn,
        radii: [5.0; 4],
        fill: ProjectDiffMergeColors::draw2d(colors.accent_primary),
        stroke: ProjectDiffMergeColors::draw2d(colors.accent_primary),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            snap_btn.origin.x + 8.0,
            snap_btn.origin.y + 4.0,
            btn_w - 16.0,
            16.0,
        ),
        COPY_BTN_CREATE_SNAPSHOT,
        11.0,
        ProjectDiffMergeColors::draw2d(colors.text_on_accent),
    ));

    cmds.push(Draw2dCommand::RoundedRect {
        rect: branch_btn,
        radii: [5.0; 4],
        fill: ProjectDiffMergeColors::draw2d(colors.panel_bg),
        stroke: ProjectDiffMergeColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            branch_btn.origin.x + 8.0,
            branch_btn.origin.y + 4.0,
            btn_w - 16.0,
            16.0,
        ),
        COPY_BTN_CREATE_BRANCH,
        11.0,
        ProjectDiffMergeColors::draw2d(colors.text_primary),
    ));

    let mut y = 68.0;
    let row_h = 30.0;
    for node in state.branches.iter().take(MAX_VISIBLE_BRANCHES) {
        if y + row_h > h - 8.0 {
            break;
        }
        let indent_x = 12.0 + f32::from(node.depth_indent.min(4)) * 12.0;
        let row_w = (w - indent_x - 12.0).max(120.0);
        let row_rect = Rect::new(indent_x, y, row_w, row_h - 4.0);

        if node.depth_indent > 0 {
            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(indent_x - 6.0, y - 4.0),
                end: Vec2::new(indent_x - 6.0, y + 12.0),
                color: ProjectDiffMergeColors::draw2d(colors.branch_line),
                width: 1.5,
                opacity: 1.0,
            });
        }

        let fill = if node.is_active {
            colors.accent_soft
        } else {
            colors.panel_bg
        };
        let stroke = if node.is_active {
            colors.accent_primary
        } else {
            colors.border_subtle
        };

        cmds.push(Draw2dCommand::RoundedRect {
            rect: row_rect,
            radii: [5.0; 4],
            fill: ProjectDiffMergeColors::draw2d(fill),
            stroke: ProjectDiffMergeColors::draw2d(stroke),
            stroke_width: 1.0,
            opacity: 1.0,
        });

        let label = if node.is_active {
            format!(
                "[{}] {} · {}",
                COPY_BADGE_ACTIVE_BRANCH, node.branch_name_zh, node.snapshot_label_zh
            )
        } else {
            format!("{} · {}", node.branch_name_zh, node.snapshot_label_zh)
        };
        cmds.push(Draw2dCommand::text(
            Rect::new(indent_x + 8.0, y + 5.0, (row_w - 64.0).max(48.0), 16.0),
            label,
            11.0,
            ProjectDiffMergeColors::draw2d(colors.text_primary),
        ));

        let rb_rect = Rect::new(indent_x + row_w - 54.0, y + 3.0, 50.0, 20.0);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: rb_rect,
            radii: [4.0; 4],
            fill: ProjectDiffMergeColors::draw2d(colors.canvas_bg),
            stroke: ProjectDiffMergeColors::draw2d(colors.border_subtle),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(rb_rect.origin.x + 4.0, rb_rect.origin.y + 3.0, 42.0, 14.0),
            COPY_BTN_ROLLBACK,
            9.5,
            ProjectDiffMergeColors::draw2d(colors.text_secondary),
        ));

        y += row_h;
    }

    cmds
}
