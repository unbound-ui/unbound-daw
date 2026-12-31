mod physics;
mod types;

#[cfg(test)]
mod tests;

use std::collections::BTreeMap;

pub use physics::{
    classify_cavitation_stage, compute_blade_pass_freq_hz, compute_cavitation_number,
    compute_iso17208_source_level_db, compute_shaft_rate_hz, fnv1a_64,
};
pub use types::{
    CavitationAssessment, CavitationStage, FNV1A_64_OFFSET_BASIS, FNV1A_64_PRIME,
    ISO17208_THIRD_OCTAVE_BANDS, Iso17208NoiseSnapshot, MAX_THRUSTER_CHANNELS,
    ROV_THRUSTER_CAVITATION_KEY, RovThrusterCavitationModel, RovThrusterSpec, SCHEMA_VERSION_V1,
    STANDARD_GRAVITY_M_S2, ThrusterMount,
};

fn hash_bytes(hash: &mut u64, bytes: &[u8]) {
    for byte in bytes {
        *hash ^= u64::from(*byte);
        *hash = hash.wrapping_mul(FNV1A_64_PRIME);
    }
}

fn hash_u8(hash: &mut u64, value: u8) {
    hash_bytes(hash, &[value]);
}

fn hash_u16(hash: &mut u64, value: u16) {
    hash_bytes(hash, &value.to_le_bytes());
}

fn hash_u64(hash: &mut u64, value: u64) {
    hash_bytes(hash, &value.to_le_bytes());
}

fn hash_f64(hash: &mut u64, value: f64) {
    hash_bytes(hash, &value.to_bits().to_le_bytes());
}

fn hash_str(hash: &mut u64, value: &str) {
    hash_u64(hash, value.len() as u64);
    hash_bytes(hash, value.as_bytes());
}

pub fn compute_model_checksum(model: &RovThrusterCavitationModel) -> u64 {
    let mut hash = FNV1A_64_OFFSET_BASIS;
    hash_u16(&mut hash, model.schema_version);
    hash_str(&mut hash, &model.vessel_tag);

    hash_u64(&mut hash, model.thrusters.len() as u64);
    for thruster in &model.thrusters {
        hash_u8(&mut hash, thruster.thruster_id);
        hash_u8(&mut hash, thruster.mount.as_code());
        hash_u8(&mut hash, thruster.blade_count);
        hash_f64(&mut hash, thruster.propeller_diameter_m);
        hash_f64(&mut hash, thruster.max_rpm);
        hash_f64(&mut hash, thruster.inception_sigma_threshold);
    }

    hash_u64(&mut hash, model.snapshots.len() as u64);
    for snapshot in &model.snapshots {
        hash_u64(&mut hash, snapshot.timestamp_ms);
        hash_f64(&mut hash, snapshot.depth_m);
        hash_f64(&mut hash, snapshot.range_m);
        hash_f64(&mut hash, snapshot.water_density_kg_m3);
        hash_f64(&mut hash, snapshot.vapor_pressure_pa);
        for band in &snapshot.third_octave_sl_db {
            hash_f64(&mut hash, *band);
        }
        hash_f64(&mut hash, snapshot.broadband_sl_db);
        hash_f64(&mut hash, snapshot.lloyd_mirror_corr_db);
    }

    hash_u64(&mut hash, model.assessments.len() as u64);
    for assessment in &model.assessments {
        hash_u8(&mut hash, assessment.thruster_id);
        hash_f64(&mut hash, assessment.rpm);
        hash_f64(&mut hash, assessment.shaft_rate_hz);
        hash_f64(&mut hash, assessment.bpf_hz);
        hash_f64(&mut hash, assessment.cavitation_number);
        hash_f64(&mut hash, assessment.envelope_modulation_index);
        hash_u8(&mut hash, assessment.stage.as_code());
    }

    hash
}

fn validate_model_payload(model: &RovThrusterCavitationModel) -> Result<(), String> {
    if model.schema_version != SCHEMA_VERSION_V1 {
        return Err("推进器空化模型版本号不支持".to_owned());
    }
    if model.vessel_tag.trim().is_empty() {
        return Err("ROV 载具标识不能为空".to_owned());
    }
    if model.thrusters.len() > MAX_THRUSTER_CHANNELS {
        return Err("推进器通道数量超过最大上限".to_owned());
    }
    for thruster in &model.thrusters {
        if thruster.blade_count == 0 {
            return Err("推进器叶片数必须大于零".to_owned());
        }
        if !thruster.propeller_diameter_m.is_finite() || thruster.propeller_diameter_m <= 0.0 {
            return Err("螺旋桨直径必须为正有限值".to_owned());
        }
        if !thruster.max_rpm.is_finite() || thruster.max_rpm <= 0.0 {
            return Err("推进器最大转速必须为正有限值".to_owned());
        }
        if !thruster.inception_sigma_threshold.is_finite()
            || thruster.inception_sigma_threshold <= 0.0
        {
            return Err("空化起始阈值必须为正有限值".to_owned());
        }
    }
    for snapshot in &model.snapshots {
        if !snapshot.depth_m.is_finite() || snapshot.depth_m < 0.0 {
            return Err("噪声快照水深必须为非负有限值".to_owned());
        }
        if !snapshot.range_m.is_finite() || snapshot.range_m <= 0.0 {
            return Err("噪声快照测量距离必须为正有限值".to_owned());
        }
        if !snapshot.water_density_kg_m3.is_finite() || snapshot.water_density_kg_m3 <= 0.0 {
            return Err("噪声快照海水密度必须为正有限值".to_owned());
        }
        if !snapshot.vapor_pressure_pa.is_finite() || snapshot.vapor_pressure_pa < 0.0 {
            return Err("噪声快照蒸气压必须为非负有限值".to_owned());
        }
        if !snapshot.broadband_sl_db.is_finite() || !snapshot.lloyd_mirror_corr_db.is_finite() {
            return Err("噪声快照声源级与镜像修正必须为有限值".to_owned());
        }
        for band in &snapshot.third_octave_sl_db {
            if !band.is_finite() {
                return Err("ISO 17208 倍频程声源级包含非有限值".to_owned());
            }
        }
    }
    for assessment in &model.assessments {
        if !assessment.rpm.is_finite()
            || assessment.rpm < 0.0
            || !assessment.shaft_rate_hz.is_finite()
            || assessment.shaft_rate_hz < 0.0
            || !assessment.bpf_hz.is_finite()
            || assessment.bpf_hz < 0.0
            || !assessment.cavitation_number.is_finite()
            || !assessment.envelope_modulation_index.is_finite()
        {
            return Err("空化评估记录包含无效或非有限数值".to_owned());
        }
    }
    Ok(())
}

pub fn seal_cavitation_model(model: &mut RovThrusterCavitationModel) -> u64 {
    let checksum = compute_model_checksum(model);
    model.checksum_fnv1a64 = checksum;
    checksum
}

pub fn verify_cavitation_model(model: &RovThrusterCavitationModel) -> Result<(), String> {
    validate_model_payload(model)?;
    let computed_checksum = compute_model_checksum(model);
    if model.checksum_fnv1a64 != computed_checksum {
        return Err("推进器空化模型校验和验证失败".to_owned());
    }
    Ok(())
}

pub fn save_to_extra_fields(
    extra_fields: &mut BTreeMap<String, serde_json::Value>,
    model: &RovThrusterCavitationModel,
) -> Result<(), String> {
    verify_cavitation_model(model)?;
    let serialized =
        serde_json::to_value(model).map_err(|_| "序列化推进器空化模型失败".to_owned())?;
    extra_fields.insert(ROV_THRUSTER_CAVITATION_KEY.to_owned(), serialized);
    Ok(())
}

pub fn load_from_extra_fields(
    extra_fields: &BTreeMap<String, serde_json::Value>,
) -> Result<RovThrusterCavitationModel, String> {
    let raw = extra_fields
        .get(ROV_THRUSTER_CAVITATION_KEY)
        .ok_or_else(|| "工程扩展字段中未找到推进器空化模型记录".to_owned())?;
    let model: RovThrusterCavitationModel =
        serde_json::from_value(raw.clone()).map_err(|_| "反序列化推进器空化模型失败".to_owned())?;
    verify_cavitation_model(&model)?;
    Ok(model)
}
