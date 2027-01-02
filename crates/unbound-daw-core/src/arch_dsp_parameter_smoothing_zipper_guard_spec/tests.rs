use std::collections::BTreeMap;

use super::{
    ParameterSlotId, ParameterSmoother, SampleRateChangePolicy, SettleCriteria, SmootherConfig,
    SmoothingMode, SmoothingState, StepJumpGuardConfig, TargetUpdateOutcome, TimeConstantBasis,
    ZeroCrossingGuardPolicy, ZeroCrossingPolarity, ZipperGuardError, ZipperGuardScheduler,
    compute_one_pole_coeff, cosine_s_curve_weight, default_time_constant_basis_code,
    detect_zero_crossing, log_frequency_interpolate,
};

#[test]
fn linear_ramp_reaches_target_and_skips_when_settled() -> Result<(), ZipperGuardError> {
    let cfg = SmootherConfig::linear_gain(10.0);
    let mut smoother = ParameterSmoother::new(cfg, 48_000.0, 0.0)?;
    let outcome = smoother.set_target(1.0)?;
    assert_eq!(
        outcome,
        TargetUpdateOutcome::RampStarted {
            total_samples: 480,
            large_step_extended: false,
        }
    );
    assert_eq!(smoother.state(), SmoothingState::Ramping);

    let mut block = vec![0.0; 480];
    let rep = smoother.process_block(&mut block, None)?;
    assert!(!rep.fast_path_skipped);
    assert_eq!(rep.samples_computed, 480);
    assert_eq!(rep.state_after, SmoothingState::Settled);
    assert!((block[239] - 0.5).abs() < 1.0e-6);
    assert!((block[479] - 1.0).abs() < 1.0e-9);

    let mut settled_block = vec![0.0; 256];
    let rep2 = smoother.process_block(&mut settled_block, None)?;
    assert!(rep2.fast_path_skipped);
    assert_eq!(rep2.samples_computed, 0);
    assert_eq!(rep2.samples_skipped, 256);
    assert_eq!(smoother.metrics().settled_blocks_skipped, 1);
    assert!(settled_block.iter().all(|&v| (v - 1.0).abs() < 1.0e-12));
    Ok(())
}

#[test]
fn one_pole_exponential_matches_time_constant_and_settles() -> Result<(), ZipperGuardError> {
    let mut cfg = SmootherConfig::one_pole_default(10.0, 0.0, 1.0);
    cfg.time_constant_basis = TimeConstantBasis::Tau632Percent;
    cfg.settle_criteria = SettleCriteria {
        abs_epsilon: 1.0e-5,
        rel_epsilon: 0.0,
    };
    let mut smoother = ParameterSmoother::new(cfg, 48_000.0, 0.0)?;
    let _ = smoother.set_target(1.0)?;

    let mut tau_block = vec![0.0; 480];
    let _ = smoother.process_block(&mut tau_block, None)?;
    let expected_tau = 1.0 - (-1.0_f64).exp();
    assert!((tau_block[479] - expected_tau).abs() < 2.0e-3);

    let mut settle_buf = vec![0.0; 8192];
    let rep = smoother.process_block(&mut settle_buf, None)?;
    assert_eq!(rep.state_after, SmoothingState::Settled);
    assert!((smoother.current_value() - 1.0).abs() < 1.0e-12);

    let coeff_tau = compute_one_pole_coeff(10.0, 48_000.0, TimeConstantBasis::Tau632Percent)?;
    let coeff_99 = compute_one_pole_coeff(10.0, 48_000.0, TimeConstantBasis::Settling99Percent)?;
    let coeff_60db = compute_one_pole_coeff(10.0, 48_000.0, TimeConstantBasis::Decay60Db)?;
    assert!(coeff_tau < coeff_99 && coeff_99 < coeff_60db);
    assert_eq!(
        default_time_constant_basis_code(TimeConstantBasis::Decay60Db),
        3
    );
    Ok(())
}

#[test]
fn log_frequency_hz_interpolates_geometrically_and_rejects_non_positive()
-> Result<(), ZipperGuardError> {
    let mid = log_frequency_interpolate(100.0, 400.0, 0.5)?;
    assert!((mid - 200.0).abs() < 1.0e-9);

    let cfg = SmootherConfig::log_frequency_hz(10.0, 20.0, 20_000.0);
    let mut smoother = ParameterSmoother::new(cfg, 48_000.0, 100.0)?;
    let _ = smoother.set_target(1600.0)?;
    let mut buf = vec![0.0; 480];
    let _ = smoother.process_block(&mut buf, None)?;
    assert!((buf[239] - 400.0).abs() < 1.0e-6);
    assert!((buf[479] - 1600.0).abs() < 1.0e-6);
    assert!(smoother.is_settled());

    let bad_cfg = SmootherConfig::log_frequency_hz(10.0, 0.0, 20_000.0);
    let err = ParameterSmoother::new(bad_cfg, 48_000.0, 100.0);
    assert!(matches!(
        err,
        Err(ZipperGuardError::LogFrequencyRequiresPositiveDomain { .. })
    ));
    Ok(())
}

#[test]
fn cosine_s_curve_has_zero_endpoint_slope_and_symmetry() -> Result<(), ZipperGuardError> {
    assert!((cosine_s_curve_weight(0.0) - 0.0).abs() < 1.0e-12);
    assert!((cosine_s_curve_weight(0.5) - 0.5).abs() < 1.0e-12);
    assert!((cosine_s_curve_weight(1.0) - 1.0).abs() < 1.0e-12);

    let cfg = SmootherConfig::cosine_s_curve(10.0, 0.0, 1.0);
    let mut smoother = ParameterSmoother::new(cfg, 48_000.0, 0.0)?;
    let _ = smoother.set_target(1.0)?;
    let mut buf = vec![0.0; 480];
    let _ = smoother.process_block(&mut buf, None)?;

    let first_step = buf[0] - 0.0;
    let mid_step = buf[240] - buf[239];
    let last_step = buf[479] - buf[478];
    assert!(first_step < mid_step * 0.05);
    assert!(last_step < mid_step * 0.05);
    assert!((buf[239] - 0.5).abs() < 1.0e-6);
    assert!((buf[479] - 1.0).abs() < 1.0e-9);
    Ok(())
}

#[test]
fn zero_crossing_guard_defers_and_times_out_safely() -> Result<(), ZipperGuardError> {
    assert!(detect_zero_crossing(
        -0.2,
        0.1,
        ZeroCrossingPolarity::RisingOnly,
        1.0e-6
    ));
    assert!(!detect_zero_crossing(
        0.2,
        -0.1,
        ZeroCrossingPolarity::RisingOnly,
        1.0e-6
    ));

    let mut cfg = SmootherConfig::linear_gain(1.0);
    cfg.zero_crossing_policy = ZeroCrossingGuardPolicy::DeferUntilZeroCrossing {
        max_wait_samples: 8,
        polarity: ZeroCrossingPolarity::RisingOnly,
        crossing_epsilon: 1.0e-6,
    };
    let mut smoother = ParameterSmoother::new(cfg, 48_000.0, 0.0)?;
    let out = smoother.set_target(1.0)?;
    assert_eq!(out, TargetUpdateOutcome::DeferredForZeroCrossing);
    assert_eq!(smoother.state(), SmoothingState::WaitingZeroCrossing);

    let ref_sig = [-0.5, -0.4, -0.2, 0.15, 0.3, 0.4];
    let mut out_buf = vec![0.0; ref_sig.len()];
    let _ = smoother.process_block(&mut out_buf, Some(&ref_sig))?;
    assert!((out_buf[0] - 0.0).abs() < 1.0e-12);
    assert!((out_buf[2] - 0.0).abs() < 1.0e-12);
    assert!(out_buf[3] > 0.0);
    assert_eq!(smoother.metrics().zero_crossing_triggers, 1);

    let mut timeout_smoother = ParameterSmoother::new(cfg, 48_000.0, 0.0)?;
    let _ = timeout_smoother.set_target(1.0)?;
    let dc_sig = vec![0.8; 16];
    let _ = timeout_smoother.advance_block(16, Some(&dc_sig))?;
    assert_eq!(timeout_smoother.metrics().zero_crossing_timeouts, 1);
    assert!(timeout_smoother.current_value() > 0.0);
    Ok(())
}

#[test]
fn step_jump_guard_extends_ramp_and_clamps_slew_rate() -> Result<(), ZipperGuardError> {
    let mut cfg = SmootherConfig::linear_gain(1.0);
    cfg.step_guard = StepJumpGuardConfig {
        max_step_per_sample: Some(0.002),
        max_slew_rate_per_sec: None,
        large_jump_threshold: Some(0.5),
        min_large_jump_ramp_ms: 10.0,
        flush_subnormal_threshold: 1.0e-18,
    };
    let mut smoother = ParameterSmoother::new(cfg, 48_000.0, 0.0)?;
    let outcome = smoother.set_target(1.0)?;
    assert_eq!(
        outcome,
        TargetUpdateOutcome::RampStarted {
            total_samples: 480,
            large_step_extended: true,
        }
    );
    assert_eq!(smoother.metrics().large_step_extensions, 1);

    let mut buf = vec![0.0; 600];
    let _ = smoother.process_block(&mut buf, None)?;
    assert!(smoother.metrics().slew_clamps > 0);
    assert!(smoother.metrics().max_observed_step_delta <= 0.002 + 1.0e-12);
    assert!((buf[599] - 1.0).abs() < 1.0e-9);

    let mut xfade_cfg = SmootherConfig::linear_gain(0.0);
    xfade_cfg.zero_crossing_policy = ZeroCrossingGuardPolicy::CrossfadeOnLargeStep {
        min_ramp_samples: 64,
    };
    let mut xfade = ParameterSmoother::new(xfade_cfg, 48_000.0, 0.0)?;
    let xfade_out = xfade.set_target(1.0)?;
    assert_eq!(
        xfade_out,
        TargetUpdateOutcome::RampStarted {
            total_samples: 64,
            large_step_extended: true,
        }
    );
    xfade.snap_to(0.25)?;
    assert!(xfade.is_settled());
    assert!((xfade.current_value() - 0.25).abs() < 1.0e-12);
    Ok(())
}

#[test]
fn sample_rate_change_recalculates_time_constants_and_remaining_samples()
-> Result<(), ZipperGuardError> {
    let mut cfg = SmootherConfig::one_pole_default(10.0, 0.0, 1.0);
    cfg.sample_rate_change_policy = SampleRateChangePolicy::PreserveRemainingTime;
    let mut smoother = ParameterSmoother::new(cfg, 48_000.0, 0.0)?;
    let _ = smoother.set_target(1.0)?;
    let _ = smoother.advance_block(240, None)?;
    let rem_before_ms = smoother.remaining_time_ms();
    assert!((rem_before_ms - 5.0).abs() < 0.05);

    let recalc = smoother.set_sample_rate(96_000.0)?;
    assert_eq!(recalc.old_sample_rate_hz, 48_000.0);
    assert_eq!(recalc.new_sample_rate_hz, 96_000.0);
    assert!(recalc.new_one_pole_coeff < recalc.old_one_pole_coeff);
    assert_eq!(recalc.old_remaining_samples, 240);
    assert_eq!(recalc.new_remaining_samples, 480);
    assert!((smoother.remaining_time_ms() - 5.0).abs() < 0.05);

    let mut ratio_cfg = SmootherConfig::linear_gain(10.0);
    ratio_cfg.sample_rate_change_policy = SampleRateChangePolicy::PreserveProgressRatio;
    let mut ratio_smoother = ParameterSmoother::new(ratio_cfg, 48_000.0, 0.0)?;
    let _ = ratio_smoother.set_target(1.0)?;
    let _ = ratio_smoother.advance_block(240, None)?;
    let ratio_rep = ratio_smoother.set_sample_rate(96_000.0)?;
    assert_eq!(ratio_rep.new_remaining_samples, 480);

    let mut snap_cfg = SmootherConfig::linear_gain(10.0);
    snap_cfg.sample_rate_change_policy = SampleRateChangePolicy::SnapToTarget;
    let mut snap_smoother = ParameterSmoother::new(snap_cfg, 48_000.0, 0.0)?;
    let _ = snap_smoother.set_target(0.8)?;
    let snap_rep = snap_smoother.set_sample_rate(44_100.0)?;
    assert_eq!(snap_rep.state_after, SmoothingState::Settled);
    assert!((snap_smoother.current_value() - 0.8).abs() < 1.0e-12);
    Ok(())
}

#[test]
fn scheduler_orchestrates_multi_mode_slots_and_deterministic_snapshot()
-> Result<(), ZipperGuardError> {
    let mut sched = ZipperGuardScheduler::new(48_000.0)?;
    let gain_slot = ParameterSlotId(1);
    let freq_slot = ParameterSlotId(2);
    let pan_slot = ParameterSlotId(3);

    sched.register_slot(gain_slot, SmootherConfig::linear_gain(2.0), 0.5)?;
    sched.register_slot(
        freq_slot,
        SmootherConfig::log_frequency_hz(2.0, 20.0, 20_000.0),
        200.0,
    )?;
    sched.register_slot(
        pan_slot,
        SmootherConfig::cosine_s_curve(2.0, -1.0, 1.0),
        0.0,
    )?;

    let _ = sched.schedule_change(
        gain_slot,
        16,
        1.0,
        Some(SmoothingMode::CosineSCurve),
        Some(2.0),
    )?;
    let _ = sched.schedule_change(freq_slot, 0, 800.0, None, None)?;

    let mut outputs = BTreeMap::new();
    let summary1 = sched.process_block_into(128, None, &mut outputs)?;
    assert_eq!(summary1.applied_events, 2);
    assert_eq!(summary1.skipped_settled_slots, 1);
    assert_eq!(summary1.active_slots_at_end, 0);
    assert!((outputs[&gain_slot][15] - 0.5).abs() < 1.0e-12);
    assert!((outputs[&gain_slot][127] - 1.0).abs() < 1.0e-9);
    assert!((outputs[&freq_slot][127] - 800.0).abs() < 1.0e-6);
    assert!((outputs[&pan_slot][127] - 0.0).abs() < 1.0e-12);

    let summary2 = sched.process_block_into(128, None, &mut outputs)?;
    assert_eq!(summary2.skipped_settled_slots, 3);
    assert_eq!(summary2.total_samples_computed, 0);
    assert_eq!(summary2.total_samples_skipped, 384);

    let audit = sched.set_sample_rate(96_000.0)?;
    assert_eq!(audit.recalculated_slots, 3);

    let snap = sched.snapshot();
    let diag = sched.diagnostic_report();
    assert_eq!(snap.slot_count, 3);
    assert_eq!(snap.settled_slot_count, 3);
    assert_eq!(snap.fingerprint_fnv1a64, diag.fingerprint_fnv1a64);
    assert!(diag.summary_zh.contains("拉链噪声防护调度器"));
    assert_eq!(diag.slot_lines_zh.len(), 3);

    sched.unregister_slot(pan_slot)?;
    assert_eq!(sched.slot_count(), 2);
    Ok(())
}

#[test]
fn error_messages_are_simplified_chinese_and_validate_boundaries() {
    let sr_err = ZipperGuardScheduler::new(100.0);
    assert!(matches!(
        sr_err,
        Err(ZipperGuardError::InvalidSampleRate(_))
    ));
    if let Err(err) = sr_err {
        assert!(err.to_string().contains("采样率"));
    }

    let mut cfg = SmootherConfig::linear_gain(10.0);
    cfg.min_value = 2.0;
    cfg.max_value = 1.0;
    let range_err = ParameterSmoother::new(cfg, 48_000.0, 1.5);
    assert!(matches!(
        range_err,
        Err(ZipperGuardError::InvalidRange { .. })
    ));
    if let Err(err) = range_err {
        assert!(err.to_string().contains("参数范围非法"));
    }

    let nan_res = ParameterSmoother::new(SmootherConfig::linear_gain(10.0), 48_000.0, f64::NAN);
    assert!(matches!(
        nan_res,
        Err(ZipperGuardError::NonFiniteValue { .. })
    ));
    if let Err(err) = nan_res {
        assert!(err.to_string().contains("非有限数值"));
    }
}
