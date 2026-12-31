use super::spall_eval::validate_geometry;
use super::types::{
    BrickSpallAssessment, FNV1A_64_OFFSET_BASIS, FNV1A_64_PRIME, KILN_BRICK_SPALL_EXTRA_KEY,
    KilnAcousticSensorNode, KilnGeometrySpec, KilnSpallModelError, MAX_KILN_SENSORS,
    MAX_KILN_ZONES, RotaryKilnBrickSpallModel,
};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

const MIN_SHELL_TEMP_C: f64 = -50.0;
const MAX_SHELL_TEMP_C: f64 = 2_000.0;

#[derive(Serialize)]
struct ChecksumPayload<'a> {
    schema_version: u32,
    kiln_tag: &'a str,
    geometry: &'a KilnGeometrySpec,
    sensors: &'a BTreeMap<u16, KilnAcousticSensorNode>,
    active_sensor_ids: &'a BTreeSet<u16>,
    assessments: &'a [BrickSpallAssessment],
}

pub fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash = FNV1A_64_OFFSET_BASIS;
    for &byte in bytes {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(FNV1A_64_PRIME);
    }
    hash
}

fn validate_model_contents(model: &RotaryKilnBrickSpallModel) -> Result<(), KilnSpallModelError> {
    if model.kiln_tag.trim().is_empty() {
        return Err(KilnSpallModelError::EmptyKilnTag);
    }
    validate_geometry(&model.geometry)?;
    if model.sensors.len() > MAX_KILN_SENSORS {
        return Err(KilnSpallModelError::SensorCapacityExceeded);
    }
    for (&key_id, sensor) in &model.sensors {
        if sensor.sensor_id != key_id
            || sensor.zone_label_zh.trim().is_empty()
            || !sensor.axial_pos_m.is_finite()
            || sensor.axial_pos_m < 0.0
            || sensor.axial_pos_m > model.geometry.kiln_length_m
            || sensor.sample_rate_hz == 0
        {
            return Err(KilnSpallModelError::InvalidSpallObservation);
        }
    }
    for sensor_id in &model.active_sensor_ids {
        if !model.sensors.contains_key(sensor_id) {
            return Err(KilnSpallModelError::InvalidSpallObservation);
        }
    }
    if model.assessments.len() > MAX_KILN_ZONES {
        return Err(KilnSpallModelError::InvalidSpallObservation);
    }
    for assessment in &model.assessments {
        if !assessment.circumferential_deg.is_finite()
            || !(0.0..360.0).contains(&assessment.circumferential_deg)
            || !assessment.impact_rate_per_rev.is_finite()
            || assessment.impact_rate_per_rev < 0.0
            || !assessment.remaining_brick_ratio.is_finite()
            || !(0.0..=1.0).contains(&assessment.remaining_brick_ratio)
            || !assessment.shell_temp_c.is_finite()
            || !(MIN_SHELL_TEMP_C..=MAX_SHELL_TEMP_C).contains(&assessment.shell_temp_c)
        {
            return Err(KilnSpallModelError::InvalidSpallObservation);
        }
    }
    Ok(())
}

fn compute_model_checksum(model: &RotaryKilnBrickSpallModel) -> Result<u64, KilnSpallModelError> {
    let payload = ChecksumPayload {
        schema_version: model.schema_version,
        kiln_tag: &model.kiln_tag,
        geometry: &model.geometry,
        sensors: &model.sensors,
        active_sensor_ids: &model.active_sensor_ids,
        assessments: &model.assessments,
    };
    let bytes = serde_json::to_vec(&payload)
        .map_err(|err| KilnSpallModelError::CodecFailed(err.to_string()))?;
    Ok(fnv1a_64(&bytes))
}

pub fn seal_spall_model(model: &mut RotaryKilnBrickSpallModel) -> Result<u64, KilnSpallModelError> {
    validate_model_contents(model)?;
    let checksum = compute_model_checksum(model)?;
    model.checksum_fnv1a64 = checksum;
    Ok(checksum)
}

pub fn verify_spall_model(model: &RotaryKilnBrickSpallModel) -> Result<(), KilnSpallModelError> {
    validate_model_contents(model)?;
    let expected = compute_model_checksum(model)?;
    if model.checksum_fnv1a64 != expected {
        return Err(KilnSpallModelError::ChecksumMismatch {
            expected,
            actual: model.checksum_fnv1a64,
        });
    }
    Ok(())
}

pub fn save_spall_model_to_extra_fields(
    extra_fields: &mut BTreeMap<String, serde_json::Value>,
    model: &RotaryKilnBrickSpallModel,
) -> Result<(), KilnSpallModelError> {
    verify_spall_model(model)?;
    let value = serde_json::to_value(model)
        .map_err(|err| KilnSpallModelError::CodecFailed(err.to_string()))?;
    extra_fields.insert(KILN_BRICK_SPALL_EXTRA_KEY.to_string(), value);
    Ok(())
}

pub fn load_spall_model_from_extra_fields(
    extra_fields: &BTreeMap<String, serde_json::Value>,
) -> Result<RotaryKilnBrickSpallModel, KilnSpallModelError> {
    let value = extra_fields
        .get(KILN_BRICK_SPALL_EXTRA_KEY)
        .ok_or_else(|| {
            KilnSpallModelError::CodecFailed("扩展字段中未找到回转窑剥落模型条目".to_string())
        })?;
    let model: RotaryKilnBrickSpallModel = serde_json::from_value(value.clone())
        .map_err(|err| KilnSpallModelError::CodecFailed(err.to_string()))?;
    verify_spall_model(&model)?;
    Ok(model)
}
