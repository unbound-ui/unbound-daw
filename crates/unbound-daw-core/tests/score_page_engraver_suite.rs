#[allow(dead_code)]
#[path = "../src/score_page_engraver/mod.rs"]
mod score_page_engraver;

use score_page_engraver::{
    EngravedNoteEvent, EngravedPageDocument, EngraverInputPart, EngraverLayoutConfig,
    SCORE_PAGE_ENGRAVER_KEY, ScoreEngraverError, encode_musicxml_40, encode_pdf_14_vector,
    paginate_score,
};
use std::collections::{BTreeMap, BTreeSet};

fn a4_config() -> EngraverLayoutConfig {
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

fn make_note(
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

fn build_16m_4p_score() -> Vec<EngraverInputPart> {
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
                    notes.push(make_note(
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

fn assert_zero_overflow(doc: &EngravedPageDocument, config: &EngraverLayoutConfig, expected_measures: u32) {
    let max_x = config.page_width_mm - config.margin_right_mm + 1e-2;
    let max_y = config.page_height_mm - config.margin_bottom_mm + 1e-2;
    let mut covered = BTreeSet::new();
    let mut ordered_measures = Vec::new();
    let mut last_y_by_page: BTreeMap<usize, f32> = BTreeMap::new();

    for (expected_idx, system) in doc.systems.iter().enumerate() {
        assert_eq!(system.system_index, expected_idx);
        assert!(system.page_index < doc.page_count);
        assert!(system.y_top_mm >= config.margin_top_mm - 1e-2);
        assert!(system.y_top_mm + system.height_mm <= max_y);
        assert!(!system.measures.is_empty());

        if let Some(prev_bottom) = last_y_by_page.get(&system.page_index) {
            assert!(system.y_top_mm >= *prev_bottom - 1e-2);
        }
        last_y_by_page.insert(system.page_index, system.y_top_mm + system.height_mm);

        let mut prev_right = config.margin_left_mm;
        for measure in &system.measures {
            assert!(measure.x_mm >= prev_right - 1e-2);
            assert!(measure.width_mm > 0.0);
            assert!(measure.x_mm + measure.width_mm <= max_x);
            prev_right = measure.x_mm + measure.width_mm;
            covered.insert(measure.measure_number);
            ordered_measures.push(measure.measure_number);
        }
    }

    assert_eq!(covered.len(), expected_measures as usize);
    let expected_order: Vec<u32> = (1..=expected_measures).collect();
    assert_eq!(ordered_measures, expected_order);
}

#[test]
fn suite_key_constant_matches_contract() {
    assert_eq!(SCORE_PAGE_ENGRAVER_KEY, "score_page_engraver_v1");
}

#[test]
fn suite_paginate_16m_4p_zero_overflow_and_complete_coverage() -> Result<(), ScoreEngraverError> {
    let parts = build_16m_4p_score();
    let config = a4_config();
    let doc = paginate_score(&parts, &config)?;

    assert!(doc.page_count >= 1);
    assert_eq!(doc.total_notes, 256);
    assert_eq!(doc.page_width_mm, config.page_width_mm);
    assert_eq!(doc.page_height_mm, config.page_height_mm);
    assert_zero_overflow(&doc, &config, 16);

    for system in &doc.systems {
        for measure in &system.measures {
            assert_eq!(measure.event_count, 16);
        }
    }
    Ok(())
}

#[test]
fn suite_paginate_dense_16m_4p_multipage_zero_overflow() -> Result<(), ScoreEngraverError> {
    let parts = build_16m_4p_score();
    let mut config = a4_config();
    config.staff_space_mm = 2.4;
    let doc = paginate_score(&parts, &config)?;

    assert!(doc.page_count >= 2);
    assert_eq!(doc.total_notes, 256);
    assert_zero_overflow(&doc, &config, 16);
    Ok(())
}

#[test]
fn suite_collision_avoidance_is_deterministic_and_widens_measure() -> Result<(), ScoreEngraverError> {
    let config = a4_config();
    let colliding = vec![EngraverInputPart {
        part_id: String::from("P1"),
        name: String::from("碰撞声部"),
        notes: vec![
            make_note(0, 1, 0, 480, 60, 0, false),
            make_note(0, 1, 0, 480, 61, 1, false),
            make_note(0, 1, 60, 60, 62, 1, false),
            make_note(0, 2, 0, 480, 60, 0, false),
            make_note(0, 2, 480, 480, 67, 0, false),
            make_note(0, 2, 960, 480, 72, 0, false),
        ],
    }];

    let first = paginate_score(&colliding, &config)?;
    let second = paginate_score(&colliding, &config)?;
    assert_eq!(first, second);
    assert_eq!(first.collisions_resolved, second.collisions_resolved);
    assert!(first.collisions_resolved >= 2);

    let first_sys = first
        .systems
        .first()
        .ok_or_else(|| ScoreEngraverError::PdfEncodingFailed(String::from("缺少系统布局")))?;
    let m1 = first_sys
        .measures
        .first()
        .ok_or_else(|| ScoreEngraverError::PdfEncodingFailed(String::from("缺少第 1 小节")))?;
    let m2 = first_sys
        .measures
        .get(1)
        .ok_or_else(|| ScoreEngraverError::PdfEncodingFailed(String::from("缺少第 2 小节")))?;
    assert!(m1.width_mm > m2.width_mm);
    Ok(())
}

#[test]
fn suite_paginate_empty_and_measure_zero_normalization() -> Result<(), ScoreEngraverError> {
    let config = a4_config();
    let empty_doc = paginate_score(&[], &config)?;
    assert_eq!(empty_doc.page_count, 1);
    assert_eq!(empty_doc.total_notes, 0);
    assert_eq!(empty_doc.collisions_resolved, 0);
    assert!(empty_doc.systems.is_empty());

    let zero_measure_part = vec![EngraverInputPart {
        part_id: String::from("P1"),
        name: String::from("归一化声部"),
        notes: vec![make_note(0, 0, 0, 480, 60, 0, false)],
    }];
    let normalized = paginate_score(&zero_measure_part, &config)?;
    assert_zero_overflow(&normalized, &config, 1);
    assert_eq!(normalized.total_notes, 1);
    Ok(())
}

#[test]
fn suite_musicxml_40_full_16m_4p_and_determinism() -> Result<(), ScoreEngraverError> {
    let parts = build_16m_4p_score();
    let config = a4_config();
    let xml_a = encode_musicxml_40("交响总谱", "测试作者", &parts, &config)?;
    let xml_b = encode_musicxml_40("交响总谱", "测试作者", &parts, &config)?;

    assert_eq!(xml_a, xml_b);
    assert!(xml_a.starts_with("<?xml version=\"1.0\" encoding=\"UTF-8\"?>"));
    assert!(xml_a.contains("<score-partwise version=\"4.0\">"));
    assert!(xml_a.contains("</score-partwise>"));
    assert!(xml_a.contains("<divisions>480</divisions>"));
    assert!(xml_a.contains("<beats>4</beats>"));
    assert!(xml_a.contains("<beat-type>4</beat-type>"));
    assert!(xml_a.contains("<sign>G</sign>"));
    assert!(xml_a.contains("<sign>F</sign>"));
    assert!(xml_a.contains("<tie type=\"start\"/>"));
    assert!(xml_a.contains("<tied type=\"start\"/>"));

    for p in 1..=4 {
        let marker = format!("<score-part id=\"P{p}\">");
        assert!(xml_a.contains(&marker));
        let part_marker = format!("<part id=\"P{p}\">");
        assert!(xml_a.contains(&part_marker));
    }
    for m in 1..=16 {
        let marker = format!("<measure number=\"{m}\">");
        assert!(xml_a.contains(&marker));
    }
    Ok(())
}

#[test]
fn suite_musicxml_40_chords_rests_accidentals_and_escaping() -> Result<(), ScoreEngraverError> {
    let part = EngraverInputPart {
        part_id: String::from(""),
        name: String::from("弦乐 <A&B> \"C\" 'D'"),
        notes: vec![
            make_note(0, 1, 0, 1920, 61, -1, false),
            make_note(0, 1, 0, 960, 63, 1, true),
            make_note(0, 1, 960, 240, 66, -1, false),
            make_note(0, 1, 1200, 120, 68, 1, false),
            make_note(0, 1, 1320, 60, 70, -1, false),
            make_note(0, 3, 0, 480, 60, 0, false),
        ],
    };
    let xml = encode_musicxml_40("", "", &[part], &a4_config())?;

    assert!(xml.contains("<work-title>未命名总谱</work-title>"));
    assert!(xml.contains("id=\"P1\""));
    assert!(xml.contains("弦乐 &lt;A&amp;B&gt; &quot;C&quot; &apos;D&apos;"));
    assert!(xml.contains("<chord/>"));
    assert!(xml.contains("<rest/>"));
    assert!(xml.contains("<alter>-1</alter>"));
    assert!(xml.contains("<alter>1</alter>"));
    assert!(xml.contains("<type>whole</type>"));
    assert!(xml.contains("<type>half</type>"));
    assert!(xml.contains("<type>quarter</type>"));
    assert!(xml.contains("<type>eighth</type>"));
    assert!(xml.contains("<type>16th</type>"));
    assert!(xml.contains("<type>32nd</type>"));
    Ok(())
}

#[test]
fn suite_pdf_14_structure_xref_startxref_and_eof() -> Result<(), ScoreEngraverError> {
    let parts = build_16m_4p_score();
    let mut config = a4_config();
    config.staff_space_mm = 2.4;
    let doc = paginate_score(&parts, &config)?;
    let pdf_a = encode_pdf_14_vector("Score (Test) \\ 1", &doc, &parts)?;
    let pdf_b = encode_pdf_14_vector("Score (Test) \\ 1", &doc, &parts)?;

    assert_eq!(pdf_a, pdf_b);
    assert!(pdf_a.starts_with(b"%PDF-1.4\n"));
    let text = String::from_utf8_lossy(&pdf_a);
    assert!(text.contains("\nxref\n"));
    assert!(text.contains("\ntrailer\n"));
    assert!(text.contains("\nstartxref\n"));
    assert!(text.ends_with("%%EOF\n"));
    assert!(text.contains("(Score \\(Test\\) \\\\ 1) Tj"));
    assert!(text.contains(&format!("/Count {}", doc.page_count)));
    assert!(text.contains("/BaseFont /Helvetica"));

    let xref_pos = text
        .find("xref\n")
        .ok_or_else(|| ScoreEngraverError::PdfEncodingFailed(String::from("缺少 xref")))?;
    let trailer_pos = text
        .find("trailer\n")
        .ok_or_else(|| ScoreEngraverError::PdfEncodingFailed(String::from("缺少 trailer")))?;
    let startxref_pos = text
        .find("startxref\n")
        .ok_or_else(|| ScoreEngraverError::PdfEncodingFailed(String::from("缺少 startxref")))?;
    let eof_pos = text
        .find("%%EOF\n")
        .ok_or_else(|| ScoreEngraverError::PdfEncodingFailed(String::from("缺少 EOF")))?;

    let startxref_str = text[startxref_pos + "startxref\n".len()..eof_pos].trim();
    let startxref_val: usize = startxref_str
        .parse()
        .map_err(|_| ScoreEngraverError::PdfEncodingFailed(String::from("startxref 无效")))?;
    assert_eq!(startxref_val, xref_pos);

    let xref_lines: Vec<&str> = text[xref_pos..trailer_pos].lines().collect();
    let header_parts: Vec<&str> = xref_lines
        .get(1)
        .ok_or_else(|| ScoreEngraverError::PdfEncodingFailed(String::from("缺少 xref 表头")))?
        .split_whitespace()
        .collect();
    let total_objects: usize = header_parts
        .get(1)
        .ok_or_else(|| ScoreEngraverError::PdfEncodingFailed(String::from("缺少对象总数")))?
        .parse()
        .map_err(|_| ScoreEngraverError::PdfEncodingFailed(String::from("对象总数无效")))?;
    assert_eq!(xref_lines.len(), total_objects + 2);
    assert!(text[trailer_pos..startxref_pos].contains(&format!("/Size {total_objects}")));

    for (idx, line) in xref_lines.iter().skip(3).enumerate() {
        let obj_id = idx + 1;
        let offset_str = line
            .split_whitespace()
            .next()
            .ok_or_else(|| ScoreEngraverError::PdfEncodingFailed(String::from("缺少对象偏移")))?;
        let offset: usize = offset_str
            .parse()
            .map_err(|_| ScoreEngraverError::PdfEncodingFailed(String::from("对象偏移无效")))?;
        let expected_header = format!("{obj_id} 0 obj\n");
        let end = offset.saturating_add(expected_header.len());
        assert!(end <= pdf_a.len());
        assert_eq!(&pdf_a[offset..end], expected_header.as_bytes());
    }
    Ok(())
}

#[test]
fn suite_error_paths_and_simplified_chinese_messages() {
    let mut zero_tpq = a4_config();
    zero_tpq.ticks_per_quarter = 0;
    let err_tpq = paginate_score(&[], &zero_tpq);
    assert_eq!(err_tpq, Err(ScoreEngraverError::InvalidTicksPerQuarter));

    let mut bad_beat_zero = a4_config();
    bad_beat_zero.beats_per_measure = 0;
    assert_eq!(
        paginate_score(&[], &bad_beat_zero),
        Err(ScoreEngraverError::InvalidTimeSignature)
    );

    let mut bad_beat_type = a4_config();
    bad_beat_type.beat_type = 128;
    assert_eq!(
        encode_musicxml_40("bad", "bad", &[], &bad_beat_type),
        Err(ScoreEngraverError::InvalidTimeSignature)
    );

    let mut nan_cfg = a4_config();
    nan_cfg.page_width_mm = f32::NAN;
    assert_eq!(
        paginate_score(&[], &nan_cfg),
        Err(ScoreEngraverError::InsufficientPrintableArea)
    );

    let mut neg_margin = a4_config();
    neg_margin.margin_left_mm = -1.0;
    assert_eq!(
        paginate_score(&[], &neg_margin),
        Err(ScoreEngraverError::InsufficientPrintableArea)
    );

    let mut tiny_page = a4_config();
    tiny_page.page_width_mm = 20.0;
    assert_eq!(
        paginate_score(&[], &tiny_page),
        Err(ScoreEngraverError::InsufficientPrintableArea)
    );

    let bad_pdf_doc = EngravedPageDocument {
        page_count: 0,
        page_width_mm: 210.0,
        page_height_mm: 297.0,
        systems: Vec::new(),
        total_notes: 0,
        collisions_resolved: 0,
    };
    let err_pdf_zero = encode_pdf_14_vector("bad", &bad_pdf_doc, &[]);
    assert!(matches!(
        err_pdf_zero,
        Err(ScoreEngraverError::PdfEncodingFailed(_))
    ));

    let inf_pdf_doc = EngravedPageDocument {
        page_count: 1,
        page_width_mm: f32::INFINITY,
        page_height_mm: 297.0,
        systems: Vec::new(),
        total_notes: 0,
        collisions_resolved: 0,
    };
    let err_pdf_inf = encode_pdf_14_vector("bad", &inf_pdf_doc, &[]);
    assert!(matches!(
        err_pdf_inf,
        Err(ScoreEngraverError::PdfEncodingFailed(_))
    ));

    let all_messages = [
        ScoreEngraverError::InsufficientPrintableArea.to_string(),
        ScoreEngraverError::InvalidTimeSignature.to_string(),
        ScoreEngraverError::InvalidTicksPerQuarter.to_string(),
        ScoreEngraverError::PdfEncodingFailed(String::from("页数必须至少为一页")).to_string(),
        ScoreEngraverError::MusicXmlEncodingFailed(String::from("编码失败")).to_string(),
    ];
    for msg in all_messages {
        assert!(!msg.trim().is_empty());
        assert!(msg.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
    }
}
