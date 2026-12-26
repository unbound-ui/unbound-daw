use std::collections::{BTreeMap, VecDeque};
use std::num::NonZeroUsize;
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::diff::{ProjectDiff, compute_project_diff};
use crate::id::{ClipId, IdError, NoteId, PatchNodeId, ProjectRevision, TrackId, TransactionId};
use crate::model::{GainDb, MidiClip, MidiNote, ModelError, Pan, Project, Track};
use crate::patch::{NodeRegistry, NonEmptyString, ParamKey, ParamValue, PatchGraph};
use crate::preview::PreviewSession;
use crate::timebase::{Tick, TickDuration, Timebase};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Actor {
    Human,
    Agent,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HistoryConfig {
    pub max_undo_depth: NonZeroUsize,
}

impl HistoryConfig {
    pub fn new(max_undo_depth: usize) -> Result<Self, BusError> {
        let max_undo_depth =
            NonZeroUsize::new(max_undo_depth).ok_or(BusError::ZeroHistoryCapacity)?;
        Ok(Self { max_undo_depth })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum Command {
    RenameProject {
        name: NonEmptyString,
    },
    SetTimebase {
        timebase: Timebase,
    },
    AddTrack {
        track_id: TrackId,
        name: NonEmptyString,
        gain_db: GainDb,
        pan: Pan,
        patch: PatchGraph,
    },
    RemoveTrack {
        track_id: TrackId,
    },
    SetTrackParams {
        track_id: TrackId,
        name: Option<NonEmptyString>,
        mute: Option<bool>,
        solo: Option<bool>,
        gain_db: Option<GainDb>,
        pan: Option<Pan>,
    },
    ReplaceTrackPatch {
        track_id: TrackId,
        patch: PatchGraph,
    },
    SetPatchNodeParam {
        track_id: TrackId,
        node_id: PatchNodeId,
        key: ParamKey,
        value: ParamValue,
    },
    SetPatchNodeBypass {
        track_id: TrackId,
        node_id: PatchNodeId,
        bypass: bool,
    },
    AddMidiClip {
        track_id: TrackId,
        clip_id: ClipId,
        name: NonEmptyString,
        start: Tick,
        duration: TickDuration,
    },
    RemoveMidiClip {
        track_id: TrackId,
        clip_id: ClipId,
    },
    MoveMidiClip {
        track_id: TrackId,
        clip_id: ClipId,
        start: Tick,
        duration: TickDuration,
    },
    AddMidiNote {
        track_id: TrackId,
        clip_id: ClipId,
        note: MidiNote,
    },
    RemoveMidiNote {
        track_id: TrackId,
        clip_id: ClipId,
        note_id: NoteId,
    },
    UpdateMidiNote {
        track_id: TrackId,
        clip_id: ClipId,
        note: MidiNote,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Transaction {
    pub id: TransactionId,
    pub actor: Actor,
    pub label: NonEmptyString,
    pub commands: Vec<Command>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommitOutcome {
    pub transaction_id: TransactionId,
    pub actor: Actor,
    pub label: NonEmptyString,
    pub revision: ProjectRevision,
    pub diff: ProjectDiff,
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum BusError {
    #[error("transaction must contain at least one command")]
    EmptyTransaction,
    #[error("history capacity must be greater than zero")]
    ZeroHistoryCapacity,
    #[error("track {} not found", .0.get())]
    TrackNotFound(TrackId),
    #[error("track {} already exists", .0.get())]
    DuplicateTrackId(TrackId),
    #[error("clip {} not found on track {}", clip_id.get(), track_id.get())]
    ClipNotFound { track_id: TrackId, clip_id: ClipId },
    #[error("clip {} already exists on track {}", clip_id.get(), track_id.get())]
    DuplicateClipId { track_id: TrackId, clip_id: ClipId },
    #[error("note {} not found in clip {} on track {}", note_id.get(), clip_id.get(), track_id.get())]
    NoteNotFound {
        track_id: TrackId,
        clip_id: ClipId,
        note_id: NoteId,
    },
    #[error("note {} already exists in clip {} on track {}", note_id.get(), clip_id.get(), track_id.get())]
    DuplicateNoteId {
        track_id: TrackId,
        clip_id: ClipId,
        note_id: NoteId,
    },
    #[error("patch node {} not found on track {}", node_id.get(), track_id.get())]
    PatchNodeNotFound {
        track_id: TrackId,
        node_id: PatchNodeId,
    },
    #[error("undo history is empty")]
    NothingToUndo,
    #[error("redo history is empty")]
    NothingToRedo,
    #[error("preview base revision {} conflicts with current revision {}", expected.get(), actual.get())]
    BaseRevisionConflict {
        expected: ProjectRevision,
        actual: ProjectRevision,
    },
    #[error(transparent)]
    Id(#[from] IdError),
    #[error(transparent)]
    Model(#[from] ModelError),
}

#[derive(Debug, Clone)]
struct HistoryEntry {
    transaction_id: TransactionId,
    actor: Actor,
    label: NonEmptyString,
    snapshot: Arc<Project>,
}

#[derive(Debug, Clone)]
pub struct TransactionBus {
    current: Arc<Project>,
    undo_stack: VecDeque<HistoryEntry>,
    redo_stack: Vec<HistoryEntry>,
    history_config: HistoryConfig,
}

impl TransactionBus {
    pub fn new(
        initial: Project,
        history_config: HistoryConfig,
        registry: &dyn NodeRegistry,
    ) -> Result<Self, BusError> {
        initial.validate(registry)?;
        Ok(Self {
            current: Arc::new(initial),
            undo_stack: VecDeque::new(),
            redo_stack: Vec::new(),
            history_config,
        })
    }

    pub fn snapshot(&self) -> Arc<Project> {
        Arc::clone(&self.current)
    }

    pub fn revision(&self) -> ProjectRevision {
        self.current.revision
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

    pub fn dispatch(
        &mut self,
        tx: Transaction,
        registry: &dyn NodeRegistry,
    ) -> Result<CommitOutcome, BusError> {
        let (mut working, _) = apply_transaction_to_snapshot(&self.current, &tx, registry)?;
        let next_revision = self.current.revision.next()?;
        working.revision = next_revision;
        let diff = compute_project_diff(&self.current, &working);

        let previous = Arc::clone(&self.current);
        self.push_undo(HistoryEntry {
            transaction_id: tx.id,
            actor: tx.actor,
            label: tx.label.clone(),
            snapshot: previous,
        });
        self.redo_stack.clear();
        self.current = Arc::new(working);

        Ok(CommitOutcome {
            transaction_id: tx.id,
            actor: tx.actor,
            label: tx.label,
            revision: next_revision,
            diff,
        })
    }

    pub fn undo(&mut self) -> Result<CommitOutcome, BusError> {
        let entry = self.undo_stack.pop_back().ok_or(BusError::NothingToUndo)?;
        let next_revision = self.current.revision.next()?;
        let mut restored = (*entry.snapshot).clone();
        restored.revision = next_revision;
        let diff = compute_project_diff(&self.current, &restored);

        self.redo_stack.push(HistoryEntry {
            transaction_id: entry.transaction_id,
            actor: entry.actor,
            label: entry.label.clone(),
            snapshot: Arc::clone(&self.current),
        });
        self.current = Arc::new(restored);

        Ok(CommitOutcome {
            transaction_id: entry.transaction_id,
            actor: entry.actor,
            label: entry.label,
            revision: next_revision,
            diff,
        })
    }

    pub fn redo(&mut self) -> Result<CommitOutcome, BusError> {
        let entry = self.redo_stack.pop().ok_or(BusError::NothingToRedo)?;
        let next_revision = self.current.revision.next()?;
        let mut restored = (*entry.snapshot).clone();
        restored.revision = next_revision;
        let diff = compute_project_diff(&self.current, &restored);

        self.push_undo(HistoryEntry {
            transaction_id: entry.transaction_id,
            actor: entry.actor,
            label: entry.label.clone(),
            snapshot: Arc::clone(&self.current),
        });
        self.current = Arc::new(restored);

        Ok(CommitOutcome {
            transaction_id: entry.transaction_id,
            actor: entry.actor,
            label: entry.label,
            revision: next_revision,
            diff,
        })
    }

    pub fn begin_preview(
        &self,
        tx: Transaction,
        registry: &dyn NodeRegistry,
    ) -> Result<PreviewSession, BusError> {
        PreviewSession::from_transaction(Arc::clone(&self.current), tx, registry)
    }

    pub fn commit_preview(
        &mut self,
        session: PreviewSession,
        registry: &dyn NodeRegistry,
    ) -> Result<CommitOutcome, BusError> {
        if self.current.revision != session.base_revision() {
            return Err(BusError::BaseRevisionConflict {
                expected: session.base_revision(),
                actual: self.current.revision,
            });
        }
        let (candidate, tx_id, actor, label) = session.into_commit_parts();
        candidate.validate(registry)?;

        let next_revision = self.current.revision.next()?;
        let mut committed = (*candidate).clone();
        committed.revision = next_revision;
        let diff = compute_project_diff(&self.current, &committed);

        self.push_undo(HistoryEntry {
            transaction_id: tx_id,
            actor,
            label: label.clone(),
            snapshot: Arc::clone(&self.current),
        });
        self.redo_stack.clear();
        self.current = Arc::new(committed);

        Ok(CommitOutcome {
            transaction_id: tx_id,
            actor,
            label,
            revision: next_revision,
            diff,
        })
    }

    pub fn discard_preview(&self, session: PreviewSession) {
        drop(session);
    }

    fn push_undo(&mut self, entry: HistoryEntry) {
        self.undo_stack.push_back(entry);
        while self.undo_stack.len() > self.history_config.max_undo_depth.get() {
            self.undo_stack.pop_front();
        }
    }
}

pub(crate) fn apply_transaction_to_snapshot(
    base: &Project,
    tx: &Transaction,
    registry: &dyn NodeRegistry,
) -> Result<(Project, ProjectDiff), BusError> {
    if tx.commands.is_empty() {
        return Err(BusError::EmptyTransaction);
    }

    let mut working = base.clone();
    working.id_allocator.ensure_above(tx.id.get())?;

    for command in &tx.commands {
        apply_command(&mut working, command)?;
    }

    working.validate(registry)?;
    let diff = compute_project_diff(base, &working);
    Ok((working, diff))
}

fn apply_command(project: &mut Project, command: &Command) -> Result<(), BusError> {
    match command {
        Command::RenameProject { name } => {
            project.name = name.clone();
        }
        Command::SetTimebase { timebase } => {
            project.timebase = *timebase;
        }
        Command::AddTrack {
            track_id,
            name,
            gain_db,
            pan,
            patch,
        } => {
            if project.tracks.contains_key(track_id) {
                return Err(BusError::DuplicateTrackId(*track_id));
            }
            project.id_allocator.ensure_above(track_id.get())?;
            for &node_id in patch.nodes.keys() {
                project.id_allocator.ensure_above(node_id.get())?;
            }
            for &edge_id in patch.edges.keys() {
                project.id_allocator.ensure_above(edge_id.get())?;
            }
            project.tracks.insert(
                *track_id,
                Track {
                    id: *track_id,
                    name: name.clone(),
                    mute: false,
                    solo: false,
                    gain_db: *gain_db,
                    pan: *pan,
                    patch: patch.clone(),
                    clips: BTreeMap::new(),
                    extra_fields: BTreeMap::new(),
                },
            );
        }
        Command::RemoveTrack { track_id } => {
            project
                .tracks
                .remove(track_id)
                .ok_or(BusError::TrackNotFound(*track_id))?;
        }
        Command::SetTrackParams {
            track_id,
            name,
            mute,
            solo,
            gain_db,
            pan,
        } => {
            let track = project
                .tracks
                .get_mut(track_id)
                .ok_or(BusError::TrackNotFound(*track_id))?;
            if let Some(name) = name {
                track.name = name.clone();
            }
            if let Some(mute) = mute {
                track.mute = *mute;
            }
            if let Some(solo) = solo {
                track.solo = *solo;
            }
            if let Some(gain_db) = gain_db {
                track.gain_db = *gain_db;
            }
            if let Some(pan) = pan {
                track.pan = *pan;
            }
        }
        Command::ReplaceTrackPatch { track_id, patch } => {
            for &node_id in patch.nodes.keys() {
                project.id_allocator.ensure_above(node_id.get())?;
            }
            for &edge_id in patch.edges.keys() {
                project.id_allocator.ensure_above(edge_id.get())?;
            }
            let track = project
                .tracks
                .get_mut(track_id)
                .ok_or(BusError::TrackNotFound(*track_id))?;
            track.patch = patch.clone();
        }
        Command::SetPatchNodeParam {
            track_id,
            node_id,
            key,
            value,
        } => {
            let track = project
                .tracks
                .get_mut(track_id)
                .ok_or(BusError::TrackNotFound(*track_id))?;
            let node = track
                .patch
                .nodes
                .get_mut(node_id)
                .ok_or(BusError::PatchNodeNotFound {
                    track_id: *track_id,
                    node_id: *node_id,
                })?;
            node.params.insert(key.clone(), value.clone());
        }
        Command::SetPatchNodeBypass {
            track_id,
            node_id,
            bypass,
        } => {
            let track = project
                .tracks
                .get_mut(track_id)
                .ok_or(BusError::TrackNotFound(*track_id))?;
            let node = track
                .patch
                .nodes
                .get_mut(node_id)
                .ok_or(BusError::PatchNodeNotFound {
                    track_id: *track_id,
                    node_id: *node_id,
                })?;
            node.bypass = *bypass;
        }
        Command::AddMidiClip {
            track_id,
            clip_id,
            name,
            start,
            duration,
        } => {
            project.id_allocator.ensure_above(clip_id.get())?;
            let track = project
                .tracks
                .get_mut(track_id)
                .ok_or(BusError::TrackNotFound(*track_id))?;
            if track.clips.contains_key(clip_id) {
                return Err(BusError::DuplicateClipId {
                    track_id: *track_id,
                    clip_id: *clip_id,
                });
            }
            track.clips.insert(
                *clip_id,
                MidiClip {
                    id: *clip_id,
                    name: name.clone(),
                    start: *start,
                    duration: *duration,
                    notes: BTreeMap::new(),
                    extra_fields: BTreeMap::new(),
                },
            );
        }
        Command::RemoveMidiClip { track_id, clip_id } => {
            let track = project
                .tracks
                .get_mut(track_id)
                .ok_or(BusError::TrackNotFound(*track_id))?;
            track.clips.remove(clip_id).ok_or(BusError::ClipNotFound {
                track_id: *track_id,
                clip_id: *clip_id,
            })?;
        }
        Command::MoveMidiClip {
            track_id,
            clip_id,
            start,
            duration,
        } => {
            let track = project
                .tracks
                .get_mut(track_id)
                .ok_or(BusError::TrackNotFound(*track_id))?;
            let clip = track.clips.get_mut(clip_id).ok_or(BusError::ClipNotFound {
                track_id: *track_id,
                clip_id: *clip_id,
            })?;
            clip.start = *start;
            clip.duration = *duration;
        }
        Command::AddMidiNote {
            track_id,
            clip_id,
            note,
        } => {
            project.id_allocator.ensure_above(note.id.get())?;
            let track = project
                .tracks
                .get_mut(track_id)
                .ok_or(BusError::TrackNotFound(*track_id))?;
            let clip = track.clips.get_mut(clip_id).ok_or(BusError::ClipNotFound {
                track_id: *track_id,
                clip_id: *clip_id,
            })?;
            if clip.notes.contains_key(&note.id) {
                return Err(BusError::DuplicateNoteId {
                    track_id: *track_id,
                    clip_id: *clip_id,
                    note_id: note.id,
                });
            }
            clip.notes.insert(note.id, note.clone());
        }
        Command::RemoveMidiNote {
            track_id,
            clip_id,
            note_id,
        } => {
            let track = project
                .tracks
                .get_mut(track_id)
                .ok_or(BusError::TrackNotFound(*track_id))?;
            let clip = track.clips.get_mut(clip_id).ok_or(BusError::ClipNotFound {
                track_id: *track_id,
                clip_id: *clip_id,
            })?;
            clip.notes.remove(note_id).ok_or(BusError::NoteNotFound {
                track_id: *track_id,
                clip_id: *clip_id,
                note_id: *note_id,
            })?;
        }
        Command::UpdateMidiNote {
            track_id,
            clip_id,
            note,
        } => {
            let track = project
                .tracks
                .get_mut(track_id)
                .ok_or(BusError::TrackNotFound(*track_id))?;
            let clip = track.clips.get_mut(clip_id).ok_or(BusError::ClipNotFound {
                track_id: *track_id,
                clip_id: *clip_id,
            })?;
            if !clip.notes.contains_key(&note.id) {
                return Err(BusError::NoteNotFound {
                    track_id: *track_id,
                    clip_id: *clip_id,
                    note_id: note.id,
                });
            }
            clip.notes.insert(note.id, note.clone());
        }
    }
    Ok(())
}
