use super::{
    AuV2ChangeReason, AuV2CoordinatorReport, AuV2NotifyCommand, AuV2NotifyCoordinator,
    AuV2NotifyError, AuV2NotifyPhase, AuV2NotifyPolicy, AuV2NotifyProperty, AuV2PropertyEvent,
    AuV2UnitId, sanitize_seconds_to_frames,
};

fn default_unit(instance_id: u64, slot_index: u32) -> AuV2UnitId {
    AuV2UnitId::new(instance_id, slot_index)
}

#[test]
fn sanitize_rejects_invalid_numbers_and_sample_rate() {
    let err_sr = sanitize_seconds_to_frames(AuV2NotifyProperty::Latency, 0.01, 0, 1024, false);
    assert_eq!(
        err_sr,
        Err(AuV2NotifyError::InvalidSampleRate { sample_rate_hz: 0 })
    );

    let err_nan =
        sanitize_seconds_to_frames(AuV2NotifyProperty::TailTime, f64::NAN, 48_000, 1024, true);
    assert!(matches!(
        err_nan,
        Err(AuV2NotifyError::InvalidDurationValue {
            property: AuV2NotifyProperty::TailTime,
            ..
        })
    ));

    let err_inf = sanitize_seconds_to_frames(
        AuV2NotifyProperty::Latency,
        f64::INFINITY,
        48_000,
        1024,
        true,
    );
    assert!(matches!(
        err_inf,
        Err(AuV2NotifyError::InvalidDurationValue {
            property: AuV2NotifyProperty::Latency,
            ..
        })
    ));

    let err_neg =
        sanitize_seconds_to_frames(AuV2NotifyProperty::Latency, -0.001, 48_000, 1024, true);
    assert!(matches!(
        err_neg,
        Err(AuV2NotifyError::InvalidDurationValue {
            property: AuV2NotifyProperty::Latency,
            ..
        })
    ));
}

#[test]
fn sanitize_clamps_or_errors_on_limit_exceeded() {
    let clamped = sanitize_seconds_to_frames(AuV2NotifyProperty::Latency, 10.0, 48_000, 2048, true);
    assert!(clamped.is_ok());
    if let Ok(value) = clamped {
        assert_eq!(value.frames, 2048);
        assert!(value.clamped);
    }

    let rejected =
        sanitize_seconds_to_frames(AuV2NotifyProperty::TailTime, 10.0, 48_000, 2048, false);
    assert_eq!(
        rejected,
        Err(AuV2NotifyError::TailLimitExceeded {
            frames: u64::MAX,
            limit: 2048,
        })
    );
}

#[test]
fn debounce_coalesces_burst_and_commits_on_tick() {
    let unit = default_unit(10, 0);
    let policy = AuV2NotifyPolicy {
        debounce_window_ms: 30,
        max_latency_frames: 48_000,
        max_tail_frames: 480_000,
        max_pending_coalesced: 16,
        max_ack_timeout_ms: 200,
        auto_clamp_excess: true,
    };
    let mut coord = match AuV2NotifyCoordinator::new(policy) {
        Ok(c) => c,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert!(coord.register_instance(unit, 48_000).is_ok());

    let c1 = coord.dispatch_event(
        unit,
        AuV2PropertyEvent {
            property: AuV2NotifyProperty::Latency,
            seconds: 0.005,
            reason: AuV2ChangeReason::PluginPropertyCallback,
            timestamp_ms: 100,
            sequence: 1,
            from_rt_thread: true,
        },
    );
    assert!(c1.is_ok());
    if let Ok(cmds) = c1 {
        assert!(cmds.iter().any(|cmd| matches!(
            cmd,
            AuV2NotifyCommand::ScheduleDebounceTimer {
                deadline_ms: 130,
                ..
            }
        )));
    }

    let c2 = coord.dispatch_event(
        unit,
        AuV2PropertyEvent {
            property: AuV2NotifyProperty::Latency,
            seconds: 0.010,
            reason: AuV2ChangeReason::PluginPropertyCallback,
            timestamp_ms: 110,
            sequence: 2,
            from_rt_thread: false,
        },
    );
    assert!(c2.is_ok());

    let c3 = coord.dispatch_event(
        unit,
        AuV2PropertyEvent {
            property: AuV2NotifyProperty::TailTime,
            seconds: 0.5,
            reason: AuV2ChangeReason::PresetLoaded,
            timestamp_ms: 115,
            sequence: 3,
            from_rt_thread: false,
        },
    );
    assert!(c3.is_ok());

    let early_tick = coord.tick_all(140);
    assert!(early_tick.is_ok());
    if let Ok(cmds) = early_tick {
        assert!(cmds.is_empty());
    }

    let commit_tick = coord.tick_all(145);
    assert!(commit_tick.is_ok());
    if let Ok(cmds) = commit_tick {
        assert!(cmds.iter().any(|cmd| matches!(
            cmd,
            AuV2NotifyCommand::SubmitPdcRecompute {
                revision: 1,
                latency_frames: 480,
                ..
            }
        )));
        assert!(cmds.iter().any(|cmd| matches!(
            cmd,
            AuV2NotifyCommand::ExtendTailDrain {
                revision: 1,
                tail_frames: 24_000,
                ..
            }
        )));
    }

    let ack = coord.ack_instance(unit, 1, 160);
    assert!(ack.is_ok());

    let report: AuV2CoordinatorReport = coord.build_report();
    assert_eq!(report.dirty_count, 0);
    assert_eq!(report.chain_latency_frames, 480);
    assert_eq!(report.max_tail_frames, 24_000);
    assert_eq!(report.instances.len(), 1);
    assert_eq!(report.instances[0].phase, AuV2NotifyPhase::Idle);
    assert_eq!(report.instances[0].coalesced_count, 1);
    assert_eq!(report.instances[0].total_applied_count, 1);
}

#[test]
fn timeout_enters_faulted_and_reset_recovers() {
    let unit = default_unit(42, 1);
    let policy = AuV2NotifyPolicy {
        debounce_window_ms: 0,
        max_latency_frames: 48_000,
        max_tail_frames: 480_000,
        max_pending_coalesced: 4,
        max_ack_timeout_ms: 100,
        auto_clamp_excess: false,
    };
    let mut coord = match AuV2NotifyCoordinator::new(policy) {
        Ok(c) => c,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert!(coord.register_instance(unit, 48_000).is_ok());

    let res = coord.dispatch_event(
        unit,
        AuV2PropertyEvent {
            property: AuV2NotifyProperty::Latency,
            seconds: 0.002,
            reason: AuV2ChangeReason::PluginPropertyCallback,
            timestamp_ms: 50,
            sequence: 1,
            from_rt_thread: false,
        },
    );
    assert!(res.is_ok());

    let timeout_cmds = coord.tick_all(150);
    assert!(timeout_cmds.is_ok());
    if let Ok(cmds) = timeout_cmds {
        assert_eq!(cmds.len(), 1);
        assert!(matches!(cmds[0], AuV2NotifyCommand::RaiseDiagnostic { .. }));
    }

    let report_faulted = coord.build_report();
    assert_eq!(report_faulted.faulted_count, 1);
    assert_eq!(report_faulted.instances[0].phase, AuV2NotifyPhase::Faulted);
    assert_eq!(report_faulted.instances[0].total_timeouts, 1);

    let rejected = coord.dispatch_event(
        unit,
        AuV2PropertyEvent {
            property: AuV2NotifyProperty::TailTime,
            seconds: 0.1,
            reason: AuV2ChangeReason::ManualResync,
            timestamp_ms: 160,
            sequence: 2,
            from_rt_thread: false,
        },
    );
    assert!(matches!(
        rejected,
        Err(AuV2NotifyError::InvalidTransition {
            from: AuV2NotifyPhase::Faulted,
            ..
        })
    ));

    let reset_cmds = coord.reset_fault(unit, 170);
    assert!(reset_cmds.is_ok());
    if let Ok(cmds) = reset_cmds {
        assert_eq!(cmds.len(), 2);
        assert!(matches!(
            cmds[0],
            AuV2NotifyCommand::QueryPluginProperty {
                property: AuV2NotifyProperty::TailTime,
                ..
            }
        ));
        assert!(matches!(
            cmds[1],
            AuV2NotifyCommand::QueryPluginProperty {
                property: AuV2NotifyProperty::Latency,
                ..
            }
        ));
    }

    let report_ok = coord.build_report();
    assert_eq!(report_ok.faulted_count, 0);
    assert_eq!(report_ok.instances[0].phase, AuV2NotifyPhase::Idle);
}

#[test]
fn sample_rate_change_and_bypass_aggregate_correctly() {
    let unit_a = default_unit(1, 0);
    let unit_b = default_unit(2, 1);
    let policy = AuV2NotifyPolicy {
        debounce_window_ms: 0,
        max_latency_frames: 96_000,
        max_tail_frames: 960_000,
        max_pending_coalesced: 8,
        max_ack_timeout_ms: 200,
        auto_clamp_excess: true,
    };
    let mut coord = match AuV2NotifyCoordinator::new(policy) {
        Ok(c) => c,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert!(coord.register_instance(unit_a, 48_000).is_ok());
    assert!(coord.register_instance(unit_b, 48_000).is_ok());

    assert!(
        coord
            .dispatch_event(
                unit_a,
                AuV2PropertyEvent {
                    property: AuV2NotifyProperty::Latency,
                    seconds: 0.01,
                    reason: AuV2ChangeReason::PluginPropertyCallback,
                    timestamp_ms: 10,
                    sequence: 1,
                    from_rt_thread: false,
                },
            )
            .is_ok()
    );
    assert!(coord.ack_instance(unit_a, 1, 15).is_ok());

    assert!(
        coord
            .dispatch_event(
                unit_b,
                AuV2PropertyEvent {
                    property: AuV2NotifyProperty::TailTime,
                    seconds: 0.25,
                    reason: AuV2ChangeReason::PluginPropertyCallback,
                    timestamp_ms: 20,
                    sequence: 1,
                    from_rt_thread: false,
                },
            )
            .is_ok()
    );
    assert!(coord.ack_instance(unit_b, 1, 25).is_ok());

    assert_eq!(coord.aggregate_chain_latency_frames(), 480);
    assert_eq!(coord.aggregate_max_tail_frames(), 12_000);

    let sr_cmds = coord.set_sample_rate_all(96_000, 40);
    assert!(sr_cmds.is_ok());
    assert!(coord.ack_instance(unit_a, 2, 45).is_ok());
    assert!(coord.ack_instance(unit_b, 2, 45).is_ok());
    assert_eq!(coord.aggregate_chain_latency_frames(), 960);
    assert_eq!(coord.aggregate_max_tail_frames(), 24_000);

    assert!(coord.set_bypass(unit_a, true, 50).is_ok());
    assert_eq!(coord.aggregate_chain_latency_frames(), 0);
    assert!(coord.set_bypass(unit_a, false, 60).is_ok());
    assert_eq!(coord.aggregate_chain_latency_frames(), 960);
}

#[test]
fn sequence_and_timestamp_regression_are_rejected() {
    let unit = default_unit(99, 0);
    let mut coord = match AuV2NotifyCoordinator::new(AuV2NotifyPolicy::default()) {
        Ok(c) => c,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert!(coord.register_instance(unit, 48_000).is_ok());

    assert!(
        coord
            .dispatch_event(
                unit,
                AuV2PropertyEvent {
                    property: AuV2NotifyProperty::TailTime,
                    seconds: 0.1,
                    reason: AuV2ChangeReason::PluginPropertyCallback,
                    timestamp_ms: 100,
                    sequence: 5,
                    from_rt_thread: false,
                },
            )
            .is_ok()
    );

    let seq_err = coord.dispatch_event(
        unit,
        AuV2PropertyEvent {
            property: AuV2NotifyProperty::TailTime,
            seconds: 0.2,
            reason: AuV2ChangeReason::PluginPropertyCallback,
            timestamp_ms: 101,
            sequence: 5,
            from_rt_thread: false,
        },
    );
    assert_eq!(
        seq_err,
        Err(AuV2NotifyError::SequenceRegression {
            incoming: 5,
            last: 5,
        })
    );

    let ts_err = coord.dispatch_event(
        unit,
        AuV2PropertyEvent {
            property: AuV2NotifyProperty::TailTime,
            seconds: 0.2,
            reason: AuV2ChangeReason::PluginPropertyCallback,
            timestamp_ms: 99,
            sequence: 6,
            from_rt_thread: false,
        },
    );
    assert_eq!(
        ts_err,
        Err(AuV2NotifyError::TimestampRegression {
            incoming_ms: 99,
            last_ms: 100,
        })
    );

    let msg = format!("{seq_err:?}");
    assert!(msg.contains("SequenceRegression"));
    assert_eq!(
        format!(
            "{}",
            AuV2NotifyError::InvalidSampleRate { sample_rate_hz: 0 }
        ),
        "无效采样率：0 Hz"
    );
}
