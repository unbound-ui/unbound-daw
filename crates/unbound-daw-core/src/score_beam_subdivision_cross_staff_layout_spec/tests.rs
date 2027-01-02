use super::*;

fn meter_4_4() -> TimeSignatureMeter {
    TimeSignatureMeter {
        numerator: 4,
        denominator: 4,
        ppq: 960,
    }
}

fn meter_6_8() -> TimeSignatureMeter {
    TimeSignatureMeter {
        numerator: 6,
        denominator: 8,
        ppq: 960,
    }
}

fn sample_note(
    note_id: u64,
    tick_offset: u32,
    x_sp: f64,
    staff_local_y_sp: f64,
    staff_index: u8,
    beam_level: u8,
) -> BeamNotePoint {
    BeamNotePoint {
        note_id,
        tick_offset,
        x_sp,
        staff_local_y_sp,
        staff_index,
        beam_level,
    }
}

#[test]
fn single_staff_ascending_clamps_slope() {
    let input = BeamGroupInput {
        group_id: 1,
        meter: meter_4_4(),
        notes: vec![
            sample_note(10, 0, 0.0, -2.0, 0, 1),
            sample_note(11, 480, 2.0, 0.0, 0, 1),
            sample_note(12, 960, 4.0, 2.0, 0, 1),
        ],
    };
    let config = BeamLayoutConfig::default();
    let result = plan_cross_staff_beam_layout(&input, &config);
    assert!(result.is_ok());
    if let Ok(plan) = result {
        assert_eq!(plan.cross_staff_mode, CrossStaffMode::SingleUpper);
        assert!(plan.metrics.was_clamped);
        assert!(!plan.metrics.was_flattened);
        assert!((plan.primary_slope - config.max_slope).abs() < 1e-9);
        assert!(plan.metrics.min_stem_length_sp >= config.min_stem_sp - 1e-6);
        assert_eq!(plan.segments.len(), 1);
        assert_eq!(plan.beamlets.len(), 0);
    }
}

#[test]
fn reversing_contour_flattens_beam_slope() {
    let input = BeamGroupInput {
        group_id: 2,
        meter: meter_4_4(),
        notes: vec![
            sample_note(20, 0, 0.0, -1.0, 0, 1),
            sample_note(21, 480, 2.0, 2.0, 0, 1),
            sample_note(22, 960, 4.0, -0.5, 0, 1),
        ],
    };
    let config = BeamLayoutConfig::default();
    let result = plan_cross_staff_beam_layout(&input, &config);
    assert!(result.is_ok());
    if let Ok(plan) = result {
        assert!(plan.metrics.was_flattened);
        assert!(plan.primary_slope.abs() < 1e-9);
        assert!(plan.metrics.min_stem_length_sp >= config.min_stem_sp - 1e-6);
    }
}

#[test]
fn cross_staff_kneed_beam_places_bar_in_corridor() {
    let input = BeamGroupInput {
        group_id: 3,
        meter: meter_4_4(),
        notes: vec![
            sample_note(30, 0, 0.0, 0.0, 0, 1),
            sample_note(31, 480, 2.0, 1.0, 1, 1),
            sample_note(32, 960, 4.0, -0.5, 0, 1),
            sample_note(33, 1440, 6.0, 0.5, 1, 1),
        ],
    };
    let config = BeamLayoutConfig::default();
    let result = plan_cross_staff_beam_layout(&input, &config);
    assert!(result.is_ok());
    if let Ok(plan) = result {
        assert_eq!(plan.cross_staff_mode, CrossStaffMode::CrossStaffKneed);
        assert_eq!(plan.staff_distribution.get(&0).copied(), Some(2));
        assert_eq!(plan.staff_distribution.get(&1).copied(), Some(2));
        assert!(plan.metrics.beam_corridor_clearance_sp >= config.kneed_corridor_margin_sp - 1e-6);
        assert_eq!(plan.stems[0].direction, StemDirection::Down);
        assert_eq!(plan.stems[1].direction, StemDirection::Up);
        assert_eq!(plan.stems[2].direction, StemDirection::Down);
        assert_eq!(plan.stems[3].direction, StemDirection::Up);
    }
}

#[test]
fn secondary_beam_subdivision_breaks_at_beat_group_in_6_8() {
    let input = BeamGroupInput {
        group_id: 4,
        meter: meter_6_8(),
        notes: vec![
            sample_note(40, 0, 0.0, 0.0, 0, 2),
            sample_note(41, 240, 1.5, 0.0, 0, 2),
            sample_note(42, 480, 3.0, 0.0, 0, 2),
            sample_note(43, 1440, 5.0, 0.0, 0, 2),
            sample_note(44, 1680, 6.5, 0.0, 0, 2),
        ],
    };
    let config = BeamLayoutConfig::default();
    let result = plan_cross_staff_beam_layout(&input, &config);
    assert!(result.is_ok());
    if let Ok(plan) = result {
        assert!(plan.subdivision_break_ticks.contains(&1440));
        let primary_count = plan.segments.iter().filter(|s| s.level == 1).count();
        let secondary_count = plan.segments.iter().filter(|s| s.level == 2).count();
        assert_eq!(primary_count, 1);
        assert_eq!(secondary_count, 2);
    }
}

#[test]
fn isolated_sixteenth_produces_beamlet_with_expected_side() {
    let input = BeamGroupInput {
        group_id: 5,
        meter: meter_4_4(),
        notes: vec![
            sample_note(50, 0, 0.0, -1.0, 0, 2),
            sample_note(51, 240, 1.5, -1.0, 0, 1),
            sample_note(52, 720, 3.5, -1.0, 0, 2),
        ],
    };
    let config = BeamLayoutConfig::default();
    let result = plan_cross_staff_beam_layout(&input, &config);
    assert!(result.is_ok());
    if let Ok(plan) = result {
        assert_eq!(plan.beamlets.len(), 2);
        assert_eq!(plan.beamlets[0].side, BeamletSide::Right);
        assert_eq!(plan.beamlets[1].side, BeamletSide::Left);
    }
}

#[test]
fn score_summary_aggregates_and_rejects_duplicates() {
    let g1 = BeamGroupInput {
        group_id: 10,
        meter: meter_4_4(),
        notes: vec![
            sample_note(1, 0, 0.0, 0.0, 0, 1),
            sample_note(2, 480, 2.0, 0.0, 1, 1),
        ],
    };
    let g2 = BeamGroupInput {
        group_id: 11,
        meter: meter_4_4(),
        notes: vec![
            sample_note(3, 0, 0.0, -2.0, 0, 1),
            sample_note(4, 480, 2.0, 0.0, 0, 1),
        ],
    };
    let config = BeamLayoutConfig::default();
    let summary = plan_score_beam_groups(&[g1.clone(), g2], &config);
    assert!(summary.is_ok());
    if let Ok(s) = summary {
        assert_eq!(s.total_groups, 2);
        assert_eq!(s.cross_staff_groups, 1);
        assert_eq!(s.kneed_groups, 1);
        assert_eq!(s.clamped_groups, 2);
        assert!(s.max_abs_slope <= config.max_slope + 1e-9);
    }

    let dup = plan_score_beam_groups(&[g1.clone(), g1], &config);
    assert_eq!(dup, Err(BeamLayoutError::DuplicateGroupId { group_id: 10 }));
}

#[test]
fn validation_errors_use_simplified_chinese() {
    let bad_config = BeamLayoutConfig {
        max_slope: 0.9,
        ..BeamLayoutConfig::default()
    };
    let err = bad_config.validate();
    assert!(err.is_err());
    if let Err(e) = err {
        let msg = e.to_string();
        assert!(msg.contains("符杠排版配置无效"));
    }

    let short_group = BeamGroupInput {
        group_id: 99,
        meter: meter_4_4(),
        notes: vec![sample_note(1, 0, 0.0, 0.0, 0, 1)],
    };
    let short_err = plan_cross_staff_beam_layout(&short_group, &BeamLayoutConfig::default());
    assert_eq!(
        short_err,
        Err(BeamLayoutError::InsufficientNotes { count: 1 })
    );

    let bad_level = BeamGroupInput {
        group_id: 100,
        meter: meter_4_4(),
        notes: vec![
            sample_note(1, 0, 0.0, 0.0, 0, 1),
            sample_note(2, 480, 2.0, 0.0, 0, 5),
        ],
    };
    let level_err = plan_cross_staff_beam_layout(&bad_level, &BeamLayoutConfig::default());
    assert_eq!(
        level_err,
        Err(BeamLayoutError::InvalidBeamLevel { index: 1, level: 5 })
    );
}
