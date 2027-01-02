use super::{
    BncTerminationDetector, ClockFaultFlag, ClockSource, CrossfadePhase, FailoverConfig,
    FailoverPolicy, PllDriftMonitor, PllLockState, PllLockThresholds, PllSample, SampleRateHz,
    TerminationState, TerminationThresholds, WordClockController, WordClockError,
    WordClockRateMode,
};

fn build_controller(policy: FailoverPolicy) -> Result<WordClockController, WordClockError> {
    WordClockController::new(
        SampleRateHz::Rate48000,
        WordClockRateMode::SingleSpeed,
        TerminationThresholds {
            debounce_samples: 2,
            ..TerminationThresholds::default()
        },
        PllLockThresholds {
            acquire_frames: 3,
            release_frames: 2,
            ema_alpha: 1.0,
            ..PllLockThresholds::default()
        },
        FailoverConfig {
            policy,
            fade_out_samples: 100,
            fade_in_samples: 200,
            recovery_cooldown_frames: 3,
            max_flap_count: 2,
        },
    )
}

#[test]
fn rate_mode_single_and_superclock_frequencies() {
    assert_eq!(
        WordClockRateMode::SingleSpeed.wire_frequency_hz(SampleRateHz::Rate44100),
        Ok(44_100)
    );
    assert_eq!(
        WordClockRateMode::SuperClock256x.wire_frequency_hz(SampleRateHz::Rate44100),
        Ok(11_289_600)
    );
    assert_eq!(
        WordClockRateMode::SuperClock256x.wire_frequency_hz(SampleRateHz::Rate48000),
        Ok(12_288_000)
    );
    assert_eq!(
        WordClockRateMode::SuperClock256x.wire_frequency_hz(SampleRateHz::Rate192000),
        Ok(49_152_000)
    );
    assert_eq!(
        WordClockRateMode::SingleSpeed.nominal_period_ps(SampleRateHz::Rate48000),
        Ok(20_833_333)
    );
    assert!(SampleRateHz::Rate96000.is_48k_family());
    assert!(!SampleRateHz::Rate88200.is_48k_family());
}

#[test]
fn unsupported_sample_rate_returns_chinese_error() {
    let err = SampleRateHz::try_from_hz(32_000);
    assert!(matches!(
        err,
        Err(WordClockError::UnsupportedSampleRate { hz: 32_000 })
    ));
    if let Err(e) = err {
        assert!(e.to_string().contains("不支持的字时钟采样率"));
    }
}

#[test]
fn termination_detector_debounce_and_hysteresis() {
    let thresholds = TerminationThresholds {
        debounce_samples: 2,
        ..TerminationThresholds::default()
    };
    let mut detector = match BncTerminationDetector::new(thresholds) {
        Ok(d) => d,
        Err(e) => {
            assert_eq!(e.to_string(), "");
            return;
        }
    };
    assert_eq!(detector.state(), TerminationState::Unknown);
    assert_eq!(detector.observe(75.0), Ok(None));
    assert_eq!(
        detector.observe(75.0),
        Ok(Some(TerminationState::Nominal75Ohm))
    );
    assert_eq!(detector.observe(66.0), Ok(None));
    assert_eq!(detector.observe(66.0), Ok(None));
    assert_eq!(detector.state(), TerminationState::Nominal75Ohm);
    assert_eq!(detector.observe(37.5), Ok(None));
    assert_eq!(
        detector.observe(37.5),
        Ok(Some(TerminationState::DoubleTerminatedLowZ))
    );
    assert_eq!(detector.observe(150.0), Ok(None));
    assert_eq!(
        detector.observe(150.0),
        Ok(Some(TerminationState::UnderTerminatedHighZ))
    );
    assert_eq!(detector.observe(2.0), Ok(None));
    assert_eq!(
        detector.observe(2.0),
        Ok(Some(TerminationState::ShortOrOpenFault))
    );
    assert_eq!(detector.transition_count(), 4);
}

#[test]
fn termination_detector_rejects_invalid_impedance() {
    let mut detector = match BncTerminationDetector::new(TerminationThresholds::default()) {
        Ok(d) => d,
        Err(e) => {
            assert_eq!(e.to_string(), "");
            return;
        }
    };
    let err = detector.observe(-5.0);
    assert!(matches!(err, Err(WordClockError::InvalidImpedance { .. })));
    if let Err(e) = err {
        assert!(e.to_string().contains("欧姆"));
    }
}

#[test]
fn pll_hysteresis_lock_drift_and_holdover() {
    let thresholds = PllLockThresholds {
        acquire_frames: 2,
        release_frames: 2,
        ema_alpha: 1.0,
        ..PllLockThresholds::default()
    };
    let mut mon = match PllDriftMonitor::new(thresholds) {
        Ok(m) => m,
        Err(e) => {
            assert_eq!(e.to_string(), "");
            return;
        }
    };
    let good = PllSample {
        ppm_offset: 1.5,
        phase_error_ns: 20.0,
        signal_present: true,
    };
    assert_eq!(mon.update(good), Ok(Some(PllLockState::Acquiring)));
    assert_eq!(mon.update(good), Ok(Some(PllLockState::Locked)));
    assert!(mon.state().is_stable_for_audio());

    let slight_drift = PllSample {
        ppm_offset: 9.0,
        phase_error_ns: 40.0,
        signal_present: true,
    };
    assert_eq!(
        mon.update(slight_drift),
        Ok(Some(PllLockState::DriftWarning))
    );
    assert!(mon.state().is_stable_for_audio());

    let severe_drift = PllSample {
        ppm_offset: 15.0,
        phase_error_ns: 50.0,
        signal_present: true,
    };
    assert_eq!(mon.update(severe_drift), Ok(None));
    assert_eq!(mon.update(severe_drift), Ok(Some(PllLockState::Holdover)));
    assert!(!mon.state().is_stable_for_audio());
    assert!(mon.peak_abs_ppm() >= 15.0);
}

#[test]
fn clickless_fallback_and_auto_recovery() {
    let mut ctrl = match build_controller(FailoverPolicy::AutoFallbackAndRecover) {
        Ok(c) => c,
        Err(e) => {
            assert_eq!(e.to_string(), "");
            return;
        }
    };
    let good = PllSample {
        ppm_offset: 1.0,
        phase_error_ns: 10.0,
        signal_present: true,
    };
    for _ in 0..4 {
        let _ = ctrl.step_frame(75.0, good);
    }
    assert_eq!(ctrl.active_source(), ClockSource::ExternalWordClock);
    assert_eq!(ctrl.crossfade_phase(), CrossfadePhase::Idle);

    let fault = PllSample {
        ppm_offset: 30.0,
        phase_error_ns: 500.0,
        signal_present: true,
    };
    let _ = ctrl.step_frame(150.0, fault);
    let _ = ctrl.step_frame(150.0, fault);
    assert_eq!(ctrl.crossfade_phase(), CrossfadePhase::FadeOutExternal);

    ctrl.advance_fade_samples(50);
    let (ext_mid, int_mid) = ctrl.gains();
    assert!((ext_mid - 0.5).abs() < 1e-6);
    assert!((int_mid - 0.5).abs() < 1e-6);

    ctrl.advance_fade_samples(50);
    assert_eq!(ctrl.active_source(), ClockSource::InternalCrystal);
    assert_eq!(ctrl.crossfade_phase(), CrossfadePhase::HoldInternal);

    for _ in 0..7 {
        let _ = ctrl.step_frame(75.0, good);
    }
    assert_eq!(ctrl.crossfade_phase(), CrossfadePhase::FadeInExternal);
    ctrl.advance_fade_samples(200);
    assert_eq!(ctrl.active_source(), ClockSource::ExternalWordClock);
    assert_eq!(ctrl.crossfade_phase(), CrossfadePhase::Idle);
}

#[test]
fn flap_circuit_breaker_locks_out_recovery_until_reset() {
    let mut ctrl = match build_controller(FailoverPolicy::AutoFallbackAndRecover) {
        Ok(c) => c,
        Err(e) => {
            assert_eq!(e.to_string(), "");
            return;
        }
    };
    let good = PllSample {
        ppm_offset: 1.0,
        phase_error_ns: 10.0,
        signal_present: true,
    };
    let bad = PllSample {
        ppm_offset: 40.0,
        phase_error_ns: 400.0,
        signal_present: true,
    };

    for _ in 0..4 {
        let _ = ctrl.step_frame(75.0, good);
    }
    let _ = ctrl.step_frame(2.0, bad);
    let _ = ctrl.step_frame(2.0, bad);
    ctrl.advance_fade_samples(100);
    for _ in 0..7 {
        let _ = ctrl.step_frame(75.0, good);
    }
    ctrl.advance_fade_samples(200);
    assert_eq!(ctrl.active_source(), ClockSource::ExternalWordClock);

    let _ = ctrl.step_frame(2.0, bad);
    let _ = ctrl.step_frame(2.0, bad);
    assert!(
        ctrl.active_faults()
            .contains(&ClockFaultFlag::FlapCircuitBreakerTripped)
    );
    ctrl.advance_fade_samples(100);
    assert_eq!(ctrl.active_source(), ClockSource::InternalCrystal);

    for _ in 0..10 {
        let _ = ctrl.step_frame(75.0, good);
    }
    assert_eq!(ctrl.crossfade_phase(), CrossfadePhase::HoldInternal);

    ctrl.manual_reset_recovery_lockout();
    assert!(
        !ctrl
            .active_faults()
            .contains(&ClockFaultFlag::FlapCircuitBreakerTripped)
    );
}

#[test]
fn manual_lock_policy_never_triggers_auto_fallback() {
    let mut ctrl = match build_controller(FailoverPolicy::ManualLock) {
        Ok(c) => c,
        Err(e) => {
            assert_eq!(e.to_string(), "");
            return;
        }
    };
    let bad = PllSample {
        ppm_offset: 50.0,
        phase_error_ns: 600.0,
        signal_present: false,
    };
    for _ in 0..4 {
        let _ = ctrl.step_frame(1.0, bad);
    }
    assert_eq!(ctrl.active_source(), ClockSource::ExternalWordClock);
    assert_eq!(ctrl.crossfade_phase(), CrossfadePhase::Idle);
    assert!(
        ctrl.active_faults()
            .contains(&ClockFaultFlag::TerminationAbnormal)
    );
}

#[test]
fn threshold_validation_rejects_bad_configs() {
    let bad_term = TerminationThresholds {
        nominal_min_ohm: 90.0,
        nominal_max_ohm: 70.0,
        ..TerminationThresholds::default()
    };
    assert!(matches!(
        bad_term.validate(),
        Err(WordClockError::InvalidThreshold { .. })
    ));

    let bad_pll = PllLockThresholds {
        ema_alpha: 1.5,
        ..PllLockThresholds::default()
    };
    assert!(matches!(
        bad_pll.validate(),
        Err(WordClockError::InvalidThreshold { .. })
    ));

    let bad_failover = FailoverConfig {
        fade_out_samples: 0,
        ..FailoverConfig::default()
    };
    assert!(matches!(
        bad_failover.validate(),
        Err(WordClockError::InvalidThreshold { .. })
    ));
}
