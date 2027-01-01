use super::{
    ArcDirection, CollisionConfig, CurveKind, Obstacle, ObstacleKind, Point2D, RectSp,
    SlurTieSpanRequest, SlurTieSpecError, build_initial_bezier, build_staff_line_obstacles,
    detect_curve_collisions, resolve_batch_slur_ties, resolve_slur_tie_curve,
    split_cross_system_request,
};

fn sample_request(id: &str, kind: CurveKind, x0: f64, x1: f64, y: f64) -> SlurTieSpanRequest {
    SlurTieSpanRequest {
        id: String::from(id),
        kind,
        staff_index: 0,
        start_system: 0,
        end_system: 0,
        start: Point2D { x_sp: x0, y_sp: y },
        end: Point2D { x_sp: x1, y_sp: y },
        direction: ArcDirection::Above,
        nesting_depth: 0,
        voice_index: 0,
        crosses_barline: false,
        barline_x_sp: None,
        start_system_end_x_sp: None,
        end_system_start_x_sp: None,
    }
}

#[test]
fn initial_bezier_respects_arch_direction_and_nesting() {
    let config = CollisionConfig::default();
    let start = Point2D {
        x_sp: 0.0,
        y_sp: 2.0,
    };
    let end = Point2D {
        x_sp: 6.0,
        y_sp: 2.0,
    };
    let above = build_initial_bezier(CurveKind::Slur, start, end, ArcDirection::Above, 0, &config);
    assert!(above.is_ok());
    let Ok(above_curve) = above else { return };
    assert!(above_curve.eval(0.5).y_sp > 2.0);
    assert!(above_curve.arch_height_sp() >= config.min_arch_height_sp);

    let nested = build_initial_bezier(CurveKind::Slur, start, end, ArcDirection::Above, 2, &config);
    assert!(nested.is_ok());
    let Ok(nested_curve) = nested else { return };
    assert!(nested_curve.eval(0.5).y_sp > above_curve.eval(0.5).y_sp);

    let below = build_initial_bezier(CurveKind::Tie, start, end, ArcDirection::Below, 0, &config);
    assert!(below.is_ok());
    let Ok(below_curve) = below else { return };
    assert!(below_curve.eval(0.5).y_sp < 2.0);
}

#[test]
fn collision_solver_lifts_curve_above_blocking_accidental() {
    let config = CollisionConfig::default();
    let req = sample_request("slur-1", CurveKind::Slur, 0.0, 6.0, 4.0);
    let obstacle = Obstacle {
        id: String::from("acc-sharp"),
        kind: ObstacleKind::Accidental,
        bounds: RectSp {
            min_x_sp: 2.5,
            max_x_sp: 3.3,
            min_y_sp: 4.1,
            max_y_sp: 5.8,
        },
        staff_index: 0,
        system_index: 0,
    };
    let initial = build_initial_bezier(
        req.kind,
        req.start,
        req.end,
        req.direction,
        req.nesting_depth,
        &config,
    );
    assert!(initial.is_ok());
    let Ok(init_curve) = initial else { return };
    let pre_hits =
        detect_curve_collisions(&init_curve, req.kind, 0, 0, &[obstacle.clone()], &config);
    assert!(!pre_hits.is_empty());

    let solved = resolve_slur_tie_curve(&req, &[obstacle], &config);
    assert!(solved.is_ok());
    let Ok(seg) = solved else { return };
    assert!(seg.applied_lift_sp > 0.0);
    assert!(seg.remaining_collisions.is_empty());
    assert!(!seg.clamped_to_max_lift);
}

#[test]
fn cross_system_request_splits_with_open_edges() {
    let config = CollisionConfig::default();
    let req = SlurTieSpanRequest {
        id: String::from("tie-cross"),
        kind: CurveKind::Tie,
        staff_index: 0,
        start_system: 0,
        end_system: 1,
        start: Point2D {
            x_sp: 10.0,
            y_sp: 3.0,
        },
        end: Point2D {
            x_sp: 4.0,
            y_sp: 3.0,
        },
        direction: ArcDirection::Above,
        nesting_depth: 0,
        voice_index: 0,
        crosses_barline: true,
        barline_x_sp: Some(12.0),
        start_system_end_x_sp: Some(12.0),
        end_system_start_x_sp: Some(2.0),
    };
    let parts = split_cross_system_request(&req, &config);
    assert!(parts.is_ok());
    let Ok(segments) = parts else { return };
    assert_eq!(segments.len(), 2);
    assert!(!segments[0].1 && segments[0].2);
    assert!(segments[1].1 && !segments[1].2);
    assert!((segments[0].0.end.x_sp - 12.6).abs() < 1e-6);
    assert!((segments[1].0.start.x_sp - 1.5).abs() < 1e-6);
}

#[test]
fn batch_resolution_orders_ties_before_slurs_and_avoids_overlap() {
    let config = CollisionConfig::default();
    let slur = sample_request("slur-outer", CurveKind::Slur, 0.0, 8.0, 3.0);
    let tie = sample_request("tie-inner", CurveKind::Tie, 1.0, 5.0, 3.0);
    let first = resolve_batch_slur_ties(&[slur.clone(), tie.clone()], &[], &config);
    let second = resolve_batch_slur_ties(&[tie, slur], &[], &config);
    assert!(first.is_ok());
    assert!(second.is_ok());
    let (Ok(r1), Ok(r2)) = (first, second) else {
        return;
    };
    assert_eq!(r1.digest_fnv1a64, r2.digest_fnv1a64);
    assert_eq!(r1.segments[0].kind, CurveKind::Tie);
    assert_eq!(r1.segments[1].kind, CurveKind::Slur);
    assert!(r1.segments[1].bezier.eval(0.5).y_sp > r1.segments[0].bezier.eval(0.5).y_sp);
}

#[test]
fn staff_lines_and_max_lift_clamping_behave_deterministically() {
    let config = CollisionConfig {
        max_lift_sp: 1.0,
        ..CollisionConfig::default()
    };
    let lines = build_staff_line_obstacles(0, 0, 0.0, 12.0, 0.0, 5, 0.12);
    assert!(lines.is_ok());
    let Ok(line_obs) = lines else { return };
    assert_eq!(line_obs.len(), 5);

    let tall_wall = Obstacle {
        id: String::from("wall"),
        kind: ObstacleKind::Beam,
        bounds: RectSp {
            min_x_sp: 2.0,
            max_x_sp: 4.0,
            min_y_sp: 2.0,
            max_y_sp: 10.0,
        },
        staff_index: 0,
        system_index: 0,
    };
    let req = sample_request("slur-clamped", CurveKind::Slur, 0.0, 6.0, 3.0);
    let solved = resolve_slur_tie_curve(&req, &[tall_wall], &config);
    assert!(solved.is_ok());
    let Ok(seg) = solved else { return };
    assert!(seg.clamped_to_max_lift);
    assert!((seg.applied_lift_sp - config.max_lift_sp).abs() < 1e-6);
    assert!(!seg.remaining_collisions.is_empty());
}

#[test]
fn geometry_helpers_and_all_obstacle_variants_work() {
    let config = CollisionConfig::default();
    let p0 = Point2D::new(0.0, 2.0);
    let p3 = Point2D::new(10.0, 2.0);
    assert!(p0.is_ok() && p3.is_ok());
    let (Ok(start), Ok(end)) = (p0, p3) else {
        return;
    };
    let phrasing = build_initial_bezier(
        CurveKind::PhrasingSlur,
        start,
        end,
        ArcDirection::Above,
        0,
        &config,
    );
    assert!(phrasing.is_ok());
    let Ok(curve) = phrasing else { return };
    let mid_deriv = curve.derivative(0.5);
    assert!(mid_deriv.x_sp > 0.0);
    assert!(mid_deriv.y_sp.abs() < 1e-6);
    let bbox = curve.bounding_box(config.sample_segments, config.mid_thickness_sp);
    assert!((bbox.width() - 10.0).abs() < 1e-6);
    assert!(bbox.height() > config.min_arch_height_sp);

    let all_kinds = [
        ObstacleKind::Notehead,
        ObstacleKind::Stem,
        ObstacleKind::Accidental,
        ObstacleKind::Flag,
        ObstacleKind::Beam,
        ObstacleKind::StaffLine,
        ObstacleKind::Barline,
        ObstacleKind::Lyric,
        ObstacleKind::Articulation,
        ObstacleKind::OtherCurve,
    ];
    for kind in all_kinds {
        assert!(kind.extra_clearance_sp() > 0.0);
        assert!(kind.priority() > 0);
    }
}

#[test]
fn invalid_inputs_return_simplified_chinese_errors() {
    let config = CollisionConfig::default();
    let short_req = sample_request("too-short", CurveKind::Tie, 1.0, 1.1, 2.0);
    let err = resolve_slur_tie_curve(&short_req, &[], &config);
    assert!(matches!(err, Err(SlurTieSpecError::SpanTooShort { .. })));
    if let Err(e) = err {
        let msg = e.to_string();
        assert!(msg.contains("水平跨度过短"));
    }

    let dup_a = sample_request("dup-id", CurveKind::Slur, 0.0, 4.0, 2.0);
    let dup_b = sample_request("dup-id", CurveKind::Tie, 1.0, 5.0, 2.0);
    let dup_err = resolve_batch_slur_ties(&[dup_a, dup_b], &[], &config);
    assert!(matches!(dup_err, Err(SlurTieSpecError::DuplicateId { .. })));
    if let Err(e) = dup_err {
        assert!(e.to_string().contains("重复"));
    }

    let bad_lines = build_staff_line_obstacles(0, 0, 0.0, 5.0, 0.0, 0, 0.1);
    assert!(matches!(
        bad_lines,
        Err(SlurTieSpecError::InvalidStaffLineCount { value: 0 })
    ));
}
