use super::*;

#[test]
fn freewheel_state_machine_roundtrip_and_invalid_transition() {
    let mut sm = FreewheelStateMachine::new(8);
    assert_eq!(sm.state(), FreewheelState::Realtime);
    assert!(sm.is_realtime());

    let s1 = sm.apply(FreewheelEvent::RequestEnter, 10);
    assert_eq!(s1, Ok(FreewheelState::EnteringFreewheel));

    let s2 = sm.apply(FreewheelEvent::ConfirmEntered, 12);
    assert_eq!(s2, Ok(FreewheelState::Freewheel));
    assert!(sm.is_freewheel());

    let invalid = sm.apply(FreewheelEvent::RequestEnter, 13);
    assert!(matches!(
        invalid,
        Err(FreewheelError::InvalidTransition { .. })
    ));
    if let Err(err) = invalid {
        let msg = err.to_string();
        assert!(msg.contains("非法的状态切换"));
    }

    assert_eq!(
        sm.apply(FreewheelEvent::RequestExit, 20),
        Ok(FreewheelState::ExitingFreewheel)
    );
    assert_eq!(
        sm.apply(FreewheelEvent::ConfirmExited, 22),
        Ok(FreewheelState::Realtime)
    );
    assert_eq!(sm.transition_count(), 4);
    assert_eq!(sm.fault_count(), 0);
}

#[test]
fn freewheel_transition_timeout_and_fault_reset() {
    let mut sm = FreewheelStateMachine::new(4);
    assert_eq!(
        sm.apply(FreewheelEvent::RequestEnter, 100),
        Ok(FreewheelState::EnteringFreewheel)
    );
    assert_eq!(sm.check_transition_timeout(104), Ok(false));
    assert_eq!(sm.state(), FreewheelState::EnteringFreewheel);

    assert_eq!(sm.check_transition_timeout(105), Ok(true));
    assert_eq!(sm.state(), FreewheelState::Faulted);
    assert_eq!(sm.fault_count(), 1);

    assert_eq!(
        sm.apply(FreewheelEvent::ResetFromFault, 106),
        Ok(FreewheelState::Realtime)
    );
    assert_eq!(sm.state(), FreewheelState::Realtime);
}

#[test]
fn jack_period_budget_validation_and_verdicts() {
    let bad_sr = JackPeriodBudget::from_stream(4_000, 128);
    assert!(matches!(
        bad_sr,
        Err(FreewheelError::InvalidSampleRate { .. })
    ));

    let bad_buf = JackPeriodBudget::from_stream(48_000, 192);
    assert!(matches!(
        bad_buf,
        Err(FreewheelError::InvalidBufferFrames { .. })
    ));

    let bad_order = JackPeriodBudget::new(48_000, 128, 9_000, 7_000);
    assert_eq!(bad_order, Err(FreewheelError::InvalidThresholdOrder));

    let budget = JackPeriodBudget::from_stream(48_000, 128);
    assert!(budget.is_ok());
    if let Ok(b) = budget {
        assert_eq!(b.nominal_period_us(), 2_666);
        assert_eq!(b.evaluate_cycle(1_000), CycleVerdict::WithinBudget);
        assert_eq!(
            b.evaluate_cycle(b.warn_threshold_us()),
            CycleVerdict::Warning
        );
        assert_eq!(
            b.evaluate_cycle(b.critical_threshold_us()),
            CycleVerdict::Critical
        );
        assert_eq!(
            b.evaluate_cycle(b.hard_deadline_us() + 1),
            CycleVerdict::TimedOut
        );
        assert_eq!(b.load_bps(1_333), 5_000);
    }
}

#[test]
fn dsp_load_window_eviction_and_percentiles() {
    let bad = DspLoadWindow::new(0, 9_000);
    assert!(matches!(
        bad,
        Err(FreewheelError::InvalidWindowCapacity { .. })
    ));

    let win_res = DspLoadWindow::new(4, 8_000);
    assert!(win_res.is_ok());
    if let Ok(mut win) = win_res {
        assert!(win.is_empty());
        assert!(!win.record_load_bps(2_000));
        assert!(!win.record_load_bps(4_000));
        assert!(!win.record_load_bps(6_000));
        assert!(win.record_load_bps(8_500));
        assert_eq!(win.len(), 4);
        assert_eq!(win.spike_count(), 1);

        assert!(!win.record_load_bps(5_000));
        assert_eq!(win.len(), 4);
        assert_eq!(win.total_samples(), 5);
        assert_eq!(win.min_bps(), Some(4_000));
        assert_eq!(win.max_bps(), Some(8_500));
        assert_eq!(win.avg_bps(), Some(5_875));
        assert_eq!(win.percentile_bps(50), Some(5_000));
        assert_eq!(win.percentile_bps(95), Some(6_000));

        win.reset();
        assert!(win.is_empty());
        assert_eq!(win.spike_count(), 0);
        assert_eq!(win.total_samples(), 0);
    }
}

#[test]
fn xrun_statistics_freewheel_suppression_and_delay_totals() {
    let stats_res = XRunStatistics::new(3);
    assert!(stats_res.is_ok());
    if let Ok(mut stats) = stats_res {
        let suppressed = stats.record(
            FreewheelState::Freewheel,
            1,
            5_000,
            XRunKind::Underrun,
            2_000,
        );
        assert_eq!(suppressed, Ok(None));
        assert_eq!(stats.suppressed_in_freewheel(), 1);
        assert_eq!(stats.total_events(), 0);

        let r1 = stats.record(FreewheelState::Realtime, 2, 800, XRunKind::Underrun, 2_000);
        let r2 = stats.record(FreewheelState::Realtime, 3, 2_200, XRunKind::Overrun, 2_000);
        let r3 = stats.record(
            FreewheelState::Realtime,
            4,
            4_500,
            XRunKind::DriverDelay,
            2_000,
        );
        assert!(matches!(r1, Ok(Some(s)) if s.severity == XRunSeverity::Minor));
        assert!(matches!(r2, Ok(Some(s)) if s.severity == XRunSeverity::Moderate));
        assert!(matches!(r3, Ok(Some(s)) if s.severity == XRunSeverity::Severe));

        assert_eq!(stats.total_events(), 3);
        assert_eq!(stats.cumulative_delay_us(), 7_500);
        assert_eq!(stats.peak_delay_us(), 4_500);
        assert_eq!(stats.avg_delay_us(), Some(2_500));
        assert_eq!(stats.count_by_kind(XRunKind::Underrun), 1);
        assert_eq!(stats.count_by_kind(XRunKind::Overrun), 1);
        assert_eq!(stats.count_by_kind(XRunKind::DriverDelay), 1);
        assert_eq!(stats.recent_samples().len(), 3);
    }
}

#[test]
fn runtime_monitor_tracks_consecutive_timeouts_and_fault_escalation() {
    let budget = JackPeriodBudget::from_stream(48_000, 128);
    assert!(budget.is_ok());
    if let Ok(b) = budget {
        let mon_res = JackRuntimeMonitor::new(b, 8, 5, 2);
        assert!(mon_res.is_ok());
        if let Ok(mut mon) = mon_res {
            assert_eq!(mon.health_status(), JackHealthStatus::Healthy);
            assert_eq!(mon.record_cycle(1, 1_000), Ok(CycleVerdict::WithinBudget));
            assert_eq!(mon.health_status(), JackHealthStatus::Healthy);

            assert_eq!(mon.record_cycle(2, 3_000), Ok(CycleVerdict::TimedOut));
            assert_eq!(mon.consecutive_timeouts(), 1);
            assert_eq!(mon.health_status(), JackHealthStatus::Degraded);

            assert_eq!(mon.record_cycle(3, 3_200), Ok(CycleVerdict::TimedOut));
            assert_eq!(mon.consecutive_timeouts(), 2);
            assert_eq!(mon.state_machine().state(), FreewheelState::Faulted);
            assert_eq!(mon.health_status(), JackHealthStatus::Faulted);

            let summary = mon.summary();
            assert_eq!(summary.total_xruns, 2);
            assert_eq!(summary.cumulative_xrun_delay_us, 868);
            assert_eq!(summary.peak_xrun_delay_us, 534);
        }
    }
}

#[test]
fn port_registration_and_cycle_regression_errors_in_chinese() {
    let mut sm = FreewheelStateMachine::new(4);
    assert_eq!(sm.register_port("system:capture_1"), Ok(true));
    assert_eq!(sm.register_port("system:capture_1"), Ok(false));
    assert_eq!(sm.active_port_count(), 1);

    let empty = sm.register_port("");
    assert_eq!(empty, Err(FreewheelError::EmptyPortName));
    if let Err(err) = empty {
        assert!(err.to_string().contains("不能为空"));
    }

    let bad = sm.register_port("bad port");
    assert!(matches!(bad, Err(FreewheelError::InvalidPortTag { .. })));

    let budget = JackPeriodBudget::from_stream(44_100, 256);
    assert!(budget.is_ok());
    if let Ok(b) = budget {
        let mon_res = JackRuntimeMonitor::new(b, 4, 4, 3);
        assert!(mon_res.is_ok());
        if let Ok(mut mon) = mon_res {
            assert_eq!(mon.record_cycle(10, 500), Ok(CycleVerdict::WithinBudget));
            let reg = mon.record_cycle(9, 500);
            assert!(matches!(
                reg,
                Err(FreewheelError::InvalidCycleRegression {
                    last: 10,
                    current: 9
                })
            ));
            if let Err(err) = reg {
                assert!(err.to_string().contains("回退"));
            }
        }
    }
}
