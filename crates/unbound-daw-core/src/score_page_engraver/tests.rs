use super::*;

fn default_a4_config() -> EngraverLayoutConfig {
    EngraverLayoutConfig {
        page_width_mm: 210.0,
        page_height_mm: 297.0,
        margin_left_mm: 18.0,
        margin_right_mm: 14.0,
        margin_top_mm: 16.0,
        margin_bottom_mm: 16.0,
        staff_space_mm: 1.75,
        ticks_per_quarter: 480,
        beats_per_measure: 4,
        beat_type: 4,
        custom_hints: BTreeMap::new(),
    }
}

fn build_note(
    part_index: usize,
    measure_number: u32,
    tick_in_measure: u32,
    duration_ticks: u32,
    midi_pitch: u8,
    accidental_alter: i8,
    tied_to_next: bool,
) -> EngravedNoteEvent {
    EngravedNoteEvent {
        part_index,
        measure_number,
        tick_in_measure,
        duration_ticks,
        midi_pitch,
        velocity: 96,
        accidental_alter,
        stem_up: midi_pitch < 71,
        tied_to_next,
    }
}

fn build_16_measure_4_part_score() -> Vec<EngraverInputPart> {
    let specs = [
        ("P1", "高音声部", 72u8),
        ("P2", "中音声部", 64u8),
        ("P3", "次中音声部", 57u8),
        ("P4", "低音声部", 45u8),
    ];
    specs
        .iter()
        .enumerate()
        .map(|(part_index, (id, name, base_pitch))| {
            let mut notes = Vec::with_capacity(64);
            for measure_number in 1..=16u32 {
                for beat in 0..4u32 {
                    let pitch = base_pitch.saturating_add(((measure_number + beat) % 7) as u8);
                    let alter = if (measure_number + beat) % 5 == 0 {
                        1
                    } else {
                        0
                    };
                    let tied = beat == 3 && measure_number % 4 == 0;
                    notes.push(build_note(
                        part_index,
                        measure_number,
                        beat * 480,
                        480,
                        pitch,
                        alter,
                        tied,
                    ));
                }
            }
            EngraverInputPart {
                part_id: String::from(*id),
                name: String::from(*name),
                notes,
            }
        })
        .collect()
}

#[test]
fn score_key_constant_matches_rfc() {
    assert_eq!(SCORE_PAGE_ENGRAVER_KEY, "score_page_engraver_v1");
}

#[test]
fn paginate_16_measures_4_parts_zero_overflow() -> Result<(), ScoreEngraverError> {
    let parts = build_16_measure_4_part_score();
    let config = default_a4_config();
    let doc = paginate_score(&parts, &config)?;

    assert!(doc.page_count >= 1);
    assert_eq!(doc.total_notes, 256);
    assert!(!doc.systems.is_empty());

    let max_x = config.page_width_mm - config.margin_right_mm + 1e-2;
    let max_y = config.page_height_mm - config.margin_bottom_mm + 1e-2;
    let mut covered_measures = BTreeSet::new();

    for system in &doc.systems {
        assert!(system.page_index < doc.page_count);
        assert!(system.y_top_mm >= config.margin_top_mm - 1e-2);
        assert!(system.y_top_mm + system.height_mm <= max_y);
        assert!(!system.measures.is_empty());

        for measure in &system.measures {
            assert!(measure.x_mm >= config.margin_left_mm - 1e-2);
            assert!(measure.width_mm > 0.0);
            assert!(measure.x_mm + measure.width_mm <= max_x);
            covered_measures.insert(measure.measure_number);
        }
    }

    assert_eq!(covered_measures.len(), 16);
    Ok(())
}

#[test]
fn paginate_is_deterministic_and_collisions_reproducible() -> Result<(), ScoreEngraverError> {
    let parts = build_16_measure_4_part_score();
    let config = default_a4_config();
    let first = paginate_score(&parts, &config)?;
    let second = paginate_score(&parts, &config)?;

    assert_eq!(first, second);
    assert_eq!(first.collisions_resolved, second.collisions_resolved);
    Ok(())
}

#[test]
fn paginate_empty_parts_returns_single_empty_page() -> Result<(), ScoreEngraverError> {
    let config = default_a4_config();
    let doc = paginate_score(&[], &config)?;

    assert_eq!(doc.page_count, 1);
    assert_eq!(doc.total_notes, 0);
    assert_eq!(doc.collisions_resolved, 0);
    assert!(doc.systems.is_empty());
    Ok(())
}

#[test]
fn paginate_rejects_zero_ticks_per_quarter() {
    let mut config = default_a4_config();
    config.ticks_per_quarter = 0;
    let result = paginate_score(&[], &config);
    assert_eq!(result, Err(ScoreEngraverError::InvalidTicksPerQuarter));
}

#[test]
fn paginate_rejects_invalid_time_signature() {
    let mut config = default_a4_config();
    config.beats_per_measure = 0;
    assert_eq!(
        paginate_score(&[], &config),
        Err(ScoreEngraverError::InvalidTimeSignature)
    );

    let mut non_pow2 = default_a4_config();
    non_pow2.beat_type = 6;
    assert_eq!(
        paginate_score(&[], &non_pow2),
        Err(ScoreEngraverError::InvalidTimeSignature)
    );
}

#[test]
fn paginate_rejects_insufficient_printable_area() {
    let mut narrow = default_a4_config();
    narrow.page_width_mm = 30.0;
    assert_eq!(
        paginate_score(&[], &narrow),
        Err(ScoreEngraverError::InsufficientPrintableArea)
    );

    let parts = build_16_measure_4_part_score();
    let mut short = default_a4_config();
    short.page_height_mm = 60.0;
    assert_eq!(
        paginate_score(&parts, &short),
        Err(ScoreEngraverError::InsufficientPrintableArea)
    );
}

#[test]
fn paginate_detects_unison_and_second_collisions() -> Result<(), ScoreEngraverError> {
    let part = EngraverInputPart {
        part_id: String::from("P1"),
        name: String::from("碰撞测试"),
        notes: vec![
            build_note(0, 1, 0, 480, 60, 0, false),
            build_note(0, 1, 0, 480, 61, 1, false),
            build_note(0, 1, 0, 480, 60, 0, false),
        ],
    };
    let doc = paginate_score(&[part], &default_a4_config())?;
    assert!(doc.collisions_resolved >= 2);
    Ok(())
}

#[test]
fn paginate_resolves_dense_tick_and_accidental_collisions() -> Result<(), ScoreEngraverError> {
    let part = EngraverInputPart {
        part_id: String::from("P1"),
        name: String::from("密集声部"),
        notes: vec![
            build_note(0, 1, 0, 60, 64, 0, false),
            build_note(0, 1, 40, 60, 66, 1, false),
            build_note(0, 1, 120, 60, 68, 1, false),
        ],
    };
    let doc = paginate_score(&[part], &default_a4_config())?;
    assert!(doc.collisions_resolved >= 2);
    Ok(())
}

#[test]
fn musicxml_40_contains_declaration_and_root_version() -> Result<(), ScoreEngraverError> {
    let parts = build_16_measure_4_part_score();
    let config = default_a4_config();
    let xml = encode_musicxml_40("交响序曲", "测试作曲", &parts, &config)?;

    assert!(xml.starts_with("<?xml version=\"1.0\" encoding=\"UTF-8\"?>"));
    assert!(xml.contains("<score-partwise version=\"4.0\">"));
    assert!(xml.contains("</score-partwise>"));
    assert!(xml.contains("<score-part id=\"P1\">"));
    assert!(xml.contains("<score-part id=\"P4\">"));
    assert!(xml.contains("<measure number=\"16\">"));
    Ok(())
}

#[test]
fn musicxml_40_escapes_special_xml_characters() -> Result<(), ScoreEngraverError> {
    let part = EngraverInputPart {
        part_id: String::from("P&1"),
        name: String::from("A <B> \"C\" 'D'"),
        notes: vec![build_note(0, 1, 0, 480, 60, 0, false)],
    };
    let xml = encode_musicxml_40("标题 & <副标>", "作者 \"甲\"", &[part], &default_a4_config())?;

    assert!(xml.contains("标题 &amp; &lt;副标&gt;"));
    assert!(xml.contains("作者 &quot;甲&quot;"));
    assert!(xml.contains("id=\"P&amp;1\""));
    assert!(xml.contains("A &lt;B&gt; &quot;C&quot; &apos;D&apos;"));
    Ok(())
}

#[test]
fn musicxml_40_handles_chords_ties_and_empty_measures() -> Result<(), ScoreEngraverError> {
    let part = EngraverInputPart {
        part_id: String::from("P1"),
        name: String::from("钢琴"),
        notes: vec![
            build_note(0, 1, 0, 480, 60, 0, true),
            build_note(0, 1, 0, 480, 64, 0, false),
            build_note(0, 3, 0, 960, 67, 0, false),
        ],
    };
    let xml = encode_musicxml_40("和弦测试", "", &[part], &default_a4_config())?;

    assert!(xml.contains("<chord/>"));
    assert!(xml.contains("<tie type=\"start\"/>"));
    assert!(xml.contains("<tied type=\"start\"/>"));
    assert!(xml.contains("<rest/>"));
    assert!(xml.contains("<measure number=\"2\">"));
    Ok(())
}

#[test]
fn musicxml_40_assigns_treble_and_bass_clefs() -> Result<(), ScoreEngraverError> {
    let parts = build_16_measure_4_part_score();
    let xml = encode_musicxml_40("谱号测试", "作曲家", &parts, &default_a4_config())?;

    assert!(xml.contains("<sign>G</sign>"));
    assert!(xml.contains("<sign>F</sign>"));
    assert!(xml.contains("<line>4</line>"));
    Ok(())
}

#[test]
fn pdf_14_header_xref_startxref_and_eof_valid() -> Result<(), ScoreEngraverError> {
    let parts = build_16_measure_4_part_score();
    let config = default_a4_config();
    let doc = paginate_score(&parts, &config)?;
    let pdf = encode_pdf_14_vector("Unbound Score", &doc, &parts)?;

    assert!(pdf.starts_with(b"%PDF-1.4\n"));
    let text = String::from_utf8_lossy(&pdf);
    assert!(text.contains("\nxref\n"));
    assert!(text.contains("\ntrailer\n"));
    assert!(text.contains("\nstartxref\n"));
    assert!(text.ends_with("%%EOF\n"));
    assert!(text.contains("/Count "));
    assert!(text.contains("/BaseFont /Helvetica"));
    Ok(())
}

#[test]
fn pdf_14_xref_offsets_point_to_actual_objects() -> Result<(), ScoreEngraverError> {
    let parts = build_16_measure_4_part_score();
    let config = default_a4_config();
    let doc = paginate_score(&parts, &config)?;
    let pdf = encode_pdf_14_vector("Offset Check", &doc, &parts)?;
    let text = String::from_utf8_lossy(&pdf);

    let xref_pos = text.find("xref\n").ok_or_else(|| {
        ScoreEngraverError::PdfEncodingFailed(String::from("缺少 xref 表"))
    })?;
    let trailer_pos = text.find("trailer\n").ok_or_else(|| {
        ScoreEngraverError::PdfEncodingFailed(String::from("缺少 trailer 段"))
    })?;
    let xref_section = &text[xref_pos..trailer_pos];
    let lines: Vec<&str> = xref_section.lines().collect();
    assert!(lines.len() >= 6);

    for (idx, line) in lines.iter().skip(3).enumerate() {
        let obj_id = idx + 1;
        let offset_str = line.split_whitespace().next().unwrap_or("0");
        let offset: usize = offset_str.parse().map_err(|_| {
            ScoreEngraverError::PdfEncodingFailed(String::from("xref 偏移量解析失败"))
        })?;
        let expected_header = format!("{obj_id} 0 obj\n");
        let actual_end = offset.saturating_add(expected_header.len());
        assert!(actual_end <= pdf.len());
        assert_eq!(&pdf[offset..actual_end], expected_header.as_bytes());
    }
    Ok(())
}

#[test]
fn pdf_14_rejects_invalid_document_dimensions() {
    let bad_doc = EngravedPageDocument {
        page_count: 1,
        page_width_mm: 0.0,
        page_height_mm: 297.0,
        systems: Vec::new(),
        total_notes: 0,
        collisions_resolved: 0,
    };
    assert!(matches!(
        encode_pdf_14_vector("bad", &bad_doc, &[]),
        Err(ScoreEngraverError::PdfEncodingFailed(_))
    ));

    let zero_page_doc = EngravedPageDocument {
        page_count: 0,
        page_width_mm: 210.0,
        page_height_mm: 297.0,
        systems: Vec::new(),
        total_notes: 0,
        collisions_resolved: 0,
    };
    assert!(matches!(
        encode_pdf_14_vector("bad", &zero_page_doc, &[]),
        Err(ScoreEngraverError::PdfEncodingFailed(_))
    ));
}

#[test]
fn error_messages_are_simplified_chinese() {
    let samples = [
        ScoreEngraverError::InsufficientPrintableArea.to_string(),
        ScoreEngraverError::InvalidTimeSignature.to_string(),
        ScoreEngraverError::InvalidTicksPerQuarter.to_string(),
        ScoreEngraverError::PdfEncodingFailed(String::from("尺寸无效")).to_string(),
        ScoreEngraverError::MusicXmlEncodingFailed(String::from("参数异常")).to_string(),
    ];
    for message in samples {
        assert!(message.chars().any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch)));
    }
}
