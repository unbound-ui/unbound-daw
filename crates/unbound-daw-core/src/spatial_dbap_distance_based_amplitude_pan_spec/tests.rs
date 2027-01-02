use super::*;

fn assert_close(actual: f64, target: f64, tol: f64) {
    let diff = (actual - target).abs();
    assert!(
        diff <= tol,
        "数值偏差超限：实际值={}，目标值={}，差值={}，容差={}",
        actual,
        target,
        diff,
        tol
    );
}

fn check_ok<T>(res: Result<T, DbapError>, ctx: &str) -> Option<T> {
    match res {
        Ok(v) => Some(v),
        Err(e) => {
            assert!(false, "{}：{}", ctx, e);
            None
        }
    }
}

#[test]
fn rolloff_db_and_exponent_round_trip() {
    let Some(exp6) = check_ok(rolloff_db_to_exponent(6.0), "六分贝换算失败") else {
        return;
    };
    assert_close(exp6, 6.0 / 6.020599913279624, 1e-9);
    let Some(db_back) = check_ok(exponent_to_rolloff_db(exp6), "指数反算失败") else {
        return;
    };
    assert_close(db_back, 6.0, 1e-9);
    assert!(rolloff_db_to_exponent(0.1).is_err());
    assert!(rolloff_db_to_exponent(30.0).is_err());
    assert!(rolloff_db_to_exponent(f64::NAN).is_err());
    assert!(rolloff_db_to_exponent(f64::INFINITY).is_err());
}

#[test]
fn equal_power_holds_for_irregular_2d_gallery() {
    let Some(engine) = check_ok(
        DbapEngine::new(
            SpeakerLayout::preset_irregular_gallery_2d(),
            DbapConfig::default(),
        ),
        "二维展厅引擎初始化失败",
    ) else {
        return;
    };

    for (idx, pos) in [
        Vec3::new_2d(0.0, 0.0),
        Vec3::new_2d(-2.5, 1.8),
        Vec3::new_2d(3.1, -1.2),
        Vec3::new_2d(-3.2, 2.8),
        Vec3::new_2d(9.0, 7.5),
    ]
    .iter()
    .enumerate()
    {
        let Some(sol) = check_ok(
            engine.solve_source(&DbapSourceInput::new((idx + 1) as u32, *pos)),
            "二维非规则声像求解失败",
        ) else {
            return;
        };
        assert_close(sol.total_power, 1.0, 1e-9);
        let share_sum: f64 = sol.gains.values().map(|g| g.energy_share).sum();
        assert_close(share_sum, 1.0, 1e-9);
    }
}

#[test]
fn equal_power_and_3d_hull_guard_hold_for_irregular_dome() {
    let config = DbapConfig::default()
        .with_rolloff_preset(RolloffPreset::Focused9dB)
        .with_hull_policy(ConvexHullGuardPolicy::ClampToHullBoundary);
    let Some(engine) = check_ok(
        DbapEngine::new(SpeakerLayout::preset_irregular_dome_3d(), config),
        "三维穹顶引擎初始化失败",
    ) else {
        return;
    };
    assert!(!engine.hull_3d().is_coplanar);
    assert!(engine.hull_3d().face_count() >= 4);

    for (idx, pos) in [
        Vec3::new(0.0, 0.0, 1.0),
        Vec3::new(-1.5, 1.2, 2.1),
        Vec3::new(2.0, -1.5, 0.4),
        Vec3::new(8.0, 8.0, 6.0),
    ]
    .iter()
    .enumerate()
    {
        let Some(sol) = check_ok(
            engine.solve_source(&DbapSourceInput::new((idx + 1) as u32, *pos)),
            "三维穹顶求解失败",
        ) else {
            return;
        };
        assert_close(sol.total_power, 1.0, 1e-9);
        if idx == 3 {
            assert!(!sol.hull_evaluation.inside_hull);
            assert!(sol.hull_evaluation.clamped);
            assert!(sol.hull_evaluation.outside_distance > 1.0);
        }
    }

    let Some(high_sol) = check_ok(
        engine.solve_source(&DbapSourceInput::new(99, Vec3::new(-1.9, 1.6, 2.6))),
        "顶层扬声器重合点求解失败",
    ) else {
        return;
    };
    assert_eq!(high_sol.dominant_speaker_id, 7);
}

#[test]
fn symmetry_verified_on_regular_quad() {
    let Some(quad_engine) = check_ok(
        DbapEngine::new(
            SpeakerLayout::preset_regular_quad_2d(),
            DbapConfig::default(),
        ),
        "方形布局初始化失败",
    ) else {
        return;
    };
    let Some(sol) = check_ok(
        quad_engine.solve_source(&DbapSourceInput::new(1, Vec3::new_2d(0.0, 0.0))),
        "方形中心求解失败",
    ) else {
        return;
    };
    for id in 1..=4 {
        assert_close(sol.gain_for_speaker(id), 0.5, 1e-9);
    }
    assert_close(sol.effective_speaker_count, 4.0, 1e-9);
    assert_eq!(sol.active_channel_ids(0.4).len(), 4);
}

#[test]
fn blur_radius_and_spread_prevent_singularity_and_widen_image() {
    let layout = SpeakerLayout::preset_irregular_gallery_2d();
    let Some(zero_engine) = check_ok(
        DbapEngine::new(
            layout.clone(),
            DbapConfig::default().with_blur_mode(BlurMode::AbsoluteMeters(0.0)),
        ),
        "零模糊引擎初始化失败",
    ) else {
        return;
    };

    let on_sp1 = DbapSourceInput::new(1, Vec3::new_2d(-3.2, 2.8));
    let Some(exact_sol) = check_ok(zero_engine.solve_source(&on_sp1), "零模糊重合点求解失败")
    else {
        return;
    };
    assert_close(exact_sol.gain_for_speaker(1), 1.0, 1e-9);
    assert_close(exact_sol.gain_for_speaker(2), 0.0, 1e-9);
    assert_close(exact_sol.total_power, 1.0, 1e-9);

    let Some(wide_engine) = check_ok(
        DbapEngine::new(
            layout,
            DbapConfig::default().with_blur_mode(BlurMode::AbsoluteMeters(2.5)),
        ),
        "大模糊引擎初始化失败",
    ) else {
        return;
    };
    let Some(wide_sol) = check_ok(wide_engine.solve_source(&on_sp1), "大模糊求解失败")
    else {
        return;
    };
    assert!(wide_sol.gain_for_speaker(1) < 0.9);
    assert!(wide_sol.effective_speaker_count > exact_sol.effective_speaker_count);

    let Some(spread_sol) = check_ok(
        zero_engine.solve_source(&on_sp1.with_spread(0.8)),
        "扩散参数求解失败",
    ) else {
        return;
    };
    assert!(spread_sol.effective_blur_radius > 0.0);
    assert!(spread_sol.effective_speaker_count > 1.5);

    let Some(override_sol) = check_ok(
        zero_engine.solve_source(&on_sp1.with_blur_override(1.5).with_rolloff_override_db(9.0)),
        "声源覆盖参数求解失败",
    ) else {
        return;
    };
    assert_close(override_sol.effective_blur_radius, 1.5, 1e-9);
    assert_close(override_sol.total_power, 1.0, 1e-9);
}

#[test]
fn higher_rolloff_sharpens_focus_toward_nearest_speaker() {
    let layout = SpeakerLayout::preset_irregular_gallery_2d();
    let probe = DbapSourceInput::new(1, Vec3::new_2d(-2.2, 1.9));

    let Some(low_engine) = check_ok(
        DbapEngine::new(
            layout.clone(),
            DbapConfig::default().with_rolloff_preset(RolloffPreset::Diffuse3dB),
        ),
        "三分贝滚降初始化失败",
    ) else {
        return;
    };
    let Some(high_engine) = check_ok(
        DbapEngine::new(
            layout,
            DbapConfig::default().with_rolloff_preset(RolloffPreset::Spotlight12dB),
        ),
        "十二分贝滚降初始化失败",
    ) else {
        return;
    };

    let Some(low_sol) = check_ok(low_engine.solve_source(&probe), "三分贝求解失败") else {
        return;
    };
    let Some(high_sol) = check_ok(high_engine.solve_source(&probe), "十二分贝求解失败")
    else {
        return;
    };

    assert_eq!(low_sol.dominant_speaker_id, 1);
    assert_eq!(high_sol.dominant_speaker_id, 1);
    assert!(high_sol.gain_for_speaker(1) > low_sol.gain_for_speaker(1));
    assert!(high_sol.effective_speaker_count < low_sol.effective_speaker_count);
}

#[test]
fn convex_hull_2d_and_extrapolation_policies_behave_as_specified() {
    let layout = SpeakerLayout::preset_l_shaped_room_2d();
    let far_src = DbapSourceInput::new(10, Vec3::new_2d(12.0, 10.0));

    let Some(u_eng) = check_ok(
        DbapEngine::new(
            layout.clone(),
            DbapConfig::default().with_hull_policy(ConvexHullGuardPolicy::Unclamped),
        ),
        "无限制策略初始化失败",
    ) else {
        return;
    };
    let Some(c_eng) = check_ok(
        DbapEngine::new(
            layout.clone(),
            DbapConfig::default().with_hull_policy(ConvexHullGuardPolicy::ClampToHullBoundary),
        ),
        "硬投影策略初始化失败",
    ) else {
        return;
    };
    let Some(s_eng) = check_ok(
        DbapEngine::new(
            layout.clone(),
            DbapConfig::default().with_hull_policy(ConvexHullGuardPolicy::SoftRollOffProjection {
                transition_radius: 2.0,
                boundary_blend: 0.7,
            }),
        ),
        "软过渡策略初始化失败",
    ) else {
        return;
    };
    let Some(a_eng) = check_ok(
        DbapEngine::new(
            layout,
            DbapConfig::default().with_hull_policy(
                ConvexHullGuardPolicy::AttenuatedExtrapolation {
                    outer_rolloff_db: 6.0,
                    max_attenuation_db: 24.0,
                },
            ),
        ),
        "衰减外延策略初始化失败",
    ) else {
        return;
    };

    let (Some(u_sol), Some(c_sol), Some(s_sol), Some(a_sol)) = (
        check_ok(u_eng.solve_source(&far_src), "无限制求解失败"),
        check_ok(c_eng.solve_source(&far_src), "硬投影求解失败"),
        check_ok(s_eng.solve_source(&far_src), "软过渡求解失败"),
        check_ok(a_eng.solve_source(&far_src), "衰减外延求解失败"),
    ) else {
        return;
    };

    assert!(!u_sol.hull_evaluation.inside_hull);
    assert!(!u_sol.hull_evaluation.clamped);
    assert!(c_sol.hull_evaluation.clamped);
    assert!(s_sol.hull_evaluation.clamped);
    assert!(a_sol.hull_evaluation.clamped);
    assert!(a_sol.hull_evaluation.extrapolation_gain < 1.0);
    assert!(a_sol.total_power < c_sol.total_power);
    assert!(c_sol.effective_speaker_count < u_sol.effective_speaker_count);
    assert!(c_eng.hull_2d().area() > 0.0);
    assert!(c_eng.hull_2d().perimeter() > 0.0);
}

#[test]
fn normalization_laws_equal_amplitude_and_hybrid_exponent() {
    let layout = SpeakerLayout::preset_irregular_gallery_2d();
    let probe = DbapSourceInput::new(1, Vec3::new_2d(0.5, 0.5));

    let Some(amp_eng) = check_ok(
        DbapEngine::new(
            layout.clone(),
            DbapConfig::default().with_normalization_law(NormalizationLaw::EqualAmplitude),
        ),
        "等幅值引擎初始化失败",
    ) else {
        return;
    };
    let Some(amp_sol) = check_ok(amp_eng.solve_source(&probe), "等幅值求解失败") else {
        return;
    };
    assert_close(amp_sol.total_amplitude, 1.0, 1e-9);

    let p = 3.0_f64;
    let Some(hyb_eng) = check_ok(
        DbapEngine::new(
            layout,
            DbapConfig::default().with_normalization_law(NormalizationLaw::HybridExponent(p)),
        ),
        "混合范数引擎初始化失败",
    ) else {
        return;
    };
    let Some(hyb_sol) = check_ok(hyb_eng.solve_source(&probe), "混合范数求解失败") else {
        return;
    };
    let lp_sum: f64 = hyb_sol.gains.values().map(|e| e.gain_linear.powf(p)).sum();
    assert_close(lp_sum, 1.0, 1e-9);
}

#[test]
fn speaker_weights_disabled_channels_and_smoother() {
    let mut layout = SpeakerLayout::preset_regular_quad_2d();
    assert!(layout.set_speaker_weight(1, 3.0).is_ok());
    assert!(layout.set_speaker_enabled(4, false).is_ok());

    let Some(engine) = check_ok(
        DbapEngine::new(layout, DbapConfig::default()),
        "权重测试引擎初始化失败",
    ) else {
        return;
    };
    let Some(sol_a) = check_ok(
        engine.solve_source(&DbapSourceInput::new(1, Vec3::new_2d(0.0, 0.0))),
        "中心权重求解失败",
    ) else {
        return;
    };
    assert_close(sol_a.gain_for_speaker(4), 0.0, 1e-12);
    assert!(sol_a.gain_for_speaker(1) > sol_a.gain_for_speaker(2));
    assert_close(sol_a.total_power, 1.0, 1e-9);

    let Some(sol_b) = check_ok(
        engine.solve_source(&DbapSourceInput::new(1, Vec3::new_2d(1.5, -1.5))),
        "偏移权重求解失败",
    ) else {
        return;
    };
    let Some(mut smoother) = check_ok(
        DbapGainSmoother::from_time_constant_ms(20.0, 5.0, true),
        "平滑器创建失败",
    ) else {
        return;
    };
    let _ = smoother.step(&sol_a);
    let mid = smoother.step(&sol_b);
    let mid_power: f64 = mid.values().map(|g| (*g) * (*g)).sum();
    assert_close(mid_power, 1.0, 1e-6);
}

#[test]
fn batch_solving_and_compliance_audit_are_deterministic() {
    let Some(engine) = check_ok(
        DbapEngine::new(
            SpeakerLayout::preset_irregular_dome_3d(),
            DbapConfig::default(),
        ),
        "批处理引擎初始化失败",
    ) else {
        return;
    };
    let sources = vec![
        DbapSourceInput::new(1, Vec3::new(-1.0, 1.0, 0.5)).with_gain(0.8),
        DbapSourceInput::new(2, Vec3::new(1.5, -0.5, 1.8)).with_gain(0.6),
        DbapSourceInput::new(3, Vec3::new(0.0, 0.0, 0.2)).with_gain(1.0),
    ];
    let (Some(batch_a), Some(batch_b)) = (
        check_ok(engine.solve_batch(&sources), "首次批处理失败"),
        check_ok(engine.solve_batch(&sources), "二次批处理失败"),
    ) else {
        return;
    };
    assert_eq!(batch_a.fingerprint_fnv1a, batch_b.fingerprint_fnv1a);
    assert_close(batch_a.total_output_power, batch_a.total_input_power, 1e-9);
    assert_eq!(batch_a.speaker_rms_gain.len(), 10);

    let Some(audit) = check_ok(engine.audit_layout_compliance(), "合规审计失败") else {
        return;
    };
    assert!(audit.passed);
    assert!(audit.singularity_safe);
    assert!(audit.exterior_guard_effective);
    assert!(audit.summary_zh.contains("合规检查通过"));
}

#[test]
fn error_branches_return_chinese_messages_and_reject_invalid_inputs() {
    let empty_layout = SpeakerLayout::new(DbapDimension::Planar2D, "空布局");
    match DbapEngine::new(empty_layout, DbapConfig::default()) {
        Err(err) => {
            assert_eq!(err.code(), "DBAP-E001");
            assert!(err.to_string().contains("可用扬声器数量不足"));
        }
        Ok(_) => assert!(false, "空布局应当返回错误"),
    }

    let dup_nodes = vec![
        SpeakerNode::new(1, Vec3::new_2d(-1.0, 0.0), "左"),
        SpeakerNode::new(1, Vec3::new_2d(1.0, 0.0), "右"),
    ];
    match SpeakerLayout::from_nodes(DbapDimension::Planar2D, "重复编号布局", dup_nodes) {
        Err(err) => assert_eq!(err.code(), "DBAP-E003"),
        Ok(_) => assert!(false, "重复编号应当返回错误"),
    }

    let coinciding = vec![
        SpeakerNode::new(1, Vec3::new_2d(1.0, 1.0), "甲"),
        SpeakerNode::new(2, Vec3::new_2d(1.0, 1.0), "乙"),
    ];
    match SpeakerLayout::from_nodes(DbapDimension::Planar2D, "退化布局", coinciding) {
        Err(err) => assert_eq!(err.code(), "DBAP-E009"),
        Ok(_) => assert!(false, "重合坐标布局应当返回退化错误"),
    }

    let zero_weights = vec![
        SpeakerNode::new(1, Vec3::new_2d(-1.0, 0.0), "左").with_weight(0.0),
        SpeakerNode::new(2, Vec3::new_2d(1.0, 0.0), "右").with_weight(0.0),
    ];
    match SpeakerLayout::from_nodes(DbapDimension::Planar2D, "零权重布局", zero_weights) {
        Err(err) => assert_eq!(err.code(), "DBAP-E008"),
        Ok(_) => assert!(false, "全零权重应当返回错误"),
    }

    let Some(engine) = check_ok(
        DbapEngine::new(
            SpeakerLayout::preset_regular_quad_2d(),
            DbapConfig::default(),
        ),
        "初始化失败",
    ) else {
        return;
    };
    let nan_src = DbapSourceInput::new(1, Vec3::new_2d(f64::NAN, 0.0));
    match engine.solve_source(&nan_src) {
        Err(err) => {
            assert_eq!(err.code(), "DBAP-E004");
            assert!(err.to_string().contains("非有限数值"));
        }
        Ok(_) => assert!(false, "空值坐标应当被拒绝"),
    }
    assert!(engine.solve_batch(&[]).is_err());
    assert!(DbapGainSmoother::new(1.5, true).is_err());
}
