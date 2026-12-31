use super::types::{
    AcousticScanPoint, AeroArrayModelError, AeroWindtunnelArrayModel, ConvectedSteeringResult,
};
use std::collections::BTreeMap;

pub fn ideal_air_sound_speed_m_s(ambient_temp_k: f64) -> Result<f64, AeroArrayModelError> {
    if !ambient_temp_k.is_finite() || !(180.0..=380.0).contains(&ambient_temp_k) {
        return Err(AeroArrayModelError::InvalidFlowOrGeometry);
    }
    Ok((1.4 * 287.058 * ambient_temp_k).sqrt())
}

pub fn compute_convected_propagation_delay_s(
    source_xyz_m: [f64; 3],
    mic_xyz_m: [f64; 3],
    mach_x: f64,
    sound_speed_m_s: f64,
) -> Result<(f64, f64), AeroArrayModelError> {
    if !mach_x.is_finite() || !(0.0..0.85).contains(&mach_x) {
        return Err(AeroArrayModelError::InvalidMachNumber);
    }
    if !sound_speed_m_s.is_finite() || sound_speed_m_s <= 0.0 {
        return Err(AeroArrayModelError::InvalidFlowOrGeometry);
    }
    if source_xyz_m.iter().any(|v| !v.is_finite()) || mic_xyz_m.iter().any(|v| !v.is_finite()) {
        return Err(AeroArrayModelError::InvalidFlowOrGeometry);
    }
    let dx = mic_xyz_m[0] - source_xyz_m[0];
    let dy = mic_xyz_m[1] - source_xyz_m[1];
    let dz = mic_xyz_m[2] - source_xyz_m[2];
    if !dx.is_finite() || !dy.is_finite() || !dz.is_finite() {
        return Err(AeroArrayModelError::InvalidFlowOrGeometry);
    }
    let beta2 = 1.0 - mach_x * mach_x;
    let r_star = (dx * dx + beta2 * (dy * dy + dz * dz)).sqrt();
    if !r_star.is_finite() || r_star <= 1.0e-9 {
        return Err(AeroArrayModelError::InvalidFlowOrGeometry);
    }
    let tau = (-mach_x * dx + r_star) / (sound_speed_m_s * beta2);
    let atten = 1.0 / r_star;
    Ok((tau, atten))
}

pub fn solve_convected_steering_table(
    model: &AeroWindtunnelArrayModel,
    target: AcousticScanPoint,
) -> Result<ConvectedSteeringResult, AeroArrayModelError> {
    model.validate()?;
    let c = ideal_air_sound_speed_m_s(model.flow.ambient_temp_k)?;
    let beta_squared = 1.0 - model.flow.mach_number * model.flow.mach_number;
    let mut raw_delays = BTreeMap::new();
    let mut attens = BTreeMap::new();
    let mut min_tau = f64::INFINITY;
    for (&id, mic) in &model.elements {
        if !mic.enabled || model.disabled_channels.contains(&id) {
            continue;
        }
        let (tau, atten) = compute_convected_propagation_delay_s(
            [target.target_x_m, target.target_y_m, target.target_z_m],
            [mic.pos_x_m, mic.pos_y_m, mic.pos_z_m],
            model.flow.mach_number,
            c,
        )?;
        if tau < min_tau {
            min_tau = tau;
        }
        raw_delays.insert(id, tau);
        attens.insert(id, atten);
    }
    let mut channel_delays_s = BTreeMap::new();
    for (id, tau) in raw_delays {
        channel_delays_s.insert(id, (tau - min_tau).max(0.0));
    }
    Ok(ConvectedSteeringResult {
        point_id: target.point_id,
        sound_speed_m_s: c,
        beta_squared,
        channel_delays_s,
        propagation_atten_factors: attens,
    })
}
