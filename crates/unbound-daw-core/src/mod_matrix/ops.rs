use crate::id::TrackId;
use crate::model::Project;

use super::types::{
    MAX_MOD_ROUTE_DEPTH, MAX_TRACK_MOD_ROUTES, MAX_TRACK_MOD_SOURCES, MIN_MOD_ROUTE_DEPTH,
    MOD_MATRIX_EXTENSION_KEY, ModMatrixCommand, ModMatrixError, ModMatrixUndoRecord,
    ProjectModMatrixState, TrackModMatrixSpec,
};
use super::validate::{
    ensure_track_not_frozen, find_referencing_routes, validate_finite_range,
    validate_project_mod_matrix,
};

pub fn load_project_mod_matrix(project: &Project) -> Result<ProjectModMatrixState, ModMatrixError> {
    let Some(raw) = project.extra_fields.get(MOD_MATRIX_EXTENSION_KEY) else {
        return Ok(ProjectModMatrixState::default());
    };
    let state: ProjectModMatrixState = serde_json::from_value(raw.clone()).map_err(|err| {
        ModMatrixError::InvalidExtensionPayload {
            reason: err.to_string(),
        }
    })?;
    validate_project_mod_matrix(project, &state)?;
    Ok(state)
}

pub fn store_project_mod_matrix(
    project: &mut Project,
    state: &ProjectModMatrixState,
) -> Result<(), ModMatrixError> {
    let mut normalized = state.clone();
    normalized.prune_empty_tracks();
    validate_project_mod_matrix(project, &normalized)?;
    if normalized.is_empty() {
        project.extra_fields.remove(MOD_MATRIX_EXTENSION_KEY);
    } else {
        let value = serde_json::to_value(&normalized).map_err(|err| {
            ModMatrixError::InvalidExtensionPayload {
                reason: err.to_string(),
            }
        })?;
        project
            .extra_fields
            .insert(MOD_MATRIX_EXTENSION_KEY.to_string(), value);
    }
    Ok(())
}

pub fn track_mod_matrix(
    project: &Project,
    track_id: TrackId,
) -> Result<Option<TrackModMatrixSpec>, ModMatrixError> {
    let state = load_project_mod_matrix(project)?;
    Ok(state.tracks.get(&track_id).cloned())
}

pub fn apply_mod_matrix_command(
    project: &mut Project,
    command: &ModMatrixCommand,
) -> Result<ModMatrixUndoRecord, ModMatrixError> {
    let before_state = load_project_mod_matrix(project)?;
    let track_id = command_track_id(command);
    ensure_track_not_frozen(project, track_id)?;

    let mut after_state = before_state.clone();

    match command {
        ModMatrixCommand::AddSource { track_id, source } => {
            let matrix = after_state
                .tracks
                .entry(*track_id)
                .or_insert_with(|| TrackModMatrixSpec::new(*track_id));
            if matrix.sources.contains_key(&source.id) {
                return Err(ModMatrixError::DuplicateSourceId {
                    track_id: *track_id,
                    source_id: source.id,
                });
            }
            if matrix.sources.len() >= MAX_TRACK_MOD_SOURCES {
                return Err(ModMatrixError::SourceLimitExceeded {
                    track_id: *track_id,
                    count: matrix.sources.len() + 1,
                    max: MAX_TRACK_MOD_SOURCES,
                });
            }
            matrix.sources.insert(source.id, source.clone());
        }
        ModMatrixCommand::UpdateSource { track_id, source } => {
            let matrix =
                after_state
                    .tracks
                    .get_mut(track_id)
                    .ok_or(ModMatrixError::SourceNotFound {
                        track_id: *track_id,
                        source_id: source.id,
                    })?;
            if !matrix.sources.contains_key(&source.id) {
                return Err(ModMatrixError::SourceNotFound {
                    track_id: *track_id,
                    source_id: source.id,
                });
            }
            matrix.sources.insert(source.id, source.clone());
        }
        ModMatrixCommand::RemoveSource {
            track_id,
            source_id,
            cascade_routes,
        } => {
            let matrix =
                after_state
                    .tracks
                    .get_mut(track_id)
                    .ok_or(ModMatrixError::SourceNotFound {
                        track_id: *track_id,
                        source_id: *source_id,
                    })?;
            if !matrix.sources.contains_key(source_id) {
                return Err(ModMatrixError::SourceNotFound {
                    track_id: *track_id,
                    source_id: *source_id,
                });
            }
            let referencing = find_referencing_routes(matrix, *source_id);
            if !referencing.is_empty() && !cascade_routes {
                return Err(ModMatrixError::SourceInUseByRoutes {
                    track_id: *track_id,
                    source_id: *source_id,
                    route_ids: referencing,
                });
            }
            matrix.sources.remove(source_id);
            if *cascade_routes {
                matrix
                    .routes
                    .retain(|_, route| route.source_id != *source_id);
                for route in matrix.routes.values_mut() {
                    if route.via_source_id == Some(*source_id) {
                        route.via_source_id = None;
                    }
                }
            }
        }
        ModMatrixCommand::SetSourceEnabled {
            track_id,
            source_id,
            enabled,
        } => {
            let matrix =
                after_state
                    .tracks
                    .get_mut(track_id)
                    .ok_or(ModMatrixError::SourceNotFound {
                        track_id: *track_id,
                        source_id: *source_id,
                    })?;
            let source =
                matrix
                    .sources
                    .get_mut(source_id)
                    .ok_or(ModMatrixError::SourceNotFound {
                        track_id: *track_id,
                        source_id: *source_id,
                    })?;
            source.enabled = *enabled;
        }
        ModMatrixCommand::AddRoute { track_id, route } => {
            let matrix = after_state
                .tracks
                .entry(*track_id)
                .or_insert_with(|| TrackModMatrixSpec::new(*track_id));
            if matrix.routes.contains_key(&route.id) {
                return Err(ModMatrixError::DuplicateRouteId {
                    track_id: *track_id,
                    route_id: route.id,
                });
            }
            if matrix.routes.len() >= MAX_TRACK_MOD_ROUTES {
                return Err(ModMatrixError::RouteLimitExceeded {
                    track_id: *track_id,
                    count: matrix.routes.len() + 1,
                    max: MAX_TRACK_MOD_ROUTES,
                });
            }
            matrix.routes.insert(route.id, route.clone());
        }
        ModMatrixCommand::UpdateRoute { track_id, route } => {
            let matrix =
                after_state
                    .tracks
                    .get_mut(track_id)
                    .ok_or(ModMatrixError::RouteNotFound {
                        track_id: *track_id,
                        route_id: route.id,
                    })?;
            if !matrix.routes.contains_key(&route.id) {
                return Err(ModMatrixError::RouteNotFound {
                    track_id: *track_id,
                    route_id: route.id,
                });
            }
            matrix.routes.insert(route.id, route.clone());
        }
        ModMatrixCommand::RemoveRoute { track_id, route_id } => {
            let matrix =
                after_state
                    .tracks
                    .get_mut(track_id)
                    .ok_or(ModMatrixError::RouteNotFound {
                        track_id: *track_id,
                        route_id: *route_id,
                    })?;
            if matrix.routes.remove(route_id).is_none() {
                return Err(ModMatrixError::RouteNotFound {
                    track_id: *track_id,
                    route_id: *route_id,
                });
            }
        }
        ModMatrixCommand::SetRouteDepth {
            track_id,
            route_id,
            depth,
        } => {
            validate_finite_range(
                "route.depth",
                *depth,
                MIN_MOD_ROUTE_DEPTH,
                MAX_MOD_ROUTE_DEPTH,
            )?;
            let matrix =
                after_state
                    .tracks
                    .get_mut(track_id)
                    .ok_or(ModMatrixError::RouteNotFound {
                        track_id: *track_id,
                        route_id: *route_id,
                    })?;
            let route = matrix
                .routes
                .get_mut(route_id)
                .ok_or(ModMatrixError::RouteNotFound {
                    track_id: *track_id,
                    route_id: *route_id,
                })?;
            route.depth = *depth;
        }
        ModMatrixCommand::SetRouteEnabled {
            track_id,
            route_id,
            enabled,
        } => {
            let matrix =
                after_state
                    .tracks
                    .get_mut(track_id)
                    .ok_or(ModMatrixError::RouteNotFound {
                        track_id: *track_id,
                        route_id: *route_id,
                    })?;
            let route = matrix
                .routes
                .get_mut(route_id)
                .ok_or(ModMatrixError::RouteNotFound {
                    track_id: *track_id,
                    route_id: *route_id,
                })?;
            route.enabled = *enabled;
        }
        ModMatrixCommand::ClearTrackMatrix { track_id } => {
            after_state.tracks.remove(track_id);
        }
    }

    after_state.prune_empty_tracks();
    validate_project_mod_matrix(project, &after_state)?;

    let encoded = if after_state.is_empty() {
        None
    } else {
        Some(serde_json::to_value(&after_state).map_err(|err| {
            ModMatrixError::InvalidExtensionPayload {
                reason: err.to_string(),
            }
        })?)
    };

    let previous_revision = project.revision;
    let next_revision = previous_revision
        .next()
        .map_err(|_| ModMatrixError::RevisionOverflow)?;

    match encoded {
        Some(value) => {
            project
                .extra_fields
                .insert(MOD_MATRIX_EXTENSION_KEY.to_string(), value);
        }
        None => {
            project.extra_fields.remove(MOD_MATRIX_EXTENSION_KEY);
        }
    }
    project.revision = next_revision;

    Ok(ModMatrixUndoRecord {
        track_id,
        command: command.clone(),
        previous_revision,
        next_revision,
        before_state,
        after_state,
    })
}

pub fn undo_mod_matrix_record(
    project: &mut Project,
    record: &ModMatrixUndoRecord,
) -> Result<(), ModMatrixError> {
    ensure_track_not_frozen(project, record.track_id)?;
    store_project_mod_matrix(project, &record.before_state)?;
    project.revision = record.previous_revision;
    Ok(())
}

pub fn redo_mod_matrix_record(
    project: &mut Project,
    record: &ModMatrixUndoRecord,
) -> Result<(), ModMatrixError> {
    ensure_track_not_frozen(project, record.track_id)?;
    store_project_mod_matrix(project, &record.after_state)?;
    project.revision = record.next_revision;
    Ok(())
}

#[derive(Debug, Clone, Default)]
pub struct ModMatrixHistory {
    undo_stack: Vec<ModMatrixUndoRecord>,
    redo_stack: Vec<ModMatrixUndoRecord>,
}

impl ModMatrixHistory {
    pub const fn new() -> Self {
        Self {
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
        }
    }

    pub fn apply(
        &mut self,
        project: &mut Project,
        command: &ModMatrixCommand,
    ) -> Result<ModMatrixUndoRecord, ModMatrixError> {
        let record = apply_mod_matrix_command(project, command)?;
        self.undo_stack.push(record.clone());
        self.redo_stack.clear();
        Ok(record)
    }

    pub fn undo(
        &mut self,
        project: &mut Project,
    ) -> Result<Option<ModMatrixUndoRecord>, ModMatrixError> {
        let Some(record) = self.undo_stack.last().cloned() else {
            return Ok(None);
        };
        undo_mod_matrix_record(project, &record)?;
        self.undo_stack.pop();
        self.redo_stack.push(record.clone());
        Ok(Some(record))
    }

    pub fn redo(
        &mut self,
        project: &mut Project,
    ) -> Result<Option<ModMatrixUndoRecord>, ModMatrixError> {
        let Some(record) = self.redo_stack.last().cloned() else {
            return Ok(None);
        };
        redo_mod_matrix_record(project, &record)?;
        self.redo_stack.pop();
        self.undo_stack.push(record.clone());
        Ok(Some(record))
    }

    pub fn undo_len(&self) -> usize {
        self.undo_stack.len()
    }

    pub fn redo_len(&self) -> usize {
        self.redo_stack.len()
    }

    pub fn can_undo(&self) -> bool {
        !self.undo_stack.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo_stack.is_empty()
    }
}

fn command_track_id(command: &ModMatrixCommand) -> TrackId {
    match command {
        ModMatrixCommand::AddSource { track_id, .. }
        | ModMatrixCommand::UpdateSource { track_id, .. }
        | ModMatrixCommand::RemoveSource { track_id, .. }
        | ModMatrixCommand::SetSourceEnabled { track_id, .. }
        | ModMatrixCommand::AddRoute { track_id, .. }
        | ModMatrixCommand::UpdateRoute { track_id, .. }
        | ModMatrixCommand::RemoveRoute { track_id, .. }
        | ModMatrixCommand::SetRouteDepth { track_id, .. }
        | ModMatrixCommand::SetRouteEnabled { track_id, .. }
        | ModMatrixCommand::ClearTrackMatrix { track_id } => *track_id,
    }
}
