use std::collections::BTreeSet;

use crate::automation::AutomationTarget;
use crate::freeze::{BounceTargetMode, TrackFreezeState};
use crate::id::TrackId;
use crate::model::Project;

use super::command::Command;
use super::error::BusError;
use super::event::BusEvent;

fn ensure_track_not_frozen(project: &Project, track_id: TrackId) -> Result<(), BusError> {
    if let Some(track) = project.tracks.get(&track_id)
        && track.freeze_state.is_frozen()
    {
        return Err(BusError::TrackFrozenWriteProtected { track_id });
    }
    Ok(())
}

fn guard_automation_target(project: &Project, target: &AutomationTarget) -> Result<(), BusError> {
    match target {
        AutomationTarget::TrackNodeParam { track_id, .. } => {
            ensure_track_not_frozen(project, *track_id)
        }
        AutomationTarget::TrackGainDb { .. }
        | AutomationTarget::TrackPan { .. }
        | AutomationTarget::TrackSendGainDb { .. }
        | AutomationTarget::BusGainDb { .. }
        | AutomationTarget::BusPan { .. }
        | AutomationTarget::BusNodeParam { .. }
        | AutomationTarget::MasterNodeParam { .. } => Ok(()),
    }
}

pub(super) fn guard_frozen_track_write(
    project: &Project,
    command: &Command,
) -> Result<(), BusError> {
    match command {
        Command::ReplaceTrackPatch { track_id, .. }
        | Command::SetPatchNodeParam { track_id, .. }
        | Command::SetPatchNodeBypass { track_id, .. }
        | Command::AddMidiClip { track_id, .. }
        | Command::RemoveMidiClip { track_id, .. }
        | Command::MoveMidiClip { track_id, .. }
        | Command::RenameMidiClip { track_id, .. }
        | Command::SplitMidiClip { track_id, .. }
        | Command::DuplicateMidiClip { track_id, .. }
        | Command::AddMidiNote { track_id, .. }
        | Command::RemoveMidiNote { track_id, .. }
        | Command::UpdateMidiNote { track_id, .. }
        | Command::CommitRecordedMidiTake { track_id, .. }
        | Command::SetTrackRecordArm { track_id, .. }
        | Command::AddAudioClip { track_id, .. }
        | Command::UpdateAudioClip { track_id, .. }
        | Command::RemoveAudioClip { track_id, .. }
        | Command::SetAudioClipStretchMode { track_id, .. } => {
            ensure_track_not_frozen(project, *track_id)
        }
        Command::RemoveAudioAsset { asset_id } => {
            if project.audio_assets.contains_key(asset_id) {
                for track in project.tracks.values() {
                    if let TrackFreezeState::Frozen(meta) = &track.freeze_state
                        && meta.asset_id == *asset_id
                    {
                        return Err(BusError::TrackFrozenWriteProtected { track_id: track.id });
                    }
                }
            }
            Ok(())
        }
        Command::UpsertAutomationLane { lane } => {
            guard_automation_target(project, &lane.target)?;
            if let Some(existing) = project.automation_lanes.get(&lane.id) {
                guard_automation_target(project, &existing.target)?;
            }
            Ok(())
        }
        Command::RemoveAutomationLane { lane_id }
        | Command::UpsertAutomationPoint { lane_id, .. }
        | Command::RemoveAutomationPoint { lane_id, .. } => {
            if let Some(existing) = project.automation_lanes.get(lane_id) {
                guard_automation_target(project, &existing.target)?;
            }
            Ok(())
        }
        Command::UpsertModulationRoute { route } => {
            guard_automation_target(project, &route.target)?;
            if let Some(existing) = project.modulation_routes.get(&route.id) {
                guard_automation_target(project, &existing.target)?;
            }
            Ok(())
        }
        Command::RemoveModulationRoute { route_id } => {
            if let Some(existing) = project.modulation_routes.get(route_id) {
                guard_automation_target(project, &existing.target)?;
            }
            Ok(())
        }
        Command::BounceTrackInPlace {
            options,
            created_track,
            ..
        } => match options.target_mode {
            BounceTargetMode::ReplaceClipsInPlace => {
                ensure_track_not_frozen(project, options.track_id)
            }
            BounceTargetMode::NewAudioTrackMuteSource => {
                if created_track.is_none() {
                    ensure_track_not_frozen(project, options.track_id)
                } else {
                    Ok(())
                }
            }
        },
        Command::RenameProject { .. }
        | Command::SetProjectArchiveMetadata { .. }
        | Command::SetModularPatch { .. }
        | Command::SetSpatialReverbState { .. }
        | Command::SetFmAdditiveState { .. }
        | Command::SetDjStemState { .. }
        | Command::SetMultibandSaturatorState { .. }
        | Command::SetElectricPianoState { .. }
        | Command::SetTonewheelOrganState { .. }
        | Command::SetAnalogFilterbankState { .. }
        | Command::SetAcousticDrumStudioState { .. }
        | Command::SetControlSurfaceState { .. }
        | Command::SetBroadcastLoudnessConfig { .. }
        | Command::SetLiveSessionMatrixState { .. }
        | Command::SetGuitarTabStudioState { .. }
        | Command::SetControlRoomState { .. }
        | Command::SetSoundLibraryState { .. }
        | Command::SetExpressionMapStudioState { .. }
        | Command::SetFilmScoringStudioState { .. }
        | Command::SetTuningSystemState { .. }
        | Command::SetSpatialStudioState { .. }
        | Command::SetInstrumentBuilderDocument { .. }
        | Command::SetAdaptiveMusicStudioState { .. }
        | Command::SetTimebase { .. }
        | Command::SetLoopRegion { .. }
        | Command::AddTrack { .. }
        | Command::RemoveTrack { .. }
        | Command::SetTrackParams { .. }
        | Command::SetTrackColor { .. }
        | Command::SetTrackOutput { .. }
        | Command::UpsertTrackSend { .. }
        | Command::RemoveTrackSend { .. }
        | Command::AddBus { .. }
        | Command::RemoveBus { .. }
        | Command::SetBusParams { .. }
        | Command::ReplaceBusFx { .. }
        | Command::SetBusFxParam { .. }
        | Command::SetBusFxBypass { .. }
        | Command::ReplaceMasterFx { .. }
        | Command::SetMasterFxParam { .. }
        | Command::SetMasterFxBypass { .. }
        | Command::UpsertModulator { .. }
        | Command::RemoveModulator { .. }
        | Command::RegisterAudioAsset { .. }
        | Command::ApplyTempoWriteOp { .. }
        | Command::ApplyTempoWriteOps { .. }
        | Command::ApplyTimeSignatureWriteOp { .. }
        | Command::ApplyTimeSignatureWriteOps { .. }
        | Command::FreezeTrack { .. }
        | Command::UnfreezeTrack { .. }
        | Command::CreateGroupBus { .. }
        | Command::DissolveGroupBus { .. }
        | Command::AssignGroupBusMembers { .. }
        | Command::DetachGroupBusMembers { .. }
        | Command::SetGroupBusMix { .. }
        | Command::SetGroupBusMuteSolo { .. }
        | Command::ApplySessionCommand { .. }
        | Command::ApplyArrangerCommand { .. }
        | Command::ApplyFolderVcaCommand { .. }
        | Command::ApplyCompingCommand { .. }
        | Command::ApplyStepSequencerCommand { .. }
        | Command::ApplyGroovePoolCommand { .. }
        | Command::ApplyAudioSlicingCommand { .. }
        | Command::FlattenCompToTrack { .. }
        | Command::BakeStepPatternToMidiClip { .. } => Ok(()),
        Command::ApplyMidiFxCommand { command } => {
            ensure_track_not_frozen(project, command.track_id())
        }
        Command::CommitSessionToArrangement { plan } => {
            for clip in &plan.midi_clips {
                ensure_track_not_frozen(project, clip.track_id)?;
            }
            for clip in &plan.audio_clips {
                ensure_track_not_frozen(project, clip.track_id)?;
            }
            Ok(())
        }
        Command::PrintMidiFxToClip { track_id, .. } => ensure_track_not_frozen(project, *track_id),
        Command::SliceAudioToDrumPad {
            source_track_id,
            target_track_id,
            ..
        } => {
            ensure_track_not_frozen(project, *source_track_id)?;
            ensure_track_not_frozen(project, *target_track_id)
        }
        Command::ModFxStudio { .. } | Command::DrumTriggerStudio { .. } => Ok(()),
    }
}

pub(super) fn compute_freeze_transition_events(before: &Project, after: &Project) -> Vec<BusEvent> {
    let mut track_ids = BTreeSet::new();
    track_ids.extend(before.tracks.keys().copied());
    track_ids.extend(after.tracks.keys().copied());

    let mut events = Vec::new();
    for track_id in track_ids {
        let before_state = before.tracks.get(&track_id).map(|t| &t.freeze_state);
        let after_state = after.tracks.get(&track_id).map(|t| &t.freeze_state);
        match (before_state, after_state) {
            (
                None | Some(TrackFreezeState::Unfrozen),
                Some(TrackFreezeState::Frozen(after_meta)),
            ) => {
                events.push(BusEvent::TrackFrozen {
                    track_id,
                    asset_id: after_meta.asset_id,
                    sha256_hex: after_meta.sha256_hex.clone(),
                });
            }
            (Some(TrackFreezeState::Frozen(_)), None | Some(TrackFreezeState::Unfrozen)) => {
                events.push(BusEvent::TrackUnfrozen { track_id });
            }
            (
                Some(TrackFreezeState::Frozen(before_meta)),
                Some(TrackFreezeState::Frozen(after_meta)),
            ) if before_meta != after_meta => {
                events.push(BusEvent::TrackFrozen {
                    track_id,
                    asset_id: after_meta.asset_id,
                    sha256_hex: after_meta.sha256_hex.clone(),
                });
            }
            _ => {}
        }
    }
    events
}
