use super::{
    ClefChangeEvent, ClefKind, ClefMap, OttavaClefError, OttavaKind, OttavaLedger, OttavaSpan,
    OttavaValidationConfig, ScorePosition, SpelledPitch, TransposingInstrument,
};

#[test]
fn ottava_offsets_and_symbols_match_spec() {
    assert_eq!(OttavaKind::OttavaAlta8va.semitone_offset(), 12);
    assert_eq!(OttavaKind::OttavaBassa8vb.semitone_offset(), -12);
    assert_eq!(OttavaKind::QuindicesimaAlta15ma.semitone_offset(), 24);
    assert_eq!(OttavaKind::QuindicesimaBassa15mb.semitone_offset(), -24);
    assert_eq!(OttavaKind::OttavaAlta8va.diatonic_offset(), 7);
    assert_eq!(OttavaKind::OttavaBassa8vb.diatonic_offset(), -7);
    assert_eq!(OttavaKind::QuindicesimaAlta15ma.diatonic_offset(), 14);
    assert_eq!(OttavaKind::QuindicesimaBassa15mb.diatonic_offset(), -14);
    assert_eq!(OttavaKind::OttavaAlta8va.symbol(), "8va");
    assert_eq!(OttavaKind::OttavaBassa8vb.symbol(), "8vb");
    assert_eq!(OttavaKind::QuindicesimaAlta15ma.symbol(), "15ma");
    assert_eq!(OttavaKind::QuindicesimaBassa15mb.symbol(), "15mb");
    assert!(OttavaKind::OttavaAlta8va.is_above_staff());
    assert!(OttavaKind::QuindicesimaAlta15ma.is_above_staff());
    assert!(!OttavaKind::OttavaBassa8vb.is_above_staff());
    assert!(!OttavaKind::QuindicesimaBassa15mb.is_above_staff());
}

#[test]
fn cross_measure_dashed_bracket_segments_split_properly() {
    let config = OttavaValidationConfig::default();
    let span = OttavaSpan {
        id: 1,
        voice_id: 0,
        kind: OttavaKind::OttavaAlta8va,
        start: ScorePosition::new(2, 480),
        end: ScorePosition::new(4, 960),
        has_end_hook: true,
    };
    assert!(span.is_cross_measure());
    assert_eq!(span.spanned_measure_count(), 3);
    let segments = match span.dashed_bracket_segments(config) {
        Ok(segs) => segs,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    assert_eq!(segments.len(), 3);
    assert_eq!(segments[0].measure, 2);
    assert_eq!(segments[0].start_tick, 480);
    assert_eq!(segments[0].end_tick, 1920);
    assert!(segments[0].draw_label);
    assert!(!segments[0].draw_end_hook);
    assert_eq!(segments[1].measure, 3);
    assert_eq!(segments[1].start_tick, 0);
    assert_eq!(segments[1].end_tick, 1920);
    assert!(!segments[1].draw_label);
    assert!(!segments[1].draw_end_hook);
    assert_eq!(segments[2].measure, 4);
    assert_eq!(segments[2].start_tick, 0);
    assert_eq!(segments[2].end_tick, 960);
    assert!(!segments[2].draw_label);
    assert!(segments[2].draw_end_hook);
    assert_eq!(segments[0].ottava_id, 1);
    assert_eq!(segments[0].kind, OttavaKind::OttavaAlta8va);
    assert!(segments[0].is_first_segment);
    assert!(!segments[0].is_last_segment);
    assert!(!segments[2].is_first_segment);
    assert!(segments[2].is_last_segment);
}

#[test]
fn single_measure_and_measure_boundary_end_validation() {
    let config = OttavaValidationConfig::default();
    let span = OttavaSpan {
        id: 2,
        voice_id: 0,
        kind: OttavaKind::OttavaBassa8vb,
        start: ScorePosition::new(1, 0),
        end: ScorePosition::new(2, 0),
        has_end_hook: false,
    };
    assert!(!span.is_cross_measure());
    assert_eq!(span.spanned_measure_count(), 1);
    assert!(span.validate(config).is_ok());

    let empty = OttavaSpan {
        id: 3,
        voice_id: 0,
        kind: OttavaKind::OttavaAlta8va,
        start: ScorePosition::new(3, 480),
        end: ScorePosition::new(3, 480),
        has_end_hook: true,
    };
    assert_eq!(empty.spanned_measure_count(), 0);
    assert_eq!(empty.validate(config), Err(OttavaClefError::EmptySpanRange));

    let too_long = OttavaSpan {
        id: 4,
        voice_id: 0,
        kind: OttavaKind::QuindicesimaAlta15ma,
        start: ScorePosition::new(1, 0),
        end: ScorePosition::new(40, 100),
        has_end_hook: true,
    };
    assert_eq!(
        too_long.validate(config),
        Err(OttavaClefError::SpanTooLong {
            measures: 40,
            max_measures: 32,
        })
    );

    let bad_measure = ScorePosition::new(0, 0);
    assert_eq!(
        bad_measure.validate(1920),
        Err(OttavaClefError::InvalidMeasureNumber { measure: 0 })
    );
    let bad_tick = ScorePosition::new(1, 1920);
    assert_eq!(
        bad_tick.validate(1920),
        Err(OttavaClefError::InvalidTickPosition {
            tick: 1920,
            ticks_per_measure: 1920,
        })
    );
    assert_eq!(ScorePosition::new(2, 240).to_absolute_tick(1920), Ok(2160));
    assert_eq!(
        ScorePosition::new(1, 0).validate(0),
        Err(OttavaClefError::InvalidTicksPerMeasure)
    );
}

#[test]
fn ottava_ledger_rejects_overlap_and_duplicate_id_and_hashes_deterministically() {
    let config = OttavaValidationConfig::default();
    let mut ledger = OttavaLedger::new(config);
    let s1 = OttavaSpan {
        id: 10,
        voice_id: 1,
        kind: OttavaKind::OttavaAlta8va,
        start: ScorePosition::new(1, 0),
        end: ScorePosition::new(3, 0),
        has_end_hook: true,
    };
    let s2 = OttavaSpan {
        id: 11,
        voice_id: 1,
        kind: OttavaKind::OttavaBassa8vb,
        start: ScorePosition::new(2, 480),
        end: ScorePosition::new(4, 0),
        has_end_hook: true,
    };
    let s3 = OttavaSpan {
        id: 12,
        voice_id: 2,
        kind: OttavaKind::QuindicesimaBassa15mb,
        start: ScorePosition::new(2, 0),
        end: ScorePosition::new(4, 0),
        has_end_hook: true,
    };
    assert!(ledger.insert(s1.clone()).is_ok());
    assert_eq!(
        ledger.insert(s1),
        Err(OttavaClefError::DuplicateOttavaId { id: 10 })
    );
    assert_eq!(
        ledger.insert(s2),
        Err(OttavaClefError::OverlappingOttava {
            voice_id: 1,
            first_id: 10,
            second_id: 11,
        })
    );
    assert!(ledger.insert(s3).is_ok());
    assert!(ledger.active_at(1, ScorePosition::new(2, 0)).is_some());
    assert!(ledger.active_at(1, ScorePosition::new(3, 0)).is_none());
    assert_eq!(ledger.spans_for_voice(1).len(), 1);
    assert_eq!(ledger.spans_for_voice(99).len(), 0);
    let digest_a = ledger.digest_fnv1a64();
    let digest_b = ledger.digest_fnv1a64();
    assert_eq!(digest_a, digest_b);
    assert_ne!(digest_a, 0);
}

#[test]
fn clef_staff_positions_ledger_lines_and_recommendations() {
    assert_eq!(ClefKind::Treble.name(), "高音谱号");
    assert_eq!(ClefKind::Alto.name(), "中音谱号");
    assert_eq!(ClefKind::Bass.name(), "低音谱号");
    assert_eq!(ClefKind::Treble.reference_diatonic(), 32);
    assert_eq!(ClefKind::Treble.reference_staff_position(), 2);
    assert_eq!(ClefKind::Alto.reference_diatonic(), 28);
    assert_eq!(ClefKind::Alto.reference_staff_position(), 4);
    assert_eq!(ClefKind::Bass.reference_diatonic(), 24);
    assert_eq!(ClefKind::Bass.reference_staff_position(), 6);
    assert_eq!(ClefKind::Treble.offset_from_treble(), 0);
    assert_eq!(ClefKind::Alto.offset_from_treble(), -6);
    assert_eq!(ClefKind::Bass.offset_from_treble(), -12);

    assert_eq!(ClefKind::Treble.diatonic_to_staff_position(28), -2);
    assert_eq!(ClefKind::Alto.diatonic_to_staff_position(28), 4);
    assert_eq!(ClefKind::Bass.diatonic_to_staff_position(28), 10);
    assert_eq!(ClefKind::Treble.staff_position_to_diatonic(-2), 28);
    assert_eq!(ClefKind::Bass.staff_position_to_diatonic(10), 28);
    assert_eq!(ClefKind::Treble.ledger_line_count(28), 1);
    assert_eq!(ClefKind::Treble.ledger_line_count(34), 0);
    assert_eq!(ClefKind::Bass.ledger_line_count(28), 1);

    assert_eq!(
        ClefKind::recommend_for_average_diatonic(36),
        ClefKind::Treble
    );
    assert_eq!(ClefKind::recommend_for_average_diatonic(28), ClefKind::Alto);
    assert_eq!(ClefKind::recommend_for_average_diatonic(20), ClefKind::Bass);
}

#[test]
fn clef_map_handles_changes_and_ottava_resolution() {
    assert!(matches!(
        ClefMap::new(ClefKind::Treble, 0),
        Err(OttavaClefError::InvalidTicksPerMeasure)
    ));
    let mut map = match ClefMap::new(ClefKind::Treble, 1920) {
        Ok(m) => m,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    assert_eq!(
        map.insert_change(ClefChangeEvent {
            position: ScorePosition::new(1, 0),
            clef: ClefKind::Bass,
        }),
        Err(OttavaClefError::InvalidClefChangePosition)
    );
    assert!(
        map.insert_change(ClefChangeEvent {
            position: ScorePosition::new(3, 0),
            clef: ClefKind::Bass,
        })
        .is_ok()
    );
    assert_eq!(map.change_count(), 2);
    assert_eq!(map.clef_at(ScorePosition::new(2, 960)), ClefKind::Treble);
    assert_eq!(map.clef_at(ScorePosition::new(3, 0)), ClefKind::Bass);
    assert_eq!(
        map.resolve_written_staff_position(
            ScorePosition::new(2, 0),
            41,
            Some(OttavaKind::OttavaAlta8va)
        ),
        4
    );
    assert_eq!(
        map.resolve_written_staff_position(ScorePosition::new(3, 0), 22, None),
        4
    );
}

#[test]
fn transposing_instrument_round_trips_and_error_messages_are_chinese() {
    let written_c4 = match SpelledPitch::new(0, 0, 4) {
        Ok(p) => p,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    let clarinet = TransposingInstrument::ClarinetBb;
    let concert_bb3 = match clarinet.written_to_concert_pitch(written_c4) {
        Ok(p) => p,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    assert_eq!(concert_bb3.diatonic_letter, 6);
    assert_eq!(concert_bb3.accidental, -1);
    assert_eq!(concert_bb3.octave, 3);
    assert_eq!(concert_bb3.to_midi(), Ok(58));
    assert_eq!(
        clarinet.concert_to_written_pitch(concert_bb3),
        Ok(written_c4)
    );

    assert_eq!(
        TransposingInstrument::AltoSaxEb.written_to_concert_midi(60),
        Ok(51)
    );
    assert_eq!(
        TransposingInstrument::FrenchHornF.concert_to_written_midi(53),
        Ok(60)
    );
    assert_eq!(
        TransposingInstrument::ClarinetA.written_to_concert_midi(60),
        Ok(57)
    );
    assert_eq!(
        TransposingInstrument::PiccoloC.written_to_concert_midi(60),
        Ok(72)
    );
    assert_eq!(
        TransposingInstrument::DoubleBassC.written_to_concert_midi(60),
        Ok(48)
    );
    assert_eq!(
        TransposingInstrument::ConcertC.resolve_sounding_midi(60, Some(OttavaKind::OttavaAlta8va)),
        Ok(72)
    );
    assert_eq!(
        TransposingInstrument::ConcertC.resolve_written_midi(72, Some(OttavaKind::OttavaAlta8va)),
        Ok(60)
    );
    assert_eq!(
        TransposingInstrument::TrumpetBb.resolve_sounding_midi(62, None),
        Ok(60)
    );
    assert_eq!(
        TransposingInstrument::TrumpetBb.resolve_written_midi(60, None),
        Ok(62)
    );

    assert_eq!(
        OttavaKind::QuindicesimaAlta15ma.apply_to_written_midi(120),
        Err(OttavaClefError::MidiPitchOutOfRange { midi: 144 })
    );
    assert_eq!(
        OttavaKind::QuindicesimaBassa15mb.remove_from_sounding_midi(120),
        Err(OttavaClefError::MidiPitchOutOfRange { midi: 144 })
    );
    assert_eq!(
        SpelledPitch::new(7, 0, 4),
        Err(OttavaClefError::InvalidDiatonicLetter { letter: 7 })
    );
    assert_eq!(
        SpelledPitch::new(0, 3, 4),
        Err(OttavaClefError::InvalidAccidental { accidental: 3 })
    );
    assert_eq!(
        TransposingInstrument::Custom {
            semitones: 50,
            diatonic_steps: 2,
        }
        .interval(),
        Err(OttavaClefError::InvalidTransposition {
            semitones: 50,
            diatonic_steps: 2,
        })
    );
    assert_eq!(
        SpelledPitch::from_diatonic_and_midi(28, 65),
        Err(OttavaClefError::InvalidAccidental { accidental: 5 })
    );

    let err_samples = [
        OttavaClefError::EmptySpanRange,
        OttavaClefError::InvalidMeasureNumber { measure: 0 },
        OttavaClefError::InvalidTickPosition {
            tick: 100,
            ticks_per_measure: 96,
        },
        OttavaClefError::InvalidTicksPerMeasure,
        OttavaClefError::SpanTooLong {
            measures: 40,
            max_measures: 32,
        },
        OttavaClefError::OverlappingOttava {
            voice_id: 1,
            first_id: 2,
            second_id: 3,
        },
        OttavaClefError::DuplicateOttavaId { id: 1 },
        OttavaClefError::InvalidClefChangePosition,
        OttavaClefError::MidiPitchOutOfRange { midi: 200 },
        OttavaClefError::InvalidDiatonicLetter { letter: 8 },
        OttavaClefError::InvalidAccidental { accidental: 3 },
        OttavaClefError::InvalidTransposition {
            semitones: 50,
            diatonic_steps: 25,
        },
    ];
    for err in err_samples {
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(
            msg.chars()
                .any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch))
        );
    }
}
