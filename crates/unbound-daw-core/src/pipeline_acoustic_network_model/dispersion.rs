use super::types::{
    DispersionWaveSpeedResult, PipeConstraintMode, PipeNetworkModelError, PipeSegmentSpec,
};

pub fn constraint_psi_factor(mode: PipeConstraintMode) -> f64 {
    match mode {
        PipeConstraintMode::BuriedAnchored => 0.91,
        PipeConstraintMode::AboveGroundExpansionJoint => 0.95,
        PipeConstraintMode::ThinWallUnconstrained => 1.0,
    }
}

pub fn compute_dispersed_wave_speed(
    seg: &PipeSegmentSpec,
) -> Result<DispersionWaveSpeedResult, PipeNetworkModelError> {
    if !seg.length_m.is_finite()
        || seg.length_m <= 0.0
        || !seg.inner_diameter_m.is_finite()
        || seg.inner_diameter_m <= 0.0
        || !seg.wall_thickness_m.is_finite()
        || seg.wall_thickness_m <= 0.0
        || !seg.elastic_modulus_pa.is_finite()
        || seg.elastic_modulus_pa <= 0.0
        || !seg.fluid_bulk_modulus_pa.is_finite()
        || seg.fluid_bulk_modulus_pa <= 0.0
        || !seg.fluid_free_wave_speed_m_s.is_finite()
        || seg.fluid_free_wave_speed_m_s <= 0.0
        || !seg.operating_pressure_mpa.is_finite()
        || seg.operating_pressure_mpa < 0.0
        || !seg.fluid_temp_c.is_finite()
        || !(-40.0..=180.0).contains(&seg.fluid_temp_c)
        || !seg.attenuation_db_per_100m.is_finite()
        || seg.attenuation_db_per_100m < 0.0
    {
        return Err(PipeNetworkModelError::InvalidSegmentParameter);
    }
    let psi = constraint_psi_factor(seg.constraint);
    let compliance = (seg.fluid_bulk_modulus_pa * seg.inner_diameter_m * psi)
        / (seg.elastic_modulus_pa * seg.wall_thickness_m);
    let temp_corr = 1.0 + 0.0015 * (seg.fluid_temp_c - 20.0);
    let c0_adj = (seg.fluid_free_wave_speed_m_s * temp_corr).max(50.0);
    let c_eff = c0_adj / (1.0 + compliance).sqrt();
    let travel_time_s = seg.length_m / c_eff;
    Ok(DispersionWaveSpeedResult {
        segment_id: seg.segment_id,
        free_fluid_speed_m_s: c0_adj,
        effective_wave_speed_m_s: c_eff,
        shell_compliance_factor: compliance,
        segment_travel_time_s: travel_time_s,
    })
}
