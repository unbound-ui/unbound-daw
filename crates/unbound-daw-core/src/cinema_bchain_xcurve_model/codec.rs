use serde::Serialize;

use crate::cinema_bchain_xcurve_model::types::{
    CINEMA_XCURVE_SCHEMA_VERSION, CinemaBChainXCurvePlan, CinemaCurveStandard, CinemaXCurveError,
    ProjectionScreenKind,
};
use crate::cinema_bchain_xcurve_model::xcurve::validate_xcurve_plan;

const FNV1A_OFFSET_BASIS_64: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME_64: u64 = 0x0000_0100_0000_01b3;

#[derive(Serialize)]
struct CanonicalGeometryPayload {
    length_m: String,
    width_m: String,
    height_m: String,
    seat_count: u16,
    screen_to_reference_m: String,
    rt60_midband_s: String,
}

#[derive(Serialize)]
struct CanonicalXCurvePayload<'a> {
    schema_version: u32,
    hall_name: &'a str,
    standard: CinemaCurveStandard,
    screen_kind: ProjectionScreenKind,
    geometry: CanonicalGeometryPayload,
    max_eq_boost_db: String,
    max_eq_cut_db: String,
    measured_channels: Vec<(&'a str, Vec<String>)>,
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

fn canonical_f64_text(value: f64) -> String {
    let normalized = if value == 0.0 { 0.0 } else { value };
    format!("{normalized:.9}")
}

pub fn compute_xcurve_plan_checksum(plan: &CinemaBChainXCurvePlan) -> u64 {
    let measured_channels = plan
        .measured_channel_bands_db
        .iter()
        .map(|(channel_id, bands)| {
            let formatted = bands
                .iter()
                .copied()
                .map(canonical_f64_text)
                .collect::<Vec<_>>();
            (channel_id.as_str(), formatted)
        })
        .collect::<Vec<_>>();

    let payload = CanonicalXCurvePayload {
        schema_version: plan.schema_version,
        hall_name: &plan.hall_name,
        standard: plan.standard,
        screen_kind: plan.screen_kind,
        geometry: CanonicalGeometryPayload {
            length_m: canonical_f64_text(plan.geometry.length_m),
            width_m: canonical_f64_text(plan.geometry.width_m),
            height_m: canonical_f64_text(plan.geometry.height_m),
            seat_count: plan.geometry.seat_count,
            screen_to_reference_m: canonical_f64_text(plan.geometry.screen_to_reference_m),
            rt60_midband_s: canonical_f64_text(plan.geometry.rt60_midband_s),
        },
        max_eq_boost_db: canonical_f64_text(plan.max_eq_boost_db),
        max_eq_cut_db: canonical_f64_text(plan.max_eq_cut_db),
        measured_channels,
        checksum_fnv1a_64: 0,
    };
    match serde_json::to_vec(&payload) {
        Ok(bytes) => fnv1a_64(&bytes),
        Err(_) => 0,
    }
}

pub fn serialize_xcurve_plan(plan: &CinemaBChainXCurvePlan) -> Result<String, CinemaXCurveError> {
    validate_xcurve_plan(plan)?;
    let mut signed = plan.clone();
    signed.checksum_fnv1a_64 = compute_xcurve_plan_checksum(&signed);
    serde_json::to_string_pretty(&signed).map_err(|err| CinemaXCurveError::CodecFailed {
        detail: err.to_string(),
    })
}

pub fn deserialize_xcurve_plan(raw: &str) -> Result<CinemaBChainXCurvePlan, CinemaXCurveError> {
    let plan: CinemaBChainXCurvePlan =
        serde_json::from_str(raw).map_err(|err| CinemaXCurveError::CodecFailed {
            detail: err.to_string(),
        })?;
    if plan.schema_version != CINEMA_XCURVE_SCHEMA_VERSION {
        return Err(CinemaXCurveError::UnsupportedSchemaVersion {
            expected: CINEMA_XCURVE_SCHEMA_VERSION,
            actual: plan.schema_version,
        });
    }
    let expected = compute_xcurve_plan_checksum(&plan);
    if plan.checksum_fnv1a_64 != expected {
        return Err(CinemaXCurveError::ChecksumMismatch {
            expected,
            actual: plan.checksum_fnv1a_64,
        });
    }
    validate_xcurve_plan(&plan)?;
    Ok(plan)
}
