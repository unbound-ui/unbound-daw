use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use thiserror::Error;

pub const SCORE_PAGE_ENGRAVER_KEY: &str = "score_page_engraver_v1";

const MM_TO_PT: f32 = 72.0 / 25.4;
const STAFF_LINE_COUNT: usize = 5;
const STAFF_SPACE_HEIGHT_FACTOR: f32 = 4.0;
const STAFF_GAP_FACTOR: f32 = 6.0;
const SYSTEM_HEADER_BAND_FACTOR: f32 = 3.0;
const SYSTEM_GAP_FACTOR: f32 = 5.0;
const MIN_MEASURE_WIDTH_FACTOR: f32 = 14.0;
const NOTE_SPACING_FACTOR: f32 = 3.2;
const COLLISION_EXTRA_WIDTH_FACTOR: f32 = 1.6;
const FLOAT_EPSILON: f32 = 1e-3;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EngravedNoteEvent {
    pub part_index: usize,
    pub measure_number: u32,
    pub tick_in_measure: u32,
    pub duration_ticks: u32,
    pub midi_pitch: u8,
    pub velocity: u8,
    pub accidental_alter: i8,
    pub stem_up: bool,
    pub tied_to_next: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EngravedMeasureBox {
    pub measure_number: u32,
    pub x_mm: f32,
    pub width_mm: f32,
    pub event_count: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EngravedSystemLayout {
    pub system_index: usize,
    pub page_index: usize,
    pub y_top_mm: f32,
    pub height_mm: f32,
    pub measures: Vec<EngravedMeasureBox>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EngravedPageDocument {
    pub page_count: usize,
    pub page_width_mm: f32,
    pub page_height_mm: f32,
    pub systems: Vec<EngravedSystemLayout>,
    pub total_notes: usize,
    pub collisions_resolved: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EngraverInputPart {
    pub part_id: String,
    pub name: String,
    pub notes: Vec<EngravedNoteEvent>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EngraverLayoutConfig {
    pub page_width_mm: f32,
    pub page_height_mm: f32,
    pub margin_left_mm: f32,
    pub margin_right_mm: f32,
    pub margin_top_mm: f32,
    pub margin_bottom_mm: f32,
    pub staff_space_mm: f32,
    pub ticks_per_quarter: u32,
    pub beats_per_measure: u8,
    pub beat_type: u8,
    pub custom_hints: BTreeMap<String, String>,
}

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum ScoreEngraverError {
    #[error("版心可用宽度或高度不足以排版单行谱表")]
    InsufficientPrintableArea,
    #[error("拍号参数无效，无法执行小节切分")]
    InvalidTimeSignature,
    #[error("每四分音符 tick 数必须大于零")]
    InvalidTicksPerQuarter,
    #[error("生成 PDF 文档时发生编码错误：{0}")]
    PdfEncodingFailed(String),
    #[error("生成 MusicXML 文档时发生编码错误：{0}")]
    MusicXmlEncodingFailed(String),
}

struct PrintableArea {
    width_mm: f32,
    height_mm: f32,
    system_height_mm: f32,
    system_gap_mm: f32,
    min_measure_width_mm: f32,
    ticks_per_measure: u32,
}

struct MeasureMetrics {
    measure_number: u32,
    event_count: usize,
    natural_width_mm: f32,
}

fn validate_config(
    config: &EngraverLayoutConfig,
    part_count: usize,
) -> Result<PrintableArea, ScoreEngraverError> {
    if config.ticks_per_quarter == 0 {
        return Err(ScoreEngraverError::InvalidTicksPerQuarter);
    }
    if config.beats_per_measure == 0
        || config.beat_type == 0
        || !config.beat_type.is_power_of_two()
        || config.beat_type > 64
    {
        return Err(ScoreEngraverError::InvalidTimeSignature);
    }
    let dims = [
        config.page_width_mm,
        config.page_height_mm,
        config.margin_left_mm,
        config.margin_right_mm,
        config.margin_top_mm,
        config.margin_bottom_mm,
        config.staff_space_mm,
    ];
    if dims.iter().any(|value| !value.is_finite()) {
        return Err(ScoreEngraverError::InsufficientPrintableArea);
    }
    if config.page_width_mm <= 0.0
        || config.page_height_mm <= 0.0
        || config.staff_space_mm <= 0.0
        || config.margin_left_mm < 0.0
        || config.margin_right_mm < 0.0
        || config.margin_top_mm < 0.0
        || config.margin_bottom_mm < 0.0
    {
        return Err(ScoreEngraverError::InsufficientPrintableArea);
    }

    let width_mm = config.page_width_mm - config.margin_left_mm - config.margin_right_mm;
    let height_mm = config.page_height_mm - config.margin_top_mm - config.margin_bottom_mm;
    let staves = part_count.max(1) as f32;
    let staff_height_mm = STAFF_SPACE_HEIGHT_FACTOR * config.staff_space_mm;
    let staff_gap_mm = STAFF_GAP_FACTOR * config.staff_space_mm;
    let header_band_mm = SYSTEM_HEADER_BAND_FACTOR * config.staff_space_mm;
    let system_height_mm = staves * staff_height_mm + (staves - 1.0) * staff_gap_mm + header_band_mm;
    let system_gap_mm = SYSTEM_GAP_FACTOR * config.staff_space_mm;
    let min_measure_width_mm = (MIN_MEASURE_WIDTH_FACTOR * config.staff_space_mm).max(16.0);

    if width_mm < min_measure_width_mm || height_mm < system_height_mm {
        return Err(ScoreEngraverError::InsufficientPrintableArea);
    }

    let ticks_per_measure_u64 = u64::from(config.ticks_per_quarter)
        .saturating_mul(4)
        .saturating_mul(u64::from(config.beats_per_measure))
        / u64::from(config.beat_type);
    let ticks_per_measure = ticks_per_measure_u64.max(1).min(u64::from(u32::MAX)) as u32;

    Ok(PrintableArea {
        width_mm,
        height_mm,
        system_height_mm,
        system_gap_mm,
        min_measure_width_mm,
        ticks_per_measure,
    })
}

fn count_measure_collisions(
    events: &[&EngravedNoteEvent],
    min_tick_gap: u32,
) -> usize {
    let mut by_part: BTreeMap<usize, Vec<&EngravedNoteEvent>> = BTreeMap::new();
    for event in events {
        by_part.entry(event.part_index).or_default().push(*event);
    }

    let mut collisions = 0usize;
    for part_events in by_part.values_mut() {
        part_events.sort_by_key(|ev| (ev.tick_in_measure, ev.midi_pitch));
        for pair in part_events.windows(2) {
            let prev = pair[0];
            let next = pair[1];
            let tick_delta = next.tick_in_measure.saturating_sub(prev.tick_in_measure);
            let pitch_delta = prev.midi_pitch.abs_diff(next.midi_pitch);
            if tick_delta == 0 && pitch_delta <= 2 {
                collisions = collisions.saturating_add(1);
            } else if tick_delta > 0 && tick_delta < min_tick_gap {
                collisions = collisions.saturating_add(1);
            } else if next.accidental_alter != 0 && tick_delta <= min_tick_gap {
                collisions = collisions.saturating_add(1);
            }
        }
    }
    collisions
}

pub fn paginate_score(
    parts: &[EngraverInputPart],
    config: &EngraverLayoutConfig,
) -> Result<EngravedPageDocument, ScoreEngraverError> {
    let area = validate_config(config, parts.len())?;

    let mut by_measure: BTreeMap<u32, Vec<&EngravedNoteEvent>> = BTreeMap::new();
    let mut total_notes = 0usize;
    let mut max_measure = 0u32;

    for part in parts {
        for note in &part.notes {
            let measure_no = note.measure_number.max(1);
            max_measure = max_measure.max(measure_no);
            total_notes = total_notes.saturating_add(1);
            by_measure.entry(measure_no).or_default().push(note);
        }
    }

    if max_measure == 0 {
        return Ok(EngravedPageDocument {
            page_count: 1,
            page_width_mm: config.page_width_mm,
            page_height_mm: config.page_height_mm,
            systems: Vec::new(),
            total_notes: 0,
            collisions_resolved: 0,
        });
    }

    let min_tick_gap = (config.ticks_per_quarter / 4).max(1);
    let mut collisions_resolved = 0usize;
    let mut metrics_list: Vec<MeasureMetrics> = Vec::with_capacity(max_measure as usize);

    for measure_no in 1..=max_measure {
        let events = by_measure.get(&measure_no).map(Vec::as_slice).unwrap_or(&[]);
        let event_count = events.len();
        let distinct_ticks: BTreeSet<u32> = events.iter().map(|ev| ev.tick_in_measure).collect();
        let measure_collisions = count_measure_collisions(events, min_tick_gap);
        collisions_resolved = collisions_resolved.saturating_add(measure_collisions);

        let density_width = distinct_ticks.len() as f32 * NOTE_SPACING_FACTOR * config.staff_space_mm;
        let collision_width =
            measure_collisions as f32 * COLLISION_EXTRA_WIDTH_FACTOR * config.staff_space_mm;
        let natural_width_mm = (area.min_measure_width_mm + density_width + collision_width)
            .min(area.width_mm);

        metrics_list.push(MeasureMetrics {
            measure_number: measure_no,
            event_count,
            natural_width_mm,
        });
    }

    let mut groups: Vec<Vec<MeasureMetrics>> = Vec::new();
    let mut current_group: Vec<MeasureMetrics> = Vec::new();
    let mut current_width = 0.0f32;

    for metric in metrics_list {
        if !current_group.is_empty() && current_width + metric.natural_width_mm > area.width_mm + FLOAT_EPSILON {
            groups.push(current_group);
            current_group = Vec::new();
            current_width = 0.0;
        }
        current_width += metric.natural_width_mm;
        current_group.push(metric);
    }
    if !current_group.is_empty() {
        groups.push(current_group);
    }

    let max_y = config.page_height_mm - config.margin_bottom_mm;
    let max_x = config.margin_left_mm + area.width_mm;
    let mut page_index = 0usize;
    let mut y_cursor = config.margin_top_mm;
    let mut systems: Vec<EngravedSystemLayout> = Vec::with_capacity(groups.len());

    for (system_index, group) in groups.into_iter().enumerate() {
        if y_cursor > config.margin_top_mm + FLOAT_EPSILON
            && y_cursor + area.system_height_mm > max_y + FLOAT_EPSILON
        {
            page_index = page_index.saturating_add(1);
            y_cursor = config.margin_top_mm;
        }

        let natural_sum: f32 = group.iter().map(|m| m.natural_width_mm).sum();
        let spare = (area.width_mm - natural_sum).max(0.0);
        let group_len = group.len();
        let mut x_cursor = config.margin_left_mm;
        let mut measures: Vec<EngravedMeasureBox> = Vec::with_capacity(group_len);

        for (idx, metric) in group.into_iter().enumerate() {
            let ratio = if natural_sum > 0.0 {
                metric.natural_width_mm / natural_sum
            } else {
                1.0 / (group_len.max(1) as f32)
            };
            let raw_width = metric.natural_width_mm + spare * ratio;
            let remaining = (max_x - x_cursor).max(0.0);
            let width_mm = if idx + 1 == group_len {
                remaining.min(raw_width.max(metric.natural_width_mm))
            } else {
                raw_width.min(remaining)
            };

            measures.push(EngravedMeasureBox {
                measure_number: metric.measure_number,
                x_mm: x_cursor,
                width_mm,
                event_count: metric.event_count,
            });
            x_cursor += width_mm;
        }

        systems.push(EngravedSystemLayout {
            system_index,
            page_index,
            y_top_mm: y_cursor,
            height_mm: area.system_height_mm,
            measures,
        });

        y_cursor += area.system_height_mm + area.system_gap_mm;
    }

    let _ = area.height_mm;
    let _ = area.ticks_per_measure;

    Ok(EngravedPageDocument {
        page_count: page_index.saturating_add(1),
        page_width_mm: config.page_width_mm,
        page_height_mm: config.page_height_mm,
        systems,
        total_notes,
        collisions_resolved,
    })
}

fn escape_xml(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            other => out.push(other),
        }
    }
    out
}

fn midi_pitch_to_musicxml(midi_pitch: u8, accidental_alter: i8) -> (&'static str, i8, i32) {
    let pitch_class = i32::from(midi_pitch % 12);
    let octave = i32::from(midi_pitch / 12) - 1;
    let (step, alter) = match pitch_class {
        0 => ("C", 0),
        1 => {
            if accidental_alter < 0 {
                ("D", -1)
            } else {
                ("C", 1)
            }
        }
        2 => ("D", 0),
        3 => {
            if accidental_alter < 0 {
                ("E", -1)
            } else {
                ("D", 1)
            }
        }
        4 => ("E", 0),
        5 => ("F", 0),
        6 => {
            if accidental_alter < 0 {
                ("G", -1)
            } else {
                ("F", 1)
            }
        }
        7 => ("G", 0),
        8 => {
            if accidental_alter < 0 {
                ("A", -1)
            } else {
                ("G", 1)
            }
        }
        9 => ("A", 0),
        10 => {
            if accidental_alter < 0 {
                ("B", -1)
            } else {
                ("A", 1)
            }
        }
        _ => ("B", 0),
    };
    (step, alter, octave)
}

fn duration_to_note_type(duration_ticks: u32, ticks_per_quarter: u32) -> &'static str {
    let quarter = ticks_per_quarter.max(1) as f32;
    let ratio = duration_ticks as f32 / quarter;
    if ratio >= 3.0 {
        "whole"
    } else if ratio >= 1.5 {
        "half"
    } else if ratio >= 0.75 {
        "quarter"
    } else if ratio >= 0.375 {
        "eighth"
    } else if ratio >= 0.1875 {
        "16th"
    } else {
        "32nd"
    }
}

fn choose_part_clef(part: &EngraverInputPart) -> (&'static str, u8) {
    if part.notes.is_empty() {
        return ("G", 2);
    }
    let sum: u64 = part.notes.iter().map(|n| u64::from(n.midi_pitch)).sum();
    let avg = sum / (part.notes.len() as u64);
    if avg < 55 {
        ("F", 4)
    } else {
        ("G", 2)
    }
}

pub fn encode_musicxml_40(
    title: &str,
    composer: &str,
    parts: &[EngraverInputPart],
    config: &EngraverLayoutConfig,
) -> Result<String, ScoreEngraverError> {
    let area = validate_config(config, parts.len())?;

    let mut max_measure = 1u32;
    for part in parts {
        for note in &part.notes {
            max_measure = max_measure.max(note.measure_number.max(1));
        }
    }

    let mut xml = String::with_capacity(4096);
    xml.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
    xml.push_str("<score-partwise version=\"4.0\">\n");

    let safe_title = if title.trim().is_empty() {
        "未命名总谱"
    } else {
        title.trim()
    };
    let _ = writeln!(xml, "  <work><work-title>{}</work-title></work>", escape_xml(safe_title));

    xml.push_str("  <identification>\n");
    if !composer.trim().is_empty() {
        let _ = writeln!(
            xml,
            "    <creator type=\"composer\">{}</creator>",
            escape_xml(composer.trim())
        );
    }
    xml.push_str("    <encoding><software>Unbound DAW</software></encoding>\n");
    xml.push_str("  </identification>\n");

    xml.push_str("  <part-list>\n");
    for (idx, part) in parts.iter().enumerate() {
        let fallback_id = format!("P{}", idx + 1);
        let part_id = if part.part_id.trim().is_empty() {
            fallback_id.as_str()
        } else {
            part.part_id.trim()
        };
        let fallback_name = format!("声部 {}", idx + 1);
        let part_name = if part.name.trim().is_empty() {
            fallback_name.as_str()
        } else {
            part.name.trim()
        };
        let _ = writeln!(xml, "    <score-part id=\"{}\">", escape_xml(part_id));
        let _ = writeln!(xml, "      <part-name>{}</part-name>", escape_xml(part_name));
        xml.push_str("    </score-part>\n");
    }
    xml.push_str("  </part-list>\n");

    for (idx, part) in parts.iter().enumerate() {
        let fallback_id = format!("P{}", idx + 1);
        let part_id = if part.part_id.trim().is_empty() {
            fallback_id.as_str()
        } else {
            part.part_id.trim()
        };
        let (clef_sign, clef_line) = choose_part_clef(part);
        let mut by_measure: BTreeMap<u32, Vec<&EngravedNoteEvent>> = BTreeMap::new();
        for note in &part.notes {
            by_measure
                .entry(note.measure_number.max(1))
                .or_default()
                .push(note);
        }

        let _ = writeln!(xml, "  <part id=\"{}\">", escape_xml(part_id));
        for measure_no in 1..=max_measure {
            let _ = writeln!(xml, "    <measure number=\"{measure_no}\">");
            if measure_no == 1 {
                xml.push_str("      <attributes>\n");
                let _ = writeln!(xml, "        <divisions>{}</divisions>", config.ticks_per_quarter);
                xml.push_str("        <time>\n");
                let _ = writeln!(xml, "          <beats>{}</beats>", config.beats_per_measure);
                let _ = writeln!(xml, "          <beat-type>{}</beat-type>", config.beat_type);
                xml.push_str("        </time>\n");
                xml.push_str("        <clef>\n");
                let _ = writeln!(xml, "          <sign>{clef_sign}</sign>");
                let _ = writeln!(xml, "          <line>{clef_line}</line>");
                xml.push_str("        </clef>\n");
                xml.push_str("      </attributes>\n");
            }

            if let Some(notes) = by_measure.get_mut(&measure_no) {
                notes.sort_by_key(|ev| (ev.tick_in_measure, ev.midi_pitch));
                let mut prev_tick: Option<u32> = None;
                for note in notes.iter() {
                    let duration = note.duration_ticks.max(1);
                    let (step, alter, octave) =
                        midi_pitch_to_musicxml(note.midi_pitch, note.accidental_alter);
                    let note_type = duration_to_note_type(duration, config.ticks_per_quarter);
                    let stem = if note.stem_up { "up" } else { "down" };
                    let is_chord = prev_tick == Some(note.tick_in_measure);
                    prev_tick = Some(note.tick_in_measure);

                    xml.push_str("      <note>\n");
                    if is_chord {
                        xml.push_str("        <chord/>\n");
                    }
                    xml.push_str("        <pitch>\n");
                    let _ = writeln!(xml, "          <step>{step}</step>");
                    if alter != 0 {
                        let _ = writeln!(xml, "          <alter>{alter}</alter>");
                    }
                    let _ = writeln!(xml, "          <octave>{octave}</octave>");
                    xml.push_str("        </pitch>\n");
                    let _ = writeln!(xml, "        <duration>{duration}</duration>");
                    if note.tied_to_next {
                        xml.push_str("        <tie type=\"start\"/>\n");
                    }
                    let _ = writeln!(xml, "        <type>{note_type}</type>");
                    let _ = writeln!(xml, "        <stem>{stem}</stem>");
                    if note.tied_to_next {
                        xml.push_str("        <notations><tied type=\"start\"/></notations>\n");
                    }
                    xml.push_str("      </note>\n");
                }
            } else {
                xml.push_str("      <note>\n");
                xml.push_str("        <rest/>\n");
                let _ = writeln!(xml, "        <duration>{}</duration>", area.ticks_per_measure);
                xml.push_str("        <type>whole</type>\n");
                xml.push_str("      </note>\n");
            }
            xml.push_str("    </measure>\n");
        }
        xml.push_str("  </part>\n");
    }

    xml.push_str("</score-partwise>\n");
    Ok(xml)
}

fn pdf_escape_ascii(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '(' => out.push_str("\\("),
            ')' => out.push_str("\\)"),
            c if c.is_ascii_graphic() || c == ' ' => out.push(c),
            _ => {}
        }
    }
    out
}

fn push_pdf_object(buf: &mut Vec<u8>, offsets: &mut Vec<usize>, obj_id: usize, body: &[u8]) {
    if offsets.len() <= obj_id {
        offsets.resize(obj_id + 1, 0);
    }
    offsets[obj_id] = buf.len();
    let header = format!("{obj_id} 0 obj\n");
    buf.extend_from_slice(header.as_bytes());
    buf.extend_from_slice(body);
    if !body.ends_with(b"\n") {
        buf.push(b'\n');
    }
    buf.extend_from_slice(b"endobj\n");
}

pub fn encode_pdf_14_vector(
    title: &str,
    doc: &EngravedPageDocument,
    parts: &[EngraverInputPart],
) -> Result<Vec<u8>, ScoreEngraverError> {
    if !doc.page_width_mm.is_finite()
        || !doc.page_height_mm.is_finite()
        || doc.page_width_mm <= 0.0
        || doc.page_height_mm <= 0.0
    {
        return Err(ScoreEngraverError::PdfEncodingFailed(String::from(
            "页面宽高必须为有限正数",
        )));
    }
    if doc.page_count == 0 {
        return Err(ScoreEngraverError::PdfEncodingFailed(String::from(
            "页数必须至少为一页",
        )));
    }

    let page_w_pt = doc.page_width_mm * MM_TO_PT;
    let page_h_pt = doc.page_height_mm * MM_TO_PT;
    let part_count = parts.len().max(1);
    let safe_title = pdf_escape_ascii(title);

    let mut notes_by_measure_and_part: BTreeMap<(u32, usize), Vec<&EngravedNoteEvent>> =
        BTreeMap::new();
    for (p_idx, part) in parts.iter().enumerate() {
        for note in &part.notes {
            let measure_no = note.measure_number.max(1);
            notes_by_measure_and_part
                .entry((measure_no, p_idx))
                .or_default()
                .push(note);
        }
    }

    let mut page_systems: Vec<Vec<&EngravedSystemLayout>> = vec![Vec::new(); doc.page_count];
    for system in &doc.systems {
        if let Some(bucket) = page_systems.get_mut(system.page_index) {
            bucket.push(system);
        }
    }

    let mut buf: Vec<u8> = Vec::with_capacity(8192);
    let mut offsets: Vec<usize> = vec![0];

    buf.extend_from_slice(b"%PDF-1.4\n%\xe2\xe3\xcf\xd3\n");

    push_pdf_object(
        &mut buf,
        &mut offsets,
        1,
        b"<< /Type /Catalog /Pages 2 0 R >>",
    );

    let mut kids = String::new();
    for page_idx in 0..doc.page_count {
        let page_obj_id = 4 + page_idx * 2;
        if page_idx > 0 {
            kids.push(' ');
        }
        let _ = write!(kids, "{page_obj_id} 0 R");
    }
    let pages_body = format!(
        "<< /Type /Pages /Kids [ {kids} ] /Count {} >>",
        doc.page_count
    );
    push_pdf_object(&mut buf, &mut offsets, 2, pages_body.as_bytes());

    push_pdf_object(
        &mut buf,
        &mut offsets,
        3,
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>",
    );

    for (page_idx, systems) in page_systems.iter().enumerate() {
        let page_obj_id = 4 + page_idx * 2;
        let content_obj_id = page_obj_id + 1;
        let mut stream = String::with_capacity(2048);

        if page_idx == 0 && !safe_title.is_empty() {
            let title_y = (page_h_pt - 24.0).max(12.0);
            let _ = writeln!(
                stream,
                "BT /F1 12 Tf 40.0 {title_y:.2} Td ({safe_title}) Tj ET"
            );
        }

        for system in systems {
            let Some(first_measure) = system.measures.first() else {
                continue;
            };
            let Some(last_measure) = system.measures.last() else {
                continue;
            };
            let x_start_pt = first_measure.x_mm * MM_TO_PT;
            let x_end_pt = (last_measure.x_mm + last_measure.width_mm) * MM_TO_PT;

            let denom = ((part_count * 10).saturating_sub(6)).max(1) as f32;
            let staff_space_mm = (system.height_mm / (denom + SYSTEM_HEADER_BAND_FACTOR)).max(0.8);
            let staff_height_mm = STAFF_SPACE_HEIGHT_FACTOR * staff_space_mm;
            let staff_gap_mm = STAFF_GAP_FACTOR * staff_space_mm;
            let header_offset_mm = SYSTEM_HEADER_BAND_FACTOR * staff_space_mm;

            let mut top_staff_y_pt = 0.0f32;
            let mut bottom_staff_y_pt = 0.0f32;

            stream.push_str("0.5 w\n");
            for p_idx in 0..part_count {
                let staff_top_mm = system.y_top_mm
                    + header_offset_mm
                    + (p_idx as f32) * (staff_height_mm + staff_gap_mm);
                for line_idx in 0..STAFF_LINE_COUNT {
                    let y_mm = staff_top_mm + (line_idx as f32) * staff_space_mm;
                    let y_pt = (doc.page_height_mm - y_mm) * MM_TO_PT;
                    if p_idx == 0 && line_idx == 0 {
                        top_staff_y_pt = y_pt;
                    }
                    if p_idx + 1 == part_count && line_idx + 1 == STAFF_LINE_COUNT {
                        bottom_staff_y_pt = y_pt;
                    }
                    let _ = writeln!(
                        stream,
                        "{x_start_pt:.2} {y_pt:.2} m {x_end_pt:.2} {y_pt:.2} l S"
                    );
                }
            }

            stream.push_str("0.7 w\n");
            let _ = writeln!(
                stream,
                "{x_start_pt:.2} {top_staff_y_pt:.2} m {x_start_pt:.2} {bottom_staff_y_pt:.2} l S"
            );

            for measure in &system.measures {
                let mx_end_pt = (measure.x_mm + measure.width_mm) * MM_TO_PT;
                let _ = writeln!(
                    stream,
                    "{mx_end_pt:.2} {top_staff_y_pt:.2} m {mx_end_pt:.2} {bottom_staff_y_pt:.2} l S"
                );
                let label_x = measure.x_mm * MM_TO_PT + 1.5;
                let label_y = top_staff_y_pt + 4.0;
                let _ = writeln!(
                    stream,
                    "BT /F1 7 Tf {label_x:.2} {label_y:.2} Td ({}) Tj ET",
                    measure.measure_number
                );

                for p_idx in 0..part_count {
                    let Some(notes) = notes_by_measure_and_part.get(&(measure.measure_number, p_idx)) else {
                        continue;
                    };
                    let staff_top_mm = system.y_top_mm
                        + header_offset_mm
                        + (p_idx as f32) * (staff_height_mm + staff_gap_mm);
                    let staff_mid_mm = staff_top_mm + 2.0 * staff_space_mm;
                    let note_r = (0.45 * staff_space_mm * MM_TO_PT).max(1.2);
                    let stem_len = (3.0 * staff_space_mm * MM_TO_PT).max(8.0);
                    let count = notes.len().max(1);

                    for (n_idx, note) in notes.iter().enumerate() {
                        let frac = (n_idx as f32 + 0.5) / (count as f32);
                        let nx_mm = measure.x_mm + measure.width_mm * (0.12 + 0.76 * frac);
                        let pitch_offset_steps = (f32::from(note.midi_pitch) - 67.0) * 0.5;
                        let ny_mm = (staff_mid_mm - pitch_offset_steps * staff_space_mm * 0.5)
                            .clamp(staff_top_mm - staff_space_mm, staff_top_mm + staff_height_mm + staff_space_mm);
                        let nx_pt = nx_mm * MM_TO_PT;
                        let ny_pt = (doc.page_height_mm - ny_mm) * MM_TO_PT;
                        let rx = note_r * 1.25;
                        let ry = note_r * 0.9;
                        let _ = writeln!(
                            stream,
                            "{:.2} {:.2} {:.2} {:.2} re f",
                            nx_pt - rx,
                            ny_pt - ry,
                            rx * 2.0,
                            ry * 2.0
                        );
                        let stem_x = if note.stem_up { nx_pt + rx } else { nx_pt - rx };
                        let stem_y_end = if note.stem_up {
                            ny_pt + stem_len
                        } else {
                            ny_pt - stem_len
                        };
                        let _ = writeln!(
                            stream,
                            "0.5 w {stem_x:.2} {ny_pt:.2} m {stem_x:.2} {stem_y_end:.2} l S"
                        );
                    }
                }
            }
        }

        let stream_bytes = stream.as_bytes();
        let mut content_obj = Vec::with_capacity(stream_bytes.len() + 64);
        let dict = format!("<< /Length {} >>\nstream\n", stream_bytes.len());
        content_obj.extend_from_slice(dict.as_bytes());
        content_obj.extend_from_slice(stream_bytes);
        content_obj.extend_from_slice(b"endstream");
        push_pdf_object(&mut buf, &mut offsets, content_obj_id, &content_obj);

        let page_obj = format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {page_w_pt:.2} {page_h_pt:.2}] /Resources << /Font << /F1 3 0 R >> >> /Contents {content_obj_id} 0 R >>"
        );
        push_pdf_object(&mut buf, &mut offsets, page_obj_id, page_obj.as_bytes());
    }

    let xref_offset = buf.len();
    let total_objects = offsets.len();
    let xref_header = format!("xref\n0 {total_objects}\n0000000000 65535 f \n");
    buf.extend_from_slice(xref_header.as_bytes());
    for offset in offsets.iter().skip(1) {
        let entry = format!("{offset:010} 00000 n \n");
        buf.extend_from_slice(entry.as_bytes());
    }
    let trailer = format!(
        "trailer\n<< /Size {total_objects} /Root 1 0 R >>\nstartxref\n{xref_offset}\n%%EOF\n"
    );
    buf.extend_from_slice(trailer.as_bytes());

    Ok(buf)
}

#[cfg(test)]
mod tests;
