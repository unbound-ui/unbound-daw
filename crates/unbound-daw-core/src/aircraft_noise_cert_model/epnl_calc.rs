use super::types::{AircraftCertError, THIRD_OCTAVE_BAND_COUNT};

pub fn compute_pnl_from_third_octave(
    band_spl_db: &[f64; THIRD_OCTAVE_BAND_COUNT],
) -> Result<f64, AircraftCertError> {
    if band_spl_db
        .iter()
        .any(|v| !v.is_finite() || *v < 0.0 || *v > 160.0)
    {
        return Err(AircraftCertError::InvalidAcousticMetric);
    }
    let mut max_noy: f64 = 0.0;
    let mut sum_noy: f64 = 0.0;
    for &spl in band_spl_db {
        let noy = if spl <= 40.0 {
            0.0
        } else {
            2.0_f64.powf((spl - 40.0) / 10.0)
        };
        if noy > max_noy {
            max_noy = noy;
        }
        sum_noy += noy;
    }
    let total_noy = max_noy + 0.15 * (sum_noy - max_noy);
    if total_noy <= 1.0e-12 {
        return Ok(0.0);
    }
    Ok(40.0 + (10.0 / core::f64::consts::LN_2) * total_noy.ln())
}

pub fn compute_duration_correction_db(duration_10db_down_s: f64) -> Result<f64, AircraftCertError> {
    if !duration_10db_down_s.is_finite() || duration_10db_down_s <= 0.0 {
        return Err(AircraftCertError::InvalidAcousticMetric);
    }
    Ok(10.0 * (duration_10db_down_s / 10.0).log10())
}

pub fn compute_epnl_epndb(
    pnlt_max_db: f64,
    duration_10db_down_s: f64,
) -> Result<f64, AircraftCertError> {
    if !pnlt_max_db.is_finite() || !(0.0..=160.0).contains(&pnlt_max_db) {
        return Err(AircraftCertError::InvalidAcousticMetric);
    }
    let dur_corr = compute_duration_correction_db(duration_10db_down_s)?;
    Ok(pnlt_max_db + dur_corr)
}
