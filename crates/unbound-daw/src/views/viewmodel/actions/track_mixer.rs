use unbound_daw_core::bus::{Actor, Command, Transaction};
use unbound_daw_core::id::IdAllocator;
use unbound_daw_core::model::{GainDb, Pan, Project};
use unbound_daw_core::patch::NonEmptyString;

use crate::views::viewmodel::actions::{
    TrackParamPatch, build_minimal_output_patch, get_track, make_transaction, track_params_tx,
};
use crate::views::viewmodel::{MAX_TRACK_COLOR_INDEX, ViewModelError, WorkspaceAction};

pub(super) fn compile_track_mixer_action(
    project: &Project,
    alloc: &mut IdAllocator,
    action: &WorkspaceAction,
    actor: Actor,
) -> Option<Result<Option<Transaction>, ViewModelError>> {
    match action {
        WorkspaceAction::AddTrack { name, color_index } => Some((|| {
            let track_name =
                NonEmptyString::new(name.clone()).map_err(|_| ViewModelError::EmptyName)?;
            let track_id = alloc
                .allocate_track()
                .map_err(|_| ViewModelError::IdOverflow)?;
            let gain_db = GainDb::new(0.0).map_err(|_| ViewModelError::InvalidTrackParam)?;
            let pan = Pan::new(0.0).map_err(|_| ViewModelError::InvalidTrackParam)?;
            let patch = build_minimal_output_patch(alloc)?;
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
            make_transaction(alloc, actor, "新增音轨", commands).map(Some)
        })()),
        WorkspaceAction::RemoveTrack { track_id } => Some((|| {
            if !project.tracks.contains_key(track_id) {
                return Err(ViewModelError::TrackNotFound);
            }
            let cmd = Command::RemoveTrack {
                track_id: *track_id,
            };
            make_transaction(alloc, actor, "删除音轨", vec![cmd]).map(Some)
        })()),
        WorkspaceAction::SetTrackColor {
            track_id,
            color_index,
        } => Some((|| {
            if !project.tracks.contains_key(track_id) {
                return Err(ViewModelError::TrackNotFound);
            }
            let cmd = Command::SetTrackColor {
                track_id: *track_id,
                color_index: (*color_index).min(MAX_TRACK_COLOR_INDEX),
            };
            make_transaction(alloc, actor, "修改轨色", vec![cmd]).map(Some)
        })()),
        WorkspaceAction::SetTrackGainDb { track_id, gain_db } => Some((|| {
            if !project.tracks.contains_key(track_id) {
                return Err(ViewModelError::TrackNotFound);
            }
            let gain = GainDb::new(*gain_db).map_err(|_| ViewModelError::InvalidTrackParam)?;
            track_params_tx(
                alloc,
                actor,
                "调节轨道音量",
                *track_id,
                TrackParamPatch {
                    gain_db: Some(gain),
                    ..TrackParamPatch::default()
                },
            )
        })()),
        WorkspaceAction::SetTrackPan { track_id, pan } => Some((|| {
            if !project.tracks.contains_key(track_id) {
                return Err(ViewModelError::TrackNotFound);
            }
            let clamped = Pan::new(*pan).map_err(|_| ViewModelError::InvalidTrackParam)?;
            track_params_tx(
                alloc,
                actor,
                "调节轨道声像",
                *track_id,
                TrackParamPatch {
                    pan: Some(clamped),
                    ..TrackParamPatch::default()
                },
            )
        })()),
        WorkspaceAction::ToggleTrackMute { track_id } => Some((|| {
            let track = get_track(project, track_id)?;
            track_params_tx(
                alloc,
                actor,
                "切换静音",
                *track_id,
                TrackParamPatch {
                    mute: Some(!track.mute),
                    ..TrackParamPatch::default()
                },
            )
        })()),
        WorkspaceAction::ToggleTrackSolo { track_id } => Some((|| {
            let track = get_track(project, track_id)?;
            track_params_tx(
                alloc,
                actor,
                "切换独奏",
                *track_id,
                TrackParamPatch {
                    solo: Some(!track.solo),
                    ..TrackParamPatch::default()
                },
            )
        })()),
        WorkspaceAction::SetTrackSendGainDb {
            track_id,
            send_id,
            gain_db,
        } => Some((|| {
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
            make_transaction(alloc, actor, "调节发送量", vec![cmd]).map(Some)
        })()),
        WorkspaceAction::ToggleTrackSendEnabled { track_id, send_id } => Some((|| {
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
            make_transaction(alloc, actor, "切换发送开关", vec![cmd]).map(Some)
        })()),
        WorkspaceAction::ToggleFxNodeBypass { track_id, node_id } => Some((|| {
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
            make_transaction(alloc, actor, "切换效果旁路", vec![cmd]).map(Some)
        })()),
        _ => None,
    }
}
