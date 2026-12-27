use serde_json::json;
use unbound_app::prelude::{AppContext, Application};
use unbound_daw::app::DawApp;
use unbound_daw::bridge::{ShellEngineBridge, UiEngineBridge};
use unbound_daw::config::LaunchConfig;
use unbound_daw::control::daw_control_commands;
use unbound_daw::views::viewmodel::WorkspaceAction;
use unbound_daw_core::audio_to_patch::AudioToPatchPreviewMode;
use unbound_daw_core::automation::{AutomationCurve, AutomationTarget};
use unbound_daw_core::autosave::RecoveryAction;

fn make_temp_dir(tag: &str) -> std::path::PathBuf {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let dir = std::env::temp_dir().join(format!(
        "unbound-daw-e4-w2-{tag}-{}-{nanos}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

fn new_test_app(tag: &str) -> (DawApp, unbound_daw::app::DawAppState, std::path::PathBuf) {
    let dir = make_temp_dir(tag);
    let mut bridge = ShellEngineBridge::new().expect("bridge init");
    bridge.set_autosave_dir(dir.join("autosave"));
    let cfg = LaunchConfig {
        export_dir: dir.join("exports"),
        ..LaunchConfig::default()
    };
    let mut app = DawApp::with_bridge(Box::new(bridge), cfg);
    let mut ctx = AppContext::new(unbound_ui::math::Vec2::new(1280.0, 800.0));
    let state = app.init(&mut ctx);
    (app, state, dir)
}

#[test]
fn smf_export_and_import_roundtrip_via_control_plane() {
    let (mut app, mut state, dir) = new_test_app("smf");
    let orig_tracks = state.snapshot.tracks.len();
    let export_summary = app
        .execute_control(
            &mut state,
            "daw.smf.export",
            &json!({ "file_name": "e4-roundtrip.mid" }),
        )
        .expect("smf export");
    assert!(export_summary.track_count >= orig_tracks);
    let mid_path = dir.join("exports").join("e4-roundtrip.mid");
    assert!(mid_path.exists());
    assert!(std::fs::metadata(&mid_path).expect("meta").len() > 32);

    let import_summary = app
        .execute_control(
            &mut state,
            "daw.smf.import",
            &json!({ "file_name": "e4-roundtrip.mid" }),
        )
        .expect("smf import");
    assert!(import_summary.track_count >= 1);
    assert_eq!(import_summary.project_name, "e4-roundtrip");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn autosave_recovery_banner_and_restore_flow() {
    let (mut app, mut state, dir) = new_test_app("autosave");
    let before = app.inspect_summary(&state);
    assert!(!before.recovery_banner_visible);

    let sim = app
        .execute_control(&mut state, "daw.autosave.simulate_recovery", &json!({}))
        .expect("simulate recovery");
    assert!(sim.recovery_banner_visible);

    let restored = app
        .execute_control(&mut state, "daw.autosave.restore", &json!({}))
        .expect("restore recovery");
    assert!(!restored.recovery_banner_visible);

    let sim2 = app
        .execute_control(&mut state, "daw.autosave.simulate_recovery", &json!({}))
        .expect("simulate recovery 2");
    assert!(sim2.recovery_banner_visible);
    let _ = app.apply_workspace_action(
        &mut state,
        WorkspaceAction::TriggerRecoveryAction(RecoveryAction::Discard),
    );
    assert!(!app.inspect_summary(&state).recovery_banner_visible);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn midi_input_lockfree_queue_drains_into_engine() {
    let (mut app, mut state, dir) = new_test_app("midi");
    let s1 = app
        .execute_control(
            &mut state,
            "daw.midi.input",
            &json!({ "status": 144, "data1": 64, "data2": 100 }),
        )
        .expect("midi note on");
    assert!(s1.midi_input_drained_count >= 1);

    let s2 = app
        .execute_control(
            &mut state,
            "daw.midi.input",
            &json!({ "pitch": 64, "note_off": true }),
        )
        .expect("midi note off");
    assert!(s2.midi_input_drained_count >= 2);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn audio_to_patch_full_desktop_loop_and_rollback() {
    let (mut app, mut state, dir) = new_test_app("a2p");
    let ref_summary = app
        .execute_control(
            &mut state,
            "daw.audio_to_patch.import_ref",
            &json!({ "file_name": "ref-target.wav" }),
        )
        .expect("import reference wav");
    assert!(ref_summary.sound_match_drawer_active);
    assert_eq!(ref_summary.active_drawer_tab, "sound_match");

    let start_summary = app
        .execute_control(
            &mut state,
            "daw.audio_to_patch.start",
            &json!({ "track_index": 0, "max_iterations": 4, "run_immediately": true }),
        )
        .expect("start audio to patch");
    assert_eq!(
        start_summary.audio_to_patch_stage.as_deref(),
        Some("ready_for_review")
    );
    assert!(start_summary.audio_to_patch_candidate_count >= 1);

    let prev_b = app
        .execute_control(
            &mut state,
            "daw.audio_to_patch.preview",
            &json!({ "mode": "candidate_patch", "candidate_index": 0 }),
        )
        .expect("preview candidate");
    assert_eq!(
        prev_b.audio_to_patch_preview_mode.as_deref(),
        Some("candidate_patch")
    );

    let prev_ref = app
        .execute_control(
            &mut state,
            "daw.audio_to_patch.preview",
            &json!({ "mode": "reference_audio" }),
        )
        .expect("preview reference");
    assert_eq!(
        prev_ref.audio_to_patch_preview_mode.as_deref(),
        Some("reference_audio")
    );

    let _ = app.apply_workspace_action(
        &mut state,
        WorkspaceAction::SetAudioToPatchPreviewMode(AudioToPatchPreviewMode::OriginalPatch),
    );
    assert_eq!(
        app.inspect_summary(&state)
            .audio_to_patch_preview_mode
            .as_deref(),
        Some("original_patch")
    );

    let applied = app
        .execute_control(
            &mut state,
            "daw.audio_to_patch.apply",
            &json!({ "candidate_index": 0 }),
        )
        .expect("apply candidate");
    assert_eq!(applied.audio_to_patch_stage.as_deref(), Some("applied"));

    let rolled = app
        .execute_control(&mut state, "daw.audio_to_patch.rollback", &json!({}))
        .expect("rollback");
    assert_eq!(rolled.audio_to_patch_stage.as_deref(), Some("rolled_back"));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn timeline_automation_curve_actions_and_control_commands() {
    let (mut app, mut state, dir) = new_test_app("auto");
    let track_id = unbound_daw_core::id::TrackId::new(state.snapshot.tracks[0].id);

    let _ = app.apply_workspace_action(
        &mut state,
        WorkspaceAction::EnsureTrackAutomationLane {
            track_id,
            target: AutomationTarget::TrackGainDb { track_id },
        },
    );
    let s1 = app.inspect_summary(&state);
    assert!(s1.automation_overlay_visible);
    assert_eq!(s1.automation_lane_count, 1);

    let s2 = app
        .execute_control(
            &mut state,
            "daw.automation.upsert_point",
            &json!({ "tick": 0, "value": -6.0, "curve": "linear" }),
        )
        .expect("point 1");
    let s3 = app
        .execute_control(
            &mut state,
            "daw.automation.upsert_point",
            &json!({ "tick": 3840, "value": -1.0, "curve": "exponential" }),
        )
        .expect("point 2");
    assert_eq!(s2.automation_point_count, 1);
    assert_eq!(s3.automation_point_count, 2);

    let lane_id = app
        .workspace()
        .timeline
        .automation
        .selected_lane_id
        .expect("selected lane");
    let _ = app.apply_workspace_action(
        &mut state,
        WorkspaceAction::UpsertAutomationPoint {
            lane_id,
            point_id: None,
            tick: 7680,
            value: -3.5,
            curve: AutomationCurve::Step,
        },
    );
    assert_eq!(app.inspect_summary(&state).automation_point_count, 3);

    let cmds = daw_control_commands();
    for required in [
        "daw.smf.export",
        "daw.smf.import",
        "daw.autosave.simulate_recovery",
        "daw.midi.input",
        "daw.automation.ensure_lane",
        "daw.automation.upsert_point",
        "daw.audio_to_patch.start",
        "daw.audio_to_patch.preview",
        "daw.audio_to_patch.apply",
        "daw.audio_to_patch.rollback",
    ] {
        assert!(
            cmds.iter().any(|c| c.name == required),
            "missing control command {required}"
        );
    }
    let _ = std::fs::remove_dir_all(dir);
}
