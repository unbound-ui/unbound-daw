use super::*;

fn ok_or_fail<T, E: fmt::Debug>(res: Result<T, E>) -> T {
    match res {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "意外错误: {:?}", err);
            loop {}
        }
    }
}

fn pulse_period_us(bpm: f64, ppqn: u16) -> f64 {
    60_000_000.0 / (bpm * f64::from(ppqn))
}

#[test]
fn config_validation_rejects_invalid_values() {
    let mut cfg = PllConfig::default();
    assert!(cfg.validate().is_ok());

    cfg.ppqn = 0;
    assert!(matches!(cfg.validate(), Err(PllError::InvalidConfig(_))));

    cfg = PllConfig::default();
    cfg.min_bpm = 200.0;
    cfg.max_bpm = 100.0;
    assert!(matches!(cfg.validate(), Err(PllError::InvalidConfig(_))));

    cfg = PllConfig::default();
    cfg.nominal_bpm = 400.0;
    assert!(matches!(cfg.validate(), Err(PllError::InvalidBpm(_))));

    cfg = PllConfig::default();
    cfg.damping_ratio = 0.1;
    assert!(matches!(cfg.validate(), Err(PllError::InvalidConfig(_))));

    cfg = PllConfig::default();
    cfg.unlock_phase_error_us = cfg.lock_phase_error_us - 10.0;
    assert!(matches!(cfg.validate(), Err(PllError::InvalidConfig(_))));
}

#[test]
fn error_messages_are_chinese_and_non_empty() {
    let err = PllError::UnknownSource(7);
    assert_eq!(err.code(), "ERR_PLL_UNKNOWN_SOURCE");
    assert!(err.message_zh().contains("未注册的时钟源"));
    assert!(format!("{}", err).contains("ERR_PLL_UNKNOWN_SOURCE"));
    assert_eq!(PllLockState::Locked.label_zh(), "已锁定");
    assert_eq!(PllLockState::Holdover.label_zh(), "失锁保持");
    assert_eq!(
        PulseRejectReason::JitterOutlier.label_zh(),
        "异常抖动离群脉冲"
    );
}

#[test]
fn steady_120_bpm_locks_cleanly() {
    let cfg = PllConfig::default();
    let mut tracker = ok_or_fail(MidiClockPllTracker::new(cfg.clone()));
    let period = pulse_period_us(120.0, cfg.ppqn);

    let mut ts: f64 = 1_000_000.0;
    for i in 0..24 {
        let out = ok_or_fail(tracker.on_timing_clock(ts.round() as u64));
        if i == 0 {
            assert!(matches!(out, PulseOutcome::Initialized { .. }));
        } else {
            assert!(matches!(out, PulseOutcome::Accepted { .. }));
        }
        ts += period;
    }

    let snap = tracker.snapshot();
    assert_eq!(snap.state, PllLockState::Locked);
    assert!((snap.estimated_bpm - 120.0).abs() < 0.05);
    assert!(snap.rms_jitter_us < 10.0);
    assert_eq!(snap.accepted_pulses, 24);
    assert_eq!(snap.rejected_pulses, 0);
    assert_eq!(tracker.song_position_ppqn(), 24);
}

#[test]
fn second_order_pll_tracks_drift_and_filters_jitter() {
    let mut cfg = PllConfig::default();
    cfg.nominal_bpm = 120.0;
    cfg.lock_freq_drift_ppm = 10_000.0;
    let mut tracker = ok_or_fail(MidiClockPllTracker::new(cfg.clone()));

    let target_bpm = 120.6;
    let base_period = pulse_period_us(target_bpm, cfg.ppqn);
    let jitter_pattern: [f64; 8] = [0.0, 220.0, -180.0, 140.0, -240.0, 190.0, -120.0, 80.0];

    let mut ts_ideal: f64 = 500_000.0;
    for i in 0..240 {
        let jitter = jitter_pattern[i % jitter_pattern.len()];
        let ts = (ts_ideal + jitter).round() as u64;
        let out = ok_or_fail(tracker.on_timing_clock(ts));
        assert!(matches!(
            out,
            PulseOutcome::Initialized { .. } | PulseOutcome::Accepted { .. }
        ));
        ts_ideal += base_period;
    }

    let snap = tracker.snapshot();
    assert!((snap.estimated_bpm - target_bpm).abs() < 0.25);
    assert!(snap.drift_ppm.abs() > 1000.0);
    assert_eq!(snap.state, PllLockState::Locked);
    assert!(tracker.median_abs_deviation_us() >= 0.0);
}

#[test]
fn rejects_outlier_spike_without_corrupting_estimate() {
    let cfg = PllConfig::default();
    let mut tracker = ok_or_fail(MidiClockPllTracker::new(cfg.clone()));
    let period = pulse_period_us(120.0, cfg.ppqn);

    let mut ts: f64 = 100_000.0;
    for _ in 0..24 {
        let _ = ok_or_fail(tracker.on_timing_clock(ts.round() as u64));
        ts += period;
    }
    assert_eq!(tracker.state(), PllLockState::Locked);

    let spike_ts = (ts + 12_000.0).round() as u64;
    let out = ok_or_fail(tracker.on_timing_clock(spike_ts));
    match out {
        PulseOutcome::Rejected {
            reason,
            consecutive_outliers,
            state,
            ..
        } => {
            assert_eq!(reason, PulseRejectReason::JitterOutlier);
            assert_eq!(consecutive_outliers, 1);
            assert_eq!(state, PllLockState::Locked);
        }
        other => assert!(false, "预期拒绝离群脉冲，实际: {:?}", other),
    }

    assert_eq!(
        tracker
            .reject_counts()
            .get(&PulseRejectReason::JitterOutlier)
            .copied(),
        Some(1)
    );
    assert!((tracker.snapshot().estimated_bpm - 120.0).abs() < 0.1);
}

#[test]
fn rejects_non_monotonic_and_out_of_range_periods() {
    let cfg = PllConfig::default();
    let mut tracker = ok_or_fail(MidiClockPllTracker::new(cfg));

    let _ = ok_or_fail(tracker.on_timing_clock(100_000));
    let out_back = ok_or_fail(tracker.on_timing_clock(99_500));
    assert!(matches!(
        out_back,
        PulseOutcome::Rejected {
            reason: PulseRejectReason::NonMonotonicTimestamp,
            ..
        }
    ));

    let out_fast = ok_or_fail(tracker.on_timing_clock(100_500));
    assert!(matches!(
        out_fast,
        PulseOutcome::Rejected {
            reason: PulseRejectReason::BelowMinPeriod,
            ..
        }
    ));

    let out_slow = ok_or_fail(tracker.on_timing_clock(500_000));
    assert!(matches!(
        out_slow,
        PulseOutcome::Rejected {
            reason: PulseRejectReason::AboveMaxPeriod,
            ..
        }
    ));
}

#[test]
fn consecutive_outliers_trigger_reacquisition_for_tempo_jump() {
    let mut cfg = PllConfig::default();
    cfg.max_consecutive_outliers = 4;
    let mut tracker = ok_or_fail(MidiClockPllTracker::new(cfg.clone()));

    let p120 = pulse_period_us(120.0, cfg.ppqn);
    let mut ts: f64 = 10_000.0;
    for _ in 0..20 {
        let _ = ok_or_fail(tracker.on_timing_clock(ts.round() as u64));
        ts += p120;
    }

    let p160 = pulse_period_us(160.0, cfg.ppqn);
    let mut reacquired = false;
    for _ in 0..8 {
        ts += p160;
        let out = ok_or_fail(tracker.on_timing_clock(ts.round() as u64));
        if matches!(out, PulseOutcome::Reacquired { .. }) {
            reacquired = true;
            break;
        }
    }
    assert!(reacquired);
    assert_eq!(tracker.state(), PllLockState::Acquiring);
    assert!((tracker.snapshot().estimated_bpm - 160.0).abs() < 2.0);
}

#[test]
fn holdover_and_transport_messages_manage_state_machine() {
    let mut cfg = PllConfig::default();
    cfg.holdover_timeout_us = 100_000;
    let mut tracker = ok_or_fail(MidiClockPllTracker::new(cfg.clone()));
    let period = pulse_period_us(120.0, cfg.ppqn);

    let start = ok_or_fail(tracker.on_message(MidiClockMsg::Start, 1_000));
    assert!(matches!(
        start,
        PulseOutcome::TransportChanged { running: true, .. }
    ));

    let mut ts: f64 = 2_000.0;
    for _ in 0..22 {
        let _ = ok_or_fail(tracker.on_message(MidiClockMsg::TimingClock, ts.round() as u64));
        ts += period;
    }
    assert_eq!(tracker.state(), PllLockState::Locked);

    let early_poll = ok_or_fail(tracker.poll_holdover((ts + 10_000.0).round() as u64));
    assert_eq!(early_poll, PllLockState::Locked);

    let hold_poll = ok_or_fail(tracker.poll_holdover((ts + 150_000.0).round() as u64));
    assert_eq!(hold_poll, PllLockState::Holdover);
    assert!(tracker.snapshot().holdover_ticks >= 1);

    let back_err = tracker.poll_holdover(1_000);
    assert!(matches!(back_err, Err(PllError::InvalidTimestamp(_))));

    let re = ok_or_fail(tracker.on_timing_clock((ts + 170_000.0).round() as u64));
    assert!(matches!(re, PulseOutcome::Reacquired { .. }));

    let stop = ok_or_fail(tracker.on_message(MidiClockMsg::Stop, (ts + 180_000.0).round() as u64));
    assert!(matches!(
        stop,
        PulseOutcome::TransportChanged {
            running: false,
            state: PllLockState::Holdover,
            ..
        }
    ));

    let cont =
        ok_or_fail(tracker.on_message(MidiClockMsg::Continue, (ts + 190_000.0).round() as u64));
    assert!(matches!(
        cont,
        PulseOutcome::TransportChanged {
            running: true,
            state: PllLockState::Acquiring,
            ..
        }
    ));
}

#[test]
fn prediction_and_reset_work_correctly() {
    let cfg = PllConfig::default();
    let mut tracker = ok_or_fail(MidiClockPllTracker::new(cfg.clone()));
    assert!(tracker.predict_pulse_time_us(1).is_none());

    let period = pulse_period_us(120.0, cfg.ppqn);
    let _ = ok_or_fail(tracker.on_timing_clock(100_000));
    let _ = ok_or_fail(tracker.on_timing_clock((100_000.0 + period).round() as u64));

    let p0 = tracker.predict_pulse_time_us(0);
    let p1 = tracker.predict_pulse_time_us(1);
    let p4 = tracker.predict_pulse_time_us(4);
    assert!(p0.is_some());
    assert!(p1.is_some());
    assert!(p4.is_some());
    if let (Some(t1), Some(t4)) = (p1, p4) {
        assert!(((t4 - t1) - 3.0 * period).abs() < 2.0);
    }

    ok_or_fail(tracker.set_nominal_bpm(130.0));
    tracker.reset();
    assert_eq!(tracker.state(), PllLockState::Unlocked);
    assert_eq!(tracker.song_position_ppqn(), 0);
    assert!((tracker.snapshot().estimated_bpm - 130.0).abs() < 0.01);
}

#[test]
fn registry_tracks_multiple_sources_and_selects_lowest_jitter_primary() {
    let mut reg = ok_or_fail(ClockTrackerRegistry::new(4));
    assert!(reg.is_empty());

    let s1 = ClockSourceId::new(1);
    let s2 = ClockSourceId::new(2);
    ok_or_fail(reg.register(s1, PllConfig::default()));
    ok_or_fail(reg.register(s2, PllConfig::default()));
    assert_eq!(reg.len(), 2);
    assert!(matches!(
        reg.register(s1, PllConfig::default()),
        Err(PllError::DuplicateSource(1))
    ));

    let period = pulse_period_us(120.0, 24);
    let mut ts: f64 = 10_000.0;
    for i in 0..40 {
        let jitter_s1: f64 = if i < 2 {
            0.0
        } else if i % 2 == 0 {
            80.0
        } else {
            -80.0
        };
        let _ = ok_or_fail(reg.process(
            s1,
            MidiClockMsg::TimingClock,
            (ts + jitter_s1).round() as u64,
        ));
        let _ = ok_or_fail(reg.process(s2, MidiClockMsg::TimingClock, ts.round() as u64));
        ts += period;
    }

    let locked = reg.locked_sources();
    assert!(locked.contains(&s1));
    assert!(locked.contains(&s2));
    assert_eq!(reg.select_primary_source(), Some(s2));

    let snap2 = ok_or_fail(reg.snapshot(s2));
    assert_eq!(snap2.state, PllLockState::Locked);

    let states = ok_or_fail(reg.poll_all_holdover((ts + 1_000_000.0).round() as u64));
    assert_eq!(states.get(&s1).copied(), Some(PllLockState::Holdover));
    assert_eq!(states.get(&s2).copied(), Some(PllLockState::Holdover));

    ok_or_fail(reg.unregister(s1));
    assert!(matches!(reg.snapshot(s1), Err(PllError::UnknownSource(1))));
}
