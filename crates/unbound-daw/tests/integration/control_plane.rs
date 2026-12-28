use std::fs;
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::json;
use unbound_app::prelude::AppRuntime;
use unbound_app::{CommandRisk, ExecutionMode as CapabilityExecutionMode};
use unbound_daw::app::DawApp;
use unbound_daw::bridge::{
    ACOUSTIC_REPORT_FILE_NAME, ExportAcousticArtifact, ExportState, SynthParamKey, TransportState,
};
use unbound_daw::config::LaunchConfig;
use unbound_daw::control::{daw_capability_registry, daw_control_commands};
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
        "daw.inspect",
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
    assert!(
        !names.contains(&"daw.m4.mcp.dispatch"),
        "legacy daw.m4.mcp.dispatch must be removed"
    );

    let readonly_count = specs
        .iter()
        .filter(|s| s.risk == CommandRisk::ReadOnly)
        .count();
    let destructive_count = specs
        .iter()
        .filter(|s| s.risk == CommandRisk::Destructive)
        .count();
    let mutating_count = specs
        .iter()
        .filter(|s| s.risk == CommandRisk::Mutating)
        .count();
    assert!(readonly_count >= 20, "expected >= 20 ReadOnly commands");
    assert!(
        destructive_count >= 12,
        "expected >= 12 Destructive commands"
    );
    assert!(mutating_count >= 60, "expected >= 60 Mutating commands");

    let registry = daw_capability_registry();
    assert!(registry.get("daw.m4.mcp.dispatch").is_none());
    assert_eq!(
        registry.get("daw.inspect").unwrap().risk,
        CommandRisk::ReadOnly
    );
    assert_eq!(
        registry.get("daw.track.remove").unwrap().risk,
        CommandRisk::Destructive
    );
    assert_eq!(
        registry.get("daw.export.wav").unwrap().execution_mode,
        CapabilityExecutionMode::AsyncJob
    );
    assert_eq!(
        registry.get("daw.m4.export.run").unwrap().execution_mode,
        CapabilityExecutionMode::AsyncJob
    );
    assert!(registry.get("job.status").is_some());
    assert!(registry.get("job.cancel").is_some());
    assert!(registry.get("job.list").is_some());
}

#[test]
fn human_and_agent_edits_share_symmetric_undo_redo_and_export() {
    let export_dir = unique_temp_dir("control-plane");
    let config = LaunchConfig {
        theme: ThemeKind::Dark,
        export_dir: export_dir.clone(),
        ..LaunchConfig::default()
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

#[test]
fn wav_export_unifies_ui_capsule_and_acoustic_report_json() {
    let export_dir = unique_temp_dir("export-lufs");
    let config = LaunchConfig {
        theme: ThemeKind::Dark,
        export_dir: export_dir.clone(),
        ..LaunchConfig::default()
    };
    let app = DawApp::new(config).expect("init daw app");
    let mut runtime = AppRuntime::new(app, Vec2::new(1280.0, 800.0));
    let _ = runtime.frame(0.0);

    let (app_ref, state_ref) = runtime.application_and_state_mut();
    let summary = app_ref
        .execute_control(
            state_ref,
            "daw.export.wav",
            &json!({ "file_name": "epoch3-unified-mix.wav" }),
        )
        .expect("export wav");

    let wav_bytes = match &summary.export_state {
        ExportState::Completed { path, bytes } => {
            assert!(path.exists());
            assert!(*bytes > 44);
            *bytes
        }
        other => panic!("expected completed export, got {other:?}"),
    };

    let report_path = export_dir.join(ACOUSTIC_REPORT_FILE_NAME);
    assert!(report_path.exists(), "missing acoustic-report.json");
    let raw = fs::read_to_string(&report_path).expect("read acoustic-report.json");
    let artifact: ExportAcousticArtifact =
        serde_json::from_str(&raw).expect("parse acoustic-report.json");

    assert_eq!(artifact.bytes, wav_bytes);
    assert_eq!(artifact.clip_sample_count, 0);
    assert_eq!(artifact.nan_inf_count, 0);
    assert!(artifact.integrated_lufs.is_finite());
    assert!(artifact.peak_dbfs.is_finite());

    let ui_lufs = summary
        .export_integrated_lufs
        .expect("summary export_integrated_lufs");
    let ui_peak = summary.export_peak_dbfs.expect("summary export_peak_dbfs");
    assert!((ui_lufs - artifact.integrated_lufs).abs() <= 0.001);
    assert!((ui_peak - artifact.peak_dbfs).abs() <= 0.001);

    let detail = summary
        .export_toast_detail
        .as_deref()
        .expect("export toast detail");
    let expected_lufs = format!("{:.1} LUFS", artifact.integrated_lufs);
    let expected_tp = format!("{:.1} dBTP", artifact.true_peak_dbtp);
    assert!(
        detail.contains(&expected_lufs),
        "toast detail `{detail}` missing `{expected_lufs}`"
    );
    assert!(
        detail.contains(&expected_tp),
        "toast detail `{detail}` missing `{expected_tp}`"
    );
    assert_eq!(
        summary.export_loudness_badge.as_deref(),
        Some(artifact.acoustic_summary.format_compact_loudness().as_str())
    );

    let _ = fs::remove_dir_all(&export_dir);
}

#[test]
fn wave2_mixer_loop_drawer_and_diff_ghost_controls_work() {
    let app = DawApp::new(LaunchConfig::default()).expect("init daw app");
    let mut runtime = AppRuntime::new(app, Vec2::new(1280.0, 800.0));
    let _ = runtime.frame(0.0);

    let (app_ref, state_ref) = runtime.application_and_state_mut();

    let gain_summary = app_ref
        .execute_control(
            state_ref,
            "daw.mixer.set_gain",
            &json!({ "track_index": 0, "gain_db": -3.5 }),
        )
        .expect("mixer set gain");
    assert!(gain_summary.track_count >= 5);

    let pan_summary = app_ref
        .execute_control(
            state_ref,
            "daw.mixer.set_pan",
            &json!({ "track_index": 0, "pan": -0.25 }),
        )
        .expect("mixer set pan");
    assert!(pan_summary.track_count >= 5);

    let drawer_summary = app_ref
        .execute_control(
            state_ref,
            "daw.drawer.height",
            &json!({ "height_px": 340.0 }),
        )
        .expect("drawer height");
    assert!((drawer_summary.bottom_drawer_height_px - 340.0).abs() < 0.5);

    let loop_summary = app_ref
        .execute_control(
            state_ref,
            "daw.transport.loop_region",
            &json!({ "enabled": true, "start_tick": 960, "end_tick": 7680 }),
        )
        .expect("loop region");
    assert!(loop_summary.loop_enabled);
    assert_eq!(loop_summary.loop_start_tick, Some(960));
    assert_eq!(loop_summary.loop_end_tick, Some(7680));

    let preview = app_ref
        .execute_control(
            state_ref,
            "daw.collab.preview_begin",
            &json!({ "bpm": 130.0, "track_index": 0, "gain_db": -5.0, "label": "幽灵对比草案" }),
        )
        .expect("preview begin");
    assert!(preview.diff_ghost_active);
    assert!(preview.diff_ghost_param_count >= 1);

    let hidden = app_ref
        .execute_control(
            state_ref,
            "daw.collab.diff_ghost",
            &json!({ "enabled": false }),
        )
        .expect("hide diff ghost");
    assert!(!hidden.diff_ghost_active);

    let shown = app_ref
        .execute_control(
            state_ref,
            "daw.collab.diff_ghost",
            &json!({ "enabled": true }),
        )
        .expect("show diff ghost");
    assert!(shown.diff_ghost_active);

    let _ = app_ref.apply_workspace_action(state_ref, WorkspaceAction::ToggleDiffGhostOverlay);
    assert!(app_ref.workspace().diff_overlay.is_none());
    let _ = app_ref.apply_workspace_action(state_ref, WorkspaceAction::ToggleDiffGhostOverlay);
    assert!(app_ref.workspace().diff_overlay.is_some());
}
