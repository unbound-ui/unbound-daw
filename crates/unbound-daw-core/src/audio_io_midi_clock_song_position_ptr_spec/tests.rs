use super::{
    ClockLockState, ClockSpecConfig, FilterOutcome, MidiClockError, MidiClockFilterEngine,
    MidiClockMessage, SongPositionPointer, TransportState,
};

fn bpm_to_period_ns(bpm: f64, ppqn: u32) -> u64 {
    (60_000_000_000.0 / (bpm * f64::from(ppqn))).round() as u64
}

#[test]
fn config_validation_rejects_invalid_values() {
    let mut cfg = ClockSpecConfig::default();
    assert!(cfg.validate().is_ok());

    cfg.sample_rate_hz = 0;
    assert_eq!(cfg.validate(), Err(MidiClockError::InvalidSampleRate));

    cfg = ClockSpecConfig::default();
    cfg.min_bpm = 180.0;
    cfg.max_bpm = 120.0;
    assert_eq!(cfg.validate(), Err(MidiClockError::InvalidBpmRange));

    cfg = ClockSpecConfig::default();
    cfg.ema_alpha = 0.0;
    assert_eq!(cfg.validate(), Err(MidiClockError::InvalidFilterAlpha));

    cfg = ClockSpecConfig::default();
    cfg.jitter_reject_ratio = 1.0;
    assert_eq!(cfg.validate(), Err(MidiClockError::InvalidClockTolerance));
}

#[test]
fn spp_encoding_and_conversion_roundtrip() {
    let spp = match SongPositionPointer::from_bytes(0x7F, 0x01) {
        Ok(v) => v,
        Err(_) => return assert!(false),
    };
    assert_eq!(spp.midi_beats, 255);
    assert_eq!(spp.to_bytes(), (0x7F, 0x01));

    let pulses = match spp.to_pulses(6) {
        Ok(v) => v,
        Err(_) => return assert!(false),
    };
    assert_eq!(pulses, 1530);

    let back = match SongPositionPointer::from_pulses(pulses, 6) {
        Ok(v) => v,
        Err(_) => return assert!(false),
    };
    assert_eq!(back, spp);

    let (bar, beat, sixteenth) = spp.to_bar_beat_sixteenth(4);
    assert_eq!((bar, beat, sixteenth), (16, 4, 4));
    assert!((spp.to_quarter_notes() - 63.75).abs() < 1e-6);

    assert_eq!(
        SongPositionPointer::from_bytes(0x80, 0x00),
        Err(MidiClockError::InvalidSppDataByte { byte: 0x80 })
    );
    assert_eq!(
        SongPositionPointer::from_bytes(0x00, 0x81),
        Err(MidiClockError::InvalidSppDataByte { byte: 0x81 })
    );
}

#[test]
fn message_decoding_validates_lengths_and_status() {
    assert_eq!(
        MidiClockMessage::from_bytes(&[0xF8]),
        Ok(MidiClockMessage::TimingClock)
    );
    assert_eq!(
        MidiClockMessage::from_bytes(&[0xFA]),
        Ok(MidiClockMessage::Start)
    );
    assert_eq!(
        MidiClockMessage::from_bytes(&[0xFB]),
        Ok(MidiClockMessage::Continue)
    );
    assert_eq!(
        MidiClockMessage::from_bytes(&[0xFC]),
        Ok(MidiClockMessage::Stop)
    );
    assert_eq!(
        MidiClockMessage::from_bytes(&[0xFE]),
        Ok(MidiClockMessage::ActiveSensing)
    );
    assert_eq!(
        MidiClockMessage::from_bytes(&[0xF2, 0x10, 0x00]),
        Ok(MidiClockMessage::SongPosition(SongPositionPointer {
            midi_beats: 16
        }))
    );
    assert_eq!(
        MidiClockMessage::from_bytes(&[0xF2, 0x10]),
        Err(MidiClockError::InvalidMessageLength {
            status: 0xF2,
            expected: 3,
            actual: 2
        })
    );
    assert_eq!(
        MidiClockMessage::from_bytes(&[0x90]),
        Err(MidiClockError::InvalidStatusByte { byte: 0x90 })
    );
}

#[test]
fn clock_locks_and_tracks_120_bpm_with_ema() {
    let mut engine = match MidiClockFilterEngine::new(ClockSpecConfig::default()) {
        Ok(val) => val,
        Err(_) => return assert!(false),
    };
    assert!(engine.register_port("din-in-1").is_ok());

    let period = bpm_to_period_ns(120.0, 24);
    let mut t = 1_000_000u64;
    let start_res = engine.process_message("din-in-1", t, MidiClockMessage::Start);
    assert!(start_res.is_ok());
    assert_eq!(
        engine.transport_state("din-in-1"),
        Some(TransportState::ArmedStart)
    );

    for i in 0..8u64 {
        t += period;
        let rec = match engine.process_message("din-in-1", t, MidiClockMessage::TimingClock) {
            Ok(v) => v,
            Err(_) => return assert!(false),
        };
        assert_eq!(rec.outcome, FilterOutcome::Accepted);
        if i == 0 {
            assert_eq!(rec.transport_state, TransportState::Playing);
            assert_eq!(rec.pulse_index, 0);
        }
    }

    assert_eq!(engine.lock_state("din-in-1"), Some(ClockLockState::Locked));
    let bpm = match engine.estimated_bpm("din-in-1") {
        Some(v) => v,
        None => return assert!(false),
    };
    assert!((bpm - 120.0).abs() < 0.05);
    assert_eq!(engine.pulse_position("din-in-1"), Some(7));
    assert!(engine.sample_position("din-in-1").is_some());
}

#[test]
fn outlier_pulses_are_rejected_and_unlock_after_limit() {
    let mut engine = match MidiClockFilterEngine::new(ClockSpecConfig::default()) {
        Ok(val) => val,
        Err(_) => return assert!(false),
    };
    assert!(engine.register_port("usb-clock").is_ok());

    let period = bpm_to_period_ns(120.0, 24);
    let mut t = 0u64;
    for _ in 0..8 {
        t += period;
        assert!(
            engine
                .process_message("usb-clock", t, MidiClockMessage::TimingClock)
                .is_ok()
        );
    }
    assert_eq!(engine.lock_state("usb-clock"), Some(ClockLockState::Locked));

    let spike = period / 3;
    for idx in 0..4 {
        t += spike;
        let rec = match engine.process_message("usb-clock", t, MidiClockMessage::TimingClock) {
            Ok(v) => v,
            Err(_) => return assert!(false),
        };
        assert_eq!(rec.outcome, FilterOutcome::OutlierRejected);
        if idx == 3 {
            assert_eq!(rec.lock_state, ClockLockState::Lost);
        }
    }
    let metrics = match engine.metrics("usb-clock") {
        Some(m) => m,
        None => return assert!(false),
    };
    assert_eq!(metrics.rejected_outliers, 4);
}

#[test]
fn duplicate_timestamp_clock_is_ignored_and_non_monotonic_errors() {
    let mut engine = match MidiClockFilterEngine::new(ClockSpecConfig::default()) {
        Ok(val) => val,
        Err(_) => return assert!(false),
    };
    assert!(engine.register_port("p1").is_ok());
    assert!(
        engine
            .process_message("p1", 10_000_000, MidiClockMessage::TimingClock)
            .is_ok()
    );
    let dup = match engine.process_message("p1", 10_000_000, MidiClockMessage::TimingClock) {
        Ok(v) => v,
        Err(_) => return assert!(false),
    };
    assert_eq!(dup.outcome, FilterOutcome::IgnoredDuplicate);

    let err = engine.process_message("p1", 9_000_000, MidiClockMessage::TimingClock);
    assert_eq!(
        err,
        Err(MidiClockError::NonMonotonicTimestamp {
            previous_ns: 10_000_000,
            current_ns: 9_000_000
        })
    );
}

#[test]
fn transport_and_spp_debounce_filter_jitter() {
    let mut engine = match MidiClockFilterEngine::new(ClockSpecConfig::default()) {
        Ok(val) => val,
        Err(_) => return assert!(false),
    };
    assert!(engine.register_port("din").is_ok());

    let r1 = match engine.process_message("din", 10_000_000, MidiClockMessage::Start) {
        Ok(v) => v,
        Err(_) => return assert!(false),
    };
    assert_eq!(r1.outcome, FilterOutcome::Accepted);

    let r2 = match engine.process_message("din", 12_000_000, MidiClockMessage::Start) {
        Ok(v) => v,
        Err(_) => return assert!(false),
    };
    assert_eq!(r2.outcome, FilterOutcome::Debounced);

    let r3 = match engine.process_message("din", 20_000_000, MidiClockMessage::Stop) {
        Ok(v) => v,
        Err(_) => return assert!(false),
    };
    assert_eq!(r3.outcome, FilterOutcome::Accepted);
    assert_eq!(r3.transport_state, TransportState::Paused);

    let r4 = match engine.process_message("din", 21_000_000, MidiClockMessage::Start) {
        Ok(v) => v,
        Err(_) => return assert!(false),
    };
    assert_eq!(r4.outcome, FilterOutcome::Debounced);

    let spp = SongPositionPointer { midi_beats: 8 };
    let s1 = match engine.process_bytes("din", 30_000_000, &[0xF2, 0x08, 0x00]) {
        Ok(v) => v,
        Err(_) => return assert!(false),
    };
    assert_eq!(s1.outcome, FilterOutcome::Accepted);
    assert_eq!(engine.pulse_position("din"), Some(48));
    assert_eq!(engine.current_spp("din"), Some(spp));

    let s2 = match engine.process_bytes("din", 31_000_000, &[0xF2, 0x08, 0x00]) {
        Ok(v) => v,
        Err(_) => return assert!(false),
    };
    assert_eq!(s2.outcome, FilterOutcome::Debounced);

    let cont = match engine.process_message("din", 40_000_000, MidiClockMessage::Continue) {
        Ok(v) => v,
        Err(_) => return assert!(false),
    };
    assert_eq!(cont.outcome, FilterOutcome::Accepted);
    assert_eq!(cont.transport_state, TransportState::Playing);
}

#[test]
fn timeout_marks_clock_lost_and_pauses_transport() {
    let mut engine = match MidiClockFilterEngine::new(ClockSpecConfig::default()) {
        Ok(val) => val,
        Err(_) => return assert!(false),
    };
    assert!(engine.register_port("loopback").is_ok());

    let period = bpm_to_period_ns(120.0, 24);
    let mut t = 1_000_000u64;
    assert!(
        engine
            .process_message("loopback", t, MidiClockMessage::Start)
            .is_ok()
    );
    for _ in 0..8 {
        t += period;
        assert!(
            engine
                .process_message("loopback", t, MidiClockMessage::TimingClock)
                .is_ok()
        );
    }

    let expired = match engine.check_timeouts(t + 600_000_000) {
        Ok(v) => v,
        Err(_) => return assert!(false),
    };
    assert_eq!(expired, vec!["loopback".to_owned()]);
    assert_eq!(engine.lock_state("loopback"), Some(ClockLockState::Lost));
    assert_eq!(
        engine.transport_state("loopback"),
        Some(TransportState::Paused)
    );
}
