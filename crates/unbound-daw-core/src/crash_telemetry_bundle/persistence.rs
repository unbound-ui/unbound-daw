use serde::{Deserialize, Serialize};

use crate::crash_telemetry_bundle::bundle::CrashTelemetryBundle;
use crate::crash_telemetry_bundle::error::TelemetryBundleError;
use crate::crash_telemetry_bundle::integrity::{crc32c, fnv1a_64, verify_bundle_integrity};
use crate::crash_telemetry_bundle::{CRASH_TELEMETRY_SCHEMA_KEY, CRASH_TELEMETRY_SCHEMA_VERSION};
use crate::model::Project;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct PersistedCrashTelemetryEnvelope {
    schema_version: u32,
    crc32c: u32,
    fnv1a_64: u64,
    bundle: CrashTelemetryBundle,
}

pub fn save_crash_telemetry_bundle(
    project: &mut Project,
    bundle: &CrashTelemetryBundle,
) -> Result<(), TelemetryBundleError> {
    let envelope = build_envelope(bundle)?;
    let value = serde_json::to_value(&envelope)
        .map_err(|err| TelemetryBundleError::Serialization(err.to_string()))?;
    project
        .extra_fields
        .insert(CRASH_TELEMETRY_SCHEMA_KEY.to_string(), value);
    Ok(())
}

pub fn load_crash_telemetry_bundle(
    project: &Project,
) -> Result<Option<CrashTelemetryBundle>, TelemetryBundleError> {
    let Some(raw) = project.extra_fields.get(CRASH_TELEMETRY_SCHEMA_KEY) else {
        return Ok(None);
    };
    let envelope: PersistedCrashTelemetryEnvelope = serde_json::from_value(raw.clone())
        .map_err(|err| TelemetryBundleError::Serialization(err.to_string()))?;
    let bundle = verify_and_unwrap_envelope(envelope)?;
    Ok(Some(bundle))
}

pub fn remove_crash_telemetry_bundle(project: &mut Project) -> bool {
    project
        .extra_fields
        .remove(CRASH_TELEMETRY_SCHEMA_KEY)
        .is_some()
}

pub fn encode_bundle_json(bundle: &CrashTelemetryBundle) -> Result<String, TelemetryBundleError> {
    let envelope = build_envelope(bundle)?;
    serde_json::to_string(&envelope)
        .map_err(|err| TelemetryBundleError::Serialization(err.to_string()))
}

pub fn decode_bundle_json(json: &str) -> Result<CrashTelemetryBundle, TelemetryBundleError> {
    let envelope: PersistedCrashTelemetryEnvelope = serde_json::from_str(json)
        .map_err(|err| TelemetryBundleError::Serialization(err.to_string()))?;
    verify_and_unwrap_envelope(envelope)
}

fn build_envelope(
    bundle: &CrashTelemetryBundle,
) -> Result<PersistedCrashTelemetryEnvelope, TelemetryBundleError> {
    if !verify_bundle_integrity(bundle) {
        return Err(TelemetryBundleError::IntegrityMismatch);
    }
    let canonical = serde_json::to_vec(bundle)
        .map_err(|err| TelemetryBundleError::Serialization(err.to_string()))?;
    Ok(PersistedCrashTelemetryEnvelope {
        schema_version: CRASH_TELEMETRY_SCHEMA_VERSION,
        crc32c: crc32c(&canonical),
        fnv1a_64: fnv1a_64(&canonical),
        bundle: bundle.clone(),
    })
}

fn verify_and_unwrap_envelope(
    envelope: PersistedCrashTelemetryEnvelope,
) -> Result<CrashTelemetryBundle, TelemetryBundleError> {
    if envelope.schema_version != CRASH_TELEMETRY_SCHEMA_VERSION {
        return Err(TelemetryBundleError::UnsupportedSchemaVersion(
            envelope.schema_version,
        ));
    }
    let canonical = serde_json::to_vec(&envelope.bundle)
        .map_err(|err| TelemetryBundleError::Serialization(err.to_string()))?;
    let expected_crc = crc32c(&canonical);
    let expected_fnv = fnv1a_64(&canonical);
    if envelope.crc32c != expected_crc || envelope.fnv1a_64 != expected_fnv {
        return Err(TelemetryBundleError::IntegrityMismatch);
    }
    if !verify_bundle_integrity(&envelope.bundle) {
        return Err(TelemetryBundleError::IntegrityMismatch);
    }
    Ok(envelope.bundle)
}
