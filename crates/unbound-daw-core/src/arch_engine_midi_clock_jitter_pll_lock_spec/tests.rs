use super::{
    ClockMessageKind, ClockSourceKind, MidiClockEvent, MidiClockPllEngine, MidiClockPllError,
    MidiClockPllPolicy, PllLockState, PllProfilePreset, TickDisposition, simulate_clock_stream,
};

fn build_steady_events(
    source_id: &str,
    sample_rate_hz: u32,
    bpm: f64,
    count: u64,
    start_sample: u64,
) -> Vec<MidiClockEvent> {
    let ticks_per_sec = (bpm / 60.0) * 24.0;
    let period = f64::from(sample_rate_hz) / ticks_per_sec;
    let mut events = Vec::with_capacity(count as usize + 1);
    events.push(MidiClockEvent {
        sequence: 0,
        source_id: source_id.to_string(),
        arrival_sample: start_sample,
        kind: ClockMessageKind::Start,
    });
    for i in 0..count {
        let arrival = start_sample + (i as f64 * period).round() as u64;
        events.push(MidiClockEvent {
            sequence: i + 1,
            source_id: source_id.to_string(),
            arrival_sample: arrival,
            kind: ClockMessageKind::TimingClock,
        });
    }
    events
}

#[test]
fn preset_policies_validate_cleanly() {
    let presets = [
        PllProfilePreset::StudioStrict,
        PllProfilePreset::UsbAntiJitter,
        PllProfilePreset::LiveStageFastLock,
        PllProfilePreset::WirelessResilient,
    ];
    for preset in presets {
        let policy = MidiClockPllPolicy::for_preset(preset, 48_000);
        assert!(policy.is_ok());
        if let Ok(p) = policy {
            assert_eq!(p.ppqn, 24);
            assert!(p.fingerprint() != 0);
        }
    }
}

#[test]
fn invalid_policy_returns_zh_errors() {
    let mut policy = match MidiClockPllPolicy::for_preset(PllProfilePreset::StudioStrict, 48_000) {
        Ok(p) => p,
        Err(err) => {
            assert!(!err.message_zh().is_empty());
            return;
        }
    };
    policy.sample_rate_hz = 1000;
    let err = policy.validate();
    assert!(matches!(
        err,
        Err(MidiClockPllError::InvalidSampleRate { .. })
    ));
    if let Err(e) = err {
        assert!(e.message_zh().contains("采样率非法"));
    }

    policy.sample_rate_hz = 48_000;
    policy.median_window_size = 4;
    let err = policy.validate();
    assert!(matches!(
        err,
        Err(MidiClockPllError::InvalidMedianWindow { .. })
    ));
    if let Err(e) = err {
        assert!(e.message_zh().contains("奇数"));
    }

    policy.median_window_size = 5;
    policy.loop_bandwidth_hz = f64::NAN;
    let err = policy.validate();
    assert!(matches!(err, Err(MidiClockPllError::NonFiniteValue { .. })));
    if let Err(e) = err {
        assert!(e.message_zh().contains("非有限"));
    }
}

#[test]
fn steady_stream_achieves_lock_and_tracks_bpm() {
    let policy = match MidiClockPllPolicy::for_preset(PllProfilePreset::LiveStageFastLock, 48_000) {
        Ok(p) => p,
        Err(e) => {
            assert!(e.message_zh().is_empty());
            return;
        }
    };
    let events = build_steady_events("din_main", 48_000, 128.0, 120, 0);
    let summary = simulate_clock_stream(policy, ClockSourceKind::DinMidi5Pin, 120.0, events);
    assert!(summary.is_ok());
    if let Ok(s) = summary {
        assert_eq!(s.final_lock_state, PllLockState::Locked);
        assert!(s.first_lock_sequence.is_some());
        assert!((s.final_bpm - 128.0).abs() < 1.5);
        assert_eq!(s.rejected_outliers, 0);
        assert_eq!(s.suppressed_duplicates, 0);
    }
}

#[test]
fn outlier_and_duplicate_pulses_are_suppressed() {
    let policy = match MidiClockPllPolicy::for_preset(PllProfilePreset::UsbAntiJitter, 48_000) {
        Ok(p) => p,
        Err(e) => {
            assert!(e.message_zh().is_empty());
            return;
        }
    };
    let mut engine = match MidiClockPllEngine::new(policy, 120.0) {
        Ok(e) => e,
        Err(err) => {
            assert!(err.message_zh().is_empty());
            return;
        }
    };
    assert!(
        engine
            .register_source("usb_a", ClockSourceKind::UsbMidi, 100)
            .is_ok()
    );
    assert!(
        engine
            .process_event(MidiClockEvent {
                sequence: 0,
                source_id: "usb_a".to_string(),
                arrival_sample: 0,
                kind: ClockMessageKind::Start,
            })
            .is_ok()
    );

    let period: u64 = 1000;
    for i in 0..8_u64 {
        let out = engine.process_event(MidiClockEvent {
            sequence: i + 1,
            source_id: "usb_a".to_string(),
            arrival_sample: i * period,
            kind: ClockMessageKind::TimingClock,
        });
        assert!(out.is_ok());
    }

    let dup = engine.process_event(MidiClockEvent {
        sequence: 100,
        source_id: "usb_a".to_string(),
        arrival_sample: 7 * period + 50,
        kind: ClockMessageKind::TimingClock,
    });
    assert!(dup.is_ok());
    if let Ok(d) = dup {
        assert_eq!(d.disposition, TickDisposition::DuplicateSuppressed);
    }

    let outlier = engine.process_event(MidiClockEvent {
        sequence: 101,
        source_id: "usb_a".to_string(),
        arrival_sample: 7 * period + 420,
        kind: ClockMessageKind::TimingClock,
    });
    assert!(outlier.is_ok());
    if let Ok(o) = outlier {
        assert_eq!(o.disposition, TickDisposition::OutlierRejected);
    }

    let stats = engine.jitter_stats();
    assert_eq!(stats.suppressed_duplicates, 1);
    assert_eq!(stats.rejected_outliers, 1);
}

#[test]
fn audio_block_timeout_enters_holdover() {
    let policy = match MidiClockPllPolicy::for_preset(PllProfilePreset::StudioStrict, 48_000) {
        Ok(p) => p,
        Err(e) => {
            assert!(e.message_zh().is_empty());
            return;
        }
    };
    let mut engine = match MidiClockPllEngine::new(policy, 120.0) {
        Ok(e) => e,
        Err(err) => {
            assert!(err.message_zh().is_empty());
            return;
        }
    };
    assert!(
        engine
            .register_source("rtp_1", ClockSourceKind::RtpMidi, 80)
            .is_ok()
    );
    let events = build_steady_events("rtp_1", 48_000, 120.0, 24, 0);
    for ev in events {
        assert!(engine.process_event(ev).is_ok());
    }
    assert_eq!(engine.lock_state(), PllLockState::Locked);

    let snap = engine.advance_audio_block(25_000);
    assert!(snap.is_ok());
    if let Ok(s) = snap {
        assert_eq!(s.lock_state, PllLockState::Holdover);
        assert!(s.missed_tick_estimate > 16);
    }

    let report = engine.audit_health();
    assert_eq!(report.lock_state, PllLockState::Holdover);
    assert!(report.warnings.contains("当前处于失锁保持预测状态"));
    assert!(report.health_score < 100);
}

#[test]
fn multi_source_switch_and_non_monotonic_guard() {
    let policy = match MidiClockPllPolicy::for_preset(PllProfilePreset::WirelessResilient, 44_100) {
        Ok(p) => p,
        Err(e) => {
            assert!(e.message_zh().is_empty());
            return;
        }
    };
    let mut engine = match MidiClockPllEngine::new(policy, 100.0) {
        Ok(e) => e,
        Err(err) => {
            assert!(err.message_zh().is_empty());
            return;
        }
    };
    assert!(
        engine
            .register_source("ble_a", ClockSourceKind::BleMidi, 50)
            .is_ok()
    );
    assert!(
        engine
            .register_source("loop_b", ClockSourceKind::VirtualLoopback, 90)
            .is_ok()
    );
    assert_eq!(engine.active_source_id(), Some("ble_a"));

    let ignored = engine.process_event(MidiClockEvent {
        sequence: 1,
        source_id: "loop_b".to_string(),
        arrival_sample: 1000,
        kind: ClockMessageKind::TimingClock,
    });
    assert!(ignored.is_ok());
    if let Ok(out) = ignored {
        assert_eq!(out.disposition, TickDisposition::IgnoredInactiveSource);
    }

    assert!(engine.select_active_source("loop_b").is_ok());
    assert_eq!(engine.active_source_id(), Some("loop_b"));

    let backward = engine.process_event(MidiClockEvent {
        sequence: 2,
        source_id: "loop_b".to_string(),
        arrival_sample: 500,
        kind: ClockMessageKind::TimingClock,
    });
    assert!(matches!(
        backward,
        Err(MidiClockPllError::NonMonotonicTimestamp { .. })
    ));

    let spp = engine.process_event(MidiClockEvent {
        sequence: 3,
        source_id: "loop_b".to_string(),
        arrival_sample: 2000,
        kind: ClockMessageKind::SongPositionPointer { midi_beats: 8 },
    });
    assert!(spp.is_ok());
    if let Ok(s) = spp {
        assert_eq!(s.tick_index, 48);
    }

    let removed = engine.remove_source("loop_b");
    assert!(removed.is_ok());
    assert_eq!(engine.active_source_id(), Some("ble_a"));
}

#[test]
fn deterministic_fingerprint_matches_across_runs() {
    let policy = match MidiClockPllPolicy::for_preset(PllProfilePreset::StudioStrict, 48_000) {
        Ok(p) => p,
        Err(e) => {
            assert!(e.message_zh().is_empty());
            return;
        }
    };
    let events_a = build_steady_events("din_1", 48_000, 124.5, 64, 128);
    let events_b = build_steady_events("din_1", 48_000, 124.5, 64, 128);
    let run_a = simulate_clock_stream(
        policy.clone(),
        ClockSourceKind::DinMidi5Pin,
        120.0,
        events_a,
    );
    let run_b = simulate_clock_stream(policy, ClockSourceKind::DinMidi5Pin, 120.0, events_b);
    assert!(run_a.is_ok() && run_b.is_ok());
    if let (Ok(a), Ok(b)) = (run_a, run_b) {
        assert_eq!(a.fingerprint, b.fingerprint);
        assert_eq!(a.final_bpm, b.final_bpm);
        assert_eq!(a.first_lock_sequence, b.first_lock_sequence);
    }
}
