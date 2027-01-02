use super::*;

fn sample_path(
    direction: CoreAudioDirection,
    device: u32,
    stream: u32,
    safety: u32,
    buffer: u32,
) -> CoreAudioPathLatencySpec {
    CoreAudioPathLatencySpec {
        direction,
        device_latency_frames: device,
        stream_latency_frames: stream,
        safety_offset_frames: safety,
        buffer_frame_size: buffer,
        per_stream_latencies_frames: BTreeMap::new(),
    }
}

fn sample_ts(sample_time: f64, host_time_ticks: u64, rate_scalar: f64) -> CoreAudioTimeStamp {
    CoreAudioTimeStamp {
        sample_time,
        host_time_ticks,
        rate_scalar,
        host_ticks_per_second: 24_000_000.0,
        flags: AudioTimeStampFlags {
            sample_time_valid: true,
            host_time_valid: true,
            rate_scalar_valid: true,
            word_clock_time_valid: false,
            smpte_time_valid: false,
        },
    }
}

#[test]
fn rtl_calculation_includes_device_stream_safety_and_buffer() {
    let mut input = sample_path(CoreAudioDirection::Input, 12, 8, 32, 128);
    input.per_stream_latencies_frames.insert(1, 6);
    input.per_stream_latencies_frames.insert(2, 16);
    let output = sample_path(CoreAudioDirection::Output, 24, 10, 48, 128);

    let report = calculate_round_trip_latency(&CoreAudioRtlRequest {
        sample_rate_hz: 48_000.0,
        input,
        output,
        max_allowed_rtl_ms: Some(10.0),
    });
    assert!(report.is_ok());
    if let Ok(r) = report {
        assert_eq!(r.input_stream_frames, 16);
        assert_eq!(r.input_total_frames, 188);
        assert_eq!(r.output_total_frames, 210);
        assert_eq!(r.round_trip_frames, 398);
        assert!((r.round_trip_ms - (398.0 * 1000.0 / 48_000.0)).abs() < 1e-9);
        assert!((r.input_safety_margin_ratio - 0.25).abs() < 1e-9);
        assert!((r.output_safety_margin_ratio - 0.375).abs() < 1e-9);
        assert!(!r.safety_offset_exceeds_buffer);
        assert!(r.is_within_budget);
    }
}

#[test]
fn rtl_calculation_detects_safety_offset_exceeding_buffer_and_budget() {
    let input = sample_path(CoreAudioDirection::Input, 16, 8, 96, 64);
    let output = sample_path(CoreAudioDirection::Output, 16, 8, 32, 64);

    let report = calculate_round_trip_latency(&CoreAudioRtlRequest {
        sample_rate_hz: 48_000.0,
        input,
        output,
        max_allowed_rtl_ms: Some(5.0),
    });
    assert!(report.is_ok());
    if let Ok(r) = report {
        assert!(r.safety_offset_exceeds_buffer);
        assert!(!r.is_within_budget);
        assert_eq!(r.round_trip_frames, 304);
    }
}

#[test]
fn rtl_calculation_rejects_invalid_inputs() {
    let bad_sr = calculate_round_trip_latency(&CoreAudioRtlRequest {
        sample_rate_hz: 0.0,
        input: sample_path(CoreAudioDirection::Input, 1, 1, 1, 64),
        output: sample_path(CoreAudioDirection::Output, 1, 1, 1, 64),
        max_allowed_rtl_ms: None,
    });
    assert!(bad_sr.is_err());

    let bad_dir = calculate_round_trip_latency(&CoreAudioRtlRequest {
        sample_rate_hz: 48_000.0,
        input: sample_path(CoreAudioDirection::Output, 1, 1, 1, 64),
        output: sample_path(CoreAudioDirection::Output, 1, 1, 1, 64),
        max_allowed_rtl_ms: None,
    });
    assert!(bad_dir.is_err());

    let zero_buf = calculate_round_trip_latency(&CoreAudioRtlRequest {
        sample_rate_hz: 48_000.0,
        input: sample_path(CoreAudioDirection::Input, 1, 1, 1, 0),
        output: sample_path(CoreAudioDirection::Output, 1, 1, 1, 64),
        max_allowed_rtl_ms: None,
    });
    assert!(zero_buf.is_err());
}

#[test]
fn timestamp_validation_passes_monotonic_nominal_pair() {
    let config = TimeStampValidationConfig::standard(48_000.0, 128);
    let prev = sample_ts(1000.0, 1_000_000, 1.0);
    let curr = sample_ts(1128.0, 1_064_000, 1.0);
    let report = validate_audio_timestamp(&curr, Some(&prev), &config);
    assert!(report.is_ok());
    if let Ok(r) = report {
        assert!(r.is_valid);
        assert!(r.anomalies.is_empty());
        assert_eq!(r.sample_delta_frames, Some(128.0));
        assert!(
            r.implied_sample_rate_hz
                .is_some_and(|v| (v - 48_000.0).abs() < 1e-6)
        );
        assert!(r.rate_drift_ppm.is_some_and(|v| v.abs() < 1e-6));
    }
}

#[test]
fn timestamp_validation_flags_regression_drift_and_rate_scalar() {
    let config = TimeStampValidationConfig::standard(48_000.0, 128);
    let prev = sample_ts(1000.0, 2_000_000, 1.0);
    let bad = sample_ts(900.0, 1_900_000, 3.0);
    let report = validate_audio_timestamp(&bad, Some(&prev), &config);
    assert!(report.is_ok());
    if let Ok(r) = report {
        assert!(!r.is_valid);
        assert!(r.anomalies.contains(&TimeStampAnomaly::SampleTimeRegressed));
        assert!(r.anomalies.contains(&TimeStampAnomaly::HostTimeRegressed));
        assert!(r.anomalies.contains(&TimeStampAnomaly::InvalidRateScalar));
    }

    let drift_curr = sample_ts(1256.0, 2_064_000, 1.0);
    let drift_report = validate_audio_timestamp(&drift_curr, Some(&prev), &config);
    assert!(drift_report.is_ok());
    if let Ok(r) = drift_report {
        assert!(!r.is_valid);
        assert!(r.anomalies.contains(&TimeStampAnomaly::ClockDriftExceeded));
    }
}

#[test]
fn ioproc_overload_backoff_hot_restart_and_degrade_flow() {
    let policy = OverloadBackoffPolicy {
        base_backoff_ms: 10,
        max_backoff_ms: 100,
        hot_restart_threshold: 3,
        buffer_step_up_threshold: 2,
        max_consecutive_overloads: 6,
        stable_cycles_to_decay: 4,
        max_hot_restarts_in_window: 2,
        restart_window_ms: 1_000,
        allowed_buffer_sizes: vec![64, 128, 256, 512],
    };
    let created = IoProcOverloadStateMachine::new(policy, 64);
    assert!(created.is_ok());
    if let Ok(mut sm) = created {
        assert_eq!(
            sm.on_event(IoProcEventKind::ProcessorOverload, 100),
            IoProcRecoveryAction::WaitBackoff {
                delay_ms: 10,
                consecutive_overloads: 1,
            }
        );
        assert_eq!(
            sm.on_event(IoProcEventKind::ProcessorOverload, 120),
            IoProcRecoveryAction::WaitBackoff {
                delay_ms: 20,
                consecutive_overloads: 2,
            }
        );
        assert_eq!(
            sm.on_event(IoProcEventKind::ProcessorOverload, 150),
            IoProcRecoveryAction::RequestHotRestart {
                delay_ms: 40,
                suggested_buffer_frames: 128,
                restart_attempt: 1,
            }
        );
        assert_eq!(
            sm.on_event(IoProcEventKind::ProcessorOverload, 200),
            IoProcRecoveryAction::RequestHotRestart {
                delay_ms: 80,
                suggested_buffer_frames: 256,
                restart_attempt: 2,
            }
        );
        let degraded = sm.on_event(IoProcEventKind::ProcessorOverload, 250);
        assert!(matches!(
            degraded,
            IoProcRecoveryAction::DegradeToFallback {
                suggested_buffer_frames: 512,
                ..
            }
        ));
        let snap = sm.snapshot();
        assert_eq!(snap.state, IoProcState::Degraded);
        assert_eq!(snap.total_overloads, 5);
        assert_eq!(snap.recent_hot_restarts, 2);
        assert_eq!(snap.overloads_by_buffer_size.get(&64), Some(&3));
        assert_eq!(snap.overloads_by_buffer_size.get(&128), Some(&1));
        assert_eq!(snap.overloads_by_buffer_size.get(&256), Some(&1));
        assert!(snap.degraded_buffer_sizes.contains(&64));
        assert!(snap.degraded_buffer_sizes.contains(&128));
        assert!(snap.degraded_buffer_sizes.contains(&256));

        assert_eq!(
            sm.on_event(IoProcEventKind::ManualReset, 300),
            IoProcRecoveryAction::Continue
        );
        let reset_snap = sm.snapshot();
        assert_eq!(reset_snap.state, IoProcState::Running);
        assert_eq!(reset_snap.consecutive_overloads, 0);
        assert_eq!(reset_snap.recent_hot_restarts, 0);
        assert!(reset_snap.degraded_buffer_sizes.is_empty());
    }
}

#[test]
fn ioproc_stable_cycles_decay_overload_counter() {
    let policy = OverloadBackoffPolicy {
        stable_cycles_to_decay: 2,
        ..OverloadBackoffPolicy::standard()
    };
    let created = IoProcOverloadStateMachine::new(policy, 128);
    assert!(created.is_ok());
    if let Ok(mut sm) = created {
        let _ = sm.on_event(IoProcEventKind::ProcessorOverload, 10);
        assert_eq!(sm.snapshot().consecutive_overloads, 1);
        assert_eq!(
            sm.on_event(IoProcEventKind::NormalCycle, 20),
            IoProcRecoveryAction::Continue
        );
        assert_eq!(sm.snapshot().consecutive_overloads, 1);
        assert_eq!(
            sm.on_event(IoProcEventKind::NormalCycle, 30),
            IoProcRecoveryAction::Continue
        );
        assert_eq!(sm.snapshot().consecutive_overloads, 0);
        assert_eq!(sm.snapshot().state, IoProcState::Running);
    }
}
