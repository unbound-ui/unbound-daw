use std::collections::{BTreeMap, VecDeque};

use crate::patch::NodeRegistry;

use super::binary::{read_slice, read_u8, read_vlq, skip_bytes};
use super::mapping::assemble_project_from_tracks;
use super::tempo::{parse_set_tempo_meta, parse_time_signature_meta};
use super::types::{
    ParseAccumulator, ParsedTrack, RawNote, SmfError, SmfFormat, SmfImportOptions, SmfImportOutput,
    SmfImportReport, SmfImportWarning, UnclosedNotePolicy,
};

pub fn import_smf_bytes(
    bytes: &[u8],
    options: &SmfImportOptions,
    registry: &dyn NodeRegistry,
) -> Result<SmfImportOutput, SmfError> {
    if bytes.len() > options.max_bytes {
        return Err(SmfError::LimitExceeded {
            kind: "max_bytes",
            limit: options.max_bytes,
        });
    }
    if bytes.len() < 4 {
        return Err(SmfError::UnexpectedEof);
    }
    if &bytes[0..4] != b"MThd" {
        return Err(SmfError::InvalidHeader);
    }
    if bytes.len() < 8 {
        return Err(SmfError::UnexpectedEof);
    }
    let header_len = u32::from_be_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]) as usize;
    if header_len < 6 {
        return Err(SmfError::InvalidHeader);
    }
    let header_end = 8usize.checked_add(header_len).ok_or(SmfError::Overflow)?;
    if header_end > bytes.len() {
        return Err(SmfError::UnexpectedEof);
    }

    let raw_format = u16::from_be_bytes([bytes[8], bytes[9]]);
    let format = match raw_format {
        0 => SmfFormat::Format0,
        1 => SmfFormat::Format1,
        other => return Err(SmfError::UnsupportedFormat(other)),
    };
    let ntrks = u16::from_be_bytes([bytes[10], bytes[11]]) as usize;
    if ntrks == 0 {
        return Err(SmfError::ZeroTracks);
    }
    if ntrks > options.max_tracks {
        return Err(SmfError::LimitExceeded {
            kind: "max_tracks",
            limit: options.max_tracks,
        });
    }
    let raw_division = u16::from_be_bytes([bytes[12], bytes[13]]);
    if raw_division & 0x8000 != 0 {
        return Err(SmfError::UnsupportedSmpteDivision(raw_division));
    }
    if raw_division == 0 {
        return Err(SmfError::InvalidDivision);
    }
    let source_ppq = raw_division;

    let mut pos = header_end;
    let mut parsed_tracks = Vec::with_capacity(ntrks);
    let mut acc = ParseAccumulator {
        tempo_events: Vec::new(),
        time_sig_events: Vec::new(),
        tempo_event_count: 0,
        ignored_event_count: 0,
        unclosed_notes_fixed: 0,
        warnings: Vec::new(),
    };

    while parsed_tracks.len() < ntrks {
        if pos + 8 > bytes.len() {
            return Err(SmfError::UnexpectedEof);
        }
        let chunk_id = [bytes[pos], bytes[pos + 1], bytes[pos + 2], bytes[pos + 3]];
        let chunk_len = u32::from_be_bytes([
            bytes[pos + 4],
            bytes[pos + 5],
            bytes[pos + 6],
            bytes[pos + 7],
        ]);
        pos += 8;
        let chunk_end = pos
            .checked_add(chunk_len as usize)
            .ok_or(SmfError::Overflow)?;
        if chunk_end > bytes.len() {
            return Err(SmfError::UnexpectedEof);
        }
        let chunk_data = &bytes[pos..chunk_end];
        pos = chunk_end;

        if &chunk_id != b"MTrk" {
            if !chunk_id.iter().all(|b| b.is_ascii_graphic()) {
                return Err(SmfError::InvalidTrackHeader {
                    track_index: parsed_tracks.len(),
                });
            }
            acc.warnings.push(SmfImportWarning::UnknownChunkSkipped {
                chunk_id,
                byte_len: chunk_len,
            });
            continue;
        }

        let track_index = parsed_tracks.len();
        let track = parse_track(chunk_data, track_index, options, &mut acc)?;
        parsed_tracks.push(track);
    }

    let (project, imported_note_count) =
        assemble_project_from_tracks(&parsed_tracks, source_ppq, options, registry, &mut acc)?;

    let report = SmfImportReport {
        format,
        source_ppq,
        source_track_count: ntrks,
        imported_track_count: project.tracks.len(),
        imported_note_count,
        tempo_event_count: acc.tempo_event_count,
        ignored_event_count: acc.ignored_event_count,
        unclosed_notes_fixed: acc.unclosed_notes_fixed,
        warnings: acc.warnings,
    };

    Ok(SmfImportOutput { project, report })
}

fn parse_track(
    data: &[u8],
    track_index: usize,
    options: &SmfImportOptions,
    acc: &mut ParseAccumulator,
) -> Result<ParsedTrack, SmfError> {
    let mut pos = 0_usize;
    let mut abs_tick = 0_u64;
    let mut running_status: Option<u8> = None;
    let mut event_count = 0_usize;
    let mut saw_eot = false;
    let mut track_name: Option<String> = None;
    let mut active_notes: BTreeMap<(u8, u8), VecDeque<(u64, u8)>> = BTreeMap::new();
    let mut notes = Vec::new();

    while pos < data.len() {
        event_count += 1;
        if event_count > options.max_events_per_track {
            return Err(SmfError::LimitExceeded {
                kind: "max_events_per_track",
                limit: options.max_events_per_track,
            });
        }
        let delta = read_vlq(data, &mut pos)?;
        abs_tick = abs_tick
            .checked_add(u64::from(delta))
            .ok_or(SmfError::Overflow)?;

        let byte = read_u8(data, &mut pos)?;
        let status = if byte >= 0x80 {
            if byte <= 0xEF {
                running_status = Some(byte);
                byte
            } else if byte == 0xFF || byte == 0xF0 || byte == 0xF7 {
                running_status = None;
                byte
            } else if byte >= 0xF8 {
                acc.ignored_event_count += 1;
                continue;
            } else {
                running_status = None;
                let skip = match byte {
                    0xF1 | 0xF3 => 1,
                    0xF2 => 2,
                    _ => 0,
                };
                skip_bytes(data, &mut pos, skip)?;
                acc.ignored_event_count += 1;
                continue;
            }
        } else {
            pos -= 1;
            running_status.ok_or(SmfError::MissingRunningStatus)?
        };

        if status == 0xFF {
            let meta_type = read_u8(data, &mut pos)?;
            let meta_len = read_vlq(data, &mut pos)? as usize;
            let meta_data = read_slice(data, &mut pos, meta_len)?;
            match meta_type {
                0x2F => {
                    if meta_len != 0 {
                        return Err(SmfError::InvalidMetaEvent {
                            meta_type,
                            message: "EndOfTrack length must be 0".to_owned(),
                        });
                    }
                    saw_eot = true;
                    break;
                }
                0x51 => {
                    parse_set_tempo_meta(meta_type, meta_data, abs_tick, track_index, acc)?;
                }
                0x58 => {
                    parse_time_signature_meta(meta_type, meta_data, abs_tick, track_index, acc)?;
                }
                0x03 => {
                    let decoded = String::from_utf8_lossy(meta_data);
                    let trimmed = decoded.trim();
                    if !trimmed.is_empty() && track_name.is_none() {
                        track_name = Some(trimmed.to_owned());
                    }
                }
                _ => {
                    acc.ignored_event_count += 1;
                }
            }
        } else if status == 0xF0 || status == 0xF7 {
            let sysex_len = read_vlq(data, &mut pos)? as usize;
            skip_bytes(data, &mut pos, sysex_len)?;
            acc.ignored_event_count += 1;
        } else {
            let kind = status & 0xF0;
            let channel = status & 0x0F;
            match kind {
                0x80 => {
                    let pitch = read_u8(data, &mut pos)?;
                    let _vel = read_u8(data, &mut pos)?;
                    close_note(
                        &mut active_notes,
                        &mut notes,
                        track_index,
                        channel,
                        pitch,
                        abs_tick,
                    );
                }
                0x90 => {
                    let pitch = read_u8(data, &mut pos)?;
                    let velocity = read_u8(data, &mut pos)?;
                    if velocity == 0 {
                        close_note(
                            &mut active_notes,
                            &mut notes,
                            track_index,
                            channel,
                            pitch,
                            abs_tick,
                        );
                    } else {
                        active_notes
                            .entry((channel, pitch))
                            .or_default()
                            .push_back((abs_tick, velocity));
                    }
                }
                0xA0 | 0xB0 | 0xE0 => {
                    skip_bytes(data, &mut pos, 2)?;
                    acc.ignored_event_count += 1;
                }
                0xC0 | 0xD0 => {
                    skip_bytes(data, &mut pos, 1)?;
                    acc.ignored_event_count += 1;
                }
                _ => {
                    acc.ignored_event_count += 1;
                }
            }
        }
    }

    if !saw_eot {
        acc.warnings
            .push(SmfImportWarning::MissingEndOfTrack { track_index });
    }

    for ((channel, pitch), queue) in active_notes {
        for (start_src_tick, velocity) in queue {
            acc.unclosed_notes_fixed += 1;
            if options.unclosed_note_policy == UnclosedNotePolicy::TrimToTrackEnd {
                notes.push(RawNote {
                    track_index,
                    channel,
                    start_src_tick,
                    end_src_tick: abs_tick,
                    pitch,
                    velocity,
                });
            }
        }
    }

    Ok(ParsedTrack {
        name: track_name,
        notes,
    })
}

fn close_note(
    active_notes: &mut BTreeMap<(u8, u8), VecDeque<(u64, u8)>>,
    notes: &mut Vec<RawNote>,
    track_index: usize,
    channel: u8,
    pitch: u8,
    end_src_tick: u64,
) {
    if let Some(queue) = active_notes.get_mut(&(channel, pitch))
        && let Some((start_src_tick, velocity)) = queue.pop_front()
    {
        notes.push(RawNote {
            track_index,
            channel,
            start_src_tick,
            end_src_tick,
            pitch,
            velocity,
        });
    }
}
