use super::*;

fn must_guard(config: OverloadPolicyConfig) -> AudioEngineOverloadGuard {
    match AudioEngineOverloadGuard::new(config) {
        Ok(guard) => guard,
        Err(err) => {
            assert!(false, "初始化过载保护器失败: {}", err);
            loop {}
        }
    }
}

fn must_process(
    guard: &mut AudioEngineOverloadGuard,
    telemetry: &AudioBlockTelemetry,
) -> BlockDecision {
    match guard.process_block(telemetry) {
        Ok(decision) => decision,
        Err(err) => {
            assert!(false, "处理音频块失败: {}", err);
            loop {}
        }
    }
}

fn must_channel(
    id: &str,
    role: ChannelRole,
    priority: BypassPriority,
    load_permille: u16,
) -> ChannelProtectionNode {
    match ChannelProtectionNode::new(id, role, priority, load_permille) {
        Ok(node) => node,
        Err(err) => {
            assert!(false, "创建音频通路节点失败: {}", err);
            loop {}
        }
    }
}

#[test]
fn default_config_validates_and_computes_frame_counts() {
    let cfg = OverloadPolicyConfig::studio_default();
    assert_eq!(cfg.validate(), Ok(()));
    assert_eq!(cfg.block_duration_us(), 5_333);
    assert_eq!(cfg.fade_out_frames(), 720);
    assert_eq!(cfg.fade_in_frames(), 1_680);
}

#[test]
fn config_validation_rejects_invalid_parameters_with_chinese_errors() {
    let mut cfg = OverloadPolicyConfig::studio_default();
    cfg.sample_rate_hz = 1_000;
    let err = cfg.validate().err();
    assert!(matches!(
        err,
        Some(OverloadSpecError::InvalidSampleRate { .. })
    ));
    if let Some(e) = err {
        assert!(e.to_string().contains("采样率超出允许范围"));
    }

    let mut cfg2 = OverloadPolicyConfig::studio_default();
    cfg2.safe_resume_load_permille = 800;
    cfg2.warn_load_permille = 750;
    let err2 = cfg2.validate().err();
    assert!(matches!(
        err2,
        Some(OverloadSpecError::InvalidThresholdOrdering { .. })
    ));
    if let Some(e) = err2 {
        assert!(e.to_string().contains("负载阈值顺序无效"));
    }

    let mut cfg3 = OverloadPolicyConfig::studio_default();
    cfg3.backoff_multiplier_num = 1;
    cfg3.backoff_multiplier_den = 1;
    let err3 = cfg3.validate().err();
    assert!(matches!(
        err3,
        Some(OverloadSpecError::InvalidBackoffConfig { .. })
    ));
    if let Some(e) = err3 {
        assert!(e.to_string().contains("自动恢复退避配置无效"));
    }
}

#[test]
fn fade_curves_are_bounded_monotonic_and_click_free() {
    let curves = [
        FadeCurveKind::Linear,
        FadeCurveKind::CosineSCurve,
        FadeCurveKind::EqualPower,
        FadeCurveKind::Exponential,
    ];
    for curve in curves {
        assert!((curve.evaluate_gain_progress(0.0) - 0.0).abs() < 1e-12);
        assert!((curve.evaluate_gain_progress(1.0) - 1.0).abs() < 1e-12);
        let mut prev = 0.0;
        for step in 1..=20 {
            let t = (step as f64) / 20.0;
            let val = curve.evaluate_gain_progress(t);
            assert!(val >= prev - 1e-12);
            assert!(val <= 1.0 + 1e-12);
            prev = val;
        }
    }

    let mut buf = vec![1.0_f64; 64];
    AudioEngineOverloadGuard::apply_gain_ramp_to_buffer(
        1.0,
        0.0,
        FadeCurveKind::CosineSCurve,
        &mut buf,
    );
    assert!((buf[0] - 1.0).abs() < 1e-12);
    assert!(buf[63].abs() < 1e-12);
    for pair in buf.windows(2) {
        assert!((pair[0] - pair[1]).abs() < 0.05);
    }
}

#[test]
fn exponential_backoff_grows_caps_and_applies_deterministic_jitter() {
    let mut cfg = OverloadPolicyConfig::studio_default();
    cfg.jitter_permille = 0;
    assert_eq!(cfg.compute_backoff_ms(1, 42), 250);
    assert_eq!(cfg.compute_backoff_ms(2, 42), 500);
    assert_eq!(cfg.compute_backoff_ms(3, 42), 1_000);
    assert_eq!(cfg.compute_backoff_ms(4, 42), 2_000);
    assert_eq!(cfg.compute_backoff_ms(5, 42), 4_000);
    assert_eq!(cfg.compute_backoff_ms(6, 42), 8_000);
    assert_eq!(cfg.compute_backoff_ms(12, 42), 8_000);

    cfg.jitter_permille = 100;
    let a = cfg.compute_backoff_ms(3, 12_345);
    let b = cfg.compute_backoff_ms(3, 12_345);
    assert_eq!(a, b);
    assert!((900..=1_100).contains(&a));
}

#[test]
fn consecutive_dsp_overload_triggers_soft_mute_backoff_probe_and_fade_in() {
    let mut cfg = OverloadPolicyConfig::studio_default();
    cfg.jitter_permille = 0;
    cfg.fade_out_ms = 10;
    cfg.fade_in_ms = 10;
    cfg.consecutive_trip_blocks = 2;
    cfg.recovery_probe_blocks = 3;
    cfg.initial_backoff_ms = 200;
    cfg.stable_reset_window_ms = 1_000;

    let mut guard = must_guard(cfg);

    let d1 = must_process(&mut guard, &AudioBlockTelemetry::healthy(0, 256, 950));
    assert_eq!(d1.state, ProtectionState::Warning);
    assert!((d1.end_gain - 1.0).abs() < 1e-12);

    let d2 = must_process(&mut guard, &AudioBlockTelemetry::healthy(6, 256, 960));
    assert_eq!(d2.state, ProtectionState::FadingOut);
    assert!(d2.end_gain < 1.0 && d2.end_gain > 0.0);
    assert_eq!(d2.backoff_attempt, 1);

    let d3 = must_process(&mut guard, &AudioBlockTelemetry::healthy(12, 256, 960));
    assert_eq!(d3.state, ProtectionState::MutedBackoff);
    assert!(d3.end_gain.abs() < 1e-12);
    assert!(guard.state().is_audio_protected());

    let d4 = must_process(&mut guard, &AudioBlockTelemetry::healthy(100, 256, 300));
    assert_eq!(d4.state, ProtectionState::MutedBackoff);
    assert!(d4.end_gain.abs() < 1e-12);

    let d5 = must_process(&mut guard, &AudioBlockTelemetry::healthy(212, 256, 300));
    assert_eq!(d5.state, ProtectionState::RecoveryProbing);

    let d6 = must_process(&mut guard, &AudioBlockTelemetry::healthy(218, 256, 300));
    assert_eq!(d6.state, ProtectionState::RecoveryProbing);

    let d7 = must_process(&mut guard, &AudioBlockTelemetry::healthy(224, 256, 300));
    assert_eq!(d7.state, ProtectionState::FadingIn);

    let d8 = must_process(&mut guard, &AudioBlockTelemetry::healthy(230, 256, 300));
    assert_eq!(d8.state, ProtectionState::FadingIn);
    assert!(d8.end_gain > 0.0 && d8.end_gain < 1.0);

    let d9 = must_process(&mut guard, &AudioBlockTelemetry::healthy(236, 256, 300));
    assert_eq!(d9.state, ProtectionState::Normal);
    assert!((d9.end_gain - 1.0).abs() < 1e-12);
    assert_eq!(guard.snapshot().total_recoveries, 1);

    let d10 = must_process(&mut guard, &AudioBlockTelemetry::healthy(1_300, 256, 250));
    assert_eq!(d10.state, ProtectionState::Normal);
    assert_eq!(d10.backoff_attempt, 0);
    assert_eq!(d10.consecutive_trips, 0);
    assert!(
        d10.actions
            .contains(&ProtectionAction::ResetBackoffAfterStability)
    );
}

#[test]
fn xrun_burst_and_mid_fade_in_retrip_preserve_continuous_gain() {
    let mut cfg = OverloadPolicyConfig::studio_default();
    cfg.jitter_permille = 0;
    cfg.fade_out_ms = 10;
    cfg.fade_in_ms = 10;
    cfg.recovery_probe_blocks = 1;
    cfg.initial_backoff_ms = 100;
    cfg.xrun_burst_window_ms = 500;
    cfg.xrun_burst_trip_count = 2;

    let mut guard = must_guard(cfg);

    let mut t1 = AudioBlockTelemetry::healthy(10, 256, 400);
    t1.xrun_count = 1;
    let d1 = must_process(&mut guard, &t1);
    assert_eq!(d1.state, ProtectionState::Normal);
    assert_eq!(d1.recent_xrun_count, 1);

    let mut t2 = AudioBlockTelemetry::healthy(20, 256, 400);
    t2.xrun_count = 1;
    let d2 = must_process(&mut guard, &t2);
    assert_eq!(d2.state, ProtectionState::FadingOut);
    assert_eq!(d2.recent_xrun_count, 2);

    let d3 = must_process(&mut guard, &AudioBlockTelemetry::healthy(26, 256, 400));
    assert_eq!(d3.state, ProtectionState::MutedBackoff);

    let d4 = must_process(&mut guard, &AudioBlockTelemetry::healthy(600, 256, 300));
    assert_eq!(d4.state, ProtectionState::FadingIn);

    let d5 = must_process(&mut guard, &AudioBlockTelemetry::healthy(606, 256, 300));
    assert_eq!(d5.state, ProtectionState::FadingIn);
    let mid_gain = d5.end_gain;
    assert!(mid_gain > 0.0 && mid_gain < 1.0);

    let mut t6 = AudioBlockTelemetry::healthy(612, 256, 950);
    t6.deadline_missed = true;
    let d6 = must_process(&mut guard, &t6);
    assert_eq!(d6.state, ProtectionState::FadingOut);
    assert!((d6.start_gain - mid_gain).abs() < 1e-12);
    assert!(d6.end_gain < mid_gain);
    assert_eq!(d6.backoff_attempt, 2);
}

#[test]
fn load_shedding_preserves_critical_buses_and_restores_after_stability() {
    let mut cfg = OverloadPolicyConfig::studio_default();
    cfg.jitter_permille = 0;
    cfg.fade_out_ms = 5;
    cfg.fade_in_ms = 5;
    cfg.recovery_probe_blocks = 1;
    cfg.initial_backoff_ms = 100;
    cfg.stable_reset_window_ms = 500;
    cfg.consecutive_trip_blocks = 1;

    let mut guard = must_guard(cfg);
    assert_eq!(
        guard.register_channel(must_channel(
            "master",
            ChannelRole::MasterBus,
            BypassPriority::SheddableFirst,
            500,
        )),
        Ok(())
    );
    assert_eq!(
        guard.register_channel(must_channel(
            "reverb_aux",
            ChannelRole::AuxReturn,
            BypassPriority::SheddableFirst,
            250,
        )),
        Ok(())
    );
    assert_eq!(
        guard.register_channel(must_channel(
            "synth_pad",
            ChannelRole::InstrumentTrack,
            BypassPriority::SheddableNormal,
            200,
        )),
        Ok(())
    );

    let d1 = must_process(&mut guard, &AudioBlockTelemetry::healthy(0, 256, 950));
    assert_eq!(d1.state, ProtectionState::MutedBackoff);
    assert!(!d1.active_shed_channels.contains("master"));
    assert!(d1.active_shed_channels.contains("reverb_aux"));
    assert!(d1.active_shed_channels.contains("synth_pad"));

    let d2 = must_process(&mut guard, &AudioBlockTelemetry::healthy(150, 256, 300));
    assert_eq!(d2.state, ProtectionState::FadingIn);
    let d3 = must_process(&mut guard, &AudioBlockTelemetry::healthy(156, 256, 300));
    assert_eq!(d3.state, ProtectionState::Normal);

    let d4 = must_process(&mut guard, &AudioBlockTelemetry::healthy(700, 256, 300));
    assert!(d4.active_shed_channels.is_empty());
    assert!(
        d4.actions
            .iter()
            .any(|act| matches!(act, ProtectionAction::RestoreChannels { .. }))
    );
}

#[test]
fn repeated_trips_latch_fault_until_manual_unlatch_or_reset() {
    let mut cfg = OverloadPolicyConfig::studio_default();
    cfg.jitter_permille = 0;
    cfg.fade_out_ms = 5;
    cfg.fade_in_ms = 5;
    cfg.recovery_probe_blocks = 2;
    cfg.initial_backoff_ms = 50;
    cfg.max_consecutive_trips_before_latch = 2;
    cfg.consecutive_trip_blocks = 1;

    let mut guard = must_guard(cfg);

    let d1 = must_process(&mut guard, &AudioBlockTelemetry::healthy(0, 256, 960));
    assert_eq!(d1.state, ProtectionState::MutedBackoff);
    assert_eq!(d1.consecutive_trips, 1);

    let d2 = must_process(&mut guard, &AudioBlockTelemetry::healthy(60, 256, 400));
    assert_eq!(d2.state, ProtectionState::RecoveryProbing);

    let d3 = must_process(&mut guard, &AudioBlockTelemetry::healthy(66, 256, 850));
    assert_eq!(d3.state, ProtectionState::LatchedFault);
    assert_eq!(d3.consecutive_trips, 2);

    let d4 = must_process(&mut guard, &AudioBlockTelemetry::healthy(5_000, 256, 100));
    assert_eq!(d4.state, ProtectionState::LatchedFault);
    assert!(d4.end_gain.abs() < 1e-12);

    let unlatch = guard.manual_unlatch_and_probe(5_010);
    assert!(unlatch.is_ok());
    assert_eq!(guard.state(), ProtectionState::RecoveryProbing);

    assert_eq!(guard.manual_reset(5_020), Ok(()));
    assert_eq!(guard.state(), ProtectionState::Normal);
    assert!((guard.current_gain() - 1.0).abs() < 1e-12);
}

#[test]
fn rejects_timestamp_regression_and_duplicate_or_unknown_channels() {
    let mut guard = must_guard(OverloadPolicyConfig::studio_default());
    let _ = must_process(&mut guard, &AudioBlockTelemetry::healthy(100, 256, 200));

    let err = guard.process_block(&AudioBlockTelemetry::healthy(99, 256, 200));
    assert!(matches!(
        err,
        Err(OverloadSpecError::TimestampRegression {
            previous_ms: 100,
            current_ms: 99
        })
    ));

    let ch = must_channel(
        "vox",
        ChannelRole::AudioTrack,
        BypassPriority::SheddableNormal,
        100,
    );
    assert_eq!(guard.register_channel(ch.clone()), Ok(()));
    assert!(matches!(
        guard.register_channel(ch),
        Err(OverloadSpecError::DuplicateChannelId { .. })
    ));
    assert!(matches!(
        guard.unregister_channel("missing"),
        Err(OverloadSpecError::UnknownChannelId { .. })
    ));
}
