use super::*;

fn sample(timestamp_ms: u64, raw_bpm: f64, confidence: f64, source_id: &str) -> BeatObservation {
    BeatObservation {
        timestamp_ms,
        raw_bpm,
        confidence,
        onset_strength: 0.8,
        source_id: String::from(source_id),
    }
}

#[test]
fn config_validation_rejects_invalid_ranges() {
    let mut cfg = TempoFollowerConfig::default();
    cfg.min_bpm = 180.0;
    cfg.max_bpm = 120.0;
    assert!(matches!(
        TempoFollowerSpecEngine::new(cfg),
        Err(TempoFollowerSpecError::InvalidBpmRange { .. })
    ));

    let mut cfg2 = TempoFollowerConfig::default();
    cfg2.lock_release_confidence = 0.9;
    cfg2.lock_acquire_confidence = 0.7;
    assert!(matches!(
        TempoFollowerSpecEngine::new(cfg2),
        Err(TempoFollowerSpecError::InvalidConfidenceThreshold { .. })
    ));
}

#[test]
fn lock_window_acquires_stable_tempo_lock() {
    let cfg = TempoFollowerConfig::default();
    let mut engine = TempoFollowerSpecEngine::new(cfg).ok();
    assert!(engine.is_some());
    if let Some(ref mut eng) = engine {
        for i in 0..8u64 {
            let bpm = if i % 2 == 0 { 120.0 } else { 120.4 };
            let res = eng.observe(sample(i * 500, bpm, 0.9, "kick_mic"));
            assert!(res.is_ok());
        }
        let snap = eng.snapshot();
        assert_eq!(snap.mode, FollowerMode::Locked);
        assert!(snap.locked_bpm.is_some());
        assert!(snap.window_std_bpm <= 1.5);
        assert_eq!(snap.accepted_count, 8);
        assert!(eng.active_sources().contains("kick_mic"));
    }
}

#[test]
fn octave_guard_corrects_double_and_half_tempo() {
    let cfg = TempoFollowerConfig::default();
    let (half, half_act) = evaluate_octave_guard(240.0, 120.0, &cfg);
    assert_eq!(half_act, OctaveGuardAction::CorrectedHalf);
    assert!((half - 120.0).abs() < 1e-6);

    let (dbl, dbl_act) = evaluate_octave_guard(60.0, 120.0, &cfg);
    assert_eq!(dbl_act, OctaveGuardAction::CorrectedDouble);
    assert!((dbl - 120.0).abs() < 1e-6);

    let (_, rej_act) = evaluate_octave_guard(175.0, 120.0, &cfg);
    assert_eq!(rej_act, OctaveGuardAction::RejectedOutlier);
}

#[test]
fn engine_applies_octave_correction_without_jumping() {
    let cfg = TempoFollowerConfig::default();
    let mut eng = TempoFollowerSpecEngine::new(cfg).ok();
    assert!(eng.is_some());
    if let Some(ref mut engine) = eng {
        for i in 0..7u64 {
            assert!(
                engine
                    .observe(sample(i * 500, 120.0, 0.92, "drums"))
                    .is_ok()
            );
        }
        let decision = engine.observe(sample(3500, 240.0, 0.88, "drums"));
        assert!(decision.is_ok());
        if let Ok(step) = decision {
            assert_eq!(step.octave_action, OctaveGuardAction::CorrectedHalf);
            assert!((step.output_bpm - 120.0).abs() < 2.0);
        }
        assert_eq!(engine.snapshot().octave_corrected_count, 1);
    }
}

#[test]
fn low_confidence_triggers_fallback_and_recovers() {
    let cfg = TempoFollowerConfig::default();
    let mut eng = TempoFollowerSpecEngine::new(cfg).ok();
    assert!(eng.is_some());
    if let Some(ref mut engine) = eng {
        for i in 0..7u64 {
            assert!(
                engine
                    .observe(sample(i * 500, 128.0, 0.9, "bus_main"))
                    .is_ok()
            );
        }
        let locked_bpm = engine.snapshot().fallback_bpm;
        let dropped = engine.observe(sample(4000, 100.0, 0.12, "bus_main"));
        assert!(dropped.is_ok());
        if let Ok(step) = dropped {
            assert_eq!(step.mode, FollowerMode::HoldLastGood);
            assert_eq!(step.fallback_reason, FallbackReason::LowConfidence);
            assert!((step.output_bpm - locked_bpm).abs() < 1e-6);
        }
        for i in 0..3u64 {
            assert!(
                engine
                    .observe(sample(4500 + i * 500, 128.0, 0.82, "bus_main"))
                    .is_ok()
            );
        }
        assert_eq!(engine.snapshot().mode, FollowerMode::Tracking);
        assert_eq!(engine.snapshot().fallback_reason, FallbackReason::None);
    }
}

#[test]
fn silence_timeout_enters_dropout_fallback() {
    let mut cfg = TempoFollowerConfig::default();
    cfg.fallback_hold_ms = 1000;
    let mut eng = TempoFollowerSpecEngine::new(cfg).ok();
    assert!(eng.is_some());
    if let Some(ref mut engine) = eng {
        assert!(engine.observe(sample(1000, 118.0, 0.85, "oh_l")).is_ok());
        let step = engine.tick_silence(2500);
        assert!(step.is_ok());
        if let Ok(dec) = step {
            assert_eq!(dec.mode, FollowerMode::HoldLastGood);
            assert_eq!(dec.fallback_reason, FallbackReason::SignalDropout);
        }
    }
}

#[test]
fn manual_fallback_override_and_clear_work() {
    let cfg = TempoFollowerConfig::default();
    let mut eng = TempoFollowerSpecEngine::new(cfg).ok();
    assert!(eng.is_some());
    if let Some(ref mut engine) = eng {
        assert!(engine.set_manual_fallback_bpm(132.0, 100).is_ok());
        let step = engine.observe(sample(600, 110.0, 0.95, "snare"));
        assert!(step.is_ok());
        if let Ok(dec) = step {
            assert_eq!(dec.mode, FollowerMode::ManualFallback);
            assert!((dec.output_bpm - 132.0).abs() < 1e-6);
        }
        engine.clear_manual_override(700);
        assert_eq!(engine.snapshot().mode, FollowerMode::Tracking);
    }
}

#[test]
fn timestamp_regression_and_reset_behave_correctly() {
    let cfg = TempoFollowerConfig::default();
    let mut eng = TempoFollowerSpecEngine::new(cfg).ok();
    assert!(eng.is_some());
    if let Some(ref mut engine) = eng {
        assert!(engine.observe(sample(1000, 120.0, 0.8, "hat")).is_ok());
        let err = engine.observe(sample(900, 120.0, 0.8, "hat"));
        assert!(matches!(
            err,
            Err(TempoFollowerSpecError::InvalidStepDuration { .. })
        ));
        engine.reset();
        let snap = engine.snapshot();
        assert_eq!(snap.mode, FollowerMode::Tracking);
        assert_eq!(snap.accepted_count, 0);
        assert!(snap.source_stats.is_empty());
    }
}

#[test]
fn median_std_dev_and_slew_helpers_are_accurate() {
    assert_eq!(compute_median_bpm(&[]), None);
    assert_eq!(compute_median_bpm(&[120.0, 118.0, 122.0]), Some(120.0));
    assert_eq!(compute_median_bpm(&[118.0, 122.0]), Some(120.0));
    let sd = compute_std_dev(&[118.0, 122.0], 120.0);
    assert!((sd - 2.0).abs() < 1e-6);
    assert!((clamp_slew(120.0, 140.0, 5.0) - 125.0).abs() < 1e-6);
    assert!((clamp_slew(120.0, 100.0, 5.0) - 115.0).abs() < 1e-6);
}

#[test]
fn error_display_messages_are_chinese() {
    let err = TempoFollowerSpecError::InvalidBpmRange {
        min_bpm: 200.0,
        max_bpm: 100.0,
    };
    let text = format!("{err}");
    assert!(text.contains("速度范围配置无效"));
}
