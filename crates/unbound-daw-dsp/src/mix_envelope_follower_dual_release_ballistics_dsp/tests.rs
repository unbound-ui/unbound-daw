use super::{
    BallisticsConfig, BallisticsError, BallisticsGainTracker, BallisticsPreset, DetectionMode,
    DualReleaseEnvelopeFollower, GainComputerConfig, NonFinitePolicy, ReleaseTopology,
    StereoLinkMode, compute_gain_reduction_db, db_to_linear, linear_to_db,
    settling_time_ms_to_coeff, time_constant_ms_to_coeff,
};

fn approx_eq(a: f64, b: f64, tol: f64) -> bool {
    let diff = if a >= b { a - b } else { b - a };
    diff <= tol
}

#[test]
fn config_validation_and_chinese_errors() {
    let bad_sr = BallisticsConfig::from_preset(BallisticsPreset::MasterGlue, 1_000.0);
    assert_eq!(bad_sr.err(), Some(BallisticsError::InvalidSampleRate));

    let bad_order = BallisticsConfig::default().with_release_ms(200.0, 50.0);
    assert_eq!(
        bad_order.validate().err(),
        Some(BallisticsError::ReleaseOrderMismatch)
    );

    let bad_hold = BallisticsConfig::default().with_hold_ms(-1.0);
    assert_eq!(
        bad_hold.validate().err(),
        Some(BallisticsError::InvalidHoldMs)
    );

    let bad_denorm = BallisticsConfig::default().with_denormal_threshold(1.0e-3);
    assert_eq!(
        bad_denorm.validate().err(),
        Some(BallisticsError::InvalidDenormalThreshold)
    );

    let msg = format!("{}", BallisticsError::ReleaseOrderMismatch);
    assert!(msg.contains("慢释放时间"));
    assert!(msg.contains("快释放时间"));
}

#[test]
fn presets_all_validate_at_common_rates() -> Result<(), BallisticsError> {
    let presets = [
        BallisticsPreset::VocalOpto,
        BallisticsPreset::DrumBusTransient,
        BallisticsPreset::MasterGlue,
        BallisticsPreset::BroadcastPeak,
        BallisticsPreset::BassLeveler,
        BallisticsPreset::FastSidechain,
    ];
    let rates = [44_100.0, 48_000.0, 96_000.0];
    let mut p_idx = 0usize;
    while p_idx < presets.len() {
        let mut r_idx = 0usize;
        while r_idx < rates.len() {
            let follower = DualReleaseEnvelopeFollower::from_preset(presets[p_idx], rates[r_idx])?;
            assert!(follower.coefficients().attack_coeff >= 0.0);
            assert!(
                follower.coefficients().fast_release_coeff
                    <= follower.coefficients().slow_release_coeff
            );
            r_idx += 1;
        }
        p_idx += 1;
    }
    Ok(())
}

#[test]
fn db_and_coeff_math_roundtrip() {
    let levels = [-60.0, -24.0, -12.0, -6.0, 0.0, 6.0];
    let mut idx = 0usize;
    while idx < levels.len() {
        let lin = db_to_linear(levels[idx]);
        let back = linear_to_db(lin);
        assert!(approx_eq(back, levels[idx], 1.0e-3));
        idx += 1;
    }
    let tc = time_constant_ms_to_coeff(10.0, 48_000.0);
    let sc = settling_time_ms_to_coeff(10.0, 48_000.0);
    assert!(tc > sc);
    assert!(tc > 0.99 && tc < 1.0);
    assert!(sc > 0.99 && sc < 1.0);
}

#[test]
fn hold_counter_latches_before_dual_release() -> Result<(), BallisticsError> {
    let cfg = BallisticsConfig::default()
        .with_attack_ms(0.1)
        .with_release_ms(5.0, 200.0)
        .with_hold_ms(1.0)
        .with_detection_mode(DetectionMode::Peak)
        .with_release_topology(ReleaseTopology::DecoupledParallel);
    let mut follower = DualReleaseEnvelopeFollower::new(cfg)?;
    let expected_hold = cfg.hold_samples();
    assert_eq!(expected_hold, 48);

    let peak_env = follower.process_mono_sample(1.0)?;
    assert!(peak_env > 0.1);
    let mut step = 0u32;
    while step < 20 {
        let _ = follower.process_mono_sample(1.0)?;
        step += 1;
    }
    let latched = follower.telemetry_left().envelope_linear;
    assert!(latched > 0.9);
    assert_eq!(
        follower.telemetry_left().hold_remaining_samples,
        expected_hold
    );

    let mut hold_step = 0u32;
    while hold_step < expected_hold {
        let env = follower.process_mono_sample(0.0)?;
        assert!(approx_eq(env, latched, 1.0e-12));
        hold_step += 1;
    }
    assert_eq!(follower.telemetry_left().hold_remaining_samples, 0);

    let after_release = follower.process_mono_sample(0.0)?;
    assert!(after_release < latched);
    Ok(())
}

#[test]
fn decoupled_dual_release_branches_separate() -> Result<(), BallisticsError> {
    let cfg = BallisticsConfig::default()
        .with_attack_ms(0.1)
        .with_release_ms(5.0, 300.0)
        .with_hold_ms(0.0)
        .with_fast_branch_weight(0.5)
        .with_detection_mode(DetectionMode::Peak)
        .with_release_topology(ReleaseTopology::DecoupledParallel);
    let mut follower = DualReleaseEnvelopeFollower::new(cfg)?;

    let mut i = 0usize;
    while i < 64 {
        let _ = follower.process_mono_sample(0.9)?;
        i += 1;
    }
    let mut j = 0usize;
    while j < 400 {
        let _ = follower.process_mono_sample(0.0)?;
        j += 1;
    }
    let t = follower.telemetry_left();
    assert!(t.fast_branch_linear < t.slow_branch_linear);
    assert!(t.envelope_linear > t.fast_branch_linear);
    assert!(t.envelope_linear < t.slow_branch_linear);
    Ok(())
}

#[test]
fn detection_modes_peak_mean_rms_ordering() -> Result<(), BallisticsError> {
    let make_follower =
        |mode: DetectionMode| -> Result<DualReleaseEnvelopeFollower, BallisticsError> {
            let cfg = BallisticsConfig::default()
                .with_attack_ms(0.2)
                .with_release_ms(10.0, 200.0)
                .with_hold_ms(0.0)
                .with_rms_window_ms(20.0)
                .with_detection_mode(mode);
            DualReleaseEnvelopeFollower::new(cfg)
        };
    let mut f_peak = make_follower(DetectionMode::Peak)?;
    let mut f_mean = make_follower(DetectionMode::AbsoluteMean)?;
    let mut f_rms = make_follower(DetectionMode::RootMeanSquare)?;

    let mut idx = 0usize;
    while idx < 2_000 {
        let x = if (idx / 8) % 2 == 0 { 1.0 } else { 0.0 };
        let _ = f_peak.process_mono_sample(x)?;
        let _ = f_mean.process_mono_sample(x)?;
        let _ = f_rms.process_mono_sample(x)?;
        idx += 1;
    }
    let peak_env = f_peak.telemetry_left().envelope_linear;
    let mean_env = f_mean.telemetry_left().envelope_linear;
    let rms_env = f_rms.telemetry_left().envelope_linear;
    assert!(peak_env > rms_env);
    assert!(rms_env > mean_env);
    assert!(approx_eq(mean_env, 0.5, 0.08));
    assert!(approx_eq(rms_env, 0.7071, 0.08));
    Ok(())
}

#[test]
fn denormal_flush_to_zero_and_non_finite_policy() -> Result<(), BallisticsError> {
    let cfg = BallisticsConfig::default()
        .with_attack_ms(0.1)
        .with_release_ms(2.0, 5.0)
        .with_hold_ms(0.0)
        .with_denormal_threshold(1.0e-12)
        .with_detection_mode(DetectionMode::Peak);
    let mut follower = DualReleaseEnvelopeFollower::new(cfg)?;

    let _ = follower.process_mono_sample(1.0)?;
    let mut i = 0usize;
    while i < 8_000 {
        let _ = follower.process_mono_sample(0.0)?;
        i += 1;
    }
    let t = follower.telemetry_left();
    assert_eq!(t.envelope_linear, 0.0);
    assert_eq!(t.fast_branch_linear, 0.0);
    assert_eq!(t.slow_branch_linear, 0.0);
    assert!(t.denormal_flush_count > 0);

    let env_nan = follower.process_mono_sample(f64::NAN)?;
    assert_eq!(env_nan, 0.0);
    assert_eq!(follower.total_non_finite_sanitized(), 1);

    let strict_cfg = cfg.with_non_finite_policy(NonFinitePolicy::RejectWithError);
    let mut strict_follower = DualReleaseEnvelopeFollower::new(strict_cfg)?;
    let err = strict_follower.process_mono_sample(f64::INFINITY);
    assert_eq!(err.err(), Some(BallisticsError::NonFiniteInputDetected));
    Ok(())
}

#[test]
fn stereo_link_and_independent_modes() -> Result<(), BallisticsError> {
    let base = BallisticsConfig::default()
        .with_attack_ms(0.5)
        .with_release_ms(15.0, 200.0)
        .with_hold_ms(0.0)
        .with_detection_mode(DetectionMode::Peak);

    let mut linked =
        DualReleaseEnvelopeFollower::new(base.with_stereo_link_mode(StereoLinkMode::MaxPeak))?;
    let (l1, r1) = linked.process_stereo_frame(0.8, 0.2)?;
    assert!(approx_eq(l1, r1, 1.0e-12));

    let mut indep =
        DualReleaseEnvelopeFollower::new(base.with_stereo_link_mode(StereoLinkMode::Independent))?;
    let (l2, r2) = indep.process_stereo_frame(0.8, 0.2)?;
    assert!(l2 > r2);

    let mut out_l = [0.0; 4];
    let mut out_r = [0.0; 2];
    let mismatch = indep.process_stereo_block(&[0.1; 4], &[0.1; 4], &mut out_l, &mut out_r);
    assert_eq!(
        mismatch.err(),
        Some(BallisticsError::StereoBufferLengthMismatch)
    );
    Ok(())
}

#[test]
fn gain_computer_and_tracker_soft_knee() -> Result<(), BallisticsError> {
    let gc = GainComputerConfig {
        threshold_db: -20.0,
        ratio: 4.0,
        knee_db: 6.0,
    };
    let below = compute_gain_reduction_db(-30.0, &gc)?;
    assert_eq!(below, 0.0);

    let at_thresh = compute_gain_reduction_db(-20.0, &gc)?;
    assert!(at_thresh > 0.0 && at_thresh < 2.0);

    let above = compute_gain_reduction_db(-8.0, &gc)?;
    assert!(approx_eq(above, 9.0, 1.0e-6));

    let mut tracker = BallisticsGainTracker::new(
        BallisticsConfig::from_preset(BallisticsPreset::FastSidechain, 48_000.0)?,
        gc,
    )?;
    let mut idx = 0usize;
    let mut last_gr = 0.0;
    while idx < 256 {
        last_gr = tracker.process_sidechain_gain_reduction_db(0.9, 0.9)?;
        idx += 1;
    }
    assert!(last_gr > 5.0);
    let lin_gain = tracker.process_sidechain_linear_gain(0.9, 0.9)?;
    assert!(lin_gain > 0.0 && lin_gain < 1.0);
    Ok(())
}

#[test]
fn cascaded_and_program_adaptive_topologies() -> Result<(), BallisticsError> {
    let cfg_cascade = BallisticsConfig::default()
        .with_attack_ms(0.2)
        .with_release_ms(8.0, 240.0)
        .with_hold_ms(0.0)
        .with_detection_mode(DetectionMode::Peak)
        .with_release_topology(ReleaseTopology::CascadedDualStage);
    let mut cascaded = DualReleaseEnvelopeFollower::new(cfg_cascade)?;
    let cfg_adaptive = cfg_cascade.with_release_topology(ReleaseTopology::ProgramAdaptiveCrest);
    let mut adaptive = DualReleaseEnvelopeFollower::new(cfg_adaptive)?;

    let mut idx = 0usize;
    while idx < 128 {
        let x = if idx % 32 == 0 { 1.0 } else { 0.05 };
        let _ = cascaded.process_mono_sample(x)?;
        let _ = adaptive.process_mono_sample(x)?;
        idx += 1;
    }
    assert!(cascaded.fnv1a_state_fingerprint() != 0);
    assert!(adaptive.telemetry_left().crest_factor_db > 0.0);
    assert!(adaptive.telemetry_left().effective_fast_mix >= 0.0);
    assert!(adaptive.telemetry_left().effective_fast_mix <= 1.0);
    Ok(())
}
