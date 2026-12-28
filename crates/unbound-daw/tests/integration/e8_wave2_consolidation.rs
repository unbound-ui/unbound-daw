use serde_json::json;
use unbound_app::prelude::AppRuntime;
use unbound_daw::app::{DawApp, DawAppState};
use unbound_daw::bridge::{ShellEngineBridge, UiEngineBridge};
use unbound_daw::config::LaunchConfig;
use unbound_daw::views::freeze_panel::FreezePanelAction;
use unbound_daw::views::viewmodel::WorkspaceAction;
use unbound_daw_core::freeze::TrackFreezeState;
use unbound_daw_core::id::TrackId;
use unbound_ui::math::Vec2;

fn create_test_app(tag: &str) -> (DawApp, DawAppState, std::path::PathBuf) {
    let tmp_dir = std::env::temp_dir().join(format!("unbound_daw_{tag}_{}", std::process::id()));
    let _ = std::fs::create_dir_all(&tmp_dir);
    let cfg = LaunchConfig {
        export_dir: tmp_dir.clone(),
        ..LaunchConfig::default()
    };
    let app = DawApp::new(cfg).expect("daw app init");
    let state = DawAppState {
        snapshot: app.bridge_snapshot(),
        theme: app.initial_theme(),
        export_dir: tmp_dir.clone(),
        notice_message: None,
    };
    (app, state, tmp_dir)
}

#[test]
fn ui_action_bridge_freeze_write_guard_and_unfreeze_end_to_end() {
    let (mut app, mut state, tmp_dir) = create_test_app("e8_w2_freeze_e2e");
    let first_track = *app
        .active_project()
        .tracks
        .keys()
        .next()
        .expect("project has at least one track");

    app.apply_workspace_action(
        &mut state,
        WorkspaceAction::SelectTrack {
            track_id: first_track,
        },
    );
    app.apply_freeze_panel_action(
        &mut state,
        FreezePanelAction::FreezeTrack {
            track_id: first_track,
        },
    );

    let project_after_freeze = app.active_project();
    let frozen_meta = match &project_after_freeze
        .tracks
        .get(&first_track)
        .expect("track exists")
        .freeze_state
    {
        TrackFreezeState::Frozen(meta) => meta.clone(),
        TrackFreezeState::Unfrozen => panic!("expected track to be frozen"),
    };
    assert_eq!(frozen_meta.sha256_hex.len(), 64);
    assert!(
        frozen_meta
            .sha256_hex
            .chars()
            .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
    );
    assert!(frozen_meta.frame_count > 0);
    assert_eq!(app.inspect_summary(&state).frozen_track_count, 1);

    app.apply_workspace_action(
        &mut state,
        WorkspaceAction::AddMidiClip {
            track_id: first_track,
            name: "被拦截片段".to_string(),
            start_tick: 15_360,
            duration_ticks: 960,
        },
    );
    assert!(app.inspect_summary(&state).write_guard_active);
    assert!(
        state
            .notice_message
            .as_deref()
            .is_some_and(|msg| msg.contains("冻结"))
    );

    assert!(app.workspace().freeze_ui.write_guard_track_id == Some(first_track));

    app.apply_freeze_panel_action(
        &mut state,
        FreezePanelAction::UnfreezeTrack {
            track_id: first_track,
        },
    );
    assert_eq!(app.inspect_summary(&state).frozen_track_count, 0);
    assert!(!app.inspect_summary(&state).write_guard_active);

    let clip_count_before = app
        .active_project()
        .tracks
        .get(&first_track)
        .expect("track")
        .clips
        .len();
    app.apply_workspace_action(
        &mut state,
        WorkspaceAction::AddMidiClip {
            track_id: first_track,
            name: "解冻后新增片段".to_string(),
            start_tick: 15_360,
            duration_ticks: 960,
        },
    );
    let clip_count_after = app
        .active_project()
        .tracks
        .get(&first_track)
        .expect("track")
        .clips
        .len();
    assert_eq!(clip_count_after, clip_count_before + 1);

    let _ = std::fs::remove_dir_all(&tmp_dir);
}

#[test]
fn ui_bounce_dialog_dual_modes_and_stem_telemetry_sorting() {
    let (mut app, mut state, tmp_dir) = create_test_app("e8_w2_bounce_stem");
    let first_track = *app
        .active_project()
        .tracks
        .keys()
        .next()
        .expect("track exists");
    let initial_track_count = app.active_project().tracks.len();

    app.apply_freeze_panel_action(
        &mut state,
        FreezePanelAction::OpenBounceDialog {
            track_id: first_track,
        },
    );
    assert!(app.inspect_summary(&state).bounce_dialog_open);

    app.apply_freeze_panel_action(
        &mut state,
        FreezePanelAction::SetBounceReplaceInPlace(false),
    );
    app.apply_freeze_panel_action(&mut state, FreezePanelAction::AdjustBounceTailSeconds(1.0));
    app.apply_freeze_panel_action(&mut state, FreezePanelAction::ConfirmBounceInPlace);

    assert!(!app.inspect_summary(&state).bounce_dialog_open);
    let proj_after_new = app.active_project();
    assert_eq!(proj_after_new.tracks.len(), initial_track_count + 1);
    assert!(proj_after_new.tracks.get(&first_track).expect("src").mute);

    let target_for_replace: TrackId = *proj_after_new
        .tracks
        .keys()
        .nth(1)
        .expect("second track exists");
    app.apply_freeze_panel_action(
        &mut state,
        FreezePanelAction::OpenBounceDialog {
            track_id: target_for_replace,
        },
    );
    app.apply_freeze_panel_action(&mut state, FreezePanelAction::SetBounceReplaceInPlace(true));
    app.apply_freeze_panel_action(&mut state, FreezePanelAction::ConfirmBounceInPlace);
    let proj_after_replace = app.active_project();
    let replaced = proj_after_replace
        .tracks
        .get(&target_for_replace)
        .expect("replaced track");
    assert!(!replaced.audio_clips.is_empty());

    app.apply_workspace_action(&mut state, WorkspaceAction::SelectStemTelemetryTab);
    app.apply_freeze_panel_action(&mut state, FreezePanelAction::RefreshStemTelemetry);
    let summary = app.inspect_summary(&state);
    assert!(summary.stem_telemetry_drawer_active);
    assert_eq!(summary.active_drawer_tab, "stem_telemetry");
    assert_eq!(
        summary.stem_telemetry_count,
        proj_after_replace.tracks.len()
    );

    let reports = &app.workspace().freeze_ui.stem_reports;
    for pair in reports.windows(2) {
        assert!(pair[0].freeze_recommended >= pair[1].freeze_recommended);
        if pair[0].freeze_recommended == pair[1].freeze_recommended {
            assert!(
                pair[0].estimated_cpu_saving_ratio >= pair[1].estimated_cpu_saving_ratio - 1e-6
            );
        }
    }

    let _ = std::fs::remove_dir_all(&tmp_dir);
}

#[test]
fn udaw_bundle_roundtrip_preserves_frozen_asset_sha256_integrity() {
    let mut bridge = ShellEngineBridge::new().expect("bridge init");
    let first_track = *bridge
        .active_project()
        .tracks
        .keys()
        .next()
        .expect("track exists");
    let freeze_snap = bridge.freeze_track(first_track).expect("freeze track");
    assert!(freeze_snap.is_frozen);

    let expected_sha = match &bridge
        .active_project()
        .tracks
        .get(&first_track)
        .expect("track")
        .freeze_state
    {
        TrackFreezeState::Frozen(meta) => meta.sha256_hex.clone(),
        TrackFreezeState::Unfrozen => panic!("expected frozen"),
    };

    let tmp_dir = std::env::temp_dir().join(format!("unbound_daw_e8_udaw_{}", std::process::id()));
    let _ = std::fs::create_dir_all(&tmp_dir);
    let bundle_path = tmp_dir.join("e8-frozen-project.udaw");
    let (saved_path, manifest) = bridge
        .save_project_bundle(&bundle_path)
        .expect("save udaw bundle");
    assert!(saved_path.exists());
    assert!(!manifest.assets.is_empty());

    let mut reloaded_bridge = ShellEngineBridge::new().expect("reloaded bridge init");
    let loaded = reloaded_bridge
        .load_project_bundle(&saved_path)
        .expect("load udaw bundle");
    let reloaded_track = loaded
        .outcome
        .project
        .tracks
        .get(&first_track)
        .expect("reloaded track");
    match &reloaded_track.freeze_state {
        TrackFreezeState::Frozen(meta) => {
            assert_eq!(meta.sha256_hex, expected_sha);
        }
        TrackFreezeState::Unfrozen => panic!("expected frozen state preserved in udaw bundle"),
    }

    let _ = std::fs::remove_dir_all(&tmp_dir);
}

#[test]
fn control_plane_e8_commands_cover_freeze_guard_bounce_and_telemetry() {
    let (mut app, mut state, tmp_dir) = create_test_app("e8_w2_ctrl");

    app.execute_control(&mut state, "daw.track.freeze", &json!({ "track_index": 0 }))
        .expect("ctrl freeze");
    assert_eq!(app.inspect_summary(&state).frozen_track_count, 1);

    app.execute_control(
        &mut state,
        "daw.track.trigger_write_guard",
        &json!({ "track_index": 0 }),
    )
    .expect("ctrl write guard");
    assert!(app.inspect_summary(&state).write_guard_active);

    app.execute_control(
        &mut state,
        "daw.track.unfreeze",
        &json!({ "track_index": 0 }),
    )
    .expect("ctrl unfreeze");
    assert_eq!(app.inspect_summary(&state).frozen_track_count, 0);
    assert!(!app.inspect_summary(&state).write_guard_active);

    app.execute_control(
        &mut state,
        "daw.track.bounce_in_place",
        &json!({ "track_index": 0, "open_dialog": true, "execute": false, "tail_seconds": 2.5 }),
    )
    .expect("ctrl open bounce dialog");
    assert!(app.inspect_summary(&state).bounce_dialog_open);

    app.execute_control(
        &mut state,
        "daw.track.bounce_in_place",
        &json!({ "track_index": 0, "replace_in_place": false, "tail_seconds": 1.5, "execute": true }),
    )
    .expect("ctrl execute bounce");
    assert!(!app.inspect_summary(&state).bounce_dialog_open);

    app.execute_control(
        &mut state,
        "daw.stem.telemetry_refresh",
        &json!({ "open_drawer": true }),
    )
    .expect("ctrl stem telemetry");
    let summary = app.inspect_summary(&state);
    assert!(summary.stem_telemetry_drawer_active);
    assert!(summary.stem_telemetry_count >= 1);

    let mut runtime = AppRuntime::new(app, Vec2::new(1280.0, 800.0));
    runtime.invalidate();

    let _ = std::fs::remove_dir_all(&tmp_dir);
}
