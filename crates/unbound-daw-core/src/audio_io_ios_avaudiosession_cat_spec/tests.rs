use super::*;

fn make_bt_hfp_ports() -> (HardwarePortDescriptor, HardwarePortDescriptor) {
    (
        HardwarePortDescriptor {
            port_id: String::from("bt-hfp-in"),
            kind: AudioPortKind::BluetoothHfpInput,
            max_channels: 1,
            native_sample_rate_hz: 16_000,
            latency_us: 18_000,
            connected: true,
        },
        HardwarePortDescriptor {
            port_id: String::from("bt-hfp-out"),
            kind: AudioPortKind::BluetoothHfpOutput,
            max_channels: 1,
            native_sample_rate_hz: 16_000,
            latency_us: 22_000,
            connected: true,
        },
    )
}

fn make_bt_a2dp_port() -> HardwarePortDescriptor {
    HardwarePortDescriptor {
        port_id: String::from("bt-a2dp-out"),
        kind: AudioPortKind::BluetoothA2dpOutput,
        max_channels: 2,
        native_sample_rate_hz: 48_000,
        latency_us: 120_000,
        connected: true,
    }
}

#[test]
fn playback_and_play_and_record_defaults_are_valid() {
    let playback = AvAudioSessionConfig::playback_studio_default();
    assert!(playback.validate().is_ok());
    assert!(!playback.category.supports_input());
    assert!(playback.category.supports_output());
    assert!(playback.category.ignores_silent_switch());
    assert!(playback.category.allows_background_audio());
    assert!(playback.mode.bypasses_system_signal_processing());

    let duplex = AvAudioSessionConfig::play_and_record_daw_default();
    assert!(duplex.validate().is_ok());
    assert!(duplex.category.supports_input());
    assert!(duplex.category.supports_output());
}

#[test]
fn rejects_incompatible_mode_and_unsupported_options_with_chinese_errors() {
    let mut cfg = AvAudioSessionConfig::playback_studio_default();
    cfg.mode = AvAudioSessionMode::VoiceChat;
    let err = match cfg.validate() {
        Ok(()) => {
            assert!(false, "预期校验失败");
            return;
        }
        Err(e) => e,
    };
    assert_eq!(
        err,
        AvAudioSessionSpecError::IncompatibleModeForCategory {
            category: AvAudioSessionCategory::Playback,
            mode: AvAudioSessionMode::VoiceChat,
        }
    );
    assert!(err.to_string().contains("不支持子模式"));

    let mut cfg2 = AvAudioSessionConfig::playback_studio_default();
    cfg2.options
        .insert(AvAudioSessionCategoryOption::AllowBluetoothHfp);
    let err2 = match cfg2.validate() {
        Ok(()) => {
            assert!(false, "预期选项校验失败");
            return;
        }
        Err(e) => e,
    };
    assert_eq!(
        err2,
        AvAudioSessionSpecError::UnsupportedOptionForCategory {
            category: AvAudioSessionCategory::Playback,
            option: AvAudioSessionCategoryOption::AllowBluetoothHfp,
        }
    );
    assert!(err2.to_string().contains("不支持路由或混音选项"));
}

#[test]
fn rejects_out_of_range_sample_rate_and_buffer_duration() {
    let mut cfg = AvAudioSessionConfig::playback_studio_default();
    cfg.preferred_sample_rate_hz = 4_000;
    let err = match cfg.validate() {
        Ok(()) => {
            assert!(false, "预期采样率校验失败");
            return;
        }
        Err(e) => e,
    };
    assert_eq!(
        err,
        AvAudioSessionSpecError::InvalidSampleRateHz {
            sample_rate_hz: 4_000
        }
    );
    assert!(err.to_string().contains("采样率"));

    let mut cfg2 = AvAudioSessionConfig::playback_studio_default();
    cfg2.preferred_io_buffer_duration_us = 200;
    let err2 = match cfg2.validate() {
        Ok(()) => {
            assert!(false, "预期缓冲时长校验失败");
            return;
        }
        Err(e) => e,
    };
    assert_eq!(
        err2,
        AvAudioSessionSpecError::InvalidBufferDurationUs { duration_us: 200 }
    );
    assert!(err2.to_string().contains("缓冲时长"));
}

#[test]
fn negotiates_default_to_speaker_vs_receiver_in_play_and_record() {
    let hw = RouteAvailability::with_builtin_hardware();

    let cfg_speaker = AvAudioSessionConfig::play_and_record_daw_default();
    let route_speaker = match negotiate_route(&cfg_speaker, &hw) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "意外错误: {}", e);
            return;
        }
    };
    assert_eq!(
        route_speaker.active_output.as_ref().map(|p| p.kind),
        Some(AudioPortKind::BuiltInSpeaker)
    );
    assert_eq!(
        route_speaker.active_input.as_ref().map(|p| p.kind),
        Some(AudioPortKind::BuiltInMic)
    );

    let mut cfg_receiver = cfg_speaker;
    cfg_receiver
        .options
        .remove(&AvAudioSessionCategoryOption::DefaultToSpeaker);
    let route_receiver = match negotiate_route(&cfg_receiver, &hw) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "意外错误: {}", e);
            return;
        }
    };
    assert_eq!(
        route_receiver.active_output.as_ref().map(|p| p.kind),
        Some(AudioPortKind::BuiltInReceiver)
    );
}

#[test]
fn negotiates_bluetooth_hfp_vs_a2dp_conflict_and_sample_rate_cap() {
    let mut hw = RouteAvailability::with_builtin_hardware();
    let (hfp_in, hfp_out) = make_bt_hfp_ports();
    hw.upsert_port(hfp_in);
    hw.upsert_port(hfp_out);
    hw.upsert_port(make_bt_a2dp_port());

    let mut cfg = AvAudioSessionConfig::play_and_record_daw_default();
    cfg.options
        .insert(AvAudioSessionCategoryOption::AllowBluetoothHfp);
    cfg.prefer_hfp_over_a2dp_when_both_enabled = false;

    let route_a2dp = match negotiate_route(&cfg, &hw) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "意外错误: {}", e);
            return;
        }
    };
    assert_eq!(route_a2dp.bluetooth_profile, BluetoothProfile::A2dpStereo);
    assert_eq!(
        route_a2dp.active_output.as_ref().map(|p| p.kind),
        Some(AudioPortKind::BluetoothA2dpOutput)
    );
    assert_eq!(
        route_a2dp.active_input.as_ref().map(|p| p.kind),
        Some(AudioPortKind::BuiltInMic)
    );
    assert_eq!(route_a2dp.effective_sample_rate_hz, 48_000);
    assert!(route_a2dp.advisories_zh.len() >= 2);

    cfg.prefer_hfp_over_a2dp_when_both_enabled = true;
    let route_hfp = match negotiate_route(&cfg, &hw) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "意外错误: {}", e);
            return;
        }
    };
    assert_eq!(route_hfp.bluetooth_profile, BluetoothProfile::HfpSco);
    assert_eq!(
        route_hfp.active_output.as_ref().map(|p| p.kind),
        Some(AudioPortKind::BluetoothHfpOutput)
    );
    assert_eq!(
        route_hfp.active_input.as_ref().map(|p| p.kind),
        Some(AudioPortKind::BluetoothHfpInput)
    );
    assert_eq!(route_hfp.effective_sample_rate_hz, 16_000);
    assert!(
        route_hfp
            .advisories_zh
            .iter()
            .any(|msg| msg.contains("16000"))
    );
}

#[test]
fn interruption_recovery_and_muted_mic_override() {
    let hw = RouteAvailability::with_builtin_hardware();
    let mut cfg = AvAudioSessionConfig::play_and_record_daw_default();
    cfg.options
        .insert(AvAudioSessionCategoryOption::OverrideMutedMicrophoneInterruption);

    let mut sm = match AvAudioSessionStateMachine::new(cfg, RecoveryPolicy::daw_default(), &hw) {
        Ok(m) => m,
        Err(e) => {
            assert!(false, "初始化失败: {}", e);
            return;
        }
    };

    assert_eq!(
        sm.handle_event(SessionEvent::Activate),
        Ok(TransportDirective::ResumePlayback)
    );
    assert_eq!(sm.state(), SessionLifecycleState::Active);

    assert_eq!(
        sm.handle_event(SessionEvent::InterruptionBegan {
            reason: InterruptionReason::BuiltInMicMuted,
            was_suspended: false,
        }),
        Ok(TransportDirective::KeepRunning)
    );
    assert_eq!(sm.state(), SessionLifecycleState::Active);

    assert_eq!(
        sm.handle_event(SessionEvent::InterruptionBegan {
            reason: InterruptionReason::PhoneCallOrSystem,
            was_suspended: false,
        }),
        Ok(TransportDirective::PauseImmediately)
    );
    assert_eq!(sm.state(), SessionLifecycleState::Interrupted);

    assert_eq!(
        sm.handle_event(SessionEvent::InterruptionEnded {
            should_resume: true
        }),
        Ok(TransportDirective::ResumePlayback)
    );
    assert_eq!(sm.state(), SessionLifecycleState::Active);

    assert_eq!(
        sm.handle_event(SessionEvent::InterruptionBegan {
            reason: InterruptionReason::AppWasSuspended,
            was_suspended: true,
        }),
        Ok(TransportDirective::PauseImmediately)
    );
    assert_eq!(
        sm.handle_event(SessionEvent::InterruptionEnded {
            should_resume: false
        }),
        Ok(TransportDirective::PauseImmediately)
    );
    assert_eq!(sm.state(), SessionLifecycleState::AwaitingManualResume);
}

#[test]
fn headphone_unplug_pauses_and_media_services_reset_rebuilds_graph() {
    let mut hw = RouteAvailability::with_builtin_hardware();
    hw.upsert_port(HardwarePortDescriptor {
        port_id: String::from("wired-hp"),
        kind: AudioPortKind::WiredHeadphones,
        max_channels: 2,
        native_sample_rate_hz: 48_000,
        latency_us: 3_000,
        connected: true,
    });

    let cfg = AvAudioSessionConfig::playback_studio_default();
    let mut sm = match AvAudioSessionStateMachine::new(cfg, RecoveryPolicy::daw_default(), &hw) {
        Ok(m) => m,
        Err(e) => {
            assert!(false, "初始化失败: {}", e);
            return;
        }
    };
    assert_eq!(
        sm.handle_event(SessionEvent::Activate),
        Ok(TransportDirective::ResumePlayback)
    );
    assert_eq!(
        sm.active_route()
            .and_then(|r| r.active_output.as_ref())
            .map(|p| p.kind),
        Some(AudioPortKind::WiredHeadphones)
    );

    let builtin_only = RouteAvailability::with_builtin_hardware();
    assert_eq!(
        sm.handle_event(SessionEvent::RouteChanged {
            reason: RouteChangeReason::OldDeviceUnavailable,
            new_availability: builtin_only.clone(),
        }),
        Ok(TransportDirective::PauseImmediately)
    );
    assert_eq!(sm.state(), SessionLifecycleState::AwaitingManualResume);
    assert_eq!(
        sm.active_route()
            .and_then(|r| r.active_output.as_ref())
            .map(|p| p.kind),
        Some(AudioPortKind::BuiltInSpeaker)
    );

    assert_eq!(
        sm.handle_event(SessionEvent::MediaServicesWereLost),
        Ok(TransportDirective::PauseImmediately)
    );
    assert_eq!(sm.state(), SessionLifecycleState::MediaServicesResetPending);
    assert_eq!(
        sm.handle_event(SessionEvent::Activate),
        Err(AvAudioSessionSpecError::MediaServicesResetRequired)
    );

    assert_eq!(
        sm.handle_event(SessionEvent::MediaServicesWereReset {
            new_availability: builtin_only,
        }),
        Ok(TransportDirective::RebuildAudioGraphAndResume)
    );
    assert_eq!(sm.state(), SessionLifecycleState::Active);
    assert_eq!(sm.history().len(), 4);
}

#[test]
fn retry_budget_exhaustion_and_secondary_audio_hint() {
    let hw = RouteAvailability::with_builtin_hardware();
    let cfg = AvAudioSessionConfig::playback_studio_default();
    let mut policy = RecoveryPolicy::daw_default();
    policy.max_reactivation_retries = 2;
    policy.base_backoff_ms = 100;

    let mut sm = match AvAudioSessionStateMachine::new(cfg, policy, &hw) {
        Ok(m) => m,
        Err(e) => {
            assert!(false, "初始化失败: {}", e);
            return;
        }
    };

    assert_eq!(
        sm.handle_event(SessionEvent::SecondaryAudioHint {
            should_silence_secondary: true
        }),
        Ok(TransportDirective::DuckSecondaryAudio)
    );
    assert!(sm.is_secondary_audio_silenced());
    assert_eq!(
        sm.handle_event(SessionEvent::SecondaryAudioHint {
            should_silence_secondary: false
        }),
        Ok(TransportDirective::RestoreSecondaryAudio)
    );
    assert!(!sm.is_secondary_audio_silenced());

    assert_eq!(sm.next_backoff_ms(), 100);
    assert_eq!(
        sm.handle_event(SessionEvent::RetryActivationFailed),
        Ok(TransportDirective::PauseImmediately)
    );
    assert_eq!(sm.retry_attempts(), 1);
    assert_eq!(sm.next_backoff_ms(), 200);

    let err = match sm.handle_event(SessionEvent::RetryActivationFailed) {
        Ok(_) => {
            assert!(false, "预期重试耗尽错误");
            return;
        }
        Err(e) => e,
    };
    assert_eq!(
        err,
        AvAudioSessionSpecError::RecoveryRetryExhausted {
            attempts: 2,
            max_retries: 2
        }
    );
    assert_eq!(sm.state(), SessionLifecycleState::Faulted);
    assert!(err.to_string().contains("已耗尽"));
}
