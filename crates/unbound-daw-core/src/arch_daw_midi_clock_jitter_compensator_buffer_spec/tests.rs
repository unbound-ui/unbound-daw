use super::{
    AlarmKind, AlarmSeverity, AudioClockAnchor, BufferOverflowPolicy, JitterFilterConfig,
    LateArrivalPolicy, LockAlarmConfig, MidiClockCompensatorConfig, MidiClockCompensatorEngine,
    MidiClockPllConfig, MidiClockSpecError, MidiEventPayload, PllLockState, PulseFilterDecision,
    PulseRejectionKind, ReorderBufferConfig, SampleClockReorderBuffer, SecondOrderMidiClockPll,
    SongPositionPointer, SppContinueAligner, TimestampedMidiEvent, TransportSyncState,
    UsbBurstJitterFilter, bpm_to_pulse_period_ns, midi_clocks_per_midi_beat,
    midi_clocks_per_quarter_note, pulse_period_ns_to_bpm,
};

fn build_default_anchor() -> AudioClockAnchor {
    match AudioClockAnchor::new(0, 0, 48_000.0, 1.0) {
        Ok(anchor) => anchor,
        Err(err) => {
            assert!(false, "{err}");
            AudioClockAnchor {
                host_time_ns: 0,
                audio_sample: 0,
                sample_rate_hz: 48_000.0,
                clock_ratio: 1.0,
            }
        }
    }
}

#[test]
fn ppqn_and_bpm_period_conversions_are_exact() {
    assert_eq!(midi_clocks_per_quarter_note(), 24);
    assert_eq!(midi_clocks_per_midi_beat(), 6);
    let period_120 = bpm_to_pulse_period_ns(120.0);
    assert!((period_120 - 20_833_333.333_333_332).abs() < 1.0);
    let recovered_bpm = pulse_period_ns_to_bpm(period_120);
    assert!((recovered_bpm - 120.0).abs() < 1e-6);
    assert_eq!(pulse_period_ns_to_bpm(0.0), 0.0);
}

#[test]
fn second_order_pll_locks_on_steady_24ppqn_and_attenuates_usb_jitter() {
    let config = MidiClockPllConfig::default();
    let pll_res = SecondOrderMidiClockPll::new(config);
    assert!(pll_res.is_ok());
    let Ok(mut pll) = pll_res else {
        return;
    };

    let nominal_period_ns = bpm_to_pulse_period_ns(120.0);
    let jitter_pattern_ns: [f64; 8] = [
        0.0,
        1_100_000.0,
        -900_000.0,
        800_000.0,
        -1_050_000.0,
        650_000.0,
        -750_000.0,
        400_000.0,
    ];

    let mut max_smoothed_dev_after_lock = 0.0_f64;
    for idx in 0..48_u64 {
        let ideal_ns = (idx as f64) * nominal_period_ns;
        let jitter = jitter_pattern_ns[(idx as usize) % jitter_pattern_ns.len()];
        let arrival_ns = (ideal_ns + jitter).max(0.0) as u64;
        let telemetry = pll.process_pulse(arrival_ns);
        if idx >= 24 {
            let smoothed_dev = (telemetry.smoothed_pulse_ns - ideal_ns).abs();
            if smoothed_dev > max_smoothed_dev_after_lock {
                max_smoothed_dev_after_lock = smoothed_dev;
            }
        }
    }

    assert_eq!(pll.lock_state(), PllLockState::Locked);
    assert!((pll.estimated_bpm() - 120.0).abs() < 1.5);
    assert!(max_smoothed_dev_after_lock < 1_050_000.0);
}

#[test]
fn second_order_pll_tracks_tempo_step_change() {
    let mut config = MidiClockPllConfig::default();
    config.initial_bpm = 120.0;
    config.loop_bandwidth_hz = 2.5;
    let Ok(mut pll) = SecondOrderMidiClockPll::new(config) else {
        assert!(false);
        return;
    };

    let period_132 = bpm_to_pulse_period_ns(132.0);
    let mut clock_ns = 0.0_f64;
    for _ in 0..96 {
        pll.process_pulse(clock_ns as u64);
        clock_ns += period_132;
    }

    assert_eq!(pll.lock_state(), PllLockState::Locked);
    assert!((pll.estimated_bpm() - 132.0).abs() < 1.0);
}

#[test]
fn usb_burst_jitter_filter_rejects_clumped_bursts_and_statistical_outliers() {
    let config = JitterFilterConfig::default();
    let Ok(mut filter) = UsbBurstJitterFilter::new(config) else {
        assert!(false);
        return;
    };

    let nominal_ns = bpm_to_pulse_period_ns(120.0);
    let min_period = bpm_to_pulse_period_ns(300.0);
    let max_period = bpm_to_pulse_period_ns(20.0);

    let first = filter.evaluate_pulse(10_000_000, nominal_ns, min_period, max_period);
    assert_eq!(first, Ok(PulseFilterDecision::SeededFirstPulse));

    let mut ts = 10_000_000_u64;
    for _ in 0..8 {
        ts += nominal_ns as u64;
        let dec = filter.evaluate_pulse(ts, nominal_ns, min_period, max_period);
        assert!(matches!(dec, Ok(PulseFilterDecision::Accepted { .. })));
    }

    let clumped_ts = ts + 1_200_000;
    let clumped = filter.evaluate_pulse(clumped_ts, nominal_ns, min_period, max_period);
    assert!(matches!(
        clumped,
        Ok(PulseFilterDecision::Rejected {
            kind: PulseRejectionKind::ClumpedBurst,
            ..
        })
    ));

    let outlier_ts = ts + (nominal_ns as u64) + 6_500_000;
    let outlier = filter.evaluate_pulse(outlier_ts, nominal_ns, min_period, max_period);
    assert!(matches!(
        outlier,
        Ok(PulseFilterDecision::Rejected {
            kind: PulseRejectionKind::StatisticalOutlier,
            ..
        })
    ));

    let stats = filter.stats();
    assert_eq!(stats.rejected_pulses, 2);
    assert_eq!(
        stats
            .rejection_counts
            .get(&PulseRejectionKind::ClumpedBurst),
        Some(&1)
    );
    assert_eq!(
        stats
            .rejection_counts
            .get(&PulseRejectionKind::StatisticalOutlier),
        Some(&1)
    );
}

#[test]
fn usb_jitter_filter_triggers_reacquire_after_sustained_tempo_jump() {
    let mut config = JitterFilterConfig::default();
    config.reacquire_outlier_limit = 3;
    let Ok(mut filter) = UsbBurstJitterFilter::new(config) else {
        assert!(false);
        return;
    };

    let period_120 = bpm_to_pulse_period_ns(120.0);
    let period_150 = bpm_to_pulse_period_ns(150.0);
    let min_period = bpm_to_pulse_period_ns(300.0);
    let max_period = bpm_to_pulse_period_ns(20.0);

    let mut ts = 0_u64;
    let _ = filter.evaluate_pulse(ts, period_120, min_period, max_period);
    for _ in 0..6 {
        ts += period_120 as u64;
        let _ = filter.evaluate_pulse(ts, period_120, min_period, max_period);
    }

    let mut reacquired = false;
    for step in 1..=3_u64 {
        let candidate_ts = ts + (period_150 as u64) + step * 10_000;
        let res = filter.evaluate_pulse(candidate_ts, period_120, min_period, max_period);
        if matches!(res, Ok(PulseFilterDecision::ReacquireTriggered { .. })) {
            reacquired = true;
        }
    }
    assert!(reacquired);
}

#[test]
fn sample_clock_reorder_buffer_orders_out_of_order_events_and_drains_blocks() {
    let anchor = build_default_anchor();
    let config = ReorderBufferConfig {
        max_capacity: 16,
        compensation_latency_ms: 5.0,
        overflow_policy: BufferOverflowPolicy::RejectIncoming,
        late_policy: LateArrivalPolicy::ClampToBlockStart,
    };
    let Ok(mut buffer) = SampleClockReorderBuffer::new(config, anchor) else {
        assert!(false);
        return;
    };

    let late_ts_event = TimestampedMidiEvent {
        arrival_ns: 4_000_000,
        payload: MidiEventPayload::NoteOn {
            channel: 0,
            note: 64,
            velocity: 100,
        },
    };
    let early_ts_event = TimestampedMidiEvent {
        arrival_ns: 1_000_000,
        payload: MidiEventPayload::NoteOn {
            channel: 0,
            note: 60,
            velocity: 110,
        },
    };

    let r1 = buffer.enqueue_event(late_ts_event, None, 0);
    let r2 = buffer.enqueue_event(early_ts_event, None, 0);
    assert!(r1.is_ok());
    assert!(r2.is_ok());

    let metrics_before = buffer.metrics();
    assert_eq!(metrics_before.queued_count, 2);
    assert_eq!(metrics_before.reordered_insertions, 1);

    let Ok(block_events) = buffer.drain_for_audio_block(0, 512) else {
        assert!(false);
        return;
    };
    assert_eq!(block_events.len(), 2);
    assert!(block_events[0].target_sample < block_events[1].target_sample);
    assert_eq!(block_events[0].target_sample, 288);
    assert_eq!(block_events[1].target_sample, 432);
    assert_eq!(block_events[0].frame_offset_in_block, 288);
    assert_eq!(block_events[1].frame_offset_in_block, 432);
}

#[test]
fn reorder_buffer_handles_late_arrival_clamp_and_overflow_rejection() {
    let anchor = build_default_anchor();
    let config = ReorderBufferConfig {
        max_capacity: 1,
        compensation_latency_ms: 2.0,
        overflow_policy: BufferOverflowPolicy::RejectIncoming,
        late_policy: LateArrivalPolicy::ClampToBlockStart,
    };
    let Ok(mut buffer) = SampleClockReorderBuffer::new(config, anchor) else {
        assert!(false);
        return;
    };

    let late_ev = TimestampedMidiEvent {
        arrival_ns: 0,
        payload: MidiEventPayload::TimingClock,
    };
    let Ok(Some(clamped)) = buffer.enqueue_event(late_ev, None, 1024) else {
        assert!(false);
        return;
    };
    assert!(clamped.was_clamped_late);
    assert_eq!(clamped.target_sample, 1024);

    let overflow_ev = TimestampedMidiEvent {
        arrival_ns: 30_000_000,
        payload: MidiEventPayload::TimingClock,
    };
    let overflow_res = buffer.enqueue_event(overflow_ev, None, 1024);
    assert_eq!(
        overflow_res,
        Err(MidiClockSpecError::ReorderBufferFull { capacity: 1 })
    );
}

#[test]
fn spp_encoding_decoding_and_continue_alignment_are_accurate() {
    let Ok(spp) = SongPositionPointer::from_midi_bytes(0x10, 0x01) else {
        assert!(false);
        return;
    };
    assert_eq!(spp.midi_beats(), 144);
    assert_eq!(spp.to_midi_bytes(), (0x10, 0x01));
    assert_eq!(spp.to_clock_pulses(), 864);
    assert!((spp.to_quarter_notes() - 36.0).abs() < 1e-9);
    assert_eq!(spp.bar_beat_sixteenth(4), (10, 1, 1));

    let bad_spp = SongPositionPointer::from_midi_bytes(0x80, 0x00);
    assert!(matches!(
        bad_spp,
        Err(MidiClockSpecError::InvalidSppDataByte {
            lsb: 0x80,
            msb: 0x00
        })
    ));

    let mut aligner = SppContinueAligner::new(4);
    let plan_res = aligner.on_song_position_pointer(spp, 120.0, 48_000.0, 192.0);
    assert!(plan_res.is_ok());
    if let Ok(plan) = plan_res {
        assert_eq!(plan.target_pulse_position, 864);
        assert!((plan.target_audio_sample - 864_000.0).abs() < 1e-3);
        assert!((plan.compensated_start_sample - 864_192.0).abs() < 1e-3);
    }

    let cont = aligner.on_continue();
    assert_eq!(
        cont,
        Ok(TransportSyncState::PendingContinue {
            target_spp_beats: 144
        })
    );

    let (state1, pos1) = aligner.on_clock_pulse(false);
    assert_eq!(state1, TransportSyncState::Running);
    assert_eq!(pos1, 864);

    let (state2, pos2) = aligner.on_clock_pulse(false);
    assert_eq!(state2, TransportSyncState::Running);
    assert_eq!(pos2, 865);

    assert_eq!(aligner.on_stop(), TransportSyncState::Stopped);
}

#[test]
fn engine_end_to_end_spp_continue_lock_watchdog_loss_and_recovery() {
    let config = MidiClockCompensatorConfig {
        pll: MidiClockPllConfig {
            lock_confirm_pulses: 6,
            ..MidiClockPllConfig::default()
        },
        alarm: LockAlarmConfig {
            clock_timeout_ms: 150.0,
            ..LockAlarmConfig::default()
        },
        ..MidiClockCompensatorConfig::default()
    };
    let Ok(mut engine) = MidiClockCompensatorEngine::new(config, build_default_anchor()) else {
        assert!(false);
        return;
    };

    let Ok(spp) = SongPositionPointer::from_midi_beats(32) else {
        assert!(false);
        return;
    };
    assert!(
        engine
            .ingest_midi_event(
                TimestampedMidiEvent {
                    arrival_ns: 1_000_000,
                    payload: MidiEventPayload::SongPositionPointer(spp),
                },
                0,
            )
            .is_ok()
    );
    assert!(
        engine
            .ingest_midi_event(
                TimestampedMidiEvent {
                    arrival_ns: 2_000_000,
                    payload: MidiEventPayload::Continue,
                },
                0,
            )
            .is_ok()
    );

    let period_ns = bpm_to_pulse_period_ns(120.0) as u64;
    let mut ts = 10_000_000_u64;
    for _ in 0..10 {
        assert!(
            engine
                .ingest_midi_event(
                    TimestampedMidiEvent {
                        arrival_ns: ts,
                        payload: MidiEventPayload::TimingClock,
                    },
                    0,
                )
                .is_ok()
        );
        ts += period_ns;
    }

    let snap_locked = engine.diagnostic_snapshot();
    assert_eq!(snap_locked.lock_state, PllLockState::Locked);
    assert_eq!(snap_locked.transport_state, TransportSyncState::Running);
    assert_eq!(snap_locked.current_pulse_position, 32 * 6 + 9);
    assert!(snap_locked.active_alarms.is_empty());

    let lost_state = engine.poll_watchdog(ts + 300_000_000);
    assert_eq!(lost_state, PllLockState::Lost);
    let snap_lost = engine.diagnostic_snapshot();
    assert!(
        snap_lost
            .active_alarms
            .contains(&AlarmKind::ClockTimeoutLoss)
    );
    let history = engine.alarm_history();
    assert!(
        history
            .iter()
            .any(|a| a.kind == AlarmKind::ClockTimeoutLoss && a.severity == AlarmSeverity::Critical)
    );

    let drained = engine.drain_audio_block(0, 48_000);
    assert!(drained.is_ok());
    if let Ok(events) = drained {
        assert!(events.len() >= 10);
    }
}

#[test]
fn validation_and_error_messages_are_simplified_chinese() {
    let bad_rate = MidiClockSpecError::InvalidSampleRate {
        sample_rate_hz: -1.0,
    };
    let msg_rate = bad_rate.to_string();
    assert!(msg_rate.contains("采样率"));

    let bad_status = MidiClockCompensatorEngine::parse_realtime_status_byte(0xFF);
    assert!(bad_status.is_err());
    if let Err(err) = bad_status {
        assert!(err.to_string().contains("实时时钟状态字节"));
    }

    let bad_cfg = MidiClockPllConfig {
        min_bpm: 200.0,
        max_bpm: 100.0,
        ..MidiClockPllConfig::default()
    };
    let res = SecondOrderMidiClockPll::new(bad_cfg);
    assert!(res.is_err());
    if let Err(err) = res {
        assert!(err.to_string().contains("速度范围"));
    }
}
