use super::*;

fn make_anchor(
    note_id: u64,
    system_index: usize,
    x_sp: f64,
    y_sp: f64,
    stem_side: StemSide,
) -> EndpointAnchor {
    EndpointAnchor {
        note_id,
        system_index,
        staff_index: 0,
        center: PointSp::new(x_sp, y_sp),
        stem_side,
        has_dot: false,
        dot_clearance_sp: 0.0,
        head_radius_x_sp: 0.59,
        head_radius_y_sp: 0.50,
    }
}

#[test]
fn default_spec_matches_issue_1704_constants() {
    let spec = SlurAvoidSpec::default();
    assert!((spec.min_head_clearance_sp - 0.35).abs() < 1e-9);
    assert!((spec.min_dot_clearance_sp - 0.25).abs() < 1e-9);
    assert!((spec.base_height_sp - 0.45).abs() < 1e-9);
    assert!((spec.span_height_slope - 0.08).abs() < 1e-9);
    assert!((spec.min_height_sp - 0.55).abs() < 1e-9);
    assert!((spec.max_height_sp - 1.80).abs() < 1e-9);
    assert!((spec.lift_step_sp - 0.35).abs() < 1e-9);
    assert_eq!(spec.max_lift_iterations, 3);
    assert!((spec.system_break_right_overhang_sp - 0.60).abs() < 1e-9);
    assert!((spec.system_break_left_lead_in_sp - 0.50).abs() < 1e-9);
    assert!(validate_spec(&spec).is_ok());
}

#[test]
fn arch_height_clamps_and_applies_phrase_and_nesting_offsets() {
    let spec = SlurAvoidSpec::default();
    let short_tie = compute_arch_height(0.5, SlurKind::Tie, 0, &spec);
    assert!((short_tie - 0.55).abs() < 1e-9);

    let mid_slur = compute_arch_height(10.0, SlurKind::Slur, 0, &spec);
    assert!((mid_slur - 1.25).abs() < 1e-9);

    let long_tie = compute_arch_height(30.0, SlurKind::Tie, 0, &spec);
    assert!((long_tie - 1.80).abs() < 1e-9);

    let phrase = compute_arch_height(10.0, SlurKind::PhraseArc, 0, &spec);
    assert!((phrase - (1.25 + spec.phrase_extra_height_sp)).abs() < 1e-9);

    let nested = compute_arch_height(10.0, SlurKind::Slur, 2, &spec);
    assert!((nested - (1.25 + 2.0 * spec.nesting_step_height_sp)).abs() < 1e-9);
}

#[test]
fn default_direction_is_opposite_of_uniform_stems() {
    assert_eq!(
        default_direction(StemSide::Up, StemSide::Up, SlurKind::Tie, None),
        ArcDirection::Below
    );
    assert_eq!(
        default_direction(StemSide::Down, StemSide::Down, SlurKind::Slur, None),
        ArcDirection::Above
    );
    assert_eq!(
        default_direction(StemSide::Up, StemSide::Down, SlurKind::PhraseArc, None),
        ArcDirection::Above
    );
    assert_eq!(
        default_direction(
            StemSide::Up,
            StemSide::Up,
            SlurKind::Slur,
            Some(ArcDirection::Above)
        ),
        ArcDirection::Above
    );
}

#[test]
fn cubic_bezier_eval_and_split_preserve_midpoint() {
    let curve = build_cubic_curve(
        PointSp::new(0.0, 0.0),
        PointSp::new(8.0, 0.0),
        ArcDirection::Above,
        1.0,
    );
    let mid = curve.eval(0.5);
    assert!((mid.x_sp - 4.0).abs() < 1e-9);
    assert!((mid.y_sp - 1.0).abs() < 1e-9);

    let (left, right) = curve.split_at(0.5);
    assert!((left.p3.x_sp - right.p0.x_sp).abs() < 1e-9);
    assert!((left.p3.y_sp - right.p0.y_sp).abs() < 1e-9);
    assert!((left.p3.y_sp - mid.y_sp).abs() < 1e-9);
    assert!(curve.approx_length(16) > 8.0);
}

#[test]
fn lifts_control_points_to_avoid_mid_span_accidental() -> Result<(), SlurError> {
    let spec = SlurAvoidSpec::default();
    let req = SlurRequest {
        id: 10,
        kind: SlurKind::Slur,
        start: make_anchor(1, 0, 2.0, 0.0, StemSide::Down),
        end: make_anchor(2, 0, 10.0, 0.0, StemSide::Down),
        forced_direction: Some(ArcDirection::Above),
        nesting_level: 0,
    };
    let obs = vec![ObstacleBox {
        id: 99,
        kind: ObstacleKind::Accidental,
        system_index: 0,
        staff_index: 0,
        bounds: RectSp::new(5.7, 1.6, 6.3, 2.0),
    }];
    let bounds = BTreeMap::new();
    let placements = layout_slur(&req, &obs, &bounds, &spec)?;
    assert_eq!(placements.len(), 1);
    let p = &placements[0];
    assert_eq!(p.segment_kind, SlurSegmentKind::Complete);
    assert_eq!(p.direction, ArcDirection::Above);
    assert!(p.report.resolved_iterations >= 1);
    assert_eq!(p.report.residual_collision_count, 0);
    assert!(!p.report.flipped);
    Ok(())
}

#[test]
fn flips_arc_direction_when_lifting_cannot_clear_obstacle() -> Result<(), SlurError> {
    let spec = SlurAvoidSpec::default();
    let req = SlurRequest {
        id: 11,
        kind: SlurKind::Slur,
        start: make_anchor(1, 0, 2.0, 0.0, StemSide::Down),
        end: make_anchor(2, 0, 8.0, 0.0, StemSide::Down),
        forced_direction: None,
        nesting_level: 0,
    };
    let obs = vec![ObstacleBox {
        id: 77,
        kind: ObstacleKind::Stem,
        system_index: 0,
        staff_index: 0,
        bounds: RectSp::new(4.5, 0.5, 5.5, 5.0),
    }];
    let bounds = BTreeMap::new();
    let placements = layout_slur(&req, &obs, &bounds, &spec)?;
    assert_eq!(placements.len(), 1);
    let p = &placements[0];
    assert!(p.report.flipped);
    assert_eq!(p.direction, ArcDirection::Below);
    assert_eq!(p.report.residual_collision_count, 0);
    Ok(())
}

#[test]
fn splits_cross_system_slur_into_two_open_arcs() -> Result<(), SlurError> {
    let spec = SlurAvoidSpec::default();
    let req = SlurRequest {
        id: 20,
        kind: SlurKind::Tie,
        start: make_anchor(1, 0, 14.0, 1.0, StemSide::Down),
        end: make_anchor(2, 1, 6.0, 1.0, StemSide::Down),
        forced_direction: None,
        nesting_level: 0,
    };
    let mut bounds = BTreeMap::new();
    bounds.insert(
        0,
        SystemSpanBounds {
            system_index: 0,
            clef_right_x_sp: 3.0,
            barline_x_sp: 18.0,
        },
    );
    bounds.insert(
        1,
        SystemSpanBounds {
            system_index: 1,
            clef_right_x_sp: 3.5,
            barline_x_sp: 18.0,
        },
    );

    let placements = layout_slur(&req, &[], &bounds, &spec)?;
    assert_eq!(placements.len(), 2);
    assert_eq!(placements[0].segment_kind, SlurSegmentKind::BreakStartOpen);
    assert_eq!(placements[0].system_index, 0);
    assert!((placements[0].curve.p3.x_sp - 18.60).abs() < 1e-9);

    assert_eq!(placements[1].segment_kind, SlurSegmentKind::BreakEndOpen);
    assert_eq!(placements[1].system_index, 1);
    assert!((placements[1].curve.p0.x_sp - 3.00).abs() < 1e-9);
    Ok(())
}

#[test]
fn dotted_start_anchor_respects_dot_clearance() -> Result<(), SlurError> {
    let spec = SlurAvoidSpec::default();
    let mut start = make_anchor(1, 0, 2.0, 0.0, StemSide::Down);
    start.has_dot = true;
    start.dot_clearance_sp = 0.40;
    let req = SlurRequest {
        id: 30,
        kind: SlurKind::Tie,
        start,
        end: make_anchor(2, 0, 7.0, 0.0, StemSide::Down),
        forced_direction: None,
        nesting_level: 0,
    };
    let placements = layout_slur(&req, &[], &BTreeMap::new(), &spec)?;
    let p0_x = placements[0].curve.p0.x_sp;
    assert!(p0_x >= 2.0 + 0.40);
    Ok(())
}

#[test]
fn batch_layout_indexes_by_system_and_tracks_unresolved() -> Result<(), SlurError> {
    let spec = SlurAvoidSpec::default();
    let reqs = vec![
        SlurRequest {
            id: 1,
            kind: SlurKind::Slur,
            start: make_anchor(1, 0, 1.0, 0.0, StemSide::Down),
            end: make_anchor(2, 0, 6.0, 0.0, StemSide::Down),
            forced_direction: Some(ArcDirection::Above),
            nesting_level: 0,
        },
        SlurRequest {
            id: 2,
            kind: SlurKind::PhraseArc,
            start: make_anchor(3, 1, 2.0, 0.0, StemSide::Down),
            end: make_anchor(4, 1, 10.0, 0.0, StemSide::Down),
            forced_direction: Some(ArcDirection::Above),
            nesting_level: 0,
        },
    ];
    let obs = vec![ObstacleBox {
        id: 500,
        kind: ObstacleKind::ChordSymbol,
        system_index: 1,
        staff_index: 0,
        bounds: RectSp::new(5.0, 0.5, 7.0, 5.0),
    }];
    let res = layout_slur_batch(&reqs, &obs, &BTreeMap::new(), &spec)?;
    assert_eq!(res.placements.len(), 2);
    assert_eq!(res.placements_by_system.get(&0).map(Vec::len), Some(1));
    assert_eq!(res.placements_by_system.get(&1).map(Vec::len), Some(1));
    assert!(res.unresolved_ids.contains(&2));
    assert!(!res.unresolved_ids.contains(&1));
    Ok(())
}

#[test]
fn rejects_invalid_inputs_with_chinese_errors() {
    let mut bad_spec = SlurAvoidSpec::default();
    bad_spec.min_height_sp = -1.0;
    let err = validate_spec(&bad_spec).err();
    assert!(matches!(err, Some(SlurError::InvalidSpec(_))));
    if let Some(e) = err {
        assert!(e.to_string().contains("无效"));
    }

    let req_same = SlurRequest {
        id: 1,
        kind: SlurKind::Tie,
        start: make_anchor(7, 0, 1.0, 0.0, StemSide::Up),
        end: make_anchor(7, 0, 5.0, 0.0, StemSide::Up),
        forced_direction: None,
        nesting_level: 0,
    };
    let same_err = layout_slur(&req_same, &[], &BTreeMap::new(), &SlurAvoidSpec::default()).err();
    assert!(matches!(
        same_err,
        Some(SlurError::SameAnchor { note_id: 7 })
    ));

    let req_rev = SlurRequest {
        id: 2,
        kind: SlurKind::Slur,
        start: make_anchor(1, 0, 9.0, 0.0, StemSide::Up),
        end: make_anchor(2, 0, 4.0, 0.0, StemSide::Up),
        forced_direction: None,
        nesting_level: 0,
    };
    let rev_err = layout_slur(&req_rev, &[], &BTreeMap::new(), &SlurAvoidSpec::default()).err();
    assert!(matches!(
        rev_err,
        Some(SlurError::NonMonotonicSpan {
            start_id: 1,
            end_id: 2
        })
    ));

    let req_missing = SlurRequest {
        id: 3,
        kind: SlurKind::Tie,
        start: make_anchor(1, 0, 1.0, 0.0, StemSide::Up),
        end: make_anchor(2, 1, 2.0, 0.0, StemSide::Up),
        forced_direction: None,
        nesting_level: 0,
    };
    let miss_err = layout_slur(
        &req_missing,
        &[],
        &BTreeMap::new(),
        &SlurAvoidSpec::default(),
    )
    .err();
    assert!(matches!(
        miss_err,
        Some(SlurError::MissingSystemBounds { system_index: 0 })
    ));
}

#[test]
fn outline_polygon_is_closed_tapered_and_finite() {
    let curve = build_cubic_curve(
        PointSp::new(0.0, 0.0),
        PointSp::new(10.0, 0.0),
        ArcDirection::Above,
        1.2,
    );
    let poly = curve_outline_polygon(&curve, 0.08, 0.24, 12);
    assert_eq!(poly.len(), 26);
    assert!(poly.iter().all(|pt| pt.is_finite()));
    let mid_thickness = poly[6].distance(poly[19]);
    let end_thickness = poly[0].distance(poly[25]);
    assert!(mid_thickness > end_thickness);
}
