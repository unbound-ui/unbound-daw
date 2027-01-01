use super::{
    BeatDivision, EnvelopeFollowerConfig, EnvelopeFollowerState, EnvelopeRectificationMode,
    LfoConfig, LfoRateMode, LfoRuntimeState, LfoWaveform, LimitAuditOutcome, MacroSourceConfig,
    MatrixStepInput, ModulationMatrixEngine, ModulationMatrixError, ModulationPolarity,
    ModulationRoute, ModulationTargetSpec, TargetLimitMode, apply_target_limit,
    deterministic_sample_hold_bipolar,
};

fn approx_eq(actual: f64, expected: f64, tolerance: f64) -> bool {
    (actual - expected).abs() <= tolerance
}

#[test]
fn lfo_all_waveforms_and_deterministic_sample_and_hold() -> Result<(), String> {
    let sine = LfoConfig::new("lfo_sine", LfoWaveform::Sine, LfoRateMode::FreeHz(1.0));
    assert!(approx_eq(sine.evaluate_waveform_bipolar(0.0, 0), 0.0, 1e-9));
    assert!(approx_eq(
        sine.evaluate_waveform_bipolar(0.25, 0),
        1.0,
        1e-9
    ));
    assert!(approx_eq(
        sine.evaluate_waveform_bipolar(0.75, 0),
        -1.0,
        1e-9
    ));

    let tri = LfoConfig::new("lfo_tri", LfoWaveform::Triangle, LfoRateMode::FreeHz(1.0));
    assert!(approx_eq(tri.evaluate_waveform_bipolar(0.0, 0), 0.0, 1e-9));
    assert!(approx_eq(tri.evaluate_waveform_bipolar(0.25, 0), 1.0, 1e-9));
    assert!(approx_eq(tri.evaluate_waveform_bipolar(0.5, 0), 0.0, 1e-9));
    assert!(approx_eq(
        tri.evaluate_waveform_bipolar(0.75, 0),
        -1.0,
        1e-9
    ));

    let saw_up = LfoConfig::new("lfo_saw_up", LfoWaveform::SawUp, LfoRateMode::FreeHz(1.0));
    assert!(approx_eq(
        saw_up.evaluate_waveform_bipolar(0.0, 0),
        -1.0,
        1e-9
    ));
    assert!(approx_eq(
        saw_up.evaluate_waveform_bipolar(0.5, 0),
        0.0,
        1e-9
    ));

    let saw_down = LfoConfig::new(
        "lfo_saw_down",
        LfoWaveform::SawDown,
        LfoRateMode::FreeHz(1.0),
    );
    assert!(approx_eq(
        saw_down.evaluate_waveform_bipolar(0.0, 0),
        1.0,
        1e-9
    ));
    assert!(approx_eq(
        saw_down.evaluate_waveform_bipolar(0.5, 0),
        0.0,
        1e-9
    ));

    let mut square = LfoConfig::new("lfo_sq", LfoWaveform::Square, LfoRateMode::FreeHz(1.0));
    square.pulse_width = 0.25;
    assert!(approx_eq(
        square.evaluate_waveform_bipolar(0.1, 0),
        1.0,
        1e-9
    ));
    assert!(approx_eq(
        square.evaluate_waveform_bipolar(0.3, 0),
        -1.0,
        1e-9
    ));

    let sh_a = deterministic_sample_hold_bipolar(0x1234_5678, 7);
    let sh_b = deterministic_sample_hold_bipolar(0x1234_5678, 7);
    let sh_c = deterministic_sample_hold_bipolar(0x1234_5678, 8);
    assert_eq!(sh_a, sh_b);
    assert_ne!(sh_a, sh_c);
    assert!((-1.0..=1.0).contains(&sh_a));
    assert_eq!(LfoWaveform::SampleAndHold.label_zh(), "采样保持随机波");
    Ok(())
}

#[test]
fn lfo_tempo_sync_phase_offset_and_slew_smoothing() -> Result<(), String> {
    let mut cfg = LfoConfig::new(
        "lfo_sync",
        LfoWaveform::Square,
        LfoRateMode::TempoSync(BeatDivision::Quarter),
    );
    cfg.phase_offset_turns = 0.25;
    cfg.slew_seconds = 0.05;
    cfg.polarity = ModulationPolarity::Bipolar;

    let freq = cfg
        .rate
        .effective_frequency_hz(120.0)
        .map_err(|e| e.to_string())?;
    assert!(approx_eq(freq, 2.0, 1e-9));
    assert_eq!(BeatDivision::DottedEighth.label_zh(), "附点八分音符");

    let mut state = LfoRuntimeState::new();
    let first = state.advance(&cfg, 0.0, 120.0).map_err(|e| e.to_string())?;
    assert!(approx_eq(first.normalized_phase, 0.25, 1e-9));
    assert!(approx_eq(first.raw_value, 1.0, 1e-9));
    assert!(approx_eq(first.smoothed_value, 1.0, 1e-9));

    let second = state
        .advance(&cfg, 0.15, 120.0)
        .map_err(|e| e.to_string())?;
    assert!(approx_eq(second.raw_value, -1.0, 1e-9));
    assert!(second.smoothed_value < 1.0 && second.smoothed_value > -1.0);

    state.reset();
    assert!(approx_eq(state.accumulated_cycles(), 0.0, 1e-9));
    Ok(())
}

#[test]
fn envelope_follower_attack_release_threshold_and_rise_fall_mapping() -> Result<(), String> {
    let mut cfg = EnvelopeFollowerConfig::new("env_kick");
    cfg.attack_ms = 2.0;
    cfg.release_ms = 80.0;
    cfg.input_gain_db = 6.0;
    cfg.threshold_linear = 0.1;
    cfg.rise_curve_exponent = 0.5;
    cfg.fall_curve_exponent = 2.0;
    cfg.output_ceiling = 1.0;
    cfg.rectification = EnvelopeRectificationMode::AbsolutePeak;
    assert_eq!(cfg.rectification.label_zh(), "绝对值峰值整流");

    let mut state = EnvelopeFollowerState::new();
    let quiet = state
        .process_block(&cfg, &[0.01, -0.01, 0.005], 48000.0)
        .map_err(|e| e.to_string())?;
    assert!(!quiet.gate_active);
    assert!(approx_eq(quiet.mapped_value, 0.0, 1e-9));

    let burst = vec![0.5; 256];
    let hit = state
        .process_block(&cfg, &burst, 48000.0)
        .map_err(|e| e.to_string())?;
    assert!(hit.gate_active);
    assert!(hit.is_rising);
    assert!(hit.mapped_value > 0.7);
    assert!(state.current_envelope() > 0.5);

    let silence = vec![0.0; 256];
    let tail = state
        .process_block(&cfg, &silence, 48000.0)
        .map_err(|e| e.to_string())?;
    assert!(!tail.is_rising);
    assert!(tail.mapped_value < hit.mapped_value);
    assert!(tail.raw_envelope > 0.1);
    Ok(())
}

#[test]
fn target_limit_clamp_and_fold_audit_precision() -> Result<(), String> {
    let (low_val, low_audit) =
        apply_target_limit(-0.4, 0.0, 1.0, TargetLimitMode::Clamp).map_err(|e| e.to_string())?;
    assert!(approx_eq(low_val, 0.0, 1e-9));
    assert_eq!(low_audit, LimitAuditOutcome::ClampedLow);

    let (high_val, high_audit) =
        apply_target_limit(1.7, 0.0, 1.0, TargetLimitMode::Clamp).map_err(|e| e.to_string())?;
    assert!(approx_eq(high_val, 1.0, 1e-9));
    assert_eq!(high_audit, LimitAuditOutcome::ClampedHigh);

    let (fold_val, fold_audit) =
        apply_target_limit(1.3, 0.0, 1.0, TargetLimitMode::Fold).map_err(|e| e.to_string())?;
    assert!(approx_eq(fold_val, 0.7, 1e-9));
    assert_eq!(fold_audit, LimitAuditOutcome::Folded { fold_count: 1 });

    let (neg_fold, neg_audit) =
        apply_target_limit(-0.25, 0.0, 1.0, TargetLimitMode::Fold).map_err(|e| e.to_string())?;
    assert!(approx_eq(neg_fold, 0.25, 1e-9));
    assert_eq!(neg_audit, LimitAuditOutcome::Folded { fold_count: 1 });
    assert!(neg_audit.label_zh().contains("折叠"));
    Ok(())
}

#[test]
fn matrix_multi_source_summing_unipolar_bipolar_and_audit() -> Result<(), String> {
    let mut engine = ModulationMatrixEngine::new();

    let mut lfo = LfoConfig::new("lfo_1", LfoWaveform::Sine, LfoRateMode::FreeHz(1.0));
    lfo.phase_offset_turns = 0.25;
    lfo.polarity = ModulationPolarity::Bipolar;
    engine.register_lfo(lfo).map_err(|e| e.to_string())?;

    let mut env = EnvelopeFollowerConfig::new("env_1");
    env.attack_ms = 1.0;
    env.release_ms = 50.0;
    env.threshold_linear = 0.0;
    engine
        .register_envelope_follower(env)
        .map_err(|e| e.to_string())?;

    engine
        .register_macro_source(MacroSourceConfig {
            id: "macro_1".to_string(),
            default_value: 0.5,
            native_polarity: ModulationPolarity::Unipolar,
            enabled: true,
        })
        .map_err(|e| e.to_string())?;

    engine
        .register_target(ModulationTargetSpec {
            id: "filter_cutoff".to_string(),
            display_name: "滤波器截止频率".to_string(),
            base_value: 0.5,
            min_value: 0.0,
            max_value: 1.0,
            limit_mode: TargetLimitMode::Clamp,
            max_total_delta: Some(0.8),
        })
        .map_err(|e| e.to_string())?;

    engine
        .register_target(ModulationTargetSpec {
            id: "wt_position".to_string(),
            display_name: "波表扫描位置".to_string(),
            base_value: 0.8,
            min_value: 0.0,
            max_value: 1.0,
            limit_mode: TargetLimitMode::Fold,
            max_total_delta: None,
        })
        .map_err(|e| e.to_string())?;

    engine
        .add_route(ModulationRoute::new(
            "r1",
            "lfo_1",
            "filter_cutoff",
            0.4,
            ModulationPolarity::Bipolar,
        ))
        .map_err(|e| e.to_string())?;

    engine
        .add_route(ModulationRoute::new(
            "r2",
            "env_1",
            "filter_cutoff",
            0.5,
            ModulationPolarity::Unipolar,
        ))
        .map_err(|e| e.to_string())?;

    engine
        .add_route(ModulationRoute::new(
            "r3",
            "macro_1",
            "wt_position",
            0.9,
            ModulationPolarity::Unipolar,
        ))
        .map_err(|e| e.to_string())?;

    let mut step = MatrixStepInput::new(0.0, 120.0, 48000.0);
    step.envelope_audio_blocks
        .insert("env_1".to_string(), vec![1.0; 256]);

    let report = engine.evaluate_step(&step).map_err(|e| e.to_string())?;
    assert!(report.cycle_free);
    assert_eq!(report.active_route_count, 3);
    assert_eq!(report.clamped_target_count, 1);
    assert_eq!(report.folded_target_count, 1);

    let cutoff = report
        .target_reports
        .get("filter_cutoff")
        .ok_or_else(|| "缺少滤波器目标报告".to_string())?;
    assert!(cutoff.budget_clamped);
    assert!(approx_eq(cutoff.summed_delta, 0.8, 1e-6));
    assert!(approx_eq(cutoff.final_value, 1.0, 1e-9));
    assert_eq!(cutoff.limit_audit, LimitAuditOutcome::ClampedHigh);
    assert_eq!(cutoff.contributions.len(), 2);

    let wt = report
        .target_reports
        .get("wt_position")
        .ok_or_else(|| "缺少波表目标报告".to_string())?;
    assert!(approx_eq(wt.unclamped_value, 1.25, 1e-9));
    assert!(approx_eq(wt.final_value, 0.75, 1e-9));
    assert_eq!(wt.limit_audit, LimitAuditOutcome::Folded { fold_count: 1 });

    let digest = ModulationMatrixEngine::format_audit_digest_zh(&report);
    assert!(digest.contains("无循环依赖"));
    assert!(digest.contains("硬限幅目标 1 个"));
    assert!(digest.contains("折叠目标 1 个"));
    Ok(())
}

#[test]
fn matrix_detects_self_loop_and_multi_hop_cycles_and_supports_cascade() -> Result<(), String> {
    let mut engine = ModulationMatrixEngine::new();
    engine
        .register_macro_source(MacroSourceConfig {
            id: "src_root".to_string(),
            default_value: 0.5,
            native_polarity: ModulationPolarity::Unipolar,
            enabled: true,
        })
        .map_err(|e| e.to_string())?;

    for (id, name) in [
        ("node_a", "级联节点甲"),
        ("node_b", "级联节点乙"),
        ("node_c", "级联节点丙"),
    ] {
        engine
            .register_target(ModulationTargetSpec {
                id: id.to_string(),
                display_name: name.to_string(),
                base_value: 0.2,
                min_value: 0.0,
                max_value: 1.0,
                limit_mode: TargetLimitMode::Clamp,
                max_total_delta: None,
            })
            .map_err(|e| e.to_string())?;
    }

    let self_loop = engine.add_route(ModulationRoute::new(
        "r_self",
        "node_a",
        "node_a",
        0.5,
        ModulationPolarity::Unipolar,
    ));
    assert!(matches!(
        self_loop,
        Err(ModulationMatrixError::SelfLoopRoute { .. })
    ));

    engine
        .add_route(ModulationRoute::new(
            "r_root_a",
            "src_root",
            "node_a",
            0.6,
            ModulationPolarity::Unipolar,
        ))
        .map_err(|e| e.to_string())?;
    engine
        .add_route(ModulationRoute::new(
            "r_a_b",
            "node_a",
            "node_b",
            0.5,
            ModulationPolarity::Unipolar,
        ))
        .map_err(|e| e.to_string())?;
    engine
        .add_route(ModulationRoute::new(
            "r_b_c",
            "node_b",
            "node_c",
            0.5,
            ModulationPolarity::Unipolar,
        ))
        .map_err(|e| e.to_string())?;

    let cycle_attempt = engine.add_route(ModulationRoute::new(
        "r_c_a",
        "node_c",
        "node_a",
        0.5,
        ModulationPolarity::Unipolar,
    ));
    assert!(matches!(
        cycle_attempt,
        Err(ModulationMatrixError::CycleDetected { .. })
    ));
    if let Err(err) = cycle_attempt {
        assert!(err.to_string().contains("循环依赖环路"));
    }

    let order = engine
        .topological_evaluation_order()
        .map_err(|e| e.to_string())?;
    let pos_a = order
        .iter()
        .position(|x| x == "node_a")
        .ok_or_else(|| "缺少节点甲".to_string())?;
    let pos_b = order
        .iter()
        .position(|x| x == "node_b")
        .ok_or_else(|| "缺少节点乙".to_string())?;
    let pos_c = order
        .iter()
        .position(|x| x == "node_c")
        .ok_or_else(|| "缺少节点丙".to_string())?;
    assert!(pos_a < pos_b && pos_b < pos_c);

    let step = MatrixStepInput::new(0.01, 120.0, 48000.0);
    let report = engine.evaluate_step(&step).map_err(|e| e.to_string())?;
    let a = report
        .target_reports
        .get("node_a")
        .ok_or_else(|| "缺少节点甲报告".to_string())?;
    let b = report
        .target_reports
        .get("node_b")
        .ok_or_else(|| "缺少节点乙报告".to_string())?;
    let c = report
        .target_reports
        .get("node_c")
        .ok_or_else(|| "缺少节点丙报告".to_string())?;
    assert!(approx_eq(a.final_value, 0.5, 1e-9));
    assert!(approx_eq(b.final_value, 0.45, 1e-9));
    assert!(approx_eq(c.final_value, 0.425, 1e-9));
    Ok(())
}

#[test]
fn validation_errors_are_simplified_chinese() -> Result<(), String> {
    let mut engine = ModulationMatrixEngine::new();
    let bad_lfo = LfoConfig::new("", LfoWaveform::Sine, LfoRateMode::FreeHz(1.0));
    let err_empty = engine.register_lfo(bad_lfo);
    assert!(matches!(
        err_empty,
        Err(ModulationMatrixError::EmptyIdentifier { .. })
    ));
    if let Err(err) = err_empty {
        assert!(err.to_string().contains("不能为空标识"));
    }

    let mut bad_rate = LfoConfig::new("lfo_x", LfoWaveform::Sine, LfoRateMode::FreeHz(999.0));
    bad_rate.slew_seconds = 0.0;
    let err_range = engine.register_lfo(bad_rate);
    assert!(matches!(
        err_range,
        Err(ModulationMatrixError::OutOfRange { .. })
    ));

    let missing_route = engine.add_route(ModulationRoute::new(
        "r_bad",
        "no_src",
        "no_dst",
        0.5,
        ModulationPolarity::Bipolar,
    ));
    assert!(matches!(
        missing_route,
        Err(ModulationMatrixError::UnknownSource { .. })
    ));
    if let Err(err) = missing_route {
        assert!(err.to_string().contains("未找到已注册的调制源"));
    }

    engine
        .register_envelope_follower(EnvelopeFollowerConfig::new("env_only"))
        .map_err(|e| e.to_string())?;
    let step = MatrixStepInput::new(0.01, 120.0, 48000.0);
    let err_missing_audio = engine.evaluate_step(&step);
    assert!(matches!(
        err_missing_audio,
        Err(ModulationMatrixError::MissingAudioSampleForEnvelope { .. })
    ));
    if let Err(err) = err_missing_audio {
        assert!(err.to_string().contains("缺少本步音频采样输入"));
    }
    Ok(())
}
