use crate::weld_flaw_acceptance_model::types::{
    DacReferencePoint, MAX_DAC_CURVE_POINTS, WeldAcceptanceError,
};

pub fn validate_dac_curve(dac_curve: &[DacReferencePoint]) -> Result<(), WeldAcceptanceError> {
    if dac_curve.len() < 2 || dac_curve.len() > MAX_DAC_CURVE_POINTS {
        return Err(WeldAcceptanceError::InvalidDacCurve);
    }
    for point in dac_curve {
        if !point.sound_path_mm.is_finite()
            || point.sound_path_mm <= 0.0
            || !point.reference_amplitude_percent.is_finite()
            || point.reference_amplitude_percent <= 0.0
            || !point.tcg_gain_db.is_finite()
        {
            return Err(WeldAcceptanceError::InvalidDacCurve);
        }
    }
    for pair in dac_curve.windows(2) {
        if pair[0].sound_path_mm >= pair[1].sound_path_mm {
            return Err(WeldAcceptanceError::InvalidDacCurve);
        }
    }
    Ok(())
}

pub fn interpolate_dac_reference_percent(
    dac_curve: &[DacReferencePoint],
    sound_path_mm: f64,
) -> Result<f64, WeldAcceptanceError> {
    if !sound_path_mm.is_finite() || sound_path_mm <= 0.0 {
        return Err(WeldAcceptanceError::InvalidDacCurve);
    }
    validate_dac_curve(dac_curve)?;
    if let Some(first) = dac_curve.first()
        && sound_path_mm <= first.sound_path_mm
    {
        return Ok(first.reference_amplitude_percent);
    }
    if let Some(last) = dac_curve.last()
        && sound_path_mm >= last.sound_path_mm
    {
        return Ok(last.reference_amplitude_percent);
    }
    for pair in dac_curve.windows(2) {
        if sound_path_mm >= pair[0].sound_path_mm && sound_path_mm <= pair[1].sound_path_mm {
            let ratio = (sound_path_mm - pair[0].sound_path_mm)
                / (pair[1].sound_path_mm - pair[0].sound_path_mm);
            let value = pair[0].reference_amplitude_percent
                + ratio
                    * (pair[1].reference_amplitude_percent - pair[0].reference_amplitude_percent);
            return Ok(value);
        }
    }
    Err(WeldAcceptanceError::InvalidDacCurve)
}

pub fn relative_db_to_dac(
    measured_amplitude_percent: f64,
    dac_reference_percent: f64,
) -> Result<f64, WeldAcceptanceError> {
    if !measured_amplitude_percent.is_finite()
        || measured_amplitude_percent <= 0.0
        || !dac_reference_percent.is_finite()
        || dac_reference_percent <= 0.0
    {
        return Err(WeldAcceptanceError::InvalidWeldMetric);
    }
    Ok(20.0 * (measured_amplitude_percent / dac_reference_percent).log10())
}
