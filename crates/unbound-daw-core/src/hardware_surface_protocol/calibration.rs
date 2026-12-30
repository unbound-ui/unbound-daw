use crate::hardware_surface_protocol::types::{FaderCalibrationCurve, SurfaceProtocolError};

pub const MCU_FADER_MAX_RAW: u16 = 16383;
pub const MCU_DEFAULT_UNITY_RAW: u16 = 12288;
pub const UNITY_NORMALIZED: f32 = 0.75;
pub const MAX_TAPER_EXPONENT: f32 = 8.0;

pub fn validate_curve(curve: &FaderCalibrationCurve) -> Result<(), SurfaceProtocolError> {
    if curve.raw_max > MCU_FADER_MAX_RAW {
        return Err(SurfaceProtocolError::CalibrationOutOfRange);
    }
    if curve.raw_min >= curve.raw_unity_0db || curve.raw_unity_0db >= curve.raw_max {
        return Err(SurfaceProtocolError::CalibrationOutOfRange);
    }
    let span = curve.raw_max.saturating_sub(curve.raw_min);
    if curve.deadband_raw >= span {
        return Err(SurfaceProtocolError::CalibrationOutOfRange);
    }
    if !curve.taper_exponent.is_finite()
        || curve.taper_exponent <= 0.0
        || curve.taper_exponent > MAX_TAPER_EXPONENT
    {
        return Err(SurfaceProtocolError::CalibrationOutOfRange);
    }
    Ok(())
}

pub fn raw_to_normalized(
    curve: &FaderCalibrationCurve,
    raw_14bit: u16,
) -> Result<f32, SurfaceProtocolError> {
    validate_curve(curve)?;
    let clamped = raw_14bit.clamp(curve.raw_min, curve.raw_max);
    if clamped == curve.raw_unity_0db {
        return Ok(UNITY_NORMALIZED);
    }
    if clamped < curve.raw_unity_0db {
        let lower_span = f64::from(curve.raw_unity_0db - curve.raw_min);
        let ratio = f64::from(clamped - curve.raw_min) / lower_span;
        let curved = ratio.powf(f64::from(curve.taper_exponent));
        return Ok((f64::from(UNITY_NORMALIZED) * curved) as f32);
    }
    let upper_span = f64::from(curve.raw_max - curve.raw_unity_0db);
    let ratio = f64::from(clamped - curve.raw_unity_0db) / upper_span;
    let curved = ratio.powf(f64::from(curve.taper_exponent));
    let remaining = 1.0 - f64::from(UNITY_NORMALIZED);
    Ok((f64::from(UNITY_NORMALIZED) + remaining * curved) as f32)
}

pub fn normalized_to_raw(
    curve: &FaderCalibrationCurve,
    normalized: f32,
) -> Result<u16, SurfaceProtocolError> {
    validate_curve(curve)?;
    if !normalized.is_finite() {
        return Err(SurfaceProtocolError::CalibrationOutOfRange);
    }
    let clamped = normalized.clamp(0.0, 1.0);
    let inv_exp = 1.0 / f64::from(curve.taper_exponent);
    let unity = f64::from(UNITY_NORMALIZED);
    if (clamped - UNITY_NORMALIZED).abs() <= f32::EPSILON {
        return Ok(curve.raw_unity_0db);
    }
    let raw_f64 = if f64::from(clamped) < unity {
        let norm_ratio = (f64::from(clamped) / unity).clamp(0.0, 1.0);
        let linear = norm_ratio.powf(inv_exp);
        f64::from(curve.raw_min) + linear * f64::from(curve.raw_unity_0db - curve.raw_min)
    } else {
        let remaining = 1.0 - unity;
        let norm_ratio = ((f64::from(clamped) - unity) / remaining).clamp(0.0, 1.0);
        let linear = norm_ratio.powf(inv_exp);
        f64::from(curve.raw_unity_0db) + linear * f64::from(curve.raw_max - curve.raw_unity_0db)
    };
    let rounded = raw_f64
        .round()
        .clamp(f64::from(curve.raw_min), f64::from(curve.raw_max));
    Ok(rounded as u16)
}

pub fn within_deadband(curve: &FaderCalibrationCurve, prev_raw: u16, next_raw: u16) -> bool {
    let diff = prev_raw.abs_diff(next_raw);
    diff <= curve.deadband_raw
}
