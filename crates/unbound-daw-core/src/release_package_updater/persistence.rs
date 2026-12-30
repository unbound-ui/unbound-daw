use serde::{Deserialize, Serialize};

use crate::bundle::sha256_hex;
use crate::model::Project;
use crate::release_package_updater::error::UpdaterError;
use crate::release_package_updater::manifest::{
    RELEASE_PACKAGE_SCHEMA_KEY, RELEASE_PACKAGE_SCHEMA_VERSION,
};
use crate::release_package_updater::state_machine::UpdaterStateSnapshot;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct PersistedUpdaterEnvelope {
    schema_version: u32,
    payload_sha256_hex: String,
    snapshot: UpdaterStateSnapshot,
}

pub fn save_release_package_updater(
    project: &mut Project,
    snapshot: &UpdaterStateSnapshot,
) -> Result<(), UpdaterError> {
    let envelope = build_envelope(snapshot)?;
    let value = serde_json::to_value(&envelope)
        .map_err(|err| UpdaterError::Serialization(err.to_string()))?;
    project
        .extra_fields
        .insert(RELEASE_PACKAGE_SCHEMA_KEY.to_owned(), value);
    Ok(())
}

pub fn load_release_package_updater(
    project: &Project,
) -> Result<Option<UpdaterStateSnapshot>, UpdaterError> {
    let Some(raw) = project.extra_fields.get(RELEASE_PACKAGE_SCHEMA_KEY) else {
        return Ok(None);
    };
    let envelope: PersistedUpdaterEnvelope = serde_json::from_value(raw.clone())
        .map_err(|err| UpdaterError::Serialization(err.to_string()))?;
    let snapshot = verify_and_unwrap_envelope(envelope)?;
    Ok(Some(snapshot))
}

pub fn remove_release_package_updater(project: &mut Project) -> bool {
    project
        .extra_fields
        .remove(RELEASE_PACKAGE_SCHEMA_KEY)
        .is_some()
}

pub fn encode_updater_snapshot_json(
    snapshot: &UpdaterStateSnapshot,
) -> Result<String, UpdaterError> {
    let envelope = build_envelope(snapshot)?;
    serde_json::to_string(&envelope).map_err(|err| UpdaterError::Serialization(err.to_string()))
}

pub fn decode_updater_snapshot_json(json: &str) -> Result<UpdaterStateSnapshot, UpdaterError> {
    let envelope: PersistedUpdaterEnvelope =
        serde_json::from_str(json).map_err(|err| UpdaterError::Serialization(err.to_string()))?;
    verify_and_unwrap_envelope(envelope)
}

fn build_envelope(
    snapshot: &UpdaterStateSnapshot,
) -> Result<PersistedUpdaterEnvelope, UpdaterError> {
    let canonical =
        serde_json::to_vec(snapshot).map_err(|err| UpdaterError::Serialization(err.to_string()))?;
    Ok(PersistedUpdaterEnvelope {
        schema_version: RELEASE_PACKAGE_SCHEMA_VERSION,
        payload_sha256_hex: sha256_hex(&canonical),
        snapshot: snapshot.clone(),
    })
}

fn verify_and_unwrap_envelope(
    envelope: PersistedUpdaterEnvelope,
) -> Result<UpdaterStateSnapshot, UpdaterError> {
    if envelope.schema_version != RELEASE_PACKAGE_SCHEMA_VERSION {
        return Err(UpdaterError::UnsupportedSchemaVersion {
            found: envelope.schema_version,
            expected: RELEASE_PACKAGE_SCHEMA_VERSION,
        });
    }
    let canonical = serde_json::to_vec(&envelope.snapshot)
        .map_err(|err| UpdaterError::Serialization(err.to_string()))?;
    if sha256_hex(&canonical) != envelope.payload_sha256_hex {
        return Err(UpdaterError::PersistenceIntegrityMismatch);
    }
    Ok(envelope.snapshot)
}
