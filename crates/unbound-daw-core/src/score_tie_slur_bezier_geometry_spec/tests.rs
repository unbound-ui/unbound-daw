use super::*;

fn approx_eq(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol
}

#[test]
fn default_arc_direction_follows_stem_rules_and_overrides() {
    assert_eq!(
        resolve_default_arc_direction(
            StemDirection::Up,
            StemDirection::Up,
            ArcDirectionPolicy::Auto,
            1.5,
            2.0,
        ),
        ArcDirection::Below
    );
    assert_eq!(
        resolve_default_arc_direction(
            StemDirection::Down,
            StemDirection::Down,
            ArcDirectionPolicy::Auto,
            3.0,
            2.0,
        ),
        ArcDirection::Above
    );
    assert_eq!(
        resolve_default_arc_direction(
            StemDirection::Up,
            StemDirection::Down,
            ArcDirectionPolicy::Auto,
            1.0,
            2.0,
        ),
        ArcDirection::Above
    );
    assert_eq!(
        resolve_default_arc_direction(
            StemDirection::Down,
            StemDirection::Up,
            ArcDirectionPolicy::Auto,
            1.0,
            2.0,
        ),
        ArcDirection::Above
    );
    assert_eq!(
        resolve_default_arc_direction(
            StemDirection::None,
            StemDirection::None,
            ArcDirectionPolicy::Auto,
            2.5,
            2.0,
        ),
        ArcDirection::Above
    );
    assert_eq!(
        resolve_default_arc_direction(
            StemDirection::None,
            StemDirection::None,
            ArcDirectionPolicy::Auto,
            1.5,
            2.0,
        ),
        ArcDirection::Below
    );
    assert_eq!(
        resolve_default_arc_direction(
            StemDirection::Up,
            StemDirection::Up,
            ArcDirectionPolicy::ForceAbove,
            1.0,
            2.0,
        ),
        ArcDirection::Above
    );
    assert_eq!(
        resolve_default_arc_direction(
            StemDirection::Down,
            StemDirection::Down,
            ArcDirectionPolicy::ForceBelow,
            3.5,
            2.0,
        ),
        ArcDirection::Below
    );
    assert_eq!(ArcDirection::Above.opposite(), ArcDirection::Below);
    assert_eq!(ArcDirection::Below.opposite(), ArcDirection::Above);
}

#[test]
fn dynamic_arc_height_clamps_to_spec_bounds() -> Result<(), TieSlurGeometryError> {
    let short_h = compute_dynamic_arc_height_sp(0.5)?;
    assert!(approx_eq(short_h, 0.55, 1e-12));

    let threshold_low = compute_dynamic_arc_height_sp(1.25)?;
    assert!(approx_eq(threshold_low, 0.55, 1e-12));

    let mid_h = compute_dynamic_arc_height_sp(5.0)?;
    assert!(approx_eq(mid_h, 0.85, 1e-12));

    let long_h = compute_dynamic_arc_height_sp(25.0)?;
    assert!(approx_eq(long_h, 1.80, 1e-12));

    let err_zero = compute_dynamic_arc_height_sp(0.0);
    assert!(matches!(
        err_zero,
        Err(TieSlurGeometryError::InvalidSpan { .. })
    ));

    let err_nan = compute_dynamic_arc_height_sp(f64::NAN);
    assert_eq!(err_nan, Err(TieSlurGeometryError::NonFiniteCoordinate));
    Ok(())
}

#[test]
fn endpoint_clearance_avoids_noteheads_and_augmentation_dots() -> Result<(), TieSlurGeometryError> {
    let config = TieSlurGeometryConfig::default();
    let plain_start = NoteAnchorSp::new(2.0, 2.0, StemDirection::Down)?;
    let dotted_start = NoteAnchorSp::new(2.0, 2.0, StemDirection::Down)?.with_augmentation_dots(2);
    let end_note = NoteAnchorSp::new(10.0, 2.0, StemDirection::Down)?;

    let (p0_plain, p1_plain) = compute_cleared_endpoints(
        CurveKind::Tie,
        &plain_start,
        &end_note,
        ArcDirection::Above,
        &config,
    )?;
    let (p0_dotted, p1_dotted) = compute_cleared_endpoints(
        CurveKind::Tie,
        &dotted_start,
        &end_note,
        ArcDirection::Above,
        &config,
    )?;

    let start_center = PointSp::new(plain_start.x_sp, plain_start.y_sp)?;
    let end_center = PointSp::new(end_note.x_sp, end_note.y_sp)?;
    assert!(p0_plain.distance_to(start_center) >= config.min_notehead_clearance_sp);
    assert!(p1_plain.distance_to(end_center) >= config.min_notehead_clearance_sp);

    let dot_edge = dotted_start.rightmost_dot_edge_x_sp();
    assert!(dot_edge.is_some());
    if let Some(edge_x) = dot_edge {
        assert!(p0_dotted.x_sp >= edge_x + config.min_dot_clearance_sp - 1e-12);
    }
    assert!(p0_dotted.x_sp > p0_plain.x_sp);
    assert!(approx_eq(p1_dotted.x_sp, p1_plain.x_sp, 1e-12));
    Ok(())
}

#[test]
fn envelope_sampling_thickness_and_analytic_aabb_are_accurate() -> Result<(), TieSlurGeometryError>
{
    let config = TieSlurGeometryConfig::default();
    let start = PointSp::new(1.0, 3.0)?;
    let end = PointSp::new(7.0, 3.0)?;
    let env = build_tie_slur_envelope(
        CurveKind::Slur,
        start,
        end,
        ArcDirection::Above,
        0.0,
        false,
        false,
        &config,
    )?;

    let expected_height = compute_dynamic_arc_height_sp(6.0)?;
    assert!(approx_eq(env.base_arc_height_sp, expected_height, 1e-12));
    assert!(approx_eq(
        env.effective_arc_height_sp,
        expected_height,
        1e-12
    ));

    let center_mid = env.center_arc.evaluate(0.5);
    assert!(approx_eq(center_mid.x_sp, 4.0, 1e-12));
    assert!(approx_eq(center_mid.y_sp, 3.0 + expected_height, 1e-12));

    let upper_mid = env.upper_envelope().evaluate(0.5);
    let lower_mid = env.lower_envelope().evaluate(0.5);
    assert!(approx_eq(
        upper_mid.y_sp - lower_mid.y_sp,
        config.slur_mid_thickness_sp,
        1e-12
    ));

    let upper_start = env.upper_envelope().evaluate(0.0);
    let lower_start = env.lower_envelope().evaluate(0.0);
    assert!(approx_eq(
        upper_start.y_sp - lower_start.y_sp,
        config.tip_thickness_sp,
        1e-12
    ));

    let (upper_samples, lower_samples) = env.sample_envelope_contours(33)?;
    assert_eq!(upper_samples.len(), 33);
    assert_eq!(lower_samples.len(), 33);

    for pt in upper_samples.iter().chain(lower_samples.iter()) {
        assert!(env.bounding_box.contains_point(*pt));
    }
    assert!(approx_eq(env.bounding_box.max_y_sp, upper_mid.y_sp, 1e-12));
    assert!(env.center_arc.approximate_arc_length_sp(32)? > env.span_sp);
    assert!(env.center_arc.derivative(0.5).x_sp > 0.0);
    Ok(())
}

#[test]
fn iterative_avoidance_lifts_up_to_three_rounds_by_0_35_sp() -> Result<(), TieSlurGeometryError> {
    let config = TieSlurGeometryConfig::default();
    let start_note = NoteAnchorSp::new(1.0, 2.0, StemDirection::Down)?;
    let end_note = NoteAnchorSp::new(9.0, 2.0, StemDirection::Down)?;

    let clean_req = SingleSystemTieSlurRequest {
        kind: CurveKind::Slur,
        start_note,
        end_note,
        direction_policy: ArcDirectionPolicy::Auto,
        obstacles: Vec::new(),
    };
    let clean = solve_single_system_tie_slur(&clean_req, &config)?;
    assert_eq!(clean.avoidance_rounds_applied, 0);
    assert!(approx_eq(clean.total_lift_sp, 0.0, 1e-12));
    assert!(clean.collision_resolved);
    assert!(clean.initial_colliding_ids.is_empty());

    let baseline_mid_y = clean.envelope.center_arc.evaluate(0.5).y_sp;

    let single_round_obstacle = ObstacleRectSp::new(
        101,
        ObstacleKind::Accidental,
        BoundingBoxSp::new(4.5, baseline_mid_y - 0.15, 5.5, baseline_mid_y + 0.15)?,
    );
    let one_round_req = SingleSystemTieSlurRequest {
        kind: CurveKind::Slur,
        start_note,
        end_note,
        direction_policy: ArcDirectionPolicy::Auto,
        obstacles: vec![single_round_obstacle],
    };
    let one_round = solve_single_system_tie_slur(&one_round_req, &config)?;
    assert_eq!(one_round.avoidance_rounds_applied, 1);
    assert!(approx_eq(one_round.total_lift_sp, 0.35, 1e-12));
    assert!(one_round.collision_resolved);
    assert_eq!(one_round.initial_colliding_ids, vec![101]);
    assert!(one_round.remaining_colliding_ids.is_empty());

    let tall_obstacle = ObstacleRectSp::new(
        202,
        ObstacleKind::Notehead,
        BoundingBoxSp::new(4.6, baseline_mid_y - 0.20, 5.4, baseline_mid_y + 0.72)?,
    );
    let three_round_req = SingleSystemTieSlurRequest {
        kind: CurveKind::Slur,
        start_note,
        end_note,
        direction_policy: ArcDirectionPolicy::Auto,
        obstacles: vec![tall_obstacle],
    };
    let three_round = solve_single_system_tie_slur(&three_round_req, &config)?;
    assert_eq!(three_round.avoidance_rounds_applied, 3);
    assert!(approx_eq(three_round.total_lift_sp, 1.05, 1e-12));
    assert!(three_round.collision_resolved);
    assert_eq!(three_round.initial_colliding_ids, vec![202]);

    let giant_wall = ObstacleRectSp::new(
        303,
        ObstacleKind::StaffLine,
        BoundingBoxSp::new(4.6, baseline_mid_y - 0.50, 5.4, baseline_mid_y + 3.00)?,
    );
    let exhausted_req = SingleSystemTieSlurRequest {
        kind: CurveKind::Slur,
        start_note,
        end_note,
        direction_policy: ArcDirectionPolicy::Auto,
        obstacles: vec![giant_wall],
    };
    let exhausted = solve_single_system_tie_slur(&exhausted_req, &config)?;
    assert_eq!(exhausted.avoidance_rounds_applied, 3);
    assert!(approx_eq(exhausted.total_lift_sp, 1.05, 1e-12));
    assert!(!exhausted.collision_resolved);
    assert_eq!(exhausted.remaining_colliding_ids, vec![303]);
    Ok(())
}

#[test]
fn system_break_splits_into_outgoing_tail_and_incoming_head() -> Result<(), TieSlurGeometryError> {
    let config = TieSlurGeometryConfig::default();
    let start_note = NoteAnchorSp::new(26.0, 2.0, StemDirection::Up)?.with_augmentation_dots(1);
    let end_note = NoteAnchorSp::new(6.0, 2.0, StemDirection::Up)?;

    let request = CrossSystemTieSlurRequest {
        kind: CurveKind::Tie,
        start_note,
        end_note,
        direction_policy: ArcDirectionPolicy::Auto,
        system_break: SystemBreakContextSp {
            start_system_index: 0,
            end_system_index: 1,
            start_system_barline_x_sp: 30.0,
            end_system_post_clef_x_sp: 3.5,
        },
        start_system_obstacles: Vec::new(),
        end_system_obstacles: Vec::new(),
    };

    let layout = solve_tie_slur_layout(&request, &config)?;
    match layout {
        TieSlurLayoutResult::SplitAcrossSystems { outgoing, incoming } => {
            assert_eq!(
                outgoing.segment_kind,
                SystemBreakSegmentKind::OutgoingSystemTail
            );
            assert_eq!(outgoing.system_index, 0);
            assert_eq!(outgoing.avoidance.envelope.direction, ArcDirection::Below);
            assert!(approx_eq(
                outgoing.avoidance.envelope.end_endpoint.x_sp,
                30.60,
                1e-12
            ));
            if let Some(dot_edge) = start_note.rightmost_dot_edge_x_sp() {
                assert!(
                    outgoing.avoidance.envelope.start_endpoint.x_sp
                        >= dot_edge + config.min_dot_clearance_sp - 1e-12
                );
            }

            assert_eq!(
                incoming.segment_kind,
                SystemBreakSegmentKind::IncomingSystemHead
            );
            assert_eq!(incoming.system_index, 1);
            assert_eq!(incoming.avoidance.envelope.direction, ArcDirection::Below);
            assert!(approx_eq(
                incoming.avoidance.envelope.start_endpoint.x_sp,
                3.00,
                1e-12
            ));
            assert!(incoming.avoidance.envelope.end_endpoint.x_sp < end_note.x_sp);
        }
        TieSlurLayoutResult::SingleSystem(_) => {
            return Err(TieSlurGeometryError::InvalidSystemBreakGeometry);
        }
    }
    Ok(())
}

#[test]
fn layout_digest_is_deterministic_across_obstacle_order() -> Result<(), TieSlurGeometryError> {
    let config = TieSlurGeometryConfig::default();
    let start_note = NoteAnchorSp::new(2.0, 2.0, StemDirection::Down)?;
    let end_note = NoteAnchorSp::new(12.0, 2.0, StemDirection::Down)?;

    let obs_a = ObstacleRectSp::new(
        10,
        ObstacleKind::Accidental,
        BoundingBoxSp::new(5.0, 2.8, 5.8, 3.6)?,
    );
    let obs_b = ObstacleRectSp::new(
        20,
        ObstacleKind::Notehead,
        BoundingBoxSp::new(7.0, 2.9, 8.0, 3.7)?,
    );

    let req_forward = CrossSystemTieSlurRequest {
        kind: CurveKind::Slur,
        start_note,
        end_note,
        direction_policy: ArcDirectionPolicy::Auto,
        system_break: SystemBreakContextSp {
            start_system_index: 2,
            end_system_index: 2,
            start_system_barline_x_sp: 20.0,
            end_system_post_clef_x_sp: 2.0,
        },
        start_system_obstacles: vec![obs_a, obs_b],
        end_system_obstacles: Vec::new(),
    };
    let req_reversed = CrossSystemTieSlurRequest {
        start_system_obstacles: vec![obs_b, obs_a],
        ..req_forward.clone()
    };

    let res_a = solve_tie_slur_layout(&req_forward, &config)?;
    let res_b = solve_tie_slur_layout(&req_reversed, &config)?;
    assert_eq!(res_a, res_b);

    let digest_a = compute_layout_digest_fnv1a64(&res_a);
    let digest_b = compute_layout_digest_fnv1a64(&res_b);
    assert_eq!(digest_a, digest_b);
    assert_ne!(digest_a, 0);
    Ok(())
}

#[test]
fn all_error_variants_display_simplified_chinese_messages() {
    let errors = [
        TieSlurGeometryError::NonFiniteCoordinate,
        TieSlurGeometryError::InvalidSpan { span_sp: -1.0 },
        TieSlurGeometryError::InvalidAnchorOrder,
        TieSlurGeometryError::InvalidBoundingBox,
        TieSlurGeometryError::InvalidSampleCount { sample_count: 1 },
        TieSlurGeometryError::InvalidAvoidanceConfig,
        TieSlurGeometryError::InvalidThicknessConfig,
        TieSlurGeometryError::InvalidClearanceConfig,
        TieSlurGeometryError::InvalidNoteheadMetrics,
        TieSlurGeometryError::InvalidSystemOrder {
            start_system: 3,
            end_system: 1,
        },
        TieSlurGeometryError::InvalidSystemBreakGeometry,
        TieSlurGeometryError::InsufficientClearedSpan,
    ];

    for err in &errors {
        let text = err.to_string();
        assert!(!text.is_empty());
        assert!(
            text.chars()
                .any(|ch| ('\u{4E00}'..='\u{9FFF}').contains(&ch))
        );
        assert!(!text.chars().any(|ch| ch.is_ascii_alphabetic()));
    }
}
