use std::collections::BTreeMap;

use unbound_daw_core::id::ProjectRevision;
use unbound_daw_core::model::Project;
use unbound_daw_core::sampler_mastering::{
    ProjectSamplerMasteringState, SamplerMasteringUndoRecord, load_project_sampler_mastering,
};

#[derive(Debug, Clone, Default)]
pub struct SamplerMasteringStore {
    current_state: ProjectSamplerMasteringState,
    revision_states: BTreeMap<ProjectRevision, ProjectSamplerMasteringState>,
    undo_records: Vec<SamplerMasteringUndoRecord>,
}

impl SamplerMasteringStore {
    pub fn from_project(project: &Project) -> Self {
        let initial = load_project_sampler_mastering(project).unwrap_or_default();
        let mut revision_states = BTreeMap::new();
        revision_states.insert(project.revision, initial.clone());
        Self {
            current_state: initial,
            revision_states,
            undo_records: Vec::new(),
        }
    }

    pub fn current_state(&self) -> &ProjectSamplerMasteringState {
        &self.current_state
    }

    pub fn state_at_revision(
        &self,
        revision: ProjectRevision,
    ) -> Option<&ProjectSamplerMasteringState> {
        if let Some(exact) = self.revision_states.get(&revision) {
            return Some(exact);
        }
        self.revision_states
            .range(..=revision)
            .next_back()
            .map(|(_, state)| state)
    }

    pub fn recorded_revisions(&self) -> Vec<u64> {
        self.revision_states.keys().map(|rev| rev.get()).collect()
    }

    pub fn last_previous_revision(&self) -> Option<ProjectRevision> {
        self.undo_records.last().map(|rec| rec.previous_revision)
    }

    pub fn record_commit(
        &mut self,
        revision: ProjectRevision,
        state: ProjectSamplerMasteringState,
        record: SamplerMasteringUndoRecord,
    ) {
        self.current_state = state.clone();
        self.revision_states.insert(revision, state);
        self.undo_records.push(record);
    }

    pub fn record_rollback(
        &mut self,
        revision: ProjectRevision,
        restored_state: ProjectSamplerMasteringState,
    ) {
        self.current_state = restored_state.clone();
        self.revision_states.insert(revision, restored_state);
    }
}
