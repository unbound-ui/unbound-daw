use unbound_ui::math::Rect;
use unbound_ui::widgets::Draw2dCommand;

use crate::views::recovery_healer_ui::copy::{
    COPY_BTN_ONE_CLICK_REPAIR, COPY_DIFF_AUDIO_CLIPS, COPY_DIFF_BACKUP_READY, COPY_DIFF_CLIPS,
    COPY_DIFF_COL_AFTER, COPY_DIFF_COL_BEFORE, COPY_DIFF_COL_METRIC, COPY_DIFF_EMPTY,
    COPY_DIFF_NOTES, COPY_DIFF_PROTECTED_NODES, COPY_DIFF_TITLE, COPY_DIFF_TRACKS,
};
use crate::views::recovery_healer_ui::state::RepairDiffSummaryVm;
use crate::views::recovery_healer_ui::theme_bridge::RecoveryHealerColors;

pub fn push_repair_diff_card_commands(
    diff: Option<&RepairDiffSummaryVm>,
    rect: Rect,
    colors: &RecoveryHealerColors,
    focused_action: bool,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start = cmds.len();
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [8.0; 4],
        fill: RecoveryHealerColors::draw2d(colors.card_bg),
        stroke: RecoveryHealerColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 14.0, rect.origin.y + 10.0, 260.0, 20.0),
        COPY_DIFF_TITLE,
        14.0,
        RecoveryHealerColors::draw2d(colors.text_primary),
    ));

    let Some(summary) = diff else {
        cmds.push(Draw2dCommand::text(
            Rect::new(
                rect.origin.x + 14.0,
                rect.origin.y + 44.0,
                rect.size.x - 28.0,
                20.0,
            ),
            COPY_DIFF_EMPTY,
            12.0,
            RecoveryHealerColors::draw2d(colors.text_secondary),
        ));
        return cmds.len() - start;
    };

    if summary.backup_ready {
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(
                rect.origin.x + rect.size.x - 162.0,
                rect.origin.y + 8.0,
                148.0,
                24.0,
            ),
            radii: [5.0; 4],
            fill: RecoveryHealerColors::draw2d(colors.overlay_bg),
            stroke: RecoveryHealerColors::draw2d(colors.status_success),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                rect.origin.x + rect.size.x - 154.0,
                rect.origin.y + 12.0,
                134.0,
                16.0,
            ),
            COPY_DIFF_BACKUP_READY,
            10.0,
            RecoveryHealerColors::draw2d(colors.status_success),
        ));
    }

    let col_x = rect.origin.x + 14.0;
    let col_w = (rect.size.x - 28.0).max(240.0);
    let before_x = col_x + col_w * 0.52;
    let after_x = col_x + col_w * 0.76;

    cmds.push(Draw2dCommand::text(
        Rect::new(col_x, rect.origin.y + 40.0, col_w * 0.48, 16.0),
        COPY_DIFF_COL_METRIC,
        11.0,
        RecoveryHealerColors::draw2d(colors.text_secondary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(before_x, rect.origin.y + 40.0, col_w * 0.22, 16.0),
        COPY_DIFF_COL_BEFORE,
        11.0,
        RecoveryHealerColors::draw2d(colors.text_secondary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(after_x, rect.origin.y + 40.0, col_w * 0.22, 16.0),
        COPY_DIFF_COL_AFTER,
        11.0,
        RecoveryHealerColors::draw2d(colors.text_secondary),
    ));

    let rows = [
        (
            COPY_DIFF_TRACKS,
            summary.tracks_before,
            summary.tracks_after,
        ),
        (COPY_DIFF_CLIPS, summary.clips_before, summary.clips_after),
        (COPY_DIFF_NOTES, summary.notes_before, summary.notes_after),
        (
            COPY_DIFF_AUDIO_CLIPS,
            summary.audio_clips_before,
            summary.audio_clips_after,
        ),
        (
            COPY_DIFF_PROTECTED_NODES,
            summary.protected_nodes,
            summary.protected_nodes,
        ),
    ];

    for (idx, (label, before, after)) in rows.iter().enumerate() {
        let row_y = rect.origin.y + 62.0 + (idx as f32) * 26.0;
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(col_x, row_y, col_w, 22.0),
            radii: [4.0; 4],
            fill: RecoveryHealerColors::draw2d(colors.panel_bg),
            stroke: RecoveryHealerColors::draw2d(colors.divider),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(col_x + 8.0, row_y + 3.0, col_w * 0.46, 16.0),
            *label,
            11.0,
            RecoveryHealerColors::draw2d(colors.text_primary),
        ));
        cmds.push(Draw2dCommand::text(
            Rect::new(before_x, row_y + 3.0, col_w * 0.20, 16.0),
            format!("{before}"),
            11.0,
            RecoveryHealerColors::draw2d(colors.text_secondary),
        ));
        let after_color = if before == after {
            colors.status_success
        } else {
            colors.status_warning
        };
        cmds.push(Draw2dCommand::text(
            Rect::new(after_x, row_y + 3.0, col_w * 0.20, 16.0),
            format!("{after}"),
            11.0,
            RecoveryHealerColors::draw2d(after_color),
        ));
    }

    let btn_y = (rect.origin.y + rect.size.y - 42.0).max(rect.origin.y + 198.0);
    let btn_stroke = if focused_action {
        colors.focus_ring
    } else {
        colors.accent_primary
    };
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(col_x, btn_y, 180.0, 30.0),
        radii: [6.0; 4],
        fill: RecoveryHealerColors::draw2d(colors.accent_primary),
        stroke: RecoveryHealerColors::draw2d(btn_stroke),
        stroke_width: if focused_action { 2.0 } else { 1.0 },
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(col_x + 14.0, btn_y + 7.0, 152.0, 16.0),
        COPY_BTN_ONE_CLICK_REPAIR,
        12.0,
        RecoveryHealerColors::draw2d(colors.text_on_accent),
    ));

    cmds.len() - start
}
