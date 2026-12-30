use super::types::{InterpSessionError, InterpSessionModel, fnv1a_64};

fn compute_model_checksum(model: &InterpSessionModel) -> Result<u64, InterpSessionError> {
    let mut canonical = model.clone();
    canonical.checksum_fnv1a_64 = 0;
    let bytes = serde_json::to_vec(&canonical)
        .map_err(|err| InterpSessionError::SerializationFailed(err.to_string()))?;
    Ok(fnv1a_64(&bytes))
}

pub fn recompute_checksum_impl(model: &mut InterpSessionModel) -> Result<u64, InterpSessionError> {
    let digest = compute_model_checksum(model)?;
    model.checksum_fnv1a_64 = digest;
    Ok(digest)
}

pub fn verify_checksum_impl(model: &InterpSessionModel) -> Result<(), InterpSessionError> {
    let actual = compute_model_checksum(model)?;
    if model.checksum_fnv1a_64 != actual {
        return Err(InterpSessionError::ChecksumMismatch {
            expected: model.checksum_fnv1a_64,
            actual,
        });
    }
    Ok(())
}

pub fn export_extra_field_json_impl(
    model: &InterpSessionModel,
) -> Result<String, InterpSessionError> {
    let mut copy = model.clone();
    let digest = compute_model_checksum(&copy)?;
    copy.checksum_fnv1a_64 = digest;
    serde_json::to_string(&copy)
        .map_err(|err| InterpSessionError::SerializationFailed(err.to_string()))
}

pub fn import_extra_field_json_impl(
    payload: &str,
) -> Result<InterpSessionModel, InterpSessionError> {
    let model: InterpSessionModel = serde_json::from_str(payload)
        .map_err(|err| InterpSessionError::SerializationFailed(err.to_string()))?;
    verify_checksum_impl(&model)?;
    Ok(model)
}
