use super::{
    ChordAlteration, ChordDisplayStyle, ChordExtensionKind, ChordLayoutConfig, ChordQuality,
    ChordSymbolAnchor, ChordSymbolError, NoteLetter, SpelledPitch, TransposeSpec,
    layout_chord_symbols, parse_chord_symbol,
};

fn approx_eq(a: f32, b: f32) -> bool {
    (a - b).abs() < 0.001
}

#[test]
fn parse_basic_triads_and_extensions() {
    let c = parse_chord_symbol("C").ok();
    assert!(c.is_some());
    if let Some(chord) = c {
        assert_eq!(chord.root.letter, NoteLetter::C);
        assert_eq!(chord.root.alter, 0);
        assert_eq!(chord.quality, ChordQuality::Major);
        assert_eq!(chord.extension, ChordExtensionKind::None);
        assert_eq!(chord.pitch_classes().len(), 3);
        assert_eq!(chord.format(ChordDisplayStyle::StandardAscii), "C");
    }

    let dm7 = parse_chord_symbol("Dm7").ok();
    assert!(dm7.is_some());
    if let Some(chord) = dm7 {
        assert_eq!(chord.quality, ChordQuality::Minor);
        assert_eq!(chord.extension, ChordExtensionKind::Seventh);
        assert_eq!(chord.format(ChordDisplayStyle::JazzUnicode), "D-7");
        assert_eq!(chord.format(ChordDisplayStyle::LeadSheetCompact), "Dm7");
        let pcs: Vec<u8> = chord.pitch_classes().into_iter().collect();
        assert_eq!(pcs, vec![0, 2, 5, 9]);
    }

    let g13 = parse_chord_symbol("G13b9").ok();
    assert!(g13.is_some());
    if let Some(chord) = g13 {
        assert_eq!(chord.quality, ChordQuality::Dominant);
        assert_eq!(chord.extension, ChordExtensionKind::Thirteenth);
        assert_eq!(
            chord.alterations,
            vec![ChordAlteration {
                degree: 9,
                alter: -1
            }]
        );
        assert_eq!(chord.format(ChordDisplayStyle::JazzUnicode), "G13(♭9)");
    }
}

#[test]
fn parse_slash_bass_and_six_nine_chord() {
    let six_nine = parse_chord_symbol("C6/9").ok();
    assert!(six_nine.is_some());
    if let Some(chord) = six_nine {
        assert_eq!(chord.extension, ChordExtensionKind::SixthNinth);
        assert_eq!(chord.bass, None);
        assert_eq!(chord.format(ChordDisplayStyle::StandardAscii), "C6/9");
    }

    let slash = parse_chord_symbol("F#maj7/E").ok();
    assert!(slash.is_some());
    if let Some(chord) = slash {
        assert_eq!(chord.root.letter, NoteLetter::F);
        assert_eq!(chord.root.alter, 1);
        assert_eq!(chord.extension, ChordExtensionKind::MajorSeventh);
        assert_eq!(
            chord.bass,
            Some(SpelledPitch {
                letter: NoteLetter::E,
                alter: 0
            })
        );
        assert_eq!(chord.format(ChordDisplayStyle::JazzUnicode), "F♯Δ7/E");
    }
}

#[test]
fn transpose_for_bb_eb_f_instruments_and_concert() {
    let concert_spec = TransposeSpec::concert();
    let bb_spec = TransposeSpec::bb_instrument_written();
    let eb_spec = TransposeSpec::eb_instrument_written();
    let f_spec = TransposeSpec::f_instrument_written();

    let cmaj7 = parse_chord_symbol("Cmaj7").ok();
    assert!(cmaj7.is_some());
    if let Some(chord) = cmaj7 {
        let same = chord.transpose(&concert_spec).ok();
        assert_eq!(
            same.as_ref()
                .map(|c| c.format(ChordDisplayStyle::StandardAscii)),
            Some(String::from("Cmaj7"))
        );

        let bb = chord.transpose(&bb_spec).ok();
        assert_eq!(
            bb.as_ref()
                .map(|c| c.format(ChordDisplayStyle::StandardAscii)),
            Some(String::from("Dmaj7"))
        );

        let eb = chord.transpose(&eb_spec).ok();
        assert_eq!(
            eb.as_ref()
                .map(|c| c.format(ChordDisplayStyle::StandardAscii)),
            Some(String::from("Amaj7"))
        );

        let f = chord.transpose(&f_spec).ok();
        assert_eq!(
            f.as_ref()
                .map(|c| c.format(ChordDisplayStyle::StandardAscii)),
            Some(String::from("Gmaj7"))
        );
    }

    let bad = TransposeSpec {
        semitones: 30,
        prefer_flats: false,
        diatonic_hint: None,
    };
    let err = bad.validate().err();
    assert!(matches!(err, Some(ChordSymbolError::InvalidTranspose(_))));
    if let Some(e) = err {
        assert!(e.to_string().contains("半音偏移"));
    }
}

#[test]
fn chinese_error_messages_on_invalid_inputs() {
    let empty_err = parse_chord_symbol("   ").err();
    assert_eq!(empty_err, Some(ChordSymbolError::EmptyInput));
    assert_eq!(
        empty_err.map(|e| e.to_string()),
        Some(String::from("和弦符号不能为空"))
    );

    let root_err = parse_chord_symbol("Hmaj7").err();
    assert!(matches!(root_err, Some(ChordSymbolError::InvalidRoot(_))));
    if let Some(e) = root_err {
        assert!(e.to_string().contains("根音"));
    }

    let bass_err = parse_chord_symbol("C/Z").err();
    assert!(matches!(bass_err, Some(ChordSymbolError::InvalidBass(_))));
    if let Some(e) = bass_err {
        assert!(e.to_string().contains("斜杠低音"));
    }

    let ext_err = parse_chord_symbol("Cfoo").err();
    assert!(matches!(
        ext_err,
        Some(ChordSymbolError::InvalidExtension(_))
    ));
    if let Some(e) = ext_err {
        assert!(e.to_string().contains("延伸音"));
    }
}

#[test]
fn parse_modifiers_added_and_omitted_degrees() {
    let chord = parse_chord_symbol("C7alt").ok();
    assert!(chord.is_some());
    if let Some(c) = chord {
        assert_eq!(c.alterations.len(), 2);
        assert!(c.pitch_classes().contains(&6));
        assert!(c.pitch_classes().contains(&1));
    }

    let add9 = parse_chord_symbol("Gadd9omit5").ok();
    assert!(add9.is_some());
    if let Some(c) = add9 {
        assert_eq!(c.added_degrees, vec![9]);
        assert_eq!(c.omitted_degrees, vec![5]);
        let pcs: Vec<u8> = c.pitch_classes().into_iter().collect();
        assert_eq!(pcs, vec![7, 9, 11]);
    }
}

#[test]
fn layout_resolves_horizontal_overlap_and_aligns_baseline() {
    let c1 = parse_chord_symbol("Cmaj7").ok();
    let c2 = parse_chord_symbol("F#m7b5").ok();
    let c3 = parse_chord_symbol("G7(b9#11)").ok();
    assert!(c1.is_some() && c2.is_some() && c3.is_some());

    if let (Some(s1), Some(s2), Some(s3)) = (c1, c2, c3) {
        let anchors = vec![
            ChordSymbolAnchor {
                id: 1,
                tick: 0,
                x_sp: 10.0,
                highest_content_y_sp: 4.0,
                symbol: s1,
            },
            ChordSymbolAnchor {
                id: 2,
                tick: 480,
                x_sp: 11.0,
                highest_content_y_sp: 6.5,
                symbol: s2,
            },
            ChordSymbolAnchor {
                id: 3,
                tick: 960,
                x_sp: 40.0,
                highest_content_y_sp: 2.0,
                symbol: s3,
            },
        ];

        let cfg = ChordLayoutConfig::default();
        let report = layout_chord_symbols(&anchors, &cfg).ok();
        assert!(report.is_some());
        if let Some(rep) = report {
            assert_eq!(rep.placed.len(), 3);
            assert!(approx_eq(rep.system_baseline_y_sp, 8.0));
            assert!(!rep.has_horizontal_overlap(cfg.min_horizontal_gap_sp));
            assert!(rep.placed[1].was_shifted_x);
            assert!(!rep.required_column_expansions().is_empty());
            for item in &rep.placed {
                assert!(approx_eq(item.baseline_y_sp, 8.0));
            }
        }
    }
}

#[test]
fn layout_stacks_lanes_when_system_width_is_tight() {
    let a = parse_chord_symbol("Cmaj7").ok();
    let b = parse_chord_symbol("Dm7").ok();
    assert!(a.is_some() && b.is_some());

    if let (Some(s1), Some(s2)) = (a, b) {
        let anchors = vec![
            ChordSymbolAnchor {
                id: 10,
                tick: 0,
                x_sp: 0.0,
                highest_content_y_sp: 2.0,
                symbol: s1,
            },
            ChordSymbolAnchor {
                id: 11,
                tick: 240,
                x_sp: 1.0,
                highest_content_y_sp: 2.0,
                symbol: s2,
            },
        ];

        let cfg = ChordLayoutConfig {
            system_width_sp: 7.0,
            ..ChordLayoutConfig::default()
        };
        let report = layout_chord_symbols(&anchors, &cfg).ok();
        assert!(report.is_some());
        if let Some(rep) = report {
            assert_eq!(rep.max_lane_count, 2);
            assert!(!rep.has_horizontal_overlap(cfg.min_horizontal_gap_sp));
            assert!(rep.placed[1].baseline_y_sp > rep.placed[0].baseline_y_sp);
        }
    }
}

#[test]
fn layout_config_validation_rejects_invalid_values() {
    let bad = ChordLayoutConfig {
        font_scale_sp: 0.2,
        ..ChordLayoutConfig::default()
    };
    let err = bad.validate().err();
    assert!(matches!(
        err,
        Some(ChordSymbolError::InvalidLayoutConfig(_))
    ));
    if let Some(e) = err {
        assert!(e.to_string().contains("字号缩放"));
    }

    let empty_report = layout_chord_symbols(&[], &ChordLayoutConfig::default()).ok();
    assert!(empty_report.is_some());
    if let Some(rep) = empty_report {
        assert_eq!(rep.placed.len(), 0);
        assert_eq!(rep.max_lane_count, 0);
    }
}
