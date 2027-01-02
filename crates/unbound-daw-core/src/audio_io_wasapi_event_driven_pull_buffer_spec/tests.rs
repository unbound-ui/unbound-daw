use super::*;

fn sample_endpoint(
    id: &str,
    name: &str,
    is_default: bool,
    formats: Vec<WaveFormatSpec>,
) -> DeviceEndpointInfo {
    DeviceEndpointInfo {
        id: id.to_string(),
        display_name: name.to_string(),
        is_default,
        min_period_hns: 30_000,
        default_period_hns: 100_000,
        supported_formats: formats,
    }
}

#[test]
fn hresult_roundtrip_and_description() {
    assert_eq!(
        WasapiHresult::from_code(0x8889_0019),
        WasapiHresult::BufferSizeNotAligned
    );
    assert_eq!(
        WasapiHresult::from_code(0x8889_0004),
        WasapiHresult::DeviceInvalidated
    );
    assert_eq!(WasapiHresult::BufferSizeNotAligned.code(), 0x8889_0019);
    assert!(WasapiHresult::DeviceInvalidated.describe().contains("失效"));
}

#[test]
fn buffer_period_renegotiation_recovers_from_unaligned() {
    let format = WaveFormatSpec::new(48_000, 2, AudioSampleFormat::Float32);
    let config = BufferNegotiationConfig {
        requested_frames: 193,
        format,
        min_device_period_hns: 30_000,
        default_device_period_hns: 100_000,
        max_retries: 4,
    };

    let outcome = negotiate_exclusive_buffer(&config, true);
    assert!(outcome.is_ok());
    if let Ok(result) = outcome {
        assert!(result.dma_aligned);
        assert!(result.renegotiated);
        assert_eq!(result.buffer_size_bytes % 128, 0);
        assert!(result.steps.len() >= 2);
        assert_eq!(result.steps[0].hresult, WasapiHresult::BufferSizeNotAligned);
        assert_eq!(
            result.steps[result.steps.len() - 1].hresult,
            WasapiHresult::Ok
        );
    }
}

#[test]
fn buffer_negotiation_passes_first_try_when_aligned() {
    let format = WaveFormatSpec::new(48_000, 2, AudioSampleFormat::Float32);
    let config = BufferNegotiationConfig {
        requested_frames: 256,
        format,
        min_device_period_hns: 30_000,
        default_device_period_hns: 100_000,
        max_retries: 3,
    };

    let outcome = negotiate_exclusive_buffer(&config, false);
    assert!(outcome.is_ok());
    if let Ok(result) = outcome {
        assert!(!result.renegotiated);
        assert_eq!(result.aligned_frames, 256);
        assert_eq!(result.buffer_size_bytes, 2048);
        assert_eq!(result.steps.len(), 1);
    }
}

#[test]
fn mmcss_pro_audio_success_and_degradation_warnings() {
    let config = MmcssRegistrationConfig::default();
    let mut classes = BTreeSet::new();
    classes.insert(MmcssTaskClass::ProAudio);
    classes.insert(MmcssTaskClass::Audio);

    let full = register_mmcss_thread(&config, &classes, true, true, 1);
    assert!(full.is_ok());
    if let Ok(state) = full {
        assert!(state.registered);
        assert!(!state.degraded);
        assert_eq!(state.active_class, Some(MmcssTaskClass::ProAudio));
        assert_eq!(state.active_priority, AvrtPriority::Critical);
        assert!(state.warnings.is_empty());
    }

    let mut fallback_classes = BTreeSet::new();
    fallback_classes.insert(MmcssTaskClass::Audio);
    let degraded = register_mmcss_thread(&config, &fallback_classes, false, true, 2);
    assert!(degraded.is_ok());
    if let Ok(mut state) = degraded {
        assert!(state.registered);
        assert!(state.degraded);
        assert_eq!(state.active_class, Some(MmcssTaskClass::Audio));
        assert_eq!(state.active_priority, AvrtPriority::High);
        assert_eq!(state.warnings.len(), 2);
        let miss = record_mmcss_deadline_miss(&mut state, 0);
        assert!(miss.is_some());
        assert!(revert_mmcss_thread(&mut state));
        assert!(!state.registered);
    }
}

#[test]
fn mmcss_service_down_respects_fallback_flag() {
    let mut config = MmcssRegistrationConfig::default();
    let classes = BTreeSet::new();

    let allowed = register_mmcss_thread(&config, &classes, false, false, 1);
    assert!(allowed.is_ok());
    if let Ok(state) = allowed {
        assert!(!state.registered);
        assert!(state.degraded);
        assert_eq!(
            state.warnings[0].reason,
            MmcssDegradationReason::ServiceUnavailable
        );
    }

    config.allow_unregistered_fallback = false;
    let denied = register_mmcss_thread(&config, &classes, false, false, 2);
    assert!(denied.is_err());
}

#[test]
fn format_probe_exact_fallback_and_rate_fallback() {
    let preferred = WaveFormatSpec::new(48_000, 2, AudioSampleFormat::Float32);
    let pcm24_in_32 = WaveFormatSpec::new(48_000, 2, AudioSampleFormat::Pcm24In32);
    let pcm16_44k = WaveFormatSpec::new(44_100, 2, AudioSampleFormat::Pcm16);

    let exact = probe_exclusive_format(preferred, &[preferred, pcm24_in_32], true);
    assert!(exact.is_ok());
    if let Ok(report) = exact {
        assert_eq!(report.match_kind, FormatProbeKind::ExactMatch);
        assert_eq!(report.selected, preferred);
    }

    let fmt_fallback = probe_exclusive_format(preferred, &[pcm24_in_32], false);
    assert!(fmt_fallback.is_ok());
    if let Ok(report) = fmt_fallback {
        assert_eq!(report.match_kind, FormatProbeKind::FormatFallback);
        assert_eq!(report.selected, pcm24_in_32);
    }

    let rate_fallback = probe_exclusive_format(preferred, &[pcm16_44k], true);
    assert!(rate_fallback.is_ok());
    if let Ok(report) = rate_fallback {
        assert_eq!(report.match_kind, FormatProbeKind::SampleRateFallback);
        assert_eq!(report.selected, pcm16_44k);
    }

    let strict_fail = probe_exclusive_format(preferred, &[pcm16_44k], false);
    assert!(strict_fail.is_err());
}

#[test]
fn wave_format_validation_rejects_bad_bit_depth() {
    let mut bad = WaveFormatSpec::new(48_000, 2, AudioSampleFormat::Pcm24In32);
    bad.valid_bits_per_sample = 32;
    assert!(bad.validate().is_err());

    let bad_rate = WaveFormatSpec::new(1_000, 2, AudioSampleFormat::Float32);
    assert!(bad_rate.validate().is_err());
}

#[test]
fn hot_swap_state_machine_recovers_seamlessly_and_exhausts() {
    let f48 = WaveFormatSpec::new(48_000, 2, AudioSampleFormat::Float32);
    let p24 = WaveFormatSpec::new(48_000, 2, AudioSampleFormat::Pcm24In32);
    let ep1 = sample_endpoint("ep-1", "主声卡", true, vec![f48]);
    let ep2 = sample_endpoint("ep-2", "备用声卡", false, vec![p24]);

    let machine_res = WasapiHotSwapMachine::new(f48, 256, vec![ep1, ep2]);
    assert!(machine_res.is_ok());
    let Ok(mut machine) = machine_res else {
        return;
    };

    let mmcss = MmcssRegistrationConfig::default();
    let mut classes = BTreeSet::new();
    classes.insert(MmcssTaskClass::ProAudio);

    let start = machine.start_streaming(&mmcss, &classes, true, true);
    assert!(start.is_ok());
    assert_eq!(machine.state(), HotSwapState::Streaming);
    assert_eq!(machine.active_endpoint_id(), Some("ep-1"));

    let switched = machine.handle_device_invalidated(512, &mmcss, &classes, true);
    assert!(switched.is_ok());
    assert_eq!(machine.state(), HotSwapState::Streaming);
    assert_eq!(machine.active_endpoint_id(), Some("ep-2"));
    assert_eq!(machine.handoff_frames_preserved(), 512);
    assert_eq!(machine.switch_count(), 1);
    assert!(machine.blacklisted_endpoints().contains("ep-1"));

    let exhausted = machine.handle_device_invalidated(256, &mmcss, &classes, true);
    assert!(exhausted.is_err());
    assert_eq!(machine.state(), HotSwapState::Failed);

    assert!(machine.restore_endpoint("ep-1"));
    let restarted = machine.start_streaming(&mmcss, &classes, true, false);
    assert!(restarted.is_ok());
    assert_eq!(machine.active_endpoint_id(), Some("ep-1"));

    machine.reset();
    assert_eq!(machine.state(), HotSwapState::Idle);
    assert!(machine.active_endpoint_id().is_none());
}
