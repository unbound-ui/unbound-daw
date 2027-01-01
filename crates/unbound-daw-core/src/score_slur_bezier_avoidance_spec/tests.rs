use super::{
    AnchorRole, AvoidanceConfig, AvoidanceSpecError, BreakSegmentRole, CubicBezier2D, CurveKind,
    DiagnosticSeverity, ObstacleBox, ObstacleKind, OrientationRule, PlacementSide, Point2D, Rect2D,
    SlurNoteAnchor, StemDirection, SystemBreakBoundary, clamp_endpoint_slopes, enforce_arch_height,
    resolve_placement_side, select_anchor_point, solve_cross_system_slur,
};

fn make_anchor(
    id: u64,
    x: f64,
    notehead_y: f64,
    stem_tip_y: f64,
    stem_direction: StemDirection,
    voice_index: u8,
    system_index: u16,
) -> SlurNoteAnchor {
    SlurNoteAnchor {
        id,
        x,
        notehead_y,
        stem_tip_y,
        stem_direction,
        voice_index,
        system_index,
    }
}

#[test]
fn auto_orientation_follows_stem_majority_and_overrides() {
    let n1 = make_anchor(1, 10.0, 20.0, 55.0, StemDirection::Up, 0, 0);
    let n2 = make_anchor(2, 60.0, 22.0, 57.0, StemDirection::Up, 0, 0);
    let n3 = make_anchor(3, 110.0, 18.0, -15.0, StemDirection::Down, 0, 0);
    assert_eq!(
        resolve_placement_side(CurveKind::Slur, OrientationRule::Auto, &n1, &n3, &[n2]),
        PlacementSide::Below
    );
    assert_eq!(
        resolve_placement_side(
            CurveKind::Slur,
            OrientationRule::ForceAbove,
            &n1,
            &n3,
            &[n2]
        ),
        PlacementSide::Above
    );
    assert_eq!(
        resolve_placement_side(
            CurveKind::Slur,
            OrientationRule::MixedVoiceLower,
            &n1,
            &n3,
            &[]
        ),
        PlacementSide::Below
    );
    assert_eq!(
        resolve_placement_side(
            CurveKind::Slur,
            OrientationRule::MixedVoiceUpper,
            &n1,
            &n3,
            &[]
        ),
        PlacementSide::Above
    );
    let (pt_tie, role_tie) = select_anchor_point(&n1, PlacementSide::Above, CurveKind::Tie, 10.0);
    assert_eq!(role_tie, AnchorRole::Notehead);
    assert!(pt_tie.y > n1.notehead_y);
    let (pt_slur, role_slur) =
        select_anchor_point(&n1, PlacementSide::Above, CurveKind::Slur, 10.0);
    assert_eq!(role_slur, AnchorRole::StemTip);
    assert!(pt_slur.y > n1.stem_tip_y);
}

#[test]
fn single_system_slur_lifts_over_obstacle() -> Result<(), AvoidanceSpecError> {
    let config = AvoidanceConfig::default();
    let start = make_anchor(1, 0.0, 0.0, -30.0, StemDirection::Down, 0, 0);
    let end = make_anchor(2, 120.0, 0.0, -30.0, StemDirection::Down, 0, 0);
    let middle = [make_anchor(3, 60.0, 12.0, -18.0, StemDirection::Down, 0, 0)];
    let obstacle = ObstacleBox {
        id: 101,
        kind: ObstacleKind::Accidental,
        bounds: Rect2D::new(50.0, 8.0, 70.0, 22.0, 101)?,
        system_index: 0,
        priority: 1,
    };
    let report = solve_cross_system_slur(
        CurveKind::Slur,
        OrientationRule::ForceAbove,
        &start,
        &end,
        &middle,
        &[obstacle],
        &[],
        &config,
    )?;
    assert_eq!(report.segments.len(), 1);
    let seg = &report.segments[0];
    assert_eq!(seg.role, BreakSegmentRole::Complete);
    assert_eq!(seg.collision_count, 0);
    assert!(seg.min_clearance >= 0.0);
    assert!(seg.arch_height >= config.min_arch_height);
    assert!(seg.arch_height <= config.max_arch_height);
    assert!(seg.upper_outline.p1.y > seg.center_curve.p1.y);
    assert!(seg.lower_outline.p1.y < seg.center_curve.p1.y);
    assert_eq!(report.side, PlacementSide::Above);
    assert!(report.total_arc_length > 120.0);
    Ok(())
}

#[test]
fn slope_and_arch_constraints_are_enforced() {
    let raw = CubicBezier2D {
        p0: Point2D { x: 0.0, y: 0.0 },
        p1: Point2D { x: 20.0, y: 80.0 },
        p2: Point2D { x: 80.0, y: 80.0 },
        p3: Point2D { x: 100.0, y: 0.0 },
    };
    let clamped = clamp_endpoint_slopes(raw, 0.75);
    let (s0, s1) = clamped.endpoint_slopes();
    assert!(s0.abs() <= 0.750_001);
    assert!(s1.abs() <= 0.750_001);
    let arch_clamped = enforce_arch_height(clamped, PlacementSide::Above, 10.0, 18.0, 32);
    let arch = arch_clamped.arch_height_from_chord(PlacementSide::Above, 32);
    assert!(arch >= 9.99 && arch <= 18.01);
    let (left, right) = arch_clamped.split_at(0.5);
    assert!((left.p3.x - right.p0.x).abs() < 1.0e-9);
    assert!((left.p3.y - right.p0.y).abs() < 1.0e-9);
}

#[test]
fn cross_system_slur_splits_into_three_continuation_segments() -> Result<(), AvoidanceSpecError> {
    let config = AvoidanceConfig::default();
    let start = make_anchor(1, 200.0, 0.0, -30.0, StemDirection::Down, 0, 0);
    let end = make_anchor(2, 60.0, 5.0, -25.0, StemDirection::Down, 0, 2);
    let systems = [
        SystemBreakBoundary {
            system_index: 0,
            start_x: 0.0,
            end_x: 240.0,
            baseline_y: 0.0,
        },
        SystemBreakBoundary {
            system_index: 1,
            start_x: 0.0,
            end_x: 240.0,
            baseline_y: 0.0,
        },
        SystemBreakBoundary {
            system_index: 2,
            start_x: 0.0,
            end_x: 240.0,
            baseline_y: 0.0,
        },
    ];
    let report = solve_cross_system_slur(
        CurveKind::PhraseSlur,
        OrientationRule::ForceAbove,
        &start,
        &end,
        &[],
        &[],
        &systems,
        &config,
    )?;
    assert_eq!(report.segments.len(), 3);
    assert_eq!(report.segments[0].role, BreakSegmentRole::LeadingSplit);
    assert_eq!(report.segments[0].end_role, AnchorRole::SystemEdge);
    assert_eq!(
        report.segments[1].role,
        BreakSegmentRole::MiddleContinuation
    );
    assert_eq!(report.segments[2].role, BreakSegmentRole::TrailingSplit);
    assert_eq!(report.segments[2].start_role, AnchorRole::SystemEdge);
    let repeat = solve_cross_system_slur(
        CurveKind::PhraseSlur,
        OrientationRule::ForceAbove,
        &start,
        &end,
        &[],
        &[],
        &systems,
        &config,
    )?;
    assert_eq!(report.digest_fnv1a64, repeat.digest_fnv1a64);
    Ok(())
}

#[test]
fn invalid_inputs_return_chinese_diagnostics() {
    let mut bad_cfg = AvoidanceConfig::default();
    bad_cfg.min_arch_height = 50.0;
    bad_cfg.max_arch_height = 20.0;
    let err = bad_cfg.validate();
    assert_eq!(err, Err(AvoidanceSpecError::InvalidArchConstraint));
    if let Err(e) = err {
        assert!(e.message_zh().contains("拱高"));
    }
    let start = make_anchor(1, 100.0, 0.0, 0.0, StemDirection::Down, 0, 1);
    let end = make_anchor(2, 10.0, 0.0, 0.0, StemDirection::Down, 0, 0);
    let cross_err = solve_cross_system_slur(
        CurveKind::Slur,
        OrientationRule::Auto,
        &start,
        &end,
        &[],
        &[],
        &[],
        &AvoidanceConfig::default(),
    );
    assert_eq!(cross_err, Err(AvoidanceSpecError::NonMonotonicSystemOrder));
    let same_start = make_anchor(3, 40.0, 0.0, 0.0, StemDirection::Down, 0, 0);
    let same_end = make_anchor(4, 40.0, 0.0, 0.0, StemDirection::Down, 0, 0);
    let span_err = solve_cross_system_slur(
        CurveKind::Slur,
        OrientationRule::Auto,
        &same_start,
        &same_end,
        &[],
        &[],
        &[],
        &AvoidanceConfig::default(),
    );
    assert_eq!(span_err, Err(AvoidanceSpecError::InvalidSpanOrder));
}

#[test]
fn unresolvable_tall_obstacle_reports_error_diagnostic() -> Result<(), AvoidanceSpecError> {
    let mut config = AvoidanceConfig::default();
    config.max_arch_height = 14.0;
    config.min_arch_height = 6.0;
    config.max_lift_iterations = 4;
    let start = make_anchor(1, 0.0, 0.0, -30.0, StemDirection::Down, 0, 0);
    let end = make_anchor(2, 100.0, 0.0, -30.0, StemDirection::Down, 0, 0);
    let blocker = ObstacleBox {
        id: 77,
        kind: ObstacleKind::Stem,
        bounds: Rect2D::new(40.0, 0.0, 60.0, 60.0, 77)?,
        system_index: 0,
        priority: 2,
    };
    let report = solve_cross_system_slur(
        CurveKind::Slur,
        OrientationRule::ForceAbove,
        &start,
        &end,
        &[],
        &[blocker],
        &[],
        &config,
    )?;
    assert!(report.segments[0].collision_count > 0);
    assert!(report.obstacle_hits_by_kind.contains_key("符干"));
    assert!(
        report
            .diagnostics
            .iter()
            .any(|d| d.severity == DiagnosticSeverity::Error)
    );
    Ok(())
}
