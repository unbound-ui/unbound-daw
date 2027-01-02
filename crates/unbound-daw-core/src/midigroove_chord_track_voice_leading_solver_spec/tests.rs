use super::*;

fn pc(value: u8) -> PitchClass {
    match PitchClass::new(value) {
        Ok(p) => p,
        Err(_) => PitchClass::from_midi(value),
    }
}

fn sample_ii_v_i() -> Vec<ChordSymbol> {
    vec![
        ChordSymbol::new("c1", 1, 0, 1920, pc(2), ChordQuality::Minor7),
        ChordSymbol::new("c2", 2, 0, 1920, pc(7), ChordQuality::Dominant7),
        ChordSymbol::new("c3", 3, 0, 1920, pc(0), ChordQuality::Major7),
    ]
}

fn sample_pop_four_chords() -> Vec<ChordSymbol> {
    vec![
        ChordSymbol::new("p1", 1, 0, 1920, pc(0), ChordQuality::Major),
        ChordSymbol::new("p2", 2, 0, 1920, pc(7), ChordQuality::Major),
        ChordSymbol::new("p3", 3, 0, 1920, pc(9), ChordQuality::Minor),
        ChordSymbol::new("p4", 4, 0, 1920, pc(5), ChordQuality::Major),
    ]
}

#[test]
fn solve_classical_satb_ii_v_i_is_smooth_and_deterministic() {
    let chords = sample_ii_v_i();
    let profile = VoiceRegisterProfile::satb();
    let config = SolverConfig::from_style(VoiceLeadingStyle::ClassicalSatb);

    let first = solve_progression(&chords, &profile, &config);
    assert!(first.is_ok());
    let Ok(s1) = first else {
        return;
    };

    let second = solve_progression(&chords, &profile, &config);
    assert!(second.is_ok());
    let Ok(s2) = second else {
        return;
    };

    assert_eq!(s1.summary.checksum, s2.summary.checksum);
    assert_eq!(s1.voicings, s2.voicings);
    assert_eq!(s1.voicings.len(), 3);
    assert_eq!(s1.transitions.len(), 2);
    assert_eq!(s1.summary.parallel_fifth_count, 0);
    assert_eq!(s1.summary.parallel_octave_count, 0);
    assert_eq!(s1.summary.voice_crossing_count, 0);

    let summary_text = render_summary_zh(&s1);
    assert!(summary_text.contains("古典四部规范"));
    assert!(summary_text.contains("校验和："));
}

#[test]
fn detect_parallel_fifths_and_octaves_accurately() {
    let c_maj = ChordSymbol::new("a", 1, 0, 960, pc(0), ChordQuality::Major);
    let d_min = ChordSymbol::new("b", 2, 0, 960, pc(2), ChordQuality::Minor);
    let config = SolverConfig::from_style(VoiceLeadingStyle::ClassicalSatb);

    let prev = vec![48, 55, 60, 64];
    let curr = vec![50, 57, 62, 65];
    let tr = evaluate_transition(&prev, &curr, &c_maj, &d_min, &config);

    assert!(!tr.parallel_fifths.is_empty());
    assert!(!tr.parallel_octaves.is_empty());
    assert!(tr.breakdown.parallel_fifth_cost > 0);
    assert!(tr.breakdown.parallel_octave_cost > 0);
}

#[test]
fn locked_voicing_and_bass_override_are_respected() {
    let profile = VoiceRegisterProfile::satb();
    let config = SolverConfig::from_style(VoiceLeadingStyle::JazzSmooth);

    let chords = vec![
        ChordSymbol::new("l1", 1, 0, 1920, pc(0), ChordQuality::Major)
            .with_locked_voicing(vec![48, 55, 64, 72]),
        ChordSymbol::new("l2", 2, 0, 1920, pc(7), ChordQuality::Dominant7).with_bass(pc(11)),
        ChordSymbol::new("l3", 3, 0, 1920, pc(0), ChordQuality::Major7),
    ];

    let res = solve_progression(&chords, &profile, &config);
    assert!(res.is_ok());
    let Ok(solved) = res else {
        return;
    };

    assert_eq!(solved.voicings[0].midi_notes, vec![48, 55, 64, 72]);
    assert!(solved.voicings[0].is_locked);
    assert_eq!(
        PitchClass::from_midi(solved.voicings[1].midi_notes[0]),
        pc(11)
    );
}

#[test]
fn invalid_inputs_return_chinese_errors() {
    let profile = VoiceRegisterProfile::satb();
    let config = SolverConfig::from_style(VoiceLeadingStyle::ClassicalSatb);

    let err_empty = solve_progression(&[], &profile, &config);
    assert!(matches!(
        err_empty,
        Err(VoiceLeadingError::EmptyProgression)
    ));
    if let Err(e) = err_empty {
        assert!(e.message_zh().contains("为空"));
    }

    let bad_pc = PitchClass::new(12);
    assert!(matches!(
        bad_pc,
        Err(VoiceLeadingError::InvalidPitchClass(12))
    ));

    let dup_chords = vec![
        ChordSymbol::new("dup", 1, 0, 960, pc(0), ChordQuality::Major),
        ChordSymbol::new("dup", 2, 0, 960, pc(5), ChordQuality::Major),
    ];
    let err_dup = solve_progression(&dup_chords, &profile, &config);
    assert!(matches!(
        err_dup,
        Err(VoiceLeadingError::DuplicateChordId(_))
    ));

    let unordered = vec![
        ChordSymbol::new("u1", 3, 0, 960, pc(0), ChordQuality::Major),
        ChordSymbol::new("u2", 2, 0, 960, pc(5), ChordQuality::Major),
    ];
    let err_order = solve_progression(&unordered, &profile, &config);
    assert!(matches!(
        err_order,
        Err(VoiceLeadingError::NonMonotonicTimeline { .. })
    ));

    let mut bad_cfg = config.clone();
    bad_cfg.beam_width = 0;
    assert!(matches!(
        bad_cfg.validate(),
        Err(VoiceLeadingError::InvalidBeamWidth(0))
    ));
}

#[test]
fn solve_pair_matches_single_transition_flow() {
    let chords = sample_pop_four_chords();
    let profile = VoiceRegisterProfile::piano_keys_4();
    let config = SolverConfig::from_style(VoiceLeadingStyle::PopOpen);

    let prev_voicing = vec![48, 55, 64, 72];
    let res = solve_pair(&prev_voicing, &chords[0], &chords[1], &profile, &config);
    assert!(res.is_ok());
    let Ok((next_v, tr)) = res else {
        return;
    };

    assert_eq!(next_v.chord_id, "p2");
    assert_eq!(next_v.midi_notes.len(), 4);
    assert_eq!(tr.from_chord_id, "p1");
    assert_eq!(tr.to_chord_id, "p2");
    assert_eq!(tr.voice_deltas.len(), 4);
}

#[test]
fn snapshot_checksum_verification_and_diff_work() {
    let chords = sample_pop_four_chords();
    let profile = VoiceRegisterProfile::satb();
    let cfg_classical = SolverConfig::from_style(VoiceLeadingStyle::ClassicalSatb);
    let cfg_minimal = SolverConfig::from_style(VoiceLeadingStyle::MinimalMotion);

    let r1 = solve_progression(&chords, &profile, &cfg_classical);
    let r2 = solve_progression(&chords, &profile, &cfg_minimal);
    assert!(r1.is_ok() && r2.is_ok());
    let (Ok(s1), Ok(s2)) = (r1, r2) else {
        return;
    };

    let snap = SolverSnapshot::from_solved(&s1);
    assert!(snap.verify().is_ok());

    let mut tampered = snap.clone();
    tampered.total_cost += 1;
    assert!(matches!(
        tampered.verify(),
        Err(VoiceLeadingError::SnapshotChecksumMismatch { .. })
    ));

    let diff_res = diff_solved_progressions(&s1, &s2);
    assert!(diff_res.is_ok());
    let Ok(diff) = diff_res else {
        return;
    };
    assert_eq!(diff.left_style, VoiceLeadingStyle::ClassicalSatb);
    assert_eq!(diff.right_style, VoiceLeadingStyle::MinimalMotion);
}

#[test]
fn audit_reports_violations_for_out_of_range_and_crossings() {
    let profile = VoiceRegisterProfile::satb();
    let config = SolverConfig::from_style(VoiceLeadingStyle::ClassicalSatb);
    let c1 = ChordSymbol::new("x1", 1, 0, 960, pc(0), ChordQuality::Major);
    let c2 = ChordSymbol::new("x2", 2, 0, 960, pc(2), ChordQuality::Minor);

    let tr = evaluate_transition(&[48, 55, 60, 64], &[50, 57, 62, 65], &c1, &c2, &config);
    let fake_solved = SolvedProgression {
        style: VoiceLeadingStyle::ClassicalSatb,
        profile_name: profile.profile_name.clone(),
        voicings: vec![
            SolvedChordVoicing {
                chord_id: String::from("x1"),
                chord_name: String::from("C"),
                bar_index: 1,
                beat_offset_ticks: 0,
                duration_ticks: 960,
                midi_notes: vec![20, 55, 60, 88],
                static_cost: 0,
                missing_tones: vec![pc(4)],
                is_locked: false,
            },
            SolvedChordVoicing {
                chord_id: String::from("x2"),
                chord_name: String::from("Dm"),
                bar_index: 2,
                beat_offset_ticks: 0,
                duration_ticks: 960,
                midi_notes: vec![50, 57, 62, 65],
                static_cost: 0,
                missing_tones: Vec::new(),
                is_locked: false,
            },
        ],
        transitions: vec![tr],
        summary: ProgressionSummary {
            chord_count: 2,
            voice_count: 4,
            total_semitone_motion: 7,
            avg_motion_per_transition_bps: 700,
            max_single_voice_leap: 2,
            common_tone_retention_bps: 0,
            parallel_fifth_count: 1,
            parallel_octave_count: 1,
            voice_crossing_count: 0,
            voice_overlap_count: 0,
            guide_tone_resolution_count: 0,
            total_cost: 0,
            smoothness_score_bps: 0,
            checksum: 0,
        },
    };

    let violations = audit_solved_progression(&fake_solved, &profile, &config);
    assert!(
        violations
            .iter()
            .any(|v| v.kind == ViolationKind::OutOfRange)
    );
    assert!(
        violations
            .iter()
            .any(|v| v.kind == ViolationKind::MissingGuideTone)
    );
    assert!(
        violations
            .iter()
            .any(|v| v.kind == ViolationKind::ParallelFifth)
    );
    assert!(
        violations
            .iter()
            .any(|v| v.kind == ViolationKind::ParallelOctave)
    );
}

#[test]
fn pad_five_voice_profile_solves_extended_chords() {
    let profile = VoiceRegisterProfile::pad_5();
    let config = SolverConfig::from_style(VoiceLeadingStyle::CinematicWide);
    let chords = vec![
        ChordSymbol::new("e1", 1, 0, 1920, pc(0), ChordQuality::Major9),
        ChordSymbol::new("e2", 2, 0, 1920, pc(9), ChordQuality::Minor9),
        ChordSymbol::new("e3", 3, 0, 1920, pc(5), ChordQuality::Add9),
        ChordSymbol::new("e4", 4, 0, 1920, pc(7), ChordQuality::Dominant9),
    ];

    let res = solve_progression(&chords, &profile, &config);
    assert!(res.is_ok());
    let Ok(solved) = res else {
        return;
    };

    assert_eq!(solved.summary.voice_count, 5);
    assert_eq!(solved.voicings.len(), 4);
    for v in &solved.voicings {
        assert_eq!(v.midi_notes.len(), 5);
    }
}
