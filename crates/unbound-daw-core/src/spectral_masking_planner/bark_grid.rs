use super::MASKING_BAND_COUNT;

pub const MIN_GRID_FREQ_HZ: f64 = 25.0;
pub const MAX_GRID_FREQ_HZ: f64 = 20_000.0;
pub const UPWARD_MASKING_SLOPE_DB_PER_BARK: f64 = -10.0;
pub const DOWNWARD_MASKING_SLOPE_DB_PER_BARK: f64 = -25.0;
pub const MIN_EFFECTIVE_DB: f64 = -120.0;

pub fn band_center_hz(band_index: usize) -> f64 {
    let clamped = band_index.min(MASKING_BAND_COUNT - 1) as f64;
    let denom = (MASKING_BAND_COUNT - 1) as f64;
    let ratio = MAX_GRID_FREQ_HZ / MIN_GRID_FREQ_HZ;
    MIN_GRID_FREQ_HZ * ratio.powf(clamped / denom)
}

pub fn band_centers_hz() -> [f64; MASKING_BAND_COUNT] {
    let mut centers = [0.0; MASKING_BAND_COUNT];
    let mut idx = 0;
    while idx < MASKING_BAND_COUNT {
        centers[idx] = band_center_hz(idx);
        idx += 1;
    }
    centers
}

pub fn nearest_band_index(freq_hz: f64) -> usize {
    if !freq_hz.is_finite() || freq_hz <= MIN_GRID_FREQ_HZ {
        return 0;
    }
    if freq_hz >= MAX_GRID_FREQ_HZ {
        return MASKING_BAND_COUNT - 1;
    }
    let ratio = (MAX_GRID_FREQ_HZ / MIN_GRID_FREQ_HZ).ln();
    let pos = (freq_hz / MIN_GRID_FREQ_HZ).ln() / ratio * (MASKING_BAND_COUNT - 1) as f64;
    let rounded = pos.round();
    if rounded <= 0.0 {
        0
    } else if rounded >= (MASKING_BAND_COUNT - 1) as f64 {
        MASKING_BAND_COUNT - 1
    } else {
        rounded as usize
    }
}

pub fn hz_to_bark(freq_hz: f64) -> f64 {
    let f = freq_hz.clamp(MIN_GRID_FREQ_HZ, MAX_GRID_FREQ_HZ);
    let term1 = 13.0 * (0.000_76 * f).atan();
    let ratio = f / 7500.0;
    let term2 = 3.5 * (ratio * ratio).atan();
    term1 + term2
}

pub fn band_barks() -> [f64; MASKING_BAND_COUNT] {
    let centers = band_centers_hz();
    let mut barks = [0.0; MASKING_BAND_COUNT];
    let mut idx = 0;
    while idx < MASKING_BAND_COUNT {
        barks[idx] = hz_to_bark(centers[idx]);
        idx += 1;
    }
    barks
}

pub fn schroeder_spread_db(delta_bark: f64) -> f64 {
    if delta_bark >= 0.0 {
        UPWARD_MASKING_SLOPE_DB_PER_BARK * delta_bark
    } else {
        DOWNWARD_MASKING_SLOPE_DB_PER_BARK * (-delta_bark)
    }
}

pub fn compute_effective_masking_db(
    sidechain_energy_db: &[f64; MASKING_BAND_COUNT],
) -> [f64; MASKING_BAND_COUNT] {
    let barks = band_barks();
    let mut effective = [MIN_EFFECTIVE_DB; MASKING_BAND_COUNT];
    let mut target = 0;
    while target < MASKING_BAND_COUNT {
        let mut max_contrib = f64::NEG_INFINITY;
        let mut contribs = [MIN_EFFECTIVE_DB; MASKING_BAND_COUNT];
        let mut masker = 0;
        while masker < MASKING_BAND_COUNT {
            let delta_z = barks[target] - barks[masker];
            let contrib = sidechain_energy_db[masker] + schroeder_spread_db(delta_z);
            contribs[masker] = contrib;
            if contrib > max_contrib {
                max_contrib = contrib;
            }
            masker += 1;
        }
        if max_contrib <= MIN_EFFECTIVE_DB {
            effective[target] = MIN_EFFECTIVE_DB;
        } else {
            let mut power_sum = 0.0;
            let mut m = 0;
            while m < MASKING_BAND_COUNT {
                let diff = contribs[m] - max_contrib;
                if diff > -60.0 {
                    power_sum += 10.0_f64.powf(diff * 0.1);
                }
                m += 1;
            }
            let combined = max_contrib + 10.0 * power_sum.max(1e-12).log10();
            effective[target] = combined.max(MIN_EFFECTIVE_DB);
        }
        target += 1;
    }
    effective
}
