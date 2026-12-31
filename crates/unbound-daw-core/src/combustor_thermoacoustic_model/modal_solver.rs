use super::types::{
    AcousticEigenmodeSolution, CombustorGasGeometry, CombustorModelError, ThermoacousticBandKind,
    TrackedCombustorModeSpec,
};

pub fn compute_hot_gas_sound_speed(
    geometry: &CombustorGasGeometry,
) -> Result<f64, CombustorModelError> {
    if !geometry.axial_length_m.is_finite()
        || geometry.axial_length_m <= 0.0
        || !geometry.mean_annulus_radius_m.is_finite()
        || geometry.mean_annulus_radius_m <= 0.0
        || !geometry.gas_temp_kelvin.is_finite()
        || !(300.0..=2_800.0).contains(&geometry.gas_temp_kelvin)
        || !geometry.gamma_heat_ratio.is_finite()
        || !(1.1..=1.67).contains(&geometry.gamma_heat_ratio)
        || !geometry.specific_gas_const_j_kg_k.is_finite()
        || !(200.0..=500.0).contains(&geometry.specific_gas_const_j_kg_k)
        || !geometry.mean_chamber_pressure_mpa.is_finite()
        || geometry.mean_chamber_pressure_mpa <= 0.0
    {
        return Err(CombustorModelError::InvalidGeometryOrGasState);
    }
    Ok(
        (geometry.gamma_heat_ratio * geometry.specific_gas_const_j_kg_k * geometry.gas_temp_kelvin)
            .sqrt(),
    )
}

pub fn solve_combustor_eigenmode(
    geometry: &CombustorGasGeometry,
    mode: &TrackedCombustorModeSpec,
) -> Result<AcousticEigenmodeSolution, CombustorModelError> {
    let speed = compute_hot_gas_sound_speed(geometry)?;
    if (mode.axial_order == 0 && mode.azimuthal_order == 0)
        || !mode.pressure_warn_kpa_rms.is_finite()
        || !mode.pressure_trip_kpa_rms.is_finite()
        || mode.pressure_warn_kpa_rms <= 0.0
        || mode.pressure_trip_kpa_rms <= mode.pressure_warn_kpa_rms
        || !mode.damping_ratio.is_finite()
        || !(0.0..=1.0).contains(&mode.damping_ratio)
    {
        return Err(CombustorModelError::InvalidModeSpecification);
    }
    let axial_term = f64::from(mode.axial_order) / geometry.axial_length_m;
    let azimuthal_term =
        f64::from(mode.azimuthal_order) / (std::f64::consts::PI * geometry.mean_annulus_radius_m);
    let freq_hz = 0.5 * speed * (axial_term * axial_term + azimuthal_term * azimuthal_term).sqrt();
    let band = if freq_hz < 80.0 {
        ThermoacousticBandKind::LowFreqRumble
    } else if freq_hz <= 600.0 {
        ThermoacousticBandKind::MidFreqHumming
    } else {
        ThermoacousticBandKind::HighFreqScreech
    };
    Ok(AcousticEigenmodeSolution {
        mode_id: mode.mode_id,
        gas_sound_speed_m_s: speed,
        eigenfrequency_hz: freq_hz,
        band,
    })
}
