use std::collections::BTreeSet;

use crate::model::Project;

use super::error::SessionLauncherError;
use super::types::{
    LaunchQuantize, SESSION_LAUNCHER_EXTENSION_KEY, SESSION_LAUNCHER_SCHEMA_VERSION_V1,
    SessionDocument,
};

pub fn validate_session_document(doc: &SessionDocument) -> Result<(), SessionLauncherError> {
    if doc.schema_version != SESSION_LAUNCHER_SCHEMA_VERSION_V1 {
        return Err(SessionLauncherError::UnsupportedSchemaVersion {
            version: doc.schema_version,
        });
    }
    if doc.global_quantize == LaunchQuantize::Global {
        return Err(SessionLauncherError::InvalidGlobalQuantize);
    }

    let mut seen_scenes = BTreeSet::new();
    for scene in &doc.scenes {
        scene.validate()?;
        if !seen_scenes.insert(scene.id) {
            return Err(SessionLauncherError::DuplicateSceneId(scene.id));
        }
    }

    let mut seen_slots = BTreeSet::new();
    for slot in &doc.slots {
        if !seen_scenes.contains(&slot.scene_id) {
            return Err(SessionLauncherError::SceneNotFound(slot.scene_id));
        }
        if !seen_slots.insert(slot.key()) {
            return Err(SessionLauncherError::DuplicateSlot {
                track_id: slot.track_id,
                scene_id: slot.scene_id,
            });
        }
        if let Some(clip) = &slot.clip {
            clip.validate()?;
        }
        slot.follow_action.validate()?;
    }

    for state in doc.track_states.values() {
        if let Some(active_scene) = state.active_scene_id
            && !seen_scenes.contains(&active_scene)
        {
            return Err(SessionLauncherError::SceneNotFound(active_scene));
        }
        if let Some(super::types::QueuedTrackAction::Launch { scene_id, .. }) = state.queued_action
            && !seen_scenes.contains(&scene_id)
        {
            return Err(SessionLauncherError::SceneNotFound(scene_id));
        }
    }

    Ok(())
}

pub fn load_session_document(project: &Project) -> Result<SessionDocument, SessionLauncherError> {
    let Some(raw) = project.extra_fields.get(SESSION_LAUNCHER_EXTENSION_KEY) else {
        return Ok(SessionDocument::default());
    };
    let doc: SessionDocument = serde_json::from_value(raw.clone()).map_err(|err| {
        SessionLauncherError::InvalidExtensionPayload {
            reason: err.to_string(),
        }
    })?;
    validate_session_document(&doc)?;
    Ok(doc)
}

pub fn save_session_document(
    project: &mut Project,
    doc: &SessionDocument,
) -> Result<(), SessionLauncherError> {
    validate_session_document(doc)?;
    if doc.is_default_empty() {
        project.extra_fields.remove(SESSION_LAUNCHER_EXTENSION_KEY);
    } else {
        let value = serde_json::to_value(doc).map_err(|err| {
            SessionLauncherError::InvalidExtensionPayload {
                reason: err.to_string(),
            }
        })?;
        project
            .extra_fields
            .insert(SESSION_LAUNCHER_EXTENSION_KEY.to_string(), value);
    }
    Ok(())
}
