use super::types::{
    BeamSteeringDelay, BeamSteeringTable, HydroArrayModelError, HydroSonarArrayModel,
    HydrophoneElementSpec,
};

pub fn compute_beam_steering_delays(
    model: &HydroSonarArrayModel,
    azimuth_deg: f64,
    elevation_deg: f64,
) -> Result<BeamSteeringTable, HydroArrayModelError> {
    if !azimuth_deg.is_finite()
        || !elevation_deg.is_finite()
        || !(-180.0..=180.0).contains(&azimuth_deg)
        || !(-90.0..=90.0).contains(&elevation_deg)
    {
        return Err(HydroArrayModelError::InvalidSteeringAngle);
    }
    if !model.nominal_sound_speed_m_s.is_finite()
        || !(1400.0..=1600.0).contains(&model.nominal_sound_speed_m_s)
    {
        return Err(HydroArrayModelError::InvalidSoundSpeed);
    }
    let active: Vec<&HydrophoneElementSpec> =
        model.elements.values().filter(|e| e.enabled).collect();
    if active.len() < 2 {
        return Err(HydroArrayModelError::InsufficientActiveElements);
    }
    let az = azimuth_deg.to_radians();
    let el = elevation_deg.to_radians();
    let ux = el.cos() * az.cos();
    let uy = el.cos() * az.sin();
    let uz = el.sin();
    let mut raw_delays = Vec::with_capacity(active.len());
    let mut min_delay = f64::INFINITY;
    for elem in &active {
        if !elem.pos_x_m.is_finite()
            || !elem.pos_y_m.is_finite()
            || !elem.pos_z_m.is_finite()
            || !elem.sensitivity_db_re_1v_upa.is_finite()
        {
            return Err(HydroArrayModelError::NonFiniteParameter(format!(
                "阵元 {}",
                elem.element_id
            )));
        }
        let proj = elem.pos_x_m * ux + elem.pos_y_m * uy + elem.pos_z_m * uz;
        let delay = -proj / model.nominal_sound_speed_m_s;
        if delay < min_delay {
            min_delay = delay;
        }
        raw_delays.push((elem.element_id, delay));
    }
    let weight = 1.0 / active.len() as f64;
    let element_delays = raw_delays
        .into_iter()
        .map(|(element_id, delay)| BeamSteeringDelay {
            element_id,
            relative_delay_s: delay - min_delay,
            shading_weight: weight,
        })
        .collect();
    let estimated_di_db = 10.0 * (active.len() as f64).log10();
    Ok(BeamSteeringTable {
        azimuth_deg,
        elevation_deg,
        sound_speed_m_s: model.nominal_sound_speed_m_s,
        estimated_di_db,
        element_delays,
    })
}
