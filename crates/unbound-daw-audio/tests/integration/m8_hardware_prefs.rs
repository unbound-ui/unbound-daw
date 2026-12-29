use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use assert_no_alloc::assert_no_alloc;
use unbound_daw_audio::hardware_prefs::{
    AudioBackendDriverKind, AudioDeviceDescriptor, AudioDeviceDirection, CALIBRATION_TONE_FREQ_HZ,
    CALIBRATION_TONE_LEVEL_DBFS, CalibrationToneGenerator, DEFAULT_VIRTUAL_INPUT_DEVICE_ID,
    DEFAULT_VIRTUAL_OUTPUT_DEVICE_ID, HardwareBufferFrames, HardwarePrefsConfig,
    HardwarePrefsError, HardwarePrefsManager, HardwareSampleRate, MIDI_ACTIVITY_HOLD_MS,
    OverloadRiskLevel, RecoveryNotice, TransportStateSnapshot, VirtualAudioDeviceEnumerator,
    compute_latency_breakdown, decode_prefs_json, encode_prefs_json, load_prefs_or_recover,
    measure_calibration_tone, save_prefs_atomic,
};
use unbound_daw_audio::midi_ports::DEFAULT_VIRTUAL_MIDI_PORT_ID;

fn unique_temp_path(tag: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    std::env::temp_dir()
        .join(format!(
            "unbound_daw_m8_{tag}_{}_{nanos}",
            std::process::id()
        ))
        .join("hardware_prefs.json")
}

#[test]
fn sample_rate_and_buffer_boundary_validation_and_latency_math() {
    for rate in HardwareSampleRate::ALL {
        assert_eq!(HardwareSampleRate::from_hz(rate.as_hz()), Ok(rate));
        assert_eq!(rate.to_sample_rate().get(), rate.as_hz());
    }
    for invalid_hz in [0, 8_000, 22_050, 32_000, 44_099, 48_001, 88_200, 192_000] {
        assert_eq!(
            HardwareSampleRate::from_hz(invalid_hz),
            Err(HardwarePrefsError::UnsupportedSampleRate(invalid_hz))
        );
    }

    for frames in HardwareBufferFrames::ALL {
        assert_eq!(
            HardwareBufferFrames::from_frames(frames.as_frames()),
            Ok(frames)
        );
    }
    for invalid_frames in [0, 16, 32, 63, 65, 192, 384, 4096] {
        assert_eq!(
            HardwareBufferFrames::from_frames(invalid_frames),
            Err(HardwarePrefsError::UnsupportedBufferFrames(invalid_frames))
        );
    }

    let low_buf_96k = compute_latency_breakdown(
        HardwareSampleRate::Hz96000,
        HardwareBufferFrames::Frames64,
        16,
        16,
    );
    assert_eq!(low_buf_96k.overload_risk, OverloadRiskLevel::High);
    assert!(low_buf_96k.callback_budget_ms < 1.0);
    assert!(
        (low_buf_96k.round_trip_ms - (low_buf_96k.input_ms + low_buf_96k.output_ms)).abs() < 1e-9
    );
    assert_eq!(low_buf_96k.suggested_min_buffer_frames, 256);

    let balanced_48k = compute_latency_breakdown(
        HardwareSampleRate::Hz48000,
        HardwareBufferFrames::Frames256,
        32,
        32,
    );
    assert_eq!(balanced_48k.overload_risk, OverloadRiskLevel::Low);
    assert!((balanced_48k.callback_budget_ms - (256.0 / 48.0)).abs() < 1e-6);
    assert!((balanced_48k.input_ms - (288.0 / 48.0)).abs() < 1e-6);
    assert!((balanced_48k.output_ms - (288.0 / 48.0)).abs() < 1e-6);
    assert!((balanced_48k.round_trip_ms - 12.0).abs() < 1e-6);

    let elevated_44k = compute_latency_breakdown(
        HardwareSampleRate::Hz44100,
        HardwareBufferFrames::Frames128,
        32,
        32,
    );
    assert_eq!(elevated_44k.overload_risk, OverloadRiskLevel::Elevated);
    assert_eq!(elevated_44k.suggested_min_buffer_frames, 256);
}

#[test]
fn hot_switch_and_deterministic_rollback_preserve_transport_state() {
    let mut enumerator = VirtualAudioDeviceEnumerator::new();
    enumerator.add_device(AudioDeviceDescriptor {
        device_id: "virtual:broken-out".to_owned(),
        name: "故障测试输出设备".to_owned(),
        direction: AudioDeviceDirection::Output,
        backend_kind: AudioBackendDriverKind::VirtualLoopback,
        is_default: false,
        channels: 2,
        supported_sample_rates: vec![44_100, 48_000],
        extra_latency_frames: 32,
    });
    enumerator.inject_switch_failure("virtual:broken-out", "exclusive device busy");

    let mut manager = HardwarePrefsManager::with_enumerator(enumerator, None)
        .expect("init virtual hardware prefs manager");
    assert_eq!(
        manager.config().audio.output_device_id,
        DEFAULT_VIRTUAL_OUTPUT_DEVICE_ID
    );

    let playing_transport = TransportStateSnapshot {
        playing: true,
        loop_enabled: true,
        playhead_frame: 144_000,
    };

    manager
        .switch_output_device("virtual:studio-monitor-1", playing_transport)
        .expect("switch to valid virtual studio monitor");
    assert_eq!(
        manager.config().audio.output_device_id,
        "virtual:studio-monitor-1"
    );
    assert_eq!(manager.transport_state(), playing_transport);

    let err = manager
        .switch_output_device("virtual:broken-out", playing_transport)
        .expect_err("broken device switch must fail and roll back");
    match err {
        HardwarePrefsError::DeviceSwitchRolledBack {
            attempted_device_id,
            restored_device_id,
            ..
        } => {
            assert_eq!(attempted_device_id, "virtual:broken-out");
            assert_eq!(restored_device_id, "virtual:studio-monitor-1");
        }
        other => panic!("unexpected error variant: {other:?}"),
    }

    assert_eq!(
        manager.config().audio.output_device_id,
        "virtual:studio-monitor-1"
    );
    assert_eq!(manager.transport_state(), playing_transport);
    let snap = manager.snapshot(100);
    let rollback = snap.last_rollback.expect("rollback record populated");
    assert_eq!(rollback.attempted_device_id, "virtual:broken-out");
    assert_eq!(rollback.restored_device_id, "virtual:studio-monitor-1");
    assert_eq!(rollback.transport_preserved, playing_transport);

    manager
        .switch_input_device(Some("virtual:mic-preamp-1"), playing_transport)
        .expect("switch input device");
    assert_eq!(
        manager.config().audio.input_device_id.as_deref(),
        Some("virtual:mic-preamp-1")
    );
    let in_err = manager
        .switch_input_device(Some("virtual:nonexistent-in"), playing_transport)
        .expect_err("missing input device rolls back");
    assert!(matches!(
        in_err,
        HardwarePrefsError::DeviceSwitchRolledBack { .. }
    ));
    assert_eq!(
        manager.config().audio.input_device_id.as_deref(),
        Some("virtual:mic-preamp-1")
    );
}

#[test]
fn midi_port_toggle_persistence_and_realtime_activity_indicator() {
    let mut manager = HardwarePrefsManager::new_virtual(None).expect("init virtual manager");
    manager
        .midi_registry_mut()
        .register_virtual_port("virtual:controller-2", "虚拟主键盘控制器")
        .expect("register second virtual midi port");

    let initial = manager.snapshot(1_000).midi_ports;
    assert_eq!(initial.len(), 2);
    assert!(
        initial
            .iter()
            .any(|p| p.port_id == DEFAULT_VIRTUAL_MIDI_PORT_ID && p.enabled)
    );
    assert!(
        initial
            .iter()
            .any(|p| p.port_id == "virtual:controller-2" && !p.enabled)
    );

    assert!(
        !manager
            .record_midi_activity("virtual:controller-2", 2_000)
            .expect("disabled port ignores activity")
    );

    manager
        .set_midi_port_enabled("virtual:controller-2", true)
        .expect("enable controller-2");
    assert!(
        manager
            .record_midi_activity("virtual:controller-2", 2_100)
            .expect("enabled port records activity")
    );

    let active_snap = manager.snapshot(2_500);
    let port = active_snap
        .midi_ports
        .iter()
        .find(|p| p.port_id == "virtual:controller-2")
        .expect("controller-2 present");
    assert!(port.enabled);
    assert!(port.active_recently);
    assert_eq!(port.message_count, 1);

    let stale_snap = manager.snapshot(2_100 + MIDI_ACTIVITY_HOLD_MS + 10);
    let stale_port = stale_snap
        .midi_ports
        .iter()
        .find(|p| p.port_id == "virtual:controller-2")
        .expect("controller-2 present");
    assert!(!stale_port.active_recently);

    manager
        .set_midi_port_enabled("virtual:controller-2", false)
        .expect("disable controller-2");
    assert!(
        !manager
            .midi_registry()
            .is_port_enabled("virtual:controller-2")
    );
}

#[test]
fn calibration_tone_generates_440hz_minus_12dbfs_zero_alloc_on_audio_thread() {
    let sample_rate = 48_000_u32;
    let mut tone_gen = CalibrationToneGenerator::new(sample_rate);
    tone_gen.trigger(sample_rate, 300);
    assert!(tone_gen.is_active());

    let mut left = vec![0.0_f32; 256];
    let mut right = vec![0.0_f32; 256];
    let mut full_left = Vec::with_capacity(14_400);

    while tone_gen.is_active() {
        let produced = assert_no_alloc(|| tone_gen.render_stereo_block(&mut left, &mut right));
        for idx in 0..produced {
            assert!((left[idx] - right[idx]).abs() < 1e-6);
            full_left.push(left[idx]);
        }
    }

    assert!(!tone_gen.is_active());
    assert!(full_left.len() >= 14_000);
    assert!(full_left[0].abs() < 1e-4);
    assert!(full_left[full_left.len() - 1].abs() < 1e-3);

    let steady_slice = &full_left[2_000..12_000];
    let measurement = measure_calibration_tone(steady_slice, sample_rate);
    assert!(measurement.non_silent);
    assert!(
        (measurement.estimated_freq_hz - CALIBRATION_TONE_FREQ_HZ).abs() < 2.0,
        "expected ~440 Hz, got {} Hz",
        measurement.estimated_freq_hz
    );
    assert!(
        (measurement.peak_dbfs - CALIBRATION_TONE_LEVEL_DBFS).abs() < 0.3,
        "expected ~-12 dBFS, got {} dBFS",
        measurement.peak_dbfs
    );

    let mut interleaved = vec![0.0_f32; 512];
    tone_gen.trigger(sample_rate, 100);
    let interleaved_frames =
        assert_no_alloc(|| tone_gen.render_interleaved_stereo(&mut interleaved));
    assert_eq!(interleaved_frames, 256);
    assert!(tone_gen.last_peak_linear() > 0.0);
}

#[test]
fn atomic_persistence_roundtrip_and_corrupt_startup_recovery() {
    let path = unique_temp_path("persistence");
    let missing = load_prefs_or_recover(&path);
    assert_eq!(
        missing.recovery,
        Some(RecoveryNotice::MissingCreatedDefault)
    );
    assert_eq!(missing.config, HardwarePrefsConfig::default());

    let mut custom = HardwarePrefsConfig::default();
    custom.audio.output_device_id = "virtual:studio-monitor-1".to_owned();
    custom.audio.input_device_id = Some(DEFAULT_VIRTUAL_INPUT_DEVICE_ID.to_owned());
    custom.audio.sample_rate = HardwareSampleRate::Hz96000;
    custom.audio.buffer_frames = HardwareBufferFrames::Frames512;
    custom.midi.enabled_port_ids = vec![
        DEFAULT_VIRTUAL_MIDI_PORT_ID.to_owned(),
        "virtual:controller-2".to_owned(),
    ];

    let json = encode_prefs_json(&custom);
    let parsed = decode_prefs_json(&json).expect("decode generated json");
    assert_eq!(parsed, custom);

    save_prefs_atomic(&path, &custom).expect("atomic save succeeds");
    let loaded = load_prefs_or_recover(&path);
    assert!(loaded.recovery.is_none());
    assert_eq!(loaded.config, custom);

    fs::write(&path, "{ corrupt json without closing brace").expect("write corrupt file");
    let recovered = load_prefs_or_recover(&path);
    assert!(matches!(
        recovered.recovery,
        Some(RecoveryNotice::CorruptedResetToDefault { .. })
    ));
    assert_eq!(recovered.config, HardwarePrefsConfig::default());

    fs::write(
        &path,
        r#"{
  "schema_version": 1,
  "backend_kind": "virtual_loopback",
  "output_device_id": "virtual:output-loopback-0",
  "input_device_id": null,
  "sample_rate_hz": 12345,
  "buffer_frames": 256,
  "enabled_midi_ports": []
}"#,
    )
    .expect("write invalid sample rate file");
    let recovered_invalid = load_prefs_or_recover(&path);
    assert!(matches!(
        recovered_invalid.recovery,
        Some(RecoveryNotice::InvalidValuesResetToDefault { .. })
    ));
    assert_eq!(recovered_invalid.config, HardwarePrefsConfig::default());

    if let Some(parent) = path.parent() {
        let _ = fs::remove_dir_all(parent);
    }
}

#[test]
fn system_enumerator_always_exposes_fallback_devices_and_triggers_tone() {
    let mut manager = HardwarePrefsManager::new_system(None).expect("init system manager");
    let inv = manager.refresh_devices().expect("refresh system devices");
    assert!(!inv.outputs.is_empty());
    assert!(!inv.inputs.is_empty());

    let measurement = manager.trigger_and_measure_calibration_tone(Some(250));
    assert!(measurement.non_silent);
    assert!((measurement.estimated_freq_hz - CALIBRATION_TONE_FREQ_HZ).abs() < 3.0);
    assert!((measurement.peak_dbfs - CALIBRATION_TONE_LEVEL_DBFS).abs() < 0.5);
}
