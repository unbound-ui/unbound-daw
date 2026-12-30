use unbound_app::prelude::{BadgeDesc, Dim, RawNodeDesc, Role, TextStyle};
use unbound_app::{Edges, ViewBuilder};
use unbound_ui::math::Vec2;

use crate::views::project_diff_merge_ui::branch_tree_panel::build_branch_tree_commands;
use crate::views::project_diff_merge_ui::copy::{
    COPY_ACC_BRANCH_TREE, COPY_ACC_DIFF_TABLE, COPY_ACC_MERGE_BAR, COPY_ACC_ROOT, COPY_FOOTER_HINT,
    COPY_PANEL_SUBTITLE, COPY_PANEL_TITLE, format_conflict_counter_zh,
};
use crate::views::project_diff_merge_ui::selective_merge_bar::build_selective_merge_bar_commands;
use crate::views::project_diff_merge_ui::semantic_diff_table::build_semantic_diff_table_commands;
use crate::views::project_diff_merge_ui::state::{
    ProjectDiffMergeRenderStats, ProjectDiffMergeUiState,
};
use crate::views::project_diff_merge_ui::theme_bridge::ProjectDiffMergeColors;

const fn ui_hash(name: &str) -> u64 {
    let bytes = name.as_bytes();
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut i = 0;
    while i < bytes.len() {
        hash ^= bytes[i] as u64;
        hash = hash.wrapping_mul(0x0100_0000_01b3);
        i += 1;
    }
    hash
}

const KEY_ROOT: u64 = ui_hash("daw_project_diff_merge_root");
const KEY_HEADER: u64 = ui_hash("daw_project_diff_merge_header");
const KEY_MAIN_ROW: u64 = ui_hash("daw_project_diff_merge_main_row");
const KEY_TREE_CANVAS: u64 = ui_hash("daw_project_diff_merge_tree_canvas");
const KEY_DIFF_CANVAS: u64 = ui_hash("daw_project_diff_merge_diff_canvas");
const KEY_MERGE_CANVAS: u64 = ui_hash("daw_project_diff_merge_bar_canvas");
const KEY_FOOTER: u64 = ui_hash("daw_project_diff_merge_footer");

#[must_use]
pub fn count_project_diff_merge_primitives(
    state: &ProjectDiffMergeUiState,
    width_px: f32,
    height_px: f32,
) -> ProjectDiffMergeRenderStats {
    let w = width_px.max(920.0);
    let h = height_px.max(600.0);
    let inner_w = (w - 20.0).max(900.0);
    let tree_w = (inner_w * 0.30).floor().max(260.0);
    let diff_w = (inner_w - tree_w - 8.0).max(480.0);
    let bar_h = 104.0;
    let main_h = (h - 96.0 - bar_h - 16.0).max(320.0);

    let tree_primitives = build_branch_tree_commands(state, tree_w, main_h).len();
    let diff_table_primitives = build_semantic_diff_table_commands(state, diff_w, main_h).len();
    let merge_bar_primitives = build_selective_merge_bar_commands(state, inner_w, bar_h).len();

    ProjectDiffMergeRenderStats {
        total_primitives: tree_primitives + diff_table_primitives + merge_bar_primitives,
        tree_primitives,
        diff_table_primitives,
        merge_bar_primitives,
    }
}

pub fn build_project_diff_merge_view(
    state: &ProjectDiffMergeUiState,
    width_px: f32,
    height_px: f32,
    view: &mut ViewBuilder<'_>,
) -> ProjectDiffMergeRenderStats {
    let w = width_px.max(920.0);
    let h = height_px.max(600.0);
    let inner_w = (w - 20.0).max(900.0);
    let tree_w = (inner_w * 0.30).floor().max(260.0);
    let diff_w = (inner_w - tree_w - 8.0).max(480.0);
    let bar_h = 104.0;
    let main_h = (h - 96.0 - bar_h - 16.0).max(320.0);

    let colors = ProjectDiffMergeColors::for_theme(state.theme_id);
    let tree_cmds = build_branch_tree_commands(state, tree_w, main_h);
    let diff_cmds = build_semantic_diff_table_commands(state, diff_w, main_h);
    let merge_cmds = build_selective_merge_bar_commands(state, inner_w, bar_h);

    let stats = ProjectDiffMergeRenderStats {
        total_primitives: tree_cmds.len() + diff_cmds.len() + merge_cmds.len(),
        tree_primitives: tree_cmds.len(),
        diff_table_primitives: diff_cmds.len(),
        merge_bar_primitives: merge_cmds.len(),
    };

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(w))
        .height(Dim::px(h))
        .fill_rgba(colors.panel_bg.to_rgba_array())
        .padding(Edges::ltrb(10.0, 8.0, 10.0, 8.0))
        .gap(8.0);

    view.container(KEY_ROOT, root_desc, |root| {
        let header_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .fill_rgba(colors.card_bg.to_rgba_array())
            .padding(Edges::ltrb(10.0, 6.0, 10.0, 6.0))
            .gap(10.0);
        root.container(KEY_HEADER, header_desc, |header| {
            header.text(
                ui_hash("daw_project_diff_merge_title"),
                COPY_PANEL_TITLE,
                TextStyle::sized(14.5),
            );
            header.text(
                ui_hash("daw_project_diff_merge_subtitle"),
                COPY_PANEL_SUBTITLE,
                TextStyle::sized(10.5),
            );
            header.badge(
                ui_hash("daw_project_diff_merge_conflict_badge"),
                BadgeDesc::label(format_conflict_counter_zh(state.unresolved_conflict_count)),
            );
        });

        let main_row_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(8.0);
        root.container(KEY_MAIN_ROW, main_row_desc, |row| {
            row.canvas_draw_list(KEY_TREE_CANVAS, Some(Vec2::new(tree_w, main_h)), tree_cmds);
            row.declare_semantic(KEY_TREE_CANVAS, Role::Group, COPY_ACC_BRANCH_TREE);

            row.canvas_draw_list(KEY_DIFF_CANVAS, Some(Vec2::new(diff_w, main_h)), diff_cmds);
            row.declare_semantic(KEY_DIFF_CANVAS, Role::Group, COPY_ACC_DIFF_TABLE);
        });

        root.canvas_draw_list(
            KEY_MERGE_CANVAS,
            Some(Vec2::new(inner_w, bar_h)),
            merge_cmds,
        );
        root.declare_semantic(KEY_MERGE_CANVAS, Role::Group, COPY_ACC_MERGE_BAR);

        let footer_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .fill_rgba(colors.card_bg.to_rgba_array())
            .padding(Edges::ltrb(10.0, 5.0, 10.0, 5.0))
            .gap(10.0);
        root.container(KEY_FOOTER, footer_desc, |footer| {
            footer.text(
                ui_hash("daw_project_diff_merge_footer_hint"),
                COPY_FOOTER_HINT,
                TextStyle::sized(10.0),
            );
            footer.badge(
                ui_hash("daw_project_diff_merge_theme_badge"),
                BadgeDesc::label(state.theme_id.display_name()),
            );
        });

        root.declare_semantic(KEY_ROOT, Role::Group, COPY_ACC_ROOT);
    });

    stats
}
