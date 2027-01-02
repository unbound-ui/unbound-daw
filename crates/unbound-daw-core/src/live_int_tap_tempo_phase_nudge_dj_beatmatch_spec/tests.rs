use super::{
    AuditEventKind, NudgeDirection, NudgeLifecycleState, ReturnCurve, TapNudgeError,
    TapTempoNudgeConfig, TapTempoPhaseNudgeEngine, TapWeightMode, TempoMultiplier,
};
use std::collections::BTreeMap;

fn make_default_engine(bpm: f64) -> Result<TapTempoPhaseNudgeEngine, TapNudgeError> {
    TapTempoPhaseNudgeEngine::new(TapTempoNudgeConfig::default(), bpm)
}

#[test]
fn test_config_validation_rejects_invalid_bounds() {
    let mut cfg = TapTempoNudgeConfig::default();
    assert!(cfg.validate().is_ok());

    cfg.min_bpm = 180.0;
    cfg.max_bpm = 120.0;
    assert!(cfg.validate().is_err());

    cfg = TapTempoNudgeConfig::default();
    cfg.min_taps = 1;
    assert!(cfg.validate().is_err());

    cfg = TapTempoNudgeConfig::default();
    cfg.tap_timeout_ms = cfg.debounce_ms;
    assert!(cfg.validate().is_err());

    cfg = TapTempoNudgeConfig::default();
    cfg.max_nudge_pct = 30.0;
    assert!(cfg.validate().is_err());

    cfg = TapTempoNudgeConfig::default();
    cfg.return_duration_ms = 0;
    assert!(cfg.validate().is_err());

    cfg = TapTempoNudgeConfig::default();
    cfg.outlier_ratio = 1.0;
    assert!(cfg.validate().is_err());

    cfg = TapTempoNudgeConfig::default();
    cfg.max_audit_events = 512;
    assert!(cfg.validate().is_err());
}

#[test]
fn test_config_kv_round_trip() -> Result<(), TapNudgeError> {
    let mut cfg = TapTempoNudgeConfig::default();
    cfg.weight_mode = TapWeightMode::MedianFiltered;
    cfg.return_curve = ReturnCurve::ExponentialDecay;
    cfg.max_nudge_pct = 6.5;
    cfg.return_duration_ms = 240;

    let map = cfg.to_kv_map();
    let restored = TapTempoNudgeConfig::from_kv_map(&map)?;
    assert_eq!(restored.weight_mode, TapWeightMode::MedianFiltered);
    assert_eq!(restored.return_curve, ReturnCurve::ExponentialDecay);
    assert!((restored.max_nudge_pct - 6.5).abs() < 1.0e-4);
    assert_eq!(restored.return_duration_ms, 240);

    let mut bad_map = BTreeMap::new();
    bad_map.insert("weight_mode".to_string(), "unknown_mode".to_string());
    assert!(TapTempoNudgeConfig::from_kv_map(&bad_map).is_err());
    Ok(())
}

#[test]
fn test_tap_tempo_steady_120_bpm() -> Result<(), TapNudgeError> {
    let mut engine = make_default_engine(100.0)?;
    assert!(engine.record_tap(0)?.is_none());
    assert!(engine.record_tap(500_000)?.is_none());
    let est = engine.record_tap(1_000_000)?;
    assert!(est.is_some());
    if let Some(e) = est {
        assert!((e.bpm - 120.0).abs() < 1.0e-3);
        assert_eq!(e.sample_count, 3);
        assert_eq!(e.valid_interval_count, 2);
        assert_eq!(e.rejected_outlier_count, 0);
        assert!(e.jitter_ms < 0.01);
        assert!(e.confidence_permille >= 990);
    }
    Ok(())
}

#[test]
fn test_tap_tempo_debounce_and_timeout_reset() -> Result<(), TapNudgeError> {
    let mut engine = make_default_engine(120.0)?;
    assert!(engine.record_tap(1_000_000)?.is_none());
    assert!(engine.record_tap(1_050_000)?.is_none());
    assert!(
        engine
            .audit_log()
            .iter()
            .any(|ev| ev.kind == AuditEventKind::TapRejectedDebounce)
    );
    assert!(engine.record_tap(1_500_000)?.is_none());
    assert!(engine.record_tap(5_000_000)?.is_none());
    assert!(
        engine
            .audit_log()
            .iter()
            .any(|ev| ev.kind == AuditEventKind::TapWindowReset)
    );
    assert!(engine.force_estimate_tap_bpm().is_err());
    Ok(())
}

#[test]
fn test_tap_tempo_outlier_rejection() -> Result<(), TapNudgeError> {
    let mut cfg = TapTempoNudgeConfig::default();
    cfg.weight_mode = TapWeightMode::UniformMean;
    cfg.outlier_ratio = 0.25;
    let mut engine = TapTempoPhaseNudgeEngine::new(cfg, 120.0)?;
    let taps = [0u64, 500_000, 1_000_000, 1_900_000, 2_400_000];
    let mut last_est = None;
    for t in taps {
        last_est = engine.record_tap(t)?;
    }
    assert!(last_est.is_some());
    if let Some(e) = last_est {
        assert!(e.rejected_outlier_count >= 1);
        assert!((e.bpm - 120.0).abs() < 1.0);
    }
    Ok(())
}

#[test]
fn test_tap_tempo_non_monotonic_timestamp_rejected() -> Result<(), TapNudgeError> {
    let mut engine = make_default_engine(120.0)?;
    engine.record_tap(2_000_000)?;
    let res = engine.record_tap(1_000_000);
    assert!(res.is_err());
    Ok(())
}

#[test]
fn test_nudge_push_pull_and_smooth_return() -> Result<(), TapNudgeError> {
    let mut cfg = TapTempoNudgeConfig::default();
    cfg.max_nudge_pct = 8.0;
    cfg.return_duration_ms = 200;
    cfg.return_curve = ReturnCurve::Linear;
    let mut engine = TapTempoPhaseNudgeEngine::new(cfg, 125.0)?;

    let pct = engine.begin_nudge(NudgeDirection::PushForward, 0.5, 1_000_000)?;
    assert!((pct - 4.0).abs() < 1.0e-6);
    assert_eq!(engine.lifecycle_state(), NudgeLifecycleState::Holding);
    assert!((engine.effective_bpm() - 130.0).abs() < 1.0e-4);

    engine.advance(1_100_000);
    engine.release_nudge(1_100_000);
    assert_eq!(engine.lifecycle_state(), NudgeLifecycleState::Returning);

    let mid = engine.advance(1_200_000);
    assert!(mid.nudge_pct > 1.5 && mid.nudge_pct < 2.5);
    assert_eq!(mid.lifecycle_state, NudgeLifecycleState::Returning);

    let done = engine.advance(1_300_000);
    assert!(done.nudge_pct.abs() < 1.0e-6);
    assert_eq!(done.lifecycle_state, NudgeLifecycleState::Idle);
    assert!((done.effective_bpm - 125.0).abs() < 1.0e-4);
    Ok(())
}

#[test]
fn test_nudge_smooth_step_and_exponential_return_curves() {
    let lin_mid = ReturnCurve::Linear.remaining_weight(0.5);
    let exp_mid = ReturnCurve::ExponentialDecay.remaining_weight(0.5);
    let sm_mid = ReturnCurve::SmoothStep.remaining_weight(0.5);

    assert!((lin_mid - 0.5).abs() < 1.0e-6);
    assert!(exp_mid < 0.15);
    assert!((sm_mid - 0.5).abs() < 1.0e-6);
    assert!((ReturnCurve::SmoothStep.remaining_weight(0.0) - 1.0).abs() < 1.0e-6);
    assert!(ReturnCurve::SmoothStep.remaining_weight(1.0).abs() < 1.0e-6);
}

#[test]
fn test_nudge_reengage_during_return_and_pull_back() -> Result<(), TapNudgeError> {
    let mut engine = make_default_engine(120.0)?;
    engine.begin_nudge(NudgeDirection::PushForward, 1.0, 0)?;
    engine.release_nudge(100_000);
    engine.advance(150_000);
    assert_eq!(engine.lifecycle_state(), NudgeLifecycleState::Returning);

    let pull = engine.begin_nudge(NudgeDirection::PullBack, 0.25, 160_000)?;
    assert!((pull - (-2.0)).abs() < 1.0e-6);
    assert_eq!(engine.lifecycle_state(), NudgeLifecycleState::Holding);
    Ok(())
}

#[test]
fn test_nudge_latch_tempo_bend_adjusts_nominal_bpm() -> Result<(), TapNudgeError> {
    let mut cfg = TapTempoNudgeConfig::default();
    cfg.max_nudge_pct = 10.0;
    cfg.latch_tempo_bend_ratio = 0.2;
    let mut engine = TapTempoPhaseNudgeEngine::new(cfg, 100.0)?;

    engine.begin_nudge(NudgeDirection::PushForward, 1.0, 0)?;
    engine.release_nudge(200_000);
    assert!((engine.nominal_bpm() - 102.0).abs() < 1.0e-4);
    Ok(())
}

#[test]
fn test_anti_drift_correction_and_clamping() -> Result<(), TapNudgeError> {
    let mut cfg = TapTempoNudgeConfig::default();
    cfg.drift_deadband_beats = 0.002;
    cfg.drift_proportional_gain = 1.0;
    cfg.max_drift_correction_ppm = 1_000.0;
    let mut engine = TapTempoPhaseNudgeEngine::new(cfg, 120.0)?;

    engine.inject_external_phase_drift(-0.05, 1_000_000)?;
    let snap = engine.advance(1_000_000);
    assert_eq!(
        snap.lifecycle_state,
        NudgeLifecycleState::LockedDriftCorrection
    );
    assert!((snap.drift_correction_ppm - 1_000.0).abs() < 1.0e-3);
    assert!(snap.active_alerts.contains("significant_phase_drift"));

    let snap_after = engine.advance(2_000_000);
    assert!(snap_after.phase_error_beats < snap.phase_error_beats);
    Ok(())
}

#[test]
fn test_non_finite_inputs_are_sanitized_and_rejected() -> Result<(), TapNudgeError> {
    let mut engine = make_default_engine(120.0)?;
    assert!(
        engine
            .begin_nudge(NudgeDirection::PushForward, f64::NAN, 1_000)
            .is_err()
    );
    assert!(
        engine
            .inject_external_phase_drift(f64::INFINITY, 2_000)
            .is_err()
    );
    assert!(engine.set_nominal_bpm(f64::NEG_INFINITY, 3_000).is_err());
    let snap = engine.telemetry(4_000);
    assert_eq!(snap.sanitized_non_finite_count, 3);
    assert!(snap.active_alerts.contains("non_finite_sanitized"));
    Ok(())
}

#[test]
fn test_phase_wrap_and_direction_suggestion() {
    assert!((TapTempoPhaseNudgeEngine::wrap_phase_error_half_beat(0.75) - (-0.25)).abs() < 1.0e-9);
    assert!((TapTempoPhaseNudgeEngine::wrap_phase_error_half_beat(0.25) - 0.25).abs() < 1.0e-9);
    assert_eq!(
        TapTempoPhaseNudgeEngine::suggest_nudge_direction(0.1, 0.01),
        NudgeDirection::PushForward
    );
    assert_eq!(
        TapTempoPhaseNudgeEngine::suggest_nudge_direction(-0.1, 0.01),
        NudgeDirection::PullBack
    );
    assert_eq!(
        TapTempoPhaseNudgeEngine::suggest_nudge_direction(0.002, 0.01),
        NudgeDirection::Neutral
    );
}

#[test]
fn test_tempo_multiplier_and_unit_conversions() -> Result<(), TapNudgeError> {
    let mut engine = make_default_engine(128.0)?;
    assert!((engine.apply_tempo_multiplier(TempoMultiplier::Half, 100_000)? - 64.0).abs() < 1.0e-6);
    assert!(
        (engine.apply_tempo_multiplier(TempoMultiplier::Double, 200_000)? - 128.0).abs() < 1.0e-6
    );

    let ms = TapTempoPhaseNudgeEngine::convert_bpm_to_interval_ms(120.0)?;
    assert!((ms - 500.0).abs() < 1.0e-6);
    let bpm = TapTempoPhaseNudgeEngine::convert_interval_ms_to_bpm(500.0)?;
    assert!((bpm - 120.0).abs() < 1.0e-6);
    assert!(TapTempoPhaseNudgeEngine::convert_bpm_to_interval_ms(0.0).is_err());
    assert!(TapTempoPhaseNudgeEngine::convert_interval_ms_to_bpm(-1.0).is_err());
    Ok(())
}

#[test]
fn test_error_display_messages_are_chinese() {
    let err = TapNudgeError::InvalidTempo("测试".to_string());
    let text = format!("{err}");
    assert!(text.contains("速度参数无效"));
}
