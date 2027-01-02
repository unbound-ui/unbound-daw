use std::collections::BTreeSet;

use super::{
    BluetoothAudioLatencyGuardEngine, BluetoothAudioProfile, BluetoothCodec, BluetoothGuardConfig,
    BluetoothGuardError, BluetoothOutputDeviceDescriptor, BluetoothTransportHostStack,
    CodecLatencySpec, ConflictSeverity, GuardAuditEventKind, GuardDecisionAction,
    HfpDownsampleGuardPolicy, InputDeviceDescriptor, InputDeviceKind, InputMonitoringMutePolicy,
    LatencyCompensationMode, LatencyTier, ProfileConflictKind, RecordingSessionState,
    build_monitoring_advice, estimate_bluetooth_round_trip_latency,
};

fn assert_ok<T, E: core::fmt::Display>(result: Result<T, E>) -> Option<T> {
    match result {
        Ok(value) => Some(value),
        Err(err) => {
            assert!(false, "操作不应失败：{err}");
            None
        }
    }
}

fn rates_48k() -> BTreeSet<u32> {
    let mut set = BTreeSet::new();
    set.insert(44_100);
    set.insert(48_000);
    set
}

fn make_bt_output(
    profile: BluetoothAudioProfile,
    codec: BluetoothCodec,
    supports_le_audio: bool,
) -> BluetoothOutputDeviceDescriptor {
    let mut profiles = BTreeSet::new();
    profiles.insert(BluetoothAudioProfile::A2dpStereoOutput);
    profiles.insert(BluetoothAudioProfile::HfpHandsFreeMsbc);
    profiles.insert(BluetoothAudioProfile::HfpHandsFreeCvsd);
    if supports_le_audio {
        profiles.insert(BluetoothAudioProfile::LeAudioUnicastOutput);
        profiles.insert(BluetoothAudioProfile::LeAudioUnicastDuplex);
    }

    let mut codecs = BTreeSet::new();
    codecs.insert(BluetoothCodec::Sbc);
    codecs.insert(BluetoothCodec::Aac);
    codecs.insert(BluetoothCodec::AptxLowLatency);
    codecs.insert(BluetoothCodec::Msbc);
    codecs.insert(BluetoothCodec::Cvsd);
    if supports_le_audio {
        codecs.insert(BluetoothCodec::Lc3);
    }

    BluetoothOutputDeviceDescriptor {
        device_id: "bt-out-01".to_string(),
        display_name: "AirStudio Pro 蓝牙监听耳机".to_string(),
        bluetooth_address: "AA:BB:CC:DD:EE:01".to_string(),
        active_profile: profile,
        active_codec: codec,
        supported_profiles: profiles,
        supported_codecs: codecs,
        output_sample_rate_hz: profile.nominal_output_sample_rate_hz(),
        os_buffer_frames: 256,
        host_stack: BluetoothTransportHostStack::WindowsWasapi,
        rf_rssi_dbm: -55,
        packet_loss_ratio: 0.0,
        battery_percent: Some(85),
    }
}

fn make_input(
    id: &str,
    name: &str,
    kind: InputDeviceKind,
    bt_addr: Option<&str>,
    latency_ms: f64,
    connected: bool,
    muted: bool,
    pinned: bool,
) -> InputDeviceDescriptor {
    InputDeviceDescriptor {
        device_id: id.to_string(),
        display_name: name.to_string(),
        kind,
        bluetooth_address: bt_addr.map(|s| s.to_string()),
        supported_sample_rates_hz: rates_48k(),
        channel_count: 1,
        input_latency_ms: latency_ms,
        is_connected: connected,
        is_muted_in_os: muted,
        user_pinned: pinned,
    }
}

#[test]
fn test_config_presets_and_validation_errors() {
    assert!(
        BluetoothGuardConfig::studio_overdub_strict()
            .validate()
            .is_ok()
    );
    assert!(
        BluetoothGuardConfig::mobile_le_audio_balanced()
            .validate()
            .is_ok()
    );
    assert!(
        BluetoothGuardConfig::podcast_quick_capture()
            .validate()
            .is_ok()
    );

    let mut bad_rate = BluetoothGuardConfig::studio_overdub_strict();
    bad_rate.project_sample_rate_hz = 4_000;
    assert!(matches!(
        bad_rate.validate(),
        Err(BluetoothGuardError::InvalidConfig(_))
    ));

    let mut bad_buf = BluetoothGuardConfig::studio_overdub_strict();
    bad_buf.daw_buffer_frames = 8;
    assert!(matches!(
        bad_buf.validate(),
        Err(BluetoothGuardError::InvalidConfig(_))
    ));

    let mut bad_thresholds = BluetoothGuardConfig::studio_overdub_strict();
    bad_thresholds.monitoring_mute_threshold_ms = 90.0;
    bad_thresholds.critical_latency_warning_ms = 60.0;
    assert!(matches!(
        bad_thresholds.validate(),
        Err(BluetoothGuardError::InvalidConfig(_))
    ));

    let mut bad_jitter = BluetoothGuardConfig::studio_overdub_strict();
    bad_jitter.rf_jitter_margin_factor = 0.8;
    assert!(matches!(
        bad_jitter.validate(),
        Err(BluetoothGuardError::InvalidConfig(_))
    ));

    let mut bad_manual = BluetoothGuardConfig::studio_overdub_strict();
    bad_manual.manual_offset_ms = f64::NAN;
    assert!(matches!(
        bad_manual.validate(),
        Err(BluetoothGuardError::InvalidConfig(_))
    ));
}

#[test]
fn test_profile_codec_and_host_stack_metadata() {
    assert!(!BluetoothAudioProfile::A2dpStereoOutput.supports_duplex_input());
    assert!(BluetoothAudioProfile::HfpHandsFreeMsbc.supports_duplex_input());
    assert!(BluetoothAudioProfile::HfpHandsFreeMsbc.is_hfp_degraded());
    assert!(BluetoothAudioProfile::LeAudioUnicastDuplex.is_le_audio());
    assert_eq!(
        BluetoothAudioProfile::HfpHandsFreeCvsd.nominal_output_sample_rate_hz(),
        8_000
    );
    assert_eq!(
        BluetoothAudioProfile::HfpHandsFreeMsbc.nominal_input_sample_rate_hz(),
        Some(16_000)
    );
    assert_eq!(
        BluetoothAudioProfile::A2dpStereoOutput.output_channel_count(),
        2
    );
    assert_eq!(
        BluetoothAudioProfile::HfpHandsFreeMsbc.output_channel_count(),
        1
    );
    assert_eq!(
        BluetoothAudioProfile::LeAudioUnicastDuplex.input_channel_count(),
        1
    );
    assert!(
        !BluetoothAudioProfile::LeAudioAuracastBroadcast
            .label_zh()
            .is_empty()
    );

    let all_codecs = [
        BluetoothCodec::Sbc,
        BluetoothCodec::Aac,
        BluetoothCodec::AptxClassic,
        BluetoothCodec::AptxHd,
        BluetoothCodec::AptxLowLatency,
        BluetoothCodec::AptxAdaptive,
        BluetoothCodec::Ldac,
        BluetoothCodec::Lc3,
        BluetoothCodec::Msbc,
        BluetoothCodec::Cvsd,
    ];
    for codec in all_codecs {
        let spec = codec.default_latency_spec();
        assert!(spec.validate().is_ok());
        assert!(spec.nominal_downlink_ms() > 0.0);
        assert!(codec.max_supported_sample_rate_hz() >= 8_000);
        assert!(!codec.label_zh().is_empty());
    }

    assert!(
        BluetoothCodec::AptxLowLatency
            .is_compatible_with_profile(BluetoothAudioProfile::A2dpStereoOutput)
    );
    assert!(
        !BluetoothCodec::Msbc.is_compatible_with_profile(BluetoothAudioProfile::A2dpStereoOutput)
    );
    assert!(
        BluetoothCodec::Lc3.is_compatible_with_profile(BluetoothAudioProfile::LeAudioUnicastDuplex)
    );

    let bad_spec = CodecLatencySpec {
        codec: BluetoothCodec::Sbc,
        frame_duration_ms: 2.0,
        encoder_lookahead_ms: 5.0,
        air_transport_min_ms: 100.0,
        air_transport_typical_ms: 80.0,
        air_transport_max_ms: 120.0,
        decoder_buffer_ms: 10.0,
        jitter_buffer_default_ms: 10.0,
        uplink_typical_ms: 0.0,
    };
    assert!(matches!(
        bad_spec.validate(),
        Err(BluetoothGuardError::InvalidCodecSpec(_))
    ));

    assert!(
        BluetoothTransportHostStack::LinuxPipeWire
            .os_stack_overhead_ms(BluetoothAudioProfile::LeAudioUnicastOutput)
            < BluetoothTransportHostStack::WindowsWasapi
                .os_stack_overhead_ms(BluetoothAudioProfile::A2dpStereoOutput)
    );
    assert!(BluetoothTransportHostStack::WindowsWasapi.auto_hfp_switch_risk_score() >= 90);
    assert!(
        !BluetoothTransportHostStack::MacOsCoreAudio
            .label_zh()
            .is_empty()
    );
}

#[test]
fn test_device_descriptor_validation() {
    let mut bad_bt_mic = make_input(
        "bt-mic",
        "蓝牙麦",
        InputDeviceKind::BluetoothHeadsetMic,
        None,
        15.0,
        true,
        false,
        false,
    );
    assert!(matches!(
        bad_bt_mic.validate(),
        Err(BluetoothGuardError::InvalidDeviceDescriptor(_))
    ));

    bad_bt_mic.bluetooth_address = Some("AA:BB:CC:DD:EE:01".to_string());
    assert!(bad_bt_mic.validate().is_ok());

    let mut bad_out = make_bt_output(
        BluetoothAudioProfile::A2dpStereoOutput,
        BluetoothCodec::Aac,
        false,
    );
    bad_out.packet_loss_ratio = 1.5;
    assert!(matches!(
        bad_out.validate(),
        Err(BluetoothGuardError::InvalidDeviceDescriptor(_))
    ));

    bad_out.packet_loss_ratio = 0.02;
    bad_out.battery_percent = Some(120);
    assert!(matches!(
        bad_out.validate(),
        Err(BluetoothGuardError::InvalidDeviceDescriptor(_))
    ));
}

#[test]
fn test_a2dp_hfp_conflict_blocks_and_locks_wired_mic() {
    let Some(mut engine) = assert_ok(BluetoothAudioLatencyGuardEngine::new(
        BluetoothGuardConfig::studio_overdub_strict(),
    )) else {
        return;
    };

    let output = make_bt_output(
        BluetoothAudioProfile::A2dpStereoOutput,
        BluetoothCodec::Aac,
        false,
    );
    if assert_ok(engine.set_output_device(output, 100)).is_none() {
        return;
    }

    let bt_mic = make_input(
        "bt-mic-01",
        "AirStudio Pro 免提麦克风",
        InputDeviceKind::BluetoothHeadsetMic,
        Some("AA:BB:CC:DD:EE:01"),
        28.0,
        true,
        false,
        false,
    );
    let builtin_mic = make_input(
        "builtin-01",
        "笔记本内置阵列麦克风",
        InputDeviceKind::BuiltInLaptopMic,
        None,
        6.5,
        true,
        false,
        false,
    );
    let wired_mic = make_input(
        "wired-01",
        "Focus 接口 XLR-1 话放",
        InputDeviceKind::WiredAudioInterface,
        None,
        3.2,
        true,
        false,
        false,
    );

    if assert_ok(engine.register_input_device(bt_mic)).is_none()
        || assert_ok(engine.register_input_device(builtin_mic)).is_none()
        || assert_ok(engine.register_input_device(wired_mic)).is_none()
        || assert_ok(engine.select_requested_input("bt-mic-01")).is_none()
    {
        return;
    }

    let Some(eval) =
        assert_ok(engine.transition_session_state(RecordingSessionState::Recording, 200))
    else {
        return;
    };

    assert_eq!(
        eval.decision,
        GuardDecisionAction::BlockHfpAndLockFallbackMic
    );
    assert_eq!(
        eval.effective_output_profile,
        BluetoothAudioProfile::A2dpStereoOutput
    );
    assert_eq!(engine.locked_fallback_input_id(), Some("wired-01"));
    assert_eq!(
        engine.locked_output_profile(),
        Some(BluetoothAudioProfile::A2dpStereoOutput)
    );
    assert!(eval.monitoring.should_mute_software_monitoring);
    assert!(eval.monitoring.allow_hardware_direct_monitor);

    let has_hfp_conflict = eval.conflicts.iter().any(|c| {
        c.kind == ProfileConflictKind::SameDeviceA2dpToHfpDowngrade
            && c.severity == ConflictSeverity::Blocking
    });
    assert!(has_hfp_conflict);

    let Some(mic_sel) = eval.mic_selection else {
        assert!(false, "应当生成回退麦克风选择结果");
        return;
    };
    assert!(mic_sel.fallback_triggered);
    assert_eq!(mic_sel.selected_input_id, "wired-01");
    assert!(mic_sel.lock_a2dp_output_profile);

    assert!(engine.validate_invariants().is_ok());

    let Some(idle_eval) =
        assert_ok(engine.transition_session_state(RecordingSessionState::Idle, 300))
    else {
        return;
    };
    assert_eq!(idle_eval.session_state, RecordingSessionState::Idle);
    assert_eq!(engine.locked_fallback_input_id(), None);
    assert_eq!(engine.locked_output_profile(), None);
    assert!(engine.validate_invariants().is_ok());
}

#[test]
fn test_fallback_mic_priority_and_user_pin() {
    let mut cfg = BluetoothGuardConfig::studio_overdub_strict();
    cfg.prefer_wired_over_builtin_mic = false;
    let Some(mut engine) = assert_ok(BluetoothAudioLatencyGuardEngine::new(cfg)) else {
        return;
    };

    let wired = make_input(
        "wired-01",
        "有线声卡",
        InputDeviceKind::WiredAudioInterface,
        None,
        3.0,
        true,
        false,
        false,
    );
    let builtin = make_input(
        "builtin-01",
        "内置麦",
        InputDeviceKind::BuiltInLaptopMic,
        None,
        5.0,
        true,
        false,
        false,
    );
    let usb_pinned = make_input(
        "usb-01",
        "USB 电容麦",
        InputDeviceKind::UsbCondenserMic,
        None,
        4.0,
        true,
        false,
        true,
    );
    let loopback = make_input(
        "loop-01",
        "虚拟内录",
        InputDeviceKind::VirtualLoopback,
        None,
        1.0,
        true,
        false,
        true,
    );

    if assert_ok(engine.register_input_device(wired)).is_none()
        || assert_ok(engine.register_input_device(builtin)).is_none()
        || assert_ok(engine.register_input_device(loopback)).is_none()
    {
        return;
    }

    let chosen_first = engine
        .select_best_fallback_mic()
        .map(|d| d.device_id.as_str());
    assert_eq!(chosen_first, Some("builtin-01"));

    if assert_ok(engine.register_input_device(usb_pinned)).is_none() {
        return;
    }
    let chosen_pinned = engine
        .select_best_fallback_mic()
        .map(|d| d.device_id.as_str());
    assert_eq!(chosen_pinned, Some("usb-01"));

    if assert_ok(engine.set_input_connected("usb-01", false)).is_none() {
        return;
    }
    let chosen_after_unplug = engine
        .select_best_fallback_mic()
        .map(|d| d.device_id.as_str());
    assert_eq!(chosen_after_unplug, Some("builtin-01"));

    assert!(engine.remove_input_device("builtin-01"));
    let chosen_after_remove = engine
        .select_best_fallback_mic()
        .map(|d| d.device_id.as_str());
    assert_eq!(chosen_after_remove, Some("wired-01"));
}

#[test]
fn test_block_recording_when_no_safe_fallback_mic() {
    let Some(mut engine) = assert_ok(BluetoothAudioLatencyGuardEngine::new(
        BluetoothGuardConfig::studio_overdub_strict(),
    )) else {
        return;
    };

    let output = make_bt_output(
        BluetoothAudioProfile::A2dpStereoOutput,
        BluetoothCodec::Sbc,
        false,
    );
    let bt_mic = make_input(
        "bt-mic",
        "蓝牙耳机麦",
        InputDeviceKind::BluetoothHeadsetMic,
        Some("AA:BB:CC:DD:EE:01"),
        25.0,
        true,
        false,
        false,
    );
    let muted_builtin = make_input(
        "builtin-muted",
        "已静音内置麦",
        InputDeviceKind::BuiltInLaptopMic,
        None,
        5.0,
        true,
        true,
        false,
    );

    if assert_ok(engine.set_output_device(output, 10)).is_none()
        || assert_ok(engine.register_input_device(bt_mic)).is_none()
        || assert_ok(engine.register_input_device(muted_builtin)).is_none()
        || assert_ok(engine.select_requested_input("bt-mic")).is_none()
    {
        return;
    }

    let Some(eval) = assert_ok(engine.transition_session_state(RecordingSessionState::Armed, 20))
    else {
        return;
    };

    assert_eq!(eval.decision, GuardDecisionAction::BlockRecordingNoSafeMic);
    assert!(eval.mic_selection.is_none());
    assert!(
        eval.conflicts
            .iter()
            .any(|c| c.kind == ProfileConflictKind::NoNonBluetoothFallbackMic)
    );
    assert_eq!(engine.telemetry_snapshot().recording_blocks_no_mic, 1);
}

#[test]
fn test_le_audio_duplex_allowed_when_policy_permits() {
    let Some(mut engine) = assert_ok(BluetoothAudioLatencyGuardEngine::new(
        BluetoothGuardConfig::mobile_le_audio_balanced(),
    )) else {
        return;
    };

    let output = make_bt_output(
        BluetoothAudioProfile::LeAudioUnicastOutput,
        BluetoothCodec::Lc3,
        true,
    );
    let bt_mic = make_input(
        "bt-le-mic",
        "LE Audio 耳机麦克风",
        InputDeviceKind::BluetoothHeadsetMic,
        Some("AA:BB:CC:DD:EE:01"),
        12.0,
        true,
        false,
        false,
    );

    if assert_ok(engine.set_output_device(output, 10)).is_none()
        || assert_ok(engine.register_input_device(bt_mic)).is_none()
        || assert_ok(engine.select_requested_input("bt-le-mic")).is_none()
    {
        return;
    }

    let Some(eval) =
        assert_ok(engine.transition_session_state(RecordingSessionState::Overdubbing, 20))
    else {
        return;
    };

    assert_eq!(
        eval.decision,
        GuardDecisionAction::AllowLeAudioDuplexWithCompensation
    );
    assert_eq!(
        eval.effective_output_profile,
        BluetoothAudioProfile::LeAudioUnicastDuplex
    );
    assert_eq!(eval.effective_codec, BluetoothCodec::Lc3);
    assert!(eval.latency.total_round_trip_ms < 120.0);
}

#[test]
fn test_prompt_confirm_and_allow_degraded_hfp_policies() {
    let Some(mut engine) = assert_ok(BluetoothAudioLatencyGuardEngine::new(
        BluetoothGuardConfig::podcast_quick_capture(),
    )) else {
        return;
    };

    let output = make_bt_output(
        BluetoothAudioProfile::A2dpStereoOutput,
        BluetoothCodec::Sbc,
        false,
    );
    let bt_mic = make_input(
        "bt-mic",
        "蓝牙耳机麦",
        InputDeviceKind::BluetoothHeadsetMic,
        Some("AA:BB:CC:DD:EE:01"),
        25.0,
        true,
        false,
        false,
    );
    let builtin = make_input(
        "builtin",
        "主机内置麦",
        InputDeviceKind::BuiltInLaptopMic,
        None,
        5.0,
        true,
        false,
        false,
    );

    if assert_ok(engine.set_output_device(output, 10)).is_none()
        || assert_ok(engine.register_input_device(bt_mic)).is_none()
        || assert_ok(engine.register_input_device(builtin)).is_none()
        || assert_ok(engine.select_requested_input("bt-mic")).is_none()
    {
        return;
    }

    let Some(confirm_eval) =
        assert_ok(engine.transition_session_state(RecordingSessionState::Recording, 20))
    else {
        return;
    };
    assert_eq!(
        confirm_eval.decision,
        GuardDecisionAction::RequireUserConfirmation
    );

    let mut degraded_cfg = BluetoothGuardConfig::podcast_quick_capture();
    degraded_cfg.hfp_guard_policy = HfpDownsampleGuardPolicy::AllowDegradedHfpWithWarning;
    if assert_ok(engine.update_config(degraded_cfg, 30)).is_none() {
        return;
    }

    let Some(degraded_eval) = assert_ok(engine.evaluate_current_route(40)) else {
        return;
    };
    assert_eq!(
        degraded_eval.effective_output_profile,
        BluetoothAudioProfile::HfpHandsFreeMsbc
    );
    assert!(
        degraded_eval
            .conflicts
            .iter()
            .any(|c| c.kind == ProfileConflictKind::StereoOutputCollapsedToMono)
    );
    assert!(
        degraded_eval
            .conflicts
            .iter()
            .any(|c| c.kind == ProfileConflictKind::SampleRateCollapseBelowProject)
    );
}

#[test]
fn test_profile_switch_request_guard() {
    let Some(mut engine) = assert_ok(BluetoothAudioLatencyGuardEngine::new(
        BluetoothGuardConfig::studio_overdub_strict(),
    )) else {
        return;
    };

    let output = make_bt_output(
        BluetoothAudioProfile::A2dpStereoOutput,
        BluetoothCodec::AptxLowLatency,
        true,
    );
    if assert_ok(engine.set_output_device(output, 10)).is_none() {
        return;
    }
    if assert_ok(engine.transition_session_state(RecordingSessionState::Recording, 20)).is_none() {
        return;
    }

    let Some(blocked) = assert_ok(engine.evaluate_profile_switch_request(
        BluetoothAudioProfile::HfpHandsFreeMsbc,
        BluetoothCodec::Msbc,
        30,
    )) else {
        return;
    };
    assert!(!blocked.allowed);
    assert!(blocked.blocked_hfp_downgrade);
    assert_eq!(
        blocked.effective_profile,
        BluetoothAudioProfile::A2dpStereoOutput
    );

    let Some(incompat) = assert_ok(engine.evaluate_profile_switch_request(
        BluetoothAudioProfile::A2dpStereoOutput,
        BluetoothCodec::Msbc,
        40,
    )) else {
        return;
    };
    assert!(!incompat.allowed);
    assert!(!incompat.blocked_hfp_downgrade);

    let Some(le_switch) = assert_ok(engine.evaluate_profile_switch_request(
        BluetoothAudioProfile::LeAudioUnicastOutput,
        BluetoothCodec::Lc3,
        50,
    )) else {
        return;
    };
    assert!(le_switch.allowed);
    assert_eq!(
        le_switch.effective_profile,
        BluetoothAudioProfile::LeAudioUnicastOutput
    );
    assert_eq!(le_switch.effective_codec, BluetoothCodec::Lc3);
}

#[test]
fn test_codec_latency_ordering_and_rf_degradation() {
    let Some(mut engine) = assert_ok(BluetoothAudioLatencyGuardEngine::new(
        BluetoothGuardConfig::studio_overdub_strict(),
    )) else {
        return;
    };

    let mut output = make_bt_output(
        BluetoothAudioProfile::A2dpStereoOutput,
        BluetoothCodec::Sbc,
        true,
    );
    if assert_ok(engine.set_output_device(output.clone(), 10)).is_none() {
        return;
    }

    let Some(table) = assert_ok(engine.estimate_codec_comparison_table(4.0)) else {
        return;
    };
    let (Some(lc3), Some(aptx_ll), Some(sbc), Some(aac), Some(ldac)) = (
        table.get(&BluetoothCodec::Lc3),
        table.get(&BluetoothCodec::AptxLowLatency),
        table.get(&BluetoothCodec::Sbc),
        table.get(&BluetoothCodec::Aac),
        table.get(&BluetoothCodec::Ldac),
    ) else {
        assert!(false, "编解码器对比表缺少关键条目");
        return;
    };

    assert!(lc3.total_round_trip_ms < aptx_ll.total_round_trip_ms);
    assert!(aptx_ll.total_round_trip_ms < sbc.total_round_trip_ms);
    assert!(sbc.total_round_trip_ms < aac.total_round_trip_ms);
    assert!(aac.total_round_trip_ms < ldac.total_round_trip_ms);

    let baseline_sbc_ms = sbc.total_round_trip_ms;

    output.rf_rssi_dbm = -86;
    output.packet_loss_ratio = 0.06;
    if assert_ok(engine.set_output_device(output, 20)).is_none() {
        return;
    }

    let Some(degraded_eval) = assert_ok(engine.evaluate_current_route(30)) else {
        return;
    };
    assert!(degraded_eval.latency.total_round_trip_ms > baseline_sbc_ms + 20.0);
    assert!(
        degraded_eval
            .conflicts
            .iter()
            .any(|c| c.kind == ProfileConflictKind::RfLinkInstabilityJitterRisk)
    );
}

#[test]
fn test_loopback_calibration_and_compensation_clamping() {
    let mut cfg = BluetoothGuardConfig::studio_overdub_strict();
    cfg.max_compensated_offset_ms = 120.0;
    let Some(mut engine) = assert_ok(BluetoothAudioLatencyGuardEngine::new(cfg)) else {
        return;
    };

    let output = make_bt_output(
        BluetoothAudioProfile::A2dpStereoOutput,
        BluetoothCodec::Aac,
        false,
    );
    if assert_ok(engine.set_output_device(output, 10)).is_none() {
        return;
    }

    let Some(clamped_eval) = assert_ok(engine.evaluate_current_route(20)) else {
        return;
    };
    assert!(clamped_eval.latency.clamped_by_max_compensation);
    assert!((clamped_eval.latency.compensation_offset_ms - 120.0).abs() < 1e-6);

    if assert_ok(engine.apply_loopback_calibration(74.5, 30)).is_none() {
        return;
    }
    let Some(cal_eval) = assert_ok(engine.evaluate_current_route(40)) else {
        return;
    };
    assert!(!cal_eval.latency.clamped_by_max_compensation);
    assert!((cal_eval.latency.compensation_offset_ms - 74.5).abs() < 1e-6);

    assert!(matches!(
        engine.apply_loopback_calibration(-5.0, 50),
        Err(BluetoothGuardError::InvalidCalibrationValue(_))
    ));

    engine.clear_loopback_calibration();
    let mut manual_cfg = engine.config().clone();
    manual_cfg.compensation_mode = LatencyCompensationMode::ManualFixedOffsetMs;
    manual_cfg.manual_offset_ms = 50.0;
    if assert_ok(engine.update_config(manual_cfg, 60)).is_none() {
        return;
    }
    let Some(manual_eval) = assert_ok(engine.evaluate_current_route(70)) else {
        return;
    };
    assert!((manual_eval.latency.compensation_offset_ms - 50.0).abs() < 1e-6);

    let mut disabled_cfg = engine.config().clone();
    disabled_cfg.compensation_mode = LatencyCompensationMode::Disabled;
    if assert_ok(engine.update_config(disabled_cfg, 80)).is_none() {
        return;
    }
    let Some(disabled_eval) = assert_ok(engine.evaluate_current_route(90)) else {
        return;
    };
    assert_eq!(disabled_eval.latency.compensation_offset_samples, 0);
}

#[test]
fn test_monitoring_mute_policies_and_direct_hardware_advice() {
    let mut cfg = BluetoothGuardConfig::studio_overdub_strict();
    let output = make_bt_output(
        BluetoothAudioProfile::A2dpStereoOutput,
        BluetoothCodec::Sbc,
        false,
    );
    let Some(est) = assert_ok(estimate_bluetooth_round_trip_latency(
        &cfg,
        &output,
        BluetoothAudioProfile::A2dpStereoOutput,
        BluetoothCodec::Sbc,
        3.0,
        None,
    )) else {
        return;
    };

    let auto_advice =
        build_monitoring_advice(&cfg, &est, Some(InputDeviceKind::WiredAudioInterface));
    assert!(auto_advice.should_mute_software_monitoring);
    assert!(auto_advice.allow_hardware_direct_monitor);
    assert!(auto_advice.enable_visual_metronome_cue);
    assert_eq!(auto_advice.latency_tier, LatencyTier::SevereSlapback);
    assert!(!auto_advice.banner_title_zh.is_empty());
    assert!(!auto_advice.banner_detail_zh.is_empty());

    cfg.monitoring_policy = InputMonitoringMutePolicy::AllowWithLatencyWarning;
    let warn_advice = build_monitoring_advice(&cfg, &est, Some(InputDeviceKind::BuiltInLaptopMic));
    assert!(!warn_advice.should_mute_software_monitoring);
    assert!(!warn_advice.allow_hardware_direct_monitor);
    assert!(warn_advice.enable_visual_metronome_cue);

    cfg.monitoring_policy = InputMonitoringMutePolicy::DirectHardwareMonitorOnly;
    let hw_advice = build_monitoring_advice(&cfg, &est, Some(InputDeviceKind::UsbCondenserMic));
    assert!(hw_advice.should_mute_software_monitoring);
    assert!(hw_advice.allow_hardware_direct_monitor);
}

#[test]
fn test_deterministic_fingerprint_and_audit_log() {
    let Some(mut engine) = assert_ok(BluetoothAudioLatencyGuardEngine::new(
        BluetoothGuardConfig::studio_overdub_strict(),
    )) else {
        return;
    };
    let output = make_bt_output(
        BluetoothAudioProfile::A2dpStereoOutput,
        BluetoothCodec::AptxLowLatency,
        false,
    );
    if assert_ok(engine.set_output_device(output, 100)).is_none() {
        return;
    }

    let Some(eval_a) = assert_ok(engine.evaluate_current_route(200)) else {
        return;
    };
    let Some(eval_b) = assert_ok(engine.evaluate_current_route(300)) else {
        return;
    };
    assert_eq!(eval_a.fingerprint_fnv1a64, eval_b.fingerprint_fnv1a64);
    assert!(
        engine
            .audit_records()
            .iter()
            .any(|rec| rec.kind == GuardAuditEventKind::Evaluated)
    );
    assert_eq!(engine.telemetry_snapshot().evaluations_count, 2);
    assert!(engine.output_device().is_some());
}
