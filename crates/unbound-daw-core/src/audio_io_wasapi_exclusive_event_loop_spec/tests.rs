use super::*;
use std::collections::{BTreeMap, BTreeSet};

fn build_stereo_capability(
    exclusive_supported: bool,
    rates: &[u32],
    depths: &[SampleBitDepth],
) -> EndpointFormatCapability {
    let mut stereo_masks = BTreeSet::new();
    stereo_masks.insert(ChannelMask::stereo().raw());
    stereo_masks.insert(ChannelMask::direct_out().raw());
    let mut supported_channel_masks = BTreeMap::new();
    supported_channel_masks.insert(2, stereo_masks);

    EndpointFormatCapability {
        exclusive_supported,
        supported_sample_rates_hz: rates.iter().copied().collect(),
        supported_bit_depths: depths.iter().copied().collect(),
        supported_channel_masks,
        shared_mix_format: WaveFormatExtensible {
            sample_rate_hz: 48_000,
            channels: 2,
            container_bits: 32,
            valid_bits_per_sample: 32,
            channel_mask: ChannelMask::stereo(),
            sub_format: AudioSubFormat::IeeeFloat,
        },
    }
}

fn default_period_info() -> DevicePeriodInfo {
    DevicePeriodInfo {
        default_period_hns: 100_000,
        minimum_period_hns: 30_000,
        hardware_frame_alignment: 16,
        min_buffer_frames: 64,
        max_buffer_frames: 4_096,
    }
}

fn build_endpoint(
    id: &str,
    name: &str,
    is_default: bool,
    exclusive_supported: bool,
    init_hresult: WasapiHresult,
    aligned_frames: Option<u32>,
) -> EndpointDescriptor {
    EndpointDescriptor {
        endpoint_id: String::from(id),
        friendly_name: String::from(name),
        is_default,
        state: EndpointState::Active,
        capability: build_stereo_capability(
            exclusive_supported,
            &[44_100, 48_000, 96_000],
            &[
                SampleBitDepth::Int32,
                SampleBitDepth::Int24In32,
                SampleBitDepth::Int16,
            ],
        ),
        period_info: default_period_info(),
        simulated_init_hresult: init_hresult,
        simulated_aligned_frames: aligned_frames,
    }
}

#[test]
fn hresult_roundtrip_and_classification() {
    let codes = [
        WasapiHresult::Ok,
        WasapiHresult::BufferSizeNotAligned,
        WasapiHresult::DeviceInvalidated,
        WasapiHresult::DeviceInUse,
        WasapiHresult::UnsupportedFormat,
        WasapiHresult::ExclusiveModeNotAllowed,
        WasapiHresult::EndpointCreateFailed,
        WasapiHresult::ServiceNotRunning,
        WasapiHresult::InvalidDevicePeriod,
        WasapiHresult::BufferTooLarge,
        WasapiHresult::CpuUsageExceeded,
        WasapiHresult::WaitTimeout,
        WasapiHresult::Unknown(0x8007_0057),
    ];
    for hr in codes {
        assert_eq!(WasapiHresult::from_code(hr.code()), hr);
        assert!(!hr.to_string().is_empty());
    }
    assert!(WasapiHresult::DeviceInvalidated.is_endpoint_invalidation());
    assert!(WasapiHresult::ServiceNotRunning.is_endpoint_invalidation());
    assert!(WasapiHresult::BufferSizeNotAligned.requires_alignment_retry());
    assert!(WasapiHresult::DeviceInUse.triggers_shared_fallback());
    assert!(WasapiHresult::ExclusiveModeNotAllowed.triggers_shared_fallback());
}

#[test]
fn wave_format_validation_and_hns_conversion() {
    match WaveFormatExtensible::new(48_000, 2, SampleBitDepth::Int24In32, ChannelMask::stereo()) {
        Ok(valid) => {
            assert_eq!(valid.block_align(), 8);
            assert_eq!(valid.avg_bytes_per_sec(), 384_000);
            assert!(valid.uses_extensible_header());
            assert_eq!(valid.frames_to_hns_round(144), 30_000);
            assert_eq!(valid.hns_to_frames_round(30_000), 144);
            assert_eq!(valid.hns_to_frames_ceil(30_001), 145);
        }
        Err(err) => assert_eq!(err.to_string(), ""),
    }

    assert!(matches!(
        WaveFormatExtensible::new(4_000, 2, SampleBitDepth::Float32, ChannelMask::stereo()),
        Err(WasapiSpecError::InvalidSampleRate(4_000))
    ));
    assert!(matches!(
        WaveFormatExtensible::new(
            48_000,
            2,
            SampleBitDepth::Float32,
            ChannelMask::surround_5_1()
        ),
        Err(WasapiSpecError::InvalidChannelMask(2, _))
    ));
    assert!(matches!(
        WaveFormatExtensible::from_raw_fields(
            48_000,
            2,
            24,
            24,
            ChannelMask::stereo(),
            AudioSubFormat::IeeeFloat,
        ),
        Err(WasapiSpecError::FloatFormatRequires32Bit(24, 24))
    ));
}

#[test]
fn wave_format_negotiation_bit_depth_and_downmix_fallback() {
    let cap = build_stereo_capability(
        true,
        &[44_100, 48_000, 96_000],
        &[SampleBitDepth::Int24In32, SampleBitDepth::Int16],
    );
    let preferred = match WaveFormatExtensible::new(
        96_000,
        2,
        SampleBitDepth::Float32,
        ChannelMask::stereo(),
    ) {
        Ok(f) => f,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    let req = FormatNegotiationRequest {
        preferred,
        strategy: FormatFallbackStrategy::RelaxBitDepthFirst,
        allow_channel_downmix_to_stereo: true,
        allow_direct_out_mask_fallback: true,
    };
    match WaveFormatNegotiator::negotiate(&req, &cap) {
        Ok(report) => {
            assert!(!report.is_exact_match);
            assert_eq!(report.selected.sample_rate_hz, 96_000);
            assert_eq!(report.selected.valid_bits_per_sample, 24);
            assert!(report.attempts >= 2);
        }
        Err(err) => assert_eq!(err.to_string(), ""),
    }

    let surround_pref = match WaveFormatExtensible::new(
        48_000,
        6,
        SampleBitDepth::Int24In32,
        ChannelMask::surround_5_1(),
    ) {
        Ok(f) => f,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    let downmix_req = FormatNegotiationRequest {
        preferred: surround_pref,
        strategy: FormatFallbackStrategy::FullMatrixFallback,
        allow_channel_downmix_to_stereo: true,
        allow_direct_out_mask_fallback: true,
    };
    match WaveFormatNegotiator::negotiate(&downmix_req, &cap) {
        Ok(report) => {
            assert_eq!(report.selected.channels, 2);
            assert_eq!(report.selected.channel_mask, ChannelMask::stereo());
        }
        Err(err) => assert_eq!(err.to_string(), ""),
    }

    let strict_req = FormatNegotiationRequest {
        preferred: surround_pref,
        strategy: FormatFallbackStrategy::StrictExact,
        allow_channel_downmix_to_stereo: false,
        allow_direct_out_mask_fallback: false,
    };
    assert!(matches!(
        WaveFormatNegotiator::negotiate(&strict_req, &cap),
        Err(WasapiSpecError::FormatNegotiationFailed(_, _))
    ));
}

#[test]
fn buffer_alignment_calculator_reinitializes_and_enforces_retry_cap() {
    let fmt = match WaveFormatExtensible::new(
        44_100,
        2,
        SampleBitDepth::Int24In32,
        ChannelMask::stereo(),
    ) {
        Ok(f) => f,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    let period_info = default_period_info();
    let initial =
        match BufferAlignmentCalculator::compute_initial_plan(&fmt, 30_000, &period_info, true) {
            Ok(p) => p,
            Err(err) => {
                assert_eq!(err.to_string(), "");
                return;
            }
        };
    assert_eq!(
        initial.buffer_frames % period_info.hardware_frame_alignment,
        0
    );
    assert!(!initial.aligned_by_reinitialize);

    let mut rolling = match BufferAlignmentCalculator::handle_buffer_size_not_aligned(
        &initial,
        150,
        &fmt,
        &period_info,
    ) {
        Ok(p) => p,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    assert_eq!(rolling.buffer_frames, 160);
    assert_eq!(rolling.correction_rounds, 1);
    assert!(rolling.aligned_by_reinitialize);
    assert_eq!(
        rolling.double_buffer_latency_us,
        rolling.single_period_budget_us * 2
    );

    for _ in 0..3 {
        rolling = match BufferAlignmentCalculator::handle_buffer_size_not_aligned(
            &rolling,
            192,
            &fmt,
            &period_info,
        ) {
            Ok(p) => p,
            Err(err) => {
                assert_eq!(err.to_string(), "");
                return;
            }
        };
    }
    assert!(matches!(
        BufferAlignmentCalculator::handle_buffer_size_not_aligned(
            &rolling,
            256,
            &fmt,
            &period_info
        ),
        Err(WasapiSpecError::AlignmentRetriesExhausted(4, _))
    ));
}

#[test]
fn mmcss_state_machine_lifecycle_and_idempotent_revert() {
    let mut sm = MmcssThreadStateMachine::new();
    assert_eq!(sm.state, MmcssState::Unregistered);
    assert!(sm.elevate_priority(MmcssThreadPriority::Critical).is_err());

    let h1 = match sm.register(MmcssTaskProfile::ProAudio, true) {
        Ok(id) => id,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    assert_eq!(h1, 1);
    assert_eq!(MmcssTaskProfile::ProAudio.windows_task_name(), "Pro Audio");
    assert!(sm.power_throttling_disabled);
    assert!(sm.register(MmcssTaskProfile::Audio, false).is_err());

    assert!(sm.elevate_priority(MmcssThreadPriority::Critical).is_ok());
    assert_eq!(sm.state, MmcssState::PriorityElevated);
    assert!(sm.suspend().is_ok());
    assert_eq!(sm.state, MmcssState::Suspended);
    assert!(sm.resume().is_ok());
    assert_eq!(sm.state, MmcssState::PriorityElevated);

    assert!(sm.mark_fault().is_ok());
    assert_eq!(sm.state, MmcssState::Faulted);
    assert_eq!(sm.fault_count, 1);

    assert!(sm.revert_idempotent());
    assert!(!sm.revert_idempotent());
    assert_eq!(sm.state, MmcssState::Reverted);
    assert_eq!(sm.active_handle_id, None);
    assert_eq!(sm.revert_count, 1);

    let h2 = match sm.register(MmcssTaskProfile::ProAudio, true) {
        Ok(id) => id,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    assert_eq!(h2, 2);
    assert_eq!(sm.registration_count, 2);
}

#[test]
fn share_mode_fallback_threshold_and_probe_recovery() {
    let mut strict = ShareModeFallbackController::new(FallbackPolicyConfig {
        mode: FallbackPolicyMode::StrictExclusive,
        ..FallbackPolicyConfig::default()
    });
    assert!(matches!(
        strict.evaluate_exclusive_failure(WasapiHresult::DeviceInUse, 1_000),
        Err(WasapiSpecError::StrictExclusiveFallbackForbidden(
            WasapiHresult::DeviceInUse
        ))
    ));

    let mut ctrl = ShareModeFallbackController::new(FallbackPolicyConfig {
        mode: FallbackPolicyMode::AutoFallbackToShared,
        max_exclusive_failures_before_fallback: 2,
        exclusive_probe_cooldown_ms: 5_000,
        allow_shared_low_latency: true,
        auto_probe_exclusive_recovery: true,
    });
    let first = match ctrl.evaluate_exclusive_failure(WasapiHresult::DeviceInUse, 1_000) {
        Ok(d) => d,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    assert_eq!(first.target_mode, AudioShareMode::Exclusive);
    assert!(!first.mode_changed);

    let second = match ctrl.evaluate_exclusive_failure(WasapiHresult::DeviceInUse, 1_200) {
        Ok(d) => d,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    assert_eq!(second.target_mode, AudioShareMode::SharedLowLatency);
    assert!(second.mode_changed);
    assert_eq!(ctrl.total_fallbacks, 1);
    assert!(!ctrl.can_probe_exclusive(5_000));
    assert!(ctrl.can_probe_exclusive(6_200));

    let recovered = ctrl.record_exclusive_probe_result(true, 6_200);
    assert_eq!(recovered.target_mode, AudioShareMode::Exclusive);
    assert_eq!(ctrl.total_recoveries, 1);
    assert_eq!(
        ctrl.reason_counts.get(&FallbackReason::DeviceInUse),
        Some(&1)
    );
}

#[test]
fn controller_exclusive_alignment_invalidation_and_reconnect() {
    let mut controller =
        match WasapiExclusiveEventLoopController::new(WasapiControllerConfig::default()) {
            Ok(c) => c,
            Err(err) => {
                assert_eq!(err.to_string(), "");
                return;
            }
        };
    controller.register_endpoint(build_endpoint(
        "ep-usb-dac",
        "USB 专业声卡",
        true,
        true,
        WasapiHresult::BufferSizeNotAligned,
        Some(150),
    ));

    let preferred = match WaveFormatExtensible::new(
        48_000,
        2,
        SampleBitDepth::Float32,
        ChannelMask::stereo(),
    ) {
        Ok(f) => f,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    let req = FormatNegotiationRequest {
        preferred,
        strategy: FormatFallbackStrategy::RelaxBitDepthFirst,
        allow_channel_downmix_to_stereo: true,
        allow_direct_out_mask_fallback: true,
    };

    let started = match controller.start_stream("ep-usb-dac", req, 1_000) {
        Ok(s) => s,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    assert_eq!(started.share_mode, AudioShareMode::Exclusive);
    assert!(started.period_plan.aligned_by_reinitialize);
    assert_eq!(started.period_plan.buffer_frames, 160);
    assert_eq!(controller.mmcss.state, MmcssState::PriorityElevated);
    assert!(controller.active_format.is_some());

    let tick_ok = match controller.process_event_tick(
        EventLoopTickInput {
            wait_elapsed_us: 3_300,
            processing_elapsed_us: 600,
            current_padding_frames: 0,
            hresult: WasapiHresult::Ok,
        },
        1_003,
    ) {
        Ok(a) => a,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    assert!(matches!(tick_ok, EventLoopTickAction::RenderFrames(160, _)));

    let invalidated = match controller.process_event_tick(
        EventLoopTickInput {
            wait_elapsed_us: 3_300,
            processing_elapsed_us: 0,
            current_padding_frames: 0,
            hresult: WasapiHresult::DeviceInvalidated,
        },
        2_000,
    ) {
        Ok(a) => a,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    assert!(matches!(
        invalidated,
        EventLoopTickAction::TriggerInvalidationReconnect(WasapiHresult::DeviceInvalidated, 2_250)
    ));
    assert_eq!(controller.mmcss.state, MmcssState::Reverted);
    assert_eq!(
        controller.lifecycle_state,
        StreamLifecycleState::Invalidated
    );

    assert_eq!(
        controller.poll_reconnect(2_100),
        Ok(ReconnectOutcome::NotDueYet(2_250))
    );
    assert!(matches!(
        controller.poll_reconnect(2_250),
        Ok(ReconnectOutcome::Reconnected(_))
    ));
    assert_eq!(
        controller.lifecycle_state,
        StreamLifecycleState::RunningExclusive
    );
    assert_eq!(controller.metrics.invalidation_count, 1);
    assert!(controller.stop_stream().is_ok());
    assert_eq!(controller.mmcss.state, MmcssState::Reverted);
}

#[test]
fn controller_shared_fallback_and_unplug_reconnect_exhaustion() {
    let mut cfg = WasapiControllerConfig::default();
    cfg.reconnect_backoff.max_attempts = 2;
    cfg.reconnect_backoff.initial_delay_ms = 100;
    cfg.reconnect_backoff.max_delay_ms = 400;

    let mut controller = match WasapiExclusiveEventLoopController::new(cfg) {
        Ok(c) => c,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    controller.register_endpoint(build_endpoint(
        "ep-shared-only",
        "系统共享耳机",
        true,
        true,
        WasapiHresult::ExclusiveModeNotAllowed,
        None,
    ));

    let preferred =
        match WaveFormatExtensible::new(48_000, 2, SampleBitDepth::Int32, ChannelMask::stereo()) {
            Ok(f) => f,
            Err(err) => {
                assert_eq!(err.to_string(), "");
                return;
            }
        };
    let req = FormatNegotiationRequest {
        preferred,
        strategy: FormatFallbackStrategy::RelaxBitDepthFirst,
        allow_channel_downmix_to_stereo: true,
        allow_direct_out_mask_fallback: true,
    };

    let started = match controller.start_stream("ep-shared-only", req, 500) {
        Ok(s) => s,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    assert_eq!(started.share_mode, AudioShareMode::SharedLowLatency);
    assert_eq!(
        controller.lifecycle_state,
        StreamLifecycleState::RunningShared
    );
    assert!(started.fallback_decision.is_some());

    let notif = controller.handle_notification(
        EndpointNotification::DeviceRemoved(String::from("ep-shared-only")),
        1_000,
    );
    assert!(matches!(
        notif,
        NotificationAction::ScheduledReconnect(_, _)
    ));

    assert!(matches!(
        controller.poll_reconnect(1_100),
        Ok(ReconnectOutcome::ScheduledNextAttempt(1, _, _))
    ));
    assert!(matches!(
        controller.poll_reconnect(1_400),
        Ok(ReconnectOutcome::ExhaustedDegraded(2, _))
    ));
    assert_eq!(
        controller.lifecycle_state,
        StreamLifecycleState::DegradedStopped
    );
}
