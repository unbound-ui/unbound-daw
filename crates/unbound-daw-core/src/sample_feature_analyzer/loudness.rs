use super::types::{LoudnessMeasurement, SILENCE_FLOOR_DB};
use std::f64::consts::PI;

const ABSOLUTE_GATE_LUFS: f64 = -70.0;
const RELATIVE_GATE_OFFSET_LU: f64 = -10.0;
const LUFS_OFFSET: f64 = -0.691;
const SINC_HALF_TAPS: isize = 6;

struct Biquad {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1: f64,
    z2: f64,
}

impl Biquad {
    fn k_weight_pre_filter(sample_rate_hz: f64) -> Self {
        let f0 = 1_681.974_450_955_533_f64;
        let g = 3.999_843_853_973_347_f64;
        let q = 0.707_175_236_955_419_6_f64;
        let k = (PI * f0 / sample_rate_hz).tan();
        let vh = 10.0_f64.powf(g / 20.0);
        let vb = vh.powf(0.499_666_774_154_541_6);
        let a0 = 1.0 + k / q + k * k;
        Self {
            b0: (vh + vb * k / q + k * k) / a0,
            b1: 2.0 * (k * k - vh) / a0,
            b2: (vh - vb * k / q + k * k) / a0,
            a1: 2.0 * (k * k - 1.0) / a0,
            a2: (1.0 - k / q + k * k) / a0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    fn k_weight_rlb_filter(sample_rate_hz: f64) -> Self {
        let f0 = 38.135_470_876_024_44_f64;
        let q = 0.500_327_037_323_877_3_f64;
        let k = (PI * f0 / sample_rate_hz).tan();
        let a0 = 1.0 + k / q + k * k;
        Self {
            b0: 1.0 / a0,
            b1: -2.0 / a0,
            b2: 1.0 / a0,
            a1: 2.0 * (k * k - 1.0) / a0,
            a2: (1.0 - k / q + k * k) / a0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    fn process(&mut self, x: f64) -> f64 {
        let y = self.b0 * x + self.z1;
        self.z1 = self.b1 * x - self.a1 * y + self.z2;
        self.z2 = self.b2 * x - self.a2 * y;
        if self.z1.abs() < 1e-30 {
            self.z1 = 0.0;
        }
        if self.z2.abs() < 1e-30 {
            self.z2 = 0.0;
        }
        y
    }
}

pub fn measure_loudness(channels: &[Vec<f64>], sample_rate_hz: u32) -> LoudnessMeasurement {
    let sample_peak = measure_sample_peak_linear(channels);
    let sample_peak_dbfs = linear_to_dbfs(sample_peak);
    let true_peak_dbfs = estimate_true_peak_dbfs(channels);

    if channels.is_empty() || channels[0].is_empty() {
        return LoudnessMeasurement {
            integrated_lufs: SILENCE_FLOOR_DB,
            sample_peak_dbfs,
            true_peak_dbfs,
        };
    }

    let fs = f64::from(sample_rate_hz);
    let frames = channels[0].len();
    let mut filtered = Vec::with_capacity(channels.len());
    for ch in channels {
        let mut pre = Biquad::k_weight_pre_filter(fs);
        let mut rlb = Biquad::k_weight_rlb_filter(fs);
        let mut out = Vec::with_capacity(ch.len());
        for &s in ch {
            let y1 = pre.process(s);
            let y2 = rlb.process(y1);
            out.push(y2);
        }
        filtered.push(out);
    }

    let block_len = ((0.4 * fs).round() as usize).max(1);
    let hop_len = ((0.1 * fs).round() as usize).max(1);

    let mut block_energies = Vec::new();
    if frames <= block_len {
        let z = compute_weighted_block_energy(&filtered, 0, frames);
        block_energies.push(z);
    } else {
        let mut start = 0_usize;
        while start + block_len <= frames {
            let z = compute_weighted_block_energy(&filtered, start, start + block_len);
            block_energies.push(z);
            start += hop_len;
        }
    }

    let mut abs_gated = Vec::new();
    for &z in &block_energies {
        if z > 1e-18 {
            let l_j = LUFS_OFFSET + 10.0 * z.log10();
            if l_j > ABSOLUTE_GATE_LUFS {
                abs_gated.push((z, l_j));
            }
        }
    }

    if abs_gated.is_empty() {
        return LoudnessMeasurement {
            integrated_lufs: SILENCE_FLOOR_DB,
            sample_peak_dbfs,
            true_peak_dbfs,
        };
    }

    let mean_abs_z = abs_gated.iter().map(|&(z, _)| z).sum::<f64>() / (abs_gated.len() as f64);
    let rel_threshold = LUFS_OFFSET + 10.0 * mean_abs_z.log10() + RELATIVE_GATE_OFFSET_LU;

    let mut rel_sum = 0.0_f64;
    let mut rel_count = 0_usize;
    for &(z, l_j) in &abs_gated {
        if l_j > rel_threshold {
            rel_sum += z;
            rel_count += 1;
        }
    }

    let integrated_lufs = if rel_count == 0 {
        SILENCE_FLOOR_DB
    } else {
        let mean_rel_z = rel_sum / (rel_count as f64);
        if mean_rel_z <= 1e-18 {
            SILENCE_FLOOR_DB
        } else {
            (LUFS_OFFSET + 10.0 * mean_rel_z.log10()).max(f64::from(SILENCE_FLOOR_DB)) as f32
        }
    };

    LoudnessMeasurement {
        integrated_lufs,
        sample_peak_dbfs,
        true_peak_dbfs,
    }
}

pub fn estimate_true_peak_dbfs(channels: &[Vec<f64>]) -> f32 {
    let mut max_peak = measure_sample_peak_linear(channels);
    if max_peak <= 1e-12 {
        return SILENCE_FLOOR_DB;
    }

    let phases = [0.25_f64, 0.5_f64, 0.75_f64];
    let mut kernels = [[0.0_f64; 12]; 3];
    for (p_idx, &frac) in phases.iter().enumerate() {
        let mut sum = 0.0_f64;
        for (tap_idx, slot) in kernels[p_idx].iter_mut().enumerate() {
            let offset = (tap_idx as isize) - SINC_HALF_TAPS + 1;
            let x = (offset as f64) - frac;
            let sinc = if x.abs() < 1e-12 {
                1.0
            } else {
                (PI * x).sin() / (PI * x)
            };
            let w_pos = ((tap_idx as f64) + 0.5) / 12.0;
            let win = 0.5 * (1.0 - (2.0 * PI * w_pos).cos());
            let val = sinc * win;
            *slot = val;
            sum += val;
        }
        if sum.abs() > 1e-12 {
            for v in &mut kernels[p_idx] {
                *v /= sum;
            }
        }
    }

    for ch in channels {
        let n = ch.len();
        if n < 2 {
            continue;
        }
        for i in 0..n {
            for kernel in &kernels {
                let mut acc = 0.0_f64;
                for (tap_idx, &coeff) in kernel.iter().enumerate() {
                    let src = (i as isize) + (tap_idx as isize) - SINC_HALF_TAPS + 1;
                    if src >= 0 && (src as usize) < n {
                        acc += ch[src as usize] * coeff;
                    }
                }
                let a = acc.abs();
                if a > max_peak {
                    max_peak = a;
                }
            }
        }
    }

    linear_to_dbfs(max_peak)
}

fn measure_sample_peak_linear(channels: &[Vec<f64>]) -> f64 {
    let mut max_abs = 0.0_f64;
    for ch in channels {
        for &s in ch {
            let a = s.abs();
            if a > max_abs {
                max_abs = a;
            }
        }
    }
    max_abs
}

fn compute_weighted_block_energy(filtered: &[Vec<f64>], start: usize, end: usize) -> f64 {
    let len = end.saturating_sub(start);
    if len == 0 {
        return 0.0;
    }
    let inv_len = 1.0 / (len as f64);
    let total_ch = filtered.len();
    let mut total = 0.0_f64;
    for (ch_idx, ch) in filtered.iter().enumerate() {
        let weight = channel_weight(ch_idx, total_ch);
        if weight <= 0.0 {
            continue;
        }
        let sq_sum: f64 = ch[start..end].iter().map(|&v| v * v).sum();
        total += weight * sq_sum * inv_len;
    }
    total
}

fn channel_weight(channel_index: usize, total_channels: usize) -> f64 {
    if total_channels <= 3 {
        return 1.0;
    }
    match channel_index {
        0..=2 => 1.0,
        3 if total_channels >= 6 => 0.0,
        3..=5 => 1.41,
        _ => 1.0,
    }
}

fn linear_to_dbfs(linear: f64) -> f32 {
    if !linear.is_finite() || linear <= 1e-6 {
        SILENCE_FLOOR_DB
    } else {
        (20.0 * linear.log10()).max(f64::from(SILENCE_FLOOR_DB)) as f32
    }
}
