use super::types::{
    AcousticAttenuationEstimate, GrainBulkPhysicalState, SiloPestAcousticProbe, SiloPestModelError,
    StoredGrainKind,
};

pub fn validate_grain_bulk_state(bulk: &GrainBulkPhysicalState) -> Result<(), SiloPestModelError> {
    if !bulk.moisture_pct.is_finite()
        || !(5.0..=30.0).contains(&bulk.moisture_pct)
        || !bulk.bulk_temp_c.is_finite()
        || !(-20.0..=55.0).contains(&bulk.bulk_temp_c)
        || !bulk.porosity_fraction.is_finite()
        || !(0.20..=0.65).contains(&bulk.porosity_fraction)
        || !bulk.silo_diameter_m.is_finite()
        || bulk.silo_diameter_m <= 0.0
        || !bulk.grain_depth_m.is_finite()
        || bulk.grain_depth_m <= 0.0
    {
        return Err(SiloPestModelError::InvalidGrainBulkState);
    }
    Ok(())
}

pub fn validate_probe_spec(
    probe: &SiloPestAcousticProbe,
    bulk: &GrainBulkPhysicalState,
) -> Result<(), SiloPestModelError> {
    validate_grain_bulk_state(bulk)?;
    let max_radius = bulk.silo_diameter_m * 0.5;
    if probe.zone_label_zh.trim().is_empty()
        || !probe.depth_m.is_finite()
        || probe.depth_m < 0.0
        || probe.depth_m > bulk.grain_depth_m
        || !probe.radius_m.is_finite()
        || probe.radius_m < 0.0
        || probe.radius_m > max_radius
        || !(1_000..=192_000).contains(&probe.sample_rate_hz)
        || !probe.sensitivity_mv_per_pa.is_finite()
        || probe.sensitivity_mv_per_pa <= 0.0
    {
        return Err(SiloPestModelError::InvalidProbeSpec);
    }
    Ok(())
}

pub fn estimate_grain_attenuation(
    bulk: &GrainBulkPhysicalState,
    center_freq_hz: f64,
    snr_budget_db: f64,
) -> Result<AcousticAttenuationEstimate, SiloPestModelError> {
    validate_grain_bulk_state(bulk)?;
    if !center_freq_hz.is_finite()
        || !(500.0..=16_000.0).contains(&center_freq_hz)
        || !snr_budget_db.is_finite()
        || snr_budget_db <= 0.0
    {
        return Err(SiloPestModelError::InvalidGrainBulkState);
    }
    let grain_factor = match bulk.grain_kind {
        StoredGrainKind::Wheat => 1.0,
        StoredGrainKind::PaddyRice => 1.18,
        StoredGrainKind::CornMaize => 0.88,
        StoredGrainKind::Soybean => 0.92,
    };
    let freq_khz = center_freq_hz / 1_000.0;
    let moisture_factor = 1.0 + 0.035 * (bulk.moisture_pct - 12.0).max(0.0);
    let attenuation_db_per_m = grain_factor
        * moisture_factor
        * (18.0 + 6.5 * freq_khz)
        * (1.0 - 0.55 * bulk.porosity_fraction);
    let effective_listen_radius_m = snr_budget_db / attenuation_db_per_m;
    Ok(AcousticAttenuationEstimate {
        center_freq_hz,
        attenuation_db_per_m,
        effective_listen_radius_m,
    })
}
