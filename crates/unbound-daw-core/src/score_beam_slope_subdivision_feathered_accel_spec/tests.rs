use super::*;

#[test]
fn test_flat_beam_for_convex_and_concave_contours() -> Result<(), BeamSpecError> {
    let config = BeamEngravingConfig::default();

    let convex_up = vec![
        NoteBeamAnchor::single_staff(1, 0.0, -3.0, 1, 0.0, 0, 0),
        NoteBeamAnchor::single_staff(2, 2.0, -0.5, 1, 0.5, 0, 0),
        NoteBeamAnchor::single_staff(3, 4.0, -2.5, 1, 1.0, 0, 0),
    ];
    let beam_convex = compute_primary_beam(&convex_up, &config)?;
    assert_eq!(beam_convex.stem_direction, StemDirection::Up);
    assert_eq!(beam_convex.contour, BeamContour::Convex);
    assert!(beam_convex.was_flattened);
    assert!((beam_convex.slope_ratio).abs() < 1e-9);
    assert!((beam_convex.y_start_sp - beam_convex.y_end_sp).abs() < 1e-9);

    let concave_down = vec![
        NoteBeamAnchor::single_staff(11, 0.0, 3.0, 1, 0.0, 0, 0),
        NoteBeamAnchor::single_staff(12, 2.0, 0.5, 1, 0.5, 0, 0),
        NoteBeamAnchor::single_staff(13, 4.0, 2.5, 1, 1.0, 0, 0),
    ];
    let beam_concave = compute_primary_beam(&concave_down, &config)?;
    assert_eq!(beam_concave.stem_direction, StemDirection::Down);
    assert_eq!(beam_concave.contour, BeamContour::Concave);
    assert!(beam_concave.was_flattened);
    assert!((beam_concave.slope_ratio).abs() < 1e-9);
    Ok(())
}

#[test]
fn test_slope_clamping_and_quantization() -> Result<(), BeamSpecError> {
    let config = BeamEngravingConfig::default();
    let steep = vec![
        NoteBeamAnchor::single_staff(1, 0.0, -2.0, 1, 0.0, 0, 0),
        NoteBeamAnchor::single_staff(2, 4.0, 2.0, 1, 0.5, 0, 0),
    ];
    let beam = compute_primary_beam(&steep, &config)?;
    assert_eq!(beam.contour, BeamContour::Ascending);
    assert!(beam.was_clamped);
    assert!(!beam.was_flattened);
    let dy = beam.y_end_sp - beam.y_start_sp;
    assert!(dy > 0.0);
    assert!(dy <= config.max_vertical_delta_two_notes_sp + 1e-9);
    assert!(beam.slope_ratio <= config.max_slope_ratio + 1e-9);
    let remainder =
        (dy / config.slope_quantization_step_sp).round() * config.slope_quantization_step_sp - dy;
    assert!(remainder.abs() < 1e-9);
    for len in beam.stem_lengths_sp.values() {
        assert!(*len >= config.min_stem_length_sp - 1e-9);
    }
    Ok(())
}

#[test]
fn test_secondary_subdivision_and_breaks() -> Result<(), BeamSpecError> {
    let config = BeamEngravingConfig::default();
    let notes = vec![
        NoteBeamAnchor::single_staff(1, 0.0, 0.0, 3, 0.0, 0, 0),
        NoteBeamAnchor::single_staff(2, 1.5, 0.5, 3, 0.125, 0, 0),
        NoteBeamAnchor::single_staff(3, 3.0, 0.5, 3, 0.25, 0, 1),
        NoteBeamAnchor::single_staff(4, 4.5, 1.0, 3, 0.375, 0, 1),
        NoteBeamAnchor::single_staff(5, 6.5, 0.0, 2, 0.5, 1, 0),
        NoteBeamAnchor::single_staff(6, 8.0, 0.5, 2, 0.75, 1, 0),
    ];
    let primary = compute_primary_beam(&notes, &config)?;
    let sec = compute_secondary_beams(&notes, &primary, &config)?;

    let lvl2_segs: Vec<&BeamSegment> = sec.segments.iter().filter(|s| s.level == 2).collect();
    let lvl3_segs: Vec<&BeamSegment> = sec.segments.iter().filter(|s| s.level == 3).collect();
    assert_eq!(lvl2_segs.len(), 2);
    assert_eq!(lvl2_segs[0].start_note_id, 1);
    assert_eq!(lvl2_segs[0].end_note_id, 4);
    assert_eq!(lvl2_segs[1].start_note_id, 5);
    assert_eq!(lvl2_segs[1].end_note_id, 6);

    assert_eq!(lvl3_segs.len(), 2);
    assert_eq!(lvl3_segs[0].start_note_id, 1);
    assert_eq!(lvl3_segs[0].end_note_id, 2);
    assert_eq!(lvl3_segs[1].start_note_id, 3);
    assert_eq!(lvl3_segs[1].end_note_id, 4);
    assert!(sec.beamlets.is_empty());
    assert!(!sec.break_positions_sp.is_empty());
    Ok(())
}

#[test]
fn test_beamlet_hook_directions() -> Result<(), BeamSpecError> {
    let config = BeamEngravingConfig::default();
    let dotted_and_syncopated = vec![
        NoteBeamAnchor::single_staff(1, 0.0, -1.0, 2, 0.0, 0, 0),
        NoteBeamAnchor::single_staff(2, 1.5, -0.5, 1, 0.25, 0, 0),
        NoteBeamAnchor::single_staff(3, 4.0, 0.0, 2, 0.75, 0, 0),
    ];
    let primary = compute_primary_beam(&dotted_and_syncopated, &config)?;
    let sec = compute_secondary_beams(&dotted_and_syncopated, &primary, &config)?;
    assert_eq!(sec.segments.len(), 0);
    assert_eq!(sec.beamlets.len(), 2);
    assert_eq!(sec.beamlets[0].note_id, 1);
    assert_eq!(sec.beamlets[0].direction, BeamletDirection::Right);
    assert_eq!(sec.beamlets[1].note_id, 3);
    assert_eq!(sec.beamlets[1].direction, BeamletDirection::Left);

    let interior = vec![
        NoteBeamAnchor::single_staff(10, 0.0, 0.0, 1, 0.0, 0, 0),
        NoteBeamAnchor::single_staff(11, 2.0, 0.0, 2, 0.5, 0, 0),
        NoteBeamAnchor::single_staff(12, 3.0, 0.0, 1, 0.75, 0, 0),
    ];
    let primary_i = compute_primary_beam(&interior, &config)?;
    let sec_i = compute_secondary_beams(&interior, &primary_i, &config)?;
    assert_eq!(sec_i.beamlets.len(), 1);
    assert_eq!(sec_i.beamlets[0].note_id, 11);
    assert_eq!(sec_i.beamlets[0].direction, BeamletDirection::Right);
    Ok(())
}

#[test]
fn test_feathered_beam_accelerando_and_ritardando() -> Result<(), BeamSpecError> {
    let config = BeamEngravingConfig::default();
    let accel_in = FeatheredBeamInput {
        note_count: 6,
        total_duration_q: 2.0,
        x_start_sp: 0.0,
        x_end_sp: 12.0,
        base_y_start_sp: 3.0,
        base_y_end_sp: 3.0,
        stem_direction: StemDirection::Up,
        min_level: 1,
        max_level: 4,
        direction: FeatherDirection::Accelerando,
        curve: FeatherCurve::Power,
        curve_strength: 2.0,
    };
    let accel = compute_feathered_beam(&accel_in, &config)?;
    assert_eq!(accel.lines.len(), 4);
    assert!(accel.fan_angle_deg > 0.0);
    assert!(accel.duration_ratio_end_to_start < 1.0);
    let mut sum_dur = 0.0;
    for idx in 0..accel.timings.len() {
        sum_dur += accel.timings[idx].duration_q;
        if idx > 0 {
            assert!(accel.timings[idx].duration_q < accel.timings[idx - 1].duration_q);
        }
    }
    assert!((sum_dur - accel_in.total_duration_q).abs() < 1e-9);

    let rit_in = FeatheredBeamInput {
        direction: FeatherDirection::Ritardando,
        curve: FeatherCurve::Exponential,
        curve_strength: 2.2,
        ..accel_in
    };
    let rit = compute_feathered_beam(&rit_in, &config)?;
    assert!(rit.duration_ratio_end_to_start > 1.0);
    for idx in 1..rit.timings.len() {
        assert!(rit.timings[idx].duration_q > rit.timings[idx - 1].duration_q);
    }
    Ok(())
}

#[test]
fn test_cross_staff_beam_centered_layout() -> Result<(), BeamSpecError> {
    let config = BeamEngravingConfig {
        cross_staff_gap_sp: 10.0,
        ..BeamEngravingConfig::default()
    };
    let notes = vec![
        NoteBeamAnchor {
            note_id: 1,
            x_sp: 0.0,
            staff_pos_sp: -1.0,
            staff_side: StaffSide::Upper,
            beam_level: 2,
            beat_offset_q: 0.0,
            beat_group_index: 0,
            sub_group_index: 0,
        },
        NoteBeamAnchor {
            note_id: 2,
            x_sp: 2.0,
            staff_pos_sp: 1.0,
            staff_side: StaffSide::Lower,
            beam_level: 2,
            beat_offset_q: 0.25,
            beat_group_index: 0,
            sub_group_index: 0,
        },
        NoteBeamAnchor {
            note_id: 3,
            x_sp: 4.0,
            staff_pos_sp: -0.5,
            staff_side: StaffSide::Upper,
            beam_level: 2,
            beat_offset_q: 0.5,
            beat_group_index: 0,
            sub_group_index: 0,
        },
        NoteBeamAnchor {
            note_id: 4,
            x_sp: 6.0,
            staff_pos_sp: 1.5,
            staff_side: StaffSide::Lower,
            beam_level: 2,
            beat_offset_q: 0.75,
            beat_group_index: 0,
            sub_group_index: 0,
        },
    ];
    let cs = compute_cross_staff_beam(&notes, &config)?;
    assert!(cs.is_cross_staff);
    assert_eq!(cs.stem_directions.get(&1), Some(&StemDirection::Down));
    assert_eq!(cs.stem_directions.get(&2), Some(&StemDirection::Up));
    assert_eq!(cs.stem_directions.get(&3), Some(&StemDirection::Down));
    assert_eq!(cs.stem_directions.get(&4), Some(&StemDirection::Up));
    let expected_min = config.min_stem_length_sp + config.beam_pitch_sp();
    assert!(cs.upper_clearance_sp >= expected_min - 1e-9);
    assert!(cs.lower_clearance_sp >= expected_min - 1e-9);

    let summary = compute_beam_layout(&notes, &config)?;
    assert!(summary.cross_staff.is_some());
    assert!(summary.fingerprint.starts_with("beam-w156-v1:"));
    Ok(())
}

#[test]
fn test_chinese_errors_and_validation() {
    let config = BeamEngravingConfig::default();

    let empty_err = compute_primary_beam(&[], &config);
    assert!(empty_err.is_err());
    if let Err(err) = empty_err {
        assert!(err.to_string().contains("音符组为空"));
    }

    let dup_notes = vec![
        NoteBeamAnchor::single_staff(7, 0.0, 0.0, 1, 0.0, 0, 0),
        NoteBeamAnchor::single_staff(7, 2.0, 0.0, 1, 0.5, 0, 0),
    ];
    if let Err(err) = validate_note_group(&dup_notes) {
        assert!(err.to_string().contains("重复"));
    } else {
        assert!(false);
    }

    let tight_config = BeamEngravingConfig {
        cross_staff_gap_sp: 3.0,
        ..BeamEngravingConfig::default()
    };
    let tight_cross = vec![
        NoteBeamAnchor {
            note_id: 1,
            x_sp: 0.0,
            staff_pos_sp: -1.0,
            staff_side: StaffSide::Upper,
            beam_level: 1,
            beat_offset_q: 0.0,
            beat_group_index: 0,
            sub_group_index: 0,
        },
        NoteBeamAnchor {
            note_id: 2,
            x_sp: 2.0,
            staff_pos_sp: 1.0,
            staff_side: StaffSide::Lower,
            beam_level: 1,
            beat_offset_q: 0.5,
            beat_group_index: 0,
            sub_group_index: 0,
        },
    ];
    if let Err(err) = compute_cross_staff_beam(&tight_cross, &tight_config) {
        assert!(err.to_string().contains("跨谱表间距不足"));
    } else {
        assert!(false);
    }

    let bad_feather = FeatheredBeamInput {
        note_count: 2,
        total_duration_q: 1.0,
        x_start_sp: 0.0,
        x_end_sp: 8.0,
        base_y_start_sp: 0.0,
        base_y_end_sp: 0.0,
        stem_direction: StemDirection::Up,
        min_level: 1,
        max_level: 3,
        direction: FeatherDirection::Accelerando,
        curve: FeatherCurve::Power,
        curve_strength: 2.0,
    };
    if let Err(err) = compute_feathered_beam(&bad_feather, &config) {
        assert!(err.to_string().contains("音符数量不足"));
    } else {
        assert!(false);
    }
}

#[test]
fn test_deterministic_fingerprint_and_summary() -> Result<(), BeamSpecError> {
    let config = BeamEngravingConfig::default();
    let notes = vec![
        NoteBeamAnchor::single_staff(1, 0.0, -2.0, 2, 0.0, 0, 0),
        NoteBeamAnchor::single_staff(2, 1.5, -1.0, 2, 0.25, 0, 0),
        NoteBeamAnchor::single_staff(3, 3.0, 0.0, 1, 0.5, 0, 0),
    ];
    let s1 = compute_beam_layout(&notes, &config)?;
    let s2 = compute_beam_layout(&notes, &config)?;
    assert_eq!(s1.fingerprint, s2.fingerprint);
    assert!(s1.cross_staff.is_none());
    assert_eq!(s1.secondary.segments.len(), 1);
    Ok(())
}
