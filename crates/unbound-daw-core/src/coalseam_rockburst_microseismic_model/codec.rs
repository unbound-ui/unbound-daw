use std::collections::BTreeMap;

use super::model::{
    COALSEAM_MICROSEISMIC_EXTRA_KEY, COALSEAM_MODEL_SCHEMA_VERSION, CoalseamModelError,
    CoalseamRockburstMicroseismicModel, FNV1A_64_OFFSET_BASIS, FNV1A_64_PRIME,
    MAX_MICROSEISMIC_EVENTS, MAX_WORKFACE_GEOPHONES,
};
use super::solver::validate_velocity_params;

pub fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash = FNV1A_64_OFFSET_BASIS;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(FNV1A_64_PRIME);
    }
    hash
}

fn push_len_prefixed_str(buf: &mut Vec<u8>, text: &str) {
    let bytes = text.as_bytes();
    buf.extend_from_slice(&(bytes.len() as u64).to_le_bytes());
    buf.extend_from_slice(bytes);
}

fn push_f64_canonical(buf: &mut Vec<u8>, value: f64) {
    let normalized = if value == 0.0 { 0.0_f64 } else { value };
    buf.extend_from_slice(&normalized.to_bits().to_le_bytes());
}

fn validate_model_fields(
    model: &CoalseamRockburstMicroseismicModel,
) -> Result<(), CoalseamModelError> {
    if model.schema_version != COALSEAM_MODEL_SCHEMA_VERSION {
        return Err(CoalseamModelError::CodecFailed);
    }
    if model.workface_code.trim().is_empty() {
        return Err(CoalseamModelError::EmptyWorkfaceCode);
    }
    validate_velocity_params(&model.velocity)?;
    if model.geophones.len() > MAX_WORKFACE_GEOPHONES
        || model.active_channel_ids.len() > MAX_WORKFACE_GEOPHONES
    {
        return Err(CoalseamModelError::GeophoneCapacityExceeded);
    }
    for (key, spec) in &model.geophones {
        if *key != spec.channel_id {
            return Err(CoalseamModelError::CodecFailed);
        }
        if !spec.east_m.is_finite()
            || !spec.north_m.is_finite()
            || !spec.depth_m.is_finite()
            || spec.depth_m < 0.0
            || spec.sample_rate_hz == 0
        {
            return Err(CoalseamModelError::InvalidObservationMetric);
        }
    }
    if model.events.len() > MAX_MICROSEISMIC_EVENTS {
        return Err(CoalseamModelError::EventCapacityExceeded);
    }
    for event in &model.events {
        if !event.east_m.is_finite()
            || !event.north_m.is_finite()
            || !event.depth_m.is_finite()
            || event.depth_m < 0.0
            || !event.energy_joules.is_finite()
            || event.energy_joules < 0.0
            || !event.local_magnitude_ml.is_finite()
            || !event.p_s_diff_s.is_finite()
            || event.p_s_diff_s < 0.0
            || !event.energy_index_ei.is_finite()
            || event.energy_index_ei < 0.0
        {
            return Err(CoalseamModelError::InvalidObservationMetric);
        }
    }
    Ok(())
}

fn compute_model_checksum(model: &CoalseamRockburstMicroseismicModel) -> u64 {
    let mut buf = Vec::new();
    buf.extend_from_slice(&model.schema_version.to_le_bytes());
    push_len_prefixed_str(&mut buf, &model.mine_name_zh);
    push_len_prefixed_str(&mut buf, &model.workface_code);
    push_f64_canonical(&mut buf, model.velocity.p_wave_speed_m_s);
    push_f64_canonical(&mut buf, model.velocity.s_wave_speed_m_s);
    push_f64_canonical(&mut buf, model.velocity.quality_factor_q);
    buf.extend_from_slice(&(model.geophones.len() as u64).to_le_bytes());
    for (key, spec) in &model.geophones {
        buf.extend_from_slice(&key.to_le_bytes());
        buf.extend_from_slice(&spec.channel_id.to_le_bytes());
        push_len_prefixed_str(&mut buf, &spec.label_zh);
        buf.push(spec.zone.tag_byte());
        push_f64_canonical(&mut buf, spec.east_m);
        push_f64_canonical(&mut buf, spec.north_m);
        push_f64_canonical(&mut buf, spec.depth_m);
        buf.extend_from_slice(&spec.sample_rate_hz.to_le_bytes());
        buf.push(u8::from(spec.enabled));
    }
    buf.extend_from_slice(&(model.active_channel_ids.len() as u64).to_le_bytes());
    for channel_id in &model.active_channel_ids {
        buf.extend_from_slice(&channel_id.to_le_bytes());
    }
    buf.extend_from_slice(&(model.events.len() as u64).to_le_bytes());
    for event in &model.events {
        buf.extend_from_slice(&event.event_id.to_le_bytes());
        buf.extend_from_slice(&event.timestamp_ms.to_le_bytes());
        push_f64_canonical(&mut buf, event.east_m);
        push_f64_canonical(&mut buf, event.north_m);
        push_f64_canonical(&mut buf, event.depth_m);
        push_f64_canonical(&mut buf, event.energy_joules);
        push_f64_canonical(&mut buf, event.local_magnitude_ml);
        push_f64_canonical(&mut buf, event.p_s_diff_s);
        push_f64_canonical(&mut buf, event.energy_index_ei);
        buf.push(event.zone.tag_byte());
    }
    fnv1a_64(&buf)
}

pub fn seal_microseismic_model(
    model: &mut CoalseamRockburstMicroseismicModel,
) -> Result<u64, CoalseamModelError> {
    validate_model_fields(model)?;
    let sum = compute_model_checksum(model);
    model.checksum_fnv1a64 = sum;
    Ok(sum)
}

pub fn verify_microseismic_model(
    model: &CoalseamRockburstMicroseismicModel,
) -> Result<(), CoalseamModelError> {
    validate_model_fields(model)?;
    let expected = compute_model_checksum(model);
    if expected != model.checksum_fnv1a64 {
        return Err(CoalseamModelError::ChecksumMismatch);
    }
    Ok(())
}

pub fn save_to_extra_fields(
    extra_fields: &mut BTreeMap<String, String>,
    model: &CoalseamRockburstMicroseismicModel,
) -> Result<u64, CoalseamModelError> {
    verify_microseismic_model(model)?;
    let encoded = serde_json::to_string(model).map_err(|_| CoalseamModelError::CodecFailed)?;
    extra_fields.insert(String::from(COALSEAM_MICROSEISMIC_EXTRA_KEY), encoded);
    Ok(model.checksum_fnv1a64)
}

pub fn load_from_extra_fields(
    extra_fields: &BTreeMap<String, String>,
) -> Result<Option<CoalseamRockburstMicroseismicModel>, CoalseamModelError> {
    let Some(raw) = extra_fields.get(COALSEAM_MICROSEISMIC_EXTRA_KEY) else {
        return Ok(None);
    };
    let model: CoalseamRockburstMicroseismicModel =
        serde_json::from_str(raw).map_err(|_| CoalseamModelError::CodecFailed)?;
    verify_microseismic_model(&model)?;
    Ok(Some(model))
}
