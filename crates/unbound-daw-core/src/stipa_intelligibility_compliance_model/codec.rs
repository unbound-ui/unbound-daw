use crate::stipa_intelligibility_compliance_model::stipa::evaluate_facility_stipa_compliance;
use crate::stipa_intelligibility_compliance_model::types::{
    STIPA_COMPLIANCE_SCHEMA_VERSION, StipaComplianceError, StipaCompliancePlan,
};

const FNV1A_64_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV1A_64_PRIME: u64 = 0x100000001b3;

fn fnv1a_64_bytes(bytes: &[u8]) -> u64 {
    let mut hash = FNV1A_64_OFFSET_BASIS;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(FNV1A_64_PRIME);
    }
    hash
}

pub fn compute_stipa_plan_checksum(plan: &StipaCompliancePlan) -> u64 {
    let mut normalized = plan.clone();
    normalized.checksum_fnv1a_64 = 0;
    match serde_json::to_vec(&normalized) {
        Ok(bytes) => fnv1a_64_bytes(&bytes),
        Err(_) => 0,
    }
}

pub fn serialize_stipa_plan(plan: &StipaCompliancePlan) -> Result<String, StipaComplianceError> {
    let _ = evaluate_facility_stipa_compliance(plan)?;
    let mut normalized = plan.clone();
    normalized.checksum_fnv1a_64 = compute_stipa_plan_checksum(&normalized);
    serde_json::to_string(&normalized).map_err(|err| StipaComplianceError::CodecFailed {
        detail: err.to_string(),
    })
}

pub fn deserialize_stipa_plan(raw: &str) -> Result<StipaCompliancePlan, StipaComplianceError> {
    let plan: StipaCompliancePlan =
        serde_json::from_str(raw).map_err(|err| StipaComplianceError::CodecFailed {
            detail: err.to_string(),
        })?;
    if plan.schema_version != STIPA_COMPLIANCE_SCHEMA_VERSION {
        return Err(StipaComplianceError::UnsupportedSchemaVersion {
            expected: STIPA_COMPLIANCE_SCHEMA_VERSION,
            actual: plan.schema_version,
        });
    }
    let expected = compute_stipa_plan_checksum(&plan);
    if plan.checksum_fnv1a_64 != expected {
        return Err(StipaComplianceError::ChecksumMismatch {
            expected,
            actual: plan.checksum_fnv1a_64,
        });
    }
    let _ = evaluate_facility_stipa_compliance(&plan)?;
    Ok(plan)
}
