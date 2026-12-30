use crate::ocean_acoustic_propagation_model::types::{OceanPropagationError, TargetMotionKind};

pub const STATIONARY_VELOCITY_THRESHOLD_M_S: f64 = 0.05;

pub fn compute_radial_velocity_m_s(
    sound_speed_m_s: f64,
    rest_freq_hz: f64,
    observed_freq_hz: f64,
) -> Result<f64, OceanPropagationError> {
    if !sound_speed_m_s.is_finite()
        || sound_speed_m_s <= 0.0
        || !rest_freq_hz.is_finite()
        || rest_freq_hz <= 0.0
        || !observed_freq_hz.is_finite()
    {
        return Err(OceanPropagationError::InvalidAcousticParameter);
    }
    Ok(sound_speed_m_s * (observed_freq_hz - rest_freq_hz) / rest_freq_hz)
}

pub fn classify_target_motion(radial_velocity_m_s: f64) -> TargetMotionKind {
    if radial_velocity_m_s > STATIONARY_VELOCITY_THRESHOLD_M_S {
        TargetMotionKind::Closing
    } else if radial_velocity_m_s < -STATIONARY_VELOCITY_THRESHOLD_M_S {
        TargetMotionKind::Opening
    } else {
        TargetMotionKind::Stationary
    }
}
