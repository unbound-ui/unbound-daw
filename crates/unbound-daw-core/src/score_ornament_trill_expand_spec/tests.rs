use super::*;

fn sample_note(
    note_id: u64,
    start_tick: u64,
    duration_ticks: u64,
    midi_pitch: u8,
) -> ScoreNoteInput {
    ScoreNoteInput {
        note_id,
        start_tick,
        duration_ticks,
        midi_pitch,
        velocity: 100,
        channel: 0,
        previous_gap_ticks: None,
        ornament: None,
    }
}

#[test]
fn subdivide_duration_exact_preserves_total_and_balance() {
    let parts = subdivide_duration_exact(1000, 3);
    assert_eq!(parts, Ok(vec![334, 333, 333]));
    let sum: u64 = parts.as_ref().map_or(0, |v| v.iter().sum());
    assert_eq!(sum, 1000);
}

#[test]
fn subdivide_duration_rejects_short_duration_and_zero_count() {
    assert_eq!(
        subdivide_duration_exact(100, 0),
        Err(OrnamentError::InvalidCountLimit(0))
    );
    assert_eq!(
        subdivide_duration_exact(2, 4),
        Err(OrnamentError::DurationTooShort {
            available_ticks: 2,
            required_ticks: 4,
        })
    );
}

#[test]
fn trill_with_termination_conserves_duration_and_uses_diatonic_upper() {
    let config = OrnamentConfig::default();
    let mut note = sample_note(1, 960, 960, 64);
    note.ornament = Some(OrnamentKind::Trill {
        upper_semitone_shift: 0,
        start_on_upper: true,
        include_termination: true,
    });
    let (events, stolen) = match expand_note_ornament(&note, &config) {
        Ok(res) => res,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    assert_eq!(stolen, 0);
    assert_eq!(events.len(), 8);
    assert_eq!(events[0].midi_pitch, 65);
    assert_eq!(events[0].role, ExpandedNoteRole::UpperAuxiliary);
    assert_eq!(events[1].midi_pitch, 64);
    assert_eq!(events[6].midi_pitch, 62);
    assert_eq!(events[6].role, ExpandedNoteRole::Termination);
    assert_eq!(events[7].midi_pitch, 64);
    assert_eq!(events[7].role, ExpandedNoteRole::Termination);
    let total: u64 = events.iter().map(|e| e.duration_ticks).sum();
    assert_eq!(total, 960);
    for pair in events.windows(2) {
        assert_eq!(
            pair[0].start_tick + pair[0].duration_ticks,
            pair[1].start_tick
        );
    }
}

#[test]
fn upper_and_lower_mordent_preserve_timing_and_pitches() {
    let config = OrnamentConfig::default();
    let mut upper_note = sample_note(2, 0, 480, 60);
    upper_note.ornament = Some(OrnamentKind::UpperMordent {
        upper_semitone_shift: 0,
        inverted_double: false,
    });
    let (upper_events, _) = match expand_note_ornament(&upper_note, &config) {
        Ok(res) => res,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    assert_eq!(upper_events.len(), 3);
    assert_eq!(upper_events[0].midi_pitch, 60);
    assert_eq!(upper_events[1].midi_pitch, 62);
    assert_eq!(upper_events[2].midi_pitch, 60);
    assert_eq!(
        upper_events.iter().map(|e| e.duration_ticks).sum::<u64>(),
        480
    );

    let mut lower_note = sample_note(3, 480, 480, 60);
    lower_note.ornament = Some(OrnamentKind::LowerMordent {
        lower_semitone_shift: 0,
        inverted_double: true,
    });
    let (lower_events, _) = match expand_note_ornament(&lower_note, &config) {
        Ok(res) => res,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    assert_eq!(lower_events.len(), 5);
    assert_eq!(lower_events[1].midi_pitch, 59);
    assert_eq!(lower_events[3].midi_pitch, 59);
    assert_eq!(lower_events[4].role, ExpandedNoteRole::Principal);
    assert_eq!(
        lower_events.iter().map(|e| e.duration_ticks).sum::<u64>(),
        480
    );
}

#[test]
fn turn_standard_inverted_and_delayed_cover_full_span() {
    let config = OrnamentConfig::default();
    let mut std_turn = sample_note(4, 0, 960, 67);
    std_turn.ornament = Some(OrnamentKind::Turn {
        inverted: false,
        delayed_after_beat: false,
        upper_shift: 0,
        lower_shift: 0,
    });
    let (std_events, _) = match expand_note_ornament(&std_turn, &config) {
        Ok(res) => res,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    assert_eq!(std_events.len(), 4);
    assert_eq!(
        std_events.iter().map(|e| e.midi_pitch).collect::<Vec<_>>(),
        vec![69, 67, 65, 67]
    );
    assert_eq!(
        std_events.iter().map(|e| e.duration_ticks).sum::<u64>(),
        960
    );

    let mut delayed_turn = sample_note(5, 960, 960, 67);
    delayed_turn.ornament = Some(OrnamentKind::Turn {
        inverted: true,
        delayed_after_beat: true,
        upper_shift: 0,
        lower_shift: 0,
    });
    let (delayed_events, _) = match expand_note_ornament(&delayed_turn, &config) {
        Ok(res) => res,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    assert_eq!(delayed_events.len(), 5);
    assert_eq!(
        delayed_events
            .iter()
            .map(|e| e.midi_pitch)
            .collect::<Vec<_>>(),
        vec![67, 65, 67, 69, 67]
    );
    assert_eq!(
        delayed_events.iter().map(|e| e.duration_ticks).sum::<u64>(),
        960
    );
}

#[test]
fn appoggiatura_steals_expected_ratio_from_principal() {
    let config = OrnamentConfig::default();
    let mut note = sample_note(6, 0, 960, 72);
    note.ornament = Some(OrnamentKind::Appoggiatura {
        grace_pitches: vec![74],
        steal_ratio_permille: 500,
    });
    let (events, stolen) = match expand_note_ornament(&note, &config) {
        Ok(res) => res,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    assert_eq!(stolen, 0);
    assert_eq!(events.len(), 2);
    assert_eq!(events[0].duration_ticks, 480);
    assert_eq!(events[0].role, ExpandedNoteRole::Grace);
    assert_eq!(events[1].duration_ticks, 480);
    assert_eq!(events[1].midi_pitch, 72);
}

#[test]
fn acciaccatura_pre_beat_steals_from_previous_gap() {
    let config = OrnamentConfig::default();
    let mut note = sample_note(7, 200, 480, 64);
    note.previous_gap_ticks = Some(100);
    note.ornament = Some(OrnamentKind::Acciaccatura {
        grace_pitches: vec![66, 65],
        on_beat: false,
        steal_from_previous: true,
    });
    let (events, stolen) = match expand_note_ornament(&note, &config) {
        Ok(res) => res,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    assert_eq!(stolen, 80);
    assert_eq!(events.len(), 3);
    assert_eq!(events[0].start_tick, 120);
    assert_eq!(events[0].duration_ticks, 40);
    assert_eq!(events[1].start_tick, 160);
    assert_eq!(events[1].duration_ticks, 40);
    assert_eq!(events[2].start_tick, 200);
    assert_eq!(events[2].duration_ticks, 480);
}

#[test]
fn custom_scale_and_duplicate_id_validation() {
    let mut custom = BTreeSet::new();
    custom.insert(0);
    custom.insert(3);
    custom.insert(5);
    custom.insert(7);
    custom.insert(10);
    let config = OrnamentConfig {
        scale_mode: ScaleMode::Custom,
        custom_scale_pcs: custom,
        ..OrnamentConfig::default()
    };
    let mut note = sample_note(10, 0, 480, 60);
    note.ornament = Some(OrnamentKind::UpperMordent {
        upper_semitone_shift: 0,
        inverted_double: false,
    });
    let result = match expand_score_ornaments(&[note.clone()], &config) {
        Ok(res) => res,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    assert_eq!(result.events[1].midi_pitch, 63);
    assert_eq!(result.summary.ornamented_note_count, 1);
    assert_eq!(result.summary.total_source_ticks, 480);
    assert_eq!(result.summary.total_expanded_ticks, 480);

    let dup = expand_score_ornaments(&[note.clone(), note], &config);
    assert_eq!(dup, Err(OrnamentError::DuplicateNoteId(10)));
}

#[test]
fn error_messages_are_chinese_and_non_empty() {
    let errs = [
        OrnamentError::InvalidPpq(0),
        OrnamentError::InvalidDuration {
            note_id: 1,
            duration_ticks: 0,
        },
        OrnamentError::InvalidPitch { midi_pitch: 128 },
        OrnamentError::EmptyGraceSequence,
        OrnamentError::EmptyScaleIntervals,
    ];
    for err in errs {
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(
            msg.chars()
                .any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch))
        );
    }
}
