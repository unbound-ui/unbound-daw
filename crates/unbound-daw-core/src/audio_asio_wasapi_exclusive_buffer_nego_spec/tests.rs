use std::collections::BTreeSet;

use super::*;

fn sample_studio_device(device_id: &str) -> AudioDeviceCapabilities {
    let mut backends = BTreeSet::new();
    backends.insert(AudioDriverBackend::Asio);
    backends.insert(AudioDriverBackend::WasapiExclusive);
    backends.insert(AudioDriverBackend::WasapiSharedEvent);

    let mut rates = BTreeSet::new();
    rates.insert(44_100);
    rates.insert(48_000);
    rates.insert(96_000);

    let mut formats = BTreeSet::new();
    formats.insert(SampleFormat::Float32);
    formats.insert(SampleFormat::Int32);
    formats.insert(SampleFormat::Int24Packed);
    formats.insert(SampleFormat::Int16);

    AudioDeviceCapabilities {
        device_id: device_id.to_string(),
        display_name: "专业录音接口".to_string(),
        supported_backends: backends,
        supported_sample_rates_hz: rates,
        supported_formats: formats,
        input_channels: 8,
        output_channels: 8,
        asio_spec: Some(AsioGranularitySpec {
            min_frames: 64,
            max_frames: 2048,
            preferred_frames: 256,
            granularity: -1,
        }),
        wasapi_spec: Some(WasapiPeriodSpec {
            default_period_100ns: 100_000,
            minimum_period_100ns: 30_000,
            alignment_frames: 32,
            shared_mix_sample_rate_hz: 48_000,
            shared_mix_format: SampleFormat::Float32,
        }),
        hardware_latency: HardwareLatencySpec {
            driver_input_latency_frames: 48,
            driver_output_latency_frames: 64,
            safety_offset_in_frames: 16,
            safety_offset_out_frames: 24,
            converter_adc_dac_frames: 52,
        },
    }
}

fn default_request(backend: AudioDriverBackend) -> StreamNegotiationRequest {
    StreamNegotiationRequest {
        preferred_backend: backend,
        requested_sample_rate_hz: 48_000,
        requested_buffer_frames: 192,
        buffer_alignment: BufferAlignmentPolicy::RoundUpSafe,
        sample_rate_fallback: SampleRateFallbackPolicy::PreferSameClockFamilyThenNearest,
        format_preference: FormatPreferenceMode::StudioFloatFirst,
        custom_format_order: Vec::new(),
        exclusive_fallback: ExclusiveFallbackPolicy::FallbackToWasapiSharedEvent,
        exclusive_conflict: ExclusiveConflictState::Available,
        resampler_latency_frames: 96,
    }
}

#[test]
fn asio_granularity_power_of_two_linear_and_fixed_alignment() {
    let pow2 = AsioGranularitySpec {
        min_frames: 64,
        max_frames: 1024,
        preferred_frames: 256,
        granularity: -1,
    };
    assert_eq!(pow2.valid_candidates(), vec![64, 128, 256, 512, 1024]);
    assert_eq!(
        pow2.negotiate_frames(192, BufferAlignmentPolicy::RoundUpSafe),
        Ok(256)
    );
    assert_eq!(
        pow2.negotiate_frames(192, BufferAlignmentPolicy::RoundDownLowLatency),
        Ok(128)
    );
    assert_eq!(
        pow2.negotiate_frames(180, BufferAlignmentPolicy::Nearest),
        Ok(128)
    );
    assert_eq!(
        pow2.negotiate_frames(512, BufferAlignmentPolicy::PreferDriverDefault),
        Ok(256)
    );

    let linear = AsioGranularitySpec {
        min_frames: 32,
        max_frames: 256,
        preferred_frames: 128,
        granularity: 32,
    };
    assert_eq!(
        linear.negotiate_frames(100, BufferAlignmentPolicy::RoundUpSafe),
        Ok(128)
    );
    assert_eq!(
        linear.negotiate_frames(100, BufferAlignmentPolicy::Nearest),
        Ok(96)
    );

    let fixed = AsioGranularitySpec {
        min_frames: 512,
        max_frames: 512,
        preferred_frames: 512,
        granularity: 0,
    };
    assert_eq!(
        fixed.negotiate_frames(128, BufferAlignmentPolicy::Nearest),
        Ok(512)
    );
}

#[test]
fn wasapi_exclusive_period_conversion_and_hardware_alignment() {
    let spec = WasapiPeriodSpec {
        default_period_100ns: 100_000,
        minimum_period_100ns: 30_000,
        alignment_frames: 32,
        shared_mix_sample_rate_hz: 48_000,
        shared_mix_format: SampleFormat::Float32,
    };
    let min_res = spec.negotiate_exclusive_frames(64, 48_000, BufferAlignmentPolicy::Nearest);
    assert_eq!(min_res, Ok((160, 33_333)));

    let up_res = spec.negotiate_exclusive_frames(200, 48_000, BufferAlignmentPolicy::RoundUpSafe);
    assert_eq!(up_res, Ok((224, 46_667)));

    let down_res =
        spec.negotiate_exclusive_frames(200, 48_000, BufferAlignmentPolicy::RoundDownLowLatency);
    assert_eq!(down_res, Ok((192, 40_000)));

    let def_res =
        spec.negotiate_exclusive_frames(200, 48_000, BufferAlignmentPolicy::PreferDriverDefault);
    assert_eq!(def_res, Ok((480, 100_000)));
}

#[test]
fn sample_format_priority_and_metadata_accuracy() {
    let mut supported = BTreeSet::new();
    supported.insert(SampleFormat::Int24Packed);
    supported.insert(SampleFormat::Int32);
    supported.insert(SampleFormat::Float32);

    assert_eq!(
        match_sample_format(&supported, FormatPreferenceMode::StudioFloatFirst, &[]),
        Ok(SampleFormat::Float32)
    );
    assert_eq!(
        match_sample_format(
            &supported,
            FormatPreferenceMode::HardwareFixedPointFirst,
            &[]
        ),
        Ok(SampleFormat::Int32)
    );
    assert_eq!(
        match_sample_format(
            &supported,
            FormatPreferenceMode::StudioFloatFirst,
            &[SampleFormat::Int24Packed, SampleFormat::Float32]
        ),
        Ok(SampleFormat::Int24Packed)
    );
    assert_eq!(SampleFormat::Int24Packed.bits_per_sample(), 24);
    assert_eq!(SampleFormat::Int24Packed.container_bytes(), 3);
    assert!(SampleFormat::Int32.dynamic_range_db() > SampleFormat::Int16.dynamic_range_db());
    assert_eq!(SampleFormat::Int24In32.label_zh(), "24位对齐32位容器");
    assert_eq!(SampleFormat::Float32.label_zh(), "32位浮点");
    assert_eq!(SampleFormat::Int32.label_zh(), "32位定点整型");
    assert_eq!(SampleFormat::Int24Packed.label_zh(), "24位紧凑封装");
    assert_eq!(SampleFormat::Int16.label_zh(), "16位定点整型");

    let mismatch = match_sample_format(
        &supported,
        FormatPreferenceMode::StudioFloatFirst,
        &[SampleFormat::Int16],
    );
    assert!(matches!(
        mismatch,
        Err(AudioIoNegoError::SampleFormatMismatch { .. })
    ));
}

#[test]
fn sample_rate_fallback_preserves_clock_family_and_handles_strict_modes() {
    let mut rates = BTreeSet::new();
    rates.insert(44_100);
    rates.insert(48_000);
    rates.insert(88_200);

    let r1 = negotiate_sample_rate(
        &rates,
        96_000,
        SampleRateFallbackPolicy::PreferSameClockFamilyThenNearest,
    );
    assert_eq!(r1, Ok((48_000, true, false)));

    let r2 = negotiate_sample_rate(
        &rates,
        176_400,
        SampleRateFallbackPolicy::StrictClockFamilyOnly,
    );
    assert_eq!(r2, Ok((88_200, true, false)));

    let r3 = negotiate_sample_rate(&rates, 96_000, SampleRateFallbackPolicy::StrictExact);
    assert!(matches!(
        r3,
        Err(AudioIoNegoError::SampleRateNegotiationFailed { .. })
    ));

    let mut only_44k = BTreeSet::new();
    only_44k.insert(44_100);
    let r4 = negotiate_sample_rate(
        &only_44k,
        48_000,
        SampleRateFallbackPolicy::PreferSameClockFamilyThenNearest,
    );
    assert_eq!(r4, Ok((44_100, true, true)));

    let r5 = negotiate_sample_rate(
        &rates,
        44_100,
        SampleRateFallbackPolicy::NearestHigherOrEqual,
    );
    assert_eq!(r5, Ok((44_100, false, false)));

    let r6 = negotiate_sample_rate(
        &rates,
        64_000,
        SampleRateFallbackPolicy::NearestHigherOrEqual,
    );
    assert_eq!(r6, Ok((88_200, true, true)));
}

#[test]
fn wasapi_exclusive_conflict_falls_back_to_shared_event_or_fails_when_strict() {
    let device = sample_studio_device("usb-iface-01");

    let mut busy_req = default_request(AudioDriverBackend::WasapiExclusive);
    busy_req.requested_sample_rate_hz = 96_000;
    busy_req.exclusive_conflict = ExclusiveConflictState::InUseByOtherApp;
    busy_req.exclusive_fallback =
        ExclusiveFallbackPolicy::RetryExclusiveThenFallback { max_retries: 3 };

    let negotiated = match negotiate_audio_stream(&device, &busy_req) {
        Ok(cfg) => cfg,
        Err(err) => {
            assert!(err.to_string().is_empty());
            return;
        }
    };
    assert_eq!(
        negotiated.active_backend,
        AudioDriverBackend::WasapiSharedEvent
    );
    assert!(!negotiated.active_backend.is_exclusive());
    assert!(negotiated.degraded_to_shared);
    assert_eq!(
        negotiated.fallback_reason,
        Some(FallbackReason::ExclusiveDeviceInUse)
    );
    assert_eq!(negotiated.exclusive_retry_attempts, 3);
    assert_eq!(negotiated.sample_rate_hz, 48_000);
    assert_eq!(negotiated.buffer_frames, 480);
    assert_eq!(negotiated.sample_format, SampleFormat::Float32);
    assert!(negotiated.resampler_required);
    assert!(!negotiated.warnings.is_empty());

    let mut strict_req = busy_req;
    strict_req.exclusive_conflict = ExclusiveConflictState::ExclusiveModeDisabledByPolicy;
    strict_req.exclusive_fallback = ExclusiveFallbackPolicy::FailOnConflict;
    let err = negotiate_audio_stream(&device, &strict_req);
    assert_eq!(
        err,
        Err(AudioIoNegoError::ExclusiveModeUnavailable {
            reason: FallbackReason::ExclusiveDisabledBySystemPolicy
        })
    );
}

#[test]
fn rtl_theoretical_breakdown_and_loopback_calibration_with_outlier_and_jitter() {
    let device = sample_studio_device("asio-main-01");
    let req = default_request(AudioDriverBackend::Asio);
    let negotiated = match negotiate_audio_stream(&device, &req) {
        Ok(cfg) => cfg,
        Err(err) => {
            assert!(err.to_string().is_empty());
            return;
        }
    };
    assert!(negotiated.active_backend.is_exclusive());
    assert_eq!(negotiated.buffer_frames, 256);
    assert_eq!(negotiated.latency.input_buffer_frames, 256);
    assert_eq!(negotiated.latency.output_buffer_frames, 256);
    assert_eq!(negotiated.latency.reported_rtl_frames, 716);
    assert!((negotiated.latency.reported_rtl_ms - 14.916_666_666_666_666).abs() < 1e-6);

    let report = match calibrate_rtl_loopback(&negotiated, &[742, 740, 741, 743, 741], 12) {
        Ok(rep) => rep,
        Err(err) => {
            assert!(err.to_string().is_empty());
            return;
        }
    };
    assert_eq!(report.measured_rtl_frames, 741);
    assert_eq!(report.calibration_offset_frames, 25);
    assert_eq!(report.jitter_spread_frames, 3);
    assert_eq!(report.confidence, CalibrationConfidence::High);
    assert!(report.calibration_offset_ms > 0.5 && report.calibration_offset_ms < 0.55);

    let jitter_rejected = calibrate_rtl_loopback(&negotiated, &[700, 740, 790], 10);
    assert!(matches!(
        jitter_rejected,
        Err(AudioIoNegoError::CalibrationRejected { .. })
    ));

    let too_few = calibrate_rtl_loopback(&negotiated, &[740, 741], 10);
    assert!(matches!(
        too_few,
        Err(AudioIoNegoError::CalibrationRejected { .. })
    ));
}

#[test]
fn invalid_device_capabilities_and_requests_return_chinese_errors() {
    let mut bad_asio = sample_studio_device("bad-asio");
    bad_asio.asio_spec = Some(AsioGranularitySpec {
        min_frames: 512,
        max_frames: 256,
        preferred_frames: 256,
        granularity: -1,
    });
    let err1 = negotiate_audio_stream(&bad_asio, &default_request(AudioDriverBackend::Asio));
    match err1 {
        Err(e) => {
            let msg = e.to_string();
            assert!(msg.contains("最小缓冲帧数"));
        }
        Ok(_) => assert!(bad_asio.asio_spec.is_none()),
    }

    let mut bad_gran = sample_studio_device("bad-gran");
    bad_gran.asio_spec = Some(AsioGranularitySpec {
        min_frames: 64,
        max_frames: 512,
        preferred_frames: 256,
        granularity: -2,
    });
    assert!(matches!(
        bad_gran.validate(),
        Err(AudioIoNegoError::InvalidDeviceCapability { .. })
    ));

    let mut bad_wasapi = sample_studio_device("bad-wasapi");
    bad_wasapi.wasapi_spec = Some(WasapiPeriodSpec {
        default_period_100ns: 30_000,
        minimum_period_100ns: 100_000,
        alignment_frames: 32,
        shared_mix_sample_rate_hz: 48_000,
        shared_mix_format: SampleFormat::Float32,
    });
    assert!(matches!(
        bad_wasapi.validate(),
        Err(AudioIoNegoError::InvalidDeviceCapability { .. })
    ));

    let mut zero_ch = sample_studio_device("zero-ch");
    zero_ch.input_channels = 0;
    zero_ch.output_channels = 0;
    assert!(matches!(
        zero_ch.validate(),
        Err(AudioIoNegoError::InvalidDeviceCapability { .. })
    ));

    let good = sample_studio_device("good-dev");
    let mut bad_req = default_request(AudioDriverBackend::Asio);
    bad_req.requested_buffer_frames = 0;
    assert!(matches!(
        negotiate_audio_stream(&good, &bad_req),
        Err(AudioIoNegoError::InvalidRequest { .. })
    ));
}

#[test]
fn hot_plug_state_machine_switches_to_backup_and_restores_primary_on_reattach() {
    let primary = sample_studio_device("primary-usb");
    let backup = sample_studio_device("backup-onboard");

    let mut machine = HotPlugRenegotiationMachine::new(default_request(AudioDriverBackend::Asio));
    assert_eq!(machine.register_device(primary.clone(), false), Ok(()));
    assert_eq!(machine.register_device(backup, true), Ok(()));

    let started = machine.start_session("primary-usb");
    assert!(started.is_ok());
    assert!(matches!(machine.state(), DeviceSessionState::Active(_)));

    let after_unplug = machine.handle_event(HotPlugEvent::DeviceRemoved {
        device_id: "primary-usb".to_string(),
        reason: DisconnectReason::UsbUnplugged,
    });
    assert!(matches!(
        after_unplug,
        Ok(DeviceSessionState::DegradedActive {
            ref original_device_id,
            ..
        }) if original_device_id == "primary-usb"
    ));

    let after_reattach = machine.handle_event(HotPlugEvent::DeviceArrived { device: primary });
    assert!(matches!(
        after_reattach,
        Ok(DeviceSessionState::Active(ref cfg)) if cfg.device_id == "primary-usb"
    ));
    assert!(machine.history().len() >= 4);
}

#[test]
fn hot_plug_state_machine_handles_clock_change_exclusive_loss_and_reset() {
    let dev = sample_studio_device("studio-wasapi");
    let mut machine =
        HotPlugRenegotiationMachine::new(default_request(AudioDriverBackend::WasapiExclusive));
    assert_eq!(machine.register_device(dev, false), Ok(()));
    assert!(machine.start_session("studio-wasapi").is_ok());

    let after_clock = machine.handle_event(HotPlugEvent::SampleRateClockChanged {
        device_id: "studio-wasapi".to_string(),
        new_rate_hz: 96_000,
    });
    assert!(matches!(
        after_clock,
        Ok(DeviceSessionState::Active(ref cfg))
            if cfg.sample_rate_hz == 96_000 && cfg.rtl_calibration_required
    ));

    let after_lock_lost = machine.handle_event(HotPlugEvent::ExclusiveLockLost {
        device_id: "studio-wasapi".to_string(),
        conflict: ExclusiveConflictState::InUseByOtherApp,
    });
    assert!(matches!(
        after_lock_lost,
        Ok(DeviceSessionState::DegradedActive { ref config, .. })
            if config.active_backend == AudioDriverBackend::WasapiSharedEvent
                && config.degraded_to_shared
                && config.fallback_reason == Some(FallbackReason::ExclusiveLockLostDuringStream)
    ));

    let after_reset = machine.handle_event(HotPlugEvent::ManualReset);
    assert_eq!(after_reset, Ok(DeviceSessionState::Idle));

    let missing_start = machine.start_session("unknown-dev");
    assert!(matches!(
        missing_start,
        Err(AudioIoNegoError::DeviceNotRegistered { .. })
    ));
}
