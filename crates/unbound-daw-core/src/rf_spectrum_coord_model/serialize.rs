use crate::rf_spectrum_coord_model::types::{
    RF_SPECTRUM_SCHEMA_VERSION, RfSpectrumError, RfSpectrumPlan,
};

const FNV1A_64_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_64_PRIME: u64 = 0x0000_0100_0000_01b3;

fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash = FNV1A_64_OFFSET_BASIS;
    for byte in bytes {
        hash ^= *byte as u64;
        hash = hash.wrapping_mul(FNV1A_64_PRIME);
    }
    hash
}

pub fn compute_plan_checksum(plan: &RfSpectrumPlan) -> u64 {
    let mut canonical = plan.clone();
    canonical.checksum_fnv1a_64 = 0;
    let Ok(bytes) = serde_json::to_vec(&canonical) else {
        return 0;
    };
    fnv1a_64(&bytes)
}

pub fn serialize_rf_spectrum_plan(plan: &RfSpectrumPlan) -> Result<String, RfSpectrumError> {
    if !plan.max_noise_threshold_dbm.is_finite() {
        return Err(RfSpectrumError::NonFiniteScanSample);
    }
    for point in &plan.scan_points {
        if !point.noise_floor_dbm.is_finite() {
            return Err(RfSpectrumError::NonFiniteScanSample);
        }
    }
    for carrier in plan.assigned.iter().chain(plan.backup_spares.iter()) {
        if !carrier.estimated_noise_dbm.is_finite() {
            return Err(RfSpectrumError::NonFiniteScanSample);
        }
    }
    let mut normalized = plan.clone();
    normalized.schema_version = RF_SPECTRUM_SCHEMA_VERSION;
    normalized.checksum_fnv1a_64 = compute_plan_checksum(&normalized);
    serde_json::to_string(&normalized).map_err(|err| RfSpectrumError::DeserializeFailed {
        detail: err.to_string(),
    })
}

pub fn deserialize_rf_spectrum_plan(raw: &str) -> Result<RfSpectrumPlan, RfSpectrumError> {
    let parsed: RfSpectrumPlan =
        serde_json::from_str(raw).map_err(|err| RfSpectrumError::DeserializeFailed {
            detail: err.to_string(),
        })?;
    let actual = compute_plan_checksum(&parsed);
    if actual != parsed.checksum_fnv1a_64 {
        return Err(RfSpectrumError::ChecksumMismatch {
            expected: parsed.checksum_fnv1a_64,
            actual,
        });
    }
    Ok(parsed)
}
