use super::{
    BeamStemSpecError, CollisionKind, EngravingBeamConfig, MeterSpec, NoteDuration,
    ScoreNoteCluster, StemDirection, StubDirection, decide_single_cluster_direction,
    solve_beam_and_stem_plan,
};

fn note(
    note_id: u32,
    voice_id: u8,
    onset_tick: u32,
    duration_ticks: u32,
    duration: NoteDuration,
    staff_positions: Vec<i16>,
) -> ScoreNoteCluster {
    ScoreNoteCluster {
        note_id,
        voice_id,
        onset_tick,
        duration_ticks,
        duration,
        staff_positions,
        is_rest: false,
        is_grace: false,
        forced_stem: None,
        cross_staff_offset: None,
    }
}

fn rest(note_id: u32, voice_id: u8, onset_tick: u32, duration_ticks: u32) -> ScoreNoteCluster {
    ScoreNoteCluster {
        note_id,
        voice_id,
        onset_tick,
        duration_ticks,
        duration: NoteDuration::Eighth,
        staff_positions: Vec::new(),
        is_rest: true,
        is_grace: false,
        forced_stem: None,
        cross_staff_offset: None,
    }
}

#[test]
fn single_note_stem_direction_follows_middle_line() {
    assert_eq!(
        decide_single_cluster_direction(&[-2], StemDirection::Down),
        StemDirection::Up
    );
    assert_eq!(
        decide_single_cluster_direction(&[2], StemDirection::Down),
        StemDirection::Down
    );
    assert_eq!(
        decide_single_cluster_direction(&[0], StemDirection::Down),
        StemDirection::Down
    );
    assert_eq!(
        decide_single_cluster_direction(&[0], StemDirection::Up),
        StemDirection::Up
    );
}

#[test]
fn chord_direction_uses_furthest_note_from_middle_line() {
    assert_eq!(
        decide_single_cluster_direction(&[-2, 5], StemDirection::Down),
        StemDirection::Down
    );
    assert_eq!(
        decide_single_cluster_direction(&[-5, 2], StemDirection::Down),
        StemDirection::Up
    );
    assert_eq!(
        decide_single_cluster_direction(&[-3, 3], StemDirection::Down),
        StemDirection::Down
    );
}

#[test]
fn simple_4_4_beams_consecutive_eighths_and_splits_on_half_measure() {
    let meter = MeterSpec::simple_4_4(480);
    let config = EngravingBeamConfig::default();
    let notes = vec![
        note(1, 1, 0, 240, NoteDuration::Eighth, vec![-3]),
        note(2, 1, 240, 240, NoteDuration::Eighth, vec![-2]),
        note(3, 1, 480, 240, NoteDuration::Eighth, vec![-1]),
        note(4, 1, 720, 240, NoteDuration::Eighth, vec![-2]),
        note(5, 1, 960, 240, NoteDuration::Eighth, vec![2]),
        note(6, 1, 1200, 240, NoteDuration::Eighth, vec![3]),
    ];

    let plan = match solve_beam_and_stem_plan(&notes, &meter, &config) {
        Ok(value) => value,
        Err(err) => panic!("预期成功，但返回错误：{err}"),
    };

    assert!(!plan.multi_voice_active);
    assert_eq!(plan.beam_groups.len(), 2);
    assert_eq!(plan.beam_groups[0].note_ids, vec![1, 2, 3, 4]);
    assert_eq!(plan.beam_groups[0].direction, StemDirection::Up);
    assert_eq!(plan.beam_groups[1].note_ids, vec![5, 6]);
    assert_eq!(plan.beam_groups[1].direction, StemDirection::Down);
}

#[test]
fn compound_6_8_groups_three_eighths_per_beam() {
    let meter = MeterSpec::compound_6_8(480);
    let config = EngravingBeamConfig::default();
    let notes = vec![
        note(1, 1, 0, 240, NoteDuration::Eighth, vec![-2]),
        note(2, 1, 240, 240, NoteDuration::Eighth, vec![-1]),
        note(3, 1, 480, 240, NoteDuration::Eighth, vec![-2]),
        note(4, 1, 720, 240, NoteDuration::Eighth, vec![1]),
        note(5, 1, 960, 240, NoteDuration::Eighth, vec![2]),
        note(6, 1, 1200, 240, NoteDuration::Eighth, vec![3]),
    ];

    let plan = match solve_beam_and_stem_plan(&notes, &meter, &config) {
        Ok(value) => value,
        Err(err) => panic!("预期成功，但返回错误：{err}"),
    };

    assert_eq!(plan.beam_groups.len(), 2);
    assert_eq!(plan.beam_groups[0].note_ids, vec![1, 2, 3]);
    assert_eq!(plan.beam_groups[1].note_ids, vec![4, 5, 6]);
}

#[test]
fn rest_splits_beam_and_leaves_single_eighth_unbeamed() {
    let meter = MeterSpec::simple_4_4(480);
    let config = EngravingBeamConfig::default();
    let notes = vec![
        note(1, 1, 0, 240, NoteDuration::Eighth, vec![-2]),
        rest(2, 1, 240, 240),
        note(3, 1, 480, 240, NoteDuration::Eighth, vec![-1]),
        note(4, 1, 720, 240, NoteDuration::Eighth, vec![-2]),
    ];

    let plan = match solve_beam_and_stem_plan(&notes, &meter, &config) {
        Ok(value) => value,
        Err(err) => panic!("预期成功，但返回错误：{err}"),
    };

    assert_eq!(plan.beam_groups.len(), 2);
    assert!(plan.beam_groups[0].is_unbeamed_flag);
    assert_eq!(plan.beam_groups[0].note_ids, vec![1]);
    assert!(!plan.beam_groups[1].is_unbeamed_flag);
    assert_eq!(plan.beam_groups[1].note_ids, vec![3, 4]);
}

#[test]
fn sub_beams_detect_stubs_and_full_secondary_segments() {
    let meter = MeterSpec::simple_4_4(480);
    let config = EngravingBeamConfig::default();
    let notes = vec![
        note(1, 1, 0, 120, NoteDuration::Sixteenth, vec![-3]),
        note(2, 1, 120, 240, NoteDuration::Eighth, vec![-2]),
        note(3, 1, 360, 120, NoteDuration::Sixteenth, vec![-1]),
        note(4, 1, 480, 120, NoteDuration::Sixteenth, vec![-2]),
    ];

    let plan = match solve_beam_and_stem_plan(&notes, &meter, &config) {
        Ok(value) => value,
        Err(err) => panic!("预期成功，但返回错误：{err}"),
    };

    assert_eq!(plan.beam_groups.len(), 1);
    let group = &plan.beam_groups[0];
    assert_eq!(group.beam_count_max, 2);
    assert_eq!(group.sub_beams.len(), 2);
    assert!(group.sub_beams[0].is_stub);
    assert_eq!(
        group.sub_beams[0].stub_direction,
        Some(StubDirection::Forward)
    );
    assert!(!group.sub_beams[1].is_stub);
    assert_eq!(group.sub_beams[1].start_note_index, 2);
    assert_eq!(group.sub_beams[1].end_note_index, 3);
}

#[test]
fn beam_slope_is_clamped_to_configured_limits() {
    let meter = MeterSpec::simple_4_4(480);
    let config = EngravingBeamConfig {
        max_beam_slant_spaces: 1.0,
        max_beam_slope_ratio: 0.4,
        ..EngravingBeamConfig::default()
    };
    let notes = vec![
        note(1, 1, 0, 240, NoteDuration::Eighth, vec![-6]),
        note(2, 1, 240, 240, NoteDuration::Eighth, vec![6]),
    ];

    let plan = match solve_beam_and_stem_plan(&notes, &meter, &config) {
        Ok(value) => value,
        Err(err) => panic!("预期成功，但返回错误：{err}"),
    };

    let group = &plan.beam_groups[0];
    let slant = (group.end_tip_y_spaces - group.start_tip_y_spaces).abs();
    assert!(slant <= 1.0 + 1e-6);
    assert!(group.slope.abs() <= 0.4 + 1e-6);
}

#[test]
fn multi_voice_forces_stem_opposition_and_shifts_collisions() {
    let meter = MeterSpec::simple_4_4(480);
    let config = EngravingBeamConfig::default();
    let notes = vec![
        note(1, 1, 0, 480, NoteDuration::Quarter, vec![0]),
        note(2, 2, 0, 480, NoteDuration::Quarter, vec![-1]),
        note(3, 1, 480, 480, NoteDuration::Quarter, vec![-2]),
        note(4, 2, 480, 480, NoteDuration::Quarter, vec![2]),
        note(5, 1, 960, 480, NoteDuration::Quarter, vec![1]),
        note(6, 2, 960, 480, NoteDuration::Quarter, vec![1]),
    ];

    let plan = match solve_beam_and_stem_plan(&notes, &meter, &config) {
        Ok(value) => value,
        Err(err) => panic!("预期成功，但返回错误：{err}"),
    };

    assert!(plan.multi_voice_active);
    assert_eq!(plan.active_voice_count, 2);

    let v1_stem = plan.stem_decisions.iter().find(|d| d.note_id == 1);
    let v2_stem = plan.stem_decisions.iter().find(|d| d.note_id == 2);
    assert_eq!(v1_stem.map(|d| d.direction), Some(StemDirection::Up));
    assert_eq!(v2_stem.map(|d| d.direction), Some(StemDirection::Down));
    assert_eq!(v1_stem.map(|d| d.opposed_for_multi_voice), Some(true));
    assert!(v2_stem.map(|d| d.horizontal_shift_spaces).unwrap_or(0.0) > 0.0);

    assert_eq!(plan.collisions.len(), 3);
    assert_eq!(plan.collisions[0].kind, CollisionKind::SecondInterval);
    assert_eq!(plan.collisions[1].kind, CollisionKind::VoiceCrossing);
    assert_eq!(plan.collisions[2].kind, CollisionKind::Unison);
}

#[test]
fn whole_note_has_no_stem_and_forced_stem_overrides_voice_rule() {
    let meter = MeterSpec::simple_4_4(480);
    let config = EngravingBeamConfig::default();
    let mut forced_note = note(2, 2, 0, 480, NoteDuration::Quarter, vec![-3]);
    forced_note.forced_stem = Some(StemDirection::Up);
    let notes = vec![
        note(1, 1, 0, 1920, NoteDuration::Whole, vec![0]),
        forced_note,
    ];

    let plan = match solve_beam_and_stem_plan(&notes, &meter, &config) {
        Ok(value) => value,
        Err(err) => panic!("预期成功，但返回错误：{err}"),
    };

    let whole = plan.stem_decisions.iter().find(|d| d.note_id == 1);
    assert_eq!(whole.map(|d| d.has_stem), Some(false));
    assert_eq!(whole.map(|d| d.stem_length_spaces), Some(0.0));

    let forced = plan.stem_decisions.iter().find(|d| d.note_id == 2);
    assert_eq!(forced.map(|d| d.direction), Some(StemDirection::Up));
    assert_eq!(forced.map(|d| d.forced), Some(true));
}

#[test]
fn validation_rejects_invalid_inputs_with_chinese_errors() {
    let bad_meter = MeterSpec {
        numerator: 4,
        denominator: 3,
        ticks_per_quarter: 480,
        compound_beat_group: 1,
    };
    let valid_note = note(1, 1, 0, 240, NoteDuration::Eighth, vec![0]);
    let err = solve_beam_and_stem_plan(
        &[valid_note.clone()],
        &bad_meter,
        &EngravingBeamConfig::default(),
    );
    assert!(matches!(err, Err(BeamStemSpecError::InvalidMeter { .. })));
    if let Err(e) = err {
        assert!(e.to_string().contains("无效的拍号"));
    }

    let meter = MeterSpec::simple_4_4(480);
    let empty_err = solve_beam_and_stem_plan(&[], &meter, &EngravingBeamConfig::default());
    assert_eq!(empty_err, Err(BeamStemSpecError::NoNotesProvided));

    let bad_voice = note(1, 5, 0, 240, NoteDuration::Eighth, vec![0]);
    let voice_err = solve_beam_and_stem_plan(&[bad_voice], &meter, &EngravingBeamConfig::default());
    assert!(matches!(
        voice_err,
        Err(BeamStemSpecError::InvalidVoiceId { voice_id: 5 })
    ));

    let dup_err = solve_beam_and_stem_plan(
        &[valid_note.clone(), valid_note],
        &meter,
        &EngravingBeamConfig::default(),
    );
    assert_eq!(
        dup_err,
        Err(BeamStemSpecError::DuplicateNoteId { note_id: 1 })
    );
}
