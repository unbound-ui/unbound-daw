mod audio_midi;
mod automation;
mod clips_notes;
mod track_mixer;

use std::collections::BTreeMap;

use unbound_daw_core::bus::{Actor, Command, Transaction};
use unbound_daw_core::id::{IdAllocator, TrackId};
use unbound_daw_core::model::{GainDb, Pan, Project};
use unbound_daw_core::patch::{NodeKindId, NonEmptyString, PatchGraph, PatchNode};
use unbound_daw_dsp::NODE_KIND_OUTPUT;

use crate::views::viewmodel::ViewModelError;
pub use crate::views::viewmodel::WorkspaceAction;

pub(super) fn get_track<'a>(
    project: &'a Project,
    track_id: &TrackId,
) -> Result<&'a unbound_daw_core::model::Track, ViewModelError> {
    project
        .tracks
        .get(track_id)
        .ok_or(ViewModelError::TrackNotFound)
}

pub(super) fn make_transaction(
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

pub(super) fn build_minimal_output_patch(
    alloc: &mut IdAllocator,
) -> Result<PatchGraph, ViewModelError> {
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
pub(super) struct TrackParamPatch {
    pub mute: Option<bool>,
    pub solo: Option<bool>,
    pub gain_db: Option<GainDb>,
    pub pan: Option<Pan>,
}

pub(super) fn track_params_tx(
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

    if let Some(res) = automation::compile_automation_action(project, &mut alloc, action, actor) {
        return res;
    }
    if let Some(res) = track_mixer::compile_track_mixer_action(project, &mut alloc, action, actor) {
        return res;
    }
    if let Some(res) = clips_notes::compile_clips_notes_action(project, &mut alloc, action, actor) {
        return res;
    }
    if let Some(res) = audio_midi::compile_audio_midi_action(project, &mut alloc, action, actor) {
        return res;
    }
    Ok(None)
}
