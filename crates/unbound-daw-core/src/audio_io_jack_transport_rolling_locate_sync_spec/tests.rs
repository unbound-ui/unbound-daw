use super::*;

fn default_spec() -> Result<JackTransportSyncSpec, JackTransportSyncError> {
    JackTransportSyncSpec::new(JackTransportSyncConfig::default())
}

#[test]
fn config_validation_rejects_out_of_bounds_values() {
    let bad_rate = JackTransportSyncConfig {
        sample_rate_hz: 4_000,
        ..JackTransportSyncConfig::default()
    };
    let err_rate = bad_rate.validate();
    assert!(matches!(
        err_rate,
        Err(JackTransportSyncError::InvalidSampleRate(4_000))
    ));

    let bad_buf = JackTransportSyncConfig {
        buffer_frames: 8,
        ..JackTransportSyncConfig::default()
    };
    assert!(matches!(
        bad_buf.validate(),
        Err(JackTransportSyncError::InvalidBufferFrames(8))
    ));

    let bad_timeout = JackTransportSyncConfig {
        sync_timeout_ms: 5,
        ..JackTransportSyncConfig::default()
    };
    assert!(matches!(
        bad_timeout.validate(),
        Err(JackTransportSyncError::InvalidSyncTimeoutMs(5))
    ));

    let bad_poll = JackTransportSyncConfig {
        sync_timeout_ms: 100,
        poll_interval_ms: 200,
        ..JackTransportSyncConfig::default()
    };
    assert!(matches!(
        bad_poll.validate(),
        Err(JackTransportSyncError::InvalidPollIntervalMs {
            poll_ms: 200,
            timeout_ms: 100
        })
    ));
}

#[test]
fn fast_clients_transition_immediately_to_rolling() -> Result<(), JackTransportSyncError> {
    let mut spec = default_spec()?;
    spec.register_client(
        "meter-bridge".to_string(),
        "电平表桥接".to_string(),
        false,
        10,
        false,
        0,
    )?;
    let outcome = spec.request_locate(1, 96_000, 10_000, true)?;
    assert_eq!(
        outcome,
        SyncTransitionOutcome::StateChanged {
            from: TransportState::Stopped,
            to: TransportState::Rolling,
            target_frame: 96_000,
        }
    );
    assert_eq!(spec.snapshot().transport_state, TransportState::Rolling);
    assert_eq!(spec.snapshot().completed_locates, 1);
    assert_eq!(spec.snapshot().current_frame, 96_000);
    Ok(())
}

#[test]
fn slow_sync_waits_for_all_clients_then_rolls() -> Result<(), JackTransportSyncError> {
    let mut spec = default_spec()?;
    spec.register_client(
        "disk-stream".to_string(),
        "磁盘流播放器".to_string(),
        true,
        1,
        true,
        0,
    )?;
    spec.register_client(
        "video-deck".to_string(),
        "视频同期引擎".to_string(),
        true,
        2,
        false,
        0,
    )?;

    let req = spec.request_locate(10, 48_000, 1_000, true)?;
    assert_eq!(
        req,
        SyncTransitionOutcome::StateChanged {
            from: TransportState::Stopped,
            to: TransportState::Starting,
            target_frame: 48_000,
        }
    );

    let first_ready = spec.report_client_ready("disk-stream", 48_000, 120_000)?;
    assert_eq!(
        first_ready,
        SyncTransitionOutcome::WaitingForClients {
            pending_count: 1,
            ready_count: 1,
        }
    );

    let audit = spec.audit(200_000)?;
    assert_eq!(audit.pending_count, 1);
    assert_eq!(audit.ready_count, 1);
    assert!(!audit.can_start_rolling);
    assert_eq!(audit.slowest_client_id.as_deref(), Some("disk-stream"));
    assert_eq!(audit.slowest_latency_us, Some(119_000));

    let second_ready = spec.report_client_ready("video-deck", 48_000, 350_000)?;
    assert_eq!(
        second_ready,
        SyncTransitionOutcome::StateChanged {
            from: TransportState::Starting,
            to: TransportState::Rolling,
            target_frame: 48_000,
        }
    );
    assert_eq!(spec.snapshot().completed_locates, 1);
    Ok(())
}

#[test]
fn timeout_aborts_when_required_client_blocks() -> Result<(), JackTransportSyncError> {
    let config = JackTransportSyncConfig {
        sync_timeout_ms: 500,
        poll_interval_ms: 10,
        allow_partial_ready_fallback: true,
        ..JackTransportSyncConfig::default()
    };
    let mut spec = JackTransportSyncSpec::new(config)?;
    spec.register_client(
        "sampler-a".to_string(),
        "主采样器".to_string(),
        true,
        1,
        true,
        0,
    )?;
    spec.register_client(
        "aux-b".to_string(),
        "辅助视觉".to_string(),
        true,
        2,
        false,
        0,
    )?;

    spec.request_locate(7, 192_000, 100_000, true)?;
    let _ = spec.report_client_ready("aux-b", 192_000, 150_000)?;

    let abort = spec.advance_clock(600_000)?;
    assert_eq!(
        abort,
        SyncTransitionOutcome::AbortedDueToTimeout {
            timed_out_count: 1,
            required_blocked: true,
        }
    );
    assert_eq!(spec.snapshot().transport_state, TransportState::Stopped);
    assert_eq!(spec.snapshot().aborted_locates, 1);
    assert_eq!(spec.snapshot().timeout_events, 1);
    assert!(spec.snapshot().timed_out_clients.contains("sampler-a"));
    Ok(())
}

#[test]
fn timeout_allows_partial_fallback_for_optional_client() -> Result<(), JackTransportSyncError> {
    let config = JackTransportSyncConfig {
        sync_timeout_ms: 200,
        poll_interval_ms: 5,
        allow_partial_ready_fallback: true,
        ..JackTransportSyncConfig::default()
    };
    let mut spec = JackTransportSyncSpec::new(config)?;
    spec.register_client(
        "core-audio".to_string(),
        "核心音频引擎".to_string(),
        true,
        1,
        true,
        0,
    )?;
    spec.register_client(
        "ext-clock".to_string(),
        "外部时钟显示".to_string(),
        true,
        5,
        false,
        0,
    )?;

    spec.request_locate(2, 24_000, 0, true)?;
    let _ = spec.report_client_ready("core-audio", 24_000, 50_000)?;

    let outcome = spec.advance_clock(200_000)?;
    assert_eq!(
        outcome,
        SyncTransitionOutcome::PartialTimeoutFallback {
            timed_out_count: 1,
            target_frame: 24_000,
        }
    );
    assert_eq!(spec.snapshot().transport_state, TransportState::Rolling);
    assert_eq!(spec.snapshot().completed_locates, 1);
    assert!(spec.snapshot().timed_out_clients.contains("ext-clock"));
    Ok(())
}

#[test]
fn loop_range_transitions_into_looping_state() -> Result<(), JackTransportSyncError> {
    let mut spec = default_spec()?;
    assert!(matches!(
        spec.set_loop_range(48_000, 48_000),
        Err(JackTransportSyncError::EmptyLoopRange {
            start_frame: 48_000,
            end_frame: 48_000
        })
    ));
    spec.set_loop_range(0, 96_000)?;
    spec.register_client(
        "loop-client".to_string(),
        "循环同步".to_string(),
        false,
        1,
        false,
        0,
    )?;
    let outcome = spec.start_transport(1_000)?;
    assert_eq!(
        outcome,
        SyncTransitionOutcome::StateChanged {
            from: TransportState::Stopped,
            to: TransportState::Looping,
            target_frame: 0,
        }
    );
    spec.clear_loop_range();
    let stop_outcome = spec.stop_transport(2_000)?;
    assert_eq!(
        stop_outcome,
        SyncTransitionOutcome::StateChanged {
            from: TransportState::Looping,
            to: TransportState::Stopped,
            target_frame: 0,
        }
    );
    Ok(())
}

#[test]
fn error_messages_and_monotonic_timestamps() -> Result<(), JackTransportSyncError> {
    let mut spec = default_spec()?;
    let empty_err = spec.register_client("   ".to_string(), "空".to_string(), true, 1, false, 0);
    assert!(matches!(
        empty_err,
        Err(JackTransportSyncError::EmptyClientId)
    ));

    spec.register_client("c1".to_string(), "客户端一".to_string(), true, 1, true, 0)?;
    let dup_err = spec.register_client("c1".to_string(), "重复".to_string(), true, 1, true, 0);
    assert!(matches!(
        dup_err,
        Err(JackTransportSyncError::DuplicateClient(_))
    ));

    spec.request_locate(99, 1_024, 5_000, false)?;
    let ts_err = spec.advance_clock(4_999);
    assert!(matches!(
        ts_err,
        Err(JackTransportSyncError::InvalidTimestamp {
            current_us: 4_999,
            last_us: 5_000
        })
    ));

    spec.set_client_excluded("c1", true)?;
    let excl_err = spec.report_client_ready("c1", 1_024, 6_000);
    assert!(matches!(
        excl_err,
        Err(JackTransportSyncError::ClientExcluded(_))
    ));

    let msg = JackTransportSyncError::RequiredClientTimedOut("c1".to_string()).to_string();
    assert!(msg.contains("关键慢同步客户端"));
    Ok(())
}

#[test]
fn retry_limit_and_timing_helpers() -> Result<(), JackTransportSyncError> {
    let config = JackTransportSyncConfig {
        max_locate_retries: 1,
        ..JackTransportSyncConfig::default()
    };
    let mut spec = JackTransportSyncSpec::new(config)?;
    spec.register_client("slow".to_string(), "慢速".to_string(), true, 1, true, 0)?;
    spec.request_locate(42, 48_000, 0, true)?;
    spec.request_locate(42, 48_000, 1_000, true)?;
    let retry_err = spec.request_locate(42, 48_000, 2_000, true);
    assert!(matches!(
        retry_err,
        Err(JackTransportSyncError::MaxLocateRetriesExceeded {
            request_id: 42,
            retries: 2
        })
    ));

    assert_eq!(spec.frames_to_us(48_000), 1_000_000);
    assert_eq!(spec.block_duration_us(), 2_666);
    assert_eq!(spec.timeout_budget_us(), 2_000_000);
    Ok(())
}
