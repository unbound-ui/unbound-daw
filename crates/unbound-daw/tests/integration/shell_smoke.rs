use std::fs;
use std::time::{SystemTime, UNIX_EPOCH};

use unbound_app::prelude::{AppEvent, AppKey, AppRuntime, Modifiers};
use unbound_app::testing::{KeyboardA11yHarness, OffscreenTestHarness};
use unbound_daw::app::DawApp;
use unbound_daw::bridge::{EngineStatus, ExportState, TransportState, UiEngineCommand};
use unbound_daw::config::{
    AudioOutputMode, ConfigError, LaunchConfig, parse_launch_config, parse_launch_config_with_env,
    resolve_audio_backend, resolve_theme,
};
use unbound_daw::views::{
    DawAction, KEY_BPM_UP_BTN, KEY_EXPORT_BTN, KEY_PLAY_BTN, KEY_STATUS_BAR, KEY_STOP_BTN,
    KEY_UNDO_BTN, KEY_WORKSPACE_ROW,
};
use unbound_daw_dsp::{analyze_stereo_slices_detailed, read_wav_stereo};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::ThemeKind;

fn unique_temp_dir(tag: &str) -> std::path::PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    std::env::temp_dir().join(format!("unbound-daw-{tag}-{}-{nanos}", std::process::id()))
}

#[test]
fn theme_config_validates_strictly_and_defaults_to_dark() {
    assert_eq!(resolve_theme(None), Ok(ThemeKind::Dark));
    assert_eq!(resolve_theme(Some("")), Ok(ThemeKind::Dark));
    assert_eq!(resolve_theme(Some("dark")), Ok(ThemeKind::Dark));
    assert_eq!(resolve_theme(Some("light")), Ok(ThemeKind::Light));
    assert_eq!(
        resolve_theme(Some("sepia")),
        Err(ConfigError::InvalidTheme("sepia".to_string()))
    );

    let cfg = parse_launch_config(
        [
            "unbound-daw",
            "--export-dir",
            "/tmp/daw-out",
            "--theme",
            "light",
            "--width",
            "1024",
            "--height=720",
            "--mcp-stdio",
        ],
        Some("dark"),
    )
    .expect("valid args");
    assert_eq!(cfg.theme, ThemeKind::Light);
    assert_eq!(cfg.export_dir, std::path::PathBuf::from("/tmp/daw-out"));
    assert_eq!(cfg.window_width, 1024);
    assert_eq!(cfg.window_height, 720);
    assert!(cfg.mcp_stdio);
    assert_eq!(cfg.audio_output, AudioOutputMode::Auto);

    let headless_cfg =
        parse_launch_config(["unbound-daw", "--headless-check"], None).expect("headless args");
    assert_eq!(headless_cfg.audio_output, AudioOutputMode::NullManual);

    let env_cfg = parse_launch_config_with_env(["unbound-daw"], None, Some("hardware"))
        .expect("env audio backend");
    assert_eq!(env_cfg.audio_output, AudioOutputMode::Hardware);

    let cli_override_cfg = parse_launch_config_with_env(
        ["unbound-daw", "--audio-backend=null"],
        None,
        Some("hardware"),
    )
    .expect("cli overrides env");
    assert_eq!(cli_override_cfg.audio_output, AudioOutputMode::NullManual);

    assert_eq!(
        resolve_audio_backend(Some("alsa")),
        Err(ConfigError::InvalidAudioBackend("alsa".to_string()))
    );
}

#[test]
fn headless_cold_start_playback_meters_and_export_wav() {
    let export_dir = unique_temp_dir("smoke-export");
    let config = LaunchConfig {
        theme: ThemeKind::Dark,
        export_dir: export_dir.clone(),
        ..LaunchConfig::default()
    };
    let app = DawApp::new(config).expect("init daw app");
    let mut runtime = AppRuntime::new(app, Vec2::new(1280.0, 800.0));
    runtime.set_theme(ThemeKind::Dark);
    runtime.enable_debug_sanitizers(true);

    let report = runtime.frame(0.0);
    assert!(report.primitives > 0);
    assert_eq!(runtime.state().snapshot.transport, TransportState::Stopped);
    assert_eq!(runtime.state().snapshot.playhead_tick, 0);
    assert_eq!(runtime.state().snapshot.tracks.len(), 5);

    let play_rect = runtime
        .widget_rect(KEY_PLAY_BTN)
        .expect("play button mounted");
    assert!(play_rect.size.x > 0.0 && play_rect.size.y > 0.0);

    let _ = runtime.dispatch(AppEvent::Key {
        key: AppKey::Space,
        pressed: true,
        modifiers: Modifiers::default(),
    });
    let _ = runtime.frame(1.0 / 60.0);
    assert_eq!(runtime.state().snapshot.transport, TransportState::Playing);

    for _ in 0..15 {
        let _ = runtime.dispatch(AppEvent::Tick { dt: 1.0 / 30.0 });
        let _ = runtime.frame(1.0 / 30.0);
    }
    assert!(runtime.state().snapshot.playhead_tick > 0);
    assert!(runtime.state().snapshot.meters.left_peak > 0.0);
    assert!(runtime.state().snapshot.meters.right_peak > 0.0);

    let (app_ref, state_ref) = runtime.application_and_state_mut();
    let inspect = app_ref.inspect_summary(state_ref);
    assert!(inspect.track_meter_count >= 5);
    assert!(inspect.bus_meter_count >= 3);

    app_ref
        .dispatch_bridge(state_ref, UiEngineCommand::SeekTick(1920))
        .expect("seek tick");
    assert!(state_ref.snapshot.playhead_tick >= 1920);

    let _ = runtime.dispatch(AppEvent::Key {
        key: AppKey::Space,
        pressed: true,
        modifiers: Modifiers::default(),
    });
    let _ = runtime.frame(1.0 / 60.0);
    assert_eq!(runtime.state().snapshot.transport, TransportState::Stopped);

    let (app_ref, state_ref) = runtime.application_and_state_mut();
    app_ref
        .dispatch_bridge(
            state_ref,
            UiEngineCommand::LiveNoteOn {
                track_index: 2,
                pitch: 64,
                velocity: 112,
            },
        )
        .expect("live note on");
    let _ = runtime.dispatch(AppEvent::Tick { dt: 1.0 / 30.0 });
    let _ = runtime.frame(1.0 / 30.0);
    assert!(runtime.state().snapshot.meters.left_peak > 0.0);

    let (app_ref, state_ref) = runtime.application_and_state_mut();
    app_ref
        .dispatch_bridge(
            state_ref,
            UiEngineCommand::LiveNoteOff {
                track_index: 2,
                pitch: 64,
            },
        )
        .expect("live note off");

    let (app_ref, state_ref) = runtime.application_and_state_mut();
    let _ = app_ref.apply_action(state_ref, DawAction::ExportWav);
    let _ = runtime.frame(1.0 / 60.0);

    match &runtime.state().snapshot.export_state {
        ExportState::Completed { path, bytes } => {
            assert!(*bytes > 44);
            let raw = fs::read(path).expect("read exported wav");
            assert_eq!(&raw[0..4], b"RIFF");
            assert_eq!(&raw[8..12], b"WAVE");
            assert_eq!(raw.len() as u64, *bytes);

            let (sr, left, right) = read_wav_stereo(path).expect("decode exported wav");
            let detailed = analyze_stereo_slices_detailed(&left, &right, sr);
            assert!(
                detailed.core.peak_abs > 0.01,
                "exported wav must be non-silent"
            );
            assert_eq!(detailed.core.nan_inf_count, 0);
            assert_eq!(detailed.core.clip_sample_count, 0);
            assert!(detailed.integrated_lufs.is_finite());
            assert!(detailed.true_peak_dbtp <= 0.0);
        }
        other => panic!("expected completed wav export, got {other:?}"),
    }

    let _ = fs::remove_dir_all(&export_dir);
}

#[test]
fn keyboard_a11y_focus_and_shortcuts_work() {
    let export_dir = unique_temp_dir("a11y");
    let config = LaunchConfig {
        theme: ThemeKind::Dark,
        export_dir: export_dir.clone(),
        ..LaunchConfig::default()
    };
    let app = DawApp::new(config).expect("init daw app");
    let mut harness = KeyboardA11yHarness::new(app, 1280, 800);
    let _ = harness.settle_frame();

    let _ = harness.tab();
    let _ = harness.tab();
    let _ = harness.settle_frame();

    let _ = harness.click_node(KEY_PLAY_BTN);
    let _ = harness.settle_frame();
    assert_eq!(harness.state().snapshot.transport, TransportState::Playing);

    let _ = harness.click_node(KEY_STOP_BTN);
    let _ = harness.settle_frame();
    assert_eq!(harness.state().snapshot.transport, TransportState::Stopped);
    assert_eq!(harness.state().snapshot.playhead_tick, 0);

    let initial_bpm = harness.state().snapshot.bpm_milli;
    let _ = harness.click_node(KEY_BPM_UP_BTN);
    let _ = harness.settle_frame();
    assert_eq!(harness.state().snapshot.bpm_milli, initial_bpm + 5_000);

    let _ = harness.click_node(KEY_UNDO_BTN);
    let _ = harness.settle_frame();
    assert_eq!(harness.state().snapshot.bpm_milli, initial_bpm);

    let _ = harness.click_node(KEY_EXPORT_BTN);
    let _ = harness.settle_frame();
    assert!(matches!(
        harness.state().snapshot.export_state,
        ExportState::Completed { bytes, .. } if bytes > 44
    ));

    let _ = fs::remove_dir_all(&export_dir);
}

#[test]
fn offline_engine_status_keeps_zero_layout_jitter() {
    let app = DawApp::new(LaunchConfig::default()).expect("init daw app");
    let mut runtime = AppRuntime::new(app, Vec2::new(1280.0, 800.0));
    let _ = runtime.frame(0.0);

    let status_rect_ready = runtime
        .widget_rect(KEY_STATUS_BAR)
        .expect("status bar mounted");
    let workspace_rect_ready = runtime
        .widget_rect(KEY_WORKSPACE_ROW)
        .expect("workspace row mounted");

    let (app_ref, state_ref) = runtime.application_and_state_mut();
    app_ref
        .dispatch_bridge(state_ref, UiEngineCommand::SetOffline(true))
        .expect("set offline");
    let _ = runtime.frame(1.0 / 60.0);
    assert_eq!(runtime.state().snapshot.status, EngineStatus::Offline);

    let status_rect_offline = runtime
        .widget_rect(KEY_STATUS_BAR)
        .expect("status bar mounted offline");
    let workspace_rect_offline = runtime
        .widget_rect(KEY_WORKSPACE_ROW)
        .expect("workspace row mounted offline");

    assert!((status_rect_ready.origin.y - status_rect_offline.origin.y).abs() < 0.5);
    assert!((status_rect_ready.size.y - status_rect_offline.size.y).abs() < 0.5);
    assert!((workspace_rect_ready.size.y - workspace_rect_offline.size.y).abs() < 0.5);
}

#[test]
fn offscreen_render_smoke_when_gpu_available() {
    let app = DawApp::new(LaunchConfig::default()).expect("init daw app");
    let Ok(mut harness) = OffscreenTestHarness::try_new(app, 1280, 800) else {
        return;
    };
    let dark_img = harness.render_frame(0.0).expect("render dark frame");
    let full_rect = Rect::new(0.0, 0.0, 1280.0, 800.0);
    assert!(!dark_img.region_is_uniform(full_rect));

    harness.runtime_mut().set_theme(ThemeKind::Light);
    let light_img = harness
        .render_frame(1.0 / 60.0)
        .expect("render light frame");
    assert!(light_img.diff_region_ratio(&dark_img, full_rect, 4) > 0.01);
}
