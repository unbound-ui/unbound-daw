use unbound_ui::math::Rect;
use unbound_ui::widgets::Draw2dCommand;

use crate::views::project_diff_merge_ui::copy::{
    COPY_BTN_EXECUTE_MERGE, COPY_MASK_AUDIO, COPY_MASK_AUTO, COPY_MASK_MIDI, COPY_MASK_MIXER,
    COPY_MASK_PLUGINS, COPY_MERGE_SECTION_TITLE, format_conflict_counter_zh,
};
use crate::views::project_diff_merge_ui::state::{
    MAX_VISIBLE_SELECTIVE_TRACKS, ProjectDiffMergeUiState,
};
use crate::views::project_diff_merge_ui::theme_bridge::ProjectDiffMergeColors;

#[must_use]
pub fn build_selective_merge_bar_commands(
    state: &ProjectDiffMergeUiState,
    width: f32,
    height: f32,
) -> Vec<Draw2dCommand> {
    let w = width.max(640.0);
    let h = height.max(96.0);
    let colors = ProjectDiffMergeColors::for_theme(state.theme_id);
    let mut cmds = Vec::with_capacity(140);

    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(0.0, 0.0, w, h),
        radii: [8.0; 4],
        fill: ProjectDiffMergeColors::draw2d(colors.card_bg),
        stroke: ProjectDiffMergeColors::draw2d(colors.border_strong),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(12.0, 8.0, 160.0, 18.0),
        COPY_MERGE_SECTION_TITLE,
        12.5,
        ProjectDiffMergeColors::draw2d(colors.text_primary),
    ));

    cmds.push(Draw2dCommand::text(
        Rect::new(180.0, 9.0, 180.0, 16.0),
        format_conflict_counter_zh(state.unresolved_conflict_count),
        11.0,
        ProjectDiffMergeColors::draw2d(if state.unresolved_conflict_count > 0 {
            colors.status_warning
        } else {
            colors.status_success
        }),
    ));

    let exec_rect = Rect::new(w - 132.0, 6.0, 120.0, 24.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: exec_rect,
        radii: [5.0; 4],
        fill: ProjectDiffMergeColors::draw2d(colors.accent_primary),
        stroke: ProjectDiffMergeColors::draw2d(colors.accent_primary),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            exec_rect.origin.x + 12.0,
            exec_rect.origin.y + 4.0,
            96.0,
            16.0,
        ),
        COPY_BTN_EXECUTE_MERGE,
        11.0,
        ProjectDiffMergeColors::draw2d(colors.text_on_accent),
    ));

    let masks_labels = [
        COPY_MASK_MIDI,
        COPY_MASK_AUDIO,
        COPY_MASK_AUTO,
        COPY_MASK_MIXER,
        COPY_MASK_PLUGINS,
    ];

    let mut x = 12.0;
    let card_w = ((w - 24.0) / 4.0 - 6.0).max(140.0);
    let mut y = 36.0;
    for (idx, track) in state
        .selective_tracks
        .iter()
        .take(MAX_VISIBLE_SELECTIVE_TRACKS)
        .enumerate()
    {
        if idx > 0 && idx % 4 == 0 {
            x = 12.0;
            y += 28.0;
        }
        if y + 24.0 > h - 4.0 {
            break;
        }
        let row_rect = Rect::new(x, y, card_w, 24.0);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: row_rect,
            radii: [4.0; 4],
            fill: ProjectDiffMergeColors::draw2d(if track.import_selected {
                colors.accent_soft
            } else {
                colors.panel_bg
            }),
            stroke: ProjectDiffMergeColors::draw2d(if track.import_selected {
                colors.accent_primary
            } else {
                colors.border_subtle
            }),
            stroke_width: 1.0,
            opacity: 1.0,
        });

        let flags = [
            track.mask_midi,
            track.mask_audio,
            track.mask_automation,
            track.mask_mixer,
            track.mask_plugins,
        ];
        let mut active_parts = Vec::new();
        for (label, enabled) in masks_labels.iter().zip(flags.iter()) {
            if *enabled {
                active_parts.push(*label);
            }
        }
        let summary = if active_parts.is_empty() {
            format!("{}：未选", track.track_name)
        } else {
            format!("{}：{}", track.track_name, active_parts.join("/"))
        };
        cmds.push(Draw2dCommand::text(
            Rect::new(x + 6.0, y + 4.0, card_w - 12.0, 16.0),
            summary,
            10.0,
            ProjectDiffMergeColors::draw2d(colors.text_primary),
        ));
        x += card_w + 6.0;
    }

    cmds
}
