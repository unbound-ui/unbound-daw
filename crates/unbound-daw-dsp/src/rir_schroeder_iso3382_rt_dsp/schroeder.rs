use super::config::{DSP_OCTAVE_BANDS, ENERGY_EPSILON, FLOOR_DB, MAX_EDC_BINS};

pub(crate) fn rebin_energy_halves(bin_energy: &mut [[f64; MAX_EDC_BINS]; DSP_OCTAVE_BANDS]) {
    let half = MAX_EDC_BINS / 2;
    let mut band = 0usize;
    while band < DSP_OCTAVE_BANDS {
        let mut k = 0usize;
        while k < half {
            bin_energy[band][k] = bin_energy[band][k * 2] + bin_energy[band][k * 2 + 1];
            k += 1;
        }
        let mut tail = half;
        while tail < MAX_EDC_BINS {
            bin_energy[band][tail] = 0.0;
            tail += 1;
        }
        band += 1;
    }
}

pub(crate) fn compute_edc_curve_db(
    bin_energy: &[f64; MAX_EDC_BINS],
    used_bins: usize,
) -> [f32; MAX_EDC_BINS] {
    let mut edc_db = [FLOOR_DB; MAX_EDC_BINS];
    if used_bins == 0 {
        return edc_db;
    }
    let count = used_bins.min(MAX_EDC_BINS);
    let mut cumulative = [0.0f64; MAX_EDC_BINS];
    let mut running = 0.0f64;
    let mut rev = count;
    while rev > 0 {
        rev -= 1;
        running += bin_energy[rev].max(0.0);
        cumulative[rev] = running;
    }
    let total = cumulative[0];
    if !total.is_finite() || total <= ENERGY_EPSILON {
        return edc_db;
    }
    let mut idx = 0usize;
    while idx < count {
        let ratio = (cumulative[idx] / total).max(1.0e-12);
        let db = (10.0 * ratio.log10()) as f32;
        edc_db[idx] = db.clamp(FLOOR_DB, 0.0);
        idx += 1;
    }
    edc_db
}

pub(crate) fn estimate_rt60_from_edc(
    edc_db: &[f32; MAX_EDC_BINS],
    used_bins: usize,
    bin_dt_s: f64,
    start_db: f64,
    end_db: f64,
) -> f32 {
    if used_bins < 2 || !bin_dt_s.is_finite() || bin_dt_s <= 0.0 {
        return 0.0;
    }
    let count = used_bins.min(MAX_EDC_BINS);
    let mut n = 0.0f64;
    let mut sum_x = 0.0f64;
    let mut sum_y = 0.0f64;
    let mut sum_xx = 0.0f64;
    let mut sum_xy = 0.0f64;

    let mut idx = 0usize;
    while idx < count {
        let y = f64::from(edc_db[idx]);
        if y.is_finite() && y <= start_db && y >= end_db {
            let x = (idx as f64) * bin_dt_s;
            n += 1.0;
            sum_x += x;
            sum_y += y;
            sum_xx += x * x;
            sum_xy += x * y;
        }
        idx += 1;
    }

    if n < 2.0 {
        return estimate_rt60_interpolated(edc_db, count, bin_dt_s, start_db, end_db);
    }

    let denom = n * sum_xx - sum_x * sum_x;
    if denom.abs() <= ENERGY_EPSILON {
        return 0.0;
    }
    let slope = (n * sum_xy - sum_x * sum_y) / denom;
    if !slope.is_finite() || slope >= -1.0e-6 {
        return 0.0;
    }
    ((-60.0 / slope) as f32).clamp(0.0, 30.0)
}

fn estimate_rt60_interpolated(
    edc_db: &[f32; MAX_EDC_BINS],
    count: usize,
    bin_dt_s: f64,
    start_db: f64,
    end_db: f64,
) -> f32 {
    let t_start = find_crossing_time(edc_db, count, bin_dt_s, start_db);
    let t_end = find_crossing_time(edc_db, count, bin_dt_s, end_db);
    match (t_start, t_end) {
        (Some(t0), Some(t1)) if t1 > t0 + 1.0e-9 => {
            let slope = (end_db - start_db) / (t1 - t0);
            if slope < -1.0e-6 {
                ((-60.0 / slope) as f32).clamp(0.0, 30.0)
            } else {
                0.0
            }
        }
        _ => 0.0,
    }
}

fn find_crossing_time(
    edc_db: &[f32; MAX_EDC_BINS],
    count: usize,
    bin_dt_s: f64,
    target_db: f64,
) -> Option<f64> {
    if count == 0 {
        return None;
    }
    if f64::from(edc_db[0]) <= target_db {
        return Some(0.0);
    }
    let mut idx = 1usize;
    while idx < count {
        let prev = f64::from(edc_db[idx - 1]);
        let curr = f64::from(edc_db[idx]);
        if prev >= target_db && curr <= target_db {
            let span = curr - prev;
            if span.abs() <= ENERGY_EPSILON {
                return Some((idx as f64) * bin_dt_s);
            }
            let frac = ((target_db - prev) / span).clamp(0.0, 1.0);
            return Some(((idx - 1) as f64 + frac) * bin_dt_s);
        }
        idx += 1;
    }
    None
}
