use crate::rov_thruster_cavitation_model::types::{
    CavitationStage, FNV1A_64_OFFSET_BASIS, FNV1A_64_PRIME, STANDARD_GRAVITY_M_S2,
};

pub fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash = FNV1A_64_OFFSET_BASIS;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(FNV1A_64_PRIME);
    }
    hash
}

pub fn compute_cavitation_number(
    surface_pressure_pa: f64,
    water_density_kg_m3: f64,
    depth_m: f64,
    vapor_pressure_pa: f64,
    tip_speed_m_s: f64,
) -> Result<f64, String> {
    if !surface_pressure_pa.is_finite() || surface_pressure_pa < 0.0 {
        return Err("海面气压必须为非负有限值".to_owned());
    }
    if !water_density_kg_m3.is_finite() || water_density_kg_m3 <= 0.0 {
        return Err("海水密度必须为正有限值".to_owned());
    }
    if !depth_m.is_finite() || depth_m < 0.0 {
        return Err("工作水深必须为非负有限值".to_owned());
    }
    if !vapor_pressure_pa.is_finite() || vapor_pressure_pa < 0.0 {
        return Err("饱和蒸气压必须为非负有限值".to_owned());
    }
    if !tip_speed_m_s.is_finite() || tip_speed_m_s <= 0.0 {
        return Err("桨叶尖端线速度必须为正有限值".to_owned());
    }
    let ambient_pressure =
        surface_pressure_pa + water_density_kg_m3 * STANDARD_GRAVITY_M_S2 * depth_m;
    let dynamic_pressure = 0.5 * water_density_kg_m3 * tip_speed_m_s * tip_speed_m_s;
    let sigma = (ambient_pressure - vapor_pressure_pa) / dynamic_pressure;
    if !sigma.is_finite() {
        return Err("空化数计算结果超出有限范围".to_owned());
    }
    Ok(sigma)
}

pub fn compute_shaft_rate_hz(rpm: f64) -> Result<f64, String> {
    if !rpm.is_finite() || rpm < 0.0 {
        return Err("推进器转速必须为非负有限值".to_owned());
    }
    Ok(rpm / 60.0)
}

pub fn compute_blade_pass_freq_hz(rpm: f64, blade_count: u8) -> Result<f64, String> {
    if blade_count == 0 {
        return Err("推进器叶片数必须大于零".to_owned());
    }
    let shaft_rate = compute_shaft_rate_hz(rpm)?;
    Ok(f64::from(blade_count) * shaft_rate)
}

pub fn compute_iso17208_source_level_db(
    spl_db: f64,
    range_m: f64,
    lloyd_mirror_corr_db: f64,
) -> Result<f64, String> {
    if !spl_db.is_finite() {
        return Err("实测声压级必须为有限值".to_owned());
    }
    if !range_m.is_finite() || range_m <= 0.0 {
        return Err("ISO 17208 测量距离必须为正有限值".to_owned());
    }
    if !lloyd_mirror_corr_db.is_finite() {
        return Err("海面镜像修正值必须为有限值".to_owned());
    }
    let spreading_loss = 20.0 * range_m.log10();
    let source_level = spl_db + spreading_loss - lloyd_mirror_corr_db;
    if !source_level.is_finite() {
        return Err("ISO 17208 声源级计算结果超出有限范围".to_owned());
    }
    Ok(source_level)
}

pub fn classify_cavitation_stage(
    sigma: f64,
    inception_sigma: f64,
    modulation_index: f64,
) -> CavitationStage {
    if !sigma.is_finite() || !inception_sigma.is_finite() || !modulation_index.is_finite() {
        return CavitationStage::Silent;
    }
    let ratio = if inception_sigma > 0.0 {
        sigma / inception_sigma
    } else {
        1.0
    };
    if ratio <= 0.45 || modulation_index >= 0.75 {
        CavitationStage::SuperCavitation
    } else if ratio <= 0.75 || modulation_index >= 0.45 {
        CavitationStage::Developed
    } else if ratio <= 1.0 || modulation_index >= 0.20 {
        CavitationStage::Incipient
    } else {
        CavitationStage::Silent
    }
}
