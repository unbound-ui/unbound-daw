use serde_json::json;
use unbound_app::prelude::{AppEvent, AppRuntime, DirtyFlags, ui_key};
use unbound_daw::app::DawApp;
use unbound_daw::config::LaunchConfig;
use unbound_daw::views::viewmodel::WorkspaceAction;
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
