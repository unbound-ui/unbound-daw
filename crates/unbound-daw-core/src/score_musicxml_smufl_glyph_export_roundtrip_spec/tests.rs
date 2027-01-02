use super::*;

fn make_note(
    pitch: Option<MusicXmlPitch>,
    duration_divisions: u64,
    note_type: MusicXmlNoteType,
    voice: u8,
    staff: u8,
) -> MusicXmlNote {
    MusicXmlNote {
        pitch,
        is_chord: false,
        is_grace: false,
        duration_divisions,
        note_type,
        dots: 0,
        voice,
        staff,
        stem_up: Some(true),
        accidental: None,
        time_modification: None,
        ties: Vec::new(),
        beams: Vec::new(),
        slurs: Vec::new(),
        tuplets: Vec::new(),
        articulations: Vec::new(),
        ornaments: Vec::new(),
        fermata: None,
        lyrics: Vec::new(),
        smufl_override_codepoint: None,
    }
}

fn pitch_ok(step: PitchStep, alter: i8, octave: i8) -> MusicXmlPitch {
    match MusicXmlPitch::new(step, alter, octave) {
        Ok(p) => p,
        Err(_) => MusicXmlPitch {
            step: PitchStep::C,
            alter: 0,
            octave: 4,
        },
    }
}

fn time_sig_ok(beats: u8, beat_type: u8) -> MusicXmlTimeSignature {
    match MusicXmlTimeSignature::new(beats, beat_type) {
        Ok(t) => t,
        Err(_) => MusicXmlTimeSignature {
            beats: 4,
            beat_type: 4,
            symbol_common: false,
            symbol_cut: false,
        },
    }
}

fn tm_ok(actual: u16, normal: u16) -> MusicXmlTimeModification {
    match MusicXmlTimeModification::new(actual, normal) {
        Ok(t) => t,
        Err(_) => MusicXmlTimeModification {
            actual_notes: 3,
            normal_notes: 2,
        },
    }
}

fn build_sample_score() -> MusicXmlScore {
    let attrs_piano = MusicXmlAttributes {
        divisions: Some(12),
        key: Some(MusicXmlKeySignature {
            fifths: 1,
            is_minor: false,
        }),
        time: Some(MusicXmlTimeSignature {
            beats: 4,
            beat_type: 4,
            symbol_common: true,
            symbol_cut: false,
        }),
        staves: Some(2),
        clefs: vec![
            MusicXmlClef {
                staff_number: 1,
                sign: MusicXmlClefSign::G,
                line: 2,
                octave_change: 0,
            },
            MusicXmlClef {
                staff_number: 2,
                sign: MusicXmlClefSign::F,
                line: 4,
                octave_change: 0,
            },
        ],
        transpose: None,
    };

    let mut n1 = make_note(
        Some(pitch_ok(PitchStep::G, 0, 4)),
        12,
        MusicXmlNoteType::Quarter,
        1,
        1,
    );
    n1.articulations.push(MusicXmlArticulation::Accent);
    n1.slurs.push(MusicXmlSlur {
        number: 1,
        kind: MusicXmlTieKind::Start,
        above: Some(true),
    });
    n1.lyrics.push(MusicXmlLyric {
        number: 1,
        text: "春".to_string(),
        syllabic: "single".to_string(),
    });

    let mut n2 = make_note(
        Some(pitch_ok(PitchStep::A, 0, 4)),
        12,
        MusicXmlNoteType::Quarter,
        1,
        1,
    );
    n2.articulations.push(MusicXmlArticulation::Staccato);

    let mut n3 = make_note(
        Some(pitch_ok(PitchStep::B, 0, 4)),
        4,
        MusicXmlNoteType::Eighth,
        1,
        1,
    );
    n3.time_modification = Some(tm_ok(3, 2));
    n3.tuplets.push(MusicXmlTuplet {
        number: 1,
        kind: MusicXmlTieKind::Start,
        show_bracket: Some(true),
    });
    n3.beams.push(MusicXmlBeam {
        number: 1,
        value: MusicXmlBeamValue::Begin,
    });

    let mut n4 = make_note(
        Some(pitch_ok(PitchStep::C, 0, 5)),
        4,
        MusicXmlNoteType::Eighth,
        1,
        1,
    );
    n4.time_modification = Some(tm_ok(3, 2));
    n4.beams.push(MusicXmlBeam {
        number: 1,
        value: MusicXmlBeamValue::Continue,
    });

    let mut n5 = make_note(
        Some(pitch_ok(PitchStep::D, 0, 5)),
        4,
        MusicXmlNoteType::Eighth,
        1,
        1,
    );
    n5.time_modification = Some(tm_ok(3, 2));
    n5.tuplets.push(MusicXmlTuplet {
        number: 1,
        kind: MusicXmlTieKind::Stop,
        show_bracket: Some(true),
    });
    n5.beams.push(MusicXmlBeam {
        number: 1,
        value: MusicXmlBeamValue::End,
    });
    n5.slurs.push(MusicXmlSlur {
        number: 1,
        kind: MusicXmlTieKind::Stop,
        above: Some(true),
    });

    let mut n6 = make_note(
        Some(pitch_ok(PitchStep::F, 1, 4)),
        12,
        MusicXmlNoteType::Quarter,
        1,
        1,
    );
    n6.accidental = Some(MusicXmlAccidental::Sharp);
    n6.ties.push(MusicXmlTieKind::Start);
    n6.ornaments.push(MusicXmlOrnament::Trill);

    let mut n6_tie_end = make_note(
        Some(pitch_ok(PitchStep::F, 1, 4)),
        24,
        MusicXmlNoteType::Half,
        1,
        1,
    );
    n6_tie_end.ties.push(MusicXmlTieKind::Stop);

    let mut n7_chord_root = make_note(
        Some(pitch_ok(PitchStep::G, 0, 4)),
        24,
        MusicXmlNoteType::Half,
        1,
        1,
    );
    n7_chord_root.fermata = Some(MusicXmlFermata {
        inverted: false,
        shape: MusicXmlFermataShape::Normal,
    });
    let mut n7_chord_third = make_note(
        Some(pitch_ok(PitchStep::B, 0, 4)),
        24,
        MusicXmlNoteType::Half,
        1,
        1,
    );
    n7_chord_third.is_chord = true;

    let bass_m1 = make_note(
        Some(pitch_ok(PitchStep::G, 0, 2)),
        48,
        MusicXmlNoteType::Whole,
        2,
        2,
    );

    let m1 = MusicXmlMeasure {
        number: 1,
        implicit: false,
        items: vec![
            MusicXmlMeasureItem::Attributes(attrs_piano),
            MusicXmlMeasureItem::Direction(MusicXmlDirection {
                kind: MusicXmlDirectionKind::TempoBpm(108),
                staff: 1,
                offset_divisions: 0,
            }),
            MusicXmlMeasureItem::Direction(MusicXmlDirection {
                kind: MusicXmlDirectionKind::Dynamic(MusicXmlDynamic::Mf),
                staff: 1,
                offset_divisions: 0,
            }),
            MusicXmlMeasureItem::Harmony(MusicXmlHarmony {
                root_step: PitchStep::G,
                root_alter: 0,
                kind: "major".to_string(),
                bass_step: None,
                bass_alter: 0,
            }),
            MusicXmlMeasureItem::Note(n1),
            MusicXmlMeasureItem::Note(n2),
            MusicXmlMeasureItem::Note(n3),
            MusicXmlMeasureItem::Note(n4),
            MusicXmlMeasureItem::Note(n5),
            MusicXmlMeasureItem::Note(n6),
            MusicXmlMeasureItem::Backup(48),
            MusicXmlMeasureItem::Note(bass_m1),
        ],
    };

    let m2 = MusicXmlMeasure {
        number: 2,
        implicit: false,
        items: vec![
            MusicXmlMeasureItem::Direction(MusicXmlDirection {
                kind: MusicXmlDirectionKind::Wedge {
                    kind: MusicXmlWedgeKind::Crescendo,
                    number: 1,
                },
                staff: 1,
                offset_divisions: 0,
            }),
            MusicXmlMeasureItem::Note(n6_tie_end),
            MusicXmlMeasureItem::Note(n7_chord_root),
            MusicXmlMeasureItem::Note(n7_chord_third),
            MusicXmlMeasureItem::Barline(MusicXmlBarline {
                is_left: false,
                style: MusicXmlBarStyle::LightHeavy,
                repeat_forward: false,
                repeat_backward: true,
                ending_number: None,
            }),
        ],
    };

    let clarinet_attrs = MusicXmlAttributes {
        divisions: Some(4),
        key: Some(MusicXmlKeySignature {
            fifths: 3,
            is_minor: false,
        }),
        time: Some(time_sig_ok(4, 4)),
        staves: Some(1),
        clefs: vec![MusicXmlClef {
            staff_number: 1,
            sign: MusicXmlClefSign::G,
            line: 2,
            octave_change: 0,
        }],
        transpose: Some(MusicXmlTranspose {
            diatonic: -1,
            chromatic: -2,
            octave_change: 0,
        }),
    };

    let cl_m1 = MusicXmlMeasure {
        number: 1,
        implicit: false,
        items: vec![
            MusicXmlMeasureItem::Attributes(clarinet_attrs),
            MusicXmlMeasureItem::Note(make_note(
                Some(pitch_ok(PitchStep::A, 0, 4)),
                8,
                MusicXmlNoteType::Half,
                1,
                1,
            )),
            MusicXmlMeasureItem::Note(make_note(None, 8, MusicXmlNoteType::Half, 1, 1)),
        ],
    };

    MusicXmlScore {
        title: "春日序曲 & 变奏".to_string(),
        composer: "彭嘉旭".to_string(),
        software: "Unbound-DAW".to_string(),
        smufl_font_profile: SmuflFontProfile::Bravura,
        parts: vec![
            MusicXmlPart {
                meta: MusicXmlPartMeta {
                    id: "P1".to_string(),
                    name: "钢琴".to_string(),
                    abbreviation: "Pno.".to_string(),
                    midi_channel: Some(1),
                    midi_program: Some(1),
                },
                measures: vec![m1, m2],
            },
            MusicXmlPart {
                meta: MusicXmlPartMeta {
                    id: "P2".to_string(),
                    name: "降B单簧管".to_string(),
                    abbreviation: "Cl.".to_string(),
                    midi_channel: Some(2),
                    midi_program: Some(72),
                },
                measures: vec![cl_m1],
            },
        ],
    }
}

#[test]
fn smufl_pua_boundary_validation() {
    assert!(validate_pua_codepoint(0xE000).is_ok());
    assert!(validate_pua_codepoint(0xE050).is_ok());
    assert!(validate_pua_codepoint(0xF8FF).is_ok());
    let err_low = validate_pua_codepoint(0x0041);
    assert!(err_low.is_err());
    if let Err(e) = err_low {
        assert!(e.to_string().contains("私用区码点"));
    }
    assert!(validate_pua_codepoint(0xF900).is_err());
}

#[test]
fn smufl_registry_lookup_and_categories() {
    let reg = SmuflGlyphRegistry::new();
    assert!(reg.len() >= 100);
    assert!(!reg.is_empty());

    let g_clef = reg.lookup_codepoint(0xE050);
    assert!(g_clef.is_ok());
    if let Ok(rec) = g_clef {
        assert_eq!(rec.id, SmuflGlyphId::GClef);
        assert_eq!(rec.canonical_name, "gClef");
        assert_eq!(rec.codepoint_hex(), "U+E050");
    }

    let sharp = reg.lookup_name("accidentalSharp");
    assert!(sharp.is_ok());
    if let Ok(rec) = sharp {
        assert_eq!(rec.codepoint, 0xE262);
    }

    assert!(reg.lookup_name("nonExistentGlyph").is_err());
    assert!(reg.records_in_category(SmuflCategory::Dynamic).len() >= 15);
    assert!(reg.records_in_category(SmuflCategory::Accidental).len() >= 10);
    assert!(reg.records_in_category(SmuflCategory::Clef).len() >= 5);
}

#[test]
fn smufl_font_profile_fallback_resolution() {
    let reg = SmuflGlyphRegistry::new();
    let bravura = reg.resolve_for_profile(SmuflGlyphId::RestMaxima, SmuflFontProfile::Bravura);
    assert_eq!(bravura, Ok((SmuflGlyphId::RestMaxima, false)));

    let petaluma = reg.resolve_for_profile(SmuflGlyphId::RestMaxima, SmuflFontProfile::Petaluma);
    assert_eq!(petaluma, Ok((SmuflGlyphId::RestLonga, true)));

    let minimal = reg.resolve_for_profile(
        SmuflGlyphId::AccidentalThreeQuarterSharp,
        SmuflFontProfile::MinimalFallback,
    );
    assert_eq!(minimal, Ok((SmuflGlyphId::AccidentalSharp, true)));

    let digit_str = reg.encode_tuplet_number(32);
    assert_eq!(digit_str.chars().count(), 2);
    let ts_str = reg.encode_time_sig_number(12);
    assert_eq!(ts_str.chars().count(), 2);
}

#[test]
fn pitch_midi_and_transpose_roundtrip() {
    let c4 = pitch_ok(PitchStep::C, 0, 4);
    assert_eq!(c4.to_midi_note(), Ok(60));
    assert_eq!(MusicXmlPitch::from_midi_note(60, false), Ok(c4));

    let f_sharp = MusicXmlPitch::from_midi_note(66, false);
    assert_eq!(f_sharp, Ok(pitch_ok(PitchStep::F, 1, 4)));
    let g_flat = MusicXmlPitch::from_midi_note(66, true);
    assert_eq!(g_flat, Ok(pitch_ok(PitchStep::G, -1, 4)));

    let bb_sounding = c4.transpose(-1, -2);
    assert_eq!(bb_sounding, Ok(pitch_ok(PitchStep::B, -1, 3)));

    assert!(MusicXmlPitch::new(PitchStep::C, 3, 4).is_err());
    assert!(MusicXmlPitch::new(PitchStep::C, 0, 12).is_err());
}

#[test]
fn divisions_gcd_lcm_and_tuplet_math() {
    assert_eq!(greatest_common_divisor(48, 18), 6);
    assert_eq!(least_common_multiple(4, 6), Ok(12));

    let mut trip_note = make_note(
        Some(pitch_ok(PitchStep::C, 0, 4)),
        4,
        MusicXmlNoteType::Eighth,
        1,
        1,
    );
    trip_note.time_modification = Some(tm_ok(3, 2));
    let mut dot16 = make_note(
        Some(pitch_ok(PitchStep::D, 0, 4)),
        3,
        MusicXmlNoteType::N16th,
        1,
        1,
    );
    dot16.dots = 1;

    let opt = compute_optimal_divisions(&[trip_note, dot16], 1);
    assert_eq!(opt, Ok(24));

    assert_eq!(
        note_duration_in_divisions(MusicXmlNoteType::Eighth, 0, Some(tm_ok(3, 2)), 12),
        Ok((4, true))
    );
    assert_eq!(
        note_duration_in_divisions(MusicXmlNoteType::Quarter, 1, None, 4),
        Ok((6, true))
    );
    assert_eq!(divisions_to_midi_ticks(12, 12, 960), Ok((960, true)));
    assert_eq!(midi_ticks_to_divisions(480, 960, 12), Ok((6, true)));

    let (_, exact_quant) = match divisions_to_midi_ticks(1, 7, 960) {
        Ok(pair) => pair,
        Err(_) => (0, true),
    };
    assert!(!exact_quant);
}

#[test]
fn xml_escape_and_unescape_roundtrip() {
    let raw = "A & B <C> \"D\" 'E' \u{E050}";
    let escaped = escape_xml_attr(raw);
    assert!(!escaped.contains('<'));
    assert!(escaped.contains("&amp;"));
    assert_eq!(unescape_xml_entities(&escaped), Ok(raw.to_string()));
    assert_eq!(
        unescape_xml_entities("&#xE050;"),
        Ok("\u{E050}".to_string())
    );
    assert_eq!(
        unescape_xml_entities("&#57424;"),
        Ok("\u{E050}".to_string())
    );
    assert!(unescape_xml_entities("&unknown;").is_err());
    assert!(unescape_xml_entities("&amp").is_err());
}

#[test]
fn full_musicxml_smufl_roundtrip_is_lossless() {
    let score = build_sample_score();
    let export_opts = ExportOptions::default();
    let import_opts = ImportOptions::default();
    let result = run_musicxml_smufl_roundtrip(&score, &export_opts, &import_opts);
    assert!(result.is_ok());
    if let Ok((exported, imported, audit)) = result {
        assert!(exported.xml.contains("<score-partwise version=\"4.0\">"));
        assert!(exported.xml.contains("<other-notation smufl="));
        assert!(exported.xml.contains("春日序曲 &amp; 变奏"));
        assert_eq!(exported.exported_parts, 2);
        assert_eq!(exported.exported_measures, 3);
        assert_eq!(imported.imported_parts, 2);
        assert_eq!(imported.imported_measures, 3);
        assert!(audit.is_lossless);
        assert_eq!(audit.error_count, 0);
        assert_eq!(audit.degraded_count, 0);
        assert!(audit.checked_ties >= 2);
        assert!(audit.checked_slurs >= 2);
        assert!(audit.checked_tuplets >= 2);
        assert!(audit.checked_expressions >= 4);
    }
}

#[test]
fn minimal_profile_logs_degradation_warnings() {
    let mut score = build_sample_score();
    if let Some(first_part) = score.parts.first_mut()
        && let Some(first_m) = first_part.measures.first_mut()
    {
        let mut special = make_note(
            Some(pitch_ok(PitchStep::E, 0, 4)),
            12,
            MusicXmlNoteType::Quarter,
            1,
            1,
        );
        special.accidental = Some(MusicXmlAccidental::ThreeQuarterSharp);
        special.smufl_override_codepoint = Some(0xE285);
        first_m.items.push(MusicXmlMeasureItem::Note(special));
    }
    let export_opts = ExportOptions {
        font_profile: SmuflFontProfile::MinimalFallback,
        strict_measure_balance: false,
        ..ExportOptions::default()
    };
    let import_opts = ImportOptions {
        target_font_profile: SmuflFontProfile::MinimalFallback,
        strict_measure_balance: false,
        ..ImportOptions::default()
    };
    let res = run_musicxml_smufl_roundtrip(&score, &export_opts, &import_opts);
    assert!(res.is_ok());
    if let Ok((exported, _, audit)) = res {
        let fb = exported
            .degradation_log
            .filter_by_code(RoundtripWarningCode::GlyphProfileFallback);
        assert!(!fb.is_empty());
        assert!(!audit.is_lossless);
        assert!(audit.degraded_count > 0);
        let text = audit.degradation_log.format_zh();
        assert!(text.contains("降级"));
        assert!(text.contains("GLYPH_PROFILE_FALLBACK"));
    }
}

#[test]
fn span_integrity_detects_dangling_tie_slur_tuplet() {
    let mut n1 = make_note(
        Some(pitch_ok(PitchStep::C, 0, 4)),
        4,
        MusicXmlNoteType::Quarter,
        1,
        1,
    );
    n1.ties.push(MusicXmlTieKind::Start);
    n1.slurs.push(MusicXmlSlur {
        number: 2,
        kind: MusicXmlTieKind::Stop,
        above: None,
    });
    n1.tuplets.push(MusicXmlTuplet {
        number: 1,
        kind: MusicXmlTieKind::Start,
        show_bracket: Some(true),
    });

    let score = MusicXmlScore {
        title: "悬空检测".to_string(),
        composer: "测试".to_string(),
        software: "Unbound-DAW".to_string(),
        smufl_font_profile: SmuflFontProfile::Bravura,
        parts: vec![MusicXmlPart {
            meta: MusicXmlPartMeta {
                id: "P1".to_string(),
                name: "测试分部".to_string(),
                abbreviation: "T.".to_string(),
                midi_channel: None,
                midi_program: None,
            },
            measures: vec![MusicXmlMeasure {
                number: 1,
                implicit: false,
                items: vec![MusicXmlMeasureItem::Note(n1)],
            }],
        }],
    };
    let log = validate_span_integrity(&score);
    assert!(
        !log.filter_by_code(RoundtripWarningCode::DanglingTieStart)
            .is_empty()
    );
    assert!(
        !log.filter_by_code(RoundtripWarningCode::DanglingSlur)
            .is_empty()
    );
    assert!(
        !log.filter_by_code(RoundtripWarningCode::DanglingTuplet)
            .is_empty()
    );
}

#[test]
fn measure_duration_balance_strict_and_lenient() {
    let m = MusicXmlMeasure {
        number: 1,
        implicit: false,
        items: vec![MusicXmlMeasureItem::Note(make_note(
            Some(pitch_ok(PitchStep::C, 0, 4)),
            3,
            MusicXmlNoteType::Quarter,
            1,
            1,
        ))],
    };
    let mut log = DegradationLog::new();
    let strict_err =
        validate_measure_duration_balance("P1", &m, 4, time_sig_ok(4, 4), true, &mut log);
    assert!(strict_err.is_err());

    let lenient_ok =
        validate_measure_duration_balance("P1", &m, 4, time_sig_ok(4, 4), false, &mut log);
    assert!(lenient_ok.is_ok());
    assert_eq!(log.len(), 1);
    assert!(log.format_zh().contains("MEASURE_DURATION_IMBALANCE"));
}

#[test]
fn parser_rejects_malformed_xml_and_duplicate_parts() {
    let opts = ImportOptions::default();
    assert!(import_musicxml_40("<score-partwise>", &opts).is_err());
    assert!(import_musicxml_40("<wrong-root/>", &opts).is_err());
    assert!(import_musicxml_40("<score-partwise></other>", &opts).is_err());

    let dup_score = MusicXmlScore {
        title: "重复".to_string(),
        composer: "测试".to_string(),
        software: "Unbound-DAW".to_string(),
        smufl_font_profile: SmuflFontProfile::Bravura,
        parts: vec![
            MusicXmlPart {
                meta: MusicXmlPartMeta {
                    id: "P1".to_string(),
                    name: "A".to_string(),
                    abbreviation: "".to_string(),
                    midi_channel: None,
                    midi_program: None,
                },
                measures: vec![],
            },
            MusicXmlPart {
                meta: MusicXmlPartMeta {
                    id: "P1".to_string(),
                    name: "B".to_string(),
                    abbreviation: "".to_string(),
                    midi_channel: None,
                    midi_program: None,
                },
                measures: vec![],
            },
        ],
    };
    let dup_err = export_musicxml_40(&dup_score, &ExportOptions::default());
    assert!(matches!(dup_err, Err(SpecError::DuplicatePartId(_))));
}
