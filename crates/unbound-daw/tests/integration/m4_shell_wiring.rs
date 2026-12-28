use serde_json::json;
use unbound_app::prelude::{AppEvent, AppRuntime, DirtyFlags, ui_key};
use unbound_daw::app::DawApp;
use unbound_daw::bridge::{ShellEngineBridge, UiEngineBridge};
use unbound_daw::config::LaunchConfig;
use unbound_daw::views::DawAction;
use unbound_daw::views::perf_export_hud::{ExportProgressState, PerfExportHudAction};
use unbound_daw::views::viewmodel::WorkspaceAction;
use unbound_daw_core::id::TrackId;
use unbound_daw_mcp::protocol::schema::all_tool_descriptors;
use unbound_ui::math::Vec2;

#[test]
fn m4_shell_wires_perf_hud_export_snapshot_and_mcp_tools() {
    let temp_dir =
        std::env::temp_dir().join(format!("unbound_daw_m4_shell_test_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&temp_dir);
    std::fs::create_dir_all(&temp_dir).expect("create temp dir");

    let cfg = LaunchConfig {
        export_dir: temp_dir.clone(),
        window_width: 1600,
        window_height: 900,
        ..LaunchConfig::default()
    };
    let app = DawApp::new(cfg).expect("daw app");
    let mut runtime = AppRuntime::new(app, Vec2::new(1600.0, 900.0));
    runtime.enable_debug_sanitizers(true);
    let r0 = runtime.frame(0.0);
    assert!(r0.primitives > 0);

    {
        let (app, state) = runtime.application_and_state_mut();
        let summary = app
            .execute_control(state, "daw.m4.perf_hud.open", &json!({}))
            .expect("open m4 perf hud");
        assert!(summary.perf_export_drawer_active);
        assert_eq!(summary.active_drawer_tab, "perf_export_hud");
        assert!(summary.perf_p99_callback_us > 0);
    }
    let r1 = runtime.frame(0.016);
    assert!(r1.primitives > 0);

    {
        let (app, state) = runtime.application_and_state_mut();
        let summary = app
            .execute_control(state, "daw.m4.perf_hud.reset_xrun", &json!({}))
            .expect("reset xrun");
        assert_eq!(summary.perf_xrun_count, 0);

        let bench_summary = app
            .execute_control(state, "daw.m4.perf_hud.bench", &json!({ "block_count": 2 }))
            .expect("run perf bench");
        assert!(bench_summary.perf_p99_callback_us > 0);

        let export_summary = app
            .execute_control(
                state,
                "daw.m4.export.run",
                &json!({
                    "format": "flac24",
                    "scope": "master_mix",
                    "loudness": "streaming_minus14",
                    "output_title": "m4_shell_master"
                }),
            )
            .expect("run flac export");
        assert!(export_summary.m4_last_export_count >= 1);

        app.execute_control(state, "daw.m4.snapshot.save", &json!({}))
            .expect("save incremental snapshot");
        app.execute_control(state, "daw.m4.snapshot.recover", &json!({}))
            .expect("recover incremental snapshot");

        app.execute_control(
            state,
            "daw.m4.mcp.dispatch",
            &json!({
                "tool": "daw_perf_profile_project",
                "arguments": { "duration_secs": 0.25 }
            }),
        )
        .expect("dispatch mcp daw_perf_profile_project");

        app.execute_control(
            state,
            "daw.m4.mcp.dispatch",
            &json!({
                "tool": "daw_perf_stress_gate",
                "arguments": { "duration_secs": 0.25, "track_multiplier": 1 }
            }),
        )
        .expect("dispatch mcp daw_perf_stress_gate");

        let mcp_stems_dir = temp_dir.join("mcp_stems");
        std::fs::create_dir_all(&mcp_stems_dir).expect("create mcp_stems dir");
        app.execute_control(
            state,
            "daw.m4.mcp.dispatch",
            &json!({
                "tool": "daw_export_stems_delivery",
                "arguments": {
                    "output_dir": mcp_stems_dir.to_string_lossy(),
                    "export_mode": "master_only",
                    "duration_secs": 0.25
                }
            }),
        )
        .expect("dispatch mcp daw_export_stems_delivery");

        app.execute_control(
            state,
            "daw.m4.mcp.dispatch",
            &json!({
                "tool": "daw_recovery_audit",
                "arguments": {
                    "autosave_dir": temp_dir.to_string_lossy()
                }
            }),
        )
        .expect("dispatch mcp daw_recovery_audit");
    }

    let tool_names: Vec<String> = all_tool_descriptors().into_iter().map(|t| t.name).collect();
    for expected in [
        "daw_perf_profile_project",
        "daw_perf_stress_gate",
        "daw_export_stems_delivery",
        "daw_recovery_audit",
    ] {
        assert!(tool_names.iter().any(|i| i == expected));
    }

    let _ = std::fs::remove_dir_all(&temp_dir);
}

#[test]
fn preset_browser_row_load_dispatches_load_m3_preset_action() {
    let app = DawApp::new(LaunchConfig::default()).expect("daw app");
    let mut runtime = AppRuntime::new(app, Vec2::new(1600.0, 900.0));
    let _ = runtime.frame(0.0);

    let target_preset_id = {
        let (app, state) = runtime.application_and_state_mut();
        app.execute_control(state, "daw.m3.presets.open", &json!({}))
            .expect("open preset browser");
        let presets = app.workspace().preset_browser.filtered_presets();
        assert!(presets.len() >= 2);
        presets[1].id.as_str().to_string()
    };
    runtime.invalidate();
    let _ = runtime.frame(0.016);

    let btn_key = ui_key!("daw_preset_load_btn") ^ 2;
    let _ = runtime.dispatch(AppEvent::Click {
        node: btn_key,
        pos: Vec2::new(10.0, 10.0),
        count: 1,
    });
    runtime.invalidate();
    let _ = runtime.frame(0.016);

    {
        let (app, state) = runtime.application_and_state_mut();
        assert_eq!(
            app.workspace().preset_browser.selected_preset_id.as_deref(),
            Some(target_preset_id.as_str())
        );
        let dirty = app.apply_workspace_action(
            state,
            WorkspaceAction::LoadM3Preset(target_preset_id.clone()),
        );
        assert!(dirty.contains(DirtyFlags::PAINT));
    }
    let _ = runtime.frame(0.016);
}

#[test]
fn m4_snapshot_recovery_reloads_project_render_plan_and_workspace_state() {
    let temp_dir = std::env::temp_dir().join(format!(
        "unbound_daw_m4_recovery_rollback_{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&temp_dir);
    std::fs::create_dir_all(&temp_dir).expect("create temp dir");

    let mut bridge = ShellEngineBridge::new().expect("bridge");
    bridge.set_autosave_dir(temp_dir.clone());
    let cfg = LaunchConfig {
        export_dir: temp_dir.clone(),
        window_width: 1600,
        window_height: 900,
        ..LaunchConfig::default()
    };
    let app = DawApp::with_bridge(Box::new(bridge), cfg);
    let mut runtime = AppRuntime::new(app, Vec2::new(1600.0, 900.0));
    let _ = runtime.frame(0.0);

    let (initial_bpm, initial_muted, initial_track_count) = {
        let (app, state) = runtime.application_and_state_mut();
        let initial_bpm = state.snapshot.bpm_milli;
        let initial_muted = state.snapshot.tracks[0].mute;
        let initial_track_count = state.snapshot.tracks.len();

        let _ = app.apply_perf_export_hud_action(state, PerfExportHudAction::RequestManualBackup);
        assert!(state.notice_message.is_none());

        let _ = app.apply_action(state, DawAction::AdjustBpmMilli(18_000));
        let _ = app.apply_action(state, DawAction::ToggleTrackMute(0));
        assert_eq!(state.snapshot.bpm_milli, initial_bpm + 18_000);
        assert_eq!(state.snapshot.tracks[0].mute, !initial_muted);
        assert_eq!(
            app.active_project().timebase.bpm_milli().get(),
            initial_bpm + 18_000
        );
        assert!(state.snapshot.can_undo);

        (initial_bpm, initial_muted, initial_track_count)
    };
    let _ = runtime.frame(0.016);

    {
        let (app, state) = runtime.application_and_state_mut();
        let _ = app.apply_perf_export_hud_action(state, PerfExportHudAction::RecoverLatestSnapshot);
        assert!(state.notice_message.is_none());
        assert_eq!(state.snapshot.bpm_milli, initial_bpm);
        assert_eq!(state.snapshot.tracks[0].mute, initial_muted);
        assert_eq!(state.snapshot.tracks.len(), initial_track_count);
        assert_eq!(app.active_project().timebase.bpm_milli().get(), initial_bpm);
        assert!(!state.snapshot.can_undo);
        assert_eq!(app.bridge_snapshot().bpm_milli, state.snapshot.bpm_milli);
        assert_eq!(app.bridge_snapshot().tracks[0].mute, initial_muted);
    }
    let _ = runtime.frame(0.016);
    let _ = std::fs::remove_dir_all(&temp_dir);
}

#[test]
fn m4_perf_hud_reflects_real_audio_processor_telemetry_and_consumes_actions() {
    let temp_dir = std::env::temp_dir().join(format!(
        "unbound_daw_m4_real_telemetry_{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&temp_dir);
    std::fs::create_dir_all(&temp_dir).expect("create temp dir");

    let mut bridge = ShellEngineBridge::new().expect("bridge");
    bridge.set_autosave_dir(temp_dir.clone());
    let cfg = LaunchConfig {
        export_dir: temp_dir.clone(),
        window_width: 1600,
        window_height: 900,
        ..LaunchConfig::default()
    };
    let app = DawApp::with_bridge(Box::new(bridge), cfg);
    let mut runtime = AppRuntime::new(app, Vec2::new(1600.0, 900.0));
    let _ = runtime.frame(0.0);

    {
        let (app, state) = runtime.application_and_state_mut();
        let summary = app
            .execute_control(state, "daw.m4.perf_hud.open", &json!({}))
            .expect("open perf hud");
        assert!(summary.perf_p99_callback_us > 0);
        let stopped_telemetry = app.workspace().perf_export_hud.telemetry.clone();
        assert_eq!(stopped_telemetry.active_voices, 0);
        assert_eq!(stopped_telemetry.sample_rate_hz, 48_000);
        assert!(!stopped_telemetry.hotspot_tracks.is_empty());

        let _ = app.apply_action(state, DawAction::TogglePlay);
    }

    for _ in 0..8 {
        let _ = runtime.frame(0.016);
    }

    {
        let (app, state) = runtime.application_and_state_mut();
        let _ = app
            .execute_control(state, "daw.m4.perf_hud.sample", &json!({}))
            .expect("sample telemetry while playing");
        let playing_telemetry = app.workspace().perf_export_hud.telemetry.clone();
        assert!(playing_telemetry.callback_p99_us > 0);
        assert!(playing_telemetry.active_voices > 0);
        assert!(!playing_telemetry.hotspot_tracks.is_empty());

        let top_hotspot_id = playing_telemetry
            .top_freezable_hotspot()
            .expect("has freezable hotspot")
            .track_id;
        let _ = app.apply_perf_export_hud_action(
            state,
            PerfExportHudAction::TriggerFreezeHotspotSuggestion,
        );
        assert!(app.workspace().perf_export_hud.emitted_events.is_empty());
        assert!(
            app.active_project()
                .tracks
                .get(&TrackId::new(top_hotspot_id))
                .expect("hotspot track exists")
                .freeze_state
                .is_frozen()
        );

        let _ = app.apply_perf_export_hud_action(
            state,
            PerfExportHudAction::UpdateExportProgress(ExportProgressState::Running {
                progress_percent: 45.0,
                current_item: "母带导出中".to_string(),
            }),
        );
        let _ = app.apply_perf_export_hud_action(state, PerfExportHudAction::CancelExport);
        assert_eq!(
            app.workspace().perf_export_hud.export_progress,
            ExportProgressState::Idle
        );
        assert!(app.workspace().perf_export_hud.emitted_events.is_empty());

        let _ = app.apply_action(state, DawAction::Stop);
    }

    for _ in 0..4 {
        let _ = runtime.frame(0.016);
    }

    {
        let (app, state) = runtime.application_and_state_mut();
        let _ = app
            .execute_control(state, "daw.m4.perf_hud.sample", &json!({}))
            .expect("sample telemetry after stop");
        assert_eq!(app.workspace().perf_export_hud.telemetry.active_voices, 0);
    }

    let _ = std::fs::remove_dir_all(&temp_dir);
}
