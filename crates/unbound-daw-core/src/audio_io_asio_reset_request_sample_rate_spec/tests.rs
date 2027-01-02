use super::*;

fn sample_config() -> StreamConfig {
    StreamConfig {
        sample_rate_hz: 48_000,
        buffer_frames: 128,
        input_channels: 2,
        output_channels: 2,
        latencies: LatencyPair {
            input_frames: 160,
            output_frames: 192,
        },
    }
}

fn make_machine() -> Result<AsioResetStateMachine, AsioResetError> {
    AsioResetStateMachine::new(sample_config(), AsioResetPolicy::default())
}

#[test]
fn initial_stream_start_and_epoch_history() {
    let mut sm = match make_machine() {
        Ok(m) => m,
        Err(e) => {
            assert!(false, "初始化失败: {}", e);
            return;
        }
    };
    assert_eq!(sm.phase(), StreamPhase::Idle);
    assert_eq!(sm.epoch(), 0);

    let action = sm.start_initial_stream(1_000);
    assert_eq!(action, Ok(RebuildAction::StartStream { epoch: 1 }));
    assert_eq!(sm.phase(), StreamPhase::Running);
    assert_eq!(sm.epoch(), 1);
    assert_eq!(sm.history().len(), 1);
}

#[test]
fn latencies_changed_updates_in_place_without_reset() {
    let mut sm = match make_machine() {
        Ok(m) => m,
        Err(_) => return,
    };
    assert!(sm.start_initial_stream(1_000).is_ok());

    let ev = AsioEvent {
        seq: 1,
        timestamp_us: 2_000,
        kind: AsioCallbackKind::LatenciesChanged,
        requested_sample_rate_hz: None,
        requested_buffer_frames: None,
        reported_latencies: Some(LatencyPair {
            input_frames: 176,
            output_frames: 184,
        }),
    };
    assert_eq!(
        sm.enqueue_callback(ev),
        Ok(RebuildAction::CoalesceEvent { seq: 1 })
    );
    assert_eq!(sm.flush_due_callbacks(5_000), Ok(Vec::new()));

    let actions = sm.flush_due_callbacks(17_000);
    assert_eq!(
        actions,
        Ok(vec![RebuildAction::UpdateLatencyCompensation {
            previous: LatencyPair {
                input_frames: 160,
                output_frames: 192,
            },
            current: LatencyPair {
                input_frames: 176,
                output_frames: 184,
            },
            input_delta_frames: 16,
            output_delta_frames: -8,
        }])
    );
    assert_eq!(sm.phase(), StreamPhase::Running);
    assert_eq!(sm.metrics().latency_updates, 1);
    assert_eq!(sm.metrics().reset_cycles_started, 0);
}

#[test]
fn reset_request_coalesces_and_rebuilds_full_cycle() {
    let mut sm = match make_machine() {
        Ok(m) => m,
        Err(_) => return,
    };
    assert!(sm.start_initial_stream(0).is_ok());

    let ev1 = AsioEvent {
        seq: 10,
        timestamp_us: 1_000,
        kind: AsioCallbackKind::ResetRequest,
        requested_sample_rate_hz: Some(96_000),
        requested_buffer_frames: None,
        reported_latencies: None,
    };
    let ev2 = AsioEvent {
        seq: 11,
        timestamp_us: 2_000,
        kind: AsioCallbackKind::LatenciesChanged,
        requested_sample_rate_hz: None,
        requested_buffer_frames: Some(256),
        reported_latencies: Some(LatencyPair {
            input_frames: 280,
            output_frames: 300,
        }),
    };
    assert!(sm.enqueue_callback(ev1).is_ok());
    assert!(sm.enqueue_callback(ev2).is_ok());
    assert_eq!(sm.metrics().coalesced_callbacks, 1);
    assert_eq!(sm.pending_count(), 2);

    let flushed = sm.flush_due_callbacks(20_000);
    assert_eq!(
        flushed,
        Ok(vec![RebuildAction::DrainAndStopStream {
            reason: RenegotiationReason::DriverResetRequest,
        }])
    );
    assert_eq!(sm.phase(), StreamPhase::Quiescing);
    assert_eq!(sm.advance_step(21_000), Ok(RebuildAction::DisposeBuffers));
    assert_eq!(
        sm.advance_step(22_000),
        Ok(RebuildAction::ApplySampleRate {
            sample_rate_hz: 96_000,
        })
    );
    assert_eq!(
        sm.advance_step(23_000),
        Ok(RebuildAction::AllocateBuffers {
            buffer_frames: 256,
            input_channels: 2,
            output_channels: 2,
        })
    );
    assert_eq!(
        sm.advance_step(24_000),
        Ok(RebuildAction::UpdateLatencyCompensation {
            previous: LatencyPair {
                input_frames: 160,
                output_frames: 192,
            },
            current: LatencyPair {
                input_frames: 280,
                output_frames: 300,
            },
            input_delta_frames: 120,
            output_delta_frames: 108,
        })
    );
    assert_eq!(
        sm.advance_step(25_000),
        Ok(RebuildAction::StartStream { epoch: 2 })
    );
    assert_eq!(sm.phase(), StreamPhase::Running);
    assert_eq!(sm.current_config().sample_rate_hz, 96_000);
    assert_eq!(sm.current_config().buffer_frames, 256);
    assert_eq!(sm.metrics().reset_cycles_completed, 1);
    assert_eq!(sm.history().len(), 2);
}

#[test]
fn failure_triggers_rollback_then_fault_and_recovers() {
    let mut sm = match make_machine() {
        Ok(m) => m,
        Err(_) => return,
    };
    assert!(sm.start_initial_stream(0).is_ok());
    let ev = AsioEvent {
        seq: 1,
        timestamp_us: 1_000,
        kind: AsioCallbackKind::SampleRateDidChange,
        requested_sample_rate_hz: Some(96_000),
        requested_buffer_frames: None,
        reported_latencies: None,
    };
    assert!(sm.enqueue_callback(ev).is_ok());
    assert!(sm.flush_due_callbacks(20_000).is_ok());
    assert_eq!(sm.advance_step(21_000), Ok(RebuildAction::DisposeBuffers));

    let rb1 = sm.report_step_failure(22_000, 0xE001);
    assert_eq!(
        rb1,
        Ok(RebuildAction::RollbackToStable {
            config: sample_config(),
            attempt: 1,
        })
    );
    assert_eq!(sm.phase(), StreamPhase::ReleasingBuffers);
    assert_eq!(sm.metrics().rollback_count, 1);

    let rb2 = sm.report_step_failure(23_000, 0xE002);
    assert_eq!(
        rb2,
        Ok(RebuildAction::RollbackToStable {
            config: sample_config(),
            attempt: 2,
        })
    );

    let fault = sm.report_step_failure(24_000, 0xE003);
    assert_eq!(
        fault,
        Ok(RebuildAction::EnterFault {
            code: 0xE003,
            consecutive_failures: 3,
        })
    );
    assert!(sm.is_faulted());
    assert_eq!(sm.last_fault_code(), Some(0xE003));
    assert_eq!(sm.metrics().fault_count, 1);
    assert_eq!(
        sm.flush_due_callbacks(25_000),
        Err(AsioResetError::StreamFaulted)
    );

    let rec = sm.recover_from_fault(26_000);
    assert_eq!(
        rec,
        Ok(RebuildAction::DrainAndStopStream {
            reason: RenegotiationReason::FaultRecovery,
        })
    );
    assert_eq!(sm.phase(), StreamPhase::Quiescing);
    assert!(sm.advance_step(27_000).is_ok());
    assert!(sm.advance_step(28_000).is_ok());
    assert!(sm.advance_step(29_000).is_ok());
    assert!(sm.advance_step(30_000).is_ok());
    assert_eq!(
        sm.advance_step(31_000),
        Ok(RebuildAction::StartStream { epoch: 2 })
    );
    assert_eq!(sm.phase(), StreamPhase::Running);
}

#[test]
fn rejects_out_of_order_and_timestamp_regression() {
    let mut sm = match make_machine() {
        Ok(m) => m,
        Err(_) => return,
    };
    assert!(sm.start_initial_stream(10_000).is_ok());
    let ev1 = AsioEvent {
        seq: 5,
        timestamp_us: 11_000,
        kind: AsioCallbackKind::LatenciesChanged,
        requested_sample_rate_hz: None,
        requested_buffer_frames: None,
        reported_latencies: None,
    };
    assert!(sm.enqueue_callback(ev1).is_ok());

    let ev_old_seq = AsioEvent {
        seq: 5,
        timestamp_us: 12_000,
        kind: AsioCallbackKind::LatenciesChanged,
        requested_sample_rate_hz: None,
        requested_buffer_frames: None,
        reported_latencies: None,
    };
    assert_eq!(
        sm.enqueue_callback(ev_old_seq),
        Err(AsioResetError::SequenceOutOfOrder {
            last_seq: 5,
            received_seq: 5,
        })
    );

    let ev_old_ts = AsioEvent {
        seq: 6,
        timestamp_us: 10_500,
        kind: AsioCallbackKind::LatenciesChanged,
        requested_sample_rate_hz: None,
        requested_buffer_frames: None,
        reported_latencies: None,
    };
    assert_eq!(
        sm.enqueue_callback(ev_old_ts),
        Err(AsioResetError::TimestampRegression {
            last_us: 11_000,
            received_us: 10_500,
        })
    );
}

#[test]
fn validates_policy_and_round_trip_latency() {
    let mut bad_policy = AsioResetPolicy::default();
    bad_policy.max_pending_events = 0;
    assert!(matches!(
        AsioResetStateMachine::new(sample_config(), bad_policy),
        Err(AsioResetError::InvalidPolicy { .. })
    ));

    let pair = LatencyPair {
        input_frames: 240,
        output_frames: 240,
    };
    assert_eq!(pair.total_frames(), 480);
    assert_eq!(pair.round_trip_us(48_000), Ok(10_000));
    assert_eq!(
        pair.round_trip_us(0),
        Err(AsioResetError::InvalidSampleRate { sample_rate_hz: 0 })
    );
}

#[test]
fn error_display_is_simplified_chinese() {
    let msg = AsioResetError::UnsupportedSampleRate {
        sample_rate_hz: 22_050,
    }
    .to_string();
    assert!(msg.contains("采样率"));
    assert!(msg.contains("22050"));
}
