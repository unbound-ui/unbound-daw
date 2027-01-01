use super::*;

fn default_pll() -> Result<MidiClockPll, MidiClockPllError> {
    MidiClockPll::new(MidiClockPllConfig::default())
}

#[test]
fn ppqn_and_conversion_roundtrip() -> Result<(), MidiClockPllError> {
    assert_eq!(midi_clock_ppqn(), 24);
    let period = bpm_to_pulse_period_us(120.0)?;
    assert!((period - 20_833.3333).abs() < 0.01);
    let bpm = pulse_period_us_to_bpm(period)?;
    assert!((bpm - 120.0).abs() < 0.001);
    assert_eq!(spp_to_pulses(16)?, 96);
    assert_eq!(pulses_to_spp(96), 16);
    assert_eq!(pulses_to_spp(u64::MAX), 16_383);
    assert!(spp_to_pulses(16_384).is_err());
    assert!(bpm_to_pulse_period_us(0.0).is_err());
    assert!(pulse_period_us_to_bpm(-1.0).is_err());
    assert!(validate_smoothed_bpm(125.0, 20.0, 300.0).is_ok());
    assert!(validate_smoothed_bpm(400.0, 20.0, 300.0).is_err());
    Ok(())
}

#[test]
fn config_validation_rejects_invalid_parameters() {
    let mut cfg = MidiClockPllConfig::default();
    assert!(cfg.validate().is_ok());

    cfg.min_bpm = 150.0;
    cfg.max_bpm = 100.0;
    assert!(matches!(
        cfg.validate(),
        Err(MidiClockPllError::InvalidBpmRange { .. })
    ));

    let mut cfg = MidiClockPllConfig::default();
    cfg.initial_bpm = 10.0;
    assert!(matches!(
        cfg.validate(),
        Err(MidiClockPllError::InvalidInitialBpm(_))
    ));

    let mut cfg = MidiClockPllConfig::default();
    cfg.proportional_gain = 0.0;
    assert!(matches!(
        cfg.validate(),
        Err(MidiClockPllError::InvalidGain(_))
    ));

    let mut cfg = MidiClockPllConfig::default();
    cfg.integral_gain = 1.5;
    assert!(matches!(
        cfg.validate(),
        Err(MidiClockPllError::InvalidGain(_))
    ));

    let mut cfg = MidiClockPllConfig::default();
    cfg.outlier_ratio_limit = 1.0;
    assert!(matches!(
        cfg.validate(),
        Err(MidiClockPllError::InvalidOutlierRatio(_))
    ));

    let mut cfg = MidiClockPllConfig::default();
    cfg.max_outlier_streak = 0;
    assert!(matches!(
        cfg.validate(),
        Err(MidiClockPllError::InvalidOutlierStreak)
    ));

    let mut cfg = MidiClockPllConfig::default();
    cfg.lock_error_ratio_limit = 0.0;
    assert!(matches!(
        cfg.validate(),
        Err(MidiClockPllError::InvalidLockThreshold(_))
    ));

    let mut cfg = MidiClockPllConfig::default();
    cfg.lock_stable_pulses = 0;
    assert!(matches!(
        cfg.validate(),
        Err(MidiClockPllError::InvalidLockStablePulses)
    ));

    let mut cfg = MidiClockPllConfig::default();
    cfg.max_flywheel_pulses = 0;
    assert!(matches!(
        cfg.validate(),
        Err(MidiClockPllError::InvalidMaxFlywheelPulses)
    ));

    let mut cfg = MidiClockPllConfig::default();
    cfg.timeout_us = 0;
    assert!(matches!(
        cfg.validate(),
        Err(MidiClockPllError::InvalidTimeoutUs(0))
    ));

    let mut cfg = MidiClockPllConfig::default();
    cfg.bpm_smoothing_alpha = 0.0;
    assert!(matches!(
        cfg.validate(),
        Err(MidiClockPllError::InvalidSmoothingAlpha(_))
    ));

    let mut cfg = MidiClockPllConfig::default();
    cfg.median_window_len = 2;
    assert!(matches!(
        cfg.validate(),
        Err(MidiClockPllError::InvalidMedianWindow(2))
    ));
}

#[test]
fn steady_clock_reaches_locked_state_and_tracks_bar_beat() -> Result<(), MidiClockPllError> {
    let mut pll = default_pll()?;
    assert_eq!(pll.config().initial_bpm, 120.0);
    let mut t = 1_000_000u64;
    let start_snap = pll.handle_command(MidiRealtimeCommand::Start, t)?;
    assert_eq!(start_snap.state, ClockLockState::Acquiring);
    assert!(start_snap.running);

    let step = 20_833u64;
    let mut last = start_snap;
    for _ in 0..24 {
        t += step;
        last = pll.handle_command(MidiRealtimeCommand::Clock, t)?;
        assert_eq!(last.last_disposition, ClockPulseDisposition::Accepted);
    }

    assert_eq!(last.state, ClockLockState::Locked);
    assert_eq!(last.pulse_count, 24);
    assert_eq!(last.bar_beat_position(), (1, 2, 0));
    assert!((last.smoothed_bpm - 120.0).abs() < 0.5);
    assert!(last.phase_error_us.abs() < 5.0);
    assert!(last.frequency_error_ratio.abs() < 0.01);
    assert_eq!(last.total_outliers_rejected, 0);
    assert_eq!(last.last_timestamp_us, Some(t));
    Ok(())
}

#[test]
fn outlier_jitter_is_rejected_without_corrupting_pll() -> Result<(), MidiClockPllError> {
    let mut pll = default_pll()?;
    let mut t = 100_000u64;
    let step = 20_833u64;
    let _ = pll.handle_command(MidiRealtimeCommand::Start, t)?;
    for _ in 0..10 {
        t += step;
        let _ = pll.process_clock_pulse(t)?;
    }
    let before = pll.snapshot();
    t += 40_000;
    let spike = pll.process_clock_pulse(t)?;
    assert_eq!(
        spike.last_disposition,
        ClockPulseDisposition::OutlierRejected
    );
    assert_eq!(spike.consecutive_outliers, 1);
    assert_eq!(spike.total_outliers_rejected, 1);
    assert!((spike.estimated_period_us - before.estimated_period_us).abs() < 0.001);
    assert!((spike.integrator_us - before.integrator_us).abs() < 0.001);
    Ok(())
}

#[test]
fn sustained_tempo_change_converges_after_outlier_streak() -> Result<(), MidiClockPllError> {
    let mut pll = default_pll()?;
    let mut t = 0u64;
    let _ = pll.handle_command(MidiRealtimeCommand::Start, t)?;
    for _ in 0..8 {
        t += 20_833;
        let _ = pll.process_clock_pulse(t)?;
    }

    let step_220 = 11_364u64;
    let mut snap = pll.snapshot();
    for _ in 0..24 {
        t += step_220;
        snap = pll.process_clock_pulse(t)?;
    }
    assert!((snap.smoothed_bpm - 220.0).abs() < 2.0);
    assert_eq!(snap.state, ClockLockState::Locked);
    Ok(())
}

#[test]
fn flywheel_maintains_pulses_then_reports_lost_on_limit_and_timeout()
-> Result<(), MidiClockPllError> {
    let mut cfg = MidiClockPllConfig::default();
    cfg.max_flywheel_pulses = 3;
    cfg.timeout_us = 200_000;
    let mut pll = MidiClockPll::new(cfg)?;
    let mut t = 50_000u64;
    let _ = pll.handle_command(MidiRealtimeCommand::Start, t)?;
    for _ in 0..8 {
        t += 20_833;
        let _ = pll.process_clock_pulse(t)?;
    }
    assert_eq!(pll.snapshot().state, ClockLockState::Locked);

    let fw = pll.poll_flywheel(t + 65_000)?;
    assert_eq!(fw.len(), 3);
    assert_eq!(fw[0].state, ClockLockState::Flywheel);
    assert_eq!(fw[2].flywheel_pulses_emitted, 3);

    let lost = pll.poll_flywheel(t + 90_000)?;
    assert_eq!(lost.len(), 1);
    assert_eq!(lost[0].state, ClockLockState::Lost);

    let _ = pll.handle_command(MidiRealtimeCommand::Start, t + 100_000)?;
    let timeout_lost = pll.poll_flywheel(t + 350_000)?;
    assert_eq!(timeout_lost.len(), 1);
    assert_eq!(timeout_lost[0].state, ClockLockState::Lost);
    Ok(())
}

#[test]
fn stop_continue_spp_and_reset_semantics() -> Result<(), MidiClockPllError> {
    let mut pll = default_pll()?;
    let stopped = pll.process_clock_pulse(1_000)?;
    assert_eq!(
        stopped.last_disposition,
        ClockPulseDisposition::IgnoredStopped
    );
    assert_eq!(stopped.pulse_count, 0);

    let spp_snap = pll.handle_command(MidiRealtimeCommand::SongPositionPointer(8), 2_000)?;
    assert_eq!(spp_snap.pulse_count, 48);
    assert_eq!(spp_snap.spp_sixteenths, 8);
    assert_eq!(spp_snap.bar_beat_position(), (1, 3, 0));

    let cont = pll.handle_command(MidiRealtimeCommand::Continue, 3_000)?;
    assert!(cont.running);
    assert_eq!(cont.pulse_count, 48);

    let next = pll.process_clock_pulse(23_833)?;
    assert_eq!(next.pulse_count, 49);

    let stop = pll.handle_command(MidiRealtimeCommand::Stop, 24_000)?;
    assert!(!stop.running);
    assert_eq!(stop.state, ClockLockState::Unlocked);

    let err_non_mono = pll.process_clock_pulse(20_000);
    assert!(matches!(
        err_non_mono,
        Err(MidiClockPllError::NonMonotonicTimestamp { .. })
    ));

    pll.reset();
    let reset_snap = pll.snapshot();
    assert_eq!(reset_snap.pulse_count, 0);
    assert!(!reset_snap.running);
    assert_eq!(reset_snap.state, ClockLockState::Unlocked);
    Ok(())
}

#[test]
fn median_and_error_display_are_chinese() {
    assert_eq!(compute_median(&[]), None);
    assert_eq!(compute_median(&[3.0, 1.0, 2.0]), Some(2.0));
    assert_eq!(compute_median(&[4.0, 1.0, 3.0, 2.0]), Some(2.5));

    let msg = MidiClockPllError::NonMonotonicTimestamp {
        current_us: 10,
        previous_us: 20,
    }
    .to_string();
    assert!(msg.contains("时间戳非单调递增"));

    let zero_delta = MidiClockPllError::InvalidPulseIntervalUs(0).to_string();
    assert!(zero_delta.contains("脉冲间隔无效"));
}
