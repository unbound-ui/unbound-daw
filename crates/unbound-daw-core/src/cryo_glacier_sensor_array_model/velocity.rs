use super::types::{
    CryoArrayModelError, CryoMediumZone, CryoStratumSpec, CryoWaveVelocityProfile,
};

pub fn compute_stratum_wave_velocity(
    stratum: &CryoStratumSpec,
) -> Result<CryoWaveVelocityProfile, CryoArrayModelError> {
    if !stratum.thickness_m.is_finite()
        || stratum.thickness_m <= 0.0
        || !stratum.temperature_c.is_finite()
        || !(-80.0..=15.0).contains(&stratum.temperature_c)
        || !stratum.firn_porosity_fraction.is_finite()
        || !(0.0..=0.75).contains(&stratum.firn_porosity_fraction)
        || !stratum.liquid_water_fraction.is_finite()
        || !(0.0..=1.0).contains(&stratum.liquid_water_fraction)
        || !stratum.quality_factor_q.is_finite()
        || stratum.quality_factor_q <= 0.0
    {
        return Err(CryoArrayModelError::InvalidStratumParameter);
    }
    let (base_vp, base_vs) = match stratum.medium {
        CryoMediumZone::ColdPolycrystallineIce => {
            let vp = 3870.0 - 2.3 * (stratum.temperature_c + 10.0);
            let vs = 1945.0 - 1.1 * (stratum.temperature_c + 10.0);
            (vp, vs)
        }
        CryoMediumZone::TemperateWetIce => {
            let vp = 3680.0 - 650.0 * stratum.liquid_water_fraction;
            let vs = 1820.0 - 420.0 * stratum.liquid_water_fraction;
            (vp, vs)
        }
        CryoMediumZone::CompactedFirnLayer => {
            let factor = (1.0 - 0.85 * stratum.firn_porosity_fraction).max(0.25);
            (3600.0 * factor, 1800.0 * factor)
        }
        CryoMediumZone::FrozenPermafrostActiveLayer => {
            let vp = 3200.0 - 900.0 * stratum.liquid_water_fraction;
            let vs = 1620.0 - 540.0 * stratum.liquid_water_fraction;
            (vp, vs)
        }
        CryoMediumZone::ThawingPermafrostSlumpZone => {
            let vp = 2150.0 - 750.0 * stratum.liquid_water_fraction;
            let vs = 980.0 - 480.0 * stratum.liquid_water_fraction;
            (vp, vs)
        }
        CryoMediumZone::SubglacialMeltwaterConduit => (1410.0, 0.0),
    };
    let vp_clamped = base_vp.max(600.0);
    let vs_clamped = base_vs.max(0.0);
    let vp_vs_ratio = if vs_clamped > 1.0 {
        vp_clamped / vs_clamped
    } else {
        0.0
    };
    Ok(CryoWaveVelocityProfile {
        stratum_id: stratum.stratum_id,
        p_wave_speed_m_s: vp_clamped,
        s_wave_speed_m_s: vs_clamped,
        vp_vs_ratio,
        vertical_p_travel_time_s: stratum.thickness_m / vp_clamped,
    })
}
