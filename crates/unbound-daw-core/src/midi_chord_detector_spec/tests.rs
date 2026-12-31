use super::*;

fn make_notes(midi_notes: &[u8]) -> Vec<NoteEvent> {
    midi_notes
        .iter()
        .map(|&midi_note| NoteEvent {
            midi_note,
            velocity: 100,
            start_tick: 0,
            duration_ticks: PPQ,
        })
        .collect()
}

fn make_window_notes(midi_notes: &[u8], start_tick: u64, duration_ticks: u64) -> Vec<NoteEvent> {
    midi_notes
        .iter()
        .map(|&midi_note| NoteEvent {
            midi_note,
            velocity: 96,
            start_tick,
            duration_ticks,
        })
        .collect()
}

#[test]
fn detects_basic_triads_and_suspended_chords() -> Result<(), ChordDetectorError> {
    let c_maj = detect_chord(&make_notes(&[60, 64, 67]), false)?;
    assert_eq!(c_maj.root_pc, 0);
    assert_eq!(c_maj.quality, ChordQuality::Major);
    assert_eq!(c_maj.inversion, ChordInversion::RootPosition);
    assert_eq!(c_maj.symbol, "C");
    assert!(c_maj.description_zh.contains("大三和弦"));

    let a_min = detect_chord(&make_notes(&[57, 60, 64]), false)?;
    assert_eq!(a_min.root_pc, 9);
    assert_eq!(a_min.quality, ChordQuality::Minor);
    assert_eq!(a_min.symbol, "Am");

    let b_dim = detect_chord(&make_notes(&[59, 62, 65]), false)?;
    assert_eq!(b_dim.root_pc, 11);
    assert_eq!(b_dim.quality, ChordQuality::Diminished);
    assert_eq!(b_dim.symbol, "Bdim");

    let c_aug = detect_chord(&make_notes(&[60, 64, 68]), false)?;
    assert_eq!(c_aug.quality, ChordQuality::Augmented);

    let d_sus4 = detect_chord(&make_notes(&[62, 67, 69]), false)?;
    assert_eq!(d_sus4.root_pc, 2);
    assert_eq!(d_sus4.quality, ChordQuality::Sus4);
    assert_eq!(d_sus4.symbol, "Dsus4");

    let g_sus2 = detect_chord(&make_notes(&[67, 69, 74]), false)?;
    assert_eq!(g_sus2.root_pc, 7);
    assert_eq!(g_sus2.quality, ChordQuality::Sus2);
    assert_eq!(g_sus2.symbol, "Gsus2");

    Ok(())
}

#[test]
fn detects_seventh_and_extended_chords() -> Result<(), ChordDetectorError> {
    let cmaj7 = detect_chord(&make_notes(&[60, 64, 67, 71]), false)?;
    assert_eq!(cmaj7.root_pc, 0);
    assert_eq!(cmaj7.quality, ChordQuality::Major7);
    assert_eq!(cmaj7.symbol, "Cmaj7");
    assert!(cmaj7.description_zh.contains("大七和弦"));

    let g7 = detect_chord(&make_notes(&[55, 59, 62, 65]), false)?;
    assert_eq!(g7.root_pc, 7);
    assert_eq!(g7.quality, ChordQuality::Dominant7);
    assert_eq!(g7.symbol, "G7");

    let dm7 = detect_chord(&make_notes(&[50, 53, 57, 60]), false)?;
    assert_eq!(dm7.root_pc, 2);
    assert_eq!(dm7.quality, ChordQuality::Minor7);
    assert_eq!(dm7.symbol, "Dm7");

    let bm7b5 = detect_chord(&make_notes(&[59, 62, 65, 69]), false)?;
    assert_eq!(bm7b5.root_pc, 11);
    assert_eq!(bm7b5.quality, ChordQuality::HalfDiminished7);
    assert_eq!(bm7b5.symbol, "Bm7b5");

    let c9 = detect_chord(&make_notes(&[48, 52, 55, 58, 62]), false)?;
    assert_eq!(c9.root_pc, 0);
    assert_eq!(c9.quality, ChordQuality::Dominant9);
    assert_eq!(c9.symbol, "C9");

    let cmaj9 = detect_chord(&make_notes(&[48, 52, 55, 59, 62]), false)?;
    assert_eq!(cmaj9.root_pc, 0);
    assert_eq!(cmaj9.quality, ChordQuality::Major9);
    assert_eq!(cmaj9.symbol, "Cmaj9");

    let dm11 = detect_chord(&make_notes(&[50, 53, 57, 60, 64, 67]), false)?;
    assert_eq!(dm11.root_pc, 2);
    assert_eq!(dm11.quality, ChordQuality::Minor11);
    assert_eq!(dm11.symbol, "Dm11");

    let g13 = detect_chord(&make_notes(&[55, 59, 62, 65, 69, 76]), false)?;
    assert_eq!(g13.root_pc, 7);
    assert_eq!(g13.quality, ChordQuality::Dominant13);
    assert_eq!(g13.symbol, "G13");

    Ok(())
}

#[test]
fn detects_inversions_and_slash_bass() -> Result<(), ChordDetectorError> {
    let c_first = detect_chord(&make_notes(&[52, 60, 67]), false)?;
    assert_eq!(c_first.root_pc, 0);
    assert_eq!(c_first.bass_pc, 4);
    assert_eq!(c_first.quality, ChordQuality::Major);
    assert_eq!(c_first.inversion, ChordInversion::FirstInversion);
    assert_eq!(c_first.symbol, "C/E");
    assert!(c_first.description_zh.contains("第一转位"));

    let c_second = detect_chord(&make_notes(&[55, 60, 64]), false)?;
    assert_eq!(c_second.root_pc, 0);
    assert_eq!(c_second.bass_pc, 7);
    assert_eq!(c_second.quality, ChordQuality::Major);
    assert_eq!(c_second.inversion, ChordInversion::SecondInversion);
    assert_eq!(c_second.symbol, "C/G");

    let g7_third = detect_chord(&make_notes(&[53, 55, 59, 62]), false)?;
    assert_eq!(g7_third.root_pc, 7);
    assert_eq!(g7_third.bass_pc, 5);
    assert_eq!(g7_third.quality, ChordQuality::Dominant7);
    assert_eq!(g7_third.inversion, ChordInversion::ThirdInversion);
    assert_eq!(g7_third.symbol, "G7/F");

    Ok(())
}

#[test]
fn weighted_scoring_is_deterministic_and_disambiguates_passing_tone()
-> Result<(), ChordDetectorError> {
    let mut notes = make_notes(&[48, 52, 55, 60]);
    notes.push(NoteEvent {
        midi_note: 62,
        velocity: 20,
        start_tick: 0,
        duration_ticks: 120,
    });

    let first = detect_chord(&notes, false)?;
    let second = detect_chord(&notes, false)?;
    assert_eq!(first, second);
    assert_eq!(first.root_pc, 0);
    assert_eq!(first.quality, ChordQuality::Major);
    assert!(first.confidence_permille >= 650);

    let candidates = detect_chord_candidates(&notes, false, 5)?;
    assert_eq!(candidates.len(), 5);
    assert!(candidates[0].score >= candidates[1].score);
    assert_eq!(candidates[0].symbol, "C");

    Ok(())
}

#[test]
fn analyzes_diatonic_and_chromatic_roman_numerals() -> Result<(), ChordDetectorError> {
    let c_major = KeySignature::new(0, KeyMode::Major)?;
    let i_chord = detect_chord(&make_notes(&[60, 64, 67]), false)?;
    let r_i = analyze_roman_numeral(&i_chord, c_major);
    assert_eq!(r_i.roman, "I");
    assert_eq!(r_i.degree, 1);
    assert!(r_i.is_diatonic);
    assert_eq!(r_i.function, HarmonicFunction::Tonic);

    let ii7_chord = detect_chord(&make_notes(&[50, 53, 57, 60]), false)?;
    let r_ii7 = analyze_roman_numeral(&ii7_chord, c_major);
    assert_eq!(r_ii7.roman, "ii7");
    assert_eq!(r_ii7.degree, 2);
    assert!(r_ii7.is_diatonic);
    assert_eq!(r_ii7.function, HarmonicFunction::Subdominant);

    let v7_chord = detect_chord(&make_notes(&[55, 59, 62, 65]), false)?;
    let r_v7 = analyze_roman_numeral(&v7_chord, c_major);
    assert_eq!(r_v7.roman, "V7");
    assert_eq!(r_v7.degree, 5);
    assert!(r_v7.is_diatonic);
    assert_eq!(r_v7.function, HarmonicFunction::Dominant);

    let bb_maj = detect_chord(&make_notes(&[58, 62, 65]), true)?;
    let r_bvii = analyze_roman_numeral(&bb_maj, c_major);
    assert_eq!(r_bvii.roman, "bVII");
    assert!(!r_bvii.is_diatonic);
    assert_eq!(r_bvii.function, HarmonicFunction::Secondary);

    let a_harm_minor = KeySignature::new(9, KeyMode::HarmonicMinor)?;
    let e7_chord = detect_chord(&make_notes(&[52, 56, 59, 62]), false)?;
    let r_v7_minor = analyze_roman_numeral(&e7_chord, a_harm_minor);
    assert_eq!(r_v7_minor.roman, "V7");
    assert!(r_v7_minor.is_diatonic);
    assert_eq!(r_v7_minor.function, HarmonicFunction::Dominant);

    Ok(())
}

#[test]
fn debounces_progression_and_analyzes_note_stream() -> Result<(), ChordDetectorError> {
    let mut notes = Vec::new();
    notes.extend(make_window_notes(&[48, 52, 55, 59], 0, PPQ * 4));
    notes.extend(make_window_notes(&[50, 53, 57, 60], PPQ * 4, PPQ * 4));
    notes.extend(make_window_notes(&[55, 59, 62, 65], PPQ * 8, PPQ * 4));
    notes.extend(make_window_notes(&[48, 52, 55, 59], PPQ * 12, PPQ * 4));

    let key = KeySignature::new(0, KeyMode::Major)?;
    let config = DebounceConfig {
        min_duration_ticks: PPQ * 2,
        min_confidence_permille: 450,
        fill_short_gaps_ticks: PPQ / 2,
    };
    let segments = analyze_progression_from_notes(&notes, PPQ, config, Some(key))?;
    assert_eq!(segments.len(), 4);
    assert_eq!(segments[0].detection.symbol, "Cmaj7");
    assert_eq!(segments[1].detection.symbol, "Dm7");
    assert_eq!(segments[2].detection.symbol, "G7");
    assert_eq!(segments[3].detection.symbol, "Cmaj7");
    assert_eq!(segments[0].frame_count, 4);
    assert_eq!(segments[0].duration_ticks(), PPQ * 4);
    assert_eq!(
        segments[2]
            .roman_analysis
            .as_ref()
            .map(|r| r.roman.as_str()),
        Some("V7")
    );

    let c_det = detect_chord(&make_notes(&[48, 52, 55]), false)?;
    let blip_det = detect_chord(&make_notes(&[49, 53, 56]), false)?;
    let frames = vec![
        ChordFrame {
            start_tick: 0,
            end_tick: PPQ,
            detection: Some(c_det.clone()),
        },
        ChordFrame {
            start_tick: PPQ,
            end_tick: PPQ + 240,
            detection: Some(blip_det),
        },
        ChordFrame {
            start_tick: PPQ + 240,
            end_tick: PPQ * 3,
            detection: Some(c_det),
        },
    ];
    let debounced = debounce_progression(
        &frames,
        DebounceConfig {
            min_duration_ticks: PPQ / 2,
            min_confidence_permille: 300,
            fill_short_gaps_ticks: 480,
        },
        Some(key),
    )?;
    assert_eq!(debounced.len(), 1);
    assert_eq!(debounced[0].start_tick, 0);
    assert_eq!(debounced[0].end_tick, PPQ * 3);
    assert_eq!(debounced[0].detection.symbol, "C");

    Ok(())
}

#[test]
fn reports_simplified_chinese_errors_on_invalid_inputs() {
    let err_empty = detect_chord(&[], false);
    assert!(matches!(err_empty, Err(ChordDetectorError::EmptyNoteSet)));
    if let Err(err) = err_empty {
        assert!(err.to_string().contains("音符集合为空"));
    }

    let err_note = detect_chord(
        &[NoteEvent {
            midi_note: 128,
            velocity: 100,
            start_tick: 0,
            duration_ticks: PPQ,
        }],
        false,
    );
    assert!(matches!(
        err_note,
        Err(ChordDetectorError::InvalidMidiNote { note: 128 })
    ));

    let err_key = KeySignature::new(12, KeyMode::Major);
    assert!(matches!(
        err_key,
        Err(ChordDetectorError::InvalidPitchClass { pitch_class: 12 })
    ));

    let err_window = analyze_progression_from_notes(
        &make_notes(&[60, 64, 67]),
        0,
        DebounceConfig::default(),
        None,
    );
    assert!(matches!(
        err_window,
        Err(ChordDetectorError::InvalidWindowSize { window_ticks: 0 })
    ));

    let err_range = debounce_progression(
        &[ChordFrame {
            start_tick: 480,
            end_tick: 480,
            detection: None,
        }],
        DebounceConfig::default(),
        None,
    );
    assert!(matches!(
        err_range,
        Err(ChordDetectorError::InvalidFrameRange {
            start_tick: 480,
            end_tick: 480
        })
    ));
}
