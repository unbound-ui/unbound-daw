use super::{
    AsymmetricSlewConfig, AsymmetricSlewLimiter, ChannelLinkMode, DeclickGuardConfig,
    PhysicalParamRange, SlewCurveShape, SlewLimiterError, exponential_alpha_for_rate,
    normalized_rate_to_time_ms, time_ms_to_normalized_rate,
};

fn make_default_config(shape: SlewCurveShape, channel_count: usize) -> AsymmetricSlewConfig {
    AsymmetricSlewConfig {
        sample_rate_hz: 1000.0,
        rise_rate_norm_per_sec: 100.0,
        fall_rate_norm_per_sec: 20.0,
        shape,
        channel_count,
        link_mode: ChannelLinkMode::Independent,
        declick_guard: DeclickGuardConfig {
            jump_threshold_norm: 0.4,
            max_step_delta_norm: 0.05,
            enabled: true,
        },
        convergence_epsilon: 1e-6,
    }
}

#[test]
fn physical_range_and_rate_conversion() -> Result<(), SlewLimiterError> {
    let range = PhysicalParamRange::new(-60.0, 6.0)?;
    assert!((range.min_value() - (-60.0)).abs() < 1e-12);
    assert!((range.max_value() - 6.0).abs() < 1e-12);
    assert!((range.span() - 66.0).abs() < 1e-12);

    let norm = range.normalize(-27.0)?;
    assert!((norm - 0.5).abs() < 1e-12);
    let phys = range.denormalize(norm)?;
    assert!((phys - (-27.0)).abs() < 1e-12);

    let norm_rate = range.physical_rate_to_normalized(33.0)?;
    assert!((norm_rate - 0.5).abs() < 1e-12);
    let phys_rate = range.normalized_rate_to_physical(norm_rate)?;
    assert!((phys_rate - 33.0).abs() < 1e-12);

    let rate_from_ms = time_ms_to_normalized_rate(250.0, 0.5)?;
    assert!((rate_from_ms - 2.0).abs() < 1e-12);
    let ms_back = normalized_rate_to_time_ms(rate_from_ms, 0.5)?;
    assert!((ms_back - 250.0).abs() < 1e-12);

    let alpha_zero = exponential_alpha_for_rate(0.0, 48000.0)?;
    assert_eq!(alpha_zero, 0.0);
    let alpha_pos = exponential_alpha_for_rate(10.0, 1000.0)?;
    assert!(alpha_pos > 0.0 && alpha_pos < 1.0);

    assert!(PhysicalParamRange::new(10.0, 10.0).is_err());
    assert!(PhysicalParamRange::new(f64::NAN, 1.0).is_err());
    assert!(range.normalize(f64::INFINITY).is_err());
    assert!(range.denormalize(f64::NEG_INFINITY).is_err());
    assert!(range.physical_rate_to_normalized(-1.0).is_err());
    assert!(range.normalized_rate_to_physical(-0.1).is_err());
    assert!(time_ms_to_normalized_rate(0.0, 1.0).is_err());
    assert!(time_ms_to_normalized_rate(100.0, 0.0).is_err());
    assert!(normalized_rate_to_time_ms(0.0, 1.0).is_err());
    assert!(normalized_rate_to_time_ms(1.0, 1.5).is_err());
    assert!(exponential_alpha_for_rate(10.0, 0.0).is_err());
    assert!(exponential_alpha_for_rate(-1.0, 1000.0).is_err());
    Ok(())
}

#[test]
fn linear_asymmetric_rise_and_fall() -> Result<(), SlewLimiterError> {
    let mut cfg = make_default_config(SlewCurveShape::Linear, 1);
    cfg.declick_guard.enabled = false;
    let mut limiter = AsymmetricSlewLimiter::new(cfg, 0.0)?;
    assert_eq!(limiter.config().shape, SlewCurveShape::Linear);

    let rise_targets = [1.0, 1.0, 1.0, 1.0];
    let rise_out = limiter.process_mono_block(&rise_targets)?;
    assert!((rise_out.trajectories[0][0] - 0.1).abs() < 1e-12);
    assert!((rise_out.trajectories[0][3] - 0.4).abs() < 1e-12);
    assert!((rise_out.channel_stats[0].max_rise_step - 0.1).abs() < 1e-12);
    assert_eq!(rise_out.channel_stats[0].clamped_samples, 4);

    let fall_targets = [0.0, 0.0, 0.0, 0.0];
    let fall_out = limiter.process_mono_block(&fall_targets)?;
    assert!((fall_out.trajectories[0][0] - 0.38).abs() < 1e-12);
    assert!((fall_out.trajectories[0][3] - 0.32).abs() < 1e-12);
    assert!((fall_out.channel_stats[0].max_fall_step - 0.02).abs() < 1e-12);
    assert!((fall_out.channel_stats[0].end_value - 0.32).abs() < 1e-12);
    assert!((fall_out.channel_stats[0].start_value - 0.4).abs() < 1e-12);
    Ok(())
}

#[test]
fn exponential_shape_and_runtime_switch() -> Result<(), SlewLimiterError> {
    let mut cfg = make_default_config(SlewCurveShape::Exponential, 1);
    cfg.declick_guard.enabled = false;
    let mut limiter = AsymmetricSlewLimiter::new(cfg, 0.0)?;
    let stab = limiter.validate_stability()?;
    assert!(stab.is_stable);
    assert!(stab.overshoot_free);
    assert!(!stab.declick_active);
    assert!(stab.rise_step_or_alpha > stab.fall_step_or_alpha);
    assert!(stab.max_effective_rise_step <= 1.0);
    assert!(stab.max_effective_fall_step <= 1.0);

    let step_up = limiter.process_frame(&[1.0])?;
    assert!(step_up[0] > 0.0 && step_up[0] < 1.0);
    let step_up_2 = limiter.process_frame(&[1.0])?;
    assert!(step_up_2[0] > step_up[0]);
    let delta_1 = step_up[0];
    let delta_2 = step_up_2[0] - step_up[0];
    assert!(delta_2 < delta_1);

    limiter.set_shape(SlewCurveShape::Linear);
    limiter.update_rates(50.0, 10.0)?;
    limiter.reset_all(0.5)?;
    assert!((limiter.current_value(0)? - 0.5).abs() < 1e-12);
    let linear_after = limiter.process_frame(&[1.0])?;
    assert!((linear_after[0] - 0.55).abs() < 1e-12);
    let linear_stab = limiter.validate_stability()?;
    assert!(linear_stab.is_stable);
    Ok(())
}

#[test]
fn declick_boundary_guard_limits_jump() -> Result<(), SlewLimiterError> {
    let cfg = make_default_config(SlewCurveShape::Linear, 1);
    let mut limiter = AsymmetricSlewLimiter::new(cfg, 0.0)?;
    let targets = [1.0, 1.0, 1.0, 1.0, 1.0];
    let out = limiter.process_block(&[&targets])?;
    let stats = &out.channel_stats[0];
    assert!(stats.declick_triggers >= 1);
    assert!(stats.max_jump_detected >= 0.9);
    assert!((stats.max_rise_step - 0.05).abs() < 1e-12);
    assert!((out.trajectories[0][0] - 0.05).abs() < 1e-12);
    assert!((out.trajectories[0][4] - 0.25).abs() < 1e-12);
    let stab = limiter.validate_stability()?;
    assert!(stab.declick_active);
    assert!((stab.max_effective_rise_step - 0.05).abs() < 1e-12);
    Ok(())
}

#[test]
fn multichannel_independent_follow_and_linked_modes() -> Result<(), SlewLimiterError> {
    let mut cfg = make_default_config(SlewCurveShape::Linear, 2);
    cfg.declick_guard.enabled = false;
    let mut limiter = AsymmetricSlewLimiter::new(cfg, 0.0)?;

    let ch0 = [1.0, 1.0];
    let ch1 = [0.1, 0.1];
    let indep = limiter.process_block(&[&ch0, &ch1])?;
    assert!((indep.trajectories[0][0] - 0.1).abs() < 1e-12);
    assert!((indep.trajectories[1][0] - 0.1).abs() < 1e-12);
    assert!((indep.trajectories[0][1] - 0.2).abs() < 1e-12);
    assert!((indep.trajectories[1][1] - 0.1).abs() < 1e-12);

    limiter.reset_all(0.0)?;
    limiter.set_link_mode(ChannelLinkMode::FollowLeader { leader_index: 0 })?;
    let follow_frame = limiter.process_frame(&[1.0, 0.0])?;
    assert!((follow_frame[0] - 0.1).abs() < 1e-12);
    assert!((follow_frame[1] - 0.1).abs() < 1e-12);
    let follow_block = limiter.process_block(&[&[1.0, 1.0], &[0.0, 0.0]])?;
    assert!((follow_block.trajectories[0][1] - follow_block.trajectories[1][1]).abs() < 1e-12);

    limiter.reset_channel(0, 0.0)?;
    limiter.reset_channel(1, 0.0)?;
    limiter.set_link_mode(ChannelLinkMode::LinkedMaxRatio)?;
    let linked_frame = limiter.process_frame(&[1.0, 0.5])?;
    assert!((linked_frame[0] - 0.1).abs() < 1e-12);
    assert!((linked_frame[1] - 0.05).abs() < 1e-12);
    limiter.reset_all(0.0)?;
    let linked_block = limiter.process_block(&[&[1.0, 1.0], &[0.5, 0.5]])?;
    assert!((linked_block.trajectories[0][0] - 0.1).abs() < 1e-12);
    assert!((linked_block.trajectories[1][0] - 0.05).abs() < 1e-12);
    Ok(())
}

#[test]
fn validation_and_chinese_error_messages() -> Result<(), SlewLimiterError> {
    let mut cfg = make_default_config(SlewCurveShape::Linear, 2);
    cfg.sample_rate_hz = -48000.0;
    let err = match AsymmetricSlewLimiter::new(cfg.clone(), 0.0) {
        Ok(_) => return Err(SlewLimiterError::EmptyBlock),
        Err(e) => e,
    };
    assert!(err.to_string().contains("采样率"));

    cfg.sample_rate_hz = 48000.0;
    cfg.channel_count = 0;
    assert!(AsymmetricSlewLimiter::new(cfg.clone(), 0.0).is_err());

    cfg.channel_count = 2;
    cfg.link_mode = ChannelLinkMode::FollowLeader { leader_index: 2 };
    assert!(AsymmetricSlewLimiter::new(cfg.clone(), 0.0).is_err());

    cfg.link_mode = ChannelLinkMode::Independent;
    cfg.rise_rate_norm_per_sec = -5.0;
    assert!(AsymmetricSlewLimiter::new(cfg.clone(), 0.0).is_err());

    cfg.rise_rate_norm_per_sec = 5.0;
    cfg.fall_rate_norm_per_sec = f64::NAN;
    assert!(AsymmetricSlewLimiter::new(cfg.clone(), 0.0).is_err());

    cfg.fall_rate_norm_per_sec = 5.0;
    cfg.declick_guard.jump_threshold_norm = -0.1;
    assert!(AsymmetricSlewLimiter::new(cfg.clone(), 0.0).is_err());

    cfg.declick_guard.jump_threshold_norm = 0.2;
    cfg.declick_guard.max_step_delta_norm = 0.0;
    assert!(AsymmetricSlewLimiter::new(cfg.clone(), 0.0).is_err());

    cfg.declick_guard.max_step_delta_norm = 0.05;
    cfg.convergence_epsilon = 0.5;
    assert!(AsymmetricSlewLimiter::new(cfg.clone(), 0.0).is_err());

    let valid_cfg = make_default_config(SlewCurveShape::Linear, 2);
    assert!(AsymmetricSlewLimiter::new(valid_cfg.clone(), f64::NAN).is_err());
    let mut limiter = AsymmetricSlewLimiter::new(valid_cfg, 0.0)?;
    assert!(limiter.current_value(5).is_err());
    assert!(limiter.reset_all(f64::NAN).is_err());
    assert!(limiter.reset_channel(5, 0.2).is_err());
    assert!(limiter.reset_channel(0, f64::INFINITY).is_err());
    assert!(
        limiter
            .set_link_mode(ChannelLinkMode::FollowLeader { leader_index: 5 })
            .is_err()
    );
    assert!(limiter.update_rates(-1.0, 1.0).is_err());
    assert!(limiter.update_rates(1.0, -1.0).is_err());
    assert!(limiter.process_frame(&[0.5]).is_err());
    assert!(limiter.process_frame(&[f64::NAN, 0.5]).is_err());
    assert!(limiter.process_block(&[&[0.1]]).is_err());
    assert!(limiter.process_block(&[&[], &[]]).is_err());
    assert!(limiter.process_block(&[&[0.1, 0.2], &[0.1]]).is_err());
    assert!(limiter.process_block(&[&[f64::NAN], &[0.1]]).is_err());

    let sample_errors = [
        SlewLimiterError::InvalidSampleRate { value: -1.0 },
        SlewLimiterError::InvalidChannelCount { count: 0 },
        SlewLimiterError::InvalidChannelIndex { index: 3, count: 2 },
        SlewLimiterError::InvalidLeaderIndex {
            leader_index: 2,
            count: 2,
        },
        SlewLimiterError::InvalidRange {
            min_value: 2.0,
            max_value: 1.0,
        },
        SlewLimiterError::InvalidRate {
            field: "上升斜率速率",
            value: -1.0,
        },
        SlewLimiterError::InvalidTimeMs { value: 0.0 },
        SlewLimiterError::InvalidDeltaNorm { value: 2.0 },
        SlewLimiterError::InvalidDeclickLimit { value: 0.0 },
        SlewLimiterError::InvalidJumpThreshold { value: -0.1 },
        SlewLimiterError::InvalidEpsilon { value: 0.5 },
        SlewLimiterError::NonFiniteValue { field: "目标值" },
        SlewLimiterError::BlockChannelMismatch {
            expected: 2,
            actual: 1,
        },
        SlewLimiterError::BlockLengthMismatch {
            expected: 4,
            actual: 2,
        },
        SlewLimiterError::EmptyBlock,
    ];
    for e in sample_errors {
        assert!(!e.to_string().is_empty());
    }
    Ok(())
}
