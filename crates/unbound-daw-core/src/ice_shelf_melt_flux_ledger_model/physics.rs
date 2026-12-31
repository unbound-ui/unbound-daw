use core::f64::consts::TAU;

use super::types::CalvingAlertLevel;

const REFERENCE_PRESSURE_PA: f64 = 101_325.0;
const ACOUSTIC_TO_FLUX_COEFF: f64 = 1.25e-4;

pub fn minnaert_radius_m(freq_hz: f64, gamma: f64, pressure_pa: f64, density_kg_m3: f64) -> f64 {
    if !freq_hz.is_finite()
        || !gamma.is_finite()
        || !pressure_pa.is_finite()
        || !density_kg_m3.is_finite()
        || freq_hz <= 0.0
        || gamma <= 0.0
        || pressure_pa <= 0.0
        || density_kg_m3 <= 0.0
    {
        return 0.0;
    }
    let inner = (3.0 * gamma * pressure_pa) / density_kg_m3;
    inner.sqrt() / (TAU * freq_hz)
}

pub fn invert_melt_flux_kg_m2_s(bubble_band_rms_pa: f64, ambient_pressure_pa: f64) -> f64 {
    if !bubble_band_rms_pa.is_finite()
        || !ambient_pressure_pa.is_finite()
        || bubble_band_rms_pa <= 0.0
        || ambient_pressure_pa <= 0.0
    {
        return 0.0;
    }
    let pressure_factor = (REFERENCE_PRESSURE_PA / ambient_pressure_pa).sqrt();
    let flux = ACOUSTIC_TO_FLUX_COEFF * bubble_band_rms_pa * pressure_factor;
    if flux.is_finite() && flux >= 0.0 {
        flux
    } else {
        0.0
    }
}

pub fn evaluate_calving_alert_level(
    events_per_hour: f64,
    max_mw: f64,
    melt_flux_kg_m2_s: f64,
) -> CalvingAlertLevel {
    let eph = if events_per_hour.is_finite() && events_per_hour > 0.0 {
        events_per_hour
    } else {
        0.0
    };
    let mw = if max_mw.is_finite() { max_mw } else { -10.0 };
    let flux = if melt_flux_kg_m2_s.is_finite() && melt_flux_kg_m2_s > 0.0 {
        melt_flux_kg_m2_s
    } else {
        0.0
    };

    if eph >= 30.0 || mw >= 1.5 || flux >= 0.020 {
        CalvingAlertLevel::ImminentCalvingWarning
    } else if eph >= 15.0 || mw >= 0.5 || flux >= 0.010 {
        CalvingAlertLevel::PreCalvingAdvisory
    } else if eph >= 5.0 || mw >= -0.5 || flux >= 0.004 {
        CalvingAlertLevel::RiftAcceleration
    } else {
        CalvingAlertLevel::NormalObservation
    }
}
