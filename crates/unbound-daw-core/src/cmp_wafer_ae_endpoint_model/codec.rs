use std::collections::BTreeMap;

use crate::cmp_wafer_ae_endpoint_model::types::{
    CmpEndpointAssessment, CmpModelError, EXTRA_FIELDS_KEY, FNV1A_64_OFFSET_BASIS, FNV1A_64_PRIME,
};

pub fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash = FNV1A_64_OFFSET_BASIS;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(FNV1A_64_PRIME);
    }
    hash
}

fn feed_bytes(hash: &mut u64, bytes: &[u8]) {
    for byte in bytes {
        *hash ^= u64::from(*byte);
        *hash = hash.wrapping_mul(FNV1A_64_PRIME);
    }
}

pub fn compute_assessment_fingerprint(assessment: &CmpEndpointAssessment) -> u64 {
    let mut hash = FNV1A_64_OFFSET_BASIS;
    feed_bytes(&mut hash, EXTRA_FIELDS_KEY.as_bytes());
    feed_bytes(&mut hash, &[assessment.layer.as_code()]);
    feed_bytes(&mut hash, &[assessment.state.as_code()]);
    feed_bytes(
        &mut hash,
        &assessment.endpoint_confidence_pct.to_bits().to_le_bytes(),
    );
    feed_bytes(&mut hash, &assessment.overpolish_elapsed_ms.to_le_bytes());
    feed_bytes(
        &mut hash,
        &assessment.scratch_risk_score.to_bits().to_le_bytes(),
    );
    feed_bytes(
        &mut hash,
        &assessment.pad_wear_index.to_bits().to_le_bytes(),
    );
    hash
}

fn validate_assessment_finite(assessment: &CmpEndpointAssessment) -> Result<(), CmpModelError> {
    if !assessment.endpoint_confidence_pct.is_finite()
        || !assessment.scratch_risk_score.is_finite()
        || !assessment.pad_wear_index.is_finite()
    {
        return Err(CmpModelError::NonFiniteAssessmentField);
    }
    Ok(())
}

pub fn seal_assessment(assessment: &mut CmpEndpointAssessment) -> Result<u64, CmpModelError> {
    validate_assessment_finite(assessment)?;
    let fingerprint = compute_assessment_fingerprint(assessment);
    assessment.fingerprint_fnv1a64 = fingerprint;
    Ok(fingerprint)
}

pub fn verify_assessment_fingerprint(
    assessment: &CmpEndpointAssessment,
) -> Result<(), CmpModelError> {
    validate_assessment_finite(assessment)?;
    let expected = compute_assessment_fingerprint(assessment);
    if assessment.fingerprint_fnv1a64 != expected {
        return Err(CmpModelError::FingerprintMismatch {
            expected,
            actual: assessment.fingerprint_fnv1a64,
        });
    }
    Ok(())
}

pub fn encode_extra_fields(assessment: &CmpEndpointAssessment) -> Result<Vec<u8>, CmpModelError> {
    verify_assessment_fingerprint(assessment)?;
    serde_json::to_vec(assessment).map_err(|err| CmpModelError::EncodeFailed {
        detail: err.to_string(),
    })
}

pub fn decode_extra_fields(payload: &[u8]) -> Result<CmpEndpointAssessment, CmpModelError> {
    let assessment: CmpEndpointAssessment =
        serde_json::from_slice(payload).map_err(|err| CmpModelError::DecodeFailed {
            detail: err.to_string(),
        })?;
    verify_assessment_fingerprint(&assessment)?;
    Ok(assessment)
}

pub fn save_to_extra_fields(
    extra_fields: &mut BTreeMap<String, serde_json::Value>,
    assessment: &CmpEndpointAssessment,
) -> Result<(), CmpModelError> {
    verify_assessment_fingerprint(assessment)?;
    let value = serde_json::to_value(assessment).map_err(|err| CmpModelError::EncodeFailed {
        detail: err.to_string(),
    })?;
    extra_fields.insert(EXTRA_FIELDS_KEY.to_owned(), value);
    Ok(())
}

pub fn load_from_extra_fields(
    extra_fields: &BTreeMap<String, serde_json::Value>,
) -> Result<Option<CmpEndpointAssessment>, CmpModelError> {
    let Some(value) = extra_fields.get(EXTRA_FIELDS_KEY) else {
        return Ok(None);
    };
    let assessment: CmpEndpointAssessment =
        serde_json::from_value(value.clone()).map_err(|err| CmpModelError::DecodeFailed {
            detail: err.to_string(),
        })?;
    verify_assessment_fingerprint(&assessment)?;
    Ok(Some(assessment))
}
