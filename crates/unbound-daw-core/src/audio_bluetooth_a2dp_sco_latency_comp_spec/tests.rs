use super::{
    AudioEndpointInfo, AvdtpDelayReport, BluetoothAudioCodec, BluetoothAudioLatencySpecEngine,
    BluetoothLatencyError, BluetoothTransportProfile, CodecLatencyProfile, CompensationSource,
    DiagnosticCode, DiagnosticSeverity, EndpointTransport, InputSwitchAction,
    LatencyCompensationConfig, LatencyCompensationTracker, RecordingRouteRequest,
    RuntimeStreamObservation, ScoFallbackGuard, ScoFallbackPolicy, all_default_codec_profiles,
    codec_display_name_zh,
};

#[test]
fn test_all_codec_latency_profiles_and_sample_conversion() {
    let profiles = all_default_codec_profiles();
    assert_eq!(profiles.len(), 7);

    let sbc = CodecLatencyProfile::default_profile_for(BluetoothAudioCodec::Sbc);
    let aac = CodecLatencyProfile::default_profile_for(BluetoothAudioCodec::Aac);
    let aptx_ll = CodecLatencyProfile::default_profile_for(BluetoothAudioCodec::AptxLowLatency);
    let ldac = CodecLatencyProfile::default_profile_for(BluetoothAudioCodec::Ldac);
    let lc3 = CodecLatencyProfile::default_profile_for(BluetoothAudioCodec::LeAudioLc3);
    let cvsd = CodecLatencyProfile::default_profile_for(BluetoothAudioCodec::ScoCvsd);
    let msbc = CodecLatencyProfile::default_profile_for(BluetoothAudioCodec::ScoMsbc);

    assert!(lc3.total_nominal_ms() < aptx_ll.total_nominal_ms());
    assert!(aptx_ll.total_nominal_ms() < aac.total_nominal_ms());
    assert!(aac.total_nominal_ms() < sbc.total_nominal_ms());
    assert!(sbc.total_nominal_ms() < ldac.total_nominal_ms());

    assert!(lc3.is_low_latency_monitoring_safe(45.0));
    assert!(aptx_ll.is_low_latency_monitoring_safe(45.0));
    assert!(!sbc.is_low_latency_monitoring_safe(45.0));
    assert!(!cvsd.is_low_latency_monitoring_safe(45.0));
    assert!(!msbc.is_low_latency_monitoring_safe(45.0));

    assert_eq!(cvsd.nominal_sample_rate_hz, 8_000);
    assert_eq!(cvsd.channel_count, 1);
    assert_eq!(msbc.nominal_sample_rate_hz, 16_000);
    assert_eq!(msbc.channel_count, 1);

    let sbc_samples = match sbc.total_nominal_samples(48_000) {
        Ok(value) => value,
        Err(err) => {
            assert!(err.to_string().is_empty(), "不应返回错误：{}", err);
            0
        }
    };
    assert_eq!(sbc_samples, 8_640);

    let invalid_rate = sbc.total_nominal_samples(0);
    assert!(matches!(
        invalid_rate,
        Err(BluetoothLatencyError::InvalidSampleRate {
            sample_rate_hz: 0,
            ..
        })
    ));
    if let Err(err) = invalid_rate {
        assert!(err.to_string().contains("采样率无效"));
    }

    assert!(sbc.codec_label_zh().contains("SBC"));
    assert!(codec_display_name_zh(BluetoothAudioCodec::LeAudioLc3).contains("LC3"));
    assert!(codec_display_name_zh(BluetoothAudioCodec::Ldac).contains("LDAC"));
    assert!(codec_display_name_zh(BluetoothAudioCodec::ScoMsbc).contains("16kHz"));
}

#[test]
fn test_avdtp_delay_reporting_smoothing_and_compensation_alignment() {
    let config = LatencyCompensationConfig::default_daw_config();
    let mut tracker = match LatencyCompensationTracker::new(config) {
        Ok(t) => t,
        Err(err) => {
            assert!(err.to_string().is_empty(), "初始化失败：{}", err);
            return;
        }
    };
    assert_eq!(tracker.config().host_sample_rate_hz, 48_000);

    let report_1 = AvdtpDelayReport {
        device_id: String::from("bt-wh1000xm5"),
        codec: BluetoothAudioCodec::Ldac,
        reported_tenths_ms: 1_900,
        host_buffer_latency_ms: 10.0,
        timestamp_ms: 1_000,
        is_avdtp_supported: true,
    };

    let snap_1 = match tracker.process_avdtp_report(&report_1) {
        Ok(s) => s,
        Err(err) => {
            assert!(err.to_string().is_empty(), "首次上报失败：{}", err);
            return;
        }
    };
    assert_eq!(snap_1.source, CompensationSource::AvdtpDelayReport);
    assert!((snap_1.raw_bluetooth_delay_ms - 190.0).abs() < 1e-6);
    assert!((snap_1.smoothed_bluetooth_delay_ms - 190.0).abs() < 1e-6);
    assert!((snap_1.visual_playhead_offset_ms - 200.0).abs() < 1e-6);
    assert_eq!(snap_1.visual_playhead_offset_samples, 9_600);
    assert_eq!(snap_1.recording_alignment_shift_samples, -9_600);
    assert!(tracker.high_latency_devices().contains("bt-wh1000xm5"));
    assert_eq!(tracker.last_timestamp_for("bt-wh1000xm5"), Some(1_000));
    assert!(
        snap_1
            .diagnostics
            .iter()
            .any(|d| d.code == DiagnosticCode::HighMonitoringLatencyWarning)
    );

    let report_spike = AvdtpDelayReport {
        device_id: String::from("bt-wh1000xm5"),
        codec: BluetoothAudioCodec::Ldac,
        reported_tenths_ms: 4_500,
        host_buffer_latency_ms: 10.0,
        timestamp_ms: 2_000,
        is_avdtp_supported: true,
    };
    let snap_spike = match tracker.process_avdtp_report(&report_spike) {
        Ok(s) => s,
        Err(err) => {
            assert!(err.to_string().is_empty(), "突变上报失败：{}", err);
            return;
        }
    };
    assert!((snap_spike.smoothed_bluetooth_delay_ms - 215.0).abs() < 1e-6);
    assert!(
        snap_spike
            .diagnostics
            .iter()
            .any(|d| d.code == DiagnosticCode::AvdtpSlewRateClamped)
    );

    let report_fallback = AvdtpDelayReport {
        device_id: String::from("bt-legacy-sbc"),
        codec: BluetoothAudioCodec::Sbc,
        reported_tenths_ms: 0,
        host_buffer_latency_ms: 5.0,
        timestamp_ms: 3_000,
        is_avdtp_supported: false,
    };
    let snap_fallback = match tracker.process_avdtp_report(&report_fallback) {
        Ok(s) => s,
        Err(err) => {
            assert!(err.to_string().is_empty(), "回退上报失败：{}", err);
            return;
        }
    };
    assert_eq!(snap_fallback.source, CompensationSource::CodecModelFallback);
    assert!((snap_fallback.raw_bluetooth_delay_ms - 180.0).abs() < 1e-6);
    assert!(
        snap_fallback
            .diagnostics
            .iter()
            .any(|d| d.code == DiagnosticCode::AvdtpFallbackToCodecModel)
    );
}

#[test]
fn test_avdtp_out_of_range_clamping_and_config_validation() {
    let mut cfg = LatencyCompensationConfig::default_daw_config();
    cfg.smoothing_alpha = 0.0;
    assert!(matches!(
        LatencyCompensationTracker::new(cfg.clone()),
        Err(BluetoothLatencyError::InvalidParameter {
            field_name: "smoothing_alpha",
            ..
        })
    ));

    cfg.smoothing_alpha = 0.5;
    cfg.max_step_change_ms = -1.0;
    assert!(matches!(
        LatencyCompensationTracker::new(cfg.clone()),
        Err(BluetoothLatencyError::InvalidParameter {
            field_name: "max_step_change_ms",
            ..
        })
    ));

    cfg.max_step_change_ms = 20.0;
    cfg.manual_offset_ms = 600.0;
    assert!(matches!(
        LatencyCompensationTracker::new(cfg.clone()),
        Err(BluetoothLatencyError::InvalidParameter {
            field_name: "manual_offset_ms",
            ..
        })
    ));

    cfg.manual_offset_ms = 0.0;
    cfg.monitoring_warning_threshold_ms = -5.0;
    assert!(matches!(
        LatencyCompensationTracker::new(cfg.clone()),
        Err(BluetoothLatencyError::InvalidParameter {
            field_name: "monitoring_warning_threshold_ms",
            ..
        })
    ));

    cfg.monitoring_warning_threshold_ms = 50.0;
    cfg.max_allowed_avdtp_delay_ms = 10.0;
    assert!(matches!(
        LatencyCompensationTracker::new(cfg.clone()),
        Err(BluetoothLatencyError::InvalidParameter {
            field_name: "max_allowed_avdtp_delay_ms",
            ..
        })
    ));

    let mut tracker =
        match LatencyCompensationTracker::new(LatencyCompensationConfig::default_daw_config()) {
            Ok(t) => t,
            Err(err) => {
                assert!(err.to_string().is_empty(), "初始化失败：{}", err);
                return;
            }
        };

    let mut low_lat_cfg = LatencyCompensationConfig::default_daw_config();
    low_lat_cfg.enable_visual_playhead_comp = false;
    low_lat_cfg.enable_recording_alignment_comp = false;
    assert!(tracker.update_config(low_lat_cfg).is_ok());

    let extreme_report = AvdtpDelayReport {
        device_id: String::from("bt-lc3-buds"),
        codec: BluetoothAudioCodec::LeAudioLc3,
        reported_tenths_ms: 15_000,
        host_buffer_latency_ms: 4.0,
        timestamp_ms: 4_000,
        is_avdtp_supported: true,
    };
    let snap = match tracker.process_avdtp_report(&extreme_report) {
        Ok(s) => s,
        Err(err) => {
            assert!(err.to_string().is_empty(), "极值上报失败：{}", err);
            return;
        }
    };
    assert!((snap.raw_bluetooth_delay_ms - 1_000.0).abs() < 1e-6);
    assert_eq!(snap.visual_playhead_offset_samples, 0);
    assert_eq!(snap.recording_alignment_shift_samples, 0);
    assert!(
        snap.diagnostics
            .iter()
            .any(|d| d.code == DiagnosticCode::AvdtpReportOutOfRange)
    );

    let low_delay_report = AvdtpDelayReport {
        device_id: String::from("bt-lc3-clean"),
        codec: BluetoothAudioCodec::LeAudioLc3,
        reported_tenths_ms: 250,
        host_buffer_latency_ms: 4.0,
        timestamp_ms: 4_500,
        is_avdtp_supported: true,
    };
    let clean_snap = match tracker.process_avdtp_report(&low_delay_report) {
        Ok(s) => s,
        Err(err) => {
            assert!(err.to_string().is_empty(), "低延迟上报失败：{}", err);
            return;
        }
    };
    assert!(!tracker.high_latency_devices().contains("bt-lc3-clean"));
    assert!(clean_snap.diagnostics.is_empty());

    let empty_id_err = tracker.process_avdtp_report(&AvdtpDelayReport {
        device_id: String::from("   "),
        codec: BluetoothAudioCodec::Aac,
        reported_tenths_ms: 1_500,
        host_buffer_latency_ms: 5.0,
        timestamp_ms: 5_000,
        is_avdtp_supported: true,
    });
    assert!(matches!(
        empty_id_err,
        Err(BluetoothLatencyError::EmptyDeviceId { .. })
    ));

    let neg_host_err = tracker.process_avdtp_report(&AvdtpDelayReport {
        device_id: String::from("bt-aac"),
        codec: BluetoothAudioCodec::Aac,
        reported_tenths_ms: 1_500,
        host_buffer_latency_ms: -2.0,
        timestamp_ms: 5_000,
        is_avdtp_supported: true,
    });
    assert!(matches!(
        neg_host_err,
        Err(BluetoothLatencyError::InvalidParameter {
            field_name: "host_buffer_latency_ms",
            ..
        })
    ));
}

#[test]
fn test_sco_fallback_auto_switch_block_and_degraded_policies() {
    let mut guard = ScoFallbackGuard::new();

    assert!(
        guard
            .register_endpoint(AudioEndpointInfo {
                endpoint_id: String::from("out-bt-a2dp"),
                display_name: String::from("WH-1000XM5 立体声"),
                hardware_group_id: String::from("bt-mac-aa-bb"),
                transport: EndpointTransport::BluetoothA2dp,
                sample_rate_hz: 48_000,
                channel_count: 2,
                is_input: false,
                is_available: true,
                priority_score: 50,
            })
            .is_ok()
    );

    assert!(
        guard
            .register_endpoint(AudioEndpointInfo {
                endpoint_id: String::from("in-bt-sco"),
                display_name: String::from("WH-1000XM5 免提通话麦克风"),
                hardware_group_id: String::from("bt-mac-aa-bb"),
                transport: EndpointTransport::BluetoothHfpSco,
                sample_rate_hz: 16_000,
                channel_count: 1,
                is_input: true,
                is_available: true,
                priority_score: 20,
            })
            .is_ok()
    );

    assert!(
        guard
            .register_endpoint(AudioEndpointInfo {
                endpoint_id: String::from("in-builtin-mic"),
                display_name: String::from("笔记本内置阵列麦克风"),
                hardware_group_id: String::from("hw-laptop-mic"),
                transport: EndpointTransport::BuiltInHardware,
                sample_rate_hz: 48_000,
                channel_count: 2,
                is_input: true,
                is_available: true,
                priority_score: 60,
            })
            .is_ok()
    );

    assert!(
        guard
            .register_endpoint(AudioEndpointInfo {
                endpoint_id: String::from("in-usb-interface"),
                display_name: String::from("USB 声卡话放输入 1"),
                hardware_group_id: String::from("hw-usb-scarlett"),
                transport: EndpointTransport::WiredOrUsb,
                sample_rate_hz: 48_000,
                channel_count: 2,
                is_input: true,
                is_available: true,
                priority_score: 90,
            })
            .is_ok()
    );

    assert!(
        guard
            .register_endpoint(AudioEndpointInfo {
                endpoint_id: String::from("in-loopback"),
                display_name: String::from("系统虚拟内录回环"),
                hardware_group_id: String::from("hw-virtual"),
                transport: EndpointTransport::VirtualLoopback,
                sample_rate_hz: 48_000,
                channel_count: 2,
                is_input: true,
                is_available: true,
                priority_score: 10,
            })
            .is_ok()
    );

    assert!(guard.protected_a2dp_outputs().contains("out-bt-a2dp"));

    let auto_decision = match guard.evaluate_recording_route(&RecordingRouteRequest {
        output_endpoint_id: String::from("out-bt-a2dp"),
        requested_input_endpoint_id: String::from("in-bt-sco"),
        software_monitoring_requested: true,
        policy: ScoFallbackPolicy::AutoSwitchToWiredOrBuiltIn,
    }) {
        Ok(d) => d,
        Err(err) => {
            assert!(err.to_string().is_empty(), "自动切换评估失败：{}", err);
            return;
        }
    };
    assert_eq!(auto_decision.action, InputSwitchAction::SwitchInputEndpoint);
    assert_eq!(
        auto_decision.selected_input_id.as_deref(),
        Some("in-usb-interface")
    );
    assert!(auto_decision.output_profile_preserved);
    assert!(auto_decision.a2dp_sco_drop_detected);
    assert!(auto_decision.software_monitoring_muted);
    assert!(auto_decision.loopback_risk_detected);
    assert!(
        auto_decision
            .diagnostics
            .iter()
            .any(|d| d.code == DiagnosticCode::ScoProfileDropPrevented)
    );

    let block_decision = match guard.evaluate_recording_route(&RecordingRouteRequest {
        output_endpoint_id: String::from("out-bt-a2dp"),
        requested_input_endpoint_id: String::from("in-bt-sco"),
        software_monitoring_requested: false,
        policy: ScoFallbackPolicy::BlockRecordingWithAlert,
    }) {
        Ok(d) => d,
        Err(err) => {
            assert!(err.to_string().is_empty(), "阻止策略评估失败：{}", err);
            return;
        }
    };
    assert_eq!(block_decision.action, InputSwitchAction::BlockRecordingArm);
    assert!(block_decision.selected_input_id.is_none());
    assert!(
        block_decision
            .diagnostics
            .iter()
            .any(|d| d.severity == DiagnosticSeverity::Critical
                && d.code == DiagnosticCode::ScoProfileDropDetected)
    );

    let degraded_decision = match guard.evaluate_recording_route(&RecordingRouteRequest {
        output_endpoint_id: String::from("out-bt-a2dp"),
        requested_input_endpoint_id: String::from("in-bt-sco"),
        software_monitoring_requested: true,
        policy: ScoFallbackPolicy::AllowScoWithDegradedWarning,
    }) {
        Ok(d) => d,
        Err(err) => {
            assert!(err.to_string().is_empty(), "降级放行评估失败：{}", err);
            return;
        }
    };
    assert_eq!(
        degraded_decision.action,
        InputSwitchAction::AllowDegradedSco
    );
    assert!(!degraded_decision.output_profile_preserved);
    assert!(degraded_decision.software_monitoring_muted);
    assert!(
        degraded_decision
            .diagnostics
            .iter()
            .any(|d| d.code == DiagnosticCode::DegradedScoRecordingActive)
    );

    let loopback_decision = match guard.evaluate_recording_route(&RecordingRouteRequest {
        output_endpoint_id: String::from("out-bt-a2dp"),
        requested_input_endpoint_id: String::from("in-loopback"),
        software_monitoring_requested: true,
        policy: ScoFallbackPolicy::AutoSwitchToWiredOrBuiltIn,
    }) {
        Ok(d) => d,
        Err(err) => {
            assert!(err.to_string().is_empty(), "回环检测评估失败：{}", err);
            return;
        }
    };
    assert_eq!(
        loopback_decision.action,
        InputSwitchAction::KeepCurrentInput
    );
    assert!(loopback_decision.loopback_risk_detected);
    assert!(loopback_decision.software_monitoring_muted);
    assert!(
        loopback_decision
            .diagnostics
            .iter()
            .any(|d| d.code == DiagnosticCode::LoopbackMonitoringMuted)
    );
}

#[test]
fn test_no_alternative_input_runtime_sco_drop_and_engine_summary() {
    let mut engine =
        match BluetoothAudioLatencySpecEngine::new(LatencyCompensationConfig::default_daw_config())
        {
            Ok(e) => e,
            Err(err) => {
                assert!(err.to_string().is_empty(), "引擎初始化失败：{}", err);
                return;
            }
        };

    assert!(
        engine
            .guard_mut()
            .register_endpoint(AudioEndpointInfo {
                endpoint_id: String::from("out-bt-only"),
                display_name: String::from("蓝牙耳机立体声"),
                hardware_group_id: String::from("bt-solo"),
                transport: EndpointTransport::BluetoothA2dp,
                sample_rate_hz: 44_100,
                channel_count: 2,
                is_input: false,
                is_available: true,
                priority_score: 40,
            })
            .is_ok()
    );

    assert!(
        engine
            .guard_mut()
            .register_endpoint(AudioEndpointInfo {
                endpoint_id: String::from("in-bt-only-mic"),
                display_name: String::from("蓝牙耳机麦克风"),
                hardware_group_id: String::from("bt-solo"),
                transport: EndpointTransport::BluetoothHfpSco,
                sample_rate_hz: 16_000,
                channel_count: 1,
                is_input: true,
                is_available: true,
                priority_score: 10,
            })
            .is_ok()
    );

    let no_alt = match engine
        .guard()
        .evaluate_recording_route(&RecordingRouteRequest {
            output_endpoint_id: String::from("out-bt-only"),
            requested_input_endpoint_id: String::from("in-bt-only-mic"),
            software_monitoring_requested: false,
            policy: ScoFallbackPolicy::AutoSwitchToWiredOrBuiltIn,
        }) {
        Ok(d) => d,
        Err(err) => {
            assert!(err.to_string().is_empty(), "无替代输入评估失败：{}", err);
            return;
        }
    };
    assert_eq!(no_alt.action, InputSwitchAction::BlockRecordingArm);
    assert!(
        no_alt
            .diagnostics
            .iter()
            .any(|d| d.code == DiagnosticCode::ScoFallbackNoAlternativeInput)
    );

    let runtime_alert = engine
        .guard()
        .detect_runtime_sco_drop(&RuntimeStreamObservation {
            output_endpoint_id: String::from("out-bt-only"),
            active_profile: BluetoothTransportProfile::HfpScoVoice,
            active_sample_rate_hz: 16_000,
            active_channel_count: 1,
            recording_armed: true,
        });
    assert!(runtime_alert.is_some());
    if let Some(diag) = runtime_alert {
        assert_eq!(diag.severity, DiagnosticSeverity::Critical);
        assert_eq!(diag.code, DiagnosticCode::ScoProfileDropDetected);
        assert!(diag.message_zh.contains("16000 Hz"));
    }

    let ok_observation = engine
        .guard()
        .detect_runtime_sco_drop(&RuntimeStreamObservation {
            output_endpoint_id: String::from("out-bt-only"),
            active_profile: BluetoothTransportProfile::A2dpHighQuality,
            active_sample_rate_hz: 48_000,
            active_channel_count: 2,
            recording_armed: true,
        });
    assert!(ok_observation.is_none());

    let snap = match engine
        .tracker_mut()
        .process_avdtp_report(&AvdtpDelayReport {
            device_id: String::from("bt-solo"),
            codec: BluetoothAudioCodec::Aac,
            reported_tenths_ms: 1_650,
            host_buffer_latency_ms: 8.0,
            timestamp_ms: 9_000,
            is_avdtp_supported: true,
        }) {
        Ok(s) => s,
        Err(err) => {
            assert!(err.to_string().is_empty(), "引擎上报失败：{}", err);
            return;
        }
    };

    assert_eq!(engine.tracker().last_timestamp_for("bt-solo"), Some(9_000));
    let summary = engine.format_chinese_summary(&snap, &no_alt);
    assert!(summary.contains("AVDTP 动态延迟上报"));
    assert!(summary.contains("已阻止录音武装"));

    let missing_err = engine
        .guard()
        .evaluate_recording_route(&RecordingRouteRequest {
            output_endpoint_id: String::from("missing-out"),
            requested_input_endpoint_id: String::from("in-bt-only-mic"),
            software_monitoring_requested: false,
            policy: ScoFallbackPolicy::AutoSwitchToWiredOrBuiltIn,
        });
    assert!(matches!(
        missing_err,
        Err(BluetoothLatencyError::EndpointNotFound { .. })
    ));
    if let Err(err) = missing_err {
        assert!(err.to_string().contains("未找到音频端点"));
    }

    let role_err = engine
        .guard()
        .evaluate_recording_route(&RecordingRouteRequest {
            output_endpoint_id: String::from("in-bt-only-mic"),
            requested_input_endpoint_id: String::from("out-bt-only"),
            software_monitoring_requested: false,
            policy: ScoFallbackPolicy::AutoSwitchToWiredOrBuiltIn,
        });
    assert!(matches!(
        role_err,
        Err(BluetoothLatencyError::InvalidEndpointRole { .. })
    ));
    if let Err(err) = role_err {
        assert!(err.to_string().contains("角色不匹配"));
    }
}
