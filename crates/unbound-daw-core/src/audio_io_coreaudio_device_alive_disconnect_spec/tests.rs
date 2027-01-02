use super::*;

fn make_rates(rates: &[u32]) -> BTreeSet<u32> {
    rates.iter().copied().collect()
}

fn make_sizes(sizes: &[u32]) -> BTreeSet<u32> {
    sizes.iter().copied().collect()
}

fn make_device(
    id: &str,
    role: DeviceRole,
    transport: DeviceTransportType,
    priority: u32,
    rates: &[u32],
    sizes: &[u32],
    out_ch: u16,
) -> CoreAudioDeviceDescriptor {
    CoreAudioDeviceDescriptor {
        device_id: id.to_string(),
        name: format!("设备-{id}"),
        role,
        transport,
        priority,
        supported_sample_rates: make_rates(rates),
        supported_buffer_sizes: make_sizes(sizes),
        output_channels: out_ch,
        input_channels: 2,
        alive: DeviceAliveFlag::Alive,
        status: DeviceStatus::Online,
        last_callback_ms: 0,
        consecutive_missed_callbacks: 0,
    }
}

#[test]
fn property_address_and_flag_validation() -> Result<(), CoreAudioAliveSpecError> {
    let addr = CoreAudioPropertyAddress::device_is_alive_global();
    addr.validate()?;
    assert!(addr.is_device_alive_property());
    let out_addr = CoreAudioPropertyAddress::device_is_alive_output();
    out_addr.validate()?;
    let bad = CoreAudioPropertyAddress {
        selector_fourcc: 0x0102_0304,
        scope: CoreAudioPropertyScope::Output,
        element: 0,
    };
    assert!(bad.validate().is_err());
    assert_eq!(DeviceAliveFlag::from_u32(0)?, DeviceAliveFlag::Dead);
    assert_eq!(DeviceAliveFlag::from_u32(1)?, DeviceAliveFlag::Alive);
    assert_eq!(DeviceAliveFlag::Alive.as_u32(), 1);
    assert_eq!(DeviceAliveFlag::Dead.as_u32(), 0);
    assert!(DeviceAliveFlag::from_u32(2).is_err());
    Ok(())
}

#[test]
fn policy_and_device_validation_rejects_invalid_inputs() {
    let mut policy = ReconnectPolicy::default_policy();
    policy.disconnect_debounce_ms = 0;
    assert!(policy.validate().is_err());
    let mut bad_fade = ReconnectPolicy::default_policy();
    bad_fade.fade_out_frames = 0;
    assert!(bad_fade.validate().is_err());
    let bad_dev = make_device(
        "",
        DeviceRole::Primary,
        DeviceTransportType::Usb,
        1,
        &[48_000],
        &[128],
        2,
    );
    assert!(bad_dev.validate().is_err());
    let zero_ch = make_device(
        "usb-1",
        DeviceRole::Primary,
        DeviceTransportType::Usb,
        1,
        &[48_000],
        &[128],
        0,
    );
    assert!(zero_ch.validate().is_err());
    let err = CoreAudioAliveSpecError::UnknownDevice("dac-x".to_string());
    assert!(err.to_string().contains("未找到指定音频设备"));
}

#[test]
fn full_hotplug_disconnect_fade_and_fallback_takeover() -> Result<(), CoreAudioAliveSpecError> {
    let policy = ReconnectPolicy {
        disconnect_debounce_ms: 40,
        max_missed_callbacks: 2,
        fade_out_frames: 4,
        fade_in_frames: 4,
        fade_curve: FadeCurve::Linear,
        takeover_timeout_ms: 500,
        auto_restore_primary: true,
        allow_virtual_null_fallback: true,
        strict_sample_rate_match: false,
    };
    let mut sup = CoreAudioAliveSupervisor::new(policy, 48_000, 128, 2)?;
    sup.register_device(make_device(
        "usb-main",
        DeviceRole::Primary,
        DeviceTransportType::Usb,
        1,
        &[48_000],
        &[128],
        2,
    ))?;
    sup.register_device(make_device(
        "builtin-spkr",
        DeviceRole::Fallback,
        DeviceTransportType::BuiltIn,
        2,
        &[44_100],
        &[128],
        2,
    ))?;
    sup.start_session("usb-main", 10)?;
    assert_eq!(sup.phase(), SessionPhase::Running);

    let act = sup.process_event(ListenerEvent::PropertyChanged {
        device_id: "usb-main".to_string(),
        address: CoreAudioPropertyAddress::device_is_alive_global(),
        value: 0,
        timestamp_ms: 20,
    })?;
    assert!(matches!(act, TakeoverAction::StartDebounce { .. }));
    assert_eq!(sup.phase(), SessionPhase::DebouncePending);

    let act = sup.process_event(ListenerEvent::TimerTick { timestamp_ms: 60 })?;
    assert!(matches!(
        act,
        TakeoverAction::BeginFadeOut { frames: 4, .. }
    ));
    assert_eq!(sup.phase(), SessionPhase::FadingOut);

    let mut buf = [1.0_f32; 8];
    let act = sup.apply_fade_step(&mut buf, 2, 65)?;
    assert!(matches!(
        act,
        TakeoverAction::SwitchToFallback {
            ref to_device_id,
            resample_required: true,
            ..
        } if to_device_id == "builtin-spkr"
    ));
    assert!(buf[6].abs() <= 0.3 && buf[7].abs() <= 0.3);
    assert_eq!(sup.phase(), SessionPhase::SwitchingDevice);

    let act = sup.process_event(ListenerEvent::TakeoverAck {
        device_id: "builtin-spkr".to_string(),
        timestamp_ms: 80,
    })?;
    assert!(matches!(act, TakeoverAction::BeginFadeIn { frames: 4, .. }));
    assert_eq!(sup.active_device_id(), Some("builtin-spkr"));

    let mut in_buf = [1.0_f32; 8];
    let act = sup.apply_fade_step(&mut in_buf, 2, 85)?;
    assert_eq!(act, TakeoverAction::NoOp);
    assert_eq!(sup.phase(), SessionPhase::Running);
    assert_eq!(sup.stats().disconnect_count, 1);
    assert_eq!(sup.stats().takeover_count, 1);
    assert!(sup.audit_summary().contains("builtin-spkr"));
    Ok(())
}

#[test]
fn debounce_false_alarm_cancelled_by_alive_or_heartbeat() -> Result<(), CoreAudioAliveSpecError> {
    let policy = ReconnectPolicy::default_policy();
    let mut sup = CoreAudioAliveSupervisor::new(policy, 48_000, 128, 2)?;
    sup.register_device(make_device(
        "tb-dac",
        DeviceRole::Primary,
        DeviceTransportType::Thunderbolt,
        1,
        &[48_000],
        &[128],
        2,
    ))?;
    sup.start_session("tb-dac", 0)?;
    sup.process_event(ListenerEvent::PropertyChanged {
        device_id: "tb-dac".to_string(),
        address: CoreAudioPropertyAddress::device_is_alive_global(),
        value: 0,
        timestamp_ms: 10,
    })?;
    let cancel = sup.process_event(ListenerEvent::PropertyChanged {
        device_id: "tb-dac".to_string(),
        address: CoreAudioPropertyAddress::device_is_alive_global(),
        value: 1,
        timestamp_ms: 25,
    })?;
    assert_eq!(
        cancel,
        TakeoverAction::CancelDebounce {
            device_id: "tb-dac".to_string()
        }
    );
    assert_eq!(sup.phase(), SessionPhase::Running);
    assert_eq!(sup.stats().false_alarm_cancelled_count, 1);
    Ok(())
}

#[test]
fn degraded_silent_when_no_fallback_and_recovers_on_add() -> Result<(), CoreAudioAliveSpecError> {
    let policy = ReconnectPolicy {
        disconnect_debounce_ms: 20,
        max_missed_callbacks: 1,
        fade_out_frames: 2,
        fade_in_frames: 2,
        fade_curve: FadeCurve::EqualPowerCosine,
        takeover_timeout_ms: 300,
        auto_restore_primary: true,
        allow_virtual_null_fallback: false,
        strict_sample_rate_match: true,
    };
    let mut sup = CoreAudioAliveSupervisor::new(policy, 48_000, 128, 2)?;
    sup.register_device(make_device(
        "main-usb",
        DeviceRole::Primary,
        DeviceTransportType::Usb,
        1,
        &[48_000],
        &[128],
        2,
    ))?;
    sup.register_device(make_device(
        "null-dev",
        DeviceRole::VirtualNull,
        DeviceTransportType::Virtual,
        9,
        &[48_000],
        &[128],
        2,
    ))?;
    sup.start_session("main-usb", 0)?;
    let act = sup.process_event(ListenerEvent::DeviceRemoved {
        device_id: "main-usb".to_string(),
        timestamp_ms: 10,
    })?;
    assert!(matches!(act, TakeoverAction::BeginFadeOut { .. }));
    let degraded = sup.process_event(ListenerEvent::FadeCompleted { timestamp_ms: 15 })?;
    assert!(matches!(
        degraded,
        TakeoverAction::EnterDegradedSilent { .. }
    ));
    assert_eq!(sup.phase(), SessionPhase::DegradedSilent);
    assert_eq!(sup.stats().degraded_count, 1);

    let add_act = sup.process_event(ListenerEvent::DeviceAdded {
        descriptor: make_device(
            "usb-backup",
            DeviceRole::Fallback,
            DeviceTransportType::Usb,
            2,
            &[48_000],
            &[128],
            2,
        ),
        timestamp_ms: 40,
    })?;
    assert!(matches!(
        add_act,
        TakeoverAction::SwitchToFallback { ref to_device_id, resample_required: false, .. }
            if to_device_id == "usb-backup"
    ));
    assert_eq!(sup.phase(), SessionPhase::SwitchingDevice);
    Ok(())
}

#[test]
fn fade_ramp_sanitizes_non_finite_and_checks_length() -> Result<(), CoreAudioAliveSpecError> {
    let mut ramp = FadeRampState::new_fade_out(4, FadeCurve::Exponential)?;
    let mut bad_len = [0.5_f32; 3];
    assert!(ramp.apply_interleaved(&mut bad_len, 2).is_err());
    let mut samples = [f32::NAN, f32::INFINITY, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0];
    let done = ramp.apply_interleaved(&mut samples, 2)?;
    assert!(done);
    assert_eq!(samples[0], 0.0);
    assert_eq!(samples[1], 0.0);
    assert!(ramp.is_complete());
    assert_eq!(ramp.progress_ratio(), 1.0);
    Ok(())
}

#[test]
fn takeover_timeout_marks_faulted() -> Result<(), CoreAudioAliveSpecError> {
    let policy = ReconnectPolicy {
        disconnect_debounce_ms: 10,
        max_missed_callbacks: 1,
        fade_out_frames: 2,
        fade_in_frames: 2,
        fade_curve: FadeCurve::Linear,
        takeover_timeout_ms: 100,
        auto_restore_primary: false,
        allow_virtual_null_fallback: true,
        strict_sample_rate_match: false,
    };
    let mut sup = CoreAudioAliveSupervisor::new(policy, 48_000, 128, 2)?;
    sup.register_device(make_device(
        "d1",
        DeviceRole::Primary,
        DeviceTransportType::Usb,
        1,
        &[48_000],
        &[128],
        2,
    ))?;
    sup.register_device(make_device(
        "d2",
        DeviceRole::Fallback,
        DeviceTransportType::BuiltIn,
        2,
        &[48_000],
        &[128],
        2,
    ))?;
    sup.start_session("d1", 0)?;
    sup.process_event(ListenerEvent::DeviceRemoved {
        device_id: "d1".to_string(),
        timestamp_ms: 5,
    })?;
    sup.process_event(ListenerEvent::FadeCompleted { timestamp_ms: 10 })?;
    assert_eq!(sup.phase(), SessionPhase::SwitchingDevice);
    let act = sup.process_event(ListenerEvent::TimerTick { timestamp_ms: 120 })?;
    assert!(matches!(act, TakeoverAction::MarkFaulted { .. }));
    assert_eq!(sup.phase(), SessionPhase::Faulted);
    Ok(())
}

#[test]
fn missed_callbacks_and_monotonic_timestamp_guard() -> Result<(), CoreAudioAliveSpecError> {
    let policy = ReconnectPolicy::default_policy();
    let mut sup = CoreAudioAliveSupervisor::new(policy, 48_000, 128, 2)?;
    sup.register_device(make_device(
        "d1",
        DeviceRole::Primary,
        DeviceTransportType::Usb,
        1,
        &[48_000],
        &[128],
        2,
    ))?;
    sup.start_session("d1", 100)?;
    assert!(
        sup.process_event(ListenerEvent::TimerTick { timestamp_ms: 99 })
            .is_err()
    );
    sup.process_event(ListenerEvent::CallbackMissed {
        device_id: "d1".to_string(),
        timestamp_ms: 101,
    })?;
    sup.process_event(ListenerEvent::CallbackMissed {
        device_id: "d1".to_string(),
        timestamp_ms: 102,
    })?;
    assert_eq!(sup.phase(), SessionPhase::Running);
    let act = sup.process_event(ListenerEvent::CallbackMissed {
        device_id: "d1".to_string(),
        timestamp_ms: 103,
    })?;
    assert!(matches!(act, TakeoverAction::StartDebounce { .. }));
    assert_eq!(sup.phase(), SessionPhase::DebouncePending);
    Ok(())
}
