use std::collections::BTreeMap;

use super::{
    AttachmentSide, ChordTieFanRequest, ChordTiePair, CollisionObstacle, CurveKind,
    CurveOrientation, CurveRequest, CurveSegmentRole, NoteAnchor, ObstacleKind, QualityGrade,
    SlurTieLayoutConfig, SlurTieSpecError, StaffPoint, StaffRect, StemDirection, SystemMetrics,
    VoiceLane, build_chord_tie_fan_requests, build_tapered_contour, resolve_attachment_side,
    resolve_curve_orientation, solve_batch_layout, solve_single_curve, validate_config,
};

fn make_anchor(
    note_id: u64,
    system_index: usize,
    x_sp: f64,
    notehead_y_sp: f64,
    stem_direction: StemDirection,
    voice_lane: VoiceLane,
) -> NoteAnchor {
    let stem_tip_y_sp = match stem_direction {
        StemDirection::Up => notehead_y_sp + 3.5,
        StemDirection::Down => notehead_y_sp - 3.5,
        StemDirection::None => notehead_y_sp,
    };
    NoteAnchor {
        note_id,
        system_index,
        x_sp,
        notehead_y_sp,
        notehead_width_sp: 1.18,
        notehead_height_sp: 1.0,
        stem_direction,
        stem_tip_y_sp,
        has_augmentation_dot: false,
        dot_right_x_sp: x_sp + 1.0,
        voice_lane,
    }
}

fn make_systems(count: usize) -> BTreeMap<usize, SystemMetrics> {
    let mut map = BTreeMap::new();
    for idx in 0..count {
        map.insert(idx, SystemMetrics::standard(idx, 2.0, 40.0));
    }
    map
}

#[test]
fn orientation_and_attachment_rules_cover_stems_and_voices() {
    let up_start = make_anchor(1, 0, 5.0, 1.0, StemDirection::Up, VoiceLane::Single);
    let up_end = make_anchor(2, 0, 12.0, 1.5, StemDirection::Up, VoiceLane::Single);
    let req_up = CurveRequest {
        curve_id: 1,
        kind: CurveKind::Slur,
        start: up_start,
        end: up_end,
        forced_orientation: None,
        forced_attachment: None,
        tie_fan_offset_sp: 0.0,
    };
    assert_eq!(resolve_curve_orientation(&req_up), CurveOrientation::Below);
    assert_eq!(
        resolve_attachment_side(&req_up, CurveOrientation::Below),
        AttachmentSide::NoteheadSide
    );
    assert_eq!(
        resolve_attachment_side(&req_up, CurveOrientation::Above),
        AttachmentSide::StemSide
    );

    let down_start = make_anchor(3, 0, 5.0, 3.0, StemDirection::Down, VoiceLane::Single);
    let down_end = make_anchor(4, 0, 12.0, 3.5, StemDirection::Down, VoiceLane::Single);
    let req_down = CurveRequest {
        curve_id: 21,
        kind: CurveKind::Slur,
        start: down_start,
        end: down_end,
        forced_orientation: None,
        forced_attachment: None,
        tie_fan_offset_sp: 0.0,
    };
    assert_eq!(
        resolve_curve_orientation(&req_down),
        CurveOrientation::Above
    );
    let req_mixed = CurveRequest {
        curve_id: 2,
        kind: CurveKind::Slur,
        start: up_start,
        end: down_end,
        forced_orientation: None,
        forced_attachment: None,
        tie_fan_offset_sp: 0.0,
    };
    assert_eq!(
        resolve_curve_orientation(&req_mixed),
        CurveOrientation::Above
    );

    let upper_voice = make_anchor(5, 0, 5.0, 1.0, StemDirection::Up, VoiceLane::Upper);
    let req_upper = CurveRequest {
        curve_id: 3,
        kind: CurveKind::Slur,
        start: upper_voice,
        end: up_end,
        forced_orientation: None,
        forced_attachment: None,
        tie_fan_offset_sp: 0.0,
    };
    assert_eq!(
        resolve_curve_orientation(&req_upper),
        CurveOrientation::Above
    );

    let lower_voice = make_anchor(6, 0, 5.0, 3.0, StemDirection::Down, VoiceLane::Lower);
    let req_lower = CurveRequest {
        curve_id: 4,
        kind: CurveKind::Tie,
        start: lower_voice,
        end: down_end,
        forced_orientation: None,
        forced_attachment: None,
        tie_fan_offset_sp: 0.0,
    };
    assert_eq!(
        resolve_curve_orientation(&req_lower),
        CurveOrientation::Below
    );

    let whole_high = make_anchor(7, 0, 5.0, 3.0, StemDirection::None, VoiceLane::Inner);
    let whole_high_end = make_anchor(8, 0, 12.0, 3.0, StemDirection::None, VoiceLane::Inner);
    let req_whole = CurveRequest {
        curve_id: 5,
        kind: CurveKind::Tie,
        start: whole_high,
        end: whole_high_end,
        forced_orientation: None,
        forced_attachment: None,
        tie_fan_offset_sp: 0.0,
    };
    assert_eq!(
        resolve_curve_orientation(&req_whole),
        CurveOrientation::Above
    );
}

#[test]
fn chord_tie_fan_distributes_orientations_and_offsets() -> Result<(), String> {
    let config = SlurTieLayoutConfig::default();
    let fan = ChordTieFanRequest {
        chord_id: 99,
        pairs: vec![
            ChordTiePair {
                curve_id: 103,
                start: make_anchor(30, 0, 8.0, 3.0, StemDirection::Down, VoiceLane::Single),
                end: make_anchor(31, 0, 14.0, 3.0, StemDirection::Down, VoiceLane::Single),
            },
            ChordTiePair {
                curve_id: 101,
                start: make_anchor(10, 0, 8.0, 0.5, StemDirection::Down, VoiceLane::Single),
                end: make_anchor(11, 0, 14.0, 0.5, StemDirection::Down, VoiceLane::Single),
            },
            ChordTiePair {
                curve_id: 102,
                start: make_anchor(20, 0, 8.0, 1.5, StemDirection::Down, VoiceLane::Single),
                end: make_anchor(21, 0, 14.0, 1.5, StemDirection::Down, VoiceLane::Single),
            },
            ChordTiePair {
                curve_id: 104,
                start: make_anchor(40, 0, 8.0, 4.0, StemDirection::Down, VoiceLane::Single),
                end: make_anchor(41, 0, 14.0, 4.0, StemDirection::Down, VoiceLane::Single),
            },
        ],
        forced_orientation: None,
    };

    let built = build_chord_tie_fan_requests(&fan, &config).map_err(|e| e.to_string())?;
    assert_eq!(built.len(), 4);
    assert_eq!(built[0].curve_id, 101);
    assert_eq!(built[0].forced_orientation, Some(CurveOrientation::Below));
    assert_eq!(built[1].forced_orientation, Some(CurveOrientation::Below));
    assert_eq!(built[2].forced_orientation, Some(CurveOrientation::Above));
    assert_eq!(built[3].forced_orientation, Some(CurveOrientation::Above));
    assert!(built[0].tie_fan_offset_sp > built[1].tie_fan_offset_sp);
    assert!(built[3].tie_fan_offset_sp > built[2].tie_fan_offset_sp);
    Ok(())
}

#[test]
fn tapered_contour_geometry_and_augmentation_dot_clearance() -> Result<(), String> {
    let config = SlurTieLayoutConfig::default();
    let p0 = StaffPoint::new(5.0, 2.0);
    let p3 = StaffPoint::new(17.0, 2.5);
    assert!(p0.is_finite());
    assert!(p0.distance_to(p3) > 12.0);

    let contour = build_tapered_contour(
        p0,
        p3,
        CurveOrientation::Above,
        1.2,
        0.0,
        CurveKind::Slur,
        &config,
    );
    let mid_outer = contour.outer.evaluate(0.5);
    let mid_inner = contour.inner.evaluate(0.5);
    let tip_outer = contour.outer.evaluate(0.0);
    let tip_inner = contour.inner.evaluate(0.0);
    let mid_thickness = mid_outer.y_sp - mid_inner.y_sp;
    let tip_thickness = tip_outer.y_sp - tip_inner.y_sp;
    assert!(mid_thickness > tip_thickness);
    assert!((contour.half_thickness_at(0.5) * 2.0 - config.slur_mid_thickness_sp).abs() < 1e-6);

    let normal = contour.centerline.unit_normal(0.5);
    let normal_len = (normal.x_sp * normal.x_sp + normal.y_sp * normal.y_sp).sqrt();
    assert!((normal_len - 1.0).abs() < 1e-6);

    let bbox = contour.centerline.bounding_box(24);
    assert!(bbox.is_valid());
    assert!(bbox.width() > 11.9);
    assert!(bbox.height() > 1.0);
    assert!(bbox.center().is_finite());
    assert!(contour.centerline.approximate_arc_length(24) > p0.distance_to(p3));

    let mut dotted_start = make_anchor(1, 0, 6.0, 2.5, StemDirection::Down, VoiceLane::Single);
    dotted_start.has_augmentation_dot = true;
    dotted_start.dot_right_x_sp = 7.4;
    let dotted_end = make_anchor(2, 0, 14.0, 2.5, StemDirection::Down, VoiceLane::Single);
    let req = CurveRequest {
        curve_id: 20,
        kind: CurveKind::Tie,
        start: dotted_start,
        end: dotted_end,
        forced_orientation: None,
        forced_attachment: None,
        tie_fan_offset_sp: 0.0,
    };
    let systems = make_systems(1);
    let solved = solve_single_curve(&req, &systems, &[], &config).map_err(|e| e.to_string())?;
    assert_eq!(solved.segments.len(), 1);
    let seg = &solved.segments[0];
    assert!(seg.contour.centerline.p0.x_sp >= 7.4 + config.dot_clearance_sp - 1e-6);
    assert!(seg.residual_hits.is_empty());
    Ok(())
}

#[test]
fn iterative_avoidance_lifts_over_accidental_and_stem_obstacles() -> Result<(), String> {
    let config = SlurTieLayoutConfig::default();
    let systems = make_systems(1);
    let req = CurveRequest {
        curve_id: 30,
        kind: CurveKind::Slur,
        start: make_anchor(1, 0, 6.0, 3.0, StemDirection::Down, VoiceLane::Upper),
        end: make_anchor(2, 0, 18.0, 3.0, StemDirection::Down, VoiceLane::Upper),
        forced_orientation: None,
        forced_attachment: None,
        tie_fan_offset_sp: 0.0,
    };

    let obstacles = vec![
        CollisionObstacle {
            obstacle_id: 501,
            kind: ObstacleKind::Accidental,
            system_index: 0,
            bounds: StaffRect::new(10.8, 3.5, 11.8, 5.1),
            clearance_sp: 0.20,
        },
        CollisionObstacle {
            obstacle_id: 502,
            kind: ObstacleKind::Stem,
            system_index: 0,
            bounds: StaffRect::new(12.2, 3.2, 12.4, 5.2),
            clearance_sp: 0.15,
        },
    ];

    let solved =
        solve_single_curve(&req, &systems, &obstacles, &config).map_err(|e| e.to_string())?;
    let seg = &solved.segments[0];
    assert!(!solved.orientation_flipped);
    assert!(seg.iterations_used >= 1);
    assert!(seg.trace.len() >= 2);
    assert!(seg.residual_hits.is_empty());
    assert!(seg.contour.centerline.evaluate(0.5).y_sp > 5.3);
    assert!(matches!(
        seg.quality.grade,
        QualityGrade::Excellent | QualityGrade::Good
    ));
    Ok(())
}

#[test]
fn severe_obstacle_triggers_orientation_flip_for_single_voice() -> Result<(), String> {
    let config = SlurTieLayoutConfig::default();
    let systems = make_systems(1);
    let req = CurveRequest {
        curve_id: 40,
        kind: CurveKind::Slur,
        start: make_anchor(1, 0, 6.0, 3.0, StemDirection::Down, VoiceLane::Single),
        end: make_anchor(2, 0, 16.0, 3.0, StemDirection::Down, VoiceLane::Single),
        forced_orientation: None,
        forced_attachment: None,
        tie_fan_offset_sp: 0.0,
    };

    let tall_beam_wall = vec![CollisionObstacle {
        obstacle_id: 601,
        kind: ObstacleKind::Beam,
        system_index: 0,
        bounds: StaffRect::new(9.5, 4.0, 12.5, 11.0),
        clearance_sp: 0.25,
    }];

    let solved =
        solve_single_curve(&req, &systems, &tall_beam_wall, &config).map_err(|e| e.to_string())?;
    assert_eq!(solved.initial_orientation, CurveOrientation::Above);
    assert_eq!(solved.final_orientation, CurveOrientation::Below);
    assert!(solved.orientation_flipped);
    assert!(solved.segments[0].residual_hits.is_empty());
    Ok(())
}

#[test]
fn system_break_splits_into_outgoing_and_incoming_segments() -> Result<(), String> {
    let config = SlurTieLayoutConfig::default();
    let systems = make_systems(2);
    let req = CurveRequest {
        curve_id: 50,
        kind: CurveKind::Slur,
        start: make_anchor(1, 0, 34.0, 2.5, StemDirection::Down, VoiceLane::Single),
        end: make_anchor(2, 1, 7.0, 2.0, StemDirection::Down, VoiceLane::Single),
        forced_orientation: None,
        forced_attachment: None,
        tie_fan_offset_sp: 0.0,
    };

    let solved = solve_single_curve(&req, &systems, &[], &config).map_err(|e| e.to_string())?;
    assert!(solved.is_system_break);
    assert_eq!(solved.segments.len(), 2);
    assert_eq!(solved.segments[0].role, CurveSegmentRole::BreakOutgoing);
    assert_eq!(solved.segments[0].system_index, 0);
    assert!(
        solved.segments[0].contour.centerline.p3.x_sp
            >= 40.0 + config.break_outgoing_extension_sp - 1e-6
    );
    assert_eq!(solved.segments[1].role, CurveSegmentRole::BreakIncoming);
    assert_eq!(solved.segments[1].system_index, 1);
    assert!(
        solved.segments[1].contour.centerline.p0.x_sp
            <= 2.0 - config.break_incoming_lead_in_sp + 1e-6
    );
    Ok(())
}

#[test]
fn batch_layout_aggregates_diagnostics_and_residual_warnings() -> Result<(), String> {
    let mut config = SlurTieLayoutConfig::default();
    config.allow_orientation_flip = false;
    config.max_iterations = 1;
    let systems = make_systems(2);

    let req_clean = CurveRequest {
        curve_id: 70,
        kind: CurveKind::Tie,
        start: make_anchor(1, 0, 6.0, 1.0, StemDirection::Up, VoiceLane::Single),
        end: make_anchor(2, 0, 12.0, 1.0, StemDirection::Up, VoiceLane::Single),
        forced_orientation: None,
        forced_attachment: None,
        tie_fan_offset_sp: 0.0,
    };
    let req_blocked = CurveRequest {
        curve_id: 71,
        kind: CurveKind::Slur,
        start: make_anchor(3, 0, 15.0, 3.0, StemDirection::Down, VoiceLane::Upper),
        end: make_anchor(4, 0, 25.0, 3.0, StemDirection::Down, VoiceLane::Upper),
        forced_orientation: None,
        forced_attachment: None,
        tie_fan_offset_sp: 0.0,
    };
    let req_break = CurveRequest {
        curve_id: 72,
        kind: CurveKind::Tie,
        start: make_anchor(5, 0, 35.0, 2.0, StemDirection::Down, VoiceLane::Single),
        end: make_anchor(6, 1, 6.0, 2.0, StemDirection::Down, VoiceLane::Single),
        forced_orientation: None,
        forced_attachment: None,
        tie_fan_offset_sp: 0.0,
    };

    let obstacles = vec![
        CollisionObstacle {
            obstacle_id: 801,
            kind: ObstacleKind::LedgerLine,
            system_index: 0,
            bounds: StaffRect::new(19.0, 3.5, 21.0, 9.0),
            clearance_sp: 0.2,
        },
        CollisionObstacle {
            obstacle_id: 802,
            kind: ObstacleKind::Notehead,
            system_index: 0,
            bounds: StaffRect::new(19.5, 4.0, 20.5, 8.5),
            clearance_sp: 0.1,
        },
        CollisionObstacle {
            obstacle_id: 803,
            kind: ObstacleKind::AugmentationDot,
            system_index: 1,
            bounds: StaffRect::new(20.0, 0.0, 20.3, 0.3),
            clearance_sp: 0.1,
        },
        CollisionObstacle {
            obstacle_id: 804,
            kind: ObstacleKind::Barline,
            system_index: 1,
            bounds: StaffRect::new(25.0, 0.0, 25.1, 4.0),
            clearance_sp: 0.1,
        },
        CollisionObstacle {
            obstacle_id: 805,
            kind: ObstacleKind::ClefOrKey,
            system_index: 1,
            bounds: StaffRect::new(0.0, 0.0, 0.8, 4.0),
            clearance_sp: 0.1,
        },
    ];

    let report = solve_batch_layout(
        &[req_clean, req_blocked, req_break],
        &systems,
        &obstacles,
        &config,
    )
    .map_err(|e| e.to_string())?;
    assert_eq!(report.results.len(), 3);
    assert_eq!(report.diagnostics.total_curves, 3);
    assert_eq!(report.diagnostics.total_segments, 4);
    assert_eq!(report.diagnostics.system_break_split_count, 1);
    assert_eq!(report.diagnostics.residual_collision_segments, 1);
    assert_eq!(report.diagnostics.collision_free_segments, 3);
    assert!(
        report
            .diagnostics
            .obstacle_hit_histogram
            .contains_key(&ObstacleKind::LedgerLine)
    );
    assert!(!report.diagnostics.warnings.is_empty());
    assert!(report.diagnostics.warnings[0].message.contains("残余碰撞"));
    Ok(())
}

#[test]
fn error_variants_report_chinese_diagnostics() {
    let mut bad_cfg = SlurTieLayoutConfig::default();
    bad_cfg.sample_count = 3;
    assert!(matches!(
        validate_config(&bad_cfg),
        Err(SlurTieSpecError::InvalidConfig { .. })
    ));
    if let Err(err) = validate_config(&bad_cfg) {
        assert!(err.to_string().contains("布局配置参数"));
    }

    let config = SlurTieLayoutConfig::default();
    let systems = make_systems(1);

    let bad_span = CurveRequest {
        curve_id: 901,
        kind: CurveKind::Slur,
        start: make_anchor(1, 0, 12.0, 2.0, StemDirection::Up, VoiceLane::Single),
        end: make_anchor(2, 0, 8.0, 2.0, StemDirection::Up, VoiceLane::Single),
        forced_orientation: None,
        forced_attachment: None,
        tie_fan_offset_sp: 0.0,
    };
    let span_err = solve_single_curve(&bad_span, &systems, &[], &config);
    assert!(matches!(
        span_err,
        Err(SlurTieSpecError::InvalidHorizontalSpan { .. })
    ));
    if let Err(err) = span_err {
        assert!(err.to_string().contains("水平跨度非法"));
    }

    let bad_tie = CurveRequest {
        curve_id: 902,
        kind: CurveKind::Tie,
        start: make_anchor(1, 0, 5.0, 1.0, StemDirection::Up, VoiceLane::Single),
        end: make_anchor(2, 0, 10.0, 2.5, StemDirection::Up, VoiceLane::Single),
        forced_orientation: None,
        forced_attachment: None,
        tie_fan_offset_sp: 0.0,
    };
    let tie_err = solve_single_curve(&bad_tie, &systems, &[], &config);
    assert!(matches!(
        tie_err,
        Err(SlurTieSpecError::TiePitchMismatch { .. })
    ));
    if let Err(err) = tie_err {
        assert!(err.to_string().contains("纵坐标不一致"));
    }

    let bad_multi = CurveRequest {
        curve_id: 903,
        kind: CurveKind::Slur,
        start: make_anchor(1, 0, 5.0, 2.0, StemDirection::Up, VoiceLane::Single),
        end: make_anchor(2, 2, 10.0, 2.0, StemDirection::Up, VoiceLane::Single),
        forced_orientation: None,
        forced_attachment: None,
        tie_fan_offset_sp: 0.0,
    };
    let multi_err = solve_single_curve(&bad_multi, &make_systems(3), &[], &config);
    assert!(matches!(
        multi_err,
        Err(SlurTieSpecError::UnsupportedMultiSystemBreak { .. })
    ));

    let bad_order = CurveRequest {
        curve_id: 904,
        kind: CurveKind::Slur,
        start: make_anchor(1, 1, 5.0, 2.0, StemDirection::Up, VoiceLane::Single),
        end: make_anchor(2, 0, 10.0, 2.0, StemDirection::Up, VoiceLane::Single),
        forced_orientation: None,
        forced_attachment: None,
        tie_fan_offset_sp: 0.0,
    };
    assert!(matches!(
        solve_single_curve(&bad_order, &make_systems(2), &[], &config),
        Err(SlurTieSpecError::InvalidSystemOrder { .. })
    ));

    let dup_req = CurveRequest {
        curve_id: 905,
        kind: CurveKind::Slur,
        start: make_anchor(1, 0, 5.0, 2.0, StemDirection::Up, VoiceLane::Single),
        end: make_anchor(2, 0, 10.0, 2.0, StemDirection::Up, VoiceLane::Single),
        forced_orientation: None,
        forced_attachment: None,
        tie_fan_offset_sp: 0.0,
    };
    assert!(matches!(
        solve_batch_layout(&[dup_req, dup_req], &systems, &[], &config),
        Err(SlurTieSpecError::DuplicateCurveId { .. })
    ));

    let empty_fan = ChordTieFanRequest {
        chord_id: 1,
        pairs: Vec::new(),
        forced_orientation: None,
    };
    assert!(matches!(
        build_chord_tie_fan_requests(&empty_fan, &config),
        Err(SlurTieSpecError::EmptyChordTieFan { .. })
    ));

    let nan_req = CurveRequest {
        curve_id: 906,
        kind: CurveKind::Slur,
        start: make_anchor(1, 0, f64::NAN, 2.0, StemDirection::Up, VoiceLane::Single),
        end: make_anchor(2, 0, 10.0, 2.0, StemDirection::Up, VoiceLane::Single),
        forced_orientation: None,
        forced_attachment: None,
        tie_fan_offset_sp: 0.0,
    };
    assert!(matches!(
        solve_single_curve(&nan_req, &systems, &[], &config),
        Err(SlurTieSpecError::NonFiniteCoordinate { .. })
    ));

    let missing_sys = CurveRequest {
        curve_id: 907,
        kind: CurveKind::Slur,
        start: make_anchor(1, 5, 5.0, 2.0, StemDirection::Up, VoiceLane::Single),
        end: make_anchor(2, 5, 10.0, 2.0, StemDirection::Up, VoiceLane::Single),
        forced_orientation: None,
        forced_attachment: None,
        tie_fan_offset_sp: 0.0,
    };
    assert!(matches!(
        solve_single_curve(&missing_sys, &systems, &[], &config),
        Err(SlurTieSpecError::MissingSystemMetrics { .. })
    ));

    let mut bad_systems = BTreeMap::new();
    bad_systems.insert(0, SystemMetrics::standard(0, 20.0, 10.0));
    assert!(matches!(
        solve_single_curve(&dup_req, &bad_systems, &[], &config),
        Err(SlurTieSpecError::InvalidSystemMetrics { .. })
    ));

    let bad_obs = CollisionObstacle {
        obstacle_id: 1,
        kind: ObstacleKind::Stem,
        system_index: 0,
        bounds: StaffRect::new(10.0, 0.0, 5.0, 3.0),
        clearance_sp: 0.1,
    };
    assert!(matches!(
        solve_single_curve(&dup_req, &systems, &[bad_obs], &config),
        Err(SlurTieSpecError::InvalidObstacle { .. })
    ));
}
