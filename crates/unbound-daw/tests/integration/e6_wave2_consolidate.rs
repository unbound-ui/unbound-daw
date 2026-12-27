use std::fs;
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::json;
use unbound_app::prelude::{AppEvent, AppKey, AppRuntime, Modifiers};
use unbound_daw::app::DawApp;
use unbound_daw::bridge::TransportState;
use unbound_daw::config::LaunchConfig;
use unbound_daw::views::file_dialog::HeadlessFileDialogStub;
use unbound_daw::views::shortcuts::TextInputFieldKind;
use unbound_daw::views::viewmodel::WorkspaceAction;
use unbound_ui::math::Vec2;

fn unique_temp_dir(tag: &str) -> std::path::PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    std::env::temp_dir().join(format!(
        "unbound-daw-e6-{tag}-{}-{nanos}",
        std::process::id()
    ))
}

#[test]
fn e6_udaw_bundle_save_load_and_missing_asset_degradation_work() {
    let dir = unique_temp_dir("bundle");
    let config = LaunchConfig {
        export_dir: dir.clone(),
        ..LaunchConfig::default()
    };
    let app = DawApp::new(config).expect("init daw app");
    let mut runtime = AppRuntime::new(app, Vec2::new(1280.0, 800.0));
    let _ = runtime.frame(0.0);

    let (app_ref, state_ref) = runtime.application_and_state_mut();
    let imported = app_ref
        .execute_control(
            state_ref,
            "daw.audio_clip.import",
            &json!({ "track_index": 0, "start_tick": 0 }),
        )
        .expect("import audio clip");
    assert_eq!(imported.audio_asset_count, 1);

    let bundle_path = dir.join("session.udaw");
    let saved = app_ref
        .execute_control(
            state_ref,
            "daw.project.save_bundle",
            &json!({ "path": bundle_path.to_string_lossy() }),
        )
        .expect("save bundle");
    assert!(!saved.project_bundle_unsaved);
    assert_eq!(saved.project_bundle_asset_count, 1);
    assert_eq!(saved.project_bundle_missing_asset_count, 0);
    assert!(bundle_path.join("manifest.json").exists());
    assert!(bundle_path.join("project.json").exists());

    let loaded = app_ref
        .execute_control(
            state_ref,
            "daw.project.load_bundle",
            &json!({ "path": bundle_path.to_string_lossy() }),
        )
        .expect("load bundle");
    assert_eq!(loaded.project_bundle_asset_count, 1);
    assert_eq!(loaded.project_bundle_missing_asset_count, 0);
    assert_eq!(loaded.waveform_cache_count, 1);

    let assets_dir = bundle_path.join("assets");
    for entry in fs::read_dir(&assets_dir).expect("read assets dir") {
        let entry = entry.expect("dir entry");
        fs::remove_file(entry.path()).expect("remove bundled wav");
    }

    let degraded = app_ref
        .execute_control(
            state_ref,
            "daw.project.load_bundle",
            &json!({ "path": bundle_path.to_string_lossy() }),
        )
        .expect("load bundle lenient");
    assert_eq!(degraded.project_bundle_missing_asset_count, 1);
    assert!(
        app_ref
            .workspace()
            .layout
            .toast_notice
            .as_ref()
            .is_some_and(|t| t.is_error)
    );

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn e6_focus_tracker_blocks_unmodified_shortcuts_and_escape_clears_focus() {
    let dir = unique_temp_dir("focus");
    let mut dialog = HeadlessFileDialogStub::new();
    let save_path = dir.join("shortcut-save.udaw");
    dialog.push_selected(save_path.clone());
    let config = LaunchConfig {
        export_dir: dir.clone(),
        ..LaunchConfig::default()
    };
    let app = DawApp::new(config)
        .expect("init daw app")
        .with_file_dialog(Box::new(dialog));
    let mut runtime = AppRuntime::new(app, Vec2::new(1280.0, 800.0));
    let _ = runtime.frame(0.0);

    let (app_ref, state_ref) = runtime.application_and_state_mut();
    let _ = app_ref.apply_workspace_action(
        state_ref,
        WorkspaceAction::SetTextInputFocus {
            widget_key: Some(42),
            kind: Some(TextInputFieldKind::TrackRename),
        },
    );
    assert!(app_ref.inspect_summary(state_ref).text_input_focused);

    let _ = runtime.dispatch(AppEvent::Key {
        key: AppKey::Space,
        pressed: true,
        modifiers: Modifiers::default(),
    });
    assert_eq!(runtime.state().snapshot.transport, TransportState::Stopped);

    let _ = runtime.dispatch(AppEvent::Key {
        key: AppKey::Character('s'),
        pressed: true,
        modifiers: Modifiers {
            ctrl: true,
            ..Modifiers::default()
        },
    });
    assert!(save_path.join("manifest.json").exists());

    let _ = runtime.dispatch(AppEvent::Key {
        key: AppKey::Escape,
        pressed: true,
        modifiers: Modifiers::default(),
    });
    assert!(
        !runtime
            .application()
            .workspace()
            .text_input_focus
            .is_text_input_focused()
    );

    let _ = runtime.dispatch(AppEvent::Key {
        key: AppKey::Space,
        pressed: true,
        modifiers: Modifiers::default(),
    });
    assert_eq!(runtime.state().snapshot.transport, TransportState::Playing);

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn e6_audio_capture_state_machine_and_midi_hotplug_wiring_work() {
    let app = DawApp::new(LaunchConfig::default()).expect("init daw app");
    let mut runtime = AppRuntime::new(app, Vec2::new(1024.0, 720.0));
    let _ = runtime.frame(0.0);

    let (app_ref, state_ref) = runtime.application_and_state_mut();
    let initial = app_ref.inspect_summary(state_ref);
    assert_eq!(initial.audio_record_state, "idle");
    assert!(initial.audio_input_device_count >= 1);

    let armed = app_ref
        .execute_control(
            state_ref,
            "daw.audio_record.arm",
            &json!({ "track_index": 0, "monitor_input": true }),
        )
        .expect("arm audio record");
    assert_eq!(armed.audio_record_state, "armed");

    let recording = app_ref
        .execute_control(
            state_ref,
            "daw.audio_record.start",
            &json!({ "start_tick": 0 }),
        )
        .expect("start audio record");
    assert_eq!(recording.audio_record_state, "recording");

    let injected = app_ref
        .execute_control(
            state_ref,
            "daw.audio_record.inject_sine",
            &json!({ "freq_hz": 440.0, "frames": 4800, "amplitude": 0.4 }),
        )
        .expect("inject sine");
    assert_eq!(injected.audio_record_state, "recording");

    let committed = app_ref
        .execute_control(state_ref, "daw.audio_record.stop", &json!({}))
        .expect("stop and commit audio record");
    assert_eq!(committed.audio_record_state, "idle");
    assert_eq!(committed.audio_asset_count, 1);
    assert_eq!(committed.audio_clip_count, 1);

    let plugged = app_ref
        .execute_control(
            state_ref,
            "daw.midi.hotplug.simulate",
            &json!({ "action": "connect", "port_id": "virtual:usb-keys-1", "name": "USB 演奏键盘" }),
        )
        .expect("simulate midi connect");
    assert!(
        plugged
            .midi_hotplug_last_message
            .as_deref()
            .is_some_and(|m| m.contains("USB 演奏键盘"))
    );

    let unplugged = app_ref
        .execute_control(
            state_ref,
            "daw.midi.hotplug.simulate",
            &json!({ "action": "disconnect", "port_id": "virtual:usb-keys-1", "name": "USB 演奏键盘" }),
        )
        .expect("simulate midi disconnect");
    assert!(
        unplugged
            .midi_hotplug_last_message
            .as_deref()
            .is_some_and(|m| m.contains("已断开"))
    );
}
