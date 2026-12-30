use crate::ocean_acoustic_propagation_model::types::{OceanEnvironmentSpec, OceanPropagationError};

pub fn validate_environment(
    environment: &OceanEnvironmentSpec,
) -> Result<(), OceanPropagationError> {
    let _ = mackenzie_sound_speed_m_s(
        environment.temperature_c,
        environment.salinity_psu,
        environment.depth_m,
    )?;
    Ok(())
}

pub fn mackenzie_sound_speed_m_s(
    temperature_c: f64,
    salinity_psu: f64,
    depth_m: f64,
) -> Result<f64, OceanPropagationError> {
    if !temperature_c.is_finite()
        || !salinity_psu.is_finite()
        || !depth_m.is_finite()
        || !(0.0..=35.0).contains(&temperature_c)
        || !(20.0..=45.0).contains(&salinity_psu)
        || !(0.0..=8000.0).contains(&depth_m)
    {
        return Err(OceanPropagationError::EnvironmentOutOfRange);
    }
    let t = temperature_c;
    let s = salinity_psu;
    let d = depth_m;
    let c = 1448.96 + 4.591 * t - 5.304e-2 * t * t
        + 2.374e-4 * t * t * t
        + 1.340 * (s - 35.0)
        + 1.630e-2 * d
        + 1.675e-7 * d * d
        - 1.025e-2 * t * (s - 35.0)
        - 7.139e-13 * t * d * d * d;
    Ok(c)
}

pub fn thorp_absorption_db_per_km(freq_khz: f64) -> Result<f64, OceanPropagationError> {
    if !freq_khz.is_finite() || freq_khz <= 0.0 {
        return Err(OceanPropagationError::InvalidAcousticParameter);
    }
    let f2 = freq_khz * freq_khz;
    let alpha = 0.11 * f2 / (1.0 + f2) + 44.0 * f2 / (4100.0 + f2) + 2.75e-4 * f2 + 0.003;
    Ok(alpha)
}
