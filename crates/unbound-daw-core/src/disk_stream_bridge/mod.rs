use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::disk_stream_cache::{DiskStreamCacheError, MemoryWatermarkPolicy, PrefetchWindowPolicy};
use crate::model::Project;
use crate::peak_pyramid::{
    DEFAULT_MAX_UDPEAK_BYTES, PeakContentFingerprint, PeakPyramid, PeakPyramidError,
    decode_udpeak_v1,
};

pub const DISK_STREAM_EXTENSION_KEY: &str = "disk_stream_cache_v1";
pub const DISK_STREAM_SCHEMA_VERSION_V1: u32 = 1;

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum DiskStreamBridgeError {
    #[error("磁盘流式配置版本不受支持：{version}")]
    UnsupportedSchemaVersion { version: u32 },
    #[error("磁盘流式配置序列化或解析失败：{0}")]
    Serialization(String),
    #[error(transparent)]
    CachePolicy(#[from] DiskStreamCacheError),
    #[error("波形峰值资产记录无效：asset_id={asset_id}")]
    InvalidAssetRecord { asset_id: u64 },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiskStreamAssetCacheRecord {
    pub asset_id: u64,
    pub fingerprint: PeakContentFingerprint,
    pub udpeak_checksum_crc32: u32,
    pub total_frames: u64,
    pub sample_rate_hz: u32,
    pub channels: u16,
    pub udpeak_relative_path: String,
    pub corrupted_rebuilds: u64,
}

impl DiskStreamAssetCacheRecord {
    pub fn validate(&self) -> Result<(), DiskStreamBridgeError> {
        if self.asset_id == 0
            || self.sample_rate_hz == 0
            || self.channels == 0
            || self.channels > 8
            || self.udpeak_relative_path.trim().is_empty()
        {
            return Err(DiskStreamBridgeError::InvalidAssetRecord {
                asset_id: self.asset_id,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiskStreamProjectState {
    pub schema_version: u32,
    pub watermark_policy: MemoryWatermarkPolicy,
    pub prefetch_policy: PrefetchWindowPolicy,
    pub peak_pyramid_enabled: bool,
    pub rms_overlay_enabled: bool,
    pub asset_records: BTreeMap<u64, DiskStreamAssetCacheRecord>,
}

impl Default for DiskStreamProjectState {
    fn default() -> Self {
        Self {
            schema_version: DISK_STREAM_SCHEMA_VERSION_V1,
            watermark_policy: MemoryWatermarkPolicy::default(),
            prefetch_policy: PrefetchWindowPolicy::default(),
            peak_pyramid_enabled: true,
            rms_overlay_enabled: true,
            asset_records: BTreeMap::new(),
        }
    }
}

impl DiskStreamProjectState {
    pub fn validate(&self) -> Result<(), DiskStreamBridgeError> {
        if self.schema_version != DISK_STREAM_SCHEMA_VERSION_V1 {
            return Err(DiskStreamBridgeError::UnsupportedSchemaVersion {
                version: self.schema_version,
            });
        }
        self.watermark_policy.validate()?;
        self.prefetch_policy.validate()?;
        for (&key, record) in &self.asset_records {
            if key != record.asset_id {
                return Err(DiskStreamBridgeError::InvalidAssetRecord { asset_id: key });
            }
            record.validate()?;
        }
        Ok(())
    }

    pub fn to_canonical_json(&self) -> Result<String, DiskStreamBridgeError> {
        self.validate()?;
        serde_json::to_string(self)
            .map_err(|err| DiskStreamBridgeError::Serialization(err.to_string()))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiskStreamExtensionHealth {
    pub extension_key: String,
    pub schema_version: u32,
    pub present: bool,
    pub checksum_valid: bool,
    pub soft_watermark_bytes: usize,
    pub hard_watermark_bytes: usize,
    pub tracked_asset_count: usize,
    pub total_corrupted_rebuilds: u64,
    pub checksum_fnv1a: u64,
    pub coexisting_other_keys: Vec<String>,
    pub diagnostic: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiskStreamSelfHealReport {
    pub state: DiskStreamProjectState,
    pub healed: bool,
    pub diagnostic: Option<String>,
    pub checksum_fnv1a: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub enum UdpeakCacheVerifyOutcome {
    Valid(PeakPyramid),
    NeedsRebuild { reason: UdpeakRebuildReason },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UdpeakRebuildReason {
    MissingPayload,
    DecodeError(PeakPyramidError),
    FingerprintMismatch {
        expected: PeakContentFingerprint,
        actual: PeakContentFingerprint,
    },
}

#[must_use]
pub fn fnv1a_64_bytes(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    hash
}

pub fn canonical_disk_stream_fnv1a_64(
    state: &DiskStreamProjectState,
) -> Result<u64, DiskStreamBridgeError> {
    let canonical_json = state.to_canonical_json()?;
    Ok(fnv1a_64_bytes(canonical_json.as_bytes()))
}

pub fn load_project_disk_stream_optional(
    project: &Project,
) -> Result<Option<DiskStreamProjectState>, DiskStreamBridgeError> {
    let Some(raw) = project.extra_fields.get(DISK_STREAM_EXTENSION_KEY) else {
        return Ok(None);
    };
    let parsed: DiskStreamProjectState = serde_json::from_value(raw.clone())
        .map_err(|err| DiskStreamBridgeError::Serialization(err.to_string()))?;
    parsed.validate()?;
    Ok(Some(parsed))
}

pub fn store_project_disk_stream_optional(
    project: &mut Project,
    state: Option<&DiskStreamProjectState>,
) -> Result<u64, DiskStreamBridgeError> {
    match state {
        Some(value) => {
            value.validate()?;
            let checksum = canonical_disk_stream_fnv1a_64(value)?;
            let serialized = serde_json::to_value(value)
                .map_err(|err| DiskStreamBridgeError::Serialization(err.to_string()))?;
            project
                .extra_fields
                .insert(DISK_STREAM_EXTENSION_KEY.to_string(), serialized);
            Ok(checksum)
        }
        None => {
            project.extra_fields.remove(DISK_STREAM_EXTENSION_KEY);
            Ok(0)
        }
    }
}

pub fn load_project_disk_stream_with_self_heal(project: &mut Project) -> DiskStreamSelfHealReport {
    match load_project_disk_stream_optional(project) {
        Ok(Some(state)) => {
            let checksum = canonical_disk_stream_fnv1a_64(&state).unwrap_or(0);
            DiskStreamSelfHealReport {
                state,
                healed: false,
                diagnostic: None,
                checksum_fnv1a: checksum,
            }
        }
        Ok(None) => {
            let default_state = DiskStreamProjectState::default();
            let checksum =
                store_project_disk_stream_optional(project, Some(&default_state)).unwrap_or(0);
            DiskStreamSelfHealReport {
                state: default_state,
                healed: false,
                diagnostic: None,
                checksum_fnv1a: checksum,
            }
        }
        Err(err) => {
            let fallback = DiskStreamProjectState::default();
            let checksum =
                store_project_disk_stream_optional(project, Some(&fallback)).unwrap_or(0);
            DiskStreamSelfHealReport {
                state: fallback,
                healed: true,
                diagnostic: Some(err.to_string()),
                checksum_fnv1a: checksum,
            }
        }
    }
}

#[must_use]
pub fn disk_stream_health_check(project: &Project) -> DiskStreamExtensionHealth {
    let coexisting_other_keys: Vec<String> = project
        .extra_fields
        .keys()
        .filter(|key| key.as_str() != DISK_STREAM_EXTENSION_KEY)
        .cloned()
        .collect();

    if !project.extra_fields.contains_key(DISK_STREAM_EXTENSION_KEY) {
        let def = MemoryWatermarkPolicy::default();
        return DiskStreamExtensionHealth {
            extension_key: DISK_STREAM_EXTENSION_KEY.to_string(),
            schema_version: DISK_STREAM_SCHEMA_VERSION_V1,
            present: false,
            checksum_valid: true,
            soft_watermark_bytes: def.soft_watermark_bytes,
            hard_watermark_bytes: def.hard_watermark_bytes,
            tracked_asset_count: 0,
            total_corrupted_rebuilds: 0,
            checksum_fnv1a: 0,
            coexisting_other_keys,
            diagnostic: None,
        };
    }

    match load_project_disk_stream_optional(project) {
        Ok(Some(state)) => {
            let total_corrupted_rebuilds = state
                .asset_records
                .values()
                .map(|r| r.corrupted_rebuilds)
                .fold(0u64, u64::saturating_add);
            match canonical_disk_stream_fnv1a_64(&state) {
                Ok(checksum) => DiskStreamExtensionHealth {
                    extension_key: DISK_STREAM_EXTENSION_KEY.to_string(),
                    schema_version: state.schema_version,
                    present: true,
                    checksum_valid: true,
                    soft_watermark_bytes: state.watermark_policy.soft_watermark_bytes,
                    hard_watermark_bytes: state.watermark_policy.hard_watermark_bytes,
                    tracked_asset_count: state.asset_records.len(),
                    total_corrupted_rebuilds,
                    checksum_fnv1a: checksum,
                    coexisting_other_keys,
                    diagnostic: None,
                },
                Err(err) => DiskStreamExtensionHealth {
                    extension_key: DISK_STREAM_EXTENSION_KEY.to_string(),
                    schema_version: state.schema_version,
                    present: true,
                    checksum_valid: false,
                    soft_watermark_bytes: state.watermark_policy.soft_watermark_bytes,
                    hard_watermark_bytes: state.watermark_policy.hard_watermark_bytes,
                    tracked_asset_count: state.asset_records.len(),
                    total_corrupted_rebuilds,
                    checksum_fnv1a: 0,
                    coexisting_other_keys,
                    diagnostic: Some(err.to_string()),
                },
            }
        }
        Ok(None) => {
            let def = MemoryWatermarkPolicy::default();
            DiskStreamExtensionHealth {
                extension_key: DISK_STREAM_EXTENSION_KEY.to_string(),
                schema_version: DISK_STREAM_SCHEMA_VERSION_V1,
                present: false,
                checksum_valid: true,
                soft_watermark_bytes: def.soft_watermark_bytes,
                hard_watermark_bytes: def.hard_watermark_bytes,
                tracked_asset_count: 0,
                total_corrupted_rebuilds: 0,
                checksum_fnv1a: 0,
                coexisting_other_keys,
                diagnostic: None,
            }
        }
        Err(err) => {
            let def = MemoryWatermarkPolicy::default();
            DiskStreamExtensionHealth {
                extension_key: DISK_STREAM_EXTENSION_KEY.to_string(),
                schema_version: DISK_STREAM_SCHEMA_VERSION_V1,
                present: true,
                checksum_valid: false,
                soft_watermark_bytes: def.soft_watermark_bytes,
                hard_watermark_bytes: def.hard_watermark_bytes,
                tracked_asset_count: 0,
                total_corrupted_rebuilds: 0,
                checksum_fnv1a: 0,
                coexisting_other_keys,
                diagnostic: Some(err.to_string()),
            }
        }
    }
}

#[must_use]
pub fn verify_udpeak_payload(
    cached_bytes: Option<&[u8]>,
    expected_fingerprint: PeakContentFingerprint,
    max_bytes: usize,
) -> UdpeakCacheVerifyOutcome {
    let Some(bytes) = cached_bytes else {
        return UdpeakCacheVerifyOutcome::NeedsRebuild {
            reason: UdpeakRebuildReason::MissingPayload,
        };
    };
    let limit = if max_bytes == 0 {
        DEFAULT_MAX_UDPEAK_BYTES
    } else {
        max_bytes
    };
    match decode_udpeak_v1(bytes, limit) {
        Ok(pyramid) => {
            if pyramid.fingerprint == expected_fingerprint {
                UdpeakCacheVerifyOutcome::Valid(pyramid)
            } else {
                UdpeakCacheVerifyOutcome::NeedsRebuild {
                    reason: UdpeakRebuildReason::FingerprintMismatch {
                        expected: expected_fingerprint,
                        actual: pyramid.fingerprint,
                    },
                }
            }
        }
        Err(err) => UdpeakCacheVerifyOutcome::NeedsRebuild {
            reason: UdpeakRebuildReason::DecodeError(err),
        },
    }
}
