use super::types::{
    CINEMA_SPL_LFE_SCHEMA_VERSION, CinemaSplCalibrationError, CinemaSplLfeCalibrationPlan,
};

const FNV1A_64_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_64_PRIME: u64 = 0x0000_0100_0000_01b3;

fn fnv1a_64_bytes(bytes: &[u8]) -> u64 {
    let mut hash = FNV1A_64_OFFSET_BASIS;
    for &byte in bytes {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(FNV1A_64_PRIME);
    }
    hash
}

pub fn compute_spl_plan_checksum(plan: &CinemaSplLfeCalibrationPlan) -> u64 {
    let mut normalized = plan.clone();
    normalized.checksum_fnv1a_64 = 0;
    match serde_json::to_vec(&normalized) {
        Ok(bytes) => fnv1a_64_bytes(&bytes),
        Err(_) => 0,
    }
}

pub fn serialize_spl_calibration_plan(
    plan: &CinemaSplLfeCalibrationPlan,
) -> Result<String, CinemaSplCalibrationError> {
    if plan.schema_version != CINEMA_SPL_LFE_SCHEMA_VERSION {
        return Err(CinemaSplCalibrationError::UnsupportedSchemaVersion {
            expected: CINEMA_SPL_LFE_SCHEMA_VERSION,
            actual: plan.schema_version,
        });
    }
    let mut signed = plan.clone();
    signed.checksum_fnv1a_64 = compute_spl_plan_checksum(&signed);
    serde_json::to_string_pretty(&signed).map_err(|err| CinemaSplCalibrationError::CodecFailed {
        detail: err.to_string(),
    })
}

pub fn deserialize_spl_calibration_plan(
    raw: &str,
) -> Result<CinemaSplLfeCalibrationPlan, CinemaSplCalibrationError> {
    let parsed: CinemaSplLfeCalibrationPlan =
        serde_json::from_str(raw).map_err(|err| CinemaSplCalibrationError::CodecFailed {
            detail: err.to_string(),
        })?;
    if parsed.schema_version != CINEMA_SPL_LFE_SCHEMA_VERSION {
        return Err(CinemaSplCalibrationError::UnsupportedSchemaVersion {
            expected: CINEMA_SPL_LFE_SCHEMA_VERSION,
            actual: parsed.schema_version,
        });
    }
    let expected = compute_spl_plan_checksum(&parsed);
    if parsed.checksum_fnv1a_64 != expected {
        return Err(CinemaSplCalibrationError::ChecksumMismatch {
            expected,
            actual: parsed.checksum_fnv1a_64,
        });
    }
    Ok(parsed)
}
