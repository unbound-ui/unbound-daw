use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::json;
use unbound_app::prelude::{
    AppContext, AppEvent, AppRuntime, Application, DirtyFlags, EventOutcome, ViewBuilder,
};
use unbound_daw::bridge::audio_backend::hardware_prefs::{
    CTL_HARDWARE_PREFS_GET, CTL_HARDWARE_PREFS_REFRESH, CTL_HARDWARE_PREFS_RESET,
    CTL_HARDWARE_PREFS_SAVE, CTL_HARDWARE_PREFS_SET_BUFFER_FRAMES, CTL_HARDWARE_PREFS_SET_INPUT,
    CTL_HARDWARE_PREFS_SET_MIDI_PORT, CTL_HARDWARE_PREFS_SET_OUTPUT,
    CTL_HARDWARE_PREFS_SET_SAMPLE_RATE, CTL_HARDWARE_PREFS_TRIGGER_TONE, HardwarePrefsBridge,
    hardware_prefs_control_commands,
};
use unbound_daw::views::hardware_prefs::{
    HardwarePrefsViewAction, HardwarePrefsViewState, HardwarePrefsViewportMetrics, UI_COPY_CATALOG,
    build_hardware_prefs_view,
};
use unbound_daw_audio::hardware_prefs::{
    AudioBackendDriverKind, AudioDeviceDescriptor, AudioDeviceDirection, TransportStateSnapshot,
    VirtualAudioDeviceEnumerator,
};
use unbound_daw_audio::midi_ports::DEFAULT_VIRTUAL_MIDI_PORT_ID;
use unbound_ui::math::Vec2;
use unbound_ui::theme::ThemeKind;

fn unique_config_path(tag: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    std::env::temp_dir()
        .join(format!(
            "unbound_daw_ui_m8_{tag}_{}_{nanos}",
            std::process::id()
        ))
        .join("hardware_prefs.json")
}

struct HardwarePrefsIntegrationApp {
    state: HardwarePrefsViewState,
    metrics: HardwarePrefsViewportMetrics,
}

impl Application for HardwarePrefsIntegrationApp {
    type State = HardwarePrefsViewState;

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {
        self.state.clone()
    }

    fn reduce(
        &mut self,
        state: &mut Self::State,
        event: AppEvent,
        ctx: &mut AppContext,
    ) -> EventOutcome {
        if let Some(action) = event.action::<HardwarePrefsViewAction>(ctx) {
            let _ = state.apply_action(action);
            return EventOutcome::new(DirtyFlags::ALL);
        }
        EventOutcome::new(DirtyFlags::NONE)
    }

    fn view(&mut self, state: &Self::State, builder: &mut ViewBuilder<'_>) {
        build_hardware_prefs_view(state, self.metrics, builder);
    }
}

#[test]
fn ctl_commands_cover_query_switch_rollback_midi_tone_save_and_reset() {
    let specs = hardware_prefs_control_commands();
    assert_eq!(specs.len(), 10);
    assert!(specs.iter().any(|c| c.name == CTL_HARDWARE_PREFS_GET));
    assert!(
        specs
            .iter()
            .any(|c| c.name == CTL_HARDWARE_PREFS_TRIGGER_TONE)
    );

    let path = unique_config_path("ctl_flow");
    let mut enumerator = VirtualAudioDeviceEnumerator::new();
    enumerator.add_device(AudioDeviceDescriptor {
        device_id: "virtual:faulty-out".to_owned(),
        name: "模拟异常声卡输出".to_owned(),
        direction: AudioDeviceDirection::Output,
        backend_kind: AudioBackendDriverKind::VirtualLoopback,
        is_default: false,
        channels: 2,
        supported_sample_rates: vec![44_100, 48_000],
        extra_latency_frames: 32,
    });
    enumerator.inject_switch_failure("virtual:faulty-out", "simulated hardware failure");

    let mut bridge = HardwarePrefsBridge::with_enumerator(enumerator, Some(path.clone()))
        .expect("init bridge with virtual enumerator");
    let transport = TransportStateSnapshot {
        playing: true,
        loop_enabled: false,
        playhead_frame: 96_000,
    };

    let initial = bridge
        .execute_control_command(CTL_HARDWARE_PREFS_GET, &json!({}), transport, 100)
        .expect("ctl get");
    assert_eq!(initial["audio"]["sample_rate_hz"], 48_000);
    assert_eq!(initial["audio"]["buffer_frames"], 256);

    let refreshed = bridge
        .execute_control_command(CTL_HARDWARE_PREFS_REFRESH, &json!({}), transport, 110)
        .expect("ctl refresh");
    assert!(
        !refreshed["inventory"]["outputs"]
            .as_array()
            .expect("outputs array")
            .is_empty()
    );

    let switched = bridge
        .execute_control_command(
            CTL_HARDWARE_PREFS_SET_OUTPUT,
            &json!({ "device_id": "virtual:studio-monitor-1" }),
            transport,
            120,
        )
        .expect("ctl switch output");
    assert_eq!(
        switched["audio"]["output_device_id"],
        "virtual:studio-monitor-1"
    );

    let err = bridge
        .execute_control_command(
            CTL_HARDWARE_PREFS_SET_OUTPUT,
            &json!({ "device_id": "virtual:faulty-out" }),
            transport,
            130,
        )
        .expect_err("faulty output must fail and roll back");
    assert!(err.to_string().contains("rolled back"));

    let after_rollback = bridge
        .execute_control_command(CTL_HARDWARE_PREFS_GET, &json!({}), transport, 140)
        .expect("ctl get after rollback");
    assert_eq!(
        after_rollback["audio"]["output_device_id"],
        "virtual:studio-monitor-1"
    );
    assert_eq!(after_rollback["transport"]["playing"], true);
    assert_eq!(
        after_rollback["last_rollback"]["restored_device_id"],
        "virtual:studio-monitor-1"
    );

    let sr_updated = bridge
        .execute_control_command(
            CTL_HARDWARE_PREFS_SET_SAMPLE_RATE,
            &json!({ "sample_rate_hz": 96_000 }),
            transport,
            150,
        )
        .expect("ctl set 96k");
    assert_eq!(sr_updated["audio"]["sample_rate_hz"], 96_000);

    let buf_updated = bridge
        .execute_control_command(
            CTL_HARDWARE_PREFS_SET_BUFFER_FRAMES,
            &json!({ "buffer_frames": 512 }),
            transport,
            160,
        )
        .expect("ctl set 512 frames");
    assert_eq!(buf_updated["audio"]["buffer_frames"], 512);

    let input_cleared = bridge
        .execute_control_command(
            CTL_HARDWARE_PREFS_SET_INPUT,
            &json!({ "device_id": null }),
            transport,
            170,
        )
        .expect("ctl clear input");
    assert!(input_cleared["audio"]["input_device_id"].is_null());

    let midi_off = bridge
        .execute_control_command(
            CTL_HARDWARE_PREFS_SET_MIDI_PORT,
            &json!({ "port_id": DEFAULT_VIRTUAL_MIDI_PORT_ID, "enabled": false }),
            transport,
            180,
        )
        .expect("ctl disable midi port");
    assert_eq!(midi_off["midi_ports"][0]["enabled"], false);

    let tone = bridge
        .execute_control_command(
            CTL_HARDWARE_PREFS_TRIGGER_TONE,
            &json!({ "duration_ms": 220 }),
            transport,
            190,
        )
        .expect("ctl trigger calibration tone");
    assert_eq!(tone["measurement"]["non_silent"], true);
    let freq = tone["measurement"]["estimated_freq_hz"]
        .as_f64()
        .expect("freq f64");
    assert!((freq - 440.0).abs() < 3.0);

    let saved = bridge
        .execute_control_command(CTL_HARDWARE_PREFS_SAVE, &json!({}), transport, 200)
        .expect("ctl save");
    assert_eq!(saved["saved"], true);
    assert!(path.exists());

    let reloaded = HardwarePrefsBridge::new_virtual(Some(path.clone())).expect("reload bridge");
    assert_eq!(
        reloaded.snapshot(210).config.audio.sample_rate.as_hz(),
        96_000
    );
    assert_eq!(
        reloaded
            .snapshot(210)
            .config
            .audio
            .buffer_frames
            .as_frames(),
        512
    );

    let reset = bridge
        .execute_control_command(CTL_HARDWARE_PREFS_RESET, &json!({}), transport, 220)
        .expect("ctl reset");
    assert_eq!(reset["audio"]["sample_rate_hz"], 48_000);
    assert_eq!(reset["audio"]["buffer_frames"], 256);

    if let Some(parent) = path.parent() {
        let _ = fs::remove_dir_all(parent);
    }
}

#[test]
fn bridge_snapshot_renders_in_dark_and_light_for_standard_and_narrow_viewports() {
    let mut bridge = HardwarePrefsBridge::new_virtual(None).expect("init virtual bridge");
    let _ = bridge
        .manager_mut()
        .trigger_and_measure_calibration_tone(Some(200));
    let snap = bridge.snapshot(500);

    for theme in [ThemeKind::Dark, ThemeKind::Light] {
        for (w, h) in [(1280.0_f32, 800.0_f32), (1024.0, 720.0)] {
            let state = HardwarePrefsViewState::from_snapshot(theme, snap.clone());
            let metrics = HardwarePrefsViewportMetrics::from_viewport(w, h, 1.5);
            let app = HardwarePrefsIntegrationApp { state, metrics };
            let _runtime = AppRuntime::new(app, Vec2::new(w, h));
        }
    }
    assert!(!UI_COPY_CATALOG.is_empty());
}
