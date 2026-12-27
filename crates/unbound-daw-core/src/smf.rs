use std::collections::{BTreeMap, VecDeque};

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::model::{
    BusTarget, GainDb, MAX_TRACK_COLOR_INDEX, MidiClip, MidiNote, MidiPitch, MidiVelocity,
    ModelError, Pan, Project, Track,
};
use crate::patch::{
    NodeKindId, NodeRegistry, NonEmptyString, ParamKey, ParamSpec, ParamValue, PatchGraph,
    PatchNode,
};
use crate::timebase::{
    BeatUnit, BpmMilli, MAX_BPM_MILLI, MIN_BPM_MILLI, PPQ, RoundingMode, Tick, TickDuration,
    TimeSignature, Timebase, TimebaseError,
};

pub const DEFAULT_SMF_MAX_BYTES: usize = 16 * 1024 * 1024;
pub const DEFAULT_SMF_MAX_TRACKS: usize = 128;
pub const DEFAULT_SMF_MAX_EVENTS_PER_TRACK: usize = 500_000;

const MICROS_PER_MINUTE_MILLI_BPM: u128 = 60_000_000_000;
const MAX_VLQ_VALUE: u32 = 0x0FFF_FFFF;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SmfFormat {
    Format0,
    #[default]
    Format1,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SmfTrackSplitMode {
    #[default]
    BySmfTrack,
    ByMidiChannel,
    SingleTrack,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UnclosedNotePolicy {
    #[default]
    TrimToTrackEnd,
    DropNote,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SmfImportOptions {
    pub project_name: String,
    pub track_split_mode: SmfTrackSplitMode,
    pub unclosed_note_policy: UnclosedNotePolicy,
    pub rounding_mode: RoundingMode,
    pub default_bpm_milli: BpmMilli,
    pub default_time_signature: TimeSignature,
    pub default_instrument_kind: NodeKindId,
    pub max_bytes: usize,
    pub max_tracks: usize,
    pub max_events_per_track: usize,
}

impl Default for SmfImportOptions {
    fn default() -> Self {
        Self {
            project_name: "Imported MIDI".to_owned(),
            track_split_mode: SmfTrackSplitMode::BySmfTrack,
            unclosed_note_policy: UnclosedNotePolicy::TrimToTrackEnd,
            rounding_mode: RoundingMode::Nearest,
            default_bpm_milli: BpmMilli::new(120_000).expect("120 BPM is within valid range"),
            default_time_signature: TimeSignature::new(4, BeatUnit::Quarter)
                .expect("4/4 is a valid time signature"),
            default_instrument_kind: NodeKindId::new("synth.poly")
                .expect("default instrument kind is non-empty"),
            max_bytes: DEFAULT_SMF_MAX_BYTES,
            max_tracks: DEFAULT_SMF_MAX_TRACKS,
            max_events_per_track: DEFAULT_SMF_MAX_EVENTS_PER_TRACK,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SmfImportWarning {
    ClampedTempoBpm {
        raw_bpm_milli: u64,
        clamped_bpm_milli: u32,
    },
    UnsupportedTimeSignatureDenominator {
        numerator: u8,
        denominator_power: u8,
    },
    MissingEndOfTrack {
        track_index: usize,
    },
    ZeroDurationNoteClamped {
        track_index: usize,
        start_tick: u64,
        pitch: u8,
    },
    UnknownChunkSkipped {
        chunk_id: [u8; 4],
        byte_len: u32,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct SmfImportReport {
    pub format: SmfFormat,
    pub source_ppq: u16,
    pub source_track_count: usize,
    pub imported_track_count: usize,
    pub imported_note_count: usize,
    pub tempo_event_count: usize,
    pub ignored_event_count: usize,
    pub unclosed_notes_fixed: usize,
    pub warnings: Vec<SmfImportWarning>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SmfImportOutput {
    pub project: Project,
    pub report: SmfImportReport,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SmfExportOptions {
    pub format: SmfFormat,
    pub ppq: u16,
    pub include_empty_tracks: bool,
    pub rounding_mode: RoundingMode,
}

impl Default for SmfExportOptions {
    fn default() -> Self {
        Self {
            format: SmfFormat::Format1,
            ppq: PPQ as u16,
            include_empty_tracks: false,
            rounding_mode: RoundingMode::Nearest,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum SmfError {
    #[error("invalid SMF header")]
    InvalidHeader,
    #[error("unsupported SMF format: {0}")]
    UnsupportedFormat(u16),
    #[error("SMF file contains zero tracks")]
    ZeroTracks,
    #[error("invalid SMF time division")]
    InvalidDivision,
    #[error("unsupported SMPTE time division: 0x{0:04X}")]
    UnsupportedSmpteDivision(u16),
    #[error("invalid SMF track chunk header at track {track_index}")]
    InvalidTrackHeader { track_index: usize },
    #[error("unexpected end of SMF data")]
    UnexpectedEof,
    #[error("invalid variable-length quantity")]
    InvalidVlq,
    #[error("missing running status before data byte")]
    MissingRunningStatus,
    #[error("invalid meta event 0x{meta_type:02X}: {message}")]
    InvalidMetaEvent { meta_type: u8, message: String },
    #[error("SMF tempo microseconds per quarter note must be non-zero")]
    ZeroTempo,
    #[error("SMF limit exceeded for {kind}: limit is {limit}")]
    LimitExceeded { kind: &'static str, limit: usize },
    #[error("SMF tick arithmetic overflow")]
    Overflow,
    #[error("invalid export PPQ {0}; expected 1..=32767")]
    InvalidExportPpq(u16),
    #[error(transparent)]
    Model(#[from] ModelError),
    #[error(transparent)]
    Timebase(#[from] TimebaseError),
    #[error("SMF operation is not yet implemented")]
    NotImplemented,
}

#[derive(Debug, Clone)]
struct RawNote {
    track_index: usize,
    channel: u8,
    start_src_tick: u64,
    end_src_tick: u64,
    pitch: u8,
    velocity: u8,
}

struct ParsedTrack {
    name: Option<String>,
    notes: Vec<RawNote>,
}

struct ParseAccumulator {
    tempo_events: Vec<(u64, usize, BpmMilli)>,
    time_sig_events: Vec<(u64, usize, TimeSignature)>,
    tempo_event_count: usize,
    ignored_event_count: usize,
    unclosed_notes_fixed: usize,
    warnings: Vec<SmfImportWarning>,
}

struct ScaledNote {
    start_tick: u64,
    duration: TickDuration,
    pitch: u8,
    velocity: u8,
}

type ExportNoteEvent = (u64, u8, u8, u8, u8);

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

    let bpm_milli = acc
        .tempo_events
        .iter()
        .min_by_key(|(tick, idx, _)| (*tick, *idx))
        .map(|(_, _, bpm)| *bpm)
        .unwrap_or(options.default_bpm_milli);
    let time_signature = acc
        .time_sig_events
        .iter()
        .min_by_key(|(tick, idx, _)| (*tick, *idx))
        .map(|(_, _, ts)| *ts)
        .unwrap_or(options.default_time_signature);

    let project_name = NonEmptyString::new(options.project_name.clone())
        .or_else(|_| NonEmptyString::new("Imported MIDI"))
        .map_err(ModelError::from)?;
    let mut project = Project::new(project_name, Timebase::new(bpm_milli, time_signature));

    let grouped = group_parsed_tracks(&parsed_tracks, options);
    let default_params = default_params_for_kind(&options.default_instrument_kind, registry);
    let mut imported_note_count = 0_usize;

    for (ord, (group_name, raw_notes)) in grouped.into_iter().enumerate() {
        let mut scaled = Vec::with_capacity(raw_notes.len());
        let mut min_start = u64::MAX;
        let mut max_end = 0_u64;

        for raw in raw_notes {
            let start_dst = scale_tick(raw.start_src_tick, source_ppq, PPQ, options.rounding_mode)?;
            let end_dst = scale_tick(raw.end_src_tick, source_ppq, PPQ, options.rounding_mode)?;
            let duration = if end_dst <= start_dst {
                acc.warnings
                    .push(SmfImportWarning::ZeroDurationNoteClamped {
                        track_index: raw.track_index,
                        start_tick: start_dst,
                        pitch: raw.pitch,
                    });
                TickDuration::new(1)?
            } else {
                TickDuration::new(end_dst - start_dst)?
            };
            let note_end = start_dst
                .checked_add(duration.get())
                .ok_or(SmfError::Overflow)?;
            min_start = min_start.min(start_dst);
            max_end = max_end.max(note_end);
            scaled.push(ScaledNote {
                start_tick: start_dst,
                duration,
                pitch: raw.pitch,
                velocity: raw.velocity,
            });
        }

        if scaled.is_empty() {
            continue;
        }

        let track_id = project
            .id_allocator
            .allocate_track()
            .map_err(|_| SmfError::Overflow)?;
        let node_id = project
            .id_allocator
            .allocate_patch_node()
            .map_err(|_| SmfError::Overflow)?;
        let clip_id = project
            .id_allocator
            .allocate_clip()
            .map_err(|_| SmfError::Overflow)?;

        let mut notes = BTreeMap::new();
        for note in scaled {
            let note_id = project
                .id_allocator
                .allocate_note()
                .map_err(|_| SmfError::Overflow)?;
            let midi_note = MidiNote {
                id: note_id,
                start_offset: Tick::new(note.start_tick - min_start),
                duration: note.duration,
                pitch: MidiPitch::new(note.pitch)?,
                velocity: MidiVelocity::new(note.velocity)?,
                extra_fields: BTreeMap::new(),
            };
            notes.insert(note_id, midi_note);
            imported_note_count += 1;
        }

        let track_name = NonEmptyString::new(group_name)
            .or_else(|_| NonEmptyString::new(format!("Track {}", ord + 1)))
            .map_err(ModelError::from)?;
        let clip = MidiClip {
            id: clip_id,
            name: track_name.clone(),
            start: Tick::new(min_start),
            duration: TickDuration::new(max_end - min_start)?,
            notes,
            extra_fields: BTreeMap::new(),
        };
        let mut clips = BTreeMap::new();
        clips.insert(clip_id, clip);

        let patch = PatchGraph::new(PatchNode {
            id: node_id,
            kind: options.default_instrument_kind.clone(),
            bypass: false,
            params: default_params.clone(),
            extra_fields: BTreeMap::new(),
        });
        let color_index = (ord % (MAX_TRACK_COLOR_INDEX as usize + 1)) as u8;
        let track = Track {
            id: track_id,
            name: track_name,
            mute: false,
            solo: false,
            gain_db: GainDb::new(0.0)?,
            pan: Pan::new(0.0)?,
            color_index,
            output_target: BusTarget::Master,
            sends: BTreeMap::new(),
            record_arm: crate::midi_record::TrackRecordArm::default(),
            patch,
            clips,
            audio_clips: BTreeMap::new(),
            extra_fields: BTreeMap::new(),
        };
        project.tracks.insert(track_id, track);
    }

    project.validate(registry)?;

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

pub fn export_smf_bytes(
    project: &Project,
    options: &SmfExportOptions,
) -> Result<Vec<u8>, SmfError> {
    if options.ppq == 0 || options.ppq > 0x7FFF {
        return Err(SmfError::InvalidExportPpq(options.ppq));
    }

    let us_per_quarter = div_rounded_u128(
        MICROS_PER_MINUTE_MILLI_BPM,
        u128::from(project.timebase.bpm_milli().get()),
        RoundingMode::Nearest,
    )?
    .clamp(1, 0x00FF_FFFF) as u32;

    let ts = project.timebase.time_signature();
    let dd: u8 = match ts.beat_unit() {
        BeatUnit::Whole => 0,
        BeatUnit::Half => 1,
        BeatUnit::Quarter => 2,
        BeatUnit::Eighth => 3,
        BeatUnit::Sixteenth => 4,
    };

    let mut exported_tracks: Vec<(String, Vec<ExportNoteEvent>)> = Vec::new();
    for (idx, track) in project.tracks.values().enumerate() {
        let channel = (idx % 16) as u8;
        let mut events: Vec<ExportNoteEvent> = Vec::new();
        for clip in track.clips.values() {
            for note in clip.notes.values() {
                let start_src = clip
                    .start
                    .get()
                    .checked_add(note.start_offset.get())
                    .ok_or(SmfError::Overflow)?;
                let end_src = start_src
                    .checked_add(note.duration.get())
                    .ok_or(SmfError::Overflow)?;
                let start_dst = scale_tick(
                    start_src,
                    PPQ as u16,
                    u64::from(options.ppq),
                    options.rounding_mode,
                )?;
                let raw_end_dst = scale_tick(
                    end_src,
                    PPQ as u16,
                    u64::from(options.ppq),
                    options.rounding_mode,
                )?;
                let end_dst = if raw_end_dst <= start_dst {
                    start_dst.checked_add(1).ok_or(SmfError::Overflow)?
                } else {
                    raw_end_dst
                };
                events.push((start_dst, 1, channel, note.pitch.get(), note.velocity.get()));
                events.push((end_dst, 0, channel, note.pitch.get(), 0));
            }
        }
        if events.is_empty() && !options.include_empty_tracks {
            continue;
        }
        exported_tracks.push((track.name.as_str().to_owned(), events));
    }

    let mut mtrks: Vec<Vec<u8>> = Vec::new();
    match options.format {
        SmfFormat::Format0 => {
            let mut trk = Vec::new();
            write_meta_track_name(&mut trk, project.name.as_str())?;
            write_meta_tempo(&mut trk, us_per_quarter)?;
            write_meta_time_sig(&mut trk, ts.numerator(), dd)?;
            let mut merged: Vec<ExportNoteEvent> = exported_tracks
                .into_iter()
                .flat_map(|(_, evs)| evs)
                .collect();
            merged.sort_by_key(|&(tick, prio, ch, pitch, vel)| (tick, prio, ch, pitch, vel));
            write_note_events(&mut trk, &merged)?;
            write_meta_eot(&mut trk);
            mtrks.push(trk);
        }
        SmfFormat::Format1 => {
            let mut conductor = Vec::new();
            write_meta_track_name(&mut conductor, project.name.as_str())?;
            write_meta_tempo(&mut conductor, us_per_quarter)?;
            write_meta_time_sig(&mut conductor, ts.numerator(), dd)?;
            write_meta_eot(&mut conductor);
            mtrks.push(conductor);

            for (name, mut events) in exported_tracks {
                let mut trk = Vec::new();
                write_meta_track_name(&mut trk, &name)?;
                events.sort_by_key(|&(tick, prio, ch, pitch, vel)| (tick, prio, ch, pitch, vel));
                write_note_events(&mut trk, &events)?;
                write_meta_eot(&mut trk);
                mtrks.push(trk);
            }
        }
    }

    let ntrks = u16::try_from(mtrks.len()).map_err(|_| SmfError::Overflow)?;
    let format_code: u16 = match options.format {
        SmfFormat::Format0 => 0,
        SmfFormat::Format1 => 1,
    };

    let mut out = Vec::new();
    out.extend_from_slice(b"MThd");
    out.extend_from_slice(&6u32.to_be_bytes());
    out.extend_from_slice(&format_code.to_be_bytes());
    out.extend_from_slice(&ntrks.to_be_bytes());
    out.extend_from_slice(&options.ppq.to_be_bytes());

    for trk in mtrks {
        let len = u32::try_from(trk.len()).map_err(|_| SmfError::Overflow)?;
        out.extend_from_slice(b"MTrk");
        out.extend_from_slice(&len.to_be_bytes());
        out.extend_from_slice(&trk);
    }

    Ok(out)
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
                    if meta_len != 3 {
                        return Err(SmfError::InvalidMetaEvent {
                            meta_type,
                            message: "SetTempo length must be 3".to_owned(),
                        });
                    }
                    let us = (u32::from(meta_data[0]) << 16)
                        | (u32::from(meta_data[1]) << 8)
                        | u32::from(meta_data[2]);
                    if us == 0 {
                        return Err(SmfError::ZeroTempo);
                    }
                    acc.tempo_event_count += 1;
                    let raw_bpm = div_rounded_u128(
                        MICROS_PER_MINUTE_MILLI_BPM,
                        u128::from(us),
                        RoundingMode::Nearest,
                    )?;
                    let clamped =
                        raw_bpm.clamp(u64::from(MIN_BPM_MILLI), u64::from(MAX_BPM_MILLI)) as u32;
                    if raw_bpm != u64::from(clamped) {
                        acc.warnings.push(SmfImportWarning::ClampedTempoBpm {
                            raw_bpm_milli: raw_bpm,
                            clamped_bpm_milli: clamped,
                        });
                    }
                    acc.tempo_events
                        .push((abs_tick, track_index, BpmMilli::new(clamped)?));
                }
                0x58 => {
                    if meta_len != 4 {
                        return Err(SmfError::InvalidMetaEvent {
                            meta_type,
                            message: "TimeSignature length must be 4".to_owned(),
                        });
                    }
                    let numerator = meta_data[0];
                    let dd = meta_data[1];
                    if numerator == 0 {
                        return Err(SmfError::InvalidMetaEvent {
                            meta_type,
                            message: "TimeSignature numerator must be non-zero".to_owned(),
                        });
                    }
                    let beat_unit = match dd {
                        0 => Some(BeatUnit::Whole),
                        1 => Some(BeatUnit::Half),
                        2 => Some(BeatUnit::Quarter),
                        3 => Some(BeatUnit::Eighth),
                        4 => Some(BeatUnit::Sixteenth),
                        _ => None,
                    };
                    if let Some(unit) = beat_unit {
                        acc.time_sig_events.push((
                            abs_tick,
                            track_index,
                            TimeSignature::new(numerator, unit)?,
                        ));
                    } else {
                        acc.warnings
                            .push(SmfImportWarning::UnsupportedTimeSignatureDenominator {
                                numerator,
                                denominator_power: dd,
                            });
                    }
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

fn group_parsed_tracks(
    parsed_tracks: &[ParsedTrack],
    options: &SmfImportOptions,
) -> Vec<(String, Vec<RawNote>)> {
    match options.track_split_mode {
        SmfTrackSplitMode::BySmfTrack => parsed_tracks
            .iter()
            .enumerate()
            .filter(|(_, trk)| !trk.notes.is_empty())
            .map(|(idx, trk)| {
                let name = trk
                    .name
                    .clone()
                    .unwrap_or_else(|| format!("Track {}", idx + 1));
                (name, trk.notes.clone())
            })
            .collect(),
        SmfTrackSplitMode::ByMidiChannel => {
            let mut by_channel: BTreeMap<u8, Vec<RawNote>> = BTreeMap::new();
            for trk in parsed_tracks {
                for note in &trk.notes {
                    by_channel
                        .entry(note.channel)
                        .or_default()
                        .push(note.clone());
                }
            }
            by_channel
                .into_iter()
                .map(|(ch, notes)| (format!("MIDI Ch {}", ch + 1), notes))
                .collect()
        }
        SmfTrackSplitMode::SingleTrack => {
            let all_notes: Vec<RawNote> = parsed_tracks
                .iter()
                .flat_map(|trk| trk.notes.iter().cloned())
                .collect();
            if all_notes.is_empty() {
                Vec::new()
            } else {
                let name = parsed_tracks
                    .iter()
                    .find_map(|trk| trk.name.clone())
                    .unwrap_or_else(|| options.project_name.clone());
                vec![(name, all_notes)]
            }
        }
    }
}

fn default_params_for_kind(
    kind: &NodeKindId,
    registry: &dyn NodeRegistry,
) -> BTreeMap<ParamKey, ParamValue> {
    let mut params = BTreeMap::new();
    if let Some(spec) = registry.lookup(kind) {
        for (key, param_spec) in &spec.params {
            if !param_spec.is_required() {
                continue;
            }
            let value = match param_spec {
                ParamSpec::Float { min, .. } => ParamValue::Float(*min),
                ParamSpec::Int { min, .. } => ParamValue::Int(*min),
                ParamSpec::Bool { .. } => ParamValue::Bool(false),
                ParamSpec::Enum { variants, .. } => match variants.first() {
                    Some(first) => ParamValue::Enum(first.clone()),
                    None => continue,
                },
            };
            params.insert(key.clone(), value);
        }
    }
    params
}

fn scale_tick(
    src_tick: u64,
    src_ppq: u16,
    dst_ppq: u64,
    rounding: RoundingMode,
) -> Result<u64, SmfError> {
    if u64::from(src_ppq) == dst_ppq {
        return Ok(src_tick);
    }
    let numerator = u128::from(src_tick)
        .checked_mul(u128::from(dst_ppq))
        .ok_or(SmfError::Overflow)?;
    div_rounded_u128(numerator, u128::from(src_ppq), rounding)
}

fn div_rounded_u128(
    numerator: u128,
    denominator: u128,
    rounding: RoundingMode,
) -> Result<u64, SmfError> {
    let quotient = numerator / denominator;
    let remainder = numerator % denominator;
    let rounded = match rounding {
        RoundingMode::Floor => quotient,
        RoundingMode::Ceil => {
            if remainder == 0 {
                quotient
            } else {
                quotient.checked_add(1).ok_or(SmfError::Overflow)?
            }
        }
        RoundingMode::Nearest => {
            if remainder >= denominator - remainder {
                quotient.checked_add(1).ok_or(SmfError::Overflow)?
            } else {
                quotient
            }
        }
    };
    u64::try_from(rounded).map_err(|_| SmfError::Overflow)
}

fn read_u8(data: &[u8], pos: &mut usize) -> Result<u8, SmfError> {
    let byte = *data.get(*pos).ok_or(SmfError::UnexpectedEof)?;
    *pos += 1;
    Ok(byte)
}

fn read_slice<'a>(data: &'a [u8], pos: &mut usize, len: usize) -> Result<&'a [u8], SmfError> {
    let end = pos.checked_add(len).ok_or(SmfError::Overflow)?;
    if end > data.len() {
        return Err(SmfError::UnexpectedEof);
    }
    let slice = &data[*pos..end];
    *pos = end;
    Ok(slice)
}

fn skip_bytes(data: &[u8], pos: &mut usize, len: usize) -> Result<(), SmfError> {
    let _ = read_slice(data, pos, len)?;
    Ok(())
}

fn read_vlq(data: &[u8], pos: &mut usize) -> Result<u32, SmfError> {
    let mut value = 0_u32;
    for _ in 0..4 {
        let byte = *data.get(*pos).ok_or(SmfError::InvalidVlq)?;
        *pos += 1;
        value = (value << 7) | u32::from(byte & 0x7F);
        if byte & 0x80 == 0 {
            return Ok(value);
        }
    }
    Err(SmfError::InvalidVlq)
}

fn write_vlq(out: &mut Vec<u8>, value: u32) -> Result<(), SmfError> {
    if value > MAX_VLQ_VALUE {
        return Err(SmfError::Overflow);
    }
    let mut buf = [0_u8; 4];
    let mut count = 1_usize;
    buf[0] = (value & 0x7F) as u8;
    let mut rem = value >> 7;
    while rem > 0 {
        buf[count] = ((rem & 0x7F) as u8) | 0x80;
        count += 1;
        rem >>= 7;
    }
    for i in (0..count).rev() {
        out.push(buf[i]);
    }
    Ok(())
}

fn write_meta_track_name(trk: &mut Vec<u8>, name: &str) -> Result<(), SmfError> {
    let name_bytes = name.as_bytes();
    let len = u32::try_from(name_bytes.len()).map_err(|_| SmfError::Overflow)?;
    trk.push(0x00);
    trk.push(0xFF);
    trk.push(0x03);
    write_vlq(trk, len)?;
    trk.extend_from_slice(name_bytes);
    Ok(())
}

fn write_meta_tempo(trk: &mut Vec<u8>, us_per_quarter: u32) -> Result<(), SmfError> {
    trk.extend_from_slice(&[
        0x00,
        0xFF,
        0x51,
        0x03,
        ((us_per_quarter >> 16) & 0xFF) as u8,
        ((us_per_quarter >> 8) & 0xFF) as u8,
        (us_per_quarter & 0xFF) as u8,
    ]);
    Ok(())
}

fn write_meta_time_sig(trk: &mut Vec<u8>, numerator: u8, dd: u8) -> Result<(), SmfError> {
    trk.extend_from_slice(&[0x00, 0xFF, 0x58, 0x04, numerator, dd, 24, 8]);
    Ok(())
}

fn write_meta_eot(trk: &mut Vec<u8>) {
    trk.extend_from_slice(&[0x00, 0xFF, 0x2F, 0x00]);
}

fn write_note_events(trk: &mut Vec<u8>, events: &[ExportNoteEvent]) -> Result<(), SmfError> {
    let mut prev_tick = 0_u64;
    for &(tick, prio, channel, pitch, velocity) in events {
        let delta = tick.checked_sub(prev_tick).ok_or(SmfError::Overflow)?;
        let delta_u32 = u32::try_from(delta).map_err(|_| SmfError::Overflow)?;
        write_vlq(trk, delta_u32)?;
        let status = if prio == 1 {
            0x90 | (channel & 0x0F)
        } else {
            0x80 | (channel & 0x0F)
        };
        trk.push(status);
        trk.push(pitch & 0x7F);
        trk.push(velocity & 0x7F);
        prev_tick = tick;
    }
    Ok(())
}
