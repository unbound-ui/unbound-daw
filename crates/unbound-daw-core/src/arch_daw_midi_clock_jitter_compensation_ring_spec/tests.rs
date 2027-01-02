use super::*;

#[test]
fn config_default_validation_passes() {
    let cfg = RingCompensationConfig::midi_24_ppqn();
    assert_eq!(cfg.ppqn, 24);
    assert_eq!(cfg.window_capacity, 24);
    assert!(cfg.validate().is_ok());
}

#[test]
fn config_invalid_values_return_chinese_errors() {
    let mut cfg = RingCompensationConfig::default();
    cfg.window_capacity = 2;
    let err = cfg.validate().err();
    assert!(err.is_some());
    if let Some(e) = err {
        assert!(e.to_string().contains("环形窗口容量"));
    }

    let mut cfg_zero = RingCompensationConfig::default();
    cfg_zero.ppqn = 0;
    let err_zero = cfg_zero.validate().err();
    assert_eq!(err_zero, Some(ClockJitterError::ZeroPpqn));
    if let Some(e) = err_zero {
        assert!(e.to_string().contains("脉冲数"));
    }

    let mut cfg_trim = RingCompensationConfig::default();
    cfg_trim.window_capacity = 8;
    cfg_trim.outlier_trim_count = 4;
    assert!(cfg_trim.validate().is_err());

    let mut cfg_ratio = RingCompensationConfig::default();
    cfg_ratio.jump_spike_ratio = 0.9;
    assert!(cfg_ratio.validate().is_err());
}

#[test]
fn bpm_and_interval_conversion_roundtrip() {
    let interval = bpm_to_interval_us(120.0, 24);
    assert!(interval.is_ok());
    let iv = interval.unwrap_or(0.0);
    assert!((iv - 20_833.333_333_3).abs() < 0.01);

    let bpm = interval_us_to_bpm(iv, 24).unwrap_or(0.0);
    assert!((bpm - 120.0).abs() < 0.001);

    let samples = interval_us_to_samples(iv, 48_000.0).unwrap_or(0.0);
    assert!((samples - 1_000.0).abs() < 0.01);
}

#[test]
fn ring_window_wraparound_and_trimmed_stats() -> Result<(), ClockJitterError> {
    let mut ring = ClockIntervalRing::new(5)?;
    assert!(ring.is_empty());
    assert!(ring.median_interval_us().is_err());

    let values = [20_000.0, 20_100.0, 19_900.0, 50_000.0, 20_050.0, 20_020.0];
    for (idx, val) in values.iter().enumerate() {
        ring.push(ClockSample {
            seq: idx as u64 + 1,
            timestamp_us: (idx as u64 + 1) * 20_000,
            raw_interval_us: *val,
            accepted_interval_us: *val,
            phase_error_pulses: 0.0,
            anomaly: AnomalyKind::None,
        });
    }

    assert!(ring.is_full());
    assert_eq!(ring.len(), 5);
    let ordered = ring.chronological();
    assert_eq!(ordered.first().map(|s| s.seq), Some(2));
    assert_eq!(ordered.last().map(|s| s.seq), Some(6));

    let median = ring.median_interval_us()?;
    assert!((median - 20_050.0).abs() < 0.01);

    let trimmed = ring.trimmed_mean_interval_us(1)?;
    assert!((trimmed - 20_056.666_666).abs() < 0.1);

    let (min_v, max_v) = ring.min_max_interval_us()?;
    assert!((min_v - 19_900.0).abs() < 0.01);
    assert!((max_v - 50_000.0).abs() < 0.01);

    let p50 = ring.percentile_us(0.5)?;
    assert!((p50 - median).abs() < 0.01);

    let std_dev = ring.jitter_std_dev_us()?;
    assert!(std_dev > 1000.0);
    Ok(())
}

#[test]
fn stable_120_bpm_clock_achieves_lock_and_tracks_quarter_notes() -> Result<(), ClockJitterError> {
    let cfg = RingCompensationConfig::midi_24_ppqn();
    let mut comp = MidiClockJitterCompensator::new(cfg)?;
    comp.register_source("usb-synth-a")?;
    assert_eq!(comp.active_source(), Some("usb-synth-a"));

    let mut ts = 1_000_000u64;
    let start_snap = comp.process_message("usb-synth-a", ClockRealtimeMessage::Start, 1, ts)?;
    assert_eq!(start_snap.lock_state, LockState::Acquiring);
    assert_eq!(start_snap.pulse_position, 0);

    let mut last_snap = start_snap;
    for i in 0..24u64 {
        ts += 20_833;
        last_snap =
            comp.process_message("usb-synth-a", ClockRealtimeMessage::TimingClock, 2 + i, ts)?;
    }

    assert_eq!(last_snap.lock_state, LockState::Locked);
    assert_eq!(last_snap.pulse_position, 24);
    assert_eq!(last_snap.quarter_note, 1);
    assert_eq!(last_snap.tick_in_quarter, 0);
    assert!((last_snap.smoothed_bpm - 120.0).abs() < 0.5);
    assert_eq!(last_snap.anomaly, AnomalyKind::None);
    Ok(())
}

#[test]
fn single_jitter_spike_is_held_and_phase_correction_is_clamped() -> Result<(), ClockJitterError> {
    let cfg = RingCompensationConfig::midi_24_ppqn();
    let mut comp = MidiClockJitterCompensator::new(cfg.clone())?;
    comp.register_source("din-in-1")?;

    let mut ts = 500_000u64;
    let mut seq = 1u64;
    for _ in 0..10 {
        ts += 20_833;
        comp.process_message("din-in-1", ClockRealtimeMessage::TimingClock, seq, ts)?;
        seq += 1;
    }

    ts += 45_000;
    let spike_snap =
        comp.process_message("din-in-1", ClockRealtimeMessage::TimingClock, seq, ts)?;
    assert_eq!(spike_snap.anomaly, AnomalyKind::SpikeDelay);
    assert_eq!(spike_snap.lock_state, LockState::Holdover);
    assert!(matches!(
        spike_snap.decision,
        JumpProtectionDecision::HoldLast { .. }
    ));
    assert!(spike_snap.applied_phase_correction_pulses.abs() <= cfg.max_phase_step_pulses + 1e-9);
    assert!((spike_snap.smoothed_bpm - 120.0).abs() < 2.0);
    Ok(())
}

#[test]
fn consecutive_anomalies_trigger_resync_and_gap_dropout_resyncs() -> Result<(), ClockJitterError> {
    let mut cfg = RingCompensationConfig::midi_24_ppqn();
    cfg.consecutive_anomalies_to_resync = 3;
    let mut comp = MidiClockJitterCompensator::new(cfg)?;
    comp.register_source("ext-drum")?;

    let mut ts = 0u64;
    let mut seq = 1u64;
    for _ in 0..8 {
        ts += 20_833;
        comp.process_message("ext-drum", ClockRealtimeMessage::TimingClock, seq, ts)?;
        seq += 1;
    }

    let mut saw_resync = false;
    for _ in 0..3 {
        ts += 45_000;
        let s = comp.process_message("ext-drum", ClockRealtimeMessage::TimingClock, seq, ts)?;
        if matches!(s.decision, JumpProtectionDecision::TriggerResync { .. }) {
            saw_resync = true;
            assert_eq!(s.lock_state, LockState::Resyncing);
        }
        seq += 1;
    }
    assert!(saw_resync);

    let diag = comp.source_diagnostics("ext-drum")?;
    assert_eq!(diag.total_resyncs, 1);
    assert!(diag.total_anomalies >= 3);
    Ok(())
}

#[test]
fn song_position_pointer_and_quarantine_behavior() -> Result<(), ClockJitterError> {
    let cfg = RingCompensationConfig::midi_24_ppqn();
    let mut comp = MidiClockJitterCompensator::new(cfg)?;
    comp.register_source("src-a")?;
    comp.register_source("src-b")?;
    assert!(comp.register_source("src-a").is_err());

    let spp_snap = comp.process_message(
        "src-a",
        ClockRealtimeMessage::SongPositionPointer(8),
        1,
        10_000,
    )?;
    assert_eq!(spp_snap.pulse_position, 48);
    assert_eq!(spp_snap.quarter_note, 2);
    assert_eq!(spp_snap.tick_in_quarter, 0);
    assert_eq!(spp_snap.lock_state, LockState::Resyncing);

    comp.quarantine_source("src-b")?;
    let blocked = comp.process_message("src-b", ClockRealtimeMessage::TimingClock, 1, 1_000);
    assert!(matches!(
        blocked,
        Err(ClockJitterError::SourceQuarantined { .. })
    ));

    let dup_seq = comp.process_message("src-a", ClockRealtimeMessage::TimingClock, 1, 20_000);
    assert!(matches!(
        dup_seq,
        Err(ClockJitterError::DuplicateMessageSequence { .. })
    ));

    let regress_ts = comp.process_message("src-a", ClockRealtimeMessage::TimingClock, 2, 5_000);
    assert!(matches!(
        regress_ts,
        Err(ClockJitterError::NonMonotonicTimestamp { .. })
    ));

    comp.release_source("src-b")?;
    comp.set_active_source("src-b")?;
    assert_eq!(comp.active_source(), Some("src-b"));

    let summary = comp.export_summary_table();
    assert_eq!(summary.len(), 2);
    assert!(summary.contains_key("src-a"));
    assert!(summary.contains_key("src-b"));
    Ok(())
}

#[test]
fn phase_smoother_converges_without_overshoot() {
    let cfg = RingCompensationConfig::midi_24_ppqn();
    let mut smoother = PhaseSmoother::new(20_833.0);
    smoother.reset(0, 20_833.0);

    let mut ts = 0u64;
    for step in 0..32u64 {
        let jitter = if step % 2 == 0 { 1_200i64 } else { -1_200i64 };
        let delta = (20_833i64 + jitter) as u64;
        ts += delta;
        let (_err, corr) = smoother.update(ts, delta as f64, 20_833.0, &cfg);
        assert!(corr.abs() <= cfg.max_phase_step_pulses + 1e-9);
    }

    assert!((smoother.smoothed_interval_us() - 20_833.0).abs() < 600.0);
    assert!(smoother.accumulated_phase_error_pulses().abs() < 0.25);
}
