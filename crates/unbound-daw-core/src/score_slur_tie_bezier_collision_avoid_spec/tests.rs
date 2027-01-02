use super::*;

fn sample_anchor(note_id: u64, x_sp: f64, y_sp: f64, stem_up: bool, has_dot: bool) -> NoteAnchor {
    NoteAnchor {
        note_id,
        x_sp,
        y_sp,
        stem_up,
        has_dot,
        system_index: 0,
        measure_index: 0,
        staff_index: 0,
    }
}

#[test]
fn dynamic_height_formula_clamps_correctly() -> Result<(), SlurTieLayoutError> {
    let engine = SlurTieLayoutEngine::new(CollisionAvoidParams::default())?;
    let h_short = engine.compute_dynamic_height_sp(0.5);
    assert!((h_short - 0.55).abs() < 1e-9);

    let h_mid = engine.compute_dynamic_height_sp(5.0);
    assert!((h_mid - 0.85).abs() < 1e-9);

    let h_long = engine.compute_dynamic_height_sp(30.0);
    assert!((h_long - 1.80).abs() < 1e-9);

    let h_nan = engine.compute_dynamic_height_sp(f64::NAN);
    assert!((h_nan - 0.55).abs() < 1e-9);
    Ok(())
}

#[test]
fn tie_defaults_opposite_to_stem_direction() {
    let a1 = sample_anchor(1, 0.0, 2.0, true, false);
    let a2 = sample_anchor(2, 4.0, 2.0, true, false);
    assert_eq!(
        SlurTieLayoutEngine::default_direction(SlurTieKind::Tie, &a1, &a2),
        ArcDirection::Down
    );

    let b1 = sample_anchor(3, 0.0, 2.0, false, false);
    let b2 = sample_anchor(4, 4.0, 2.0, false, false);
    assert_eq!(
        SlurTieLayoutEngine::default_direction(SlurTieKind::Tie, &b1, &b2),
        ArcDirection::Up
    );
}

#[test]
fn dot_clearance_shifts_start_endpoint_rightward() -> Result<(), SlurTieLayoutError> {
    let engine = SlurTieLayoutEngine::new(CollisionAvoidParams::default())?;
    let no_dot = SlurTieSpecInput {
        id: "tie_plain".to_string(),
        kind: SlurTieKind::Tie,
        start: sample_anchor(1, 1.0, 0.0, false, false),
        end: sample_anchor(2, 5.0, 0.0, false, false),
        preferred_direction: None,
        allow_direction_flip: false,
        system_right_barline_x_sp: None,
        next_system_clef_right_x_sp: None,
    };
    let with_dot = SlurTieSpecInput {
        id: "tie_dotted".to_string(),
        start: sample_anchor(1, 1.0, 0.0, false, true),
        ..no_dot.clone()
    };

    let s_plain = engine.solve_single(&no_dot, &[])?;
    let s_dotted = engine.solve_single(&with_dot, &[])?;
    assert_eq!(s_plain.len(), 1);
    assert_eq!(s_dotted.len(), 1);
    let diff = s_dotted[0].curve.p0.x_sp - s_plain[0].curve.p0.x_sp;
    assert!((diff - 0.25).abs() < 1e-9);
    assert!((s_plain[0].curve.p0.x_sp - 1.35).abs() < 1e-9);
    assert!((s_plain[0].curve.p3.x_sp - 4.65).abs() < 1e-9);
    Ok(())
}

#[test]
fn lift_iterations_resolve_mid_span_obstacle_collision() -> Result<(), SlurTieLayoutError> {
    let engine = SlurTieLayoutEngine::new(CollisionAvoidParams::default())?;
    let spec = SlurTieSpecInput {
        id: "tie_avoid".to_string(),
        kind: SlurTieKind::Tie,
        start: sample_anchor(10, 0.0, 0.0, false, false),
        end: sample_anchor(11, 6.0, 0.0, false, false),
        preferred_direction: Some(ArcDirection::Up),
        allow_direction_flip: false,
        system_right_barline_x_sp: None,
        next_system_clef_right_x_sp: None,
    };
    let obstacle = ScoreObstacle {
        id: "acc_1".to_string(),
        kind: ObstacleKind::Accidental,
        bounds: BoundingBoxSp {
            min_x_sp: 2.5,
            min_y_sp: 0.65,
            max_x_sp: 3.5,
            max_y_sp: 1.15,
        },
        staff_index: 0,
        system_index: 0,
    };

    let segs = engine.solve_single(&spec, &[obstacle])?;
    assert_eq!(segs.len(), 1);
    assert!(segs[0].remaining_collisions.is_empty());
    assert!(segs[0].iterations_used >= 1);
    assert!(segs[0].iterations_used <= 3);
    assert!(!segs[0].flipped_direction);
    Ok(())
}

#[test]
fn flips_direction_when_obstacle_wall_blocks_primary_side() -> Result<(), SlurTieLayoutError> {
    let engine = SlurTieLayoutEngine::new(CollisionAvoidParams::default())?;
    let spec = SlurTieSpecInput {
        id: "slur_flip".to_string(),
        kind: SlurTieKind::Slur,
        start: sample_anchor(20, 0.0, 0.0, false, false),
        end: sample_anchor(21, 6.0, 0.0, false, false),
        preferred_direction: Some(ArcDirection::Up),
        allow_direction_flip: true,
        system_right_barline_x_sp: None,
        next_system_clef_right_x_sp: None,
    };
    let tall_stem = ScoreObstacle {
        id: "stem_wall".to_string(),
        kind: ObstacleKind::Stem,
        bounds: BoundingBoxSp {
            min_x_sp: 2.8,
            min_y_sp: 0.4,
            max_x_sp: 3.2,
            max_y_sp: 5.0,
        },
        staff_index: 0,
        system_index: 0,
    };

    let segs = engine.solve_single(&spec, &[tall_stem])?;
    assert_eq!(segs.len(), 1);
    assert!(segs[0].flipped_direction);
    assert_eq!(segs[0].direction, ArcDirection::Down);
    assert!(segs[0].remaining_collisions.is_empty());
    Ok(())
}

#[test]
fn system_break_splits_into_two_open_arcs() -> Result<(), SlurTieLayoutError> {
    let engine = SlurTieLayoutEngine::new(CollisionAvoidParams::default())?;
    let mut end = sample_anchor(31, 4.0, 1.0, false, false);
    end.system_index = 1;
    end.measure_index = 4;
    let spec = SlurTieSpecInput {
        id: "cross_sys".to_string(),
        kind: SlurTieKind::Tie,
        start: sample_anchor(30, 12.0, 1.0, false, false),
        end,
        preferred_direction: Some(ArcDirection::Up),
        allow_direction_flip: true,
        system_right_barline_x_sp: Some(15.0),
        next_system_clef_right_x_sp: Some(2.0),
    };

    let segs = engine.solve_single(&spec, &[])?;
    assert_eq!(segs.len(), 2);
    assert_eq!(segs[0].role, SlurTieSegmentRole::SystemBreakStart);
    assert_eq!(segs[0].system_index, 0);
    assert!((segs[0].curve.p3.x_sp - 15.60).abs() < 1e-9);

    assert_eq!(segs[1].role, SlurTieSegmentRole::SystemBreakEnd);
    assert_eq!(segs[1].system_index, 1);
    assert!((segs[1].curve.p0.x_sp - 1.50).abs() < 1e-9);
    Ok(())
}

#[test]
fn batch_report_aggregates_counts_and_rejects_duplicates() -> Result<(), SlurTieLayoutError> {
    let engine = SlurTieLayoutEngine::new(CollisionAvoidParams::default())?;
    let s1 = SlurTieSpecInput {
        id: "a".to_string(),
        kind: SlurTieKind::Tie,
        start: sample_anchor(1, 0.0, 0.0, true, false),
        end: sample_anchor(2, 4.0, 0.0, true, false),
        preferred_direction: None,
        allow_direction_flip: true,
        system_right_barline_x_sp: None,
        next_system_clef_right_x_sp: None,
    };
    let mut end2 = sample_anchor(4, 5.0, 0.0, false, false);
    end2.system_index = 1;
    let s2 = SlurTieSpecInput {
        id: "b".to_string(),
        kind: SlurTieKind::PhraseSlur,
        start: sample_anchor(3, 8.0, 0.0, false, false),
        end: end2,
        preferred_direction: None,
        allow_direction_flip: true,
        system_right_barline_x_sp: Some(12.0),
        next_system_clef_right_x_sp: Some(2.0),
    };

    let report = engine.solve_batch(&[s1.clone(), s2], &[])?;
    assert_eq!(report.total_segments, 3);
    assert_eq!(report.total_system_breaks, 1);
    assert_eq!(report.unresolved_collision_count, 0);
    assert_eq!(report.segments_by_id.len(), 2);

    let dup_err = engine.solve_batch(&[s1.clone(), s1], &[]);
    assert!(matches!(
        dup_err,
        Err(SlurTieLayoutError::DuplicateIdentifier(_))
    ));
    Ok(())
}

#[test]
fn validation_returns_chinese_errors() -> Result<(), SlurTieLayoutError> {
    let bad_params = CollisionAvoidParams {
        min_height_sp: 2.0,
        max_height_sp: 1.0,
        ..CollisionAvoidParams::default()
    };
    let err = SlurTieLayoutEngine::new(bad_params);
    assert!(err.is_err());
    if let Err(e) = err {
        let msg = e.to_string();
        assert!(msg.contains("最小弧高"));
    }

    let engine = SlurTieLayoutEngine::new(CollisionAvoidParams::default())?;
    let missing_bound = SlurTieSpecInput {
        id: "no_bound".to_string(),
        kind: SlurTieKind::Tie,
        start: sample_anchor(1, 0.0, 0.0, false, false),
        end: NoteAnchor {
            system_index: 1,
            ..sample_anchor(2, 4.0, 0.0, false, false)
        },
        preferred_direction: None,
        allow_direction_flip: false,
        system_right_barline_x_sp: None,
        next_system_clef_right_x_sp: None,
    };
    let res = engine.solve_single(&missing_bound, &[]);
    assert!(matches!(
        res,
        Err(SlurTieLayoutError::MissingSystemBreakBoundary(_))
    ));
    if let Err(e) = res {
        assert!(e.to_string().contains("跨行"));
    }
    Ok(())
}

#[test]
fn bezier_geometry_and_audit_work_deterministically() -> Result<(), SlurTieLayoutError> {
    let engine = SlurTieLayoutEngine::new(CollisionAvoidParams::default())?;
    let curve = CubicBezierSp {
        p0: Point2D::new(0.0, 0.0),
        p1: Point2D::new(1.0, 2.0),
        p2: Point2D::new(3.0, 2.0),
        p3: Point2D::new(4.0, 0.0),
    };
    let mid = curve.eval(0.5);
    assert!((mid.x_sp - 2.0).abs() < 1e-9);
    assert!((mid.y_sp - 1.5).abs() < 1e-9);
    assert!(curve.approx_arc_length_sp(16) > 4.0);
    assert!(curve.is_finite());

    let seg = SlurTieSegment {
        parent_id: "audit_1".to_string(),
        kind: SlurTieKind::Slur,
        role: SlurTieSegmentRole::Complete,
        system_index: 0,
        staff_index: 0,
        direction: ArcDirection::Up,
        curve,
        thickness_mid_sp: 0.18,
        thickness_end_sp: 0.06,
        height_sp: 2.0,
        iterations_used: 0,
        flipped_direction: false,
        remaining_collisions: Vec::new(),
    };
    let obs = ScoreObstacle {
        id: "lyric_1".to_string(),
        kind: ObstacleKind::Lyric,
        bounds: BoundingBoxSp {
            min_x_sp: 1.8,
            min_y_sp: 1.3,
            max_x_sp: 2.2,
            max_y_sp: 1.7,
        },
        staff_index: 0,
        system_index: 0,
    };
    let audited = engine.audit_collisions(&[seg], &[obs]);
    assert_eq!(audited.len(), 1);
    assert!((engine.sp_to_mm(2.0) - 3.5).abs() < 1e-9);
    Ok(())
}
