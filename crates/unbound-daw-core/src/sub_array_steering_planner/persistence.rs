use super::types::{
    PersistedSubArrayEnvelope, SUB_ARRAY_SCHEMA_VERSION, SubArrayPlannerError, SubArraySteeringPlan,
};

const FNV1A_64_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_64_PRIME: u64 = 0x0100_0000_01b3;

pub fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash = FNV1A_64_OFFSET_BASIS;
    for byte in bytes {
        hash ^= *byte as u64;
        hash = hash.wrapping_mul(FNV1A_64_PRIME);
    }
    hash
}

fn validate_plan_finite(plan: &SubArraySteeringPlan) -> Result<(), SubArrayPlannerError> {
    if plan.schema_version != SUB_ARRAY_SCHEMA_VERSION {
        return Err(SubArrayPlannerError::SchemaVersionMismatch {
            expected: SUB_ARRAY_SCHEMA_VERSION,
            found: plan.schema_version,
        });
    }
    if !plan.center_freq_hz.is_finite() {
        return Err(SubArrayPlannerError::NonFiniteParameter("center_freq_hz"));
    }
    if !plan.speed_of_sound_mps.is_finite() || plan.speed_of_sound_mps <= 0.0 {
        return Err(SubArrayPlannerError::NonFiniteParameter(
            "speed_of_sound_mps",
        ));
    }
    if !plan.front_to_back_ratio_db.is_finite() {
        return Err(SubArrayPlannerError::NonFiniteParameter(
            "front_to_back_ratio_db",
        ));
    }
    if !plan.beamwidth_minus6db_deg.is_finite() {
        return Err(SubArrayPlannerError::NonFiniteParameter(
            "beamwidth_minus6db_deg",
        ));
    }
    if !plan.stage_bleed_avg_db.is_finite() {
        return Err(SubArrayPlannerError::NonFiniteParameter(
            "stage_bleed_avg_db",
        ));
    }
    for el in &plan.elements {
        if !el.pos_x_m.is_finite()
            || !el.pos_y_m.is_finite()
            || !el.delay_ms.is_finite()
            || !el.gain_db.is_finite()
        {
            return Err(SubArrayPlannerError::NonFiniteParameter("elements"));
        }
    }
    for bin in &plan.polar_bins {
        if !bin.azimuth_deg.is_finite() || !bin.spl_rel_db.is_finite() || !bin.phase_rad.is_finite()
        {
            return Err(SubArrayPlannerError::NonFiniteParameter("polar_bins"));
        }
    }
    for fbr in plan.freq_fbr_curve_db.values() {
        if !fbr.is_finite() {
            return Err(SubArrayPlannerError::NonFiniteParameter(
                "freq_fbr_curve_db",
            ));
        }
    }
    Ok(())
}

pub fn encode_sub_array_envelope(
    plan: &SubArraySteeringPlan,
) -> Result<PersistedSubArrayEnvelope, SubArrayPlannerError> {
    validate_plan_finite(plan)?;
    let payload_canonical_json = serde_json::to_string(plan)
        .map_err(|err| SubArrayPlannerError::Serialization(err.to_string()))?;
    let fnv1a_checksum = fnv1a_64(payload_canonical_json.as_bytes());
    Ok(PersistedSubArrayEnvelope {
        schema_version: SUB_ARRAY_SCHEMA_VERSION,
        payload_canonical_json,
        fnv1a_checksum,
    })
}

pub fn decode_sub_array_envelope(
    envelope: &PersistedSubArrayEnvelope,
) -> Result<SubArraySteeringPlan, SubArrayPlannerError> {
    if envelope.schema_version != SUB_ARRAY_SCHEMA_VERSION {
        return Err(SubArrayPlannerError::SchemaVersionMismatch {
            expected: SUB_ARRAY_SCHEMA_VERSION,
            found: envelope.schema_version,
        });
    }
    let computed = fnv1a_64(envelope.payload_canonical_json.as_bytes());
    if computed != envelope.fnv1a_checksum {
        return Err(SubArrayPlannerError::ChecksumMismatch {
            expected: envelope.fnv1a_checksum,
            found: computed,
        });
    }
    let plan: SubArraySteeringPlan = serde_json::from_str(&envelope.payload_canonical_json)
        .map_err(|err| SubArrayPlannerError::Serialization(err.to_string()))?;
    validate_plan_finite(&plan)?;
    Ok(plan)
}
