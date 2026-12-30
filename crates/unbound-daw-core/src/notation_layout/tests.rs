use crate::notation_layout::collision::{
    AccidentalRequest, RawChordNote, build_notehead_rect, displace_second_intervals,
    generate_dots_for_notehead, generate_ledger_lines, pack_accidentals,
};
use crate::notation_layout::gourlay::gourlay_spacing;
use crate::notation_layout::input_contract::{
    AccidentalKind, BarlineStyle, ChordSymbolEvent, ClefKind, ClefPolicy, DurationKind,
    KeySignature, LayoutConfig, LayoutMode, LyricSyllable, ModeKind, NotationDocument,
    NotationEvent, NotationEventKind, NotationMeasure, PitchLetter, ScorePart, SpelledPitch,
    TimeSignatureSpec, VoiceLane,
};
use crate::notation_layout::ir::{EngravedScore, StemDirection};
use crate::notation_layout::metrics::{
    ACCIDENTAL_COLUMN_STEP, CHORD_MIN_VERTICAL_GAP, LYRIC_MIN_GAP, SECOND_INTERVAL_OFFSET,
    pitch_to_staff_y,
};
use crate::notation_layout::{layout_score, layout_score_with_config};
use std::collections::{BTreeMap, BTreeSet};

fn make_pitch(letter: PitchLetter, accidental: Option<AccidentalKind>, octave: i8) -> SpelledPitch {
    let base = match letter {
        PitchLetter::C => 0,
        PitchLetter::D => 2,
        PitchLetter::E => 4,
        PitchLetter::F => 5,
        PitchLetter::G => 7,
        PitchLetter::A => 9,
        PitchLetter::B => 11,
    };
    let acc_off = match accidental {
        Some(AccidentalKind::DoubleFlat) => -2,
        Some(AccidentalKind::Flat) => -1,
        Some(AccidentalKind::Natural) | None => 0,
        Some(AccidentalKind::Sharp) => 1,
        Some(AccidentalKind::DoubleSharp) => 2,
    };
    let midi = ((i32::from(octave) + 1) * 12 + base + acc_off).clamp(0, 127) as u8;
    SpelledPitch {
        letter,
        accidental,
        octave,
        written_midi: midi,
        sounding_midi: midi,
    }
}

fn empty_measure(bar_index: u32) -> NotationMeasure {
    NotationMeasure {
        bar_index,
        time_signature: TimeSignatureSpec {
            numerator: 4,
            denominator: 4,
        },
        key_signature: KeySignature {
            fifths: 0,
            mode: ModeKind::Major,
        },
        tempo_bpm_milli: None,
        barline_left: BarlineStyle::Single,
        barline_right: BarlineStyle::Single,
        voices: BTreeMap::new(),
    }
}

fn make_doc(parts: Vec<ScorePart>) -> NotationDocument {
    let mut part_map = BTreeMap::new();
    for p in parts {
        part_map.insert(p.id, p);
    }
    NotationDocument {
        schema_version: 1,
        title: "Test Score".to_string(),
        composer: "Composer".to_string(),
        lyricist: "Lyricist".to_string(),
        ppq: 960,
        parts: part_map,
        chord_symbols: BTreeMap::new(),
        lyrics: BTreeMap::new(),
    }
}

fn assert_score_invariants(score: &EngravedScore) {
    for sys in &score.systems {
        if !sys.is_last_system {
            let err = (sys.justified_width - sys.target_width).abs();
            assert!(
                err <= 0.01,
                "system {} justification error {} > 0.01 sp (justified={}, target={})",
                sys.system_index,
                err,
                sys.justified_width,
                sys.target_width
            );
        }

        for m in &sys.measures {
            for i in 0..m.noteheads.len() {
                for j in (i + 1)..m.noteheads.len() {
                    let a = &m.noteheads[i];
                    let b = &m.noteheads[j];
                    if a.staff_index != b.staff_index {
                        continue;
                    }
                    let overlap = a.rect.overlap_area(b.rect);
                    assert!(
                        overlap == 0.0,
                        "notehead overlap {} in bar {} between {} and {}",
                        overlap,
                        m.bar_index,
                        a.note_id,
                        b.note_id
                    );
                }
            }

            for i in 0..m.accidentals.len() {
                for j in (i + 1)..m.accidentals.len() {
                    let a = &m.accidentals[i];
                    let b = &m.accidentals[j];
                    if a.staff_index != b.staff_index {
                        continue;
                    }
                    let overlap = a.rect.overlap_area(b.rect);
                    assert!(
                        overlap == 0.0,
                        "accidental overlap {} in bar {} between {} and {}",
                        overlap,
                        m.bar_index,
                        a.note_id,
                        b.note_id
                    );
                }
                for nh in &m.noteheads {
                    if nh.staff_index != m.accidentals[i].staff_index {
                        continue;
                    }
                    let overlap = m.accidentals[i].rect.overlap_area(nh.rect);
                    assert!(
                        overlap == 0.0,
                        "accidental-notehead overlap {} in bar {}",
                        overlap,
                        m.bar_index
                    );
                }
            }

            for s in &m.stems {
                assert!(
                    s.length >= 2.5 - 1e-4,
                    "stem length {} < 2.5 sp in bar {}",
                    s.length,
                    m.bar_index
                );
            }

            for b in &m.beams {
                assert!(
                    (-0.25 - 1e-5..=0.25 + 1e-5).contains(&b.slope),
                    "beam slope {} out of [-0.25, 0.25] in bar {}",
                    b.slope,
                    m.bar_index
                );
            }
        }

        let mut all_lyrics: Vec<_> = sys.measures.iter().flat_map(|m| m.lyrics.iter()).collect();
        all_lyrics.sort_by(|a, b| {
            a.part_id
                .cmp(&b.part_id)
                .then_with(|| a.voice.cmp(&b.voice))
                .then_with(|| a.rect.x.total_cmp(&b.rect.x))
        });
        for win in all_lyrics.windows(2) {
            if win[0].part_id == win[1].part_id && win[0].voice == win[1].voice {
                let gap = win[1].rect.x - win[0].rect.right();
                assert!(
                    gap >= LYRIC_MIN_GAP - 1e-4,
                    "lyric gap {} < {} sp between '{}' and '{}'",
                    gap,
                    LYRIC_MIN_GAP,
                    win[0].text,
                    win[1].text
                );
            }
        }

        let highest_music_y = sys
            .measures
            .iter()
            .flat_map(|m| {
                m.noteheads
                    .iter()
                    .map(|nh| nh.rect.y)
                    .chain(m.stems.iter().map(|s| s.y_start.min(s.y_end)))
                    .chain(m.ledger_lines.iter().map(|l| l.y))
                    .chain(m.ties.iter().map(|t| t.rect.y))
            })
            .fold(
                sys.staff_lines
                    .iter()
                    .map(|s| s.top_y)
                    .fold(f32::INFINITY, f32::min),
                f32::min,
            );
        for m in &sys.measures {
            for c in &m.chords {
                let vgap = highest_music_y - c.rect.bottom();
                assert!(
                    vgap >= CHORD_MIN_VERTICAL_GAP - 1e-4,
                    "chord '{}' vertical gap {} < {} sp",
                    c.label,
                    vgap,
                    CHORD_MIN_VERTICAL_GAP
                );
            }
        }
    }
}

#[test]
fn gourlay_whole_note_narrower_than_dense_sixteenths() {
    let mut m_whole = empty_measure(0);
    m_whole.voices.insert(
        VoiceLane::Voice1,
        vec![NotationEvent {
            id: 1,
            onset_ticks: 0,
            duration_kind: DurationKind::Whole,
            dots: 0,
            tuplet: None,
            tie_start: false,
            tie_stop: false,
            articulations: BTreeSet::new(),
            dynamic: None,
            kind: NotationEventKind::Note {
                note_id: 100,
                pitch: make_pitch(PitchLetter::C, None, 5),
            },
        }],
    );

    let mut m_sixteenth = empty_measure(1);
    let mut evs = Vec::new();
    for i in 0..16_u64 {
        evs.push(NotationEvent {
            id: 10 + i,
            onset_ticks: i * 240,
            duration_kind: DurationKind::Sixteenth,
            dots: 0,
            tuplet: None,
            tie_start: false,
            tie_stop: false,
            articulations: BTreeSet::new(),
            dynamic: None,
            kind: NotationEventKind::Note {
                note_id: 200 + i,
                pitch: make_pitch(PitchLetter::E, None, 4),
            },
        });
    }
    m_sixteenth.voices.insert(VoiceLane::Voice1, evs);

    let doc = make_doc(vec![ScorePart {
        id: 1,
        name: "Violin".to_string(),
        clef_policy: ClefPolicy::Treble,
        measures: vec![m_whole, m_sixteenth],
    }]);

    let score = layout_score_with_config(&doc, &LayoutConfig::default_scroll());
    assert!(score.is_ok());
    let score = match score {
        Ok(s) => s,
        Err(_) => return,
    };
    let w0 = score.measure_rects.get(&0).map_or(0.0, |r| r.w);
    let w1 = score.measure_rects.get(&1).map_or(0.0, |r| r.w);
    assert!(
        w0 < w1,
        "whole-note measure width {} must be < 16th-note dense measure width {}",
        w0,
        w1
    );

    let s_quarter = gourlay_spacing(1.0, 0.25, 1.55, 1.35);
    let s_whole = gourlay_spacing(4.0, 0.25, 1.55, 1.35);
    assert!(s_whole > s_quarter && s_whole < s_quarter * 2.5);
}

#[test]
fn second_interval_displacement_and_accidental_packing() {
    let mut notes = vec![
        RawChordNote {
            note_id: 1,
            pitch: make_pitch(PitchLetter::C, Some(AccidentalKind::Sharp), 4),
            staff_y: pitch_to_staff_y(make_pitch(PitchLetter::C, None, 4), ClefKind::Treble),
        },
        RawChordNote {
            note_id: 2,
            pitch: make_pitch(PitchLetter::D, Some(AccidentalKind::Flat), 4),
            staff_y: pitch_to_staff_y(make_pitch(PitchLetter::D, None, 4), ClefKind::Treble),
        },
    ];
    let offsets_up = displace_second_intervals(&mut notes, StemDirection::Up);
    assert!((offsets_up[0] - 0.0).abs() < 1e-4);
    assert!((offsets_up[1] - SECOND_INTERVAL_OFFSET).abs() < 1e-4);

    let offsets_down = displace_second_intervals(&mut notes, StemDirection::Down);
    assert!((offsets_down[0] + SECOND_INTERVAL_OFFSET).abs() < 1e-4);
    assert!((offsets_down[1] - 0.0).abs() < 1e-4);

    let mut reqs = Vec::new();
    let mut head_rects = Vec::new();
    let pitches = [
        make_pitch(PitchLetter::C, Some(AccidentalKind::Sharp), 5),
        make_pitch(PitchLetter::D, Some(AccidentalKind::Sharp), 5),
        make_pitch(PitchLetter::E, Some(AccidentalKind::Flat), 5),
        make_pitch(PitchLetter::F, Some(AccidentalKind::Sharp), 5),
    ];
    for (idx, p) in pitches.iter().enumerate() {
        let y = pitch_to_staff_y(*p, ClefKind::Treble);
        let rect = build_notehead_rect(10.0, y, DurationKind::Quarter);
        head_rects.push(rect);
        reqs.push(AccidentalRequest {
            note_id: idx as u64 + 1,
            part_id: 1,
            staff_index: 0,
            voice: VoiceLane::Voice1,
            bar_index: 0,
            kind: AccidentalKind::Sharp,
            note_x: 10.0,
            note_y: y,
            note_left_edge: rect.x,
        });
    }
    let packed = pack_accidentals(&reqs, &head_rects);
    assert_eq!(packed.len(), 4);
    let max_col = packed.iter().map(|a| a.column).max().unwrap_or(0);
    assert!(max_col >= 1);
    for a in &packed {
        for b in &packed {
            if a.note_id < b.note_id {
                assert_eq!(a.rect.overlap_area(b.rect), 0.0);
            }
        }
    }
    let col0_x = packed
        .iter()
        .find(|a| a.column == 0)
        .map_or(0.0, |a| a.rect.x);
    let col1_x = packed
        .iter()
        .find(|a| a.column == 1)
        .map_or(0.0, |a| a.rect.x);
    assert!(((col0_x - col1_x) - ACCIDENTAL_COLUMN_STEP).abs() < 1e-3);
}

#[test]
fn ledger_lines_and_dot_line_avoidance() {
    let above = generate_ledger_lines(1, 0, 0, 10.0, 5.0, -2.0);
    assert_eq!(above.len(), 2);
    let below = generate_ledger_lines(1, 0, 0, 10.0, 5.0, 5.5);
    assert_eq!(below.len(), 1);

    let dot_on_line = generate_dots_for_notehead(1, 5.0, 10.0, 2.0, 1);
    assert_eq!(dot_on_line.len(), 1);
    assert!((dot_on_line[0].y - 11.5).abs() < 1e-4);

    let dot_in_space = generate_dots_for_notehead(2, 5.0, 10.0, 2.5, 2);
    assert_eq!(dot_in_space.len(), 2);
    assert!((dot_in_space[0].y - 12.5).abs() < 1e-4);
}

#[test]
fn high_density_stress_suite_zero_collisions() {
    let mut measures = Vec::new();
    let mut lyrics = BTreeMap::new();
    let mut chords = BTreeMap::new();
    let mut next_id = 1_u64;

    for bar in 0..16_u32 {
        let mut m = empty_measure(bar);
        let mut v1 = Vec::new();
        let mut v2 = Vec::new();

        let cluster_pitches = vec![
            make_pitch(PitchLetter::C, Some(AccidentalKind::Sharp), 5),
            make_pitch(PitchLetter::D, Some(AccidentalKind::Natural), 5),
            make_pitch(PitchLetter::E, Some(AccidentalKind::Flat), 5),
            make_pitch(PitchLetter::F, Some(AccidentalKind::Sharp), 5),
        ];
        v1.push(NotationEvent {
            id: next_id,
            onset_ticks: 0,
            duration_kind: DurationKind::Quarter,
            dots: 1,
            tuplet: None,
            tie_start: bar % 2 == 0,
            tie_stop: false,
            articulations: BTreeSet::new(),
            dynamic: None,
            kind: NotationEventKind::Chord {
                note_ids: vec![next_id + 1, next_id + 2, next_id + 3, next_id + 4],
                pitches: cluster_pitches,
            },
        });
        next_id += 5;

        for step in 0..12_u64 {
            let tick = 960 + step * 240;
            let letter = match (step + u64::from(bar)) % 7 {
                0 => PitchLetter::C,
                1 => PitchLetter::D,
                2 => PitchLetter::E,
                3 => PitchLetter::F,
                4 => PitchLetter::G,
                5 => PitchLetter::A,
                _ => PitchLetter::B,
            };
            let oct = if step % 3 == 0 { 5 } else { 4 };
            let acc = if step % 2 == 0 {
                Some(AccidentalKind::Sharp)
            } else {
                Some(AccidentalKind::Flat)
            };
            v1.push(NotationEvent {
                id: next_id,
                onset_ticks: tick,
                duration_kind: DurationKind::Sixteenth,
                dots: 0,
                tuplet: None,
                tie_start: false,
                tie_stop: false,
                articulations: BTreeSet::new(),
                dynamic: None,
                kind: NotationEventKind::Note {
                    note_id: next_id + 100_000,
                    pitch: make_pitch(letter, acc, oct),
                },
            });
            next_id += 1;
        }

        for beat in 0..4_u64 {
            let tick = beat * 960;
            v2.push(NotationEvent {
                id: next_id,
                onset_ticks: tick,
                duration_kind: DurationKind::Quarter,
                dots: 0,
                tuplet: None,
                tie_start: false,
                tie_stop: false,
                articulations: BTreeSet::new(),
                dynamic: None,
                kind: NotationEventKind::Note {
                    note_id: next_id + 200_000,
                    pitch: make_pitch(PitchLetter::D, Some(AccidentalKind::Flat), 5),
                },
            });
            next_id += 1;

            lyrics.insert(
                (1, VoiceLane::Voice1, u64::from(bar) * 3840 + tick),
                LyricSyllable {
                    id: 500_000 + u64::from(bar) * 10 + beat,
                    part_id: 1,
                    voice: VoiceLane::Voice1,
                    bar_index: bar,
                    onset_ticks: tick,
                    text: if beat % 2 == 0 {
                        "长歌词音节".to_string()
                    } else {
                        "syl".to_string()
                    },
                    hyphen_to_next: beat == 1,
                    extend_to_next: beat == 3,
                },
            );
        }

        chords.insert(
            u64::from(bar) * 3840,
            ChordSymbolEvent {
                id: 900_000 + u64::from(bar),
                bar_index: bar,
                onset_ticks: 0,
                label: "Cmaj7#11/G".to_string(),
            },
        );

        m.voices.insert(VoiceLane::Voice1, v1);
        m.voices.insert(VoiceLane::Voice2, v2);
        measures.push(m);
    }

    let mut doc = make_doc(vec![ScorePart {
        id: 1,
        name: "Stress".to_string(),
        clef_policy: ClefPolicy::Treble,
        measures,
    }]);
    doc.lyrics = lyrics;
    doc.chord_symbols = chords;

    let score = layout_score(&doc);
    assert!(score.is_ok());
    let score = match score {
        Ok(s) => s,
        Err(_) => return,
    };
    assert!(score.systems.len() >= 2);
    assert_score_invariants(&score);
}

#[test]
fn beam_slope_clamped_and_flat_pitches_level() {
    let mut m = empty_measure(0);
    let flat_events: Vec<NotationEvent> = (0..4_u64)
        .map(|i| NotationEvent {
            id: 1 + i,
            onset_ticks: i * 480,
            duration_kind: DurationKind::Eighth,
            dots: 0,
            tuplet: None,
            tie_start: false,
            tie_stop: false,
            articulations: BTreeSet::new(),
            dynamic: None,
            kind: NotationEventKind::Note {
                note_id: 100 + i,
                pitch: make_pitch(PitchLetter::G, None, 4),
            },
        })
        .collect();
    m.voices.insert(VoiceLane::Voice1, flat_events);

    let mut m_steep = empty_measure(1);
    let steep_pitches = [
        make_pitch(PitchLetter::C, None, 4),
        make_pitch(PitchLetter::C, None, 5),
        make_pitch(PitchLetter::G, None, 5),
        make_pitch(PitchLetter::E, None, 6),
    ];
    let steep_events: Vec<NotationEvent> = steep_pitches
        .iter()
        .enumerate()
        .map(|(i, p)| NotationEvent {
            id: 20 + i as u64,
            onset_ticks: i as u64 * 480,
            duration_kind: DurationKind::Eighth,
            dots: 0,
            tuplet: None,
            tie_start: false,
            tie_stop: false,
            articulations: BTreeSet::new(),
            dynamic: None,
            kind: NotationEventKind::Note {
                note_id: 200 + i as u64,
                pitch: *p,
            },
        })
        .collect();
    m_steep.voices.insert(VoiceLane::Voice1, steep_events);

    let doc = make_doc(vec![ScorePart {
        id: 1,
        name: "Flute".to_string(),
        clef_policy: ClefPolicy::Treble,
        measures: vec![m, m_steep],
    }]);

    let score = layout_score(&doc);
    assert!(score.is_ok());
    let score = match score {
        Ok(s) => s,
        Err(_) => return,
    };
    for sys in &score.systems {
        for bar in &sys.measures {
            if bar.bar_index == 0 {
                for b in &bar.beams {
                    assert!(b.slope.abs() < 1e-5);
                }
            }
            for b in &bar.beams {
                assert!((-0.25 - 1e-5..=0.25 + 1e-5).contains(&b.slope));
            }
            for s in &bar.stems {
                assert!(s.length >= 2.5 - 1e-4);
            }
        }
    }
}

#[test]
fn last_system_under_60_percent_not_stretched_and_scroll_mode() {
    let mut measures = Vec::new();
    for bar in 0..5_u32 {
        let mut m = empty_measure(bar);
        m.voices.insert(
            VoiceLane::Voice1,
            vec![NotationEvent {
                id: u64::from(bar) + 1,
                onset_ticks: 0,
                duration_kind: DurationKind::Whole,
                dots: 0,
                tuplet: None,
                tie_start: false,
                tie_stop: false,
                articulations: BTreeSet::new(),
                dynamic: None,
                kind: NotationEventKind::Note {
                    note_id: u64::from(bar) + 100,
                    pitch: make_pitch(PitchLetter::A, None, 4),
                },
            }],
        );
        measures.push(m);
    }

    let doc = make_doc(vec![ScorePart {
        id: 1,
        name: "Piano".to_string(),
        clef_policy: ClefPolicy::Treble,
        measures,
    }]);

    let mut cfg = LayoutConfig::default_page();
    cfg.page_width_sp = 55.0;
    cfg.margin_left_sp = 5.0;
    cfg.margin_right_sp = 5.0;
    cfg.first_system_indent_sp = 0.0;
    let paged = layout_score_with_config(&doc, &cfg);
    assert!(paged.is_ok());
    let paged = match paged {
        Ok(s) => s,
        Err(_) => return,
    };
    assert!(paged.systems.len() >= 2);
    for sys in &paged.systems {
        if sys.is_last_system {
            assert!(sys.justified_width <= sys.target_width + 1e-3);
        } else {
            assert!((sys.justified_width - sys.target_width).abs() <= 0.01);
        }
    }

    let scroll = layout_score_with_config(&doc, &LayoutConfig::default_scroll());
    assert!(scroll.is_ok());
    let scroll = match scroll {
        Ok(s) => s,
        Err(_) => return,
    };
    assert_eq!(scroll.systems.len(), 1);
    assert_eq!(scroll.pages.len(), 1);
    assert_eq!(LayoutMode::Scroll, LayoutConfig::default_scroll().mode);
}

#[test]
fn grand_staff_128_measures_determinism() {
    let mut measures = Vec::new();
    let mut next_id = 1_u64;
    for bar in 0..128_u32 {
        let mut m = empty_measure(bar);
        let mut evs = Vec::new();
        for beat in 0..4_u64 {
            let p_hi = make_pitch(PitchLetter::C, None, 5);
            let p_lo = make_pitch(PitchLetter::C, None, 3);
            evs.push(NotationEvent {
                id: next_id,
                onset_ticks: beat * 960,
                duration_kind: DurationKind::Quarter,
                dots: 0,
                tuplet: None,
                tie_start: false,
                tie_stop: false,
                articulations: BTreeSet::new(),
                dynamic: None,
                kind: NotationEventKind::Chord {
                    note_ids: vec![next_id + 1000, next_id + 2000],
                    pitches: vec![p_hi, p_lo],
                },
            });
            next_id += 1;
        }
        m.voices.insert(VoiceLane::Voice1, evs);
        measures.push(m);
    }

    let doc = make_doc(vec![ScorePart {
        id: 1,
        name: "Grand Piano".to_string(),
        clef_policy: ClefPolicy::GrandStaff { split_pitch: 60 },
        measures,
    }]);

    let s1 = layout_score(&doc);
    let s2 = layout_score(&doc);
    assert!(s1.is_ok() && s2.is_ok());
    let (s1, s2) = match (s1, s2) {
        (Ok(a), Ok(b)) => (a, b),
        _ => return,
    };
    let j1 = serde_json::to_string(&s1).unwrap_or_default();
    let j2 = serde_json::to_string(&s2).unwrap_or_default();
    assert_eq!(j1, j2);
    assert!(s1.pages.len() >= 2);
}

#[test]
fn static_redline_guard() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("notation_layout");
    let entries = std::fs::read_dir(dir);
    assert!(entries.is_ok());
    let entries = match entries {
        Ok(e) => e,
        Err(_) => return,
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if !name.ends_with(".rs") || name == "tests.rs" {
            continue;
        }
        let content = std::fs::read_to_string(&path).unwrap_or_default();
        assert!(!content.contains("unsafe "), "unsafe in {}", name);
        assert!(!content.contains("extern "), "extern in {}", name);
        assert!(!content.contains("HashMap"), "HashMap in {}", name);
        assert!(!content.contains("HashSet"), "HashSet in {}", name);
        assert!(!content.contains(".unwrap("), "unwrap in {}", name);
        assert!(!content.contains(".expect("), "expect in {}", name);
        assert!(!content.contains("panic!("), "panic in {}", name);
        assert!(!content.contains("//"), "comment in {}", name);
    }
}
