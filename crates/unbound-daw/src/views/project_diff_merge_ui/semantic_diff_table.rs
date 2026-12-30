use unbound_ui::math::Rect;
use unbound_ui::widgets::Draw2dCommand;

use crate::views::project_diff_merge_ui::copy::{
    COPY_CLEAN_DIFF_BADGE, COPY_COL_LEFT, COPY_COL_RIGHT, COPY_COL_STRATEGY, COPY_COL_TRACK,
    COPY_CONFLICT_BADGE, COPY_DIFF_SECTION_TITLE, COPY_FILTER_ALL, COPY_FILTER_AUTOMATION,
    COPY_FILTER_MIDI, COPY_FILTER_MIXER, COPY_FILTER_TRACKS, COPY_STRATEGY_COEXIST,
    COPY_STRATEGY_KEEP, COPY_STRATEGY_TAKE,
};
use crate::views::project_diff_merge_ui::state::{
    DiffCategoryFilter, MAX_VISIBLE_DIFF_ROWS, MergeStrategyChoice, ProjectDiffMergeUiState,
};
use crate::views::project_diff_merge_ui::theme_bridge::ProjectDiffMergeColors;

#[must_use]
pub fn build_semantic_diff_table_commands(
    state: &ProjectDiffMergeUiState,
    width: f32,
    height: f32,
) -> Vec<Draw2dCommand> {
    let w = width.max(460.0);
    let h = height.max(260.0);
    let colors = ProjectDiffMergeColors::for_theme(state.theme_id);
    let mut cmds = Vec::with_capacity(280);

    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(0.0, 0.0, w, h),
        radii: [8.0; 4],
        fill: ProjectDiffMergeColors::draw2d(colors.card_bg),
        stroke: ProjectDiffMergeColors::draw2d(colors.border_strong),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(12.0, 10.0, 140.0, 18.0),
        COPY_DIFF_SECTION_TITLE,
        13.0,
        ProjectDiffMergeColors::draw2d(colors.text_primary),
    ));

    let filters = [
        (DiffCategoryFilter::All, COPY_FILTER_ALL),
        (DiffCategoryFilter::Tracks, COPY_FILTER_TRACKS),
        (DiffCategoryFilter::MidiNotes, COPY_FILTER_MIDI),
        (DiffCategoryFilter::Automation, COPY_FILTER_AUTOMATION),
        (DiffCategoryFilter::MixerChain, COPY_FILTER_MIXER),
    ];
    let mut fx = 156.0;
    for (filter, label) in filters {
        let active = state.active_filter == filter;
        let pill = Rect::new(fx, 8.0, 56.0, 22.0);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: pill,
            radii: [5.0; 4],
            fill: ProjectDiffMergeColors::draw2d(if active {
                colors.accent_primary
            } else {
                colors.panel_bg
            }),
            stroke: ProjectDiffMergeColors::draw2d(if active {
                colors.accent_primary
            } else {
                colors.border_subtle
            }),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(pill.origin.x + 6.0, pill.origin.y + 4.0, 44.0, 14.0),
            label,
            10.5,
            ProjectDiffMergeColors::draw2d(if active {
                colors.text_on_accent
            } else {
                colors.text_secondary
            }),
        ));
        fx += 62.0;
    }

    let col_track_w = w * 0.22;
    let col_val_w = w * 0.21;
    let col_strat_x = 12.0 + col_track_w + col_val_w * 2.0;

    cmds.push(Draw2dCommand::text(
        Rect::new(12.0, 38.0, col_track_w, 16.0),
        COPY_COL_TRACK,
        10.5,
        ProjectDiffMergeColors::draw2d(colors.text_secondary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(12.0 + col_track_w, 38.0, col_val_w, 16.0),
        COPY_COL_LEFT,
        10.5,
        ProjectDiffMergeColors::draw2d(colors.text_secondary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(12.0 + col_track_w + col_val_w, 38.0, col_val_w, 16.0),
        COPY_COL_RIGHT,
        10.5,
        ProjectDiffMergeColors::draw2d(colors.text_secondary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(col_strat_x, 38.0, (w - col_strat_x - 12.0).max(80.0), 16.0),
        COPY_COL_STRATEGY,
        10.5,
        ProjectDiffMergeColors::draw2d(colors.text_secondary),
    ));

    let mut y = 58.0;
    let row_h = 26.0;
    for row in state
        .diff_rows
        .iter()
        .filter(|r| {
            state.active_filter == DiffCategoryFilter::All || r.category == state.active_filter
        })
        .take(MAX_VISIBLE_DIFF_ROWS)
    {
        if y + row_h > h - 8.0 {
            break;
        }
        let row_rect = Rect::new(10.0, y, w - 20.0, row_h - 3.0);
        let fill = if row.has_conflict {
            colors.status_error_soft
        } else {
            colors.panel_bg
        };
        let stroke = if row.has_conflict {
            colors.status_error
        } else {
            colors.border_subtle
        };
        cmds.push(Draw2dCommand::RoundedRect {
            rect: row_rect,
            radii: [4.0; 4],
            fill: ProjectDiffMergeColors::draw2d(fill),
            stroke: ProjectDiffMergeColors::draw2d(stroke),
            stroke_width: 1.0,
            opacity: 1.0,
        });

        let track_summary = format!("{} · {}", row.track_name, row.change_kind_zh);
        cmds.push(Draw2dCommand::text(
            Rect::new(16.0, y + 4.0, col_track_w - 8.0, 16.0),
            track_summary,
            10.5,
            ProjectDiffMergeColors::draw2d(colors.text_primary),
        ));
        cmds.push(Draw2dCommand::text(
            Rect::new(14.0 + col_track_w, y + 4.0, col_val_w - 6.0, 16.0),
            row.left_value_zh.clone(),
            10.5,
            ProjectDiffMergeColors::draw2d(colors.text_primary),
        ));
        cmds.push(Draw2dCommand::text(
            Rect::new(
                14.0 + col_track_w + col_val_w,
                y + 4.0,
                col_val_w - 6.0,
                16.0,
            ),
            row.right_value_zh.clone(),
            10.5,
            ProjectDiffMergeColors::draw2d(colors.text_primary),
        ));

        let badge_text = if row.has_conflict {
            match row.selected_strategy {
                Some(MergeStrategyChoice::KeepCurrent) => COPY_STRATEGY_KEEP,
                Some(MergeStrategyChoice::TakeIncoming) => COPY_STRATEGY_TAKE,
                Some(MergeStrategyChoice::CoexistNewTrack) => COPY_STRATEGY_COEXIST,
                None => COPY_CONFLICT_BADGE,
            }
        } else {
            COPY_CLEAN_DIFF_BADGE
        };
        let badge_w = (w - col_strat_x - 18.0).clamp(64.0, 120.0);
        let badge_rect = Rect::new(col_strat_x, y + 2.0, badge_w, 19.0);
        let badge_fill = if row.has_conflict && row.selected_strategy.is_none() {
            colors.status_error
        } else if row.has_conflict {
            colors.diff_soft
        } else {
            colors.status_success_soft
        };
        let badge_text_color = if row.has_conflict && row.selected_strategy.is_none() {
            colors.text_on_accent
        } else {
            colors.text_primary
        };
        cmds.push(Draw2dCommand::RoundedRect {
            rect: badge_rect,
            radii: [4.0; 4],
            fill: ProjectDiffMergeColors::draw2d(badge_fill),
            stroke: ProjectDiffMergeColors::draw2d(colors.border_subtle),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                badge_rect.origin.x + 6.0,
                badge_rect.origin.y + 3.0,
                badge_w - 10.0,
                14.0,
            ),
            badge_text,
            10.0,
            ProjectDiffMergeColors::draw2d(badge_text_color),
        ));

        y += row_h;
    }

    cmds
}
