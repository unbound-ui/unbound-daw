use super::{
    AnnotationKind, DiagnosticSeverity, FootSide, HarpRangeSpec, HarpScoreAnalyzer, HarpSpecError,
    HarpTimingConfig, KeySignaturePreset, NoteSpelling, PedalChangeTiming, PedalDiagramConfig,
    PedalDiagramStyle, PedalLetter, PedalPosition, PedalState, PitchEvent, PlannerConfig,
    build_pedal_diagram_geometry, enharmonic_spellings_for_midi,
    enharmonic_spellings_for_pitch_class, glissando_preset_diminished_seventh,
    glissando_preset_dominant_seventh, glissando_preset_pentatonic, pitch_class_label_zh,
};
use std::collections::{BTreeMap, BTreeSet};

#[test]
fn pedal_letter_order_and_foot_assignments() {
    let order = PedalLetter::all_diagram_order();
    assert_eq!(
        order,
        [
            PedalLetter::D,
            PedalLetter::C,
            PedalLetter::B,
            PedalLetter::E,
            PedalLetter::F,
            PedalLetter::G,
            PedalLetter::A,
        ]
    );
    assert_eq!(PedalLetter::left_foot_letters().len(), 3);
    assert_eq!(PedalLetter::right_foot_letters().len(), 4);
    for l in PedalLetter::left_foot_letters() {
        assert_eq!(l.foot_side(), FootSide::Left);
        assert_eq!(l.foot_side().short_code(), "L");
        assert_eq!(l.foot_side().label_zh(), "左脚");
    }
    for l in PedalLetter::right_foot_letters() {
        assert_eq!(l.foot_side(), FootSide::Right);
        assert_eq!(l.foot_side().short_code(), "R");
        assert_eq!(l.foot_side().label_zh(), "右脚");
    }
    for (idx, l) in order.into_iter().enumerate() {
        assert_eq!(l.diagram_index(), idx);
        assert_eq!(PedalLetter::from_char(l.ascii_char()), Some(l));
        assert_eq!(format!("{}", l), l.as_str());
        assert!(!l.solfege_zh().is_empty());
    }
}

#[test]
fn pedal_position_metrics_and_tokens() {
    assert_eq!(PedalPosition::Flat.semitone_offset(), -1);
    assert_eq!(PedalPosition::Natural.semitone_offset(), 0);
    assert_eq!(PedalPosition::Sharp.semitone_offset(), 1);
    assert_eq!(PedalPosition::Flat.step_distance(PedalPosition::Sharp), 2);
    assert_eq!(PedalPosition::Flat.step_delta(PedalPosition::Sharp), 2);
    assert_eq!(PedalPosition::Sharp.step_delta(PedalPosition::Flat), -2);
    assert_eq!(
        PedalPosition::Natural.step_distance(PedalPosition::Natural),
        0
    );
    assert_eq!(
        PedalPosition::from_token_char('b'),
        Some(PedalPosition::Flat)
    );
    assert_eq!(
        PedalPosition::from_token_char('♭'),
        Some(PedalPosition::Flat)
    );
    assert_eq!(
        PedalPosition::from_token_char('^'),
        Some(PedalPosition::Flat)
    );
    assert_eq!(
        PedalPosition::from_token_char('n'),
        Some(PedalPosition::Natural)
    );
    assert_eq!(
        PedalPosition::from_token_char('-'),
        Some(PedalPosition::Natural)
    );
    assert_eq!(
        PedalPosition::from_token_char('#'),
        Some(PedalPosition::Sharp)
    );
    assert_eq!(
        PedalPosition::from_token_char('v'),
        Some(PedalPosition::Sharp)
    );
    assert_eq!(PedalPosition::from_token_char('x'), None);
}

#[test]
fn pedal_state_parsing_and_formatting_roundtrip() {
    let raw = "^-^ | v-^-";
    let state = PedalState::from_diagram_string(raw);
    assert!(state.is_ok());
    if let Ok(st) = state {
        assert_eq!(st.to_diagram_string(), "^-^|v-^-");
        assert_eq!(st.position_of(PedalLetter::D), PedalPosition::Flat);
        assert_eq!(st.position_of(PedalLetter::C), PedalPosition::Natural);
        assert_eq!(st.position_of(PedalLetter::B), PedalPosition::Flat);
        assert_eq!(st.position_of(PedalLetter::E), PedalPosition::Sharp);
        assert_eq!(st.position_of(PedalLetter::F), PedalPosition::Natural);
        assert_eq!(st.position_of(PedalLetter::G), PedalPosition::Flat);
        assert_eq!(st.position_of(PedalLetter::A), PedalPosition::Natural);
        let two_row = st.to_two_row_text();
        assert!(two_row.contains("D C B | E F G A"));
        assert!(st.to_ascii_compact().contains('|'));
        assert!(st.to_unicode_compact().contains('|'));
        assert!(
            !st.format_with_style(PedalDiagramStyle::BoxDiagram)
                .is_empty()
        );
        assert!(
            !st.format_with_style(PedalDiagramStyle::InlineLetters)
                .is_empty()
        );
        assert!(
            !st.format_with_style(PedalDiagramStyle::TwoRowText)
                .is_empty()
        );
        assert!(
            !st.format_with_style(PedalDiagramStyle::UnicodeCompact)
                .is_empty()
        );
    }
    let named = PedalState::parse_named_tokens("Db Cn Bb | E# Fn Gb An");
    assert!(named.is_ok());
    assert!(PedalState::from_diagram_string("^-^").is_err());
    assert!(PedalState::from_diagram_string("^-^|v-?z").is_err());
    assert!(PedalState::parse_named_tokens("Db Db Bb E F G A").is_err());
    assert!(PedalState::parse_named_tokens("Db Cn Bb E F G").is_err());
}

#[test]
fn pedal_state_diff_and_foot_change_counts() {
    let base = PedalState::c_major();
    let target = base
        .with_position(PedalLetter::D, PedalPosition::Flat)
        .with_position(PedalLetter::B, PedalPosition::Sharp)
        .with_position(PedalLetter::F, PedalPosition::Sharp);
    let diffs = base.diff_entries(&target);
    assert_eq!(diffs.len(), 3);
    assert_eq!(base.foot_change_counts(&target), (2, 1));
    assert_eq!(base.total_notch_distance(&target), 3);
    assert_ne!(base.fingerprint(), target.fingerprint());
    let flat_to_sharp = PedalState::all_flat().diff_entries(&PedalState::all_sharp());
    assert_eq!(flat_to_sharp.len(), 7);
    assert!(flat_to_sharp.iter().all(|d| d.requires_double_step));
    assert_eq!(
        PedalState::all_flat().total_notch_distance(&PedalState::all_sharp()),
        14
    );
}

#[test]
fn key_signature_presets_cover_all_fifteen_keys() {
    for fifths in -7_i8..=7_i8 {
        let preset = KeySignaturePreset::from_fifths(fifths);
        assert!(preset.is_some());
        if let Some(p) = preset {
            assert_eq!(p.fifths(), fifths);
            let st = p.to_pedal_state();
            assert_eq!(st.active_pitch_classes().len(), 7);
        }
    }
    assert_eq!(
        KeySignaturePreset::CMajor.to_pedal_state(),
        PedalState::c_major()
    );
    assert_eq!(
        KeySignaturePreset::CFlatMajor.to_pedal_state(),
        PedalState::all_flat()
    );
    assert_eq!(
        KeySignaturePreset::CSharpMajor.to_pedal_state(),
        PedalState::all_sharp()
    );
    assert!(KeySignaturePreset::from_fifths(8).is_none());
    assert!(KeySignaturePreset::from_fifths(-8).is_none());
}

#[test]
fn note_spelling_and_enharmonic_equivalence() {
    let cs4 = NoteSpelling::new(PedalLetter::C, 1, 4);
    assert!(cs4.is_ok());
    if let Ok(sp) = cs4 {
        assert_eq!(sp.midi_note(), Ok(61));
        assert_eq!(sp.pitch_class(), 1);
        assert_eq!(sp.format_ascii(), "C#4");
        assert_eq!(sp.format_unicode(), "C♯4");
    }
    assert!(matches!(
        NoteSpelling::new(PedalLetter::F, 2, 4),
        Err(HarpSpecError::DoubleAccidentalNotSupported { .. })
    ));
    assert_eq!(enharmonic_spellings_for_midi(61).len(), 2);
    assert!(enharmonic_spellings_for_pitch_class(0).len() >= 2);
    for pc in 0..12_u8 {
        assert!(!pitch_class_label_zh(pc).is_empty());
    }
}

#[test]
fn homophone_doubling_and_pitch_class_queries() {
    let st = PedalState::c_major()
        .with_position(PedalLetter::E, PedalPosition::Sharp)
        .with_position(PedalLetter::F, PedalPosition::Natural);
    let groups = st.homophone_groups();
    assert!(!groups.is_empty());
    let f_letters = st.letters_for_pitch_class(5);
    assert!(f_letters.contains(&PedalLetter::E));
    assert!(f_letters.contains(&PedalLetter::F));
    assert!(st.is_pitch_class_available(5));
    assert!(!st.is_pitch_class_available(6));
}

#[test]
fn diagram_geometry_layout_and_highlights() {
    let st = PedalState::c_major()
        .with_position(PedalLetter::B, PedalPosition::Flat)
        .with_position(PedalLetter::F, PedalPosition::Sharp);
    let mut changed = BTreeSet::new();
    changed.insert(PedalLetter::B);
    let cfg = PedalDiagramConfig::default();
    let geo = build_pedal_diagram_geometry(&st, &changed, &cfg, PedalDiagramStyle::BoxDiagram);
    assert!(geo.is_ok());
    if let Ok(g) = geo {
        assert_eq!(g.notches.len(), 7);
        assert_eq!(g.labels.len(), 7);
        assert!(g.divider.is_some());
        assert!(g.width > 0.0 && g.height > 0.0);
        let b_notch = g.notches.iter().find(|n| n.letter == PedalLetter::B);
        assert!(b_notch.map(|n| n.highlighted).unwrap_or(false));
        let f_notch = g.notches.iter().find(|n| n.letter == PedalLetter::F);
        assert!(f_notch.map(|n| !n.highlighted).unwrap_or(false));
        assert!(g.accessible_summary.contains("竖琴七踏板状态"));
    }
    let compact = PedalDiagramConfig::compact();
    let g2 =
        build_pedal_diagram_geometry(&st, &changed, &compact, PedalDiagramStyle::UnicodeCompact);
    assert!(g2.is_ok());
    if let Ok(g) = g2 {
        assert!(g.labels.is_empty());
    }
    let mut bad = PedalDiagramConfig::default();
    bad.slot_spacing = -1.0;
    assert!(matches!(
        build_pedal_diagram_geometry(&st, &changed, &bad, PedalDiagramStyle::BoxDiagram),
        Err(HarpSpecError::InvalidDiagramLayout { .. })
    ));
}

#[test]
fn harp_range_and_timing_validation() {
    let r47 = HarpRangeSpec::concert_47_string();
    assert_eq!(r47.string_count, 47);
    assert!(r47.contains_midi(24));
    assert!(r47.contains_midi(103));
    assert!(!r47.contains_midi(23));
    assert!(!r47.contains_midi(104));
    assert_eq!(r47.nearest_playable_midi(10), 24);
    assert_eq!(r47.nearest_playable_midi(120), 103);
    assert_eq!(HarpRangeSpec::semi_grand_46_string().string_count, 46);
    assert_eq!(HarpRangeSpec::studio_44_string().string_count, 44);

    let timing = HarpTimingConfig::default();
    assert_eq!(timing.ticks_to_ms(480), Ok(625));
    assert_eq!(
        timing.classify_gap(100, false, false),
        PedalChangeTiming::Impossible
    );
    assert_eq!(
        timing.classify_gap(300, true, false),
        PedalChangeTiming::Impossible
    );
    assert_eq!(
        timing.classify_gap(380, false, true),
        PedalChangeTiming::Impossible
    );
    assert_eq!(
        timing.classify_gap(2000, false, false),
        PedalChangeTiming::Ample
    );
    assert!(PedalChangeTiming::Comfortable.is_playable());
    assert!(!PedalChangeTiming::Impossible.is_playable());

    let mut bad_timing = HarpTimingConfig::default();
    bad_timing.tempo_bpm = 0.0;
    assert!(matches!(
        bad_timing.validate(),
        Err(HarpSpecError::InvalidTempoBpm(_))
    ));
    bad_timing.tempo_bpm = 120.0;
    bad_timing.ticks_per_quarter = 0;
    assert!(matches!(
        bad_timing.validate(),
        Err(HarpSpecError::InvalidTicksPerQuarter(0))
    ));
}

#[test]
fn solver_handles_simple_and_impossible_windows() {
    let c_maj = PedalState::c_major();
    let target: BTreeSet<u8> = [0, 4, 7, 10].into_iter().collect();
    let solved = HarpScoreAnalyzer::solve_window_state(&c_maj, &target, &BTreeMap::new(), true);
    assert!(solved.is_some());
    if let Some((st, cost)) = solved {
        assert!(HarpScoreAnalyzer::check_pitch_classes_in_state(&st, &target).is_empty());
        assert!(cost > 0);
    }
    let eight_pcs: BTreeSet<u8> = [0, 1, 2, 3, 4, 5, 6, 7].into_iter().collect();
    assert!(
        HarpScoreAnalyzer::solve_window_state(&c_maj, &eight_pcs, &BTreeMap::new(), true).is_none()
    );
}

#[test]
fn plan_sequence_produces_annotations_and_respellings() {
    let cfg = PlannerConfig::default();
    let events = vec![
        PitchEvent::new(1, 0, 480, 60),
        PitchEvent::new(1, 0, 480, 64),
        PitchEvent::new(1, 0, 480, 67),
        PitchEvent::new(2, 0, 480, 61),
        PitchEvent::new(2, 0, 480, 65),
        PitchEvent::new(2, 0, 480, 68),
        PitchEvent::new(10, 0, 480, 61).with_spelling(NoteSpelling {
            letter: PedalLetter::D,
            alter: -1,
            octave: 4,
        }),
    ];
    let plan = HarpScoreAnalyzer::plan_sequence(&events, &cfg);
    assert!(plan.is_ok());
    if let Ok(p) = plan {
        assert_eq!(p.window_plans.len(), 3);
        assert!(p.total_pedal_changes >= 2);
        assert!(p.is_fully_playable);
        assert!(
            p.annotations
                .iter()
                .any(|a| a.kind == AnnotationKind::InitialDiagram)
        );
        assert!(
            p.annotations
                .iter()
                .any(|a| a.kind == AnnotationKind::CourtesyReminder)
        );
        let lines = HarpScoreAnalyzer::export_report_lines(&p);
        assert!(lines.len() >= 2);
        let plan2 = HarpScoreAnalyzer::plan_sequence(&events, &cfg);
        assert_eq!(plan2.ok().map(|x| x.digest), Some(p.digest));
    }
}

#[test]
fn plan_sequence_detects_out_of_range_and_fast_changes() {
    let mut cfg = PlannerConfig::default();
    cfg.timing.tempo_bpm = 240.0;
    let events = vec![
        PitchEvent::new(1, 0, 120, 20),
        PitchEvent::new(1, 60, 120, 61),
        PitchEvent::new(1, 120, 120, 62),
        PitchEvent::new(1, 180, 120, 63),
    ];
    let plan = HarpScoreAnalyzer::plan_sequence(&events, &cfg);
    assert!(plan.is_ok());
    if let Ok(p) = plan {
        assert!(!p.is_fully_playable);
        assert!(
            p.diagnostics
                .iter()
                .any(|d| d.severity == DiagnosticSeverity::Error)
        );
        assert!(p.diagnostics.iter().any(|d| d.code == "HARP_OUT_OF_RANGE"));
    }
    assert!(matches!(
        HarpScoreAnalyzer::plan_sequence(&[], &cfg),
        Err(HarpSpecError::EmptyPitchSequence)
    ));
}

#[test]
fn plan_sequence_rejects_invalid_measure_and_mismatched_spelling() {
    let cfg = PlannerConfig::default();
    let bad_measure = vec![PitchEvent::new(0, 0, 480, 60)];
    assert!(matches!(
        HarpScoreAnalyzer::plan_sequence(&bad_measure, &cfg),
        Err(HarpSpecError::InvalidMeasure(0))
    ));
    let bad_spell = vec![PitchEvent::new(1, 0, 480, 60).with_spelling(NoteSpelling {
        letter: PedalLetter::D,
        alter: 0,
        octave: 4,
    })];
    assert!(matches!(
        HarpScoreAnalyzer::plan_sequence(&bad_spell, &cfg),
        Err(HarpSpecError::InvalidNoteSpelling { .. })
    ));
}

#[test]
fn plan_sequence_rejects_capacity_exceeded() {
    let mut cfg = PlannerConfig::default();
    cfg.max_events = 2;
    let events = vec![
        PitchEvent::new(1, 0, 480, 60),
        PitchEvent::new(1, 480, 480, 62),
        PitchEvent::new(1, 960, 480, 64),
    ];
    assert!(matches!(
        HarpScoreAnalyzer::plan_sequence(&events, &cfg),
        Err(HarpSpecError::CapacityExceeded { .. })
    ));
}

#[test]
fn glissando_presets_and_checks() {
    let dom7 = glissando_preset_dominant_seventh(7);
    let dom7_target: BTreeSet<u8> = [7, 11, 2, 5].into_iter().collect();
    assert!(HarpScoreAnalyzer::check_glissando(&dom7, &dom7_target).is_subset_playable);

    let dim7 = glissando_preset_diminished_seventh(0);
    let dim7_target: BTreeSet<u8> = [0, 3, 6, 9].into_iter().collect();
    assert!(HarpScoreAnalyzer::check_glissando(&dim7, &dim7_target).is_subset_playable);

    let penta = glissando_preset_pentatonic(0);
    let penta_target: BTreeSet<u8> = [0, 2, 4, 7, 9].into_iter().collect();
    assert!(HarpScoreAnalyzer::check_glissando(&penta, &penta_target).is_subset_playable);

    let bad_check = HarpScoreAnalyzer::check_glissando(&PedalState::c_major(), &dim7_target);
    assert!(!bad_check.is_subset_playable);
    assert!(bad_check.recommended_state.is_some());
}

#[test]
fn audit_pedal_transitions_flags_too_fast_same_foot() {
    let timing = HarpTimingConfig::default();
    let s0 = PedalState::c_major();
    let s1 = s0.with_position(PedalLetter::B, PedalPosition::Flat);
    let s2 = s1.with_position(PedalLetter::C, PedalPosition::Sharp);
    let states = vec![(1, 0, s0), (1, 120, s1), (1, 180, s2)];
    let diags = HarpScoreAnalyzer::audit_pedal_transitions(&states, &timing, 1920);
    assert!(diags.is_ok());
    if let Ok(ds) = diags {
        assert!(!ds.is_empty());
        assert_eq!(ds[0].code, "AUDIT_PEDAL_TOO_FAST");
    }
    assert!(matches!(
        HarpScoreAnalyzer::audit_pedal_transitions(&states, &timing, 0),
        Err(HarpSpecError::InvalidTicksPerQuarter(0))
    ));
}

#[test]
fn error_messages_are_chinese_and_non_empty() {
    let errs = vec![
        HarpSpecError::InvalidMeasure(0),
        HarpSpecError::InvalidTempoBpm(-1.0),
        HarpSpecError::InvalidTicksPerQuarter(0),
        HarpSpecError::InvalidOctaveRange {
            min_midi: 80,
            max_midi: 40,
        },
        HarpSpecError::EmptyPitchSequence,
        HarpSpecError::OutOfHarpRange {
            midi: 10,
            min: 24,
            max: 103,
        },
        HarpSpecError::InvalidPedalSequence("bad".to_string()),
        HarpSpecError::InvalidLetterOrder("bad".to_string()),
        HarpSpecError::DoubleAccidentalNotSupported {
            letter: PedalLetter::C,
            alter: 2,
        },
        HarpSpecError::InvalidNoteSpelling {
            letter: PedalLetter::C,
            alter: 0,
            midi: 61,
        },
        HarpSpecError::InvalidDiagramLayout {
            width: 0.0,
            height: -1.0,
        },
        HarpSpecError::CapacityExceeded {
            kind: "事件",
            limit: 10,
            actual: 20,
        },
    ];
    for e in errs {
        let msg = e.to_string();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
    }
}
