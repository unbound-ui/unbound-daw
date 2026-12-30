use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;

use crate::autosave::fnv1a_64;
use crate::id::TrackId;
use crate::model::Project;
use crate::timebase::TimeSignature;

use super::error::SessionLauncherModelError;
use super::model::{
    LIVE_SESSION_EXTENSION_KEY, SessionClipSlot, SessionMatrixModel, SessionSceneSpec,
};
use super::quantize::LaunchQuantizeGrid;

#[derive(Serialize)]
struct CanonicalSessionChecksumPayload<'a> {
    schema_version: u32,
    project_seed: u64,
    global_quantize: LaunchQuantizeGrid,
    default_time_signature: TimeSignature,
    tracks: &'a BTreeSet<TrackId>,
    scenes: &'a BTreeMap<u16, SessionSceneSpec>,
    slots: &'a BTreeMap<TrackId, BTreeMap<u16, SessionClipSlot>>,
    checksum_fnv1a: u64,
}

impl SessionMatrixModel {
    pub fn compute_checksum(&self) -> Result<u64, SessionLauncherModelError> {
        let payload = CanonicalSessionChecksumPayload {
            schema_version: self.schema_version,
            project_seed: self.project_seed,
            global_quantize: self.global_quantize,
            default_time_signature: self.default_time_signature,
            tracks: &self.tracks,
            scenes: &self.scenes,
            slots: &self.slots,
            checksum_fnv1a: 0,
        };
        let bytes = serde_json::to_vec(&payload).map_err(|err| {
            SessionLauncherModelError::SerializationFailed {
                reason: err.to_string(),
            }
        })?;
        Ok(fnv1a_64(&bytes))
    }

    pub fn refresh_checksum(&mut self) -> Result<u64, SessionLauncherModelError> {
        self.validate()?;
        let checksum = self.compute_checksum()?;
        self.checksum_fnv1a = checksum;
        Ok(checksum)
    }

    pub fn with_computed_checksum(&self) -> Result<Self, SessionLauncherModelError> {
        let mut cloned = self.clone();
        cloned.refresh_checksum()?;
        Ok(cloned)
    }
}

pub fn encode_session_matrix_json(
    model: &SessionMatrixModel,
) -> Result<String, SessionLauncherModelError> {
    model.validate()?;
    let actual = model.compute_checksum()?;
    if model.checksum_fnv1a != 0 && model.checksum_fnv1a != actual {
        return Err(SessionLauncherModelError::ChecksumMismatch {
            expected: model.checksum_fnv1a,
            actual,
        });
    }
    let mut sealed = model.clone();
    sealed.checksum_fnv1a = actual;
    serde_json::to_string(&sealed).map_err(|err| SessionLauncherModelError::SerializationFailed {
        reason: err.to_string(),
    })
}

pub fn decode_session_matrix_json(
    json: &str,
) -> Result<SessionMatrixModel, SessionLauncherModelError> {
    let model: SessionMatrixModel = serde_json::from_str(json).map_err(|err| {
        SessionLauncherModelError::SerializationFailed {
            reason: err.to_string(),
        }
    })?;
    model.validate()?;
    let actual = model.compute_checksum()?;
    if model.checksum_fnv1a != actual {
        return Err(SessionLauncherModelError::ChecksumMismatch {
            expected: model.checksum_fnv1a,
            actual,
        });
    }
    Ok(model)
}

pub fn save_session_matrix_to_project(
    project: &mut Project,
    model: &SessionMatrixModel,
) -> Result<(), SessionLauncherModelError> {
    model.validate()?;
    let actual = model.compute_checksum()?;
    if model.checksum_fnv1a != 0 && model.checksum_fnv1a != actual {
        return Err(SessionLauncherModelError::ChecksumMismatch {
            expected: model.checksum_fnv1a,
            actual,
        });
    }
    let mut sealed = model.clone();
    sealed.checksum_fnv1a = actual;
    let value = serde_json::to_value(&sealed).map_err(|err| {
        SessionLauncherModelError::SerializationFailed {
            reason: err.to_string(),
        }
    })?;
    project
        .extra_fields
        .insert(LIVE_SESSION_EXTENSION_KEY.to_string(), value);
    Ok(())
}

pub fn load_session_matrix_from_project(
    project: &Project,
) -> Result<Option<SessionMatrixModel>, SessionLauncherModelError> {
    let Some(raw) = project.extra_fields.get(LIVE_SESSION_EXTENSION_KEY) else {
        return Ok(None);
    };
    let model: SessionMatrixModel = serde_json::from_value(raw.clone()).map_err(|err| {
        SessionLauncherModelError::SerializationFailed {
            reason: err.to_string(),
        }
    })?;
    model.validate()?;
    let actual = model.compute_checksum()?;
    if model.checksum_fnv1a != actual {
        return Err(SessionLauncherModelError::ChecksumMismatch {
            expected: model.checksum_fnv1a,
            actual,
        });
    }
    Ok(Some(model))
}
