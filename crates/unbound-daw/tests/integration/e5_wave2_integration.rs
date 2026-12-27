use serde_json::json;
use unbound_app::prelude::{AppContext, Application};
use unbound_daw::app::DawApp;
use unbound_daw::bridge::{ShellEngineBridge, TransportState, UiEngineBridge};
use unbound_daw::config::LaunchConfig;
use unbound_daw::control::daw_control_commands;
use unbound_daw::views::file_dialog::{FileDialogKind, FileDialogOutcome, HeadlessFileDialogStub};
use unbound_daw::views::shortcuts::ShortcutCommand;

fn make_temp_dir(tag: &str) -> std::path::PathBuf {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let dir = std::env::temp_dir().join(format!(
        "unbound-daw-e5-w2-{tag}-{}-{nanos}",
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
fn audio_clip_import_waveform_and_mixdown_via_control_plane() {
    let (mut app, mut state, dir) = new_test_app("audio-clip");
    let _ = app
        .execute_control(
            &mut state,
            "daw.export.wav",
            &json!({ "file_name": "seed-ref.wav" }),
        )
        .expect("export seed wav");

    let summary = app
        .execute_control(
            &mut state,
            "daw.audio_clip.import",
            &json!({ "track_index": 0, "file_name": "seed-ref.wav", "start_tick": 960 }),
        )
        .expect("import audio clip");
    assert!(summary.audio_asset_count >= 1);
    assert!(summary.audio_clip_count >= 1);
    assert!(summary.waveform_cache_count >= 1);

    let _ = app
        .execute_control(
            &mut state,
            "daw.export.wav",
            &json!({ "file_name": "post-import.wav" }),
        )
        .expect("export post import wav");
    assert!(dir.join("exports").join("post-import.wav").exists());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn midi_loopback_record_and_commit_flow() {
    let (mut app, mut state, dir) = new_test_app("midi-rec");
    let cycled = app
        .execute_control(&mut state, "daw.midi.port.cycle", &json!({}))
        .expect("cycle midi port");
    assert!(
        !cycled
            .midi_active_port_name
            .as_deref()
            .unwrap_or("")
            .is_empty()
    );

    let _ = app
        .execute_control(
            &mut state,
            "daw.midi.record.mode",
            &json!({ "mode": "overdub", "quantize": "sixteenth" }),
        )
        .expect("set midi record mode and quantize");

    let started = app
        .execute_control(
            &mut state,
            "daw.midi.record.toggle",
            &json!({ "track_index": 0 }),
        )
        .expect("start midi record");
    assert!(started.midi_recording_active);

    let injected = app
        .execute_control(
            &mut state,
            "daw.midi.loopback.inject",
            &json!({ "track_index": 0, "pitch": 64, "velocity": 108, "start_tick": 480, "duration_ticks": 480 }),
        )
        .expect("inject loopback note");
    assert!(injected.midi_recorded_note_count >= 1);

    let stopped = app
        .execute_control(
            &mut state,
            "daw.midi.record.toggle",
            &json!({ "track_index": 0 }),
        )
        .expect("stop and commit midi record");
    assert!(!stopped.midi_recording_active);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn automix_start_preview_apply_and_rollback_flow() {
    let (mut app, mut state, dir) = new_test_app("automix");
    let started = app
        .execute_control(
            &mut state,
            "daw.automix.start",
            &json!({ "target_lufs": -14.0, "max_iterations": 4, "run_immediately": true }),
        )
        .expect("automix start");
    assert_eq!(started.automix_stage.as_deref(), Some("ready_for_review"));

    let preview_b = app
        .execute_control(
            &mut state,
            "daw.automix.preview",
            &json!({ "slot": "candidate_b" }),
        )
        .expect("automix preview candidate");
    assert_eq!(
        preview_b.automix_stage.as_deref(),
        Some("previewing_candidate")
    );

    let preview_a = app
        .execute_control(
            &mut state,
            "daw.automix.preview",
            &json!({ "slot": "baseline_a" }),
        )
        .expect("automix preview original");
    assert_eq!(
        preview_a.automix_stage.as_deref(),
        Some("previewing_candidate")
    );

    let applied = app
        .execute_control(&mut state, "daw.automix.apply", &json!({}))
        .expect("automix apply");
    assert_eq!(applied.automix_stage.as_deref(), Some("applied"));

    let rolled = app
        .execute_control(&mut state, "daw.automix.rollback", &json!({}))
        .expect("automix rollback");
    assert_eq!(rolled.automix_stage.as_deref(), Some("rolled_back"));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn shortcuts_and_headless_file_dialog_flow() {
    let dir = make_temp_dir("shortcuts");
    let export_dir = dir.join("exports");
    let mut bridge = ShellEngineBridge::new().expect("bridge init");
    bridge.set_autosave_dir(dir.join("autosave"));
    let cfg = LaunchConfig {
        export_dir: export_dir.clone(),
        ..LaunchConfig::default()
    };
    let wav_target = export_dir.join("shortcut-export.wav");
    let mut stub = HeadlessFileDialogStub::new();
    stub.push_outcome(FileDialogOutcome::Selected(wav_target.clone()));
    let mut app = DawApp::with_bridge(Box::new(bridge), cfg).with_file_dialog(Box::new(stub));
    let mut ctx = AppContext::new(unbound_ui::math::Vec2::new(1280.0, 800.0));
    let mut state = app.init(&mut ctx);

    let _ = app.execute_shortcut_command(&mut state, ShortcutCommand::TogglePlayStop);
    assert_eq!(
        app.inspect_summary(&state).transport,
        TransportState::Playing
    );
    let _ = app.execute_shortcut_command(&mut state, ShortcutCommand::StopTransport);
    assert_ne!(
        app.inspect_summary(&state).transport,
        TransportState::Playing
    );
    let _ = app.execute_shortcut_command(&mut state, ShortcutCommand::ExportWavDialog);
    assert!(wav_target.exists());

    let dialog_res = app
        .execute_control(
            &mut state,
            "daw.file_dialog.run",
            &json!({ "kind": "export_wav" }),
        )
        .expect("file dialog cancelled when queue empty");
    assert!(dialog_res.track_count >= 1);

    let _ = app.run_file_dialog(&mut state, FileDialogKind::OpenProject);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn control_plane_registers_e5_commands() {
    let names: Vec<String> = daw_control_commands().into_iter().map(|c| c.name).collect();
    for expected in [
        "daw.audio_clip.import",
        "daw.midi.port.cycle",
        "daw.midi.record.mode",
        "daw.midi.record.toggle",
        "daw.midi.loopback.inject",
        "daw.automix.start",
        "daw.automix.step",
        "daw.automix.preview",
        "daw.automix.apply",
        "daw.automix.rollback",
        "daw.file_dialog.run",
    ] {
        assert!(
            names.iter().any(|n| n == expected),
            "missing control command: {expected}"
        );
    }
}

#[test]
fn automix_drawer_tab_switching_and_panel_render() {
    let dir = std::env::temp_dir().join(format!(
        "unbound_daw_e5_automix_drawer_{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create temp dir");

    let cfg = LaunchConfig {
        export_dir: dir.clone(),
        ..LaunchConfig::default()
    };
    let app = DawApp::new(cfg).expect("init app");
    let mut runtime =
        unbound_app::prelude::AppRuntime::new(app, unbound_ui::math::Vec2::new(1280.0, 800.0));
    runtime.set_theme(unbound_ui::theme::ThemeKind::Dark);
    let _ = runtime.frame(0.0);

    {
        let (app, state) = runtime.application_and_state_mut();
        let tab_res = app
            .execute_control(state, "daw.drawer.tab", &json!({ "tab": "智能混音" }))
            .expect("switch to automix tab by zh label");
        assert!(tab_res.automix_drawer_active);
        assert!(!tab_res.sound_match_drawer_active);
        assert_eq!(tab_res.active_drawer_tab, "automix");

        let back_res = app
            .execute_control(state, "daw.drawer.tab", &json!({ "tab": "mixer" }))
            .expect("switch back to mixer");
        assert!(!back_res.automix_drawer_active);
        assert_eq!(back_res.active_drawer_tab, "mixer");

        let start_res = app
            .execute_control(
                state,
                "daw.automix.start",
                &json!({ "target_lufs": -14.0, "max_iterations": 2, "run_immediately": false }),
            )
            .expect("start automix");
        assert!(start_res.automix_drawer_active);
        assert_eq!(start_res.active_drawer_tab, "automix");

        for _ in 0..8 {
            let step_res = app
                .execute_control(state, "daw.automix.step", &json!({ "max_steps": 1 }))
                .expect("step automix");
            if matches!(
                step_res.automix_stage.as_deref(),
                Some("ready_for_review") | Some("previewing_candidate")
            ) {
                break;
            }
        }
        let preview_res = app
            .execute_control(
                state,
                "daw.automix.preview",
                &json!({ "slot": "candidate_b" }),
            )
            .expect("preview candidate_b");
        assert!(preview_res.automix_drawer_active);
    }

    runtime.invalidate();
    assert!(runtime.has_pending_dirty());
    let report = runtime.frame(0.0);
    assert!(report.primitives > 0);

    {
        let (app, state) = runtime.application_and_state_mut();
        let _ = app
            .execute_control(state, "daw.automix.apply", &json!({}))
            .expect("apply automix");
        let _ = app
            .execute_control(state, "daw.automix.rollback", &json!({}))
            .expect("rollback automix");
    }
    runtime.invalidate();
    assert!(runtime.has_pending_dirty());
    let after_rollback = runtime.frame(0.0);
    assert!(after_rollback.primitives > 0);

    let _ = std::fs::remove_dir_all(dir);
}
