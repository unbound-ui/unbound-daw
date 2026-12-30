use std::f64::consts::PI;

use super::fft::{Complex64, fft_in_place};
use super::types::{TrueStereoIrBuffer, WaterfallSlice};

const WATERFALL_BANDS: usize = 32;
const WATERFALL_MIN_HZ: f64 = 63.0;
const WATERFALL_MAX_HZ: f64 = 16_000.0;
const FLOOR_DB: f32 = -96.0;

pub fn extract_waterfall_slices(
    ir: &TrueStereoIrBuffer,
    slice_count: usize,
) -> Vec<WaterfallSlice> {
    if slice_count == 0 || ir.validate().is_err() {
        return Vec::new();
    }

    let sr = ir.sample_rate as f64;
    let nyquist = 0.5 * sr;
    let fft_len = if ir.sample_rate >= 44_100 { 2048 } else { 1024 };
    let half = fft_len / 2;
    let max_hz = WATERFALL_MAX_HZ
        .min(nyquist * 0.95)
        .max(WATERFALL_MIN_HZ * 2.0);
    let min_hz = WATERFALL_MIN_HZ.min(max_hz * 0.5);

    let hann: Vec<f64> = (0..fft_len)
        .map(|i| 0.5 - 0.5 * (2.0 * PI * (i as f64) / (fft_len as f64)).cos())
        .collect();

    let mut band_edges = [0.0_f64; WATERFALL_BANDS + 1];
    let log_ratio = (max_hz / min_hz).ln();
    for (i, edge) in band_edges.iter_mut().enumerate() {
        let frac = (i as f64) / (WATERFALL_BANDS as f64);
        *edge = min_hz * (log_ratio * frac).exp();
    }

    let mut raw_slices: Vec<(f64, [f64; WATERFALL_BANDS])> = Vec::with_capacity(slice_count);
    let mut global_max_power = 0.0_f64;
    let channels: [&[f32]; 4] = [&ir.ll, &ir.lr, &ir.rl, &ir.rr];
    let max_center = ir.frame_count.saturating_sub(1);

    for s_idx in 0..slice_count {
        let frac = if slice_count == 1 {
            0.0
        } else {
            (s_idx as f64) / ((slice_count - 1) as f64)
        };
        let center = ((frac * (max_center as f64)).round() as usize).min(max_center);
        let time_ms = (center as f64) * 1000.0 / sr;
        let mut avg_power = vec![0.0_f64; half + 1];

        for ch in channels {
            let mut buf = vec![Complex64::default(); fft_len];
            let start = center as isize - (half as isize);
            for (k, slot) in buf.iter_mut().enumerate() {
                let src_idx = start + (k as isize);
                if src_idx >= 0 && (src_idx as usize) < ch.len() {
                    slot.re = (ch[src_idx as usize] as f64) * hann[k];
                }
            }
            fft_in_place(&mut buf, false);
            for (k, dst) in avg_power.iter_mut().enumerate() {
                *dst += 0.25 * buf[k].norm_sq();
            }
        }

        let mut bands = [0.0_f64; WATERFALL_BANDS];
        for (b, slot) in bands.iter_mut().enumerate() {
            let f_lo = band_edges[b];
            let f_hi = band_edges[b + 1];
            let k_lo = ((f_lo * (fft_len as f64) / sr).floor() as usize).clamp(1, half);
            let k_hi = ((f_hi * (fft_len as f64) / sr).ceil() as usize).clamp(k_lo, half);
            let mut sum = 0.0_f64;
            for &p in &avg_power[k_lo..=k_hi] {
                sum += p;
            }
            let mean_p = sum / ((k_hi - k_lo + 1) as f64);
            *slot = mean_p;
            if mean_p > global_max_power {
                global_max_power = mean_p;
            }
        }
        raw_slices.push((time_ms, bands));
    }

    let ref_power = global_max_power.max(1e-24);
    raw_slices
        .into_iter()
        .map(|(time_ms, bands)| {
            let mut band_db = [FLOOR_DB; WATERFALL_BANDS];
            for (dst, &p) in band_db.iter_mut().zip(bands.iter()) {
                let ratio = (p / ref_power).max(1e-12);
                let db = (10.0 * ratio.log10()) as f32;
                *dst = db.clamp(FLOOR_DB, 0.0);
            }
            WaterfallSlice { time_ms, band_db }
        })
        .collect()
}
