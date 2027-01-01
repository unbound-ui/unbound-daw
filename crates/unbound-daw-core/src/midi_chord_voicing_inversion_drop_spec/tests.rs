use super::*;

fn default_range() -> PitchRange {
    match PitchRange::new(36, 84) {
        Ok(r) => r,
        Err(_) => PitchRange {
            min_note: 36,
            max_note: 84,
        },
    }
}

fn default_velocity_policy() -> VelocityLayerPolicy {
    match VelocityLayerPolicy::balanced(90) {
        Ok(p) => p,
        Err(_) => VelocityLayerPolicy {
            base_velocity: 90,
            bass_offset: 4,
            inner_offset: -6,
            top_offset: 8,
            min_velocity: 1,
            max_velocity: 127,
        },
    }
}

#[test]
fn test_pitch_class_conversion_and_transpose() {
    assert_eq!(PitchClass::from_midi(60), Ok(PitchClass::C));
    assert_eq!(PitchClass::from_midi(69), Ok(PitchClass::A));
    assert_eq!(PitchClass::C.transpose(7), PitchClass::G);
    assert_eq!(PitchClass::C.transpose(-1), PitchClass::B);
    assert_eq!(
        PitchClass::from_midi(128),
        Err(ChordVoicingError::InvalidMidiPitch { note: 128 })
    );
}

#[test]
fn test_chord_quality_categories_and_intervals() {
    assert_eq!(ChordQuality::Major.category(), ChordCategory::Triad);
    assert_eq!(ChordQuality::Minor.intervals(), &[0, 3, 7]);
    assert_eq!(ChordQuality::Dominant7.category(), ChordCategory::Seventh);
    assert_eq!(ChordQuality::Major7.intervals(), &[0, 4, 7, 11]);
    assert_eq!(ChordQuality::Major9.category(), ChordCategory::Extended);
    assert_eq!(ChordQuality::Dominant13.voice_count(), 6);
}

#[test]
fn test_triad_inversions_close_voicing() {
    let range = default_range();
    let velocity_policy = default_velocity_policy();

    let cases = [
        (Inversion::Root, vec![60, 64, 67]),
        (Inversion::First, vec![64, 67, 72]),
        (Inversion::Second, vec![67, 72, 76]),
    ];

    for (inversion, expected) in cases {
        let spec = VoicingSpec {
            root_midi: 60,
            quality: ChordQuality::Major,
            inversion,
            layout: VoicingLayout::Close,
            range,
            allow_octave_folding: false,
            deduplicate_pitches: false,
            velocity_policy,
        };
        let res = build_chord_voicing(&spec);
        assert!(res.is_ok());
        if let Ok(voicing) = res {
            assert_eq!(voicing.midi_notes(), expected);
            assert_eq!(voicing.verify_pitch_class_conservation(), Ok(()));
        }
    }
}

#[test]
fn test_triad_rejects_third_inversion() {
    let spec = VoicingSpec {
        root_midi: 60,
        quality: ChordQuality::Major,
        inversion: Inversion::Third,
        layout: VoicingLayout::Close,
        range: default_range(),
        allow_octave_folding: true,
        deduplicate_pitches: false,
        velocity_policy: default_velocity_policy(),
    };
    assert_eq!(
        build_chord_voicing(&spec),
        Err(ChordVoicingError::InvalidInversion {
            inversion_steps: 3,
            voice_count: 3,
        })
    );
}

#[test]
fn test_seventh_chord_drop2_drop3_drop2and4_and_spread() {
    let range = default_range();
    let velocity_policy = default_velocity_policy();

    let cases = [
        (VoicingLayout::Close, vec![60, 64, 67, 71]),
        (VoicingLayout::Drop2, vec![55, 60, 64, 71]),
        (VoicingLayout::Drop3, vec![52, 60, 67, 71]),
        (VoicingLayout::Drop2And4, vec![48, 55, 64, 71]),
        (VoicingLayout::Spread, vec![48, 67, 76, 83]),
    ];

    for (layout, expected) in cases {
        let spec = VoicingSpec {
            root_midi: 60,
            quality: ChordQuality::Major7,
            inversion: Inversion::Root,
            layout,
            range,
            allow_octave_folding: false,
            deduplicate_pitches: false,
            velocity_policy,
        };
        let res = build_chord_voicing(&spec);
        assert!(res.is_ok());
        if let Ok(voicing) = res {
            assert_eq!(voicing.midi_notes(), expected);
            assert_eq!(voicing.verify_pitch_class_conservation(), Ok(()));
        }
    }
}

#[test]
fn test_drop2_on_first_inversion_dominant7() {
    let spec = VoicingSpec {
        root_midi: 60,
        quality: ChordQuality::Dominant7,
        inversion: Inversion::First,
        layout: VoicingLayout::Drop2,
        range: default_range(),
        allow_octave_folding: false,
        deduplicate_pitches: false,
        velocity_policy: default_velocity_policy(),
    };
    let res = build_chord_voicing(&spec);
    assert!(res.is_ok());
    if let Ok(voicing) = res {
        assert_eq!(voicing.midi_notes(), vec![58, 64, 67, 72]);
        assert_eq!(voicing.span_semitones, 14);
        assert_eq!(voicing.verify_pitch_class_conservation(), Ok(()));
    }
}

#[test]
fn test_triad_rejects_drop_layouts() {
    for layout in [
        VoicingLayout::Drop2,
        VoicingLayout::Drop3,
        VoicingLayout::Drop2And4,
    ] {
        let spec = VoicingSpec {
            root_midi: 60,
            quality: ChordQuality::Minor,
            inversion: Inversion::Root,
            layout,
            range: default_range(),
            allow_octave_folding: true,
            deduplicate_pitches: false,
            velocity_policy: default_velocity_policy(),
        };
        assert_eq!(
            build_chord_voicing(&spec),
            Err(ChordVoicingError::InsufficientVoicesForLayout {
                required_voices: 4,
                actual_voices: 3,
            })
        );
    }
}

#[test]
fn test_octave_folding_and_strict_range_rejection() {
    let narrow_range = match PitchRange::new(48, 72) {
        Ok(r) => r,
        Err(_) => default_range(),
    };
    let velocity_policy = default_velocity_policy();

    let strict_spec = VoicingSpec {
        root_midi: 60,
        quality: ChordQuality::Major13,
        inversion: Inversion::Root,
        layout: VoicingLayout::Close,
        range: narrow_range,
        allow_octave_folding: false,
        deduplicate_pitches: false,
        velocity_policy,
    };
    assert_eq!(
        build_chord_voicing(&strict_spec),
        Err(ChordVoicingError::PitchOutOfRange {
            note: 74,
            min_note: 48,
            max_note: 72,
        })
    );

    let folded_spec = VoicingSpec {
        allow_octave_folding: true,
        ..strict_spec
    };
    let res = build_chord_voicing(&folded_spec);
    assert!(res.is_ok());
    if let Ok(voicing) = res {
        for note in &voicing.notes {
            assert!(narrow_range.contains(note.midi_note));
        }
        assert_eq!(voicing.verify_pitch_class_conservation(), Ok(()));
    }
}

#[test]
fn test_duplicate_pitch_detection_and_deduplication() {
    let range = default_range();
    let err_res = fold_pitches_into_range(&[60, 60, 64, 67], range, false, false);
    assert_eq!(
        err_res,
        Err(ChordVoicingError::DuplicatePitchDetected { note: 60 })
    );

    let dedup_res = fold_pitches_into_range(&[60, 60, 64, 67], range, false, true);
    assert_eq!(dedup_res, Ok(vec![60, 64, 67]));

    let resolved_res = fold_pitches_into_range(&[60, 60, 64, 67], range, true, false);
    assert_eq!(resolved_res, Ok(vec![60, 64, 67, 72]));
}

#[test]
fn test_range_too_narrow_for_folding() {
    let tight = match PitchRange::new(60, 65) {
        Ok(r) => r,
        Err(_) => default_range(),
    };
    let res = fold_pitches_into_range(&[60, 64, 67], tight, true, false);
    assert_eq!(
        res,
        Err(ChordVoicingError::RangeTooNarrowForFolding {
            min_note: 60,
            max_note: 65,
        })
    );
}

#[test]
fn test_velocity_layering_and_clamping() {
    let policy = VelocityLayerPolicy {
        base_velocity: 120,
        bass_offset: 10,
        inner_offset: -15,
        top_offset: 20,
        min_velocity: 40,
        max_velocity: 125,
    };
    let res = assign_velocity_layers(&[48, 55, 64, 71], &policy);
    assert!(res.is_ok());
    if let Ok(voiced) = res {
        assert_eq!(voiced.len(), 4);
        assert_eq!(voiced[0].role, VoiceRole::Bass);
        assert_eq!(voiced[0].velocity, 125);
        assert_eq!(voiced[1].role, VoiceRole::Inner);
        assert_eq!(voiced[1].velocity, 105);
        assert_eq!(voiced[2].role, VoiceRole::Inner);
        assert_eq!(voiced[2].velocity, 105);
        assert_eq!(voiced[3].role, VoiceRole::Top);
        assert_eq!(voiced[3].velocity, 125);
    }
}

#[test]
fn test_voice_leading_scoring_and_deterministic_selection() {
    let prev = [60, 64, 67, 71];
    let range = default_range();
    let policy = default_velocity_policy();
    let config = VoiceLeadingConfig::standard();

    let first_run = select_optimal_voicing(&prev, 65, ChordQuality::Major7, range, policy, &config);
    let second_run =
        select_optimal_voicing(&prev, 65, ChordQuality::Major7, range, policy, &config);
    assert!(first_run.is_ok());
    assert_eq!(first_run, second_run);

    if let Ok(selection) = first_run {
        assert!(selection.evaluated_candidates > 0);
        assert_eq!(selection.voicing.verify_pitch_class_conservation(), Ok(()));
        assert!(selection.score.total_semitone_displacement <= 12);
    }
}

#[test]
fn test_voice_leading_prefers_common_tones_and_minimal_motion() {
    let c_major = [60, 64, 67];
    let range = default_range();
    let policy = default_velocity_policy();
    let config = VoiceLeadingConfig {
        candidate_inversions: vec![Inversion::Root, Inversion::First, Inversion::Second],
        candidate_layouts: vec![VoicingLayout::Close],
        allow_octave_folding: true,
        deduplicate_pitches: false,
        max_single_voice_leap: Some(7),
        outer_voice_weight: 2,
        common_tone_bonus: 2,
    };

    let res = select_optimal_voicing(&c_major, 57, ChordQuality::Minor, range, policy, &config);
    assert!(res.is_ok());
    if let Ok(selection) = res {
        assert_eq!(selection.voicing.midi_notes(), vec![60, 64, 69]);
        assert_eq!(selection.score.common_tone_count, 2);
        assert_eq!(selection.score.total_semitone_displacement, 2);
    }
}

#[test]
fn test_invalid_inputs_and_chinese_error_messages() {
    let errors = [
        PitchRange::new(80, 60).err(),
        PitchRange::new(0, 128).err(),
        VelocityLayerPolicy::balanced(0).err(),
        VelocityLayerPolicy {
            base_velocity: 80,
            bass_offset: 0,
            inner_offset: 0,
            top_offset: 0,
            min_velocity: 100,
            max_velocity: 50,
        }
        .validate()
        .err(),
        score_voice_leading(&[], &[60, 64, 67], 1, 0).err(),
        score_voice_leading(&[60, 64, 67], &[60, 64, 67], 0, 0).err(),
    ];

    for maybe_err in errors {
        assert!(maybe_err.is_some());
        if let Some(err) = maybe_err {
            let text = err.to_string();
            assert!(!text.is_empty());
            assert!(!text.chars().any(|ch| ch.is_ascii_alphabetic()));
        }
    }
}

#[test]
fn test_voice_leading_rejects_empty_candidates_and_impossible_leap() {
    let range = default_range();
    let policy = default_velocity_policy();
    let empty_config = VoiceLeadingConfig {
        candidate_inversions: Vec::new(),
        candidate_layouts: vec![VoicingLayout::Close],
        allow_octave_folding: true,
        deduplicate_pitches: false,
        max_single_voice_leap: None,
        outer_voice_weight: 1,
        common_tone_bonus: 0,
    };
    assert_eq!(
        select_optimal_voicing(
            &[60, 64, 67],
            62,
            ChordQuality::Minor,
            range,
            policy,
            &empty_config
        ),
        Err(ChordVoicingError::EmptyCandidatePool)
    );

    let impossible_config = VoiceLeadingConfig {
        candidate_inversions: vec![Inversion::Root],
        candidate_layouts: vec![VoicingLayout::Close],
        allow_octave_folding: false,
        deduplicate_pitches: false,
        max_single_voice_leap: Some(1),
        outer_voice_weight: 1,
        common_tone_bonus: 0,
    };
    assert_eq!(
        select_optimal_voicing(
            &[48, 52, 55],
            72,
            ChordQuality::Major,
            range,
            policy,
            &impossible_config
        ),
        Err(ChordVoicingError::NoFeasibleVoicingCandidate)
    );
}
