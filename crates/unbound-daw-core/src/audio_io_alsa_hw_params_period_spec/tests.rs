use super::*;
use std::collections::BTreeSet;

fn sample_capabilities(device_id: &str, alignment: PeriodAlignmentMode) -> AlsaHwCapabilities {
    let mut rates = BTreeSet::new();
    rates.insert(44_100);
    rates.insert(48_000);
    rates.insert(96_000);

    let mut formats = BTreeSet::new();
    formats.insert(AlsaPcmFormat::S16Le);
    formats.insert(AlsaPcmFormat::S24ThreeLe);
    formats.insert(AlsaPcmFormat::S32Le);
    formats.insert(AlsaPcmFormat::Float32Le);

    let mut access_modes = BTreeSet::new();
    access_modes.insert(AlsaAccessMode::MmapInterleaved);
    access_modes.insert(AlsaAccessMode::RwInterleaved);

    AlsaHwCapabilities {
        device_id: String::from(device_id),
        direction: AlsaStreamDirection::Playback,
        supported_rates_hz: rates,
        supported_formats: formats,
        supported_access_modes: access_modes,
        min_channels: 2,
        max_channels: 8,
        min_period_frames: 64,
        max_period_frames: 1024,
        min_periods: 2,
        max_periods: 8,
        max_buffer_frames: 4096,
        period_alignment: alignment,
    }
}

fn sample_policy() -> XrunRecoveryPolicy {
    XrunRecoveryPolicy {
        window_millis: 10_000,
        warn_xrun_count: 1,
        escalate_period_xrun_count: 3,
        reopen_xrun_count: 6,
        halt_xrun_count: 10,
        max_consecutive_xruns: 3,
        cooldown_millis: 2_000,
        prefer_increase_periods_first: true,
        enable_silence_fill: true,
    }
}

#[test]
fn negotiate_exact_hw_params_and_sw_thresholds() {
    let caps = sample_capabilities("hw:0,0", PeriodAlignmentMode::PowerOfTwo);
    let req = AlsaHwParamsRequest {
        device_id: String::from("hw:0,0"),
        sample_rate_hz: 48_000,
        channels: 2,
        format: AlsaPcmFormat::Float32Le,
        access_mode: AlsaAccessMode::MmapInterleaved,
        desired_period_frames: 128,
        desired_periods: 3,
        max_latency_micros: Some(10_000),
        allow_clamp: false,
    };

    let res = negotiate_hw_params(&caps, &req, true);
    assert!(res.is_ok());
    if let Ok(params) = res {
        assert_eq!(params.period_frames, 128);
        assert_eq!(params.periods, 3);
        assert_eq!(params.buffer_frames, 384);
        assert_eq!(params.period_bytes, 1024);
        assert_eq!(params.buffer_bytes, 3072);
        assert_eq!(params.period_latency_micros, 2_667);
        assert_eq!(params.buffer_latency_micros, 8_000);
        assert!(!params.clamped_period);
        assert!(!params.clamped_periods);
        assert_eq!(params.sw_thresholds.avail_min_frames, 128);
        assert_eq!(params.sw_thresholds.start_threshold_frames, 256);
        assert_eq!(params.sw_thresholds.stop_threshold_frames, 384);
        assert_eq!(params.sw_thresholds.silence_threshold_frames, 128);
        assert_eq!(params.sw_thresholds.silence_size_frames, 128);
    }
}

#[test]
fn clamp_power_of_two_and_buffer_limit() {
    let caps = sample_capabilities("hw:1,0", PeriodAlignmentMode::PowerOfTwo);
    let req = AlsaHwParamsRequest {
        device_id: String::from("hw:1,0"),
        sample_rate_hz: 48_000,
        channels: 2,
        format: AlsaPcmFormat::S32Le,
        access_mode: AlsaAccessMode::MmapInterleaved,
        desired_period_frames: 700,
        desired_periods: 8,
        max_latency_micros: None,
        allow_clamp: true,
    };

    let res = negotiate_hw_params(&caps, &req, false);
    assert!(res.is_ok());
    if let Ok(params) = res {
        assert_eq!(params.period_frames, 1024);
        assert_eq!(params.periods, 4);
        assert_eq!(params.buffer_frames, 4096);
        assert!(params.clamped_period);
        assert!(params.clamped_periods);
        assert_eq!(params.sw_thresholds.silence_threshold_frames, 0);
        assert_eq!(params.sw_thresholds.silence_size_frames, 0);
    }
}

#[test]
fn reject_unaligned_or_budget_exceeded_with_chinese_errors() {
    let caps = sample_capabilities("hw:0,0", PeriodAlignmentMode::FixedStep(32));
    let unaligned_req = AlsaHwParamsRequest {
        device_id: String::from("hw:0,0"),
        sample_rate_hz: 48_000,
        channels: 2,
        format: AlsaPcmFormat::S16Le,
        access_mode: AlsaAccessMode::RwInterleaved,
        desired_period_frames: 100,
        desired_periods: 2,
        max_latency_micros: None,
        allow_clamp: false,
    };
    let err1 = negotiate_hw_params(&caps, &unaligned_req, false);
    assert!(matches!(
        err1,
        Err(AlsaHwParamsError::PeriodNotAligned { frames: 100 })
    ));
    if let Err(e) = err1 {
        assert!(e.to_string().contains("对齐约束"));
    }

    let budget_req = AlsaHwParamsRequest {
        device_id: String::from("hw:0,0"),
        sample_rate_hz: 48_000,
        channels: 2,
        format: AlsaPcmFormat::S16Le,
        access_mode: AlsaAccessMode::RwInterleaved,
        desired_period_frames: 256,
        desired_periods: 4,
        max_latency_micros: Some(5_000),
        allow_clamp: false,
    };
    let err2 = negotiate_hw_params(&caps, &budget_req, false);
    assert!(matches!(
        err2,
        Err(AlsaHwParamsError::LatencyBudgetExceeded { .. })
    ));
    if let Err(e) = err2 {
        assert!(e.to_string().contains("延迟预算"));
    }
}

#[test]
fn validate_sw_thresholds_rejects_inconsistent_bounds() {
    let bad_stop = AlsaSwThresholdSpec {
        avail_min_frames: 128,
        start_threshold_frames: 256,
        stop_threshold_frames: 128,
        silence_threshold_frames: 0,
        silence_size_frames: 0,
    };
    let res = validate_sw_thresholds(&bad_stop, 128, 384);
    assert!(matches!(
        res,
        Err(AlsaHwParamsError::InvalidSwThreshold { .. })
    ));

    let bad_silence = AlsaSwThresholdSpec {
        avail_min_frames: 128,
        start_threshold_frames: 256,
        stop_threshold_frames: 384,
        silence_threshold_frames: 0,
        silence_size_frames: 64,
    };
    let res2 = validate_sw_thresholds(&bad_silence, 128, 384);
    assert!(matches!(
        res2,
        Err(AlsaHwParamsError::InvalidSwThreshold { .. })
    ));
}

#[test]
fn evaluate_xrun_recovery_escalation_and_cooldown() {
    let caps = sample_capabilities("hw:0,0", PeriodAlignmentMode::PowerOfTwo);
    let req = AlsaHwParamsRequest {
        device_id: String::from("hw:0,0"),
        sample_rate_hz: 48_000,
        channels: 2,
        format: AlsaPcmFormat::Float32Le,
        access_mode: AlsaAccessMode::MmapInterleaved,
        desired_period_frames: 128,
        desired_periods: 2,
        max_latency_micros: None,
        allow_clamp: false,
    };
    let negotiated = negotiate_hw_params(&caps, &req, true);
    assert!(negotiated.is_ok());
    let policy = sample_policy();

    if let Ok(current) = negotiated {
        let events = [
            XrunEventSample {
                timestamp_millis: 10_000,
                kind: XrunKind::Underrun,
                delay_frames: 128,
            },
            XrunEventSample {
                timestamp_millis: 12_000,
                kind: XrunKind::Underrun,
                delay_frames: 128,
            },
            XrunEventSample {
                timestamp_millis: 14_000,
                kind: XrunKind::Overrun,
                delay_frames: 256,
            },
        ];

        let decision = evaluate_xrun_recovery(&caps, &current, &policy, &events, 15_000, None);
        assert!(decision.is_ok());
        if let Ok(dec) = decision {
            assert_eq!(dec.severity, DiagnosticSeverity::Warning);
            assert_eq!(dec.action, XrunRecoveryAction::IncreaseBufferPeriods);
            assert_eq!(dec.xrun_count_in_window, 3);
            assert_eq!(dec.recommended_periods, 3);
            assert_eq!(dec.recommended_period_frames, 128);
            assert_eq!(dec.kind_breakdown.get(&XrunKind::Underrun), Some(&2));
            assert_eq!(dec.kind_breakdown.get(&XrunKind::Overrun), Some(&1));
            assert!(dec.reason_zh.contains("缓冲周期数"));
        }

        let cooled =
            evaluate_xrun_recovery(&caps, &current, &policy, &events, 15_000, Some(14_500));
        assert!(cooled.is_ok());
        if let Ok(dec) = cooled {
            assert_eq!(dec.action, XrunRecoveryAction::PrepareAndSilence);
        }

        let mut prefer_period_policy = policy;
        prefer_period_policy.prefer_increase_periods_first = false;
        let dec_period = evaluate_xrun_recovery(
            &caps,
            &current,
            &prefer_period_policy,
            &events,
            15_000,
            None,
        );
        assert!(dec_period.is_ok());
        if let Ok(dec) = dec_period {
            assert_eq!(dec.action, XrunRecoveryAction::IncreasePeriodSize);
            assert_eq!(dec.recommended_period_frames, 256);
            assert_eq!(dec.recommended_periods, 2);
        }
    }
}

#[test]
fn evaluate_xrun_disconnect_and_suspend() {
    let caps = sample_capabilities("hw:0,0", PeriodAlignmentMode::PowerOfTwo);
    let req = AlsaHwParamsRequest {
        device_id: String::from("hw:0,0"),
        sample_rate_hz: 48_000,
        channels: 2,
        format: AlsaPcmFormat::S32Le,
        access_mode: AlsaAccessMode::MmapInterleaved,
        desired_period_frames: 256,
        desired_periods: 3,
        max_latency_micros: None,
        allow_clamp: false,
    };
    let negotiated = negotiate_hw_params(&caps, &req, false);
    assert!(negotiated.is_ok());
    let policy = sample_policy();

    if let Ok(current) = negotiated {
        let suspend_ev = [XrunEventSample {
            timestamp_millis: 5_000,
            kind: XrunKind::Suspended,
            delay_frames: 0,
        }];
        let res_susp = evaluate_xrun_recovery(&caps, &current, &policy, &suspend_ev, 5_500, None);
        assert!(res_susp.is_ok());
        if let Ok(dec) = res_susp {
            assert_eq!(dec.severity, DiagnosticSeverity::Critical);
            assert_eq!(dec.action, XrunRecoveryAction::ReopenDevice);
        }

        let disc_ev = [XrunEventSample {
            timestamp_millis: 5_000,
            kind: XrunKind::Disconnected,
            delay_frames: 0,
        }];
        let res_disc = evaluate_xrun_recovery(&caps, &current, &policy, &disc_ev, 5_500, None);
        assert!(res_disc.is_ok());
        if let Ok(dec) = res_disc {
            assert_eq!(dec.severity, DiagnosticSeverity::Critical);
            assert_eq!(dec.action, XrunRecoveryAction::HaltStream);
        }
    }
}

#[test]
fn registry_lifecycle_and_audit_pool() {
    let mut reg = AlsaHwSpecRegistry::new();
    let caps_a = sample_capabilities("hw:0,0", PeriodAlignmentMode::PowerOfTwo);
    let caps_b = sample_capabilities("hw:1,0", PeriodAlignmentMode::FixedStep(64));

    assert!(reg.register_capabilities(caps_a.clone()).is_ok());
    assert!(matches!(
        reg.register_capabilities(caps_a),
        Err(AlsaHwParamsError::DuplicateDeviceId { .. })
    ));
    assert!(reg.register_capabilities(caps_b).is_ok());
    assert!(reg.get_capabilities("hw:0,0").is_some());

    let req_a = AlsaHwParamsRequest {
        device_id: String::from("hw:0,0"),
        sample_rate_hz: 48_000,
        channels: 2,
        format: AlsaPcmFormat::Float32Le,
        access_mode: AlsaAccessMode::MmapInterleaved,
        desired_period_frames: 128,
        desired_periods: 2,
        max_latency_micros: None,
        allow_clamp: false,
    };
    let req_b = AlsaHwParamsRequest {
        device_id: String::from("hw:1,0"),
        sample_rate_hz: 48_000,
        channels: 4,
        format: AlsaPcmFormat::S24ThreeLe,
        access_mode: AlsaAccessMode::RwInterleaved,
        desired_period_frames: 192,
        desired_periods: 3,
        max_latency_micros: None,
        allow_clamp: false,
    };

    assert!(reg.negotiate_and_commit(&req_a, true).is_ok());
    assert!(reg.negotiate_and_commit(&req_b, false).is_ok());
    assert!(reg.active_params("hw:1,0").is_some());

    let audit = reg.audit_pool();
    assert_eq!(audit.registered_devices, 2);
    assert_eq!(audit.negotiated_devices, 2);
    assert_eq!(audit.max_buffer_latency_micros, 12_000);
    assert_eq!(audit.device_latencies_micros.get("hw:0,0"), Some(&5_334));
    assert_eq!(audit.device_latencies_micros.get("hw:1,0"), Some(&12_000));

    assert!(reg.remove_device("hw:0,0").is_ok());
    assert!(matches!(
        reg.remove_device("hw:0,0"),
        Err(AlsaHwParamsError::DeviceNotFound { .. })
    ));
}
