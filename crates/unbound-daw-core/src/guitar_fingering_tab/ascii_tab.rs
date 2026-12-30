use std::collections::BTreeMap;

use super::GuitarFingeringTabError;
use super::tab_document::{
    BendPoint, FretPosition, GuitarTechnique, HarmonicKind, NoteDuration, SlideKind,
    StringTuningProfile, TabBeat, TabDocument, TabMeasure, TabNoteEvent,
};

pub fn export_ascii_tab(doc: &TabDocument, columns_per_line: usize) -> String {
    let string_count = doc.tuning.string_count();
    if string_count == 0 {
        return String::new();
    }

    let labels: Vec<String> = (0..string_count)
        .map(|s| doc.tuning.string_label(s))
        .collect();
    let label_width = labels.iter().map(String::len).max().unwrap_or(1);

    let mut measure_blocks: Vec<Vec<String>> = Vec::new();
    if doc.measures.is_empty() {
        measure_blocks.push(vec!["----".to_string(); string_count]);
    } else {
        for measure in &doc.measures {
            measure_blocks.push(render_measure_strings(measure, string_count));
        }
    }

    let max_cols = columns_per_line.max(label_width.saturating_add(8));
    let mut systems: Vec<Vec<usize>> = Vec::new();
    let mut current_system: Vec<usize> = Vec::new();
    let mut current_width = label_width.saturating_add(1);

    for (idx, block) in measure_blocks.iter().enumerate() {
        let block_width = block.first().map_or(4, String::len).saturating_add(1);
        if !current_system.is_empty() && current_width.saturating_add(block_width) > max_cols {
            systems.push(current_system);
            current_system = Vec::new();
            current_width = label_width.saturating_add(1);
        }
        current_system.push(idx);
        current_width = current_width.saturating_add(block_width);
    }
    if !current_system.is_empty() {
        systems.push(current_system);
    }

    let mut out_lines = Vec::new();
    for (sys_idx, system_measures) in systems.iter().enumerate() {
        if sys_idx > 0 {
            out_lines.push(String::new());
        }
        for s in (0..string_count).rev() {
            let mut line = String::new();
            let label = &labels[s];
            line.push_str(label);
            for _ in label.len()..label_width {
                line.push(' ');
            }
            line.push('|');
            for &m_idx in system_measures {
                line.push_str(&measure_blocks[m_idx][s]);
                line.push('|');
            }
            out_lines.push(line);
        }
    }

    out_lines.join("\n")
}

fn render_measure_strings(measure: &TabMeasure, string_count: usize) -> Vec<String> {
    let mut rows = vec![String::from("-"); string_count];
    if measure.beats.is_empty() {
        for row in &mut rows {
            row.push_str("---");
        }
        return rows;
    }

    for beat in &measure.beats {
        let mut tokens: Vec<Option<String>> = vec![None; string_count];
        let mut col_width = 1usize;

        for note in &beat.notes {
            let s_idx = usize::from(note.position.string_index);
            if s_idx < string_count {
                let tok = format_note_token(note);
                if tok.len() > col_width {
                    col_width = tok.len();
                }
                tokens[s_idx] = Some(tok);
            }
        }

        for (s_idx, row) in rows.iter_mut().enumerate() {
            if let Some(tok) = &tokens[s_idx] {
                row.push_str(tok);
                for _ in tok.len()..col_width {
                    row.push('-');
                }
            } else {
                for _ in 0..col_width {
                    row.push('-');
                }
            }
            row.push('-');
        }
    }

    rows
}

fn format_note_token(note: &TabNoteEvent) -> String {
    let mut prefix = String::new();
    let mut harmonic_opt: Option<(HarmonicKind, u8)> = None;
    let mut suffix = String::new();

    for tech in &note.techniques {
        match tech {
            GuitarTechnique::HammerOn => {
                if prefix.is_empty() {
                    prefix.push('h');
                }
            }
            GuitarTechnique::PullOff => {
                if prefix.is_empty() {
                    prefix.push('p');
                }
            }
            GuitarTechnique::Slide(SlideKind::LegatoUp) => {
                if prefix.is_empty() {
                    prefix.push('/');
                }
            }
            GuitarTechnique::Slide(SlideKind::LegatoDown) => {
                if prefix.is_empty() {
                    prefix.push('\\');
                }
            }
            GuitarTechnique::Slide(SlideKind::IntoFromBelow) => {
                if prefix.is_empty() {
                    prefix.push('u');
                }
            }
            GuitarTechnique::Harmonic { kind, touch_fret } => {
                harmonic_opt = Some((*kind, *touch_fret));
            }
            _ => {}
        }
    }

    for tech in &note.techniques {
        match tech {
            GuitarTechnique::Slide(SlideKind::ShiftUp) => suffix.push('/'),
            GuitarTechnique::Slide(SlideKind::ShiftDown) => suffix.push('\\'),
            GuitarTechnique::Slide(SlideKind::OutDownward) => suffix.push('d'),
            GuitarTechnique::Bend { points, pre_bend } => {
                if *pre_bend {
                    suffix.push_str("pb");
                } else {
                    suffix.push('b');
                }
                if bend_has_release(points) {
                    suffix.push('r');
                }
            }
            GuitarTechnique::Vibrato { .. } => suffix.push('~'),
            GuitarTechnique::Tap => suffix.push('t'),
            GuitarTechnique::PalmMute { .. } => suffix.push('m'),
            GuitarTechnique::LetRing => suffix.push('*'),
            _ => {}
        }
    }

    let core = if note.dead_note {
        "x".to_string()
    } else if let Some((kind, touch_fret)) = harmonic_opt {
        match kind {
            HarmonicKind::Natural => {
                if touch_fret == note.position.fret {
                    format!("<{}>", note.position.fret)
                } else {
                    format!("<{}:{}>", note.position.fret, touch_fret)
                }
            }
            HarmonicKind::Artificial => format!("<{}a{}>", note.position.fret, touch_fret),
            HarmonicKind::Pinch => format!("<{}p{}>", note.position.fret, touch_fret),
        }
    } else {
        note.position.fret.to_string()
    };

    format!("{prefix}{core}{suffix}")
}

fn bend_has_release(points: &[BendPoint]) -> bool {
    if points.len() < 2 {
        return false;
    }
    let max_semi = points
        .iter()
        .map(|p| p.semitone_offset)
        .fold(f32::NEG_INFINITY, f32::max);
    let last_semi = points.last().map_or(max_semi, |p| p.semitone_offset);
    max_semi - last_semi > 0.15
}

pub fn parse_ascii_tab(
    input: &str,
    tuning: &StringTuningProfile,
) -> Result<TabDocument, GuitarFingeringTabError> {
    tuning.validate()?;
    let string_count = tuning.string_count();

    let mut systems: Vec<Vec<(usize, String)>> = Vec::new();
    let mut current_system: Vec<(usize, String)> = Vec::new();

    for (idx, raw_line) in input.lines().enumerate() {
        let line_no = idx.saturating_add(1);
        let trimmed = raw_line.trim();
        if let Some(body) = extract_staff_body(trimmed) {
            current_system.push((line_no, body.to_string()));
            if current_system.len() == string_count {
                systems.push(current_system);
                current_system = Vec::new();
            }
        } else if !current_system.is_empty() {
            return Err(GuitarFingeringTabError::AsciiTabParseError {
                line: line_no,
                reason: format!(
                    "六线谱段落被截断：期望 {string_count} 根弦，仅找到 {} 根弦",
                    current_system.len()
                ),
            });
        }
    }

    if !current_system.is_empty() {
        let line = current_system.last().map_or(1, |(l, _)| *l);
        return Err(GuitarFingeringTabError::AsciiTabParseError {
            line,
            reason: format!(
                "六线谱段落被截断：期望 {string_count} 根弦，仅找到 {} 根弦",
                current_system.len()
            ),
        });
    }

    if systems.is_empty() {
        return Err(GuitarFingeringTabError::AsciiTabParseError {
            line: 1,
            reason: "输入中未找到有效的 ASCII 六线谱弦行".to_string(),
        });
    }

    let mut doc = TabDocument::new("Imported ASCII Tab", tuning.clone(), 120);
    let mut next_measure_number = 1u32;
    let mut next_note_id = 1u64;

    for system in &systems {
        let mut per_string_measures: Vec<(usize, Vec<&str>)> = Vec::with_capacity(string_count);
        for (line_no, body) in system {
            let trimmed_body = body.strip_suffix('|').unwrap_or(body);
            let segments: Vec<&str> = trimmed_body.split('|').collect();
            if segments.is_empty() {
                return Err(GuitarFingeringTabError::AsciiTabParseError {
                    line: *line_no,
                    reason: "弦行不包含任何有效小节".to_string(),
                });
            }
            per_string_measures.push((*line_no, segments));
        }

        let measure_count = per_string_measures[0].1.len();
        for (line_no, segments) in &per_string_measures {
            if segments.len() != measure_count {
                return Err(GuitarFingeringTabError::AsciiTabParseError {
                    line: *line_no,
                    reason: format!(
                        "小节数不一致：首弦有 {measure_count} 个小节，当前行有 {} 个小节",
                        segments.len()
                    ),
                });
            }
        }

        for m_idx in 0..measure_count {
            let mut beat_columns: BTreeMap<usize, Vec<TabNoteEvent>> = BTreeMap::new();

            for (row_idx, (line_no, segments)) in per_string_measures.iter().enumerate() {
                let string_idx = string_count.saturating_sub(1).saturating_sub(row_idx);
                let string_u8 = u8::try_from(string_idx).map_err(|_| {
                    GuitarFingeringTabError::AsciiTabParseError {
                        line: *line_no,
                        reason: "弦索引超出 u8 范围".to_string(),
                    }
                })?;
                let parsed_notes =
                    parse_measure_string_line(segments[m_idx], string_u8, *line_no, tuning)?;
                for (col, mut note) in parsed_notes {
                    note.note_id = next_note_id;
                    next_note_id = next_note_id.saturating_add(1);
                    beat_columns.entry(col).or_default().push(note);
                }
            }

            let mut measure = TabMeasure::new(next_measure_number, 4, 4);
            next_measure_number = next_measure_number.saturating_add(1);

            for (beat_idx_usize, (_col, mut notes)) in beat_columns.into_iter().enumerate() {
                notes.sort_by_key(|n| n.position.string_index);
                let beat_index = u16::try_from(beat_idx_usize).unwrap_or(u16::MAX);
                measure
                    .beats
                    .push(TabBeat::new(beat_index, NoteDuration::Eighth, notes));
            }
            doc.measures.push(measure);
        }
    }

    doc.validate()?;
    Ok(doc)
}

fn extract_staff_body(trimmed: &str) -> Option<&str> {
    let pipe_pos = trimmed.find('|')?;
    let label = trimmed[..pipe_pos].trim();
    if label.len() > 3 {
        return None;
    }
    if !label.is_empty()
        && !label
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'#' || b == b'b')
    {
        return None;
    }
    let body = &trimmed[pipe_pos + 1..];
    if body.is_empty() {
        return None;
    }
    if !body.contains('-')
        && !body.bytes().any(|b| b.is_ascii_digit())
        && !body.contains('x')
        && !body.contains('<')
    {
        return None;
    }
    Some(body)
}

fn parse_measure_string_line(
    segment: &str,
    string_index: u8,
    line_no: usize,
    tuning: &StringTuningProfile,
) -> Result<Vec<(usize, TabNoteEvent)>, GuitarFingeringTabError> {
    let bytes = segment.as_bytes();
    let len = bytes.len();
    let mut pos = 0usize;
    let mut out = Vec::new();
    let mut pending_prefix: Option<GuitarTechnique> = None;

    while pos < len {
        let ch = bytes[pos];
        if ch == b'-' || ch == b' ' {
            pending_prefix = None;
            pos += 1;
            continue;
        }

        let token_col = pos;
        let mut techniques: Vec<GuitarTechnique> = Vec::new();
        if let Some(pref) = pending_prefix.take() {
            techniques.push(pref);
        } else {
            match ch {
                b'h' | b'H' => {
                    techniques.push(GuitarTechnique::HammerOn);
                    pos += 1;
                }
                b'p' | b'P' => {
                    techniques.push(GuitarTechnique::PullOff);
                    pos += 1;
                }
                b'/' => {
                    techniques.push(GuitarTechnique::Slide(SlideKind::LegatoUp));
                    pos += 1;
                }
                b'\\' => {
                    techniques.push(GuitarTechnique::Slide(SlideKind::LegatoDown));
                    pos += 1;
                }
                b'u' => {
                    techniques.push(GuitarTechnique::Slide(SlideKind::IntoFromBelow));
                    pos += 1;
                }
                _ => {}
            }
        }

        if pos >= len {
            return Err(GuitarFingeringTabError::AsciiTabParseError {
                line: line_no,
                reason: "技法前缀后缺少品位数字".to_string(),
            });
        }

        let (fret, dead_note) = match bytes[pos] {
            b'x' | b'X' => {
                pos += 1;
                (tuning.capo_fret, true)
            }
            b'<' => {
                let (h_fret, h_tech, next_pos) = parse_harmonic_token(bytes, pos, line_no, tuning)?;
                techniques.push(h_tech);
                pos = next_pos;
                (h_fret, false)
            }
            b'0'..=b'9' => {
                let (f_val, next_pos) = parse_fret_digits(bytes, pos, line_no, tuning)?;
                pos = next_pos;
                (f_val, false)
            }
            other => {
                return Err(GuitarFingeringTabError::AsciiTabParseError {
                    line: line_no,
                    reason: format!("六线谱小节包含非法字符 '{}'", char::from(other)),
                });
            }
        };

        loop {
            if pos >= len {
                break;
            }
            match bytes[pos] {
                b'-' | b' ' => break,
                b'~' => {
                    techniques.push(GuitarTechnique::Vibrato {
                        depth_cents: 25.0,
                        rate_hz: 5.5,
                    });
                    pos += 1;
                }
                b't' | b'T' => {
                    techniques.push(GuitarTechnique::Tap);
                    pos += 1;
                }
                b'm' | b'M' => {
                    techniques.push(GuitarTechnique::PalmMute { depth: 0.8 });
                    pos += 1;
                }
                b'*' => {
                    techniques.push(GuitarTechnique::LetRing);
                    pos += 1;
                }
                b'd' => {
                    techniques.push(GuitarTechnique::Slide(SlideKind::OutDownward));
                    pos += 1;
                }
                b'b' => {
                    pos += 1;
                    let target_offset = if pos < len && bytes[pos].is_ascii_digit() {
                        let (target_fret, next_pos) =
                            parse_fret_digits(bytes, pos, line_no, tuning)?;
                        pos = next_pos;
                        f32::from(target_fret.saturating_sub(fret)).max(1.0)
                    } else {
                        2.0
                    };
                    let has_release = if pos < len && bytes[pos] == b'r' {
                        pos += 1;
                        if pos < len && bytes[pos].is_ascii_digit() {
                            let (_rel_fret, next_pos) =
                                parse_fret_digits(bytes, pos, line_no, tuning)?;
                            pos = next_pos;
                        }
                        true
                    } else {
                        false
                    };
                    let points = if has_release {
                        vec![
                            BendPoint {
                                normalized_time: 0.0,
                                semitone_offset: 0.0,
                            },
                            BendPoint {
                                normalized_time: 0.5,
                                semitone_offset: target_offset,
                            },
                            BendPoint {
                                normalized_time: 1.0,
                                semitone_offset: 0.0,
                            },
                        ]
                    } else {
                        vec![
                            BendPoint {
                                normalized_time: 0.0,
                                semitone_offset: 0.0,
                            },
                            BendPoint {
                                normalized_time: 1.0,
                                semitone_offset: target_offset,
                            },
                        ]
                    };
                    techniques.push(GuitarTechnique::Bend {
                        points,
                        pre_bend: false,
                    });
                }
                b'p' if pos + 1 < len && bytes[pos + 1] == b'b' => {
                    pos += 2;
                    let has_release = if pos < len && bytes[pos] == b'r' {
                        pos += 1;
                        true
                    } else {
                        false
                    };
                    let points = if has_release {
                        vec![
                            BendPoint {
                                normalized_time: 0.0,
                                semitone_offset: 2.0,
                            },
                            BendPoint {
                                normalized_time: 1.0,
                                semitone_offset: 0.0,
                            },
                        ]
                    } else {
                        vec![
                            BendPoint {
                                normalized_time: 0.0,
                                semitone_offset: 2.0,
                            },
                            BendPoint {
                                normalized_time: 1.0,
                                semitone_offset: 2.0,
                            },
                        ]
                    };
                    techniques.push(GuitarTechnique::Bend {
                        points,
                        pre_bend: true,
                    });
                }
                b'h' | b'H' if pos + 1 < len && is_note_start(bytes[pos + 1]) => {
                    pending_prefix = Some(GuitarTechnique::HammerOn);
                    pos += 1;
                    break;
                }
                b'p' | b'P' if pos + 1 < len && is_note_start(bytes[pos + 1]) => {
                    pending_prefix = Some(GuitarTechnique::PullOff);
                    pos += 1;
                    break;
                }
                b'/' => {
                    if pos + 1 < len && is_note_start(bytes[pos + 1]) {
                        pending_prefix = Some(GuitarTechnique::Slide(SlideKind::LegatoUp));
                        pos += 1;
                        break;
                    }
                    techniques.push(GuitarTechnique::Slide(SlideKind::ShiftUp));
                    pos += 1;
                }
                b'\\' => {
                    if pos + 1 < len && is_note_start(bytes[pos + 1]) {
                        pending_prefix = Some(GuitarTechnique::Slide(SlideKind::LegatoDown));
                        pos += 1;
                        break;
                    }
                    techniques.push(GuitarTechnique::Slide(SlideKind::ShiftDown));
                    pos += 1;
                }
                other => {
                    return Err(GuitarFingeringTabError::AsciiTabParseError {
                        line: line_no,
                        reason: format!("音符后出现无法识别的技法符号 '{}'", char::from(other)),
                    });
                }
            }
        }

        let note = TabNoteEvent {
            note_id: 0,
            position: FretPosition { string_index, fret },
            velocity: 100,
            dead_note,
            tied: false,
            techniques,
        };
        note.validate(tuning)?;
        out.push((token_col, note));
    }

    Ok(out)
}

fn is_note_start(b: u8) -> bool {
    b.is_ascii_digit() || b == b'<' || b == b'x' || b == b'X'
}

fn parse_fret_digits(
    bytes: &[u8],
    start: usize,
    line_no: usize,
    tuning: &StringTuningProfile,
) -> Result<(u8, usize), GuitarFingeringTabError> {
    let mut end = start;
    while end < bytes.len() && bytes[end].is_ascii_digit() {
        end += 1;
    }
    let slice = std::str::from_utf8(&bytes[start..end]).map_err(|_| {
        GuitarFingeringTabError::AsciiTabParseError {
            line: line_no,
            reason: "品位数字 UTF-8 编码非法".to_string(),
        }
    })?;
    let val: u8 = slice
        .parse()
        .map_err(|_| GuitarFingeringTabError::AsciiTabParseError {
            line: line_no,
            reason: format!("品位数字 '{slice}' 超出有效范围"),
        })?;
    if val < tuning.capo_fret || val > tuning.fret_count {
        return Err(GuitarFingeringTabError::InvalidFretPosition {
            string_index: 0,
            fret: val,
            reason: format!(
                "品位 {val} 超出 {}..={}",
                tuning.capo_fret, tuning.fret_count
            ),
        });
    }
    Ok((val, end))
}

fn parse_harmonic_token(
    bytes: &[u8],
    start: usize,
    line_no: usize,
    tuning: &StringTuningProfile,
) -> Result<(u8, GuitarTechnique, usize), GuitarFingeringTabError> {
    let mut close_pos = start + 1;
    while close_pos < bytes.len() && bytes[close_pos] != b'>' {
        close_pos += 1;
    }
    if close_pos >= bytes.len() {
        return Err(GuitarFingeringTabError::AsciiTabParseError {
            line: line_no,
            reason: "泛音标记 '<' 缺少闭合 '>'".to_string(),
        });
    }
    let inner = std::str::from_utf8(&bytes[start + 1..close_pos]).map_err(|_| {
        GuitarFingeringTabError::AsciiTabParseError {
            line: line_no,
            reason: "泛音标记 UTF-8 编码非法".to_string(),
        }
    })?;
    if inner.is_empty() {
        return Err(GuitarFingeringTabError::AsciiTabParseError {
            line: line_no,
            reason: "泛音标记 '<>' 不能为空".to_string(),
        });
    }

    let (fret, kind, touch_fret) = if let Some((left, right)) = inner.split_once('a') {
        let f = parse_u8_field(left, line_no)?;
        let t = parse_u8_field(right, line_no)?;
        (f, HarmonicKind::Artificial, t)
    } else if let Some((left, right)) = inner.split_once('p') {
        let f = parse_u8_field(left, line_no)?;
        let t = parse_u8_field(right, line_no)?;
        (f, HarmonicKind::Pinch, t)
    } else if let Some((left, right)) = inner.split_once(':') {
        let f = parse_u8_field(left, line_no)?;
        let t = parse_u8_field(right, line_no)?;
        (f, HarmonicKind::Natural, t)
    } else {
        let f = parse_u8_field(inner, line_no)?;
        (f, HarmonicKind::Natural, f)
    };

    if fret < tuning.capo_fret || fret > tuning.fret_count {
        return Err(GuitarFingeringTabError::InvalidFretPosition {
            string_index: 0,
            fret,
            reason: format!(
                "泛音品位 {fret} 超出 {}..={}",
                tuning.capo_fret, tuning.fret_count
            ),
        });
    }

    let tech = GuitarTechnique::Harmonic { kind, touch_fret };
    tech.validate(tuning.fret_count)?;
    Ok((fret, tech, close_pos + 1))
}

fn parse_u8_field(text: &str, line_no: usize) -> Result<u8, GuitarFingeringTabError> {
    text.parse::<u8>()
        .map_err(|_| GuitarFingeringTabError::AsciiTabParseError {
            line: line_no,
            reason: format!("无法解析数值 '{text}'"),
        })
}
