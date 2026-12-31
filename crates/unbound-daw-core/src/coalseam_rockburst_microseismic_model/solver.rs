use std::f64::consts::LOG10_E;

use super::model::{CoalseamModelError, RockburstHazardGrade, StrataVelocityParams};

pub(crate) fn validate_velocity_params(
    velocity: &StrataVelocityParams,
) -> Result<(), CoalseamModelError> {
    if !velocity.p_wave_speed_m_s.is_finite()
        || !velocity.s_wave_speed_m_s.is_finite()
        || !velocity.quality_factor_q.is_finite()
        || velocity.p_wave_speed_m_s <= 0.0
        || velocity.s_wave_speed_m_s <= 0.0
        || velocity.quality_factor_q <= 0.0
        || velocity.p_wave_speed_m_s <= velocity.s_wave_speed_m_s
    {
        return Err(CoalseamModelError::InvalidVelocityParams);
    }
    Ok(())
}

pub fn estimate_hypocentral_distance_m(
    velocity: &StrataVelocityParams,
    p_s_diff_s: f64,
) -> Result<f64, CoalseamModelError> {
    validate_velocity_params(velocity)?;
    if !p_s_diff_s.is_finite() || p_s_diff_s < 0.0 {
        return Err(CoalseamModelError::InvalidObservationMetric);
    }
    let delta_v = velocity.p_wave_speed_m_s - velocity.s_wave_speed_m_s;
    let omori_coeff = (velocity.p_wave_speed_m_s * velocity.s_wave_speed_m_s) / delta_v;
    let distance_m = omori_coeff * p_s_diff_s;
    if !distance_m.is_finite() || distance_m < 0.0 {
        return Err(CoalseamModelError::InvalidObservationMetric);
    }
    Ok(distance_m)
}

pub fn estimate_gutenberg_richter_b_value(
    magnitudes: &[f64],
    completeness_ml: f64,
) -> Result<f64, CoalseamModelError> {
    if !completeness_ml.is_finite() {
        return Err(CoalseamModelError::InvalidObservationMetric);
    }
    let mut sum = 0.0_f64;
    let mut count = 0_usize;
    for mag in magnitudes {
        if !mag.is_finite() {
            return Err(CoalseamModelError::InvalidObservationMetric);
        }
        if *mag >= completeness_ml {
            sum += *mag;
            count += 1;
        }
    }
    if count == 0 {
        return Err(CoalseamModelError::InvalidObservationMetric);
    }
    let mean_ml = sum / (count as f64);
    let diff = mean_ml - completeness_ml;
    if !diff.is_finite() || diff <= 1.0e-9 {
        return Err(CoalseamModelError::InvalidObservationMetric);
    }
    let b_value = LOG10_E / diff;
    if !b_value.is_finite() || b_value <= 0.0 {
        return Err(CoalseamModelError::InvalidObservationMetric);
    }
    Ok(b_value)
}

pub fn assess_rockburst_hazard(
    b_value: f64,
    max_energy_joules: f64,
    mean_energy_index: f64,
    event_rate_per_hour: f64,
) -> Result<RockburstHazardGrade, CoalseamModelError> {
    if !b_value.is_finite()
        || b_value <= 0.0
        || !max_energy_joules.is_finite()
        || max_energy_joules < 0.0
        || !mean_energy_index.is_finite()
        || mean_energy_index < 0.0
        || !event_rate_per_hour.is_finite()
        || event_rate_per_hour < 0.0
    {
        return Err(CoalseamModelError::InvalidObservationMetric);
    }
    let grade = if max_energy_joules >= 1.0e6
        || (b_value <= 0.65 && max_energy_joules >= 1.0e5)
        || (mean_energy_index >= 2.5 && event_rate_per_hour >= 15.0)
    {
        RockburstHazardGrade::StrongHazard
    } else if max_energy_joules >= 1.0e5
        || b_value <= 0.85
        || mean_energy_index >= 1.8
        || event_rate_per_hour >= 8.0
    {
        RockburstHazardGrade::ModerateHazard
    } else if max_energy_joules >= 1.0e4
        || b_value <= 1.05
        || mean_energy_index >= 1.2
        || event_rate_per_hour >= 3.0
    {
        RockburstHazardGrade::WeakHazard
    } else {
        RockburstHazardGrade::NoneHazard
    };
    Ok(grade)
}
