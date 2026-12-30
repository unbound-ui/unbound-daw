use super::*;
use crate::notation_layout::input_contract::{
    AccidentalKind, ArticulationKind, BarlineStyle, ChordSymbolEvent, ClefKind, ClefPolicy,
    DurationKind, DynamicMarking, KeySignature, LyricSyllable, ModeKind, NotationEvent,
    NotationEventKind, NotationMeasure, PitchLetter, ScorePart, SpelledPitch, TimeSignatureSpec,
    VoiceLane,
};
use crate::notation_svg_export::glyphs::{
    accidental_path, clef_path, dynamic_glyph_paths, flag_path, jianpu_dash_count,
    jianpu_degree_from_midi, jianpu_digit_path, jianpu_underline_count, rest_path,
};
use crate::notation_svg_export::lead_sheet::{
    lookup_guitar_chord, lookup_piano_chord_pitch_classes, render_guitar_chord_svg,
    render_piano_chord_svg,
};
use std::collections::{BTreeMap, BTreeSet};

fn pitch(letter: PitchLetter, acc: Option<AccidentalKind>, oct: i8, midi: u8) -> SpelledPitch {
    SpelledPitch {
        letter,
        accidental: acc,
        octave: oct,
        written_midi: midi,
        sounding_midi: midi,
    }
}

fn note_ev(
    id: u64,
    onset: u64,
    dur: DurationKind,
    p: SpelledPitch,
    dots: u8,
    art: BTreeSet<ArticulationKind>,
    dyn_mark: Option<DynamicMarking>,
) -> NotationEvent {
    NotationEvent {
        id,
        onset_ticks: onset,
        duration_kind: dur,
        dots,
        tuplet: None,
        tie_start: false,
        tie_stop: false,
        articulations: art,
        dynamic: dyn_mark,
        kind: NotationEventKind::Note {
            note_id: id,
            pitch: p,
        },
    }
}

fn rest_ev(id: u64, onset: u64, dur: DurationKind) -> NotationEvent {
    NotationEvent {
        id,
        onset_ticks: onset,
        duration_kind: dur,
        dots: 0,
        tuplet: None,
        tie_start: false,
        tie_stop: false,
        articulations: BTreeSet::new(),
        dynamic: None,
        kind: NotationEventKind::Rest,
    }
}

fn make_measure(bar_index: u32, events: Vec<NotationEvent>) -> NotationMeasure {
    let mut voices = BTreeMap::new();
    voices.insert(VoiceLane::Voice1, events);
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
        voices,
    }
}

fn build_sample_doc(bars: u32, with_rest_run: bool) -> NotationDocument {
    let mut melody_measures = Vec::new();
    let mut bass_measures = Vec::new();
    let mut chord_symbols = BTreeMap::new();
    let mut lyrics = BTreeMap::new();

    for b in 0..bars {
        let m_events = if with_rest_run && (2..10).contains(&b) {
            vec![rest_ev(1000 + u64::from(b), 0, DurationKind::Whole)]
        } else {
            let mut arts = BTreeSet::new();
            if b == 0 {
                arts.insert(ArticulationKind::Staccato);
            }
            let dyn_mark = if b == 0 {
                Some(DynamicMarking::MezzoForte)
            } else {
                None
            };
            vec![
                note_ev(
                    u64::from(b) * 10 + 1,
                    0,
                    DurationKind::Quarter,
                    pitch(PitchLetter::C, None, 4, 60),
                    0,
                    arts,
                    dyn_mark,
                ),
                note_ev(
                    u64::from(b) * 10 + 2,
                    960,
                    DurationKind::Eighth,
                    pitch(PitchLetter::D, None, 4, 62),
                    0,
                    BTreeSet::new(),
                    None,
                ),
                note_ev(
                    u64::from(b) * 10 + 3,
                    1440,
                    DurationKind::Eighth,
                    pitch(PitchLetter::E, Some(AccidentalKind::Flat), 4, 63),
                    0,
                    BTreeSet::new(),
                    None,
                ),
                note_ev(
                    u64::from(b) * 10 + 4,
                    1920,
                    DurationKind::Half,
                    pitch(PitchLetter::G, None, 4, 67),
                    0,
                    BTreeSet::new(),
                    None,
                ),
            ]
        };
        let mut mm = make_measure(b, m_events);
        if b + 1 == bars {
            mm.barline_right = BarlineStyle::Final;
        }
        melody_measures.push(mm);

        let b_events = vec![note_ev(
            5000 + u64::from(b),
            0,
            DurationKind::Whole,
            pitch(PitchLetter::C, None, 3, 48),
            0,
            BTreeSet::new(),
            None,
        )];
        let mut bm = make_measure(b, b_events);
        if b + 1 == bars {
            bm.barline_right = BarlineStyle::Final;
        }
        bass_measures.push(bm);

        let chord_label = match b % 4 {
            0 => "C",
            1 => "Am",
            2 => "F",
            _ => "G7",
        };
        chord_symbols.insert(
            u64::from(b) * 3840,
            ChordSymbolEvent {
                id: u64::from(b) + 1,
                bar_index: b,
                onset_ticks: 0,
                label: chord_label.to_string(),
            },
        );
        lyrics.insert(
            (1, VoiceLane::Voice1, u64::from(b) * 3840),
            LyricSyllable {
                id: u64::from(b) + 1,
                part_id: 1,
                voice: VoiceLane::Voice1,
                bar_index: b,
                onset_ticks: 0,
                text: format!("歌{b}"),
                hyphen_to_next: false,
                extend_to_next: false,
            },
        );
    }

    let mut parts = BTreeMap::new();
    parts.insert(
        1,
        ScorePart {
            id: 1,
            name: "主旋律".to_string(),
            clef_policy: ClefPolicy::Treble,
            measures: melody_measures,
        },
    );
    parts.insert(
        2,
        ScorePart {
            id: 2,
            name: "低音声部".to_string(),
            clef_policy: ClefPolicy::Bass,
            measures: bass_measures,
        },
    );

    NotationDocument {
        schema_version: 1,
        title: "春山夜曲".to_string(),
        composer: "张三".to_string(),
        lyricist: "李四".to_string(),
        ppq: 960,
        parts,
        chord_symbols,
        lyrics,
    }
}

fn assert_bundle_valid_and_in_bounds(bundle: &SvgExportBundle, setup: &PageSetup) {
    assert!(!bundle.pages.is_empty());
    assert_eq!(bundle.total_pages, bundle.pages.len());
    let (sx, sy, sw, sh) = setup.safe_rect_mm();
    let eps = 0.05;
    for page in &bundle.pages {
        let report = validate_well_formed_svg(&page.svg).unwrap();
        assert!(report.element_count > 5);
        assert!(
            report.min_x >= sx - eps && report.max_x <= sx + sw + eps,
            "x bounds [{}, {}] out of safe range [{}, {}]",
            report.min_x,
            report.max_x,
            sx,
            sx + sw
        );
        assert!(
            report.min_y >= sy - eps && report.max_y <= sy + sh + eps,
            "y bounds [{}, {}] out of safe range [{}, {}]",
            report.min_y,
            report.max_y,
            sy,
            sy + sh
        );
        assert_eq!(page.thumbnail.byte_len, page.svg.len());
    }
}

#[test]
fn export_staff_only_a4_full_score() {
    let doc = build_sample_doc(4, false);
    let opts = SvgExportOptions {
        template: TemplateKind::StaffOnly,
        page_setup: PageSetup::a4_portrait(),
        ..Default::default()
    };
    let bundle = export_notation_svg(&doc, &opts).unwrap();
    assert_bundle_valid_and_in_bounds(&bundle, &opts.page_setup);
    assert_eq!(bundle.part_label, "总谱");
}

#[test]
fn export_staff_only_letter_full_score() {
    let doc = build_sample_doc(4, false);
    let opts = SvgExportOptions {
        template: TemplateKind::StaffOnly,
        page_setup: PageSetup::letter_portrait(),
        ..Default::default()
    };
    let bundle = export_notation_svg(&doc, &opts).unwrap();
    assert_bundle_valid_and_in_bounds(&bundle, &opts.page_setup);
}

#[test]
fn export_jianpu_only_a4() {
    let doc = build_sample_doc(4, false);
    let opts = SvgExportOptions {
        template: TemplateKind::JianpuOnly,
        page_setup: PageSetup::a4_portrait(),
        ..Default::default()
    };
    let bundle = export_notation_svg(&doc, &opts).unwrap();
    assert_bundle_valid_and_in_bounds(&bundle, &opts.page_setup);
}

#[test]
fn export_jianpu_only_letter() {
    let doc = build_sample_doc(4, false);
    let opts = SvgExportOptions {
        template: TemplateKind::JianpuOnly,
        page_setup: PageSetup::letter_portrait(),
        ..Default::default()
    };
    let bundle = export_notation_svg(&doc, &opts).unwrap();
    assert_bundle_valid_and_in_bounds(&bundle, &opts.page_setup);
}

#[test]
fn export_dual_staff_jianpu_a4() {
    let doc = build_sample_doc(4, false);
    let opts = SvgExportOptions {
        template: TemplateKind::DualStaffJianpu,
        page_setup: PageSetup::a4_portrait(),
        ..Default::default()
    };
    let bundle = export_notation_svg(&doc, &opts).unwrap();
    assert_bundle_valid_and_in_bounds(&bundle, &opts.page_setup);
}

#[test]
fn export_dual_staff_jianpu_letter() {
    let doc = build_sample_doc(4, false);
    let opts = SvgExportOptions {
        template: TemplateKind::DualStaffJianpu,
        page_setup: PageSetup::letter_portrait(),
        ..Default::default()
    };
    let bundle = export_notation_svg(&doc, &opts).unwrap();
    assert_bundle_valid_and_in_bounds(&bundle, &opts.page_setup);
}

#[test]
fn export_lead_sheet_guitar_a4() {
    let doc = build_sample_doc(4, false);
    let opts = SvgExportOptions {
        template: TemplateKind::LeadSheetWithChords,
        chord_diagram: ChordDiagramKind::Guitar,
        page_setup: PageSetup::a4_portrait(),
        ..Default::default()
    };
    let bundle = export_notation_svg(&doc, &opts).unwrap();
    assert_bundle_valid_and_in_bounds(&bundle, &opts.page_setup);
}

#[test]
fn export_lead_sheet_piano_letter() {
    let doc = build_sample_doc(4, false);
    let opts = SvgExportOptions {
        template: TemplateKind::LeadSheetWithChords,
        chord_diagram: ChordDiagramKind::Piano,
        page_setup: PageSetup::letter_portrait(),
        ..Default::default()
    };
    let bundle = export_notation_svg(&doc, &opts).unwrap();
    assert_bundle_valid_and_in_bounds(&bundle, &opts.page_setup);
}

#[test]
fn export_landscape_a4_and_letter() {
    let doc = build_sample_doc(6, false);
    for setup in [PageSetup::a4_landscape(), PageSetup::letter_landscape()] {
        let opts = SvgExportOptions {
            template: TemplateKind::DualStaffJianpu,
            page_setup: setup,
            ..Default::default()
        };
        let bundle = export_notation_svg(&doc, &opts).unwrap();
        assert_bundle_valid_and_in_bounds(&bundle, &setup);
        assert!(bundle.pages[0].thumbnail.width_mm > bundle.pages[0].thumbnail.height_mm);
    }
}

#[test]
fn multi_measure_rest_folds_eight_bars() {
    let doc = build_sample_doc(12, true);
    let extracted = extract_scope(&doc, ExportScope::SinglePart(1), true).unwrap();
    assert_eq!(extracted.consolidated_groups, 1);
    assert_eq!(extracted.consolidated_bars, 8);
    assert_eq!(extracted.document.parts[&1].measures.len(), 5);
    let run = extracted.rest_runs.get(&2).unwrap();
    assert_eq!(run.count, 8);
    assert_eq!(run.start_bar, 2);
    assert_eq!(run.end_bar, 9);

    let opts = SvgExportOptions {
        template: TemplateKind::StaffOnly,
        scope: ExportScope::SinglePart(1),
        consolidate_multi_rests: true,
        ..Default::default()
    };
    let bundle = export_notation_svg(&doc, &opts).unwrap();
    assert_bundle_valid_and_in_bounds(&bundle, &opts.page_setup);
    assert_eq!(bundle.consolidated_rest_groups, 1);
    assert_eq!(bundle.consolidated_rest_bars, 8);
    assert_eq!(bundle.part_label, "主旋律");
    assert!(bundle.pages[0].svg.contains(">8</text>"));
}

#[test]
fn single_rest_measure_is_not_folded() {
    let mut doc = build_sample_doc(4, false);
    if let Some(part) = doc.parts.get_mut(&1) {
        part.measures[1] = make_measure(1, vec![rest_ev(999, 0, DurationKind::Whole)]);
    }
    let extracted = extract_scope(&doc, ExportScope::SinglePart(1), true).unwrap();
    assert_eq!(extracted.consolidated_groups, 0);
    assert_eq!(extracted.consolidated_bars, 0);
    assert_eq!(extracted.document.parts[&1].measures.len(), 4);
}

#[test]
fn multi_measure_rest_disabled_keeps_all_bars() {
    let doc = build_sample_doc(12, true);
    let extracted = extract_scope(&doc, ExportScope::SinglePart(1), false).unwrap();
    assert_eq!(extracted.consolidated_groups, 0);
    assert_eq!(extracted.document.parts[&1].measures.len(), 12);
}

#[test]
fn missing_part_returns_error() {
    let doc = build_sample_doc(2, false);
    let err = extract_scope(&doc, ExportScope::SinglePart(999), true).unwrap_err();
    assert_eq!(err, SvgExportError::PartNotFound(999));
}

#[test]
fn empty_document_returns_error() {
    let doc = NotationDocument {
        schema_version: 1,
        title: "空谱".to_string(),
        composer: String::new(),
        lyricist: String::new(),
        ppq: 960,
        parts: BTreeMap::new(),
        chord_symbols: BTreeMap::new(),
        lyrics: BTreeMap::new(),
    };
    let err = export_notation_svg(&doc, &SvgExportOptions::default()).unwrap_err();
    assert_eq!(err, SvgExportError::EmptyDocument);
}

#[test]
fn invalid_page_setup_rejected() {
    let doc = build_sample_doc(2, false);
    let mut opts = SvgExportOptions::default();
    opts.page_setup.margins.left_mm = 120.0;
    opts.page_setup.margins.right_mm = 120.0;
    let err = export_notation_svg(&doc, &opts).unwrap_err();
    assert!(matches!(err, SvgExportError::InvalidPageSetup { .. }));
}

#[test]
fn xml_escaping_handles_all_special_entities() {
    let mut doc = build_sample_doc(2, false);
    doc.title = "Rock & Roll <Live> \"2026\" 'Remix'".to_string();
    doc.composer = "A&B <C>".to_string();
    doc.lyricist = "X\"Y'Z".to_string();
    if let Some(ch) = doc.chord_symbols.get_mut(&0) {
        ch.label = "C&G<maj7>".to_string();
    }
    if let Some(ly) = doc.lyrics.get_mut(&(1, VoiceLane::Voice1, 0)) {
        ly.text = "爱&自由<你>".to_string();
    }
    let opts = SvgExportOptions {
        copyright: "© 2026 <Studio> & \"Friends\"".to_string(),
        subtitle: "Part <1> & '2'".to_string(),
        ..Default::default()
    };
    let bundle = export_notation_svg(&doc, &opts).unwrap();
    assert_bundle_valid_and_in_bounds(&bundle, &opts.page_setup);
    let svg = &bundle.pages[0].svg;
    assert!(svg.contains("Rock &amp; Roll &lt;Live&gt; &quot;2026&quot; &apos;Remix&apos;"));
    assert!(svg.contains("Part &lt;1&gt; &amp; &apos;2&apos;"));
}

#[test]
fn xml_validator_rejects_malformed_and_forbidden_tags() {
    assert!(
        validate_well_formed_svg(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 10 10\"><g></svg>"
        )
        .is_err()
    );
    assert!(validate_well_formed_svg("<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 10 10\"><text>a & b</text></svg>").is_err());
    assert!(validate_well_formed_svg("<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 10 10\"><image href=\"x.png\"/></svg>").is_err());
    assert!(validate_well_formed_svg("<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 10 10\"><style>@font-face{}</style></svg>").is_err());
    assert!(validate_well_formed_svg("<svg viewBox=\"0 0 10 10\"></svg>").is_err());
}

#[test]
fn deterministic_byte_output_across_repeated_runs() {
    let doc = build_sample_doc(8, false);
    let opts = SvgExportOptions {
        template: TemplateKind::DualStaffJianpu,
        page_setup: PageSetup::a4_portrait(),
        ..Default::default()
    };
    let first = export_notation_svg(&doc, &opts).unwrap();
    let second = export_notation_svg(&doc, &opts).unwrap();
    assert_eq!(first.total_pages, second.total_pages);
    assert_eq!(first.estimated_bytes, second.estimated_bytes);
    for (a, b) in first.pages.iter().zip(second.pages.iter()) {
        assert_eq!(a.svg.as_bytes(), b.svg.as_bytes());
    }
}

#[test]
fn glyph_library_paths_are_non_empty() {
    for clef in [
        ClefKind::Treble,
        ClefKind::Bass,
        ClefKind::Alto,
        ClefKind::Tenor,
    ] {
        assert!(!clef_path(clef).is_empty());
    }
    for dur in [
        DurationKind::Whole,
        DurationKind::Half,
        DurationKind::Quarter,
        DurationKind::Eighth,
        DurationKind::Sixteenth,
        DurationKind::ThirtySecond,
    ] {
        assert!(!rest_path(dur).is_empty());
    }
    for acc in [
        AccidentalKind::DoubleFlat,
        AccidentalKind::Flat,
        AccidentalKind::Natural,
        AccidentalKind::Sharp,
        AccidentalKind::DoubleSharp,
    ] {
        assert!(!accidental_path(acc).is_empty());
    }
    assert!(flag_path(DurationKind::Eighth, true).is_some());
    assert!(flag_path(DurationKind::Sixteenth, false).is_some());
    assert!(flag_path(DurationKind::Quarter, true).is_none());
    assert_eq!(dynamic_glyph_paths(DynamicMarking::MezzoForte).len(), 2);
    assert_eq!(dynamic_glyph_paths(DynamicMarking::Sfz).len(), 3);
    for d in 0..=7 {
        assert!(!jianpu_digit_path(d).is_empty());
    }
}

#[test]
fn jianpu_degree_mapping_and_duration_marks() {
    assert_eq!(jianpu_degree_from_midi(60, 0), (1, None, 0));
    assert_eq!(jianpu_degree_from_midi(67, 7), (1, None, 0));
    assert_eq!(jianpu_degree_from_midi(72, 0), (1, None, 1));
    assert_eq!(jianpu_degree_from_midi(48, 0), (1, None, -1));
    assert_eq!(
        jianpu_degree_from_midi(61, 0),
        (1, Some(AccidentalKind::Sharp), 0)
    );
    assert_eq!(jianpu_dash_count(DurationKind::Whole), 3);
    assert_eq!(jianpu_dash_count(DurationKind::Half), 1);
    assert_eq!(jianpu_dash_count(DurationKind::Quarter), 0);
    assert_eq!(jianpu_underline_count(DurationKind::Eighth), 1);
    assert_eq!(jianpu_underline_count(DurationKind::Sixteenth), 2);
    assert_eq!(jianpu_underline_count(DurationKind::ThirtySecond), 3);
}

#[test]
fn guitar_and_piano_chord_diagrams_render_cleanly() {
    let shape = lookup_guitar_chord("C").unwrap();
    let mut buf = String::new();
    let n = render_guitar_chord_svg(&mut buf, 15.0, 15.0, 14.0, 12.0, "C", shape);
    assert!(n > 8);
    assert!(buf.contains("C</text>"));

    let pcs = lookup_piano_chord_pitch_classes("Am7");
    assert_eq!(pcs, vec![9, 0, 4, 7]);
    let mut pbuf = String::new();
    let pn = render_piano_chord_svg(&mut pbuf, 32.0, 15.0, 14.0, 12.0, "Am7", &pcs);
    assert!(pn >= 12);
    assert!(pbuf.contains("#2563eb"));
}

#[test]
fn multipage_export_renders_continuation_headers_and_footers() {
    let doc = build_sample_doc(32, false);
    let opts = SvgExportOptions {
        template: TemplateKind::DualStaffJianpu,
        page_setup: PageSetup::a4_portrait(),
        copyright: "版权所有 2026".to_string(),
        ..Default::default()
    };
    let bundle = export_notation_svg(&doc, &opts).unwrap();
    assert_bundle_valid_and_in_bounds(&bundle, &opts.page_setup);
    assert!(bundle.total_pages >= 2);
    assert!(bundle.pages[0].svg.contains("春山夜曲"));
    assert!(
        bundle.pages[0]
            .svg
            .contains(&format!("第 1 页 / 共 {} 页", bundle.total_pages))
    );
    assert!(
        bundle.pages[1]
            .svg
            .contains(&format!("第 2 页 / 共 {} 页", bundle.total_pages))
    );
    assert!(bundle.pages[1].svg.contains("总谱"));
}

#[test]
fn export_single_part_with_no_chord_diagrams() {
    let doc = build_sample_doc(6, false);
    let opts = SvgExportOptions {
        template: TemplateKind::LeadSheetWithChords,
        scope: ExportScope::SinglePart(1),
        chord_diagram: ChordDiagramKind::None,
        ..Default::default()
    };
    let bundle = export_notation_svg(&doc, &opts).unwrap();
    assert_bundle_valid_and_in_bounds(&bundle, &opts.page_setup);
    assert_eq!(bundle.part_label, "主旋律");
}
