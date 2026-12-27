use std::collections::BTreeMap;

use unbound_daw_core::audio_clip::AudioClip;
use unbound_daw_core::bus::{Actor, Command, Transaction};
use unbound_daw_core::id::IdAllocator;
use unbound_daw_core::model::{GainDb, Project};
use unbound_daw_core::patch::NonEmptyString;
use unbound_daw_core::timebase::{Tick, TickDuration, TickRange};

use crate::views::viewmodel::actions::{get_track, make_transaction};
use crate::views::viewmodel::{ViewModelError, WorkspaceAction};

pub(super) fn compile_audio_midi_action(
    project: &Project,
    alloc: &mut IdAllocator,
    action: &WorkspaceAction,
    actor: Actor,
) -> Option<Result<Option<Transaction>, ViewModelError>> {
    match action {
        WorkspaceAction::ToggleTrackRecordArm { track_id } => Some((|| {
            let track = get_track(project, track_id)?;
            let mut next_arm = track.record_arm.clone();
            next_arm.armed = !next_arm.armed;
            let cmd = Command::SetTrackRecordArm {
                track_id: *track_id,
                record_arm: next_arm,
            };
            make_transaction(alloc, actor, "切换录谱待命", vec![cmd]).map(Some)
        })()),
        WorkspaceAction::SetTrackRecordInputDevice { track_id, device } => Some((|| {
            let track = get_track(project, track_id)?;
            let mut next_arm = track.record_arm.clone();
            next_arm.input_device = device.clone();
            let cmd = Command::SetTrackRecordArm {
                track_id: *track_id,
                record_arm: next_arm,
            };
            make_transaction(alloc, actor, "选择输入端口", vec![cmd]).map(Some)
        })()),
        WorkspaceAction::CommitRecordedMidiTake {
            track_id,
            mode,
            quantize,
            start_tick,
            end_tick,
            clip_name,
            notes,
        } => Some((|| {
            let _ = get_track(project, track_id)?;
            let take_range = TickRange::new(Tick::new(*start_tick), Tick::new(*end_tick))
                .map_err(|_| ViewModelError::InvalidRange)?;
            let name =
                NonEmptyString::new(clip_name.clone()).map_err(|_| ViewModelError::EmptyName)?;
            let new_clip_id = alloc
                .allocate_clip()
                .map_err(|_| ViewModelError::IdOverflow)?;
            let mut allocated_note_ids = Vec::with_capacity(notes.len());
            for _ in 0..notes.len() {
                allocated_note_ids.push(
                    alloc
                        .allocate_note()
                        .map_err(|_| ViewModelError::IdOverflow)?,
                );
            }
            let cmd = Command::CommitRecordedMidiTake {
                track_id: *track_id,
                mode: *mode,
                quantize: *quantize,
                take_range,
                notes: notes.clone(),
                new_clip_id,
                clip_name: name,
                allocated_note_ids,
            };
            make_transaction(alloc, actor, "提交录谱片段", vec![cmd]).map(Some)
        })()),
        WorkspaceAction::RegisterAudioAsset { asset } => Some((|| {
            asset
                .validate()
                .map_err(|_| ViewModelError::InvalidAudioClipParam)?;
            let cmd = Command::RegisterAudioAsset {
                asset: asset.clone(),
            };
            make_transaction(alloc, actor, "登记音频素材", vec![cmd]).map(Some)
        })()),
        WorkspaceAction::AddAudioClip {
            track_id,
            asset_id,
            name,
            start_tick,
            duration_ticks,
            source_offset_frames,
            gain_db,
            fade_in_ticks,
            fade_out_ticks,
            fade_curve,
        } => Some((|| {
            let _ = get_track(project, track_id)?;
            let asset = project
                .audio_assets
                .get(asset_id)
                .ok_or(ViewModelError::AudioAssetNotFound)?;
            let clip_name =
                NonEmptyString::new(name.clone()).map_err(|_| ViewModelError::EmptyName)?;
            let duration =
                TickDuration::new(*duration_ticks).map_err(|_| ViewModelError::InvalidRange)?;
            let gain = GainDb::new(*gain_db).map_err(|_| ViewModelError::InvalidAudioClipParam)?;
            let clip_id = alloc
                .allocate_audio_clip()
                .map_err(|_| ViewModelError::IdOverflow)?;
            let clip = AudioClip {
                id: clip_id,
                asset_id: *asset_id,
                name: clip_name,
                start: Tick::new(*start_tick),
                duration,
                source_offset_frames: *source_offset_frames,
                gain_db: gain,
                fade_in_ticks: *fade_in_ticks,
                fade_out_ticks: *fade_out_ticks,
                fade_curve: *fade_curve,
                muted: false,
                stretch_mode: Default::default(),
                stretch_ratio_milli: Default::default(),
                source_bpm_milli: None,
                extra_fields: BTreeMap::new(),
            };
            clip.validate(asset)
                .map_err(|_| ViewModelError::InvalidAudioClipParam)?;
            let cmd = Command::AddAudioClip {
                track_id: *track_id,
                clip,
            };
            make_transaction(alloc, actor, "添加音频片段", vec![cmd]).map(Some)
        })()),
        WorkspaceAction::UpdateAudioClip { track_id, clip } => Some((|| {
            let track = get_track(project, track_id)?;
            if !track.audio_clips.contains_key(&clip.id) {
                return Err(ViewModelError::AudioClipNotFound);
            }
            let asset = project
                .audio_assets
                .get(&clip.asset_id)
                .ok_or(ViewModelError::AudioAssetNotFound)?;
            clip.validate(asset)
                .map_err(|_| ViewModelError::InvalidAudioClipParam)?;
            let cmd = Command::UpdateAudioClip {
                track_id: *track_id,
                clip: clip.clone(),
            };
            make_transaction(alloc, actor, "编辑音频片段", vec![cmd]).map(Some)
        })()),
        WorkspaceAction::RemoveAudioClip { track_id, clip_id } => Some((|| {
            let track = get_track(project, track_id)?;
            if !track.audio_clips.contains_key(clip_id) {
                return Err(ViewModelError::AudioClipNotFound);
            }
            let cmd = Command::RemoveAudioClip {
                track_id: *track_id,
                clip_id: *clip_id,
            };
            make_transaction(alloc, actor, "删除音频片段", vec![cmd]).map(Some)
        })()),
        _ => None,
    }
}
