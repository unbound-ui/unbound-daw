use super::types::{FNV1A_64_OFFSET_BASIS, FNV1A_64_PRIME, VivLockInState};

pub fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash = FNV1A_64_OFFSET_BASIS;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(FNV1A_64_PRIME);
    }
    hash
}

pub fn compute_strouhal_shedding_hz(
    strouhal: f64,
    current_speed_m_s: f64,
    diameter_m: f64,
) -> Result<f64, String> {
    if !strouhal.is_finite() || strouhal <= 0.0 {
        return Err("斯特劳哈尔数必须为正有限实数".to_string());
    }
    if !current_speed_m_s.is_finite() || current_speed_m_s < 0.0 {
        return Err("海流速度必须为非负有限实数".to_string());
    }
    if !diameter_m.is_finite() || diameter_m <= 0.0 {
        return Err("系缆外径必须为正有限实数".to_string());
    }
    let freq = (strouhal * current_speed_m_s) / diameter_m;
    if !freq.is_finite() {
        return Err("计算得到的涡脱频率溢出或非有限值".to_string());
    }
    Ok(freq)
}

pub fn compute_reduced_velocity(
    current_speed_m_s: f64,
    natural_freq_hz: f64,
    diameter_m: f64,
) -> Result<f64, String> {
    if !current_speed_m_s.is_finite() || current_speed_m_s < 0.0 {
        return Err("海流速度必须为非负有限实数".to_string());
    }
    if !natural_freq_hz.is_finite() || natural_freq_hz <= 0.0 {
        return Err("系缆固有频率必须为正有限实数".to_string());
    }
    if !diameter_m.is_finite() || diameter_m <= 0.0 {
        return Err("系缆外径必须为正有限实数".to_string());
    }
    let reduced = current_speed_m_s / (natural_freq_hz * diameter_m);
    if !reduced.is_finite() {
        return Err("计算得到的约化速度溢出或非有限值".to_string());
    }
    Ok(reduced)
}

pub fn compute_miner_increment(
    cycles: u64,
    stress_range_mpa: f64,
    sn_slope_m: f64,
    sn_intercept_a: f64,
) -> Result<f64, String> {
    if !stress_range_mpa.is_finite() || stress_range_mpa < 0.0 {
        return Err("应力幅值必须为非负有限实数".to_string());
    }
    if !sn_slope_m.is_finite() || sn_slope_m <= 0.0 {
        return Err("S-N 曲线斜率必须为正有限实数".to_string());
    }
    if !sn_intercept_a.is_finite() || sn_intercept_a <= 0.0 {
        return Err("S-N 曲线截距必须为正有限实数".to_string());
    }
    if cycles == 0 || stress_range_mpa == 0.0 {
        return Ok(0.0);
    }
    let allowed_cycles = sn_intercept_a * stress_range_mpa.powf(-sn_slope_m);
    if !allowed_cycles.is_finite() || allowed_cycles <= 0.0 {
        return Err("S-N 许用循环次数计算异常或为非正值".to_string());
    }
    let increment = (cycles as f64) / allowed_cycles;
    if !increment.is_finite() || increment < 0.0 {
        return Err("Miner 损伤增量计算结果溢出或非有限值".to_string());
    }
    Ok(increment)
}

pub fn classify_viv_lock_in(
    reduced_velocity: f64,
    cumulative_damage: f64,
    fatigue_limit: f64,
) -> VivLockInState {
    if !reduced_velocity.is_finite() || !cumulative_damage.is_finite() || !fatigue_limit.is_finite()
    {
        return VivLockInState::CriticalFatigue;
    }
    if fatigue_limit > 0.0 && cumulative_damage >= fatigue_limit {
        return VivLockInState::CriticalFatigue;
    }
    if (4.0..=8.0).contains(&reduced_velocity) {
        VivLockInState::CrossFlowLockIn
    } else if (1.5..=3.2).contains(&reduced_velocity) {
        VivLockInState::InLineLockIn
    } else if (3.2..4.0).contains(&reduced_velocity) || (8.0..=10.0).contains(&reduced_velocity) {
        VivLockInState::Transition
    } else {
        VivLockInState::Quiescent
    }
}
