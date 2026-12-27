use std::collections::BTreeMap;

use unbound_daw_core::bus::{Actor, Command, Transaction};
use unbound_daw_core::id::{IdAllocator, TrackId};
use unbound_daw_core::model::{GainDb, MidiNote, MidiPitch, MidiVelocity, Pan, Project};
use unbound_daw_core::patch::{NodeKindId, NonEmptyString, PatchGraph, PatchNode};
use unbound_daw_core::timebase::{Tick, TickDuration, TickRange};
use unbound_daw_dsp::NODE_KIND_OUTPUT;

pub use crate::views::viewmodel::WorkspaceAction;
use crate::views::viewmodel::{MAX_TRACK_COLOR_INDEX, ViewModelError, check_clip_overlap};

fn get_track<'a>(
    project: &'a Project,
    track_id: &TrackId,
) -> Result<&'a unbound_daw_core::model::Track, ViewModelError> {
    project
        .tracks
        .get(track_id)
        .ok_or(ViewModelError::TrackNotFound)
}

fn make_transaction(
    alloc: &mut IdAllocator,
    actor: Actor,
    label: &str,
    commands: Vec<Command>,
) -> Result<Transaction, ViewModelError> {
    let id = alloc
        .allocate_transaction()
        .map_err(|_| ViewModelError::IdOverflow)?;
    let label = NonEmptyString::new(label).map_err(|_| ViewModelError::EmptyName)?;
    Ok(Transaction {
        id,
        actor,
        label,
        commands,
    })
}

fn build_minimal_output_patch(alloc: &mut IdAllocator) -> Result<PatchGraph, ViewModelError> {
    let out_id = alloc
        .allocate_patch_node()
        .map_err(|_| ViewModelError::IdOverflow)?;
    let kind = NodeKindId::new(NODE_KIND_OUTPUT).map_err(|_| ViewModelError::InvalidTrackParam)?;
    Ok(PatchGraph::new(PatchNode {
        id: out_id,
        kind,
        bypass: false,
        params: BTreeMap::new(),
        extra_fields: BTreeMap::new(),
    }))
}

#[derive(Default)]
struct TrackParamPatch {
    mute: Option<bool>,
    solo: Option<bool>,
    gain_db: Option<GainDb>,
    pan: Option<Pan>,
}

fn track_params_tx(
    alloc: &mut IdAllocator,
    actor: Actor,
    label: &str,
    track_id: TrackId,
    patch: TrackParamPatch,
) -> Result<Option<Transaction>, ViewModelError> {
    let cmd = Command::SetTrackParams {
        track_id,
        name: None,
        mute: patch.mute,
        solo: patch.solo,
        gain_db: patch.gain_db,
        pan: patch.pan,
    };
    make_transaction(alloc, actor, label, vec![cmd]).map(Some)
}

pub fn compile_workspace_action(
    project: &Project,
    action: &WorkspaceAction,
    actor: Actor,
) -> Result<Option<Transaction>, ViewModelError> {
    let mut alloc = project.id_allocator.clone();

    match action {
        WorkspaceAction::AddTrack { name, color_index } => {
            let track_name =
                NonEmptyString::new(name.clone()).map_err(|_| ViewModelError::EmptyName)?;
            let track_id = alloc
                .allocate_track()
                .map_err(|_| ViewModelError::IdOverflow)?;
            let gain_db = GainDb::new(0.0).map_err(|_| ViewModelError::InvalidTrackParam)?;
            let pan = Pan::new(0.0).map_err(|_| ViewModelError::InvalidTrackParam)?;
            let patch = build_minimal_output_patch(&mut alloc)?;
            let mut commands = vec![Command::AddTrack {
                track_id,
                name: track_name,
                gain_db,
                pan,
                patch,
            }];
            let clamped_color = (*color_index).min(MAX_TRACK_COLOR_INDEX);
            if clamped_color != 0 {
                commands.push(Command::SetTrackColor {
                    track_id,
                    color_index: clamped_color,
                });
            }
            make_transaction(&mut alloc, actor, "新增音轨", commands).map(Some)
        }
        WorkspaceAction::RemoveTrack { track_id } => {
            if !project.tracks.contains_key(track_id) {
                return Err(ViewModelError::TrackNotFound);
            }
            let cmd = Command::RemoveTrack {
                track_id: *track_id,
            };
            make_transaction(&mut alloc, actor, "删除音轨", vec![cmd]).map(Some)
        }
        WorkspaceAction::SetTrackColor {
            track_id,
            color_index,
        } => {
            if !project.tracks.contains_key(track_id) {
                return Err(ViewModelError::TrackNotFound);
            }
            let cmd = Command::SetTrackColor {
                track_id: *track_id,
                color_index: (*color_index).min(MAX_TRACK_COLOR_INDEX),
            };
            make_transaction(&mut alloc, actor, "修改轨色", vec![cmd]).map(Some)
        }
        WorkspaceAction::SetTrackGainDb { track_id, gain_db } => {
            if !project.tracks.contains_key(track_id) {
                return Err(ViewModelError::TrackNotFound);
            }
            let gain = GainDb::new(*gain_db).map_err(|_| ViewModelError::InvalidTrackParam)?;
            track_params_tx(
                &mut alloc,
                actor,
                "调节轨道音量",
                *track_id,
                TrackParamPatch {
                    gain_db: Some(gain),
                    ..TrackParamPatch::default()
                },
            )
        }
        WorkspaceAction::SetTrackPan { track_id, pan } => {
            if !project.tracks.contains_key(track_id) {
                return Err(ViewModelError::TrackNotFound);
            }
            let clamped = Pan::new(*pan).map_err(|_| ViewModelError::InvalidTrackParam)?;
            track_params_tx(
                &mut alloc,
                actor,
                "调节轨道声像",
                *track_id,
                TrackParamPatch {
                    pan: Some(clamped),
                    ..TrackParamPatch::default()
                },
            )
        }
        WorkspaceAction::ToggleTrackMute { track_id } => {
            let track = get_track(project, track_id)?;
            track_params_tx(
                &mut alloc,
                actor,
                "切换静音",
                *track_id,
                TrackParamPatch {
                    mute: Some(!track.mute),
                    ..TrackParamPatch::default()
                },
            )
        }
        WorkspaceAction::ToggleTrackSolo { track_id } => {
            let track = get_track(project, track_id)?;
            track_params_tx(
                &mut alloc,
                actor,
                "切换独奏",
                *track_id,
                TrackParamPatch {
                    solo: Some(!track.solo),
                    ..TrackParamPatch::default()
                },
            )
        }
        WorkspaceAction::SetTrackSendGainDb {
            track_id,
            send_id,
            gain_db,
        } => {
            let track = get_track(project, track_id)?;
            let mut send = track
                .sends
                .get(send_id)
                .cloned()
                .ok_or(ViewModelError::SendNotFound)?;
            send.gain_db = GainDb::new(*gain_db).map_err(|_| ViewModelError::InvalidTrackParam)?;
            let cmd = Command::UpsertTrackSend {
                track_id: *track_id,
                send,
            };
            make_transaction(&mut alloc, actor, "调节发送量", vec![cmd]).map(Some)
        }
        WorkspaceAction::ToggleTrackSendEnabled { track_id, send_id } => {
            let track = get_track(project, track_id)?;
            let mut send = track
                .sends
                .get(send_id)
                .cloned()
                .ok_or(ViewModelError::SendNotFound)?;
            send.enabled = !send.enabled;
            let cmd = Command::UpsertTrackSend {
                track_id: *track_id,
                send,
            };
            make_transaction(&mut alloc, actor, "切换发送开关", vec![cmd]).map(Some)
        }
        WorkspaceAction::ToggleFxNodeBypass { track_id, node_id } => {
            let track = get_track(project, track_id)?;
            let node = track
                .patch
                .nodes
                .get(node_id)
                .ok_or(ViewModelError::NodeNotFound)?;
            let cmd = Command::SetPatchNodeBypass {
                track_id: *track_id,
                node_id: *node_id,
                bypass: !node.bypass,
            };
            make_transaction(&mut alloc, actor, "切换效果旁路", vec![cmd]).map(Some)
        }
        WorkspaceAction::SetLoopRegion {
            enabled,
            start_tick,
            end_tick,
        } => {
            let range = match (start_tick, end_tick) {
                (Some(s), Some(e)) => Some(
                    TickRange::new(Tick::new(*s), Tick::new(*e))
                        .map_err(|_| ViewModelError::InvalidRange)?,
                ),
                (None, None) => None,
                _ => return Err(ViewModelError::InvalidRange),
            };
            let cmd = Command::SetLoopRegion {
                enabled: *enabled,
                range,
            };
            make_transaction(&mut alloc, actor, "设置循环区间", vec![cmd]).map(Some)
        }
        WorkspaceAction::AddMidiClip {
            track_id,
            name,
            start_tick,
            duration_ticks,
        } => {
            let track = get_track(project, track_id)?;
            if check_clip_overlap(track, None, *start_tick, *duration_ticks) {
                return Err(ViewModelError::ClipOverlap);
            }
            let clip_name =
                NonEmptyString::new(name.clone()).map_err(|_| ViewModelError::EmptyName)?;
            let duration =
                TickDuration::new(*duration_ticks).map_err(|_| ViewModelError::InvalidRange)?;
            let clip_id = alloc
                .allocate_clip()
                .map_err(|_| ViewModelError::IdOverflow)?;
            let cmd = Command::AddMidiClip {
                track_id: *track_id,
                clip_id,
                name: clip_name,
                start: Tick::new(*start_tick),
                duration,
            };
            make_transaction(&mut alloc, actor, "新建片段", vec![cmd]).map(Some)
        }
        WorkspaceAction::MoveMidiClip {
            track_id,
            clip_id,
            start_tick,
            duration_ticks,
        } => {
            let track = get_track(project, track_id)?;
            if !track.clips.contains_key(clip_id) {
                return Err(ViewModelError::ClipNotFound);
            }
            if check_clip_overlap(track, Some(*clip_id), *start_tick, *duration_ticks) {
                return Err(ViewModelError::ClipOverlap);
            }
            let duration =
                TickDuration::new(*duration_ticks).map_err(|_| ViewModelError::InvalidRange)?;
            let cmd = Command::MoveMidiClip {
                track_id: *track_id,
                clip_id: *clip_id,
                start: Tick::new(*start_tick),
                duration,
            };
            make_transaction(&mut alloc, actor, "移动片段", vec![cmd]).map(Some)
        }
        WorkspaceAction::RenameMidiClip {
            track_id,
            clip_id,
            name,
        } => {
            let track = get_track(project, track_id)?;
            if !track.clips.contains_key(clip_id) {
                return Err(ViewModelError::ClipNotFound);
            }
            let clip_name =
                NonEmptyString::new(name.clone()).map_err(|_| ViewModelError::EmptyName)?;
            let cmd = Command::RenameMidiClip {
                track_id: *track_id,
                clip_id: *clip_id,
                name: clip_name,
            };
            make_transaction(&mut alloc, actor, "重命名片段", vec![cmd]).map(Some)
        }
        WorkspaceAction::SplitMidiClip {
            track_id,
            clip_id,
            split_tick,
        } => {
            let track = get_track(project, track_id)?;
            let clip = track
                .clips
                .get(clip_id)
                .ok_or(ViewModelError::ClipNotFound)?;
            let clip_start = clip.start.get();
            let clip_end = clip_start.saturating_add(clip.duration.get());
            if *split_tick <= clip_start || *split_tick >= clip_end {
                return Err(ViewModelError::InvalidRange);
            }
            let local_split = *split_tick - clip_start;
            let right_clip_id = alloc
                .allocate_clip()
                .map_err(|_| ViewModelError::IdOverflow)?;
            let mut split_note_ids = BTreeMap::new();
            for (&note_id, note) in &clip.notes {
                let ns = note.start_offset.get();
                let ne = ns.saturating_add(note.duration.get());
                if ns < local_split && ne > local_split {
                    let right_note = alloc
                        .allocate_note()
                        .map_err(|_| ViewModelError::IdOverflow)?;
                    split_note_ids.insert(note_id, right_note);
                }
            }
            let cmd = Command::SplitMidiClip {
                track_id: *track_id,
                clip_id: *clip_id,
                split_tick: Tick::new(*split_tick),
                right_clip_id,
                split_note_ids,
            };
            make_transaction(&mut alloc, actor, "切分片段", vec![cmd]).map(Some)
        }
        WorkspaceAction::DuplicateMidiClip {
            track_id,
            source_clip_id,
            target_start_tick,
        } => {
            let track = get_track(project, track_id)?;
            let source = track
                .clips
                .get(source_clip_id)
                .ok_or(ViewModelError::ClipNotFound)?;
            if check_clip_overlap(track, None, *target_start_tick, source.duration.get()) {
                return Err(ViewModelError::ClipOverlap);
            }
            let new_clip_id = alloc
                .allocate_clip()
                .map_err(|_| ViewModelError::IdOverflow)?;
            let mut note_id_map = BTreeMap::new();
            for &note_id in source.notes.keys() {
                let cloned_id = alloc
                    .allocate_note()
                    .map_err(|_| ViewModelError::IdOverflow)?;
                note_id_map.insert(note_id, cloned_id);
            }
            let cmd = Command::DuplicateMidiClip {
                track_id: *track_id,
                source_clip_id: *source_clip_id,
                new_clip_id,
                target_start: Tick::new(*target_start_tick),
                note_id_map,
            };
            make_transaction(&mut alloc, actor, "复制片段", vec![cmd]).map(Some)
        }
        WorkspaceAction::RemoveMidiClip { track_id, clip_id } => {
            let track = get_track(project, track_id)?;
            if !track.clips.contains_key(clip_id) {
                return Err(ViewModelError::ClipNotFound);
            }
            let cmd = Command::RemoveMidiClip {
                track_id: *track_id,
                clip_id: *clip_id,
            };
            make_transaction(&mut alloc, actor, "删除片段", vec![cmd]).map(Some)
        }
        WorkspaceAction::AddMidiNote {
            track_id,
            clip_id,
            start_offset,
            duration,
            pitch,
            velocity,
        } => {
            let track = get_track(project, track_id)?;
            if !track.clips.contains_key(clip_id) {
                return Err(ViewModelError::ClipNotFound);
            }
            let note_id = alloc
                .allocate_note()
                .map_err(|_| ViewModelError::IdOverflow)?;
            let note = MidiNote {
                id: note_id,
                start_offset: Tick::new(*start_offset),
                duration: TickDuration::new(*duration).map_err(|_| ViewModelError::InvalidRange)?,
                pitch: MidiPitch::new(*pitch).map_err(|_| ViewModelError::InvalidNoteParam)?,
                velocity: MidiVelocity::new(*velocity)
                    .map_err(|_| ViewModelError::InvalidNoteParam)?,
                extra_fields: BTreeMap::new(),
            };
            let cmd = Command::AddMidiNote {
                track_id: *track_id,
                clip_id: *clip_id,
                note,
            };
            make_transaction(&mut alloc, actor, "绘制音符", vec![cmd]).map(Some)
        }
        WorkspaceAction::BatchUpdateMidiNotes {
            track_id,
            clip_id,
            updates,
        } => {
            let track = get_track(project, track_id)?;
            let clip = track
                .clips
                .get(clip_id)
                .ok_or(ViewModelError::ClipNotFound)?;
            if updates.is_empty() {
                return Ok(None);
            }
            let mut commands = Vec::with_capacity(updates.len());
            for spec in updates {
                let mut updated = clip
                    .notes
                    .get(&spec.note_id)
                    .cloned()
                    .ok_or(ViewModelError::NoteNotFound)?;
                if let Some(s) = spec.start_offset {
                    updated.start_offset = Tick::new(s);
                }
                if let Some(d) = spec.duration {
                    updated.duration =
                        TickDuration::new(d).map_err(|_| ViewModelError::InvalidRange)?;
                }
                if let Some(p) = spec.pitch {
                    updated.pitch =
                        MidiPitch::new(p).map_err(|_| ViewModelError::InvalidNoteParam)?;
                }
                if let Some(v) = spec.velocity {
                    updated.velocity =
                        MidiVelocity::new(v).map_err(|_| ViewModelError::InvalidNoteParam)?;
                }
                commands.push(Command::UpdateMidiNote {
                    track_id: *track_id,
                    clip_id: *clip_id,
                    note: updated,
                });
            }
            make_transaction(&mut alloc, actor, "编辑音符", commands).map(Some)
        }
        WorkspaceAction::RemoveMidiNotes {
            track_id,
            clip_id,
            note_ids,
        } => {
            let track = get_track(project, track_id)?;
            if !track.clips.contains_key(clip_id) {
                return Err(ViewModelError::ClipNotFound);
            }
            if note_ids.is_empty() {
                return Ok(None);
            }
            let commands = note_ids
                .iter()
                .map(|&note_id| Command::RemoveMidiNote {
                    track_id: *track_id,
                    clip_id: *clip_id,
                    note_id,
                })
                .collect();
            make_transaction(&mut alloc, actor, "删除音符", commands).map(Some)
        }
        WorkspaceAction::SelectTrack { .. }
        | WorkspaceAction::InspectFxNode { .. }
        | WorkspaceAction::SeekTick(_)
        | WorkspaceAction::SelectClip { .. }
        | WorkspaceAction::LiveNoteOn { .. }
        | WorkspaceAction::LiveNoteOff { .. }
        | WorkspaceAction::SetSynthParamFine { .. }
        | WorkspaceAction::ResetSynthParam { .. }
        | WorkspaceAction::SetBottomDrawerTab(_)
        | WorkspaceAction::ToggleBottomDrawer
        | WorkspaceAction::SetBottomDrawerHeight(_)
        | WorkspaceAction::ToggleRightInspector
        | WorkspaceAction::SetTimelineQuantize(_)
        | WorkspaceAction::SetPianoRollQuantize(_)
        | WorkspaceAction::OpenCollabDiff
        | WorkspaceAction::ToggleCollabAbPreview
        | WorkspaceAction::RollbackLastCollab
        | WorkspaceAction::ToggleDiffGhostOverlay => Ok(None),
    }
}
