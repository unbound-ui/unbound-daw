use std::f64::consts::{FRAC_PI_2, SQRT_2};

use super::{BandFilterSpec, FilterBankPlan, PLANNER_MAX_BANDS, PlannerBandScale};

const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const DEFAULT_SAMPLE_RATE_HZ: f64 = 48_000.0;
const MIN_FREQ_HZ: f64 = 20.0;
const MIN_EDGE_HZ: f64 = 10.0;
const NYQUIST_CENTER_RATIO: f64 = 0.45;
const NYQUIST_EDGE_RATIO: f64 = 0.49;
const MIN_BW_SCALE: f64 = 0.25;
const MAX_BW_SCALE: f64 = 3.0;
const DEFAULT_BW_SCALE: f64 = 1.0;
const MIN_Q: f64 = 0.5;
const MAX_Q: f64 = 40.0;
const MIN_BANDWIDTH_HZ: f64 = 1.0;
const BARK_Z_MAX: f64 = 16.5 * FRAC_PI_2;
const BARK_NEWTON_MAX_ITER: usize = 32;

pub fn hz_to_bark(freq_hz: f64) -> f64 {
    if !freq_hz.is_finite() || freq_hz <= 0.0 {
        return 0.0;
    }
    let ratio = freq_hz / 7_500.0;
    13.0 * (0.000_76 * freq_hz).atan() + 3.5 * (ratio * ratio).atan()
}

fn hz_to_bark_deriv(freq_hz: f64) -> f64 {
    let a = 0.000_76 * freq_hz;
    let term1 = 0.009_88 / (1.0 + a * a);
    let r = freq_hz / 7_500.0;
    let r2 = r * r;
    let term2 = (7.0 * freq_hz / (7_500.0 * 7_500.0)) / (1.0 + r2 * r2);
    term1 + term2
}

pub fn bark_to_hz(bark: f64) -> f64 {
    if !bark.is_finite() || bark <= 0.0 {
        return 0.0;
    }
    if bark >= BARK_Z_MAX - 1.0e-9 {
        return 192_000.0;
    }
    let mut lo = 0.0_f64;
    let mut hi = 25_000.0_f64;
    while hz_to_bark(hi) < bark && hi < 1.0e9 {
        hi *= 2.0;
    }
    let guess = if bark < 26.0 {
        1_960.0 * (bark + 0.53) / (26.28 - bark)
    } else {
        0.5 * (lo + hi)
    };
    let mut f = if guess.is_finite() && lo < guess && guess < hi {
        guess
    } else {
        0.5 * (lo + hi)
    };

    for _ in 0..BARK_NEWTON_MAX_ITER {
        let gz = hz_to_bark(f) - bark;
        if gz < 0.0 {
            lo = f;
        } else {
            hi = f;
        }
        if gz.abs() <= 1.0e-12 * bark.max(1.0) || (hi - lo) <= 1.0e-12 * f.max(1.0) {
            return f;
        }
        let df = hz_to_bark_deriv(f);
        let cand = if df > 1.0e-18 { f - gz / df } else { f64::NAN };
        f = if cand.is_finite() && lo < cand && cand < hi {
            cand
        } else {
            0.5 * (lo + hi)
        };
    }
    0.5 * (lo + hi)
}

pub fn hz_to_erb(freq_hz: f64) -> f64 {
    if !freq_hz.is_finite() || freq_hz <= 0.0 {
        return 0.0;
    }
    21.4 * (0.004_37 * freq_hz + 1.0).log10()
}

pub fn erb_to_hz(erb: f64) -> f64 {
    if !erb.is_finite() || erb <= 0.0 {
        return 0.0;
    }
    let clamped = erb.min(100.0);
    (10.0_f64.powf(clamped / 21.4) - 1.0) / 0.004_37
}

fn to_scale(scale: PlannerBandScale, freq_hz: f64) -> f64 {
    match scale {
        PlannerBandScale::AnalogLog => freq_hz.max(MIN_EDGE_HZ).ln(),
        PlannerBandScale::BarkPerceptual => hz_to_bark(freq_hz),
        PlannerBandScale::ErbModern => hz_to_erb(freq_hz),
    }
}

fn from_scale(scale: PlannerBandScale, value: f64) -> f64 {
    match scale {
        PlannerBandScale::AnalogLog => value.clamp(MIN_EDGE_HZ.ln(), 13.0).exp(),
        PlannerBandScale::BarkPerceptual => bark_to_hz(value.max(0.0)),
        PlannerBandScale::ErbModern => erb_to_hz(value.max(0.0)),
    }
}

pub fn compute_band_layout(
    active_bands: usize,
    scale: PlannerBandScale,
    min_hz: f64,
    max_hz: f64,
    sample_rate_hz: f64,
    bandwidth_scale: f64,
) -> FilterBankPlan {
    let sr = if sample_rate_hz.is_finite() {
        sample_rate_hz
    } else {
        DEFAULT_SAMPLE_RATE_HZ
    }
    .clamp(MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ);

    let nyquist_cap = NYQUIST_CENTER_RATIO * sr;
    let edge_cap = NYQUIST_EDGE_RATIO * sr;
    let n = active_bands.clamp(1, PLANNER_MAX_BANDS);
    let bw_scale = if bandwidth_scale.is_finite() {
        bandwidth_scale
    } else {
        DEFAULT_BW_SCALE
    }
    .clamp(MIN_BW_SCALE, MAX_BW_SCALE);

    let mut f_min = if min_hz.is_finite() { min_hz } else { 80.0 }.clamp(MIN_FREQ_HZ, nyquist_cap);
    let mut f_max =
        if max_hz.is_finite() { max_hz } else { 12_000.0 }.clamp(MIN_FREQ_HZ, nyquist_cap);

    if f_min > f_max {
        std::mem::swap(&mut f_min, &mut f_max);
    }
    if n > 1 && (f_max - f_min) < 1.0 {
        f_max = (f_min + 1.0).min(nyquist_cap);
        if (f_max - f_min) < 1.0 {
            f_min = (f_max - 1.0).max(MIN_FREQ_HZ);
        }
    }

    let mut bands = [BandFilterSpec::ZERO; PLANNER_MAX_BANDS];

    if n == 1 {
        let center_hz = (f_min * f_max).sqrt().clamp(MIN_FREQ_HZ, nyquist_cap);
        let (low_edge_hz, high_edge_hz) = if f_max > f_min * 1.001 {
            (f_min, f_max)
        } else {
            (
                (center_hz / SQRT_2).max(MIN_EDGE_HZ),
                (center_hz * SQRT_2).min(edge_cap),
            )
        };
        let bandwidth_hz = (high_edge_hz - low_edge_hz).max(MIN_BANDWIDTH_HZ);
        let q_factor = (center_hz / (bandwidth_hz * bw_scale)).clamp(MIN_Q, MAX_Q);
        bands[0] = BandFilterSpec {
            index: 0,
            center_hz,
            low_edge_hz,
            high_edge_hz,
            bandwidth_hz,
            q_factor,
        };
        return FilterBankPlan {
            active_bands: 1,
            sample_rate_hz: sr,
            scale,
            bands,
        };
    }

    let s_min = to_scale(scale, f_min);
    let s_max = to_scale(scale, f_max);
    let step = (s_max - s_min) / ((n - 1) as f64);

    for (k, slot) in bands.iter_mut().take(n).enumerate() {
        let s_k = s_min + step * (k as f64);
        let center_hz = from_scale(scale, s_k).clamp(f_min, nyquist_cap);
        let s_lo = if k == 0 {
            s_min - 0.5 * step
        } else {
            s_k - 0.5 * step
        };
        let s_hi = if k + 1 == n {
            s_max + 0.5 * step
        } else {
            s_k + 0.5 * step
        };

        let low_edge_hz = from_scale(scale, s_lo).max(MIN_EDGE_HZ).min(center_hz);
        let high_edge_hz = from_scale(scale, s_hi)
            .min(edge_cap)
            .max(center_hz)
            .max(low_edge_hz);
        let bandwidth_hz = (high_edge_hz - low_edge_hz).max(MIN_BANDWIDTH_HZ);
        let q_factor = (center_hz / (bandwidth_hz * bw_scale)).clamp(MIN_Q, MAX_Q);

        *slot = BandFilterSpec {
            index: k as u8,
            center_hz,
            low_edge_hz,
            high_edge_hz,
            bandwidth_hz,
            q_factor,
        };
    }

    FilterBankPlan {
        active_bands: n,
        sample_rate_hz: sr,
        scale,
        bands,
    }
}
