use serde_json::json;
use unbound_app::prelude::AppRuntime;
use unbound_daw::app::DawApp;
use unbound_daw::bridge::TransportState;
use unbound_daw::bridge::m3_ops::run_m3_dsp_parity_check;
use unbound_daw::config::LaunchConfig;
use unbound_daw_core::timebase::SampleRate;
use unbound_daw_dsp::mastering_chain::MasteringPresetKind;
use unbound_ui::math::Vec2;

#[test]
fn m3_shell_renders_sampler_mastering_and_preset_browser_panels() {
    let app = DawApp::new(LaunchConfig::default()).expect("daw app");
    let mut runtime = AppRuntime::new(app, Vec2::new(1280.0, 800.0));
    runtime.enable_debug_sanitizers(true);
    let r0 = runtime.frame(0.0);
    assert!(r0.primitives > 0);

    {
        let (app, state) = runtime.application_and_state_mut();
        let summary = app
            .execute_control(
                state,
                "daw.m3.sampler.open",
                &json!({ "mode": "drum_pad_16" }),
            )
            .expect("open sampler matrix");
        assert!(summary.sampler_drawer_active);
        assert_eq!(summary.active_drawer_tab, "sampler_matrix");
        assert_eq!(summary.sampler_mode, "drum_pad_16");
        assert!(summary.sampler_zone_count >= 1);
    }
    let r1 = runtime.frame(0.016);
    assert!(r1.primitives > 0);

    {
        let (app, state) = runtime.application_and_state_mut();
        let summary = app
            .execute_control(
                state,
                "daw.m3.sampler.action",
                &json!({ "action": "trigger_pad", "pad_index": 0 }),
            )
            .expect("trigger pad");
        assert!(summary.sampler_last_triggered_zone.is_some());
    }
    let r2 = runtime.frame(0.016);
    assert!(r2.primitives > 0);

    {
        let (app, state) = runtime.application_and_state_mut();
        let summary = app
            .execute_control(
                state,
                "daw.m3.mastering.open",
                &json!({ "preset": "warm_tape" }),
            )
            .expect("open mastering rack");
        assert!(summary.mastering_drawer_active);
        assert_eq!(summary.active_drawer_tab, "mastering_rack");
        assert_eq!(summary.mastering_preset, "warm_tape");
    }
    let r3 = runtime.frame(0.016);
    assert!(r3.primitives > 0);

    {
        let (app, state) = runtime.application_and_state_mut();
        let summary = app
            .execute_control(
                state,
                "daw.m3.mastering.action",
                &json!({ "action": "set_macro", "slot": 0, "value": 0.78 }),
            )
            .expect("set macro 0");
        assert!((summary.mastering_macro_values[0] - 0.78).abs() < 1e-6);
    }
    let r4 = runtime.frame(0.016);
    assert!(r4.primitives > 0);

    {
        let (app, state) = runtime.application_and_state_mut();
        let summary = app
            .execute_control(state, "daw.m3.presets.open", &json!({}))
            .expect("open preset browser");
        assert!(summary.preset_browser_active);
        assert_eq!(summary.active_drawer_tab, "preset_library");
        assert!(summary.preset_count >= 1);
    }
    let r5 = runtime.frame(0.016);
    assert!(r5.primitives > 0);
}

#[test]
fn m3_dsp_realtime_offline_parity_sampler_and_mastering() {
    let sr = SampleRate::new(48_000).expect("48khz");
    let macros = [0.75, 0.35, 0.62, 0.5, 0.4, 0.8, 0.25, 0.55];
    for preset in [
        MasteringPresetKind::StreamingBalanced,
        MasteringPresetKind::WarmTape,
        MasteringPresetKind::HighDynamicAcoustic,
    ] {
        let report =
            run_m3_dsp_parity_check(sr, preset, true, macros).expect("m3 dsp parity report");
        assert!(
            report.sampler_max_abs_diff <= 1e-6,
            "sampler realtime/offline diff too high: {}",
            report.sampler_max_abs_diff
        );
        assert!(
            report.mastering_max_abs_diff <= 1e-6,
            "mastering realtime/offline diff too high for {preset:?}: {}",
            report.mastering_max_abs_diff
        );
        assert!(
            report.sampler_peak > 0.05,
            "whitebox sampler output must be non-silent, got {}",
            report.sampler_peak
        );
        assert!(
            report.mastering_peak > 0.05,
            "mastering chain output must be non-silent, got {}",
            report.mastering_peak
        );
        assert!(
            report.true_peak_dbtp <= 0.0,
            "mastering true peak exceeded 0 dBTP: {}",
            report.true_peak_dbtp
        );
    }
}

#[test]
fn m3_core_undo_redo_and_preset_load_cycle() {
    let app = DawApp::new(LaunchConfig::default()).expect("daw app");
    let mut runtime = AppRuntime::new(app, Vec2::new(1280.0, 800.0));
    let _ = runtime.frame(0.0);

    let (app, state) = runtime.application_and_state_mut();
    let _ = app
        .execute_control(
            state,
            "daw.m3.mastering.action",
            &json!({ "action": "apply_preset", "preset": "warm_tape" }),
        )
        .expect("apply warm tape preset");
    let _ = app
        .execute_control(
            state,
            "daw.m3.mastering.action",
            &json!({ "action": "undo" }),
        )
        .expect("undo m3");
    let _ = app
        .execute_control(
            state,
            "daw.m3.mastering.action",
            &json!({ "action": "redo" }),
        )
        .expect("redo m3");

    let first_preset_id = app
        .workspace()
        .preset_browser
        .catalog
        .list_all()
        .first()
        .expect("builtin preset")
        .id
        .as_str()
        .to_string();
    let summary = app
        .execute_control(
            state,
            "daw.m3.presets.load",
            &json!({ "preset_id": first_preset_id }),
        )
        .expect("load builtin preset");
    assert_eq!(
        summary.active_preset_id.as_deref(),
        Some(first_preset_id.as_str())
    );
    assert!(
        app.workspace()
            .preset_browser
            .status_message
            .contains("已载入预设")
    );
}

#[test]
fn m3_shell_play_trigger_and_wav_export_non_silent() {
    let export_dir =
        std::env::temp_dir().join(format!("unbound-daw-m3-wire-test-{}", std::process::id()));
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
                &json!({ "file_name": "m3-wire-check.wav" }),
            )
            .expect("export wav");
        let peak_dbfs = summary.export_peak_dbfs.expect("export peak dbfs");
        assert!(
            peak_dbfs > -50.0,
            "exported M3 audio must be non-silent (> -50 dBFS), got {peak_dbfs:.2}"
        );
    }
    let _ = std::fs::remove_dir_all(&export_dir);
}

#[test]
fn m3_warmup_and_invalidate_redlines_preserved() {
    let main_src = include_str!("../../src/main.rs");
    assert!(main_src.contains(".with_desktop_startup_warmup(false)"));
    assert!(main_src.contains("runtime.invalidate()"));
    let chrome_src = include_str!("../../src/views/layout/chrome.rs");
    assert!(chrome_src.contains("采样矩阵"));
    assert!(chrome_src.contains("母带链路"));
    assert!(chrome_src.contains("预设库"));
}
