use serde::{Deserialize, Serialize};

use crate::hardware_redundancy_failover::error::RedundancyError;
use crate::hardware_redundancy_failover::watchdog::RedundancyWatchdog;
use crate::hardware_redundancy_failover::{
    HARDWARE_REDUNDANCY_FAILOVER_EXT_KEY, HARDWARE_REDUNDANCY_SCHEMA_VERSION,
};
use crate::model::Project;

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
struct PersistedRedundancyEnvelope {
    schema_version: u16,
    watchdog: RedundancyWatchdog,
}

pub fn encode_redundancy_json(watchdog: &RedundancyWatchdog) -> Result<String, RedundancyError> {
    let envelope = PersistedRedundancyEnvelope {
        schema_version: HARDWARE_REDUNDANCY_SCHEMA_VERSION,
        watchdog: watchdog.clone(),
    };
    serde_json::to_string(&envelope).map_err(|err| RedundancyError::Serialization(err.to_string()))
}

pub fn decode_redundancy_json(raw: &str) -> Result<RedundancyWatchdog, RedundancyError> {
    let envelope: PersistedRedundancyEnvelope =
        serde_json::from_str(raw).map_err(|err| RedundancyError::Serialization(err.to_string()))?;
    if envelope.schema_version != HARDWARE_REDUNDANCY_SCHEMA_VERSION {
        return Err(RedundancyError::UnsupportedSchemaVersion(
            envelope.schema_version,
        ));
    }
    envelope.watchdog.config().validate()?;
    Ok(envelope.watchdog)
}

pub fn save_hardware_redundancy(
    project: &mut Project,
    watchdog: &RedundancyWatchdog,
) -> Result<(), RedundancyError> {
    let encoded = encode_redundancy_json(watchdog)?;
    let value = serde_json::from_str(&encoded)
        .map_err(|err| RedundancyError::Serialization(err.to_string()))?;
    project
        .extra_fields
        .insert(HARDWARE_REDUNDANCY_FAILOVER_EXT_KEY.to_string(), value);
    Ok(())
}

pub fn load_hardware_redundancy(
    project: &Project,
) -> Result<Option<RedundancyWatchdog>, RedundancyError> {
    let Some(value) = project
        .extra_fields
        .get(HARDWARE_REDUNDANCY_FAILOVER_EXT_KEY)
    else {
        return Ok(None);
    };
    let encoded = serde_json::to_string(value)
        .map_err(|err| RedundancyError::Serialization(err.to_string()))?;
    decode_redundancy_json(&encoded).map(Some)
}

pub fn remove_hardware_redundancy(project: &mut Project) -> bool {
    project
        .extra_fields
        .remove(HARDWARE_REDUNDANCY_FAILOVER_EXT_KEY)
        .is_some()
}
