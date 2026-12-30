use serde::Serialize;
use std::collections::BTreeMap;

use crate::rf_spectrum_coord_model::solver::validate_plan_inputs;
use crate::rf_spectrum_coord_model::types::{
    AssignedCarrier, CoordinationRequest, FrequencyBandKhz, RegulatoryRegion, RfSpectrumError,
    RfSpectrumPlan, SpectrumScanPoint, TvExclusionRange,
};

const FNV1A_OFFSET_BASIS_64: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME_64: u64 = 0x0000_0100_0000_01b3;

#[derive(Serialize)]
struct CanonicalSpectrumPayload<'a> {
    schema_version: u32,
    region: RegulatoryRegion,
    max_noise_threshold_dbm: f32,
    bands: &'a BTreeMap<String, FrequencyBandKhz>,
    tv_exclusions: &'a [TvExclusionRange],
    scan_points: &'a [SpectrumScanPoint],
    requests: &'a [CoordinationRequest],
    assigned: &'a [AssignedCarrier],
    backup_spares: &'a [AssignedCarrier],
    checksum_fnv1a_64: u64,
}

fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash = FNV1A_OFFSET_BASIS_64;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(FNV1A_PRIME_64);
    }
    hash
}

pub fn compute_plan_checksum(plan: &RfSpectrumPlan) -> u64 {
    let payload = CanonicalSpectrumPayload {
        schema_version: plan.schema_version,
        region: plan.region,
        max_noise_threshold_dbm: plan.max_noise_threshold_dbm,
        bands: &plan.bands,
        tv_exclusions: &plan.tv_exclusions,
        scan_points: &plan.scan_points,
        requests: &plan.requests,
        assigned: &plan.assigned,
        backup_spares: &plan.backup_spares,
        checksum_fnv1a_64: 0,
    };
    match serde_json::to_vec(&payload) {
        Ok(bytes) => fnv1a_64(&bytes),
        Err(_) => 0,
    }
}

pub fn serialize_rf_spectrum_plan(plan: &RfSpectrumPlan) -> Result<String, RfSpectrumError> {
    let checksum = compute_plan_checksum(plan);
    let payload = CanonicalSpectrumPayload {
        schema_version: plan.schema_version,
        region: plan.region,
        max_noise_threshold_dbm: plan.max_noise_threshold_dbm,
        bands: &plan.bands,
        tv_exclusions: &plan.tv_exclusions,
        scan_points: &plan.scan_points,
        requests: &plan.requests,
        assigned: &plan.assigned,
        backup_spares: &plan.backup_spares,
        checksum_fnv1a_64: checksum,
    };
    serde_json::to_string(&payload).map_err(|err| RfSpectrumError::DeserializeFailed {
        detail: err.to_string(),
    })
}

pub fn deserialize_rf_spectrum_plan(raw: &str) -> Result<RfSpectrumPlan, RfSpectrumError> {
    let plan: RfSpectrumPlan =
        serde_json::from_str(raw).map_err(|err| RfSpectrumError::DeserializeFailed {
            detail: err.to_string(),
        })?;
    let actual = compute_plan_checksum(&plan);
    if plan.checksum_fnv1a_64 != actual {
        return Err(RfSpectrumError::ChecksumMismatch {
            expected: plan.checksum_fnv1a_64,
            actual,
        });
    }
    validate_plan_inputs(&plan)?;
    Ok(plan)
}
