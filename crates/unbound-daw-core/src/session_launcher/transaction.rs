use std::collections::VecDeque;

use serde::{Deserialize, Serialize};

use crate::bus::Actor;
use crate::id::{TrackId, TransactionId};
use crate::model::Project;
use crate::patch::NonEmptyString;
use crate::timebase::{Tick, TimeSignature};

use super::engine::{
    SessionEvent, advance_to_tick, queue_launch_slot, queue_stop_track, stop_all_clips,
    trigger_scene,
};
use super::error::SessionLauncherError;
use super::persistence::{load_session_document, save_session_document, validate_session_document};
use super::recorder::{
    ArrangementCommitReceipt, ArrangementWritePlan, apply_write_plan, revert_write_plan,
};
use super::types::{
    FollowActionConfig, LaunchQuantize, SceneId, SessionDocument, SessionScene, SlotClipRef,
    SlotPlayState,
};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "command", rename_all = "snake_case")]
pub enum SessionCommand {
    AddScene {
        scene_id: Option<SceneId>,
        name: NonEmptyString,
        color_index: u8,
        bpm_override: Option<f64>,
        time_signature_override: Option<TimeSignature>,
    },
    RemoveScene {
        scene_id: SceneId,
    },
    UpdateScene {
        scene_id: SceneId,
        name: Option<NonEmptyString>,
        color_index: Option<u8>,
        bpm_override: Option<Option<f64>>,
        time_signature_override: Option<Option<TimeSignature>>,
    },
    ReorderScene {
        scene_id: SceneId,
        target_index: usize,
    },
    AssignSlotClip {
        track_id: TrackId,
        scene_id: SceneId,
        clip: SlotClipRef,
    },
    ClearSlotClip {
        track_id: TrackId,
        scene_id: SceneId,
    },
    SetSlotQuantize {
        track_id: TrackId,
        scene_id: SceneId,
        quantize: LaunchQuantize,
    },
    SetSlotFollowAction {
        track_id: TrackId,
        scene_id: SceneId,
        follow_action: FollowActionConfig,
    },
    SetGlobalQuantize {
        quantize: LaunchQuantize,
    },
    SetPrngSeed {
        seed: u64,
    },
    LaunchSlot {
        track_id: TrackId,
        scene_id: SceneId,
        current_tick: Tick,
        record_mode: bool,
    },
    StopTrack {
        track_id: TrackId,
        current_tick: Tick,
    },
    TriggerScene {
        scene_id: SceneId,
        current_tick: Tick,
    },
    StopAllClips {
        current_tick: Tick,
    },
    AdvanceToTick {
        target_tick: Tick,
    },
    CommitArrangementPlan {
        plan: ArrangementWritePlan,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SessionTransaction {
    pub actor: Actor,
    pub label: NonEmptyString,
    pub commands: Vec<SessionCommand>,
}

impl SessionTransaction {
    pub fn new(
        actor: Actor,
        label: NonEmptyString,
        commands: Vec<SessionCommand>,
    ) -> Result<Self, SessionLauncherError> {
        if commands.is_empty() {
            return Err(SessionLauncherError::EmptyTransaction);
        }
        Ok(Self {
            actor,
            label,
            commands,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionCommitOutcome {
    pub transaction_id: TransactionId,
    pub actor: Actor,
    pub label: NonEmptyString,
    pub events: Vec<SessionEvent>,
}

#[derive(Debug, Clone)]
struct SessionHistoryEntry {
    transaction_id: TransactionId,
    actor: Actor,
    label: NonEmptyString,
    before_doc: SessionDocument,
    after_doc: SessionDocument,
    committed_plans: Vec<ArrangementWritePlan>,
    commit_receipts: Vec<ArrangementCommitReceipt>,
    events: Vec<SessionEvent>,
}

#[derive(Debug, Clone)]
pub struct SessionHistory {
    max_depth: usize,
    undo_stack: VecDeque<SessionHistoryEntry>,
    redo_stack: Vec<SessionHistoryEntry>,
}

impl SessionHistory {
    pub fn new(max_depth: usize) -> Result<Self, SessionLauncherError> {
        if max_depth == 0 {
            return Err(SessionLauncherError::ZeroHistoryDepth);
        }
        Ok(Self {
            max_depth,
            undo_stack: VecDeque::new(),
            redo_stack: Vec::new(),
        })
    }

    pub fn can_undo(&self) -> bool {
        !self.undo_stack.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo_stack.is_empty()
    }

    pub fn undo_depth(&self) -> usize {
        self.undo_stack.len()
    }

    pub fn redo_depth(&self) -> usize {
        self.redo_stack.len()
    }

    pub fn commit(
        &mut self,
        project: &mut Project,
        transaction: SessionTransaction,
    ) -> Result<SessionCommitOutcome, SessionLauncherError> {
        if transaction.commands.is_empty() {
            return Err(SessionLauncherError::EmptyTransaction);
        }

        let before_doc = load_session_document(project)?;
        let mut working_project = project.clone();
        let mut working_doc = before_doc.clone();
        let tempo_map = working_project.effective_tempo_map();

        let mut events = Vec::new();
        let mut committed_plans = Vec::new();
        let mut commit_receipts = Vec::new();

        for command in &transaction.commands {
            let cmd_events = apply_single_command(
                &mut working_project,
                &mut working_doc,
                &tempo_map,
                command,
                &mut committed_plans,
                &mut commit_receipts,
            )?;
            events.extend(cmd_events);
        }

        validate_session_document(&working_doc)?;
        save_session_document(&mut working_project, &working_doc)?;
        let transaction_id = working_project.id_allocator.allocate_transaction()?;

        *project = working_project;

        let entry = SessionHistoryEntry {
            transaction_id,
            actor: transaction.actor,
            label: transaction.label.clone(),
            before_doc,
            after_doc: working_doc,
            committed_plans,
            commit_receipts,
            events: events.clone(),
        };

        if self.undo_stack.len() == self.max_depth {
            self.undo_stack.pop_front();
        }
        self.undo_stack.push_back(entry);
        self.redo_stack.clear();

        Ok(SessionCommitOutcome {
            transaction_id,
            actor: transaction.actor,
            label: transaction.label,
            events,
        })
    }

    pub fn undo(
        &mut self,
        project: &mut Project,
    ) -> Result<SessionCommitOutcome, SessionLauncherError> {
        let Some(entry) = self.undo_stack.pop_back() else {
            return Err(SessionLauncherError::NothingToUndo);
        };

        for receipt in entry.commit_receipts.iter().rev() {
            revert_write_plan(project, receipt)?;
        }
        save_session_document(project, &entry.before_doc)?;

        let outcome = SessionCommitOutcome {
            transaction_id: entry.transaction_id,
            actor: entry.actor,
            label: entry.label.clone(),
            events: entry.events.clone(),
        };
        self.redo_stack.push(entry);
        Ok(outcome)
    }

    pub fn redo(
        &mut self,
        project: &mut Project,
    ) -> Result<SessionCommitOutcome, SessionLauncherError> {
        let Some(mut entry) = self.redo_stack.pop() else {
            return Err(SessionLauncherError::NothingToRedo);
        };

        let mut working_project = project.clone();
        let mut new_receipts = Vec::with_capacity(entry.committed_plans.len());
        for plan in &entry.committed_plans {
            new_receipts.push(apply_write_plan(&mut working_project, plan)?);
        }
        save_session_document(&mut working_project, &entry.after_doc)?;
        *project = working_project;

        entry.commit_receipts = new_receipts;
        let outcome = SessionCommitOutcome {
            transaction_id: entry.transaction_id,
            actor: entry.actor,
            label: entry.label.clone(),
            events: entry.events.clone(),
        };
        if self.undo_stack.len() == self.max_depth {
            self.undo_stack.pop_front();
        }
        self.undo_stack.push_back(entry);
        Ok(outcome)
    }
}

fn apply_single_command(
    project: &mut Project,
    doc: &mut SessionDocument,
    tempo_map: &crate::tempo_map::TempoMap,
    command: &SessionCommand,
    committed_plans: &mut Vec<ArrangementWritePlan>,
    commit_receipts: &mut Vec<ArrangementCommitReceipt>,
) -> Result<Vec<SessionEvent>, SessionLauncherError> {
    match command {
        SessionCommand::AddScene {
            scene_id,
            name,
            color_index,
            bpm_override,
            time_signature_override,
        } => {
            let id = match scene_id {
                Some(explicit) => {
                    if doc.scene(*explicit).is_some() {
                        return Err(SessionLauncherError::DuplicateSceneId(*explicit));
                    }
                    doc.ensure_scene_id_above(*explicit)?;
                    *explicit
                }
                None => doc.allocate_scene_id()?,
            };
            let scene = SessionScene {
                id,
                name: name.clone(),
                color_index: *color_index,
                bpm_override: *bpm_override,
                time_signature_override: *time_signature_override,
                extra_fields: std::collections::BTreeMap::new(),
            };
            scene.validate()?;
            let index = doc.scenes.len();
            doc.scenes.push(scene);
            Ok(vec![SessionEvent::SceneAdded {
                scene_id: id,
                index,
            }])
        }
        SessionCommand::RemoveScene { scene_id } => {
            let Some(pos) = doc.scene_index(*scene_id) else {
                return Err(SessionLauncherError::SceneNotFound(*scene_id));
            };
            doc.scenes.remove(pos);
            doc.slots.retain(|slot| slot.scene_id != *scene_id);
            for state in doc.track_states.values_mut() {
                if state.active_scene_id == Some(*scene_id) {
                    state.active_scene_id = None;
                    state.active_started_tick = None;
                    state.active_is_recording = false;
                    state.follow_action_armed_tick = None;
                }
                if let Some(super::types::QueuedTrackAction::Launch {
                    scene_id: queued_scene,
                    ..
                }) = state.queued_action
                    && queued_scene == *scene_id
                {
                    state.queued_action = None;
                }
            }
            Ok(vec![SessionEvent::SceneRemoved {
                scene_id: *scene_id,
            }])
        }
        SessionCommand::UpdateScene {
            scene_id,
            name,
            color_index,
            bpm_override,
            time_signature_override,
        } => {
            let Some(scene) = doc.scene_mut(*scene_id) else {
                return Err(SessionLauncherError::SceneNotFound(*scene_id));
            };
            if let Some(new_name) = name {
                scene.name = new_name.clone();
            }
            if let Some(new_color) = color_index {
                scene.color_index = *new_color;
            }
            if let Some(new_bpm) = bpm_override {
                scene.bpm_override = *new_bpm;
            }
            if let Some(new_ts) = time_signature_override {
                scene.time_signature_override = *new_ts;
            }
            scene.validate()?;
            Ok(vec![SessionEvent::SceneUpdated {
                scene_id: *scene_id,
            }])
        }
        SessionCommand::ReorderScene {
            scene_id,
            target_index,
        } => {
            let len = doc.scenes.len();
            if *target_index >= len {
                return Err(SessionLauncherError::SceneIndexOutOfBounds {
                    index: *target_index,
                    len,
                });
            }
            let Some(from_index) = doc.scene_index(*scene_id) else {
                return Err(SessionLauncherError::SceneNotFound(*scene_id));
            };
            let scene = doc.scenes.remove(from_index);
            doc.scenes.insert(*target_index, scene);
            Ok(vec![SessionEvent::SceneReordered {
                scene_id: *scene_id,
                from_index,
                to_index: *target_index,
            }])
        }
        SessionCommand::AssignSlotClip {
            track_id,
            scene_id,
            clip,
        } => {
            if doc.scene(*scene_id).is_none() {
                return Err(SessionLauncherError::SceneNotFound(*scene_id));
            }
            clip.validate()?;
            let slot = doc.ensure_slot_mut(*track_id, *scene_id);
            slot.clip = Some(clip.clone());
            Ok(vec![SessionEvent::SlotAssigned {
                track_id: *track_id,
                scene_id: *scene_id,
            }])
        }
        SessionCommand::ClearSlotClip { track_id, scene_id } => {
            if doc.scene(*scene_id).is_none() {
                return Err(SessionLauncherError::SceneNotFound(*scene_id));
            }
            if let Some(slot) = doc.slot_mut(*track_id, *scene_id) {
                slot.clip = None;
                slot.play_state = SlotPlayState::Stopped;
            }
            if let Some(state) = doc.track_states.get_mut(track_id) {
                if state.active_scene_id == Some(*scene_id) {
                    state.active_scene_id = None;
                    state.active_started_tick = None;
                    state.active_is_recording = false;
                    state.follow_action_armed_tick = None;
                }
                if let Some(super::types::QueuedTrackAction::Launch {
                    scene_id: queued_scene,
                    ..
                }) = state.queued_action
                    && queued_scene == *scene_id
                {
                    state.queued_action = None;
                }
            }
            Ok(vec![SessionEvent::SlotCleared {
                track_id: *track_id,
                scene_id: *scene_id,
            }])
        }
        SessionCommand::SetSlotQuantize {
            track_id,
            scene_id,
            quantize,
        } => {
            if doc.scene(*scene_id).is_none() {
                return Err(SessionLauncherError::SceneNotFound(*scene_id));
            }
            let slot = doc.ensure_slot_mut(*track_id, *scene_id);
            slot.quantize = *quantize;
            Ok(vec![SessionEvent::SlotConfigUpdated {
                track_id: *track_id,
                scene_id: *scene_id,
            }])
        }
        SessionCommand::SetSlotFollowAction {
            track_id,
            scene_id,
            follow_action,
        } => {
            if doc.scene(*scene_id).is_none() {
                return Err(SessionLauncherError::SceneNotFound(*scene_id));
            }
            follow_action.validate()?;
            let slot = doc.ensure_slot_mut(*track_id, *scene_id);
            slot.follow_action = *follow_action;
            Ok(vec![SessionEvent::SlotConfigUpdated {
                track_id: *track_id,
                scene_id: *scene_id,
            }])
        }
        SessionCommand::SetGlobalQuantize { quantize } => {
            if *quantize == LaunchQuantize::Global {
                return Err(SessionLauncherError::InvalidGlobalQuantize);
            }
            doc.global_quantize = *quantize;
            Ok(vec![SessionEvent::GlobalQuantizeUpdated {
                quantize: *quantize,
            }])
        }
        SessionCommand::SetPrngSeed { seed } => {
            doc.prng_seed = *seed;
            doc.prng_step = 0;
            Ok(vec![SessionEvent::PrngSeedUpdated { seed: *seed }])
        }
        SessionCommand::LaunchSlot {
            track_id,
            scene_id,
            current_tick,
            record_mode,
        } => queue_launch_slot(
            doc,
            *track_id,
            *scene_id,
            *current_tick,
            tempo_map,
            *record_mode,
        ),
        SessionCommand::StopTrack {
            track_id,
            current_tick,
        } => queue_stop_track(doc, *track_id, *current_tick, tempo_map),
        SessionCommand::TriggerScene {
            scene_id,
            current_tick,
        } => trigger_scene(doc, *scene_id, *current_tick, tempo_map),
        SessionCommand::StopAllClips { current_tick } => {
            stop_all_clips(doc, *current_tick, tempo_map)
        }
        SessionCommand::AdvanceToTick { target_tick } => {
            advance_to_tick(doc, *target_tick, tempo_map)
        }
        SessionCommand::CommitArrangementPlan { plan } => {
            let receipt = apply_write_plan(project, plan)?;
            let written_midi_clips = receipt.created_midi_clips.len();
            let written_audio_clips = receipt.created_audio_clips.len();
            committed_plans.push(plan.clone());
            commit_receipts.push(receipt);
            Ok(vec![SessionEvent::RecordingCommitted {
                written_midi_clips,
                written_audio_clips,
            }])
        }
    }
}
