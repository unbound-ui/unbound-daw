use super::*;

fn sample_wasapi_capabilities() -> DeviceHardwareCapabilities {
    let mut rates = BTreeSet::new();
    rates.insert(44_100);
    rates.insert(48_000);
    rates.insert(96_000);
    rates.insert(192_000);

    let mut formats = BTreeSet::new();
    formats.insert(SampleFormat::Int24Packed);
    formats.insert(SampleFormat::Int24InInt32Lsb);
    formats.insert(SampleFormat::Int32Pcm);
    formats.insert(SampleFormat::Float32Ieee);

    let mut clocks = BTreeSet::new();
    clocks.insert(ClockSource::Internal);
    clocks.insert(ClockSource::ExternalWordClock);

    DeviceHardwareCapabilities {
        device_id: "wasapi-pro-dac-01".to_string(),
        backend: AudioDriverBackend::WasapiExclusiveEventDriven,
        supported_sample_rates: rates,
        supported_formats: formats,
        supported_clocks: clocks,
        min_buffer_frames: 64,
        max_buffer_frames: 2048,
        preferred_buffer_frames: 128,
        granularity: BufferGranularity::FixedStep(16),
        dma_alignment_bytes: 128,
        min_period_hns: 20_000,
        default_period_hns: 30_000,
        max_input_channels: 2,
        max_output_channels: 2,
        base_input_latency_frames: 32,
        base_output_latency_frames: 32,
        supports_output_ready_hint: false,
    }
}

fn sample_asio_capabilities() -> DeviceHardwareCapabilities {
    let mut rates = BTreeSet::new();
    rates.insert(44_100);
    rates.insert(48_000);
    rates.insert(88_200);
    rates.insert(96_000);

    let mut formats = BTreeSet::new();
    formats.insert(SampleFormat::Int32Pcm);
    formats.insert(SampleFormat::Int24InInt32Lsb);

    let mut clocks = BTreeSet::new();
    clocks.insert(ClockSource::Internal);
    clocks.insert(ClockSource::ExternalWordClock);
    clocks.insert(ClockSource::ExternalAdat);

    DeviceHardwareCapabilities {
        device_id: "asio-rme-fireface-ucx".to_string(),
        backend: AudioDriverBackend::Asio,
        supported_sample_rates: rates,
        supported_formats: formats,
        supported_clocks: clocks,
        min_buffer_frames: 32,
        max_buffer_frames: 2048,
        preferred_buffer_frames: 128,
        granularity: BufferGranularity::PowerOfTwo,
        dma_alignment_bytes: 64,
        min_period_hns: 0,
        default_period_hns: 0,
        max_input_channels: 8,
        max_output_channels: 8,
        base_input_latency_frames: 24,
        base_output_latency_frames: 28,
        supports_output_ready_hint: true,
    }
}

#[test]
fn test_wasapi_period_alignment_for_int24_packed_dma_boundary() {
    let caps = sample_wasapi_capabilities();
    let req = StreamNegotiationRequest {
        desired_sample_rate: 48_000,
        desired_buffer_frames: 100,
        preferred_format: Some(SampleFormat::Int24Packed),
        allow_format_fallback: false,
        input_channels: 2,
        output_channels: 2,
        clock_source: ClockSource::Internal,
    };

    let cfg = match negotiate_exclusive_stream(&caps, &req) {
        Ok(c) => c,
        Err(e) => {
            assert!(false, "协商应当成功：{}", e);
            return;
        }
    };

    assert_eq!(cfg.format, SampleFormat::Int24Packed);
    assert_eq!(cfg.alignment.frame_bytes, 6);
    assert_eq!(cfg.alignment.single_buffer_bytes % 128, 0);
    assert_eq!(cfg.alignment.aligned_frames, 128);
    assert!(cfg.alignment.was_adjusted_for_alignment);
    assert_eq!(cfg.alignment.double_buffer_total_frames, 256);
    assert_eq!(cfg.alignment.round_trip_latency_frames, 320);
}

#[test]
fn test_asio_format_fallback_and_power_of_two_alignment() {
    let caps = sample_asio_capabilities();
    let req = StreamNegotiationRequest {
        desired_sample_rate: 96_000,
        desired_buffer_frames: 96,
        preferred_format: Some(SampleFormat::Float32Ieee),
        allow_format_fallback: true,
        input_channels: 4,
        output_channels: 4,
        clock_source: ClockSource::ExternalAdat,
    };

    let cfg = match negotiate_exclusive_stream(&caps, &req) {
        Ok(c) => c,
        Err(e) => {
            assert!(false, "允许位深回退时应协商成功：{}", e);
            return;
        }
    };

    assert_eq!(cfg.format, SampleFormat::Int32Pcm);
    assert_eq!(cfg.alignment.aligned_frames, 128);
    assert!(cfg.output_ready_hint_enabled);
    assert_eq!(cfg.clock_source, ClockSource::ExternalAdat);
}

#[test]
fn test_format_fallback_rejected_when_disallowed() {
    let caps = sample_asio_capabilities();
    let req = StreamNegotiationRequest {
        desired_sample_rate: 48_000,
        desired_buffer_frames: 128,
        preferred_format: Some(SampleFormat::Float32Ieee),
        allow_format_fallback: false,
        input_channels: 2,
        output_channels: 2,
        clock_source: ClockSource::Internal,
    };

    let err = negotiate_exclusive_stream(&caps, &req);
    assert!(matches!(
        err,
        Err(ExclusiveIoError::UnsupportedSampleFormat {
            requested: SampleFormat::Float32Ieee
        })
    ));
}

#[test]
fn test_asio_double_buffer_switch_ping_pong_and_xrun_detection() {
    let caps = sample_asio_capabilities();
    let mut machine = match ExclusiveBufferSwitchMachine::new(
        caps,
        HotRenegotiationPolicy::default(),
        SharedFallbackPolicy::default(),
    ) {
        Ok(m) => m,
        Err(e) => {
            assert!(false, "初始化状态机失败：{}", e);
            return;
        }
    };

    let req = StreamNegotiationRequest {
        desired_sample_rate: 48_000,
        desired_buffer_frames: 128,
        preferred_format: Some(SampleFormat::Int32Pcm),
        allow_format_fallback: false,
        input_channels: 2,
        output_channels: 2,
        clock_source: ClockSource::Internal,
    };

    assert!(machine.prepare_exclusive(&req, 100).is_ok());
    assert_eq!(machine.state(), BufferSwitchState::Prepared);
    assert!(machine.start_streaming(110).is_ok());
    assert_eq!(machine.state(), BufferSwitchState::StreamingExclusive);

    let step1 = match machine.on_buffer_switch(
        &BufferSwitchEvent {
            slot: DoubleBufferSlot::Front,
            sample_position: 128,
            system_time_ns: 1_000_000,
            callback_duration_us: 900,
            direct_process: true,
            output_ready_signaled: true,
        },
        112,
    ) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "首次缓冲切换应成功：{}", e);
            return;
        }
    };
    assert!(!step1.xrun_detected);
    assert_eq!(step1.next_slot, DoubleBufferSlot::Back);

    let step2 = match machine.on_buffer_switch(
        &BufferSwitchEvent {
            slot: DoubleBufferSlot::Back,
            sample_position: 256,
            system_time_ns: 3_667_000,
            callback_duration_us: 3_100,
            direct_process: true,
            output_ready_signaled: true,
        },
        115,
    ) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "第二次缓冲切换应成功：{}", e);
            return;
        }
    };
    assert!(step2.xrun_detected);
    assert_eq!(step2.next_slot, DoubleBufferSlot::Front);
    assert_eq!(machine.telemetry().xrun_count, 1);
    assert_eq!(machine.telemetry().front_switches, 1);
    assert_eq!(machine.telemetry().back_switches, 1);
    assert_eq!(machine.telemetry().output_ready_signals, 2);

    let mismatch = machine.on_buffer_switch(
        &BufferSwitchEvent {
            slot: DoubleBufferSlot::Back,
            sample_position: 384,
            system_time_ns: 6_334_000,
            callback_duration_us: 500,
            direct_process: true,
            output_ready_signaled: false,
        },
        118,
    );
    assert!(matches!(
        mismatch,
        Err(ExclusiveIoError::BufferSwitchSlotMismatch {
            wanted: DoubleBufferSlot::Front,
            actual: DoubleBufferSlot::Back
        })
    ));
}

#[test]
fn test_hot_renegotiation_commit_debounce_and_rollback() {
    let caps = sample_asio_capabilities();
    let mut machine = match ExclusiveBufferSwitchMachine::new(
        caps,
        HotRenegotiationPolicy {
            min_debounce_ms: 100,
            max_consecutive_renegotiations: 3,
            ..HotRenegotiationPolicy::default()
        },
        SharedFallbackPolicy::default(),
    ) {
        Ok(m) => m,
        Err(e) => {
            assert!(false, "状态机初始化失败：{}", e);
            return;
        }
    };

    let req = StreamNegotiationRequest {
        desired_sample_rate: 48_000,
        desired_buffer_frames: 128,
        preferred_format: Some(SampleFormat::Int32Pcm),
        allow_format_fallback: true,
        input_channels: 2,
        output_channels: 2,
        clock_source: ClockSource::Internal,
    };
    assert!(machine.prepare_exclusive(&req, 1000).is_ok());
    assert!(machine.start_streaming(1010).is_ok());

    let planned = match machine.begin_hot_renegotiation(&HotRenegotiationRequest {
        trigger: HotRenegotiationTrigger::AsioSampleRateDidChange,
        target_sample_rate: 96_000,
        target_buffer_frames: 256,
        target_clock_source: Some(ClockSource::ExternalWordClock),
        timestamp_ms: 2000,
    }) {
        Ok(cfg) => cfg,
        Err(e) => {
            assert!(false, "热重协商应成功启动：{}", e);
            return;
        }
    };
    assert_eq!(machine.state(), BufferSwitchState::HotRenegotiating);
    assert_eq!(planned.sample_rate, 96_000);
    assert_eq!(planned.alignment.aligned_frames, 256);

    let committed = match machine.commit_hot_renegotiation(2020) {
        Ok(cfg) => cfg,
        Err(e) => {
            assert!(false, "热重协商提交应成功：{}", e);
            return;
        }
    };
    assert_eq!(machine.state(), BufferSwitchState::StreamingExclusive);
    assert_eq!(committed.sample_rate, 96_000);
    assert_eq!(machine.telemetry().renegotiation_success_count, 1);

    let debounced = machine.begin_hot_renegotiation(&HotRenegotiationRequest {
        trigger: HotRenegotiationTrigger::AsioBufferSizeChange,
        target_sample_rate: 96_000,
        target_buffer_frames: 512,
        target_clock_source: None,
        timestamp_ms: 2050,
    });
    assert!(matches!(
        debounced,
        Err(ExclusiveIoError::RenegotiationDebounced {
            min_interval_ms: 100,
            elapsed_ms: 50
        })
    ));

    assert!(
        machine
            .begin_hot_renegotiation(&HotRenegotiationRequest {
                trigger: HotRenegotiationTrigger::AsioResetRequest,
                target_sample_rate: 44_100,
                target_buffer_frames: 64,
                target_clock_source: Some(ClockSource::Internal),
                timestamp_ms: 2200,
            })
            .is_ok()
    );
    let after_abort = machine.abort_hot_renegotiation(false, 2220);
    assert_eq!(after_abort, Ok(BufferSwitchState::StreamingExclusive));
    assert_eq!(machine.telemetry().renegotiation_abort_count, 1);
    assert_eq!(machine.active_config().map(|c| c.sample_rate), Some(96_000));
    assert_eq!(machine.renegotiation_history().len(), 2);
}

#[test]
fn test_exclusive_preemption_shared_fallback_and_exponential_backoff_reclaim() {
    let caps = sample_wasapi_capabilities();
    let policy = SharedFallbackPolicy {
        enable_shared_fallback: true,
        shared_mix_sample_rate: 48_000,
        shared_mix_period_frames: 480,
        drain_fadeout_frames: 128,
        auto_reclaim_exclusive: true,
        initial_reconnect_backoff_ms: 500,
        max_reconnect_backoff_ms: 2_000,
        backoff_multiplier: 2,
        max_reconnect_attempts: 3,
        exhaustion_cooldown_ms: 10_000,
    };

    let mut machine =
        match ExclusiveBufferSwitchMachine::new(caps, HotRenegotiationPolicy::default(), policy) {
            Ok(m) => m,
            Err(e) => {
                assert!(false, "状态机初始化失败：{}", e);
                return;
            }
        };

    let req = StreamNegotiationRequest {
        desired_sample_rate: 96_000,
        desired_buffer_frames: 256,
        preferred_format: Some(SampleFormat::Int24InInt32Lsb),
        allow_format_fallback: false,
        input_channels: 2,
        output_channels: 2,
        clock_source: ClockSource::Internal,
    };
    assert!(machine.prepare_exclusive(&req, 100).is_ok());
    assert!(machine.start_streaming(110).is_ok());

    let drain_state =
        machine.handle_exclusive_preemption(PreemptionReason::WasapiDeviceInUse, 1_000);
    assert_eq!(drain_state, Ok(BufferSwitchState::DrainingForFallback));

    let shared_cfg = match machine.complete_fallback_to_shared(1_010) {
        Ok(c) => c,
        Err(e) => {
            assert!(false, "降级至共享模式应成功：{}", e);
            return;
        }
    };
    assert_eq!(machine.state(), BufferSwitchState::StreamingSharedFallback);
    assert_eq!(
        shared_cfg.session_mode,
        ExclusiveSessionMode::SharedFallback
    );
    assert_eq!(shared_cfg.format, SampleFormat::Float32Ieee);
    assert_eq!(shared_cfg.sample_rate, 48_000);
    assert_eq!(shared_cfg.resampler_ratio_ppm, 500_000);

    let too_early = machine.poll_exclusive_reconnect(1_200);
    assert!(matches!(
        too_early,
        Err(ExclusiveIoError::ReconnectNotDue {
            now_ms: 1_200,
            next_probe_at_ms: 1_500
        })
    ));

    assert_eq!(machine.poll_exclusive_reconnect(1_500), Ok(true));
    assert_eq!(machine.state(), BufferSwitchState::ReconnectingExclusive);
    assert_eq!(
        machine.report_reconnect_outcome(
            ReconnectProbeOutcome::StillPreempted(PreemptionReason::WasapiDeviceInUse),
            1_510,
        ),
        Ok(BufferSwitchState::StreamingSharedFallback)
    );
    assert_eq!(
        machine.reconnect_schedule().map(|s| s.last_backoff_ms),
        Some(500)
    );

    assert_eq!(machine.poll_exclusive_reconnect(2_010), Ok(true));
    assert_eq!(
        machine.report_reconnect_outcome(
            ReconnectProbeOutcome::StillPreempted(PreemptionReason::WasapiDeviceInUse),
            2_020,
        ),
        Ok(BufferSwitchState::StreamingSharedFallback)
    );
    assert_eq!(
        machine.reconnect_schedule().map(|s| s.last_backoff_ms),
        Some(1_000)
    );

    assert_eq!(machine.poll_exclusive_reconnect(3_020), Ok(true));
    assert_eq!(
        machine.report_reconnect_outcome(
            ReconnectProbeOutcome::StillPreempted(PreemptionReason::WasapiDeviceInUse),
            3_030,
        ),
        Ok(BufferSwitchState::StreamingSharedFallback)
    );
    assert_eq!(
        machine
            .reconnect_schedule()
            .map(|s| (s.exhausted, s.last_backoff_ms)),
        Some((true, 10_000))
    );

    assert_eq!(machine.poll_exclusive_reconnect(13_030), Ok(true));
    assert_eq!(
        machine.report_reconnect_outcome(ReconnectProbeOutcome::ExclusiveAcquired, 13_050),
        Ok(BufferSwitchState::StreamingExclusive)
    );
    assert_eq!(machine.telemetry().exclusive_reclaim_count, 1);
    assert_eq!(machine.telemetry().shared_fallback_count, 1);
    assert_eq!(
        machine.active_config().map(|c| (c.sample_rate, c.format)),
        Some((96_000, SampleFormat::Int24InInt32Lsb))
    );

    let audit = machine.audit_summary();
    assert!(audit.summary_text.contains("独占模式运行中"));
    assert!(audit.summary_text.contains("共享降级 1 次"));
    assert!(audit.summary_text.contains("独占夺回 1 次"));
}

#[test]
fn test_preemption_faults_when_fallback_disabled_or_disconnected() {
    let caps = sample_wasapi_capabilities();
    let policy = SharedFallbackPolicy {
        enable_shared_fallback: false,
        ..SharedFallbackPolicy::default()
    };
    let mut machine =
        match ExclusiveBufferSwitchMachine::new(caps, HotRenegotiationPolicy::default(), policy) {
            Ok(m) => m,
            Err(e) => {
                assert!(false, "初始化失败：{}", e);
                return;
            }
        };
    let req = StreamNegotiationRequest {
        desired_sample_rate: 48_000,
        desired_buffer_frames: 128,
        preferred_format: Some(SampleFormat::Float32Ieee),
        allow_format_fallback: false,
        input_channels: 2,
        output_channels: 2,
        clock_source: ClockSource::Internal,
    };
    assert!(machine.prepare_exclusive(&req, 10).is_ok());
    assert!(machine.start_streaming(20).is_ok());

    let res = machine.handle_exclusive_preemption(PreemptionReason::WasapiDeviceInUse, 30);
    assert!(matches!(
        res,
        Err(ExclusiveIoError::FallbackDisabled(
            PreemptionReason::WasapiDeviceInUse
        ))
    ));
    assert_eq!(machine.state(), BufferSwitchState::Faulted);

    assert!(machine.prepare_exclusive(&req, 40).is_ok());
    assert!(machine.start_streaming(50).is_ok());
    let disc = machine.handle_exclusive_preemption(PreemptionReason::EndpointDisconnected, 60);
    assert!(matches!(
        disc,
        Err(ExclusiveIoError::DeviceUnrecoverable(_))
    ));
    assert_eq!(machine.state(), BufferSwitchState::Faulted);
}

#[test]
fn test_chinese_error_formatting_and_capability_validation() {
    let mut bad_caps = sample_wasapi_capabilities();
    bad_caps.supported_sample_rates.clear();
    let err = bad_caps.validate();
    match err {
        Err(e) => {
            let text = e.to_string();
            assert!(text.contains("硬件能力描述无效"));
            assert!(text.contains("采样率"));
        }
        Ok(()) => {
            assert!(false, "空采样率集合应当校验失败");
        }
    }

    let rate_err = ExclusiveIoError::UnsupportedSampleRate {
        requested: 384_000,
        supported: vec![44_100, 48_000],
    };
    assert!(rate_err.to_string().contains("设备不支持采样率"));
}
