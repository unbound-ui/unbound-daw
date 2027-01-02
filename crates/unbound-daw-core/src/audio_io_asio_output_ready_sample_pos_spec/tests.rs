use super::{
    AsioBufferSwitchTiming, AsioMonotonicityPolicy, AsioMonotonicityStatus, AsioOutputReadyError,
    AsioOutputReadyLedger, AsioSamplePositionReading, AsioSwitchPhase, AsioTriggerMode,
    OutputReadyCapability, compute_buffer_period_ns, evaluate_output_ready_trigger,
    validate_sample_position_monotonicity,
};

fn default_timing(capability: OutputReadyCapability) -> AsioBufferSwitchTiming {
    AsioBufferSwitchTiming {
        sample_rate_hz: 48_000,
        buffer_size_frames: 48,
        buffer_index: 0,
        direct_monitor: false,
        capability,
        safety_margin_ns: 100_000,
    }
}

fn default_policy() -> AsioMonotonicityPolicy {
    AsioMonotonicityPolicy {
        max_backward_jitter_ns: 0,
        max_stall_ns: 0,
        max_drift_ppm: 500,
        require_strict_sample_advance: true,
    }
}

#[test]
fn buffer_period_ns_48k_48_frames() {
    let result = compute_buffer_period_ns(48_000, 48);
    assert_eq!(result, Ok(1_000_000));
}

#[test]
fn buffer_period_ns_rejects_zero_values() {
    assert_eq!(
        compute_buffer_period_ns(0, 64),
        Err(AsioOutputReadyError::InvalidSampleRate { sample_rate_hz: 0 })
    );
    assert_eq!(
        compute_buffer_period_ns(48_000, 0),
        Err(AsioOutputReadyError::InvalidBufferSize {
            buffer_size_frames: 0
        })
    );
}

#[test]
fn evaluate_immediate_trigger_for_supported_driver() {
    let timing = default_timing(OutputReadyCapability::Supported);
    let decision =
        evaluate_output_ready_trigger(&timing, AsioSwitchPhase::OutputBuffersFilled, 250_000);
    assert!(decision.is_ok());
    if let Ok(d) = decision {
        assert_eq!(d.trigger_mode, AsioTriggerMode::ImmediateAfterFill);
        assert!(d.should_signal);
        assert_eq!(d.buffer_period_ns, 1_000_000);
        assert_eq!(d.deadline_ns, 900_000);
        assert_eq!(d.estimated_latency_saved_ns, 750_000);
    }
}

#[test]
fn evaluate_deferred_trigger_for_direct_monitor() {
    let mut timing = default_timing(OutputReadyCapability::Supported);
    timing.direct_monitor = true;
    let decision =
        evaluate_output_ready_trigger(&timing, AsioSwitchPhase::OutputBuffersFilled, 200_000);
    assert!(decision.is_ok());
    if let Ok(d) = decision {
        assert_eq!(d.trigger_mode, AsioTriggerMode::DeferredEndOfCallback);
        assert!(d.should_signal);
        assert_eq!(d.estimated_latency_saved_ns, 400_000);
    }
}

#[test]
fn evaluate_skips_unsupported_and_unknown_drivers() {
    for capability in [
        OutputReadyCapability::Unsupported,
        OutputReadyCapability::Unknown,
    ] {
        let timing = default_timing(capability);
        let decision =
            evaluate_output_ready_trigger(&timing, AsioSwitchPhase::BufferSwitchEntered, 100_000);
        assert!(decision.is_ok());
        if let Ok(d) = decision {
            assert_eq!(d.trigger_mode, AsioTriggerMode::SkippedUnsupported);
            assert!(!d.should_signal);
            assert_eq!(d.estimated_latency_saved_ns, 0);
        }
    }
}

#[test]
fn evaluate_rejects_duplicate_and_deadline_exceeded() {
    let timing = default_timing(OutputReadyCapability::Supported);
    assert_eq!(
        evaluate_output_ready_trigger(&timing, AsioSwitchPhase::OutputReadySignaled, 100_000),
        Err(AsioOutputReadyError::DuplicateOutputReadyCall { callback_seq: 0 })
    );
    assert_eq!(
        evaluate_output_ready_trigger(&timing, AsioSwitchPhase::OutputBuffersFilled, 950_000),
        Err(AsioOutputReadyError::OutputReadyDeadlineExceeded {
            elapsed_ns: 950_000,
            deadline_ns: 900_000,
        })
    );
}

#[test]
fn monotonicity_validates_steady_48k_progression() {
    let prev = AsioSamplePositionReading {
        sample_pos_frames: 1_000,
        system_time_ns: 10_000_000,
        buffer_index: 0,
        callback_seq: 1,
    };
    let curr = AsioSamplePositionReading {
        sample_pos_frames: 1_048,
        system_time_ns: 11_000_000,
        buffer_index: 1,
        callback_seq: 2,
    };
    let report = validate_sample_position_monotonicity(&prev, &curr, 48_000, &default_policy());
    assert!(report.is_ok());
    if let Ok(r) = report {
        assert!(r.is_valid);
        assert_eq!(r.status, AsioMonotonicityStatus::Monotonic);
        assert_eq!(r.delta_samples, 48);
        assert_eq!(r.delta_time_ns, 1_000_000);
        assert_eq!(r.expected_delta_samples, 48);
        assert_eq!(r.measured_drift_ppm, 0);
    }
}

#[test]
fn monotonicity_detects_backward_stall_regression_and_drift() {
    let prev = AsioSamplePositionReading {
        sample_pos_frames: 10_000,
        system_time_ns: 100_000_000,
        buffer_index: 0,
        callback_seq: 10,
    };
    let backward = AsioSamplePositionReading {
        sample_pos_frames: 10_048,
        system_time_ns: 99_999_000,
        buffer_index: 1,
        callback_seq: 11,
    };
    let r_back = validate_sample_position_monotonicity(&prev, &backward, 48_000, &default_policy());
    assert!(matches!(
        r_back,
        Ok(r) if !r.is_valid && r.status == AsioMonotonicityStatus::BackwardTimeJump
    ));

    let stalled = AsioSamplePositionReading {
        sample_pos_frames: 10_048,
        system_time_ns: 100_000_000,
        buffer_index: 1,
        callback_seq: 11,
    };
    let r_stall = validate_sample_position_monotonicity(&prev, &stalled, 48_000, &default_policy());
    assert!(matches!(
        r_stall,
        Ok(r) if !r.is_valid && r.status == AsioMonotonicityStatus::StalledTimestamp
    ));

    let regressed = AsioSamplePositionReading {
        sample_pos_frames: 9_999,
        system_time_ns: 101_000_000,
        buffer_index: 1,
        callback_seq: 11,
    };
    let r_reg = validate_sample_position_monotonicity(&prev, &regressed, 48_000, &default_policy());
    assert!(matches!(
        r_reg,
        Ok(r) if !r.is_valid && r.status == AsioMonotonicityStatus::SamplePositionRegression
    ));

    let drifted = AsioSamplePositionReading {
        sample_pos_frames: 10_055,
        system_time_ns: 101_000_000,
        buffer_index: 1,
        callback_seq: 11,
    };
    let r_drift = validate_sample_position_monotonicity(&prev, &drifted, 48_000, &default_policy());
    assert!(matches!(
        r_drift,
        Ok(r) if !r.is_valid && r.status == AsioMonotonicityStatus::SampleRateDriftExceeded
    ));
}

#[test]
fn ledger_full_lifecycle_and_device_isolation() {
    let mut ledger = AsioOutputReadyLedger::new();
    let policy = default_policy();
    assert_eq!(
        ledger.register_device(
            "asio-main",
            default_timing(OutputReadyCapability::Supported)
        ),
        Ok(())
    );
    assert_eq!(
        ledger.register_device(
            "asio-aux",
            default_timing(OutputReadyCapability::Unsupported)
        ),
        Ok(())
    );

    assert_eq!(
        ledger.enter_buffer_switch("asio-main", 1, 0, 1_000_000),
        Ok(())
    );
    assert_eq!(
        ledger.mark_output_buffers_filled("asio-main", 1_200_000),
        Ok(())
    );
    let sig = ledger.signal_output_ready("asio-main", 1_250_000);
    assert!(matches!(sig, Ok(d) if d.should_signal && d.estimated_latency_saved_ns == 750_000));
    assert!(matches!(
        ledger.record_sample_position(
            "asio-main",
            AsioSamplePositionReading {
                sample_pos_frames: 48,
                system_time_ns: 1_250_000,
                buffer_index: 0,
                callback_seq: 1,
            },
            &policy
        ),
        Ok(None)
    ));
    let done = ledger.complete_buffer_switch("asio-main", 1_300_000);
    assert!(matches!(done, Ok(rec) if rec.phase == AsioSwitchPhase::Completed));
    assert_eq!(ledger.total_latency_saved_ns("asio-main"), 750_000);
    assert_eq!(ledger.total_latency_saved_ns("asio-aux"), 0);
    assert!(matches!(ledger.completed_sequences("asio-main"), Some(s) if s.contains(&1)));
    assert_eq!(ledger.fault_count("asio-main"), 0);

    assert_eq!(
        ledger.enter_buffer_switch("asio-main", 1, 1, 2_000_000),
        Err(AsioOutputReadyError::DuplicateCallbackSequence {
            device_id: "asio-main".to_owned(),
            callback_seq: 1,
        })
    );
    assert_eq!(ledger.fault_count("asio-main"), 1);
    assert_eq!(ledger.fault_count("asio-aux"), 0);
}

#[test]
fn error_messages_are_simplified_chinese() {
    let err = AsioOutputReadyError::OutputReadyDeadlineExceeded {
        elapsed_ns: 950_000,
        deadline_ns: 900_000,
    };
    let text = format!("{err}");
    assert!(text.contains("超时"));
    assert!(text.contains("ASIOOutputReady"));

    let err_drift = AsioOutputReadyError::ClockDriftExceeded {
        measured_ppm: 1200,
        max_allowed_ppm: 500,
    };
    let text_drift = format!("{err_drift}");
    assert!(text_drift.contains("漂移超限"));
    assert!(text_drift.contains("ppm"));
}
