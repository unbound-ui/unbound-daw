use std::f64::consts::PI;

use unbound_daw_core::timebase::SampleRate;

use crate::telemetry::analyze_stereo_slices_detailed;

const OVERSAMPLE_PHASES: usize = 4;
const PHASE_TAPS: usize = 12;
const TOTAL_TAPS: usize = OVERSAMPLE_PHASES * PHASE_TAPS;
const CEILING_GUARD_DB: f64 = 0.02;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TruePeakLimiterConfig {
    pub ceiling_dbtp: f64,
    pub lookahead_ms: f64,
    pub attack_ms: f64,
    pub release_ms: f64,
}

impl TruePeakLimiterConfig {
    pub const fn for_ceiling(ceiling_dbtp: f64) -> Self {
        Self {
            ceiling_dbtp,
            lookahead_ms: 5.0,
            attack_ms: 1.5,
            release_ms: 80.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TruePeakLimitResult {
    pub left: Vec<f32>,
    pub right: Vec<f32>,
    pub pre_true_peak_dbtp: f64,
    pub post_true_peak_dbtp: f64,
    pub max_gain_reduction_db: f64,
    pub nan_inf_count: u64,
    pub clip_sample_count: u64,
}

struct Polyphase4xPeakDetector {
    kernels: [[f64; PHASE_TAPS]; OVERSAMPLE_PHASES],
    ring_l: [f64; PHASE_TAPS],
    ring_r: [f64; PHASE_TAPS],
    write_pos: usize,
}

impl Polyphase4xPeakDetector {
    fn new() -> Self {
        let mut kernels = [[0.0_f64; PHASE_TAPS]; OVERSAMPLE_PHASES];
        let center = (TOTAL_TAPS as f64 - 1.0) * 0.5;
        let denom = (TOTAL_TAPS - 1) as f64;
        for (phase, kernel) in kernels.iter_mut().enumerate() {
            let mut sum = 0.0_f64;
            for (tap, slot) in kernel.iter_mut().enumerate() {
                let k = tap * OVERSAMPLE_PHASES + phase;
                let x = (k as f64 - center) * 0.25;
                let sinc = if x.abs() < 1e-12 {
                    1.0
                } else {
                    (PI * x).sin() / (PI * x)
                };
                let w = 0.42 - 0.5 * (2.0 * PI * k as f64 / denom).cos()
                    + 0.08 * (4.0 * PI * k as f64 / denom).cos();
                let coeff = sinc * w;
                *slot = coeff;
                sum += coeff;
            }
            if sum.abs() > 1e-12 {
                for slot in kernel.iter_mut() {
                    *slot /= sum;
                }
            }
        }
        Self {
            kernels,
            ring_l: [0.0; PHASE_TAPS],
            ring_r: [0.0; PHASE_TAPS],
            write_pos: 0,
        }
    }

    fn process_frame(&mut self, l: f64, r: f64) -> f64 {
        self.ring_l[self.write_pos] = l;
        self.ring_r[self.write_pos] = r;
        let mut max_abs = l.abs().max(r.abs());
        for kernel in &self.kernels {
            let mut acc_l = 0.0_f64;
            let mut acc_r = 0.0_f64;
            let mut idx = self.write_pos;
            for &coeff in kernel {
                acc_l += self.ring_l[idx] * coeff;
                acc_r += self.ring_r[idx] * coeff;
                idx = if idx == 0 { PHASE_TAPS - 1 } else { idx - 1 };
            }
            max_abs = max_abs.max(acc_l.abs()).max(acc_r.abs());
        }
        self.write_pos = (self.write_pos + 1) % PHASE_TAPS;
        max_abs
    }
}

fn db_to_linear(db: f64) -> f64 {
    10.0_f64.powf(db / 20.0)
}

fn linear_to_db(linear: f64) -> f64 {
    if linear <= 1e-12 {
        -240.0
    } else {
        20.0 * linear.log10()
    }
}

pub fn apply_oversampled_lookahead_limiter(
    left: &[f32],
    right: &[f32],
    sample_rate: SampleRate,
    config: TruePeakLimiterConfig,
) -> TruePeakLimitResult {
    let frames = left.len().min(right.len());
    if frames == 0 {
        return TruePeakLimitResult {
            left: Vec::new(),
            right: Vec::new(),
            pre_true_peak_dbtp: -144.0,
            post_true_peak_dbtp: -144.0,
            max_gain_reduction_db: 0.0,
            nan_inf_count: 0,
            clip_sample_count: 0,
        };
    }

    let mut clean_l = Vec::with_capacity(frames);
    let mut clean_r = Vec::with_capacity(frames);
    for i in 0..frames {
        let l = if left[i].is_finite() { left[i] } else { 0.0 };
        let r = if right[i].is_finite() { right[i] } else { 0.0 };
        clean_l.push(l);
        clean_r.push(r);
    }

    let pre_report = analyze_stereo_slices_detailed(&clean_l, &clean_r, sample_rate);
    let ceiling_linear = db_to_linear(config.ceiling_dbtp - CEILING_GUARD_DB).min(0.9999);
    let sr_hz = f64::from(sample_rate.get()).max(1.0);
    let lookahead_frames = ((config.lookahead_ms.max(0.5) * 0.001 * sr_hz).round() as usize)
        .max(1)
        .min(frames);
    let group_delay = PHASE_TAPS / 2;

    let mut detector = Polyphase4xPeakDetector::new();
    let mut raw_peaks = vec![0.0_f64; frames + group_delay];
    for (i, slot) in raw_peaks.iter_mut().enumerate().take(frames) {
        *slot = detector.process_frame(f64::from(clean_l[i]), f64::from(clean_r[i]));
    }
    for slot in raw_peaks.iter_mut().skip(frames) {
        *slot = detector.process_frame(0.0, 0.0);
    }

    let mut aligned_peaks = vec![0.0_f64; frames];
    for i in 0..frames {
        let direct = f64::from(clean_l[i]).abs().max(f64::from(clean_r[i]).abs());
        let oversampled = raw_peaks[i + group_delay];
        aligned_peaks[i] = direct.max(oversampled);
    }

    let mut window_peaks = vec![0.0_f64; frames];
    for i in 0..frames {
        let end = (i + lookahead_frames).min(frames);
        let mut p = 0.0_f64;
        for &val in &aligned_peaks[i..end] {
            if val > p {
                p = val;
            }
        }
        window_peaks[i] = p;
    }

    let attack_coeff = (-1.0 / (config.attack_ms.max(0.1) * 0.001 * sr_hz)).exp();
    let release_coeff = (-1.0 / (config.release_ms.max(1.0) * 0.001 * sr_hz)).exp();

    let mut smoothed_gain = vec![1.0_f64; frames];
    let mut current_gain = 1.0_f64;
    for i in 0..frames {
        let target_gain = if window_peaks[i] > ceiling_linear {
            (ceiling_linear / window_peaks[i]).clamp(0.0, 1.0)
        } else {
            1.0
        };
        if target_gain < current_gain {
            current_gain = target_gain + (current_gain - target_gain) * attack_coeff;
            current_gain = current_gain.min(target_gain);
        } else {
            current_gain = target_gain + (current_gain - target_gain) * release_coeff;
        }
        smoothed_gain[i] = current_gain;
    }

    let mut min_gain = 1.0_f64;
    let mut out_l = Vec::with_capacity(frames);
    let mut out_r = Vec::with_capacity(frames);
    for i in 0..frames {
        let g = smoothed_gain[i];
        if g < min_gain {
            min_gain = g;
        }
        out_l.push((f64::from(clean_l[i]) * g) as f32);
        out_r.push((f64::from(clean_r[i]) * g) as f32);
    }

    let mut post_report = analyze_stereo_slices_detailed(&out_l, &out_r, sample_rate);
    for _ in 0..4 {
        if post_report.true_peak_dbtp <= config.ceiling_dbtp {
            break;
        }
        let trim_db = (config.ceiling_dbtp - CEILING_GUARD_DB) - post_report.true_peak_dbtp;
        let trim_gain = db_to_linear(trim_db).min(0.999);
        min_gain *= trim_gain;
        for sample in &mut out_l {
            *sample = (f64::from(*sample) * trim_gain) as f32;
        }
        for sample in &mut out_r {
            *sample = (f64::from(*sample) * trim_gain) as f32;
        }
        post_report = analyze_stereo_slices_detailed(&out_l, &out_r, sample_rate);
    }

    let hard_limit = db_to_linear(config.ceiling_dbtp).min(0.9999) as f32;
    for i in 0..frames {
        if !out_l[i].is_finite() {
            out_l[i] = 0.0;
        } else {
            out_l[i] = out_l[i].clamp(-hard_limit, hard_limit);
        }
        if !out_r[i].is_finite() {
            out_r[i] = 0.0;
        } else {
            out_r[i] = out_r[i].clamp(-hard_limit, hard_limit);
        }
    }

    let final_report = analyze_stereo_slices_detailed(&out_l, &out_r, sample_rate);
    let max_gain_reduction_db = (-linear_to_db(min_gain)).max(0.0);

    TruePeakLimitResult {
        left: out_l,
        right: out_r,
        pre_true_peak_dbtp: pre_report.true_peak_dbtp,
        post_true_peak_dbtp: final_report.true_peak_dbtp,
        max_gain_reduction_db,
        nan_inf_count: final_report.core.nan_inf_count,
        clip_sample_count: final_report.core.clip_sample_count,
    }
}
