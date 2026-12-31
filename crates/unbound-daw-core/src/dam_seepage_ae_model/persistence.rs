use std::collections::BTreeMap;

use serde_json::Value;

use super::types::{
    CrackModeKind, DAM_SEEPAGE_AE_EXTRA_KEY, DAM_SEEPAGE_AE_SCHEMA_VERSION, DamSeepageAeModel,
    DamSeepageModelError, DamZoneKind, MAX_AE_EVENTS, MAX_DAM_SENSORS,
};

const FNV1A_64_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_64_PRIME: u64 = 0x0100_0000_01b3;

pub fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash = FNV1A_64_OFFSET_BASIS;
    for &byte in bytes {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(FNV1A_64_PRIME);
    }
    hash
}

fn canonical_f64_bits(value: f64) -> u64 {
    if value == 0.0 {
        0.0_f64.to_bits()
    } else {
        value.to_bits()
    }
}

fn push_str_canonical(buf: &mut Vec<u8>, text: &str) {
    let len_u64 = text.len() as u64;
    buf.extend_from_slice(&len_u64.to_le_bytes());
    buf.extend_from_slice(text.as_bytes());
}

fn push_f64_canonical(buf: &mut Vec<u8>, value: f64) {
    buf.extend_from_slice(&canonical_f64_bits(value).to_le_bytes());
}

fn zone_discriminant(zone: DamZoneKind) -> u8 {
    match zone {
        DamZoneKind::ConcreteGravityCore => 1,
        DamZoneKind::ArchDamAbutment => 2,
        DamZoneKind::SpillwayApron => 3,
        DamZoneKind::FoundationCutOffWall => 4,
        DamZoneKind::DrainageGallery => 5,
    }
}

fn crack_mode_discriminant(mode: CrackModeKind) -> u8 {
    match mode {
        CrackModeKind::TensileModeI => 1,
        CrackModeKind::ShearModeII => 2,
        CrackModeKind::MixedTransition => 3,
        CrackModeKind::SeepagePipingTurbulence => 4,
    }
}

pub fn validate_dam_model(model: &DamSeepageAeModel) -> Result<(), DamSeepageModelError> {
    if model.schema_version != DAM_SEEPAGE_AE_SCHEMA_VERSION {
        return Err(DamSeepageModelError::InvalidPhysicalParameter);
    }
    if model.dam_name_zh.trim().is_empty() {
        return Err(DamSeepageModelError::EmptyDamName);
    }
    if !model.reservoir_level_m.is_finite()
        || !model.p_wave_velocity_mps.is_finite()
        || model.p_wave_velocity_mps <= 0.0
    {
        return Err(DamSeepageModelError::InvalidPhysicalParameter);
    }
    if model.sensors.len() > MAX_DAM_SENSORS {
        return Err(DamSeepageModelError::SensorCapacityExceeded);
    }
    if model.events.len() > MAX_AE_EVENTS {
        return Err(DamSeepageModelError::EventCapacityExceeded);
    }

    for (&map_id, sensor) in &model.sensors {
        if map_id != sensor.sensor_id
            || sensor.label_zh.trim().is_empty()
            || !sensor.east_m.is_finite()
            || !sensor.north_m.is_finite()
            || !sensor.elevation_m.is_finite()
            || sensor.sample_rate_hz == 0
        {
            return Err(DamSeepageModelError::InvalidPhysicalParameter);
        }
    }

    for reading in &model.seepage_readings {
        if !reading.seepage_band_db.is_finite()
            || !reading.hydraulic_gradient.is_finite()
            || reading.hydraulic_gradient < 0.0
            || !reading.estimated_flow_l_s.is_finite()
            || reading.estimated_flow_l_s < 0.0
            || !reading.piping_risk_index.is_finite()
            || !(0.0..=1.0).contains(&reading.piping_risk_index)
        {
            return Err(DamSeepageModelError::InvalidPhysicalParameter);
        }
    }

    for event in &model.events {
        if !event.east_m.is_finite()
            || !event.north_m.is_finite()
            || !event.elevation_m.is_finite()
            || !event.rise_time_us.is_finite()
            || event.rise_time_us < 0.0
            || !event.peak_amplitude_db.is_finite()
            || !event.average_freq_khz.is_finite()
            || event.average_freq_khz < 0.0
            || !event.b_value_estimate.is_finite()
            || event.b_value_estimate < 0.0
            || !event.rms_residual_s.is_finite()
            || event.rms_residual_s < 0.0
        {
            return Err(DamSeepageModelError::InvalidPhysicalParameter);
        }
    }

    Ok(())
}

fn compute_model_checksum(model: &DamSeepageAeModel) -> u64 {
    let mut buf = Vec::with_capacity(256);
    buf.extend_from_slice(DAM_SEEPAGE_AE_EXTRA_KEY.as_bytes());
    buf.extend_from_slice(&model.schema_version.to_le_bytes());
    push_str_canonical(&mut buf, &model.dam_name_zh);
    push_f64_canonical(&mut buf, model.reservoir_level_m);
    push_f64_canonical(&mut buf, model.p_wave_velocity_mps);

    buf.extend_from_slice(&(model.sensors.len() as u64).to_le_bytes());
    for (&key_id, sensor) in &model.sensors {
        buf.extend_from_slice(&key_id.to_le_bytes());
        buf.extend_from_slice(&sensor.sensor_id.to_le_bytes());
        push_str_canonical(&mut buf, &sensor.label_zh);
        buf.push(zone_discriminant(sensor.zone));
        push_f64_canonical(&mut buf, sensor.east_m);
        push_f64_canonical(&mut buf, sensor.north_m);
        push_f64_canonical(&mut buf, sensor.elevation_m);
        buf.extend_from_slice(&sensor.sample_rate_hz.to_le_bytes());
        buf.push(u8::from(sensor.enabled));
    }

    buf.extend_from_slice(&(model.seepage_readings.len() as u64).to_le_bytes());
    for reading in &model.seepage_readings {
        buf.extend_from_slice(&reading.sensor_id.to_le_bytes());
        push_f64_canonical(&mut buf, reading.seepage_band_db);
        push_f64_canonical(&mut buf, reading.hydraulic_gradient);
        push_f64_canonical(&mut buf, reading.estimated_flow_l_s);
        push_f64_canonical(&mut buf, reading.piping_risk_index);
    }

    buf.extend_from_slice(&(model.events.len() as u64).to_le_bytes());
    for event in &model.events {
        buf.extend_from_slice(&event.event_id.to_le_bytes());
        push_f64_canonical(&mut buf, event.east_m);
        push_f64_canonical(&mut buf, event.north_m);
        push_f64_canonical(&mut buf, event.elevation_m);
        push_f64_canonical(&mut buf, event.rise_time_us);
        push_f64_canonical(&mut buf, event.peak_amplitude_db);
        push_f64_canonical(&mut buf, event.average_freq_khz);
        push_f64_canonical(&mut buf, event.b_value_estimate);
        buf.push(crack_mode_discriminant(event.crack_mode));
        push_f64_canonical(&mut buf, event.rms_residual_s);
    }

    fnv1a_64(&buf)
}

pub fn seal_dam_model(model: &mut DamSeepageAeModel) -> Result<u64, DamSeepageModelError> {
    validate_dam_model(model)?;
    let checksum = compute_model_checksum(model);
    model.checksum_fnv1a_64 = checksum;
    Ok(checksum)
}

pub fn verify_dam_model(model: &DamSeepageAeModel) -> Result<(), DamSeepageModelError> {
    validate_dam_model(model)?;
    let computed = compute_model_checksum(model);
    if model.checksum_fnv1a_64 != computed {
        return Err(DamSeepageModelError::ChecksumMismatch);
    }
    Ok(())
}

pub fn save_to_extra_fields(
    model: &mut DamSeepageAeModel,
    extra_fields: &mut BTreeMap<String, Value>,
) -> Result<u64, DamSeepageModelError> {
    let checksum = seal_dam_model(model)?;
    let value = serde_json::to_value(&*model)
        .map_err(|err| DamSeepageModelError::CodecFailed(err.to_string()))?;
    extra_fields.insert(DAM_SEEPAGE_AE_EXTRA_KEY.to_owned(), value);
    Ok(checksum)
}

pub fn load_from_extra_fields(
    extra_fields: &BTreeMap<String, Value>,
) -> Result<Option<DamSeepageAeModel>, DamSeepageModelError> {
    let Some(raw) = extra_fields.get(DAM_SEEPAGE_AE_EXTRA_KEY) else {
        return Ok(None);
    };
    let model: DamSeepageAeModel = serde_json::from_value(raw.clone())
        .map_err(|err| DamSeepageModelError::CodecFailed(err.to_string()))?;
    verify_dam_model(&model)?;
    Ok(Some(model))
}
