use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::autosave::fnv1a_64;
use crate::model::Project;
use crate::release_stress_harness::error::ReleaseCertError;
use crate::release_stress_harness::report::ReleaseCertReport;
use crate::release_stress_harness::sla::{RELEASE_CERT_SCHEMA_V1, RELEASE_STRESS_CERT_EXT_KEY};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PersistedReleaseCertEnvelope {
    pub schema_version: u32,
    pub checksum_fnv1a: u64,
    pub payload_json: String,
}

pub fn encode_report_envelope(
    report: &ReleaseCertReport,
) -> Result<PersistedReleaseCertEnvelope, ReleaseCertError> {
    if report.schema_version != RELEASE_CERT_SCHEMA_V1 {
        return Err(ReleaseCertError::UnsupportedSchemaVersion {
            found: report.schema_version,
            expected: RELEASE_CERT_SCHEMA_V1,
        });
    }
    let expected_fp = report.compute_fingerprint();
    if report.summary_fingerprint_u64 != expected_fp {
        return Err(ReleaseCertError::FingerprintMismatch {
            expected: expected_fp,
            actual: report.summary_fingerprint_u64,
        });
    }
    let payload_json = serde_json::to_string(report)
        .map_err(|err| ReleaseCertError::InvalidJson(err.to_string()))?;
    let checksum_fnv1a = fnv1a_64(payload_json.as_bytes());
    Ok(PersistedReleaseCertEnvelope {
        schema_version: RELEASE_CERT_SCHEMA_V1,
        checksum_fnv1a,
        payload_json,
    })
}

pub fn decode_report_envelope(
    envelope: &PersistedReleaseCertEnvelope,
) -> Result<ReleaseCertReport, ReleaseCertError> {
    if envelope.schema_version != RELEASE_CERT_SCHEMA_V1 {
        return Err(ReleaseCertError::UnsupportedSchemaVersion {
            found: envelope.schema_version,
            expected: RELEASE_CERT_SCHEMA_V1,
        });
    }
    let actual_checksum = fnv1a_64(envelope.payload_json.as_bytes());
    if actual_checksum != envelope.checksum_fnv1a {
        return Err(ReleaseCertError::ChecksumMismatch {
            expected: envelope.checksum_fnv1a,
            actual: actual_checksum,
        });
    }
    let report: ReleaseCertReport = serde_json::from_str(&envelope.payload_json)
        .map_err(|err| ReleaseCertError::InvalidJson(err.to_string()))?;
    if report.schema_version != RELEASE_CERT_SCHEMA_V1 {
        return Err(ReleaseCertError::UnsupportedSchemaVersion {
            found: report.schema_version,
            expected: RELEASE_CERT_SCHEMA_V1,
        });
    }
    let expected_fp = report.compute_fingerprint();
    if report.summary_fingerprint_u64 != expected_fp {
        return Err(ReleaseCertError::FingerprintMismatch {
            expected: expected_fp,
            actual: report.summary_fingerprint_u64,
        });
    }
    Ok(report)
}

pub fn save_report_to_extra_fields(
    extra_fields: &mut BTreeMap<String, serde_json::Value>,
    report: &ReleaseCertReport,
) -> Result<(), ReleaseCertError> {
    let envelope = encode_report_envelope(report)?;
    let value = serde_json::to_value(envelope)
        .map_err(|err| ReleaseCertError::InvalidJson(err.to_string()))?;
    extra_fields.insert(RELEASE_STRESS_CERT_EXT_KEY.to_owned(), value);
    Ok(())
}

pub fn load_report_from_extra_fields(
    extra_fields: &BTreeMap<String, serde_json::Value>,
) -> Result<Option<ReleaseCertReport>, ReleaseCertError> {
    let Some(value) = extra_fields.get(RELEASE_STRESS_CERT_EXT_KEY) else {
        return Ok(None);
    };
    let envelope: PersistedReleaseCertEnvelope = serde_json::from_value(value.clone())
        .map_err(|err| ReleaseCertError::InvalidJson(err.to_string()))?;
    decode_report_envelope(&envelope).map(Some)
}

pub fn remove_report_from_extra_fields(
    extra_fields: &mut BTreeMap<String, serde_json::Value>,
) -> bool {
    extra_fields.remove(RELEASE_STRESS_CERT_EXT_KEY).is_some()
}

pub fn save_report_to_project(
    project: &mut Project,
    report: &ReleaseCertReport,
) -> Result<(), ReleaseCertError> {
    save_report_to_extra_fields(&mut project.extra_fields, report)
}

pub fn load_report_from_project(
    project: &Project,
) -> Result<Option<ReleaseCertReport>, ReleaseCertError> {
    load_report_from_extra_fields(&project.extra_fields)
}
