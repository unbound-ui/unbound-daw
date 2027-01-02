use super::*;

fn sample_playback_geometry() -> AlsaPcmGeometry {
    AlsaPcmGeometry {
        sample_rate_hz: 48_000,
        channels: 2,
        period_frames: 128,
        buffer_frames: 512,
        format: AlsaSampleFormat::Float32Le,
        direction: AlsaStreamDirection::Playback,
    }
}

fn sample_capture_geometry() -> AlsaPcmGeometry {
    AlsaPcmGeometry {
        sample_rate_hz: 48_000,
        channels: 2,
        period_frames: 128,
        buffer_frames: 512,
        format: AlsaSampleFormat::S32Le,
        direction: AlsaStreamDirection::Capture,
    }
}

fn running_machine(
    geometry: AlsaPcmGeometry,
    policy: AlsaRecoveryPolicy,
) -> Result<AlsaPcmRecoveryMachine, AlsaRecoveryError> {
    let mut machine = AlsaPcmRecoveryMachine::new(geometry, policy)?;
    machine.transition_to(AlsaPcmState::Setup, 10)?;
    machine.transition_to(AlsaPcmState::Prepared, 20)?;
    machine.transition_to(AlsaPcmState::Running, 30)?;
    Ok(machine)
}

#[test]
fn geometry_validation_rejects_invalid_configs() {
    let mut bad_rate = sample_playback_geometry();
    bad_rate.sample_rate_hz = 1_000;
    assert!(matches!(
        bad_rate.validate(),
        Err(AlsaRecoveryError::InvalidSampleRate { value: 1_000 })
    ));

    let mut bad_channels = sample_playback_geometry();
    bad_channels.channels = 0;
    assert!(matches!(
        bad_channels.validate(),
        Err(AlsaRecoveryError::InvalidChannelCount { value: 0 })
    ));

    let mut bad_period = sample_playback_geometry();
    bad_period.period_frames = 8;
    assert!(matches!(
        bad_period.validate(),
        Err(AlsaRecoveryError::InvalidPeriodFrames { value: 8 })
    ));

    let mut non_multiple = sample_playback_geometry();
    non_multiple.buffer_frames = 300;
    assert!(matches!(
        non_multiple.validate(),
        Err(AlsaRecoveryError::InvalidBufferGeometry { .. })
    ));

    let mut too_small_buffer = sample_playback_geometry();
    too_small_buffer.buffer_frames = 128;
    assert!(matches!(
        too_small_buffer.validate(),
        Err(AlsaRecoveryError::InvalidBufferGeometry { .. })
    ));
}

#[test]
fn geometry_durations_and_sizes_match_target_values() -> Result<(), AlsaRecoveryError> {
    let geo = sample_playback_geometry();
    assert_eq!(geo.period_count(), 4);
    assert_eq!(geo.frame_byte_size()?, 8);
    assert_eq!(geo.buffer_byte_size()?, 4_096);
    assert_eq!(geo.period_duration_us(), 2_666);
    assert_eq!(geo.buffer_duration_us(), 10_666);
    Ok(())
}

#[test]
fn errno_classification_handles_positive_and_negative_values() -> Result<(), AlsaRecoveryError> {
    assert_eq!(AlsaPcmErrorCode::from_errno(-32)?, AlsaPcmErrorCode::Pipe);
    assert_eq!(AlsaPcmErrorCode::from_errno(32)?, AlsaPcmErrorCode::Pipe);
    assert_eq!(
        AlsaPcmErrorCode::from_errno(-86)?,
        AlsaPcmErrorCode::StrPipe
    );
    assert_eq!(AlsaPcmErrorCode::from_errno(-11)?, AlsaPcmErrorCode::Again);
    assert_eq!(
        AlsaPcmErrorCode::from_errno(-4)?,
        AlsaPcmErrorCode::Interrupted
    );
    assert_eq!(
        AlsaPcmErrorCode::from_errno(-19)?,
        AlsaPcmErrorCode::NoDevice
    );
    assert_eq!(AlsaPcmErrorCode::from_errno(-5)?, AlsaPcmErrorCode::IoError);
    assert_eq!(
        AlsaPcmErrorCode::from_errno(0),
        Err(AlsaRecoveryError::InvalidErrnoZero)
    );
    Ok(())
}

#[test]
fn epipe_playback_transitions_to_xrun_and_prepares_with_silence() -> Result<(), AlsaRecoveryError> {
    let mut machine = running_machine(sample_playback_geometry(), AlsaRecoveryPolicy::default())?;
    let decision = machine.handle_error(-32, 1_000)?;
    assert_eq!(decision.error_code, AlsaPcmErrorCode::Pipe);
    assert_eq!(decision.next_state, AlsaPcmState::Xrun);
    assert_eq!(decision.silence_frames_planned, 256);
    assert!(!decision.requires_reopen);
    assert!(decision.actions.contains(&AlsaRecoveryAction::CallPrepare));

    let fill_report = machine.apply_prepare_reset(1_200)?;
    assert_eq!(machine.state(), AlsaPcmState::Prepared);
    assert_eq!(fill_report.frames_written, 256);
    assert_eq!(fill_report.bytes_written, 256 * 2 * 4);
    assert_eq!(fill_report.fade_in_applied_frames, 64);

    machine.transition_to(AlsaPcmState::Running, 1_300)?;
    machine.mark_io_healthy(1_500);
    assert_eq!(machine.stats().consecutive_xruns, 0);
    assert_eq!(machine.stats().total_epipe_count, 1);
    assert_eq!(machine.stats().total_prepare_calls, 1);
    Ok(())
}

#[test]
fn epipe_capture_skips_playback_silence_preload() -> Result<(), AlsaRecoveryError> {
    let mut machine = running_machine(sample_capture_geometry(), AlsaRecoveryPolicy::default())?;
    let decision = machine.handle_error(-32, 1_000)?;
    assert_eq!(decision.next_state, AlsaPcmState::Xrun);
    assert_eq!(decision.silence_frames_planned, 0);
    assert!(!decision.requires_reopen);

    let fill_report = machine.apply_prepare_reset(1_100)?;
    assert_eq!(fill_report.frames_written, 0);
    assert_eq!(fill_report.bytes_written, 0);
    assert_eq!(fill_report.fade_in_applied_frames, 0);
    Ok(())
}

#[test]
fn consecutive_epipe_threshold_escalates_to_disconnected() -> Result<(), AlsaRecoveryError> {
    let policy = AlsaRecoveryPolicy {
        max_consecutive_xruns: 3,
        ..AlsaRecoveryPolicy::default()
    };
    let mut machine = running_machine(sample_playback_geometry(), policy)?;

    let d1 = machine.handle_error(-32, 100)?;
    assert!(!d1.requires_reopen);
    let d2 = machine.handle_error(-32, 200)?;
    assert!(!d2.requires_reopen);
    let d3 = machine.handle_error(-32, 300)?;
    assert!(d3.requires_reopen);
    assert_eq!(d3.next_state, AlsaPcmState::Disconnected);
    assert_eq!(machine.state(), AlsaPcmState::Disconnected);
    assert_eq!(machine.stats().total_reopen_escalations, 1);
    assert!(matches!(
        machine.apply_prepare_reset(400),
        Err(AlsaRecoveryError::FatalDeviceError { .. })
    ));
    Ok(())
}

#[test]
fn estrpipe_resume_backoff_and_fallback_to_prepare() -> Result<(), AlsaRecoveryError> {
    let policy = AlsaRecoveryPolicy {
        max_resume_retries: 3,
        resume_backoff_initial_us: 1_000,
        resume_backoff_max_us: 4_000,
        ..AlsaRecoveryPolicy::default()
    };
    let mut machine = running_machine(sample_playback_geometry(), policy)?;

    let decision = machine.handle_error(-86, 1_000)?;
    assert_eq!(decision.next_state, AlsaPcmState::Suspended);
    assert_eq!(machine.stats().total_estrpipe_count, 1);

    let a1 = machine.apply_resume_attempt(false, 2_000)?;
    assert_eq!(
        a1,
        AlsaRecoveryAction::WaitSuspendRelease { backoff_us: 2_000 }
    );
    let a2 = machine.apply_resume_attempt(false, 4_000)?;
    assert_eq!(
        a2,
        AlsaRecoveryAction::WaitSuspendRelease { backoff_us: 4_000 }
    );
    let a3 = machine.apply_resume_attempt(false, 8_000)?;
    assert_eq!(a3, AlsaRecoveryAction::CallPrepare);
    assert_eq!(machine.state(), AlsaPcmState::Xrun);

    machine.apply_prepare_reset(9_000)?;
    assert_eq!(machine.state(), AlsaPcmState::Prepared);
    Ok(())
}

#[test]
fn estrpipe_resume_success_restores_running_state() -> Result<(), AlsaRecoveryError> {
    let mut machine = running_machine(sample_playback_geometry(), AlsaRecoveryPolicy::default())?;
    machine.handle_error(-86, 1_000)?;
    let action = machine.apply_resume_attempt(true, 2_000)?;
    assert_eq!(action, AlsaRecoveryAction::ContinueIo);
    assert_eq!(machine.state(), AlsaPcmState::Running);
    Ok(())
}

#[test]
fn drain_completion_and_timeout_drop_behavior() -> Result<(), AlsaRecoveryError> {
    let mut machine = running_machine(sample_playback_geometry(), AlsaRecoveryPolicy::default())?;
    let action = machine.begin_drain(1_000)?;
    assert_eq!(action, AlsaRecoveryAction::CallDrain);
    assert_eq!(machine.state(), AlsaPcmState::Draining);

    let done = machine.complete_drain(20_000, 21_000)?;
    assert_eq!(done, AlsaRecoveryAction::ContinueIo);
    assert_eq!(machine.state(), AlsaPcmState::Setup);

    machine.transition_to(AlsaPcmState::Prepared, 22_000)?;
    machine.transition_to(AlsaPcmState::Running, 23_000)?;
    machine.begin_drain(24_000)?;
    let timed_out = machine.complete_drain(300_000, 324_000)?;
    assert_eq!(timed_out, AlsaRecoveryAction::CallDrop);
    assert_eq!(machine.state(), AlsaPcmState::Setup);
    assert_eq!(machine.stats().total_drop_calls, 1);
    Ok(())
}

#[test]
fn silence_fill_and_fade_protections_work_correctly() -> Result<(), AlsaRecoveryError> {
    let mut buf = vec![0.5_f32; 16];
    let report = fill_silence_f32(&mut buf, 2, 8)?;
    assert_eq!(report.frames_written, 8);
    assert_eq!(report.bytes_written, 64);
    assert!(verify_buffer_is_silent_f32(&buf, 1e-6)?);

    let mut raw = vec![0x7f_u8; 48];
    let raw_report = fill_silence_bytes(&mut raw, AlsaSampleFormat::S24Le, 2, 8)?;
    assert_eq!(raw_report.bytes_written, 48);
    assert!(raw.iter().all(|&b| b == 0));

    let mut fade_in = vec![1.0_f32; 16];
    let applied_in = apply_recovery_fade_in_f32(&mut fade_in, 2, 4)?;
    assert_eq!(applied_in, 4);
    assert_eq!(fade_in[0], 0.0);
    assert_eq!(fade_in[1], 0.0);
    assert!((fade_in[2] - 0.25).abs() < 1e-6);
    assert!((fade_in[8] - 1.0).abs() < 1e-6);

    let mut fade_out = vec![1.0_f32; 16];
    let applied_out = apply_pre_drain_fade_out_f32(&mut fade_out, 2, 4)?;
    assert_eq!(applied_out, 4);
    assert_eq!(fade_out[0], 1.0);
    assert_eq!(fade_out[14], 0.0);
    assert_eq!(fade_out[15], 0.0);
    Ok(())
}

#[test]
fn fatal_errors_and_transient_errors_are_tracked_in_report() -> Result<(), AlsaRecoveryError> {
    let mut machine = running_machine(sample_playback_geometry(), AlsaRecoveryPolicy::default())?;
    let transient = machine.handle_error(-11, 100)?;
    assert_eq!(transient.next_state, AlsaPcmState::Running);
    assert_eq!(transient.actions, vec![AlsaRecoveryAction::RetryTransfer]);

    let fatal = machine.handle_error(-19, 200)?;
    assert!(fatal.requires_reopen);
    assert_eq!(fatal.next_state, AlsaPcmState::Disconnected);

    let report = machine.build_report();
    assert_eq!(report.current_state, AlsaPcmState::Disconnected);
    assert_eq!(
        report.recommended_action,
        AlsaRecoveryAction::AbortAndReopen
    );
    assert_eq!(report.error_counts.get("EAGAIN").copied(), Some(1));
    assert_eq!(report.error_counts.get("ENODEV").copied(), Some(1));
    assert!(report.observed_errors.contains("EAGAIN"));
    assert!(report.observed_errors.contains("ENODEV"));
    assert!(report.health_score < 100.0);
    Ok(())
}

#[test]
fn prepare_retry_exhaustion_returns_chinese_error() -> Result<(), AlsaRecoveryError> {
    let policy = AlsaRecoveryPolicy {
        max_prepare_retries: 2,
        ..AlsaRecoveryPolicy::default()
    };
    let mut machine = running_machine(sample_playback_geometry(), policy)?;
    machine.handle_error(-32, 100)?;
    machine.apply_prepare_reset(200)?;
    machine.handle_error(-32, 300)?;
    machine.apply_prepare_reset(400)?;
    machine.handle_error(-32, 500)?;

    let err = machine.apply_prepare_reset(600);
    assert!(matches!(
        err,
        Err(AlsaRecoveryError::PrepareRetryExhausted {
            attempts: 3,
            max_attempts: 2
        })
    ));
    if let Err(e) = err {
        let msg = e.to_string();
        assert!(msg.contains("snd_pcm_prepare"));
        assert!(msg.contains("重试耗尽"));
    }
    Ok(())
}
