use super::types::{
    CryoArrayModelError, CryoEventDistanceEstimate, CryoStationNode, CryoWaveVelocityProfile,
};

pub fn solve_ps_hypocentral_distance(
    station: &CryoStationNode,
    profile: &CryoWaveVelocityProfile,
    p_s_differential_s: f64,
    timing_jitter_s: f64,
) -> Result<CryoEventDistanceEstimate, CryoArrayModelError> {
    if !p_s_differential_s.is_finite()
        || p_s_differential_s <= 0.0
        || !timing_jitter_s.is_finite()
        || timing_jitter_s < 0.0
        || !profile.p_wave_speed_m_s.is_finite()
        || !profile.s_wave_speed_m_s.is_finite()
        || profile.s_wave_speed_m_s <= 1.0
        || profile.p_wave_speed_m_s <= profile.s_wave_speed_m_s
    {
        return Err(CryoArrayModelError::InvalidArrivalObservation);
    }
    let slowness_diff = (1.0 / profile.s_wave_speed_m_s) - (1.0 / profile.p_wave_speed_m_s);
    let hypocentral_distance_m = p_s_differential_s / slowness_diff;
    let distance_uncertainty_m = timing_jitter_s / slowness_diff;
    Ok(CryoEventDistanceEstimate {
        station_id: station.station_id,
        p_s_differential_s,
        effective_vp_m_s: profile.p_wave_speed_m_s,
        effective_vs_m_s: profile.s_wave_speed_m_s,
        hypocentral_distance_m,
        distance_uncertainty_m,
    })
}
