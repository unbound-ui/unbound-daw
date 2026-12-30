use std::collections::{BTreeMap, BTreeSet};

use crate::acoustic::{AcousticGateVerdict, GateFindingSeverity, GateVerdictStatus};
use crate::bus::{Command, collect_affected_entities};
use crate::group_bus::GroupBusMember;
use crate::id::{
    AudioAssetId, AudioClipId, AutomationLaneId, BusId, ClipId, ModulatorId, NoteId, PatchNodeId,
    SendId, TrackId,
};
use crate::model::{BusTarget, Project};
use crate::timebase::TickRange;

use super::types::{
    CommitSelection, HunkId, MissingHunkDependency, ProposalSlot, SandboxError, SandboxHunk, StepId,
};

#[derive(Debug, Clone)]
pub(crate) struct IndexedCommand {
    pub(crate) hunk: SandboxHunk,
    pub(crate) command: Command,
}

#[derive(Debug, Default)]
struct DependencyTracker {
    track_creator: BTreeMap<TrackId, HunkId>,
    clip_creator: BTreeMap<(TrackId, ClipId), HunkId>,
    note_creator: BTreeMap<(TrackId, ClipId, NoteId), HunkId>,
    audio_asset_creator: BTreeMap<AudioAssetId, HunkId>,
    audio_clip_creator: BTreeMap<(TrackId, AudioClipId), HunkId>,
    patch_node_creator: BTreeMap<(TrackId, PatchNodeId), HunkId>,
    track_send_creator: BTreeMap<(TrackId, SendId), HunkId>,
    bus_creator: BTreeMap<BusId, HunkId>,
    bus_node_creator: BTreeMap<(BusId, PatchNodeId), HunkId>,
    master_node_creator: BTreeMap<PatchNodeId, HunkId>,
    automation_lane_creator: BTreeMap<AutomationLaneId, HunkId>,
    modulator_creator: BTreeMap<ModulatorId, HunkId>,
}

impl DependencyTracker {
    fn record_dep(deps: &mut BTreeSet<HunkId>, creator: Option<&HunkId>, current_hunk: &HunkId) {
        if let Some(dep) = creator
            && dep != current_hunk
        {
            deps.insert(dep.clone());
        }
    }

    fn collect_and_register(
        &mut self,
        baseline: &Project,
        hunk_id: &HunkId,
        command: &Command,
    ) -> Vec<HunkId> {
        let mut deps = BTreeSet::new();
        match command {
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
            | Command::ApplyTempoWriteOp { .. }
            | Command::ApplyTempoWriteOps { .. }
            | Command::ApplyTimeSignatureWriteOp { .. }
            | Command::ApplyTimeSignatureWriteOps { .. } => {}
            Command::AddTrack {
                track_id, patch, ..
            } => {
                self.track_creator.insert(*track_id, hunk_id.clone());
                for node_id in patch.nodes.keys() {
                    self.patch_node_creator
                        .insert((*track_id, *node_id), hunk_id.clone());
                }
            }
            Command::RemoveTrack { track_id }
            | Command::SetTrackParams { track_id, .. }
            | Command::SetTrackColor { track_id, .. }
            | Command::SetTrackRecordArm { track_id, .. }
            | Command::FreezeTrack { track_id, .. }
            | Command::UnfreezeTrack { track_id } => {
                Self::record_dep(&mut deps, self.track_creator.get(track_id), hunk_id);
            }
            Command::SetTrackOutput {
                track_id,
                output_target,
            } => {
                Self::record_dep(&mut deps, self.track_creator.get(track_id), hunk_id);
                if let BusTarget::Bus(bus_id) = output_target {
                    Self::record_dep(&mut deps, self.bus_creator.get(bus_id), hunk_id);
                }
            }
            Command::UpsertTrackSend { track_id, send } => {
                Self::record_dep(&mut deps, self.track_creator.get(track_id), hunk_id);
                Self::record_dep(&mut deps, self.bus_creator.get(&send.target_bus), hunk_id);
                if !baseline
                    .tracks
                    .get(track_id)
                    .is_some_and(|track| track.sends.contains_key(&send.id))
                {
                    self.track_send_creator
                        .entry((*track_id, send.id))
                        .or_insert_with(|| hunk_id.clone());
                }
            }
            Command::RemoveTrackSend { track_id, send_id } => {
                Self::record_dep(&mut deps, self.track_creator.get(track_id), hunk_id);
                Self::record_dep(
                    &mut deps,
                    self.track_send_creator.get(&(*track_id, *send_id)),
                    hunk_id,
                );
            }
            Command::ReplaceTrackPatch { track_id, patch } => {
                Self::record_dep(&mut deps, self.track_creator.get(track_id), hunk_id);
                for node_id in patch.nodes.keys() {
                    self.patch_node_creator
                        .insert((*track_id, *node_id), hunk_id.clone());
                }
            }
            Command::SetPatchNodeParam {
                track_id, node_id, ..
            }
            | Command::SetPatchNodeBypass {
                track_id, node_id, ..
            } => {
                Self::record_dep(&mut deps, self.track_creator.get(track_id), hunk_id);
                Self::record_dep(
                    &mut deps,
                    self.patch_node_creator.get(&(*track_id, *node_id)),
                    hunk_id,
                );
            }
            Command::AddMidiClip {
                track_id, clip_id, ..
            } => {
                Self::record_dep(&mut deps, self.track_creator.get(track_id), hunk_id);
                self.clip_creator
                    .insert((*track_id, *clip_id), hunk_id.clone());
            }
            Command::RemoveMidiClip { track_id, clip_id }
            | Command::MoveMidiClip {
                track_id, clip_id, ..
            }
            | Command::RenameMidiClip {
                track_id, clip_id, ..
            } => {
                Self::record_dep(&mut deps, self.track_creator.get(track_id), hunk_id);
                Self::record_dep(
                    &mut deps,
                    self.clip_creator.get(&(*track_id, *clip_id)),
                    hunk_id,
                );
            }
            Command::SplitMidiClip {
                track_id,
                clip_id,
                right_clip_id,
                split_note_ids,
                ..
            } => {
                Self::record_dep(&mut deps, self.track_creator.get(track_id), hunk_id);
                Self::record_dep(
                    &mut deps,
                    self.clip_creator.get(&(*track_id, *clip_id)),
                    hunk_id,
                );
                self.clip_creator
                    .insert((*track_id, *right_clip_id), hunk_id.clone());
                for &new_note_id in split_note_ids.values() {
                    self.note_creator
                        .insert((*track_id, *right_clip_id, new_note_id), hunk_id.clone());
                }
            }
            Command::DuplicateMidiClip {
                track_id,
                source_clip_id,
                new_clip_id,
                note_id_map,
                ..
            } => {
                Self::record_dep(&mut deps, self.track_creator.get(track_id), hunk_id);
                Self::record_dep(
                    &mut deps,
                    self.clip_creator.get(&(*track_id, *source_clip_id)),
                    hunk_id,
                );
                self.clip_creator
                    .insert((*track_id, *new_clip_id), hunk_id.clone());
                for &new_note_id in note_id_map.values() {
                    self.note_creator
                        .insert((*track_id, *new_clip_id, new_note_id), hunk_id.clone());
                }
            }
            Command::AddMidiNote {
                track_id,
                clip_id,
                note,
            } => {
                Self::record_dep(&mut deps, self.track_creator.get(track_id), hunk_id);
                Self::record_dep(
                    &mut deps,
                    self.clip_creator.get(&(*track_id, *clip_id)),
                    hunk_id,
                );
                self.note_creator
                    .insert((*track_id, *clip_id, note.id), hunk_id.clone());
            }
            Command::UpdateMidiNote {
                track_id,
                clip_id,
                note,
            } => {
                Self::record_dep(&mut deps, self.track_creator.get(track_id), hunk_id);
                Self::record_dep(
                    &mut deps,
                    self.clip_creator.get(&(*track_id, *clip_id)),
                    hunk_id,
                );
                Self::record_dep(
                    &mut deps,
                    self.note_creator.get(&(*track_id, *clip_id, note.id)),
                    hunk_id,
                );
            }
            Command::RemoveMidiNote {
                track_id,
                clip_id,
                note_id,
            } => {
                Self::record_dep(&mut deps, self.track_creator.get(track_id), hunk_id);
                Self::record_dep(
                    &mut deps,
                    self.clip_creator.get(&(*track_id, *clip_id)),
                    hunk_id,
                );
                Self::record_dep(
                    &mut deps,
                    self.note_creator.get(&(*track_id, *clip_id, *note_id)),
                    hunk_id,
                );
            }
            Command::AddBus {
                bus_id,
                output_target,
                fx_chain,
                ..
            } => {
                if let BusTarget::Bus(parent_id) = output_target {
                    Self::record_dep(&mut deps, self.bus_creator.get(parent_id), hunk_id);
                }
                self.bus_creator.insert(*bus_id, hunk_id.clone());
                for node_id in fx_chain.nodes.keys() {
                    self.bus_node_creator
                        .insert((*bus_id, *node_id), hunk_id.clone());
                }
            }
            Command::RemoveBus { bus_id }
            | Command::DissolveGroupBus { bus_id, .. }
            | Command::SetGroupBusMuteSolo { bus_id, .. } => {
                Self::record_dep(&mut deps, self.bus_creator.get(bus_id), hunk_id);
            }
            Command::SetBusParams {
                bus_id,
                output_target,
                ..
            }
            | Command::SetGroupBusMix {
                bus_id,
                output_target,
                ..
            } => {
                Self::record_dep(&mut deps, self.bus_creator.get(bus_id), hunk_id);
                if let Some(BusTarget::Bus(parent_id)) = output_target {
                    Self::record_dep(&mut deps, self.bus_creator.get(parent_id), hunk_id);
                }
            }
            Command::ReplaceBusFx { bus_id, fx_chain } => {
                Self::record_dep(&mut deps, self.bus_creator.get(bus_id), hunk_id);
                for node_id in fx_chain.nodes.keys() {
                    self.bus_node_creator
                        .insert((*bus_id, *node_id), hunk_id.clone());
                }
            }
            Command::SetBusFxParam {
                bus_id, node_id, ..
            }
            | Command::SetBusFxBypass {
                bus_id, node_id, ..
            } => {
                Self::record_dep(&mut deps, self.bus_creator.get(bus_id), hunk_id);
                Self::record_dep(
                    &mut deps,
                    self.bus_node_creator.get(&(*bus_id, *node_id)),
                    hunk_id,
                );
            }
            Command::ReplaceMasterFx { master_fx } => {
                if let Some(graph) = master_fx {
                    for node_id in graph.nodes.keys() {
                        self.master_node_creator.insert(*node_id, hunk_id.clone());
                    }
                }
            }
            Command::SetMasterFxParam { node_id, .. }
            | Command::SetMasterFxBypass { node_id, .. } => {
                Self::record_dep(&mut deps, self.master_node_creator.get(node_id), hunk_id);
            }
            Command::UpsertAutomationLane { lane } => {
                if !baseline.automation_lanes.contains_key(&lane.id) {
                    self.automation_lane_creator
                        .entry(lane.id)
                        .or_insert_with(|| hunk_id.clone());
                }
            }
            Command::RemoveAutomationLane { lane_id }
            | Command::UpsertAutomationPoint { lane_id, .. }
            | Command::RemoveAutomationPoint { lane_id, .. } => {
                Self::record_dep(
                    &mut deps,
                    self.automation_lane_creator.get(lane_id),
                    hunk_id,
                );
            }
            Command::UpsertModulator { modulator } => {
                if !baseline.modulators.contains_key(&modulator.id) {
                    self.modulator_creator
                        .entry(modulator.id)
                        .or_insert_with(|| hunk_id.clone());
                }
            }
            Command::RemoveModulator { modulator_id } => {
                Self::record_dep(&mut deps, self.modulator_creator.get(modulator_id), hunk_id);
            }
            Command::UpsertModulationRoute { route } => {
                Self::record_dep(
                    &mut deps,
                    self.modulator_creator.get(&route.source_id),
                    hunk_id,
                );
            }
            Command::RemoveModulationRoute { .. } => {}
            Command::CommitRecordedMidiTake {
                track_id,
                new_clip_id,
                allocated_note_ids,
                ..
            } => {
                Self::record_dep(&mut deps, self.track_creator.get(track_id), hunk_id);
                self.clip_creator
                    .insert((*track_id, *new_clip_id), hunk_id.clone());
                for &note_id in allocated_note_ids {
                    self.note_creator
                        .insert((*track_id, *new_clip_id, note_id), hunk_id.clone());
                }
            }
            Command::RegisterAudioAsset { asset } => {
                self.audio_asset_creator.insert(asset.id, hunk_id.clone());
            }
            Command::RemoveAudioAsset { asset_id } => {
                Self::record_dep(&mut deps, self.audio_asset_creator.get(asset_id), hunk_id);
            }
            Command::AddAudioClip { track_id, clip } => {
                Self::record_dep(&mut deps, self.track_creator.get(track_id), hunk_id);
                Self::record_dep(
                    &mut deps,
                    self.audio_asset_creator.get(&clip.asset_id),
                    hunk_id,
                );
                self.audio_clip_creator
                    .insert((*track_id, clip.id), hunk_id.clone());
            }
            Command::UpdateAudioClip { track_id, clip } => {
                Self::record_dep(&mut deps, self.track_creator.get(track_id), hunk_id);
                Self::record_dep(
                    &mut deps,
                    self.audio_asset_creator.get(&clip.asset_id),
                    hunk_id,
                );
                Self::record_dep(
                    &mut deps,
                    self.audio_clip_creator.get(&(*track_id, clip.id)),
                    hunk_id,
                );
            }
            Command::RemoveAudioClip { track_id, clip_id }
            | Command::SetAudioClipStretchMode {
                track_id, clip_id, ..
            } => {
                Self::record_dep(&mut deps, self.track_creator.get(track_id), hunk_id);
                Self::record_dep(
                    &mut deps,
                    self.audio_clip_creator.get(&(*track_id, *clip_id)),
                    hunk_id,
                );
            }
            Command::BounceTrackInPlace {
                options,
                rendered_clip,
                created_track,
            } => {
                Self::record_dep(
                    &mut deps,
                    self.track_creator.get(&options.track_id),
                    hunk_id,
                );
                Self::record_dep(
                    &mut deps,
                    self.audio_asset_creator.get(&rendered_clip.asset_id),
                    hunk_id,
                );
                let target_track = if let Some(track) = created_track {
                    self.track_creator.insert(track.id, hunk_id.clone());
                    track.id
                } else {
                    options.track_id
                };
                self.audio_clip_creator
                    .insert((target_track, rendered_clip.id), hunk_id.clone());
            }
            Command::CreateGroupBus {
                bus_id,
                output_target,
                members,
                fx_chain,
                ..
            } => {
                if let BusTarget::Bus(parent_id) = output_target {
                    Self::record_dep(&mut deps, self.bus_creator.get(parent_id), hunk_id);
                }
                for member in members {
                    match member {
                        GroupBusMember::Track(tid) => {
                            Self::record_dep(&mut deps, self.track_creator.get(tid), hunk_id);
                        }
                        GroupBusMember::GroupBus(bid) => {
                            Self::record_dep(&mut deps, self.bus_creator.get(bid), hunk_id);
                        }
                    }
                }
                self.bus_creator.insert(*bus_id, hunk_id.clone());
                for node_id in fx_chain.nodes.keys() {
                    self.bus_node_creator
                        .insert((*bus_id, *node_id), hunk_id.clone());
                }
            }
            Command::AssignGroupBusMembers {
                target_bus_id,
                members,
            } => {
                Self::record_dep(&mut deps, self.bus_creator.get(target_bus_id), hunk_id);
                for member in members {
                    match member {
                        GroupBusMember::Track(tid) => {
                            Self::record_dep(&mut deps, self.track_creator.get(tid), hunk_id);
                        }
                        GroupBusMember::GroupBus(bid) => {
                            Self::record_dep(&mut deps, self.bus_creator.get(bid), hunk_id);
                        }
                    }
                }
            }
            Command::DetachGroupBusMembers {
                members,
                fallback_target,
            } => {
                if let BusTarget::Bus(bid) = fallback_target {
                    Self::record_dep(&mut deps, self.bus_creator.get(bid), hunk_id);
                }
                for member in members {
                    match member {
                        GroupBusMember::Track(tid) => {
                            Self::record_dep(&mut deps, self.track_creator.get(tid), hunk_id);
                        }
                        GroupBusMember::GroupBus(bid) => {
                            Self::record_dep(&mut deps, self.bus_creator.get(bid), hunk_id);
                        }
                    }
                }
            }
            Command::ApplySessionCommand { .. }
            | Command::ApplyArrangerCommand { .. }
            | Command::ApplyFolderVcaCommand { .. }
            | Command::ApplyCompingCommand { .. }
            | Command::ApplyStepSequencerCommand { .. }
            | Command::ApplyGroovePoolCommand { .. }
            | Command::ApplyAudioSlicingCommand { .. }
            | Command::FlattenCompToTrack { .. }
            | Command::BakeStepPatternToMidiClip { .. } => {}
            Command::ApplyMidiFxCommand { command } => {
                Self::record_dep(
                    &mut deps,
                    self.track_creator.get(&command.track_id()),
                    hunk_id,
                );
            }
            Command::CommitSessionToArrangement { plan } => {
                for clip in &plan.midi_clips {
                    Self::record_dep(&mut deps, self.track_creator.get(&clip.track_id), hunk_id);
                }
                for clip in &plan.audio_clips {
                    Self::record_dep(&mut deps, self.track_creator.get(&clip.track_id), hunk_id);
                }
            }
            Command::PrintMidiFxToClip { track_id, .. } => {
                Self::record_dep(&mut deps, self.track_creator.get(track_id), hunk_id);
            }
            Command::SliceAudioToDrumPad {
                source_track_id,
                target_track_id,
                ..
            } => {
                Self::record_dep(&mut deps, self.track_creator.get(source_track_id), hunk_id);
                self.track_creator
                    .entry(*target_track_id)
                    .or_insert_with(|| hunk_id.clone());
            }
            Command::ModFxStudio { .. } | Command::DrumTriggerStudio { .. } => {}
        }
        deps.into_iter().collect()
    }
}

pub(crate) fn build_indexed_commands(
    baseline: &Project,
    steps: &[(StepId, &[Command])],
) -> Vec<IndexedCommand> {
    let mut tracker = DependencyTracker::default();
    let mut out = Vec::new();
    for &(step_id, commands) in steps {
        for (command_index, command) in commands.iter().enumerate() {
            let hunk_id = HunkId::from_step_and_index(step_id, command_index);
            let depends_on_hunks = tracker.collect_and_register(baseline, &hunk_id, command);
            let affected_entities = collect_affected_entities(std::slice::from_ref(command));
            let hunk = SandboxHunk {
                hunk_id,
                step_id,
                command_index,
                track_id: command_primary_track_id(command),
                bus_id: command_primary_bus_id(command),
                tick_range: command_tick_range(baseline, command),
                affected_entities,
                depends_on_hunks,
                summary: command_summary(command),
            };
            out.push(IndexedCommand {
                hunk,
                command: command.clone(),
            });
        }
    }
    out
}

pub(crate) fn enforce_acoustic_gate(
    slot: ProposalSlot,
    verdict: Option<&AcousticGateVerdict>,
    allow_gate_warning: bool,
) -> Result<bool, SandboxError> {
    let Some(verdict) = verdict else {
        return Ok(false);
    };
    let has_hard_fail = matches!(verdict.status, GateVerdictStatus::Fail)
        || verdict
            .findings
            .iter()
            .any(|finding| matches!(finding.severity, GateFindingSeverity::Fail));
    if has_hard_fail {
        return Err(SandboxError::HardGateBlocked {
            slot,
            verdict: verdict.clone(),
        });
    }
    if matches!(verdict.status, GateVerdictStatus::Warning) {
        if !allow_gate_warning {
            return Err(SandboxError::GateWarningRequiresConfirmation {
                slot,
                verdict: verdict.clone(),
            });
        }
        return Ok(true);
    }
    Ok(false)
}

pub(crate) fn resolve_selection(
    slot: ProposalSlot,
    indexed: &[IndexedCommand],
    selection: &CommitSelection,
) -> Result<(Vec<IndexedCommand>, bool), SandboxError> {
    match selection {
        CommitSelection::All => Ok((indexed.to_vec(), false)),
        CommitSelection::Partial {
            selected_hunk_ids,
            selected_track_ids,
        } => {
            if selected_hunk_ids.is_empty() && selected_track_ids.is_empty() {
                return Err(SandboxError::EmptySelection);
            }
            let known_hunks: BTreeSet<&HunkId> =
                indexed.iter().map(|item| &item.hunk.hunk_id).collect();
            for hunk_id in selected_hunk_ids {
                if !known_hunks.contains(hunk_id) {
                    return Err(SandboxError::UnknownHunkId {
                        slot,
                        hunk_id: hunk_id.clone(),
                    });
                }
            }
            let known_tracks: BTreeSet<TrackId> = indexed
                .iter()
                .filter_map(|item| item.hunk.track_id)
                .collect();
            for &track_id in selected_track_ids {
                if !known_tracks.contains(&track_id) {
                    return Err(SandboxError::UnknownSelectedTrack { slot, track_id });
                }
            }

            let mut chosen_ids: BTreeSet<HunkId> = BTreeSet::new();
            for item in indexed {
                let by_hunk = selected_hunk_ids.contains(&item.hunk.hunk_id);
                let by_track = item
                    .hunk
                    .track_id
                    .is_some_and(|track_id| selected_track_ids.contains(&track_id));
                if by_hunk || by_track {
                    chosen_ids.insert(item.hunk.hunk_id.clone());
                }
            }

            let mut missing = Vec::new();
            for item in indexed {
                if !chosen_ids.contains(&item.hunk.hunk_id) {
                    continue;
                }
                for dep_id in &item.hunk.depends_on_hunks {
                    if !chosen_ids.contains(dep_id) {
                        missing.push(MissingHunkDependency {
                            hunk_id: item.hunk.hunk_id.clone(),
                            missing_dependency_id: dep_id.clone(),
                            reason: format!(
                                "hunk {} requires prerequisite hunk {}",
                                item.hunk.hunk_id, dep_id
                            ),
                        });
                    }
                }
            }
            if !missing.is_empty() {
                return Err(SandboxError::MissingDependencies(missing));
            }

            let selected: Vec<IndexedCommand> = indexed
                .iter()
                .filter(|item| chosen_ids.contains(&item.hunk.hunk_id))
                .cloned()
                .collect();
            let is_partial = selected.len() < indexed.len();
            Ok((selected, is_partial))
        }
    }
}

pub(crate) fn expand_selection_with_dependencies(
    slot: ProposalSlot,
    indexed: &[IndexedCommand],
    selected_hunk_ids: &BTreeSet<HunkId>,
    selected_track_ids: &BTreeSet<TrackId>,
) -> Result<Vec<HunkId>, SandboxError> {
    if selected_hunk_ids.is_empty() && selected_track_ids.is_empty() {
        return Err(SandboxError::EmptySelection);
    }
    let hunk_map: BTreeMap<&HunkId, &SandboxHunk> = indexed
        .iter()
        .map(|item| (&item.hunk.hunk_id, &item.hunk))
        .collect();
    for hunk_id in selected_hunk_ids {
        if !hunk_map.contains_key(hunk_id) {
            return Err(SandboxError::UnknownHunkId {
                slot,
                hunk_id: hunk_id.clone(),
            });
        }
    }
    let known_tracks: BTreeSet<TrackId> = indexed
        .iter()
        .filter_map(|item| item.hunk.track_id)
        .collect();
    for &track_id in selected_track_ids {
        if !known_tracks.contains(&track_id) {
            return Err(SandboxError::UnknownSelectedTrack { slot, track_id });
        }
    }

    let mut queue: Vec<HunkId> = Vec::new();
    let mut visited: BTreeSet<HunkId> = BTreeSet::new();
    for item in indexed {
        let by_hunk = selected_hunk_ids.contains(&item.hunk.hunk_id);
        let by_track = item
            .hunk
            .track_id
            .is_some_and(|track_id| selected_track_ids.contains(&track_id));
        if (by_hunk || by_track) && visited.insert(item.hunk.hunk_id.clone()) {
            queue.push(item.hunk.hunk_id.clone());
        }
    }

    while let Some(current_id) = queue.pop() {
        if let Some(hunk) = hunk_map.get(&current_id) {
            for dep in &hunk.depends_on_hunks {
                if visited.insert(dep.clone()) {
                    queue.push(dep.clone());
                }
            }
        }
    }

    Ok(indexed
        .iter()
        .filter(|item| visited.contains(&item.hunk.hunk_id))
        .map(|item| item.hunk.hunk_id.clone())
        .collect())
}

pub(crate) fn command_primary_track_id(command: &Command) -> Option<TrackId> {
    match command {
        Command::AddTrack { track_id, .. }
        | Command::RemoveTrack { track_id }
        | Command::SetTrackParams { track_id, .. }
        | Command::SetTrackColor { track_id, .. }
        | Command::SetTrackOutput { track_id, .. }
        | Command::UpsertTrackSend { track_id, .. }
        | Command::RemoveTrackSend { track_id, .. }
        | Command::ReplaceTrackPatch { track_id, .. }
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
        | Command::SetTrackRecordArm { track_id, .. }
        | Command::CommitRecordedMidiTake { track_id, .. }
        | Command::AddAudioClip { track_id, .. }
        | Command::UpdateAudioClip { track_id, .. }
        | Command::RemoveAudioClip { track_id, .. }
        | Command::SetAudioClipStretchMode { track_id, .. }
        | Command::FreezeTrack { track_id, .. }
        | Command::UnfreezeTrack { track_id } => Some(*track_id),
        Command::BounceTrackInPlace {
            options,
            created_track,
            ..
        } => Some(
            created_track
                .as_ref()
                .map_or(options.track_id, |track| track.id),
        ),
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
        | Command::AddBus { .. }
        | Command::RemoveBus { .. }
        | Command::SetBusParams { .. }
        | Command::ReplaceBusFx { .. }
        | Command::SetBusFxParam { .. }
        | Command::SetBusFxBypass { .. }
        | Command::ReplaceMasterFx { .. }
        | Command::SetMasterFxParam { .. }
        | Command::SetMasterFxBypass { .. }
        | Command::UpsertAutomationLane { .. }
        | Command::RemoveAutomationLane { .. }
        | Command::UpsertAutomationPoint { .. }
        | Command::RemoveAutomationPoint { .. }
        | Command::UpsertModulator { .. }
        | Command::RemoveModulator { .. }
        | Command::UpsertModulationRoute { .. }
        | Command::RemoveModulationRoute { .. }
        | Command::RegisterAudioAsset { .. }
        | Command::RemoveAudioAsset { .. }
        | Command::ApplyTempoWriteOp { .. }
        | Command::ApplyTempoWriteOps { .. }
        | Command::ApplyTimeSignatureWriteOp { .. }
        | Command::ApplyTimeSignatureWriteOps { .. }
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
        | Command::CommitSessionToArrangement { .. }
        | Command::FlattenCompToTrack { .. }
        | Command::BakeStepPatternToMidiClip { .. }
        | Command::ModFxStudio { .. }
        | Command::DrumTriggerStudio { .. } => None,
        Command::ApplyMidiFxCommand { command } => Some(command.track_id()),
        Command::PrintMidiFxToClip { track_id, .. } => Some(*track_id),
        Command::SliceAudioToDrumPad {
            source_track_id, ..
        } => Some(*source_track_id),
    }
}

pub(crate) fn command_primary_bus_id(command: &Command) -> Option<BusId> {
    match command {
        Command::AddBus { bus_id, .. }
        | Command::RemoveBus { bus_id }
        | Command::SetBusParams { bus_id, .. }
        | Command::ReplaceBusFx { bus_id, .. }
        | Command::SetBusFxParam { bus_id, .. }
        | Command::SetBusFxBypass { bus_id, .. }
        | Command::CreateGroupBus { bus_id, .. }
        | Command::DissolveGroupBus { bus_id, .. }
        | Command::SetGroupBusMix { bus_id, .. }
        | Command::SetGroupBusMuteSolo { bus_id, .. } => Some(*bus_id),
        Command::AssignGroupBusMembers { target_bus_id, .. } => Some(*target_bus_id),
        _ => None,
    }
}

pub(crate) fn command_tick_range(baseline: &Project, command: &Command) -> Option<TickRange> {
    match command {
        Command::AddMidiClip {
            start, duration, ..
        }
        | Command::MoveMidiClip {
            start, duration, ..
        } => TickRange::from_start_and_duration(*start, *duration).ok(),
        Command::RemoveMidiClip { track_id, clip_id }
        | Command::RenameMidiClip {
            track_id, clip_id, ..
        }
        | Command::SplitMidiClip {
            track_id, clip_id, ..
        } => baseline
            .tracks
            .get(track_id)
            .and_then(|track| track.clips.get(clip_id))
            .and_then(|clip| clip.tick_range().ok()),
        Command::DuplicateMidiClip {
            track_id,
            source_clip_id,
            target_start,
            ..
        } => baseline
            .tracks
            .get(track_id)
            .and_then(|track| track.clips.get(source_clip_id))
            .and_then(|clip| TickRange::from_start_and_duration(*target_start, clip.duration).ok()),
        Command::AddMidiNote {
            track_id,
            clip_id,
            note,
        }
        | Command::UpdateMidiNote {
            track_id,
            clip_id,
            note,
        } => baseline
            .tracks
            .get(track_id)
            .and_then(|track| track.clips.get(clip_id))
            .and_then(|clip| {
                let abs_start = clip.start.get().checked_add(note.start_offset.get())?;
                TickRange::from_start_and_duration(
                    crate::timebase::Tick::new(abs_start),
                    note.duration,
                )
                .ok()
            }),
        Command::RemoveMidiNote {
            track_id,
            clip_id,
            note_id,
        } => baseline
            .tracks
            .get(track_id)
            .and_then(|track| track.clips.get(clip_id))
            .and_then(|clip| {
                let note = clip.notes.get(note_id)?;
                let abs_start = clip.start.get().checked_add(note.start_offset.get())?;
                TickRange::from_start_and_duration(
                    crate::timebase::Tick::new(abs_start),
                    note.duration,
                )
                .ok()
            }),
        Command::CommitRecordedMidiTake { take_range, .. } => Some(*take_range),
        Command::AddAudioClip { clip, .. } | Command::UpdateAudioClip { clip, .. } => {
            TickRange::from_start_and_duration(clip.start, clip.duration).ok()
        }
        Command::RemoveAudioClip { track_id, clip_id }
        | Command::SetAudioClipStretchMode {
            track_id, clip_id, ..
        } => baseline
            .tracks
            .get(track_id)
            .and_then(|track| track.audio_clips.get(clip_id))
            .and_then(|clip| TickRange::from_start_and_duration(clip.start, clip.duration).ok()),
        Command::BounceTrackInPlace { rendered_clip, .. } => {
            TickRange::from_start_and_duration(rendered_clip.start, rendered_clip.duration).ok()
        }
        _ => None,
    }
}

fn command_summary(command: &Command) -> String {
    match command {
        Command::RenameProject { .. } => "rename_project".to_string(),
        Command::SetProjectArchiveMetadata { .. } => "set_project_archive_metadata".to_string(),
        Command::SetModularPatch { .. } => "set_modular_patch".to_string(),
        Command::SetSpatialReverbState { .. } => "set_spatial_reverb_state".to_string(),
        Command::SetFmAdditiveState { .. } => "set_fm_additive_state".to_string(),
        Command::SetDjStemState { .. } => "set_dj_stem_state".to_string(),
        Command::SetMultibandSaturatorState { .. } => "set_multiband_saturator_state".to_string(),
        Command::SetElectricPianoState { .. } => "set_electric_piano_state".to_string(),
        Command::SetTonewheelOrganState { .. } => "set_tonewheel_organ_state".to_string(),
        Command::SetAnalogFilterbankState { .. } => "set_analog_filterbank_state".to_string(),
        Command::SetAcousticDrumStudioState { .. } => "set_acoustic_drum_studio_state".to_string(),
        Command::SetControlSurfaceState { .. } => "set_control_surface_state".to_string(),
        Command::SetBroadcastLoudnessConfig { .. } => "set_broadcast_loudness_config".to_string(),
        Command::SetLiveSessionMatrixState { .. } => "set_live_session_matrix_state".to_string(),
        Command::SetGuitarTabStudioState { .. } => "set_guitar_tab_studio_state".to_string(),
        Command::SetControlRoomState { .. } => "set_control_room_state".to_string(),
        Command::SetSoundLibraryState { .. } => "set_sound_library_state".to_string(),
        Command::SetExpressionMapStudioState { .. } => {
            "set_expression_map_studio_state".to_string()
        }
        Command::SetFilmScoringStudioState { .. } => "set_film_scoring_studio_state".to_string(),
        Command::SetTuningSystemState { .. } => "set_tuning_system_state".to_string(),
        Command::SetSpatialStudioState { .. } => "set_spatial_studio_state".to_string(),
        Command::SetInstrumentBuilderDocument { .. } => {
            "set_instrument_builder_document".to_string()
        }
        Command::SetAdaptiveMusicStudioState { .. } => {
            "set_adaptive_music_studio_state".to_string()
        }
        Command::SetTimebase { .. } => "set_timebase".to_string(),
        Command::SetLoopRegion { .. } => "set_loop_region".to_string(),
        Command::AddTrack { track_id, .. } => format!("add_track({})", track_id.get()),
        Command::RemoveTrack { track_id } => format!("remove_track({})", track_id.get()),
        Command::SetTrackParams { track_id, .. } => format!("set_track_params({})", track_id.get()),
        Command::SetTrackColor { track_id, .. } => format!("set_track_color({})", track_id.get()),
        Command::SetTrackOutput { track_id, .. } => format!("set_track_output({})", track_id.get()),
        Command::UpsertTrackSend { track_id, send } => {
            format!("upsert_track_send({}:{})", track_id.get(), send.id.get())
        }
        Command::RemoveTrackSend { track_id, send_id } => {
            format!("remove_track_send({}:{})", track_id.get(), send_id.get())
        }
        Command::ReplaceTrackPatch { track_id, .. } => {
            format!("replace_track_patch({})", track_id.get())
        }
        Command::SetPatchNodeParam {
            track_id,
            node_id,
            key,
            ..
        } => format!(
            "set_patch_node_param({}:{}:{})",
            track_id.get(),
            node_id.get(),
            key.as_str()
        ),
        Command::SetPatchNodeBypass {
            track_id, node_id, ..
        } => format!(
            "set_patch_node_bypass({}:{})",
            track_id.get(),
            node_id.get()
        ),
        Command::AddMidiClip {
            track_id, clip_id, ..
        } => format!("add_midi_clip({}:{})", track_id.get(), clip_id.get()),
        Command::RemoveMidiClip { track_id, clip_id } => {
            format!("remove_midi_clip({}:{})", track_id.get(), clip_id.get())
        }
        Command::MoveMidiClip {
            track_id, clip_id, ..
        } => format!("move_midi_clip({}:{})", track_id.get(), clip_id.get()),
        Command::RenameMidiClip {
            track_id, clip_id, ..
        } => format!("rename_midi_clip({}:{})", track_id.get(), clip_id.get()),
        Command::SplitMidiClip {
            track_id, clip_id, ..
        } => format!("split_midi_clip({}:{})", track_id.get(), clip_id.get()),
        Command::DuplicateMidiClip {
            track_id,
            source_clip_id,
            new_clip_id,
            ..
        } => format!(
            "duplicate_midi_clip({}:{}->{})",
            track_id.get(),
            source_clip_id.get(),
            new_clip_id.get()
        ),
        Command::AddMidiNote {
            track_id,
            clip_id,
            note,
        } => format!(
            "add_midi_note({}:{}:{})",
            track_id.get(),
            clip_id.get(),
            note.id.get()
        ),
        Command::RemoveMidiNote {
            track_id,
            clip_id,
            note_id,
        } => format!(
            "remove_midi_note({}:{}:{})",
            track_id.get(),
            clip_id.get(),
            note_id.get()
        ),
        Command::UpdateMidiNote {
            track_id,
            clip_id,
            note,
        } => format!(
            "update_midi_note({}:{}:{})",
            track_id.get(),
            clip_id.get(),
            note.id.get()
        ),
        Command::AddBus { bus_id, .. } => format!("add_bus({})", bus_id.get()),
        Command::RemoveBus { bus_id } => format!("remove_bus({})", bus_id.get()),
        Command::SetBusParams { bus_id, .. } => format!("set_bus_params({})", bus_id.get()),
        Command::ReplaceBusFx { bus_id, .. } => format!("replace_bus_fx({})", bus_id.get()),
        Command::SetBusFxParam {
            bus_id,
            node_id,
            key,
            ..
        } => format!(
            "set_bus_fx_param({}:{}:{})",
            bus_id.get(),
            node_id.get(),
            key.as_str()
        ),
        Command::SetBusFxBypass {
            bus_id, node_id, ..
        } => format!("set_bus_fx_bypass({}:{})", bus_id.get(), node_id.get()),
        Command::ReplaceMasterFx { .. } => "replace_master_fx".to_string(),
        Command::SetMasterFxParam { node_id, key, .. } => {
            format!("set_master_fx_param({}:{})", node_id.get(), key.as_str())
        }
        Command::SetMasterFxBypass { node_id, .. } => {
            format!("set_master_fx_bypass({})", node_id.get())
        }
        Command::UpsertAutomationLane { lane } => {
            format!("upsert_automation_lane({})", lane.id.get())
        }
        Command::RemoveAutomationLane { lane_id } => {
            format!("remove_automation_lane({})", lane_id.get())
        }
        Command::UpsertAutomationPoint { lane_id, point } => {
            format!(
                "upsert_automation_point({}:{})",
                lane_id.get(),
                point.id.get()
            )
        }
        Command::RemoveAutomationPoint { lane_id, point_id } => {
            format!(
                "remove_automation_point({}:{})",
                lane_id.get(),
                point_id.get()
            )
        }
        Command::UpsertModulator { modulator } => {
            format!("upsert_modulator({})", modulator.id.get())
        }
        Command::RemoveModulator { modulator_id } => {
            format!("remove_modulator({})", modulator_id.get())
        }
        Command::UpsertModulationRoute { route } => {
            format!("upsert_modulation_route({})", route.id.get())
        }
        Command::RemoveModulationRoute { route_id } => {
            format!("remove_modulation_route({})", route_id.get())
        }
        Command::SetTrackRecordArm { track_id, .. } => {
            format!("set_track_record_arm({})", track_id.get())
        }
        Command::CommitRecordedMidiTake {
            track_id,
            new_clip_id,
            ..
        } => format!(
            "commit_recorded_midi_take({}:{})",
            track_id.get(),
            new_clip_id.get()
        ),
        Command::RegisterAudioAsset { asset } => {
            format!("register_audio_asset({})", asset.id.get())
        }
        Command::RemoveAudioAsset { asset_id } => {
            format!("remove_audio_asset({})", asset_id.get())
        }
        Command::AddAudioClip { track_id, clip } => {
            format!("add_audio_clip({}:{})", track_id.get(), clip.id.get())
        }
        Command::UpdateAudioClip { track_id, clip } => {
            format!("update_audio_clip({}:{})", track_id.get(), clip.id.get())
        }
        Command::RemoveAudioClip { track_id, clip_id } => {
            format!("remove_audio_clip({}:{})", track_id.get(), clip_id.get())
        }
        Command::ApplyTempoWriteOp { .. } => "apply_tempo_write_op".to_string(),
        Command::ApplyTempoWriteOps { .. } => "apply_tempo_write_ops".to_string(),
        Command::ApplyTimeSignatureWriteOp { .. } => "apply_time_signature_write_op".to_string(),
        Command::ApplyTimeSignatureWriteOps { .. } => "apply_time_signature_write_ops".to_string(),
        Command::SetAudioClipStretchMode {
            track_id, clip_id, ..
        } => format!(
            "set_audio_clip_stretch_mode({}:{})",
            track_id.get(),
            clip_id.get()
        ),
        Command::FreezeTrack { track_id, .. } => format!("freeze_track({})", track_id.get()),
        Command::UnfreezeTrack { track_id } => format!("unfreeze_track({})", track_id.get()),
        Command::BounceTrackInPlace { options, .. } => {
            format!("bounce_track_in_place({})", options.track_id.get())
        }
        Command::CreateGroupBus { bus_id, .. } => format!("create_group_bus({})", bus_id.get()),
        Command::DissolveGroupBus { bus_id, .. } => format!("dissolve_group_bus({})", bus_id.get()),
        Command::AssignGroupBusMembers { target_bus_id, .. } => {
            format!("assign_group_bus_members({})", target_bus_id.get())
        }
        Command::DetachGroupBusMembers { .. } => "detach_group_bus_members".to_string(),
        Command::SetGroupBusMix { bus_id, .. } => format!("set_group_bus_mix({})", bus_id.get()),
        Command::SetGroupBusMuteSolo { bus_id, .. } => {
            format!("set_group_bus_mute_solo({})", bus_id.get())
        }
        Command::ApplySessionCommand { .. } => "apply_session_command".to_string(),
        Command::ApplyArrangerCommand { .. } => "apply_arranger_command".to_string(),
        Command::ApplyFolderVcaCommand { .. } => "apply_folder_vca_command".to_string(),
        Command::ApplyCompingCommand { .. } => "apply_comping_command".to_string(),
        Command::ApplyStepSequencerCommand { .. } => "apply_step_sequencer_command".to_string(),
        Command::ApplyMidiFxCommand { command } => {
            format!("apply_midi_fx_command({})", command.track_id().get())
        }
        Command::ApplyGroovePoolCommand { .. } => "apply_groove_pool_command".to_string(),
        Command::ApplyAudioSlicingCommand { .. } => "apply_audio_slicing_command".to_string(),
        Command::CommitSessionToArrangement { .. } => "commit_session_to_arrangement".to_string(),
        Command::FlattenCompToTrack { .. } => "flatten_comp_to_track".to_string(),
        Command::BakeStepPatternToMidiClip { .. } => "bake_step_pattern_to_midi_clip".to_string(),
        Command::PrintMidiFxToClip { track_id, .. } => {
            format!("print_midi_fx_to_clip({})", track_id.get())
        }
        Command::SliceAudioToDrumPad {
            source_track_id,
            target_track_id,
            ..
        } => format!(
            "slice_audio_to_drum_pad({}->{})",
            source_track_id.get(),
            target_track_id.get()
        ),
        Command::ModFxStudio { .. } => "mod_fx_studio".to_string(),
        Command::DrumTriggerStudio { .. } => "drum_trigger_studio".to_string(),
    }
}
