use crate::ocean_acoustic_propagation_model::doppler::{
    classify_target_motion, compute_radial_velocity_m_s,
};
use crate::ocean_acoustic_propagation_model::mackenzie::{
    mackenzie_sound_speed_m_s, thorp_absorption_db_per_km,
};
use crate::ocean_acoustic_propagation_model::types::{
    MAX_TRACK_TARGETS, OceanAcousticPropagationModel, OceanPropagationError, SpreadingLaw,
    TargetTrackEvaluation,
};

pub fn compute_transmission_loss_db(
    range_m: f64,
    freq_hz: f64,
    spreading_law: SpreadingLaw,
) -> Result<f64, OceanPropagationError> {
    if !range_m.is_finite() || !freq_hz.is_finite() || range_m <= 0.0 || freq_hz <= 0.0 {
        return Err(OceanPropagationError::InvalidAcousticParameter);
    }
    let factor = match spreading_law {
        SpreadingLaw::Spherical => 20.0,
        SpreadingLaw::Practical => 15.0,
        SpreadingLaw::Cylindrical => 10.0,
    };
    let alpha = thorp_absorption_db_per_km(freq_hz / 1000.0)?;
    Ok(factor * range_m.log10() + alpha * (range_m / 1000.0))
}

pub fn evaluate_targets(
    model: &OceanAcousticPropagationModel,
) -> Result<Vec<TargetTrackEvaluation>, OceanPropagationError> {
    if model.observations.len() > MAX_TRACK_TARGETS {
        return Err(OceanPropagationError::TargetCapacityExceeded);
    }
    let c = mackenzie_sound_speed_m_s(
        model.environment.temperature_c,
        model.environment.salinity_psu,
        model.environment.depth_m,
    )?;
    let mut results = Vec::with_capacity(model.observations.len());
    for obs in model.observations.values() {
        let tl = compute_transmission_loss_db(
            obs.range_m,
            obs.rest_freq_hz,
            model.environment.spreading_law,
        )?;
        let se = obs.source_level_db - tl - obs.noise_level_db + obs.array_di_db
            - obs.detection_threshold_db;
        let radial_velocity_m_s =
            compute_radial_velocity_m_s(c, obs.rest_freq_hz, obs.observed_freq_hz)?;
        let motion_kind = classify_target_motion(radial_velocity_m_s);
        results.push(TargetTrackEvaluation {
            target_id: obs.target_id.clone(),
            sound_speed_m_s: c,
            transmission_loss_db: tl,
            signal_excess_db: se,
            radial_velocity_m_s,
            motion_kind,
            detected: se >= 0.0,
        });
    }
    Ok(results)
}
