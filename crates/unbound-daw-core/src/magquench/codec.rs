use std::collections::BTreeMap;

use super::quench_eval::{validate_assessment, validate_coil_spec, validate_sensor_node};
use super::types::{
    FNV1A_64_OFFSET_BASIS, FNV1A_64_PRIME, MAGQUENCH_EXTRA_KEY, MAX_AE_SENSORS, MAX_COIL_SECTORS,
    MagquenchAeModel, MagquenchModelError, QuenchRiskLevel, QuenchSourceKind,
};

const SUPPORTED_SCHEMA_VERSION: u32 = 1;

pub fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash = FNV1A_64_OFFSET_BASIS;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(FNV1A_64_PRIME);
    }
    hash
}

fn push_str(buf: &mut Vec<u8>, value: &str) {
    let bytes = value.as_bytes();
    buf.extend_from_slice(&(bytes.len() as u64).to_le_bytes());
    buf.extend_from_slice(bytes);
}

fn push_f64(buf: &mut Vec<u8>, value: f64) {
    let normalized = if value == 0.0 { 0.0 } else { value };
    buf.extend_from_slice(&normalized.to_bits().to_le_bytes());
}

fn source_kind_tag(kind: QuenchSourceKind) -> u8 {
    match kind {
        QuenchSourceKind::ConductorStickSlip => 1,
        QuenchSourceKind::EpoxyMicroCrack => 2,
        QuenchSourceKind::HeliumFilmBoiling => 3,
        QuenchSourceKind::MechanicalPreloadRelax => 4,
    }
}

fn risk_level_tag(level: QuenchRiskLevel) -> u8 {
    match level {
        QuenchRiskLevel::NominalCold => 1,
        QuenchRiskLevel::TrainingWatch => 2,
        QuenchRiskLevel::PrecursorWarning => 3,
        QuenchRiskLevel::ImmediateDumpAlarm => 4,
    }
}

fn validate_model_fields(model: &MagquenchAeModel) -> Result<(), MagquenchModelError> {
    if model.schema_version != SUPPORTED_SCHEMA_VERSION {
        return Err(MagquenchModelError::CodecFailed(
            "不支持的模型架构版本".to_string(),
        ));
    }

    if model.magnet_tag.trim().is_empty() {
        return Err(MagquenchModelError::EmptyMagnetTag);
    }

    validate_coil_spec(&model.coil_spec)?;

    if model.sensors.len() > MAX_AE_SENSORS {
        return Err(MagquenchModelError::SensorCapacityExceeded);
    }

    if model.assessments.len() > MAX_COIL_SECTORS {
        return Err(MagquenchModelError::InvalidObservation);
    }

    for (&sensor_key, sensor) in &model.sensors {
        if sensor_key != sensor.sensor_id {
            return Err(MagquenchModelError::InvalidObservation);
        }
        validate_sensor_node(sensor)?;
    }

    for active_id in &model.active_sensor_ids {
        match model.sensors.get(active_id) {
            Some(sensor) if sensor.enabled => {}
            _ => return Err(MagquenchModelError::InvalidObservation),
        }
    }

    for assessment in &model.assessments {
        validate_assessment(assessment, &model.coil_spec)?;
    }

    Ok(())
}

fn compute_model_checksum(model: &MagquenchAeModel) -> u64 {
    let mut payload = Vec::with_capacity(256);
    push_str(&mut payload, MAGQUENCH_EXTRA_KEY);
    payload.extend_from_slice(&model.schema_version.to_le_bytes());
    push_str(&mut payload, &model.magnet_tag);

    push_f64(&mut payload, model.coil_spec.coil_diameter_m);
    push_f64(&mut payload, model.coil_spec.nominal_current_a);
    push_f64(&mut payload, model.coil_spec.helium_temp_k);
    push_f64(&mut payload, model.coil_spec.acoustic_velocity_m_s);
    push_f64(&mut payload, model.coil_spec.felicity_warn_ratio);
    push_f64(&mut payload, model.coil_spec.boiling_floor_alarm_db);

    payload.extend_from_slice(&(model.sensors.len() as u64).to_le_bytes());
    for (&sensor_key, sensor) in &model.sensors {
        payload.extend_from_slice(&sensor_key.to_le_bytes());
        payload.extend_from_slice(&sensor.sensor_id.to_le_bytes());
        push_str(&mut payload, &sensor.sector_label_zh);
        push_f64(&mut payload, sensor.azimuth_deg);
        payload.extend_from_slice(&sensor.sample_rate_hz.to_le_bytes());
        payload.push(u8::from(sensor.enabled));
    }

    payload.extend_from_slice(&(model.active_sensor_ids.len() as u64).to_le_bytes());
    for active_id in &model.active_sensor_ids {
        payload.extend_from_slice(&active_id.to_le_bytes());
    }

    payload.extend_from_slice(&(model.assessments.len() as u64).to_le_bytes());
    for assessment in &model.assessments {
        payload.extend_from_slice(&assessment.sector_id.to_le_bytes());
        payload.push(source_kind_tag(assessment.source_kind));
        push_f64(&mut payload, assessment.ramp_current_a);
        push_f64(&mut payload, assessment.prev_max_current_a);
        push_f64(&mut payload, assessment.felicity_ratio);
        push_f64(&mut payload, assessment.boiling_floor_db);
        payload.push(risk_level_tag(assessment.risk_level));
    }

    fnv1a_64(&payload)
}

pub fn seal_magquench_model(model: &mut MagquenchAeModel) -> Result<u64, MagquenchModelError> {
    validate_model_fields(model)?;
    let checksum = compute_model_checksum(model);
    model.checksum_fnv1a64 = checksum;
    Ok(checksum)
}

pub fn verify_magquench_model(model: &MagquenchAeModel) -> Result<(), MagquenchModelError> {
    validate_model_fields(model)?;
    let actual = compute_model_checksum(model);
    if actual != model.checksum_fnv1a64 {
        return Err(MagquenchModelError::ChecksumMismatch {
            expected: model.checksum_fnv1a64,
            actual,
        });
    }
    Ok(())
}

pub fn save_magquench_model_to_extra_fields(
    extra_fields: &mut BTreeMap<String, serde_json::Value>,
    model: &MagquenchAeModel,
) -> Result<(), MagquenchModelError> {
    verify_magquench_model(model)?;
    let encoded = serde_json::to_value(model)
        .map_err(|err| MagquenchModelError::CodecFailed(err.to_string()))?;
    extra_fields.insert(MAGQUENCH_EXTRA_KEY.to_string(), encoded);
    Ok(())
}

pub fn load_magquench_model_from_extra_fields(
    extra_fields: &BTreeMap<String, serde_json::Value>,
) -> Result<MagquenchAeModel, MagquenchModelError> {
    let raw = extra_fields.get(MAGQUENCH_EXTRA_KEY).ok_or_else(|| {
        MagquenchModelError::CodecFailed("缺少失超监测模型持久化字段".to_string())
    })?;
    let model: MagquenchAeModel = serde_json::from_value(raw.clone())
        .map_err(|err| MagquenchModelError::CodecFailed(err.to_string()))?;
    verify_magquench_model(&model)?;
    Ok(model)
}
