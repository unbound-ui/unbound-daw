use super::{
    BeamGroupInput, BeamNoteAnchor, BeamTupletError, BeamTupletSpecConfig, BracketPlacement,
    BracketVisibility, ObstacleBox, SlopeClampReason, StemDirection, TupletBracketInput,
    TupletRatio, align_cross_voices, compute_beam_stack_height_sp, detect_concave_contour,
    format_tuplet_ratio, layout_beam_group, layout_tuplet_bracket,
};

fn note(id: u64, voice: u16, x_sp: f64, pos: f64, beam_count: u8, tick: u64) -> BeamNoteAnchor {
    BeamNoteAnchor {
        note_id: id,
        voice_id: voice,
        x_sp,
        staff_pos_sp: pos,
        beam_count,
        tick,
    }
}

fn abort_on_err(msg: &str) -> ! {
    eprintln!("{msg}");
    std::process::abort()
}

#[test]
fn config_validation_rejects_bad_parameters_with_chinese_messages() {
    let mut cfg = BeamTupletSpecConfig::default();
    assert!(cfg.validate().is_ok());

    cfg.staff_space_pt = 1.0;
    let err = cfg.validate().err();
    assert!(matches!(err, Some(BeamTupletError::InvalidStaffSpace(_))));
    if let Some(e) = err {
        assert!(e.to_string().contains("谱线间距无效"));
    }

    let mut cfg2 = BeamTupletSpecConfig::default();
    cfg2.max_beam_slope = 0.0;
    let err2 = cfg2.validate().err();
    assert!(matches!(err2, Some(BeamTupletError::InvalidSlopeLimit(_))));
    if let Some(e) = err2 {
        assert!(e.to_string().contains("斜率上限无效"));
    }
}

#[test]
fn beam_slope_clamps_steep_positive_and_negative_intervals() {
    let cfg = BeamTupletSpecConfig::default();
    let up_input = BeamGroupInput {
        group_id: 1,
        voice_id: 1,
        stem_direction: StemDirection::Up,
        notes: vec![
            note(1, 1, 0.0, 0.0, 1, 0),
            note(2, 1, 2.0, 2.0, 1, 240),
            note(3, 1, 4.0, 4.0, 1, 480),
        ],
    };
    let res = match layout_beam_group(&cfg, &up_input) {
        Ok(value) => value,
        Err(err) => abort_on_err(&err.to_string()),
    };
    assert!((res.raw_slope - 1.0).abs() < 1e-9);
    assert!((res.clamped_slope - cfg.max_beam_slope).abs() < 1e-9);
    assert_eq!(res.slope_reason, SlopeClampReason::ClampedPositive);
    assert_eq!(res.stems.len(), 3);

    let down_input = BeamGroupInput {
        group_id: 2,
        voice_id: 1,
        stem_direction: StemDirection::Down,
        notes: vec![note(10, 1, 0.0, 4.0, 2, 0), note(11, 1, 4.0, 0.0, 2, 480)],
    };
    let res2 = match layout_beam_group(&cfg, &down_input) {
        Ok(value) => value,
        Err(err) => abort_on_err(&err.to_string()),
    };
    assert!((res2.clamped_slope + cfg.max_beam_slope).abs() < 1e-9);
    assert_eq!(res2.slope_reason, SlopeClampReason::ClampedNegative);
}

#[test]
fn beam_flattens_repeated_and_concave_contours() {
    let cfg = BeamTupletSpecConfig::default();
    let repeated = BeamGroupInput {
        group_id: 3,
        voice_id: 1,
        stem_direction: StemDirection::Up,
        notes: vec![
            note(1, 1, 0.0, 1.5, 1, 0),
            note(2, 1, 2.0, 1.5, 1, 240),
            note(3, 1, 4.0, 1.5, 1, 480),
        ],
    };
    let r1 = match layout_beam_group(&cfg, &repeated) {
        Ok(value) => value,
        Err(err) => abort_on_err(&err.to_string()),
    };
    assert_eq!(r1.slope_reason, SlopeClampReason::FlattenedRepeatedPitches);
    assert_eq!(r1.clamped_slope, 0.0);

    assert!(detect_concave_contour(&[0.0, 2.0, -2.0, 0.0]));
    let concave = BeamGroupInput {
        group_id: 4,
        voice_id: 1,
        stem_direction: StemDirection::Up,
        notes: vec![
            note(1, 1, 0.0, 0.0, 1, 0),
            note(2, 1, 2.0, 2.0, 1, 240),
            note(3, 1, 4.0, -2.0, 1, 480),
            note(4, 1, 6.0, 0.0, 1, 720),
        ],
    };
    let r2 = match layout_beam_group(&cfg, &concave) {
        Ok(value) => value,
        Err(err) => abort_on_err(&err.to_string()),
    };
    assert_eq!(r2.slope_reason, SlopeClampReason::FlattenedConcaveContour);
    assert_eq!(r2.clamped_slope, 0.0);
}

#[test]
fn beam_stack_height_and_input_errors() {
    let cfg = BeamTupletSpecConfig::default();
    let h3 = match compute_beam_stack_height_sp(&cfg, 3) {
        Ok(value) => value,
        Err(err) => abort_on_err(&err.to_string()),
    };
    assert!((h3 - 2.0).abs() < 1e-9);
    assert!(matches!(
        compute_beam_stack_height_sp(&cfg, 0),
        Err(BeamTupletError::InvalidBeamCount { .. })
    ));

    let dup = BeamGroupInput {
        group_id: 5,
        voice_id: 1,
        stem_direction: StemDirection::Up,
        notes: vec![note(9, 1, 0.0, 0.0, 1, 0), note(9, 1, 2.0, 0.5, 1, 240)],
    };
    assert!(matches!(
        layout_beam_group(&cfg, &dup),
        Err(BeamTupletError::DuplicateNoteId(9))
    ));

    let non_inc = BeamGroupInput {
        group_id: 6,
        voice_id: 1,
        stem_direction: StemDirection::Up,
        notes: vec![note(1, 1, 2.0, 0.0, 1, 0), note(2, 1, 2.0, 0.5, 1, 240)],
    };
    assert!(matches!(
        layout_beam_group(&cfg, &non_inc),
        Err(BeamTupletError::NonIncreasingNoteX { .. })
    ));
}

#[test]
fn tuplet_bracket_hides_on_matching_beam_and_avoids_obstacles() {
    let cfg = BeamTupletSpecConfig::default();
    assert_eq!(
        format_tuplet_ratio(TupletRatio {
            actual_notes: 3,
            normal_notes: 2
        }),
        Ok("3:2".to_string())
    );
    assert!(matches!(
        format_tuplet_ratio(TupletRatio {
            actual_notes: 0,
            normal_notes: 2
        }),
        Err(BeamTupletError::InvalidTupletRatio { .. })
    ));

    let hidden_input = TupletBracketInput {
        tuplet_id: 100,
        voice_id: 1,
        ratio: TupletRatio {
            actual_notes: 3,
            normal_notes: 2,
        },
        placement: BracketPlacement::Above,
        beam_fully_covers: true,
        start_x_sp: 0.0,
        end_x_sp: 6.0,
        base_y_sp: 3.0,
        obstacles: Vec::new(),
    };
    let hidden = match layout_tuplet_bracket(&cfg, &hidden_input) {
        Ok(value) => value,
        Err(err) => abort_on_err(&err.to_string()),
    };
    assert_eq!(hidden.visibility, BracketVisibility::HideOnMatchingBeam);
    assert_eq!(hidden.hook_height_sp, 0.0);

    let avoid_input = TupletBracketInput {
        tuplet_id: 101,
        voice_id: 1,
        ratio: TupletRatio {
            actual_notes: 5,
            normal_notes: 4,
        },
        placement: BracketPlacement::Above,
        beam_fully_covers: true,
        start_x_sp: 0.0,
        end_x_sp: 6.0,
        base_y_sp: 3.0,
        obstacles: vec![
            ObstacleBox {
                label_id: 1,
                min_x_sp: 1.0,
                max_x_sp: 2.0,
                min_y_sp: 3.2,
                max_y_sp: 4.5,
            },
            ObstacleBox {
                label_id: 2,
                min_x_sp: 10.0,
                max_x_sp: 12.0,
                min_y_sp: 0.0,
                max_y_sp: 9.0,
            },
        ],
    };
    let avoided = match layout_tuplet_bracket(&cfg, &avoid_input) {
        Ok(value) => value,
        Err(err) => abort_on_err(&err.to_string()),
    };
    assert_eq!(avoided.visibility, BracketVisibility::Show);
    assert_eq!(avoided.avoided_obstacle_count, 1);
    assert!((avoided.left_y_sp - (4.5 + cfg.bracket_clearance_sp)).abs() < 1e-9);
    assert!(avoided.avoidance_shift_sp > 0.0);
}

#[test]
fn tuplet_bracket_avoids_below_and_rejects_bad_obstacle() {
    let cfg = BeamTupletSpecConfig::default();
    let below = TupletBracketInput {
        tuplet_id: 102,
        voice_id: 2,
        ratio: TupletRatio {
            actual_notes: 3,
            normal_notes: 2,
        },
        placement: BracketPlacement::Below,
        beam_fully_covers: false,
        start_x_sp: 0.0,
        end_x_sp: 4.0,
        base_y_sp: -2.0,
        obstacles: vec![ObstacleBox {
            label_id: 7,
            min_x_sp: 1.0,
            max_x_sp: 3.0,
            min_y_sp: -4.0,
            max_y_sp: -2.5,
        }],
    };
    let res = match layout_tuplet_bracket(&cfg, &below) {
        Ok(value) => value,
        Err(err) => abort_on_err(&err.to_string()),
    };
    assert!((res.left_y_sp - (-4.0 - cfg.bracket_clearance_sp)).abs() < 1e-9);

    let bad = TupletBracketInput {
        obstacles: vec![ObstacleBox {
            label_id: 8,
            min_x_sp: 5.0,
            max_x_sp: 1.0,
            min_y_sp: 0.0,
            max_y_sp: 1.0,
        }],
        ..below
    };
    assert!(matches!(
        layout_tuplet_bracket(&cfg, &bad),
        Err(BeamTupletError::InvalidObstacleBounds(8))
    ));
}

#[test]
fn cross_voice_alignment_reports_drift_and_collision_gap() {
    let cfg = BeamTupletSpecConfig::default();
    let va_in = BeamGroupInput {
        group_id: 20,
        voice_id: 1,
        stem_direction: StemDirection::Up,
        notes: vec![note(1, 1, 0.0, 0.0, 2, 0), note(2, 1, 4.0, 0.0, 2, 480)],
    };
    let vb_in = BeamGroupInput {
        group_id: 21,
        voice_id: 2,
        stem_direction: StemDirection::Down,
        notes: vec![note(3, 2, 0.0, 5.5, 2, 0), note(4, 2, 4.0, 5.5, 2, 480)],
    };
    let va = match layout_beam_group(&cfg, &va_in) {
        Ok(value) => value,
        Err(err) => abort_on_err(&err.to_string()),
    };
    let vb = match layout_beam_group(&cfg, &vb_in) {
        Ok(value) => value,
        Err(err) => abort_on_err(&err.to_string()),
    };
    let report = match align_cross_voices(
        &cfg,
        &va,
        &vb,
        &[(0, 0.0), (240, 2.0), (480, 4.0)],
        &[(0, 0.02), (240, 2.2), (480, 4.0)],
    ) {
        Ok(value) => value,
        Err(err) => abort_on_err(&err.to_string()),
    };
    assert_eq!(report.entries.len(), 3);
    assert_eq!(report.adjusted_count, 1);
    assert!((report.max_drift_sp - 0.2).abs() < 1e-9);
    assert_eq!(report.collision_avoided_pairs, 1);
    assert!(report.recommended_voice_gap_sp > cfg.cross_voice_gap_sp);

    let err = align_cross_voices(&cfg, &va, &vb, &[(0, 0.0), (0, 1.0)], &[(0, 0.0)]);
    assert!(matches!(err, Err(BeamTupletError::DuplicateTickAnchor(0))));
}
