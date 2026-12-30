use std::collections::BTreeMap;

use crate::autosave::fnv1a_64;

use super::GuitarFingeringTabError;
use super::tab_document::{
    BendPoint, FretPosition, GuitarTechnique, GuitarTuningPreset, HarmonicKind,
    InstrumentStringKind, NoteDuration, SlideKind, StringTuningProfile, StrumDirection, TabBeat,
    TabDocument, TabMeasure, TabNoteEvent, TabTrack,
};

pub const GP_EXCHANGE_FORMAT_HEADER: &str = "UGP-TAB-V1";

pub fn encode_gp_style_tab(doc: &TabDocument) -> Result<String, GuitarFingeringTabError> {
    doc.validate()?;

    let mut lines = Vec::new();
    lines.push(GP_EXCHANGE_FORMAT_HEADER.to_string());
    lines.push(format!(
        "DOC title={} artist={} tempo={}",
        percent_encode(&doc.title),
        percent_encode(&doc.artist),
        doc.tempo_bpm
    ));

    for (key, value) in &doc.metadata {
        lines.push(format!(
            "META key={} value={}",
            percent_encode(key),
            percent_encode(value)
        ));
    }

    encode_track(&mut lines, 0, true, "primary", &doc.tuning, &doc.measures);

    for (track_id, track) in &doc.extra_tracks {
        encode_track(
            &mut lines,
            *track_id,
            false,
            &track.name,
            &track.tuning,
            &track.measures,
        );
    }

    let body = lines.join("\n");
    let checksum = fnv1a_64(body.as_bytes());
    Ok(format!("{body}\nCHECKSUM {checksum:016x}"))
}

fn encode_track(
    lines: &mut Vec<String>,
    track_id: u32,
    is_primary: bool,
    name: &str,
    tuning: &StringTuningProfile,
    measures: &[TabMeasure],
) {
    lines.push(format!(
        "TRACK id={} primary={} name={}",
        track_id,
        u8::from(is_primary),
        percent_encode(name)
    ));
    let preset_str = tuning.preset.map_or("none", GuitarTuningPreset::as_code);
    let pitches_csv: Vec<String> = tuning.open_midi_pitches.iter().map(u8::to_string).collect();
    lines.push(format!(
        "TUNING kind={} preset={} name={} pitches={} frets={} capo={}",
        tuning.kind.as_code(),
        preset_str,
        percent_encode(&tuning.name_zh),
        pitches_csv.join(","),
        tuning.fret_count,
        tuning.capo_fret
    ));

    for measure in measures {
        let tempo_str = measure
            .tempo_bpm
            .map_or_else(|| "none".to_string(), |v| v.to_string());
        let marker_str = measure
            .marker
            .as_deref()
            .map_or_else(|| "none".to_string(), percent_encode);
        lines.push(format!(
            "MEASURE num={} ts_num={} ts_den={} tempo={} marker={}",
            measure.measure_number,
            measure.time_signature_num,
            measure.time_signature_den,
            tempo_str,
            marker_str
        ));

        for beat in &measure.beats {
            let tuplet_str = beat
                .tuplet_numerator
                .map_or_else(|| "none".to_string(), |v| v.to_string());
            let chord_str = beat
                .chord_symbol
                .as_deref()
                .map_or_else(|| "none".to_string(), percent_encode);
            lines.push(format!(
                "BEAT idx={} dur={} dotted={} tuplet={} strum={} chord={}",
                beat.beat_index,
                beat.duration.as_code(),
                u8::from(beat.dotted),
                tuplet_str,
                beat.strum.as_code(),
                chord_str
            ));

            for note in &beat.notes {
                lines.push(format!(
                    "NOTE id={} string={} fret={} vel={} dead={} tied={}",
                    note.note_id,
                    note.position.string_index,
                    note.position.fret,
                    note.velocity,
                    u8::from(note.dead_note),
                    u8::from(note.tied)
                ));
                for tech in &note.techniques {
                    lines.push(encode_technique_line(tech));
                }
            }
        }
    }
}

fn encode_technique_line(tech: &GuitarTechnique) -> String {
    match tech {
        GuitarTechnique::HammerOn => "TECH kind=hammer_on".to_string(),
        GuitarTechnique::PullOff => "TECH kind=pull_off".to_string(),
        GuitarTechnique::Slide(kind) => format!("TECH kind=slide slide={}", kind.as_code()),
        GuitarTechnique::Bend { points, pre_bend } => {
            let pts: Vec<String> = points
                .iter()
                .map(|p| format!("{}:{}", p.normalized_time, p.semitone_offset))
                .collect();
            format!(
                "TECH kind=bend pre={} points={}",
                u8::from(*pre_bend),
                pts.join(",")
            )
        }
        GuitarTechnique::Vibrato {
            depth_cents,
            rate_hz,
        } => format!("TECH kind=vibrato depth={depth_cents} rate={rate_hz}"),
        GuitarTechnique::PalmMute { depth } => format!("TECH kind=palm_mute depth={depth}"),
        GuitarTechnique::Harmonic { kind, touch_fret } => format!(
            "TECH kind=harmonic harmonic={} touch={touch_fret}",
            kind.as_code()
        ),
        GuitarTechnique::Tap => "TECH kind=tap".to_string(),
        GuitarTechnique::LetRing => "TECH kind=let_ring".to_string(),
    }
}

pub fn decode_gp_style_tab(payload: &str) -> Result<TabDocument, GuitarFingeringTabError> {
    let raw_lines: Vec<&str> = payload.lines().collect();
    if raw_lines.len() < 4 {
        return Err(GuitarFingeringTabError::GpExchangeError {
            line: 1,
            reason: "GP 风格 Tab 数据过短或被截断".to_string(),
        });
    }

    if raw_lines[0].trim() != GP_EXCHANGE_FORMAT_HEADER {
        return Err(GuitarFingeringTabError::GpExchangeError {
            line: 1,
            reason: format!("缺少合法格式头 '{GP_EXCHANGE_FORMAT_HEADER}'"),
        });
    }

    let last_idx = raw_lines.len() - 1;
    let checksum_line = raw_lines[last_idx].trim();
    let expected_hex = checksum_line.strip_prefix("CHECKSUM ").ok_or_else(|| {
        GuitarFingeringTabError::GpExchangeError {
            line: last_idx + 1,
            reason: "缺少末尾 CHECKSUM 校验行".to_string(),
        }
    })?;

    let body = raw_lines[..last_idx].join("\n");
    let computed_hex = format!("{:016x}", fnv1a_64(body.as_bytes()));
    if expected_hex != computed_hex {
        return Err(GuitarFingeringTabError::GpExchangeError {
            line: last_idx + 1,
            reason: format!("校验和不匹配：期望 {expected_hex}，实际 {computed_hex}"),
        });
    }

    let mut title = String::new();
    let mut artist = String::new();
    let mut tempo_bpm: Option<u16> = None;
    let mut metadata: BTreeMap<String, String> = BTreeMap::new();

    struct PendingTrack {
        track_id: u32,
        is_primary: bool,
        name: String,
        tuning: Option<StringTuningProfile>,
        measures: Vec<TabMeasure>,
    }

    let mut tracks: Vec<PendingTrack> = Vec::new();

    for (idx, line) in raw_lines[1..last_idx].iter().enumerate() {
        let line_no = idx + 2;
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let mut parts = trimmed.split_whitespace();
        let tag = parts
            .next()
            .ok_or_else(|| GuitarFingeringTabError::GpExchangeError {
                line: line_no,
                reason: "空记录行".to_string(),
            })?;
        let fields = parse_kv_fields(parts, line_no)?;

        match tag {
            "DOC" => {
                title = percent_decode(req_field(&fields, "title", line_no)?, line_no)?;
                artist = percent_decode(req_field(&fields, "artist", line_no)?, line_no)?;
                tempo_bpm = Some(parse_u16(req_field(&fields, "tempo", line_no)?, line_no)?);
            }
            "META" => {
                let k = percent_decode(req_field(&fields, "key", line_no)?, line_no)?;
                let v = percent_decode(req_field(&fields, "value", line_no)?, line_no)?;
                metadata.insert(k, v);
            }
            "TRACK" => {
                let track_id = parse_u32(req_field(&fields, "id", line_no)?, line_no)?;
                let is_primary = parse_bool_flag(req_field(&fields, "primary", line_no)?, line_no)?;
                let name = percent_decode(req_field(&fields, "name", line_no)?, line_no)?;
                tracks.push(PendingTrack {
                    track_id,
                    is_primary,
                    name,
                    tuning: None,
                    measures: Vec::new(),
                });
            }
            "TUNING" => {
                let track =
                    tracks
                        .last_mut()
                        .ok_or_else(|| GuitarFingeringTabError::GpExchangeError {
                            line: line_no,
                            reason: "TUNING 出现在 TRACK 之前".to_string(),
                        })?;
                let kind_code = req_field(&fields, "kind", line_no)?;
                let kind = InstrumentStringKind::from_code(kind_code).ok_or_else(|| {
                    GuitarFingeringTabError::GpExchangeError {
                        line: line_no,
                        reason: format!("未知乐器类型 '{kind_code}'"),
                    }
                })?;
                let preset_raw = req_field(&fields, "preset", line_no)?;
                let preset = if preset_raw == "none" {
                    None
                } else {
                    Some(GuitarTuningPreset::from_code(preset_raw).ok_or_else(|| {
                        GuitarFingeringTabError::GpExchangeError {
                            line: line_no,
                            reason: format!("未知调弦预设 '{preset_raw}'"),
                        }
                    })?)
                };
                let name_zh = percent_decode(req_field(&fields, "name", line_no)?, line_no)?;
                let pitches_raw = req_field(&fields, "pitches", line_no)?;
                let mut open_midi_pitches = Vec::new();
                for p_str in pitches_raw.split(',') {
                    open_midi_pitches.push(parse_u8(p_str, line_no)?);
                }
                let fret_count = parse_u8(req_field(&fields, "frets", line_no)?, line_no)?;
                let capo_fret = parse_u8(req_field(&fields, "capo", line_no)?, line_no)?;
                let profile = StringTuningProfile {
                    kind,
                    preset,
                    name_zh,
                    open_midi_pitches,
                    fret_count,
                    capo_fret,
                };
                profile.validate()?;
                track.tuning = Some(profile);
            }
            "MEASURE" => {
                let track =
                    tracks
                        .last_mut()
                        .ok_or_else(|| GuitarFingeringTabError::GpExchangeError {
                            line: line_no,
                            reason: "MEASURE 出现在 TRACK 之前".to_string(),
                        })?;
                let measure_number = parse_u32(req_field(&fields, "num", line_no)?, line_no)?;
                let time_signature_num = parse_u8(req_field(&fields, "ts_num", line_no)?, line_no)?;
                let time_signature_den = parse_u8(req_field(&fields, "ts_den", line_no)?, line_no)?;
                let tempo_raw = req_field(&fields, "tempo", line_no)?;
                let m_tempo = if tempo_raw == "none" {
                    None
                } else {
                    Some(parse_u16(tempo_raw, line_no)?)
                };
                let marker_raw = req_field(&fields, "marker", line_no)?;
                let marker = if marker_raw == "none" {
                    None
                } else {
                    Some(percent_decode(marker_raw, line_no)?)
                };
                track.measures.push(TabMeasure {
                    measure_number,
                    time_signature_num,
                    time_signature_den,
                    tempo_bpm: m_tempo,
                    marker,
                    beats: Vec::new(),
                });
            }
            "BEAT" => {
                let measure = tracks
                    .last_mut()
                    .and_then(|t| t.measures.last_mut())
                    .ok_or_else(|| GuitarFingeringTabError::GpExchangeError {
                        line: line_no,
                        reason: "BEAT 出现在 MEASURE 之前".to_string(),
                    })?;
                let beat_index = parse_u16(req_field(&fields, "idx", line_no)?, line_no)?;
                let dur_code = req_field(&fields, "dur", line_no)?;
                let duration = NoteDuration::from_code(dur_code).ok_or_else(|| {
                    GuitarFingeringTabError::GpExchangeError {
                        line: line_no,
                        reason: format!("未知时值代码 '{dur_code}'"),
                    }
                })?;
                let dotted = parse_bool_flag(req_field(&fields, "dotted", line_no)?, line_no)?;
                let tuplet_raw = req_field(&fields, "tuplet", line_no)?;
                let tuplet_numerator = if tuplet_raw == "none" {
                    None
                } else {
                    Some(parse_u8(tuplet_raw, line_no)?)
                };
                let strum_code = req_field(&fields, "strum", line_no)?;
                let strum = StrumDirection::from_code(strum_code).ok_or_else(|| {
                    GuitarFingeringTabError::GpExchangeError {
                        line: line_no,
                        reason: format!("未知扫弦方向 '{strum_code}'"),
                    }
                })?;
                let chord_raw = req_field(&fields, "chord", line_no)?;
                let chord_symbol = if chord_raw == "none" {
                    None
                } else {
                    Some(percent_decode(chord_raw, line_no)?)
                };
                measure.beats.push(TabBeat {
                    beat_index,
                    duration,
                    dotted,
                    tuplet_numerator,
                    strum,
                    chord_symbol,
                    notes: Vec::new(),
                });
            }
            "NOTE" => {
                let beat = tracks
                    .last_mut()
                    .and_then(|t| t.measures.last_mut())
                    .and_then(|m| m.beats.last_mut())
                    .ok_or_else(|| GuitarFingeringTabError::GpExchangeError {
                        line: line_no,
                        reason: "NOTE 出现在 BEAT 之前".to_string(),
                    })?;
                let note_id = parse_u64(req_field(&fields, "id", line_no)?, line_no)?;
                let string_index = parse_u8(req_field(&fields, "string", line_no)?, line_no)?;
                let fret = parse_u8(req_field(&fields, "fret", line_no)?, line_no)?;
                let velocity = parse_u8(req_field(&fields, "vel", line_no)?, line_no)?;
                let dead_note = parse_bool_flag(req_field(&fields, "dead", line_no)?, line_no)?;
                let tied = parse_bool_flag(req_field(&fields, "tied", line_no)?, line_no)?;
                beat.notes.push(TabNoteEvent {
                    note_id,
                    position: FretPosition { string_index, fret },
                    velocity,
                    dead_note,
                    tied,
                    techniques: Vec::new(),
                });
            }
            "TECH" => {
                let note = tracks
                    .last_mut()
                    .and_then(|t| t.measures.last_mut())
                    .and_then(|m| m.beats.last_mut())
                    .and_then(|b| b.notes.last_mut())
                    .ok_or_else(|| GuitarFingeringTabError::GpExchangeError {
                        line: line_no,
                        reason: "TECH 出现在 NOTE 之前".to_string(),
                    })?;
                let tech = decode_technique(&fields, line_no)?;
                note.techniques.push(tech);
            }
            other => {
                return Err(GuitarFingeringTabError::GpExchangeError {
                    line: line_no,
                    reason: format!("未知记录标签 '{other}'"),
                });
            }
        }
    }

    let doc_tempo = tempo_bpm.ok_or_else(|| GuitarFingeringTabError::GpExchangeError {
        line: 2,
        reason: "缺少 DOC 头记录".to_string(),
    })?;

    let mut primary_opt: Option<(StringTuningProfile, Vec<TabMeasure>)> = None;
    let mut extra_tracks: BTreeMap<u32, TabTrack> = BTreeMap::new();

    for track in tracks {
        let tuning = track
            .tuning
            .ok_or_else(|| GuitarFingeringTabError::GpExchangeError {
                line: 1,
                reason: format!("轨道 {} 缺少 TUNING 定义", track.track_id),
            })?;
        if track.is_primary {
            if primary_opt.is_some() {
                return Err(GuitarFingeringTabError::GpExchangeError {
                    line: 1,
                    reason: "存在多个主轨道定义".to_string(),
                });
            }
            primary_opt = Some((tuning, track.measures));
        } else {
            extra_tracks.insert(
                track.track_id,
                TabTrack {
                    track_id: track.track_id,
                    name: track.name,
                    tuning,
                    measures: track.measures,
                },
            );
        }
    }

    let (tuning, measures) =
        primary_opt.ok_or_else(|| GuitarFingeringTabError::GpExchangeError {
            line: 1,
            reason: "缺少主轨道 TRACK 定义".to_string(),
        })?;

    let doc = TabDocument {
        title,
        artist,
        tempo_bpm: doc_tempo,
        tuning,
        measures,
        extra_tracks,
        metadata,
    };
    doc.validate()?;
    Ok(doc)
}

fn decode_technique(
    fields: &BTreeMap<String, String>,
    line_no: usize,
) -> Result<GuitarTechnique, GuitarFingeringTabError> {
    let kind = req_field(fields, "kind", line_no)?;
    match kind {
        "hammer_on" => Ok(GuitarTechnique::HammerOn),
        "pull_off" => Ok(GuitarTechnique::PullOff),
        "tap" => Ok(GuitarTechnique::Tap),
        "let_ring" => Ok(GuitarTechnique::LetRing),
        "slide" => {
            let code = req_field(fields, "slide", line_no)?;
            let slide = SlideKind::from_code(code).ok_or_else(|| {
                GuitarFingeringTabError::GpExchangeError {
                    line: line_no,
                    reason: format!("未知滑音类型 '{code}'"),
                }
            })?;
            Ok(GuitarTechnique::Slide(slide))
        }
        "bend" => {
            let pre_bend = parse_bool_flag(req_field(fields, "pre", line_no)?, line_no)?;
            let pts_raw = req_field(fields, "points", line_no)?;
            let mut points = Vec::new();
            for pair in pts_raw.split(',') {
                let (t_str, s_str) = pair.split_once(':').ok_or_else(|| {
                    GuitarFingeringTabError::GpExchangeError {
                        line: line_no,
                        reason: format!("推弦控制点 '{pair}' 缺少 ':' 分隔符"),
                    }
                })?;
                points.push(BendPoint {
                    normalized_time: parse_f32(t_str, line_no)?,
                    semitone_offset: parse_f32(s_str, line_no)?,
                });
            }
            Ok(GuitarTechnique::Bend { points, pre_bend })
        }
        "vibrato" => {
            let depth_cents = parse_f32(req_field(fields, "depth", line_no)?, line_no)?;
            let rate_hz = parse_f32(req_field(fields, "rate", line_no)?, line_no)?;
            Ok(GuitarTechnique::Vibrato {
                depth_cents,
                rate_hz,
            })
        }
        "palm_mute" => {
            let depth = parse_f32(req_field(fields, "depth", line_no)?, line_no)?;
            Ok(GuitarTechnique::PalmMute { depth })
        }
        "harmonic" => {
            let h_code = req_field(fields, "harmonic", line_no)?;
            let h_kind = HarmonicKind::from_code(h_code).ok_or_else(|| {
                GuitarFingeringTabError::GpExchangeError {
                    line: line_no,
                    reason: format!("未知泛音类型 '{h_code}'"),
                }
            })?;
            let touch_fret = parse_u8(req_field(fields, "touch", line_no)?, line_no)?;
            Ok(GuitarTechnique::Harmonic {
                kind: h_kind,
                touch_fret,
            })
        }
        other => Err(GuitarFingeringTabError::GpExchangeError {
            line: line_no,
            reason: format!("未知技法类型 '{other}'"),
        }),
    }
}

fn parse_kv_fields<'a>(
    tokens: impl Iterator<Item = &'a str>,
    line_no: usize,
) -> Result<BTreeMap<String, String>, GuitarFingeringTabError> {
    let mut map = BTreeMap::new();
    for tok in tokens {
        let (k, v) =
            tok.split_once('=')
                .ok_or_else(|| GuitarFingeringTabError::GpExchangeError {
                    line: line_no,
                    reason: format!("字段 '{tok}' 缺少 '='"),
                })?;
        map.insert(k.to_string(), v.to_string());
    }
    Ok(map)
}

fn req_field<'a>(
    fields: &'a BTreeMap<String, String>,
    key: &str,
    line_no: usize,
) -> Result<&'a str, GuitarFingeringTabError> {
    fields
        .get(key)
        .map(String::as_str)
        .ok_or_else(|| GuitarFingeringTabError::GpExchangeError {
            line: line_no,
            reason: format!("缺少必需字段 '{key}'"),
        })
}

fn parse_bool_flag(raw: &str, line_no: usize) -> Result<bool, GuitarFingeringTabError> {
    match raw {
        "0" => Ok(false),
        "1" => Ok(true),
        _ => Err(GuitarFingeringTabError::GpExchangeError {
            line: line_no,
            reason: format!("布尔标志 '{raw}' 必须为 0 或 1"),
        }),
    }
}

fn parse_u8(raw: &str, line_no: usize) -> Result<u8, GuitarFingeringTabError> {
    raw.parse::<u8>()
        .map_err(|_| GuitarFingeringTabError::GpExchangeError {
            line: line_no,
            reason: format!("无法将 '{raw}' 解析为 u8"),
        })
}

fn parse_u16(raw: &str, line_no: usize) -> Result<u16, GuitarFingeringTabError> {
    raw.parse::<u16>()
        .map_err(|_| GuitarFingeringTabError::GpExchangeError {
            line: line_no,
            reason: format!("无法将 '{raw}' 解析为 u16"),
        })
}

fn parse_u32(raw: &str, line_no: usize) -> Result<u32, GuitarFingeringTabError> {
    raw.parse::<u32>()
        .map_err(|_| GuitarFingeringTabError::GpExchangeError {
            line: line_no,
            reason: format!("无法将 '{raw}' 解析为 u32"),
        })
}

fn parse_u64(raw: &str, line_no: usize) -> Result<u64, GuitarFingeringTabError> {
    raw.parse::<u64>()
        .map_err(|_| GuitarFingeringTabError::GpExchangeError {
            line: line_no,
            reason: format!("无法将 '{raw}' 解析为 u64"),
        })
}

fn parse_f32(raw: &str, line_no: usize) -> Result<f32, GuitarFingeringTabError> {
    let val = raw
        .parse::<f32>()
        .map_err(|_| GuitarFingeringTabError::GpExchangeError {
            line: line_no,
            reason: format!("无法将 '{raw}' 解析为 f32"),
        })?;
    if !val.is_finite() {
        return Err(GuitarFingeringTabError::GpExchangeError {
            line: line_no,
            reason: format!("浮点数 '{raw}' 非有限值"),
        });
    }
    Ok(val)
}

fn percent_encode(input: &str) -> String {
    if input.is_empty() {
        return "%00".to_string();
    }
    let mut out = String::with_capacity(input.len());
    for byte in input.bytes() {
        let needs_escape = byte == b'%' || byte == b'=' || byte <= 0x20 || byte >= 0x7F;
        if needs_escape {
            out.push_str(&format!("%{byte:02X}"));
        } else {
            out.push(char::from(byte));
        }
    }
    out
}

fn percent_decode(input: &str, line_no: usize) -> Result<String, GuitarFingeringTabError> {
    if input == "%00" {
        return Ok(String::new());
    }
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut idx = 0usize;
    while idx < bytes.len() {
        if bytes[idx] == b'%' {
            if idx + 2 >= bytes.len() {
                return Err(GuitarFingeringTabError::GpExchangeError {
                    line: line_no,
                    reason: "不完整的百分号转义序列".to_string(),
                });
            }
            let hi = hex_nibble(bytes[idx + 1], line_no)?;
            let lo = hex_nibble(bytes[idx + 2], line_no)?;
            out.push((hi << 4) | lo);
            idx += 3;
        } else {
            out.push(bytes[idx]);
            idx += 1;
        }
    }
    String::from_utf8(out).map_err(|_| GuitarFingeringTabError::GpExchangeError {
        line: line_no,
        reason: "解码后的字符串不是合法 UTF-8".to_string(),
    })
}

fn hex_nibble(b: u8, line_no: usize) -> Result<u8, GuitarFingeringTabError> {
    match b {
        b'0'..=b'9' => Ok(b - b'0'),
        b'a'..=b'f' => Ok(b - b'a' + 10),
        b'A'..=b'F' => Ok(b - b'A' + 10),
        _ => Err(GuitarFingeringTabError::GpExchangeError {
            line: line_no,
            reason: format!("非法的十六进制转义字符 '{}'", char::from(b)),
        }),
    }
}
