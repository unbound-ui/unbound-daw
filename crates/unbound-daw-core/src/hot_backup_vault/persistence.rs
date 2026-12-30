use serde::{Deserialize, Serialize};

use crate::hot_backup_vault::crc32c::{crc32c, fnv1a_64};
use crate::hot_backup_vault::error::HotBackupError;
use crate::hot_backup_vault::ring_vault::HotBackupVaultEngine;
use crate::hot_backup_vault::{HOT_BACKUP_SCHEMA_V1, HOT_BACKUP_VAULT_EXT_KEY};
use crate::model::Project;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct PersistedHotBackupVaultEnvelope {
    schema_version: u32,
    crc32c: u32,
    fnv1a_64: u64,
    engine: HotBackupVaultEngine,
}

pub fn save_hot_backup_vault(
    project: &mut Project,
    engine: &HotBackupVaultEngine,
) -> Result<(), HotBackupError> {
    let envelope = build_envelope(engine)?;
    let value = serde_json::to_value(&envelope)
        .map_err(|err| HotBackupError::Serialization(err.to_string()))?;
    project
        .extra_fields
        .insert(HOT_BACKUP_VAULT_EXT_KEY.to_string(), value);
    Ok(())
}

pub fn load_hot_backup_vault(
    project: &Project,
) -> Result<Option<HotBackupVaultEngine>, HotBackupError> {
    let Some(raw) = project.extra_fields.get(HOT_BACKUP_VAULT_EXT_KEY) else {
        return Ok(None);
    };
    let envelope: PersistedHotBackupVaultEnvelope = serde_json::from_value(raw.clone())
        .map_err(|err| HotBackupError::Serialization(err.to_string()))?;
    let engine = verify_and_unwrap_envelope(envelope)?;
    Ok(Some(engine))
}

pub fn remove_hot_backup_vault(project: &mut Project) -> bool {
    project
        .extra_fields
        .remove(HOT_BACKUP_VAULT_EXT_KEY)
        .is_some()
}

pub fn encode_vault_json(engine: &HotBackupVaultEngine) -> Result<String, HotBackupError> {
    let envelope = build_envelope(engine)?;
    serde_json::to_string(&envelope).map_err(|err| HotBackupError::Serialization(err.to_string()))
}

pub fn decode_vault_json(json: &str) -> Result<HotBackupVaultEngine, HotBackupError> {
    let envelope: PersistedHotBackupVaultEnvelope =
        serde_json::from_str(json).map_err(|err| HotBackupError::Serialization(err.to_string()))?;
    verify_and_unwrap_envelope(envelope)
}

fn build_envelope(
    engine: &HotBackupVaultEngine,
) -> Result<PersistedHotBackupVaultEnvelope, HotBackupError> {
    let canonical =
        serde_json::to_vec(engine).map_err(|err| HotBackupError::Serialization(err.to_string()))?;
    Ok(PersistedHotBackupVaultEnvelope {
        schema_version: HOT_BACKUP_SCHEMA_V1,
        crc32c: crc32c(&canonical),
        fnv1a_64: fnv1a_64(&canonical),
        engine: engine.clone(),
    })
}

fn verify_and_unwrap_envelope(
    envelope: PersistedHotBackupVaultEnvelope,
) -> Result<HotBackupVaultEngine, HotBackupError> {
    if envelope.schema_version != HOT_BACKUP_SCHEMA_V1 {
        return Err(HotBackupError::UnsupportedSchemaVersion(
            envelope.schema_version,
        ));
    }
    let canonical = serde_json::to_vec(&envelope.engine)
        .map_err(|err| HotBackupError::Serialization(err.to_string()))?;
    let expected_crc32c = crc32c(&canonical);
    let expected_fnv64 = fnv1a_64(&canonical);
    if envelope.crc32c != expected_crc32c || envelope.fnv1a_64 != expected_fnv64 {
        return Err(HotBackupError::PersistenceIntegrityMismatch);
    }
    Ok(envelope.engine)
}
