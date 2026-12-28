use serde_json::json;
use unbound_app::prelude::AppRuntime;
use unbound_daw::app::DawApp;
use unbound_daw::bridge::TransportState;
use unbound_daw::config::LaunchConfig;
use unbound_ui::math::Vec2;

#[test]
fn m2_shell_renders_piano_roll_expr_and_timeline_elastic_panels() {
    let app = DawApp::new(LaunchConfig::default()).expect("daw app");
    let mut runtime = AppRuntime::new(app, Vec2::new(1280.0, 800.0));
    runtime.enable_debug_sanitizers(true);
    let r0 = runtime.frame(0.0);
    assert!(r0.primitives > 0);

    {
        let (app, state) = runtime.application_and_state_mut();
        let summary = app
            .execute_control(state, "daw.m2.expr.open", &json!({ "lane": "mod_wheel" }))
            .expect("open expr");
        assert!(summary.expr_drawer_active);
        assert_eq!(summary.active_drawer_tab, "midi_expr");
        assert_eq!(summary.expr_active_lane, "mod_wheel");
        assert!(summary.group_bus_count >= 1);
    }
    let r1 = runtime.frame(0.016);
    assert!(r1.primitives > 0);

    {
        let (app, state) = runtime.application_and_state_mut();
        let summary = app
            .execute_control(
                state,
                "daw.m2.expr.action",
                &json!({ "action": "apply_humanize" }),
            )
            .expect("humanize");
        assert!(summary.expr_drawer_active);
        assert!(summary.expr_last_status.is_some());
    }
    let r2 = runtime.frame(0.016);
    assert!(r2.primitives > 0);

    {
        let (app, state) = runtime.application_and_state_mut();
        let summary = app
            .execute_control(
                state,
                "daw.m2.elastic.open",
                &json!({ "seed_demo_if_empty": true }),
            )
            .expect("open elastic");
        assert!(summary.elastic_drawer_active);
        assert_eq!(summary.active_drawer_tab, "timeline_elastic");
        assert!(summary.audio_clip_count >= 1);
        assert!(summary.waveform_cache_count >= 1);
    }
    let r3 = runtime.frame(0.016);
    assert!(r3.primitives > 0);

    {
        let (app, state) = runtime.application_and_state_mut();
        let summary = app
            .execute_control(
                state,
                "daw.m2.elastic.action",
                &json!({ "action": "cycle_fade_curve" }),
            )
            .expect("cycle fade curve");
        assert!(summary.elastic_drawer_active);
        assert!(!summary.elastic_last_status.is_empty());
    }
    let r4 = runtime.frame(0.016);
    assert!(r4.primitives > 0);
}

#[test]
fn m2_shell_play_trigger_and_wav_export_non_silent() {
    let export_dir =
        std::env::temp_dir().join(format!("unbound-daw-m2-wire-test-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&export_dir);
    let cfg = LaunchConfig {
        export_dir: export_dir.clone(),
        ..Default::default()
    };

    let app = DawApp::new(cfg).expect("daw app");
    let mut runtime = AppRuntime::new(app, Vec2::new(1280.0, 800.0));
    let _ = runtime.frame(0.0);

    {
        let (app, state) = runtime.application_and_state_mut();
        let summary = app
            .execute_control(state, "daw.transport.play", &json!({}))
            .expect("play");
        assert_eq!(summary.transport, TransportState::Playing);
    }
    for _ in 0..8 {
        let _ = runtime.frame(0.05);
    }
    {
        let (app, state) = runtime.application_and_state_mut();
        let summary = app
            .execute_control(
                state,
                "daw.export.wav",
                &json!({ "file_name": "m2-wire-check.wav" }),
            )
            .expect("export wav");
        let peak_dbfs = summary.export_peak_dbfs.expect("export peak dbfs");
        assert!(
            peak_dbfs > -50.0,
            "exported M2 audio must be non-silent (> -50 dBFS), got {peak_dbfs:.2}"
        );
    }
    let _ = std::fs::remove_dir_all(&export_dir);
}
