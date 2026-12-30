use super::types::TempoEstimate;

pub fn detect_tempo(osf: &[f64], osf_rate_hz: f64, min_bpm: f32, max_bpm: f32) -> TempoEstimate {
    if osf.len() < 16 || !osf_rate_hz.is_finite() || osf_rate_hz <= 0.0 {
        return TempoEstimate {
            bpm: 0.0,
            confidence: 0.0,
            periodicity_ratio: 0.0,
        };
    }

    let energy: f64 = osf.iter().map(|&v| v * v).sum();
    if energy <= 1e-12 {
        return TempoEstimate {
            bpm: 0.0,
            confidence: 0.0,
            periodicity_ratio: 0.0,
        };
    }

    let lag_min = (60.0 * osf_rate_hz / f64::from(max_bpm)).floor().max(2.0) as usize;
    let lag_max = (60.0 * osf_rate_hz / f64::from(min_bpm)).ceil() as usize;
    let max_valid_lag = osf.len().saturating_sub(4);
    if lag_min >= max_valid_lag || lag_min >= lag_max {
        return TempoEstimate {
            bpm: 0.0,
            confidence: 0.0,
            periodicity_ratio: 0.0,
        };
    }
    let effective_lag_max = lag_max.min(max_valid_lag);

    let mut smoothed = vec![0.0_f64; osf.len()];
    for i in 0..osf.len() {
        let prev = if i > 0 { osf[i - 1] } else { 0.0 };
        let cur = osf[i];
        let next = osf.get(i + 1).copied().unwrap_or(0.0);
        smoothed[i] = 0.25 * prev + 0.5 * cur + 0.25 * next;
    }

    let acf_len = (effective_lag_max * 4 + 2).min(max_valid_lag + 1);
    let mut acf = vec![0.0_f64; acf_len];
    for (lag, slot) in acf.iter_mut().enumerate().skip(1) {
        *slot = normalized_autocorr(&smoothed, lag);
    }

    let mut best_lag = lag_min;
    let mut best_score = -1.0_f64;
    let mut second_score = -1.0_f64;

    for lag in lag_min..=effective_lag_max {
        let base = acf[lag];
        let mut comb_num = 0.55 * base;
        let mut comb_den = 0.55_f64;
        for &(mult, weight) in &[
            (2_usize, 0.25_f64),
            (3_usize, 0.12_f64),
            (4_usize, 0.08_f64),
        ] {
            if let Some(&h) = acf.get(lag * mult) {
                comb_num += weight * h;
                comb_den += weight;
            }
        }
        let comb = comb_num / comb_den;

        let candidate_bpm = 60.0 * osf_rate_hz / (lag as f64);
        let prior = tempo_prior(candidate_bpm);
        let score = comb * (0.85 + 0.15 * prior);

        if score > best_score {
            if (lag as isize - best_lag as isize).abs() > 3 {
                second_score = best_score;
            }
            best_score = score;
            best_lag = lag;
        } else if score > second_score && (lag as isize - best_lag as isize).abs() > 3 {
            second_score = score;
        }
    }

    if best_score <= 0.02 {
        return TempoEstimate {
            bpm: 0.0,
            confidence: 0.0,
            periodicity_ratio: 0.0,
        };
    }

    let half_center = best_lag / 2;
    if half_center >= lag_min {
        let lo = half_center.saturating_sub(1).max(lag_min);
        let hi = (half_center + 1).min(effective_lag_max);
        let mut best_half_lag = lo;
        let mut best_half_val = acf[lo];
        for (idx, &val) in acf.iter().enumerate().take(hi + 1).skip(lo) {
            if val > best_half_val {
                best_half_val = val;
                best_half_lag = idx;
            }
        }
        if best_half_val >= 0.72 * acf[best_lag] {
            best_lag = best_half_lag;
        }
    }

    let refined_lag = parabolic_refine(&acf, best_lag, lag_min, effective_lag_max);
    let raw_bpm = (60.0 * osf_rate_hz / refined_lag).clamp(f64::from(min_bpm), f64::from(max_bpm));
    let periodicity_ratio = acf[best_lag].clamp(0.0, 1.0);
    let margin = if second_score > 0.0 {
        ((best_score - second_score) / best_score.max(1e-6)).clamp(0.0, 1.0)
    } else {
        1.0
    };
    let confidence = (0.75 * periodicity_ratio + 0.25 * margin).clamp(0.0, 1.0);

    TempoEstimate {
        bpm: raw_bpm as f32,
        confidence: confidence as f32,
        periodicity_ratio: periodicity_ratio as f32,
    }
}

fn normalized_autocorr(signal: &[f64], lag: usize) -> f64 {
    if lag == 0 || lag >= signal.len() {
        return 0.0;
    }
    let count = signal.len() - lag;
    let mut num = 0.0_f64;
    let mut norm_a = 0.0_f64;
    let mut norm_b = 0.0_f64;
    for i in 0..count {
        let a = signal[i];
        let b = signal[i + lag];
        num += a * b;
        norm_a += a * a;
        norm_b += b * b;
    }
    let denom = (norm_a * norm_b).sqrt();
    if denom <= 1e-12 {
        0.0
    } else {
        (num / denom).clamp(0.0, 1.0)
    }
}

fn tempo_prior(bpm: f64) -> f64 {
    let ratio = (bpm / 120.0).max(1e-6).ln();
    let sigma = 0.65_f64;
    (-0.5 * (ratio / sigma) * (ratio / sigma)).exp()
}

fn parabolic_refine(acf: &[f64], peak_idx: usize, min_idx: usize, max_idx: usize) -> f64 {
    if peak_idx <= min_idx || peak_idx >= max_idx || peak_idx + 1 >= acf.len() {
        return peak_idx as f64;
    }
    let y0 = acf[peak_idx - 1];
    let y1 = acf[peak_idx];
    let y2 = acf[peak_idx + 1];
    let denom = y0 - 2.0 * y1 + y2;
    if denom.abs() <= 1e-12 {
        return peak_idx as f64;
    }
    let delta = (0.5 * (y0 - y2) / denom).clamp(-0.5, 0.5);
    (peak_idx as f64) + delta
}
