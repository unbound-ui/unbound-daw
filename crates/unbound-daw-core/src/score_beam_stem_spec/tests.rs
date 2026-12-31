use super::{
    ACCIDENTAL_COLUMN_STEP_SP, BeamGroupSpec, BeamStemSpecConfig, ChordStemInput,
    DOT_LINE_AVOID_OFFSET_SP, MAX_BEAM_SLOPE, MIN_STEM_LENGTH_SP, NOTEHEAD_WIDTH_SP,
    ScoreBeamStemSpecError, StemDirection, TupletGroupSpec, TupletLabelMode,
    VOICE_COLLISION_OFFSET_SP, VoiceLane, build_notehead_placements, clamp_beam_slope,
    is_contour_forced_flat, resolve_stem_direction, solve_score_beam_stem_layout,
};

fn approx_eq(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-4
}

fn make_event(
    event_id: u64,
    voice: VoiceLane,
    staff_steps: Vec<i32>,
    x_sp: f64,
    beam_level: u8,
) -> ChordStemInput {
    ChordStemInput {
        event_id,
        voice,
        staff_steps,
        x_sp,
        beam_level,
        dotted: false,
        has_accidental: false,
        forced_direction: None,
    }
}

#[test]
fn single_and_two_voice_stem_directions() {
    assert_eq!(
        resolve_stem_direction(&[-2], VoiceLane::Single, None),
        StemDirection::Up
    );
    assert_eq!(
        resolve_stem_direction(&[2], VoiceLane::Single, None),
        StemDirection::Down
    );
    assert_eq!(
        resolve_stem_direction(&[0], VoiceLane::Single, None),
        StemDirection::Down
    );
    assert_eq!(
        resolve_stem_direction(&[-3, 3], VoiceLane::Single, None),
        StemDirection::Down
    );
    assert_eq!(
        resolve_stem_direction(&[-4, 2], VoiceLane::Single, None),
        StemDirection::Up
    );
    assert_eq!(
        resolve_stem_direction(&[5], VoiceLane::Upper, None),
        StemDirection::Up
    );
    assert_eq!(
        resolve_stem_direction(&[-5], VoiceLane::Lower, None),
        StemDirection::Down
    );
    assert_eq!(
        resolve_stem_direction(&[5], VoiceLane::Upper, Some(StemDirection::Down)),
        StemDirection::Down
    );
}

#[test]
fn beam_slope_clamping_and_flat_contour() {
    let (s_pos, c_pos) = clamp_beam_slope(0.8, MAX_BEAM_SLOPE);
    assert!(approx_eq(s_pos, MAX_BEAM_SLOPE));
    assert!(c_pos);

    let (s_neg, c_neg) = clamp_beam_slope(-0.6, MAX_BEAM_SLOPE);
    assert!(approx_eq(s_neg, -MAX_BEAM_SLOPE));
    assert!(c_neg);

    let (s_ok, c_ok) = clamp_beam_slope(0.12, MAX_BEAM_SLOPE);
    assert!(approx_eq(s_ok, 0.12));
    assert!(!c_ok);

    let (s_nan, c_nan) = clamp_beam_slope(f64::NAN, MAX_BEAM_SLOPE);
    assert!(approx_eq(s_nan, 0.0));
    assert!(c_nan);

    assert!(is_contour_forced_flat(&[2, 2, 2]));
    assert!(is_contour_forced_flat(&[0, 3, 0]));
    assert!(!is_contour_forced_flat(&[0, 2, 4]));
}

#[test]
fn beam_layout_enforces_slope_clamp_and_min_stem_length() -> Result<(), ScoreBeamStemSpecError> {
    let config = BeamStemSpecConfig::default_standard();
    let events = vec![
        make_event(1, VoiceLane::Single, vec![-6], 0.0, 1),
        make_event(2, VoiceLane::Single, vec![4], 2.0, 2),
        make_event(3, VoiceLane::Single, vec![6], 4.0, 1),
    ];
    let groups = vec![BeamGroupSpec {
        group_id: 10,
        member_event_ids: vec![3, 1, 2],
    }];

    let snapshot = solve_score_beam_stem_layout(&config, &events, &groups, &[])?;
    assert_eq!(snapshot.beams.len(), 1);
    let beam = &snapshot.beams[0];
    assert!(beam.clamped);
    assert!(!beam.forced_flat);
    assert!(approx_eq(beam.slope.abs(), MAX_BEAM_SLOPE));
    assert_eq!(beam.beam_count, 2);
    assert_eq!(beam.member_event_ids, vec![1, 2, 3]);
    for stem in &snapshot.stems {
        assert!(stem.length_sp + 1e-6 >= MIN_STEM_LENGTH_SP);
    }
    Ok(())
}

#[test]
fn chord_second_interval_dot_and_accidental_offsets() {
    let config = BeamStemSpecConfig::default_standard();
    let chord = ChordStemInput {
        event_id: 42,
        voice: VoiceLane::Single,
        staff_steps: vec![0, 1, 2, 4],
        x_sp: 10.0,
        beam_level: 0,
        dotted: true,
        has_accidental: true,
        forced_direction: Some(StemDirection::Up),
    };
    let heads = build_notehead_placements(&chord, StemDirection::Up, &config);
    assert_eq!(heads.len(), 4);
    assert!(approx_eq(heads[0].x_offset_sp, 0.0));
    assert!(approx_eq(heads[1].x_offset_sp, NOTEHEAD_WIDTH_SP));
    assert!(approx_eq(heads[2].x_offset_sp, 0.0));
    assert!(approx_eq(
        heads[0].dot_y_offset_sp,
        DOT_LINE_AVOID_OFFSET_SP
    ));
    assert!(approx_eq(heads[1].dot_y_offset_sp, 0.0));
    assert_eq!(heads[3].accidental_column, Some(0));
    assert_eq!(heads[2].accidental_column, Some(1));
    assert!(approx_eq(
        heads[2].accidental_x_offset_sp,
        -2.0 * ACCIDENTAL_COLUMN_STEP_SP
    ));
}

#[test]
fn two_voice_unison_collision_offsets_lower_voice() -> Result<(), ScoreBeamStemSpecError> {
    let config = BeamStemSpecConfig::default_standard();
    let events = vec![
        make_event(1, VoiceLane::Upper, vec![0], 5.0, 0),
        make_event(2, VoiceLane::Lower, vec![0], 5.0, 0),
    ];
    let snapshot = solve_score_beam_stem_layout(&config, &events, &[], &[])?;
    assert_eq!(snapshot.stems.len(), 2);
    assert_eq!(snapshot.stems[0].direction, StemDirection::Up);
    assert!(approx_eq(snapshot.stems[0].voice_x_offset_sp, 0.0));
    assert_eq!(snapshot.stems[1].direction, StemDirection::Down);
    assert!(approx_eq(
        snapshot.stems[1].voice_x_offset_sp,
        VOICE_COLLISION_OFFSET_SP
    ));
    Ok(())
}

#[test]
fn tuplet_grouping_validation_and_label_modes() -> Result<(), ScoreBeamStemSpecError> {
    let config = BeamStemSpecConfig::default_standard();
    let events = vec![
        make_event(101, VoiceLane::Single, vec![-2], 0.0, 1),
        make_event(102, VoiceLane::Single, vec![0], 2.0, 1),
        make_event(103, VoiceLane::Single, vec![2], 4.0, 1),
    ];
    let tuplets = vec![TupletGroupSpec {
        group_id: 7,
        actual_notes: 3,
        normal_notes: 2,
        base_duration_ticks: 480,
        member_event_ids: vec![101, 102, 103],
        bracket_visible: true,
        label_mode: TupletLabelMode::Ratio,
    }];
    let snapshot = solve_score_beam_stem_layout(&config, &events, &[], &tuplets)?;
    assert_eq!(snapshot.tuplets.len(), 1);
    let t = &snapshot.tuplets[0];
    assert_eq!(t.total_duration_ticks, 960);
    assert_eq!(t.label_text, "3:2");
    assert!(t.bracket_visible);

    let bad_tuplets = vec![TupletGroupSpec {
        group_id: 8,
        actual_notes: 3,
        normal_notes: 2,
        base_duration_ticks: 480,
        member_event_ids: vec![101, 102],
        bracket_visible: true,
        label_mode: TupletLabelMode::NumberOnly,
    }];
    let err = solve_score_beam_stem_layout(&config, &events, &[], &bad_tuplets);
    assert!(matches!(
        err,
        Err(ScoreBeamStemSpecError::TupletMemberCountMismatch {
            group_id: 8,
            expected: 3,
            found: 2,
        })
    ));
    Ok(())
}

#[test]
fn deterministic_snapshot_hash_ignores_input_order() -> Result<(), ScoreBeamStemSpecError> {
    let config = BeamStemSpecConfig::default_standard();
    let events_a = vec![
        make_event(1, VoiceLane::Single, vec![-3], 0.0, 1),
        make_event(2, VoiceLane::Single, vec![1], 2.5, 1),
        make_event(3, VoiceLane::Single, vec![-3], 5.0, 1),
    ];
    let events_b = vec![
        events_a[2].clone(),
        events_a[0].clone(),
        events_a[1].clone(),
    ];
    let groups = vec![BeamGroupSpec {
        group_id: 1,
        member_event_ids: vec![1, 2, 3],
    }];

    let snap_a = solve_score_beam_stem_layout(&config, &events_a, &groups, &[])?;
    let snap_b = solve_score_beam_stem_layout(&config, &events_b, &groups, &[])?;
    assert_eq!(snap_a.layout_hash, snap_b.layout_hash);
    assert_eq!(snap_a.to_canonical_text(), snap_b.to_canonical_text());
    assert!(snap_a.beams[0].forced_flat);
    assert!(approx_eq(snap_a.beams[0].slope, 0.0));
    Ok(())
}

#[test]
fn chinese_error_messages_and_config_validation() {
    let mut cfg = BeamStemSpecConfig::default_standard();
    cfg.max_beam_slope = 2.0;
    let err = match cfg.validate() {
        Err(e) => e,
        Ok(()) => return,
    };
    let msg = err.to_string();
    assert!(msg.contains("排版几何配置无效"));
    assert!(msg.contains("最大符杠斜率"));
}
