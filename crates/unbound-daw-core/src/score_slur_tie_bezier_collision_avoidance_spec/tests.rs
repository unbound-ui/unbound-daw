use std::collections::BTreeMap;

use super::{
    BoundingBox, ChordTiePair, ConsecutiveSlurSpan, ContourShapeAdjustments, CurveDirection,
    CurveKind, DirectionDecisionContext, DirectionRuleApplied, NestedCurveRequest, NoteEndpoint,
    ObstacleBox, ObstacleKind, PenaltyWeights, Point2D, SlurTieSpecError, SolverGridConfig,
    SplitSegmentRole, StaffGeometrySpec, StemDirection, SystemGeometry, ThicknessProfile,
    VoicePlacement, assign_chord_tie_directions, build_dual_bezier_contour, decide_curve_direction,
    default_consecutive_horizontal_clearance, evaluate_contour_collisions,
    resolve_consecutive_slur_endpoints, solve_collision_avoidance, solve_nested_slur_hierarchy,
    split_curve_across_systems,
};

fn make_note(
    id: &str,
    x: f64,
    y: f64,
    stem: StemDirection,
    voice: usize,
    staff: usize,
    system: usize,
    midi: i16,
) -> NoteEndpoint {
    NoteEndpoint {
        note_id: id.to_string(),
        position: Point2D::new(x, y),
        stem_direction: stem,
        voice_index: voice,
        staff_index: staff,
        system_index: system,
        midi_pitch: midi,
        notehead_width: 1.15,
        notehead_height: 0.95,
    }
}

#[test]
fn test_single_and_polyphonic_direction_rules() -> Result<(), SlurTieSpecError> {
    let n1 = make_note("n1", 2.0, 1.0, StemDirection::Up, 1, 0, 0, 64);
    let n2 = make_note("n2", 8.0, 2.0, StemDirection::Up, 1, 0, 0, 67);
    let res_up = decide_curve_direction(&DirectionDecisionContext {
        kind: CurveKind::Slur,
        start: n1.clone(),
        end: n2.clone(),
        intermediate_stems: vec![StemDirection::Up],
        voice_placement: VoicePlacement::SingleVoice,
        explicit_override: None,
    })?;
    assert_eq!(res_up.direction, CurveDirection::Below);
    assert_eq!(res_up.rule, DirectionRuleApplied::UniformStemsOpposite);
    assert!(!res_up.is_cross_staff);

    let res_mixed = decide_curve_direction(&DirectionDecisionContext {
        kind: CurveKind::Slur,
        start: n1.clone(),
        end: make_note("n3", 8.0, 3.0, StemDirection::Down, 1, 0, 0, 72),
        intermediate_stems: vec![StemDirection::Up, StemDirection::Down],
        voice_placement: VoicePlacement::SingleVoice,
        explicit_override: None,
    })?;
    assert_eq!(res_mixed.direction, CurveDirection::Above);
    assert_eq!(
        res_mixed.rule,
        DirectionRuleApplied::MixedStemDirectionsAbove
    );

    let res_v1 = decide_curve_direction(&DirectionDecisionContext {
        kind: CurveKind::Slur,
        start: n1.clone(),
        end: n2.clone(),
        intermediate_stems: Vec::new(),
        voice_placement: VoicePlacement::UpperVoice,
        explicit_override: None,
    })?;
    assert_eq!(res_v1.direction, CurveDirection::Above);
    assert_eq!(res_v1.rule, DirectionRuleApplied::PolyphonicUpperVoice);

    let res_v2 = decide_curve_direction(&DirectionDecisionContext {
        kind: CurveKind::Slur,
        start: n1.clone(),
        end: n2.clone(),
        intermediate_stems: Vec::new(),
        voice_placement: VoicePlacement::LowerVoice,
        explicit_override: None,
    })?;
    assert_eq!(res_v2.direction, CurveDirection::Below);
    assert_eq!(res_v2.rule, DirectionRuleApplied::PolyphonicLowerVoice);

    let res_override = decide_curve_direction(&DirectionDecisionContext {
        kind: CurveKind::Tie,
        start: n1.clone(),
        end: n2.clone(),
        intermediate_stems: Vec::new(),
        voice_placement: VoicePlacement::UpperVoice,
        explicit_override: Some(CurveDirection::Below),
    })?;
    assert_eq!(res_override.direction, CurveDirection::Below);
    assert_eq!(res_override.rule, DirectionRuleApplied::ExplicitOverride);
    assert_eq!(res_override.direction.opposite(), CurveDirection::Above);

    let stemless_high = decide_curve_direction(&DirectionDecisionContext {
        kind: CurveKind::Tie,
        start: make_note("w1", 2.0, 3.0, StemDirection::Stemless, 1, 0, 0, 74),
        end: make_note("w2", 6.0, 3.0, StemDirection::Stemless, 1, 0, 0, 74),
        intermediate_stems: Vec::new(),
        voice_placement: VoicePlacement::SingleVoice,
        explicit_override: None,
    })?;
    assert_eq!(stemless_high.direction, CurveDirection::Above);
    assert_eq!(
        stemless_high.rule,
        DirectionRuleApplied::StemlessStaffPosition
    );

    let cross_staff = decide_curve_direction(&DirectionDecisionContext {
        kind: CurveKind::Slur,
        start: make_note("cs1", 2.0, 1.0, StemDirection::Up, 1, 0, 0, 64),
        end: make_note("cs2", 8.0, 3.0, StemDirection::Down, 1, 1, 0, 55),
        intermediate_stems: Vec::new(),
        voice_placement: VoicePlacement::SingleVoice,
        explicit_override: None,
    })?;
    assert!(cross_staff.is_cross_staff);
    assert_eq!(cross_staff.rule, DirectionRuleApplied::CrossStaffMidpoint);
    assert_eq!(cross_staff.direction, CurveDirection::Above);

    Ok(())
}

#[test]
fn test_chord_tie_symmetry_and_inner_compromise() -> Result<(), SlurTieSpecError> {
    let pairs = vec![
        ChordTiePair {
            tie_id: "t_mid".to_string(),
            start: make_note("m1", 4.0, 2.0, StemDirection::Up, 1, 0, 0, 64),
            end: make_note("m2", 7.0, 2.0, StemDirection::Up, 1, 0, 0, 64),
        },
        ChordTiePair {
            tie_id: "t_low".to_string(),
            start: make_note("l1", 4.0, 1.0, StemDirection::Up, 1, 0, 0, 60),
            end: make_note("l2", 7.0, 1.0, StemDirection::Up, 1, 0, 0, 60),
        },
        ChordTiePair {
            tie_id: "t_high".to_string(),
            start: make_note("h1", 4.0, 3.0, StemDirection::Up, 1, 0, 0, 67),
            end: make_note("h2", 7.0, 3.0, StemDirection::Up, 1, 0, 0, 67),
        },
    ];

    let assigned =
        assign_chord_tie_directions(&pairs, StemDirection::Up, VoicePlacement::SingleVoice)?;
    assert_eq!(assigned.len(), 3);
    assert_eq!(assigned["t_low"].direction, CurveDirection::Below);
    assert_eq!(
        assigned["t_low"].rule,
        DirectionRuleApplied::ChordTieOuterSymmetry
    );
    assert_eq!(assigned["t_high"].direction, CurveDirection::Above);
    assert_eq!(
        assigned["t_high"].rule,
        DirectionRuleApplied::ChordTieOuterSymmetry
    );
    assert_eq!(assigned["t_mid"].direction, CurveDirection::Below);
    assert_eq!(
        assigned["t_mid"].rule,
        DirectionRuleApplied::ChordTieInnerCompromise
    );

    let assigned_down =
        assign_chord_tie_directions(&pairs, StemDirection::Down, VoicePlacement::SingleVoice)?;
    assert_eq!(assigned_down["t_mid"].direction, CurveDirection::Above);

    let assigned_single =
        assign_chord_tie_directions(&pairs[0..1], StemDirection::Up, VoicePlacement::SingleVoice)?;
    assert_eq!(assigned_single["t_mid"].direction, CurveDirection::Below);

    Ok(())
}

#[test]
fn test_dual_bezier_contour_thickness_and_slope_clamping() -> Result<(), SlurTieSpecError> {
    let profile = ThicknessProfile::for_kind(CurveKind::Slur);
    let contour = build_dual_bezier_contour(
        Point2D::new(2.0, 1.0),
        Point2D::new(10.0, 1.0),
        CurveDirection::Above,
        &profile,
        ContourShapeAdjustments::default(),
    )?;

    assert!((contour.span - 8.0).abs() < 1e-6);
    assert!(!contour.slope_was_clamped);
    assert!((contour.thickness_at(0.0) - profile.endpoint_tip_thickness).abs() < 1e-6);
    assert!((contour.thickness_at(1.0) - profile.endpoint_tip_thickness).abs() < 1e-6);
    assert!((contour.thickness_at(0.5) - profile.midpoint_thickness).abs() < 1e-6);
    assert!(contour.centerline.arc_length_approx(16)? > 8.0);
    assert!(
        contour
            .centerline
            .max_arch_height(CurveDirection::Above, 24)?
            > 0.5
    );
    assert!(contour.centerline.bounding_box(16)?.max_y > 1.5);
    let _slope = contour.centerline.tangent_slope(0.25);
    let normal = contour.centerline.unit_normal(0.5, CurveDirection::Above);
    assert!(normal.y > 0.0);

    let steep_contour = build_dual_bezier_contour(
        Point2D::new(0.0, 0.0),
        Point2D::new(4.0, 6.0),
        CurveDirection::Above,
        &profile,
        ContourShapeAdjustments::default(),
    )?;
    assert!(steep_contour.slope_was_clamped);
    assert!((steep_contour.clamped_slope - profile.max_slope).abs() < 1e-6);
    assert!((steep_contour.centerline.chord_slope() - 1.5).abs() < 1e-6);

    Ok(())
}

#[test]
fn test_system_break_split_slur_segments() -> Result<(), SlurTieSpecError> {
    let mut systems = BTreeMap::new();
    systems.insert(
        0,
        SystemGeometry {
            system_index: 0,
            content_start_x: 4.0,
            right_margin_x: 40.0,
            staff_y_offset: 0.0,
        },
    );
    systems.insert(
        1,
        SystemGeometry {
            system_index: 1,
            content_start_x: 4.0,
            right_margin_x: 40.0,
            staff_y_offset: 0.0,
        },
    );
    systems.insert(
        2,
        SystemGeometry {
            system_index: 2,
            content_start_x: 4.0,
            right_margin_x: 40.0,
            staff_y_offset: 0.0,
        },
    );

    let start = make_note("s0", 30.0, 2.5, StemDirection::Down, 1, 0, 0, 71);
    let end = make_note("s2", 12.0, 3.0, StemDirection::Down, 1, 0, 2, 72);
    let profile = ThicknessProfile::for_kind(CurveKind::Slur);

    let segments =
        split_curve_across_systems(&start, &end, CurveDirection::Above, &profile, &systems)?;
    assert_eq!(segments.len(), 3);
    assert_eq!(segments[0].role, SplitSegmentRole::SystemEndOutgoing);
    assert_eq!(segments[0].system_index, 0);
    assert!((segments[0].end_point.x - 40.0).abs() < 1e-6);

    assert_eq!(segments[1].role, SplitSegmentRole::SystemMiddleContinuation);
    assert_eq!(segments[1].system_index, 1);

    assert_eq!(segments[2].role, SplitSegmentRole::SystemStartIncoming);
    assert_eq!(segments[2].system_index, 2);
    assert!((segments[2].start_point.x - 4.0).abs() < 1e-6);

    let same_sys = split_curve_across_systems(
        &make_note("a", 5.0, 2.0, StemDirection::Down, 1, 0, 0, 67),
        &make_note("b", 12.0, 2.5, StemDirection::Down, 1, 0, 0, 69),
        CurveDirection::Above,
        &profile,
        &systems,
    )?;
    assert_eq!(same_sys.len(), 1);
    assert_eq!(same_sys[0].role, SplitSegmentRole::Complete);

    Ok(())
}

#[test]
fn test_collision_avoidance_solver_deterministic_and_clears_obstacles()
-> Result<(), SlurTieSpecError> {
    let profile = ThicknessProfile::for_kind(CurveKind::Slur);
    let staff = StaffGeometrySpec::default();
    let weights = PenaltyWeights::default();
    let grid = SolverGridConfig::default();

    let obstacles = vec![
        ObstacleBox {
            id: "stem_mid".to_string(),
            kind: ObstacleKind::Stem,
            bounds: BoundingBox::new(5.8, 1.5, 6.2, 4.1),
            clearance_margin: 0.25,
            penalty_weight: 2.0,
        },
        ObstacleBox {
            id: "acc_sharp".to_string(),
            kind: ObstacleKind::Accidental,
            bounds: BoundingBox::new(4.2, 2.2, 5.1, 3.6),
            clearance_margin: 0.20,
            penalty_weight: 1.8,
        },
        ObstacleBox {
            id: "artic_staccato".to_string(),
            kind: ObstacleKind::Articulation,
            bounds: BoundingBox::new(7.5, 2.8, 8.1, 3.5),
            clearance_margin: 0.20,
            penalty_weight: 1.5,
        },
    ];

    let solved_a = solve_collision_avoidance(
        Point2D::new(2.0, 2.0),
        Point2D::new(10.0, 2.0),
        CurveDirection::Above,
        &profile,
        &obstacles,
        &staff,
        &weights,
        &grid,
    )?;
    let solved_b = solve_collision_avoidance(
        Point2D::new(2.0, 2.0),
        Point2D::new(10.0, 2.0),
        CurveDirection::Above,
        &profile,
        &obstacles,
        &staff,
        &weights,
        &grid,
    )?;

    assert_eq!(solved_a, solved_b);
    assert!(!solved_a.audit.before_hits.is_empty());
    assert!(solved_a.audit.collision_resolved);
    assert!(solved_a.audit.after_cost.total_cost < solved_a.audit.before_cost.total_cost);
    assert!(solved_a.audit.candidates_evaluated > 50);

    let (check_hits, check_cost) = evaluate_contour_collisions(
        &solved_a.contour,
        &obstacles,
        &staff,
        &profile,
        &weights,
        solved_a.audit.selected_adjustments,
        grid.sample_count,
    )?;
    assert_eq!(check_hits, solved_a.audit.after_hits);
    assert!((check_cost.total_cost - solved_a.audit.after_cost.total_cost).abs() < 1e-9);

    let expanded = obstacles[0].bounds.expand(0.1);
    assert!(expanded.intersects(&obstacles[0].bounds));

    Ok(())
}

#[test]
fn test_nested_phrase_slur_lifts_above_inner_slur_and_tie() -> Result<(), SlurTieSpecError> {
    let staff = StaffGeometrySpec::default();
    let weights = PenaltyWeights::default();
    let grid = SolverGridConfig::default();

    let requests = vec![
        NestedCurveRequest {
            curve_id: "phrase_outer".to_string(),
            parent_curve_id: None,
            kind: CurveKind::PhraseSlur,
            start: Point2D::new(1.0, 2.5),
            end: Point2D::new(15.0, 2.5),
            direction: CurveDirection::Above,
            obstacles: Vec::new(),
        },
        NestedCurveRequest {
            curve_id: "slur_inner".to_string(),
            parent_curve_id: Some("phrase_outer".to_string()),
            kind: CurveKind::Slur,
            start: Point2D::new(2.0, 2.5),
            end: Point2D::new(8.0, 2.5),
            direction: CurveDirection::Above,
            obstacles: Vec::new(),
        },
        NestedCurveRequest {
            curve_id: "tie_inner".to_string(),
            parent_curve_id: Some("phrase_outer".to_string()),
            kind: CurveKind::Tie,
            start: Point2D::new(9.5, 2.5),
            end: Point2D::new(13.5, 2.5),
            direction: CurveDirection::Above,
            obstacles: Vec::new(),
        },
    ];

    let hierarchy = solve_nested_slur_hierarchy(&requests, &staff, &weights, &grid)?;
    assert_eq!(hierarchy.evaluation_order.len(), 3);
    assert_eq!(hierarchy.evaluation_order[2], "phrase_outer");
    assert!(hierarchy.injected_inner_obstacle_counts["phrase_outer"] >= 16);

    let outer_mid = hierarchy.solved_curves["phrase_outer"]
        .contour
        .inner_curve
        .evaluate(0.5);
    let inner_slur_mid = hierarchy.solved_curves["slur_inner"]
        .contour
        .outer_curve
        .evaluate(0.5);
    assert!(outer_mid.y > inner_slur_mid.y);
    assert!(
        hierarchy.solved_curves["phrase_outer"]
            .audit
            .collision_resolved
    );

    Ok(())
}

#[test]
fn test_consecutive_slurs_horizontal_clearance_at_shared_note() -> Result<(), SlurTieSpecError> {
    let spans = vec![
        ConsecutiveSlurSpan {
            slur_id: "slur_1".to_string(),
            start_note_id: "n1".to_string(),
            end_note_id: "n3".to_string(),
            start_point: Point2D::new(2.0, 3.0),
            end_point: Point2D::new(8.0, 3.0),
            direction: CurveDirection::Above,
            staff_index: 0,
            system_index: 0,
        },
        ConsecutiveSlurSpan {
            slur_id: "slur_2".to_string(),
            start_note_id: "n3".to_string(),
            end_note_id: "n5".to_string(),
            start_point: Point2D::new(8.0, 3.0),
            end_point: Point2D::new(14.0, 3.0),
            direction: CurveDirection::Above,
            staff_index: 0,
            system_index: 0,
        },
    ];

    let clearance = default_consecutive_horizontal_clearance();
    let report = resolve_consecutive_slur_endpoints(&spans, clearance)?;
    let gap = report.adjusted_spans[1].start_point.x - report.adjusted_spans[0].end_point.x;
    assert!((gap - clearance).abs() < 1e-6);
    assert!((report.junction_gaps["n3"] - clearance).abs() < 1e-6);

    Ok(())
}

#[test]
fn test_chinese_error_validation_boundaries() {
    let zero_span = build_dual_bezier_contour(
        Point2D::new(5.0, 2.0),
        Point2D::new(5.0, 2.0),
        CurveDirection::Above,
        &ThicknessProfile::for_kind(CurveKind::Slur),
        ContourShapeAdjustments::default(),
    );
    assert!(matches!(
        zero_span,
        Err(SlurTieSpecError::ZeroOrNegativeSpan { .. })
    ));
    if let Err(err) = zero_span {
        assert!(err.to_string().contains("跨度必须大于零"));
    }

    let bad_nan = Point2D::new(f64::NAN, 1.0).validate("test");
    assert!(matches!(
        bad_nan,
        Err(SlurTieSpecError::NonFiniteCoordinate { .. })
    ));
    if let Err(err) = bad_nan {
        assert!(err.to_string().contains("非有限值"));
    }

    let bad_box = BoundingBox::new(5.0, 1.0, 2.0, 3.0).validate("bad");
    assert!(matches!(
        bad_box,
        Err(SlurTieSpecError::InvalidBoundingBox { .. })
    ));
    if let Err(err) = bad_box {
        assert!(err.to_string().contains("包围盒边界无效"));
    }

    let empty_chord =
        assign_chord_tie_directions(&[], StemDirection::Up, VoicePlacement::SingleVoice);
    assert!(matches!(
        empty_chord,
        Err(SlurTieSpecError::EmptyChordTieGroup)
    ));
    if let Err(err) = empty_chord {
        assert!(err.to_string().contains("和弦延音线组不能为空"));
    }

    let missing_voice = make_note("v0", 1.0, 1.0, StemDirection::Up, 0, 0, 0, 60).validate();
    assert!(matches!(
        missing_voice,
        Err(SlurTieSpecError::MissingVoiceAssignment { .. })
    ));
    if let Err(err) = missing_voice {
        assert!(err.to_string().contains("缺少有效的声部编号"));
    }

    let bad_sys_range = split_curve_across_systems(
        &make_note("a", 2.0, 2.0, StemDirection::Up, 1, 0, 2, 60),
        &make_note("b", 8.0, 2.0, StemDirection::Up, 1, 0, 1, 62),
        CurveDirection::Above,
        &ThicknessProfile::for_kind(CurveKind::Slur),
        &BTreeMap::new(),
    );
    assert!(matches!(
        bad_sys_range,
        Err(SlurTieSpecError::InvalidSystemBreakRange { .. })
    ));
    if let Err(err) = bad_sys_range {
        assert!(err.to_string().contains("跨行断行谱行索引越界"));
    }

    let bad_profile = ThicknessProfile {
        midpoint_thickness: 0.05,
        endpoint_tip_thickness: 0.08,
        ..ThicknessProfile::for_kind(CurveKind::Slur)
    }
    .validate();
    assert!(matches!(
        bad_profile,
        Err(SlurTieSpecError::InvalidThicknessProfile { .. })
    ));

    let bad_shoulder = ThicknessProfile {
        shoulder_ratio: 0.60,
        ..ThicknessProfile::for_kind(CurveKind::Slur)
    }
    .validate();
    assert!(matches!(
        bad_shoulder,
        Err(SlurTieSpecError::InvalidShoulderRatio { .. })
    ));

    let bad_slope = ThicknessProfile {
        max_slope: 0.0,
        ..ThicknessProfile::for_kind(CurveKind::Slur)
    }
    .validate();
    assert!(matches!(
        bad_slope,
        Err(SlurTieSpecError::InvalidSlopeLimit { .. })
    ));

    let bad_staff = StaffGeometrySpec {
        staff_line_ys: [0.0, 1.0, 1.0, 3.0, 4.0],
        staff_line_clearance_band: 0.14,
    }
    .validate();
    assert!(matches!(
        bad_staff,
        Err(SlurTieSpecError::InvalidStaffGeometry)
    ));

    let empty_grid = SolverGridConfig {
        sample_count: 16,
        endpoint_y_offsets: Vec::new(),
        arch_height_deltas: vec![0.0],
        asymmetry_shifts: vec![0.0],
    }
    .validate();
    assert!(matches!(
        empty_grid,
        Err(SlurTieSpecError::SolverSearchSpaceEmpty)
    ));

    let bad_clearance = resolve_consecutive_slur_endpoints(&[], -0.5);
    assert!(matches!(
        bad_clearance,
        Err(SlurTieSpecError::InvalidHorizontalClearance { .. })
    ));

    let bad_nesting = solve_nested_slur_hierarchy(
        &[
            NestedCurveRequest {
                curve_id: "outer".to_string(),
                parent_curve_id: None,
                kind: CurveKind::PhraseSlur,
                start: Point2D::new(5.0, 2.0),
                end: Point2D::new(10.0, 2.0),
                direction: CurveDirection::Above,
                obstacles: Vec::new(),
            },
            NestedCurveRequest {
                curve_id: "inner".to_string(),
                parent_curve_id: Some("outer".to_string()),
                kind: CurveKind::Slur,
                start: Point2D::new(1.0, 2.0),
                end: Point2D::new(8.0, 2.0),
                direction: CurveDirection::Above,
                obstacles: Vec::new(),
            },
        ],
        &StaffGeometrySpec::default(),
        &PenaltyWeights::default(),
        &SolverGridConfig::default(),
    );
    assert!(matches!(
        bad_nesting,
        Err(SlurTieSpecError::InvalidNestingReference { .. })
    ));
}
