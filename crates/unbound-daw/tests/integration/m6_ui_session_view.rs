use std::collections::BTreeMap;

use unbound_app::AppRuntime;
use unbound_app::testing::OffscreenTestHarness;
use unbound_daw::views::session_view::{
    COPY_EMPTY_MATRIX_HINT, KEY_SESSION_ARRANGEMENT_HANDOFF, KEY_SESSION_MASTER_COLUMN,
    KEY_SESSION_MATRIX_CANVAS, KEY_SESSION_MODE_SWITCHER, KEY_SESSION_VIEW_ROOT, SessionGridLayout,
    SessionHitTarget, SessionViewAction, SessionViewController, SessionViewHarnessApp,
    SlotVisualState, UI_COPY_CATALOG, WorkspaceViewMode, apply_session_view_action,
    build_progress_ring_draw_commands, build_session_matrix_draw_commands,
    collect_slot_render_snapshots, compute_beat_pulse, hit_test_session_matrix,
};
use unbound_daw_core::id::{ClipId, TrackId};
use unbound_daw_core::model::{
    BusTarget, GainDb, MidiClip, MidiNote, MidiPitch, MidiVelocity, Pan, Project, Track,
};
use unbound_daw_core::patch::{NodeKindId, NonEmptyString, PatchGraph, PatchNode};
use unbound_daw_core::session_launcher::{
    LaunchQuantize, SceneId, SlotClipRef, SlotClipSource, SlotKey, load_session_document,
};
use unbound_daw_core::timebase::{BeatUnit, BpmMilli, Tick, TickDuration, TimeSignature, Timebase};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::ThemeKind;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

fn build_fixture_project() -> (Project, TrackId, TrackId, ClipId, ClipId) {
    let timebase = Timebase::new(
        BpmMilli::new(120_000).expect("bpm"),
        TimeSignature::new(4, BeatUnit::Quarter).expect("ts"),
    );
    let mut project = Project::new(
        NonEmptyString::new("场景触发视图工程").expect("project name"),
        timebase,
    );

    let mut add_track =
        |name: &str, clip_name: &str, color_index: u8, pitch: u8| -> (TrackId, ClipId) {
            let tid = project.id_allocator.allocate_track().expect("tid");
            let cid = project.id_allocator.allocate_clip().expect("cid");
            let nid = project.id_allocator.allocate_note().expect("nid");
            let node_id = project.id_allocator.allocate_patch_node().expect("node_id");
            let mut notes = BTreeMap::new();
            notes.insert(
                nid,
                MidiNote {
                    id: nid,
                    start_offset: Tick::ZERO,
                    duration: TickDuration::new(480).expect("note dur"),
                    pitch: MidiPitch::new(pitch).expect("pitch"),
                    velocity: MidiVelocity::new(100).expect("vel"),
                    extra_fields: BTreeMap::new(),
                },
            );
            let mut clips = BTreeMap::new();
            clips.insert(
                cid,
                MidiClip {
                    id: cid,
                    name: NonEmptyString::new(clip_name).expect("clip name"),
                    start: Tick::ZERO,
                    duration: TickDuration::new(1_920).expect("clip dur"),
                    notes,
                    extra_fields: BTreeMap::new(),
                },
            );
            project.tracks.insert(
                tid,
                Track {
                    id: tid,
                    name: NonEmptyString::new(name).expect("track name"),
                    mute: false,
                    solo: false,
                    gain_db: GainDb::new(0.0).expect("gain"),
                    pan: Pan::new(0.0).expect("pan"),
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
            (tid, cid)
        };

    let (t1, c1) = add_track("鼓组律动", "底鼓循环", 1, 36);
    let (t2, c2) = add_track("合成贝斯", "贝斯主线", 4, 48);
    (project, t1, t2, c1, c2)
}

fn make_midi_slot_ref(clip_id: ClipId, name: &str, length: u64) -> SlotClipRef {
    let dur = TickDuration::new(length).expect("dur");
    SlotClipRef {
        source: SlotClipSource::Midi { clip_id },
        name: NonEmptyString::new(name).expect("name"),
        start_offset_ticks: 0,
        length_ticks: dur,
        loop_enabled: true,
        loop_start_ticks: 0,
        loop_length_ticks: dur,
        extra_fields: BTreeMap::new(),
    }
}

#[test]
fn matrix_layout_hit_testing_covers_headers_stops_slots_and_master_column() {
    let layout = SessionGridLayout::from_viewport(1080.0, 620.0);
    let t1 = TrackId::new(1);
    let t2 = TrackId::new(2);
    let s1 = SceneId::new(1);
    let s2 = SceneId::new(2);
    let tracks = [t1, t2];
    let scenes = [s1, s2];

    let h1 = layout.track_header_rect(0);
    assert_eq!(
        hit_test_session_matrix(
            layout,
            &tracks,
            &scenes,
            h1.origin.x + 12.0,
            h1.origin.y + 12.0
        ),
        SessionHitTarget::TrackHeader(t1)
    );

    let stop2 = layout.track_stop_rect(1);
    assert_eq!(
        hit_test_session_matrix(
            layout,
            &tracks,
            &scenes,
            stop2.origin.x + 10.0,
            stop2.origin.y + 10.0
        ),
        SessionHitTarget::TrackStopButton(t2)
    );

    let slot_rect = layout.slot_rect(1, 1);
    assert_eq!(
        hit_test_session_matrix(
            layout,
            &tracks,
            &scenes,
            slot_rect.origin.x + 20.0,
            slot_rect.origin.y + 20.0
        ),
        SessionHitTarget::ClipSlot(SlotKey::new(t2, s2))
    );

    let master_s1 = layout.master_scene_rect(tracks.len(), 0);
    assert_eq!(
        hit_test_session_matrix(
            layout,
            &tracks,
            &scenes,
            master_s1.origin.x + 16.0,
            master_s1.origin.y + 16.0
        ),
        SessionHitTarget::MasterSceneTrigger(s1)
    );

    let master_stop = layout.master_stop_all_rect(tracks.len());
    assert_eq!(
        hit_test_session_matrix(
            layout,
            &tracks,
            &scenes,
            master_stop.origin.x + 16.0,
            master_stop.origin.y + 10.0
        ),
        SessionHitTarget::MasterStopAllButton
    );

    assert_eq!(
        hit_test_session_matrix(layout, &tracks, &scenes, -5.0, -5.0),
        SessionHitTarget::EmptyBackground
    );
}

#[test]
fn slot_state_machine_progress_ring_and_queued_pulse_render_snapshots() {
    let (mut project, t1, t2, c1, c2) = build_fixture_project();
    let app = SessionViewHarnessApp::new(project.clone(), Vec2::new(1080.0, 620.0));
    let mut runtime = AppRuntime::new(app, Vec2::new(1080.0, 620.0));
    let mut controller = SessionViewController::new();

    apply_session_view_action(
        &mut controller,
        &mut project,
        &mut runtime,
        SessionViewAction::AddScene {
            name: Some("主歌律动".to_string()),
            color_index: 2,
            bpm_override: Some(124.0),
            time_signature_override: None,
        },
    )
    .expect("add scene 1");
    apply_session_view_action(
        &mut controller,
        &mut project,
        &mut runtime,
        SessionViewAction::AddScene {
            name: Some("副歌高潮".to_string()),
            color_index: 5,
            bpm_override: None,
            time_signature_override: None,
        },
    )
    .expect("add scene 2");

    let doc_after_scenes = load_session_document(&project).expect("doc");
    let s1 = doc_after_scenes.scenes[0].id;
    let s2 = doc_after_scenes.scenes[1].id;

    let bar_ticks = project.timebase.time_signature().ticks_per_bar();
    let beat_ticks = project.timebase.time_signature().ticks_per_beat();
    apply_session_view_action(
        &mut controller,
        &mut project,
        &mut runtime,
        SessionViewAction::AssignSlotClip {
            track_id: t1,
            scene_id: s1,
            clip: make_midi_slot_ref(c1, "底鼓循环", bar_ticks),
        },
    )
    .expect("assign t1 s1");
    apply_session_view_action(
        &mut controller,
        &mut project,
        &mut runtime,
        SessionViewAction::AssignSlotClip {
            track_id: t2,
            scene_id: s1,
            clip: make_midi_slot_ref(c2, "贝斯主线", bar_ticks),
        },
    )
    .expect("assign t2 s1");

    apply_session_view_action(
        &mut controller,
        &mut project,
        &mut runtime,
        SessionViewAction::AdvancePlayhead(Tick::new(beat_ticks / 2)),
    )
    .expect("advance mid-beat");

    apply_session_view_action(
        &mut controller,
        &mut project,
        &mut runtime,
        SessionViewAction::LaunchSlot {
            track_id: t1,
            scene_id: s1,
            record_mode: false,
        },
    )
    .expect("queue launch t1 s1");

    let doc_queued = load_session_document(&project).expect("doc queued");
    let snaps_queued = collect_slot_render_snapshots(
        &project,
        &doc_queued,
        controller.view_state.selected_slot,
        None,
        controller.view_state.current_tick,
    );
    let snap_t1_s1 = snaps_queued
        .iter()
        .find(|s| s.key == SlotKey::new(t1, s1))
        .expect("snap t1 s1");
    let snap_t1_s2 = snaps_queued
        .iter()
        .find(|s| s.key == SlotKey::new(t1, s2))
        .expect("snap t1 s2");
    assert_eq!(snap_t1_s1.visual_state, SlotVisualState::QueuedLaunch);
    assert_eq!(snap_t1_s2.visual_state, SlotVisualState::Empty);
    assert!(compute_beat_pulse(Tick::new(0), 480) > 0.9);

    apply_session_view_action(
        &mut controller,
        &mut project,
        &mut runtime,
        SessionViewAction::AdvancePlayhead(Tick::new(bar_ticks + beat_ticks)),
    )
    .expect("advance to bar 2 + 1 beat");

    let doc_playing = load_session_document(&project).expect("doc playing");
    let snaps_playing = collect_slot_render_snapshots(
        &project,
        &doc_playing,
        controller.view_state.selected_slot,
        None,
        controller.view_state.current_tick,
    );
    let playing_snap = snaps_playing
        .iter()
        .find(|s| s.key == SlotKey::new(t1, s1))
        .expect("playing snap");
    assert_eq!(playing_snap.visual_state, SlotVisualState::Playing);
    assert!((playing_snap.progress_phase - 0.25).abs() < 0.01);

    let ring_cmds = build_progress_ring_draw_commands(
        Vec2::new(40.0, 40.0),
        10.0,
        playing_snap.progress_phase,
        Draw2dColor::Rgba([120, 184, 255, 255]),
        false,
    );
    assert!(
        ring_cmds
            .iter()
            .any(|cmd| matches!(cmd, Draw2dCommand::Polyline { points, .. } if points.len() >= 2))
    );

    apply_session_view_action(
        &mut controller,
        &mut project,
        &mut runtime,
        SessionViewAction::StopTrack { track_id: t1 },
    )
    .expect("queue stop t1");
    let doc_qstop = load_session_document(&project).expect("doc qstop");
    let snaps_qstop = collect_slot_render_snapshots(
        &project,
        &doc_qstop,
        controller.view_state.selected_slot,
        None,
        controller.view_state.current_tick,
    );
    let qstop_snap = snaps_qstop
        .iter()
        .find(|s| s.key == SlotKey::new(t1, s1))
        .expect("qstop snap");
    assert_eq!(qstop_snap.visual_state, SlotVisualState::QueuedStop);

    apply_session_view_action(
        &mut controller,
        &mut project,
        &mut runtime,
        SessionViewAction::ToggleTrackRecordArm(t2),
    )
    .expect("arm t2");
    apply_session_view_action(
        &mut controller,
        &mut project,
        &mut runtime,
        SessionViewAction::SetSlotQuantize {
            track_id: t2,
            scene_id: s1,
            quantize: LaunchQuantize::None,
        },
    )
    .expect("slot quantize none");
    apply_session_view_action(
        &mut controller,
        &mut project,
        &mut runtime,
        SessionViewAction::ClickSlot {
            track_id: t2,
            scene_id: s1,
        },
    )
    .expect("click armed slot");
    let doc_rec = load_session_document(&project).expect("doc rec");
    let snaps_rec = collect_slot_render_snapshots(
        &project,
        &doc_rec,
        controller.view_state.selected_slot,
        None,
        controller.view_state.current_tick,
    );
    let rec_snap = snaps_rec
        .iter()
        .find(|s| s.key == SlotKey::new(t2, s1))
        .expect("rec snap");
    assert_eq!(rec_snap.visual_state, SlotVisualState::Recording);

    let matrix_cmds = build_session_matrix_draw_commands(
        &project,
        &doc_rec,
        &controller.view_state,
        SessionGridLayout::default(),
        true,
    );
    assert!(!matrix_cmds.is_empty());
}

#[test]
fn scene_trigger_quantize_recording_materialization_and_view_toggle_preserve_state() {
    let (mut project, t1, t2, c1, c2) = build_fixture_project();
    let app = SessionViewHarnessApp::new(project.clone(), Vec2::new(1080.0, 620.0));
    let mut runtime = AppRuntime::new(app, Vec2::new(1080.0, 620.0));
    let mut controller = SessionViewController::new();

    apply_session_view_action(
        &mut controller,
        &mut project,
        &mut runtime,
        SessionViewAction::SetGlobalQuantize(LaunchQuantize::None),
    )
    .expect("set quantize none");
    assert_eq!(
        load_session_document(&project)
            .expect("doc")
            .global_quantize,
        LaunchQuantize::None
    );

    apply_session_view_action(
        &mut controller,
        &mut project,
        &mut runtime,
        SessionViewAction::AddScene {
            name: Some("开场".to_string()),
            color_index: 0,
            bpm_override: None,
            time_signature_override: None,
        },
    )
    .expect("add scene");
    let s1 = load_session_document(&project).expect("doc").scenes[0].id;

    apply_session_view_action(
        &mut controller,
        &mut project,
        &mut runtime,
        SessionViewAction::AssignSlotClip {
            track_id: t1,
            scene_id: s1,
            clip: make_midi_slot_ref(c1, "底鼓循环", 1_920),
        },
    )
    .expect("assign c1");
    apply_session_view_action(
        &mut controller,
        &mut project,
        &mut runtime,
        SessionViewAction::AssignSlotClip {
            track_id: t2,
            scene_id: s1,
            clip: make_midi_slot_ref(c2, "贝斯主线", 1_920),
        },
    )
    .expect("assign c2");

    let initial_t1_clips = project.tracks[&t1].clips.len();
    let initial_t2_clips = project.tracks[&t2].clips.len();

    apply_session_view_action(
        &mut controller,
        &mut project,
        &mut runtime,
        SessionViewAction::ToggleRecordToArrangement,
    )
    .expect("start recording");
    assert!(controller.recorder.is_recording());

    apply_session_view_action(
        &mut controller,
        &mut project,
        &mut runtime,
        SessionViewAction::TriggerScene { scene_id: s1 },
    )
    .expect("trigger scene");

    apply_session_view_action(
        &mut controller,
        &mut project,
        &mut runtime,
        SessionViewAction::AdvancePlayhead(Tick::new(1_920)),
    )
    .expect("advance 1 bar");

    apply_session_view_action(
        &mut controller,
        &mut project,
        &mut runtime,
        SessionViewAction::ToggleRecordToArrangement,
    )
    .expect("stop and materialize");
    assert!(!controller.recorder.is_recording());
    assert!(project.tracks[&t1].clips.len() > initial_t1_clips);
    assert!(project.tracks[&t2].clips.len() > initial_t2_clips);
    assert!(controller.view_state.last_committed_midi_clips >= 2);

    apply_session_view_action(
        &mut controller,
        &mut project,
        &mut runtime,
        SessionViewAction::Undo,
    )
    .expect("undo commit");
    assert_eq!(project.tracks[&t1].clips.len(), initial_t1_clips);
    assert_eq!(project.tracks[&t2].clips.len(), initial_t2_clips);

    apply_session_view_action(
        &mut controller,
        &mut project,
        &mut runtime,
        SessionViewAction::Redo,
    )
    .expect("redo commit");
    assert!(project.tracks[&t1].clips.len() > initial_t1_clips);

    let saved_slot = controller.view_state.selected_slot;
    let saved_tick = controller.view_state.current_tick;
    let saved_playing = controller.view_state.is_playing;

    assert!(
        controller
            .handle_tab_shortcut(&mut project)
            .expect("tab to arrangement")
    );
    assert_eq!(
        controller.view_state.view_mode,
        WorkspaceViewMode::Arrangement
    );
    assert_eq!(controller.view_state.selected_slot, saved_slot);
    assert_eq!(controller.view_state.current_tick, saved_tick);
    assert_eq!(controller.view_state.is_playing, saved_playing);

    assert!(
        controller
            .handle_tab_shortcut(&mut project)
            .expect("tab back to session")
    );
    assert_eq!(controller.view_state.view_mode, WorkspaceViewMode::Session);
}

#[test]
fn schema_v1_project_without_session_data_renders_clean_empty_matrix_offscreen() {
    let (project, _, _, _, _) = build_fixture_project();
    let doc = load_session_document(&project).expect("default empty doc");
    assert!(doc.is_default_empty());

    let empty_cmds = build_session_matrix_draw_commands(
        &project,
        &doc,
        &SessionViewController::new().view_state,
        SessionGridLayout::default(),
        true,
    );
    assert!(empty_cmds.iter().any(|cmd| matches!(
        cmd,
        Draw2dCommand::Text { text, .. } if text == COPY_EMPTY_MATRIX_HINT
    )));

    let app = SessionViewHarnessApp::new(project.clone(), Vec2::new(1080.0, 620.0));
    let Ok(mut harness) = OffscreenTestHarness::try_new(app, 1080, 620) else {
        return;
    };
    harness.runtime_mut().set_theme(ThemeKind::Dark);
    let img = harness.render_frame(0.0).expect("render session frame");
    assert!(!img.region_is_uniform(Rect::new(0.0, 0.0, 1080.0, 620.0)));
    assert!(
        harness
            .runtime_mut()
            .widget_rect(KEY_SESSION_VIEW_ROOT)
            .is_some()
    );
    assert!(
        harness
            .runtime_mut()
            .widget_rect(KEY_SESSION_MODE_SWITCHER)
            .is_some()
    );
    assert!(
        harness
            .runtime_mut()
            .widget_rect(KEY_SESSION_MATRIX_CANVAS)
            .is_some()
    );
    assert!(
        harness
            .runtime_mut()
            .widget_rect(KEY_SESSION_MASTER_COLUMN)
            .is_some()
    );

    let mut arr_app = SessionViewHarnessApp::new(project, Vec2::new(1080.0, 620.0));
    arr_app.controller.view_state.theme = ThemeKind::Light;
    let _ = arr_app
        .controller
        .apply_action(&mut arr_app.project, SessionViewAction::ToggleViewMode);
    let Ok(mut arr_harness) = OffscreenTestHarness::try_new(arr_app, 1080, 620) else {
        return;
    };
    arr_harness.runtime_mut().set_theme(ThemeKind::Light);
    let _ = arr_harness
        .render_frame(0.0)
        .expect("render arrangement handoff frame");
    assert!(
        arr_harness
            .runtime_mut()
            .widget_rect(KEY_SESSION_ARRANGEMENT_HANDOFF)
            .is_some()
    );
}

#[test]
fn ui_copy_catalog_is_natural_chinese_without_internal_jargon() {
    let forbidden = [
        "ADR",
        "PR",
        "Issue",
        "M6",
        "BPM",
        "Session",
        "Arrangement",
        "Tab",
        "TODO",
        "FIXME",
    ];
    for entry in UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        assert!(
            entry
                .chars()
                .any(|ch| ('\u{4E00}'..='\u{9FFF}').contains(&ch))
        );
        for bad in forbidden {
            assert!(!entry.contains(bad), "文案包含禁用词 {bad}: {entry}");
        }
    }
}
