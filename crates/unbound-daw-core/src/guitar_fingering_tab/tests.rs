use std::collections::BTreeSet;
use std::fs;
use std::path::Path;
use std::time::Instant;

use super::{
    BendPoint, FingeringCostWeights, FingeringStylePreset, FretPosition, GP_EXCHANGE_FORMAT_HEADER,
    GuitarFingeringTabError, GuitarTechnique, GuitarTuningPreset, HarmonicKind,
    InstrumentStringKind, MidiFingeringInputEvent, NoteDuration, SlideKind, StringTuningProfile,
    StrumDirection, TabBeat, TabDocument, TabMeasure, TabNoteEvent, TabTrack, decode_gp_style_tab,
    encode_gp_style_tab, export_ascii_tab, optimize_midi_fingering, parse_ascii_tab,
};

fn single_events(pitches: &[u8]) -> Vec<MidiFingeringInputEvent> {
    pitches
        .iter()
        .enumerate()
        .map(|(idx, &p)| MidiFingeringInputEvent {
            event_id: (idx as u64) + 1,
            start_tick: (idx as u64) * 240,
            duration_ticks: 240,
            pitches: vec![p],
            prefer_legato_from_prev: false,
        })
        .collect()
}

fn verify_assigned_pitches(
    events: &[MidiFingeringInputEvent],
    tuning: &StringTuningProfile,
    assigned: &[Vec<FretPosition>],
) {
    assert_eq!(events.len(), assigned.len());
    for (event, positions) in events.iter().zip(assigned.iter()) {
        let expected: BTreeSet<u8> = event.pitches.iter().copied().collect();
        let actual: BTreeSet<u8> = positions
            .iter()
            .filter_map(|&pos| tuning.pitch_at(pos))
            .collect();
        assert_eq!(expected, actual, "event {} pitch mismatch", event.event_id);
        let unique_strings: BTreeSet<u8> = positions.iter().map(|p| p.string_index).collect();
        assert_eq!(
            unique_strings.len(),
            positions.len(),
            "event {} duplicate string assignment",
            event.event_id
        );
    }
}

#[test]
fn dp_single_note_scales_across_presets() -> Result<(), GuitarFingeringTabError> {
    let tuning = StringTuningProfile::from_preset(GuitarTuningPreset::StandardSix);
    let c_major_scale = [48, 50, 52, 53, 55, 57, 59, 60, 62, 64, 65, 67];
    let events = single_events(&c_major_scale);

    for preset in [
        FingeringStylePreset::Balanced,
        FingeringStylePreset::OpenPosition,
        FingeringStylePreset::HighFretLead,
        FingeringStylePreset::ShredEconomy,
        FingeringStylePreset::BassGroove,
    ] {
        let sol = optimize_midi_fingering(&events, &tuning, preset.weights())?;
        assert!(sol.unplayable_event_ids.is_empty());
        assert!(sol.max_fret_span_used <= 4);
        verify_assigned_pitches(&events, &tuning, &sol.assigned_positions);
    }

    let open_sol = optimize_midi_fingering(
        &events,
        &tuning,
        FingeringStylePreset::OpenPosition.weights(),
    )?;
    let high_sol = optimize_midi_fingering(
        &events,
        &tuning,
        FingeringStylePreset::HighFretLead.weights(),
    )?;
    let open_avg_fret: f32 = open_sol
        .assigned_positions
        .iter()
        .flatten()
        .map(|p| f32::from(p.fret))
        .sum::<f32>()
        / (c_major_scale.len() as f32);
    let high_avg_fret: f32 = high_sol
        .assigned_positions
        .iter()
        .flatten()
        .map(|p| f32::from(p.fret))
        .sum::<f32>()
        / (c_major_scale.len() as f32);
    assert!(open_avg_fret < high_avg_fret);
    Ok(())
}

#[test]
fn dp_open_position_arpeggios_prefer_open_strings() -> Result<(), GuitarFingeringTabError> {
    let tuning = StringTuningProfile::from_preset(GuitarTuningPreset::StandardSix);
    let e_minor_arpeggio = [40, 47, 52, 55, 59, 64, 59, 55, 52, 47, 40];
    let events = single_events(&e_minor_arpeggio);
    let sol = optimize_midi_fingering(
        &events,
        &tuning,
        FingeringStylePreset::OpenPosition.weights(),
    )?;
    verify_assigned_pitches(&events, &tuning, &sol.assigned_positions);
    let open_hits = sol
        .assigned_positions
        .iter()
        .flatten()
        .filter(|p| p.fret == 0)
        .count();
    assert!(open_hits >= 7, "expected >= 7 open notes, got {open_hits}");
    Ok(())
}

#[test]
fn dp_six_string_barre_chords_respect_ergonomic_span() -> Result<(), GuitarFingeringTabError> {
    let tuning = StringTuningProfile::from_preset(GuitarTuningPreset::StandardSix);
    let chords = [
        vec![41, 48, 53, 57, 60, 65],
        vec![43, 50, 55, 59, 62, 67],
        vec![45, 52, 57, 60, 64, 69],
        vec![40, 47, 52, 56, 59, 64],
    ];
    let events: Vec<MidiFingeringInputEvent> = chords
        .iter()
        .enumerate()
        .map(|(i, pitches)| MidiFingeringInputEvent {
            event_id: (i as u64) + 1,
            start_tick: (i as u64) * 960,
            duration_ticks: 960,
            pitches: pitches.clone(),
            prefer_legato_from_prev: false,
        })
        .collect();

    let sol = optimize_midi_fingering(&events, &tuning, FingeringStylePreset::Balanced.weights())?;
    assert!(sol.unplayable_event_ids.is_empty());
    assert!(sol.max_fret_span_used <= 4);
    verify_assigned_pitches(&events, &tuning, &sol.assigned_positions);
    Ok(())
}

#[test]
fn dp_cross_string_arpeggio_minimizes_shifts() -> Result<(), GuitarFingeringTabError> {
    let tuning = StringTuningProfile::from_preset(GuitarTuningPreset::StandardSix);
    let arpeggio = [45, 52, 57, 60, 64, 69, 64, 60, 57, 52, 45];
    let events = single_events(&arpeggio);
    let sol = optimize_midi_fingering(
        &events,
        &tuning,
        FingeringStylePreset::ShredEconomy.weights(),
    )?;
    assert!(sol.unplayable_event_ids.is_empty());
    assert!(sol.hand_position_shifts <= 2);
    verify_assigned_pitches(&events, &tuning, &sol.assigned_positions);
    Ok(())
}

#[test]
fn dp_capo_five_enforces_minimum_fret_and_open_capo() -> Result<(), GuitarFingeringTabError> {
    let tuning = StringTuningProfile::from_preset(GuitarTuningPreset::StandardSix).with_capo(5)?;
    let pitches = [45, 50, 55, 60, 64, 69, 72, 74];
    let events = single_events(&pitches);
    let sol = optimize_midi_fingering(
        &events,
        &tuning,
        FingeringStylePreset::OpenPosition.weights(),
    )?;
    assert!(sol.unplayable_event_ids.is_empty());
    verify_assigned_pitches(&events, &tuning, &sol.assigned_positions);
    for pos in sol.assigned_positions.iter().flatten() {
        assert!(pos.fret >= 5, "capo 5 violated at fret {}", pos.fret);
    }
    let capo_open_hits = sol
        .assigned_positions
        .iter()
        .flatten()
        .filter(|p| p.fret == 5)
        .count();
    assert!(capo_open_hits >= 5);

    let below_capo = single_events(&[40, 44]);
    let below_sol = optimize_midi_fingering(
        &below_capo,
        &tuning,
        FingeringStylePreset::Balanced.weights(),
    )?;
    assert_eq!(below_sol.unplayable_event_ids, vec![1, 2]);
    Ok(())
}

#[test]
fn dp_same_string_legato_and_slide_constraints() -> Result<(), GuitarFingeringTabError> {
    let tuning = StringTuningProfile::from_preset(GuitarTuningPreset::StandardSix);
    let events = vec![
        MidiFingeringInputEvent {
            event_id: 1,
            start_tick: 0,
            duration_ticks: 240,
            pitches: vec![55],
            prefer_legato_from_prev: false,
        },
        MidiFingeringInputEvent {
            event_id: 2,
            start_tick: 240,
            duration_ticks: 240,
            pitches: vec![57],
            prefer_legato_from_prev: true,
        },
        MidiFingeringInputEvent {
            event_id: 3,
            start_tick: 480,
            duration_ticks: 240,
            pitches: vec![59],
            prefer_legato_from_prev: true,
        },
        MidiFingeringInputEvent {
            event_id: 4,
            start_tick: 720,
            duration_ticks: 240,
            pitches: vec![64],
            prefer_legato_from_prev: true,
        },
    ];

    let sol = optimize_midi_fingering(&events, &tuning, FingeringStylePreset::Balanced.weights())?;
    verify_assigned_pitches(&events, &tuning, &sol.assigned_positions);
    let s0 = sol.assigned_positions[0][0].string_index;
    assert_eq!(sol.assigned_positions[1][0].string_index, s0);
    assert_eq!(sol.assigned_positions[2][0].string_index, s0);
    assert_eq!(sol.assigned_positions[3][0].string_index, s0);
    Ok(())
}

#[test]
fn dp_multi_string_tunings_and_bass_walking_lines() -> Result<(), GuitarFingeringTabError> {
    let cases: &[(GuitarTuningPreset, FingeringStylePreset, &[u8])] = &[
        (
            GuitarTuningPreset::SevenStringStandard,
            FingeringStylePreset::Balanced,
            &[35, 36, 38, 40, 42, 43, 45, 47],
        ),
        (
            GuitarTuningPreset::SevenStringDropA,
            FingeringStylePreset::ShredEconomy,
            &[33, 35, 36, 38, 40, 45, 48, 50],
        ),
        (
            GuitarTuningPreset::EightStringStandard,
            FingeringStylePreset::Balanced,
            &[30, 32, 33, 35, 37, 40, 42, 45],
        ),
        (
            GuitarTuningPreset::BassFourStandard,
            FingeringStylePreset::BassGroove,
            &[28, 31, 33, 35, 36, 38, 40, 43],
        ),
        (
            GuitarTuningPreset::BassFiveStandard,
            FingeringStylePreset::BassGroove,
            &[23, 26, 28, 30, 33, 35, 38, 40],
        ),
        (
            GuitarTuningPreset::BassSixStandard,
            FingeringStylePreset::BassGroove,
            &[23, 28, 33, 38, 43, 48, 50, 52],
        ),
        (
            GuitarTuningPreset::DropD,
            FingeringStylePreset::OpenPosition,
            &[38, 45, 50, 53, 55, 57, 62, 65],
        ),
        (
            GuitarTuningPreset::Dadgad,
            FingeringStylePreset::OpenPosition,
            &[38, 45, 50, 55, 57, 62, 64, 67],
        ),
        (
            GuitarTuningPreset::OpenG,
            FingeringStylePreset::OpenPosition,
            &[38, 43, 50, 55, 59, 62, 64, 67],
        ),
        (
            GuitarTuningPreset::OpenD,
            FingeringStylePreset::OpenPosition,
            &[38, 45, 50, 54, 57, 62, 66, 69],
        ),
        (
            GuitarTuningPreset::HalfStepDown,
            FingeringStylePreset::Balanced,
            &[39, 44, 49, 54, 58, 63, 66, 68],
        ),
    ];

    for &(tuning_preset, style_preset, pitches) in cases {
        let tuning = StringTuningProfile::from_preset(tuning_preset);
        let events = single_events(pitches);
        let sol = optimize_midi_fingering(&events, &tuning, style_preset.weights())?;
        assert!(
            sol.unplayable_event_ids.is_empty(),
            "preset {:?} had unplayable notes",
            tuning_preset
        );
        assert!(sol.max_fret_span_used <= 4);
        verify_assigned_pitches(&events, &tuning, &sol.assigned_positions);
    }
    Ok(())
}

#[test]
fn dp_unplayable_and_validation_errors() -> Result<(), GuitarFingeringTabError> {
    let tuning = StringTuningProfile::from_preset(GuitarTuningPreset::StandardSix);
    let events = vec![
        MidiFingeringInputEvent {
            event_id: 10,
            start_tick: 0,
            duration_ticks: 240,
            pitches: vec![20],
            prefer_legato_from_prev: false,
        },
        MidiFingeringInputEvent {
            event_id: 11,
            start_tick: 240,
            duration_ticks: 240,
            pitches: vec![40, 45, 50, 55, 59, 64, 67],
            prefer_legato_from_prev: false,
        },
        MidiFingeringInputEvent {
            event_id: 12,
            start_tick: 480,
            duration_ticks: 240,
            pitches: vec![52],
            prefer_legato_from_prev: false,
        },
    ];

    let sol = optimize_midi_fingering(&events, &tuning, FingeringStylePreset::Balanced.weights())?;
    assert_eq!(sol.unplayable_event_ids, vec![10, 11]);
    assert_eq!(sol.assigned_positions[2].len(), 1);
    assert_eq!(tuning.pitch_at(sol.assigned_positions[2][0]), Some(52));

    let bad_weights = FingeringCostWeights {
        fret_span_weight: -1.0,
        ..FingeringCostWeights::default()
    };
    assert!(optimize_midi_fingering(&events, &tuning, bad_weights).is_err());

    let nan_weights = FingeringCostWeights {
        position_shift_weight: f32::NAN,
        ..FingeringCostWeights::default()
    };
    assert!(optimize_midi_fingering(&events, &tuning, nan_weights).is_err());
    Ok(())
}

#[test]
fn dp_500_note_phrase_performance_and_determinism() -> Result<(), GuitarFingeringTabError> {
    let tuning = StringTuningProfile::from_preset(GuitarTuningPreset::StandardSix);
    let motif = [
        vec![40, 47, 52],
        vec![52],
        vec![55],
        vec![57],
        vec![59],
        vec![64],
        vec![67],
        vec![64],
        vec![60, 64, 67],
        vec![59],
    ];
    let mut events = Vec::with_capacity(500);
    for idx in 0..500usize {
        let base = &motif[idx % motif.len()];
        let transpose = u8::try_from((idx / 50) % 5).unwrap_or(0);
        let pitches: Vec<u8> = base.iter().map(|&p| p + transpose).collect();
        events.push(MidiFingeringInputEvent {
            event_id: (idx as u64) + 1,
            start_tick: (idx as u64) * 120,
            duration_ticks: 120,
            pitches,
            prefer_legato_from_prev: idx % 7 == 3,
        });
    }

    let weights = FingeringStylePreset::Balanced.weights();
    let start = Instant::now();
    let first = optimize_midi_fingering(&events, &tuning, weights)?;
    let elapsed_ms = start.elapsed().as_secs_f64() * 1000.0;

    assert!(
        elapsed_ms < 25.0,
        "500-note DP took {elapsed_ms:.2} ms (limit < 25 ms)"
    );
    assert!(first.unplayable_event_ids.is_empty());
    verify_assigned_pitches(&events, &tuning, &first.assigned_positions);

    for _ in 0..4 {
        let repeat = optimize_midi_fingering(&events, &tuning, weights)?;
        assert_eq!(first.assigned_positions, repeat.assigned_positions);
        assert_eq!(first.total_cost.to_bits(), repeat.total_cost.to_bits());
        assert_eq!(first.max_fret_span_used, repeat.max_fret_span_used);
        assert_eq!(first.hand_position_shifts, repeat.hand_position_shifts);
    }
    Ok(())
}

fn build_rich_technique_document(preset: GuitarTuningPreset) -> TabDocument {
    let tuning = StringTuningProfile::from_preset(preset);
    let top = u8::try_from(tuning.string_count() - 1).unwrap_or(0);
    let mut doc = TabDocument::new("商业级六线谱测试", tuning, 128);
    doc.artist = "Unbound Studio".to_string();
    doc.metadata
        .insert("key".to_string(), "E minor".to_string());
    doc.metadata
        .insert("genre".to_string(), "Progressive Rock".to_string());

    let mut m1 = TabMeasure::new(1, 4, 4);
    m1.marker = Some("Intro".to_string());

    let mut n1 = TabNoteEvent::new(1, 0, 0);
    n1.techniques.push(GuitarTechnique::PalmMute { depth: 0.8 });
    let mut n2 = TabNoteEvent::new(2, 1, 2);
    n2.techniques.push(GuitarTechnique::LetRing);
    let mut b0 = TabBeat::new(0, NoteDuration::Quarter, vec![n1, n2]);
    b0.strum = StrumDirection::Down;
    b0.chord_symbol = Some("Em5".to_string());

    let mut n3 = TabNoteEvent::new(3, top, 5);
    n3.techniques.push(GuitarTechnique::HammerOn);
    let mut n4 = TabNoteEvent::new(4, top, 7);
    n4.techniques.push(GuitarTechnique::PullOff);
    let mut n5 = TabNoteEvent::new(5, top, 12);
    n5.techniques
        .push(GuitarTechnique::Slide(SlideKind::LegatoUp));
    n5.techniques.push(GuitarTechnique::Vibrato {
        depth_cents: 25.0,
        rate_hz: 5.5,
    });
    let mut n6 = TabNoteEvent::new(6, top, 10);
    n6.techniques.push(GuitarTechnique::Bend {
        points: vec![
            BendPoint {
                normalized_time: 0.0,
                semitone_offset: 0.0,
            },
            BendPoint {
                normalized_time: 0.5,
                semitone_offset: 2.0,
            },
            BendPoint {
                normalized_time: 1.0,
                semitone_offset: 0.0,
            },
        ],
        pre_bend: false,
    });

    m1.beats.push(b0);
    m1.beats
        .push(TabBeat::new(1, NoteDuration::Eighth, vec![n3]));
    m1.beats
        .push(TabBeat::new(2, NoteDuration::Eighth, vec![n4]));
    m1.beats
        .push(TabBeat::new(3, NoteDuration::Quarter, vec![n5]));
    m1.beats
        .push(TabBeat::new(4, NoteDuration::Quarter, vec![n6]));

    let mut m2 = TabMeasure::new(2, 4, 4);
    let mut n7 = TabNoteEvent::new(7, top, 12);
    n7.techniques.push(GuitarTechnique::Harmonic {
        kind: HarmonicKind::Natural,
        touch_fret: 12,
    });
    let mut n8 = TabNoteEvent::new(8, top, 15);
    n8.techniques.push(GuitarTechnique::Tap);
    let mut n9 = TabNoteEvent::new(9, 0, 0);
    n9.dead_note = true;
    let mut n10 = TabNoteEvent::new(10, top, 24);
    n10.techniques
        .push(GuitarTechnique::Slide(SlideKind::LegatoDown));

    m2.beats
        .push(TabBeat::new(0, NoteDuration::Quarter, vec![n7]));
    m2.beats
        .push(TabBeat::new(1, NoteDuration::Quarter, vec![n8]));
    m2.beats
        .push(TabBeat::new(2, NoteDuration::Quarter, vec![n9]));
    m2.beats
        .push(TabBeat::new(3, NoteDuration::Quarter, vec![n10]));

    doc.measures.push(m1);
    doc.measures.push(m2);
    doc
}

#[test]
fn ascii_tab_roundtrip_multi_string_and_all_techniques() -> Result<(), GuitarFingeringTabError> {
    for preset in [
        GuitarTuningPreset::BassFourStandard,
        GuitarTuningPreset::StandardSix,
        GuitarTuningPreset::SevenStringStandard,
        GuitarTuningPreset::EightStringStandard,
    ] {
        let doc = build_rich_technique_document(preset);
        let exported = export_ascii_tab(&doc, 32);
        let reparsed = parse_ascii_tab(&exported, &doc.tuning)?;

        assert_eq!(doc.measures.len(), reparsed.measures.len());
        assert_eq!(doc.total_note_count(), reparsed.total_note_count());

        for (m_orig, m_parsed) in doc.measures.iter().zip(reparsed.measures.iter()) {
            assert_eq!(m_orig.beats.len(), m_parsed.beats.len());
            for (b_orig, b_parsed) in m_orig.beats.iter().zip(m_parsed.beats.iter()) {
                assert_eq!(b_orig.notes.len(), b_parsed.notes.len());
                for (n_orig, n_parsed) in b_orig.notes.iter().zip(b_parsed.notes.iter()) {
                    assert_eq!(n_orig.position, n_parsed.position);
                    assert_eq!(n_orig.dead_note, n_parsed.dead_note);
                    assert_eq!(n_orig.techniques, n_parsed.techniques);
                }
            }
        }
    }
    Ok(())
}

#[test]
fn ascii_tab_fault_tolerant_human_input_and_error_guards() -> Result<(), GuitarFingeringTabError> {
    let tuning = StringTuningProfile::from_preset(GuitarTuningPreset::StandardSix);
    let human_tab = [
        "Title: Blues Lick",
        "Em",
        "e|---5h7p5---7/9\\7---|---<12>---7b9r7---x---|",
        "B|-------------------|----------------------|",
        "G|-------------------|----------------------|",
        "D|-------------------|----------------------|",
        "A|-------------------|----------------------|",
        "E|---0---------------|---12~----------------|",
    ]
    .join("\n");

    let parsed = parse_ascii_tab(&human_tab, &tuning)?;
    assert_eq!(parsed.measures.len(), 2);
    assert!(parsed.total_note_count() >= 10);

    let truncated = "e|---0---|\nB|---1---|\nG|---2---|";
    assert!(matches!(
        parse_ascii_tab(truncated, &tuning),
        Err(GuitarFingeringTabError::AsciiTabParseError { .. })
    ));

    let invalid_fret =
        "e|---99---|\nB|--------|\nG|--------|\nD|--------|\nA|--------|\nE|--------|";
    assert!(parse_ascii_tab(invalid_fret, &tuning).is_err());

    let garbage = "not a tab at all\njust random words";
    assert!(matches!(
        parse_ascii_tab(garbage, &tuning),
        Err(GuitarFingeringTabError::AsciiTabParseError { .. })
    ));

    let unclosed_harmonic =
        "e|---<12---|\nB|---------|\nG|---------|\nD|---------|\nA|---------|\nE|---------|";
    assert!(matches!(
        parse_ascii_tab(unclosed_harmonic, &tuning),
        Err(GuitarFingeringTabError::AsciiTabParseError { .. })
    ));
    Ok(())
}

#[test]
fn gp_exchange_multitrack_lossless_roundtrip_and_determinism() -> Result<(), GuitarFingeringTabError>
{
    let mut doc = build_rich_technique_document(GuitarTuningPreset::StandardSix);
    doc.measures[0].beats[0].dotted = true;
    doc.measures[0].beats[1].tuplet_numerator = Some(3);
    doc.measures[0].tempo_bpm = Some(132);

    let bass_tuning = StringTuningProfile::from_preset(GuitarTuningPreset::BassFourStandard);
    let mut bass_measure = TabMeasure::new(1, 4, 4);
    let mut bass_note = TabNoteEvent::new(101, 0, 5);
    bass_note.tied = true;
    bass_note.techniques.push(GuitarTechnique::Harmonic {
        kind: HarmonicKind::Artificial,
        touch_fret: 17,
    });
    bass_note.techniques.push(GuitarTechnique::Harmonic {
        kind: HarmonicKind::Pinch,
        touch_fret: 12,
    });
    bass_measure
        .beats
        .push(TabBeat::new(0, NoteDuration::Half, vec![bass_note]));

    doc.extra_tracks.insert(
        1,
        TabTrack {
            track_id: 1,
            name: "贝斯主轨".to_string(),
            tuning: bass_tuning,
            measures: vec![bass_measure],
        },
    );

    let encoded = encode_gp_style_tab(&doc)?;
    assert!(encoded.starts_with(GP_EXCHANGE_FORMAT_HEADER));

    for _ in 0..4 {
        let again = encode_gp_style_tab(&doc)?;
        assert_eq!(encoded, again);
    }

    let decoded = decode_gp_style_tab(&encoded)?;
    assert_eq!(doc, decoded);
    Ok(())
}

#[test]
fn gp_exchange_malformed_inputs_return_typed_errors() -> Result<(), GuitarFingeringTabError> {
    let doc = build_rich_technique_document(GuitarTuningPreset::StandardSix);
    let valid = encode_gp_style_tab(&doc)?;

    assert!(matches!(
        decode_gp_style_tab(""),
        Err(GuitarFingeringTabError::GpExchangeError { .. })
    ));
    assert!(matches!(
        decode_gp_style_tab("BAD-HEADER\na\nb\nCHECKSUM 0000000000000000"),
        Err(GuitarFingeringTabError::GpExchangeError { .. })
    ));

    let truncated = &valid[..valid.len() / 2];
    assert!(matches!(
        decode_gp_style_tab(truncated),
        Err(GuitarFingeringTabError::GpExchangeError { .. })
    ));

    let tampered = valid.replace("tempo=128", "tempo=129");
    assert!(matches!(
        decode_gp_style_tab(&tampered),
        Err(GuitarFingeringTabError::GpExchangeError { .. })
    ));

    let bad_tuning = StringTuningProfile {
        kind: InstrumentStringKind::GuitarSix,
        preset: None,
        name_zh: "非法调弦".to_string(),
        open_midi_pitches: vec![40, 45, 50],
        fret_count: 24,
        capo_fret: 0,
    };
    let bad_doc = TabDocument::new("Bad", bad_tuning, 120);
    assert!(matches!(
        encode_gp_style_tab(&bad_doc),
        Err(GuitarFingeringTabError::InvalidTuning { .. })
    ));
    Ok(())
}

#[test]
fn dp_empty_and_rest_events() -> Result<(), GuitarFingeringTabError> {
    let tuning = StringTuningProfile::from_preset(GuitarTuningPreset::StandardSix);
    let empty_sol = optimize_midi_fingering(&[], &tuning, FingeringCostWeights::default())?;
    assert!(empty_sol.assigned_positions.is_empty());
    assert_eq!(empty_sol.total_cost, 0.0);

    let with_rest = vec![
        MidiFingeringInputEvent {
            event_id: 1,
            start_tick: 0,
            duration_ticks: 240,
            pitches: vec![52],
            prefer_legato_from_prev: false,
        },
        MidiFingeringInputEvent {
            event_id: 2,
            start_tick: 240,
            duration_ticks: 240,
            pitches: Vec::new(),
            prefer_legato_from_prev: false,
        },
        MidiFingeringInputEvent {
            event_id: 3,
            start_tick: 480,
            duration_ticks: 240,
            pitches: vec![55],
            prefer_legato_from_prev: false,
        },
    ];
    let sol = optimize_midi_fingering(&with_rest, &tuning, FingeringCostWeights::default())?;
    assert!(sol.assigned_positions[1].is_empty());
    verify_assigned_pitches(&with_rest, &tuning, &sol.assigned_positions);
    Ok(())
}

#[test]
fn dp_drop_d_power_chord_riff() -> Result<(), GuitarFingeringTabError> {
    let tuning = StringTuningProfile::from_preset(GuitarTuningPreset::DropD);
    let chords = [
        vec![38, 45, 50],
        vec![41, 48, 53],
        vec![43, 50, 55],
        vec![45, 52, 57],
    ];
    let events: Vec<MidiFingeringInputEvent> = chords
        .iter()
        .enumerate()
        .map(|(i, p)| MidiFingeringInputEvent {
            event_id: (i as u64) + 1,
            start_tick: (i as u64) * 480,
            duration_ticks: 480,
            pitches: p.clone(),
            prefer_legato_from_prev: false,
        })
        .collect();
    let sol = optimize_midi_fingering(
        &events,
        &tuning,
        FingeringStylePreset::OpenPosition.weights(),
    )?;
    assert!(sol.max_fret_span_used <= 4);
    verify_assigned_pitches(&events, &tuning, &sol.assigned_positions);
    Ok(())
}

#[test]
fn dp_dadgad_celtic_arpeggio() -> Result<(), GuitarFingeringTabError> {
    let tuning = StringTuningProfile::from_preset(GuitarTuningPreset::Dadgad);
    let events = single_events(&[38, 45, 50, 55, 57, 62, 60, 57, 55, 50]);
    let sol = optimize_midi_fingering(
        &events,
        &tuning,
        FingeringStylePreset::OpenPosition.weights(),
    )?;
    assert!(sol.max_fret_span_used <= 4);
    verify_assigned_pitches(&events, &tuning, &sol.assigned_positions);
    Ok(())
}

#[test]
fn dp_open_g_rolling_chord_voicing() -> Result<(), GuitarFingeringTabError> {
    let tuning = StringTuningProfile::from_preset(GuitarTuningPreset::OpenG);
    let events = vec![
        MidiFingeringInputEvent {
            event_id: 1,
            start_tick: 0,
            duration_ticks: 480,
            pitches: vec![38, 43, 50, 55, 59, 62],
            prefer_legato_from_prev: false,
        },
        MidiFingeringInputEvent {
            event_id: 2,
            start_tick: 480,
            duration_ticks: 480,
            pitches: vec![43, 48, 55, 60, 64, 67],
            prefer_legato_from_prev: false,
        },
    ];
    let sol = optimize_midi_fingering(
        &events,
        &tuning,
        FingeringStylePreset::OpenPosition.weights(),
    )?;
    assert!(sol.max_fret_span_used <= 4);
    verify_assigned_pitches(&events, &tuning, &sol.assigned_positions);
    Ok(())
}

#[test]
fn dp_open_d_slide_melody() -> Result<(), GuitarFingeringTabError> {
    let tuning = StringTuningProfile::from_preset(GuitarTuningPreset::OpenD);
    let events = vec![
        MidiFingeringInputEvent {
            event_id: 1,
            start_tick: 0,
            duration_ticks: 240,
            pitches: vec![62],
            prefer_legato_from_prev: false,
        },
        MidiFingeringInputEvent {
            event_id: 2,
            start_tick: 240,
            duration_ticks: 240,
            pitches: vec![66],
            prefer_legato_from_prev: true,
        },
        MidiFingeringInputEvent {
            event_id: 3,
            start_tick: 480,
            duration_ticks: 240,
            pitches: vec![69],
            prefer_legato_from_prev: true,
        },
    ];
    let sol = optimize_midi_fingering(&events, &tuning, FingeringStylePreset::Balanced.weights())?;
    verify_assigned_pitches(&events, &tuning, &sol.assigned_positions);
    assert_eq!(
        sol.assigned_positions[0][0].string_index,
        sol.assigned_positions[1][0].string_index
    );
    assert_eq!(
        sol.assigned_positions[1][0].string_index,
        sol.assigned_positions[2][0].string_index
    );
    Ok(())
}

#[test]
fn dp_half_step_down_blues_phrase() -> Result<(), GuitarFingeringTabError> {
    let tuning = StringTuningProfile::from_preset(GuitarTuningPreset::HalfStepDown);
    let events = single_events(&[39, 42, 44, 45, 46, 49, 51, 54, 56, 58]);
    let sol = optimize_midi_fingering(&events, &tuning, FingeringStylePreset::Balanced.weights())?;
    assert!(sol.max_fret_span_used <= 4);
    verify_assigned_pitches(&events, &tuning, &sol.assigned_positions);
    Ok(())
}

#[test]
fn dp_seven_string_low_b_riff() -> Result<(), GuitarFingeringTabError> {
    let tuning = StringTuningProfile::from_preset(GuitarTuningPreset::SevenStringStandard);
    let events = single_events(&[35, 36, 38, 35, 41, 40, 38, 35]);
    let sol = optimize_midi_fingering(
        &events,
        &tuning,
        FingeringStylePreset::ShredEconomy.weights(),
    )?;
    assert_eq!(
        sol.assigned_positions[0][0],
        FretPosition {
            string_index: 0,
            fret: 0
        }
    );
    assert!(sol.max_fret_span_used <= 4);
    verify_assigned_pitches(&events, &tuning, &sol.assigned_positions);
    Ok(())
}

#[test]
fn dp_eight_string_fsharp_djent_riff() -> Result<(), GuitarFingeringTabError> {
    let tuning = StringTuningProfile::from_preset(GuitarTuningPreset::EightStringStandard);
    let events = single_events(&[30, 31, 33, 30, 35, 37, 35, 30]);
    let sol = optimize_midi_fingering(
        &events,
        &tuning,
        FingeringStylePreset::ShredEconomy.weights(),
    )?;
    assert_eq!(
        sol.assigned_positions[0][0],
        FretPosition {
            string_index: 0,
            fret: 0
        }
    );
    assert!(sol.max_fret_span_used <= 4);
    verify_assigned_pitches(&events, &tuning, &sol.assigned_positions);
    Ok(())
}

#[test]
fn dp_four_string_walking_bass_line() -> Result<(), GuitarFingeringTabError> {
    let tuning = StringTuningProfile::from_preset(GuitarTuningPreset::BassFourStandard);
    let events = single_events(&[28, 31, 33, 34, 35, 38, 40, 43, 40, 38, 35, 33]);
    let sol =
        optimize_midi_fingering(&events, &tuning, FingeringStylePreset::BassGroove.weights())?;
    assert!(sol.max_fret_span_used <= 4);
    verify_assigned_pitches(&events, &tuning, &sol.assigned_positions);
    Ok(())
}

#[test]
fn dp_high_fret_lead_prefers_upper_neck() -> Result<(), GuitarFingeringTabError> {
    let tuning = StringTuningProfile::from_preset(GuitarTuningPreset::StandardSix);
    let events = single_events(&[64, 67, 69, 71, 72, 74, 76]);
    let sol = optimize_midi_fingering(
        &events,
        &tuning,
        FingeringStylePreset::HighFretLead.weights(),
    )?;
    verify_assigned_pitches(&events, &tuning, &sol.assigned_positions);
    let min_fret = sol
        .assigned_positions
        .iter()
        .flatten()
        .map(|p| p.fret)
        .min()
        .unwrap_or(0);
    assert!(
        min_fret >= 7,
        "expected high-fret lead >= 7, got {min_fret}"
    );
    Ok(())
}

#[test]
fn dp_preferred_hand_position_guidance() -> Result<(), GuitarFingeringTabError> {
    let tuning = StringTuningProfile::from_preset(GuitarTuningPreset::StandardSix);
    let events = single_events(&[55, 57, 59, 60, 62]);
    let weights = FingeringCostWeights {
        preferred_hand_position: Some(9),
        open_string_bonus: 0.0,
        high_fret_penalty: 0.0,
        ..FingeringCostWeights::default()
    };
    let sol = optimize_midi_fingering(&events, &tuning, weights)?;
    verify_assigned_pitches(&events, &tuning, &sol.assigned_positions);
    let avg_fret: f32 = sol
        .assigned_positions
        .iter()
        .flatten()
        .map(|p| f32::from(p.fret))
        .sum::<f32>()
        / (events.len() as f32);
    assert!(avg_fret >= 7.0, "expected avg fret near 9, got {avg_fret}");
    Ok(())
}

#[test]
fn ascii_tab_capo_and_double_digit_alignment() -> Result<(), GuitarFingeringTabError> {
    let tuning = StringTuningProfile::from_preset(GuitarTuningPreset::StandardSix).with_capo(5)?;
    let mut doc = TabDocument::new("Capo Alignment", tuning.clone(), 110);
    let mut m = TabMeasure::new(1, 4, 4);
    m.beats.push(TabBeat::new(
        0,
        NoteDuration::Quarter,
        vec![TabNoteEvent::new(1, 0, 5), TabNoteEvent::new(2, 5, 12)],
    ));
    m.beats.push(TabBeat::new(
        1,
        NoteDuration::Quarter,
        vec![TabNoteEvent::new(3, 2, 10), TabNoteEvent::new(4, 4, 24)],
    ));
    doc.measures.push(m);

    let exported = export_ascii_tab(&doc, 80);
    let lines: Vec<&str> = exported.lines().collect();
    assert_eq!(lines.len(), 6);
    let expected_len = lines[0].len();
    for line in &lines {
        assert_eq!(line.len(), expected_len);
    }

    let parsed = parse_ascii_tab(&exported, &tuning)?;
    assert_eq!(parsed.total_note_count(), 4);
    assert_eq!(parsed.measures[0].beats[0].notes[0].position.fret, 5);
    assert_eq!(parsed.measures[0].beats[0].notes[1].position.fret, 12);
    assert_eq!(parsed.measures[0].beats[1].notes[0].position.fret, 10);
    assert_eq!(parsed.measures[0].beats[1].notes[1].position.fret, 24);
    Ok(())
}

#[test]
fn gp_exchange_all_slide_and_bend_variants() -> Result<(), GuitarFingeringTabError> {
    let tuning = StringTuningProfile::from_preset(GuitarTuningPreset::StandardSix);
    let mut doc = TabDocument::new("技法全量测试", tuning, 100);
    let mut m = TabMeasure::new(1, 6, 8);
    let slides = [
        SlideKind::LegatoUp,
        SlideKind::LegatoDown,
        SlideKind::ShiftUp,
        SlideKind::ShiftDown,
        SlideKind::IntoFromBelow,
        SlideKind::OutDownward,
    ];
    for (idx, slide) in slides.iter().enumerate() {
        let mut note = TabNoteEvent::new((idx as u64) + 1, 2, 7);
        note.techniques.push(GuitarTechnique::Slide(*slide));
        note.techniques.push(GuitarTechnique::Bend {
            points: vec![
                BendPoint {
                    normalized_time: 0.0,
                    semitone_offset: 1.5,
                },
                BendPoint {
                    normalized_time: 1.0,
                    semitone_offset: 0.0,
                },
            ],
            pre_bend: true,
        });
        m.beats.push(TabBeat::new(
            u16::try_from(idx).unwrap_or(0),
            NoteDuration::Sixteenth,
            vec![note],
        ));
    }
    doc.measures.push(m);

    let encoded = encode_gp_style_tab(&doc)?;
    let decoded = decode_gp_style_tab(&encoded)?;
    assert_eq!(doc, decoded);
    Ok(())
}

#[test]
fn source_hygiene_guard() -> Result<(), Box<dyn std::error::Error>> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/guitar_fingering_tab");
    let slash_comment = concat!("/", "/");
    let block_comment = concat!("/", "*");
    let pat_u = concat!("un", "safe");
    let pat_e = concat!("ex", "tern");
    let pat_hm = concat!("Hash", "Map");
    let pat_hs = concat!("Hash", "Set");
    let call_uw = concat!(".un", "wrap(");
    let call_ex = concat!(".ex", "pect(");
    let call_pn = concat!("pa", "nic!(");
    let call_td = concat!("to", "do!(");
    let call_ui = concat!("unimple", "mented!(");

    let mut checked_files = 0usize;
    for entry in fs::read_dir(&dir)? {
        let entry = entry?;
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) != Some("rs") {
            continue;
        }
        checked_files += 1;
        let file_name = path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or_default()
            .to_string();
        let content = fs::read_to_string(&path)?;
        assert!(
            !content.contains(slash_comment),
            "{file_name} contains line comment"
        );
        assert!(
            !content.contains(block_comment),
            "{file_name} contains block comment"
        );
        assert!(
            !content.contains(pat_u),
            "{file_name} violates memory-safety policy"
        );
        assert!(
            !content.contains(pat_e),
            "{file_name} violates pure-rust policy"
        );
        assert!(
            !content.contains(pat_hm),
            "{file_name} violates determinism map policy"
        );
        assert!(
            !content.contains(pat_hs),
            "{file_name} violates determinism set policy"
        );
        if file_name != "tests.rs" {
            assert!(
                !content.contains(call_uw),
                "{file_name} violates error handling policy (u)"
            );
            assert!(
                !content.contains(call_ex),
                "{file_name} violates error handling policy (e)"
            );
            assert!(
                !content.contains(call_pn),
                "{file_name} violates error handling policy (p)"
            );
            assert!(
                !content.contains(call_td),
                "{file_name} violates error handling policy (t)"
            );
            assert!(
                !content.contains(call_ui),
                "{file_name} violates error handling policy (ui)"
            );
        }
    }
    assert_eq!(
        checked_files, 6,
        "expected 6 .rs files in guitar_fingering_tab"
    );
    Ok(())
}
