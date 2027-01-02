use super::*;

fn sample_clock(source_id: u32, name: &str, supports_rate_lock: bool) -> ClockSourceInfo {
    ClockSourceInfo {
        source_id,
        name: name.to_string(),
        kind: ClockSourceKind::ExternalWordClock,
        supports_rate_lock,
    }
}

fn default_anti_pop() -> Result<AntiPopConfig, CoreAudioRateLockError> {
    AntiPopConfig::new(2, 5, 2, AntiPopCurve::CosineHalf)
}

#[test]
fn negotiate_exact_match_succeeds() -> Result<(), CoreAudioRateLockError> {
    let ranges = vec![
        SampleRateRange::Discrete(44_100),
        SampleRateRange::Discrete(48_000),
        SampleRateRange::Discrete(96_000),
    ];
    let spec = NominalRateSpec::new(48_000, RateNegotiationPolicy::ExactOnly);
    let result = negotiate_nominal_rate(&ranges, &spec)?;
    assert_eq!(result.negotiated_hz, 48_000);
    assert_eq!(result.deviation_ppm, 0);
    assert!(result.exact_match);
    Ok(())
}

#[test]
fn negotiate_exact_match_rejects_unsupported() {
    let ranges = vec![SampleRateRange::Discrete(44_100)];
    let spec = NominalRateSpec::new(96_000, RateNegotiationPolicy::ExactOnly);
    let err = negotiate_nominal_rate(&ranges, &spec);
    assert!(matches!(
        err,
        Err(CoreAudioRateLockError::UnsupportedSampleRate {
            requested_hz: 96_000,
            ..
        })
    ));
}

#[test]
fn negotiate_nearest_within_tolerance_works() -> Result<(), CoreAudioRateLockError> {
    let ranges = vec![
        SampleRateRange::Continuous {
            min_hz: 44_000,
            max_hz: 47_990,
        },
        SampleRateRange::Discrete(96_000),
    ];
    let spec = NominalRateSpec::new(
        48_000,
        RateNegotiationPolicy::NearestWithinTolerance { max_ppm: 500 },
    );
    let result = negotiate_nominal_rate(&ranges, &spec)?;
    assert_eq!(result.negotiated_hz, 47_990);
    assert!(!result.exact_match);
    assert!(result.deviation_ppm <= 500);
    Ok(())
}

#[test]
fn negotiate_highest_and_fallback_order() -> Result<(), CoreAudioRateLockError> {
    let ranges = vec![
        SampleRateRange::Discrete(44_100),
        SampleRateRange::Continuous {
            min_hz: 88_200,
            max_hz: 192_000,
        },
    ];
    let highest = negotiate_nominal_rate(
        &ranges,
        &NominalRateSpec::new(48_000, RateNegotiationPolicy::HighestSupported),
    )?;
    assert_eq!(highest.negotiated_hz, 192_000);

    let fallback = negotiate_nominal_rate(
        &ranges,
        &NominalRateSpec::new(
            48_000,
            RateNegotiationPolicy::FallbackOrder(vec![48_000, 96_000, 44_100]),
        ),
    )?;
    assert_eq!(fallback.negotiated_hz, 96_000);
    Ok(())
}

#[test]
fn hog_mode_acquire_conflict_and_monotonic_guard() -> Result<(), CoreAudioRateLockError> {
    let mut hog = HogModeController::new("BuiltInOutput")?;
    hog.acquire(1001, 100)?;
    hog.acquire(1001, 150)?;

    let conflict = hog.acquire(2002, 200);
    assert!(matches!(
        conflict,
        Err(CoreAudioRateLockError::HogModeConflict {
            current_owner_pid: 1001,
            requester_pid: 2002
        })
    ));

    let back_ts = hog.release(1001, 120);
    assert!(matches!(
        back_ts,
        Err(CoreAudioRateLockError::NonMonotonicTimestamp { .. })
    ));

    hog.release(1001, 300)?;
    assert_eq!(hog.state(), &HogModeState::Shared);
    Ok(())
}

#[test]
fn clock_lock_monitor_tracks_drift_and_events() -> Result<(), CoreAudioRateLockError> {
    let mut monitor = ClockLockMonitor::new(30.0);
    monitor.register_source(sample_clock(7, "WordClock-A", true))?;
    monitor.select_active_source(7)?;
    assert!(!monitor.is_rate_switch_safe());

    monitor.observe_state(7, ClockLockState::Drifting { offset_ppm: 12.0 }, 10)?;
    assert!(monitor.is_rate_switch_safe());
    assert_eq!(monitor.current_state(), &ClockLockState::Locked);

    monitor.observe_state(7, ClockLockState::Drifting { offset_ppm: 90.0 }, 20)?;
    assert!(!monitor.is_rate_switch_safe());
    let events = monitor.drain_events();
    assert_eq!(events.len(), 2);
    Ok(())
}

#[test]
fn anti_pop_mute_hold_outputs_strict_zero() -> Result<(), CoreAudioRateLockError> {
    let cfg = AntiPopConfig::new(1, 2, 1, AntiPopCurve::Linear)?;
    let mut ctrl = AntiPopMuteController::new(cfg, 1000)?;
    assert_eq!(ctrl.phase(), AntiPopPhase::Idle);
    assert_eq!(ctrl.mute_hold_samples(), 2);

    ctrl.trigger_fade_out();
    let mut fade_out_buf = [1.0_f32; 1];
    let _ = ctrl.apply_to_buffer(&mut fade_out_buf)?;
    assert_eq!(ctrl.phase(), AntiPopPhase::MuteHold);

    let mut hold_buf = [0.75_f32; 8];
    let hold_gain = ctrl.apply_to_buffer(&mut hold_buf)?;
    assert_eq!(hold_gain, 0.0);
    assert!(hold_buf.iter().all(|v| *v == 0.0));

    ctrl.trigger_fade_in(2000)?;
    let mut fade_in_buf = [1.0_f32; 2];
    let end_gain = ctrl.apply_to_buffer(&mut fade_in_buf)?;
    assert_eq!(ctrl.phase(), AntiPopPhase::Idle);
    assert!((end_gain - 1.0).abs() < 1e-9);
    Ok(())
}

#[test]
fn session_full_hot_switch_lifecycle() -> Result<(), CoreAudioRateLockError> {
    let cfg = default_anti_pop()?;
    let mut session = CoreAudioRateLockSession::new("CoreAudio-DAC-1", 48_000, 25.0, cfg)?;
    session.register_clock_source(sample_clock(1, "Internal", true))?;
    session.select_clock_source(1)?;
    session.acquire_hog_mode(4242, 1_000_000)?;
    session.update_clock_state(1, ClockLockState::Locked, 2_000_000)?;

    let ranges = vec![
        SampleRateRange::Discrete(48_000),
        SampleRateRange::Discrete(96_000),
    ];
    let spec = NominalRateSpec::new(96_000, RateNegotiationPolicy::ExactOnly);
    let ticket = session.begin_hot_switch(4242, &ranges, &spec, 3_000_000)?;
    assert_eq!(ticket.previous_hz, 48_000);
    assert_eq!(ticket.target_hz, 96_000);

    let mut buf = [0.5_f32; 16];
    let _ = session.apply_anti_pop_buffer(&mut buf)?;
    session.mark_negotiating(4_000_000)?;
    session.confirm_hardware_rate(5_000_000)?;
    session.finalize_after_clock_lock(6_000_000)?;
    session.complete_recovery(7_000_000)?;

    let snap = session.snapshot();
    assert_eq!(snap.current_rate_hz, 96_000);
    assert_eq!(snap.phase, RateSwitchPhase::Steady);
    assert_eq!(snap.anti_pop_phase, AntiPopPhase::FadeIn);
    assert!(snap.verified_clock_sources.contains(&1));
    assert!(snap.audit_entries >= 6);
    Ok(())
}

#[test]
fn session_timeout_and_abort_rollback() -> Result<(), CoreAudioRateLockError> {
    let cfg = default_anti_pop()?;
    let mut session = CoreAudioRateLockSession::new("CoreAudio-DAC-2", 44_100, 25.0, cfg)?;
    session.register_clock_source(sample_clock(3, "External", true))?;
    session.select_clock_source(3)?;
    session.acquire_hog_mode(77, 100)?;
    session.update_clock_state(3, ClockLockState::Locked, 200)?;

    let ranges = vec![
        SampleRateRange::Discrete(44_100),
        SampleRateRange::Discrete(88_200),
    ];
    let mut spec = NominalRateSpec::new(88_200, RateNegotiationPolicy::ExactOnly);
    spec.timeout_ms = 50;
    let _ = session.begin_hot_switch(77, &ranges, &spec, 1_000_000)?;
    session.mark_negotiating(2_000_000)?;

    let timeout_err = session.confirm_hardware_rate(100_000_000);
    assert!(matches!(
        timeout_err,
        Err(CoreAudioRateLockError::NegotiationTimeout { .. })
    ));
    assert_eq!(session.snapshot().phase, RateSwitchPhase::Aborted);
    assert_eq!(session.snapshot().current_rate_hz, 44_100);

    session.abort_and_rollback(101_000_000);
    assert_eq!(session.snapshot().anti_pop_phase, AntiPopPhase::MuteHold);
    Ok(())
}

#[test]
fn error_messages_are_simplified_chinese() {
    let err = CoreAudioRateLockError::HogModeConflict {
        current_owner_pid: 10,
        requester_pid: 20,
    };
    let msg = err.to_string();
    assert!(msg.contains("独占模式冲突"));
    assert!(msg.contains("10"));
    assert!(msg.contains("20"));
}
