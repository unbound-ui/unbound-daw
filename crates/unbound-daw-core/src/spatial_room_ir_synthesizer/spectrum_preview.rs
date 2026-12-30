use std::f64::consts::PI;

use super::partition_prep::radix2_fft_in_place;
use super::{DECAY_SPECTRUM_BANDS, DecaySpectrumSlice, FdnTailSpec, SynthesizedIrBuffer};

const MIN_BAND_HZ: f64 = 63.0;
const MAX_BAND_HZ: f64 = 16_000.0;
const ANALYSIS_FFT_SIZE: usize = 512;
const FLOOR_DB: f64 = -120.0;
const CEIL_DB: f64 = 6.0;

fn band_center_hz(band: usize) -> f64 {
    let frac = (band as f64) / ((DECAY_SPECTRUM_BANDS - 1) as f64);
    MIN_BAND_HZ * (MAX_BAND_HZ / MIN_BAND_HZ).powf(frac)
}

fn effective_rt60_s(freq_hz: f64, tail: &FdnTailSpec) -> f64 {
    let rt_low = if tail.rt60_low_s.is_finite() {
        tail.rt60_low_s.clamp(0.05, 30.0)
    } else {
        1.5
    };
    let rt_mid = if tail.rt60_mid_s.is_finite() {
        tail.rt60_mid_s.clamp(0.05, 30.0)
    } else {
        1.5
    };
    let rt_high = if tail.rt60_high_s.is_finite() {
        tail.rt60_high_s.clamp(0.05, 30.0)
    } else {
        1.0
    };
    let low_x = if tail.low_crossover_hz.is_finite() {
        tail.low_crossover_hz.clamp(80.0, 2000.0)
    } else {
        320.0
    };
    let high_x = if tail.high_crossover_hz.is_finite() {
        tail.high_crossover_hz.clamp(low_x + 100.0, 12_000.0)
    } else {
        3600.0
    };

    if freq_hz <= low_x {
        let ratio = (freq_hz / low_x).clamp(0.0, 1.0);
        rt_low + (rt_mid - rt_low) * ratio * 0.5
    } else if freq_hz >= high_x {
        let ratio =
            ((freq_hz.ln() - high_x.ln()) / (MAX_BAND_HZ.ln() - high_x.ln())).clamp(0.0, 1.0);
        rt_mid + (rt_high - rt_mid) * (0.5 + 0.5 * ratio)
    } else {
        let t = ((freq_hz.ln() - low_x.ln()) / (high_x.ln() - low_x.ln())).clamp(0.0, 1.0);
        let low_edge = 0.5 * (rt_low + rt_mid);
        let high_edge = 0.5 * (rt_mid + rt_high);
        if t < 0.5 {
            low_edge + (rt_mid - low_edge) * (t * 2.0)
        } else {
            rt_mid + (high_edge - rt_mid) * ((t - 0.5) * 2.0)
        }
    }
}

fn measure_early_band_power(
    ir: &SynthesizedIrBuffer,
    center_frame: usize,
    band_freqs: &[f64; DECAY_SPECTRUM_BANDS],
) -> [f64; DECAY_SPECTRUM_BANDS] {
    let mut band_power = [0.0_f64; DECAY_SPECTRUM_BANDS];
    if ir.frame_count == 0
        || ir.left.len() != ir.frame_count
        || ir.right.len() != ir.frame_count
        || center_frame >= ir.frame_count + ANALYSIS_FFT_SIZE / 2
    {
        return band_power;
    }

    let half = ANALYSIS_FFT_SIZE / 2;
    let mut re = vec![0.0_f64; ANALYSIS_FFT_SIZE];
    let mut im = vec![0.0_f64; ANALYSIS_FFT_SIZE];
    let denom = (ANALYSIS_FFT_SIZE - 1) as f64;

    for (i, slot) in re.iter_mut().enumerate() {
        let signed_idx = (center_frame as isize) + (i as isize) - (half as isize);
        if signed_idx >= 0 && (signed_idx as usize) < ir.frame_count {
            let idx = signed_idx as usize;
            let l = ir.left[idx];
            let r = ir.right[idx];
            let mono = 0.5
                * (if l.is_finite() { f64::from(l) } else { 0.0 }
                    + if r.is_finite() { f64::from(r) } else { 0.0 });
            let hann = 0.5 * (1.0 - (2.0 * PI * (i as f64) / denom).cos());
            *slot = mono * hann;
        }
    }

    radix2_fft_in_place(&mut re, &mut im);

    let fs = f64::from(ir.sample_rate.max(8_000));
    let bin_hz = fs / (ANALYSIS_FFT_SIZE as f64);
    let max_bin = ANALYSIS_FFT_SIZE / 2;
    let norm = 1.0 / ((ANALYSIS_FFT_SIZE as f64) * (ANALYSIS_FFT_SIZE as f64));

    for (b, &fc) in band_freqs.iter().enumerate() {
        let lo_hz = (fc * 0.84).max(bin_hz);
        let hi_hz = (fc * 1.19).min(fs * 0.5);
        let lo_bin = ((lo_hz / bin_hz).floor() as usize).clamp(1, max_bin);
        let hi_bin = ((hi_hz / bin_hz).ceil() as usize).clamp(lo_bin, max_bin);
        let mut acc = 0.0_f64;
        for k in lo_bin..=hi_bin {
            acc += (re[k] * re[k] + im[k] * im[k]) * norm;
        }
        band_power[b] = acc / ((hi_bin - lo_bin + 1) as f64);
    }

    band_power
}

pub fn compute_decay_spectrum_slices(
    ir: &SynthesizedIrBuffer,
    tail: &FdnTailSpec,
    slice_count: usize,
) -> Vec<DecaySpectrumSlice> {
    if slice_count == 0 {
        return Vec::new();
    }

    let fs = f64::from(ir.sample_rate.max(8_000));
    let ir_duration_ms = (ir.frame_count as f64 / fs) * 1000.0;
    let rt_mid_ms = if tail.rt60_mid_s.is_finite() {
        tail.rt60_mid_s.clamp(0.05, 30.0) * 1000.0
    } else {
        1500.0
    };
    let total_ms = ir_duration_ms.max(rt_mid_ms).clamp(50.0, 12_000.0);

    let late_db = if tail.late_level_db.is_finite() {
        tail.late_level_db.clamp(-96.0, 12.0)
    } else {
        -6.0
    };
    let late_base_power = 10.0_f64.powf(late_db / 10.0);

    let mut band_freqs = [0.0_f64; DECAY_SPECTRUM_BANDS];
    let mut band_rt60 = [1.0_f64; DECAY_SPECTRUM_BANDS];
    for b in 0..DECAY_SPECTRUM_BANDS {
        let fc = band_center_hz(b);
        band_freqs[b] = fc;
        band_rt60[b] = effective_rt60_s(fc, tail);
    }

    let mut slices = Vec::with_capacity(slice_count);
    let denom = if slice_count > 1 {
        (slice_count - 1) as f64
    } else {
        1.0
    };

    for s in 0..slice_count {
        let time_ms = if slice_count == 1 {
            0.0
        } else {
            total_ms * ((s as f64) / denom)
        };
        let time_s = time_ms / 1000.0;
        let center_frame = ((time_s * fs).round() as usize).min(ir.frame_count);
        let early_power = measure_early_band_power(ir, center_frame, &band_freqs);

        let mut band_db = [FLOOR_DB as f32; DECAY_SPECTRUM_BANDS];
        for b in 0..DECAY_SPECTRUM_BANDS {
            let decay_db = -60.0 * (time_s / band_rt60[b]);
            let tail_power = late_base_power * 10.0_f64.powf(decay_db / 10.0);
            let combined_power = (early_power[b] + tail_power).max(1e-12);
            let db = (10.0 * combined_power.log10()).clamp(FLOOR_DB, CEIL_DB);
            band_db[b] = if db.is_finite() {
                db as f32
            } else {
                FLOOR_DB as f32
            };
        }

        slices.push(DecaySpectrumSlice {
            time_ms: time_ms as f32,
            band_db,
        });
    }

    slices
}
