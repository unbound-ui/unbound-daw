use serde_json::Value;

use crate::model::Project;

use super::FreezeOrchestratorError;
use super::ledger::TrackFreezeLedger;

pub const TRACK_FREEZE_BUS_EXTENSION_KEY: &str = "track_freeze_bus_v1";
pub const TRACK_FREEZE_BUS_SCHEMA_VERSION: u32 = 1;

pub fn encode_freeze_bus_value(
    ledger: &TrackFreezeLedger,
) -> Result<Value, FreezeOrchestratorError> {
    let mut normalized = ledger.clone();
    normalized.schema_version = TRACK_FREEZE_BUS_SCHEMA_VERSION;
    normalized.recompute_checksum();
    serde_json::to_value(&normalized)
        .map_err(|err| FreezeOrchestratorError::SerializationError(err.to_string()))
}

pub fn decode_freeze_bus_value(
    value: &Value,
) -> Result<TrackFreezeLedger, FreezeOrchestratorError> {
    let ledger: TrackFreezeLedger = serde_json::from_value(value.clone())
        .map_err(|err| FreezeOrchestratorError::SerializationError(err.to_string()))?;
    if !ledger.is_checksum_valid() {
        return Err(FreezeOrchestratorError::SerializationError(
            "track_freeze_bus_v1 checksum or schema_version invalid".to_string(),
        ));
    }
    Ok(ledger)
}

#[must_use]
pub fn load_project_freeze_ledger(project: &Project) -> TrackFreezeLedger {
    match project.extra_fields.get(TRACK_FREEZE_BUS_EXTENSION_KEY) {
        Some(value) => decode_freeze_bus_value(value).unwrap_or_default(),
        None => TrackFreezeLedger::default(),
    }
}

pub fn store_project_freeze_ledger(
    project: &mut Project,
    ledger: &TrackFreezeLedger,
) -> Result<(), FreezeOrchestratorError> {
    let value = encode_freeze_bus_value(ledger)?;
    project
        .extra_fields
        .insert(TRACK_FREEZE_BUS_EXTENSION_KEY.to_string(), value);
    Ok(())
}
