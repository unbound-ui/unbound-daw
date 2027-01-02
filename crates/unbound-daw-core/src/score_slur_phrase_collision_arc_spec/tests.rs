use super::{
    AnchorPlacement, ArcAnchorSpec, ArcKind, ArcSide, ArcSpecError, ArcValidationConfig,
    CubicBezierArc, NoteAnchor, ObstacleBox, ObstacleKind, Point2D, Rect2D, SlurPhraseArcSpec,
    StemDirection, build_recommended_arc_curve, compute_recommended_apex_height,
    compute_stem_avoidance_lift, evaluate_bezier, evaluate_bezier_curvature,
    point_to_rect_distance, validate_arc_collection, validate_arc_spec, validate_config,
};
use std::collections::BTreeMap;

fn sample_notes() -> BTreeMap<u64, NoteAnchor> {
    let mut notes = BTreeMap::new();
    notes.insert(
        1,
        NoteAnchor {
            note_id: 1,
            tick: 0,
            staff_index: 0,
            voice_index: 0,
            measure_index: 0,
            notehead_center: Point2D::new(0.0, 0.0),
            stem_direction: StemDirection::Down,
            stem_tip: Some(Point2D::new(-0.5, -3.5)),
            has_flag: false,
            has_beam: false,
        },
    );
    notes.insert(
        2,
        NoteAnchor {
            note_id: 2,
            tick: 480,
            staff_index: 0,
            voice_index: 0,
            measure_index: 0,
            notehead_center: Point2D::new(8.0, 0.0),
            stem_direction: StemDirection::Down,
            stem_tip: Some(Point2D::new(7.5, -3.5)),
            has_flag: false,
            has_beam: false,
        },
    );
    notes.insert(
        3,
        NoteAnchor {
            note_id: 3,
            tick: 960,
            staff_index: 0,
            voice_index: 0,
            measure_index: 1,
            notehead_center: Point2D::new(16.0, 0.0),
            stem_direction: StemDirection::Up,
            stem_tip: Some(Point2D::new(16.5, 3.5)),
            has_flag: true,
            has_beam: false,
        },
    );
    notes.insert(
        4,
        NoteAnchor {
            note_id: 4,
            tick: 1440,
            staff_index: 1,
            voice_index: 0,
            measure_index: 1,
            notehead_center: Point2D::new(12.0, -10.0),
            stem_direction: StemDirection::Up,
            stem_tip: Some(Point2D::new(12.5, -6.5)),
            has_flag: false,
            has_beam: false,
        },
    );
    notes
}

fn valid_slur(id: u64) -> SlurPhraseArcSpec {
    let start = Point2D::new(0.0, 0.5);
    let end = Point2D::new(8.0, 0.5);
    let apex = 1.2;
    SlurPhraseArcSpec {
        id,
        kind: ArcKind::Slur,
        side: ArcSide::Above,
        start_anchor: ArcAnchorSpec {
            note_id: 1,
            placement: AnchorPlacement::Notehead,
            point: start,
            horizontal_offset: 0.0,
            vertical_clearance: 0.5,
        },
        end_anchor: ArcAnchorSpec {
            note_id: 2,
            placement: AnchorPlacement::Notehead,
            point: end,
            horizontal_offset: 0.0,
            vertical_clearance: 0.5,
        },
        curve: build_recommended_arc_curve(start, end, ArcSide::Above, apex),
        apex_height: apex,
        thickness_mid: 0.28,
        thickness_tip: 0.1,
        avoid_stems: true,
        nesting_level: 0,
        parent_arc_id: None,
    }
}

#[test]
fn valid_slur_passes_with_metrics() {
    let config = ArcValidationConfig::default();
    let notes = sample_notes();
    let arc = valid_slur(100);
    let result = validate_arc_spec(&arc, &notes, &[], &config);
    assert!(result.is_ok());
    if let Ok(metrics) = result {
        assert!((metrics.horizontal_span - 8.0).abs() < 1e-6);
        assert!(metrics.sampled_apex_height > 0.9);
        assert!(metrics.max_curvature > 0.0);
        assert!(metrics.estimated_length > 8.0);
        assert!(metrics.min_obstacle_clearance.is_none());
    }
}

#[test]
fn invalid_config_is_rejected_with_chinese_message() {
    let mut config = ArcValidationConfig::default();
    config.bezier_sample_steps = 4;
    let err = validate_config(&config);
    assert!(matches!(err, Err(ArcSpecError::InvalidConfig { .. })));
    if let Err(e) = err {
        assert!(e.to_string().contains("采样步数"));
    }
}

#[test]
fn cross_staff_and_reversed_order_are_detected() {
    let config = ArcValidationConfig::default();
    let notes = sample_notes();

    let mut cross = valid_slur(101);
    cross.end_anchor.note_id = 4;
    let res_cross = validate_arc_spec(&cross, &notes, &[], &config);
    assert!(matches!(
        res_cross,
        Err(ref errs) if errs.iter().any(|e| matches!(e, ArcSpecError::CrossStaffAnchor { .. }))
    ));

    let mut reversed = valid_slur(102);
    reversed.start_anchor.note_id = 2;
    reversed.end_anchor.note_id = 1;
    let res_rev = validate_arc_spec(&reversed, &notes, &[], &config);
    assert!(matches!(
        res_rev,
        Err(ref errs) if errs.iter().any(|e| matches!(e, ArcSpecError::InvalidAnchorOrder { .. }))
    ));
}

#[test]
fn stem_side_conflict_and_flag_collision_are_reported() {
    let config = ArcValidationConfig::default();
    let notes = sample_notes();
    let start = Point2D::new(0.0, 0.5);
    let end = Point2D::new(16.0, 0.5);
    let arc = SlurPhraseArcSpec {
        id: 200,
        kind: ArcKind::Slur,
        side: ArcSide::Above,
        start_anchor: ArcAnchorSpec {
            note_id: 1,
            placement: AnchorPlacement::Notehead,
            point: start,
            horizontal_offset: 0.0,
            vertical_clearance: 0.5,
        },
        end_anchor: ArcAnchorSpec {
            note_id: 3,
            placement: AnchorPlacement::Notehead,
            point: end,
            horizontal_offset: 0.0,
            vertical_clearance: 0.5,
        },
        curve: build_recommended_arc_curve(start, end, ArcSide::Above, 1.2),
        apex_height: 1.2,
        thickness_mid: 0.28,
        thickness_tip: 0.1,
        avoid_stems: true,
        nesting_level: 0,
        parent_arc_id: None,
    };

    let obstacles = [ObstacleBox {
        id: 90,
        kind: ObstacleKind::Flag,
        bounds: Rect2D::new(7.5, 0.2, 8.5, 1.8),
    }];

    let res = validate_arc_spec(&arc, &notes, &obstacles, &config);
    assert!(matches!(
        res,
        Err(ref errs)
            if errs.iter().any(|e| matches!(e, ArcSpecError::StemSideConflict { note_id: 3, .. }))
                && errs.iter().any(|e| matches!(e, ArcSpecError::ObstacleCollision { obstacle_id: 90, .. }))
    ));

    let lift = compute_stem_avoidance_lift(&arc.curve, arc.side, &obstacles, &config);
    assert!(lift > 0.5);
}

#[test]
fn non_concave_s_curve_is_rejected() {
    let config = ArcValidationConfig::default();
    let notes = sample_notes();
    let mut arc = valid_slur(300);
    arc.curve = CubicBezierArc {
        p0: Point2D::new(0.0, 0.5),
        p1: Point2D::new(2.0, 4.5),
        p2: Point2D::new(6.0, -3.5),
        p3: Point2D::new(8.0, 0.5),
    };
    let res = validate_arc_spec(&arc, &notes, &[], &config);
    assert!(matches!(
        res,
        Err(ref errs)
            if errs.iter().any(|e| matches!(e, ArcSpecError::ControlPointOutOfSide { .. }))
    ));

    let mut s_curve = valid_slur(301);
    s_curve.curve = CubicBezierArc {
        p0: Point2D::new(0.0, 0.5),
        p1: Point2D::new(1.0, 6.0),
        p2: Point2D::new(7.0, 0.6),
        p3: Point2D::new(8.0, 0.5),
    };
    let res_s = validate_arc_spec(&s_curve, &notes, &[], &config);
    assert!(matches!(
        res_s,
        Err(ref errs)
            if errs.iter().any(|e| matches!(e, ArcSpecError::NonConcaveCurvature { .. }))
    ));
}

#[test]
fn nested_phrase_arc_validates_gap_and_duplicates() {
    let config = ArcValidationConfig::default();
    let notes = sample_notes();

    let inner = SlurPhraseArcSpec {
        parent_arc_id: Some(500),
        nesting_level: 1,
        ..valid_slur(400)
    };

    let outer_start = Point2D::new(0.0, 0.5);
    let outer_end = Point2D::new(16.0, 0.5);
    let outer = SlurPhraseArcSpec {
        id: 500,
        kind: ArcKind::Phrase,
        side: ArcSide::Above,
        start_anchor: ArcAnchorSpec {
            note_id: 1,
            placement: AnchorPlacement::StemTip,
            point: outer_start,
            horizontal_offset: 0.0,
            vertical_clearance: 0.5,
        },
        end_anchor: ArcAnchorSpec {
            note_id: 3,
            placement: AnchorPlacement::StemTip,
            point: outer_end,
            horizontal_offset: 0.0,
            vertical_clearance: 0.5,
        },
        curve: build_recommended_arc_curve(outer_start, outer_end, ArcSide::Above, 2.8),
        apex_height: 2.8,
        thickness_mid: 0.3,
        thickness_tip: 0.1,
        avoid_stems: true,
        nesting_level: 0,
        parent_arc_id: None,
    };

    let report = validate_arc_collection(&[inner, outer], &notes, &[], &config);
    assert!(report.is_valid());
    assert_eq!(report.validated_count, 2);
    assert!(report.metrics_by_arc.contains_key(&400));
    assert!(report.metrics_by_arc.contains_key(&500));

    let dup_report =
        validate_arc_collection(&[valid_slur(400), valid_slur(400)], &notes, &[], &config);
    assert!(!dup_report.is_valid());
    assert!(
        dup_report
            .errors
            .iter()
            .any(|e| matches!(e, ArcSpecError::DuplicateArcId { arc_id: 400 }))
    );

    let tight_outer = SlurPhraseArcSpec {
        curve: build_recommended_arc_curve(outer_start, outer_end, ArcSide::Above, 1.3),
        apex_height: 1.3,
        ..outer
    };
    let tight_report = validate_arc_collection(&[inner, tight_outer], &notes, &[], &config);
    assert!(
        tight_report
            .errors
            .iter()
            .any(|e| matches!(e, ArcSpecError::NestedArcGapInsufficient { .. }))
    );
}

#[test]
fn geometry_helpers_are_consistent() {
    let config = ArcValidationConfig::default();
    let slur_h = compute_recommended_apex_height(ArcKind::Slur, 16.0, &config);
    let phrase_h = compute_recommended_apex_height(ArcKind::Phrase, 16.0, &config);
    assert!(phrase_h > slur_h);

    let curve = build_recommended_arc_curve(
        Point2D::new(0.0, 0.0),
        Point2D::new(10.0, 0.0),
        ArcSide::Below,
        1.5,
    );
    let mid = evaluate_bezier(&curve, 0.5);
    assert!(mid.y < -1.0);
    assert!(evaluate_bezier_curvature(&curve, 0.5) > 0.0);

    let rect = Rect2D::new(2.0, 2.0, 4.0, 4.0);
    assert!((point_to_rect_distance(Point2D::new(3.0, 3.0), &rect) - 0.0).abs() < 1e-9);
    assert!((point_to_rect_distance(Point2D::new(5.0, 3.0), &rect) - 1.0).abs() < 1e-9);
}
