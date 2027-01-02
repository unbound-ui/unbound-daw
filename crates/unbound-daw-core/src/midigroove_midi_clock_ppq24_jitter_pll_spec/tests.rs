use super::{
    ClockPllError, DriftAlarmKind, DriftAlarmSeverity, MidiClockEvent, MidiClockPll, PllConfig,
    PllLockState, TransportState, bpm_to_period_us, decode_realtime_message, period_us_to_bpm,
    samples_to_us, ticks_to_musical_position,
};

#[test]
fn converts_bpm_and_period_accurately() {
    let period = bpm_to_period_us(120.0);
    assert!(period.is_ok());
    let period_us = match period {
        Ok(v) => v,
        Err(_) => return,
    };
    assert!((period_us - 20_833.333_333_333_332).abs() < 1e-6);

    let bpm = period_us_to_bpm(period_us);
    assert!(bpm.is_ok());
    let bpm_val = match bpm {
        Ok(v) => v,
        Err(_) => return,
    };
    assert!((bpm_val - 120.0).abs() < 1e-6);
}

#[test]
fn converts_samples_to_microseconds() {
    let us = samples_to_us(48_000, 48_000.0);
    assert_eq!(us, Ok(1_000_000));
    assert_eq!(
        samples_to_us(100, 0.0),
        Err(ClockPllError::InvalidSampleRate)
    );
    assert_eq!(
        samples_to_us(100, f64::NAN),
        Err(ClockPllError::InvalidSampleRate)
    );
}

#[test]
fn rejects_invalid_config() {
    let mut cfg = PllConfig::default();
    cfg.min_bpm = 150.0;
    cfg.max_bpm = 100.0;
    assert_eq!(cfg.validate(), Err(ClockPllError::InvalidBpmRange));

    let mut cfg2 = PllConfig::default();
    cfg2.proportional_gain = 0.0;
    assert_eq!(cfg2.validate(), Err(ClockPllError::InvalidGain));

    let mut cfg3 = PllConfig::default();
    cfg3.jitter_window = 0;
    assert_eq!(cfg3.validate(), Err(ClockPllError::InvalidWindowSize));

    let mut cfg4 = PllConfig::default();
    cfg4.drift_warn_bpm = 3.0;
    cfg4.drift_crit_bpm = 2.0;
    assert_eq!(cfg4.validate(), Err(ClockPllError::InvalidThreshold));

    let mut cfg5 = PllConfig::default();
    cfg5.beats_per_bar = 0;
    assert_eq!(cfg5.validate(), Err(ClockPllError::InvalidBeatsPerBar));
}

#[test]
fn decodes_realtime_and_spp_bytes() {
    assert_eq!(
        decode_realtime_message(&[0xF8]),
        Ok(MidiClockEvent::TimingClock)
    );
    assert_eq!(decode_realtime_message(&[0xFA]), Ok(MidiClockEvent::Start));
    assert_eq!(
        decode_realtime_message(&[0xFB]),
        Ok(MidiClockEvent::Continue)
    );
    assert_eq!(decode_realtime_message(&[0xFC]), Ok(MidiClockEvent::Stop));
    assert_eq!(
        decode_realtime_message(&[0xFE]),
        Ok(MidiClockEvent::ActiveSensing)
    );
    assert_eq!(
        decode_realtime_message(&[0xFF]),
        Ok(MidiClockEvent::SystemReset)
    );
    assert_eq!(
        decode_realtime_message(&[0xF2, 0x05, 0x01]),
        Ok(MidiClockEvent::SongPositionPointer(133))
    );
    assert_eq!(
        decode_realtime_message(&[0xF2, 0x01]),
        Err(ClockPllError::TruncatedMessage {
            expected: 3,
            actual: 2
        })
    );
    assert_eq!(
        decode_realtime_message(&[0xF2, 0x80, 0x00]),
        Err(ClockPllError::InvalidDataByte { byte: 0x80 })
    );
    assert_eq!(
        decode_realtime_message(&[0x90]),
        Err(ClockPllError::InvalidStatusByte { byte: 0x90 })
    );
}

#[test]
fn tracks_transport_start_stop_continue_and_spp() {
    let mut pll = match MidiClockPll::new(PllConfig::default()) {
        Ok(v) => v,
        Err(_) => return,
    };

    assert_eq!(
        pll.process_event(MidiClockEvent::Continue, 0),
        Err(ClockPllError::UnexpectedContinueWithoutStop {
            state: TransportState::Idle
        })
    );

    assert!(pll.process_bytes(&[0xFA], 0).is_ok());
    assert_eq!(pll.transport_state(), TransportState::Playing);

    for i in 0..24_u64 {
        let ts = i * 20_833;
        assert!(pll.process_bytes(&[0xF8], ts).is_ok());
    }
    let snap = match pll.snapshot() {
        Ok(v) => v,
        Err(_) => return,
    };
    assert_eq!(snap.position.total_ticks, 24);
    assert_eq!(snap.position.bar, 0);
    assert_eq!(snap.position.beat, 1);
    assert_eq!(snap.position.tick_in_beat, 0);
    assert_eq!(snap.position.sixteenth, 4);

    assert!(pll.process_bytes(&[0xFC], 500_000).is_ok());
    assert_eq!(pll.transport_state(), TransportState::Stopped);

    assert!(pll.process_bytes(&[0xF8], 520_833).is_ok());
    let snap_stopped = match pll.snapshot() {
        Ok(v) => v,
        Err(_) => return,
    };
    assert_eq!(snap_stopped.position.total_ticks, 24);

    assert!(pll.process_bytes(&[0xFB], 530_000).is_ok());
    assert_eq!(pll.transport_state(), TransportState::Playing);
    assert!(pll.process_bytes(&[0xF8], 541_666).is_ok());
    let snap_resumed = match pll.snapshot() {
        Ok(v) => v,
        Err(_) => return,
    };
    assert_eq!(snap_resumed.position.total_ticks, 25);

    assert!(pll.process_bytes(&[0xFC], 560_000).is_ok());
    assert!(
        pll.process_event(MidiClockEvent::SongPositionPointer(16), 570_000)
            .is_ok()
    );
    let snap_spp = match pll.snapshot() {
        Ok(v) => v,
        Err(_) => return,
    };
    assert_eq!(snap_spp.transport_state, TransportState::Paused);
    assert_eq!(snap_spp.position.total_ticks, 96);
    assert_eq!(snap_spp.position.bar, 1);
    assert_eq!(snap_spp.position.beat, 0);
}

#[test]
fn locks_on_steady_clock_and_filters_jitter() {
    let mut cfg = PllConfig::default();
    cfg.initial_bpm = 120.0;
    cfg.reference_bpm = 120.0;
    cfg.lock_confirm_pulses = 4;
    let mut pll = match MidiClockPll::new(cfg) {
        Ok(v) => v,
        Err(_) => return,
    };

    assert_eq!(pll.require_locked(), Err(ClockPllError::ClockNotLocked));
    assert!(pll.process_event(MidiClockEvent::Start, 0).is_ok());

    let mut ts = 0_u64;
    for i in 0..16_u64 {
        let jitter = if i % 2 == 0 { 300_i64 } else { -300_i64 };
        let dt = (20_833_i64 + jitter) as u64;
        if i > 0 {
            ts += dt;
        }
        let report = match pll.process_event(MidiClockEvent::TimingClock, ts) {
            Ok(v) => v,
            Err(_) => return,
        };
        if i >= 6 {
            assert_eq!(report.lock_state, PllLockState::Locked);
        }
    }

    let locked_bpm = match pll.require_locked() {
        Ok(v) => v,
        Err(_) => return,
    };
    assert!((locked_bpm - 120.0).abs() < 0.8);
}

#[test]
fn rejects_non_monotonic_timestamp() {
    let mut pll = match MidiClockPll::new(PllConfig::default()) {
        Ok(v) => v,
        Err(_) => return,
    };
    assert!(
        pll.process_event(MidiClockEvent::TimingClock, 10_000)
            .is_ok()
    );
    assert_eq!(
        pll.process_event(MidiClockEvent::TimingClock, 10_000),
        Err(ClockPllError::NonMonotonicTimestamp {
            previous_us: 10_000,
            current_us: 10_000
        })
    );
    assert_eq!(
        pll.process_event(MidiClockEvent::TimingClock, 9_500),
        Err(ClockPllError::NonMonotonicTimestamp {
            previous_us: 10_000,
            current_us: 9_500
        })
    );
}

#[test]
fn detects_outlier_drift_and_timeout_alarms() {
    let mut cfg = PllConfig::default();
    cfg.initial_bpm = 120.0;
    cfg.reference_bpm = 120.0;
    cfg.drift_warn_bpm = 0.5;
    cfg.drift_crit_bpm = 2.0;
    cfg.stale_timeout_us = 100_000;
    cfg.outlier_reject_factor = 2.0;
    let mut pll = match MidiClockPll::new(cfg) {
        Ok(v) => v,
        Err(_) => return,
    };

    assert!(pll.process_event(MidiClockEvent::TimingClock, 0).is_ok());
    let outlier_report = match pll.process_event(MidiClockEvent::TimingClock, 90_000) {
        Ok(v) => v,
        Err(_) => return,
    };
    assert!(
        outlier_report
            .alarms
            .iter()
            .any(|a| a.kind == DriftAlarmKind::OutlierSpike)
    );
    assert!(outlier_report.alarms.iter().any(
        |a| a.kind == DriftAlarmKind::TempoDrift && a.severity == DriftAlarmSeverity::Critical
    ));

    let timeout_alarms = pll.check_timeout(250_000);
    assert_eq!(pll.lock_state(), PllLockState::Holdover);
    assert!(
        timeout_alarms
            .iter()
            .any(|a| a.kind == DriftAlarmKind::ClockTimeout
                && a.severity == DriftAlarmSeverity::Critical)
    );
    assert!(pll.active_alarms().contains(&DriftAlarmKind::ClockTimeout));
    assert_eq!(
        pll.alarm_counts()
            .get(&DriftAlarmKind::ClockTimeout)
            .copied(),
        Some(1)
    );
}

#[test]
fn resets_state_on_system_reset() {
    let mut pll = match MidiClockPll::new(PllConfig::default()) {
        Ok(v) => v,
        Err(_) => return,
    };
    assert!(pll.process_event(MidiClockEvent::Start, 0).is_ok());
    assert!(pll.process_event(MidiClockEvent::TimingClock, 0).is_ok());
    assert!(
        pll.process_event(MidiClockEvent::TimingClock, 20_833)
            .is_ok()
    );
    assert!(
        pll.process_event(MidiClockEvent::SystemReset, 25_000)
            .is_ok()
    );
    let snap = match pll.snapshot() {
        Ok(v) => v,
        Err(_) => return,
    };
    assert_eq!(snap.transport_state, TransportState::Idle);
    assert_eq!(snap.lock_state, PllLockState::Unlocked);
    assert_eq!(snap.total_pulses, 0);
    assert_eq!(snap.position.total_ticks, 0);
    assert!(snap.active_alarms.is_empty());
}

#[test]
fn error_display_messages_are_chinese() {
    let msg = format!("{}", ClockPllError::ClockNotLocked);
    assert!(msg.contains("PLL"));
    assert!(msg.contains("外部时钟"));
    let pos = ticks_to_musical_position(95, 4);
    assert!(pos.is_ok());
}
