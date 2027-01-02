use super::*;

#[test]
fn test_midi_clock_byte_roundtrip_and_invalid_status() {
    let valid = [
        (0xF8, MidiClockByte::TimingClock),
        (0xFA, MidiClockByte::Start),
        (0xFB, MidiClockByte::Continue),
        (0xFC, MidiClockByte::Stop),
        (0xFE, MidiClockByte::ActiveSensing),
        (0xFF, MidiClockByte::SystemReset),
    ];
    for (raw, target_kind) in valid {
        let parsed = MidiClockByte::from_byte(raw);
        assert_eq!(parsed, Ok(target_kind));
        assert_eq!(target_kind.to_byte(), raw);
        assert!(!target_kind.label_zh().is_empty());
    }

    let err = MidiClockByte::from_byte(0x90);
    assert!(matches!(
        err,
        Err(PllError::InvalidStatusByte { status: 0x90 })
    ));
    if let Err(e) = err {
        assert!(e.to_string().contains("无效的 MIDI 实时时钟状态字节"));
    }
}

#[test]
fn test_config_validation_rejects_bad_parameters() {
    let mut cfg = PllConfig::from_profile(PllProfile::BalancedStudio);
    cfg.sample_rate_hz = 1_000;
    assert!(matches!(
        cfg.validate(),
        Err(PllError::InvalidSampleRate { rate_hz: 1_000 })
    ));

    let mut cfg2 = PllConfig::default();
    cfg2.ppqn = 0;
    assert!(matches!(
        cfg2.validate(),
        Err(PllError::InvalidPpqn { ppqn: 0 })
    ));

    let mut cfg3 = PllConfig::default();
    cfg3.min_bpm = 150.0;
    cfg3.max_bpm = 120.0;
    assert!(matches!(
        cfg3.validate(),
        Err(PllError::InvalidBpmRange { .. })
    ));

    let mut cfg4 = PllConfig::default();
    cfg4.loop_bandwidth_hz = f64::NAN;
    assert!(matches!(
        cfg4.validate(),
        Err(PllError::NonFiniteInput { .. })
    ));

    let mut cfg5 = PllConfig::default();
    cfg5.damping_ratio = 0.05;
    assert!(matches!(
        cfg5.validate(),
        Err(PllError::InvalidDampingRatio { .. })
    ));
}

#[test]
fn test_pll_locks_on_stable_120_bpm_clock() {
    let mut tracker = match MidiClockPllTracker::with_profile(PllProfile::BalancedStudio) {
        Ok(t) => t,
        Err(e) => {
            assert!(false, "初始化失败: {}", e);
            return;
        }
    };
    let stream = build_synthetic_clock_stream(1_000_000, 120.0, 24, 96, 120.0, 0.0);
    for event in stream {
        let res = tracker.process_event(event);
        assert!(res.is_ok());
    }
    let snap = tracker.snapshot();
    assert_eq!(snap.transport_state, TransportState::Running);
    assert_eq!(snap.lock_state, LockState::Locked);
    assert!((snap.filtered_bpm - 120.0).abs() < 0.8);
    assert!(snap.confidence_bp > 7_000);
    assert!(snap.rms_jitter_us < 600.0);
    assert!(tracker.predict_next_pulse_ns().is_some());
    assert!(tracker.sample_position_for_pulse(24) > 20_000.0);
}

#[test]
fn test_outlier_rejection_and_resync_on_tempo_jump() {
    let mut cfg = PllConfig::from_profile(PllProfile::HighJitterHardware);
    cfg.initial_bpm = 120.0;
    cfg.max_consecutive_outliers = 4;
    let mut tracker = match MidiClockPllTracker::new(cfg) {
        Ok(t) => t,
        Err(e) => {
            assert!(false, "初始化失败: {}", e);
            return;
        }
    };

    let base_period = bpm_to_pulse_period_ns(120.0, 24).round() as u64;
    let mut ts = 10_000_000u64;
    assert!(
        tracker
            .process_event(MidiClockEvent::new(MidiClockByte::Start, ts, 0))
            .is_ok()
    );
    for i in 1..=40u64 {
        ts += base_period;
        assert!(
            tracker
                .process_event(MidiClockEvent::new(MidiClockByte::TimingClock, ts, i))
                .is_ok()
        );
    }
    let before_spike_bpm = tracker.snapshot().filtered_bpm;

    ts += base_period * 2;
    let spike_outcome =
        tracker.process_event(MidiClockEvent::new(MidiClockByte::TimingClock, ts, 41));
    assert!(spike_outcome.is_ok());
    if let Ok(out) = spike_outcome {
        assert!(out.outlier_rejected);
        assert!(!out.resync_triggered);
    }
    assert!((tracker.snapshot().filtered_bpm - before_spike_bpm).abs() < 0.5);

    let new_period = bpm_to_pulse_period_ns(150.0, 24).round() as u64;
    let mut saw_resync = false;
    for i in 42..=52u64 {
        ts += new_period;
        if let Ok(out) =
            tracker.process_event(MidiClockEvent::new(MidiClockByte::TimingClock, ts, i))
        {
            if out.resync_triggered {
                saw_resync = true;
            }
        }
    }
    assert!(saw_resync);
    assert!(tracker.snapshot().resync_count >= 1);
    assert!((tracker.snapshot().filtered_bpm - 150.0).abs() < 2.0);
}

#[test]
fn test_drift_ppm_tracking_and_watchdog_holdover() {
    let mut tracker = match MidiClockPllTracker::with_profile(PllProfile::LowLatencyLive) {
        Ok(t) => t,
        Err(e) => {
            assert!(false, "初始化失败: {}", e);
            return;
        }
    };
    let stream = build_synthetic_clock_stream(0, 120.0, 24, 120, 40.0, 1500.0);
    let mut last_ts = 0u64;
    for ev in stream {
        last_ts = ev.timestamp_ns;
        assert!(tracker.process_event(ev).is_ok());
    }
    let snap = tracker.snapshot();
    assert!(snap.drift_ppm > 500.0);
    assert!(snap.filtered_bpm < 120.0);

    let timeout_ts = last_ts + 2_000_000_000;
    let state = tracker.tick_watchdog(timeout_ts);
    assert_eq!(state, Ok(LockState::Holdover));
}

#[test]
fn test_non_monotonic_timestamp_faults_tracker() {
    let mut tracker = match MidiClockPllTracker::with_profile(PllProfile::BalancedStudio) {
        Ok(t) => t,
        Err(e) => {
            assert!(false, "初始化失败: {}", e);
            return;
        }
    };
    assert!(
        tracker
            .process_event(MidiClockEvent::new(
                MidiClockByte::TimingClock,
                5_000_000,
                1
            ))
            .is_ok()
    );
    let err = tracker.process_event(MidiClockEvent::new(
        MidiClockByte::TimingClock,
        4_000_000,
        2,
    ));
    assert!(matches!(
        err,
        Err(PllError::NonMonotonicTimestamp {
            previous_ns: 5_000_000,
            current_ns: 4_000_000
        })
    ));
    assert_eq!(tracker.lock_state(), LockState::Faulted);
    assert!(tracker.fault_reason().is_some());
}

#[test]
fn test_multi_source_hub_arbitration_and_failover() {
    let mut hub = match ClockSourceHub::new(SyncArbitrationPolicy::LowestJitter, 1_200.0) {
        Ok(h) => h,
        Err(e) => {
            assert!(false, "创建中枢失败: {}", e);
            return;
        }
    };
    assert!(
        hub.register_source(
            "din_a",
            10,
            PllConfig::from_profile(PllProfile::BalancedStudio)
        )
        .is_ok()
    );
    assert!(
        hub.register_source(
            "usb_b",
            5,
            PllConfig::from_profile(PllProfile::BalancedStudio)
        )
        .is_ok()
    );

    let noisy = build_synthetic_clock_stream(100_000, 120.0, 24, 72, 1_800.0, 0.0);
    for ev in noisy {
        assert!(hub.ingest_event("din_a", ev).is_ok());
    }
    let clean = build_synthetic_clock_stream(100_000, 120.0, 24, 72, 60.0, 0.0);
    for ev in clean {
        assert!(hub.ingest_event("usb_b", ev).is_ok());
    }

    let picked = hub.arbitrate();
    assert_eq!(picked, Ok(String::from("usb_b")));
    assert_eq!(hub.active_source_id(), Some("usb_b"));
    assert!(hub.failover_count() >= 1);

    let report = hub.format_diagnostic_report();
    assert!(report.contains("时钟中枢诊断报告"));
    assert!(report.contains("usb_b"));
    assert!(report.contains("din_a"));

    assert!(hub.set_source_muted("usb_b", true).is_ok());
    hub.set_policy(SyncArbitrationPolicy::HighestPriority);
    let fallback = hub.arbitrate();
    assert_eq!(fallback, Ok(String::from("din_a")));
}

#[test]
fn test_fingerprint_determinism_and_system_reset() {
    let cfg = PllConfig::from_profile(PllProfile::TightSyncMastering);
    let mut a = match MidiClockPllTracker::new(cfg.clone()) {
        Ok(t) => t,
        Err(e) => {
            assert!(false, "初始化失败: {}", e);
            return;
        }
    };
    let mut b = match MidiClockPllTracker::new(cfg) {
        Ok(t) => t,
        Err(e) => {
            assert!(false, "初始化失败: {}", e);
            return;
        }
    };
    let stream = build_synthetic_clock_stream(500_000, 128.0, 24, 48, 80.0, -250.0);
    for ev in stream {
        assert!(a.process_event(ev).is_ok());
        assert!(b.process_event(ev).is_ok());
    }
    assert_eq!(
        a.snapshot().state_fingerprint,
        b.snapshot().state_fingerprint
    );

    let reset_res = a.process_event(MidiClockEvent::new(
        MidiClockByte::SystemReset,
        999_999_999,
        99,
    ));
    assert!(reset_res.is_ok());
    assert_eq!(a.lock_state(), LockState::Unlocked);
    assert_eq!(a.transport_state(), TransportState::Stopped);
}
