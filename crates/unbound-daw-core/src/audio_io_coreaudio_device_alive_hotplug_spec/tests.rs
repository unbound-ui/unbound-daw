use super::*;

fn make_descriptor(
    device_id: u32,
    uid: &str,
    role: DeviceRole,
    is_default_candidate: bool,
    priority_rank: u16,
) -> DeviceDescriptor {
    DeviceDescriptor {
        device_id,
        uid: String::from(uid),
        role,
        sample_rate_hz: 48_000,
        channel_count: 2,
        is_default_candidate,
        priority_rank,
    }
}

fn make_alive_event(
    device_id: u32,
    alive: DeviceAliveFlag,
    os_status: i32,
    timestamp_us: u64,
    is_listener_callback: bool,
) -> PropertyAliveEvent {
    PropertyAliveEvent {
        device_id,
        address: CoreAudioPropertyAddress::device_is_alive(),
        alive,
        os_status,
        timestamp_us,
        is_listener_callback,
    }
}

#[test]
fn property_address_validation() {
    let addr = CoreAudioPropertyAddress::device_is_alive();
    assert!(addr.is_device_alive_selector());
    assert!(addr.validate().is_ok());

    let bad = CoreAudioPropertyAddress {
        selector: 0x1234_5678,
        scope: addr.scope,
        element: addr.element,
    };
    let err = bad.validate();
    assert!(matches!(
        err,
        Err(HotplugError::InvalidPropertySelector {
            selector: 0x1234_5678
        })
    ));
}

#[test]
fn alive_flag_parsing() {
    assert_eq!(DeviceAliveFlag::from_raw_u32(1), Ok(DeviceAliveFlag::Alive));
    assert_eq!(
        DeviceAliveFlag::from_raw_u32(0),
        Ok(DeviceAliveFlag::NotAlive)
    );
    assert!(matches!(
        DeviceAliveFlag::from_raw_u32(2),
        Err(HotplugError::InvalidAliveFlagValue { raw: 2 })
    ));
}

#[test]
fn debounce_recovery_avoids_mute() {
    let config = HotplugDetectionConfig {
        debounce_window_us: 20_000,
        ..HotplugDetectionConfig::default()
    };
    let mut engine = match CoreAudioHotplugSpecEngine::new(config) {
        Ok(e) => e,
        Err(err) => {
            assert!(false, "初始化失败: {err}");
            return;
        }
    };
    assert!(
        engine
            .register_device(make_descriptor(
                10,
                "usb-dac-1",
                DeviceRole::Output,
                true,
                1
            ))
            .is_ok()
    );

    let act1 = engine.process_alive_event(make_alive_event(
        10,
        DeviceAliveFlag::NotAlive,
        0,
        1_000,
        true,
    ));
    assert_eq!(act1, Ok(HotplugAction::EnterSuspect { device_id: 10 }));

    let act2 =
        engine.process_alive_event(make_alive_event(10, DeviceAliveFlag::Alive, 0, 5_000, true));
    assert_eq!(act2, Ok(HotplugAction::RestoreActive { device_id: 10 }));
    assert_eq!(engine.metrics().debounced_recoveries, 1);
    assert_eq!(engine.metrics().mute_engagements, 0);
}

#[test]
fn confirmed_disconnect_triggers_failover_and_mute() {
    let config = HotplugDetectionConfig {
        debounce_window_us: 10_000,
        mute_ramp_down_frames: 4,
        fallback_policy: FallbackMutePolicy::LinearRampDown,
        auto_failover_to_default: true,
        ..HotplugDetectionConfig::default()
    };
    let mut engine = match CoreAudioHotplugSpecEngine::new(config) {
        Ok(e) => e,
        Err(err) => {
            assert!(false, "初始化失败: {err}");
            return;
        }
    };
    assert!(
        engine
            .register_device(make_descriptor(
                1,
                "thunderbolt-if",
                DeviceRole::Output,
                true,
                1
            ))
            .is_ok()
    );
    assert!(
        engine
            .register_device(make_descriptor(
                2,
                "builtin-speaker",
                DeviceRole::Output,
                true,
                2
            ))
            .is_ok()
    );

    assert_eq!(
        engine.process_alive_event(make_alive_event(
            1,
            DeviceAliveFlag::NotAlive,
            0,
            10_000,
            true
        )),
        Ok(HotplugAction::EnterSuspect { device_id: 1 })
    );
    assert_eq!(
        engine.process_alive_event(make_alive_event(
            1,
            DeviceAliveFlag::NotAlive,
            0,
            25_000,
            true
        )),
        Ok(HotplugAction::RouteToFallbackDevice {
            from_device_id: 1,
            to_device_id: 2
        })
    );

    let mut left = [1.0_f32, 1.0, 1.0, 1.0, 1.0];
    let mut right = [0.5_f32, 0.5, 0.5, 0.5, 0.5];
    let mut channels: [&mut [f32]; 2] = [&mut left, &mut right];
    let muted = engine.apply_safe_fallback_mute_f32(1, &mut channels);
    assert_eq!(muted, Ok(true));
    assert!((left[0] - 1.0).abs() < 1e-6);
    assert!((left[1] - 0.75).abs() < 1e-6);
    assert!((left[2] - 0.5).abs() < 1e-6);
    assert!((left[3] - 0.25).abs() < 1e-6);
    assert_eq!(left[4], 0.0);
    assert_eq!(right[4], 0.0);
}

#[test]
fn os_status_disconnect_bypasses_debounce() {
    let config = HotplugDetectionConfig {
        debounce_window_us: 50_000,
        auto_failover_to_default: false,
        fallback_policy: FallbackMutePolicy::HardZero,
        ..HotplugDetectionConfig::default()
    };
    let mut engine = match CoreAudioHotplugSpecEngine::new(config) {
        Ok(e) => e,
        Err(err) => {
            assert!(false, "初始化失败: {err}");
            return;
        }
    };
    assert!(
        engine
            .register_device(make_descriptor(7, "usb-mic", DeviceRole::Input, false, 1))
            .is_ok()
    );
    assert!(is_coreaudio_disconnect_os_status(0x2164_6576));

    let action = engine.process_alive_event(make_alive_event(
        7,
        DeviceAliveFlag::Alive,
        0x2164_6576,
        2_000,
        false,
    ));
    assert_eq!(
        action,
        Ok(HotplugAction::EngageFallbackMute {
            device_id: 7,
            policy: FallbackMutePolicy::HardZero,
            ramp_frames: 0,
        })
    );
    assert_eq!(engine.metrics().os_status_disconnects, 1);

    let mut ch = [0.8_f32, -0.4, 0.2];
    let mut slices: [&mut [f32]; 1] = [&mut ch];
    assert_eq!(
        engine.apply_safe_fallback_mute_f32(7, &mut slices),
        Ok(true)
    );
    assert_eq!(ch, [0.0, 0.0, 0.0]);
}

#[test]
fn reconnect_backoff_and_quarantine_and_reset() {
    let config = HotplugDetectionConfig {
        debounce_window_us: 0,
        reconnect_backoff_min_ms: 100,
        reconnect_backoff_max_ms: 350,
        max_reconnect_attempts: 3,
        auto_failover_to_default: false,
        ..HotplugDetectionConfig::default()
    };
    let mut engine = match CoreAudioHotplugSpecEngine::new(config) {
        Ok(e) => e,
        Err(err) => {
            assert!(false, "初始化失败: {err}");
            return;
        }
    };
    assert!(
        engine
            .register_device(make_descriptor(
                42,
                "bt-headset",
                DeviceRole::Duplex,
                false,
                1
            ))
            .is_ok()
    );
    assert!(
        engine
            .process_alive_event(make_alive_event(
                42,
                DeviceAliveFlag::NotAlive,
                0,
                1_000,
                true
            ))
            .is_ok()
    );

    assert_eq!(
        engine.begin_reconnect_attempt(42, 2_000),
        Ok(HotplugAction::ScheduleReconnect {
            device_id: 42,
            attempt: 1,
            delay_ms: 100
        })
    );
    assert_eq!(
        engine.begin_reconnect_attempt(42, 3_000),
        Ok(HotplugAction::ScheduleReconnect {
            device_id: 42,
            attempt: 2,
            delay_ms: 200
        })
    );
    assert_eq!(
        engine.begin_reconnect_attempt(42, 4_000),
        Ok(HotplugAction::ScheduleReconnect {
            device_id: 42,
            attempt: 3,
            delay_ms: 350
        })
    );
    assert_eq!(
        engine.begin_reconnect_attempt(42, 5_000),
        Ok(HotplugAction::QuarantineDevice {
            device_id: 42,
            attempts: 3
        })
    );
    assert!(engine.quarantined_devices().contains(&42));

    assert!(engine.reset_device_after_user_replug(42, 6_000).is_ok());
    assert!(!engine.quarantined_devices().contains(&42));
    assert_eq!(
        engine.device_entry(42).map(|e| e.state),
        Some(DeviceConnectionState::Active)
    );
}

#[test]
fn poll_timeout_and_non_finite_sample_rejection() {
    let config = HotplugDetectionConfig {
        stale_poll_timeout_us: 100_000,
        auto_failover_to_default: false,
        ..HotplugDetectionConfig::default()
    };
    let mut engine = match CoreAudioHotplugSpecEngine::new(config) {
        Ok(e) => e,
        Err(err) => {
            assert!(false, "初始化失败: {err}");
            return;
        }
    };
    assert!(
        engine
            .register_device(make_descriptor(3, "hdmi-out", DeviceRole::Output, false, 1))
            .is_ok()
    );

    let act = engine.poll_timeout_check(3, 120_000);
    assert_eq!(
        act,
        Ok(HotplugAction::EngageFallbackMute {
            device_id: 3,
            policy: FallbackMutePolicy::LinearRampDown,
            ramp_frames: DEFAULT_MUTE_RAMP_DOWN_FRAMES,
        })
    );

    let mut bad = [0.0_f32, f32::NAN, 0.0];
    let mut slices: [&mut [f32]; 1] = [&mut bad];
    assert!(matches!(
        engine.apply_safe_fallback_mute_f32(3, &mut slices),
        Err(HotplugError::NonFiniteSample {
            channel: 0,
            frame: 1
        })
    ));
}

#[test]
fn timestamp_regression_and_role_matching() {
    let config = HotplugDetectionConfig::default();
    let mut engine = match CoreAudioHotplugSpecEngine::new(config) {
        Ok(e) => e,
        Err(err) => {
            assert!(false, "初始化失败: {err}");
            return;
        }
    };
    assert!(
        engine
            .register_device(make_descriptor(1, "input-1", DeviceRole::Input, true, 1))
            .is_ok()
    );
    assert!(
        engine
            .register_device(make_descriptor(
                2,
                "output-only",
                DeviceRole::Output,
                true,
                1
            ))
            .is_ok()
    );
    assert!(
        engine
            .register_device(make_descriptor(
                3,
                "duplex-if",
                DeviceRole::Duplex,
                false,
                5
            ))
            .is_ok()
    );

    assert_eq!(engine.select_fallback_device(1), Some(3));
    assert!(
        engine
            .process_alive_event(make_alive_event(1, DeviceAliveFlag::Alive, 0, 10_000, true))
            .is_ok()
    );
    assert!(matches!(
        engine.process_alive_event(make_alive_event(1, DeviceAliveFlag::Alive, 0, 5_000, true)),
        Err(HotplugError::TimestampRegression {
            previous_us: 10_000,
            current_us: 5_000
        })
    ));
}
