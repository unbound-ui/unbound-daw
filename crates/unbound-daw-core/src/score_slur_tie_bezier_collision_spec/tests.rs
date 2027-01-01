use super::*;

#[test]
fn build_slur_above_and_tie_below_curves() {
    let config = BezierSpecConfig::default();
    let slur = CurveSpanInput {
        id: "slur-1".to_string(),
        kind: CurveKind::Slur,
        placement: Placement::Above,
        start: Point2D::new(0.0, 2.0),
        end: Point2D::new(8.0, 2.0),
        start_measure: 1,
        end_measure: 1,
        system_index: 0,
        extra_arch_height: 0.0,
    };
    let tie = CurveSpanInput {
        id: "tie-1".to_string(),
        kind: CurveKind::Tie,
        placement: Placement::Below,
        start: Point2D::new(0.0, 2.0),
        end: Point2D::new(8.0, 2.0),
        start_measure: 1,
        end_measure: 1,
        system_index: 0,
        extra_arch_height: 0.0,
    };
    let b_slur = build_cubic_bezier(&slur, &config);
    let b_tie = build_cubic_bezier(&tie, &config);
    assert!(b_slur.is_ok());
    assert!(b_tie.is_ok());
    if let (Ok(s), Ok(t)) = (b_slur, b_tie) {
        assert!(s.p1.y > s.p0.y);
        assert!(s.p2.y > s.p3.y);
        assert!(t.p1.y < t.p0.y);
        assert!(t.p2.y < t.p3.y);
        assert!(s.approx_arc_length(25) > 8.0);
        assert!((s.evaluate(0.5).y - s.p0.y) > (s.p0.y - t.evaluate(0.5).y));
    }
}

#[test]
fn split_span_across_three_measures_and_system_break() {
    let config = BezierSpecConfig::default();
    let span = CurveSpanInput {
        id: "slur-multi".to_string(),
        kind: CurveKind::Slur,
        placement: Placement::Above,
        start: Point2D::new(1.0, 0.0),
        end: Point2D::new(28.0, 1.0),
        start_measure: 1,
        end_measure: 3,
        system_index: 0,
        extra_arch_height: 0.2,
    };
    let boundaries = vec![
        MeasureBoundary {
            measure_index: 1,
            system_index: 0,
            start_x: 0.0,
            end_x: 10.0,
        },
        MeasureBoundary {
            measure_index: 2,
            system_index: 0,
            start_x: 10.0,
            end_x: 20.0,
        },
        MeasureBoundary {
            measure_index: 3,
            system_index: 1,
            start_x: 20.0,
            end_x: 30.0,
        },
    ];
    let result = split_span_across_measures(&span, &boundaries, &config);
    assert!(result.is_ok());
    if let Ok(parts) = result {
        assert_eq!(parts.len(), 3);
        assert_eq!(parts[0].0, 1);
        assert_eq!(parts[0].1, 0);
        assert!(!parts[0].2);
        assert!(parts[0].3);
        assert_eq!(parts[1].0, 2);
        assert!(parts[1].2);
        assert!(parts[1].3);
        assert_eq!(parts[2].0, 3);
        assert_eq!(parts[2].1, 1);
        assert!(parts[2].2);
        assert!(!parts[2].3);
    }
}

#[test]
fn collision_avoidance_lifts_curve_past_notehead_and_accidental() {
    let config = BezierSpecConfig::default();
    let span = CurveSpanInput {
        id: "slur-hit".to_string(),
        kind: CurveKind::Slur,
        placement: Placement::Above,
        start: Point2D::new(0.0, 0.0),
        end: Point2D::new(10.0, 0.0),
        start_measure: 1,
        end_measure: 1,
        system_index: 0,
        extra_arch_height: 0.0,
    };
    let initial = match build_cubic_bezier(&span, &config) {
        Ok(b) => b,
        Err(_) => return assert!(false),
    };
    let obstacles = vec![
        CollisionObstacle {
            id: "obs-note".to_string(),
            kind: ObstacleKind::Notehead,
            measure_index: 1,
            system_index: 0,
            bounds: RectBounds::new(4.2, 0.5, 5.8, 2.2),
            weight: 1.0,
        },
        CollisionObstacle {
            id: "obs-acc".to_string(),
            kind: ObstacleKind::Accidental,
            measure_index: 1,
            system_index: 0,
            bounds: RectBounds::new(3.0, 0.4, 3.8, 1.8),
            weight: 1.2,
        },
    ];
    let (resolved, before, after, iters, lift) =
        resolve_bezier_collisions(initial, Placement::Above, &obstacles, &config);
    assert!(before > 0);
    assert_eq!(after, 0);
    assert!(iters > 0);
    assert!(lift > 0.0);
    assert!(resolved.evaluate(0.5).y > initial.evaluate(0.5).y);
}

#[test]
fn curvature_quality_prefers_clean_curve_over_colliding_curve() {
    let config = BezierSpecConfig::default();
    let span = CurveSpanInput {
        id: "slur-q".to_string(),
        kind: CurveKind::Slur,
        placement: Placement::Above,
        start: Point2D::new(0.0, 0.0),
        end: Point2D::new(10.0, 0.0),
        start_measure: 1,
        end_measure: 1,
        system_index: 0,
        extra_arch_height: 0.0,
    };
    let bezier = match build_cubic_bezier(&span, &config) {
        Ok(b) => b,
        Err(_) => return assert!(false),
    };
    let clean = score_bezier_quality(bezier, CurveKind::Slur, 0, &config);
    let dirty = score_bezier_quality(bezier, CurveKind::Slur, 3, &config);
    assert!(clean.symmetry_score >= 95.0);
    assert!(clean.total_score > dirty.total_score);
    assert_eq!(clean.grade, AestheticGrade::Excellent);
    assert!(dirty.collision_penalty > 0.0);
}

#[test]
fn layout_plan_is_deterministic_regardless_of_input_order() {
    let config = BezierSpecConfig::default();
    let span_a = CurveSpanInput {
        id: "a".to_string(),
        kind: CurveKind::Slur,
        placement: Placement::Above,
        start: Point2D::new(0.0, 0.0),
        end: Point2D::new(8.0, 0.0),
        start_measure: 1,
        end_measure: 1,
        system_index: 0,
        extra_arch_height: 0.0,
    };
    let span_b = CurveSpanInput {
        id: "b".to_string(),
        kind: CurveKind::Tie,
        placement: Placement::Below,
        start: Point2D::new(10.0, 0.0),
        end: Point2D::new(18.0, 0.0),
        start_measure: 2,
        end_measure: 2,
        system_index: 0,
        extra_arch_height: 0.0,
    };
    let obs = vec![
        CollisionObstacle {
            id: "o2".to_string(),
            kind: ObstacleKind::Stem,
            measure_index: 1,
            system_index: 0,
            bounds: RectBounds::new(3.5, 0.2, 4.0, 1.8),
            weight: 1.0,
        },
        CollisionObstacle {
            id: "o1".to_string(),
            kind: ObstacleKind::StaffLine,
            measure_index: 2,
            system_index: 0,
            bounds: RectBounds::new(10.0, -0.5, 18.0, -0.4),
            weight: 0.5,
        },
    ];
    let boundaries = vec![
        MeasureBoundary {
            measure_index: 1,
            system_index: 0,
            start_x: 0.0,
            end_x: 9.0,
        },
        MeasureBoundary {
            measure_index: 2,
            system_index: 0,
            start_x: 9.0,
            end_x: 19.0,
        },
    ];

    let r1 = plan_slur_tie_layout(
        &[span_a.clone(), span_b.clone()],
        &boundaries,
        &obs,
        &config,
    );
    let mut obs_rev = obs;
    obs_rev.reverse();
    let r2 = plan_slur_tie_layout(&[span_b, span_a], &boundaries, &obs_rev, &config);
    assert!(r1.is_ok());
    assert!(r2.is_ok());
    if let (Ok(rep1), Ok(rep2)) = (r1, r2) {
        assert_eq!(rep1.digest_fnv1a64, rep2.digest_fnv1a64);
        assert_eq!(rep1.segments.len(), 2);
        assert_eq!(rep1.total_collisions_after, 0);
    }
}

#[test]
fn error_messages_are_chinese_and_cover_invalid_inputs() {
    let config = BezierSpecConfig::default();
    let bad_span = CurveSpanInput {
        id: "bad-order".to_string(),
        kind: CurveKind::Slur,
        placement: Placement::Above,
        start: Point2D::new(5.0, 0.0),
        end: Point2D::new(2.0, 0.0),
        start_measure: 1,
        end_measure: 1,
        system_index: 0,
        extra_arch_height: 0.0,
    };
    let err = build_cubic_bezier(&bad_span, &config);
    assert!(err.is_err());
    if let Err(e) = err {
        let msg = e.to_string();
        assert!(msg.contains("终点横坐标"));
    }

    let dup_span = CurveSpanInput {
        id: "dup".to_string(),
        kind: CurveKind::Tie,
        placement: Placement::Above,
        start: Point2D::new(0.0, 0.0),
        end: Point2D::new(5.0, 0.0),
        start_measure: 1,
        end_measure: 1,
        system_index: 0,
        extra_arch_height: 0.0,
    };
    let err_dup = plan_slur_tie_layout(&[dup_span.clone(), dup_span], &[], &[], &config);
    assert!(err_dup.is_err());
    if let Err(e) = err_dup {
        assert!(e.to_string().contains("重复的曲线标识"));
    }
}
