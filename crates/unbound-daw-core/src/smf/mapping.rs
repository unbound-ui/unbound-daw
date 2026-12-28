use std::collections::BTreeMap;

use crate::midi_record::TrackRecordArm;
use crate::model::{
    BusTarget, GainDb, MAX_TRACK_COLOR_INDEX, MidiClip, MidiNote, MidiPitch, MidiVelocity,
    ModelError, Pan, Project, Track,
};
use crate::patch::{
    NodeKindId, NodeRegistry, NonEmptyString, ParamKey, ParamSpec, ParamValue, PatchGraph,
    PatchNode,
};
use crate::timebase::{PPQ, Tick, TickDuration, Timebase};

use super::binary::scale_tick;
use super::types::{
    ParseAccumulator, ParsedTrack, RawNote, ScaledNote, SmfError, SmfImportOptions,
    SmfImportWarning, SmfTrackSplitMode,
};

pub(crate) fn assemble_project_from_tracks(
    parsed_tracks: &[ParsedTrack],
    source_ppq: u16,
    options: &SmfImportOptions,
    registry: &dyn NodeRegistry,
    acc: &mut ParseAccumulator,
) -> Result<(Project, usize), SmfError> {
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

    let grouped = group_parsed_tracks(parsed_tracks, options);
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
            record_arm: TrackRecordArm::default(),
            patch,
            clips,
            audio_clips: BTreeMap::new(),
            freeze_state: Default::default(),
            extra_fields: BTreeMap::new(),
        };
        project.tracks.insert(track_id, track);
    }

    project.validate(registry)?;
    Ok((project, imported_note_count))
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
