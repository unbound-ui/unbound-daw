use super::*;

#[test]
fn base_arch_clamps_to_limits_and_respects_cross_staff() {
    let planner = SlurTieArchPlanner::new();
    let short_tie = SlurTieInput {
        id: "tie-short".to_string(),
        kind: ArcKind::Tie,
        placement: ArcPlacement::Below,
        start: ScorePoint::new(0.0, 2.0),
        end: ScorePoint::new(0.5, 2.0),
        span_note_count: 2,
        cross_staff: false,
    };
    let h_short = planner.compute_base_arch(&short_tie);
    assert!(matches!(h_short, Ok(v) if (v - 0.55).abs() < 1e-9));

    let long_slur = SlurTieInput {
        id: "slur-long".to_string(),
        kind: ArcKind::Slur,
        placement: ArcPlacement::Above,
        start: ScorePoint::new(0.0, 4.0),
        end: ScorePoint::new(30.0, 4.0),
        span_note_count: 8,
        cross_staff: true,
    };
    let h_long = planner.compute_base_arch(&long_slur);
    assert!(matches!(h_long, Ok(v) if (v - 5.5).abs() < 1e-9));
}

#[test]
fn slope_is_clamped_and_thickness_offset_matches_placement() {
    let planner = SlurTieArchPlanner::new();
    let steep = SlurTieInput {
        id: "slur-steep".to_string(),
        kind: ArcKind::Slur,
        placement: ArcPlacement::Above,
        start: ScorePoint::new(1.0, 5.0),
        end: ScorePoint::new(5.0, -5.0),
        span_note_count: 3,
        cross_staff: false,
    };
    let layout = match planner.layout(&steep, &[]) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "意外错误：{err}");
            return;
        }
    };
    assert!((layout.slope_rad - (-0.65)).abs() < 1e-9);
    assert!(layout.inner_curve.p1.y_sp > layout.outer_curve.p1.y_sp);
    assert!(layout.outer_curve.eval(0.5).y_sp < layout.outer_curve.p0.y_sp);
    assert!(layout.avoidance.resolved);
    assert_eq!(layout.avoidance.iterations, 0);
}

#[test]
fn avoidance_lifts_curve_above_obstacle() {
    let planner = SlurTieArchPlanner::new();
    let slur = SlurTieInput {
        id: "slur-avoid".to_string(),
        kind: ArcKind::Slur,
        placement: ArcPlacement::Above,
        start: ScorePoint::new(0.0, 4.0),
        end: ScorePoint::new(8.0, 4.0),
        span_note_count: 4,
        cross_staff: false,
    };
    let obs = vec![ObstacleBox::new("stem-mid", 3.5, 4.5, 2.0, 4.0, 0.25)];
    let layout = match planner.layout(&slur, &obs) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "避让失败：{err}");
            return;
        }
    };
    assert!(layout.avoidance.resolved);
    assert!(layout.avoidance.iterations > 0);
    assert!(layout.avoidance.extra_lift_sp > 0.0);
    assert!(layout.avoidance.touched_obstacles.contains("stem-mid"));
    let mid = layout.outer_curve.eval(0.5);
    assert!(mid.y_sp < 1.75);
}

#[test]
fn unresolved_collision_returns_chinese_error() {
    let custom = ArchLimits {
        max_avoidance_iter: 2,
        lift_step_sp: 0.2,
        ..ArchLimits::default_for(ArcKind::Tie)
    };
    let planner = match SlurTieArchPlanner::new().with_limits(ArcKind::Tie, custom) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "初始化失败：{err}");
            return;
        }
    };
    let tie = SlurTieInput {
        id: "tie-blocked".to_string(),
        kind: ArcKind::Tie,
        placement: ArcPlacement::Below,
        start: ScorePoint::new(0.0, 0.0),
        end: ScorePoint::new(4.0, 0.0),
        span_note_count: 2,
        cross_staff: false,
    };
    let wall = vec![ObstacleBox::new("wall", 1.5, 2.5, 0.0, 5.0, 0.2)];
    let err = planner.layout(&tie, &wall).err();
    match err {
        Some(SlurTieSpecError::CollisionUnresolved { id, remaining }) => {
            assert_eq!(id, "tie-blocked");
            assert_eq!(remaining, 1);
            let msg = SlurTieSpecError::CollisionUnresolved { id, remaining }.to_string();
            assert!(msg.contains("避让迭代已达上限"));
        }
        other => assert!(false, "期望未解除碰撞错误，实际：{other:?}"),
    }
}

#[test]
fn batch_layout_preserves_sorted_keys_and_rejects_duplicates() {
    let planner = SlurTieArchPlanner::new();
    let inputs = vec![
        SlurTieInput {
            id: "b-slur".to_string(),
            kind: ArcKind::Slur,
            placement: ArcPlacement::Above,
            start: ScorePoint::new(2.0, 3.0),
            end: ScorePoint::new(6.0, 3.0),
            span_note_count: 3,
            cross_staff: false,
        },
        SlurTieInput {
            id: "a-tie".to_string(),
            kind: ArcKind::Tie,
            placement: ArcPlacement::Below,
            start: ScorePoint::new(0.0, 1.0),
            end: ScorePoint::new(2.0, 1.0),
            span_note_count: 2,
            cross_staff: false,
        },
    ];
    let batch = match planner.layout_batch(&inputs, &[]) {
        Ok(map) => map,
        Err(err) => {
            assert!(false, "批量布局失败：{err}");
            return;
        }
    };
    let keys: Vec<&str> = batch.keys().map(String::as_str).collect();
    assert_eq!(keys, vec!["a-tie", "b-slur"]);

    let dup_inputs = vec![inputs[0].clone(), inputs[0].clone()];
    assert!(matches!(
        planner.layout_batch(&dup_inputs, &[]),
        Err(SlurTieSpecError::DuplicateArcId { .. })
    ));
}

#[test]
fn validation_rejects_invalid_span_and_obstacles() {
    let planner = SlurTieArchPlanner::new();
    let bad_span = SlurTieInput {
        id: "bad".to_string(),
        kind: ArcKind::Slur,
        placement: ArcPlacement::Above,
        start: ScorePoint::new(5.0, 0.0),
        end: ScorePoint::new(5.0, 1.0),
        span_note_count: 2,
        cross_staff: false,
    };
    assert!(matches!(
        planner.layout(&bad_span, &[]),
        Err(SlurTieSpecError::InvalidSpan { .. })
    ));
    assert!(matches!(
        planner.layout(
            &bad_span,
            &[ObstacleBox::new("o1", 3.0, 1.0, 0.0, 1.0, 0.1)]
        ),
        Err(SlurTieSpecError::InvalidSpan { .. })
    ));
    let ok_input = SlurTieInput {
        id: "ok".to_string(),
        kind: ArcKind::Tie,
        placement: ArcPlacement::Above,
        start: ScorePoint::new(0.0, 0.0),
        end: ScorePoint::new(2.0, 0.0),
        span_note_count: 2,
        cross_staff: false,
    };
    assert!(matches!(
        planner.layout(
            &ok_input,
            &[ObstacleBox::new("o1", 3.0, 1.0, 0.0, 1.0, 0.1)]
        ),
        Err(SlurTieSpecError::InvalidObstacle { .. })
    ));
    let dup_obs = vec![
        ObstacleBox::new("dup", 0.5, 1.0, 5.0, 6.0, 0.1),
        ObstacleBox::new("dup", 1.1, 1.5, 5.0, 6.0, 0.1),
    ];
    assert!(matches!(
        planner.layout(&ok_input, &dup_obs),
        Err(SlurTieSpecError::DuplicateObstacleId { .. })
    ));
}

#[test]
fn bezier_sampling_and_bounds_work() {
    let curve = CubicBezier {
        p0: ScorePoint::new(0.0, 0.0),
        p1: ScorePoint::new(1.0, -2.0),
        p2: ScorePoint::new(3.0, -2.0),
        p3: ScorePoint::new(4.0, 0.0),
    };
    assert!(matches!(
        curve.sample_points(1),
        Err(SlurTieSpecError::InvalidSampleCount)
    ));
    let bounds = match curve.vertical_bounds(17) {
        Ok(b) => b,
        Err(err) => {
            assert!(false, "边界计算失败：{err}");
            return;
        }
    };
    assert!(bounds.0 < -1.4);
    assert!((bounds.1 - 0.0).abs() < 1e-9);
    let mid_deriv = curve.derivative(0.5);
    assert!(mid_deriv.x_sp > 0.0);
    assert!(mid_deriv.y_sp.abs() < 1e-9);
}
