use super::*;

fn make_note(
    id: &str,
    onset_ticks: u32,
    value: NoteValue,
    x_sp: f64,
    staff_step_half_sp: i16,
) -> BeamNoteInput {
    BeamNoteInput {
        id: String::from(id),
        onset_ticks,
        duration_ticks: value.ticks(),
        value,
        is_rest: false,
        x_sp,
        staff_step_half_sp,
        voice_index: 0,
    }
}

fn fail_test(msg: &str) -> ! {
    assert!(false, "{msg}");
    loop {}
}

#[test]
fn groups_four_four_eighths_into_half_bars() {
    let notes: Vec<BeamNoteInput> = (0..8)
        .map(|i| {
            make_note(
                &format!("n{i}"),
                i * 8,
                NoteValue::Eighth,
                f64::from(i) * 2.0,
                -2,
            )
        })
        .collect();
    let cfg = BeamSpecConfig::default();
    let report = match plan_measure_beams(SupportedTimeSignature::FourFour, &notes, &cfg, None) {
        Ok(r) => r,
        Err(err) => fail_test(&err.message_zh()),
    };
    assert_eq!(report.primary_group_eighths, vec![4, 4]);
    assert_eq!(report.groups.len(), 2);
    assert_eq!(report.groups[0].note_ids, vec!["n0", "n1", "n2", "n3"]);
    assert_eq!(report.groups[1].note_ids, vec!["n4", "n5", "n6", "n7"]);
    assert!(report.ungrouped_note_ids.is_empty());
}

#[test]
fn groups_three_four_and_six_eight_properly() {
    let notes_34: Vec<BeamNoteInput> = (0..6)
        .map(|i| {
            make_note(
                &format!("a{i}"),
                i * 8,
                NoteValue::Eighth,
                f64::from(i) * 2.0,
                1,
            )
        })
        .collect();
    let cfg = BeamSpecConfig::default();
    let rep_34 = match plan_measure_beams(SupportedTimeSignature::ThreeFour, &notes_34, &cfg, None)
    {
        Ok(r) => r,
        Err(err) => fail_test(&err.message_zh()),
    };
    assert_eq!(rep_34.groups.len(), 3);
    assert_eq!(rep_34.groups[0].note_ids.len(), 2);
    assert_eq!(rep_34.groups[1].note_ids.len(), 2);
    assert_eq!(rep_34.groups[2].note_ids.len(), 2);

    let rep_68 = match plan_measure_beams(SupportedTimeSignature::SixEight, &notes_34, &cfg, None) {
        Ok(r) => r,
        Err(err) => fail_test(&err.message_zh()),
    };
    assert_eq!(rep_68.groups.len(), 2);
    assert_eq!(rep_68.groups[0].note_ids.len(), 3);
    assert_eq!(rep_68.groups[1].note_ids.len(), 3);
}

#[test]
fn groups_irregular_five_eight_and_seven_eight() {
    let cfg = BeamSpecConfig::default();
    let notes_58: Vec<BeamNoteInput> = (0..5)
        .map(|i| {
            make_note(
                &format!("f{i}"),
                i * 8,
                NoteValue::Eighth,
                f64::from(i) * 2.0,
                -1,
            )
        })
        .collect();
    let rep_58 = match plan_measure_beams(
        SupportedTimeSignature::FiveEight(FiveEightPattern::ThreePlusTwo),
        &notes_58,
        &cfg,
        None,
    ) {
        Ok(r) => r,
        Err(err) => fail_test(&err.message_zh()),
    };
    assert_eq!(rep_58.primary_group_eighths, vec![3, 2]);
    assert_eq!(rep_58.groups[0].note_ids.len(), 3);
    assert_eq!(rep_58.groups[1].note_ids.len(), 2);

    let notes_78: Vec<BeamNoteInput> = (0..7)
        .map(|i| {
            make_note(
                &format!("s{i}"),
                i * 8,
                NoteValue::Eighth,
                f64::from(i) * 2.0,
                -1,
            )
        })
        .collect();
    let rep_78 = match plan_measure_beams(
        SupportedTimeSignature::SevenEight(SevenEightPattern::TwoThreeTwo),
        &notes_78,
        &cfg,
        None,
    ) {
        Ok(r) => r,
        Err(err) => fail_test(&err.message_zh()),
    };
    assert_eq!(rep_78.primary_group_eighths, vec![2, 3, 2]);
    assert_eq!(rep_78.groups.len(), 3);
    assert_eq!(rep_78.groups[0].note_ids.len(), 2);
    assert_eq!(rep_78.groups[1].note_ids.len(), 3);
    assert_eq!(rep_78.groups[2].note_ids.len(), 2);
}

#[test]
fn breaks_secondary_beams_at_sub_beat_boundaries() {
    let notes = vec![
        make_note("s0", 0, NoteValue::Sixteenth, 0.0, -2),
        make_note("s1", 4, NoteValue::Sixteenth, 1.5, -2),
        make_note("s2", 8, NoteValue::Sixteenth, 3.0, -2),
        make_note("s3", 12, NoteValue::Sixteenth, 4.5, -2),
        make_note("s4", 16, NoteValue::Sixteenth, 6.0, -2),
        make_note("s5", 20, NoteValue::Sixteenth, 7.5, -2),
        make_note("s6", 24, NoteValue::Sixteenth, 9.0, -2),
        make_note("s7", 28, NoteValue::Sixteenth, 10.5, -2),
    ];
    let cfg = BeamSpecConfig::default();
    let rep = match plan_measure_beams(SupportedTimeSignature::FourFour, &notes, &cfg, None) {
        Ok(r) => r,
        Err(err) => fail_test(&err.message_zh()),
    };
    assert_eq!(rep.groups.len(), 1);
    let group = &rep.groups[0];
    assert_eq!(group.secondary_spans.len(), 2);
    assert!(group.secondary_spans[0].broken_at_boundary);
    assert_eq!(group.secondary_spans[0].start_note_id, "s0");
    assert_eq!(group.secondary_spans[0].end_note_id, "s3");
    assert_eq!(group.secondary_spans[1].start_note_id, "s4");
    assert_eq!(group.secondary_spans[1].end_note_id, "s7");
}

#[test]
fn emits_fractional_stub_for_isolated_sixteenth() {
    let notes = vec![
        make_note("e0", 0, NoteValue::Eighth, 0.0, -2),
        make_note("s1", 8, NoteValue::Sixteenth, 2.0, -2),
        make_note("e2", 16, NoteValue::Eighth, 4.0, -2),
    ];
    let cfg = BeamSpecConfig::default();
    let rep = match plan_measure_beams(SupportedTimeSignature::FourFour, &notes, &cfg, None) {
        Ok(r) => r,
        Err(err) => fail_test(&err.message_zh()),
    };
    assert_eq!(rep.groups.len(), 1);
    assert_eq!(rep.groups[0].fractional_stubs.len(), 1);
    assert_eq!(rep.groups[0].fractional_stubs[0].note_id, "s1");
    assert_eq!(rep.groups[0].fractional_stubs[0].level, 2);
}

#[test]
fn clamps_slope_and_flattens_concave_contours() {
    let steep = vec![
        make_note("t0", 0, NoteValue::Eighth, 0.0, -6),
        make_note("t1", 8, NoteValue::Eighth, 2.0, 6),
    ];
    let cfg = BeamSpecConfig::default();
    let rep = match plan_measure_beams(SupportedTimeSignature::FourFour, &steep, &cfg, None) {
        Ok(r) => r,
        Err(err) => fail_test(&err.message_zh()),
    };
    let g = &rep.groups[0];
    assert!(g.slope_clamped);
    assert!(g.clamped_slope.abs() <= cfg.max_slope + 1e-9);
    for stem in &g.stems {
        assert!(stem.stem_length_sp >= cfg.min_stem_length_sp - 1e-9);
        assert!(stem.stem_length_sp <= cfg.max_stem_length_sp + 1e-9);
    }

    let concave = vec![
        make_note("c0", 0, NoteValue::Eighth, 0.0, -4),
        make_note("c1", 8, NoteValue::Eighth, 2.0, 2),
        make_note("c2", 16, NoteValue::Eighth, 4.0, -2),
    ];
    let rep_c = match plan_measure_beams(SupportedTimeSignature::FourFour, &concave, &cfg, None) {
        Ok(r) => r,
        Err(err) => fail_test(&err.message_zh()),
    };
    assert!(rep_c.groups[0].flattened_concave);
    assert!(rep_c.groups[0].clamped_slope.abs() < 1e-9);
}

#[test]
fn splits_on_rest_and_respects_stem_max_clamp() {
    let mut rest_note = make_note("r1", 8, NoteValue::Eighth, 2.0, 0);
    rest_note.is_rest = true;
    let notes = vec![
        make_note("n0", 0, NoteValue::Eighth, 0.0, -1),
        rest_note,
        make_note("n2", 16, NoteValue::Eighth, 4.0, -1),
        make_note("n3", 24, NoteValue::Eighth, 6.0, -1),
    ];
    let cfg = BeamSpecConfig::default();
    let rep = match plan_measure_beams(SupportedTimeSignature::FourFour, &notes, &cfg, None) {
        Ok(r) => r,
        Err(err) => fail_test(&err.message_zh()),
    };
    assert_eq!(rep.ungrouped_note_ids, vec!["n0"]);
    assert_eq!(rep.groups.len(), 1);
    assert_eq!(rep.groups[0].note_ids, vec!["n2", "n3"]);

    let extreme = vec![
        make_note("x0", 0, NoteValue::Eighth, 0.0, -20),
        make_note("x1", 8, NoteValue::Eighth, 2.0, 10),
    ];
    let rep_ext = match plan_measure_beams(SupportedTimeSignature::FourFour, &extreme, &cfg, None) {
        Ok(r) => r,
        Err(err) => fail_test(&err.message_zh()),
    };
    assert!(rep_ext.groups[0].stems.iter().any(|s| s.clamped_to_max));
}

#[test]
fn rejects_invalid_inputs_with_chinese_messages() {
    let err_ts = SupportedTimeSignature::from_ratio(11, 16);
    assert!(err_ts.is_err());
    if let Err(err) = err_ts {
        assert!(err.message_zh().contains("不支持的拍号"));
    }

    let cfg = BeamSpecConfig::default();
    let err_empty = plan_measure_beams(SupportedTimeSignature::FourFour, &[], &cfg, None);
    assert!(err_empty.is_err());
    if let Err(err) = err_empty {
        assert!(err.message_zh().contains("不能为空"));
    }

    let dup = vec![
        make_note("dup", 0, NoteValue::Eighth, 0.0, 0),
        make_note("dup", 8, NoteValue::Eighth, 2.0, 0),
    ];
    let err_dup = plan_measure_beams(SupportedTimeSignature::FourFour, &dup, &cfg, None);
    assert!(err_dup.is_err());
    if let Err(err) = err_dup {
        assert!(err.message_zh().contains("重复"));
    }

    let bad_custom = plan_measure_beams(
        SupportedTimeSignature::FourFour,
        &[make_note("n0", 0, NoteValue::Eighth, 0.0, 0)],
        &cfg,
        Some(&[3, 3]),
    );
    assert!(bad_custom.is_err());
    if let Err(err) = bad_custom {
        assert!(err.message_zh().contains("自定义连杠分组"));
    }
}

#[test]
fn checksum_is_deterministic() {
    let notes = vec![
        make_note("d0", 0, NoteValue::Sixteenth, 0.0, -2),
        make_note("d1", 4, NoteValue::Sixteenth, 1.5, -1),
        make_note("d2", 8, NoteValue::Eighth, 3.0, 0),
    ];
    let cfg = BeamSpecConfig::default();
    let r1 = match plan_measure_beams(SupportedTimeSignature::FourFour, &notes, &cfg, None) {
        Ok(r) => r,
        Err(err) => fail_test(&err.message_zh()),
    };
    let r2 = match plan_measure_beams(SupportedTimeSignature::FourFour, &notes, &cfg, None) {
        Ok(r) => r,
        Err(err) => fail_test(&err.message_zh()),
    };
    assert_eq!(r1.checksum_fnv1a64, r2.checksum_fnv1a64);
    assert_ne!(r1.checksum_fnv1a64, 0);
}
