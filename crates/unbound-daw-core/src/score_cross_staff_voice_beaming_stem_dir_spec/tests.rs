use super::{
    BeamCollisionTarget, BeamPlacementMode, CrossStaffConfig, CrossStaffNoteNode, CrossStaffRole,
    CrossStaffSpecError, StaffObstacleBox, StemDirection, beam_y_at_x, build_plan_summary_map,
    compute_group_slope, determine_placement_mode, format_plan_report_zh, note_y_sp,
    resolve_cross_staff_beam, validate_inputs,
};

fn make_note(
    note_id: u64,
    onset_tick: u64,
    x_sp: f64,
    staff: CrossStaffRole,
    step: i32,
    beam_level: u8,
) -> CrossStaffNoteNode {
    CrossStaffNoteNode {
        note_id,
        onset_tick,
        x_sp,
        staff,
        staff_step_from_middle: step,
        beam_level,
        has_accidental: false,
        accidental_height_sp: 0.0,
        preferred_stem: None,
        chord_span_steps: 0,
    }
}

#[test]
fn default_config_is_valid() {
    let cfg = CrossStaffConfig::default();
    assert!(cfg.validate().is_ok());
    assert!((cfg.inter_staff_center_y_sp() - 0.0).abs() < 1e-9);
    assert!(cfg.upper_staff_center_y_sp() > cfg.upper_staff_bottom_line_y_sp());
    assert!(cfg.lower_staff_center_y_sp() < cfg.lower_staff_top_line_y_sp());
}

#[test]
fn config_rejects_invalid_gap_and_slope() {
    let mut cfg = CrossStaffConfig::default();
    cfg.inter_staff_distance_sp = 2.0;
    assert!(matches!(
        cfg.validate(),
        Err(CrossStaffSpecError::InsufficientInterStaffGap { .. })
    ));

    let mut cfg_slope = CrossStaffConfig::default();
    cfg_slope.max_beam_slope = 0.8;
    assert!(matches!(
        cfg_slope.validate(),
        Err(CrossStaffSpecError::InvalidSlopeLimit { .. })
    ));

    let mut cfg_space = CrossStaffConfig::default();
    cfg_space.staff_line_spacing_sp = 0.0;
    assert!(matches!(
        cfg_space.validate(),
        Err(CrossStaffSpecError::InvalidStaffSpacing { .. })
    ));
}

#[test]
fn validate_inputs_catches_empty_duplicate_and_ordering() {
    let cfg = CrossStaffConfig::default();
    assert!(matches!(
        validate_inputs(&[], &[], &cfg),
        Err(CrossStaffSpecError::EmptyBeamGroup)
    ));

    let dup = vec![
        make_note(1, 0, 0.0, CrossStaffRole::Upper, 0, 1),
        make_note(1, 240, 2.0, CrossStaffRole::Lower, 0, 1),
    ];
    assert!(matches!(
        validate_inputs(&dup, &[], &cfg),
        Err(CrossStaffSpecError::DuplicateNoteId { note_id: 1 })
    ));

    let bad_tick = vec![
        make_note(1, 240, 0.0, CrossStaffRole::Upper, 0, 1),
        make_note(2, 120, 2.0, CrossStaffRole::Lower, 0, 1),
    ];
    assert!(matches!(
        validate_inputs(&bad_tick, &[], &cfg),
        Err(CrossStaffSpecError::NonMonotonicTimeOffset { .. })
    ));

    let bad_x = vec![
        make_note(1, 0, 3.0, CrossStaffRole::Upper, 0, 1),
        make_note(2, 240, 1.0, CrossStaffRole::Lower, 0, 1),
    ];
    assert!(matches!(
        validate_inputs(&bad_x, &[], &cfg),
        Err(CrossStaffSpecError::NonMonotonicPosition { .. })
    ));

    let bad_level = vec![make_note(7, 0, 0.0, CrossStaffRole::Upper, 0, 5)];
    assert!(matches!(
        validate_inputs(&bad_level, &[], &cfg),
        Err(CrossStaffSpecError::InvalidBeamLevel {
            note_id: 7,
            level: 5
        })
    ));
}

#[test]
fn cross_staff_selects_center_beam_and_flips_stems() {
    let cfg = CrossStaffConfig::default();
    let notes = vec![
        make_note(10, 0, 0.0, CrossStaffRole::Lower, 2, 1),
        make_note(11, 240, 3.0, CrossStaffRole::Upper, -2, 1),
        make_note(12, 480, 6.0, CrossStaffRole::Lower, 1, 1),
        make_note(13, 720, 9.0, CrossStaffRole::Upper, -1, 1),
    ];

    assert_eq!(
        determine_placement_mode(&notes, &cfg),
        BeamPlacementMode::CenterBetweenStaves
    );

    let plan = resolve_cross_staff_beam(&notes, &[], &cfg);
    assert!(plan.is_ok());
    if let Ok(plan) = plan {
        assert_eq!(plan.placement_mode, BeamPlacementMode::CenterBetweenStaves);
        assert_eq!(plan.upper_count, 2);
        assert_eq!(plan.lower_count, 2);
        assert_eq!(plan.stems.len(), 4);
        assert_eq!(plan.stems[0].stem_direction, StemDirection::Up);
        assert_eq!(plan.stems[1].stem_direction, StemDirection::Down);
        assert_eq!(plan.stems[2].stem_direction, StemDirection::Up);
        assert_eq!(plan.stems[3].stem_direction, StemDirection::Down);
        assert!(plan.base_slope.abs() <= cfg.max_beam_slope + 1e-9);
        assert!(plan.notes_by_staff.contains_key(&0));
        assert!(plan.notes_by_staff.contains_key(&1));
    }
}

#[test]
fn single_staff_notes_use_outer_beam() {
    let cfg = CrossStaffConfig::default();
    let high_upper = vec![
        make_note(1, 0, 0.0, CrossStaffRole::Upper, 2, 1),
        make_note(2, 240, 3.0, CrossStaffRole::Upper, 3, 1),
    ];
    let plan_high = resolve_cross_staff_beam(&high_upper, &[], &cfg);
    assert!(plan_high.is_ok());
    if let Ok(plan) = plan_high {
        assert_eq!(plan.placement_mode, BeamPlacementMode::OuterLower);
        assert!(
            plan.stems
                .iter()
                .all(|s| s.stem_direction == StemDirection::Down)
        );
    }

    let low_lower = vec![
        make_note(3, 0, 0.0, CrossStaffRole::Lower, -2, 1),
        make_note(4, 240, 3.0, CrossStaffRole::Lower, -3, 1),
    ];
    let plan_low = resolve_cross_staff_beam(&low_lower, &[], &cfg);
    assert!(plan_low.is_ok());
    if let Ok(plan) = plan_low {
        assert_eq!(plan.placement_mode, BeamPlacementMode::OuterUpper);
        assert!(
            plan.stems
                .iter()
                .all(|s| s.stem_direction == StemDirection::Up)
        );
    }
}

#[test]
fn slope_clamping_and_flat_reversal() {
    let xs = [0.0, 2.0, 4.0];
    let ys_steep = [0.0, 3.0, 6.0];
    let (slope, clamped) = compute_group_slope(&xs, &ys_steep, 0.25);
    assert!(clamped);
    assert!((slope - 0.25).abs() < 1e-9);

    let ys_rev = [1.0, 3.0, 1.0];
    let (slope_rev, clamped_rev) = compute_group_slope(&xs, &ys_rev, 0.25);
    assert!(!clamped_rev);
    assert!(slope_rev.abs() < 1e-9);
}

#[test]
fn obstacle_collision_lifts_center_beam_cleanly() {
    let cfg = CrossStaffConfig::default();
    let notes = vec![
        make_note(1, 0, 0.0, CrossStaffRole::Lower, 2, 1),
        make_note(2, 240, 3.0, CrossStaffRole::Upper, -2, 1),
        make_note(3, 480, 6.0, CrossStaffRole::Lower, 2, 1),
    ];
    let obstacle = StaffObstacleBox {
        obstacle_id: 99,
        target: BeamCollisionTarget::Accidental,
        min_x_sp: 2.0,
        max_x_sp: 4.0,
        min_y_sp: -0.4,
        max_y_sp: 0.4,
    };

    let plan = resolve_cross_staff_beam(&notes, &[obstacle], &cfg);
    assert!(plan.is_ok());
    if let Ok(plan) = plan {
        assert!(plan.collision_count > 0);
        assert!(
            plan.collision_targets_hit
                .contains(&BeamCollisionTarget::Accidental.code())
        );
        assert!(plan.min_achieved_clearance_sp >= cfg.min_beam_clearance_sp - 1e-6);
    }
}

#[test]
fn unresolvable_collision_returns_iteration_error() {
    let mut cfg = CrossStaffConfig::default();
    cfg.max_collision_iterations = 2;
    cfg.collision_lift_step_sp = 0.2;
    let notes = vec![
        make_note(1, 0, 0.0, CrossStaffRole::Lower, 2, 1),
        make_note(2, 240, 4.0, CrossStaffRole::Upper, -2, 1),
    ];
    let wall = StaffObstacleBox {
        obstacle_id: 42,
        target: BeamCollisionTarget::StaffBoundary,
        min_x_sp: 0.0,
        max_x_sp: 4.0,
        min_y_sp: -5.0,
        max_y_sp: 5.0,
    };

    let err = resolve_cross_staff_beam(&notes, &[wall], &cfg);
    assert!(matches!(
        err,
        Err(CrossStaffSpecError::MaxCollisionIterationsExceeded { limit: 2 })
    ));
}

#[test]
fn secondary_beams_and_fractional_hooks_are_built() {
    let cfg = CrossStaffConfig::default();
    let notes = vec![
        make_note(1, 0, 0.0, CrossStaffRole::Lower, 2, 2),
        make_note(2, 120, 2.0, CrossStaffRole::Upper, -2, 2),
        make_note(3, 240, 4.0, CrossStaffRole::Lower, 1, 1),
        make_note(4, 360, 6.0, CrossStaffRole::Upper, -1, 3),
    ];

    let plan = resolve_cross_staff_beam(&notes, &[], &cfg);
    assert!(plan.is_ok());
    if let Ok(plan) = plan {
        assert!(
            plan.beam_segments
                .iter()
                .any(|s| s.level == 1 && !s.is_fractional_hook)
        );
        assert!(
            plan.beam_segments
                .iter()
                .any(|s| s.level == 2 && !s.is_fractional_hook)
        );
        assert!(
            plan.beam_segments
                .iter()
                .any(|s| s.level == 3 && s.is_fractional_hook)
        );
    }
}

#[test]
fn summary_map_and_report_are_chinese() {
    let cfg = CrossStaffConfig::default();
    let notes = vec![
        make_note(1, 0, 0.0, CrossStaffRole::Lower, 1, 1),
        make_note(2, 240, 4.0, CrossStaffRole::Upper, -1, 1),
    ];
    let plan = resolve_cross_staff_beam(&notes, &[], &cfg);
    assert!(plan.is_ok());
    if let Ok(plan) = plan {
        let summary = build_plan_summary_map(&plan);
        assert_eq!(
            summary.get("连梁模式").map(String::as_str),
            Some("跨谱表中置连梁")
        );
        let report = format_plan_report_zh(&plan);
        assert!(report.contains("跨谱表中置连梁"));
        assert!(report.contains("斜率="));
    }
}

#[test]
fn error_messages_and_helpers_behave_consistently() {
    let cfg = CrossStaffConfig::default();
    let upper_mid = make_note(1, 0, 0.0, CrossStaffRole::Upper, 0, 1);
    let lower_mid = make_note(2, 0, 0.0, CrossStaffRole::Lower, 0, 1);
    assert!((note_y_sp(&upper_mid, &cfg) - 5.0).abs() < 1e-9);
    assert!((note_y_sp(&lower_mid, &cfg) + 5.0).abs() < 1e-9);
    assert!((beam_y_at_x(0.0, 10.0, 0.0, 2.0, 5.0) - 1.0).abs() < 1e-9);
    assert!((beam_y_at_x(2.0, 2.0, 1.0, 3.0, 2.0) - 2.0).abs() < 1e-9);

    let msg = CrossStaffSpecError::EmptyBeamGroup.to_string();
    assert!(msg.contains("不能为空"));
}
