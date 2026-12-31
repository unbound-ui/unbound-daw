use super::{
    AdaptiveBufferController, AdaptiveBufferPolicy, AudioDeviceDescriptor, BufferAdjustmentAction,
    ClockDomain, DeviceRole, HotplugBufferError, HotplugCoordinator, HotplugDebounceConfig,
    HotplugEvent, HotplugEventKind, HotplugState, LatencyProfile, RuntimeAudioMetrics,
    TransportKind, callback_deadline_us, can_transition_state, is_valid_power_of_two_frames,
    next_power_of_two_step, prev_power_of_two_step, round_trip_latency_ms,
};

fn make_device(id: &str, priority: u32, clock: ClockDomain) -> AudioDeviceDescriptor {
    AudioDeviceDescriptor {
        device_id: id.to_owned(),
        display_name: format!("测试设备 {id}"),
        role: DeviceRole::Duplex,
        transport: TransportKind::Usb,
        clock_domain: clock,
        supported_sample_rates_hz: vec![44_100, 48_000, 96_000],
        min_buffer_frames: 64,
        max_buffer_frames: 1_024,
        preferred_buffer_frames: 128,
        input_channels: 2,
        output_channels: 2,
        priority,
        is_default: false,
        is_available: true,
        driver_latency_frames: 32,
    }
}

fn make_metrics(
    timestamp_ms: u64,
    buffer_frames: u32,
    mean_load: f64,
    p99_load: f64,
    xruns: u32,
    is_recording: bool,
) -> RuntimeAudioMetrics {
    RuntimeAudioMetrics {
        timestamp_ms,
        sample_rate_hz: 48_000,
        current_buffer_frames: buffer_frames,
        mean_callback_load: mean_load,
        p99_callback_load: p99_load,
        max_callback_load: p99_load.max(mean_load),
        xrun_count_in_window: xruns,
        clock_drift_ppm: 0.5,
        is_recording,
        is_transport_playing: true,
    }
}

#[test]
fn device_validation_rejects_invalid_configs() {
    let mut empty_id = make_device("d1", 10, ClockDomain::DeviceHardware);
    empty_id.device_id = "   ".to_owned();
    assert_eq!(empty_id.validate(), Err(HotplugBufferError::EmptyDeviceId));

    let mut non_pow2 = make_device("d2", 10, ClockDomain::DeviceHardware);
    non_pow2.preferred_buffer_frames = 192;
    assert_eq!(
        non_pow2.validate(),
        Err(HotplugBufferError::NonPowerOfTwoBuffer { frames: 192 })
    );

    let mut bad_channels = make_device("d3", 10, ClockDomain::Internal);
    bad_channels.role = DeviceRole::OutputOnly;
    bad_channels.input_channels = 2;
    assert_eq!(
        bad_channels.validate(),
        Err(HotplugBufferError::InvalidChannelCount {
            input: 2,
            output: 2
        })
    );

    let valid = make_device("d4", 10, ClockDomain::DeviceHardware);
    assert!(valid.validate().is_ok());
    assert!(valid.supports_sample_rate(48_000));
    assert!(!valid.supports_sample_rate(192_000));
    assert!(valid.supports_buffer_frames(128));
    assert_eq!(valid.snap_buffer_frames(150), 256);
    assert_eq!(valid.snap_buffer_frames(2_048), 1_024);
}

#[test]
fn hotplug_disconnect_switches_to_fallback_and_recovers_preferred() {
    let mut coord = match HotplugCoordinator::new(HotplugDebounceConfig::default()) {
        Ok(c) => c,
        Err(err) => {
            assert!(false, "初始化协调器失败：{err}");
            return;
        }
    };
    let primary = make_device("usb-main", 100, ClockDomain::DeviceHardware);
    let backup = make_device("builtin", 20, ClockDomain::Internal);
    assert!(coord.register_device(primary).is_ok());
    assert!(coord.register_device(backup).is_ok());
    assert!(coord.set_preferred_device("usb-main").is_ok());
    assert!(coord.set_fallback_device("builtin").is_ok());
    assert_eq!(coord.state(), HotplugState::Active);

    let disconnect_event = HotplugEvent {
        sequence: 1,
        timestamp_ms: 1_000,
        device_id: "usb-main".to_owned(),
        kind: HotplugEventKind::Disconnected,
        new_sample_rate_hz: None,
        new_buffer_frames: None,
    };
    let plan = match coord.process_event(&disconnect_event) {
        Ok(Some(p)) => p,
        other => {
            assert!(false, "预期返回回退切换计划，实际：{other:?}");
            return;
        }
    };
    assert_eq!(plan.next_state, HotplugState::FallbackActive);
    assert_eq!(plan.target_device_id.as_deref(), Some("builtin"));
    assert!(plan.clock_domain_changed);
    assert!(plan.resync_delay_compensation);

    let reconnect_event = HotplugEvent {
        sequence: 2,
        timestamp_ms: 3_000,
        device_id: "usb-main".to_owned(),
        kind: HotplugEventKind::Connected,
        new_sample_rate_hz: None,
        new_buffer_frames: None,
    };
    let recover_plan = match coord.process_event(&reconnect_event) {
        Ok(Some(p)) => p,
        other => {
            assert!(false, "预期返回恢复主设备计划，实际：{other:?}");
            return;
        }
    };
    assert_eq!(recover_plan.next_state, HotplugState::Active);
    assert_eq!(recover_plan.target_device_id.as_deref(), Some("usb-main"));
    assert!(recover_plan.clock_domain_changed);
    assert_eq!(coord.transition_count(), 2);
}

#[test]
fn hotplug_debounce_suppresses_rapid_buffer_change_events() {
    let mut coord = match HotplugCoordinator::new(HotplugDebounceConfig {
        debounce_window_ms: 200,
        reconnect_grace_ms: 1_000,
        fade_out_ms: 10,
        fade_in_ms: 10,
    }) {
        Ok(c) => c,
        Err(err) => {
            assert!(false, "初始化协调器失败：{err}");
            return;
        }
    };
    assert!(
        coord
            .register_device(make_device("dev-a", 50, ClockDomain::Internal))
            .is_ok()
    );
    let first = HotplugEvent {
        sequence: 1,
        timestamp_ms: 1_000,
        device_id: "dev-a".to_owned(),
        kind: HotplugEventKind::BufferSizeChanged,
        new_sample_rate_hz: None,
        new_buffer_frames: Some(256),
    };
    let second = HotplugEvent {
        sequence: 2,
        timestamp_ms: 1_100,
        device_id: "dev-a".to_owned(),
        kind: HotplugEventKind::BufferSizeChanged,
        new_sample_rate_hz: None,
        new_buffer_frames: Some(512),
    };
    assert!(matches!(coord.process_event(&first), Ok(Some(_))));
    assert!(matches!(coord.process_event(&second), Ok(None)));
    assert!(can_transition_state(
        HotplugState::Active,
        HotplugState::FallbackActive
    ));
    assert!(!can_transition_state(
        HotplugState::Detached,
        HotplugState::Active
    ));
}

#[test]
fn adaptive_buffer_steps_up_on_xrun_and_steps_down_after_stable_windows() {
    let device = make_device("studio-io", 90, ClockDomain::ExternalWordClock);
    let policy = AdaptiveBufferPolicy::for_profile(LatencyProfile::Balanced);
    let mut controller = match AdaptiveBufferController::new(policy) {
        Ok(c) => c,
        Err(err) => {
            assert!(false, "初始化自适应控制器失败：{err}");
            return;
        }
    };

    let nominal = make_metrics(1_000, 128, 0.55, 0.65, 0, false);
    let hold_decision = match controller.evaluate(&device, &nominal) {
        Ok(d) => d,
        Err(err) => {
            assert!(false, "评估正常负载失败：{err}");
            return;
        }
    };
    assert_eq!(hold_decision.action, BufferAdjustmentAction::Hold);
    assert_eq!(hold_decision.to_frames, 128);

    let xrun_metrics = make_metrics(1_200, 128, 0.72, 0.91, 2, true);
    let step_up = match controller.evaluate(&device, &xrun_metrics) {
        Ok(d) => d,
        Err(err) => {
            assert!(false, "评估 XRun 升档失败：{err}");
            return;
        }
    };
    assert_eq!(step_up.action, BufferAdjustmentAction::StepUp);
    assert_eq!(step_up.to_frames, 256);
    assert_eq!(controller.xrun_escalation_count(), 1);
    assert_eq!(controller.step_up_count(), 1);

    for step in 0..5 {
        let low_load_recording = make_metrics(2_000 + step * 500, 256, 0.25, 0.30, 0, true);
        let rec_hold = match controller.evaluate(&device, &low_load_recording) {
            Ok(d) => d,
            Err(err) => {
                assert!(false, "评估录音保护失败：{err}");
                return;
            }
        };
        assert_eq!(rec_hold.action, BufferAdjustmentAction::Hold);
    }

    let low_load_ready = make_metrics(8_000, 256, 0.20, 0.25, 0, false);
    let step_down = match controller.evaluate(&device, &low_load_ready) {
        Ok(d) => d,
        Err(err) => {
            assert!(false, "评估降档失败：{err}");
            return;
        }
    };
    assert_eq!(step_down.action, BufferAdjustmentAction::StepDown);
    assert_eq!(step_down.to_frames, 128);
    assert_eq!(controller.step_down_count(), 1);
}

#[test]
fn latency_math_and_pow2_helpers_are_consistent() {
    assert!(is_valid_power_of_two_frames(64));
    assert!(!is_valid_power_of_two_frames(96));
    assert_eq!(next_power_of_two_step(128, 64, 512), 256);
    assert_eq!(next_power_of_two_step(512, 64, 512), 512);
    assert_eq!(prev_power_of_two_step(128, 64, 512), 64);
    assert_eq!(prev_power_of_two_step(64, 64, 512), 64);

    let deadline = callback_deadline_us(48_000, 128);
    assert!((deadline - 2_666.666_666_666_666_5).abs() < 1e-6);

    let rtt = round_trip_latency_ms(48_000, 128, 32);
    assert!((rtt - 6.0).abs() < 1e-6);
}

#[test]
fn metrics_validation_rejects_non_finite_values() {
    let device = make_device("d1", 10, ClockDomain::Internal);
    let mut controller = match AdaptiveBufferController::new(AdaptiveBufferPolicy::for_profile(
        LatencyProfile::Balanced,
    )) {
        Ok(c) => c,
        Err(err) => {
            assert!(false, "初始化失败：{err}");
            return;
        }
    };
    let mut bad = make_metrics(1_000, 128, f64::NAN, 0.5, 0, false);
    assert!(matches!(
        controller.evaluate(&device, &bad),
        Err(HotplugBufferError::InvalidMetrics {
            field: "mean_callback_load",
            ..
        })
    ));
    bad.mean_callback_load = 0.2;
    bad.clock_drift_ppm = f64::INFINITY;
    assert!(matches!(
        controller.evaluate(&device, &bad),
        Err(HotplugBufferError::InvalidMetrics {
            field: "clock_drift_ppm",
            ..
        })
    ));
}
