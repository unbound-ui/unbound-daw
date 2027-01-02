use super::*;

fn pitch(letter: DiatonicLetter, accidental: Accidental, octave: i8) -> WrittenPitch {
    match WrittenPitch::new(letter, accidental, octave) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "{}", e);
            WrittenPitch {
                letter: DiatonicLetter::C,
                accidental: Accidental::Natural,
                octave: 4,
            }
        }
    }
}

fn base_note(
    note_id: u64,
    measure_index: u32,
    start_tick: u64,
    duration_ticks: u32,
    p: WrittenPitch,
    kind: OrnamentKind,
) -> OrnamentInputNote {
    OrnamentInputNote {
        note_id,
        measure_index,
        start_tick,
        duration_ticks,
        is_dotted: false,
        dots_count: 0,
        pitch: p,
        velocity: 84,
        ornament_kind: kind,
        aux_override: AuxiliaryAccidentalOverride::DiatonicKeyAware,
        nachschlag: NachschlagSpec::disabled(),
        start_style_override: None,
    }
}

#[test]
fn baroque_and_classical_trill_start_styles_differ() {
    let key = KeySignature::c_major();
    let state = MeasureAccidentalState::new(1);
    let note = base_note(
        101,
        1,
        0,
        960,
        pitch(DiatonicLetter::G, Accidental::Natural, 4),
        OrnamentKind::Trill,
    );

    let baroque_cfg = OrnamentPlaybackConfig::baroque_default();
    let classical_cfg = OrnamentPlaybackConfig::classical_default();

    let baroque = match OrnamentPlaybackEngine::realize_note(&note, key, &state, &baroque_cfg) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "{}", e);
            return;
        }
    };
    let classical = match OrnamentPlaybackEngine::realize_note(&note, key, &state, &classical_cfg) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "{}", e);
            return;
        }
    };

    assert_eq!(
        baroque.resolved_start_style,
        OrnamentStartStyle::UpperAuxiliaryStart
    );
    assert_eq!(baroque.sub_notes[0].role, RealizedRole::UpperAuxiliary);
    assert_eq!(baroque.sub_notes[0].midi_note, 69);
    assert_eq!(baroque.sub_notes[1].role, RealizedRole::MainNote);
    assert_eq!(baroque.sub_notes[1].midi_note, 67);

    assert_eq!(
        classical.resolved_start_style,
        OrnamentStartStyle::MainNoteStart
    );
    assert_eq!(classical.sub_notes[0].role, RealizedRole::MainNote);
    assert_eq!(classical.sub_notes[0].midi_note, 67);
    assert_eq!(classical.sub_notes[1].role, RealizedRole::UpperAuxiliary);
    assert_eq!(classical.sub_notes[1].midi_note, 69);

    assert_eq!(baroque.total_realized_ticks(), 960);
    assert_eq!(classical.total_realized_ticks(), 960);
}

#[test]
fn key_signature_and_measure_accidentals_resolve_diatonic_neighbors() {
    let g_major = match KeySignature::new(1, false) {
        Ok(k) => k,
        Err(e) => {
            assert!(false, "{}", e);
            return;
        }
    };
    let mut state = MeasureAccidentalState::new(3);
    let cfg = OrnamentPlaybackConfig::baroque_default();

    let e4 = pitch(DiatonicLetter::E, Accidental::Natural, 4);
    let neighbors_g = match OrnamentPlaybackEngine::resolve_neighbors(
        e4,
        g_major,
        &state,
        AuxiliaryAccidentalOverride::DiatonicKeyAware,
        &cfg,
    ) {
        Ok(n) => n,
        Err(e) => {
            assert!(false, "{}", e);
            return;
        }
    };
    assert_eq!(neighbors_g.upper.letter, DiatonicLetter::F);
    assert_eq!(neighbors_g.upper.accidental, Accidental::Sharp);
    assert_eq!(neighbors_g.upper_semitones, 2);

    let f4_nat = pitch(DiatonicLetter::F, Accidental::Natural, 4);
    state.record_explicit(f4_nat);
    let neighbors_override = match OrnamentPlaybackEngine::resolve_neighbors(
        e4,
        g_major,
        &state,
        AuxiliaryAccidentalOverride::DiatonicKeyAware,
        &cfg,
    ) {
        Ok(n) => n,
        Err(e) => {
            assert!(false, "{}", e);
            return;
        }
    };
    assert_eq!(neighbors_override.upper.accidental, Accidental::Natural);
    assert_eq!(neighbors_override.upper_semitones, 1);
    assert!(neighbors_override.used_measure_accidental);

    assert!(state.advance_to_measure(4).is_ok());
    assert_eq!(state.active_count(), 0);
    let neighbors_next_bar = match OrnamentPlaybackEngine::resolve_neighbors(
        e4,
        g_major,
        &state,
        AuxiliaryAccidentalOverride::DiatonicKeyAware,
        &cfg,
    ) {
        Ok(n) => n,
        Err(e) => {
            assert!(false, "{}", e);
            return;
        }
    };
    assert_eq!(neighbors_next_bar.upper.accidental, Accidental::Sharp);
    assert!(!neighbors_next_bar.used_measure_accidental);
}

#[test]
fn harmonic_minor_leading_tone_and_explicit_overrides() {
    let a_minor = match KeySignature::new(0, true) {
        Ok(k) => k,
        Err(e) => {
            assert!(false, "{}", e);
            return;
        }
    };
    let state = MeasureAccidentalState::new(1);
    let cfg = OrnamentPlaybackConfig::baroque_default();
    let a4 = pitch(DiatonicLetter::A, Accidental::Natural, 4);

    let harmonic = match OrnamentPlaybackEngine::resolve_neighbors(
        a4,
        a_minor,
        &state,
        AuxiliaryAccidentalOverride::DiatonicKeyAware,
        &cfg,
    ) {
        Ok(n) => n,
        Err(e) => {
            assert!(false, "{}", e);
            return;
        }
    };
    assert!(harmonic.used_harmonic_minor_leading_tone);
    assert_eq!(harmonic.lower.letter, DiatonicLetter::G);
    assert_eq!(harmonic.lower.accidental, Accidental::Sharp);
    assert_eq!(harmonic.lower_semitones, -1);

    let forced_semi = match OrnamentPlaybackEngine::resolve_neighbors(
        a4,
        a_minor,
        &state,
        AuxiliaryAccidentalOverride::ForceSemitoneStep,
        &cfg,
    ) {
        Ok(n) => n,
        Err(e) => {
            assert!(false, "{}", e);
            return;
        }
    };
    assert_eq!(forced_semi.upper_semitones, 1);
    assert_eq!(forced_semi.lower_semitones, -1);

    let forced_whole = match OrnamentPlaybackEngine::resolve_neighbors(
        a4,
        a_minor,
        &state,
        AuxiliaryAccidentalOverride::ForceWholeToneStep,
        &cfg,
    ) {
        Ok(n) => n,
        Err(e) => {
            assert!(false, "{}", e);
            return;
        }
    };
    assert_eq!(forced_whole.upper_semitones, 2);
    assert_eq!(forced_whole.lower_semitones, -2);
}

#[test]
fn trill_with_nachschlag_allocates_tail_and_preserves_ticks() {
    let key = KeySignature::c_major();
    let state = MeasureAccidentalState::new(2);
    let mut note = base_note(
        202,
        2,
        480,
        1920,
        pitch(DiatonicLetter::D, Accidental::Natural, 5),
        OrnamentKind::TrillWithNachschlag,
    );
    note.nachschlag = NachschlagSpec {
        enabled: true,
        mode: NachschlagMode::TrailingTurnToResolution,
        tail_fraction_num: 1,
        tail_fraction_den: 4,
        resolution_pitch: Some(pitch(DiatonicLetter::C, Accidental::Natural, 5)),
    };

    let cfg = OrnamentPlaybackConfig::classical_default();
    let report = match OrnamentPlaybackEngine::realize_note(&note, key, &state, &cfg) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "{}", e);
            return;
        }
    };

    assert_eq!(report.total_realized_ticks(), 1920);
    let len = report.sub_notes.len();
    assert!(len >= 4);
    assert_eq!(
        report.sub_notes[len - 2].role,
        RealizedRole::NachschlagPassing
    );
    assert_eq!(
        report.sub_notes[len - 1].role,
        RealizedRole::NachschlagLanding
    );
    assert_eq!(report.sub_notes[len - 1].midi_note, 72);
    let tail_total = u64::from(report.sub_notes[len - 2].duration_ticks)
        + u64::from(report.sub_notes[len - 1].duration_ticks);
    assert_eq!(tail_total, 480);
    assert!(OrnamentPlaybackEngine::audit_realization(&report).is_ok());
}

#[test]
fn dotted_turn_split_policies_match_expected_ratios() {
    let key = KeySignature::c_major();
    let state = MeasureAccidentalState::new(1);
    let mut note = base_note(
        303,
        1,
        0,
        1440,
        pitch(DiatonicLetter::C, Accidental::Natural, 5),
        OrnamentKind::Turn,
    );
    note.is_dotted = true;
    note.dots_count = 1;

    let classical_cfg = OrnamentPlaybackConfig::classical_default();
    let classical = match OrnamentPlaybackEngine::realize_note(&note, key, &state, &classical_cfg) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "{}", e);
            return;
        }
    };
    assert_eq!(classical.sub_notes.len(), 5);
    assert_eq!(classical.sub_notes[0].role, RealizedRole::DottedHoldMain);
    assert_eq!(classical.sub_notes[0].duration_ticks, 1080);
    assert_eq!(classical.sub_notes[1].role, RealizedRole::UpperAuxiliary);
    assert_eq!(classical.sub_notes[2].role, RealizedRole::MainNote);
    assert_eq!(classical.sub_notes[3].role, RealizedRole::LowerAuxiliary);
    assert_eq!(classical.sub_notes[4].role, RealizedRole::MainNote);
    assert_eq!(classical.total_realized_ticks(), 1440);

    let baroque_cfg = OrnamentPlaybackConfig::baroque_default();
    let baroque = match OrnamentPlaybackEngine::realize_note(&note, key, &state, &baroque_cfg) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "{}", e);
            return;
        }
    };
    assert_eq!(baroque.sub_notes.len(), 5);
    assert_eq!(baroque.sub_notes[0].duration_ticks, 960);
    assert_eq!(baroque.total_realized_ticks(), 1440);

    let mut triplet_cfg = OrnamentPlaybackConfig::classical_default();
    triplet_cfg.dotted_turn_policy = DottedTurnSplitPolicy::AnticipatedTripletTail;
    let triplet = match OrnamentPlaybackEngine::realize_note(&note, key, &state, &triplet_cfg) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "{}", e);
            return;
        }
    };
    assert_eq!(triplet.sub_notes.len(), 5);
    assert_eq!(triplet.sub_notes[0].duration_ticks, 960);
    assert_eq!(triplet.sub_notes[4].duration_ticks, 240);
    assert_eq!(triplet.total_realized_ticks(), 1440);

    let modern_cfg = OrnamentPlaybackConfig::modern_strict();
    let modern = match OrnamentPlaybackEngine::realize_note(&note, key, &state, &modern_cfg) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "{}", e);
            return;
        }
    };
    assert_eq!(modern.sub_notes.len(), 4);
    assert_eq!(modern.total_realized_ticks(), 1440);
}

#[test]
fn mordent_and_inverted_turn_contours() {
    let key = KeySignature::c_major();
    let state = MeasureAccidentalState::new(1);
    let cfg = OrnamentPlaybackConfig::classical_default();

    let upper_mordent = base_note(
        401,
        1,
        0,
        480,
        pitch(DiatonicLetter::E, Accidental::Natural, 4),
        OrnamentKind::UpperMordent,
    );
    let lower_mordent = base_note(
        402,
        1,
        480,
        480,
        pitch(DiatonicLetter::E, Accidental::Natural, 4),
        OrnamentKind::LowerMordent,
    );
    let inverted_turn = base_note(
        403,
        1,
        960,
        480,
        pitch(DiatonicLetter::E, Accidental::Natural, 4),
        OrnamentKind::InvertedTurn,
    );

    let um = match OrnamentPlaybackEngine::realize_note(&upper_mordent, key, &state, &cfg) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "{}", e);
            return;
        }
    };
    assert_eq!(um.sub_notes[0].midi_note, 64);
    assert_eq!(um.sub_notes[1].midi_note, 65);
    assert_eq!(um.sub_notes[2].midi_note, 64);
    assert_eq!(um.total_realized_ticks(), 480);

    let lm = match OrnamentPlaybackEngine::realize_note(&lower_mordent, key, &state, &cfg) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "{}", e);
            return;
        }
    };
    assert_eq!(lm.sub_notes[0].midi_note, 64);
    assert_eq!(lm.sub_notes[1].midi_note, 62);
    assert_eq!(lm.sub_notes[2].midi_note, 64);
    assert_eq!(lm.total_realized_ticks(), 480);

    let it = match OrnamentPlaybackEngine::realize_note(&inverted_turn, key, &state, &cfg) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "{}", e);
            return;
        }
    };
    assert_eq!(it.sub_notes[0].midi_note, 62);
    assert_eq!(it.sub_notes[1].midi_note, 64);
    assert_eq!(it.sub_notes[2].midi_note, 65);
    assert_eq!(it.sub_notes[3].midi_note, 64);
    assert_eq!(it.total_realized_ticks(), 480);
}

#[test]
fn measure_sequence_and_fingerprint_determinism() {
    let f_major = match KeySignature::new(-1, false) {
        Ok(k) => k,
        Err(e) => {
            assert!(false, "{}", e);
            return;
        }
    };
    let cfg = OrnamentPlaybackConfig::baroque_default();
    let seq = vec![
        base_note(
            501,
            1,
            0,
            480,
            pitch(DiatonicLetter::B, Accidental::Natural, 4),
            OrnamentKind::UpperMordent,
        ),
        base_note(
            502,
            1,
            480,
            480,
            pitch(DiatonicLetter::A, Accidental::Natural, 4),
            OrnamentKind::ShortTrill,
        ),
        base_note(
            503,
            2,
            960,
            480,
            pitch(DiatonicLetter::A, Accidental::Natural, 4),
            OrnamentKind::ShortTrill,
        ),
    ];

    let summary_a = match OrnamentPlaybackEngine::realize_measure_sequence(&seq, f_major, &cfg) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "{}", e);
            return;
        }
    };
    let summary_b = match OrnamentPlaybackEngine::realize_measure_sequence(&seq, f_major, &cfg) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "{}", e);
            return;
        }
    };

    assert_eq!(
        summary_a.sequence_fingerprint_fnv1a64,
        summary_b.sequence_fingerprint_fnv1a64
    );
    assert_eq!(summary_a.measure_note_counts.get(&1), Some(&2));
    assert_eq!(summary_a.measure_note_counts.get(&2), Some(&1));
    assert_eq!(
        summary_a.reports[1].neighbors.upper.accidental,
        Accidental::Natural
    );
    assert_eq!(
        summary_a.reports[2].neighbors.upper.accidental,
        Accidental::Flat
    );
}

#[test]
fn era_preview_and_validation_errors_are_simplified_chinese() {
    let key = KeySignature::c_major();
    let note = base_note(
        601,
        1,
        0,
        960,
        pitch(DiatonicLetter::C, Accidental::Natural, 5),
        OrnamentKind::Trill,
    );
    let preview = match batch_preview_eras(&note, key) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "{}", e);
            return;
        }
    };
    assert_eq!(preview.len(), 4);

    let mut bad_cfg = OrnamentPlaybackConfig::baroque_default();
    bad_cfg.ppq = 16;
    let err_msg = match bad_cfg.validate() {
        Ok(()) => {
            assert!(false, "应当拒绝过小的 PPQ 配置");
            return;
        }
        Err(e) => e.to_string(),
    };
    assert!(err_msg.contains("每四分音符刻度"));
    assert!(err_msg.contains("超出范围"));

    let bad_key = KeySignature::new(9, false);
    assert!(bad_key.is_err());

    let bad_ratio = NachschlagSpec {
        enabled: true,
        mode: NachschlagMode::CustomTailRatio,
        tail_fraction_num: 3,
        tail_fraction_den: 4,
        resolution_pitch: None,
    };
    let ratio_err = match bad_ratio.validate() {
        Ok(()) => {
            assert!(false, "应当拒绝超过 50% 的尾音比例");
            return;
        }
        Err(e) => e.to_string(),
    };
    assert!(ratio_err.contains("超过 50%"));
}
