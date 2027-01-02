use super::{
    Accidental, AccidentalDisplay, DiatonicStep, KeySignature, MeasureAccidentalTracker,
    NotationViewMode, NoteEventInput, SpelledPitch, TransposingInstrument, TranspositionError,
    TranspositionSyncSpec, concert_to_written, written_to_concert,
};

#[test]
fn test_key_signature_sync_for_three_instruments() {
    let f_major = match KeySignature::new(-1) {
        Ok(v) => v,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };

    let bb_sync = f_major.sync_written_key(TransposingInstrument::BbTrumpet);
    assert_eq!(bb_sync.written_key.fifths(), 1);
    assert!(!bb_sync.enharmonic_wrapped());

    let horn_sync = f_major.sync_written_key(TransposingInstrument::FHorn);
    assert_eq!(horn_sync.written_key.fifths(), 0);
    assert!(!horn_sync.enharmonic_wrapped());

    let sax_sync = f_major.sync_written_key(TransposingInstrument::EbAltoSax);
    assert_eq!(sax_sync.written_key.fifths(), 2);
    assert!(!sax_sync.enharmonic_wrapped());
}

#[test]
fn test_enharmonic_key_wrap_for_eb_alto_sax() {
    let b_major = match KeySignature::new(5) {
        Ok(v) => v,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    let sax_sync = b_major.sync_written_key(TransposingInstrument::EbAltoSax);
    assert_eq!(sax_sync.written_key.fifths(), -4);
    assert!(sax_sync.enharmonic_wrapped());
    assert_eq!(sax_sync.enharmonic_shift, 1);

    let concert_tonic = SpelledPitch::new(DiatonicStep::B, Accidental::Natural, 3);
    let written = concert_to_written(
        concert_tonic,
        TransposingInstrument::EbAltoSax,
        sax_sync.enharmonic_shift,
    );
    assert_eq!(
        written,
        Ok(SpelledPitch::new(DiatonicStep::A, Accidental::Flat, 4))
    );

    let roundtrip = written_to_concert(
        SpelledPitch::new(DiatonicStep::A, Accidental::Flat, 4),
        TransposingInstrument::EbAltoSax,
        sax_sync.enharmonic_shift,
    );
    assert_eq!(roundtrip, Ok(concert_tonic));
}

#[test]
fn test_bb_trumpet_f_horn_eb_sax_reference_pitches() {
    let concert_bb3 = SpelledPitch::new(DiatonicStep::B, Accidental::Flat, 3);
    assert_eq!(
        concert_to_written(concert_bb3, TransposingInstrument::BbTrumpet, 0),
        Ok(SpelledPitch::new(DiatonicStep::C, Accidental::Natural, 4))
    );

    let concert_f3 = SpelledPitch::new(DiatonicStep::F, Accidental::Natural, 3);
    assert_eq!(
        concert_to_written(concert_f3, TransposingInstrument::FHorn, 0),
        Ok(SpelledPitch::new(DiatonicStep::C, Accidental::Natural, 4))
    );

    let concert_eb3 = SpelledPitch::new(DiatonicStep::E, Accidental::Flat, 3);
    assert_eq!(
        concert_to_written(concert_eb3, TransposingInstrument::EbAltoSax, 0),
        Ok(SpelledPitch::new(DiatonicStep::C, Accidental::Natural, 4))
    );
}

#[test]
fn test_measure_accidental_sync_and_view_toggle() {
    let c_major = match KeySignature::new(0) {
        Ok(v) => v,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    let mut spec = TranspositionSyncSpec::new(TransposingInstrument::BbTrumpet, c_major);
    assert_eq!(spec.view_mode(), NotationViewMode::ConcertPitch);
    assert_eq!(spec.view_switch_count(), 0);

    let push1 = spec.push_note(NoteEventInput {
        event_id: 1,
        measure: 1,
        tick: 0,
        concert_pitch: SpelledPitch::new(DiatonicStep::F, Accidental::Sharp, 4),
        force_courtesy: false,
    });
    let push2 = spec.push_note(NoteEventInput {
        event_id: 2,
        measure: 1,
        tick: 480,
        concert_pitch: SpelledPitch::new(DiatonicStep::F, Accidental::Sharp, 4),
        force_courtesy: false,
    });
    let push3 = spec.push_note(NoteEventInput {
        event_id: 3,
        measure: 1,
        tick: 960,
        concert_pitch: SpelledPitch::new(DiatonicStep::F, Accidental::Natural, 4),
        force_courtesy: false,
    });
    assert!(push1.is_ok());
    assert!(push2.is_ok());
    assert!(push3.is_ok());

    spec.switch_view_mode(NotationViewMode::Transposed);
    spec.switch_view_mode(NotationViewMode::Transposed);
    assert_eq!(spec.view_mode(), NotationViewMode::Transposed);
    assert_eq!(spec.view_switch_count(), 1);

    let rec1 = spec.lookup_synced_record(1);
    let rec2 = spec.lookup_synced_record(2);
    let rec3 = spec.lookup_synced_record(3);
    assert!(rec1.is_ok());
    assert!(rec2.is_ok());
    assert!(rec3.is_ok());

    if let (Ok(r1), Ok(r2), Ok(r3)) = (rec1, rec2, rec3) {
        assert_eq!(
            r1.written_pitch,
            SpelledPitch::new(DiatonicStep::G, Accidental::Sharp, 4)
        );
        assert_eq!(
            r1.concert_display,
            AccidentalDisplay::Explicit(Accidental::Sharp)
        );
        assert_eq!(
            r1.written_display,
            AccidentalDisplay::Explicit(Accidental::Sharp)
        );
        assert_eq!(r2.concert_display, AccidentalDisplay::Implicit);
        assert_eq!(r2.written_display, AccidentalDisplay::Implicit);
        assert_eq!(
            r3.written_pitch,
            SpelledPitch::new(DiatonicStep::G, Accidental::Natural, 4)
        );
        assert_eq!(
            r3.concert_display,
            AccidentalDisplay::Explicit(Accidental::Natural)
        );
        assert_eq!(
            r3.written_display,
            AccidentalDisplay::Explicit(Accidental::Natural)
        );
    }

    assert_eq!(spec.validate_bidirectional_parity(), Ok(3));
}

#[test]
fn test_key_change_and_courtesy_accidental() {
    let c_major = match KeySignature::new(0) {
        Ok(v) => v,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    let eb_major = match KeySignature::new(-3) {
        Ok(v) => v,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    let mut spec = TranspositionSyncSpec::new(TransposingInstrument::EbAltoSax, c_major);
    spec.set_measure_concert_key(2, eb_major);

    let p1 = spec.push_note(NoteEventInput {
        event_id: 10,
        measure: 1,
        tick: 0,
        concert_pitch: SpelledPitch::new(DiatonicStep::C, Accidental::Natural, 4),
        force_courtesy: false,
    });
    let p2 = spec.push_note(NoteEventInput {
        event_id: 11,
        measure: 2,
        tick: 0,
        concert_pitch: SpelledPitch::new(DiatonicStep::E, Accidental::Flat, 4),
        force_courtesy: true,
    });
    assert!(p1.is_ok());
    assert!(p2.is_ok());

    let snaps = spec.sync_all_measures();
    assert!(snaps.is_ok());
    if let Ok(list) = snaps {
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].key_sync.written_key.fifths(), 3);
        assert_eq!(list[1].key_sync.written_key.fifths(), 0);
        assert_eq!(
            list[1].records[0].written_display,
            AccidentalDisplay::Courtesy(Accidental::Natural)
        );
    }
}

#[test]
fn test_tracker_reset_and_chinese_error_messages() {
    let c_major = match KeySignature::new(0) {
        Ok(v) => v,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    let d_major = match KeySignature::new(2) {
        Ok(v) => v,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    let mut tracker = MeasureAccidentalTracker::new(c_major);
    let f_sharp = SpelledPitch::new(DiatonicStep::F, Accidental::Sharp, 4);
    assert_eq!(
        tracker.resolve(f_sharp, false),
        AccidentalDisplay::Explicit(Accidental::Sharp)
    );
    tracker.reset_for_key(d_major);
    assert_eq!(tracker.resolve(f_sharp, false), AccidentalDisplay::Implicit);

    let err_fifths = KeySignature::new(9);
    assert_eq!(err_fifths, Err(TranspositionError::InvalidFifths(9)));
    if let Err(e) = err_fifths {
        assert!(e.to_string().contains("调号五度圈索引"));
    }

    let err_alter = Accidental::from_alter(3);
    assert_eq!(err_alter, Err(TranspositionError::InvalidAlter(3)));
    if let Err(e) = err_alter {
        assert!(e.to_string().contains("临时记号半音偏移"));
    }

    let mut spec = TranspositionSyncSpec::new(TransposingInstrument::FHorn, c_major);
    let ok = spec.push_note(NoteEventInput {
        event_id: 1,
        measure: 2,
        tick: 0,
        concert_pitch: SpelledPitch::new(DiatonicStep::G, Accidental::Natural, 4),
        force_courtesy: false,
    });
    assert!(ok.is_ok());
    let dup = spec.push_note(NoteEventInput {
        event_id: 1,
        measure: 2,
        tick: 120,
        concert_pitch: SpelledPitch::new(DiatonicStep::A, Accidental::Natural, 4),
        force_courtesy: false,
    });
    assert_eq!(dup, Err(TranspositionError::DuplicateEventId(1)));
    let reg = spec.push_note(NoteEventInput {
        event_id: 2,
        measure: 1,
        tick: 0,
        concert_pitch: SpelledPitch::new(DiatonicStep::C, Accidental::Natural, 4),
        force_courtesy: false,
    });
    assert_eq!(
        reg,
        Err(TranspositionError::MeasureOrderRegression {
            previous: 2,
            current: 1
        })
    );
}
