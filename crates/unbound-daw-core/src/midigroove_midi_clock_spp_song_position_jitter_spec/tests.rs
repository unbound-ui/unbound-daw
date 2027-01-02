use super::*;

fn ok_f64(res: Result<f64, ClockSpecError>) -> f64 {
    match res {
        Ok(v) => v,
        Err(_) => 0.0,
    }
}

fn ok_bytes(res: Result<Vec<u8>, ClockSpecError>) -> Vec<u8> {
    match res {
        Ok(v) => v,
        Err(_) => Vec::new(),
    }
}

fn ok_spp(beats_16th: u16) -> SppPosition {
    match SppPosition::new(beats_16th) {
        Ok(pos) => pos,
        Err(_) => SppPosition::zero(),
    }
}

fn fallback_pll() -> PllFilter {
    PllFilter {
        config: PllConfig::studio_din_preset(),
        last_raw_timestamp_us: None,
        predicted_tick_us: None,
        filtered_interval_us: 20_833.333,
        integral_error: 0.0,
        consecutive_good_ticks: 0,
        consecutive_outliers: 0,
        total_ticks: 0,
        outlier_count: 0,
        lock_state: LockState::Unlocked,
        recent_intervals: VecDeque::new(),
    }
}

fn fallback_sim() -> ClockStreamSimulator {
    ClockStreamSimulator {
        bpm: 120.0,
        start_us: 0,
        jitter_amplitude_us: 0,
        seed_state: 1,
    }
}

fn fallback_window() -> JitterWindow {
    JitterWindow {
        capacity: 8,
        intervals_us: VecDeque::new(),
        phase_errors_us: VecDeque::new(),
    }
}

fn fallback_drift() -> DriftAnalyzer {
    DriftAnalyzer {
        reference_bpm: 120.0,
        max_drift_ppm: 500.0,
        start_timestamp_us: None,
        observed_ticks: 0,
        cumulative_skew_us: 0.0,
        last_drift_ppm: 0.0,
    }
}

fn fallback_arbiter() -> ClockSourceArbiter {
    ClockSourceArbiter {
        profiles: BTreeMap::new(),
        quarantined: BTreeSet::new(),
        selected_source_id: None,
        stale_timeout_ms: 500,
    }
}

fn fallback_follower() -> SppFollower {
    SppFollower {
        pll: fallback_pll(),
        jitter: fallback_window(),
        drift: fallback_drift(),
        time_signature: TimeSignature::four_four(),
        role: ClockSyncRole::ExternalSlave,
        resync_policy: ClockResyncPolicy::ImmediateSnap,
        offset_config: ClockOffsetConfig::zero(),
        transport_state: TransportClockState::Stopped,
        current_tick: 0,
        pending_spp_tick: None,
        last_song_selected: None,
        active_sensing_count: 0,
        history: VecDeque::new(),
    }
}

#[test]
fn bpm_interval_round_trip() {
    let us = ok_f64(bpm_to_clock_interval_us(120.0));
    assert!((us - 20_833.333_333).abs() < 0.01);
    let bpm_back = ok_f64(clock_interval_us_to_bpm(us));
    assert!((bpm_back - 120.0).abs() < 0.0001);
    let us_60 = ok_f64(bpm_to_clock_interval_us(60.0));
    assert!((us_60 - 41_666.666_666).abs() < 0.01);
    assert!(bpm_to_clock_interval_us(19.9).is_err());
    assert!(bpm_to_clock_interval_us(400.1).is_err());
    assert!(bpm_to_clock_interval_us(f64::NAN).is_err());
    assert!(bpm_to_clock_interval_us(f64::INFINITY).is_err());
    assert!(clock_interval_us_to_bpm(0.0).is_err());
    assert!(clock_interval_us_to_bpm(-100.0).is_err());
}

#[test]
fn error_messages_are_simplified_chinese() {
    let items = [
        ClockSpecError::InvalidTempoBpm { value_milli: 5000 },
        ClockSpecError::InvalidSampleRate { value_hz: 1000 },
        ClockSpecError::InvalidSppValue { value: 20_000 },
        ClockSpecError::InvalidSongSelect { value: 200 },
        ClockSpecError::InvalidDataByte { value: 0x80 },
        ClockSpecError::InvalidStatusByte { value: 0x90 },
        ClockSpecError::IncompleteMessage {
            required_len: 3,
            actual: 1,
        },
        ClockSpecError::InvalidTimeSignature {
            numerator: 0,
            denominator: 4,
        },
        ClockSpecError::InvalidWindowSize { size: 2 },
        ClockSpecError::InvalidCompensationOffset { offset_us: 900_000 },
        ClockSpecError::SourceNotFound { id: 9 },
        ClockSpecError::CapacityExceeded { limit: 64 },
        ClockSpecError::BufferEmpty,
        ClockSpecError::InvalidTargetPpqn { ppqn: 50 },
        ClockSpecError::InvalidBlockFrames { frames: 0 },
        ClockSpecError::InvalidSnapshotVersion { version: 9 },
        ClockSpecError::StateTransitionRejected {
            from: "已停止",
            to: "异常故障",
        },
    ];
    for err in items {
        let text = err.to_string();
        assert!(!text.is_empty());
        assert!(text.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)));
    }
}

#[test]
fn midi_clock_encode_decode_round_trip() {
    let messages = [
        MidiClockMessage::TimingClock,
        MidiClockMessage::Start,
        MidiClockMessage::Continue,
        MidiClockMessage::Stop,
        MidiClockMessage::ActiveSensing,
        MidiClockMessage::SystemReset,
        MidiClockMessage::SongSelect { song_number: 0 },
        MidiClockMessage::SongSelect { song_number: 42 },
        MidiClockMessage::SongSelect { song_number: 127 },
        MidiClockMessage::SongPositionPointer { beats_16th: 0 },
        MidiClockMessage::SongPositionPointer { beats_16th: 127 },
        MidiClockMessage::SongPositionPointer { beats_16th: 128 },
        MidiClockMessage::SongPositionPointer { beats_16th: 8_192 },
        MidiClockMessage::SongPositionPointer { beats_16th: 16_383 },
    ];
    for msg in messages {
        let bytes = ok_bytes(msg.encode_bytes());
        assert_eq!(bytes.len(), msg.encoded_len());
        assert_eq!(MidiClockMessage::decode_bytes(&bytes).ok(), Some(msg));
        assert!(!msg.label_zh().is_empty());
    }
    assert!(
        MidiClockMessage::SongPositionPointer { beats_16th: 16_384 }
            .encode_bytes()
            .is_err()
    );
    assert!(
        MidiClockMessage::SongSelect { song_number: 128 }
            .encode_bytes()
            .is_err()
    );
    assert!(MidiClockMessage::decode_bytes(&[]).is_err());
    assert!(MidiClockMessage::decode_bytes(&[0xF2, 0x01]).is_err());
    assert!(MidiClockMessage::decode_bytes(&[0xF2, 0x80, 0x00]).is_err());
    assert!(MidiClockMessage::decode_bytes(&[0xF2, 0x00, 0x81]).is_err());
    assert!(MidiClockMessage::decode_bytes(&[0xF3]).is_err());
    assert!(MidiClockMessage::decode_bytes(&[0xF3, 0x85]).is_err());
    assert!(MidiClockMessage::decode_bytes(&[0x90, 0x3C, 0x64]).is_err());
}

#[test]
fn midi_clock_realtime_classification() {
    assert!(MidiClockMessage::TimingClock.is_realtime());
    assert!(MidiClockMessage::Start.is_realtime());
    assert!(MidiClockMessage::Continue.is_realtime());
    assert!(MidiClockMessage::Stop.is_realtime());
    assert!(MidiClockMessage::ActiveSensing.is_realtime());
    assert!(MidiClockMessage::SystemReset.is_realtime());
    assert!(!MidiClockMessage::SongPositionPointer { beats_16th: 12 }.is_realtime());
    assert!(!MidiClockMessage::SongSelect { song_number: 1 }.is_realtime());
}

#[test]
fn spp_position_conversions_and_wrapping() {
    let pos = ok_spp(16);
    assert_eq!(pos.to_clock_ticks(), 96);
    assert!((pos.to_quarter_notes() - 4.0).abs() < 0.0001);
    assert!((ok_f64(pos.to_seconds(120.0)) - 2.0).abs() < 0.0001);
    assert_eq!(pos.to_samples(120.0, 48_000.0).ok(), Some(96_000));
    let (lsb, msb) = pos.to_lsb_msb();
    assert_eq!(SppPosition::from_lsb_msb(lsb, msb).ok(), Some(pos));
    assert!(SppPosition::from_lsb_msb(0x80, 0x00).is_err());
    assert!(SppPosition::from_lsb_msb(0x00, 0x80).is_err());
    assert!(SppPosition::new(16_384).is_err());
    let wrapped = SppPosition::max_value().advance_by_spp(5);
    assert_eq!(wrapped.raw(), 4);
    assert_eq!(
        SppPosition::max_value().wrapping_distance_forward(wrapped),
        5
    );
    assert_eq!(pos.signed_delta(ok_spp(10)), 6);
    assert_eq!(SppPosition::from_clock_ticks_wrapping(96).raw(), 16);
}

#[test]
fn time_signature_and_bar_beat_tick_conversion() {
    let four = TimeSignature::four_four();
    assert_eq!(four.clocks_per_beat(), 24);
    assert_eq!(four.clocks_per_bar(), 96);
    assert!((four.spp_per_bar() - 16.0).abs() < 0.0001);
    assert_eq!(four.to_string(), "4/4");
    assert_eq!(TimeSignature::three_four().clocks_per_bar(), 72);
    assert_eq!(TimeSignature::six_eight().clocks_per_beat(), 12);
    assert!(TimeSignature::new(0, 4).is_err());
    assert!(TimeSignature::new(33, 4).is_err());
    assert!(TimeSignature::new(4, 3).is_err());
    let bbt = BarBeatTick::from_clock_ticks(125, four);
    assert_eq!((bbt.bar, bbt.beat, bbt.tick), (2, 2, 5));
    assert_eq!(bbt.to_string(), "2.2.05");
    assert_eq!(bbt.to_clock_ticks(four).ok(), Some(125));
    let invalid = BarBeatTick {
        bar: 1,
        beat: 5,
        tick: 0,
    };
    assert!(invalid.to_clock_ticks(four).is_err());
}

#[test]
fn pll_presets_validate_and_lock_on_steady_stream() {
    for preset in [
        PllConfig::studio_din_preset(),
        PllConfig::usb_midi_noisy_preset(),
        PllConfig::wireless_ble_preset(),
        PllConfig::hardware_tight_preset(),
    ] {
        assert!(preset.validate().is_ok());
    }
    let mut bad = PllConfig::studio_din_preset();
    bad.kp = 0.0;
    assert!(bad.validate().is_err());
    bad.kp = 0.18;
    bad.dropout_timeout_ms = 5;
    assert!(bad.validate().is_err());
    let mut pll = match PllFilter::new(PllConfig::studio_din_preset(), 120.0) {
        Ok(p) => p,
        Err(_) => fallback_pll(),
    };
    let mut sim = match ClockStreamSimulator::new(120.0, 100_000, 0, 7) {
        Ok(s) => s,
        Err(_) => fallback_sim(),
    };
    if let Ok(stamps) = sim.build_timestamps(40) {
        for ts in stamps {
            assert!(pll.process_clock(ts).is_ok());
        }
    }
    assert_eq!(pll.lock_state(), LockState::Locked);
    assert!((pll.estimated_bpm() - 120.0).abs() < 0.5);
    assert_eq!(pll.outlier_count(), 0);
}

#[test]
fn pll_clamps_outliers_and_handles_dropout_timeout() {
    let mut pll = match PllFilter::new(PllConfig::usb_midi_noisy_preset(), 120.0) {
        Ok(p) => p,
        Err(_) => fallback_pll(),
    };
    let mut ts = 1_000_000u64;
    for _ in 0..24 {
        let _ = pll.process_clock(ts);
        ts += 20_833;
    }
    assert_eq!(pll.lock_state(), LockState::Locked);
    assert!(
        pll.process_clock(ts + 40_000)
            .ok()
            .map(|s| s.clamped_outlier)
            == Some(true)
    );
    assert_eq!(pll.lock_state(), LockState::Holdover);
    assert!(pll.outlier_count() >= 1);
    assert!(pll.process_clock(ts).is_err());
    assert!(pll.evaluate_timeout(ts + 900_000));
}

#[test]
fn pll_sub_tick_prediction_upsamples_cleanly() {
    let pll = match PllFilter::new(PllConfig::studio_din_preset(), 120.0) {
        Ok(p) => p,
        Err(_) => fallback_pll(),
    };
    let sub_96 = match pll.predict_sub_ticks(96, 50_000) {
        Ok(v) => v,
        Err(_) => Vec::new(),
    };
    assert_eq!(sub_96.len(), 4);
    assert!(sub_96[1] > sub_96[0] && sub_96[2] > sub_96[1] && sub_96[3] > sub_96[2]);
    assert!(pll.predict_sub_ticks(12, 0).is_err());
    assert!(pll.predict_sub_ticks(30, 0).is_err());
    assert!(pll.predict_sub_ticks(9_600, 0).is_err());
}

#[test]
fn jitter_window_computes_accurate_metrics() {
    let mut win = match JitterWindow::new(8) {
        Ok(w) => w,
        Err(_) => fallback_window(),
    };
    assert!(win.compute_stats().is_err());
    let pairs = [
        (20_800.0, -33.0),
        (20_850.0, 17.0),
        (20_833.0, 0.0),
        (20_900.0, 67.0),
        (20_780.0, -53.0),
        (20_840.0, 7.0),
        (20_820.0, -13.0),
        (20_843.0, 10.0),
    ];
    for (interval, err) in pairs {
        assert!(win.push(interval, err).is_ok());
    }
    if let Ok(s) = win.compute_stats() {
        assert_eq!(s.sample_count, 8);
        assert_eq!(s.grade, JitterGrade::Excellent);
        assert!(s.stability_score >= 95);
        assert!((s.avg_bpm - 120.0).abs() < 0.2);
        assert!(s.p99_abs_jitter_us >= s.p95_abs_jitter_us);
    } else {
        assert!(false);
    }
    assert!(JitterWindow::new(3).is_err());
    assert!(JitterWindow::new(300).is_err());
}

#[test]
fn drift_analyzer_detects_excessive_drift() {
    let mut analyzer = match DriftAnalyzer::new(120.0, 500.0) {
        Ok(a) => a,
        Err(_) => fallback_drift(),
    };
    assert!(analyzer.record_tick(0).is_ok());
    assert!(analyzer.record_tick(21_000).ok().map(|s| s.exceeds_limit) == Some(true));
    assert!(DriftAnalyzer::new(120.0, 0.0).is_err());
    assert!(DriftAnalyzer::new(120.0, 9_999.0).is_err());
}

#[test]
fn clock_offset_config_validation_and_math() {
    let cfg = ClockOffsetConfig {
        input_latency_us: 1_500,
        output_latency_us: 2_000,
        audio_buffer_latency_us: 2_500,
        user_trim_us: -1_000,
    };
    assert!(cfg.validate().is_ok());
    assert_eq!(cfg.total_offset_us(), 5_000);
    assert_eq!(cfg.apply_to_timestamp(100_000), 105_000);
    assert_eq!(cfg.to_samples(48_000.0).ok(), Some(240));
    let neg = ClockOffsetConfig {
        input_latency_us: -2_000,
        output_latency_us: 0,
        audio_buffer_latency_us: 0,
        user_trim_us: 0,
    };
    assert_eq!(neg.apply_to_timestamp(1_000), 0);
    let bad = ClockOffsetConfig {
        input_latency_us: 600_000,
        output_latency_us: 0,
        audio_buffer_latency_us: 0,
        user_trim_us: 0,
    };
    assert!(bad.validate().is_err());
}

#[test]
fn clock_source_arbiter_selects_and_fails_over() {
    let mut arbiter = match ClockSourceArbiter::new(500) {
        Ok(a) => a,
        Err(_) => fallback_arbiter(),
    };
    if let Ok(p1) = ClockSourceProfile::new(
        1,
        "主硬件时钟".to_string(),
        800,
        ClockSyncRole::ExternalSlave,
    ) {
        assert!(arbiter.register(p1).is_ok());
    }
    if let Ok(p2) = ClockSourceProfile::new(
        2,
        "USB备用时钟".to_string(),
        600,
        ClockSyncRole::ExternalSlave,
    ) {
        assert!(arbiter.register(p2).is_ok());
    }
    assert!(
        arbiter
            .update_telemetry(1, 100_000, 120.0, LockState::Locked)
            .is_ok()
    );
    assert!(
        arbiter
            .update_telemetry(2, 100_000, 350.0, LockState::Locked)
            .is_ok()
    );
    assert!(arbiter.mark_active_sensing(1, 100_000).is_ok());
    assert_eq!(arbiter.select_best(100_000), Some(1));
    assert!(arbiter.set_quarantined(1, true).is_ok());
    assert_eq!(arbiter.select_best(100_000), Some(2));
    assert_eq!(arbiter.source_count(), 2);
    assert!(arbiter.quarantined_ids().contains(&1));
    assert!(arbiter.remove(2).is_ok());
    assert_eq!(arbiter.select_best(100_000), None);
    assert!(
        ClockSourceProfile::new(0, "非法".to_string(), 100, ClockSyncRole::AutoFollow).is_err()
    );
    assert!(
        ClockSourceProfile::new(9, "非法".to_string(), 1_500, ClockSyncRole::AutoFollow).is_err()
    );
    assert!(ClockSourceArbiter::new(10).is_err());
}

#[test]
fn spp_follower_end_to_end_transport_and_spp_seek() {
    let mut follower = match SppFollower::with_default_studio(120.0) {
        Ok(f) => f,
        Err(_) => fallback_follower(),
    };
    assert!(follower.handle_raw_message(&[0xFA], 0).is_ok());
    assert_eq!(
        follower.transport_state(),
        TransportClockState::ArmedForStart
    );
    let mut ts = 0u64;
    for _ in 0..24 {
        assert!(follower.handle_raw_message(&[0xF8], ts).is_ok());
        ts += 20_833;
    }
    assert_eq!(follower.transport_state(), TransportClockState::Running);
    assert_eq!(follower.current_tick(), 23);
    let spp_bytes =
        ok_bytes(MidiClockMessage::SongPositionPointer { beats_16th: 16 }.encode_bytes());
    assert!(follower.handle_raw_message(&spp_bytes, ts).is_ok());
    assert_eq!(follower.current_spp().raw(), 16);
    assert_eq!(follower.current_tick(), 96);
    assert!(
        follower
            .handle_message(MidiClockMessage::SongSelect { song_number: 7 }, ts)
            .is_ok()
    );
    assert_eq!(follower.last_song_selected(), Some(7));
    assert!(
        follower
            .handle_message(MidiClockMessage::ActiveSensing, ts)
            .is_ok()
    );
    assert_eq!(follower.active_sensing_count(), 1);
    if let Ok(block) = follower.plan_audio_block(ts, 512, 48_000.0, 96) {
        assert_eq!(block.block_frames, 512);
    } else {
        assert!(false);
    }
    let snapshot = follower.capture_snapshot();
    assert!(
        follower
            .handle_message(MidiClockMessage::SystemReset, ts + 1000)
            .is_ok()
    );
    assert_eq!(follower.transport_state(), TransportClockState::Stopped);
    assert_eq!(follower.current_tick(), 0);
    assert!(follower.restore_snapshot(&snapshot).is_ok());
    assert_eq!(follower.current_tick(), 96);
    let report = follower.build_diagnostic_report();
    assert!(report.all_passed());
    assert!(!report.to_kv_lines().is_empty());
}

#[test]
fn quantized_sync_window_and_loop_region() {
    let sig = TimeSignature::four_four();
    let beat_win = QuantizedSyncWindow::compute(10, sig, ClockResyncPolicy::BeatQuantized);
    assert_eq!((beat_win.wait_ticks, beat_win.target_tick), (14, 24));
    let bar_win = QuantizedSyncWindow::compute(25, sig, ClockResyncPolicy::BarQuantized);
    assert_eq!((bar_win.wait_ticks, bar_win.target_tick), (71, 96));
    let start = ok_spp(16);
    let end = ok_spp(32);
    if let Ok(region) = MultiBarLoopRegion::new(start, end, true) {
        assert_eq!(region.length_spp(), 16);
        assert!(region.contains(ok_spp(20)));
        assert!(!region.contains(end));
        assert_eq!(region.wrap_spp(ok_spp(35)).raw(), 19);
    } else {
        assert!(false);
    }
    assert!(MultiBarLoopRegion::new(end, start, true).is_err());
    assert!(!describe_spec_summary_zh().is_empty());
}

#[test]
fn transport_state_machine_transitions() {
    assert!(TransportClockState::Stopped.can_transition_to(TransportClockState::ArmedForStart));
    assert!(TransportClockState::ArmedForStart.can_transition_to(TransportClockState::Running));
    assert!(TransportClockState::Running.can_transition_to(TransportClockState::Freewheeling));
    assert!(TransportClockState::Running.can_transition_to(TransportClockState::Paused));
    assert!(TransportClockState::Faulted.can_transition_to(TransportClockState::Stopped));
    assert!(!TransportClockState::Stopped.can_transition_to(TransportClockState::Freewheeling));
    assert!(!TransportClockState::Faulted.can_transition_to(TransportClockState::Running));
    assert!(TransportClockState::Running.is_moving());
    assert!(!TransportClockState::Paused.is_moving());
}

#[test]
fn spp_follower_timeout_enters_freewheel_then_recovers() {
    let mut follower = match SppFollower::with_default_studio(120.0) {
        Ok(f) => f,
        Err(_) => fallback_follower(),
    };
    let _ = follower.handle_message(MidiClockMessage::Start, 0);
    let _ = follower.handle_message(MidiClockMessage::TimingClock, 0);
    assert_eq!(follower.transport_state(), TransportClockState::Running);
    assert!(follower.advance_to(500_000).is_ok());
    assert_eq!(
        follower.transport_state(),
        TransportClockState::Freewheeling
    );
    let _ = follower.handle_message(MidiClockMessage::TimingClock, 520_833);
    assert_eq!(follower.transport_state(), TransportClockState::Running);
    assert!(follower.history().len() >= 3);
}

#[test]
fn simulator_produces_monotonic_timestamps_with_jitter() {
    let mut sim = match ClockStreamSimulator::new(135.0, 50_000, 1_500, 42) {
        Ok(s) => s,
        Err(_) => fallback_sim(),
    };
    if let Ok(stamps) = sim.build_timestamps(100) {
        assert_eq!(stamps.len(), 100);
        for pair in stamps.windows(2) {
            assert!(pair[1] >= pair[0]);
        }
    } else {
        assert!(false);
    }
    assert!(ClockStreamSimulator::new(120.0, 0, -5, 1).is_err());
    assert!(ClockStreamSimulator::new(120.0, 0, 20_000, 1).is_err());
    assert!((ClockStreamSimulator::build_default_sample_rate() - 48_000.0).abs() < 0.01);
}
