use crate::intercom_matrix_routing_model::types::{IntercomMatrixError, IntercomMatrixPlan};

const FNV1A_64_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV1A_64_PRIME: u64 = 0x100000001b3;

fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash = FNV1A_64_OFFSET_BASIS;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(FNV1A_64_PRIME);
    }
    hash
}

pub fn compute_matrix_checksum(plan: &IntercomMatrixPlan) -> u64 {
    let mut canonical = plan.clone();
    canonical.checksum_fnv1a_64 = 0;
    match serde_json::to_vec(&canonical) {
        Ok(bytes) => fnv1a_64(&bytes),
        Err(_) => 0,
    }
}

pub fn serialize_intercom_matrix(plan: &IntercomMatrixPlan) -> Result<String, IntercomMatrixError> {
    let mut canonical = plan.clone();
    canonical.checksum_fnv1a_64 = compute_matrix_checksum(&canonical);
    serde_json::to_string(&canonical).map_err(|err| IntercomMatrixError::DeserializeFailed {
        detail: err.to_string(),
    })
}

pub fn deserialize_intercom_matrix(raw: &str) -> Result<IntercomMatrixPlan, IntercomMatrixError> {
    let plan: IntercomMatrixPlan =
        serde_json::from_str(raw).map_err(|err| IntercomMatrixError::DeserializeFailed {
            detail: err.to_string(),
        })?;
    let actual = compute_matrix_checksum(&plan);
    if plan.checksum_fnv1a_64 != actual {
        return Err(IntercomMatrixError::ChecksumMismatch {
            expected: plan.checksum_fnv1a_64,
            actual,
        });
    }
    Ok(plan)
}
