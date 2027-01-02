use super::{
    DelayBoundState, DelayInterpolationMode, DopplerDelayLineConfig, DopplerDelayLineTracker,
    DopplerSpecError, ListenerMotion, MachClampState, PitchLimitState, SourceMotion, Vec3f64,
};

#[test]
fn config_defaults_and_validation() {
    let cfg = match DopplerDelayLineConfig::default_for_sample_rate(48_000) {
        Ok(c) => c,
        Err(err) => {
            assert_eq!(err.message_zh(), "");
            return;
        }
    };
    assert_eq!(cfg.sample_rate_hz, 48_000);
    assert!((cfg.max_safe_speed_mps() - 308.7).abs() < 1e-6);
    assert_eq!(
        cfg.delay_line_capacity_samples(),
        24_000 + DelayInterpolationMode::Lagrange4.required_guard_samples()
    );

    assert_eq!(
        DopplerDelayLineConfig::default_for_sample_rate(0),
        Err(DopplerSpecError::InvalidSampleRate { value: 0 })
    );

    let mut bad_mach = cfg;
    bad_mach.max_mach_ratio = 1.0;
    assert_eq!(
        bad_mach.validate(),
        Err(DopplerSpecError::InvalidMaxMachRatio { value: 1.0 })
    );

    let mut bad_bounds = cfg;
    bad_bounds.min_delay_seconds = 0.5;
    bad_bounds.max_delay_seconds = 0.2;
    assert_eq!(
        bad_bounds.validate(),
        Err(DopplerSpecError::InvalidDelayBounds {
            min_seconds: 0.5,
            max_seconds: 0.2
        })
    );

    let mut bad_alpha = cfg;
    bad_alpha.smoothing_alpha = 1.2;
    assert_eq!(
        bad_alpha.validate(),
        Err(DopplerSpecError::InvalidSmoothingAlpha { value: 1.2 })
    );
}

#[test]
fn stationary_source_has_zero_pitch_shift() {
    let cfg = match DopplerDelayLineConfig::default_for_sample_rate(48_000) {
        Ok(c) => c,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut tracker = match DopplerDelayLineTracker::new(cfg) {
        Ok(t) => t,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let listener = ListenerMotion::stationary_at_origin();
    let pos = Vec3f64 {
        x: 34.3,
        y: 0.0,
        z: 0.0,
    };
    assert!(tracker.register_source(1, pos, listener.position).is_ok());

    let eval = match tracker.evaluate_source(
        listener,
        SourceMotion {
            source_id: 1,
            position: pos,
            velocity: Vec3f64::zero(),
            doppler_scale_override: None,
        },
        0.01,
    ) {
        Ok(e) => e,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    assert_eq!(eval.mach_clamp_state, MachClampState::Stationary);
    assert_eq!(eval.pitch_limit_state, PitchLimitState::WithinRange);
    assert_eq!(eval.delay_bound_state, DelayBoundState::WithinBounds);
    assert!((eval.distance_meters - 34.3).abs() < 1e-9);
    assert!((eval.raw_delay_seconds - 0.1).abs() < 1e-9);
    assert!((eval.effective_pitch_ratio - 1.0).abs() < 1e-9);
    assert_eq!(eval.pitch_shift_semitones, 0.0);
    assert_eq!(eval.pitch_shift_cents, 0.0);
    assert!(eval.is_subsonic_protected);
    assert!(tracker.clamped_source_ids().is_empty());
}

#[test]
fn approaching_and_receding_subsonic_shift() {
    let cfg = match DopplerDelayLineConfig::default_for_sample_rate(48_000) {
        Ok(c) => c,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut tracker = match DopplerDelayLineTracker::new(cfg) {
        Ok(t) => t,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let listener = ListenerMotion::stationary_at_origin();
    let pos = Vec3f64 {
        x: 50.0,
        y: 0.0,
        z: 0.0,
    };
    assert!(tracker.register_source(10, pos, listener.position).is_ok());

    let approaching = match tracker.evaluate_source(
        listener,
        SourceMotion {
            source_id: 10,
            position: pos,
            velocity: Vec3f64 {
                x: -34.3,
                y: 0.0,
                z: 0.0,
            },
            doppler_scale_override: None,
        },
        0.01,
    ) {
        Ok(e) => e,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(
        approaching.mach_clamp_state,
        MachClampState::SubsonicNominal
    );
    assert!((approaching.clamped_mach_number - 0.1).abs() < 1e-9);
    assert!(approaching.effective_pitch_ratio > 1.1);
    assert!(approaching.pitch_shift_semitones > 1.5);

    let receding = match tracker.evaluate_source(
        listener,
        SourceMotion {
            source_id: 10,
            position: pos,
            velocity: Vec3f64 {
                x: 34.3,
                y: 0.0,
                z: 0.0,
            },
            doppler_scale_override: None,
        },
        0.01,
    ) {
        Ok(e) => e,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(receding.mach_clamp_state, MachClampState::SubsonicNominal);
    assert!((receding.clamped_mach_number + 0.1).abs() < 1e-9);
    assert!(receding.effective_pitch_ratio < 0.92);
    assert!(receding.pitch_shift_semitones < -1.5);
}

#[test]
fn supersonic_speed_triggers_mach_clamp_protection() {
    let cfg = match DopplerDelayLineConfig::default_for_sample_rate(96_000) {
        Ok(c) => c,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut tracker = match DopplerDelayLineTracker::new(cfg) {
        Ok(t) => t,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let listener = ListenerMotion::stationary_at_origin();
    let pos = Vec3f64 {
        x: 20.0,
        y: 0.0,
        z: 0.0,
    };
    assert!(tracker.register_source(2, pos, listener.position).is_ok());
    assert!(tracker.register_source(3, pos, listener.position).is_ok());

    let fast_in = match tracker.evaluate_source(
        listener,
        SourceMotion {
            source_id: 2,
            position: pos,
            velocity: Vec3f64 {
                x: -600.0,
                y: 0.0,
                z: 0.0,
            },
            doppler_scale_override: None,
        },
        0.005,
    ) {
        Ok(e) => e,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(fast_in.mach_clamp_state, MachClampState::ClampedApproaching);
    assert!((fast_in.clamped_mach_number - 0.9).abs() < 1e-9);
    assert!(fast_in.effective_pitch_ratio.is_finite());
    assert!(fast_in.is_subsonic_protected);

    let fast_out = match tracker.evaluate_source(
        listener,
        SourceMotion {
            source_id: 3,
            position: pos,
            velocity: Vec3f64 {
                x: 600.0,
                y: 0.0,
                z: 0.0,
            },
            doppler_scale_override: None,
        },
        0.005,
    ) {
        Ok(e) => e,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(fast_out.mach_clamp_state, MachClampState::ClampedReceding);
    assert!((fast_out.clamped_mach_number + 0.9).abs() < 1e-9);
    assert!(fast_out.effective_pitch_ratio.is_finite());
    assert!(tracker.clamped_source_ids().contains(&2));
    assert!(tracker.clamped_source_ids().contains(&3));
}

#[test]
fn pitch_shift_semitone_limit_is_enforced() {
    let mut cfg = match DopplerDelayLineConfig::default_for_sample_rate(48_000) {
        Ok(c) => c,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    cfg.max_pitch_shift_semitones = 12.0;
    let mut tracker = match DopplerDelayLineTracker::new(cfg) {
        Ok(t) => t,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let listener = ListenerMotion::stationary_at_origin();
    let pos = Vec3f64 {
        x: 30.0,
        y: 0.0,
        z: 0.0,
    };
    assert!(tracker.register_source(5, pos, listener.position).is_ok());

    let eval_up = match tracker.evaluate_source(
        listener,
        SourceMotion {
            source_id: 5,
            position: pos,
            velocity: Vec3f64 {
                x: -320.0,
                y: 0.0,
                z: 0.0,
            },
            doppler_scale_override: None,
        },
        0.01,
    ) {
        Ok(e) => e,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(eval_up.pitch_limit_state, PitchLimitState::ClampedUpper);
    assert!((eval_up.pitch_shift_semitones - 12.0).abs() < 1e-9);
    assert!((eval_up.effective_pitch_ratio - 2.0).abs() < 1e-9);
}

#[test]
fn block_evaluation_and_deterministic_fingerprint() {
    let cfg = match DopplerDelayLineConfig::default_for_sample_rate(48_000) {
        Ok(c) => c,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let listener = ListenerMotion::stationary_at_origin();
    let s1_pos = Vec3f64 {
        x: 15.0,
        y: 5.0,
        z: 0.0,
    };
    let s2_pos = Vec3f64 {
        x: -20.0,
        y: 10.0,
        z: 2.0,
    };
    let sources = [
        SourceMotion {
            source_id: 1,
            position: s1_pos,
            velocity: Vec3f64 {
                x: -40.0,
                y: 0.0,
                z: 0.0,
            },
            doppler_scale_override: None,
        },
        SourceMotion {
            source_id: 2,
            position: s2_pos,
            velocity: Vec3f64 {
                x: 10.0,
                y: -25.0,
                z: 0.0,
            },
            doppler_scale_override: Some(0.5),
        },
    ];

    let mut t1 = match DopplerDelayLineTracker::new(cfg) {
        Ok(t) => t,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut t2 = match DopplerDelayLineTracker::new(cfg) {
        Ok(t) => t,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert!(t1.register_source(1, s1_pos, listener.position).is_ok());
    assert!(t1.register_source(2, s2_pos, listener.position).is_ok());
    assert!(t2.register_source(2, s2_pos, listener.position).is_ok());
    assert!(t2.register_source(1, s1_pos, listener.position).is_ok());

    assert!(t1.evaluate_block(listener, &sources, 256).is_ok());
    assert!(t2.evaluate_block(listener, &sources, 256).is_ok());

    assert_eq!(
        t1.deterministic_fingerprint(),
        t2.deterministic_fingerprint()
    );
    let summary = t1.summary_report();
    assert_eq!(summary.total_sources, 2);
    assert_eq!(summary.fingerprint_fnv1a64, t1.deterministic_fingerprint());
}

#[test]
fn non_finite_inputs_and_lifecycle_errors_return_chinese_messages() {
    let cfg = match DopplerDelayLineConfig::default_for_sample_rate(48_000) {
        Ok(c) => c,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut tracker = match DopplerDelayLineTracker::new(cfg) {
        Ok(t) => t,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let err_nan = Vec3f64::new(f64::NAN, 0.0, 0.0);
    assert!(err_nan.is_err());
    if let Err(e) = err_nan {
        assert!(e.message_zh().contains("非有限"));
    }

    assert_eq!(
        tracker.register_source(0, Vec3f64::zero(), Vec3f64::zero()),
        Err(DopplerSpecError::InvalidSourceId { id: 0 })
    );
    assert!(
        tracker
            .register_source(7, Vec3f64::zero(), Vec3f64::zero())
            .is_ok()
    );
    assert_eq!(
        tracker.register_source(7, Vec3f64::zero(), Vec3f64::zero()),
        Err(DopplerSpecError::DuplicateSourceId { id: 7 })
    );
    assert!(tracker.remove_source(7).is_ok());
    assert_eq!(
        tracker.remove_source(7),
        Err(DopplerSpecError::SourceNotFound { id: 7 })
    );
}
