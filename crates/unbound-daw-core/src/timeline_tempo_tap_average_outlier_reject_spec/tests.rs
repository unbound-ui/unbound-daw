use super::{
    OctaveErrorPolicy, OutlierRejectionMethod, TapConfidenceLevel, TapQuantizeMode,
    TapRecordOutcome, TapSampleDisposition, TapSessionState, TapSubdivisionBasis, TapTempoConfig,
    TapTempoEngine, TapTempoError, TapTempoSessionRegistry, TapWeightingStrategy,
    bpm_to_quarter_note_us, compute_phase_alignment, compute_recency_weights, quantize_bpm,
    quarter_note_us_to_bpm,
};

fn build_steady_timestamps(start_us: u64, bpm: f64, count: usize) -> Vec<u64> {
    let period_us = (60_000_000.0 / bpm).round() as u64;
    (0..count)
        .map(|i| start_us + (i as u64) * period_us)
        .collect()
}

#[test]
fn test_steady_120_bpm_all_weighting_and_quantize_modes() -> Result<(), String> {
    let strategies = [
        TapWeightingStrategy::Uniform,
        TapWeightingStrategy::LinearRecency {
            min_weight_ratio: 0.25,
        },
        TapWeightingStrategy::ExponentialDecay { decay_factor: 0.78 },
        TapWeightingStrategy::GaussianCentered { sigma_ratio: 0.50 },
        TapWeightingStrategy::TriangularRecency,
    ];

    let timestamps = build_steady_timestamps(1_000_000, 120.0, 8);
    for strat in strategies {
        let weights = compute_recency_weights(7, strat).map_err(|e| e.message_zh())?;
        let sum: f64 = weights.iter().sum();
        assert!((sum - 1.0).abs() < 1e-9);

        let mut cfg = TapTempoConfig::studio_default();
        cfg.weighting = strat;
        cfg.smoothing_alpha = 1.0;
        cfg.quantize = TapQuantizeMode::Continuous;
        let mut engine = TapTempoEngine::new(cfg).map_err(|e| e.message_zh())?;
        let outcomes = engine
            .record_tap_batch(&timestamps)
            .map_err(|e| e.message_zh())?;
        assert_eq!(outcomes.len(), 8);
        let Some(est) = engine.current_estimate() else {
            return Err(String::from("稳态敲击后应产生有效测速估算"));
        };
        assert!((est.raw_weighted_bpm - 120.0).abs() < 1e-6);
        assert_eq!(est.accepted_intervals, 7);
        assert_eq!(est.rejected_intervals, 0);
        assert_eq!(est.state, TapSessionState::Locked);
        assert_eq!(est.confidence_level, TapConfidenceLevel::StudioLocked);
    }

    assert!(
        (quantize_bpm(123.44, TapQuantizeMode::NearestInteger).map_err(|e| e.message_zh())?
            - 123.0)
            .abs()
            < 1e-9
    );
    assert!(
        (quantize_bpm(123.74, TapQuantizeMode::HalfBpm).map_err(|e| e.message_zh())? - 123.5).abs()
            < 1e-9
    );
    assert!(
        (quantize_bpm(123.76, TapQuantizeMode::TenthBpm).map_err(|e| e.message_zh())? - 123.8)
            .abs()
            < 1e-9
    );
    assert!(
        (quantize_bpm(123.7, TapQuantizeMode::CustomStep { step_bpm: 2.5 })
            .map_err(|e| e.message_zh())?
            - 122.5)
            .abs()
            < 1e-9
    );
    let us = bpm_to_quarter_note_us(120.0).map_err(|e| e.message_zh())?;
    assert!((us - 500_000.0).abs() < 1e-6);
    let bpm = quarter_note_us_to_bpm(us).map_err(|e| e.message_zh())?;
    assert!((bpm - 120.0).abs() < 1e-6);
    Ok(())
}

#[test]
fn test_outlier_rejection_methods_isolate_spikes() -> Result<(), String> {
    let base_period = 468_750u64;
    let intervals = [
        base_period,
        base_period + 2_000,
        base_period - 1_500,
        base_period + 220_000,
        base_period + 1_000,
        base_period - 2_000,
        base_period - 170_000,
        base_period + 500,
        base_period - 500,
    ];
    let mut timestamps = vec![1_000_000u64];
    for &dt in &intervals {
        let last = match timestamps.last() {
            Some(&v) => v,
            None => 0,
        };
        timestamps.push(last + dt);
    }

    let methods = [
        (
            OutlierRejectionMethod::MedianAbsoluteDeviation {
                threshold_sigma: 2.5,
            },
            TapSampleDisposition::RejectedOutlierMad,
        ),
        (
            OutlierRejectionMethod::InterquartileRange {
                fence_multiplier: 1.5,
            },
            TapSampleDisposition::RejectedOutlierIqr,
        ),
        (
            OutlierRejectionMethod::ZScore { max_z: 1.6 },
            TapSampleDisposition::RejectedOutlierZScore,
        ),
        (
            OutlierRejectionMethod::RelativeMedianBand {
                max_deviation_ratio: 0.15,
            },
            TapSampleDisposition::RejectedOutlierMedianBand,
        ),
        (
            OutlierRejectionMethod::TrimmedMean {
                trim_fraction: 0.18,
            },
            TapSampleDisposition::RejectedTrimmedTail,
        ),
    ];

    for (method, target_disp) in methods {
        let mut cfg = TapTempoConfig::studio_default();
        cfg.outlier_method = method;
        cfg.octave_policy = OctaveErrorPolicy::Ignore;
        cfg.smoothing_alpha = 1.0;
        cfg.quantize = TapQuantizeMode::Continuous;
        let mut engine = TapTempoEngine::new(cfg).map_err(|e| e.message_zh())?;
        engine
            .record_tap_batch(&timestamps)
            .map_err(|e| e.message_zh())?;
        let Some(est) = engine.current_estimate() else {
            return Err(String::from("剔除离群值后应输出有效估算"));
        };
        assert!(est.rejected_intervals >= 2);
        let rejected_kind_count = match est.rejection_breakdown.get(&target_disp) {
            Some(&c) => c,
            None => 0,
        };
        assert!(rejected_kind_count >= 2);
        assert!((est.raw_weighted_bpm - 128.0).abs() < 0.6);
    }
    Ok(())
}

#[test]
fn test_recency_weighting_tracks_accelerando_faster_than_uniform() -> Result<(), String> {
    let mut timestamps = vec![1_000_000u64];
    let periods = [
        600_000u64, 600_000, 600_000, 600_000, 428_571, 428_571, 428_571, 428_571,
    ];
    for &dt in &periods {
        let last = match timestamps.last() {
            Some(&v) => v,
            None => 0,
        };
        timestamps.push(last + dt);
    }

    let mut cfg_uniform = TapTempoConfig::studio_default();
    cfg_uniform.weighting = TapWeightingStrategy::Uniform;
    cfg_uniform.outlier_method = OutlierRejectionMethod::None;
    cfg_uniform.octave_policy = OctaveErrorPolicy::Ignore;
    cfg_uniform.smoothing_alpha = 1.0;
    cfg_uniform.quantize = TapQuantizeMode::Continuous;

    let mut cfg_exp = cfg_uniform.clone();
    cfg_exp.weighting = TapWeightingStrategy::ExponentialDecay { decay_factor: 0.60 };

    let mut eng_uniform = TapTempoEngine::new(cfg_uniform).map_err(|e| e.message_zh())?;
    let mut eng_exp = TapTempoEngine::new(cfg_exp).map_err(|e| e.message_zh())?;

    eng_uniform
        .record_tap_batch(&timestamps)
        .map_err(|e| e.message_zh())?;
    eng_exp
        .record_tap_batch(&timestamps)
        .map_err(|e| e.message_zh())?;

    let (Some(est_u), Some(est_e)) = (eng_uniform.current_estimate(), eng_exp.current_estimate())
    else {
        return Err(String::from("变速敲击序列应产出估算结果"));
    };

    assert!(est_e.raw_weighted_bpm > est_u.raw_weighted_bpm + 8.0);
    assert!(est_e.raw_weighted_bpm > 128.0);
    Ok(())
}

#[test]
fn test_octave_policies_and_subdivision_basis() -> Result<(), String> {
    let mut cfg_reject = TapTempoConfig::studio_default();
    cfg_reject.octave_policy = OctaveErrorPolicy::RejectOctaveJump {
        max_ratio_deviation: 0.18,
    };
    cfg_reject.outlier_method = OutlierRejectionMethod::None;
    cfg_reject.smoothing_alpha = 1.0;
    cfg_reject.quantize = TapQuantizeMode::Continuous;

    let intervals = [500_000u64, 500_000, 250_000, 500_000, 1_000_000, 500_000];
    let mut ts = vec![1_000_000u64];
    for &dt in &intervals {
        let last = match ts.last() {
            Some(&v) => v,
            None => 0,
        };
        ts.push(last + dt);
    }

    let mut engine = TapTempoEngine::new(cfg_reject).map_err(|e| e.message_zh())?;
    engine.record_tap_batch(&ts).map_err(|e| e.message_zh())?;
    let Some(est) = engine.current_estimate() else {
        return Err(String::from("倍频跳变剔除后应保留有效估算"));
    };
    let oct_rej = match est
        .rejection_breakdown
        .get(&TapSampleDisposition::RejectedOctaveJump)
    {
        Some(&c) => c,
        None => 0,
    };
    assert_eq!(oct_rej, 2);
    assert!((est.raw_weighted_bpm - 120.0).abs() < 1e-6);

    let mut cfg_fold = TapTempoConfig::studio_default();
    cfg_fold.min_bpm = 90.0;
    cfg_fold.max_bpm = 160.0;
    cfg_fold.octave_policy = OctaveErrorPolicy::FoldToRange;
    cfg_fold.outlier_method = OutlierRejectionMethod::None;
    cfg_fold.smoothing_alpha = 1.0;
    cfg_fold.quantize = TapQuantizeMode::Continuous;
    let mut fold_engine = TapTempoEngine::new(cfg_fold).map_err(|e| e.message_zh())?;
    let slow_taps = build_steady_timestamps(1_000_000, 60.0, 5);
    fold_engine
        .record_tap_batch(&slow_taps)
        .map_err(|e| e.message_zh())?;
    let Some(fold_est) = fold_engine.current_estimate() else {
        return Err(String::from("倍频折叠后应产出有效估算"));
    };
    assert!((fold_est.raw_weighted_bpm - 120.0).abs() < 1e-6);

    let mut cfg_eighth = TapTempoConfig::studio_default();
    cfg_eighth.subdivision = TapSubdivisionBasis::EighthNote;
    cfg_eighth.smoothing_alpha = 1.0;
    cfg_eighth.quantize = TapQuantizeMode::Continuous;
    let mut eighth_engine = TapTempoEngine::new(cfg_eighth).map_err(|e| e.message_zh())?;
    let eighth_taps = build_steady_timestamps(1_000_000, 240.0, 6);
    eighth_engine
        .record_tap_batch(&eighth_taps)
        .map_err(|e| e.message_zh())?;
    let Some(eighth_est) = eighth_engine.current_estimate() else {
        return Err(String::from("八分音符敲击应正确换算为四分音符速度"));
    };
    assert!((eighth_est.raw_weighted_bpm - 120.0).abs() < 1e-6);
    Ok(())
}

#[test]
fn test_debounce_non_monotonic_and_timeout_reset() -> Result<(), String> {
    let mut cfg = TapTempoConfig::studio_default();
    cfg.debounce_min_us = 100_000;
    cfg.timeout_reset_us = 1_500_000;
    cfg.smoothing_alpha = 1.0;
    let mut engine = TapTempoEngine::new(cfg).map_err(|e| e.message_zh())?;

    let first = engine
        .record_tap(1_000_000, Some(0.9), String::from("主控键盘"))
        .map_err(|e| e.message_zh())?;
    assert!(matches!(
        first,
        TapRecordOutcome::Collecting {
            tap_count: 1,
            required_taps: 3,
            was_timeout_reset: false
        }
    ));

    let bounced = engine
        .record_tap(1_040_000, Some(0.8), String::from("主控键盘"))
        .map_err(|e| e.message_zh())?;
    assert!(matches!(
        bounced,
        TapRecordOutcome::Debounced {
            interval_us: 40_000,
            ..
        }
    ));
    assert_eq!(engine.debounced_count(), 1);

    let err = engine.record_tap(900_000, None, String::from("主控键盘"));
    assert!(matches!(
        err,
        Err(TapTempoError::NonMonotonicTimestamp { .. })
    ));

    engine
        .record_tap(1_500_000, Some(0.9), String::from("主控键盘"))
        .map_err(|e| e.message_zh())?;
    let est_out = engine
        .record_tap(2_000_000, Some(0.9), String::from("主控键盘"))
        .map_err(|e| e.message_zh())?;
    assert!(matches!(
        est_out,
        TapRecordOutcome::Estimated {
            was_timeout_reset: false,
            ..
        }
    ));

    let after_gap = engine
        .record_tap(4_500_000, None, String::from("主控键盘"))
        .map_err(|e| e.message_zh())?;
    assert!(matches!(
        after_gap,
        TapRecordOutcome::Collecting {
            tap_count: 1,
            was_timeout_reset: true,
            ..
        }
    ));
    assert_eq!(engine.timeout_reset_count(), 1);
    assert!(engine.check_timeout(7_000_000));
    assert_eq!(engine.state(), TapSessionState::TimedOut);
    Ok(())
}

#[test]
fn test_phase_alignment_config_hotswap_and_presets() -> Result<(), String> {
    let presets = [
        TapTempoConfig::studio_default(),
        TapTempoConfig::live_performance(),
        TapTempoConfig::electronic_tight(),
        TapTempoConfig::rubato_adaptive(),
    ];
    for p in presets {
        p.validate().map_err(|e| e.message_zh())?;
    }

    let mut cfg = TapTempoConfig::studio_default();
    cfg.smoothing_alpha = 1.0;
    let mut engine = TapTempoEngine::new(cfg).map_err(|e| e.message_zh())?;
    let ts = build_steady_timestamps(1_000_000, 120.0, 6);
    engine.record_tap_batch(&ts).map_err(|e| e.message_zh())?;

    let Some(est1) = engine.current_estimate().cloned() else {
        return Err(String::from("应存在初始测速结果"));
    };
    let align =
        compute_phase_alignment(3_500_000, &est1, 1_000_000, 0.08).map_err(|e| e.message_zh())?;
    assert!(align.is_in_phase);
    assert!(align.phase_error_us.abs() < 1e-6);
    assert_eq!(align.predicted_next_beat_us, 4_000_000);

    let fp_before = engine.state_fingerprint();
    let mut new_cfg = TapTempoConfig::electronic_tight();
    new_cfg.quantize = TapQuantizeMode::NearestInteger;
    let reeval = engine.update_config(new_cfg).map_err(|e| e.message_zh())?;
    assert!(reeval.is_some());
    assert_ne!(engine.state_fingerprint(), fp_before);
    Ok(())
}

#[test]
fn test_session_registry_undo_redo_and_chinese_errors() -> Result<(), String> {
    let mut reg = TapTempoSessionRegistry::new();
    let rev1 = reg
        .register_session(1, TapTempoConfig::studio_default(), Some(0))
        .map_err(|e| e.message_zh())?;
    assert_eq!(rev1, 1);

    let dup = reg.register_session(1, TapTempoConfig::live_performance(), Some(1));
    assert!(matches!(dup, Err(TapTempoError::DuplicateSessionId(1))));

    let rev_err = reg.register_session(2, TapTempoConfig::live_performance(), Some(99));
    assert!(matches!(
        rev_err,
        Err(TapTempoError::RevisionConflict {
            required_rev: 99,
            current_rev: 1
        })
    ));

    let fp_rev1 = reg.state_fingerprint();
    let ts = build_steady_timestamps(1_000_000, 120.0, 5);
    for t in ts {
        reg.record_tap(1, t, Some(0.85), String::from("打击垫"), None)
            .map_err(|e| e.message_zh())?;
    }
    let fp_after_taps = reg.state_fingerprint();
    assert_ne!(fp_rev1, fp_after_taps);

    let audit = reg.audit_registry();
    assert_eq!(audit.total_sessions, 1);
    assert_eq!(audit.locked_sessions, 1);
    assert!(audit.summary_zh.contains("测速会话注册表修订号"));

    for _ in 0..5 {
        reg.undo().map_err(|e| e.message_zh())?;
    }
    assert_eq!(reg.revision(), 1);
    assert_eq!(reg.state_fingerprint(), fp_rev1);

    for _ in 0..5 {
        reg.redo().map_err(|e| e.message_zh())?;
    }
    assert_eq!(reg.state_fingerprint(), fp_after_taps);

    let bad_cfg = TapTempoConfig {
        min_bpm: 200.0,
        max_bpm: 100.0,
        ..TapTempoConfig::studio_default()
    };
    let err_msg = match bad_cfg.validate() {
        Err(e) => e.to_string(),
        Ok(()) => return Err(String::from("非法 BPM 区间应返回错误")),
    };
    assert!(err_msg.contains("有效速度范围无效"));

    let bad_sub = TapSubdivisionBasis::Custom {
        numerator: 0,
        denominator: 4,
    };
    let sub_err = match bad_sub.validate() {
        Err(e) => e.to_string(),
        Ok(()) => return Err(String::from("零分子拍值比例应返回错误")),
    };
    assert!(sub_err.contains("拍值细分比例"));
    Ok(())
}
