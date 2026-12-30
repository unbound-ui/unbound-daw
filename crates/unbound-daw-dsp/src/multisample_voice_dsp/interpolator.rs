use core::f64::consts::PI;

use crate::multisample_voice_dsp::params::{ResampleQuality, sanitize_f32};

pub const SINC_TAPS: usize = 32;
pub const SINC_HALF_TAPS: isize = (SINC_TAPS / 2) as isize;
pub const SINC_PHASES: usize = 256;
pub const SINC_TIER_COUNT: usize = 5;
const SINC_BETA: f64 = 9.0;
const SINC_TIER_CUTOFFS: [f64; SINC_TIER_COUNT] = [0.44, 0.30, 0.21, 0.145, 0.10];

fn bessel_i0(x: f64) -> f64 {
    let mut sum = 1.0;
    let mut term = 1.0;
    let half_x_sq = (x * 0.5) * (x * 0.5);
    let mut k = 1;
    while k < 32 {
        term *= half_x_sq / ((k * k) as f64);
        sum += term;
        if term < 1e-16 * sum {
            break;
        }
        k += 1;
    }
    sum
}

pub struct SincTable {
    data: Box<[f32]>,
}

impl SincTable {
    pub fn new() -> Self {
        let phase_count = SINC_PHASES + 1;
        let tier_stride = phase_count * SINC_TAPS;
        let mut data = vec![0.0_f32; SINC_TIER_COUNT * tier_stride];
        let denom_i0 = bessel_i0(SINC_BETA);
        let half_len = (SINC_TAPS as f64) * 0.5;

        for (tier_idx, &cutoff) in SINC_TIER_CUTOFFS.iter().enumerate() {
            for phase_idx in 0..phase_count {
                let frac = (phase_idx as f64) / (SINC_PHASES as f64);
                let base = tier_idx * tier_stride + phase_idx * SINC_TAPS;
                let mut weight_sum = 0.0_f64;
                for tap in 0..SINC_TAPS {
                    let t = (tap as f64) - (half_len - 1.0) - frac;
                    let sinc_val = if t.abs() < 1e-12 {
                        2.0 * cutoff
                    } else {
                        let angle = 2.0 * PI * cutoff * t;
                        angle.sin() / (PI * t)
                    };
                    let win_pos = t / half_len;
                    let window = if win_pos.abs() >= 1.0 {
                        0.0
                    } else {
                        let arg = SINC_BETA * (1.0 - win_pos * win_pos).max(0.0).sqrt();
                        bessel_i0(arg) / denom_i0
                    };
                    let w = sinc_val * window;
                    weight_sum += w;
                    data[base + tap] = w as f32;
                }
                if weight_sum.abs() > 1e-12 {
                    let inv = 1.0 / weight_sum;
                    for tap in 0..SINC_TAPS {
                        data[base + tap] = ((data[base + tap] as f64) * inv) as f32;
                    }
                }
            }
        }

        Self {
            data: data.into_boxed_slice(),
        }
    }

    #[inline]
    fn select_tier(playback_ratio: f64) -> usize {
        if playback_ratio <= 1.05 {
            0
        } else if playback_ratio <= 1.55 {
            1
        } else if playback_ratio <= 2.2 {
            2
        } else if playback_ratio <= 3.2 {
            3
        } else {
            4
        }
    }

    #[inline]
    pub fn sample_tap(&self, tier: usize, phase_idx: usize, tap: usize) -> f32 {
        let phase_count = SINC_PHASES + 1;
        let idx = tier * (phase_count * SINC_TAPS) + phase_idx * SINC_TAPS + tap;
        self.data.get(idx).copied().unwrap_or(0.0)
    }
}

impl Default for SincTable {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Clone, Copy)]
pub struct LoopBounds {
    pub start_frame: usize,
    pub end_frame: usize,
    pub loop_enabled: bool,
    pub loop_start: usize,
    pub loop_end: usize,
    pub loop_crossfade: usize,
}

#[inline]
pub fn wrap_phase(phase: f64, bounds: &LoopBounds) -> Option<f64> {
    if !phase.is_finite() || bounds.end_frame <= bounds.start_frame {
        return None;
    }
    if bounds.loop_enabled && bounds.loop_end > bounds.loop_start {
        let loop_start = bounds.loop_start as f64;
        let loop_end = bounds.loop_end as f64;
        let loop_len = loop_end - loop_start;
        if loop_len <= 0.0 {
            return None;
        }
        if phase >= loop_end {
            let wrapped = loop_start + (phase - loop_start).rem_euclid(loop_len);
            return Some(wrapped);
        }
        if phase < bounds.start_frame as f64 {
            return Some(bounds.start_frame as f64);
        }
        Some(phase)
    } else if phase >= bounds.end_frame as f64 {
        None
    } else if phase < bounds.start_frame as f64 {
        Some(bounds.start_frame as f64)
    } else {
        Some(phase)
    }
}

#[inline]
fn read_raw(buf: &[f32], idx: isize, bounds: &LoopBounds) -> f32 {
    if buf.is_empty() || bounds.end_frame <= bounds.start_frame {
        return 0.0;
    }
    let buf_len = buf.len();
    let eff_end = bounds.end_frame.min(buf_len);
    let eff_start = bounds.start_frame.min(eff_end);
    if eff_end <= eff_start {
        return 0.0;
    }

    if bounds.loop_enabled && bounds.loop_end > bounds.loop_start {
        let ls = bounds.loop_start.min(eff_end - 1);
        let le = bounds.loop_end.min(eff_end).max(ls + 1);
        let loop_len = (le - ls) as isize;
        let resolved = if idx >= ls as isize && idx < le as isize {
            idx as usize
        } else if idx >= le as isize {
            let off = (idx - ls as isize).rem_euclid(loop_len);
            (ls as isize + off) as usize
        } else if idx >= eff_start as isize {
            idx as usize
        } else {
            eff_start
        };

        let main_val = sanitize_f32(buf.get(resolved).copied().unwrap_or(0.0));
        let xf = bounds.loop_crossfade.min((le - ls) / 2);
        if xf > 0 && resolved >= le - xf && resolved < le && ls >= xf {
            let k = resolved - (le - xf);
            let u = ((k as f64) + 0.5) / (xf as f64);
            let angle = core::f64::consts::FRAC_PI_2 * u;
            let g_out = angle.cos() as f32;
            let g_in = angle.sin() as f32;
            let pre_idx = (ls - xf) + k;
            let pre_val = sanitize_f32(buf.get(pre_idx).copied().unwrap_or(0.0));
            return sanitize_f32(main_val * g_out + pre_val * g_in);
        }
        main_val
    } else if idx < eff_start as isize {
        sanitize_f32(buf.get(eff_start).copied().unwrap_or(0.0))
    } else if idx >= eff_end as isize {
        sanitize_f32(buf.get(eff_end - 1).copied().unwrap_or(0.0))
    } else {
        sanitize_f32(buf.get(idx as usize).copied().unwrap_or(0.0))
    }
}

#[inline]
pub fn interpolate_hermite_4pt(buf: &[f32], phase: f64, bounds: &LoopBounds) -> f64 {
    if !phase.is_finite() || buf.is_empty() {
        return 0.0;
    }
    let idx = phase.floor() as isize;
    let t = phase - (idx as f64);
    let y0 = read_raw(buf, idx - 1, bounds) as f64;
    let y1 = read_raw(buf, idx, bounds) as f64;
    let y2 = read_raw(buf, idx + 1, bounds) as f64;
    let y3 = read_raw(buf, idx + 2, bounds) as f64;

    let c0 = y1;
    let c1 = 0.5 * (y2 - y0);
    let c2 = y0 - 2.5 * y1 + 2.0 * y2 - 0.5 * y3;
    let c3 = 0.5 * (y3 - y0) + 1.5 * (y1 - y2);
    ((c3 * t + c2) * t + c1) * t + c0
}

#[inline]
pub fn interpolate_sinc_bandlimited(
    buf: &[f32],
    phase: f64,
    playback_ratio: f64,
    bounds: &LoopBounds,
    table: &SincTable,
) -> f64 {
    if !phase.is_finite() || buf.is_empty() {
        return 0.0;
    }
    let idx = phase.floor() as isize;
    let frac = (phase - (idx as f64)).clamp(0.0, 1.0);
    let phase_f = frac * (SINC_PHASES as f64);
    let p0 = (phase_f.floor() as usize).min(SINC_PHASES);
    let p1 = (p0 + 1).min(SINC_PHASES);
    let pf = phase_f - (p0 as f64);
    let tier = SincTable::select_tier(playback_ratio.abs());

    let mut acc = 0.0_f64;
    for tap in 0..SINC_TAPS {
        let sample_idx = idx + (tap as isize) - (SINC_HALF_TAPS - 1);
        let s = read_raw(buf, sample_idx, bounds) as f64;
        let w0 = table.sample_tap(tier, p0, tap) as f64;
        let w1 = table.sample_tap(tier, p1, tap) as f64;
        let w = w0 + (w1 - w0) * pf;
        acc += s * w;
    }
    acc
}

#[inline]
pub fn interpolate_sample(
    buf: &[f32],
    phase: f64,
    playback_ratio: f64,
    bounds: &LoopBounds,
    quality: ResampleQuality,
    table: &SincTable,
) -> f64 {
    match quality {
        ResampleQuality::Hermite4Point => interpolate_hermite_4pt(buf, phase, bounds),
        ResampleQuality::BandLimitedSinc8Tap => {
            interpolate_sinc_bandlimited(buf, phase, playback_ratio, bounds, table)
        }
    }
}
