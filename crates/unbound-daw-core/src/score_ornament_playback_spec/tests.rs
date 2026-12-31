use super::{
    AccidentalOverride, ExpandedNoteRole, GraceKind, GraceNoteEntry, GraceNoteSpec, GracePlacement,
    KeyMode, KeySignature, MordentKind, MordentSpec, OrnamentError, OrnamentPlaybackOptions,
    OrnamentSpec, OrnamentedNoteEvent, ScoreNoteInput, TrillAuxiliary, TrillSpec, TrillStyle,
    TurnKind, TurnSpec, expand_ornament_note, expand_ornament_sequence, resolve_diatonic_neighbor,
    validate_key_signature,
};

fn base_note(note_id: u64, start_tick: u64, duration_ticks: u64, pitch: u8) -> ScoreNoteInput {
    ScoreNoteInput {
        note_id,
        start_tick,
        duration_ticks,
        pitch,
        velocity: 100,
        channel: 0,
        prev_available_ticks: None,
    }
}

#[test]
fn diatonic_resolution_major_and_minor_keys() -> Result<(), OrnamentError> {
    let c_maj = KeySignature::c_major();
    assert_eq!(
        resolve_diatonic_neighbor(60, 1, &c_maj, AccidentalOverride::Diatonic)?,
        62
    );
    assert_eq!(
        resolve_diatonic_neighbor(64, 1, &c_maj, AccidentalOverride::Diatonic)?,
        65
    );
    assert_eq!(
        resolve_diatonic_neighbor(60, -1, &c_maj, AccidentalOverride::Diatonic)?,
        59
    );

    let g_maj = KeySignature::new(1, KeyMode::Major)?;
    assert_eq!(
        resolve_diatonic_neighbor(64, 1, &g_maj, AccidentalOverride::Diatonic)?,
        66
    );
    assert_eq!(
        resolve_diatonic_neighbor(64, 1, &g_maj, AccidentalOverride::Natural)?,
        65
    );

    let f_maj = KeySignature::new(-1, KeyMode::Major)?;
    assert_eq!(
        resolve_diatonic_neighbor(69, 1, &f_maj, AccidentalOverride::Diatonic)?,
        70
    );
    assert_eq!(
        resolve_diatonic_neighbor(69, 1, &f_maj, AccidentalOverride::Natural)?,
        71
    );

    let a_harm = KeySignature::new(0, KeyMode::HarmonicMinor)?;
    assert_eq!(
        resolve_diatonic_neighbor(69, -1, &a_harm, AccidentalOverride::Diatonic)?,
        68
    );

    let d_nat = KeySignature::new(-1, KeyMode::NaturalMinor)?;
    assert_eq!(
        resolve_diatonic_neighbor(62, -1, &d_nat, AccidentalOverride::Diatonic)?,
        60
    );

    Ok(())
}

#[test]
fn accidental_overrides_and_errors() {
    let c_maj = KeySignature::c_major();
    let sharp = resolve_diatonic_neighbor(60, 1, &c_maj, AccidentalOverride::Sharp);
    assert_eq!(sharp, Ok(63));

    let flat = resolve_diatonic_neighbor(64, 1, &c_maj, AccidentalOverride::Flat);
    assert_eq!(flat, Ok(64));

    let offset = resolve_diatonic_neighbor(60, 1, &c_maj, AccidentalOverride::SemitoneOffset(1));
    assert_eq!(offset, Ok(61));

    let bad_key = KeySignature {
        fifths: 9,
        mode: KeyMode::Major,
    };
    let err = validate_key_signature(&bad_key);
    assert!(matches!(
        err,
        Err(OrnamentError::InvalidKeySignature { fifths: 9 })
    ));
    if let Err(e) = err {
        assert!(e.to_string().contains("调号五度圈索引"));
    }

    let overflow = resolve_diatonic_neighbor(127, 1, &c_maj, AccidentalOverride::Diatonic);
    assert!(matches!(
        overflow,
        Err(OrnamentError::PitchOutOfRange { candidate: 129 })
    ));
}

#[test]
fn trill_modern_baroque_and_termination() -> Result<(), OrnamentError> {
    let note = base_note(1, 0, 960, 60);
    let options = OrnamentPlaybackOptions::default();

    let modern = expand_ornament_note(
        &note,
        &OrnamentSpec::Trill(TrillSpec {
            auxiliary: TrillAuxiliary::Upper,
            style: TrillStyle::ModernPrincipalStart,
            cycle_ticks: 120,
            accidental: AccidentalOverride::Diatonic,
            termination: false,
        }),
        &options,
    )?;
    assert_eq!(modern.emitted_duration_ticks, 960);
    assert_eq!(modern.notes.len(), 8);
    assert_eq!(modern.notes[0].pitch, 60);
    assert_eq!(modern.notes[0].role, ExpandedNoteRole::Principal);
    assert_eq!(modern.notes[1].pitch, 62);
    assert_eq!(modern.notes[1].role, ExpandedNoteRole::AuxiliaryUpper);

    let baroque = expand_ornament_note(
        &note,
        &OrnamentSpec::Trill(TrillSpec {
            auxiliary: TrillAuxiliary::Upper,
            style: TrillStyle::BaroqueAuxiliaryStart,
            cycle_ticks: 120,
            accidental: AccidentalOverride::Diatonic,
            termination: true,
        }),
        &options,
    )?;
    assert_eq!(baroque.emitted_duration_ticks, 960);
    assert_eq!(baroque.notes[0].pitch, 62);
    assert_eq!(baroque.notes[0].role, ExpandedNoteRole::AuxiliaryUpper);
    let last_idx = baroque.notes.len() - 1;
    assert_eq!(baroque.notes[last_idx].role, ExpandedNoteRole::Termination);
    assert_eq!(baroque.notes[last_idx].pitch, 60);
    assert_eq!(baroque.notes[last_idx - 1].pitch, 59);

    Ok(())
}

#[test]
fn mordent_upper_lower_and_double() -> Result<(), OrnamentError> {
    let note = base_note(2, 480, 480, 64);
    let options = OrnamentPlaybackOptions::default();

    let single = expand_ornament_note(
        &note,
        &OrnamentSpec::Mordent(MordentSpec {
            kind: MordentKind::UpperSingle,
            step_ticks: 60,
            accidental: AccidentalOverride::Diatonic,
        }),
        &options,
    )?;
    assert_eq!(single.emitted_duration_ticks, 480);
    assert_eq!(single.notes.len(), 3);
    assert_eq!(single.notes[0].pitch, 64);
    assert_eq!(single.notes[1].pitch, 65);
    assert_eq!(single.notes[2].pitch, 64);
    assert_eq!(single.notes[2].duration_ticks, 360);

    let double_lower = expand_ornament_note(
        &note,
        &OrnamentSpec::Mordent(MordentSpec {
            kind: MordentKind::LowerDouble,
            step_ticks: 60,
            accidental: AccidentalOverride::Diatonic,
        }),
        &options,
    )?;
    assert_eq!(double_lower.emitted_duration_ticks, 480);
    assert_eq!(double_lower.notes.len(), 5);
    assert_eq!(double_lower.notes[1].pitch, 62);
    assert_eq!(double_lower.notes[3].pitch, 62);
    assert_eq!(double_lower.notes[4].duration_ticks, 240);

    Ok(())
}

#[test]
fn turn_standard_inverted_and_delayed() -> Result<(), OrnamentError> {
    let note = base_note(3, 0, 960, 67);
    let options = OrnamentPlaybackOptions::default();

    let standard = expand_ornament_note(
        &note,
        &OrnamentSpec::Turn(TurnSpec {
            kind: TurnKind::Standard,
            step_ticks: 80,
            delay_ticks: 0,
            upper_accidental: AccidentalOverride::Diatonic,
            lower_accidental: AccidentalOverride::Diatonic,
        }),
        &options,
    )?;
    assert_eq!(standard.emitted_duration_ticks, 960);
    assert_eq!(standard.notes.len(), 4);
    assert_eq!(standard.notes[0].pitch, 69);
    assert_eq!(standard.notes[1].pitch, 67);
    assert_eq!(standard.notes[2].pitch, 65);
    assert_eq!(standard.notes[3].pitch, 67);
    assert_eq!(standard.notes[3].duration_ticks, 720);

    let delayed = expand_ornament_note(
        &note,
        &OrnamentSpec::Turn(TurnSpec {
            kind: TurnKind::Inverted,
            step_ticks: 80,
            delay_ticks: 240,
            upper_accidental: AccidentalOverride::Diatonic,
            lower_accidental: AccidentalOverride::Diatonic,
        }),
        &options,
    )?;
    assert_eq!(delayed.emitted_duration_ticks, 960);
    assert_eq!(delayed.notes.len(), 5);
    assert_eq!(delayed.notes[0].duration_ticks, 240);
    assert_eq!(delayed.notes[1].pitch, 65);
    assert_eq!(delayed.notes[3].pitch, 69);

    Ok(())
}

#[test]
fn grace_note_appoggiatura_and_acciaccatura() -> Result<(), OrnamentError> {
    let options = OrnamentPlaybackOptions::default();
    let app_note = base_note(4, 960, 480, 60);
    let app = expand_ornament_note(
        &app_note,
        &OrnamentSpec::GraceNote(GraceNoteSpec::appoggiatura_on_beat(62)),
        &options,
    )?;
    assert_eq!(app.stolen_prev_ticks, 0);
    assert_eq!(app.emitted_duration_ticks, 480);
    assert_eq!(app.notes.len(), 2);
    assert_eq!(app.notes[0].role, ExpandedNoteRole::GraceAppoggiatura);
    assert_eq!(app.notes[0].duration_ticks, 240);
    assert_eq!(app.notes[1].duration_ticks, 240);

    let acc_note = ScoreNoteInput {
        note_id: 5,
        start_tick: 960,
        duration_ticks: 480,
        pitch: 64,
        velocity: 100,
        channel: 0,
        prev_available_ticks: Some(120),
    };
    let acc = expand_ornament_note(
        &acc_note,
        &OrnamentSpec::GraceNote(GraceNoteSpec {
            kind: GraceKind::Acciaccatura,
            placement: GracePlacement::PreBeat,
            notes: vec![
                GraceNoteEntry {
                    pitch: 62,
                    velocity_scale_percent: 80,
                },
                GraceNoteEntry {
                    pitch: 63,
                    velocity_scale_percent: 85,
                },
            ],
            acciaccatura_ticks: 50,
            appoggiatura_numerator: 1,
            appoggiatura_denominator: 2,
        }),
        &options,
    )?;
    assert_eq!(acc.stolen_prev_ticks, 100);
    assert_eq!(acc.notes.len(), 3);
    assert_eq!(acc.notes[0].start_tick, 860);
    assert_eq!(acc.notes[1].start_tick, 910);
    assert_eq!(acc.notes[2].start_tick, 960);
    assert_eq!(acc.notes[2].duration_ticks, 480);

    Ok(())
}

#[test]
fn sequence_expansion_and_short_fallback_error() -> Result<(), OrnamentError> {
    let options = OrnamentPlaybackOptions {
        key: KeySignature::c_major(),
        ppq: 960,
        allow_short_fallback: false,
    };
    let short_note = base_note(6, 0, 60, 60);
    let err = expand_ornament_note(
        &short_note,
        &OrnamentSpec::Mordent(MordentSpec::default()),
        &options,
    );
    assert!(matches!(
        err,
        Err(OrnamentError::InsufficientDuration { .. })
    ));

    let seq_options = OrnamentPlaybackOptions::default();
    let seq = vec![
        OrnamentedNoteEvent {
            note: base_note(10, 0, 480, 60),
            ornament: OrnamentSpec::None,
        },
        OrnamentedNoteEvent {
            note: base_note(11, 480, 480, 64),
            ornament: OrnamentSpec::GraceNote(GraceNoteSpec::acciaccatura_pre_beat(62)),
        },
    ];
    let expanded = expand_ornament_sequence(&seq, &seq_options)?;
    assert_eq!(expanded.len(), 3);
    assert_eq!(expanded[0].start_tick, 0);
    assert_eq!(expanded[0].duration_ticks, 420);
    assert_eq!(expanded[1].start_tick, 420);
    assert_eq!(expanded[1].duration_ticks, 60);
    assert_eq!(expanded[2].start_tick, 480);
    assert_eq!(expanded[2].duration_ticks, 480);

    Ok(())
}
