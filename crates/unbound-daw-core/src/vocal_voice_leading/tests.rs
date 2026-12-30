use crate::timebase::{PPQ, Tick};
use crate::vocal_voice_leading::{
    ALTO_RANGE, BASS_RANGE, ChordSpan, KeyContext, LeadPitchPoint, MAX_UPPER_VOICE_SPACING,
    PENALTY_HIDDEN_FIFTH_OCTAVE, PENALTY_PARALLEL_FIFTH, PENALTY_PARALLEL_OCTAVE,
    PENALTY_UNRESOLVED_LEADING_TONE, SOPRANO_RANGE, TENOR_RANGE, VoiceLeadingError,
    VoiceLeadingRequest, VoiceLeadingSolution, VoiceMode, VoiceWeights, evaluate_transition,
    is_hidden_fifth_or_octave, is_parallel_fifth, is_parallel_octave, solve_voice_leading,
};

fn mask_from_pcs(pcs: &[u8]) -> u16 {
    let mut mask = 0u16;
    for &pc in pcs {
        mask |= 1u16 << (pc % 12);
    }
    mask
}

fn major_triad(bar: u64, root: u8) -> ChordSpan {
    let bar_ticks = PPQ * 4;
    ChordSpan::new(
        Tick::new(bar * bar_ticks),
        Tick::new((bar + 1) * bar_ticks),
        root % 12,
        mask_from_pcs(&[root, root + 4, root + 7]),
    )
}

fn minor_triad(bar: u64, root: u8) -> ChordSpan {
    let bar_ticks = PPQ * 4;
    ChordSpan::new(
        Tick::new(bar * bar_ticks),
        Tick::new((bar + 1) * bar_ticks),
        root % 12,
        mask_from_pcs(&[root, root + 3, root + 7]),
    )
}

fn dominant_seventh(bar: u64, root: u8) -> ChordSpan {
    let bar_ticks = PPQ * 4;
    ChordSpan::new(
        Tick::new(bar * bar_ticks),
        Tick::new((bar + 1) * bar_ticks),
        root % 12,
        mask_from_pcs(&[root, root + 4, root + 7, root + 10]),
    )
}

fn assert_clean_solution(solution: &VoiceLeadingSolution, chords: &[ChordSpan]) {
    assert_eq!(solution.voicings.len(), chords.len());
    assert_eq!(solution.diagnostics.parallel_fifths, 0);
    assert_eq!(solution.diagnostics.parallel_octaves, 0);
    assert_eq!(solution.diagnostics.voice_crossings, 0);

    let expected_voices = solution.mode.voice_count();
    let parts = solution.mode.parts();
    assert_eq!(solution.voice_parts, parts);

    for (voiced, chord) in solution.voicings.iter().zip(chords.iter()) {
        assert_eq!(voiced.midi_notes.len(), expected_voices);
        for (&note, &part) in voiced.midi_notes.iter().zip(parts.iter()) {
            assert!(part.range().contains(note));
            assert!(chord.contains_pc(note % 12));
        }
        for pair in voiced.midi_notes.windows(2) {
            assert!(pair[0] >= pair[1]);
        }
        match solution.mode {
            VoiceMode::FourPartSatb => {
                assert!(SOPRANO_RANGE.contains(voiced.midi_notes[0]));
                assert!(ALTO_RANGE.contains(voiced.midi_notes[1]));
                assert!(TENOR_RANGE.contains(voiced.midi_notes[2]));
                assert!(BASS_RANGE.contains(voiced.midi_notes[3]));
                assert!(voiced.midi_notes[0] - voiced.midi_notes[1] <= MAX_UPPER_VOICE_SPACING);
                assert!(voiced.midi_notes[1] - voiced.midi_notes[2] <= MAX_UPPER_VOICE_SPACING);
            }
            VoiceMode::EightPartChoir => {
                assert!(voiced.midi_notes[0] - voiced.midi_notes[1] <= MAX_UPPER_VOICE_SPACING);
                assert!(voiced.midi_notes[1] - voiced.midi_notes[2] <= MAX_UPPER_VOICE_SPACING);
                assert!(voiced.midi_notes[2] - voiced.midi_notes[3] <= MAX_UPPER_VOICE_SPACING);
                assert!(voiced.midi_notes[3] - voiced.midi_notes[4] <= MAX_UPPER_VOICE_SPACING);
            }
        }
    }
}

#[test]
fn prog_i_v_vi_iv_satb_clean_counterpoint() {
    let chords = vec![
        major_triad(0, 0),
        major_triad(1, 7),
        minor_triad(2, 9),
        major_triad(3, 5),
    ];
    let req = VoiceLeadingRequest::new(VoiceMode::FourPartSatb, chords.clone())
        .with_key(KeyContext::new(0, false));
    let sol = solve_voice_leading(&req);
    assert!(sol.is_ok());
    if let Ok(solution) = sol {
        assert_clean_solution(&solution, &chords);
    }
}

#[test]
fn prog_ii_v_i_satb_clean_counterpoint() {
    let chords = vec![minor_triad(0, 2), dominant_seventh(1, 7), major_triad(2, 0)];
    let req = VoiceLeadingRequest::new(VoiceMode::FourPartSatb, chords.clone())
        .with_key(KeyContext::new(0, false));
    let sol = solve_voice_leading(&req);
    assert!(sol.is_ok());
    if let Ok(solution) = sol {
        assert_clean_solution(&solution, &chords);
        assert_eq!(solution.unresolved_leading_tones, 0);
    }
}

#[test]
fn prog_c_harmonic_minor_i_iv_v_i_satb_clean_counterpoint() {
    let chords = vec![
        minor_triad(0, 0),
        minor_triad(1, 5),
        major_triad(2, 7),
        minor_triad(3, 0),
    ];
    let req = VoiceLeadingRequest::new(VoiceMode::FourPartSatb, chords.clone())
        .with_key(KeyContext::new(0, true));
    let sol = solve_voice_leading(&req);
    assert!(sol.is_ok());
    if let Ok(solution) = sol {
        assert_clean_solution(&solution, &chords);
    }
}

#[test]
fn prog_a_minor_i_vii_vi_v_satb_clean_counterpoint() {
    let chords = vec![
        minor_triad(0, 9),
        major_triad(1, 7),
        major_triad(2, 5),
        major_triad(3, 4),
    ];
    let req = VoiceLeadingRequest::new(VoiceMode::FourPartSatb, chords.clone())
        .with_key(KeyContext::new(9, true));
    let sol = solve_voice_leading(&req);
    assert!(sol.is_ok());
    if let Ok(solution) = sol {
        assert_clean_solution(&solution, &chords);
    }
}

#[test]
fn prog_g_major_circle_of_fifths_satb_clean_counterpoint() {
    let chords = vec![
        major_triad(0, 7),
        minor_triad(1, 4),
        minor_triad(2, 9),
        major_triad(3, 2),
        major_triad(4, 7),
    ];
    let req = VoiceLeadingRequest::new(VoiceMode::FourPartSatb, chords.clone())
        .with_key(KeyContext::new(7, false));
    let sol = solve_voice_leading(&req);
    assert!(sol.is_ok());
    if let Ok(solution) = sol {
        assert_clean_solution(&solution, &chords);
    }
}

#[test]
fn prog_f_major_with_lead_vocal_track_satb_clean_counterpoint() {
    let chords = vec![
        major_triad(0, 5),
        major_triad(1, 10),
        minor_triad(2, 7),
        major_triad(3, 0),
        major_triad(4, 5),
    ];
    let bar_ticks = PPQ * 4;
    let lead = vec![
        LeadPitchPoint {
            tick: Tick::new(0),
            midi_note: 72,
        },
        LeadPitchPoint {
            tick: Tick::new(bar_ticks),
            midi_note: 74,
        },
        LeadPitchPoint {
            tick: Tick::new(bar_ticks * 2),
            midi_note: 74,
        },
        LeadPitchPoint {
            tick: Tick::new(bar_ticks * 3),
            midi_note: 76,
        },
        LeadPitchPoint {
            tick: Tick::new(bar_ticks * 4),
            midi_note: 77,
        },
    ];
    let req = VoiceLeadingRequest::new(VoiceMode::FourPartSatb, chords.clone())
        .with_key(KeyContext::new(5, false))
        .with_lead_pitch_track(lead);
    let sol = solve_voice_leading(&req);
    assert!(sol.is_ok());
    if let Ok(solution) = sol {
        assert_clean_solution(&solution, &chords);
    }
}

#[test]
fn prog_eight_part_choir_16_bars_clean_counterpoint() {
    let mut chords = Vec::with_capacity(16);
    for rep in 0u64..4 {
        let base = rep * 4;
        chords.push(major_triad(base, 0));
        chords.push(major_triad(base + 1, 7));
        chords.push(minor_triad(base + 2, 9));
        chords.push(major_triad(base + 3, 5));
    }
    let req = VoiceLeadingRequest::new(VoiceMode::EightPartChoir, chords.clone())
        .with_key(KeyContext::new(0, false));
    let sol = solve_voice_leading(&req);
    assert!(sol.is_ok());
    if let Ok(solution) = sol {
        assert_clean_solution(&solution, &chords);
    }
}

#[test]
fn determinism_100_runs_byte_identical() {
    let chords = vec![
        major_triad(0, 0),
        major_triad(1, 7),
        minor_triad(2, 9),
        major_triad(3, 5),
        minor_triad(4, 2),
        dominant_seventh(5, 7),
        major_triad(6, 0),
    ];

    for mode in [VoiceMode::FourPartSatb, VoiceMode::EightPartChoir] {
        let req =
            VoiceLeadingRequest::new(mode, chords.clone()).with_key(KeyContext::new(0, false));
        let first = solve_voice_leading(&req);
        assert!(first.is_ok());
        let Ok(first_sol) = first else { return };
        let baseline_bytes = serde_json::to_vec(&first_sol);
        assert!(baseline_bytes.is_ok());
        let Ok(baseline) = baseline_bytes else { return };

        for _ in 0..100 {
            let next = solve_voice_leading(&req);
            assert!(next.is_ok());
            if let Ok(sol) = next {
                let bytes = serde_json::to_vec(&sol);
                assert_eq!(bytes.ok().as_deref(), Some(baseline.as_slice()));
            }
        }
    }
}

#[test]
fn penalty_model_exact_weights_and_rules() {
    assert_eq!(PENALTY_PARALLEL_FIFTH, 500);
    assert_eq!(PENALTY_PARALLEL_OCTAVE, 600);
    assert_eq!(PENALTY_HIDDEN_FIFTH_OCTAVE, 150);
    assert_eq!(PENALTY_UNRESOLVED_LEADING_TONE, 120);

    assert!(is_parallel_fifth(67, 69, 60, 62));
    assert!(!is_parallel_fifth(67, 67, 60, 60));
    assert!(!is_parallel_fifth(67, 65, 60, 62));

    assert!(is_parallel_octave(72, 74, 60, 62));
    assert!(!is_parallel_octave(72, 72, 60, 60));
    assert!(!is_parallel_octave(72, 74, 60, 58));

    assert!(is_hidden_fifth_or_octave(64, 69, 55, 62));
    assert!(!is_hidden_fifth_or_octave(67, 69, 55, 62));

    let prev_chord = major_triad(0, 7);
    let curr_chord = major_triad(1, 0);
    let key = Some(KeyContext::new(0, false));
    let weights = [1, 1, 1, 1];

    let eval_p5 = evaluate_transition(
        &[67, 64, 60, 48],
        &[69, 65, 62, 50],
        &weights,
        major_triad(0, 0),
        minor_triad(1, 2),
        None,
    );
    assert!(eval_p5.parallel_fifths >= 1);
    assert!(eval_p5.cost >= PENALTY_PARALLEL_FIFTH);

    let eval_p8 = evaluate_transition(
        &[72, 64, 60, 48],
        &[74, 65, 62, 50],
        &weights,
        major_triad(0, 0),
        minor_triad(1, 2),
        None,
    );
    assert!(eval_p8.parallel_octaves >= 1);
    assert!(eval_p8.cost >= PENALTY_PARALLEL_OCTAVE);

    let eval_lt = evaluate_transition(
        &[71, 67, 62, 55],
        &[67, 64, 60, 48],
        &weights,
        prev_chord,
        curr_chord,
        key,
    );
    assert_eq!(eval_lt.unresolved_leading_tones, 1);
    assert!(eval_lt.cost >= PENALTY_UNRESOLVED_LEADING_TONE);
}

#[test]
fn validation_errors_reject_invalid_inputs() {
    let empty_req = VoiceLeadingRequest::new(VoiceMode::FourPartSatb, Vec::new());
    assert_eq!(
        solve_voice_leading(&empty_req),
        Err(VoiceLeadingError::EmptyProgression)
    );

    let bad_span = ChordSpan::new(Tick::new(960), Tick::new(960), 0, mask_from_pcs(&[0, 4, 7]));
    let bad_span_req = VoiceLeadingRequest::new(VoiceMode::FourPartSatb, vec![bad_span]);
    assert!(matches!(
        solve_voice_leading(&bad_span_req),
        Err(VoiceLeadingError::InvalidTickSpan { index: 0, .. })
    ));

    let overlap_req = VoiceLeadingRequest::new(
        VoiceMode::FourPartSatb,
        vec![
            ChordSpan::new(Tick::new(0), Tick::new(1000), 0, mask_from_pcs(&[0, 4, 7])),
            ChordSpan::new(
                Tick::new(500),
                Tick::new(2000),
                7,
                mask_from_pcs(&[7, 11, 2]),
            ),
        ],
    );
    assert!(matches!(
        solve_voice_leading(&overlap_req),
        Err(VoiceLeadingError::OverlappingOrUnsortedSpans { index: 1, .. })
    ));

    let bad_mask_req = VoiceLeadingRequest::new(
        VoiceMode::FourPartSatb,
        vec![ChordSpan::new(Tick::new(0), Tick::new(960), 0, 0)],
    );
    assert!(matches!(
        solve_voice_leading(&bad_mask_req),
        Err(VoiceLeadingError::InvalidChordMask { index: 0, mask: 0 })
    ));

    let zero_weight_req =
        VoiceLeadingRequest::new(VoiceMode::FourPartSatb, vec![major_triad(0, 0)]).with_weights(
            VoiceWeights {
                soprano: 0,
                alto: 10,
                tenor: 10,
                bass: 8,
            },
        );
    assert_eq!(
        solve_voice_leading(&zero_weight_req),
        Err(VoiceLeadingError::ZeroVoiceWeight)
    );
}

#[test]
fn source_hygiene_guard() {
    let module_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("vocal_voice_leading");
    let entries = std::fs::read_dir(&module_dir);
    assert!(entries.is_ok());
    let Ok(entries) = entries else { return };

    let slash_slash = concat!("/", "/");
    let slash_star = concat!("/", "*");
    let kw_u = concat!("un", "safe");
    let kw_e = concat!("ex", "tern");
    let kw_hm = concat!("Hash", "Map");
    let kw_hs = concat!("Hash", "Set");
    let call_uw = concat!(".un", "wrap(");
    let call_ex = concat!(".ex", "pect(");
    let macro_p = concat!("pa", "nic!");

    let mut checked_files = 0usize;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) != Some("rs") {
            continue;
        }
        checked_files += 1;
        let is_tests = path.file_name().and_then(|s| s.to_str()) == Some("tests.rs");
        let Ok(content) = std::fs::read_to_string(&path) else {
            continue;
        };
        assert!(!content.contains(slash_slash), "line comment in {:?}", path);
        assert!(!content.contains(slash_star), "block comment in {:?}", path);
        assert!(!content.contains(kw_u), "forbidden kw_u in {:?}", path);
        assert!(!content.contains(kw_e), "forbidden kw_e in {:?}", path);
        assert!(!content.contains(kw_hm), "forbidden kw_hm in {:?}", path);
        assert!(!content.contains(kw_hs), "forbidden kw_hs in {:?}", path);
        if !is_tests {
            assert!(
                !content.contains(call_uw),
                "forbidden call_uw in {:?}",
                path
            );
            assert!(
                !content.contains(call_ex),
                "forbidden call_ex in {:?}",
                path
            );
            assert!(
                !content.contains(macro_p),
                "forbidden macro_p in {:?}",
                path
            );
        }
    }
    assert!(checked_files >= 6);
}
