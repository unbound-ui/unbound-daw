use super::*;

#[test]
fn clef_anchors_and_middle_lines_match_standard_notation() {
    let c4_step = WrittenPitch::new(DiatonicLetter::C, 0, 4).diatonic_step();
    assert_eq!(c4_step, 28);
    assert_eq!(ClefKind::Treble.middle_line_midi(), 71);
    assert_eq!(ClefKind::Bass.middle_line_midi(), 50);
    assert_eq!(ClefKind::Alto.middle_line_midi(), 60);
    assert_eq!(ClefKind::Tenor.middle_line_midi(), 57);
    assert_eq!(ClefKind::Alto.staff_position(c4_step), 4);
    assert_eq!(ClefKind::Tenor.staff_position(c4_step), 6);
    assert_eq!(ClefKind::Treble.staff_position(c4_step), -2);
    assert_eq!(ClefKind::Treble.ledger_line_count(c4_step), 1);
    assert_eq!(ClefKind::Bass.staff_position(c4_step), 10);
    assert_eq!(ClefKind::Bass.ledger_line_count(c4_step), 1);
}

#[test]
fn transposing_instruments_convert_with_exact_enharmonic_spelling() {
    let policy = ValidationPolicy::default();
    let c4 = WrittenPitch::new(DiatonicLetter::C, 0, 4);

    let bb_m2 = transpose_written_to_concert(c4, TransposingKey::BbMajorSecond, &policy);
    assert_eq!(bb_m2, Ok(WrittenPitch::new(DiatonicLetter::B, -1, 3)));

    let bb_m9 = transpose_written_to_concert(c4, TransposingKey::BbMajorNinth, &policy);
    assert_eq!(bb_m9, Ok(WrittenPitch::new(DiatonicLetter::B, -1, 2)));

    let eb_m6 = transpose_written_to_concert(c4, TransposingKey::EbMajorSixth, &policy);
    assert_eq!(eb_m6, Ok(WrittenPitch::new(DiatonicLetter::E, -1, 3)));

    let eb_up = transpose_written_to_concert(c4, TransposingKey::EbMinorThirdUp, &policy);
    assert_eq!(eb_up, Ok(WrittenPitch::new(DiatonicLetter::E, -1, 4)));

    let f_p5 = transpose_written_to_concert(c4, TransposingKey::FPerfectFifth, &policy);
    assert_eq!(f_p5, Ok(WrittenPitch::new(DiatonicLetter::F, 0, 3)));
}

#[test]
fn round_trip_preserves_pitch_across_all_keys() {
    let policy = ValidationPolicy::default();
    let f_sharp_4 = WrittenPitch::new(DiatonicLetter::F, 1, 4);
    for key in TransposingKey::all() {
        let pair = verify_round_trip(f_sharp_4, key, &policy);
        assert!(pair.is_ok(), "key={} failed", key.code());
        if let Ok((_, round_trip)) = pair {
            assert_eq!(round_trip, f_sharp_4);
        }
    }
}

#[test]
fn written_to_concert_validates_profile_and_range() {
    let policy = ValidationPolicy::default();
    let profiles = default_instrument_profiles();
    let req = ConversionRequest {
        instrument_id: String::from("horn_f"),
        clef: ClefKind::Treble,
        key: TransposingKey::FPerfectFifth,
        written: WrittenPitch::new(DiatonicLetter::G, 0, 4),
    };
    let result = written_to_concert(&req, &policy, &profiles);
    assert!(result.is_ok());
    if let Ok(converted) = result {
        assert_eq!(converted.written_midi, 67);
        assert_eq!(converted.concert_midi, 60);
        assert_eq!(converted.concert.display_name(), "C4");
        assert!(converted.in_instrument_range);
    }

    let mismatch = ConversionRequest {
        instrument_id: String::from("viola_alto"),
        clef: ClefKind::Treble,
        key: TransposingKey::ConcertC,
        written: WrittenPitch::new(DiatonicLetter::C, 0, 4),
    };
    let err = written_to_concert(&mismatch, &policy, &profiles);
    assert!(matches!(err, Err(SpecError::ClefMismatch { .. })));
    if let Err(e) = err {
        let msg = format!("{}", e);
        assert!(msg.contains("谱号不匹配"));
    }
}

#[test]
fn batch_conversion_aggregates_counts_and_bounds() {
    let policy = ValidationPolicy::default();
    let profiles = default_instrument_profiles();
    let requests = vec![
        ConversionRequest {
            instrument_id: String::from("clarinet_bb"),
            clef: ClefKind::Treble,
            key: TransposingKey::BbMajorSecond,
            written: WrittenPitch::new(DiatonicLetter::D, 0, 5),
        },
        ConversionRequest {
            instrument_id: String::from("alto_sax_eb"),
            clef: ClefKind::Treble,
            key: TransposingKey::EbMajorSixth,
            written: WrittenPitch::new(DiatonicLetter::A, 0, 4),
        },
        ConversionRequest {
            instrument_id: String::from("cello_bass"),
            clef: ClefKind::Bass,
            key: TransposingKey::ConcertC,
            written: WrittenPitch::new(DiatonicLetter::G, 0, 3),
        },
    ];
    let report = convert_batch(&requests, &policy, &profiles);
    assert!(report.is_ok());
    if let Ok(batch) = report {
        assert_eq!(batch.results.len(), 3);
        assert_eq!(batch.min_concert_midi, 55);
        assert_eq!(batch.max_concert_midi, 72);
        assert_eq!(batch.clef_counts.get(&ClefKind::Treble), Some(&2));
        assert_eq!(batch.clef_counts.get(&ClefKind::Bass), Some(&1));
    }
}

#[test]
fn suggest_clef_picks_minimum_ledger_lines() {
    let allowed: BTreeSet<ClefKind> = ClefKind::all().into_iter().collect();
    let c4 = WrittenPitch::new(DiatonicLetter::C, 0, 4);
    assert_eq!(
        suggest_clef_for_pitch(c4.diatonic_step(), 60, &allowed),
        Ok(ClefKind::Alto)
    );
    let e2 = WrittenPitch::new(DiatonicLetter::E, 0, 2);
    assert_eq!(
        suggest_clef_for_pitch(e2.diatonic_step(), 40, &allowed),
        Ok(ClefKind::Bass)
    );
    let g5 = WrittenPitch::new(DiatonicLetter::G, 0, 5);
    assert_eq!(
        suggest_clef_for_pitch(g5.diatonic_step(), 79, &allowed),
        Ok(ClefKind::Treble)
    );
}
