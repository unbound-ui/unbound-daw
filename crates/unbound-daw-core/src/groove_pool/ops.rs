use crate::id::ClipId;
use crate::model::Project;

use super::presets::factory_groove_presets;
use super::types::{
    GROOVE_POOL_EXTENSION_KEY, GrooveBinding, GroovePoolCommand, GroovePoolError, GroovePoolState,
    GroovePoolUndoRecord, GrooveTemplate,
};
use super::validate::{
    ensure_track_not_frozen, validate_groove_binding, validate_groove_pool_state,
    validate_groove_template,
};

pub fn load_project_groove_pool(project: &Project) -> Result<GroovePoolState, GroovePoolError> {
    let Some(raw) = project.extra_fields.get(GROOVE_POOL_EXTENSION_KEY) else {
        return Ok(GroovePoolState::default());
    };
    let state: GroovePoolState = serde_json::from_value(raw.clone()).map_err(|err| {
        GroovePoolError::InvalidExtensionPayload {
            reason: err.to_string(),
        }
    })?;
    validate_groove_pool_state(project, &state)?;
    Ok(state)
}

pub fn store_project_groove_pool(
    project: &mut Project,
    state: &GroovePoolState,
) -> Result<(), GroovePoolError> {
    validate_groove_pool_state(project, state)?;
    if state.is_empty() {
        project.extra_fields.remove(GROOVE_POOL_EXTENSION_KEY);
    } else {
        let value = serde_json::to_value(state).map_err(|err| {
            GroovePoolError::InvalidExtensionPayload {
                reason: err.to_string(),
            }
        })?;
        project
            .extra_fields
            .insert(GROOVE_POOL_EXTENSION_KEY.to_string(), value);
    }
    Ok(())
}

pub fn clip_groove_binding(
    project: &Project,
    clip_id: ClipId,
) -> Result<Option<GrooveBinding>, GroovePoolError> {
    let state = load_project_groove_pool(project)?;
    Ok(state.bindings.get(&clip_id).cloned())
}

pub fn resolve_clip_groove_template(
    project: &Project,
    clip_id: ClipId,
) -> Result<Option<(GrooveBinding, GrooveTemplate)>, GroovePoolError> {
    let state = load_project_groove_pool(project)?;
    let Some(binding) = state.bindings.get(&clip_id).cloned() else {
        return Ok(None);
    };
    let template = state
        .templates
        .get(&binding.groove_id)
        .cloned()
        .ok_or_else(|| GroovePoolError::TemplateNotFound(binding.groove_id.to_string()))?;
    Ok(Some((binding, template)))
}

pub fn apply_groove_pool_command(
    project: &mut Project,
    command: &GroovePoolCommand,
) -> Result<GroovePoolUndoRecord, GroovePoolError> {
    let before_state = load_project_groove_pool(project)?;
    let mut after_state = before_state.clone();

    match command {
        GroovePoolCommand::LoadFactoryPresets => {
            for preset in factory_groove_presets() {
                after_state
                    .templates
                    .entry(preset.id.clone())
                    .or_insert(preset);
            }
        }
        GroovePoolCommand::UpsertTemplate { template } => {
            validate_groove_template(template)?;
            after_state
                .templates
                .insert(template.id.clone(), template.clone());
        }
        GroovePoolCommand::RemoveTemplate { groove_id } => {
            if !after_state.templates.contains_key(groove_id) {
                return Err(GroovePoolError::TemplateNotFound(groove_id.to_string()));
            }
            if let Some((&clip_id, _)) = after_state
                .bindings
                .iter()
                .find(|(_, binding)| &binding.groove_id == groove_id)
            {
                return Err(GroovePoolError::TemplateInUse {
                    groove_id: groove_id.to_string(),
                    clip_id,
                });
            }
            after_state.templates.remove(groove_id);
        }
        GroovePoolCommand::BindClip {
            track_id,
            clip_id,
            binding,
        } => {
            ensure_track_not_frozen(project, *track_id)?;
            let track = project
                .tracks
                .get(track_id)
                .ok_or(GroovePoolError::TrackNotFound(*track_id))?;
            if !track.clips.contains_key(clip_id) {
                return Err(GroovePoolError::ClipNotFound {
                    track_id: *track_id,
                    clip_id: *clip_id,
                });
            }
            validate_groove_binding(binding)?;
            if !after_state.templates.contains_key(&binding.groove_id) {
                return Err(GroovePoolError::TemplateNotFound(
                    binding.groove_id.to_string(),
                ));
            }
            after_state.bindings.insert(*clip_id, binding.clone());
        }
        GroovePoolCommand::UnbindClip { track_id, clip_id } => {
            ensure_track_not_frozen(project, *track_id)?;
            let track = project
                .tracks
                .get(track_id)
                .ok_or(GroovePoolError::TrackNotFound(*track_id))?;
            if !track.clips.contains_key(clip_id) {
                return Err(GroovePoolError::ClipNotFound {
                    track_id: *track_id,
                    clip_id: *clip_id,
                });
            }
            after_state.bindings.remove(clip_id);
        }
    }

    store_project_groove_pool(project, &after_state)?;
    Ok(GroovePoolUndoRecord {
        before_state,
        after_state,
    })
}

pub fn undo_groove_pool_record(
    project: &mut Project,
    record: &GroovePoolUndoRecord,
) -> Result<(), GroovePoolError> {
    store_project_groove_pool(project, &record.before_state)
}

pub fn redo_groove_pool_record(
    project: &mut Project,
    record: &GroovePoolUndoRecord,
) -> Result<(), GroovePoolError> {
    store_project_groove_pool(project, &record.after_state)
}

#[derive(Debug, Clone, Default)]
pub struct GroovePoolHistory {
    undo_stack: Vec<GroovePoolUndoRecord>,
    redo_stack: Vec<GroovePoolUndoRecord>,
}

impl GroovePoolHistory {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn execute(
        &mut self,
        project: &mut Project,
        command: &GroovePoolCommand,
    ) -> Result<(), GroovePoolError> {
        let record = apply_groove_pool_command(project, command)?;
        self.undo_stack.push(record);
        self.redo_stack.clear();
        Ok(())
    }

    pub fn undo(&mut self, project: &mut Project) -> Result<bool, GroovePoolError> {
        let Some(record) = self.undo_stack.pop() else {
            return Ok(false);
        };
        if let Err(err) = undo_groove_pool_record(project, &record) {
            self.undo_stack.push(record);
            return Err(err);
        }
        self.redo_stack.push(record);
        Ok(true)
    }

    pub fn redo(&mut self, project: &mut Project) -> Result<bool, GroovePoolError> {
        let Some(record) = self.redo_stack.pop() else {
            return Ok(false);
        };
        if let Err(err) = redo_groove_pool_record(project, &record) {
            self.redo_stack.push(record);
            return Err(err);
        }
        self.undo_stack.push(record);
        Ok(true)
    }

    pub fn can_undo(&self) -> bool {
        !self.undo_stack.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo_stack.is_empty()
    }

    pub fn clear(&mut self) {
        self.undo_stack.clear();
        self.redo_stack.clear();
    }
}
