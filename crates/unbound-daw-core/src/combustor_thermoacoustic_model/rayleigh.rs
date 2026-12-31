use super::types::{
    CombustorModelError, RayleighStabilityEvaluation, StabilityRegimeKind, TrackedCombustorModeSpec,
};

pub fn evaluate_rayleigh_stability(
    mode: &TrackedCombustorModeSpec,
    pressure_kpa_rms: f64,
    heat_release_norm_rms: f64,
    phase_lag_deg: f64,
    coherence_pq: f64,
) -> Result<RayleighStabilityEvaluation, CombustorModelError> {
    if !pressure_kpa_rms.is_finite()
        || pressure_kpa_rms < 0.0
        || !heat_release_norm_rms.is_finite()
        || heat_release_norm_rms < 0.0
        || !phase_lag_deg.is_finite()
        || !(-180.0..=180.0).contains(&phase_lag_deg)
        || !coherence_pq.is_finite()
        || !(0.0..=1.0).contains(&coherence_pq)
    {
        return Err(CombustorModelError::InvalidRayleighObservation);
    }
    let phase_rad = phase_lag_deg.to_radians();
    let rayleigh_index = (coherence_pq * phase_rad.cos()).clamp(-1.0, 1.0);
    let rayleigh_driving_active = rayleigh_index > 0.0;
    let net_growth_margin = rayleigh_index - mode.damping_ratio;
    let regime = if pressure_kpa_rms >= mode.pressure_trip_kpa_rms && rayleigh_driving_active {
        StabilityRegimeKind::LimitCycleLocked
    } else if pressure_kpa_rms >= mode.pressure_warn_kpa_rms
        || (rayleigh_driving_active && net_growth_margin > 0.25 && heat_release_norm_rms > 0.1)
    {
        StabilityRegimeKind::PrecursorGrowth
    } else if rayleigh_driving_active && net_growth_margin > 0.0 {
        StabilityRegimeKind::MarginalRayleighDrift
    } else {
        StabilityRegimeKind::DampedStable
    };
    Ok(RayleighStabilityEvaluation {
        mode_id: mode.mode_id,
        normalized_rayleigh_index: rayleigh_index,
        phase_lag_deg,
        rayleigh_driving_active,
        net_growth_margin,
        regime,
    })
}
