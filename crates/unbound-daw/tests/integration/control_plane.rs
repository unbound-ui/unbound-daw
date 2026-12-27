use std::fs;
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::json;
use unbound_app::prelude::AppRuntime;
use unbound_daw::app::DawApp;
use unbound_daw::bridge::{ExportState, SynthParamKey, TransportState};
use unbound_daw::config::LaunchConfig;
use unbound_daw::control::daw_control_commands;
use unbound_daw::views::DawAction;
use unbound_daw::views::layout::BottomDrawerTab;
use unbound_daw::views::viewmodel::WorkspaceAction;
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
        "daw.fx.set_param",
        "daw.fx.set_bypass",
        "daw.track.add",
        "daw.track.remove",
        "daw.clip.split",
        "daw.clip.duplicate",
        "daw.note.add",
        "daw.note.update",
        "daw.drawer.tab",
        "daw.collab.preview_begin",
        "daw.collab.preview_slot",
        "daw.collab.preview_commit",
        "daw.collab.rollback",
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
        mcp_stdio: false,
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
            assert!(export_summary.export_integrated_lufs.is_some());
            assert!(export_summary.export_true_peak_dbtp.is_some());
        }
        other => panic!("expected completed export, got {other:?}"),
    }

    let _ = fs::remove_dir_all(&export_dir);
}

#[test]
fn control_plane_collab_ab_preview_rollback_and_drawer_tabs_work() {
    let app = DawApp::new(LaunchConfig::default()).expect("init daw app");
    let mut runtime = AppRuntime::new(app, Vec2::new(1280.0, 800.0));
    let _ = runtime.frame(0.0);

    let (app_ref, state_ref) = runtime.application_and_state_mut();
    let base_bpm = state_ref.snapshot.bpm_milli;
    let base_rev = state_ref.snapshot.project_revision;

    let mixer_summary = app_ref
        .execute_control(state_ref, "daw.drawer.tab", &json!({ "tab": "mixer" }))
        .expect("switch to mixer tab");
    assert_eq!(mixer_summary.active_drawer_tab, "mixer");
    assert_eq!(
        app_ref.workspace().layout.bottom_drawer_tab,
        BottomDrawerTab::Mixer
    );

    let wb_summary = app_ref
        .execute_control(state_ref, "daw.drawer.tab", &json!({ "tab": "whitebox" }))
        .expect("switch to whitebox tab");
    assert_eq!(wb_summary.active_drawer_tab, "whitebox");

    let preview = app_ref
        .execute_control(
            state_ref,
            "daw.collab.preview_begin",
            &json!({ "bpm": 132.0, "label": "加速编曲草案" }),
        )
        .expect("begin collab preview");
    assert!(preview.collab_preview_active);
    assert_eq!(preview.collab_active_slot.as_deref(), Some("candidate_b"));
    assert!(preview.collab_pending_changes >= 1);
    assert_eq!(state_ref.snapshot.bpm_milli, 132_000);

    let slot_a = app_ref
        .execute_control(
            state_ref,
            "daw.collab.preview_slot",
            &json!({ "slot": "baseline_a" }),
        )
        .expect("switch to baseline A");
    assert_eq!(slot_a.collab_active_slot.as_deref(), Some("baseline_a"));
    assert_eq!(state_ref.snapshot.bpm_milli, base_bpm);

    let slot_b = app_ref
        .execute_control(
            state_ref,
            "daw.collab.preview_slot",
            &json!({ "slot": "candidate_b" }),
        )
        .expect("switch to candidate B");
    assert_eq!(slot_b.collab_active_slot.as_deref(), Some("candidate_b"));
    assert_eq!(state_ref.snapshot.bpm_milli, 132_000);

    let committed = app_ref
        .execute_control(state_ref, "daw.collab.preview_commit", &json!({}))
        .expect("commit collab preview");
    assert!(!committed.collab_preview_active);
    assert_eq!(state_ref.snapshot.bpm_milli, 132_000);

    let rolled_back = app_ref
        .execute_control(
            state_ref,
            "daw.collab.rollback",
            &json!({ "revision": base_rev }),
        )
        .expect("rollback to base revision");
    assert!(!rolled_back.collab_preview_active);
    assert_eq!(state_ref.snapshot.bpm_milli, base_bpm);

    let _ = app_ref.apply_workspace_action(state_ref, WorkspaceAction::OpenCollabDiff);
    assert!(app_ref.workspace().collab_ab_preview_active);
    let _ = app_ref.apply_workspace_action(state_ref, WorkspaceAction::ToggleCollabAbPreview);
    let _ = app_ref.apply_workspace_action(state_ref, WorkspaceAction::RollbackLastCollab);
    assert!(!app_ref.workspace().collab_ab_preview_active);

    let track_before = state_ref.snapshot.tracks.len();
    let added = app_ref
        .execute_control(
            state_ref,
            "daw.track.add",
            &json!({ "name": "扩展合成轨", "color_index": 3 }),
        )
        .expect("add track");
    assert_eq!(added.track_count, track_before + 1);
}
