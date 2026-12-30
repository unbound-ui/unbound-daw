use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::autosave::fnv1a_64;
use crate::model::Project;
use crate::release_stress_harness::error::ReleaseCertError;
use crate::release_stress_harness::report::ReleaseCertReport;
use crate::release_stress_harness::{RELEASE_CERT_SCHEMA_V1, RELEASE_STRESS_CERT_EXT_KEY};

#[derive(Debug, Clone, Serialize, Deserialize)]
struct PersistedReleaseCertEnvelope {
    schema_version: u32,
    fnv1a_64: u64,
    report: ReleaseCertReport,
}

pub fn save_release_cert_to_extra_fields(
    extra_fields: &mut BTreeMap<String, Value>,
    report: &ReleaseCertReport,
) -> Result<(), ReleaseCertError> {
    if report.schema_version != RELEASE_CERT_SCHEMA_V1 {
        return Err(ReleaseCertError::UnsupportedSchemaVersion {
            found: report.schema_version,
            expected: RELEASE_CERT_SCHEMA_V1,
        });
    }
    let expected_fingerprint = ReleaseCertReport::compute_summary_fingerprint(
        report.schema_version,
        report.verdict,
        &report.scenario_verdicts,
        &report.failed_reasons_zh,
    );
    if report.summary_fingerprint_u64 != expected_fingerprint {
        return Err(ReleaseCertError::IntegrityMismatch {
            expected: expected_fingerprint,
            actual: report.summary_fingerprint_u64,
        });
    }
    let canonical_bytes = serde_json::to_vec(report)
        .map_err(|err| ReleaseCertError::Serialization(err.to_string()))?;
    let checksum = fnv1a_64(&canonical_bytes);
    let envelope = PersistedReleaseCertEnvelope {
        schema_version: RELEASE_CERT_SCHEMA_V1,
        fnv1a_64: checksum,
        report: report.clone(),
    };
    let value = serde_json::to_value(&envelope)
        .map_err(|err| ReleaseCertError::Serialization(err.to_string()))?;
    extra_fields.insert(RELEASE_STRESS_CERT_EXT_KEY.to_owned(), value);
    Ok(())
}

pub fn load_release_cert_from_extra_fields(
    extra_fields: &BTreeMap<String, Value>,
) -> Result<Option<ReleaseCertReport>, ReleaseCertError> {
    let Some(raw) = extra_fields.get(RELEASE_STRESS_CERT_EXT_KEY) else {
        return Ok(None);
    };
    let envelope: PersistedReleaseCertEnvelope = serde_json::from_value(raw.clone())
        .map_err(|err| ReleaseCertError::Serialization(err.to_string()))?;
    if envelope.schema_version != RELEASE_CERT_SCHEMA_V1 {
        return Err(ReleaseCertError::UnsupportedSchemaVersion {
            found: envelope.schema_version,
            expected: RELEASE_CERT_SCHEMA_V1,
        });
    }
    if envelope.report.schema_version != RELEASE_CERT_SCHEMA_V1 {
        return Err(ReleaseCertError::UnsupportedSchemaVersion {
            found: envelope.report.schema_version,
            expected: RELEASE_CERT_SCHEMA_V1,
        });
    }
    let canonical_bytes = serde_json::to_vec(&envelope.report)
        .map_err(|err| ReleaseCertError::Serialization(err.to_string()))?;
    let actual_checksum = fnv1a_64(&canonical_bytes);
    if envelope.fnv1a_64 != actual_checksum {
        return Err(ReleaseCertError::IntegrityMismatch {
            expected: envelope.fnv1a_64,
            actual: actual_checksum,
        });
    }
    let expected_fingerprint = ReleaseCertReport::compute_summary_fingerprint(
        envelope.report.schema_version,
        envelope.report.verdict,
        &envelope.report.scenario_verdicts,
        &envelope.report.failed_reasons_zh,
    );
    if envelope.report.summary_fingerprint_u64 != expected_fingerprint {
        return Err(ReleaseCertError::IntegrityMismatch {
            expected: expected_fingerprint,
            actual: envelope.report.summary_fingerprint_u64,
        });
    }
    Ok(Some(envelope.report))
}

pub fn save_release_cert_report(
    project: &mut Project,
    report: &ReleaseCertReport,
) -> Result<(), ReleaseCertError> {
    save_release_cert_to_extra_fields(&mut project.extra_fields, report)
}

pub fn load_release_cert_report(
    project: &Project,
) -> Result<Option<ReleaseCertReport>, ReleaseCertError> {
    load_release_cert_from_extra_fields(&project.extra_fields)
}

pub fn remove_release_cert_report(project: &mut Project) -> bool {
    project
        .extra_fields
        .remove(RELEASE_STRESS_CERT_EXT_KEY)
        .is_some()
}
