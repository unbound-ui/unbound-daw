use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::comping::types::TakeLaneGroupId;

use super::RecordingPipelineError;
use super::comping_v2::CompingV2State;
use super::latency_offset::RecordingLatencyConfig;
use super::punch_machine::PunchConfig;
use super::take_pool::TakePoolRegistry;

pub const RECORDING_PIPELINE_SCHEMA_V1: u32 = 1;
const FNV1A_64_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_64_PRIME: u64 = 0x0100_0000_01b3;

#[must_use]
pub const fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash = FNV1A_64_OFFSET_BASIS;
    let mut idx = 0;
    while idx < bytes.len() {
        hash ^= bytes[idx] as u64;
        hash = hash.wrapping_mul(FNV1A_64_PRIME);
        idx += 1;
    }
    hash
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RecordingPipelineSnapshot {
    pub schema_version: u32,
    pub punch_config: PunchConfig,
    pub latency_config: RecordingLatencyConfig,
    pub comping_groups: BTreeMap<TakeLaneGroupId, CompingV2State>,
    pub take_pool: TakePoolRegistry,
}

impl Default for RecordingPipelineSnapshot {
    fn default() -> Self {
        Self {
            schema_version: RECORDING_PIPELINE_SCHEMA_V1,
            punch_config: PunchConfig::default(),
            latency_config: RecordingLatencyConfig::default(),
            comping_groups: BTreeMap::new(),
            take_pool: TakePoolRegistry::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VerifiedRecordingPipelineEnvelope {
    pub schema_version: u32,
    pub fnv1a_checksum: u64,
    pub payload_json: String,
}

impl RecordingPipelineSnapshot {
    pub fn to_verified_json(&self) -> Result<String, RecordingPipelineError> {
        self.punch_config.validate()?;
        self.latency_config.validate()?;
        let payload_json = serde_json::to_string(self).map_err(|err| {
            RecordingPipelineError::SerializationError {
                reason: err.to_string(),
            }
        })?;
        let checksum = fnv1a_64(payload_json.as_bytes());
        let envelope = VerifiedRecordingPipelineEnvelope {
            schema_version: self.schema_version,
            fnv1a_checksum: checksum,
            payload_json,
        };
        serde_json::to_string(&envelope).map_err(|err| RecordingPipelineError::SerializationError {
            reason: err.to_string(),
        })
    }

    pub fn from_verified_json(raw: &str) -> Result<Self, RecordingPipelineError> {
        let envelope: VerifiedRecordingPipelineEnvelope =
            serde_json::from_str(raw).map_err(|err| {
                RecordingPipelineError::SerializationError {
                    reason: err.to_string(),
                }
            })?;
        if envelope.schema_version != RECORDING_PIPELINE_SCHEMA_V1 {
            return Err(RecordingPipelineError::UnsupportedSchemaVersion {
                version: envelope.schema_version,
            });
        }
        let computed = fnv1a_64(envelope.payload_json.as_bytes());
        if computed != envelope.fnv1a_checksum {
            return Err(RecordingPipelineError::ChecksumMismatch {
                expected: envelope.fnv1a_checksum,
                computed,
            });
        }
        let snapshot: Self = serde_json::from_str(&envelope.payload_json).map_err(|err| {
            RecordingPipelineError::SerializationError {
                reason: err.to_string(),
            }
        })?;
        snapshot.punch_config.validate()?;
        snapshot.latency_config.validate()?;
        Ok(snapshot)
    }
}
