use std::collections::{BTreeMap, BTreeSet};

use super::{
    CapoConfig, ChordNoteInput, FingeringSolver, InstrumentKind, NoteEventInput, PlayTechnique,
    SolverConfig, TablatureError, TuningPresetKind, TuningSpec, audit_score,
    compute_score_checksum, render_ascii_tablature,
};

#[test]
fn tuning_presets_and_validation() {
    let presets = [
        TuningPresetKind::StandardGuitar,
        TuningPresetKind::DropD,
        TuningPresetKind::DropC,
        TuningPresetKind::OpenG,
        TuningPresetKind::OpenD,
        TuningPresetKind::Dadgad,
        TuningPresetKind::HalfStepDown,
        TuningPresetKind::WholeStepDown,
        TuningPresetKind::Standard7String,
        TuningPresetKind::DropA7,
        TuningPresetKind::Standard8String,
        TuningPresetKind::StandardBass4,
        TuningPresetKind::DropDBass4,
        TuningPresetKind::StandardBass5,
        TuningPresetKind::StandardBass6,
        TuningPresetKind::Custom,
    ];
    for p in presets {
        let spec = TuningSpec::from_preset(p);
        assert!(spec.validate().is_ok());
        assert!(spec.midi_range().is_ok());
    }

    let std_guitar = TuningSpec::from_preset(TuningPresetKind::StandardGuitar);
    assert_eq!(std_guitar.instrument, InstrumentKind::Guitar6);
    assert_eq!(std_guitar.string_count(), 6);
    let shifted = std_guitar.apply_semitone_shift(-2);
    assert!(shifted.is_ok());
    if let Ok(s) = shifted {
        assert_eq!(s.open_pitches, vec![38, 43, 48, 53, 57, 62]);
    }
    let drop_d = std_guitar.with_string_offset(0, -2);
    assert!(drop_d.is_ok());
    if let Ok(s) = drop_d {
        assert_eq!(s.open_pitches[0], 38);
    }

    let empty = TuningSpec::custom("empty", "空", vec![], 24);
    assert_eq!(empty, Err(TablatureError::EmptyTuning));
    if let Err(err) = empty {
        assert!(err.to_string().contains("调弦"));
    }

    let too_many = TuningSpec::custom("many", "多弦", vec![40; 13], 24);
    assert_eq!(
        too_many,
        Err(TablatureError::InvalidStringCount { count: 13 })
    );
}

#[test]
fn capo_modes_roundtrip_and_errors() {
    let tuning = TuningSpec::from_preset(TuningPresetKind::StandardGuitar);

    let full = CapoConfig::full(2);
    assert!(full.validate(&tuning).is_ok());
    assert_eq!(full.sounding_open_pitch(&tuning, 0), Ok(42));
    assert_eq!(full.abs_to_rel_fret(0, 5), Ok(3));
    assert_eq!(full.rel_to_abs_fret(&tuning, 0, 3), Ok(5));
    assert_eq!(full.transpose_to_sounding(&tuning, 0, 3), Ok(45));
    assert_eq!(
        full.abs_to_rel_fret(0, 1),
        Err(TablatureError::FretBelowCapo {
            string_index: 0,
            abs_fret: 1,
            capo_fret: 2
        })
    );

    let mut covered = BTreeSet::new();
    covered.insert(1);
    covered.insert(2);
    covered.insert(3);
    let partial = CapoConfig::partial(2, covered);
    assert!(partial.validate(&tuning).is_ok());
    assert_eq!(partial.capo_fret_for_string(0), 0);
    assert_eq!(partial.capo_fret_for_string(1), 2);
    assert_eq!(partial.capo_fret_for_string(5), 0);

    let mut uncapoed = BTreeSet::new();
    uncapoed.insert(0);
    let drop_capo = CapoConfig::drop_capo(2, uncapoed);
    assert!(drop_capo.validate(&tuning).is_ok());
    assert_eq!(drop_capo.capo_fret_for_string(0), 0);
    assert_eq!(drop_capo.capo_fret_for_string(1), 2);

    let mut map = BTreeMap::new();
    map.insert(0, 3);
    map.insert(5, 1);
    let per_str = CapoConfig::per_string(map);
    assert!(per_str.validate(&tuning).is_ok());
    assert_eq!(per_str.capo_fret_for_string(0), 3);
    assert_eq!(per_str.capo_fret_for_string(5), 1);

    let bad_capo = CapoConfig::full(24);
    assert_eq!(
        bad_capo.validate(&tuning),
        Err(TablatureError::InvalidCapo {
            capo_fret: 24,
            max_frets: 24
        })
    );
}

#[test]
fn solve_melodic_phrase_and_audit() {
    let tuning = TuningSpec::from_preset(TuningPresetKind::StandardGuitar);
    let capo = CapoConfig::none();
    let cfg = SolverConfig::guitar_balanced();
    let events = vec![
        NoteEventInput::single(0, 480, 60),
        NoteEventInput::single(480, 480, 62),
        NoteEventInput::single(960, 480, 64),
        NoteEventInput::single(1440, 480, 65),
        NoteEventInput::single(1920, 480, 67),
    ];

    let solved = FingeringSolver::solve(&tuning, &capo, &events, &cfg);
    assert!(solved.is_ok());
    if let Ok(score) = solved {
        assert_eq!(score.events.len(), 5);
        assert!(score.max_span_used <= cfg.max_hand_span);
        let audit = audit_score(&score, cfg.max_hand_span);
        assert!(audit.is_valid);
        assert_eq!(audit.event_count, 5);
        assert_eq!(audit.note_count, 5);
        let ascii = render_ascii_tablature(&score, 4);
        assert!(ascii.contains("调弦:"));
        assert!(ascii.contains('|'));
        let cs1 = compute_score_checksum(&score);
        let cs2 = compute_score_checksum(&score);
        assert_eq!(cs1, cs2);
    }
}

#[test]
fn solve_chords_and_capo_recommendation() {
    let tuning = TuningSpec::from_preset(TuningPresetKind::StandardGuitar);
    let cfg = SolverConfig::guitar_balanced();
    let progression = vec![
        NoteEventInput::chord(0, 960, &[46, 53, 58, 62, 65]),
        NoteEventInput::chord(960, 960, &[44, 51, 56, 60, 63]),
        NoteEventInput::chord(1920, 960, &[41, 48, 53, 57, 60]),
    ];

    let recs = FingeringSolver::recommend_full_capo(&tuning, &progression, &cfg, 5);
    assert!(recs.is_ok());
    if let Ok(list) = recs {
        assert!(!list.is_empty());
        assert!(list[0].capo_fret <= 5);
        let best_capo = if list[0].capo_fret == 0 {
            CapoConfig::none()
        } else {
            CapoConfig::full(list[0].capo_fret)
        };
        let solved = FingeringSolver::solve(&tuning, &best_capo, &progression, &cfg);
        assert!(solved.is_ok());
        if let Ok(score) = solved {
            let audit = audit_score(&score, cfg.max_hand_span);
            assert!(audit.is_valid);
        }
    }
}

#[test]
fn preferred_string_locked_fret_and_remapping() {
    let tuning = TuningSpec::from_preset(TuningPresetKind::StandardGuitar);
    let drop_d = TuningSpec::from_preset(TuningPresetKind::DropD);
    let capo = CapoConfig::none();
    let cfg = SolverConfig::guitar_balanced();
    let events = vec![NoteEventInput {
        tick: 0,
        duration_ticks: 480,
        notes: vec![ChordNoteInput {
            midi_pitch: 64,
            technique: PlayTechnique::Vibrato,
            preferred_string: Some(4),
            locked_fret: Some(5),
        }],
    }];

    let solved = FingeringSolver::solve(&tuning, &capo, &events, &cfg);
    assert!(solved.is_ok());
    if let Ok(score) = solved {
        assert_eq!(score.events[0].notes[0].position.string_index, 4);
        assert_eq!(score.events[0].notes[0].position.abs_fret, 5);
        assert_eq!(score.events[0].notes[0].technique, PlayTechnique::Vibrato);

        let remapped = FingeringSolver::remap_score(&score, &drop_d, &capo, &cfg);
        assert!(remapped.is_ok());
        if let Ok(rm) = remapped {
            assert_eq!(rm.events[0].notes[0].position.midi_pitch, 64);
            assert!(audit_score(&rm, cfg.max_hand_span).is_valid);
        }
    }

    let bass = TuningSpec::from_preset(TuningPresetKind::StandardBass4);
    let bass_cfg = SolverConfig::bass_compact();
    let lead_cfg = SolverConfig::lead_upper_neck();
    let high_events = vec![NoteEventInput::single(0, 480, 76)];
    let oob = FingeringSolver::solve(&bass, &capo, &high_events, &bass_cfg);
    assert!(matches!(oob, Err(TablatureError::OutOfRangeNote { .. })));

    let lead_ok = FingeringSolver::solve(&tuning, &capo, &high_events, &lead_cfg);
    assert!(lead_ok.is_ok());
    if let Ok(s) = lead_ok {
        assert!(s.events[0].notes[0].position.abs_fret >= 5);
    }
}

#[test]
fn error_paths_are_simplified_chinese() {
    let tuning = TuningSpec::from_preset(TuningPresetKind::StandardGuitar);
    let capo = CapoConfig::none();
    let cfg = SolverConfig::guitar_balanced();

    let empty = FingeringSolver::solve(&tuning, &capo, &[], &cfg);
    assert!(matches!(empty, Err(TablatureError::EmptySequence)));

    let empty_notes = vec![NoteEventInput {
        tick: 120,
        duration_ticks: 240,
        notes: vec![],
    }];
    assert!(matches!(
        FingeringSolver::solve(&tuning, &capo, &empty_notes, &cfg),
        Err(TablatureError::EmptyNoteList { tick: 120 })
    ));

    let too_many_notes = vec![NoteEventInput::chord(0, 480, &[40, 45, 50, 55, 59, 64, 67])];
    assert!(matches!(
        FingeringSolver::solve(&tuning, &capo, &too_many_notes, &cfg),
        Err(TablatureError::UnplayableEvent { tick: 0, .. })
    ));
}
