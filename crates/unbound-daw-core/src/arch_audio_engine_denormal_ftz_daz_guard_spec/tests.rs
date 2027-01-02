use super::{
    AntiDenormalConfig, AudioEngineDenormalGuard, AudioEngineGuardConfig, FaultKind,
    FloatPrecision, FtzDazMode, FtzDazPolicy, GatePhase, GuardSpecError, OverloadAction, RampCurve,
    SpeakerProtectionConfig, SubnormalClassification, classify_f32, classify_f64, dbfs_to_linear,
    evaluate_ramp_gain, flush_subnormal_f32, flush_subnormal_f64, linear_to_dbfs,
};

#[test]
fn subnormal_f32_and_f64_flushed_to_zero_without_affecting_normal_signal() {
    let sub_f32_pos = f32::MIN_POSITIVE * 0.5;
    let sub_f32_neg = -f32::MIN_POSITIVE * 0.25;
    let sub_f64_pos = f64::MIN_POSITIVE * 0.5;

    assert_eq!(
        classify_f32(sub_f32_pos),
        SubnormalClassification::Subnormal
    );
    assert_eq!(
        classify_f32(sub_f32_neg),
        SubnormalClassification::Subnormal
    );
    assert_eq!(classify_f32(0.25_f32), SubnormalClassification::Normal);
    assert_eq!(classify_f32(-0.0_f32), SubnormalClassification::Zero);
    assert_eq!(
        classify_f64(sub_f64_pos),
        SubnormalClassification::Subnormal
    );
    assert_eq!(classify_f64(f64::NAN), SubnormalClassification::NotANumber);
    assert_eq!(
        classify_f64(f64::NEG_INFINITY),
        SubnormalClassification::Infinite
    );

    let policy = FtzDazPolicy::default();
    let (cleaned_f32, flushed_f32) = flush_subnormal_f32(sub_f32_pos, &policy);
    assert!(flushed_f32);
    assert_eq!(cleaned_f32, 0.0_f32);
    assert!(!cleaned_f32.is_sign_negative());

    let (cleaned_neg_zero, flushed_zero) = flush_subnormal_f32(-0.0_f32, &policy);
    assert!(!flushed_zero);
    assert!(!cleaned_neg_zero.is_sign_negative());

    let (cleaned_f64, flushed_f64) = flush_subnormal_f64(sub_f64_pos, &policy);
    assert!(flushed_f64);
    assert_eq!(cleaned_f64, 0.0_f64);

    let mut config = AudioEngineGuardConfig::default();
    config.anti_denormal.enabled = false;
    let guard_res = AudioEngineDenormalGuard::new(config);
    assert!(guard_res.is_ok());
    let Ok(mut guard) = guard_res else {
        return;
    };
    assert!(guard.register_node("reverb_tail").is_ok());

    let mut left_f32 = [sub_f32_pos, 0.5_f32, sub_f32_neg, -0.25_f32];
    let mut right_f32 = [0.125_f32, sub_f32_pos, 0.0_f32, sub_f32_neg];
    let mut ch_f32 = [&mut left_f32[..], &mut right_f32[..]];
    let out_res = guard.process_block_f32("reverb_tail", &mut ch_f32);
    assert!(out_res.is_ok());
    let Ok(outcome) = out_res else {
        return;
    };

    assert_eq!(outcome.precision, FloatPrecision::F32);
    assert_eq!(outcome.subnormals_flushed, 4);
    assert_eq!(left_f32, [0.0_f32, 0.5_f32, 0.0_f32, -0.25_f32]);
    assert_eq!(right_f32, [0.125_f32, 0.0_f32, 0.0_f32, 0.0_f32]);
    assert_eq!(outcome.gate_phase_after, GatePhase::PassThrough);
}

#[test]
fn strict_threshold_ftz_flushes_ultra_low_floor_and_preserves_audible_signal() {
    let mut config = AudioEngineGuardConfig::default();
    config.anti_denormal.enabled = false;
    config.ftz_daz = FtzDazPolicy {
        mode: FtzDazMode::StrictThresholdFlush,
        f32_flush_threshold: 1.0e-30_f32,
        f64_flush_threshold: 1.0e-30_f64,
        normalize_negative_zero: true,
    };

    let guard_res = AudioEngineDenormalGuard::new(config);
    assert!(guard_res.is_ok());
    let Ok(mut guard) = guard_res else {
        return;
    };
    assert!(guard.register_node("filter_iir").is_ok());

    let mut ch0 = [5.0e-32_f64, -2.0e-31_f64, 1.0e-6_f64, -0.75_f64];
    let mut channels = [&mut ch0[..]];
    let out_res = guard.process_block_f64("filter_iir", &mut channels);
    assert!(out_res.is_ok());
    let Ok(outcome) = out_res else {
        return;
    };

    assert_eq!(outcome.precision, FloatPrecision::F64);
    assert_eq!(outcome.subnormals_flushed, 2);
    assert_eq!(ch0[0], 0.0_f64);
    assert_eq!(ch0[1], 0.0_f64);
    assert!((ch0[2] - 1.0e-6_f64).abs() < 1.0e-18);
    assert!((ch0[3] + 0.75_f64).abs() < 1.0e-18);
}

#[test]
fn anti_denormal_alternating_offset_injects_balanced_polarity_with_zero_dc_sum() {
    let mut config = AudioEngineGuardConfig::default();
    config.anti_denormal = AntiDenormalConfig {
        enabled: true,
        amplitude: 1.0e-20,
        alternate_polarity: true,
        quiet_floor_threshold: Some(1.0e-10),
    };

    let guard_res = AudioEngineDenormalGuard::new(config);
    assert!(guard_res.is_ok());
    let Ok(mut guard) = guard_res else {
        return;
    };
    assert!(guard.register_node("eq_shelf").is_ok());

    let mut buf = [0.0_f64; 8];
    let mut channels = [&mut buf[..]];
    let out_res = guard.process_block_f64("eq_shelf", &mut channels);
    assert!(out_res.is_ok());
    let Ok(outcome) = out_res else {
        return;
    };

    assert_eq!(outcome.anti_denormal_injections, 8);
    assert_eq!(buf[0], 1.0e-20_f64);
    assert_eq!(buf[1], -1.0e-20_f64);
    assert_eq!(buf[2], 1.0e-20_f64);
    assert_eq!(buf[3], -1.0e-20_f64);

    let dc_sum: f64 = buf.iter().sum();
    assert!(dc_sum.abs() < 1.0e-34);

    let mut loud_buf = [0.5_f64, 0.0_f64];
    let mut loud_ch = [&mut loud_buf[..]];
    let loud_res = guard.process_block_f64("eq_shelf", &mut loud_ch);
    assert!(loud_res.is_ok());
    let Ok(loud_out) = loud_res else {
        return;
    };
    assert_eq!(loud_out.anti_denormal_injections, 1);
    assert_eq!(loud_buf[0], 0.5_f64);
    assert_eq!(loud_buf[1].abs(), 1.0e-20_f64);
}

#[test]
fn nan_and_inf_faults_trigger_immediate_hard_mute_and_protect_speakers() {
    let mut config = AudioEngineGuardConfig::default();
    config.anti_denormal.enabled = false;
    config.speaker_protection = SpeakerProtectionConfig {
        overload_ceiling_dbfs: 24.0,
        overload_action: OverloadAction::HardMuteGate,
        mute_hold_frames: 4,
        recovery_ramp_frames: 4,
        ramp_curve: RampCurve::Linear,
        retrigger_on_fault_during_recovery: true,
    };

    let guard_res = AudioEngineDenormalGuard::new(config);
    assert!(guard_res.is_ok());
    let Ok(mut guard) = guard_res else {
        return;
    };
    assert!(guard.register_node("synth_osc").is_ok());

    let mut left = [0.25_f32, f32::NAN, 0.5_f32, f32::INFINITY, 0.5_f32];
    let mut right = [0.25_f32, 0.8_f32, 0.5_f32, 0.9_f32, 0.5_f32];
    let mut channels = [&mut left[..], &mut right[..]];
    let out_res = guard.process_block_f32("synth_osc", &mut channels);
    assert!(out_res.is_ok());
    let Ok(outcome) = out_res else {
        return;
    };

    assert!(outcome.mute_triggered);
    assert_eq!(outcome.nan_intercepted, 1);
    assert_eq!(outcome.inf_intercepted, 1);
    assert_eq!(left[0], 0.25_f32);
    assert_eq!(right[0], 0.25_f32);
    for idx in 1..5 {
        assert_eq!(left[idx], 0.0_f32);
        assert_eq!(right[idx], 0.0_f32);
        assert!(left[idx].is_finite());
        assert!(right[idx].is_finite());
    }
    assert_eq!(
        outcome.gate_phase_after,
        GatePhase::HardMuted {
            remaining_hold_frames: 3
        }
    );
}

#[test]
fn overload_spike_above_24_dbfs_triggers_hard_mute_and_soft_clip_mode_clamps() {
    let ceiling = dbfs_to_linear(24.0);
    assert!((ceiling - 15.848931924611133).abs() < 1.0e-9);
    assert!((linear_to_dbfs(ceiling) - 24.0).abs() < 1.0e-9);

    let mut hard_cfg = AudioEngineGuardConfig::default();
    hard_cfg.anti_denormal.enabled = false;
    hard_cfg.speaker_protection.overload_ceiling_dbfs = 24.0;
    hard_cfg.speaker_protection.overload_action = OverloadAction::HardMuteGate;
    hard_cfg.speaker_protection.mute_hold_frames = 2;

    let hard_res = AudioEngineDenormalGuard::new(hard_cfg);
    assert!(hard_res.is_ok());
    let Ok(mut hard_guard) = hard_res else {
        return;
    };
    assert!(hard_guard.register_node("bus_comp").is_ok());

    let mut hard_buf = [1.0_f64, 20.0_f64, 0.5_f64];
    let mut hard_ch = [&mut hard_buf[..]];
    let out_res = hard_guard.process_block_f64("bus_comp", &mut hard_ch);
    assert!(out_res.is_ok());
    let Ok(hard_out) = out_res else {
        return;
    };
    assert!(hard_out.mute_triggered);
    assert_eq!(hard_out.overload_spikes_intercepted, 1);
    assert_eq!(hard_buf, [1.0_f64, 0.0_f64, 0.0_f64]);

    let mut clip_cfg = hard_cfg;
    clip_cfg.speaker_protection.overload_action = OverloadAction::SoftClipAndWarn;
    let clip_res = AudioEngineDenormalGuard::new(clip_cfg);
    assert!(clip_res.is_ok());
    let Ok(mut clip_guard) = clip_res else {
        return;
    };
    assert!(clip_guard.register_node("bus_limiter").is_ok());

    let mut clip_buf = [1.0_f64, 25.0_f64, -30.0_f64];
    let mut clip_ch = [&mut clip_buf[..]];
    let clip_out_res = clip_guard.process_block_f64("bus_limiter", &mut clip_ch);
    assert!(clip_out_res.is_ok());
    let Ok(clip_out) = clip_out_res else {
        return;
    };
    assert!(!clip_out.mute_triggered);
    assert_eq!(clip_out.overload_spikes_intercepted, 2);
    assert!((clip_buf[1] - ceiling).abs() < 1.0e-9);
    assert!((clip_buf[2] + ceiling).abs() < 1.0e-9);
    assert_eq!(clip_out.gate_phase_after, GatePhase::PassThrough);
}

#[test]
fn hard_mute_hold_and_cosine_recovery_ramp_restores_signal_smoothly() {
    let mut config = AudioEngineGuardConfig::default();
    config.anti_denormal.enabled = false;
    config.speaker_protection = SpeakerProtectionConfig {
        overload_ceiling_dbfs: 24.0,
        overload_action: OverloadAction::HardMuteGate,
        mute_hold_frames: 2,
        recovery_ramp_frames: 4,
        ramp_curve: RampCurve::CosineSCurve,
        retrigger_on_fault_during_recovery: true,
    };

    let guard_res = AudioEngineDenormalGuard::new(config);
    assert!(guard_res.is_ok());
    let Ok(mut guard) = guard_res else {
        return;
    };
    assert!(guard.register_node("master_out").is_ok());

    let mut buf = [f64::NAN, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0];
    let mut channels = [&mut buf[..]];
    let out_res = guard.process_block_f64("master_out", &mut channels);
    assert!(out_res.is_ok());
    let Ok(outcome) = out_res else {
        return;
    };

    assert_eq!(buf[0], 0.0);
    assert_eq!(buf[1], 0.0);
    assert_eq!(buf[2], 0.0);

    let g1 = evaluate_ramp_gain(1, 4, RampCurve::CosineSCurve);
    let g2 = evaluate_ramp_gain(2, 4, RampCurve::CosineSCurve);
    let g3 = evaluate_ramp_gain(3, 4, RampCurve::CosineSCurve);
    assert!((buf[3] - g1).abs() < 1.0e-12);
    assert!((buf[4] - g2).abs() < 1.0e-12);
    assert!((buf[5] - g3).abs() < 1.0e-12);
    assert!((buf[6] - 1.0).abs() < 1.0e-12);
    assert!((buf[7] - 1.0).abs() < 1.0e-12);
    assert!(buf[3] > 0.0 && buf[3] < buf[4] && buf[4] < buf[5] && buf[5] < buf[6]);
    assert_eq!(outcome.gate_phase_after, GatePhase::PassThrough);

    let tel_res = guard.node_telemetry("master_out");
    assert!(tel_res.is_ok());
    let Ok(tel) = tel_res else {
        return;
    };
    assert_eq!(tel.hard_mute_triggers, 1);
    assert_eq!(tel.completed_recoveries, 1);
}

#[test]
fn fault_during_recovery_ramp_retriggers_hard_mute_hold() {
    let mut config = AudioEngineGuardConfig::default();
    config.anti_denormal.enabled = false;
    config.speaker_protection = SpeakerProtectionConfig {
        overload_ceiling_dbfs: 24.0,
        overload_action: OverloadAction::HardMuteGate,
        mute_hold_frames: 1,
        recovery_ramp_frames: 4,
        ramp_curve: RampCurve::Linear,
        retrigger_on_fault_during_recovery: true,
    };

    let guard_res = AudioEngineDenormalGuard::new(config);
    assert!(guard_res.is_ok());
    let Ok(mut guard) = guard_res else {
        return;
    };
    assert!(guard.register_node("delay_fx").is_ok());

    let mut buf = [f64::NAN, 1.0, 1.0, 50.0, 1.0, 1.0];
    let mut channels = [&mut buf[..]];
    let out_res = guard.process_block_f64("delay_fx", &mut channels);
    assert!(out_res.is_ok());
    let Ok(outcome) = out_res else {
        return;
    };

    assert_eq!(buf[0], 0.0);
    assert_eq!(buf[1], 0.0);
    assert!((buf[2] - 0.25).abs() < 1.0e-12);
    assert_eq!(buf[3], 0.0);
    assert_eq!(buf[4], 0.0);
    assert!((buf[5] - 0.25).abs() < 1.0e-12);
    assert_eq!(
        outcome.gate_phase_after,
        GatePhase::Recovering {
            completed_frames: 1,
            total_frames: 4,
        }
    );

    let tel_res = guard.node_telemetry("delay_fx");
    assert!(tel_res.is_ok());
    let Ok(tel) = tel_res else {
        return;
    };
    assert_eq!(tel.hard_mute_triggers, 2);
    assert_eq!(tel.completed_recoveries, 0);
}

#[test]
fn per_plugin_node_telemetry_report_isolates_faults_and_validates_errors() {
    let mut bad_cfg = AudioEngineGuardConfig::default();
    bad_cfg.sample_rate_hz = 0.0;
    let err_sr = AudioEngineDenormalGuard::new(bad_cfg);
    assert_eq!(err_sr.err(), Some(GuardSpecError::InvalidSampleRate));
    assert!(
        GuardSpecError::InvalidSampleRate
            .to_string()
            .contains("采样率")
    );

    let mut bad_ramp = AudioEngineGuardConfig::default();
    bad_ramp.speaker_protection.recovery_ramp_frames = 0;
    assert_eq!(
        AudioEngineDenormalGuard::new(bad_ramp).err(),
        Some(GuardSpecError::InvalidRecoveryRampFrames)
    );

    let mut cfg = AudioEngineGuardConfig::default();
    cfg.anti_denormal.enabled = false;
    cfg.speaker_protection.mute_hold_frames = 8;
    let guard_res = AudioEngineDenormalGuard::new(cfg);
    assert!(guard_res.is_ok());
    let Ok(mut guard) = guard_res else {
        return;
    };
    assert_eq!(guard.config().sample_rate_hz, 48_000.0);

    assert_eq!(
        guard.register_node("   ").err(),
        Some(GuardSpecError::EmptyPluginNodeId)
    );
    assert!(guard.register_node("node_clean").is_ok());
    assert!(guard.register_node("node_faulty").is_ok());

    let mut empty_ch: [&mut [f32]; 0] = [];
    assert_eq!(
        guard.process_block_f32("node_clean", &mut empty_ch).err(),
        Some(GuardSpecError::EmptyAudioBlock)
    );

    let mut a = [0.1_f32, 0.2_f32];
    let mut b = [0.1_f32];
    let mut mismatch = [&mut a[..], &mut b[..]];
    assert_eq!(
        guard.process_block_f32("node_clean", &mut mismatch).err(),
        Some(GuardSpecError::ChannelBufferMismatch)
    );

    let mut unknown_buf = [0.0_f32; 2];
    let mut unknown_ch = [&mut unknown_buf[..]];
    assert_eq!(
        guard
            .process_block_f32("missing_node", &mut unknown_ch)
            .err(),
        Some(GuardSpecError::UnknownPluginNode(
            "missing_node".to_string()
        ))
    );

    let mut clean_buf = [0.25_f32, -0.5_f32, 0.125_f32];
    let mut clean_ch = [&mut clean_buf[..]];
    assert!(guard.process_block_f32("node_clean", &mut clean_ch).is_ok());

    let mut faulty_buf = [f32::MIN_POSITIVE * 0.5, f32::NAN, 0.2_f32];
    let mut faulty_ch = [&mut faulty_buf[..]];
    assert!(
        guard
            .process_block_f32("node_faulty", &mut faulty_ch)
            .is_ok()
    );

    let report = guard.build_telemetry_report();
    assert_eq!(report.total_nodes, 2);
    assert!(report.faulted_nodes.contains("node_faulty"));
    assert!(!report.faulted_nodes.contains("node_clean"));
    assert!(report.currently_muted_nodes.contains("node_faulty"));
    assert_eq!(report.total_subnormals_flushed, 1);
    assert_eq!(report.total_nan_faults, 1);
    assert_eq!(report.total_hard_mute_triggers, 1);

    let faulty_tel_opt = report.per_node.get("node_faulty");
    assert!(faulty_tel_opt.is_some());
    if let Some(faulty_tel) = faulty_tel_opt {
        assert_eq!(faulty_tel.last_fault, Some(FaultKind::NanDetected));
        assert_eq!(
            faulty_tel.fault_counts.get(&FaultKind::SubnormalFlushed),
            Some(&1)
        );
        assert_eq!(
            faulty_tel.fault_counts.get(&FaultKind::NanDetected),
            Some(&1)
        );
    }

    assert!(guard.reset_node("node_faulty").is_ok());
    assert_eq!(
        guard.node_gate_phase("node_faulty").ok(),
        Some(GatePhase::PassThrough)
    );
}
