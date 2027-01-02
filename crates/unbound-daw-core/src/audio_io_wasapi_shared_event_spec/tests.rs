use super::{
    AlignmentWarningCode, AuditSeverity, EventCallbackObservation, PeriodAlignmentPolicy,
    ResampleRatio, ResampleStrategy, SharedEnginePeriodCapabilities, SharedEventStreamRequest,
    SharedSampleFormat, StreamDirection, WasapiApiTier, WasapiSharedDeviceRegistry,
    WasapiSharedSpecError, audit_event_callbacks, frames_to_hns, frames_to_micros,
    hns_to_frames_ceil, hns_to_frames_floor, negotiate_shared_event_stream,
};

fn make_ac3_caps(mix_rate_hz: u32) -> SharedEnginePeriodCapabilities {
    let fundamental = if mix_rate_hz == 44_100 { 147 } else { 128 };
    SharedEnginePeriodCapabilities {
        device_id: String::from("wasapi-render-main"),
        direction: StreamDirection::Render,
        api_tier: WasapiApiTier::AudioClient3LowLatency,
        mix_sample_rate_hz: mix_rate_hz,
        mix_channels: 2,
        mix_format: SharedSampleFormat::Float32,
        default_period_frames: fundamental * 4,
        fundamental_period_frames: fundamental,
        min_period_frames: fundamental,
        max_period_frames: fundamental * 8,
        device_buffer_frames: fundamental * 8,
        supports_event_callback: true,
        supports_raw_mode: true,
    }
}

#[test]
fn hns_and_micros_roundtrip_conversions() {
    let hns_res = frames_to_hns(480, 48_000);
    assert_eq!(hns_res, Ok(100_000));
    assert_eq!(hns_to_frames_ceil(100_000, 48_000), Ok(480));
    assert_eq!(hns_to_frames_floor(100_000, 48_000), Ok(480));
    assert_eq!(frames_to_micros(480, 48_000), Ok(10_000));

    assert_eq!(hns_to_frames_floor(26_666, 48_000), Ok(127));
    assert_eq!(hns_to_frames_ceil(26_666, 48_000), Ok(128));
    assert_eq!(
        frames_to_hns(128, 0),
        Err(WasapiSharedSpecError::InvalidSampleRate { sample_rate_hz: 0 })
    );
}

#[test]
fn validate_capabilities_rejects_misaligned_and_invalid_bounds() {
    let mut bad_align = make_ac3_caps(48_000);
    bad_align.default_period_frames = 500;
    let err = bad_align.validate();
    assert!(matches!(
        err,
        Err(WasapiSharedSpecError::PeriodNotAlignedToFundamental {
            frames: 500,
            fundamental_frames: 128,
            ..
        })
    ));

    let mut no_event = make_ac3_caps(48_000);
    no_event.supports_event_callback = false;
    assert!(matches!(
        no_event.validate(),
        Err(WasapiSharedSpecError::EventCallbackUnsupported { .. })
    ));

    let mut small_buf = make_ac3_caps(48_000);
    small_buf.device_buffer_frames = 256;
    assert!(matches!(
        small_buf.validate(),
        Err(WasapiSharedSpecError::DeviceBufferTooSmall {
            buffer_frames: 256,
            required_min_frames: 512,
        })
    ));
}

#[test]
fn negotiate_ac3_native_exact_low_latency_plan() {
    let caps = make_ac3_caps(48_000);
    let req = SharedEventStreamRequest {
        engine_sample_rate_hz: 48_000,
        engine_channels: 2,
        requested_period_frames: 128,
        alignment_policy: PeriodAlignmentPolicy::ExactOrReject,
        resample_strategy: ResampleStrategy::NativeMatchOnly,
        max_roundtrip_latency_us: 10_000,
        event_timeout_multiplier: 4,
        prefer_raw_mode: true,
        resampler_filter_half_length_frames: 0,
    };

    let plan_res = negotiate_shared_event_stream(&caps, &req);
    let Ok(plan) = plan_res else {
        assert!(false, "预期原生低延迟协商成功");
        return;
    };

    assert_eq!(plan.selected_device_period_frames, 128);
    assert_eq!(plan.nominal_engine_frames_per_callback, 128);
    assert_eq!(
        plan.resample_ratio,
        ResampleRatio {
            numerator: 1,
            denominator: 1,
        }
    );
    assert!(plan.is_integer_cycle_aligned);
    assert_eq!(plan.super_period_callbacks, 1);
    assert_eq!(plan.max_phase_jitter_frames, 0);
    assert_eq!(plan.recommended_ring_buffer_frames, 256);
    assert_eq!(plan.period_bytes, 1_024);
    assert_eq!(plan.period_duration_us, 2_667);
    assert_eq!(plan.estimated_total_latency_us, 5_334);
    assert_eq!(plan.event_wait_timeout_ms, 11);
    assert!(!plan.use_wasapi_autoconvert);
    assert!(plan.use_raw_mode);
    assert!(plan.warnings.is_empty());
}

#[test]
fn negotiate_44100_engine_to_48000_mix_fractional_alignment() {
    let caps = make_ac3_caps(48_000);
    let req = SharedEventStreamRequest {
        engine_sample_rate_hz: 44_100,
        engine_channels: 2,
        requested_period_frames: 256,
        alignment_policy: PeriodAlignmentPolicy::SnapNearestFundamental,
        resample_strategy: ResampleStrategy::HostSoftwareResampler,
        max_roundtrip_latency_us: 25_000,
        event_timeout_multiplier: 3,
        prefer_raw_mode: true,
        resampler_filter_half_length_frames: 32,
    };

    let plan_res = negotiate_shared_event_stream(&caps, &req);
    let Ok(plan) = plan_res else {
        assert!(false, "预期 44.1k 到 48k 软件重采样协商成功");
        return;
    };

    assert_eq!(
        plan.resample_ratio,
        ResampleRatio {
            numerator: 160,
            denominator: 147,
        }
    );
    assert_eq!(plan.selected_device_period_frames, 256);
    assert!(!plan.is_integer_cycle_aligned);
    assert_eq!(plan.super_period_callbacks, 5);
    assert_eq!(plan.super_period_device_frames, 1_280);
    assert_eq!(plan.super_period_engine_frames, 1_176);
    assert_eq!(plan.max_phase_jitter_frames, 1);
    assert_eq!(plan.nominal_engine_frames_per_callback, 235);
    assert_eq!(plan.recommended_ring_buffer_frames, 535);
    assert!(
        plan.warnings
            .iter()
            .any(|w| w.code == AlignmentWarningCode::FractionalResampleJitter)
    );
    assert!(
        plan.warnings
            .iter()
            .any(|w| w.code == AlignmentWarningCode::PeriodClampedOrSnapped)
    );
}

#[test]
fn negotiate_ac1_fallback_and_wasapi_autoconvert_warnings() {
    let mut caps = make_ac3_caps(48_000);
    caps.api_tier = WasapiApiTier::AudioClient1;
    caps.supports_raw_mode = false;

    let req = SharedEventStreamRequest {
        engine_sample_rate_hz: 96_000,
        engine_channels: 2,
        requested_period_frames: 256,
        alignment_policy: PeriodAlignmentPolicy::CeilSafeStability,
        resample_strategy: ResampleStrategy::WasapiAutoConvertPcm,
        max_roundtrip_latency_us: 0,
        event_timeout_multiplier: 2,
        prefer_raw_mode: true,
        resampler_filter_half_length_frames: 16,
    };

    let plan_res = negotiate_shared_event_stream(&caps, &req);
    let Ok(plan) = plan_res else {
        assert!(false, "预期经典接口回退协商成功");
        return;
    };

    assert_eq!(plan.selected_device_period_frames, 512);
    assert_eq!(plan.nominal_engine_frames_per_callback, 1_024);
    assert!(plan.is_integer_cycle_aligned);
    assert!(plan.use_wasapi_autoconvert);
    assert!(!plan.use_raw_mode);
    assert!(
        plan.warnings
            .iter()
            .any(|w| w.code == AlignmentWarningCode::AudioClient1FallbackToDefaultPeriod)
    );
    assert!(
        plan.warnings
            .iter()
            .any(|w| w.code == AlignmentWarningCode::WasapiAutoConvertEnabled)
    );
    assert!(
        plan.warnings
            .iter()
            .any(|w| w.code == AlignmentWarningCode::RawModeUnavailableFallback)
    );
}

#[test]
fn negotiate_enforces_exact_policy_native_only_and_latency_budget() {
    let caps = make_ac3_caps(48_000);
    let mismatch_req = SharedEventStreamRequest {
        engine_sample_rate_hz: 44_100,
        engine_channels: 2,
        requested_period_frames: 128,
        alignment_policy: PeriodAlignmentPolicy::SnapNearestFundamental,
        resample_strategy: ResampleStrategy::NativeMatchOnly,
        max_roundtrip_latency_us: 20_000,
        event_timeout_multiplier: 3,
        prefer_raw_mode: false,
        resampler_filter_half_length_frames: 0,
    };
    assert!(matches!(
        negotiate_shared_event_stream(&caps, &mismatch_req),
        Err(WasapiSharedSpecError::SampleRateMismatchDisallowed {
            engine_rate_hz: 44_100,
            mix_rate_hz: 48_000,
        })
    ));

    let exact_req = SharedEventStreamRequest {
        engine_sample_rate_hz: 48_000,
        engine_channels: 2,
        requested_period_frames: 192,
        alignment_policy: PeriodAlignmentPolicy::ExactOrReject,
        resample_strategy: ResampleStrategy::NativeMatchOnly,
        max_roundtrip_latency_us: 20_000,
        event_timeout_multiplier: 3,
        prefer_raw_mode: false,
        resampler_filter_half_length_frames: 0,
    };
    assert!(matches!(
        negotiate_shared_event_stream(&caps, &exact_req),
        Err(WasapiSharedSpecError::ExactPeriodRejected {
            mapped_frames: 192,
            expected_frames: 256,
        })
    ));

    let tight_budget_req = SharedEventStreamRequest {
        engine_sample_rate_hz: 48_000,
        engine_channels: 2,
        requested_period_frames: 256,
        alignment_policy: PeriodAlignmentPolicy::ExactOrReject,
        resample_strategy: ResampleStrategy::NativeMatchOnly,
        max_roundtrip_latency_us: 5_000,
        event_timeout_multiplier: 3,
        prefer_raw_mode: false,
        resampler_filter_half_length_frames: 0,
    };
    assert!(matches!(
        negotiate_shared_event_stream(&caps, &tight_budget_req),
        Err(WasapiSharedSpecError::LatencyBudgetExceeded { .. })
    ));
}

#[test]
fn audit_event_callbacks_detects_healthy_and_faulty_runs() {
    let caps = make_ac3_caps(48_000);
    let req = SharedEventStreamRequest {
        engine_sample_rate_hz: 48_000,
        engine_channels: 2,
        requested_period_frames: 128,
        alignment_policy: PeriodAlignmentPolicy::ExactOrReject,
        resample_strategy: ResampleStrategy::NativeMatchOnly,
        max_roundtrip_latency_us: 10_000,
        event_timeout_multiplier: 4,
        prefer_raw_mode: true,
        resampler_filter_half_length_frames: 0,
    };
    let Ok(plan) = negotiate_shared_event_stream(&caps, &req) else {
        assert!(false, "预期协商成功");
        return;
    };

    let healthy = [
        EventCallbackObservation {
            sequence_index: 1,
            actual_interval_us: 2_660,
            callback_exec_us: 620,
            padding_frames: 128,
            device_buffer_frames: 1_024,
            timed_out: false,
            glitch_detected: false,
        },
        EventCallbackObservation {
            sequence_index: 2,
            actual_interval_us: 2_680,
            callback_exec_us: 700,
            padding_frames: 256,
            device_buffer_frames: 1_024,
            timed_out: false,
            glitch_detected: false,
        },
    ];
    let Ok(ok_report) = audit_event_callbacks(&plan, &healthy) else {
        assert!(false, "预期健康审计成功");
        return;
    };
    assert!(ok_report.passed);
    assert_eq!(ok_report.timeout_count, 0);
    assert_eq!(ok_report.glitch_count, 0);
    assert_eq!(ok_report.overrun_exec_count, 0);
    assert_eq!(ok_report.max_padding_bps, 2_500);
    assert_eq!(
        ok_report.severity_counts.get(&AuditSeverity::Info),
        Some(&1)
    );

    let faulty = [EventCallbackObservation {
        sequence_index: 7,
        actual_interval_us: 4_200,
        callback_exec_us: 2_900,
        padding_frames: 960,
        device_buffer_frames: 1_024,
        timed_out: true,
        glitch_detected: true,
    }];
    let Ok(bad_report) = audit_event_callbacks(&plan, &faulty) else {
        assert!(false, "预期异常审计返回报告");
        return;
    };
    assert!(!bad_report.passed);
    assert_eq!(bad_report.timeout_count, 1);
    assert_eq!(bad_report.glitch_count, 1);
    assert_eq!(bad_report.overrun_exec_count, 1);
    assert!(bad_report.triggered_tags.contains("event_timeout"));
    assert!(bad_report.triggered_tags.contains("stream_glitch"));
    assert!(bad_report.triggered_tags.contains("callback_overrun"));
    assert_eq!(
        bad_report.severity_counts.get(&AuditSeverity::Critical),
        Some(&3)
    );
}

#[test]
fn registry_and_chinese_error_messages_work_as_expected() {
    let mut registry = WasapiSharedDeviceRegistry::new();
    let render_caps = make_ac3_caps(48_000);
    let mut capture_caps = make_ac3_caps(44_100);
    capture_caps.device_id = String::from("wasapi-capture-mic");
    capture_caps.direction = StreamDirection::Capture;

    assert!(registry.register(render_caps.clone()).is_ok());
    assert!(registry.register(capture_caps).is_ok());
    let dup_err = registry.register(render_caps);
    assert!(matches!(
        dup_err,
        Err(WasapiSharedSpecError::DuplicateDeviceId { .. })
    ));
    if let Err(err) = dup_err {
        assert!(err.to_string().contains("重复登记"));
    }

    let render_ids = registry.device_ids_by_direction(StreamDirection::Render);
    assert_eq!(render_ids.len(), 1);
    assert!(render_ids.contains("wasapi-render-main"));

    let req = SharedEventStreamRequest {
        engine_sample_rate_hz: 48_000,
        engine_channels: 2,
        requested_period_frames: 256,
        alignment_policy: PeriodAlignmentPolicy::FloorLowLatency,
        resample_strategy: ResampleStrategy::HostSoftwareResampler,
        max_roundtrip_latency_us: 30_000,
        event_timeout_multiplier: 3,
        prefer_raw_mode: false,
        resampler_filter_half_length_frames: 16,
    };
    let batch = registry.negotiate_all(&req);
    assert_eq!(batch.len(), 2);
    assert!(batch.get("wasapi-render-main").is_some_and(Result::is_ok));
    assert!(batch.get("wasapi-capture-mic").is_some_and(Result::is_ok));

    let missing = registry.negotiate_device("nonexistent", &req);
    assert!(matches!(
        missing,
        Err(WasapiSharedSpecError::DeviceNotFound { .. })
    ));
    if let Err(err) = missing {
        assert!(err.message_zh().contains("未找到"));
    }
}
