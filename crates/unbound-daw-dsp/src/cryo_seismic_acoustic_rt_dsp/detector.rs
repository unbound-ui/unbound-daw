use super::config::{CRYO_DENORMAL_FLOOR, CRYO_SPECTRUM_BINS};
use super::filterbank::flush_denormal;

const DBFS_FLOOR: f32 = -120.0;
const POWER_EPS: f32 = 1.0e-12;
const TREMOR_RMS_MIN_LINEAR: f32 = 1.0e-5;

pub(crate) fn power_to_dbfs(power: f32) -> f32 {
    if !power.is_finite() || power <= POWER_EPS {
        return DBFS_FLOOR;
    }
    (10.0 * power.log10()).clamp(DBFS_FLOOR, 0.0)
}

pub(crate) fn update_sta_lta(
    sample_energy: f32,
    sta_energy: &mut f32,
    lta_energy: &mut f32,
    sta_alpha: f32,
    lta_alpha: f32,
) -> f32 {
    let e = flush_denormal(sample_energy.max(0.0));
    *sta_energy = flush_denormal((1.0 - sta_alpha) * *sta_energy + sta_alpha * e);
    *lta_energy = flush_denormal((1.0 - lta_alpha) * *lta_energy + lta_alpha * e);
    if *sta_energy <= CRYO_DENORMAL_FLOOR {
        0.0
    } else {
        (*sta_energy / (*lta_energy).max(POWER_EPS)).clamp(0.0, 1.0e6)
    }
}

pub(crate) fn compute_spectral_features(
    band_power_ema: &[f32; CRYO_SPECTRUM_BINS],
    centers_hz: &[f32; CRYO_SPECTRUM_BINS],
) -> ([f32; CRYO_SPECTRUM_BINS], f32, f32) {
    let mut bins_dbfs = [DBFS_FLOOR; CRYO_SPECTRUM_BINS];
    let mut weighted_freq_sum = 0.0_f64;
    let mut total_norm_power = 0.0_f64;
    let mut log_norm_sum = 0.0_f64;
    let ref_freq = centers_hz[0].max(1.0) as f64;

    for k in 0..CRYO_SPECTRUM_BINS {
        let p = band_power_ema[k].max(0.0);
        bins_dbfs[k] = power_to_dbfs(p);
        let fc = centers_hz[k].max(1.0) as f64;
        let p_norm = ((p as f64) * (ref_freq / fc)).max(POWER_EPS as f64);
        weighted_freq_sum += p_norm * fc;
        total_norm_power += p_norm;
        log_norm_sum += p_norm.ln();
    }

    let n = CRYO_SPECTRUM_BINS as f64;
    let arith_mean = total_norm_power / n;
    let geom_mean = (log_norm_sum / n).exp();
    let flatness = if arith_mean > (POWER_EPS as f64) {
        (geom_mean / arith_mean).clamp(0.0, 1.0) as f32
    } else {
        0.0
    };
    let centroid_hz = if total_norm_power > (POWER_EPS as f64) * n * 1.5 {
        (weighted_freq_sum / total_norm_power) as f32
    } else {
        0.0
    };

    (bins_dbfs, centroid_hz, flatness)
}

pub(crate) fn is_tremor_active(
    spectral_flatness: f32,
    tremor_band_mean_power: f32,
    flatness_threshold: f32,
) -> bool {
    let rms_linear = tremor_band_mean_power.max(0.0).sqrt();
    spectral_flatness <= flatness_threshold && rms_linear >= TREMOR_RMS_MIN_LINEAR
}
