use std::collections::{BTreeMap, BTreeSet};

use crate::edl_aaf_interchange_model::error::InterchangeError;
use crate::edl_aaf_interchange_model::types::{
    EDL_AAF_SCHEMA_KEY, EditEventNumber, FoleyLayerKind, FoleyLayerMarker, FoleyMarkerId,
    InterchangeDocument, InterchangeEditEvent, InterchangeFormat, MAX_FOLEY_MARKERS,
    MAX_INTERCHANGE_EVENTS, TrackLaneKind, TransitionKind,
};

pub(crate) fn validate_frame_rate(fps_num: u32, fps_den: u32) -> Result<u64, InterchangeError> {
    if fps_num == 0 || fps_den == 0 {
        return Err(InterchangeError::InvalidFrameRate {
            num: fps_num,
            den: fps_den,
        });
    }
    let nominal = ((u64::from(fps_num)) + (u64::from(fps_den) / 2)) / u64::from(fps_den);
    if nominal == 0 || nominal > 240 {
        return Err(InterchangeError::InvalidFrameRate {
            num: fps_num,
            den: fps_den,
        });
    }
    Ok(nominal)
}

pub(crate) fn validate_document_integrity(
    doc: &InterchangeDocument,
) -> Result<u64, InterchangeError> {
    let nominal_fps = validate_frame_rate(doc.fps_num, doc.fps_den)?;
    if doc.events.len() > MAX_INTERCHANGE_EVENTS {
        return Err(InterchangeError::EventCapacityExceeded {
            max: MAX_INTERCHANGE_EVENTS,
        });
    }
    if doc.foley_markers.len() > MAX_FOLEY_MARKERS {
        return Err(InterchangeError::MarkerCapacityExceeded {
            max: MAX_FOLEY_MARKERS,
        });
    }
    for (event_no, event) in &doc.events {
        if event.src_out_frames <= event.src_in_frames
            || event.rec_out_frames <= event.rec_in_frames
        {
            return Err(InterchangeError::InvalidEventSpan { event: *event_no });
        }
    }
    Ok(nominal_fps)
}

fn parse_timecode(
    token: &str,
    nominal_fps: u64,
    line: usize,
) -> Result<(u64, bool), InterchangeError> {
    let drop_frame = token.contains(';');
    let normalized = token.replace(';', ":");
    let parts: Vec<&str> = normalized.split(':').collect();
    if parts.len() != 4 {
        return Err(InterchangeError::EdlParse {
            line,
            reason: format!("时间码格式非法: {token}"),
        });
    }
    let hours = parts[0]
        .parse::<u64>()
        .map_err(|_| InterchangeError::EdlParse {
            line,
            reason: format!("时间码小时字段非法: {token}"),
        })?;
    let minutes = parts[1]
        .parse::<u64>()
        .map_err(|_| InterchangeError::EdlParse {
            line,
            reason: format!("时间码分钟字段非法: {token}"),
        })?;
    let seconds = parts[2]
        .parse::<u64>()
        .map_err(|_| InterchangeError::EdlParse {
            line,
            reason: format!("时间码秒字段非法: {token}"),
        })?;
    let frames = parts[3]
        .parse::<u64>()
        .map_err(|_| InterchangeError::EdlParse {
            line,
            reason: format!("时间码帧字段非法: {token}"),
        })?;
    if minutes >= 60 || seconds >= 60 || frames >= nominal_fps {
        return Err(InterchangeError::EdlParse {
            line,
            reason: format!("时间码分量越界: {token}"),
        });
    }
    let total_seconds = hours
        .checked_mul(3600)
        .and_then(|v| minutes.checked_mul(60).and_then(|m| v.checked_add(m)))
        .and_then(|v| v.checked_add(seconds))
        .ok_or_else(|| InterchangeError::EdlParse {
            line,
            reason: format!("时间码换算溢出: {token}"),
        })?;
    let total_frames = total_seconds
        .checked_mul(nominal_fps)
        .and_then(|v| v.checked_add(frames))
        .ok_or_else(|| InterchangeError::EdlParse {
            line,
            reason: format!("时间码帧数换算溢出: {token}"),
        })?;
    Ok((total_frames, drop_frame))
}

fn format_timecode(total_frames: u64, nominal_fps: u64, drop_frame: bool) -> String {
    let frames = total_frames % nominal_fps;
    let total_seconds = total_frames / nominal_fps;
    let seconds = total_seconds % 60;
    let total_minutes = total_seconds / 60;
    let minutes = total_minutes % 60;
    let hours = total_minutes / 60;
    let sep = if drop_frame { ';' } else { ':' };
    format!("{hours:02}:{minutes:02}:{seconds:02}{sep}{frames:02}")
}

fn parse_track_token(token: &str, line: usize) -> Result<(TrackLaneKind, u16), InterchangeError> {
    let upper = token.to_ascii_uppercase();
    if upper == "V" {
        return Ok((TrackLaneKind::Video, 0b0001));
    }
    if upper == "A" {
        return Ok((TrackLaneKind::Dialogue, 0b0001));
    }
    if upper == "AA" {
        return Ok((TrackLaneKind::Dialogue, 0b0011));
    }
    if upper == "AA/V" {
        return Ok((TrackLaneKind::Dialogue, 0b0111));
    }
    if let Some(rest) = upper.strip_prefix('A') {
        if let Ok(ch) = rest.parse::<u16>() {
            if (1..=16).contains(&ch) {
                return Ok((TrackLaneKind::Dialogue, 1_u16 << (ch - 1)));
            }
        }
    }
    Err(InterchangeError::EdlParse {
        line,
        reason: format!("不支持的轨道标识: {token}"),
    })
}

fn format_track_token(lane: TrackLaneKind, channel_mask: u16) -> String {
    match lane {
        TrackLaneKind::Video => "V".to_string(),
        _ => {
            if channel_mask == 0b0011 {
                "AA".to_string()
            } else if channel_mask.count_ones() == 1 {
                let idx = channel_mask.trailing_zeros() + 1;
                if idx == 1 {
                    "A".to_string()
                } else {
                    format!("A{idx}")
                }
            } else {
                "A".to_string()
            }
        }
    }
}

fn lane_to_label(lane: TrackLaneKind) -> &'static str {
    match lane {
        TrackLaneKind::Video => "Video",
        TrackLaneKind::Dialogue => "Dialogue",
        TrackLaneKind::Adr => "Adr",
        TrackLaneKind::Foley => "Foley",
        TrackLaneKind::Ambience => "Ambience",
        TrackLaneKind::Music => "Music",
    }
}

fn parse_lane_label(label: &str, line: usize) -> Result<TrackLaneKind, InterchangeError> {
    match label {
        "Video" => Ok(TrackLaneKind::Video),
        "Dialogue" => Ok(TrackLaneKind::Dialogue),
        "Adr" => Ok(TrackLaneKind::Adr),
        "Foley" => Ok(TrackLaneKind::Foley),
        "Ambience" => Ok(TrackLaneKind::Ambience),
        "Music" => Ok(TrackLaneKind::Music),
        _ => Err(InterchangeError::EdlParse {
            line,
            reason: format!("不支持的轨道路由类型: {label}"),
        }),
    }
}

fn foley_layer_to_label(layer: FoleyLayerKind) -> &'static str {
    match layer {
        FoleyLayerKind::Footsteps => "Footsteps",
        FoleyLayerKind::Cloth => "Cloth",
        FoleyLayerKind::Props => "Props",
        FoleyLayerKind::Impacts => "Impacts",
        FoleyLayerKind::Custom => "Custom",
    }
}

fn parse_foley_layer_label(label: &str, line: usize) -> Result<FoleyLayerKind, InterchangeError> {
    match label {
        "Footsteps" => Ok(FoleyLayerKind::Footsteps),
        "Cloth" => Ok(FoleyLayerKind::Cloth),
        "Props" => Ok(FoleyLayerKind::Props),
        "Impacts" => Ok(FoleyLayerKind::Impacts),
        "Custom" => Ok(FoleyLayerKind::Custom),
        _ => Err(InterchangeError::EdlParse {
            line,
            reason: format!("不支持的拟音层类型: {label}"),
        }),
    }
}

fn parse_transition_and_tail<'a>(
    tokens: &'a [&'a str],
    line: usize,
) -> Result<(TransitionKind, &'a [&'a str]), InterchangeError> {
    if tokens.len() < 5 {
        return Err(InterchangeError::EdlParse {
            line,
            reason: "事件行字段数量不足".to_string(),
        });
    }
    let code = tokens[0].to_ascii_uppercase();
    if code == "C" {
        return Ok((TransitionKind::Cut, &tokens[1..]));
    }
    if code == "D" {
        let duration_frames = tokens[1]
            .parse::<u32>()
            .map_err(|_| InterchangeError::EdlParse {
                line,
                reason: format!("叠化时长字段非法: {}", tokens[1]),
            })?;
        return Ok((TransitionKind::Dissolve { duration_frames }, &tokens[2..]));
    }
    if let Some(code_str) = code.strip_prefix('W') {
        let wipe_code = code_str
            .parse::<u16>()
            .map_err(|_| InterchangeError::EdlParse {
                line,
                reason: format!("划像编码非法: {}", tokens[0]),
            })?;
        let duration_frames = tokens[1]
            .parse::<u32>()
            .map_err(|_| InterchangeError::EdlParse {
                line,
                reason: format!("划像时长字段非法: {}", tokens[1]),
            })?;
        return Ok((
            TransitionKind::Wipe {
                code: wipe_code,
                duration_frames,
            },
            &tokens[2..],
        ));
    }
    Err(InterchangeError::EdlParse {
        line,
        reason: format!("不支持的转场类型: {}", tokens[0]),
    })
}

fn parse_foley_comment(payload: &str, line: usize) -> Result<FoleyLayerMarker, InterchangeError> {
    let label_split = payload.split_once(" label=");
    let (meta_part, label_part) = match label_split {
        Some((m, l)) => (m, l.trim().to_string()),
        None => (payload, String::new()),
    };
    let mut marker_id: Option<u64> = None;
    let mut rec_frame: Option<u64> = None;
    let mut duration_frames: Option<u32> = None;
    let mut layer: Option<FoleyLayerKind> = None;
    let mut ucs_category = String::new();
    let mut confirmed = false;

    for kv in meta_part.split_whitespace() {
        if let Some((k, v)) = kv.split_once('=') {
            match k {
                "id" => {
                    marker_id = Some(v.parse::<u64>().map_err(|_| InterchangeError::EdlParse {
                        line,
                        reason: format!("拟音标记编号非法: {v}"),
                    })?);
                }
                "rec" => {
                    rec_frame = Some(v.parse::<u64>().map_err(|_| InterchangeError::EdlParse {
                        line,
                        reason: format!("拟音标记帧位非法: {v}"),
                    })?);
                }
                "dur" => {
                    duration_frames =
                        Some(v.parse::<u32>().map_err(|_| InterchangeError::EdlParse {
                            line,
                            reason: format!("拟音标记时长非法: {v}"),
                        })?);
                }
                "layer" => {
                    layer = Some(parse_foley_layer_label(v, line)?);
                }
                "ucs" => {
                    ucs_category = v.to_string();
                }
                "confirmed" => {
                    confirmed = match v {
                        "true" => true,
                        "false" => false,
                        _ => {
                            return Err(InterchangeError::EdlParse {
                                line,
                                reason: format!("拟音确认状态非法: {v}"),
                            });
                        }
                    };
                }
                _ => {}
            }
        }
    }

    let id = marker_id.ok_or_else(|| InterchangeError::EdlParse {
        line,
        reason: "拟音标记缺少 id 字段".to_string(),
    })?;
    let rec = rec_frame.ok_or_else(|| InterchangeError::EdlParse {
        line,
        reason: "拟音标记缺少 rec 字段".to_string(),
    })?;
    let dur = duration_frames.unwrap_or(0);
    let foley_layer = layer.unwrap_or(FoleyLayerKind::Custom);

    Ok(FoleyLayerMarker {
        marker_id: FoleyMarkerId(id),
        rec_frame: rec,
        duration_frames: dur,
        layer: foley_layer,
        ucs_category,
        label: label_part,
        confirmed,
    })
}

fn parse_track_metadata(payload: &str, line: usize) -> Result<(TrackLaneKind, u16), InterchangeError> {
    let mut parts = payload.split_whitespace();
    let lane_str = parts.next().ok_or_else(|| InterchangeError::EdlParse {
        line,
        reason: "轨道元数据缺少轨道类型".to_string(),
    })?;
    let lane = parse_lane_label(lane_str, line)?;
    let mut channel_mask = 1_u16;
    for part in parts {
        if let Some(mask_str) = part.strip_prefix("mask=") {
            channel_mask = mask_str
                .parse::<u16>()
                .map_err(|_| InterchangeError::EdlParse {
                    line,
                    reason: format!("轨道通道掩码非法: {mask_str}"),
                })?;
        }
    }
    Ok((lane, channel_mask))
}

pub fn parse_cmx3600_edl(
    text: &str,
    fps_num: u32,
    fps_den: u32,
) -> Result<InterchangeDocument, InterchangeError> {
    let nominal_fps = validate_frame_rate(fps_num, fps_den)?;
    let mut title = String::new();
    let mut drop_frame = false;
    let mut events: BTreeMap<EditEventNumber, InterchangeEditEvent> = BTreeMap::new();
    let mut foley_markers: BTreeMap<FoleyMarkerId, FoleyLayerMarker> = BTreeMap::new();
    let mut source_reels: BTreeSet<String> = BTreeSet::new();
    let mut last_event_no: Option<EditEventNumber> = None;

    for (idx, raw_line) in text.lines().enumerate() {
        let line_no = idx + 1;
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }
        if let Some(rest) = line.strip_prefix("TITLE:") {
            title = rest.trim().to_string();
            continue;
        }
        if let Some(rest) = line.strip_prefix("FCM:") {
            let mode = rest.trim().to_ascii_uppercase();
            if mode == "DROP FRAME" {
                drop_frame = true;
                continue;
            }
            if mode == "NON-DROP FRAME" {
                drop_frame = false;
                continue;
            }
            return Err(InterchangeError::EdlParse {
                line: line_no,
                reason: format!("不支持的帧计数模式: {mode}"),
            });
        }
        if let Some(rest) = line.strip_prefix('*') {
            let body = rest.trim();
            if let Some(clip) = body.strip_prefix("FROM CLIP NAME:") {
                if let Some(ev_no) = last_event_no {
                    if let Some(ev) = events.get_mut(&ev_no) {
                        ev.clip_name = clip.trim().to_string();
                    }
                }
                continue;
            }
            if let Some(comment) = body.strip_prefix("COMMENT:") {
                if let Some(ev_no) = last_event_no {
                    if let Some(ev) = events.get_mut(&ev_no) {
                        let trimmed = comment.trim();
                        if ev.comment.is_empty() {
                            ev.comment = trimmed.to_string();
                        } else if !trimmed.is_empty() {
                            ev.comment.push('\n');
                            ev.comment.push_str(trimmed);
                        }
                    }
                }
                continue;
            }
            if let Some(track_meta) = body.strip_prefix("TRACK:") {
                let (lane, mask) = parse_track_metadata(track_meta.trim(), line_no)?;
                if let Some(ev_no) = last_event_no {
                    if let Some(ev) = events.get_mut(&ev_no) {
                        ev.lane = lane;
                        ev.channel_mask = mask;
                    }
                }
                continue;
            }
            if let Some(foley_payload) = body.strip_prefix("FOLEY:") {
                let marker = parse_foley_comment(foley_payload.trim(), line_no)?;
                if !foley_markers.contains_key(&marker.marker_id)
                    && foley_markers.len() >= MAX_FOLEY_MARKERS
                {
                    return Err(InterchangeError::MarkerCapacityExceeded {
                        max: MAX_FOLEY_MARKERS,
                    });
                }
                foley_markers.insert(marker.marker_id, marker);
                continue;
            }
            continue;
        }

        let tokens: Vec<&str> = line.split_whitespace().collect();
        if tokens.len() < 8 {
            return Err(InterchangeError::EdlParse {
                line: line_no,
                reason: "事件行字段数量不足".to_string(),
            });
        }
        let parsed_event_no = tokens[0]
            .parse::<u32>()
            .map_err(|_| InterchangeError::EdlParse {
                line: line_no,
                reason: format!("事件编号非法: {}", tokens[0]),
            })?;
        let event_no = EditEventNumber(parsed_event_no);
        let reel = tokens[1].to_string();
        let (lane, channel_mask) = parse_track_token(tokens[2], line_no)?;
        let (transition, tc_tokens) = parse_transition_and_tail(&tokens[3..], line_no)?;
        if tc_tokens.len() < 4 {
            return Err(InterchangeError::EdlParse {
                line: line_no,
                reason: "事件行缺少完整的四个时间码".to_string(),
            });
        }
        let (src_in_frames, src_in_df) = parse_timecode(tc_tokens[0], nominal_fps, line_no)?;
        let (src_out_frames, src_out_df) = parse_timecode(tc_tokens[1], nominal_fps, line_no)?;
        let (rec_in_frames, rec_in_df) = parse_timecode(tc_tokens[2], nominal_fps, line_no)?;
        let (rec_out_frames, rec_out_df) = parse_timecode(tc_tokens[3], nominal_fps, line_no)?;
        if src_in_df || src_out_df || rec_in_df || rec_out_df {
            drop_frame = true;
        }
        if src_out_frames <= src_in_frames || rec_out_frames <= rec_in_frames {
            return Err(InterchangeError::InvalidEventSpan { event: event_no });
        }
        if !events.contains_key(&event_no) && events.len() >= MAX_INTERCHANGE_EVENTS {
            return Err(InterchangeError::EventCapacityExceeded {
                max: MAX_INTERCHANGE_EVENTS,
            });
        }
        source_reels.insert(reel.clone());
        let event = InterchangeEditEvent {
            event_no,
            reel,
            lane,
            channel_mask,
            transition,
            src_in_frames,
            src_out_frames,
            rec_in_frames,
            rec_out_frames,
            clip_name: String::new(),
            comment: String::new(),
        };
        events.insert(event_no, event);
        last_event_no = Some(event_no);
    }

    Ok(InterchangeDocument {
        schema_key: EDL_AAF_SCHEMA_KEY.to_string(),
        format: InterchangeFormat::Cmx3600Edl,
        title,
        drop_frame,
        fps_num,
        fps_den,
        events,
        foley_markers,
        source_reels,
    })
}

pub fn export_cmx3600_edl(doc: &InterchangeDocument) -> Result<String, InterchangeError> {
    let nominal_fps = validate_document_integrity(doc)?;
    let mut out = String::new();
    out.push_str(&format!("TITLE: {}\n", doc.title));
    if doc.drop_frame {
        out.push_str("FCM: DROP FRAME\n");
    } else {
        out.push_str("FCM: NON-DROP FRAME\n");
    }
    out.push('\n');

    for event in doc.events.values() {
        let track_tok = format_track_token(event.lane, event.channel_mask);
        let transition_tok = match event.transition {
            TransitionKind::Cut => "C".to_string(),
            TransitionKind::Dissolve { duration_frames } => format!("D    {duration_frames:03}"),
            TransitionKind::Wipe {
                code,
                duration_frames,
            } => format!("W{code:03} {duration_frames:03}"),
        };
        let src_in = format_timecode(event.src_in_frames, nominal_fps, doc.drop_frame);
        let src_out = format_timecode(event.src_out_frames, nominal_fps, doc.drop_frame);
        let rec_in = format_timecode(event.rec_in_frames, nominal_fps, doc.drop_frame);
        let rec_out = format_timecode(event.rec_out_frames, nominal_fps, doc.drop_frame);

        out.push_str(&format!(
            "{:03}  {:<8} {:<5} {:<8} {} {} {} {}\n",
            event.event_no.0, event.reel, track_tok, transition_tok, src_in, src_out, rec_in, rec_out
        ));
        if !event.clip_name.is_empty() {
            out.push_str(&format!("* FROM CLIP NAME: {}\n", event.clip_name));
        }
        out.push_str(&format!(
            "* TRACK: {} mask={}\n",
            lane_to_label(event.lane),
            event.channel_mask
        ));
        if !event.comment.is_empty() {
            for comment_line in event.comment.lines() {
                out.push_str(&format!("* COMMENT: {comment_line}\n"));
            }
        }
    }

    for marker in doc.foley_markers.values() {
        out.push_str(&format!(
            "* FOLEY: id={} rec={} dur={} layer={} ucs={} confirmed={} label={}\n",
            marker.marker_id.0,
            marker.rec_frame,
            marker.duration_frames,
            foley_layer_to_label(marker.layer),
            marker.ucs_category,
            marker.confirmed,
            marker.label
        ));
    }

    Ok(out)
}
