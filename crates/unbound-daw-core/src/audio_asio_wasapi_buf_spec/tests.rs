use super::{
    BufferAlignment, BufferRecoveryEngine, BufferSpecError, DriverBackend, HardwareConstraints,
    NegotiationRequest, RecoveryDecision, RecoveryPolicy, RecoveryState, XrunKind,
    align_buffer_frames, negotiate_buffer_plan,
};

fn sample_asio_constraints() -> HardwareConstraints {
    HardwareConstraints {
        backend: DriverBackend::Asio,
        supported_sample_rates: vec![44_100, 48_000, 96_000],
        min_buffer_frames: 32,
        max_buffer_frames: 2_048,
        preferred_buffer_frames: 128,
        alignment: BufferAlignment::PowerOfTwo,
        input_latency_frames: 16,
        output_latency_frames: 24,
        period_count: 2,
    }
}

fn sample_policy() -> RecoveryPolicy {
    RecoveryPolicy {
        xrun_threshold_for_step_up: 2,
        consecutive_reset_limit: 2,
        step_up_multiplier: 2,
        stable_callbacks_for_step_down: 4,
        cooldown_callbacks: 2,
        max_auto_buffer_frames: 512,
        safe_mode_buffer_frames: 1_024,
    }
}

#[test]
fn negotiate_asio_low_latency_success() -> Result<(), BufferSpecError> {
    let constraints = sample_asio_constraints();
    let request = NegotiationRequest {
        sample_rate_hz: 48_000,
        target_buffer_frames: 96,
        max_round_trip_ms: 10.0,
        require_low_latency: true,
    };
    let plan = negotiate_buffer_plan(&constraints, &request)?;
    assert_eq!(plan.buffer_frames, 128);
    assert_eq!(plan.round_trip_frames, 296);
    assert!(!plan.clamped);
    assert!(plan.within_latency_budget);
    assert!(plan.checksum_fnv1a64 != 0);
    Ok(())
}

#[test]
fn negotiate_rejects_unsupported_sample_rate() {
    let constraints = sample_asio_constraints();
    let request = NegotiationRequest {
        sample_rate_hz: 192_000,
        target_buffer_frames: 128,
        max_round_trip_ms: 10.0,
        require_low_latency: true,
    };
    let err = negotiate_buffer_plan(&constraints, &request);
    assert_eq!(err, Err(BufferSpecError::UnsupportedSampleRate(192_000)));
}

#[test]
fn negotiate_rejects_wasapi_shared_for_exclusive_request() {
    let mut constraints = sample_asio_constraints();
    constraints.backend = DriverBackend::WasapiShared;
    constraints.min_buffer_frames = 256;
    constraints.preferred_buffer_frames = 512;
    let request = NegotiationRequest {
        sample_rate_hz: 48_000,
        target_buffer_frames: 256,
        max_round_trip_ms: 20.0,
        require_low_latency: true,
    };
    let err = negotiate_buffer_plan(&constraints, &request);
    assert_eq!(
        err,
        Err(BufferSpecError::ExclusiveModeUnavailable(
            DriverBackend::WasapiShared
        ))
    );
}

#[test]
fn negotiate_rejects_exceeded_latency_budget() {
    let constraints = sample_asio_constraints();
    let request = NegotiationRequest {
        sample_rate_hz: 48_000,
        target_buffer_frames: 512,
        max_round_trip_ms: 5.0,
        require_low_latency: true,
    };
    let err = negotiate_buffer_plan(&constraints, &request);
    assert!(matches!(
        err,
        Err(BufferSpecError::LatencyBudgetExceeded { .. })
    ));
}

#[test]
fn align_multiple_of_works_and_validates() -> Result<(), BufferSpecError> {
    assert_eq!(
        align_buffer_frames(100, BufferAlignment::MultipleOf(32), 1024)?,
        128
    );
    assert_eq!(
        align_buffer_frames(128, BufferAlignment::MultipleOf(32), 1024)?,
        128
    );
    assert_eq!(
        align_buffer_frames(100, BufferAlignment::MultipleOf(0), 1024),
        Err(BufferSpecError::ZeroAlignmentStep)
    );
    assert_eq!(
        align_buffer_frames(1025, BufferAlignment::PowerOfTwo, 1024),
        Err(BufferSpecError::AlignmentOverflow {
            frames: 1025,
            max_frames: 1024
        })
    );
    Ok(())
}

#[test]
fn recovery_steps_up_and_steps_down_cleanly() -> Result<(), BufferSpecError> {
    let constraints = sample_asio_constraints();
    let request = NegotiationRequest {
        sample_rate_hz: 48_000,
        target_buffer_frames: 128,
        max_round_trip_ms: 15.0,
        require_low_latency: true,
    };
    let plan = negotiate_buffer_plan(&constraints, &request)?;
    let mut engine = BufferRecoveryEngine::new(&plan, constraints, sample_policy())?;

    assert_eq!(
        engine.record_xrun(XrunKind::Underrun),
        RecoveryDecision::KeepCurrent
    );
    assert_eq!(engine.snapshot().state, RecoveryState::Monitoring);

    assert_eq!(
        engine.record_xrun(XrunKind::Overrun),
        RecoveryDecision::RaiseBuffer(256)
    );
    assert_eq!(engine.snapshot().current_buffer_frames, 256);

    assert_eq!(
        engine.record_clean_callback(),
        RecoveryDecision::KeepCurrent
    );
    assert_eq!(
        engine.record_clean_callback(),
        RecoveryDecision::KeepCurrent
    );

    assert_eq!(
        engine.record_clean_callback(),
        RecoveryDecision::KeepCurrent
    );
    assert_eq!(
        engine.record_clean_callback(),
        RecoveryDecision::KeepCurrent
    );
    assert_eq!(
        engine.record_clean_callback(),
        RecoveryDecision::KeepCurrent
    );
    assert_eq!(
        engine.record_clean_callback(),
        RecoveryDecision::LowerBuffer(128)
    );
    assert_eq!(engine.snapshot().state, RecoveryState::Nominal);
    assert_eq!(engine.snapshot().current_buffer_frames, 128);
    Ok(())
}

#[test]
fn recovery_device_reset_and_safe_mode() -> Result<(), BufferSpecError> {
    let constraints = sample_asio_constraints();
    let request = NegotiationRequest {
        sample_rate_hz: 48_000,
        target_buffer_frames: 128,
        max_round_trip_ms: 15.0,
        require_low_latency: true,
    };
    let plan = negotiate_buffer_plan(&constraints, &request)?;
    let mut engine = BufferRecoveryEngine::new(&plan, constraints, sample_policy())?;

    assert_eq!(
        engine.acknowledge_device_reset(),
        Err(BufferSpecError::NoPendingDeviceReset)
    );
    assert_eq!(
        engine.record_xrun(XrunKind::DeviceReset),
        RecoveryDecision::TriggerDeviceReset
    );
    assert_eq!(
        engine.snapshot().state,
        RecoveryState::DeviceRecoveryRequired
    );
    assert_eq!(engine.acknowledge_device_reset()?, 128);

    assert_eq!(
        engine.record_xrun(XrunKind::DeviceReset),
        RecoveryDecision::EnterSafeMode(1_024)
    );
    assert_eq!(engine.snapshot().state, RecoveryState::LockedSafeMode);
    assert_eq!(engine.snapshot().current_buffer_frames, 1_024);
    assert_eq!(
        engine.record_xrun(XrunKind::CallbackTimeout),
        RecoveryDecision::KeepCurrent
    );
    Ok(())
}

#[test]
fn error_messages_are_chinese() {
    let msg = BufferSpecError::UnsupportedSampleRate(192_000).to_string();
    assert!(msg.contains("采样率"));
    let msg2 = BufferSpecError::NoPendingDeviceReset.to_string();
    assert!(msg2.contains("设备重建"));
    let msg3 = BufferSpecError::ExclusiveModeUnavailable(DriverBackend::WasapiShared).to_string();
    assert!(msg3.contains("独占"));
}
