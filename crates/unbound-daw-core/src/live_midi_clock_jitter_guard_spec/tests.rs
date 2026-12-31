use super::{
    ClockGuardConfig, ClockJitterGuardError, ClockLockState, ClockPulseKind, DegradationAction,
    MidiClockJitterGuard, bpm_to_tick_period_us, compute_damped_gains, tick_period_us_to_bpm,
};

fn is_simplified_chinese_error(err: &ClockJitterGuardError) -> bool {
    let msg = err.to_string();
    !msg.is_empty() && msg.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c))
}

#[test]
fn bpm_and_period_round_trip() -> Result<(), ClockJitterGuardError> {
    let period_120 = bpm_to_tick_period_us(120.0)?;
    assert!((period_120 - 20_833.333_333_333_332).abs() < 1e-6);
    let bpm_back = tick_period_us_to_bpm(period_120)?;
    assert!((bpm_back - 120.0).abs() < 1e-9);

    let err_zero = bpm_to_tick_period_us(0.0);
    assert!(matches!(
        err_zero,
        Err(ref e) if is_simplified_chinese_error(e)
    ));
    let err_nan = tick_period_us_to_bpm(f64::NAN);
    assert!(matches!(
        err_nan,
        Err(ClockJitterGuardError::NonFiniteInput { field: "period_us" })
    ));
    Ok(())
}

#[test]
fn config_validation_rejects_invalid_bounds() {
    let mut cfg = ClockGuardConfig::default();
    cfg.min_bpm = 180.0;
    cfg.max_bpm = 120.0;
    let err = MidiClockJitterGuard::new(cfg);
    assert!(matches!(
        err,
        Err(ref e) if is_simplified_chinese_error(e)
    ));

    let mut cfg_kp = ClockGuardConfig::default();
    cfg_kp.kp = 1.5;
    assert!(matches!(
        cfg_kp.validate(),
        Err(ClockJitterGuardError::OutOfRange { field: "kp", .. })
    ));

    let mut cfg_inf = ClockGuardConfig::default();
    cfg_inf.unlock_timeout_us = f64::INFINITY;
    assert!(matches!(
        cfg_inf.validate(),
        Err(ClockJitterGuardError::NonFiniteInput {
            field: "unlock_timeout_us"
        })
    ));
}

#[test]
fn pll_locks_on_steady_clock_and_filters_small_jitter() -> Result<(), ClockJitterGuardError> {
    let mut guard = MidiClockJitterGuard::from_default()?;
    let period = bpm_to_tick_period_us(120.0)?;
    let mut t = 0.0;
    let mut last_report = guard.ingest_clock_tick(t)?;
    assert_eq!(last_report.state, ClockLockState::Acquiring);
    assert_eq!(
        last_report.action,
        DegradationAction::ReacquireExternalClock
    );

    for i in 1..=20_u32 {
        let jitter = if i % 2 == 0 { 45.0 } else { -45.0 };
        t += period + jitter;
        last_report = guard.ingest_clock_tick(t)?;
    }

    assert_eq!(guard.state(), ClockLockState::Locked);
    assert_eq!(last_report.action, DegradationAction::TrackExternalPll);
    assert!((guard.estimated_bpm() - 120.0).abs() < 0.05);
    assert!(last_report.jitter_rms_us < 100.0);
    assert!(last_report.pll_correction_ppm.abs() < 1.0);
    assert!(last_report.lock_transitions >= 1);

    let telemetry = guard.telemetry()?;
    assert_eq!(telemetry.state, ClockLockState::Locked);
    assert_eq!(telemetry.sample_count, 20);
    assert_eq!(telemetry.total_pulses, 21);
    assert_eq!(telemetry.total_dropped_frames, 0);
    assert_eq!(telemetry.total_unlock_events, 0);
    assert!(telemetry.jitter_peak_us >= telemetry.jitter_rms_us);
    assert!((telemetry.estimated_bpm - 120.0).abs() < 0.05);
    Ok(())
}

#[test]
fn damping_ratio_reduces_loop_gain_smoothly() {
    let (kp_light, ki_light) = compute_damped_gains(0.35, 0.04, 0.5);
    let (kp_heavy, ki_heavy) = compute_damped_gains(0.35, 0.04, 1.4);
    assert!(kp_heavy < kp_light);
    assert!(ki_heavy < ki_light);
}

#[test]
fn frame_drop_triggers_holdover_then_degrades_to_free_run() -> Result<(), ClockJitterGuardError> {
    let mut cfg = ClockGuardConfig::default();
    cfg.lock_confirm_ticks = 4;
    cfg.max_hold_drops = 3;
    cfg.unlock_cooldown_ticks = 4;
    let mut guard = MidiClockJitterGuard::new(cfg)?;
    let period = bpm_to_tick_period_us(120.0)?;
    let mut t = 0.0;
    let _ = guard.ingest_clock_tick(t)?;
    for _ in 0..5 {
        t += period;
        let _ = guard.ingest_clock_tick(t)?;
    }
    assert_eq!(guard.state(), ClockLockState::Locked);

    t += period * 2.0;
    let hold_report = guard.ingest_clock_tick(t)?;
    assert_eq!(hold_report.state, ClockLockState::Holdover);
    assert_eq!(hold_report.action, DegradationAction::ExtrapolateLastPeriod);
    assert_eq!(hold_report.consecutive_drops, 1);
    assert_eq!(hold_report.total_dropped_frames, 1);

    t += period * 4.0;
    let unlock_report = guard.ingest_clock_tick(t)?;
    assert_eq!(unlock_report.state, ClockLockState::DegradedFreeRun);
    assert_eq!(
        unlock_report.action,
        DegradationAction::FallbackInternalClock
    );
    assert!(unlock_report.consecutive_drops > cfg.max_hold_drops);

    let telemetry = guard.telemetry()?;
    assert_eq!(telemetry.total_unlock_events, 1);
    Ok(())
}

#[test]
fn watchdog_timeout_forces_degraded_free_run_and_recovers() -> Result<(), ClockJitterGuardError> {
    let mut cfg = ClockGuardConfig::default();
    cfg.lock_confirm_ticks = 3;
    cfg.unlock_timeout_us = 100_000.0;
    cfg.unlock_cooldown_ticks = 2;
    let mut guard = MidiClockJitterGuard::new(cfg)?;
    let period = bpm_to_tick_period_us(120.0)?;
    let mut t = 0.0;
    let _ = guard.ingest_clock_tick(t)?;
    for _ in 0..4 {
        t += period;
        let _ = guard.ingest_clock_tick(t)?;
    }
    assert_eq!(guard.state(), ClockLockState::Locked);

    let hold = guard.advance_watchdog(t + period * 1.8)?;
    assert_eq!(hold.state, ClockLockState::Holdover);

    let degraded = guard.advance_watchdog(t + 120_000.0)?;
    assert_eq!(degraded.state, ClockLockState::DegradedFreeRun);
    assert_eq!(degraded.action, DegradationAction::FallbackInternalClock);

    guard.reset_transport(130.0)?;
    assert_eq!(guard.state(), ClockLockState::Acquiring);
    assert!((guard.estimated_bpm() - 130.0).abs() < 1e-6);
    assert!(matches!(
        guard.telemetry(),
        Err(ClockJitterGuardError::EmptyTelemetryWindow)
    ));
    Ok(())
}

#[test]
fn control_pulses_and_monotonic_timestamp_guard() -> Result<(), ClockJitterGuardError> {
    let mut guard = MidiClockJitterGuard::from_default()?;
    let start_report = guard.handle_control_pulse(ClockPulseKind::Start, 1_000.0)?;
    assert_eq!(start_report.state, ClockLockState::Acquiring);

    let non_mono = guard.ingest_clock_tick(999.0);
    assert!(matches!(
        non_mono,
        Err(ref e) if is_simplified_chinese_error(e)
    ));

    let stop_report = guard.handle_control_pulse(ClockPulseKind::Stop, 5_000.0)?;
    assert_eq!(stop_report.action, DegradationAction::ExtrapolateLastPeriod);

    let cont_report = guard.handle_control_pulse(ClockPulseKind::Continue, 10_000.0)?;
    assert_eq!(cont_report.state, ClockLockState::Acquiring);

    let tick_report = guard.handle_control_pulse(ClockPulseKind::TimingClock, 30_833.333)?;
    assert_eq!(tick_report.total_pulses, 1);
    assert!(tick_report.filtered_period_us > 0.0);
    assert!(tick_report.phase_error_us.is_finite());
    Ok(())
}
