use std::collections::BTreeSet;

use unbound_app::Edges;
use unbound_app::prelude::{
    AppContext, AppEvent, Application, BadgeDesc, ButtonDesc, ButtonVariant, CardDesc, Dim,
    DirtyFlags, DividerDesc, EventOutcome, RawNodeDesc, Role, SliderDesc, TextStyle, ViewBuilder,
    ui_key,
};
use unbound_daw_core::folder_vca::{
    EffectiveTrackVcaState, FolderMember, FolderSummaryOverview, ProjectFolderVcaState,
    TrackFolderId, VcaGroupId, compute_folder_summary_overview, evaluate_effective_track_vca,
    load_project_folder_vca,
};
use unbound_daw_core::id::TrackId;
use unbound_daw_core::model::{MAX_TRACK_GAIN_DB, MIN_TRACK_GAIN_DB, Project};
use unbound_daw_core::timebase::Tick;
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::tracks::is_dark_theme;
use crate::views::viewmodel::track_color_draw;

use super::state::{FolderVcaViewAction, FolderVcaViewController, FolderVcaViewState};

const fn folder_vca_key(name: &str) -> u64 {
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

pub const KEY_FOLDER_VCA_ROOT: u64 = folder_vca_key("daw_folder_vca_root");
pub const KEY_FOLDER_TREE_CARD: u64 = folder_vca_key("daw_folder_tree_card");
pub const KEY_VCA_STRIP_CARD: u64 = folder_vca_key("daw_vca_strip_card");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FolderTreeRowKind {
    Folder(TrackFolderId),
    Track(TrackId),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FolderTreeRow {
    pub depth: usize,
    pub kind: FolderTreeRowKind,
    pub collapsed: bool,
    pub summary_overview: Option<FolderSummaryOverview>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GhostFaderIndicator {
    pub track_id: TrackId,
    pub track_name: String,
    pub color_index: u8,
    pub evaluated: EffectiveTrackVcaState,
}

pub fn build_visible_folder_tree_rows(
    project: &Project,
    state: &ProjectFolderVcaState,
) -> Vec<FolderTreeRow> {
    let mut rows = Vec::new();
    let mut assigned_tracks: BTreeSet<TrackId> = BTreeSet::new();
    for folder in state.folders.values() {
        for &member in &folder.members {
            if let FolderMember::Track(tid) = member {
                assigned_tracks.insert(tid);
            }
        }
    }

    let mut visited_folders: BTreeSet<TrackFolderId> = BTreeSet::new();
    for (&folder_id, folder) in &state.folders {
        if folder.parent_folder_id.is_none() {
            append_folder_rows(
                project,
                state,
                folder_id,
                0,
                &mut visited_folders,
                &mut rows,
            );
        }
    }

    for &track_id in project.tracks.keys() {
        if !assigned_tracks.contains(&track_id) {
            rows.push(FolderTreeRow {
                depth: 0,
                kind: FolderTreeRowKind::Track(track_id),
                collapsed: false,
                summary_overview: None,
            });
        }
    }

    rows
}

fn append_folder_rows(
    project: &Project,
    state: &ProjectFolderVcaState,
    folder_id: TrackFolderId,
    depth: usize,
    visited: &mut BTreeSet<TrackFolderId>,
    rows: &mut Vec<FolderTreeRow>,
) {
    if !visited.insert(folder_id) {
        return;
    }
    let Some(folder) = state.folders.get(&folder_id) else {
        return;
    };
    let summary_overview = if folder.collapsed {
        compute_folder_summary_overview(project, state, folder_id).ok()
    } else {
        None
    };
    rows.push(FolderTreeRow {
        depth,
        kind: FolderTreeRowKind::Folder(folder_id),
        collapsed: folder.collapsed,
        summary_overview,
    });
    if folder.collapsed {
        return;
    }
    for &member in &folder.members {
        match member {
            FolderMember::Track(track_id) => {
                if project.tracks.contains_key(&track_id) {
                    rows.push(FolderTreeRow {
                        depth: depth + 1,
                        kind: FolderTreeRowKind::Track(track_id),
                        collapsed: false,
                        summary_overview: None,
                    });
                }
            }
            FolderMember::Folder(child_id) => {
                append_folder_rows(project, state, child_id, depth + 1, visited, rows);
            }
        }
    }
}

pub fn compute_vca_ghost_faders(
    project: &Project,
    state: &ProjectFolderVcaState,
    vca_id: VcaGroupId,
    tick: Tick,
) -> Vec<GhostFaderIndicator> {
    let Some(vca) = state.vca_groups.get(&vca_id) else {
        return Vec::new();
    };
    let mut indicators = Vec::with_capacity(vca.member_track_ids.len());
    for &track_id in &vca.member_track_ids {
        let Some(track) = project.tracks.get(&track_id) else {
            continue;
        };
        if let Ok(evaluated) = evaluate_effective_track_vca(project, state, track_id, tick) {
            indicators.push(GhostFaderIndicator {
                track_id,
                track_name: track.name.as_str().to_string(),
                color_index: track.color_index,
                evaluated,
            });
        }
    }
    indicators
}

pub fn build_folder_summary_draw_commands(
    overview: &FolderSummaryOverview,
    total_ticks: u64,
    width_px: f32,
    height_px: f32,
    dark: bool,
) -> Vec<Draw2dCommand> {
    let w = width_px.max(48.0);
    let h = height_px.max(20.0);
    let span_ticks = total_ticks.max(1) as f32;
    let mut cmds = Vec::new();

    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(0.0, 0.0, w, h),
        radii: [4.0; 4],
        fill: Draw2dColor::Token(Token::SURFACE_SUNKEN),
        stroke: Draw2dColor::Token(Token::OUTLINE),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    for seg in &overview.segments {
        let x0 = ((seg.start_tick.get() as f32 / span_ticks) * w).clamp(1.0, w - 3.0);
        let x1 = ((seg.end_tick.get() as f32 / span_ticks) * w).clamp(x0 + 4.0, w - 1.0);
        let seg_w = (x1 - x0).max(4.0);

        let primary_color = seg.color_indices.first().copied().unwrap_or(0);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(x0, 2.0, seg_w, h - 4.0),
            radii: [3.0; 4],
            fill: track_color_draw(primary_color, dark),
            stroke: Draw2dColor::Token(Token::OUTLINE),
            stroke_width: 0.75,
            opacity: 0.42,
        });

        let strip_count = seg.color_indices.len().clamp(1, 4);
        let strip_h = ((h - 8.0) / strip_count as f32).max(2.0);
        for (idx, &color_idx) in seg.color_indices.iter().take(4).enumerate() {
            let strip_y = 4.0 + (idx as f32) * strip_h;
            cmds.push(Draw2dCommand::Rect {
                rect: Rect::new(
                    x0 + 2.0,
                    strip_y,
                    (seg_w - 4.0).max(2.0),
                    (strip_h - 1.0).max(1.5),
                ),
                fill: track_color_draw(color_idx, dark),
                stroke: Draw2dColor::Token(Token::NONE),
                stroke_width: 0.0,
                opacity: 0.92,
            });
        }
    }

    cmds
}

pub fn build_ghost_fader_draw_commands(
    base_gain_db: f64,
    effective_gain_db: f64,
    audible: bool,
    width_px: f32,
    height_px: f32,
) -> Vec<Draw2dCommand> {
    let w = width_px.max(48.0);
    let h = height_px.max(10.0);
    let range = MAX_TRACK_GAIN_DB - MIN_TRACK_GAIN_DB;
    let base_norm = ((base_gain_db - MIN_TRACK_GAIN_DB) / range).clamp(0.0, 1.0) as f32;
    let eff_norm = if audible {
        ((effective_gain_db - MIN_TRACK_GAIN_DB) / range).clamp(0.0, 1.0) as f32
    } else {
        0.0
    };

    let mut cmds = Vec::new();
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(0.0, 0.0, w, h),
        radii: [3.0; 4],
        fill: Draw2dColor::Token(Token::SURFACE_SUNKEN),
        stroke: Draw2dColor::Token(Token::OUTLINE),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    if eff_norm > 0.0 {
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(1.0, 1.0, (w - 2.0) * eff_norm, h - 2.0),
            radii: [2.0; 4],
            fill: Draw2dColor::Token(Token::PRIMARY),
            stroke: Draw2dColor::Token(Token::NONE),
            stroke_width: 0.0,
            opacity: 0.85,
        });
    }

    let base_x = (1.0 + (w - 2.0) * base_norm).clamp(1.0, w - 2.0);
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(base_x, 0.0),
        end: Vec2::new(base_x, h),
        color: Draw2dColor::Token(Token::WARNING),
        width: 2.0,
        opacity: 1.0,
    });

    cmds
}

pub struct FolderVcaPanelProps<'a> {
    pub project: &'a Project,
    pub folder_vca_state: &'a ProjectFolderVcaState,
    pub view_state: &'a FolderVcaViewState,
    pub can_undo: bool,
    pub can_redo: bool,
    pub viewport: Vec2,
}

pub fn build_folder_vca_workspace_panel(
    props: &FolderVcaPanelProps<'_>,
    view: &mut ViewBuilder<'_>,
) {
    let project = props.project;
    let folder_vca_state = props.folder_vca_state;
    let view_state = props.view_state;
    let can_undo = props.can_undo;
    let can_redo = props.can_redo;
    let width_px = props.viewport.x;
    let height_px = props.viewport.y;
    let dark = is_dark_theme(view_state.theme);
    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(width_px.max(520.0)))
        .height(Dim::px(height_px.max(240.0)))
        .fill(Token::SURFACE.raw())
        .padding(Edges::ltrb(10.0, 8.0, 10.0, 8.0))
        .gap(8.0);

    view.container(KEY_FOLDER_VCA_ROOT, root_desc, |root| {
        let header_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(8.0);
        root.container(ui_key!("daw_folder_vca_header"), header_desc, |bar| {
            bar.text(
                ui_key!("daw_folder_vca_title"),
                "轨道文件夹与 VCA 编组主控",
                TextStyle::sized(14.0),
            );
            bar.badge(
                ui_key!("daw_folder_count_badge"),
                BadgeDesc::label(format!("{} 个文件夹", folder_vca_state.folders.len())),
            );
            bar.badge(
                ui_key!("daw_vca_count_badge"),
                BadgeDesc::label(format!("{} 组 VCA 主控", folder_vca_state.vca_groups.len())),
            );
            let undo_btn = ButtonDesc::new(Rect::ZERO, "撤销")
                .with_variant(if can_undo {
                    ButtonVariant::Secondary
                } else {
                    ButtonVariant::Subtle
                })
                .compact()
                .with_accessible_name("撤销文件夹与编组操作");
            bar.button_action(
                ui_key!("daw_folder_vca_undo"),
                undo_btn,
                FolderVcaViewAction::Undo,
            );
            let redo_btn = ButtonDesc::new(Rect::ZERO, "重做")
                .with_variant(if can_redo {
                    ButtonVariant::Secondary
                } else {
                    ButtonVariant::Subtle
                })
                .compact()
                .with_accessible_name("重做文件夹与编组操作");
            bar.button_action(
                ui_key!("daw_folder_vca_redo"),
                redo_btn,
                FolderVcaViewAction::Redo,
            );
            bar.badge(
                ui_key!("daw_folder_vca_status"),
                BadgeDesc::label(view_state.status_message.clone()),
            );
        });

        root.divider(ui_key!("daw_folder_vca_div"), DividerDesc::rule());

        let body_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .flex_grow(1.0)
            .gap(10.0);
        root.container(ui_key!("daw_folder_vca_body"), body_desc, |body| {
            build_folder_tree_section(project, folder_vca_state, view_state, width_px, dark, body);
            build_vca_strips_section(project, folder_vca_state, view_state, body);
        });

        root.declare_semantic(
            KEY_FOLDER_VCA_ROOT,
            Role::Group,
            "轨道文件夹与 VCA 编组面板",
        );
    });
}

fn build_folder_tree_section(
    project: &Project,
    folder_vca_state: &ProjectFolderVcaState,
    view_state: &FolderVcaViewState,
    width_px: f32,
    dark: bool,
    view: &mut ViewBuilder<'_>,
) {
    let rows = build_visible_folder_tree_rows(project, folder_vca_state);
    let summary_canvas_w = (width_px * 0.28).clamp(140.0, 320.0);
    let col_desc = RawNodeDesc::container()
        .column()
        .flex_grow(1.2)
        .height(Dim::percent(100.0))
        .gap(6.0);

    view.container(ui_key!("daw_folder_tree_col"), col_desc, |col| {
        col.card(KEY_FOLDER_TREE_CARD, CardDesc::default(), |card| {
            card.text(
                ui_key!("daw_folder_tree_heading"),
                "轨道层级与折叠缩略预览",
                TextStyle::sized(13.0),
            );
            card.divider(ui_key!("daw_folder_tree_div"), DividerDesc::rule());

            for (idx, row) in rows.iter().enumerate() {
                let seed = (idx as u64 + 1).wrapping_mul(0x9E37_79B9);
                let indent_px = (row.depth as f32) * 14.0;
                match row.kind {
                    FolderTreeRowKind::Folder(folder_id) => {
                        let Some(folder) = folder_vca_state.folders.get(&folder_id) else {
                            continue;
                        };
                        let selected = view_state.selected_folder_id == Some(folder_id);
                        let row_desc = RawNodeDesc::container()
                            .row()
                            .width(Dim::percent(100.0))
                            .fill(if selected {
                                Token::ACCENT_SOFT.raw()
                            } else {
                                Token::SURFACE_RAISED.raw()
                            })
                            .padding(Edges::ltrb(8.0 + indent_px, 4.0, 8.0, 4.0))
                            .gap(6.0);
                        card.container(ui_key!("daw_folder_row") ^ seed, row_desc, |r| {
                            let arrow_label = if folder.collapsed { "▸" } else { "▾" };
                            let toggle_a11y = if folder.collapsed {
                                format!("展开文件夹 {}", folder.name.as_str())
                            } else {
                                format!("折叠文件夹 {}", folder.name.as_str())
                            };
                            let toggle_btn = ButtonDesc::new(Rect::ZERO, arrow_label)
                                .with_variant(ButtonVariant::Subtle)
                                .compact()
                                .with_accessible_name(toggle_a11y);
                            r.button_action(
                                ui_key!("daw_folder_toggle") ^ folder_id.get(),
                                toggle_btn,
                                FolderVcaViewAction::ToggleFolderCollapse { folder_id },
                            );

                            let sel_btn = ButtonDesc::list_item(
                                format!("文件夹：{}", folder.name.as_str()),
                                selected,
                            )
                            .compact()
                            .with_accessible_name(format!("选择文件夹 {}", folder.name.as_str()));
                            r.button_action(
                                ui_key!("daw_folder_select") ^ folder_id.get(),
                                sel_btn,
                                FolderVcaViewAction::SelectFolder { folder_id },
                            );

                            r.badge(
                                ui_key!("daw_folder_member_cnt") ^ folder_id.get(),
                                BadgeDesc::label(format!("{} 项", folder.members.len())),
                            );

                            if let Some(overview) = &row.summary_overview {
                                let cmds = build_folder_summary_draw_commands(
                                    overview,
                                    view_state.total_timeline_ticks,
                                    summary_canvas_w,
                                    22.0,
                                    dark,
                                );
                                let canvas_key =
                                    ui_key!("daw_folder_summary_canvas") ^ folder_id.get();
                                r.canvas_draw_list(
                                    canvas_key,
                                    Some(Vec2::new(summary_canvas_w, 22.0)),
                                    cmds,
                                );
                                r.declare_semantic(
                                    canvas_key,
                                    Role::Canvas,
                                    format!("{} 折叠缩略片段条", folder.name.as_str()),
                                );
                            }
                        });
                    }
                    FolderTreeRowKind::Track(track_id) => {
                        let Some(track) = project.tracks.get(&track_id) else {
                            continue;
                        };
                        let eval = evaluate_effective_track_vca(
                            project,
                            folder_vca_state,
                            track_id,
                            view_state.preview_tick,
                        )
                        .ok();
                        let row_desc = RawNodeDesc::container()
                            .row()
                            .width(Dim::percent(100.0))
                            .fill(Token::SURFACE_SUNKEN.raw())
                            .padding(Edges::ltrb(10.0 + indent_px, 3.0, 8.0, 3.0))
                            .gap(6.0);
                        card.container(ui_key!("daw_folder_track_row") ^ seed, row_desc, |r| {
                            r.text(
                                ui_key!("daw_folder_track_name") ^ track_id.get(),
                                track.name.as_str().to_string(),
                                TextStyle::sized(12.0),
                            );
                            if let Some(ev) = eval {
                                r.badge(
                                    ui_key!("daw_folder_track_eff_gain") ^ track_id.get(),
                                    BadgeDesc::label(format!(
                                        "有效 {:+.1} dB",
                                        ev.effective_gain_db
                                    )),
                                );
                                if ev.muted_by_vca {
                                    r.badge(
                                        ui_key!("daw_folder_track_vca_mute") ^ track_id.get(),
                                        BadgeDesc::label("编组静音"),
                                    );
                                } else if ev.soloed_by_vca {
                                    r.badge(
                                        ui_key!("daw_folder_track_vca_solo") ^ track_id.get(),
                                        BadgeDesc::label("编组独奏"),
                                    );
                                }
                            }
                        });
                    }
                }
            }
        });
    });
}

fn build_vca_strips_section(
    project: &Project,
    folder_vca_state: &ProjectFolderVcaState,
    view_state: &FolderVcaViewState,
    view: &mut ViewBuilder<'_>,
) {
    let col_desc = RawNodeDesc::container()
        .column()
        .flex_grow(1.0)
        .height(Dim::percent(100.0))
        .gap(6.0);

    view.container(ui_key!("daw_vca_col"), col_desc, |col| {
        col.card(KEY_VCA_STRIP_CARD, CardDesc::default(), |card| {
            card.text(
                ui_key!("daw_vca_heading"),
                "VCA 编组主控推子",
                TextStyle::sized(13.0),
            );
            card.divider(ui_key!("daw_vca_div"), DividerDesc::rule());

            if folder_vca_state.vca_groups.is_empty() {
                card.text(
                    ui_key!("daw_vca_empty"),
                    "当前工程尚未创建 VCA 编组",
                    TextStyle::sized(12.0),
                );
                return;
            }

            for (&vca_id, vca) in &folder_vca_state.vca_groups {
                let selected = view_state.selected_vca_id == Some(vca_id);
                let strip_desc = RawNodeDesc::container()
                    .column()
                    .width(Dim::percent(100.0))
                    .fill(if selected {
                        Token::ACCENT_SOFT.raw()
                    } else {
                        Token::SURFACE_RAISED.raw()
                    })
                    .padding(Edges::ltrb(8.0, 6.0, 8.0, 6.0))
                    .gap(5.0);

                card.container(
                    ui_key!("daw_vca_strip") ^ vca_id.get(),
                    strip_desc,
                    |strip| {
                        strip.row(ui_key!("daw_vca_strip_top") ^ vca_id.get(), |top| {
                            top.badge(
                                ui_key!("daw_vca_kind_badge") ^ vca_id.get(),
                                BadgeDesc::label("VCA 主控"),
                            );
                            let sel_btn =
                                ButtonDesc::list_item(vca.name.as_str().to_string(), selected)
                                    .compact()
                                    .with_accessible_name(format!(
                                        "选择编组 {}",
                                        vca.name.as_str()
                                    ));
                            top.button_action(
                                ui_key!("daw_vca_sel") ^ vca_id.get(),
                                sel_btn,
                                FolderVcaViewAction::SelectVca { vca_id },
                            );
                            top.badge(
                                ui_key!("daw_vca_gain_readout") ^ vca_id.get(),
                                BadgeDesc::label(format!("{:+.1} dB", vca.master_gain_db.get())),
                            );
                        });

                        strip.row(ui_key!("daw_vca_strip_ctrl") ^ vca_id.get(), |ctrl| {
                            let slider_desc = SliderDesc::new(
                                Rect::ZERO,
                                "主控增益",
                                vca.master_gain_db.get() as f32,
                                MIN_TRACK_GAIN_DB as f32,
                                MAX_TRACK_GAIN_DB as f32,
                            );
                            ctrl.slider_action_sized(
                                ui_key!("daw_vca_fader") ^ vca_id.get(),
                                slider_desc,
                                160.0,
                                move |next_val| FolderVcaViewAction::SetVcaMasterGain {
                                    vca_id,
                                    gain_db: f64::from(next_val),
                                },
                            );

                            let mute_btn = ButtonDesc::toggle_button("静音", vca.muted)
                                .compact()
                                .with_accessible_name(format!("静音编组 {}", vca.name.as_str()));
                            ctrl.button_action(
                                ui_key!("daw_vca_mute") ^ vca_id.get(),
                                mute_btn,
                                FolderVcaViewAction::ToggleVcaMute { vca_id },
                            );

                            let solo_btn = ButtonDesc::toggle_button("独奏", vca.soloed)
                                .compact()
                                .with_accessible_name(format!("独奏编组 {}", vca.name.as_str()));
                            ctrl.button_action(
                                ui_key!("daw_vca_solo") ^ vca_id.get(),
                                solo_btn,
                                FolderVcaViewAction::ToggleVcaSolo { vca_id },
                            );

                            let bake_btn = ButtonDesc::new(Rect::ZERO, "烘焙自动化")
                                .with_variant(ButtonVariant::Secondary)
                                .compact()
                                .with_accessible_name(format!(
                                    "将 {} 自动化烘焙至成员音轨",
                                    vca.name.as_str()
                                ));
                            ctrl.button_action(
                                ui_key!("daw_vca_bake") ^ vca_id.get(),
                                bake_btn,
                                FolderVcaViewAction::BakeVcaAutomation {
                                    vca_id,
                                    reset_vca_after_bake: true,
                                },
                            );
                        });

                        let ghosts = compute_vca_ghost_faders(
                            project,
                            folder_vca_state,
                            vca_id,
                            view_state.preview_tick,
                        );
                        for ghost in ghosts {
                            let key_mix = (vca_id.get() << 32) ^ ghost.track_id.get();
                            strip.row(ui_key!("daw_vca_ghost_row") ^ key_mix, |grow| {
                                grow.text(
                                    ui_key!("daw_vca_ghost_name") ^ key_mix,
                                    ghost.track_name.clone(),
                                    TextStyle::sized(11.0),
                                );
                                let cmds = build_ghost_fader_draw_commands(
                                    ghost.evaluated.track_base_gain_db,
                                    ghost.evaluated.effective_gain_db,
                                    ghost.evaluated.audible,
                                    92.0,
                                    12.0,
                                );
                                let ghost_canvas_key = ui_key!("daw_vca_ghost_bar") ^ key_mix;
                                grow.canvas_draw_list(
                                    ghost_canvas_key,
                                    Some(Vec2::new(92.0, 12.0)),
                                    cmds,
                                );
                                grow.declare_semantic(
                                    ghost_canvas_key,
                                    Role::Canvas,
                                    format!("{} 有效推子指示标", ghost.track_name),
                                );
                                grow.badge(
                                    ui_key!("daw_vca_ghost_db") ^ key_mix,
                                    BadgeDesc::label(if ghost.evaluated.audible {
                                        format!("{:+.1} dB", ghost.evaluated.effective_gain_db)
                                    } else {
                                        "已静音".to_string()
                                    }),
                                );
                            });
                        }
                    },
                );
            }
        });
    });
}

pub struct FolderVcaHarnessApp {
    pub project: Project,
    pub controller: FolderVcaViewController,
    pub viewport: Vec2,
}

impl FolderVcaHarnessApp {
    pub fn new(project: Project, viewport: Vec2) -> Self {
        Self {
            project,
            controller: FolderVcaViewController::new(),
            viewport,
        }
    }
}

impl Application for FolderVcaHarnessApp {
    type State = ();

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {}

    fn reduce(
        &mut self,
        _state: &mut Self::State,
        event: AppEvent,
        ctx: &mut AppContext,
    ) -> EventOutcome {
        if let Some(action) = event.action::<FolderVcaViewAction>(ctx) {
            let _ = self.controller.apply_action(&mut self.project, action);
            return EventOutcome::new(DirtyFlags::ALL);
        }
        EventOutcome::new(DirtyFlags::NONE)
    }

    fn view(&mut self, _state: &Self::State, builder: &mut ViewBuilder<'_>) {
        let state = load_project_folder_vca(&self.project).unwrap_or_default();
        let props = FolderVcaPanelProps {
            project: &self.project,
            folder_vca_state: &state,
            view_state: &self.controller.view_state,
            can_undo: self.controller.history.can_undo(),
            can_redo: self.controller.history.can_redo(),
            viewport: self.viewport,
        };
        build_folder_vca_workspace_panel(&props, builder);
    }
}
