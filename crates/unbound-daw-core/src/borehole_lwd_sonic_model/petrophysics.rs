use super::types::{
    BoreholeLwdError, BoreholeToolGeometry, FormationLithologyKind, MAX_LWD_RECEIVERS,
    PetrophysicalDerivedResult, SonicDepthStation, WellboreFluidKind,
};

pub fn lithology_matrix_slowness_us_m(lithology: FormationLithologyKind) -> f64 {
    match lithology {
        FormationLithologyKind::Sandstone => 182.0,
        FormationLithologyKind::Limestone => 156.0,
        FormationLithologyKind::Dolomite => 143.0,
        FormationLithologyKind::Shale => 220.0,
        FormationLithologyKind::GraniteGeothermal => 165.0,
    }
}

pub fn compute_mud_sound_speed_m_s(
    geometry: &BoreholeToolGeometry,
) -> Result<f64, BoreholeLwdError> {
    if !geometry.borehole_diameter_mm.is_finite()
        || !geometry.collar_outer_diameter_mm.is_finite()
        || geometry.borehole_diameter_mm <= geometry.collar_outer_diameter_mm
        || geometry.collar_outer_diameter_mm <= 0.0
        || !geometry.tx_to_first_rx_m.is_finite()
        || geometry.tx_to_first_rx_m <= 0.0
        || !geometry.rx_spacing_m.is_finite()
        || geometry.rx_spacing_m <= 0.0
        || !(2..=MAX_LWD_RECEIVERS).contains(&usize::from(geometry.receiver_count))
        || !geometry.mud_density_g_cm3.is_finite()
        || !(0.8..=2.6).contains(&geometry.mud_density_g_cm3)
        || !geometry.bottomhole_temp_c.is_finite()
        || !(0.0..=350.0).contains(&geometry.bottomhole_temp_c)
        || !geometry.hydrostatic_pressure_mpa.is_finite()
        || !(0.0..=200.0).contains(&geometry.hydrostatic_pressure_mpa)
    {
        return Err(BoreholeLwdError::InvalidGeometryOrMudParam);
    }
    let base_speed = match geometry.mud_fluid {
        WellboreFluidKind::WaterBasedMud => 1495.0,
        WellboreFluidKind::OilBasedMud => 1320.0,
        WellboreFluidKind::SyntheticBrine => 1580.0,
        WellboreFluidKind::GeothermalWater => 1510.0,
    };
    let speed = base_speed - 1.35 * (geometry.bottomhole_temp_c - 20.0)
        + 1.65 * geometry.hydrostatic_pressure_mpa
        - 42.0 * (geometry.mud_density_g_cm3 - 1.0);
    Ok(speed.clamp(900.0, 2200.0))
}

pub fn derive_petrophysics(
    station: &SonicDepthStation,
    geometry: &BoreholeToolGeometry,
) -> Result<PetrophysicalDerivedResult, BoreholeLwdError> {
    let mud_speed = compute_mud_sound_speed_m_s(geometry)?;
    if !station.measured_depth_m.is_finite()
        || station.measured_depth_m < 0.0
        || !station.true_vertical_depth_m.is_finite()
        || station.true_vertical_depth_m < 0.0
        || !station.caliper_mm.is_finite()
        || station.caliper_mm <= 0.0
        || !station.dt_compressional_us_m.is_finite()
        || !station.dt_shear_us_m.is_finite()
        || station.dt_compressional_us_m <= 100.0
        || station.dt_shear_us_m <= station.dt_compressional_us_m
        || !station.stc_coherence.is_finite()
        || !(0.0..=1.0).contains(&station.stc_coherence)
        || !station.mud_pulse_snr_db.is_finite()
    {
        return Err(BoreholeLwdError::InvalidSlownessReading);
    }
    let vp_m_s = 1.0e6 / station.dt_compressional_us_m;
    let vs_m_s = 1.0e6 / station.dt_shear_us_m;
    let vp_vs_ratio = vp_m_s / vs_m_s;
    let r2 = vp_vs_ratio * vp_vs_ratio;
    let dynamic_poisson_ratio = if r2 <= 2.0 {
        0.0
    } else {
        ((r2 - 2.0) / (2.0 * (r2 - 1.0))).clamp(0.0, 0.499)
    };
    let dt_matrix = lithology_matrix_slowness_us_m(station.lithology);
    let dt_fluid = 1.0e6 / mud_speed;
    let wyllie_porosity_frac = if dt_fluid <= dt_matrix {
        0.0
    } else {
        ((station.dt_compressional_us_m - dt_matrix) / (dt_fluid - dt_matrix)).clamp(0.0, 0.65)
    };
    let borehole_washout_ratio = station.caliper_mm / geometry.borehole_diameter_mm;
    Ok(PetrophysicalDerivedResult {
        station_id: station.station_id,
        vp_m_s,
        vs_m_s,
        vp_vs_ratio,
        dynamic_poisson_ratio,
        wyllie_porosity_frac,
        borehole_washout_ratio,
        mud_sound_speed_m_s: mud_speed,
    })
}
