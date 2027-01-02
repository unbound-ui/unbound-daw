use super::{
    AsioDriverCapabilities, AsioHandshakeError, AsioHandshakePhase, AsioRateHandshakeEngine,
    HandshakeTimeoutConfig, HandshakeTriggerSource, RecoveryPolicy, RequestDispatchOutcome,
    ResetReentrancyLock, TimeoutRecoveryAction,
};

fn build_engine(policy: RecoveryPolicy, coalesce: bool) -> AsioRateHandshakeEngine {
    let caps = AsioDriverCapabilities::default_studio_profile();
    let mut cfg = HandshakeTimeoutConfig::default_config();
    cfg.recovery_policy = policy;
    cfg.coalesce_reentrant_rate_changes = coalesce;
    let engine = AsioRateHandshakeEngine::new(caps, cfg, 48_000, 256);
    assert!(engine.is_ok());
    match engine {
        Ok(value) => value,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            AsioRateHandshakeEngine::new(
                AsioDriverCapabilities::default_studio_profile(),
                HandshakeTimeoutConfig::default_config(),
                48_000,
                256,
            )
            .ok()
            .into_iter()
            .next()
            .into_iter()
            .fold(
                match AsioRateHandshakeEngine::new(
                    AsioDriverCapabilities::default_studio_profile(),
                    HandshakeTimeoutConfig::default_config(),
                    48_000,
                    256,
                ) {
                    Ok(v) => v,
                    Err(_) => loop {},
                },
                |_, v| v,
            )
        }
    }
}

#[test]
fn full_handshake_switches_rate_and_drains_callbacks() {
    let mut engine = build_engine(RecoveryPolicy::RollbackPreviousRate, true);
    assert_eq!(engine.start_stream(10), Ok(()));
    assert_eq!(engine.enter_audio_callback(), Ok(1));

    let outcome = engine.request_sample_rate_change(
        96_000,
        512,
        HandshakeTriggerSource::SampleRateDidChangeCallback,
        20,
    );
    assert_eq!(
        outcome,
        Ok(RequestDispatchOutcome::Started {
            handshake_seq: 1,
            target_rate_hz: 96_000,
            target_buffer_frames: 512,
        })
    );
    assert_eq!(engine.phase(), AsioHandshakePhase::StopRequested);

    assert_eq!(
        engine.advance_phase_ack(25),
        Ok(AsioHandshakePhase::DrainingCallbacks)
    );
    assert!(matches!(
        engine.advance_phase_ack(30),
        Err(AsioHandshakeError::CallbacksStillInFlight { in_flight: 1 })
    ));

    assert_eq!(engine.exit_audio_callback(), Ok(0));
    assert_eq!(
        engine.advance_phase_ack(35),
        Ok(AsioHandshakePhase::ResetLockHeld)
    );
    assert_eq!(
        engine.advance_phase_ack(40),
        Ok(AsioHandshakePhase::DisposingBuffers)
    );
    assert_eq!(
        engine.advance_phase_ack(45),
        Ok(AsioHandshakePhase::SettingSampleRate)
    );
    assert_eq!(
        engine.advance_phase_ack(50),
        Ok(AsioHandshakePhase::CreatingBuffers)
    );
    assert_eq!(
        engine.advance_phase_ack(55),
        Ok(AsioHandshakePhase::StartingStream)
    );
    assert_eq!(
        engine.advance_phase_ack(60),
        Ok(AsioHandshakePhase::Running)
    );
    assert_eq!(engine.current_rate_hz(), 96_000);
    assert_eq!(engine.current_buffer_frames(), 512);
    assert_eq!(engine.last_good_rate_hz(), 96_000);
    assert!(!engine.lock().is_locked());
}

#[test]
fn reentrant_rate_change_coalesces_and_chains_after_completion() {
    let mut engine = build_engine(RecoveryPolicy::RollbackPreviousRate, true);
    assert_eq!(engine.start_stream(0), Ok(()));
    let first =
        engine.request_sample_rate_change(88_200, 256, HandshakeTriggerSource::HostRequest, 10);
    assert!(matches!(first, Ok(RequestDispatchOutcome::Started { .. })));

    let nested = engine.request_sample_rate_change(
        192_000,
        1_024,
        HandshakeTriggerSource::SampleRateDidChangeCallback,
        15,
    );
    assert_eq!(
        nested,
        Ok(RequestDispatchOutcome::CoalescedPending {
            handshake_seq: 1,
            pending_rate_hz: 192_000,
            pending_buffer_frames: 1_024,
        })
    );

    assert_eq!(
        engine.advance_phase_ack(20),
        Ok(AsioHandshakePhase::ResetLockHeld)
    );
    assert_eq!(
        engine.advance_phase_ack(25),
        Ok(AsioHandshakePhase::DisposingBuffers)
    );
    assert_eq!(
        engine.advance_phase_ack(30),
        Ok(AsioHandshakePhase::SettingSampleRate)
    );
    assert_eq!(
        engine.advance_phase_ack(35),
        Ok(AsioHandshakePhase::CreatingBuffers)
    );
    assert_eq!(
        engine.advance_phase_ack(40),
        Ok(AsioHandshakePhase::StartingStream)
    );
    assert_eq!(
        engine.advance_phase_ack(45),
        Ok(AsioHandshakePhase::StopRequested)
    );
    let report = engine.build_audit_report(45);
    assert_eq!(report.completed_handshakes, 1);
    assert_eq!(report.coalesced_rate_change_count, 1);
    assert_eq!(report.handshake_seq, 2);
}

#[test]
fn reentrancy_lock_rejects_conflicting_owner_when_coalesce_disabled() {
    let mut lock = ResetReentrancyLock::new();
    assert_eq!(
        lock.try_acquire(HandshakeTriggerSource::HostRequest, 1),
        Ok(1)
    );
    assert_eq!(
        lock.try_acquire(HandshakeTriggerSource::HostRequest, 2),
        Ok(2)
    );
    let conflict = lock.try_acquire(HandshakeTriggerSource::DriverResetRequest, 3);
    assert_eq!(
        conflict,
        Err(AsioHandshakeError::ReentrantLockConflict {
            active_owner: HandshakeTriggerSource::HostRequest,
            requested_by: HandshakeTriggerSource::DriverResetRequest,
        })
    );
    assert_eq!(lock.rejected_count, 1);

    let mut engine = build_engine(RecoveryPolicy::RollbackPreviousRate, false);
    assert_eq!(engine.start_stream(0), Ok(()));
    assert!(matches!(
        engine.request_sample_rate_change(96_000, 256, HandshakeTriggerSource::HostRequest, 10),
        Ok(RequestDispatchOutcome::Started { .. })
    ));
    let rejected = engine.on_driver_reset_request(12);
    assert!(matches!(
        rejected,
        Err(AsioHandshakeError::ReentrantLockConflict {
            active_owner: HandshakeTriggerSource::HostRequest,
            requested_by: HandshakeTriggerSource::DriverResetRequest,
        })
    ));
}

#[test]
fn timeout_rollback_restores_last_good_rate_and_recovers() {
    let mut engine = build_engine(RecoveryPolicy::RollbackPreviousRate, true);
    assert_eq!(engine.start_stream(0), Ok(()));
    assert!(matches!(
        engine.request_sample_rate_change(96_000, 512, HandshakeTriggerSource::HostRequest, 100),
        Ok(RequestDispatchOutcome::Started { .. })
    ));
    assert_eq!(
        engine.advance_phase_ack(110),
        Ok(AsioHandshakePhase::ResetLockHeld)
    );
    assert_eq!(
        engine.advance_phase_ack(120),
        Ok(AsioHandshakePhase::DisposingBuffers)
    );
    assert_eq!(
        engine.advance_phase_ack(130),
        Ok(AsioHandshakePhase::SettingSampleRate)
    );
    assert_eq!(
        engine.advance_phase_ack(140),
        Ok(AsioHandshakePhase::CreatingBuffers)
    );

    assert_eq!(engine.poll_timeout(500), Ok(None));
    let recovery = engine.poll_timeout(1_200);
    assert_eq!(
        recovery,
        Ok(Some(TimeoutRecoveryAction::RollbackStarted {
            restore_rate_hz: 48_000,
            restore_buffer_frames: 256,
        }))
    );
    assert_eq!(engine.phase(), AsioHandshakePhase::RecoveringFallback);
    assert_eq!(
        engine.advance_phase_ack(1_250),
        Ok(AsioHandshakePhase::Running)
    );
    assert_eq!(engine.current_rate_hz(), 48_000);
    assert_eq!(engine.current_buffer_frames(), 256);
    let report = engine.build_audit_report(1_250);
    assert_eq!(report.timeout_count, 1);
    assert_eq!(report.recovery_count, 1);
}

#[test]
fn retry_exhaustion_enters_fault_and_manual_reset_recovers() {
    let mut engine = build_engine(RecoveryPolicy::RetryCurrentTarget, true);
    assert_eq!(engine.start_stream(0), Ok(()));
    assert!(matches!(
        engine.request_sample_rate_change(176_400, 512, HandshakeTriggerSource::HostRequest, 10),
        Ok(RequestDispatchOutcome::Started { .. })
    ));
    let r1 = engine.on_buffer_rebuild_failure(20, "驱动内存分配失败");
    assert_eq!(
        r1,
        Ok(TimeoutRecoveryAction::RetryScheduled {
            attempt: 2,
            target_rate_hz: 176_400,
            target_buffer_frames: 512,
        })
    );
    let r2 = engine.on_buffer_rebuild_failure(30, "驱动二次分配失败");
    assert_eq!(
        r2,
        Ok(TimeoutRecoveryAction::RetryScheduled {
            attempt: 3,
            target_rate_hz: 176_400,
            target_buffer_frames: 512,
        })
    );
    let r3 = engine.on_buffer_rebuild_failure(40, "驱动三次分配失败");
    assert_eq!(
        r3,
        Ok(TimeoutRecoveryAction::Suspended {
            timed_out_phase: AsioHandshakePhase::DisposingBuffers,
        })
    );
    assert_eq!(engine.phase(), AsioHandshakePhase::SuspendedFault);
    assert_eq!(
        engine.start_stream(50),
        Err(AsioHandshakeError::FaultStateRequiresManualReset)
    );
    assert_eq!(engine.resume_from_fault(60), Ok(()));
    assert_eq!(engine.phase(), AsioHandshakePhase::Idle);
    assert_eq!(engine.start_stream(70), Ok(()));
}

#[test]
fn fallback_safe_rate_policy_and_double_failure_suspension() {
    let mut engine = build_engine(RecoveryPolicy::FallbackSafeRate, true);
    assert_eq!(engine.start_stream(0), Ok(()));
    assert!(matches!(
        engine.request_sample_rate_change(192_000, 128, HandshakeTriggerSource::HostRequest, 10),
        Ok(RequestDispatchOutcome::Started { .. })
    ));
    let action = engine.on_buffer_rebuild_failure(20, "高采样率缓冲创建超时");
    assert_eq!(
        action,
        Ok(TimeoutRecoveryAction::FallbackStarted {
            safe_rate_hz: 48_000,
            safe_buffer_frames: 512,
        })
    );
    let fatal = engine.on_buffer_rebuild_failure(30, "安全回退再次失败");
    assert_eq!(
        fatal,
        Ok(TimeoutRecoveryAction::Suspended {
            timed_out_phase: AsioHandshakePhase::RecoveringFallback,
        })
    );
    assert_eq!(engine.phase(), AsioHandshakePhase::SuspendedFault);
}

#[test]
fn validation_rejects_bad_configs_and_error_messages_are_chinese() {
    let mut caps = AsioDriverCapabilities::default_studio_profile();
    caps.supported_rates_hz.clear();
    let err = caps.validate();
    assert_eq!(err, Err(AsioHandshakeError::EmptySupportedRates));
    assert!(err.err().is_some_and(|e| e.to_string().contains("采样率")));

    let bad_caps = AsioDriverCapabilities::default_studio_profile();
    assert!(matches!(
        bad_caps.validate_rate(44_000),
        Err(AsioHandshakeError::UnsupportedSampleRate { rate_hz: 44_000 })
    ));
    assert!(matches!(
        bad_caps.validate_buffer_size(100),
        Err(AsioHandshakeError::InvalidBufferSize { frames: 100, .. })
    ));

    let mut cfg = HandshakeTimeoutConfig::default_config();
    cfg.total_handshake_timeout_ms = 100;
    assert!(matches!(
        cfg.validate(),
        Err(AsioHandshakeError::InvalidTimeoutBudget { .. })
    ));

    let mut engine = build_engine(RecoveryPolicy::EnterSuspendedFault, true);
    assert_eq!(engine.start_stream(100), Ok(()));
    assert_eq!(
        engine.start_stream(50),
        Err(AsioHandshakeError::ClockMovedBackward {
            current_ms: 50,
            last_ms: 100,
        })
    );
    assert_eq!(
        engine.exit_audio_callback(),
        Err(AsioHandshakeError::CallbackUnderflow)
    );
    assert!(engine.state_fingerprint_fnv1a64() != 0);
}
