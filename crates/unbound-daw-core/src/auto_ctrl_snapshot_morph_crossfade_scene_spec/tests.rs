use super::*;
use std::collections::BTreeMap;

fn assert_close(actual: f64, expected: f64, tol: f64) {
    assert!(
        (actual - expected).abs() <= tol,
        "数值偏差超限：actual={}, expected={}, tol={}",
        actual,
        expected,
        tol
    );
}

fn mk_lin(id: u32, name: &str, min: f64, max: f64, def: f64) -> ParameterDescriptor {
    ParameterDescriptor {
        id: ParameterId(id),
        name: name.into(),
        kind: ParameterKind::ContinuousLinear(min, max),
        default_value: ParameterValue::Continuous(def),
        discrete_rule: DiscreteSwitchRule::midpoint_default(),
        curve_override: None,
    }
}

fn mk_disc(
    id: u32,
    name: &str,
    count: usize,
    def: usize,
    rule: DiscreteSwitchRule,
) -> ParameterDescriptor {
    ParameterDescriptor {
        id: ParameterId(id),
        name: name.into(),
        kind: ParameterKind::DiscreteEnum(count),
        default_value: ParameterValue::Discrete(def),
        discrete_rule: rule,
        curve_override: None,
    }
}

fn mk_scene(
    id: u32,
    name: &str,
    p1: f64,
    x: f64,
    y: f64,
    vals: &[(u32, ParameterValue)],
) -> SceneSnapshot {
    SceneSnapshot {
        id: SceneId(id),
        name: name.into(),
        position_1d: p1,
        position_2d: Point2D { x, y },
        values: vals
            .iter()
            .map(|(pid, v)| (ParameterId(*pid), v.clone()))
            .collect(),
        locked: false,
    }
}

#[test]
fn weight_solver_1d_and_2d_topologies() -> Result<(), SnapshotMorphError> {
    let scenes = BTreeMap::from([
        (SceneId(1), mk_scene(1, "左下", 0.2, 0.0, 0.0, &[])),
        (SceneId(2), mk_scene(2, "右下", 0.8, 1.0, 0.0, &[])),
        (SceneId(3), mk_scene(3, "左上", 0.5, 0.0, 1.0, &[])),
        (SceneId(4), mk_scene(4, "右上", 0.9, 1.0, 1.0, &[])),
    ]);

    let w_mid = MorphWeightSolver::solve_1d(&scenes, 0.35, false)?;
    assert_close(w_mid.weight_of(SceneId(1)), 0.5, 1e-6);
    assert_close(w_mid.weight_of(SceneId(3)), 0.5, 1e-6);
    assert_close(w_mid.sum(), 1.0, 1e-9);

    let w_wrap = MorphWeightSolver::solve_1d(&scenes, 0.05, true)?;
    assert_close(w_wrap.weight_of(SceneId(4)), 0.5, 1e-6);
    assert_close(w_wrap.weight_of(SceneId(1)), 0.5, 1e-6);
    assert_eq!(
        MorphWeightSolver::solve_1d(&scenes, 0.05, false)?.is_pure_scene(1e-6),
        Some(SceneId(1))
    );

    let quad = MorphWeightSolver::solve_bilinear_quad_2d(
        &scenes,
        Point2D { x: 0.5, y: 0.5 },
        SceneId(1),
        SceneId(2),
        SceneId(3),
        SceneId(4),
    )?;
    for sid in [SceneId(1), SceneId(2), SceneId(3), SceneId(4)] {
        assert_close(quad.weight_of(sid), 0.25, 1e-6);
    }

    let b_in = MorphWeightSolver::solve_barycentric_triangle_2d(
        &scenes,
        Point2D { x: 0.25, y: 0.25 },
        SceneId(1),
        SceneId(2),
        SceneId(3),
        true,
    )?;
    assert_close(b_in.weight_of(SceneId(1)), 0.5, 1e-6);
    assert_close(b_in.weight_of(SceneId(2)), 0.25, 1e-6);
    assert_close(b_in.weight_of(SceneId(3)), 0.25, 1e-6);

    let b_out = MorphWeightSolver::solve_barycentric_triangle_2d(
        &scenes,
        Point2D { x: 0.9, y: 0.9 },
        SceneId(1),
        SceneId(2),
        SceneId(3),
        true,
    )?;
    assert_close(b_out.weight_of(SceneId(1)), 0.0, 1e-6);
    assert_close(b_out.weight_of(SceneId(2)), 0.5, 1e-6);
    assert_close(b_out.weight_of(SceneId(3)), 0.5, 1e-6);
    assert!(matches!(
        MorphWeightSolver::solve_barycentric_triangle_2d(
            &scenes,
            Point2D { x: 0.9, y: 0.9 },
            SceneId(1),
            SceneId(2),
            SceneId(3),
            false
        ),
        Err(SnapshotMorphError::DegenerateSimplex(_))
    ));

    let col = BTreeMap::from([
        (SceneId(1), mk_scene(1, "A", 0.0, 0.0, 0.0, &[])),
        (SceneId(2), mk_scene(2, "B", 0.5, 0.5, 0.5, &[])),
        (SceneId(3), mk_scene(3, "C", 1.0, 1.0, 1.0, &[])),
    ]);
    assert!(matches!(
        MorphWeightSolver::solve_barycentric_triangle_2d(
            &col,
            Point2D { x: 0.2, y: 0.2 },
            SceneId(1),
            SceneId(2),
            SceneId(3),
            true
        ),
        Err(SnapshotMorphError::DegenerateSimplex(_))
    ));

    let idw = MorphWeightSolver::solve_idw_2d(&scenes, Point2D { x: 0.0, y: 0.0 }, 2.0, 0.0)?;
    assert_eq!(idw.is_pure_scene(1e-6), Some(SceneId(1)));
    let rbf = MorphWeightSolver::solve_gaussian_rbf_2d(&scenes, Point2D { x: 0.5, y: 0.5 }, 0.35)?;
    assert_close(rbf.weight_of(SceneId(1)), 0.25, 1e-6);
    Ok(())
}

#[test]
fn transition_curves_lut_and_equal_power() -> Result<(), SnapshotMorphError> {
    let curves = [
        TransitionCurveConfig::linear(),
        TransitionCurveConfig::equal_power(),
        TransitionCurveConfig::smooth_s_curve(),
        TransitionCurveConfig {
            kind: TransitionCurveKind::EaseInOutCubic,
            clamp_output: true,
        },
        TransitionCurveConfig {
            kind: TransitionCurveKind::Exponential(4.0),
            clamp_output: true,
        },
        TransitionCurveConfig {
            kind: TransitionCurveKind::Logarithmic(9.0),
            clamp_output: true,
        },
        TransitionCurveConfig {
            kind: TransitionCurveKind::CubicBezier(0.25, 0.1, 0.25, 1.0),
            clamp_output: true,
        },
        TransitionCurveConfig {
            kind: TransitionCurveKind::SteppedHold(4),
            clamp_output: true,
        },
    ];
    for c in curves {
        assert_close(c.evaluate(0.0)?, 0.0, 1e-9);
        assert_close(c.evaluate(1.0)?, 1.0, 1e-9);
        assert_eq!(c.sample_lut(9)?.len(), 9);
    }
    for i in 0..=10 {
        let (ga, gb) = equal_power_crossfade_gains(i as f64 / 10.0)?;
        assert_close(ga * ga + gb * gb, 1.0, 1e-9);
    }
    Ok(())
}

#[test]
fn parameter_domains_and_discrete_hysteresis_dwell_rules() -> Result<(), SnapshotMorphError> {
    let log_p = ParameterDescriptor {
        id: ParameterId(10),
        name: "截止频率".into(),
        kind: ParameterKind::ContinuousLogarithmic(20.0, 20000.0),
        default_value: ParameterValue::Continuous(1000.0),
        discrete_rule: DiscreteSwitchRule::midpoint_default(),
        curve_override: None,
    };
    assert_close(
        log_p.to_normalized(&ParameterValue::Continuous(632.4555320336758))?,
        0.5,
        1e-5,
    );
    assert!(
        log_p
            .from_normalized(0.5)
            .approx_eq(&ParameterValue::Continuous(632.455532), 1e-3)
    );

    let db_p = ParameterDescriptor {
        id: ParameterId(11),
        name: "推子增益".into(),
        kind: ParameterKind::ContinuousDecibel {
            min_db: -96.0,
            max_db: 12.0,
            allow_neg_inf: true,
        },
        default_value: ParameterValue::Continuous(0.0),
        discrete_rule: DiscreteSwitchRule::midpoint_default(),
        curve_override: None,
    };
    assert_close(
        db_p.to_normalized(&ParameterValue::Continuous(f64::NEG_INFINITY))?,
        0.0,
        1e-9,
    );
    assert!(
        db_p.from_normalized(0.0)
            .approx_eq(&ParameterValue::Continuous(f64::NEG_INFINITY), 1e-9)
    );

    let step_p = ParameterDescriptor {
        id: ParameterId(12),
        name: "移调半音".into(),
        kind: ParameterKind::SteppedInteger {
            min: -12,
            max: 12,
            step: 2,
        },
        default_value: ParameterValue::Stepped(0),
        discrete_rule: DiscreteSwitchRule::midpoint_default(),
        curve_override: None,
    };
    assert_eq!(step_p.from_normalized(0.5), ParameterValue::Stepped(0));
    assert!(step_p.validate_value(&ParameterValue::Stepped(1)).is_err());

    let hyst_p = mk_disc(
        14,
        "滤波模式",
        3,
        0,
        DiscreteSwitchRule {
            mode: DiscreteSwitchMode::HysteresisThreshold {
                rise: 0.7,
                fall: 0.3,
            },
            min_dwell_ms: 50.0,
        },
    );
    let svals = BTreeMap::from([
        (SceneId(1), ParameterValue::Discrete(0)),
        (SceneId(2), ParameterValue::Discrete(2)),
    ]);
    let w_mid =
        SceneWeightVector::from_raw(BTreeMap::from([(SceneId(1), 0.5), (SceneId(2), 0.5)]))?;
    let mut st = DiscreteParameterTrackState {
        current_value: ParameterValue::Discrete(0),
        last_switch_time_ms: -100.0,
        hysteresis_high_latched: false,
    };
    let (sv, dv) = (ParameterValue::Discrete(0), ParameterValue::Discrete(2));
    let mk_ctx = |p: f64, now: f64| DiscreteEvalContext {
        src_val: &sv,
        dst_val: &dv,
        shaped_p: p,
        settled: false,
        weights: &w_mid,
        scene_vals: &svals,
        src_scene: Some(SceneId(1)),
        dst_scene: Some(SceneId(2)),
        now_ms: now,
    };

    assert!(!evaluate_discrete_transition(&hyst_p, &mk_ctx(0.55, 10.0), &mut st)?.switched);
    let d2 = evaluate_discrete_transition(&hyst_p, &mk_ctx(0.75, 20.0), &mut st)?;
    assert!(d2.switched && d2.value == dv && d2.reason == DiscreteSwitchReason::HysteresisRose);
    assert!(d2.reason.chinese_label().contains("迟滞"));
    let d3 = evaluate_discrete_transition(&hyst_p, &mk_ctx(0.2, 40.0), &mut st)?;
    assert!(!d3.switched && d3.reason == DiscreteSwitchReason::BlockedByMinDwell);
    let d4 = evaluate_discrete_transition(&hyst_p, &mk_ctx(0.2, 80.0), &mut st)?;
    assert!(d4.switched && d4.value == sv && d4.reason == DiscreteSwitchReason::HysteresisFell);

    let dom_p = mk_disc(
        15,
        "主导档位",
        3,
        0,
        DiscreteSwitchRule {
            mode: DiscreteSwitchMode::DominantWeightWinner {
                min_dominance: 0.5,
                tie_break: DiscreteTieBreakPolicy::PreferTarget,
            },
            min_dwell_ms: 0.0,
        },
    );
    let mut st2 = DiscreteParameterTrackState {
        current_value: sv.clone(),
        last_switch_time_ms: -100.0,
        hysteresis_high_latched: false,
    };
    assert_eq!(
        evaluate_discrete_transition(&dom_p, &mk_ctx(0.5, 100.0), &mut st2)?.value,
        dv
    );
    Ok(())
}

#[test]
fn engine_state_machine_and_all_interruption_policies() -> Result<(), SnapshotMorphError> {
    let mut eng = SnapshotMorphEngine::new(
        MorphSpaceMode::Linear1D { wrap_loop: false },
        TransitionCurveConfig::linear(),
    )?;
    eng.register_parameter(mk_lin(1, "混响湿声", 0.0, 100.0, 0.0))?;
    eng.register_parameter(mk_disc(
        2,
        "算法档位",
        3,
        0,
        DiscreteSwitchRule::midpoint_default(),
    ))?;
    eng.register_scene(mk_scene(
        1,
        "干声",
        0.0,
        0.0,
        0.0,
        &[
            (1, ParameterValue::Continuous(0.0)),
            (2, ParameterValue::Discrete(0)),
        ],
    ))?;
    eng.register_scene(mk_scene(
        2,
        "大厅",
        0.5,
        0.5,
        0.5,
        &[
            (1, ParameterValue::Continuous(100.0)),
            (2, ParameterValue::Discrete(1)),
        ],
    ))?;
    eng.register_scene(mk_scene(
        3,
        "教堂",
        1.0,
        1.0,
        1.0,
        &[
            (1, ParameterValue::Continuous(50.0)),
            (2, ParameterValue::Discrete(2)),
        ],
    ))?;

    let o1 = eng.trigger_scene(
        SceneId(2),
        TransitionDurationSpec::FixedMs(100.0),
        None,
        InterruptionPolicy::IgnoreWhileActive,
    )?;
    assert!(o1.accepted && o1.phase == TransitionPhase::Running);
    let s1 = eng.advance(40.0)?;
    assert_eq!(
        s1.values.get(&ParameterId(1)),
        Some(&ParameterValue::Continuous(40.0))
    );
    assert_eq!(
        s1.values.get(&ParameterId(2)),
        Some(&ParameterValue::Discrete(0))
    );

    let ign = eng.trigger_scene(
        SceneId(3),
        TransitionDurationSpec::FixedMs(100.0),
        None,
        InterruptionPolicy::IgnoreWhileActive,
    )?;
    assert!(!ign.accepted && eng.telemetry().total_interruptions_ignored == 1);

    eng.pause_transition()?;
    assert_eq!(eng.phase(), TransitionPhase::Paused);
    assert_eq!(
        eng.advance(50.0)?.values.get(&ParameterId(1)),
        Some(&ParameterValue::Continuous(40.0))
    );
    eng.resume_transition()?;

    let q_out = eng.trigger_scene(
        SceneId(3),
        TransitionDurationSpec::FixedMs(100.0),
        None,
        InterruptionPolicy::QueueLatestAfterCurrent,
    )?;
    assert!(q_out.queued && eng.queued_request().is_some());
    let s2 = eng.advance(60.0)?;
    assert_eq!(s2.phase, TransitionPhase::Running);
    assert_eq!(
        s2.values.get(&ParameterId(1)),
        Some(&ParameterValue::Continuous(100.0))
    );
    assert_eq!(
        eng.advance(50.0)?.values.get(&ParameterId(1)),
        Some(&ParameterValue::Continuous(75.0))
    );

    eng.trigger_scene(
        SceneId(1),
        TransitionDurationSpec::FixedMs(200.0),
        None,
        InterruptionPolicy::RetargetWithRemainingTime,
    )?;
    if let Some(a) = eng.active_transition() {
        assert_close(a.duration_ms, 50.0, 1e-6);
    }

    let snap = eng.trigger_scene(
        SceneId(2),
        TransitionDurationSpec::FixedMs(100.0),
        None,
        InterruptionPolicy::CancelAndSnapToTarget,
    )?;
    assert_eq!(snap.phase, TransitionPhase::Settled);
    assert_eq!(
        eng.current_values().get(&ParameterId(1)),
        Some(&ParameterValue::Continuous(100.0))
    );

    eng.trigger_scene(
        SceneId(1),
        TransitionDurationSpec::FixedMs(100.0),
        None,
        InterruptionPolicy::RetargetFromCurrentSmooth,
    )?;
    eng.advance(25.0)?;
    eng.trigger_scene(
        SceneId(3),
        TransitionDurationSpec::FixedMs(100.0),
        None,
        InterruptionPolicy::JumpToPreviousThenStart,
    )?;
    assert_eq!(
        eng.current_values().get(&ParameterId(1)),
        Some(&ParameterValue::Continuous(0.0))
    );

    eng.advance(20.0)?;
    eng.revert_to_source(50.0, None)?;
    assert_eq!(eng.telemetry().total_reverts, 1);
    eng.cancel_freeze_current()?;
    assert_eq!(eng.phase(), TransitionPhase::Cancelled);
    Ok(())
}

#[test]
fn trajectory_duration_specs_audit_lock_and_chinese_errors() -> Result<(), SnapshotMorphError> {
    let mut eng = SnapshotMorphEngine::new(
        MorphSpaceMode::BilinearQuad2D(SceneId(1), SceneId(2), SceneId(3), SceneId(4)),
        TransitionCurveConfig::smooth_s_curve(),
    )?;
    eng.register_parameter(mk_lin(1, "滤波", 0.0, 1.0, 0.0))?;
    eng.register_scene(mk_scene(
        1,
        "S1",
        0.0,
        0.0,
        0.0,
        &[(1, ParameterValue::Continuous(0.0))],
    ))?;
    eng.register_scene(mk_scene(
        2,
        "S2",
        0.3,
        1.0,
        0.0,
        &[(1, ParameterValue::Continuous(0.5))],
    ))?;
    eng.register_scene(mk_scene(
        3,
        "S3",
        0.6,
        0.0,
        1.0,
        &[(1, ParameterValue::Continuous(0.5))],
    ))?;
    eng.register_scene(mk_scene(
        4,
        "S4",
        1.0,
        1.0,
        1.0,
        &[(1, ParameterValue::Continuous(1.0))],
    ))?;

    assert_eq!(
        eng.evaluate_static_at(MorphCoordinate::Plane2D(Point2D { x: 0.5, y: 0.5 }))?
            .values
            .get(&ParameterId(1)),
        Some(&ParameterValue::Continuous(0.5))
    );
    eng.lock_scene(SceneId(2), true)?;
    assert!(matches!(
        eng.update_scene_value(SceneId(2), ParameterId(1), ParameterValue::Continuous(0.2)),
        Err(SnapshotMorphError::SceneLocked(SceneId(2)))
    ));

    assert_close(
        TransitionDurationSpec::TempoSyncedBeats {
            beats: 2.0,
            bpm: 120.0,
        }
        .resolve_ms(1.0)?,
        1000.0,
        1e-6,
    );
    assert_close(
        TransitionDurationSpec::ProportionalToDistance {
            ms_per_unit: 400.0,
            min_ms: 50.0,
            max_ms: 300.0,
        }
        .resolve_ms(1.0)?,
        300.0,
        1e-6,
    );

    let (w1, w4) = (
        SceneWeightVector::single(SceneId(1))?,
        SceneWeightVector::single(SceneId(4))?,
    );
    let traj = eng.evaluate_automation_trajectory(
        &w1,
        &w4,
        200.0,
        TransitionCurveConfig::smooth_s_curve(),
        5,
    )?;
    assert_eq!(traj.len(), 5);
    assert_close(traj[4].time_ms, 200.0, 1e-9);

    let audit = eng.audit_integrity();
    assert_eq!(
        (
            audit.parameter_count,
            audit.scene_count,
            audit.locked_scene_count
        ),
        (1, 4, 1)
    );
    assert!(audit.issues.is_empty());
    assert_eq!(
        audit.fingerprint_fnv1a64,
        eng.audit_integrity().fingerprint_fnv1a64
    );

    let errors = [
        SnapshotMorphError::EmptyName("参数"),
        SnapshotMorphError::InvalidNumeric("坐标", f64::NAN),
        SnapshotMorphError::OutOfRange("进度", 1.5, 0.0, 1.0),
        SnapshotMorphError::DuplicateParameter(ParameterId(1)),
        SnapshotMorphError::UnknownParameter(ParameterId(9)),
        SnapshotMorphError::DuplicateScene(SceneId(1)),
        SnapshotMorphError::UnknownScene(SceneId(8)),
        SnapshotMorphError::SceneLocked(SceneId(2)),
        SnapshotMorphError::TypeMismatch(ParameterId(1), "浮点"),
        SnapshotMorphError::ValueOutOfDomain(ParameterId(1), "越界"),
        SnapshotMorphError::MissingSceneParameter(SceneId(1), ParameterId(2)),
        SnapshotMorphError::EmptySceneSet,
        SnapshotMorphError::InsufficientScenes("二维", 4, 2),
        SnapshotMorphError::DegenerateSimplex("共线"),
        SnapshotMorphError::InvalidConfig("非法"),
        SnapshotMorphError::InvalidTransitionState("状态非法"),
    ];
    for e in errors {
        let msg = e.to_string();
        assert!(!msg.is_empty() && msg.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
    }
    Ok(())
}
