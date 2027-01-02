use super::*;

#[test]
fn config_validation_rejects_invalid_values() {
    let mut cfg = BounceConfig::default_48k(48_000);
    assert!(cfg.validate().is_ok());

    cfg.sample_rate = 4_000;
    assert!(matches!(
        cfg.validate(),
        Err(BounceSpecError::InvalidConfig {
            field: "sample_rate",
            ..
        })
    ));

    cfg = BounceConfig::default_48k(48_000);
    cfg.block_frames = 300;
    assert!(matches!(
        cfg.validate(),
        Err(BounceSpecError::InvalidConfig {
            field: "block_frames",
            ..
        })
    ));

    cfg = BounceConfig::default_48k(0);
    assert!(matches!(
        cfg.validate(),
        Err(BounceSpecError::ZeroFramesRequested)
    ));

    cfg = BounceConfig::default_48k(1024);
    cfg.max_stall_ms = cfg.max_wall_timeout_ms + 1;
    assert!(matches!(
        cfg.validate(),
        Err(BounceSpecError::InvalidConfig {
            field: "max_stall_ms",
            ..
        })
    ));
}

#[test]
fn config_derived_counts_are_exact() {
    let cfg = BounceConfig {
        sample_rate: 48_000,
        block_frames: 256,
        total_frames: 1_000,
        tail_flush_frames: 24,
        max_wall_timeout_ms: 10_000,
        max_stall_ms: 1_000,
        exit_handshake_timeout_ms: 2_000,
        max_consecutive_empty_callbacks: 4,
        max_xrun_retries: 2,
        require_exact_frame_count: true,
    };
    assert_eq!(cfg.expected_total_with_tail(), 1_024);
    assert_eq!(cfg.expected_callback_blocks(), 4);
    assert_eq!(cfg.audio_duration_ms(), 22);
}

#[test]
fn full_freewheel_bounce_lifecycle_completes_cleanly() {
    let mut scheduler = FreewheelBounceScheduler::default();
    let mut cfg = BounceConfig::default_48k(512);
    cfg.tail_flush_frames = 256;
    cfg.block_frames = 256;

    let sid = match scheduler.create_session(cfg) {
        Ok(id) => id,
        Err(err) => {
            assert!(false, "创建会话失败：{err}");
            return;
        }
    };
    assert!(scheduler.start_session(sid, 1_000).is_ok());
    assert_eq!(scheduler.active_session_id(), Some(sid));
    assert!(scheduler.confirm_entered(sid, 2_000).is_ok());

    let p1 = scheduler.dispatch_callback(
        sid,
        CallbackRecord {
            sequence: 1,
            timestamp_us: 3_000,
            frames_delivered: 256,
            outcome: CallbackOutcome::Processed,
            render_time_us: 120,
        },
    );
    assert_eq!(p1, Ok(FreewheelPhase::Running));

    let p2 = scheduler.dispatch_callback(
        sid,
        CallbackRecord {
            sequence: 2,
            timestamp_us: 4_000,
            frames_delivered: 256,
            outcome: CallbackOutcome::Processed,
            render_time_us: 180,
        },
    );
    assert_eq!(p2, Ok(FreewheelPhase::DrainingTail));

    let p3 = scheduler.dispatch_callback(
        sid,
        CallbackRecord {
            sequence: 3,
            timestamp_us: 5_000,
            frames_delivered: 256,
            outcome: CallbackOutcome::Processed,
            render_time_us: 90,
        },
    );
    assert_eq!(p3, Ok(FreewheelPhase::ExitingFreewheel));

    let plan = match scheduler.confirm_exited(sid, 6_000) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "确认退出失败：{err}");
            return;
        }
    };
    assert!(!plan.should_exit_freewheel);
    assert!(plan.should_restore_realtime_clock);
    assert!(!plan.should_discard_partial_output);
    assert_eq!(plan.safe_frames_committed, 768);
    assert_eq!(scheduler.active_session_id(), None);

    let session = match scheduler.get_session(sid) {
        Some(value) => value,
        None => {
            assert!(false, "应能查询到已完成会话");
            return;
        }
    };
    assert_eq!(session.phase, FreewheelPhase::Completed);
    assert_eq!(session.metrics.avg_callback_render_us(), 130);
    assert_eq!(session.metrics.max_callback_render_us, 180);
}

#[test]
fn concurrent_freewheel_sessions_are_rejected() {
    let mut scheduler = FreewheelBounceScheduler::default();
    let cfg = BounceConfig::default_48k(512);
    let s1 = match scheduler.create_session(cfg.clone()) {
        Ok(id) => id,
        Err(err) => {
            assert!(false, "创建会话一失败：{err}");
            return;
        }
    };
    let s2 = match scheduler.create_session(cfg) {
        Ok(id) => id,
        Err(err) => {
            assert!(false, "创建会话二失败：{err}");
            return;
        }
    };
    assert!(scheduler.start_session(s1, 0).is_ok());
    assert!(matches!(
        scheduler.start_session(s2, 100),
        Err(BounceSpecError::FreewheelAlreadyActive {
            active_session_id
        }) if active_session_id == s1
    ));
}

#[test]
fn duplicate_sequence_and_non_monotonic_timestamp_are_rejected() {
    let mut scheduler = FreewheelBounceScheduler::default();
    let cfg = BounceConfig::default_48k(1_024);
    let sid = match scheduler.create_session(cfg) {
        Ok(id) => id,
        Err(err) => {
            assert!(false, "创建会话失败：{err}");
            return;
        }
    };
    assert!(scheduler.start_session(sid, 10_000).is_ok());
    assert!(scheduler.confirm_entered(sid, 11_000).is_ok());
    assert!(
        scheduler
            .dispatch_callback(
                sid,
                CallbackRecord {
                    sequence: 7,
                    timestamp_us: 12_000,
                    frames_delivered: 256,
                    outcome: CallbackOutcome::Processed,
                    render_time_us: 100,
                },
            )
            .is_ok()
    );
    assert!(matches!(
        scheduler.dispatch_callback(
            sid,
            CallbackRecord {
                sequence: 7,
                timestamp_us: 13_000,
                frames_delivered: 256,
                outcome: CallbackOutcome::Processed,
                render_time_us: 100,
            },
        ),
        Err(BounceSpecError::DuplicateCallbackSequence { sequence: 7 })
    ));
    assert!(matches!(
        scheduler.dispatch_callback(
            sid,
            CallbackRecord {
                sequence: 8,
                timestamp_us: 11_500,
                frames_delivered: 256,
                outcome: CallbackOutcome::Processed,
                render_time_us: 100,
            },
        ),
        Err(BounceSpecError::NonMonotonicTimestamp {
            previous_us: 12_000,
            current_us: 11_500,
        })
    ));
}

#[test]
fn empty_callback_limit_triggers_timeout_and_exit_protection() {
    let mut scheduler = FreewheelBounceScheduler::default();
    let mut cfg = BounceConfig::default_48k(1_024);
    cfg.max_consecutive_empty_callbacks = 2;

    let sid = match scheduler.create_session(cfg) {
        Ok(id) => id,
        Err(err) => {
            assert!(false, "创建会话失败：{err}");
            return;
        }
    };
    assert!(scheduler.start_session(sid, 0).is_ok());
    assert!(scheduler.confirm_entered(sid, 1_000).is_ok());

    for seq in 1..=2 {
        assert!(
            scheduler
                .dispatch_callback(
                    sid,
                    CallbackRecord {
                        sequence: seq,
                        timestamp_us: seq * 2_000,
                        frames_delivered: 0,
                        outcome: CallbackOutcome::EmptyBuffer,
                        render_time_us: 0,
                    },
                )
                .is_ok()
        );
    }

    let third = scheduler.dispatch_callback(
        sid,
        CallbackRecord {
            sequence: 3,
            timestamp_us: 6_000,
            frames_delivered: 0,
            outcome: CallbackOutcome::EmptyBuffer,
            render_time_us: 0,
        },
    );
    assert!(matches!(
        third,
        Err(BounceSpecError::TimeoutTriggered {
            reason: TimeoutReason::EmptyCallbackLimitExceeded,
            ..
        })
    ));
    assert_eq!(scheduler.active_session_id(), None);

    let session = match scheduler.get_session(sid) {
        Some(value) => value,
        None => {
            assert!(false, "应能查询到超时会话");
            return;
        }
    };
    let plan = session.build_exit_protection_plan();
    assert!(plan.should_exit_freewheel);
    assert!(plan.should_restore_realtime_clock);
    assert!(plan.should_discard_partial_output);
    assert_eq!(
        plan.fallback_reason,
        Some(TimeoutReason::EmptyCallbackLimitExceeded)
    );
}

#[test]
fn watchdog_detects_stall_and_exit_handshake_timeout() {
    let mut scheduler = FreewheelBounceScheduler::default();
    let mut cfg = BounceConfig::default_48k(1_024);
    cfg.max_stall_ms = 500;
    cfg.max_wall_timeout_ms = 5_000;
    cfg.exit_handshake_timeout_ms = 200;

    let s1 = match scheduler.create_session(cfg.clone()) {
        Ok(id) => id,
        Err(err) => {
            assert!(false, "创建停滞测试会话失败：{err}");
            return;
        }
    };
    assert!(scheduler.start_session(s1, 0).is_ok());
    assert!(scheduler.confirm_entered(s1, 10_000).is_ok());
    assert!(matches!(
        scheduler.poll_watchdog(s1, 600_000),
        Err(BounceSpecError::TimeoutTriggered {
            reason: TimeoutReason::CallbackStallExceeded,
            ..
        })
    ));

    let s2 = match scheduler.create_session(cfg) {
        Ok(id) => id,
        Err(err) => {
            assert!(false, "创建退出握手测试会话失败：{err}");
            return;
        }
    };
    assert!(scheduler.start_session(s2, 1_000_000).is_ok());
    assert!(scheduler.request_exit(s2, 1_010_000).is_ok());
    assert!(matches!(
        scheduler.poll_watchdog(s2, 1_300_000),
        Err(BounceSpecError::TimeoutTriggered {
            reason: TimeoutReason::ExitHandshakeTimeout,
            ..
        })
    ));
}

#[test]
fn summary_and_chinese_error_display_work_properly() {
    let mut scheduler = FreewheelBounceScheduler::default();
    let mut cfg = BounceConfig::default_48k(256);
    cfg.tail_flush_frames = 0;

    let s1 = match scheduler.create_session(cfg.clone()) {
        Ok(id) => id,
        Err(err) => {
            assert!(false, "创建会话一失败：{err}");
            return;
        }
    };
    assert!(scheduler.start_session(s1, 0).is_ok());
    assert!(scheduler.abort_session(s1, 5_000).is_ok());

    let s2 = match scheduler.create_session(cfg) {
        Ok(id) => id,
        Err(err) => {
            assert!(false, "创建会话二失败：{err}");
            return;
        }
    };
    let summary = scheduler.summary_by_phase();
    assert_eq!(summary.get(&FreewheelPhase::Aborted), Some(&1));
    assert_eq!(summary.get(&FreewheelPhase::Idle), Some(&1));
    assert_eq!(s2, 2);

    let err_msg = BounceSpecError::FreewheelNotActive.to_string();
    assert!(err_msg.contains("自由轮询"));
}
