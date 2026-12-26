use std::fs;
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::json;
use unbound_app::prelude::AppRuntime;
use unbound_daw::app::DawApp;
use unbound_daw::bridge::{ExportState, SynthParamKey, TransportState};
use unbound_daw::config::LaunchConfig;
use unbound_daw::control::daw_control_commands;
use unbound_daw::views::DawAction;
use unbound_ui::math::Vec2;
use unbound_ui::theme::ThemeKind;

fn unique_temp_dir(tag: &str) -> std::path::PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    std::env::temp_dir().join(format!("unbound-daw-{tag}-{}-{nanos}", std::process::id()))
}

#[test]
fn control_plane_registers_expected_semantic_commands() {
    let specs = daw_control_commands();
    let names: Vec<&str> = specs.iter().map(|s| s.name.as_str()).collect();
    for expected in [
        "daw.transport.play",
        "daw.transport.stop",
        "daw.transport.loop",
        "daw.transport.bpm",
        "daw.synth.set_param",
        "daw.history.undo",
        "daw.history.redo",
        "daw.export.wav",
        "daw.theme.set",
    ] {
        assert!(
            names.contains(&expected),
            "missing control command {expected}"
        );
    }
}

#[test]
fn human_and_agent_edits_share_symmetric_undo_redo_and_export() {
    let export_dir = unique_temp_dir("control-plane");
    let config = LaunchConfig {
        theme: ThemeKind::Dark,
        export_dir: export_dir.clone(),
        headless_check: false,
    };
    let app = DawApp::new(config).expect("init daw app");
    let mut runtime = AppRuntime::new(app, Vec2::new(1280.0, 800.0));
    let _ = runtime.frame(0.0);

    let initial_cutoff = runtime.state().snapshot.synth_params.cutoff_hz;
    let initial_bpm = runtime.state().snapshot.bpm_milli;

    let (app_ref, state_ref) = runtime.application_and_state_mut();
    let _ = app_ref.apply_action(state_ref, DawAction::AdjustBpmMilli(10_000));
    assert_eq!(state_ref.snapshot.bpm_milli, initial_bpm + 10_000);
    assert_eq!(state_ref.snapshot.last_actor.as_deref(), Some("human"));
    assert_eq!(state_ref.snapshot.undo_depth, 1);

    let summary = app_ref
        .execute_control(
            state_ref,
            "daw.synth.set_param",
            &json!({ "key": "cutoff_hz", "value": 4800.0 }),
        )
        .expect("agent synth param edit");
    assert!((summary.synth_params.cutoff_hz - 4800.0).abs() < 0.01);
    assert_eq!(summary.last_actor.as_deref(), Some("agent"));
    assert_eq!(summary.undo_depth, 2);

    let _ = app_ref
        .execute_control(state_ref, "daw.history.undo", &json!({}))
        .expect("undo agent edit");
    assert!((state_ref.snapshot.synth_params.cutoff_hz - initial_cutoff).abs() < 0.01);
    assert_eq!(state_ref.snapshot.undo_depth, 1);
    assert_eq!(state_ref.snapshot.redo_depth, 1);

    let _ = app_ref.apply_action(state_ref, DawAction::Undo);
    assert_eq!(state_ref.snapshot.bpm_milli, initial_bpm);
    assert_eq!(state_ref.snapshot.undo_depth, 0);
    assert_eq!(state_ref.snapshot.redo_depth, 2);

    let _ = app_ref
        .execute_control(state_ref, "daw.history.redo", &json!({}))
        .expect("redo human edit");
    assert_eq!(state_ref.snapshot.bpm_milli, initial_bpm + 10_000);

    let _ = app_ref
        .execute_control(state_ref, "daw.history.redo", &json!({}))
        .expect("redo agent edit");
    assert!((state_ref.snapshot.synth_params.cutoff_hz - 4800.0).abs() < 0.01);

    let _ = app_ref.apply_action(
        state_ref,
        DawAction::SetSynthParam {
            key: SynthParamKey::Resonance,
            value: 0.65,
        },
    );
    assert!((state_ref.snapshot.synth_params.resonance - 0.65).abs() < 0.01);

    let play_summary = app_ref
        .execute_control(state_ref, "daw.transport.play", &json!({}))
        .expect("agent play");
    assert_eq!(play_summary.transport, TransportState::Playing);

    let theme_summary = app_ref
        .execute_control(state_ref, "daw.theme.set", &json!({ "theme": "light" }))
        .expect("agent theme switch");
    assert_eq!(theme_summary.theme, "light");

    let export_summary = app_ref
        .execute_control(
            state_ref,
            "daw.export.wav",
            &json!({ "file_name": "agent-mix.wav" }),
        )
        .expect("agent wav export");
    match export_summary.export_state {
        ExportState::Completed { path, bytes } => {
            assert!(bytes > 44);
            assert!(path.exists());
        }
        other => panic!("expected completed export, got {other:?}"),
    }

    let _ = fs::remove_dir_all(&export_dir);
}
