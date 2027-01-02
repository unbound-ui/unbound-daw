use super::*;
use std::collections::BTreeSet;

fn make_range(start: u64, end: u64) -> TickRange {
    match TickRange::new(start, end) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "创建合法区间失败：{err}");
            TickRange { start: 0, end: 1 }
        }
    }
}

fn make_lane_with_points(
    lane_id: u64,
    param_id: u64,
    track_id: u64,
    take_lane: Option<u32>,
    pts: &[(u64, f64, CurveShape)],
) -> AutomationLane {
    let mut lane = match AutomationLane::new(lane_id, param_id, track_id, take_lane, 0.5, 0.0, 1.0)
    {
        Ok(l) => l,
        Err(err) => {
            assert!(false, "初始化轨道失败：{err}");
            AutomationLane {
                lane_id,
                parameter_id: param_id,
                track_id,
                take_lane_index: take_lane,
                default_value: 0.5,
                value_min: 0.0,
                value_max: 1.0,
                follow_enabled: true,
                locked: false,
                points: Vec::new(),
            }
        }
    };
    for (idx, &(tick, val, curve)) in pts.iter().enumerate() {
        lane.points.push(AutomationPoint::new(
            (lane_id * 1000) + (idx as u64) + 1,
            tick,
            BoundarySide::Center,
            val,
            curve,
            AnchorRole::UserPoint,
            0,
        ));
    }
    lane.sort_and_normalize();
    lane
}

fn assert_near(actual: f64, target: f64, eps: f64) {
    assert!(
        (actual - target).abs() <= eps,
        "数值偏差超限：actual={actual}, target={target}, eps={eps}"
    );
}

#[test]
fn test_constants_and_tick_range_geometry() {
    assert_eq!(default_ppq_ticks(), 960);
    assert!(max_timeline_ticks() >= 1_000_000_000);
    assert!(default_max_points_per_lane() >= 1024);
    assert!(default_max_undo_depth() >= 64);
    assert!(default_collinear_epsilon() > 0.0);
    assert!(default_crosstalk_tolerance() > 0.0);

    let r1 = make_range(960, 1920);
    let r2 = make_range(1440, 2880);
    assert_eq!(r1.len(), 960);
    assert!(r1.contains(960));
    assert!(!r1.contains(1920));
    assert!(r1.contains_inclusive(1920));
    assert!(r1.contains_strictly(1200));
    assert!(!r1.contains_strictly(960));
    assert!(r1.intersects(&r2));
    assert_eq!(r1.intersection(&r2), Some(make_range(1440, 1920)));
    assert_eq!(r1.shift_signed(-480), Ok(make_range(480, 1440)));
    assert!(TickRange::new(100, 100).is_err());
    assert!(TickRange::new(0, max_timeline_ticks() + 1).is_err());
    assert!(apply_signed_delta(10, -20).is_err());
}

#[test]
fn test_curve_shapes_and_validation() {
    assert_near(CurveShape::Linear.evaluate_ratio(0.5), 0.5, 1e-9);
    assert_near(CurveShape::StepHold.evaluate_ratio(0.99), 0.0, 1e-9);
    assert_near(CurveShape::StepHold.evaluate_ratio(1.0), 1.0, 1e-9);
    assert_near(CurveShape::FastStart.evaluate_ratio(0.5), 0.75, 1e-9);
    assert_near(CurveShape::SlowStart.evaluate_ratio(0.5), 0.25, 1e-9);
    assert_near(CurveShape::SCurve.evaluate_ratio(0.5), 0.5, 1e-9);
    let bz = CurveShape::Bezier { tension_bp: 5000 };
    assert!(bz.validate().is_ok());
    assert!(bz.evaluate_ratio(0.5) < 0.5);
    assert!(CurveShape::Bezier { tension_bp: 12000 }.validate().is_err());
    assert_ne!(CurveShape::Linear.code_tag(), bz.code_tag());
}

#[test]
fn test_move_clip_inserts_boundary_anchors_and_isolates_exterior_ramps() {
    let mut engine = match FollowEditEngine::new(AutomationFollowConfig::default()) {
        Ok(e) => e,
        Err(err) => {
            assert!(false, "创建引擎失败：{err}");
            return;
        }
    };
    let lane = make_lane_with_points(
        1,
        10,
        1,
        None,
        &[
            (0, 0.0, CurveShape::Linear),
            (1000, 0.2, CurveShape::Linear),
            (1500, 0.9, CurveShape::Linear),
            (2000, 0.4, CurveShape::Linear),
            (6000, 1.0, CurveShape::Linear),
        ],
    );
    assert!(engine.register_lane(lane).is_ok());

    let op = ClipEditOperation::Move {
        clip_id: 101,
        track_id: 1,
        take_lane_index: None,
        source_range: make_range(1000, 2000),
        target_start: 3000,
        target_track_id: None,
        target_take_lane: None,
    };
    let report = match engine.verify_undo_roundtrip_invariant(op.clone()) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "撤销一致性验证失败：{err}");
            return;
        }
    };
    assert!(report.passed);
    assert!(report.undo_matches_before);
    assert!(report.redo_matches_after);
    assert!(report.all_crosstalk_passed);

    let outcome = match engine.apply_edit(op) {
        Ok(o) => o,
        Err(err) => {
            assert!(false, "执行移动失败：{err}");
            return;
        }
    };
    assert!(outcome.inserted_anchor_count >= 6);
    assert!(summarize_outcome_zh(&outcome).contains("零斜坡串扰通过"));

    let updated = match engine.lane(1) {
        Some(l) => l,
        None => {
            assert!(false, "找不到轨道 1");
            return;
        }
    };
    let v_mid_dst = match updated.evaluate_at(3500, BoundarySide::Center) {
        Ok(v) => v,
        Err(_) => -1.0,
    };
    assert_near(v_mid_dst, 0.9, 1e-6);

    let v_exterior_before_src = match updated.evaluate_at(500, BoundarySide::Center) {
        Ok(v) => v,
        Err(_) => -1.0,
    };
    assert_near(v_exterior_before_src, 0.1, 1e-6);

    let v_exterior_between = match updated.evaluate_at(2500, BoundarySide::Center) {
        Ok(v) => v,
        Err(_) => -1.0,
    };
    assert_near(v_exterior_between, 0.475, 1e-6);

    let v_exterior_after_dst = match updated.evaluate_at(5000, BoundarySide::Center) {
        Ok(v) => v,
        Err(_) => -1.0,
    };
    assert_near(v_exterior_after_dst, 0.85, 1e-6);

    let inv = match engine.audit_lane_invariants(1) {
        Ok(r) => r,
        Err(_) => {
            assert!(false, "不变量审计失败");
            return;
        }
    };
    assert!(inv.passed);
    assert!(inv.anchor_count >= 4);
}

#[test]
fn test_subtick_and_adaptive_guard_anchor_modes() {
    for mode in [
        BoundaryAnchorMode::SubTickGuardOffset { offset_ticks: 2 },
        BoundaryAnchorMode::AdaptiveGuard {
            preferred_offset_ticks: 2,
        },
    ] {
        let mut cfg = AutomationFollowConfig::default();
        cfg.anchor_mode = mode;
        cfg.crosstalk_tolerance = 5e-3;
        let mut engine = match FollowEditEngine::new(cfg) {
            Ok(e) => e,
            Err(err) => {
                assert!(false, "配置初始化失败：{err}");
                return;
            }
        };
        let lane = make_lane_with_points(
            2,
            20,
            1,
            None,
            &[
                (0, 0.1, CurveShape::Linear),
                (1200, 0.8, CurveShape::Linear),
                (2000, 0.2, CurveShape::Linear),
                (4000, 0.9, CurveShape::Linear),
            ],
        );
        assert!(engine.register_lane(lane).is_ok());

        let op = ClipEditOperation::Copy {
            clip_id: 202,
            track_id: 1,
            take_lane_index: None,
            source_range: make_range(1000, 2000),
            target_start: 2500,
            target_track_id: None,
            target_take_lane: None,
        };
        let rep = match engine.verify_undo_roundtrip_invariant(op) {
            Ok(r) => r,
            Err(err) => {
                assert!(false, "保护偏移模式验证失败：{err}");
                return;
            }
        };
        assert!(rep.passed);
    }
}

#[test]
fn test_destination_overwrite_policies_replace_merge_crossfade_reject() {
    let base_lane = make_lane_with_points(
        3,
        30,
        1,
        None,
        &[
            (0, 0.1, CurveShape::Linear),
            (500, 0.9, CurveShape::Linear),
            (1000, 0.1, CurveShape::Linear),
            (2500, 0.3, CurveShape::Linear),
            (3000, 0.2, CurveShape::Linear),
        ],
    );
    let copy_op = ClipEditOperation::Copy {
        clip_id: 301,
        track_id: 1,
        take_lane_index: None,
        source_range: make_range(0, 1000),
        target_start: 2000,
        target_track_id: None,
        target_take_lane: None,
    };

    let mut reject_cfg = AutomationFollowConfig::default();
    reject_cfg.overwrite_policy = DestinationOverwritePolicy::RejectOnConflict;
    let mut reject_engine = match FollowEditEngine::new(reject_cfg) {
        Ok(e) => e,
        Err(_) => return,
    };
    assert!(reject_engine.register_lane(base_lane.clone()).is_ok());
    let reject_err = reject_engine.apply_edit(copy_op.clone());
    assert!(matches!(
        reject_err,
        Err(FollowEditError::DestinationConflict {
            lane_id: 3,
            conflict_count: 1,
            ..
        })
    ));

    let mut merge_inc_cfg = AutomationFollowConfig::default();
    merge_inc_cfg.overwrite_policy = DestinationOverwritePolicy::MergePreferIncoming;
    merge_inc_cfg.dedup_window_ticks = 10;
    let mut merge_inc = match FollowEditEngine::new(merge_inc_cfg) {
        Ok(e) => e,
        Err(_) => return,
    };
    assert!(merge_inc.register_lane(base_lane.clone()).is_ok());
    assert!(merge_inc.apply_edit(copy_op.clone()).is_ok());
    let v_inc = match merge_inc.lane(3) {
        Some(l) => match l.evaluate_at(2500, BoundarySide::Center) {
            Ok(v) => v,
            Err(_) => -1.0,
        },
        None => -1.0,
    };
    assert_near(v_inc, 0.9, 1e-6);

    let mut merge_exist_cfg = AutomationFollowConfig::default();
    merge_exist_cfg.overwrite_policy = DestinationOverwritePolicy::MergePreferExisting;
    merge_exist_cfg.dedup_window_ticks = 10;
    let mut merge_exist = match FollowEditEngine::new(merge_exist_cfg) {
        Ok(e) => e,
        Err(_) => return,
    };
    assert!(merge_exist.register_lane(base_lane.clone()).is_ok());
    assert!(merge_exist.apply_edit(copy_op.clone()).is_ok());
    let v_exist = match merge_exist.lane(3) {
        Some(l) => match l.evaluate_at(2500, BoundarySide::Center) {
            Ok(v) => v,
            Err(_) => -1.0,
        },
        None => -1.0,
    };
    assert_near(v_exist, 0.3, 1e-6);

    let mut xfade_cfg = AutomationFollowConfig::default();
    xfade_cfg.overwrite_policy = DestinationOverwritePolicy::CrossfadeBlend {
        fade_in_ticks: 200,
        fade_out_ticks: 200,
        steps: 4,
    };
    let mut xfade_engine = match FollowEditEngine::new(xfade_cfg) {
        Ok(e) => e,
        Err(_) => return,
    };
    assert!(xfade_engine.register_lane(base_lane).is_ok());
    let xfade_out = match xfade_engine.apply_edit(copy_op) {
        Ok(o) => o,
        Err(err) => {
            assert!(false, "交叉淡入淡出覆盖失败：{err}");
            return;
        }
    };
    assert!(xfade_out.inserted_anchor_count >= 8);
    let xfade_lane = match xfade_engine.lane(3) {
        Some(l) => l,
        None => return,
    };
    assert!(
        xfade_lane
            .points
            .iter()
            .any(|p| p.role == AnchorRole::CrossfadeBlendPoint)
    );
}

#[test]
fn test_source_vacancy_policies_and_delete_ripple() {
    for policy in [
        SourceVacancyPolicy::HoldBoundaryLevel,
        SourceVacancyPolicy::ResetToDefault,
        SourceVacancyPolicy::LinearBridge,
        SourceVacancyPolicy::PreserveUnderlying,
    ] {
        let mut cfg = AutomationFollowConfig::default();
        cfg.source_vacancy_policy = policy;
        let mut engine = match FollowEditEngine::new(cfg) {
            Ok(e) => e,
            Err(_) => return,
        };
        let lane = make_lane_with_points(
            4,
            40,
            1,
            None,
            &[
                (0, 0.2, CurveShape::Linear),
                (1000, 0.2, CurveShape::Linear),
                (1500, 0.95, CurveShape::Linear),
                (2000, 0.8, CurveShape::Linear),
                (3000, 0.8, CurveShape::Linear),
            ],
        );
        assert!(engine.register_lane(lane).is_ok());
        let del = ClipEditOperation::Delete {
            clip_id: 401,
            track_id: 1,
            take_lane_index: None,
            source_range: make_range(1000, 2000),
            ripple_shift: false,
        };
        assert!(engine.apply_edit(del).is_ok());
        let mid_v = match engine.lane(4) {
            Some(l) => match l.evaluate_at(1500, BoundarySide::Center) {
                Ok(v) => v,
                Err(_) => -1.0,
            },
            None => -1.0,
        };
        match policy {
            SourceVacancyPolicy::HoldBoundaryLevel => assert_near(mid_v, 0.2, 1e-6),
            SourceVacancyPolicy::ResetToDefault => assert_near(mid_v, 0.5, 1e-6),
            SourceVacancyPolicy::LinearBridge => assert_near(mid_v, 0.5, 1e-6),
            SourceVacancyPolicy::PreserveUnderlying => assert_near(mid_v, 0.95, 1e-6),
        }
    }

    let mut ripple_engine = match FollowEditEngine::new(AutomationFollowConfig::default()) {
        Ok(e) => e,
        Err(_) => return,
    };
    let lane = make_lane_with_points(
        5,
        50,
        1,
        None,
        &[
            (0, 0.1, CurveShape::Linear),
            (1500, 0.9, CurveShape::Linear),
            (3000, 0.7, CurveShape::Linear),
        ],
    );
    assert!(ripple_engine.register_lane(lane).is_ok());
    let ripple_op = ClipEditOperation::Delete {
        clip_id: 402,
        track_id: 1,
        take_lane_index: None,
        source_range: make_range(1000, 2000),
        ripple_shift: true,
    };
    let rep = match ripple_engine.verify_undo_roundtrip_invariant(ripple_op.clone()) {
        Ok(r) => r,
        Err(_) => return,
    };
    assert!(rep.passed);
    assert!(ripple_engine.apply_edit(ripple_op).is_ok());
    let shifted_v = match ripple_engine.lane(5) {
        Some(l) => match l.evaluate_at(2000, BoundarySide::Center) {
            Ok(v) => v,
            Err(_) => -1.0,
        },
        None => -1.0,
    };
    assert_near(shifted_v, 0.7, 1e-6);
}

#[test]
fn test_trim_left_right_split_slip_and_duplicate_repeat() {
    for trim_policy in [
        TrimFollowPolicy::CropAndAnchor,
        TrimFollowPolicy::AnchorOnlyPreserveOutside,
        TrimFollowPolicy::ScaleProportionally,
    ] {
        let mut cfg = AutomationFollowConfig::default();
        cfg.trim_policy = trim_policy;
        let mut engine = match FollowEditEngine::new(cfg) {
            Ok(e) => e,
            Err(_) => return,
        };
        let lane = make_lane_with_points(
            6,
            60,
            1,
            None,
            &[
                (0, 0.1, CurveShape::Linear),
                (1000, 0.2, CurveShape::Linear),
                (1500, 0.9, CurveShape::Linear),
                (2000, 0.3, CurveShape::Linear),
                (4000, 0.8, CurveShape::Linear),
            ],
        );
        assert!(engine.register_lane(lane).is_ok());
        let trim_l = ClipEditOperation::TrimLeft {
            clip_id: 601,
            track_id: 1,
            take_lane_index: None,
            original_range: make_range(1000, 2000),
            new_start: 1400,
        };
        let rep_l = match engine.verify_undo_roundtrip_invariant(trim_l) {
            Ok(r) => r,
            Err(_) => return,
        };
        assert!(rep_l.passed);

        let trim_r = ClipEditOperation::TrimRight {
            clip_id: 602,
            track_id: 1,
            take_lane_index: None,
            original_range: make_range(1000, 2000),
            new_end: 2400,
        };
        let rep_r = match engine.verify_undo_roundtrip_invariant(trim_r) {
            Ok(r) => r,
            Err(_) => return,
        };
        assert!(rep_r.passed);
    }

    let mut engine = match FollowEditEngine::new(AutomationFollowConfig::default()) {
        Ok(e) => e,
        Err(_) => return,
    };
    let lane = make_lane_with_points(
        7,
        70,
        1,
        None,
        &[
            (0, 0.0, CurveShape::Linear),
            (500, 0.8, CurveShape::Linear),
            (1000, 0.2, CurveShape::Linear),
            (4000, 0.2, CurveShape::Linear),
        ],
    );
    assert!(engine.register_lane(lane).is_ok());

    let split_op = ClipEditOperation::SplitAt {
        clip_id: 701,
        track_id: 1,
        take_lane_index: None,
        range: make_range(0, 1000),
        split_tick: 400,
    };
    assert!(engine.apply_edit(split_op).is_ok());

    let slip_op = ClipEditOperation::SlipContent {
        clip_id: 701,
        track_id: 1,
        take_lane_index: None,
        range: make_range(0, 1000),
        content_delta_ticks: 100,
    };
    assert!(engine.apply_edit(slip_op).is_ok());

    let dup_op = ClipEditOperation::DuplicateRepeat {
        clip_id: 701,
        track_id: 1,
        take_lane_index: None,
        source_range: make_range(0, 1000),
        repeat_count: 2,
        stride_ticks: None,
    };
    assert!(engine.apply_edit(dup_op).is_ok());
    assert_eq!(engine.undo_depth(), 3);
    assert!(engine.undo().is_ok());
    assert!(engine.undo().is_ok());
    assert!(engine.undo().is_ok());
    assert_eq!(engine.undo_depth(), 0);
    assert_eq!(engine.redo_depth(), 3);
    assert!(engine.redo().is_ok());
}

#[test]
fn test_take_lane_scoping_cross_track_move_locked_skip_and_comp_clip() {
    let mut cfg = AutomationFollowConfig::default();
    cfg.take_lane_scope = TakeLaneScope::MatchedTakeLaneOnly;
    let mut engine = match FollowEditEngine::new(cfg) {
        Ok(e) => e,
        Err(_) => return,
    };

    let lane_t1_take0 = make_lane_with_points(
        10,
        100,
        1,
        Some(0),
        &[
            (0, 0.2, CurveShape::Linear),
            (500, 0.9, CurveShape::Linear),
            (1000, 0.2, CurveShape::Linear),
        ],
    );
    let lane_t1_take1 = make_lane_with_points(
        11,
        100,
        1,
        Some(1),
        &[
            (0, 0.1, CurveShape::Linear),
            (1000, 0.1, CurveShape::Linear),
        ],
    );
    let mut lane_t2_take0 = make_lane_with_points(
        12,
        100,
        2,
        Some(0),
        &[
            (0, 0.4, CurveShape::Linear),
            (3000, 0.4, CurveShape::Linear),
        ],
    );
    lane_t2_take0.locked = false;
    let mut lane_locked = make_lane_with_points(
        13,
        101,
        1,
        Some(0),
        &[
            (0, 0.5, CurveShape::Linear),
            (1000, 0.5, CurveShape::Linear),
        ],
    );
    lane_locked.locked = true;

    assert!(engine.register_lane(lane_t1_take0).is_ok());
    assert!(engine.register_lane(lane_t1_take1).is_ok());
    assert!(engine.register_lane(lane_t2_take0).is_ok());
    assert!(engine.register_lane(lane_locked).is_ok());

    let fp_take1_before = match engine.lane_fingerprint(11) {
        Ok(fp) => fp,
        Err(_) => 0,
    };
    let fp_locked_before = match engine.lane_fingerprint(13) {
        Ok(fp) => fp,
        Err(_) => 0,
    };

    let clip = ClipSegment {
        clip_id: 901,
        track_id: 1,
        take_lane_index: Some(0),
        range: make_range(0, 1000),
        muted: false,
        locked: false,
        active_comp_ranges: vec![make_range(100, 600), make_range(500, 900)],
    };
    let batch_out = match engine.apply_comp_clip_move(&clip, 1500, Some(2), Some(0)) {
        Ok(o) => o,
        Err(err) => {
            assert!(false, "跨轨拼接跟随移动失败：{err}");
            return;
        }
    };
    assert_eq!(batch_out.step_outcomes.len(), 1);
    assert_eq!(batch_out.step_outcomes[0].skipped_locked_lane_ids, vec![13]);
    assert_eq!(engine.lane_fingerprint(11), Ok(fp_take1_before));
    assert_eq!(engine.lane_fingerprint(13), Ok(fp_locked_before));

    let v_dst = match engine.lane(12) {
        Some(l) => match l.evaluate_at(2000, BoundarySide::Center) {
            Ok(v) => v,
            Err(_) => -1.0,
        },
        None => -1.0,
    };
    assert_near(v_dst, 0.9, 1e-6);

    let mut explicit_set = BTreeSet::new();
    explicit_set.insert(10);
    let mut cfg2 = engine.config().clone();
    cfg2.take_lane_scope = TakeLaneScope::ExplicitLaneSet(explicit_set);
    assert!(engine.update_config(cfg2).is_ok());
    assert_eq!(engine.lanes().len(), 4);
}

#[test]
fn test_batch_atomic_rollback_pruning_and_error_localization() {
    let mut cfg = AutomationFollowConfig::default();
    cfg.overwrite_policy = DestinationOverwritePolicy::RejectOnConflict;
    let mut engine = match FollowEditEngine::new(cfg) {
        Ok(e) => e,
        Err(_) => return,
    };
    let lane = make_lane_with_points(
        20,
        200,
        1,
        None,
        &[
            (0, 0.0, CurveShape::Linear),
            (500, 0.5, CurveShape::Linear),
            (1000, 1.0, CurveShape::Linear),
            (3500, 0.4, CurveShape::Linear),
            (4000, 0.8, CurveShape::Linear),
        ],
    );
    assert!(engine.register_lane(lane).is_ok());
    let fp_before = engine.engine_fingerprint();

    let ops = vec![
        ClipEditOperation::SplitAt {
            clip_id: 1,
            track_id: 1,
            take_lane_index: None,
            range: make_range(0, 1000),
            split_tick: 400,
        },
        ClipEditOperation::Copy {
            clip_id: 1,
            track_id: 1,
            take_lane_index: None,
            source_range: make_range(0, 1000),
            target_start: 3000,
            target_track_id: None,
            target_take_lane: None,
        },
    ];
    let batch_res = engine.apply_batch(&ops, "原子批量测试");
    assert!(matches!(
        batch_res,
        Err(FollowEditError::DestinationConflict { .. })
    ));
    assert_eq!(engine.engine_fingerprint(), fp_before);
    assert_eq!(engine.undo_depth(), 0);

    let removed = match engine.prune_collinear_points(20) {
        Ok(n) => n,
        Err(_) => 999,
    };
    assert_eq!(removed, 1);

    let err_empty_undo = engine.undo();
    assert!(matches!(
        err_empty_undo,
        Err(FollowEditError::EmptyUndoStack)
    ));
    if let Err(e) = err_empty_undo {
        assert!(format!("{e}").contains("撤销栈为空"));
    }
    let err_empty_redo = engine.redo();
    assert!(matches!(
        err_empty_redo,
        Err(FollowEditError::EmptyRedoStack)
    ));
    if let Err(e) = err_empty_redo {
        assert!(format!("{e}").contains("重做栈为空"));
    }
    assert!(matches!(
        engine.apply_batch(&[], "空批"),
        Err(FollowEditError::BatchEmpty)
    ));
}
