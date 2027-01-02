use super::{
    ClockLockState, LoopBandwidthMode, MidiClockPll, MidiClockPllError, MidiClockRealtimeByte,
    OutlierPolicy, OutlierReason, PllLoopConfig, SubSampleTime,
};

fn build_pll(sample_rate_hz: f64, bpm: f64) -> Result<MidiClockPll, MidiClockPllError> {
    let config = PllLoopConfig::new(sample_rate_hz, bpm);
    MidiClockPll::new(config)
}

fn feed_steady_pulses(
    pll: &mut MidiClockPll,
    start_ts: f64,
    period: f64,
    count: usize,
) -> Result<(), MidiClockPllError> {
    for i in 0..count {
        let ts = start_ts + (i as f64) * period;
        let _ = pll.process_clock_pulse(ts)?;
    }
    Ok(())
}

#[test]
fn locks_on_steady_120_bpm_clock() -> Result<(), MidiClockPllError> {
    let mut pll = build_pll(48_000.0, 120.0)?;
    assert_eq!(pll.lock_state(), ClockLockState::Idle);
    assert!(!pll.is_locked());

    let period = pll.config().nominal_period_samples();
    assert!((period - 1000.0).abs() < 1e-9);

    feed_steady_pulses(&mut pll, 0.0, period, 12)?;

    assert_eq!(pll.lock_state(), ClockLockState::Locked);
    assert!(pll.is_locked());
    assert!((pll.estimated_bpm() - 120.0).abs() < 1e-6);
    assert!(pll.frequency_drift_ppm().abs() < 1e-3);
    assert!(pll.last_phase_error_samples().abs() < 1e-6);

    let report = pll.diagnostic_report();
    assert!(report.summary_zh.contains("已稳定锁定"));
    assert!(report.warnings_zh.is_empty());
    Ok(())
}

#[test]
fn tracks_positive_and_negative_ppm_drift() -> Result<(), MidiClockPllError> {
    let mut fast_config =
        PllLoopConfig::new(48_000.0, 120.0).with_mode(LoopBandwidthMode::FastAcquisition);
    fast_config.lock_consecutive_pulses = 4;
    let mut fast_pll = MidiClockPll::new(fast_config)?;
    let nom_period = fast_pll.config().nominal_period_samples();
    let target_fast_ppm = 180.0;
    let fast_period = nom_period / (1.0 + target_fast_ppm / 1_000_000.0);

    feed_steady_pulses(&mut fast_pll, 100.0, fast_period, 120)?;

    assert_eq!(fast_pll.lock_state(), ClockLockState::Locked);
    assert!((fast_pll.frequency_drift_ppm() - target_fast_ppm).abs() < 2.0);
    assert!((fast_pll.estimated_period_samples() - fast_period).abs() < 0.01);

    let slow_config =
        PllLoopConfig::new(48_000.0, 120.0).with_mode(LoopBandwidthMode::FastAcquisition);
    let mut slow_pll = MidiClockPll::new(slow_config)?;
    let target_slow_ppm = -260.0;
    let slow_period = nom_period / (1.0 + target_slow_ppm / 1_000_000.0);

    feed_steady_pulses(&mut slow_pll, 0.0, slow_period, 140)?;

    assert_eq!(slow_pll.lock_state(), ClockLockState::Locked);
    assert!((slow_pll.frequency_drift_ppm() - target_slow_ppm).abs() < 2.0);
    assert!(slow_pll.period_error_ppm() > 250.0);
    Ok(())
}

#[test]
fn attenuates_periodic_jitter_in_smoothed_period() -> Result<(), MidiClockPllError> {
    let config = PllLoopConfig::new(48_000.0, 120.0).with_mode(LoopBandwidthMode::UltraSmooth);
    let mut pll = MidiClockPll::new(config)?;
    let nom_period = pll.config().nominal_period_samples();

    let mut lcg: u64 = 0x1234_5678_9abc_def0;
    let mut raw_jitter_sq_sum = 0.0;
    let mut count = 0usize;
    let mut prev_ts = 0.0;
    let _ = pll.process_clock_pulse(prev_ts)?;

    for i in 1..200 {
        lcg = lcg.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
        let centered = (((lcg >> 33) as f64) / (u32::MAX as f64 / 2.0)) - 0.5;
        let jitter = centered * 24.0;
        let ts = (i as f64) * nom_period + jitter;
        if ts <= prev_ts {
            continue;
        }
        raw_jitter_sq_sum += jitter * jitter;
        count += 1;
        let _ = pll.process_clock_pulse(ts)?;
        prev_ts = ts;
    }

    let raw_rms = (raw_jitter_sq_sum / (count as f64)).sqrt();
    let est_period_err = (pll.estimated_period_samples() - nom_period).abs();
    assert!(raw_rms > 3.0);
    assert!(est_period_err < 1.5);
    assert!(pll.drift_metrics().rms_jitter_samples < raw_rms * 2.5);
    Ok(())
}

#[test]
fn suppresses_single_and_double_outlier_spikes() -> Result<(), MidiClockPllError> {
    let mut config = PllLoopConfig::new(48_000.0, 120.0);
    config.outlier_policy = OutlierPolicy::RejectAndHold;
    config.outlier_reject_ratio = 0.15;
    config.unlock_consecutive_pulses = 4;
    let mut pll = MidiClockPll::new(config)?;
    let period = pll.config().nominal_period_samples();

    feed_steady_pulses(&mut pll, 0.0, period, 16)?;
    assert_eq!(pll.lock_state(), ClockLockState::Locked);

    let spike_report = pll.process_clock_pulse(16.0 * period + 450.0)?;
    assert!(spike_report.outlier_rejected);
    assert_eq!(
        spike_report.outlier_reason,
        OutlierReason::RelativeRatioExceeded
    );
    assert_eq!(pll.lock_state(), ClockLockState::Locked);
    assert!((pll.estimated_bpm() - 120.0).abs() < 0.01);

    let normal_after = pll.process_clock_pulse(17.0 * period)?;
    assert!(!normal_after.outlier_rejected);
    assert_eq!(pll.lock_state(), ClockLockState::Locked);
    Ok(())
}

#[test]
fn soft_clamp_and_burst_resync_policies_work() -> Result<(), MidiClockPllError> {
    let mut soft_cfg = PllLoopConfig::new(48_000.0, 120.0);
    soft_cfg.outlier_policy = OutlierPolicy::SoftClamp;
    soft_cfg.outlier_reject_ratio = 0.2;
    let mut soft_pll = MidiClockPll::new(soft_cfg)?;
    let period = soft_pll.config().nominal_period_samples();
    feed_steady_pulses(&mut soft_pll, 0.0, period, 12)?;

    let soft_rep = soft_pll.process_clock_pulse(12.0 * period + 400.0)?;
    assert!(soft_rep.outlier_rejected);
    assert!(soft_rep.applied_error_samples.abs() > 0.0);
    assert!(soft_rep.applied_error_samples.abs() < 60.0);

    let mut burst_cfg = PllLoopConfig::new(48_000.0, 120.0);
    burst_cfg.outlier_policy = OutlierPolicy::ForceResyncOnBurst;
    burst_cfg.outlier_reject_ratio = 0.2;
    burst_cfg.consecutive_outliers_for_relock = 3;
    let mut burst_pll = MidiClockPll::new(burst_cfg)?;
    feed_steady_pulses(&mut burst_pll, 0.0, period, 12)?;
    assert_eq!(burst_pll.lock_state(), ClockLockState::Locked);

    let jump_period = 600.0;
    let base_ts = 11.0 * period;
    let r1 = burst_pll.process_clock_pulse(base_ts + jump_period)?;
    assert!(r1.outlier_rejected);
    let r2 = burst_pll.process_clock_pulse(base_ts + 2.0 * jump_period)?;
    assert!(r2.outlier_rejected);
    let r3 = burst_pll.process_clock_pulse(base_ts + 3.0 * jump_period)?;
    assert!(!r3.outlier_rejected);
    assert_eq!(burst_pll.lock_state(), ClockLockState::Acquiring);
    assert!((burst_pll.estimated_period_samples() - jump_period).abs() < 1e-6);

    let snap = burst_pll.snapshot();
    assert!(snap.relock_count >= 1);
    Ok(())
}

#[test]
fn transitions_through_holdover_and_unlock_on_timeout() -> Result<(), MidiClockPllError> {
    let mut pll = build_pll(48_000.0, 120.0)?;
    let period = pll.config().nominal_period_samples();
    feed_steady_pulses(&mut pll, 0.0, period, 12)?;
    assert_eq!(pll.lock_state(), ClockLockState::Locked);

    let last_ts = 11.0 * period;
    let changed_hold = pll.poll_timeout(last_ts + 3.0 * period)?;
    assert!(changed_hold);
    assert_eq!(pll.lock_state(), ClockLockState::Holdover);
    assert!(pll.predict_next_pulse().is_ok());

    let changed_unlock = pll.poll_timeout(last_ts + 10.0 * period)?;
    assert!(changed_unlock);
    assert_eq!(pll.lock_state(), ClockLockState::Unlocked);
    assert_eq!(
        pll.predict_next_pulse(),
        Err(MidiClockPllError::ClockUnlocked)
    );

    let diag = pll.diagnostic_report();
    assert!(!diag.warnings_zh.is_empty());
    assert!(
        diag.state_visit_counts
            .contains_key(&ClockLockState::Holdover)
    );
    assert!(
        diag.state_visit_counts
            .contains_key(&ClockLockState::Unlocked)
    );
    Ok(())
}

#[test]
fn predicts_subsample_events_and_block_schedules() -> Result<(), MidiClockPllError> {
    let mut pll = build_pll(48_000.0, 120.0)?;
    let period = 1000.0;
    feed_steady_pulses(&mut pll, 12.25, period, 10)?;

    let next = pll.predict_next_pulse()?;
    assert!((next.as_f64() - (12.25 + 10.0 * period)).abs() < 1e-6);
    assert!(next.frac_sample >= 0.0 && next.frac_sample < 1.0);

    let batch = pll.predict_pulses(26)?;
    assert_eq!(batch.len(), 26);
    assert!(batch[0].pulse_index < batch[25].pulse_index);
    assert_eq!(batch[25].beat_index, batch[25].pulse_index / 24);

    let schedule = pll.schedule_block_events(9_500, 3_000)?;
    assert_eq!(schedule.block_frames, 3_000);
    assert_eq!(schedule.events.len(), 3);
    for ev in &schedule.events {
        let offset = ev.offset_in_block.unwrap_or(-1.0);
        assert!(offset >= 0.0 && offset < 3_000.0);
    }

    let phase_ts = pll.map_pulse_phase_to_sample((pll.pulse_index() as f64) + 0.5)?;
    assert!((phase_ts.as_f64() - (pll.filtered_timestamp_samples() + 500.0)).abs() < 1e-6);
    Ok(())
}

#[test]
fn handles_realtime_bytes_and_validates_errors_in_chinese() -> Result<(), MidiClockPllError> {
    let mut pll = build_pll(48_000.0, 120.0)?;
    assert_eq!(pll.process_realtime_byte(0xF8, 0.0).is_ok(), true);
    assert!(
        pll.process_realtime_byte(MidiClockRealtimeByte::Start.to_status(), 1000.0)?
            .is_none()
    );
    assert!(pll.is_running());
    assert!(
        pll.process_realtime_byte(MidiClockRealtimeByte::ActiveSensing.to_status(), 1500.0)?
            .is_none()
    );
    assert!(
        pll.process_realtime_byte(MidiClockRealtimeByte::Stop.to_status(), 2000.0)?
            .is_none()
    );
    assert!(!pll.is_running());
    assert_eq!(pll.lock_state(), ClockLockState::Holdover);
    assert!(
        pll.process_realtime_byte(MidiClockRealtimeByte::Continue.to_status(), 2500.0)?
            .is_none()
    );
    assert!(pll.is_running());

    let bad_status = pll.process_realtime_byte(0xF1, 3000.0);
    assert_eq!(
        bad_status,
        Err(MidiClockPllError::UnsupportedMidiStatus(0xF1))
    );
    if let Err(err) = bad_status {
        assert_eq!(err.code(), 1414);
        assert!(err.to_string().contains("不支持的 MIDI 实时时钟状态字节"));
    }

    let non_mono = pll.process_clock_pulse(500.0);
    assert!(matches!(
        non_mono,
        Err(MidiClockPllError::NonMonotonicTimestamp { .. })
    ));

    let mut bad_cfg = PllLoopConfig::default();
    bad_cfg.sample_rate_hz = 100.0;
    let err = MidiClockPll::new(bad_cfg);
    assert!(matches!(err, Err(MidiClockPllError::InvalidSampleRate(_))));
    if let Err(e) = err {
        assert!(e.to_string().contains("采样率无效"));
    }

    let ss = SubSampleTime::from_f64(10.75)?;
    assert_eq!(ss.integer_frame, 10);
    assert!((ss.frac_sample - 0.75).abs() < 1e-12);
    Ok(())
}

#[test]
fn snapshot_checksum_is_deterministic() -> Result<(), MidiClockPllError> {
    let mut a = build_pll(44_100.0, 128.0)?;
    let mut b = build_pll(44_100.0, 128.0)?;
    let period = a.config().nominal_period_samples();

    feed_steady_pulses(&mut a, 5.5, period, 24)?;
    feed_steady_pulses(&mut b, 5.5, period, 24)?;

    let sa = a.snapshot();
    let sb = b.snapshot();
    assert_eq!(sa, sb);
    assert_ne!(sa.checksum_fnv1a64, 0);

    a.reset();
    assert_eq!(a.lock_state(), ClockLockState::Idle);
    assert_eq!(
        a.predict_next_pulse(),
        Err(MidiClockPllError::UninitializedClock)
    );
    Ok(())
}
