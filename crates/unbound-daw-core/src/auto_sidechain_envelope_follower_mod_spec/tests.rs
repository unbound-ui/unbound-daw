use std::collections::BTreeMap;

use super::{
    ClampMode, ConflictKind, CurveShape, DetectionMode, EnvelopeFollowerConfig, EnvelopeStage,
    HealthStatus, ModulationPolarity, ModulationRoute, SidechainEnvelopeFollower,
    SidechainFilterConfig, SidechainFilterMode, SidechainModError, SidechainModulationMatrix,
    StereoLinkMode, TargetCombineMode, TargetParameterSpec, db_to_linear, linear_to_db,
};

fn build_default_target(id: &str, label: &str) -> TargetParameterSpec {
    TargetParameterSpec {
        node_id: String::from(id),
        label_zh: String::from(label),
        base_value: 0.5,
        min_value: 0.0,
        max_value: 1.0,
        combine_mode: TargetCombineMode::Additive,
        clamp_mode: ClampMode::HardClamp,
        max_slew_per_step: None,
    }
}

#[test]
fn test_detection_modes_peak_rms_and_true_peak() -> Result<(), String> {
    let mut peak_cfg = EnvelopeFollowerConfig::default();
    peak_cfg.detection_mode = DetectionMode::Peak;
    peak_cfg.open_threshold_db = -60.0;
    peak_cfg.close_threshold_db = -66.0;
    peak_cfg.attack_ms = 0.0;
    peak_cfg.hold_ms = 0.0;
    peak_cfg.release_ms = 10.0;
    peak_cfg.output_smooth_ms = 0.0;
    peak_cfg.max_envelope_ceiling = 2.0;

    let mut peak_follower = SidechainEnvelopeFollower::new(peak_cfg).map_err(|e| e.to_string())?;
    let step = peak_follower.process_sample(-0.75);
    assert!((step.detected_level - 0.75).abs() < 1.0e-9);
    assert!((step.smoothed_envelope - 0.75).abs() < 1.0e-9);

    let mut rms_cfg = EnvelopeFollowerConfig::default();
    rms_cfg.detection_mode = DetectionMode::Rms;
    rms_cfg.rms_window_samples = 4;
    rms_cfg.open_threshold_db = -60.0;
    rms_cfg.close_threshold_db = -66.0;
    rms_cfg.attack_ms = 0.0;
    rms_cfg.output_smooth_ms = 0.0;

    let mut rms_follower = SidechainEnvelopeFollower::new(rms_cfg).map_err(|e| e.to_string())?;
    let mut last_rms = 0.0;
    for s in [1.0, -1.0, 1.0, -1.0] {
        last_rms = rms_follower.process_sample(s).detected_level;
    }
    assert!((last_rms - 1.0).abs() < 1.0e-9);
    let half_rms = rms_follower.process_sample(0.0).detected_level;
    assert!((half_rms - (0.75_f64).sqrt()).abs() < 1.0e-9);

    let mut tp_cfg = EnvelopeFollowerConfig::default();
    tp_cfg.detection_mode = DetectionMode::TruePeak;
    tp_cfg.open_threshold_db = -60.0;
    tp_cfg.close_threshold_db = -66.0;
    tp_cfg.attack_ms = 0.0;
    tp_cfg.output_smooth_ms = 0.0;
    tp_cfg.max_envelope_ceiling = 2.0;

    let mut tp_follower = SidechainEnvelopeFollower::new(tp_cfg).map_err(|e| e.to_string())?;
    let isp_wave = [-0.7071, 0.7071, 0.7071, -0.7071];
    let mut max_tp = 0.0_f64;
    for s in isp_wave {
        let out = tp_follower.process_sample(s);
        if out.detected_level > max_tp {
            max_tp = out.detected_level;
        }
    }
    assert!(max_tp > 0.75);
    Ok(())
}

#[test]
fn test_ahr_stage_machine_and_hysteresis_chatter_prevention() -> Result<(), String> {
    let mut cfg = EnvelopeFollowerConfig::default();
    cfg.sample_rate_hz = 1_000.0;
    cfg.detection_mode = DetectionMode::Peak;
    cfg.open_threshold_db = -12.0;
    cfg.close_threshold_db = -18.0;
    cfg.attack_ms = 2.0;
    cfg.hold_ms = 3.0;
    cfg.release_ms = 5.0;
    cfg.output_smooth_ms = 0.0;

    let open_lin = db_to_linear(-12.0);
    let mid_band = db_to_linear(-15.0);
    let below_close = db_to_linear(-30.0);

    let mut follower = SidechainEnvelopeFollower::new(cfg).map_err(|e| e.to_string())?;
    assert_eq!(follower.stage(), EnvelopeStage::Idle);
    assert!(!follower.is_gate_open());

    for _ in 0..5 {
        let out = follower.process_sample(mid_band);
        assert_eq!(out.stage, EnvelopeStage::Idle);
        assert!(!out.gate_open);
    }

    let atk = follower.process_sample(open_lin * 2.0);
    assert_eq!(atk.stage, EnvelopeStage::Attack);
    assert!(atk.gate_open);

    let hold1 = follower.process_sample(mid_band);
    assert_eq!(hold1.stage, EnvelopeStage::Hold);
    assert!(hold1.gate_open);

    let hold2 = follower.process_sample(mid_band);
    assert_eq!(hold2.stage, EnvelopeStage::Hold);
    assert!(hold2.gate_open);

    let mut entered_release = false;
    let mut returned_idle = false;
    for _ in 0..200 {
        let out = follower.process_sample(below_close);
        if out.stage == EnvelopeStage::Release {
            entered_release = true;
        }
        if entered_release && out.stage == EnvelopeStage::Idle {
            returned_idle = true;
            break;
        }
    }
    assert!(entered_release);
    assert!(returned_idle);
    let snap = follower.snapshot("kick_sc");
    assert!(snap.hysteresis_chatter_suppressed_count >= 5);
    assert_eq!(snap.gate_open_count, 1);
    assert_eq!(snap.gate_close_count, 1);
    Ok(())
}

#[test]
fn test_one_to_many_polarity_offset_and_curve_shaping() -> Result<(), String> {
    let mut matrix = SidechainModulationMatrix::new(4).map_err(|e| e.to_string())?;
    let mut sc_cfg = EnvelopeFollowerConfig::default();
    sc_cfg.open_threshold_db = -60.0;
    sc_cfg.close_threshold_db = -66.0;
    sc_cfg.attack_ms = 0.0;
    sc_cfg.hold_ms = 0.0;
    sc_cfg.release_ms = 10.0;
    sc_cfg.output_smooth_ms = 0.0;

    matrix
        .register_source("kick_sc", sc_cfg)
        .map_err(|e| e.to_string())?;
    matrix
        .register_target(build_default_target("bass_gain", "贝斯增益"))
        .map_err(|e| e.to_string())?;
    matrix
        .register_target(build_default_target("filter_cutoff", "滤波器截止频率"))
        .map_err(|e| e.to_string())?;
    matrix
        .register_target(build_default_target("pan_pos", "声像位置"))
        .map_err(|e| e.to_string())?;

    matrix
        .add_route(ModulationRoute {
            route_id: 1,
            source_id: String::from("kick_sc"),
            target_id: String::from("bass_gain"),
            depth: -0.4,
            polarity: ModulationPolarity::UnipolarPositive,
            offset: 0.0,
            curve: CurveShape::Linear,
            enabled: true,
            priority: 10,
        })
        .map_err(|e| e.to_string())?;

    matrix
        .add_route(ModulationRoute {
            route_id: 2,
            source_id: String::from("kick_sc"),
            target_id: String::from("filter_cutoff"),
            depth: 0.5,
            polarity: ModulationPolarity::UnipolarInverted,
            offset: 0.05,
            curve: CurveShape::Exponential { exponent: 2.0 },
            enabled: true,
            priority: 10,
        })
        .map_err(|e| e.to_string())?;

    matrix
        .add_route(ModulationRoute {
            route_id: 3,
            source_id: String::from("kick_sc"),
            target_id: String::from("pan_pos"),
            depth: 0.25,
            polarity: ModulationPolarity::Bipolar,
            offset: 0.0,
            curve: CurveShape::SCurve { tension: 4.0 },
            enabled: true,
            priority: 10,
        })
        .map_err(|e| e.to_string())?;

    let mut inputs = BTreeMap::new();
    inputs.insert(String::from("kick_sc"), (0.5, 0.5));
    let res = matrix.evaluate_tick(&inputs).map_err(|e| e.to_string())?;

    let bass = res
        .target_values
        .get("bass_gain")
        .copied()
        .ok_or_else(|| String::from("缺少贝斯增益结果"))?;
    assert!((bass - 0.3).abs() < 1.0e-6);

    let cutoff = res
        .target_values
        .get("filter_cutoff")
        .copied()
        .ok_or_else(|| String::from("缺少截止频率结果"))?;
    assert!((cutoff - 0.925).abs() < 1.0e-6);

    let pan = res
        .target_values
        .get("pan_pos")
        .copied()
        .ok_or_else(|| String::from("缺少声像位置结果"))?;
    assert!((pan - 0.5).abs() < 1.0e-6);

    let stepped = CurveShape::Stepped { steps: 5 };
    assert!((stepped.apply(0.51) - 0.5).abs() < 1.0e-9);
    let deadzone = CurveShape::Deadzone {
        lower: 0.2,
        upper: 0.8,
    };
    assert_eq!(deadzone.apply(0.15), 0.0);
    assert!((deadzone.apply(0.5) - 0.5).abs() < 1.0e-9);
    assert_eq!(deadzone.apply(0.9), 1.0);
    let log_curve = CurveShape::Logarithmic { steepness: 9.0 };
    assert!(log_curve.apply(0.5) > 0.5);
    Ok(())
}

#[test]
fn test_dag_cycle_detection_and_atomic_rollback() -> Result<(), String> {
    let mut matrix = SidechainModulationMatrix::new(4).map_err(|e| e.to_string())?;
    let cfg = EnvelopeFollowerConfig::default();
    matrix
        .register_relay(build_default_target("relay_a", "中继甲"), cfg.clone(), 1.0)
        .map_err(|e| e.to_string())?;
    matrix
        .register_relay(build_default_target("relay_b", "中继乙"), cfg.clone(), 1.0)
        .map_err(|e| e.to_string())?;
    matrix
        .register_relay(build_default_target("relay_c", "中继丙"), cfg, 1.0)
        .map_err(|e| e.to_string())?;

    let self_loop = matrix.add_route(ModulationRoute {
        route_id: 99,
        source_id: String::from("relay_a"),
        target_id: String::from("relay_a"),
        depth: 0.5,
        polarity: ModulationPolarity::UnipolarPositive,
        offset: 0.0,
        curve: CurveShape::Linear,
        enabled: true,
        priority: 1,
    });
    assert!(matches!(
        self_loop,
        Err(SidechainModError::SelfLoopRoute { .. })
    ));

    matrix
        .add_route(ModulationRoute {
            route_id: 1,
            source_id: String::from("relay_a"),
            target_id: String::from("relay_b"),
            depth: 0.5,
            polarity: ModulationPolarity::UnipolarPositive,
            offset: 0.0,
            curve: CurveShape::Linear,
            enabled: true,
            priority: 1,
        })
        .map_err(|e| e.to_string())?;

    matrix
        .add_route(ModulationRoute {
            route_id: 2,
            source_id: String::from("relay_b"),
            target_id: String::from("relay_c"),
            depth: 0.5,
            polarity: ModulationPolarity::UnipolarPositive,
            offset: 0.0,
            curve: CurveShape::Linear,
            enabled: true,
            priority: 1,
        })
        .map_err(|e| e.to_string())?;

    let cycle_res = matrix.add_route(ModulationRoute {
        route_id: 3,
        source_id: String::from("relay_c"),
        target_id: String::from("relay_a"),
        depth: 0.5,
        polarity: ModulationPolarity::UnipolarPositive,
        offset: 0.0,
        curve: CurveShape::Linear,
        enabled: true,
        priority: 1,
    });
    match cycle_res {
        Err(SidechainModError::CycleDetected { cycle_path }) => {
            assert_eq!(cycle_path.len(), 4);
            assert_eq!(cycle_path.first(), cycle_path.last());
        }
        other => {
            return Err(format!("预期返回循环依赖错误，实际为：{:?}", other));
        }
    }

    let dag = matrix.validate_dag().map_err(|e| e.to_string())?;
    assert_eq!(dag.active_route_count, 2);
    assert_eq!(dag.max_depth_observed, 2);
    assert_eq!(
        dag.topological_order,
        vec![
            String::from("relay_a"),
            String::from("relay_b"),
            String::from("relay_c")
        ]
    );
    Ok(())
}

#[test]
fn test_conflict_clamping_slew_limit_and_multi_source_contention() -> Result<(), String> {
    let mut matrix = SidechainModulationMatrix::new(4).map_err(|e| e.to_string())?;
    let mut sc_cfg = EnvelopeFollowerConfig::default();
    sc_cfg.open_threshold_db = -60.0;
    sc_cfg.close_threshold_db = -66.0;
    sc_cfg.attack_ms = 0.0;
    sc_cfg.output_smooth_ms = 0.0;

    matrix
        .register_source("sc_1", sc_cfg.clone())
        .map_err(|e| e.to_string())?;
    matrix
        .register_source("sc_2", sc_cfg)
        .map_err(|e| e.to_string())?;

    let mut target_hard = build_default_target("mix_drive", "激励量");
    target_hard.clamp_mode = ClampMode::HardClamp;
    target_hard.max_slew_per_step = Some(0.2);
    matrix
        .register_target(target_hard)
        .map_err(|e| e.to_string())?;

    let mut target_soft = build_default_target("soft_bus", "软饱和总线");
    target_soft.clamp_mode = ClampMode::SoftClip;
    matrix
        .register_target(target_soft)
        .map_err(|e| e.to_string())?;

    let mut target_reject = build_default_target("strict_limit", "严格保护目标");
    target_reject.clamp_mode = ClampMode::RejectOverflow;
    matrix
        .register_target(target_reject)
        .map_err(|e| e.to_string())?;

    matrix
        .add_route(ModulationRoute {
            route_id: 10,
            source_id: String::from("sc_1"),
            target_id: String::from("mix_drive"),
            depth: 1.5,
            polarity: ModulationPolarity::UnipolarPositive,
            offset: 0.0,
            curve: CurveShape::Linear,
            enabled: true,
            priority: 10,
        })
        .map_err(|e| e.to_string())?;

    matrix
        .add_route(ModulationRoute {
            route_id: 11,
            source_id: String::from("sc_2"),
            target_id: String::from("mix_drive"),
            depth: -0.3,
            polarity: ModulationPolarity::UnipolarPositive,
            offset: 0.0,
            curve: CurveShape::Linear,
            enabled: true,
            priority: 5,
        })
        .map_err(|e| e.to_string())?;

    matrix
        .add_route(ModulationRoute {
            route_id: 12,
            source_id: String::from("sc_1"),
            target_id: String::from("soft_bus"),
            depth: 2.0,
            polarity: ModulationPolarity::UnipolarPositive,
            offset: 0.0,
            curve: CurveShape::Linear,
            enabled: true,
            priority: 1,
        })
        .map_err(|e| e.to_string())?;

    matrix
        .add_route(ModulationRoute {
            route_id: 13,
            source_id: String::from("sc_1"),
            target_id: String::from("strict_limit"),
            depth: 2.0,
            polarity: ModulationPolarity::UnipolarPositive,
            offset: 0.0,
            curve: CurveShape::Linear,
            enabled: true,
            priority: 1,
        })
        .map_err(|e| e.to_string())?;

    let mut inputs = BTreeMap::new();
    inputs.insert(String::from("sc_1"), (0.9, 0.9));
    inputs.insert(String::from("sc_2"), (0.8, 0.8));
    let res = matrix.evaluate_tick(&inputs).map_err(|e| e.to_string())?;

    let drive = matrix
        .target_value("mix_drive")
        .ok_or_else(|| String::from("缺少 mix_drive"))?;
    assert!((drive - 0.7).abs() < 1.0e-6);

    let soft = matrix
        .target_value("soft_bus")
        .ok_or_else(|| String::from("缺少 soft_bus"))?;
    assert!(soft > 0.5 && soft < 1.0);

    let strict = matrix
        .target_value("strict_limit")
        .ok_or_else(|| String::from("缺少 strict_limit"))?;
    assert!((strict - 1.0).abs() < 1.0e-9);

    assert!(
        res.conflicts
            .iter()
            .any(|c| c.kind == ConflictKind::MultiSourceContention)
    );
    assert!(
        res.conflicts
            .iter()
            .any(|c| c.kind == ConflictKind::UpperBoundClamped)
    );
    assert!(
        res.conflicts
            .iter()
            .any(|c| c.kind == ConflictKind::SlewRateLimited)
    );
    assert!(
        res.conflicts
            .iter()
            .any(|c| c.kind == ConflictKind::SoftClipped)
    );
    assert!(
        res.conflicts
            .iter()
            .any(|c| c.kind == ConflictKind::OverflowRejected)
    );
    Ok(())
}

#[test]
fn test_non_finite_guard_deterministic_snapshot_and_diagnostics() -> Result<(), String> {
    let mut bad_cfg = EnvelopeFollowerConfig::default();
    bad_cfg.sample_rate_hz = f64::NAN;
    let err = SidechainEnvelopeFollower::new(bad_cfg);
    assert!(matches!(
        err,
        Err(SidechainModError::InvalidSampleRate { .. })
    ));

    let mut bad_hyst = EnvelopeFollowerConfig::default();
    bad_hyst.open_threshold_db = -24.0;
    bad_hyst.close_threshold_db = -18.0;
    let err_hyst = SidechainEnvelopeFollower::new(bad_hyst);
    assert!(matches!(
        err_hyst,
        Err(SidechainModError::InvalidThresholdHysteresis { .. })
    ));

    let mut m1 = SidechainModulationMatrix::new(4).map_err(|e| e.to_string())?;
    let mut m2 = SidechainModulationMatrix::new(4).map_err(|e| e.to_string())?;
    let mut cfg = EnvelopeFollowerConfig::default();
    cfg.key_filter = SidechainFilterConfig {
        mode: SidechainFilterMode::HighPass,
        cutoff_hz: 100.0,
        q: 0.707,
    };
    cfg.stereo_link = StereoLinkMode::SideOnly;
    cfg.open_threshold_db = -40.0;
    cfg.close_threshold_db = -46.0;

    for m in [&mut m1, &mut m2] {
        m.register_source("sc_main", cfg.clone())
            .map_err(|e| e.to_string())?;
        m.register_target(build_default_target("out_gain", "输出增益"))
            .map_err(|e| e.to_string())?;
        m.add_route(ModulationRoute {
            route_id: 1,
            source_id: String::from("sc_main"),
            target_id: String::from("out_gain"),
            depth: 0.4,
            polarity: ModulationPolarity::UnipolarPositive,
            offset: 0.0,
            curve: CurveShape::Linear,
            enabled: true,
            priority: 1,
        })
        .map_err(|e| e.to_string())?;
    }

    let frames = [
        (f64::NAN, 0.5),
        (f64::INFINITY, f64::NEG_INFINITY),
        (0.6, -0.6),
        (0.4, -0.4),
    ];
    for (l, r) in frames {
        let mut inp = BTreeMap::new();
        inp.insert(String::from("sc_main"), (l, r));
        let o1 = m1.evaluate_tick(&inp).map_err(|e| e.to_string())?;
        let o2 = m2.evaluate_tick(&inp).map_err(|e| e.to_string())?;
        assert_eq!(o1.target_values, o2.target_values);
        let val = o1
            .target_values
            .get("out_gain")
            .copied()
            .ok_or_else(|| String::from("缺少输出增益"))?;
        assert!(val.is_finite());
    }

    let snap1 = m1.capture_snapshot().map_err(|e| e.to_string())?;
    let snap2 = m2.capture_snapshot().map_err(|e| e.to_string())?;
    assert!(snap1.verify_hash());
    assert_eq!(snap1.state_hash, snap2.state_hash);
    assert_eq!(snap1, snap2);
    m1.verify_snapshot(&snap2).map_err(|e| e.to_string())?;

    let report = m1.diagnostics_report().map_err(|e| e.to_string())?;
    assert_eq!(report.health_status, HealthStatus::Degraded);
    assert_eq!(report.total_non_finite_inputs, 2);
    let summary = report.render_summary_zh();
    assert!(summary.contains("侧链包络调制系统诊断报告"));
    assert!(summary.contains("非有限拦截 2"));
    assert!((linear_to_db(db_to_linear(-12.0)) - (-12.0)).abs() < 1.0e-6);
    Ok(())
}

#[test]
fn test_combine_modes_and_route_management() -> Result<(), String> {
    let mut matrix = SidechainModulationMatrix::new(4).map_err(|e| e.to_string())?;
    let mut cfg = EnvelopeFollowerConfig::default();
    cfg.open_threshold_db = -60.0;
    cfg.close_threshold_db = -66.0;
    cfg.attack_ms = 0.0;
    cfg.output_smooth_ms = 0.0;

    matrix
        .register_source("s1", cfg.clone())
        .map_err(|e| e.to_string())?;
    matrix
        .register_source("s2", cfg)
        .map_err(|e| e.to_string())?;

    let mut t_prio = build_default_target("t_prio", "优先级目标");
    t_prio.combine_mode = TargetCombineMode::HighestPriorityWins;
    matrix.register_target(t_prio).map_err(|e| e.to_string())?;

    let mut t_avg = build_default_target("t_avg", "平均目标");
    t_avg.combine_mode = TargetCombineMode::Average;
    matrix.register_target(t_avg).map_err(|e| e.to_string())?;

    let mut t_mul = build_default_target("t_mul", "乘法目标");
    t_mul.combine_mode = TargetCombineMode::Multiplicative;
    matrix.register_target(t_mul).map_err(|e| e.to_string())?;

    let mut t_max = build_default_target("t_max", "最大偏差目标");
    t_max.combine_mode = TargetCombineMode::MaxAbsDeviation;
    matrix.register_target(t_max).map_err(|e| e.to_string())?;

    for (rid, tid, src, depth, prio) in [
        (1, "t_prio", "s1", 0.2, 10),
        (2, "t_prio", "s2", -0.4, 5),
        (3, "t_avg", "s1", 0.4, 1),
        (4, "t_avg", "s2", 0.0, 1),
        (5, "t_mul", "s1", 0.5, 1),
        (6, "t_max", "s1", 0.1, 1),
        (7, "t_max", "s2", -0.3, 1),
    ] {
        matrix
            .add_route(ModulationRoute {
                route_id: rid,
                source_id: String::from(src),
                target_id: String::from(tid),
                depth,
                polarity: ModulationPolarity::UnipolarPositive,
                offset: 0.0,
                curve: CurveShape::Linear,
                enabled: true,
                priority: prio,
            })
            .map_err(|e| e.to_string())?;
    }

    let mut inputs = BTreeMap::new();
    inputs.insert(String::from("s1"), (1.0, 1.0));
    inputs.insert(String::from("s2"), (1.0, 1.0));
    let res = matrix.evaluate_tick(&inputs).map_err(|e| e.to_string())?;

    assert!((res.target_values["t_prio"] - 0.7).abs() < 1.0e-6);
    assert!((res.target_values["t_avg"] - 0.7).abs() < 1.0e-6);
    assert!((res.target_values["t_mul"] - 0.75).abs() < 1.0e-6);
    assert!((res.target_values["t_max"] - 0.2).abs() < 1.0e-6);

    matrix
        .set_route_enabled(1, false)
        .map_err(|e| e.to_string())?;
    matrix
        .update_route_depth(2, -0.25)
        .map_err(|e| e.to_string())?;
    let res2 = matrix.evaluate_tick(&inputs).map_err(|e| e.to_string())?;
    assert!((res2.target_values["t_prio"] - 0.25).abs() < 1.0e-6);

    let removed = matrix.remove_route(2).map_err(|e| e.to_string())?;
    assert_eq!(removed.route_id, 2);
    assert!(matrix.follower("s1").is_some());
    assert!(matrix.last_conflicts().len() <= 8);
    Ok(())
}

#[test]
fn test_stereo_block_and_filter_validation() -> Result<(), String> {
    let mut cfg = EnvelopeFollowerConfig::default();
    cfg.key_filter = SidechainFilterConfig {
        mode: SidechainFilterMode::BandPass,
        cutoff_hz: 1_000.0,
        q: 1.2,
    };
    cfg.stereo_link = StereoLinkMode::MonoSum;
    let mut follower = SidechainEnvelopeFollower::new(cfg).map_err(|e| e.to_string())?;
    let mismatch = follower.process_stereo_block(&[0.1, 0.2], &[0.1]);
    assert!(matches!(
        mismatch,
        Err(SidechainModError::StereoFrameLengthMismatch { .. })
    ));
    let outputs = follower
        .process_stereo_block(&[0.5, 0.4, 0.3], &[0.5, 0.4, 0.3])
        .map_err(|e| e.to_string())?;
    assert_eq!(outputs.len(), 3);
    follower.reset();
    assert_eq!(follower.current_envelope(), 0.0);
    assert_eq!(follower.stage(), EnvelopeStage::Idle);
    Ok(())
}
