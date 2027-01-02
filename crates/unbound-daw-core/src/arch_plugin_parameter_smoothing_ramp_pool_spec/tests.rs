use std::collections::BTreeMap;

use super::{
    DuplicateOffsetPolicy, ParameterChangeEvent, ParameterKey, ParameterSmoothingRampPool,
    PoolExhaustionPolicy, RampPoolConfig, RampSlotHandle, SmootherKind, SmootherProfile,
    SmoothingPoolError, compute_one_pole_coeff, compute_ramp_samples,
    estimate_one_pole_settling_samples,
};

fn assert_approx(actual: f64, target: f64, tol: f64) {
    let diff = (actual - target).abs();
    assert!(
        diff <= tol,
        "浮点断言失败：actual={}, target={}, diff={}, tol={}",
        actual,
        target,
        diff,
        tol
    );
}

fn make_pool(config: RampPoolConfig) -> ParameterSmoothingRampPool {
    match ParameterSmoothingRampPool::new(config) {
        Ok(pool) => pool,
        Err(err) => {
            assert!(false, "斜坡池初始化失败：{}", err);
            match ParameterSmoothingRampPool::new(RampPoolConfig::default()) {
                Ok(fallback) => fallback,
                Err(_) => loop {},
            }
        }
    }
}

#[test]
fn config_and_profile_validation() {
    let bad_configs = [
        RampPoolConfig {
            capacity: 0,
            ..RampPoolConfig::default()
        },
        RampPoolConfig {
            sample_rate_hz: 1_000.0,
            ..RampPoolConfig::default()
        },
        RampPoolConfig {
            max_block_frames: 0,
            ..RampPoolConfig::default()
        },
        RampPoolConfig {
            max_events_per_block: 0,
            ..RampPoolConfig::default()
        },
    ];
    for cfg in bad_configs {
        assert!(matches!(
            ParameterSmoothingRampPool::new(cfg),
            Err(SmoothingPoolError::InvalidConfig { .. })
        ));
    }

    let bad_profiles = [
        SmootherProfile {
            smoothing_time_ms: -1.0,
            ..SmootherProfile::default()
        },
        SmootherProfile {
            convergence_epsilon: 0.0,
            ..SmootherProfile::default()
        },
        SmootherProfile {
            convergence_hold_samples: 0,
            ..SmootherProfile::default()
        },
        SmootherProfile {
            exp_floor: -0.1,
            ..SmootherProfile::default()
        },
        SmootherProfile {
            min_value: 2.0,
            max_value: 1.0,
            ..SmootherProfile::default()
        },
    ];
    for p in bad_profiles {
        assert!(matches!(
            p.validate(),
            Err(SmoothingPoolError::InvalidConfig { .. })
        ));
    }
}

#[test]
fn linear_smoother_reaches_target_and_reclaims_slot() {
    let mut pool = make_pool(RampPoolConfig {
        capacity: 8,
        sample_rate_hz: 10_000.0,
        max_block_frames: 128,
        ..RampPoolConfig::default()
    });
    let key = ParameterKey::new(1, 10);
    assert!(
        pool.register_parameter(key, 0.0, SmootherProfile::linear(1.0, 0.0, 1.0))
            .is_ok()
    );

    let events = [ParameterChangeEvent::new(key, 0, 1.0)];
    let mut out = vec![0.0; 20];
    let res = pool.process_block_for_parameter(key, 20, &events, &mut out);
    assert!(res.is_ok());
    if let Ok(summary) = res {
        assert_eq!(summary.events_applied, 1);
        assert_eq!(summary.segments_rendered, 1);
        assert!(summary.converged_in_block);
        assert!(!summary.active_after_block);
    }
    assert_approx(out[0], 0.1, 1.0e-9);
    assert_approx(out[4], 0.5, 1.0e-9);
    assert_approx(out[9], 1.0, 1.0e-9);
    assert_approx(out[19], 1.0, 1.0e-9);
    assert_eq!(pool.active_count(), 0);
    assert_eq!(pool.free_count(), 8);
    assert_eq!(pool.metrics().total_allocations, 1);
    assert_eq!(pool.metrics().total_reclamations, 1);
    assert!(pool.audit_invariants().is_consistent);
}

#[test]
fn exponential_smoother_monotonic_including_zero_crossing() {
    let mut pool = make_pool(RampPoolConfig {
        capacity: 4,
        sample_rate_hz: 10_000.0,
        max_block_frames: 64,
        ..RampPoolConfig::default()
    });
    let key = ParameterKey::new(2, 20);
    assert!(
        pool.register_parameter(
            key,
            -0.5,
            SmootherProfile::exponential(2.0, -1.0, 1.0, 1.0e-3)
        )
        .is_ok()
    );

    let events = [ParameterChangeEvent::new(key, 0, 0.5)];
    let mut out = vec![0.0; 25];
    let res = pool.process_block_for_parameter(key, 25, &events, &mut out);
    assert!(res.is_ok());
    if let Ok(summary) = res {
        assert!(summary.converged_in_block);
        assert!(!summary.active_after_block);
    }
    for idx in 1..20 {
        assert!(out[idx] >= out[idx - 1]);
    }
    assert_approx(out[19], 0.5, 1.0e-6);
    assert_approx(out[24], 0.5, 1.0e-9);
    assert!(pool.audit_invariants().is_consistent);
}

#[test]
fn one_pole_low_pass_asymptotic_convergence_and_hold_samples() {
    let mut pool = make_pool(RampPoolConfig {
        capacity: 4,
        sample_rate_hz: 48_000.0,
        max_block_frames: 1024,
        ..RampPoolConfig::default()
    });
    let key = ParameterKey::new(3, 30);
    let mut profile = SmootherProfile::one_pole_low_pass(5.0, 0.0, 1.0);
    profile.convergence_epsilon = 1.0e-4;
    profile.convergence_hold_samples = 3;
    assert!(pool.register_parameter(key, 0.0, profile).is_ok());

    let est = estimate_one_pole_settling_samples(5.0, 48_000.0, 1.0, 1.0e-4);
    assert!(est > 100 && est < 600);

    let events = [ParameterChangeEvent::new(key, 0, 1.0)];
    let mut out = vec![0.0; 1024];
    let res = pool.process_block_for_parameter(key, 1024, &events, &mut out);
    assert!(res.is_ok());
    if let Ok(summary) = res {
        assert!(summary.converged_in_block);
        assert!(!summary.active_after_block);
    }
    assert!(out[0] > 0.0 && out[0] < 0.1);
    assert_approx(out[1023], 1.0, 1.0e-12);
    assert_eq!(pool.active_count(), 0);
    assert!(pool.audit_invariants().is_consistent);
}

#[test]
fn intra_block_multi_event_segmented_interpolation_and_retarget() {
    let mut pool = make_pool(RampPoolConfig {
        capacity: 8,
        sample_rate_hz: 10_000.0,
        max_block_frames: 128,
        duplicate_offset_policy: DuplicateOffsetPolicy::LastWins,
        ..RampPoolConfig::default()
    });
    let key = ParameterKey::new(4, 1);
    assert!(
        pool.register_parameter(key, 0.0, SmootherProfile::linear(1.0, 0.0, 10.0))
            .is_ok()
    );

    let events = [
        ParameterChangeEvent::new(key, 20, 4.0),
        ParameterChangeEvent::new(key, 10, 2.0),
        ParameterChangeEvent::new(key, 10, 5.0),
        ParameterChangeEvent::immediate(key, 35, 9.0),
    ];
    let mut out = vec![0.0; 40];
    let res = pool.process_block_for_parameter(key, 40, &events, &mut out);
    assert!(res.is_ok());
    if let Ok(summary) = res {
        assert_eq!(summary.events_applied, 3);
        assert_eq!(summary.segments_rendered, 4);
    }
    assert_approx(out[0], 0.0, 1.0e-9);
    assert_approx(out[9], 0.0, 1.0e-9);
    assert_approx(out[10], 0.5, 1.0e-9);
    assert_approx(out[19], 5.0, 1.0e-9);
    assert_approx(out[20], 4.9, 1.0e-9);
    assert_approx(out[29], 4.0, 1.0e-9);
    assert_approx(out[34], 4.0, 1.0e-9);
    assert_approx(out[35], 9.0, 1.0e-9);
    assert_approx(out[39], 9.0, 1.0e-9);
    assert!(pool.audit_invariants().is_consistent);
}

#[test]
fn duplicate_offset_policies_first_wins_and_reject() {
    let key = ParameterKey::new(5, 2);
    let profile = SmootherProfile::linear(1.0, 0.0, 10.0);
    let base_cfg = RampPoolConfig {
        capacity: 4,
        sample_rate_hz: 10_000.0,
        max_block_frames: 32,
        duplicate_offset_policy: DuplicateOffsetPolicy::FirstWins,
        ..RampPoolConfig::default()
    };
    let events = [
        ParameterChangeEvent::new(key, 0, 2.0),
        ParameterChangeEvent::new(key, 0, 8.0),
    ];
    let mut out = vec![0.0; 12];

    let mut first_pool = make_pool(base_cfg);
    assert!(first_pool.register_parameter(key, 0.0, profile).is_ok());
    assert!(
        first_pool
            .process_block_for_parameter(key, 12, &events, &mut out)
            .is_ok()
    );
    assert_approx(out[11], 2.0, 1.0e-9);

    let mut reject_pool = make_pool(RampPoolConfig {
        duplicate_offset_policy: DuplicateOffsetPolicy::RejectDuplicate,
        ..base_cfg
    });
    assert!(reject_pool.register_parameter(key, 0.0, profile).is_ok());
    assert!(matches!(
        reject_pool.process_block_for_parameter(key, 12, &events, &mut out),
        Err(SmoothingPoolError::DuplicateSampleOffset {
            sample_offset: 0,
            ..
        })
    ));
}

#[test]
fn pool_exhaustion_policies_reject_snap_and_evict() {
    let profile = SmootherProfile::linear(50.0, 0.0, 10.0);
    let k1 = ParameterKey::new(10, 1);
    let k2 = ParameterKey::new(10, 2);
    let k3 = ParameterKey::new(10, 3);
    let base_cfg = RampPoolConfig {
        capacity: 2,
        sample_rate_hz: 10_000.0,
        exhaustion_policy: PoolExhaustionPolicy::RejectNew,
        ..RampPoolConfig::default()
    };

    let mut reject_pool = make_pool(base_cfg);
    for k in [k1, k2, k3] {
        assert!(reject_pool.register_parameter(k, 0.0, profile).is_ok());
    }
    assert!(
        reject_pool
            .submit_immediate_target(ParameterChangeEvent::new(k1, 0, 5.0))
            .is_ok()
    );
    assert!(
        reject_pool
            .submit_immediate_target(ParameterChangeEvent::new(k2, 0, 1.0))
            .is_ok()
    );
    assert!(matches!(
        reject_pool.submit_immediate_target(ParameterChangeEvent::new(k3, 0, 8.0)),
        Err(SmoothingPoolError::PoolCapacityExhausted { capacity: 2, .. })
    ));

    let mut snap_pool = make_pool(RampPoolConfig {
        exhaustion_policy: PoolExhaustionPolicy::SnapNewImmediately,
        ..base_cfg
    });
    for k in [k1, k2, k3] {
        assert!(snap_pool.register_parameter(k, 0.0, profile).is_ok());
    }
    assert!(
        snap_pool
            .submit_immediate_target(ParameterChangeEvent::new(k1, 0, 5.0))
            .is_ok()
    );
    assert!(
        snap_pool
            .submit_immediate_target(ParameterChangeEvent::new(k2, 0, 1.0))
            .is_ok()
    );
    assert!(matches!(
        snap_pool.submit_immediate_target(ParameterChangeEvent::new(k3, 0, 8.0)),
        Ok(None)
    ));
    assert_eq!(snap_pool.metrics().fallback_immediate_snaps, 1);

    let mut evict_pool = make_pool(RampPoolConfig {
        exhaustion_policy: PoolExhaustionPolicy::EvictNearestConverged,
        ..base_cfg
    });
    for k in [k1, k2, k3] {
        assert!(evict_pool.register_parameter(k, 0.0, profile).is_ok());
    }
    assert!(
        evict_pool
            .submit_immediate_target(ParameterChangeEvent::new(k1, 0, 5.0))
            .is_ok()
    );
    assert!(
        evict_pool
            .submit_immediate_target(ParameterChangeEvent::new(k2, 0, 0.2))
            .is_ok()
    );
    assert!(matches!(
        evict_pool.submit_immediate_target(ParameterChangeEvent::new(k3, 0, 9.0)),
        Ok(Some(_))
    ));
    assert_eq!(evict_pool.metrics().evictions, 1);
    assert!(evict_pool.audit_invariants().is_consistent);
    if let Ok(s) = evict_pool.parameter_snapshot(k2) {
        assert!(!s.is_ramping);
        assert_approx(s.current_value, 0.2, 1.0e-9);
    }
}

#[test]
fn sample_rate_recalibration_preserves_physical_time_constant() {
    let mut pool = make_pool(RampPoolConfig {
        capacity: 8,
        sample_rate_hz: 48_000.0,
        max_block_frames: 1024,
        ..RampPoolConfig::default()
    });
    let lin_key = ParameterKey::new(20, 1);
    let lp_key = ParameterKey::new(20, 2);
    assert!(
        pool.register_parameter(lin_key, 0.0, SmootherProfile::linear(20.0, 0.0, 1.0))
            .is_ok()
    );
    assert!(
        pool.register_parameter(
            lp_key,
            0.0,
            SmootherProfile::one_pole_low_pass(10.0, 0.0, 1.0)
        )
        .is_ok()
    );

    let init_events = [
        ParameterChangeEvent::new(lin_key, 0, 1.0),
        ParameterChangeEvent::new(lp_key, 0, 1.0),
    ];
    let mut out_lin = vec![0.0; 480];
    let mut out_lp = vec![0.0; 120];
    assert!(
        pool.process_block_for_parameter(lin_key, 480, &init_events, &mut out_lin)
            .is_ok()
    );
    assert!(
        pool.process_block_for_parameter(lp_key, 120, &init_events, &mut out_lp)
            .is_ok()
    );

    let res = pool.recalibrate_sample_rate(96_000.0);
    assert!(res.is_ok());
    if let Ok(report) = res {
        assert_approx(report.old_sample_rate_hz, 48_000.0, 1.0e-9);
        assert_approx(report.new_sample_rate_hz, 96_000.0, 1.0e-9);
        assert_eq!(report.active_ramps_recalibrated, 2);
        assert!(report.max_remaining_time_drift_ms < 0.05);
    }
    assert_approx(pool.sample_rate_hz(), 96_000.0, 1.0e-9);

    if let Ok(snap) = pool.parameter_snapshot(lin_key) {
        assert_eq!(snap.remaining_samples, 960);
        assert_approx(snap.current_value, 0.5, 1.0e-6);
    }

    let mut out_after = vec![0.0; 960];
    let finish = pool.process_block_for_parameter(lin_key, 960, &[], &mut out_after);
    assert!(finish.is_ok());
    if let Ok(s) = finish {
        assert!(s.converged_in_block);
        assert_approx(s.final_value, 1.0, 1.0e-9);
    }
    assert!(pool.audit_invariants().is_consistent);
}

#[test]
fn generational_handle_validation_and_batch_processing() {
    let mut pool = make_pool(RampPoolConfig {
        capacity: 4,
        sample_rate_hz: 10_000.0,
        max_block_frames: 64,
        strict_registration: true,
        ..RampPoolConfig::default()
    });
    let k1 = ParameterKey::new(30, 1);
    let k2 = ParameterKey::new(30, 2);
    let profile = SmootherProfile::linear(1.0, 0.0, 1.0);

    assert!(pool.register_parameter(k1, 0.0, profile).is_ok());
    assert!(matches!(
        pool.register_parameter(k1, 0.0, profile),
        Err(SmoothingPoolError::RegistrationError {
            already_registered: true,
            ..
        })
    ));
    assert!(pool.register_parameter(k2, 1.0, profile).is_ok());
    assert!(matches!(
        pool.parameter_snapshot(ParameterKey::new(30, 99)),
        Err(SmoothingPoolError::RegistrationError {
            already_registered: false,
            ..
        })
    ));

    if let Ok(Some(handle)) = pool.submit_immediate_target(ParameterChangeEvent::new(k1, 0, 1.0)) {
        assert!(pool.inspect_handle(handle).is_ok());
        assert!(pool.reset_parameter_immediate(k1, 0.25).is_ok());
        assert!(matches!(
            pool.inspect_handle(handle),
            Err(SmoothingPoolError::InvalidSlotHandle { .. })
        ));
    } else {
        assert!(false, "应当成功分配槽位句柄");
    }

    assert!(matches!(
        pool.inspect_handle(RampSlotHandle::new(999, 1)),
        Err(SmoothingPoolError::InvalidSlotHandle { .. })
    ));

    let mut ev1 = ParameterChangeEvent::new(k1, 0, 0.75);
    ev1.override_smoothing_ms = Some(1.0);
    ev1.override_kind = Some(SmootherKind::Linear);
    let events = [ev1, ParameterChangeEvent::new(k2, 5, 0.0)];
    let mut outputs = BTreeMap::new();
    outputs.insert(k1, vec![0.0; 20]);
    let batch = pool.process_block_batch(20, &events, &mut outputs);
    assert!(batch.is_ok());
    if let Ok(report) = batch {
        assert_eq!(report.parameters_touched, 2);
        assert_eq!(report.total_events_applied, 2);
        assert_eq!(report.active_slots_after_block, 0);
    }
    assert_approx(outputs[&k1][19], 0.75, 1.0e-9);
    assert_eq!(compute_ramp_samples(0.0, 48_000.0), 0);
    assert_eq!(compute_ramp_samples(10.0, 48_000.0), 480);
    assert!(compute_one_pole_coeff(10.0, 48_000.0) > 0.9);
    assert_eq!(compute_one_pole_coeff(0.0, 48_000.0), 0.0);
    assert!(pool.audit_invariants().is_consistent);
}

#[test]
fn error_messages_are_chinese_and_boundary_errors_work() {
    let mut pool = make_pool(RampPoolConfig {
        capacity: 4,
        sample_rate_hz: 48_000.0,
        max_block_frames: 16,
        max_events_per_block: 2,
        ..RampPoolConfig::default()
    });
    let key = ParameterKey::new(40, 1);

    let mut small_buf = vec![0.0; 4];
    let buf_err = pool.process_block_for_parameter(key, 16, &[], &mut small_buf);
    assert!(matches!(
        buf_err,
        Err(SmoothingPoolError::OutputBufferTooSmall { .. })
    ));
    if let Err(err) = buf_err {
        assert!(err.to_string().contains("输出采样缓冲区长度不足"));
    }

    let mut ok_buf = vec![0.0; 16];
    let oob_err = pool.process_block_for_parameter(
        key,
        16,
        &[ParameterChangeEvent::new(key, 16, 0.5)],
        &mut ok_buf,
    );
    assert!(matches!(
        oob_err,
        Err(SmoothingPoolError::SampleOffsetOutOfBounds { .. })
    ));
    if let Err(err) = oob_err {
        assert!(err.to_string().contains("越界"));
    }

    let nan_err = pool.process_block_for_parameter(
        key,
        16,
        &[ParameterChangeEvent::new(key, 0, f64::NAN)],
        &mut ok_buf,
    );
    assert!(matches!(
        nan_err,
        Err(SmoothingPoolError::NonFiniteParameterValue { .. })
    ));
    if let Err(err) = nan_err {
        assert!(err.to_string().contains("非有限浮点数"));
    }

    let ov_err = pool.process_block_for_parameter(
        key,
        16,
        &[
            ParameterChangeEvent::new(key, 0, 0.1),
            ParameterChangeEvent::new(key, 1, 0.2),
            ParameterChangeEvent::new(key, 2, 0.3),
        ],
        &mut ok_buf,
    );
    assert!(matches!(
        ov_err,
        Err(SmoothingPoolError::BlockEventQueueOverflow { .. })
    ));
    if let Err(err) = ov_err {
        assert!(err.to_string().contains("超过预分配上限"));
    }
}
