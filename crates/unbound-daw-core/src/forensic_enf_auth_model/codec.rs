use super::analyzer::validate_enf_auth_plan;
use super::types::{
    FORENSIC_ENF_SCHEMA_KEY, FORENSIC_ENF_SCHEMA_VERSION, ForensicEnfAuthError,
    ForensicEnfAuthPlan, PowerGridNominalStandard,
};

const FNV_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV_PRIME: u64 = 0x100000001b3;

fn hash_bytes(state: &mut u64, bytes: &[u8]) {
    for &byte in bytes {
        *state ^= u64::from(byte);
        *state = state.wrapping_mul(FNV_PRIME);
    }
}

fn hash_u32(state: &mut u64, value: u32) {
    hash_bytes(state, &value.to_le_bytes());
}

fn hash_u64(state: &mut u64, value: u64) {
    hash_bytes(state, &value.to_le_bytes());
}

fn hash_f64(state: &mut u64, value: f64) {
    let normalized = if value == 0.0 { 0.0 } else { value };
    if normalized.is_finite() && normalized.abs() < 1.0e12 {
        let scaled = (normalized * 1.0e9).round() as i128;
        hash_bytes(state, &scaled.to_le_bytes());
    } else {
        hash_bytes(state, &normalized.to_bits().to_le_bytes());
    }
}

fn hash_str(state: &mut u64, value: &str) {
    hash_u64(state, value.len() as u64);
    hash_bytes(state, value.as_bytes());
}

pub fn compute_enf_plan_checksum(plan: &ForensicEnfAuthPlan) -> u64 {
    let mut state = FNV_OFFSET_BASIS;
    hash_str(&mut state, FORENSIC_ENF_SCHEMA_KEY);
    hash_u32(&mut state, plan.schema_version);
    hash_str(&mut state, &plan.exhibit_id);
    hash_str(&mut state, &plan.region_grid_label);
    let standard_tag: u8 = match plan.nominal_standard {
        PowerGridNominalStandard::Grid50Hz => 50,
        PowerGridNominalStandard::Grid60Hz => 60,
    };
    hash_bytes(&mut state, &[standard_tag]);
    hash_f64(&mut state, plan.frame_hop_sec);
    hash_u64(&mut state, plan.ref_start_epoch_s);

    hash_u64(&mut state, plan.reference_grid_hz.len() as u64);
    for &value in &plan.reference_grid_hz {
        hash_f64(&mut state, value);
    }

    hash_u64(&mut state, plan.extracted_enf.len() as u64);
    for point in &plan.extracted_enf {
        hash_u32(&mut state, point.frame_index);
        hash_f64(&mut state, point.time_sec);
        hash_f64(&mut state, point.freq_hz);
        hash_f64(&mut state, point.phase_rad);
        hash_f64(&mut state, point.snr_db);
        hash_f64(&mut state, point.noise_floor_dbfs);
        hash_f64(&mut state, point.dc_offset_linear);
    }

    hash_f64(&mut state, plan.thresholds.min_ncc_match);
    hash_f64(&mut state, plan.thresholds.min_mean_enf_snr_db);
    hash_f64(&mut state, plan.thresholds.max_freq_step_mhz);
    hash_f64(&mut state, plan.thresholds.max_phase_jump_rad);
    hash_f64(&mut state, plan.thresholds.max_noise_floor_jump_db);
    hash_f64(&mut state, plan.thresholds.max_dc_shift_linear);

    state
}

pub fn serialize_enf_auth_plan(plan: &ForensicEnfAuthPlan) -> Result<String, ForensicEnfAuthError> {
    validate_enf_auth_plan(plan)?;
    let mut stamped = plan.clone();
    stamped.checksum_fnv1a_64 = compute_enf_plan_checksum(&stamped);
    serde_json::to_string_pretty(&stamped).map_err(|err| ForensicEnfAuthError::CodecFailed {
        detail: err.to_string(),
    })
}

pub fn deserialize_enf_auth_plan(raw: &str) -> Result<ForensicEnfAuthPlan, ForensicEnfAuthError> {
    let plan: ForensicEnfAuthPlan =
        serde_json::from_str(raw).map_err(|err| ForensicEnfAuthError::CodecFailed {
            detail: err.to_string(),
        })?;

    if plan.schema_version != FORENSIC_ENF_SCHEMA_VERSION {
        return Err(ForensicEnfAuthError::UnsupportedSchemaVersion {
            expected: FORENSIC_ENF_SCHEMA_VERSION,
            actual: plan.schema_version,
        });
    }

    let expected = compute_enf_plan_checksum(&plan);
    if plan.checksum_fnv1a_64 != expected {
        return Err(ForensicEnfAuthError::ChecksumMismatch {
            expected,
            actual: plan.checksum_fnv1a_64,
        });
    }

    validate_enf_auth_plan(&plan)?;
    Ok(plan)
}
