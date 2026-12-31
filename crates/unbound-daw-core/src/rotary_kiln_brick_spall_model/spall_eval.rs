use super::types::{BrickSpallSeverity, KilnGeometrySpec, KilnSpallModelError};

const MAX_ROTATION_RPM: f64 = 60.0;
const MIN_SHELL_TEMP_C: f64 = -50.0;
const MAX_SHELL_TEMP_C: f64 = 2_000.0;
const WATCH_TEMP_RATIO: f64 = 0.85;
const WATCH_REMAINING_RATIO: f64 = 0.80;
const WARN_REMAINING_RATIO: f64 = 0.55;
const EMERGENCY_REMAINING_RATIO: f64 = 0.30;
const WATCH_IMPACT_RATE: f64 = 1.5;
const WARN_IMPACT_RATE: f64 = 5.0;
const EMERGENCY_IMPACT_RATE: f64 = 12.0;

pub fn compute_rotation_period_s(rotation_rpm: f64) -> Result<f64, KilnSpallModelError> {
    if !rotation_rpm.is_finite() || rotation_rpm <= 0.0 || rotation_rpm > MAX_ROTATION_RPM {
        return Err(KilnSpallModelError::InvalidGeometryOrThreshold);
    }
    let period_s = 60.0 / rotation_rpm;
    if !period_s.is_finite() {
        return Err(KilnSpallModelError::InvalidGeometryOrThreshold);
    }
    Ok(period_s)
}

pub(crate) fn validate_geometry(geometry: &KilnGeometrySpec) -> Result<(), KilnSpallModelError> {
    if !geometry.kiln_length_m.is_finite() || geometry.kiln_length_m <= 0.0 {
        return Err(KilnSpallModelError::InvalidGeometryOrThreshold);
    }
    if !geometry.shell_diameter_m.is_finite() || geometry.shell_diameter_m <= 0.0 {
        return Err(KilnSpallModelError::InvalidGeometryOrThreshold);
    }
    compute_rotation_period_s(geometry.rotation_rpm)?;
    if !geometry.nominal_brick_thickness_mm.is_finite()
        || geometry.nominal_brick_thickness_mm <= 0.0
    {
        return Err(KilnSpallModelError::InvalidGeometryOrThreshold);
    }
    if !geometry.shell_warn_temp_c.is_finite()
        || !geometry.shell_critical_temp_c.is_finite()
        || geometry.shell_warn_temp_c <= 0.0
        || geometry.shell_critical_temp_c <= geometry.shell_warn_temp_c
        || geometry.shell_critical_temp_c > MAX_SHELL_TEMP_C
    {
        return Err(KilnSpallModelError::InvalidGeometryOrThreshold);
    }
    Ok(())
}

pub fn classify_brick_spall_severity(
    impact_rate_per_rev: f64,
    remaining_brick_ratio: f64,
    shell_temp_c: f64,
    geometry: &KilnGeometrySpec,
) -> Result<BrickSpallSeverity, KilnSpallModelError> {
    validate_geometry(geometry)?;
    if !impact_rate_per_rev.is_finite() || impact_rate_per_rev < 0.0 {
        return Err(KilnSpallModelError::InvalidSpallObservation);
    }
    if !remaining_brick_ratio.is_finite() || !(0.0..=1.0).contains(&remaining_brick_ratio) {
        return Err(KilnSpallModelError::InvalidSpallObservation);
    }
    if !shell_temp_c.is_finite() || !(MIN_SHELL_TEMP_C..=MAX_SHELL_TEMP_C).contains(&shell_temp_c) {
        return Err(KilnSpallModelError::InvalidSpallObservation);
    }

    if shell_temp_c >= geometry.shell_critical_temp_c
        || remaining_brick_ratio <= EMERGENCY_REMAINING_RATIO
        || impact_rate_per_rev >= EMERGENCY_IMPACT_RATE
    {
        return Ok(BrickSpallSeverity::RedSpotEmergency);
    }
    if shell_temp_c >= geometry.shell_warn_temp_c
        || remaining_brick_ratio <= WARN_REMAINING_RATIO
        || impact_rate_per_rev >= WARN_IMPACT_RATE
    {
        return Ok(BrickSpallSeverity::BrickSpallWarning);
    }
    if shell_temp_c >= geometry.shell_warn_temp_c * WATCH_TEMP_RATIO
        || remaining_brick_ratio <= WATCH_REMAINING_RATIO
        || impact_rate_per_rev >= WATCH_IMPACT_RATE
    {
        return Ok(BrickSpallSeverity::CoatingThinningWatch);
    }
    Ok(BrickSpallSeverity::IntactNominal)
}
