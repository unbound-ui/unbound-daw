use std::collections::BTreeMap;

use unbound_daw_core::bus::{Actor, Command, Transaction};
use unbound_daw_core::id::IdAllocator;
use unbound_daw_core::model::{MidiNote, MidiPitch, MidiVelocity, Project};
use unbound_daw_core::patch::NonEmptyString;
use unbound_daw_core::timebase::{Tick, TickDuration, TickRange};

use crate::views::viewmodel::actions::{get_track, make_transaction};
use crate::views::viewmodel::{ViewModelError, WorkspaceAction, check_clip_overlap};

pub(super) fn compile_clips_notes_action(
    project: &Project,
    alloc: &mut IdAllocator,
    action: &WorkspaceAction,
    actor: Actor,
) -> Option<Result<Option<Transaction>, ViewModelError>> {
    match action {
        WorkspaceAction::SetLoopRegion {
            enabled,
            start_tick,
            end_tick,
        } => Some((|| {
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
            make_transaction(alloc, actor, "设置循环区间", vec![cmd]).map(Some)
        })()),
        WorkspaceAction::AddMidiClip {
            track_id,
            name,
            start_tick,
            duration_ticks,
        } => Some((|| {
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
            make_transaction(alloc, actor, "新建片段", vec![cmd]).map(Some)
        })()),
        WorkspaceAction::MoveMidiClip {
            track_id,
            clip_id,
            start_tick,
            duration_ticks,
        } => Some((|| {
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
            make_transaction(alloc, actor, "移动片段", vec![cmd]).map(Some)
        })()),
        WorkspaceAction::RenameMidiClip {
            track_id,
            clip_id,
            name,
        } => Some((|| {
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
            make_transaction(alloc, actor, "重命名片段", vec![cmd]).map(Some)
        })()),
        WorkspaceAction::SplitMidiClip {
            track_id,
            clip_id,
            split_tick,
        } => Some((|| {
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
            make_transaction(alloc, actor, "切分片段", vec![cmd]).map(Some)
        })()),
        WorkspaceAction::DuplicateMidiClip {
            track_id,
            source_clip_id,
            target_start_tick,
        } => Some((|| {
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
            make_transaction(alloc, actor, "复制片段", vec![cmd]).map(Some)
        })()),
        WorkspaceAction::RemoveMidiClip { track_id, clip_id } => Some((|| {
            let track = get_track(project, track_id)?;
            if !track.clips.contains_key(clip_id) {
                return Err(ViewModelError::ClipNotFound);
            }
            let cmd = Command::RemoveMidiClip {
                track_id: *track_id,
                clip_id: *clip_id,
            };
            make_transaction(alloc, actor, "删除片段", vec![cmd]).map(Some)
        })()),
        WorkspaceAction::AddMidiNote {
            track_id,
            clip_id,
            start_offset,
            duration,
            pitch,
            velocity,
        } => Some((|| {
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
            make_transaction(alloc, actor, "绘制音符", vec![cmd]).map(Some)
        })()),
        WorkspaceAction::BatchUpdateMidiNotes {
            track_id,
            clip_id,
            updates,
        } => Some((|| {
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
            make_transaction(alloc, actor, "编辑音符", commands).map(Some)
        })()),
        WorkspaceAction::RemoveMidiNotes {
            track_id,
            clip_id,
            note_ids,
        } => Some((|| {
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
            make_transaction(alloc, actor, "删除音符", commands).map(Some)
        })()),
        _ => None,
    }
}
