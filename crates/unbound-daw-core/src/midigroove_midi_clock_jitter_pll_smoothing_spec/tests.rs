use super::{ClockMessageKind, MidiClockEvent, MidiClockPll, PllConfig, PllError, PllLockState};

fn pulse_period_ns(bpm: f64, ppqn: u32) -> f64 {
    60_000_000_000.0 / (bpm * f64::from(ppqn))
}

#[test]
fn config_validation_rejects_invalid_values_with_chinese_messages() {
    let mut cfg = PllConfig::default();
    cfg.ppqn = 0;
    let err = MidiClockPll::new(cfg).err();
    assert!(matches!(err, Some(PllError::InvalidPpqn(0))));
    let msg = err.map(|e| e.to_string()).unwrap_or_default();
    assert!(msg.contains("无效的每四分音符脉冲数"));

    let mut cfg_bpm = PllConfig::default();
    cfg_bpm.min_bpm = 200.0;
    cfg_bpm.max_bpm = 100.0;
    let err_bpm = MidiClockPll::new(cfg_bpm).err();
    assert!(matches!(err_bpm, Some(PllError::InvalidBpmRange { .. })));
    assert!(
        err_bpm
            .map(|e| e.to_string())
            .unwrap_or_default()
            .contains("无效的 BPM 范围")
    );

    let mut cfg_win = PllConfig::default();
    cfg_win.stats_window_size = 1;
    let err_win = MidiClockPll::new(cfg_win).err();
    assert!(matches!(err_win, Some(PllError::InvalidWindowSize(1))));
}

#[test]
fn steady_120_bpm_clock_achieves_locked_state() {
    let mut pll = MidiClockPll::with_default_config();
    let period = pulse_period_ns(120.0, 24);
    let mut snap = pll.snapshot();
    for i in 0..40u64 {
        let ts = (i as f64 * period).round() as u64;
        let res = pll.process_clock_pulse(ts);
        assert!(res.is_ok());
        if let Ok(s) = res {
            snap = s;
        }
    }
    assert_eq!(snap.state, PllLockState::Locked);
    assert!((snap.smoothed_bpm - 120.0).abs() < 0.05);
    assert!(snap.jitter.rms_jitter_ms < 0.05);
    assert_eq!(snap.rejected_outliers, 0);
}

#[test]
fn alternating_jitter_is_smoothed_and_stays_locked() {
    let cfg = PllConfig {
        lock_jitter_tolerance_ms: 2.5,
        lock_error_tolerance_bpm: 2.0,
        ..PllConfig::default()
    };
    let mut pll = match MidiClockPll::new(cfg) {
        Ok(p) => p,
        Err(_) => return,
    };
    let period = pulse_period_ns(128.0, 24);
    let mut snap = pll.snapshot();
    for i in 0..96u64 {
        let jitter_ns = if i % 2 == 0 { 450_000.0 } else { -450_000.0 };
        let base_ts = i as f64 * period;
        let ts = (base_ts + jitter_ns).max(0.0).round() as u64;
        let res = pll.process_clock_pulse(ts);
        assert!(res.is_ok());
        if let Ok(s) = res {
            snap = s;
        }
    }
    assert!((snap.smoothed_bpm - 128.0).abs() < 1.5);
    assert!(snap.jitter.rms_jitter_ms < 2.0);
    assert_eq!(snap.state, PllLockState::Locked);
}

#[test]
fn single_outlier_pulse_is_rejected_without_breaking_tempo() {
    let mut pll = MidiClockPll::with_default_config();
    let period = pulse_period_ns(120.0, 24);
    let mut ts: f64 = 0.0;
    for _ in 0..24 {
        let res = pll.process_clock_pulse(ts.round() as u64);
        assert!(res.is_ok());
        ts += period;
    }
    let spike_ts = (ts + period * 2.5).round() as u64;
    let spike_snap = pll.process_clock_pulse(spike_ts);
    assert!(spike_snap.is_ok());
    if let Ok(s) = spike_snap {
        assert_eq!(s.rejected_outliers, 1);
        assert!((s.smoothed_bpm - 120.0).abs() < 0.2);
    }
    assert!(pll.anomaly_tags().contains("clock_outlier"));
}

#[test]
fn abrupt_tempo_jump_triggers_resync_after_consecutive_outliers() {
    let cfg = PllConfig {
        consecutive_outlier_resync: 3,
        ..PllConfig::default()
    };
    let mut pll = match MidiClockPll::new(cfg) {
        Ok(p) => p,
        Err(_) => return,
    };
    let slow_period = pulse_period_ns(90.0, 24);
    let fast_period = pulse_period_ns(160.0, 24);
    let mut ts: f64 = 0.0;
    for _ in 0..20 {
        let res = pll.process_clock_pulse(ts.round() as u64);
        assert!(res.is_ok());
        ts += slow_period;
    }
    let mut snap = pll.snapshot();
    for _ in 0..30 {
        let res = pll.process_clock_pulse(ts.round() as u64);
        assert!(res.is_ok());
        if let Ok(s) = res {
            snap = s;
        }
        ts += fast_period;
    }
    assert!(snap.resync_count >= 1);
    assert!((snap.smoothed_bpm - 160.0).abs() < 1.0);
    assert!(pll.anomaly_tags().contains("pll_resync"));
}

#[test]
fn transport_bytes_and_batch_audit_report_are_accurate() {
    assert_eq!(ClockMessageKind::from_byte(0xF8), ClockMessageKind::ClockF8);
    assert_eq!(ClockMessageKind::from_byte(0xFA), ClockMessageKind::StartFa);
    assert_eq!(
        ClockMessageKind::from_byte(0xFB),
        ClockMessageKind::ContinueFb
    );
    assert_eq!(ClockMessageKind::from_byte(0xFC), ClockMessageKind::StopFc);
    assert_eq!(ClockMessageKind::from_byte(0xFE), ClockMessageKind::Ignore);

    let mut events = Vec::new();
    events.push(MidiClockEvent {
        timestamp_ns: 0,
        byte: 0xFA,
    });
    let period = pulse_period_ns(120.0, 24);
    for i in 0..32u64 {
        let ts = (i as f64 * period).round() as u64;
        events.push(MidiClockEvent {
            timestamp_ns: ts,
            byte: 0xF8,
        });
        if i == 10 {
            events.push(MidiClockEvent {
                timestamp_ns: ts + 1000,
                byte: 0xFE,
            });
        }
    }
    events.push(MidiClockEvent {
        timestamp_ns: (32.0 * period).round() as u64,
        byte: 0xFC,
    });

    let mut pll = MidiClockPll::with_default_config();
    let report = pll.process_batch(&events);
    assert!(report.is_ok());
    if let Ok(r) = report {
        assert_eq!(r.clock_pulses, 32);
        assert_eq!(r.start_events, 1);
        assert_eq!(r.stop_events, 1);
        assert_eq!(r.ignored_events, 1);
        assert_eq!(r.final_state, PllLockState::Holdover);
        assert!(r.locked_ratio > 0.3);
        assert!(r.state_transitions.contains_key("locked"));
    }
}

#[test]
fn non_monotonic_and_zero_intervals_return_errors() {
    let mut pll = MidiClockPll::with_default_config();
    assert!(pll.process_clock_pulse(10_000_000).is_ok());
    let zero_err = pll.process_clock_pulse(10_000_000).err();
    assert!(matches!(zero_err, Some(PllError::ZeroInterval)));
    let back_err = pll.process_clock_pulse(9_000_000).err();
    assert!(matches!(
        back_err,
        Some(PllError::NonMonotonicTimestamp { .. })
    ));
    assert!(pll.anomaly_tags().contains("zero_interval"));
    assert!(pll.anomaly_tags().contains("non_monotonic_timestamp"));
}
