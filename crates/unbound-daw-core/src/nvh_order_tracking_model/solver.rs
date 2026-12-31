use super::types::{
    NvhOrderModelError, NvhOrderTrackingModel, RpmOrderCrossing, StructuralResonanceMode,
};

pub fn order_freq_hz(rpm: f64, order_ratio: f64) -> Result<f64, NvhOrderModelError> {
    if !rpm.is_finite() || rpm < 0.0 {
        return Err(NvhOrderModelError::InvalidRpmRange);
    }
    if !order_ratio.is_finite() || order_ratio <= 0.0 {
        return Err(NvhOrderModelError::InvalidOrderRatio);
    }
    Ok(rpm * order_ratio / 60.0)
}

pub fn find_order_resonance_crossings(
    model: &NvhOrderTrackingModel,
) -> Result<Vec<RpmOrderCrossing>, NvhOrderModelError> {
    model.validate()?;
    let mut crossings = Vec::new();
    for (&order_id, order) in &model.orders {
        if !model.active_order_ids.contains(&order_id) {
            continue;
        }
        for (&mode_id, mode) in &model.resonances {
            if !mode.natural_freq_hz.is_finite() || mode.natural_freq_hz <= 0.0 {
                continue;
            }
            let crossing_rpm = mode.natural_freq_hz * 60.0 / order.order_ratio;
            if crossing_rpm.is_finite()
                && crossing_rpm >= model.min_rpm
                && crossing_rpm <= model.max_rpm
            {
                crossings.push(RpmOrderCrossing {
                    order_id,
                    mode_id,
                    crossing_rpm,
                    target_freq_hz: mode.natural_freq_hz,
                });
            }
        }
    }
    Ok(crossings)
}

pub fn is_within_resonance_band(freq_hz: f64, mode: &StructuralResonanceMode) -> bool {
    if !freq_hz.is_finite()
        || !mode.natural_freq_hz.is_finite()
        || !mode.bandwidth_hz.is_finite()
        || mode.bandwidth_hz < 0.0
    {
        return false;
    }
    let half_band = mode.bandwidth_hz * 0.5;
    (freq_hz - mode.natural_freq_hz).abs() <= half_band
}
