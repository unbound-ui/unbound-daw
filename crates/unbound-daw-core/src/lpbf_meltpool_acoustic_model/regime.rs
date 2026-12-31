use crate::lpbf_meltpool_acoustic_model::alloy::{
    LpbfModelError, LpbfProcessWindow, MeltPoolRegime, validate_process_window,
};

const BALLING_SPATTER_EXTREME_HZ: f32 = 800.0;
const BALLING_LOW_VED_SPATTER_HZ: f32 = 400.0;
const KEYHOLE_RATIO_HIGH: f32 = 0.65;
const KEYHOLE_RATIO_ELEVATED: f32 = 0.50;
const KEYHOLE_AE_RMS_HIGH_MV: f32 = 12.0;
const TRANSITION_RATIO_LOWER: f32 = 0.30;
const TRANSITION_VED_FACTOR: f32 = 0.90;
const LOF_RATIO_FLOOR: f32 = 0.15;
const LOF_AE_RMS_FLOOR_MV: f32 = 1.5;

pub fn classify_melt_pool_regime(
    window: &LpbfProcessWindow,
    keyhole_band_ratio: f32,
    spatter_burst_rate_hz: f32,
    substrate_ae_rms_mv: f32,
) -> Result<MeltPoolRegime, LpbfModelError> {
    let ved = validate_process_window(window)?;

    if !keyhole_band_ratio.is_finite()
        || !spatter_burst_rate_hz.is_finite()
        || !substrate_ae_rms_mv.is_finite()
        || keyhole_band_ratio < 0.0
        || spatter_burst_rate_hz < 0.0
        || substrate_ae_rms_mv < 0.0
    {
        return Err(LpbfModelError::InvalidProcessParameter);
    }

    if spatter_burst_rate_hz >= BALLING_SPATTER_EXTREME_HZ
        || (ved < window.lof_ved_lower_j_per_mm3
            && spatter_burst_rate_hz >= BALLING_LOW_VED_SPATTER_HZ)
    {
        return Ok(MeltPoolRegime::BallingInstability);
    }

    if ved > window.keyhole_ved_upper_j_per_mm3
        || keyhole_band_ratio >= KEYHOLE_RATIO_HIGH
        || (keyhole_band_ratio >= KEYHOLE_RATIO_ELEVATED
            && substrate_ae_rms_mv >= KEYHOLE_AE_RMS_HIGH_MV)
    {
        return Ok(MeltPoolRegime::KeyholePorosityRisk);
    }

    if ved < window.lof_ved_lower_j_per_mm3
        || (keyhole_band_ratio < LOF_RATIO_FLOOR && substrate_ae_rms_mv < LOF_AE_RMS_FLOOR_MV)
    {
        return Ok(MeltPoolRegime::LackOfFusionRisk);
    }

    if ved >= window.nominal_ved_j_per_mm3 * TRANSITION_VED_FACTOR
        && ved <= window.keyhole_ved_upper_j_per_mm3
        && keyhole_band_ratio >= TRANSITION_RATIO_LOWER
        && keyhole_band_ratio < KEYHOLE_RATIO_HIGH
    {
        return Ok(MeltPoolRegime::TransitionOptimal);
    }

    Ok(MeltPoolRegime::ConductionNominal)
}
