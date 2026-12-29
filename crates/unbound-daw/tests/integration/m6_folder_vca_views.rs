use std::collections::BTreeMap;

use unbound_app::AppRuntime;
use unbound_app::testing::OffscreenTestHarness;
use unbound_daw::views::folder_vca::{
    FolderTreeRowKind, FolderVcaHarnessApp, FolderVcaViewAction, FolderVcaViewController,
    KEY_FOLDER_TREE_CARD, KEY_FOLDER_VCA_ROOT, KEY_VCA_STRIP_CARD, apply_folder_vca_action,
    build_folder_summary_draw_commands, build_ghost_fader_draw_commands,
    build_visible_folder_tree_rows, compute_vca_ghost_faders,
};
use unbound_daw_core::folder_vca::{
    FolderMember, FolderVcaCommand, TrackFolderId, VcaGroupId, apply_folder_vca_command,
    compute_folder_summary_overview, load_project_folder_vca,
};
use unbound_daw_core::id::TrackId;
use unbound_daw_core::model::{BusTarget, GainDb, MidiClip, Pan, Project, Track};
use unbound_daw_core::patch::{NodeKindId, NonEmptyString, PatchGraph, PatchNode};
use unbound_daw_core::timebase::{BeatUnit, BpmMilli, Tick, TickDuration, TimeSignature, Timebase};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::ThemeKind;

fn build_fixture_project() -> (Project, TrackId, TrackId, TrackFolderId, VcaGroupId) {
    let timebase = Timebase::new(
        BpmMilli::new(120_000).expect("bpm"),
        TimeSignature::new(4, BeatUnit::Quarter).expect("ts"),
    );
    let mut project = Project::new(
        NonEmptyString::new("轨道编组视图工程").expect("n"),
        timebase,
    );

    let mut add_track = |name: &str, gain_db: f64, color_index: u8, clip_start: u64| -> TrackId {
        let tid = project.id_allocator.allocate_track().expect("tid");
        let cid = project.id_allocator.allocate_clip().expect("cid");
        let node_id = project.id_allocator.allocate_patch_node().expect("node_id");
        let mut clips = BTreeMap::new();
        clips.insert(
            cid,
            MidiClip {
                id: cid,
                name: NonEmptyString::new("乐段").expect("cn"),
                start: Tick::new(clip_start),
                duration: TickDuration::new(960).expect("dur"),
                notes: BTreeMap::new(),
                extra_fields: BTreeMap::new(),
            },
        );
        project.tracks.insert(
            tid,
            Track {
                id: tid,
                name: NonEmptyString::new(name).expect("tn"),
                mute: false,
                solo: false,
                gain_db: GainDb::new(gain_db).expect("g"),
                pan: Pan::new(0.0).expect("p"),
                color_index,
                output_target: BusTarget::Master,
                sends: BTreeMap::new(),
                record_arm: Default::default(),
                patch: PatchGraph::new(PatchNode {
                    id: node_id,
                    kind: NodeKindId::new("audio.pass").expect("kind"),
                    bypass: false,
                    params: BTreeMap::new(),
                    extra_fields: BTreeMap::new(),
                }),
                clips,
                audio_clips: BTreeMap::new(),
                freeze_state: Default::default(),
                extra_fields: BTreeMap::new(),
            },
        );
        tid
    };

    let t1 = add_track("底鼓", -2.0, 1, 0);
    let t2 = add_track("军鼓", -4.0, 3, 480);

    let folder_id = apply_folder_vca_command(
        &mut project,
        &FolderVcaCommand::CreateFolder {
            name: NonEmptyString::new("打击乐文件夹").expect("fn"),
            color_index: 1,
            parent_folder_id: None,
            members: vec![FolderMember::Track(t1), FolderMember::Track(t2)],
        },
    )
    .expect("create folder")
    .created_folder_id
    .expect("fid");

    let vca_id = apply_folder_vca_command(
        &mut project,
        &FolderVcaCommand::CreateVcaGroup {
            name: NonEmptyString::new("打击乐主控").expect("vn"),
            color_index: 2,
            master_gain_db: GainDb::new(-3.0).expect("g"),
            member_track_ids: vec![t1, t2],
        },
    )
    .expect("create vca")
    .created_vca_id
    .expect("vid");

    (project, t1, t2, folder_id, vca_id)
}

#[test]
fn folder_collapse_and_vca_actions_update_ghost_faders_and_invalidate_runtime() {
    let (mut project, t1, t2, folder_id, vca_id) = build_fixture_project();
    let app = FolderVcaHarnessApp::new(project.clone(), Vec2::new(1080.0, 640.0));
    let mut runtime = AppRuntime::new(app, Vec2::new(1080.0, 640.0));
    let mut controller = FolderVcaViewController::new();

    let state_expanded = load_project_folder_vca(&project).expect("expanded state");
    let rows_expanded = build_visible_folder_tree_rows(&project, &state_expanded);
    assert_eq!(rows_expanded.len(), 3);
    assert_eq!(rows_expanded[0].kind, FolderTreeRowKind::Folder(folder_id));
    assert!(!rows_expanded[0].collapsed);
    assert!(rows_expanded[0].summary_overview.is_none());
    assert_eq!(rows_expanded[1].depth, 1);
    assert_eq!(rows_expanded[2].depth, 1);

    let collapsed_changed = apply_folder_vca_action(
        &mut controller,
        &mut project,
        &mut runtime,
        FolderVcaViewAction::ToggleFolderCollapse { folder_id },
    )
    .expect("toggle collapse");
    assert!(collapsed_changed);
    assert!(
        controller
            .view_state
            .status_message
            .contains("已折叠文件夹")
    );

    let state_collapsed = load_project_folder_vca(&project).expect("collapsed state");
    let rows_collapsed = build_visible_folder_tree_rows(&project, &state_collapsed);
    assert_eq!(rows_collapsed.len(), 1);
    assert!(rows_collapsed[0].collapsed);
    let overview = rows_collapsed[0]
        .summary_overview
        .as_ref()
        .expect("collapsed summary overview");
    assert_eq!(overview.segments.len(), 1);
    assert_eq!(overview.segments[0].color_indices, vec![1, 3]);

    let summary_cmds = build_folder_summary_draw_commands(overview, 3840, 240.0, 22.0, true);
    assert!(summary_cmds.len() >= 4);

    apply_folder_vca_action(
        &mut controller,
        &mut project,
        &mut runtime,
        FolderVcaViewAction::SetVcaMasterGain {
            vca_id,
            gain_db: -6.0,
        },
    )
    .expect("set vca gain");

    let state_after_gain = load_project_folder_vca(&project).expect("state after gain");
    let ghosts = compute_vca_ghost_faders(&project, &state_after_gain, vca_id, Tick::ZERO);
    assert_eq!(ghosts.len(), 2);
    assert_eq!(ghosts[0].track_id, t1);
    assert!((ghosts[0].evaluated.effective_gain_db - (-8.0)).abs() < 1e-6);
    assert_eq!(ghosts[1].track_id, t2);
    assert!((ghosts[1].evaluated.effective_gain_db - (-10.0)).abs() < 1e-6);

    let ghost_cmds = build_ghost_fader_draw_commands(-2.0, -8.0, true, 92.0, 12.0);
    assert_eq!(ghost_cmds.len(), 3);

    apply_folder_vca_action(
        &mut controller,
        &mut project,
        &mut runtime,
        FolderVcaViewAction::ToggleVcaMute { vca_id },
    )
    .expect("mute vca");
    let state_muted = load_project_folder_vca(&project).expect("state muted");
    let ghosts_muted = compute_vca_ghost_faders(&project, &state_muted, vca_id, Tick::ZERO);
    assert!(!ghosts_muted[0].evaluated.audible);
    assert!(ghosts_muted[0].evaluated.muted_by_vca);

    apply_folder_vca_action(
        &mut controller,
        &mut project,
        &mut runtime,
        FolderVcaViewAction::Undo,
    )
    .expect("undo mute");
    let state_unmuted = load_project_folder_vca(&project).expect("state unmuted");
    let ghosts_unmuted = compute_vca_ghost_faders(&project, &state_unmuted, vca_id, Tick::ZERO);
    assert!(ghosts_unmuted[0].evaluated.audible);

    apply_folder_vca_action(
        &mut controller,
        &mut project,
        &mut runtime,
        FolderVcaViewAction::BakeVcaAutomation {
            vca_id,
            reset_vca_after_bake: true,
        },
    )
    .expect("bake vca");
    assert!((project.tracks.get(&t1).expect("t1").gain_db.get() - (-8.0)).abs() < 1e-6);
    assert!((project.tracks.get(&t2).expect("t2").gain_db.get() - (-10.0)).abs() < 1e-6);

    let overview_check = compute_folder_summary_overview(
        &project,
        &load_project_folder_vca(&project).expect("s"),
        folder_id,
    )
    .expect("overview check");
    assert_eq!(overview_check.total_clip_count, 2);
}

#[test]
fn folder_vca_offscreen_render_and_visual_snapshot() {
    let (mut project, _t1, _t2, folder_id, _vca_id) = build_fixture_project();
    apply_folder_vca_command(
        &mut project,
        &FolderVcaCommand::SetFolderCollapsed {
            folder_id,
            collapsed: true,
        },
    )
    .expect("collapse folder for visual snapshot");

    let app = FolderVcaHarnessApp::new(project, Vec2::new(1080.0, 520.0));
    let Ok(mut harness) = OffscreenTestHarness::try_new(app, 1080, 520) else {
        return;
    };
    harness.runtime_mut().set_theme(ThemeKind::Dark);
    let img = harness.render_frame(0.0).expect("render offscreen frame");
    assert!(!img.region_is_uniform(Rect::new(0.0, 0.0, 1080.0, 520.0)));

    let root_rect = harness
        .runtime_mut()
        .widget_rect(KEY_FOLDER_VCA_ROOT)
        .expect("root rect");
    let tree_rect = harness
        .runtime_mut()
        .widget_rect(KEY_FOLDER_TREE_CARD)
        .expect("tree card rect");
    let vca_rect = harness
        .runtime_mut()
        .widget_rect(KEY_VCA_STRIP_CARD)
        .expect("vca strip card rect");
    assert!(root_rect.size.x >= 520.0 && root_rect.size.y >= 240.0);
    assert!(tree_rect.size.x > 100.0 && vca_rect.size.x > 100.0);

    if let Ok(out_path) = std::env::var("M6_FOLDER_VCA_SNAPSHOT_OUT") {
        img.save_png(out_path)
            .expect("save folder_vca snapshot png");
    }
}
